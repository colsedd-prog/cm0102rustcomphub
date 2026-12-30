//! What the editor shows (`opt_editor`): the button on the screen of a player and of a club, the fields in the place of what a player's
//! screen shows, the pages with what no screen of the game has, and what was edited in the career. The squad in edition is in
//! `opt_editor_squad`.
use super::central_names::text as from_game;
use super::central_table::turned;
use super::opt_club::tr;
use super::opt_editor::*;
use super::opt_editor_fields::*;
use super::opt_screen::{button, entry, font_for, font_that_fits, foot_buttons, menu_of, text, AT_LEFT, BARE, BUTTON, CENTRE, FILLED};
use super::*;
use cm0102_central::database::bytes;

/// The ids of its items.
const CELL: u32 = 0x6b0; // a field, by its place in the list of those on the screen
const TYPED: u32 = 0x6b1; // the one being typed
const VALUE: u32 = 0x6b2; // one of the list of the chosen one, by its place in it
const BEGIN: u32 = 0x6b3; // from the button: 0 this screen, 1 everything
const DO: u32 = 0x6b4; // a deed, by its place in `DEEDS`; after them, the condition and the morale
const UNDO: u32 = 0x6b5;
const HISTORY: u32 = 0x6b6;
const PAGE: u32 = 0x6b7; // a page of those with everything, from 1 on
const CANCEL: u32 = 0x6b8;
const CONFIRM: u32 = 0x6b9;
const MOVE: u32 = 0x6ba; // the box of the moves, by what it is to do
const BRING: u32 = 0x6bb;
const ARROWS: u32 = 0x6bc; // of the history

/// The screen that asks.
#[derive(Clone, Copy)]
pub(crate) enum Screen {
    Person(Staff),
    Club(Club),
}

fn rgb(r: u32, g: u32, b: u32) -> u32 {
    unsafe { exe::graphics_rgb_to_pixel(r, g, b, 0) as u32 }
}

// The fields on the screen.

/// Where a field goes: a place of its own, or a cell of an area (its column and its row).
#[derive(Clone, Copy)]
pub(super) enum Place {
    On([i32; 4]),
    In(u32, i32, i32),
}

impl Place {
    /// An item there: its flags, style, colour, where the words go, font, ink, words, the most letters, id and value.
    pub(super) unsafe fn item(self, flags: u32, style: u32, colour: u32, align: u32, font: u32, ink: u32, words: u32, most: i32, id: u32, value: u32) -> u32 {
        let ([x1, y1, x2, y2], column, row, area) = match self {
            Place::On(at) => (at, 0, 0, u32::MAX),
            Place::In(area, column, row) => ([0; 4], column, row, area),
        };
        tel26_add_item(current_human_display(), [flags, x1 as u32, y1 as u32, x2 as u32, y2 as u32, column as u32, row as u32, style, colour, colour, align, font, ink, words as u32, most as u32, id, value, area])
    }
}

/// A field as it was drawn: its item and its line and column, to go from one to another with the keys.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Drawn {
    cell: Cell,
    line: i32,
    column: i32,
}

static DRAWN: Mutex<Vec<Drawn>> = Mutex::new(Vec::new());

fn drawn() -> std::sync::MutexGuard<'static, Vec<Drawn>> {
    DRAWN.lock().unwrap_or_else(|e| e.into_inner())
}

/// What is being typed (the game keeps each letter here), what was there before, and the item it is in, plus one (0: nothing is).
static LETTERS: [AtomicU8; 0x40] = [const { AtomicU8::new(0) }; 0x40];
static BEFORE: Mutex<String> = Mutex::new(String::new());
static TYPING: AtomicU32 = AtomicU32::new(0);
/// The most letters of a field, and of a name.
const LONGEST: u32 = 24;
const LONGEST_NAME: u32 = 50;
/// The key that ended it, for the next look at the screen.
static ENDED: AtomicU32 = AtomicU32::new(0);
/// The item whose list opens once the screen is drawn, plus one, and the field it is of.
static OPENS: AtomicU32 = AtomicU32::new(0);
static LISTED: Mutex<Option<Cell>> = Mutex::new(None);
/// The click that ended a text was on the button of a menu: it opens once the screen is drawn again.
static CLICKED: AtomicU32 = AtomicU32::new(0);

const TAB: u32 = 9;
const ENTER: u32 = 0xd;
const ESCAPE: u32 = 0x1b;
const UP: u32 = 0x26;
const DOWN: u32 = 0x28;

/// In the game's answer to a key in a text being typed: whether the key ends it. Besides Enter and Tab, for a field of the editor the
/// arrows up and down and Escape do.
pub(crate) fn ends(key: u32) -> bool {
    let ours = TYPING.load(Relaxed) != 0 && [TAB, ENTER, ESCAPE, UP, DOWN].contains(&key);
    if ours {
        ENDED.store(key, Relaxed);
    }
    ours
}

/// Whether a field or a text of the editor is being typed: the arrows are its own then, and not of the bar at the side of the list.
pub(crate) fn is_typing() -> bool {
    TYPING.load(Relaxed) != 0
}

/// A field, or a text in a box of the editor's, is being typed in an item, or none is any more.
pub(super) fn typing(item: Option<u32>) {
    TYPING.store(item.map_or(0, |k| (k & 0xffff) + 1), Relaxed);
}

/// Whether what was being typed was left with nothing changed, by a click on something that answers none: the game says nothing of it.
pub(super) unsafe fn left_alone() -> bool {
    TYPING.load(Relaxed).checked_sub(1).is_some_and(|k| read_i32(display_item_at(current_human_display(), k as i16) + display_item::CURSOR) == -1)
}

pub(super) fn ended() -> u32 {
    ENDED.swap(0, Relaxed)
}

/// A screen of the editor's begins: no field is on it yet.
pub(super) fn no_fields() {
    drawn().clear();
    typing(None);
    OPENS.store(0, Relaxed);
}

/// Draws a field, with the draft in the game: what it holds, and before it when it changed; the chosen one is being typed, or its list
/// opens. `line` and `column` say where it is among the others, `room` how wide it is.
pub(super) unsafe fn cell(s: &Session, place: Place, p: Staff, k: u32, [line, column]: [i32; 2], room: i32) {
    let (f, cell) = (&FIELDS[k as usize], Cell { who: number_of(k, p), field: k });
    let (yellow, white, grey) = (job_colour(G_GUI_COLOUR_YELLOW), rgb(255, 255, 255), rgb(150, 150, 150));
    let fits = |words: &str| font_for(words, [0, 0, room - 4, 19], 1, 2);
    if !f.is_of(p) {
        place.item(1, FILLED, rgb(30, 30, 30), CENTRE, 1, grey, bytes("-").as_ptr() as u32, 0, 0, 0);
        return;
    }
    let chosen = s.chosen == Some(cell);
    let n = drawn().len() as u32;
    drawn().push(Drawn { cell, line, column });
    if chosen && f.kind.typed() {
        let words = f.to_type(p);
        let letters = bytes(&words);
        let longest = if matches!(f.kind, Kind::Name(_) | Kind::Club | Kind::Someone) { LONGEST_NAME } else { LONGEST };
        LETTERS.iter().enumerate().for_each(|(k, b)| b.store(letters.get(k).copied().filter(|_| k < (longest as usize)).unwrap_or(0), Relaxed));
        *BEFORE.lock().unwrap_or_else(|e| e.into_inner()) = words.clone();
        write_u32(DISPLAY_KEY_CODE, 0); // (a key from before the field opened is not for it)
        // with a most below zero the first letter takes the place of the ones that are there: of a name, one may be put right
        let (most, font) = if matches!(f.kind, Kind::Name(_)) { (longest as i32, font_for(&words, [0, 0, room - 4, 19], 1, 1)) } else { (-(longest as i32), fits(&words)) };
        typing(Some(place.item(0x80038, FILLED | FRAME, rgb(0, 0, 160), CENTRE, font, white, LETTERS.as_ptr() as u32, most, TYPED, n)));
        return;
    }
    let change = s.change_of(cell.who, k);
    let shown = f.shown(p);
    let both = change.map(|c| format!("{shown} ({})", c.was)).filter(|both| font_that_fits(both, [0, 0, room - 4, 19], 1, 2).is_some());
    let words = both.unwrap_or(shown);
    let ink = if change.is_some() { rgb(60, 230, 60) } else { yellow };
    let (behind, ink) = f.paint(p).unwrap_or((rgb(0, 0, 60), ink));
    let item = place.item(2, FILLED | FRAME, behind, CENTRE, fits(&words), ink, bytes(&words).as_ptr() as u32, 0, CELL, n);
    if chosen {
        list(s, item, p, k);
        OPENS.store((item & 0xffff) + 1, Relaxed);
        *LISTED.lock().unwrap_or_else(|e| e.into_inner()) = Some(cell);
        with_session(|s| s.chosen = None);
    }
}
/// The yellow frame of a field.
const FRAME: u32 = 0x800;

/// The list of a field that is chosen from one.
unsafe fn list(s: &Session, owner: u32, p: Staff, k: u32) {
    let menu = menu_of(owner, true);
    match FIELDS[k as usize].kind {
        Kind::List(..) | Kind::Colour | Kind::Yes(_) => {
            let shown = FIELDS[k as usize].shown(p);
            FIELDS[k as usize].choices(p).into_iter().enumerate().for_each(|(n, (_, words))| _ = entry(menu, &words, words == shown, VALUE, n as u32));
        }
        _ => {
            for place in PLACES {
                if place == SIDES {
                    separator(menu);
                }
                entry(menu, &FIELDS[place as usize].name(false), plays_there(&s.draft, id_of(p), place), VALUE, place as u32);
            }
        }
    }
}

pub(super) unsafe fn separator(menu: u32) {
    let (green, yellow, black) = (job_colour(G_GUI_COLOUR_GREEN), job_colour(G_GUI_COLOUR_YELLOW), job_colour(G_GUI_COLOUR_BLACK));
    tel26_add_item(current_human_display(), [1, 0, 0, 0, 0, 0, 0, 0x100_0010, green, yellow, 1, 1, black, 0, 0, 0, 0, menu]);
}

/// An entry of a menu, grey and with no answer when there is nothing to do.
pub(super) unsafe fn entry_or_grey(menu: u32, words: &str, on: bool, id: u32, value: u32) {
    if on {
        entry(menu, words, false, id, value);
        return;
    }
    let (green, black) = (job_colour(G_GUI_COLOUR_GREEN), job_colour(G_GUI_COLOUR_BLACK));
    let words = bytes(&format!(" {words}"));
    tel26_add_item(current_human_display(), [2, 0, 0, 0, 0, 0, 0, FILLED, green, green, 0x21, 1, black, words.as_ptr() as u32, 0, 0, 0, menu]);
}

/// Opens the list of the chosen field, or the menu that was clicked, as a click on its item would (`display_hit_test_widgets`).
pub(super) unsafe fn open_the_list() {
    let clicked = || (CLICKED.swap(0, Relaxed) != 0).then(|| at_the_mouse(|item| read_i16(item + guio::POPUP_AREA_INDEX) != -1)).flatten();
    let Some(item) = OPENS.swap(0, Relaxed).checked_sub(1).map(|k| k as i16).or_else(clicked) else { return };
    let display = current_human_display();
    let popup = read_i16(display_item_at(display, item) + guio::POPUP_AREA_INDEX);
    if popup != -1 {
        display_method(DISPLAY_OPEN_POPUP, display_area_at(display, popup));
        write_u32(display + display_list::INPUT_MODE, 1);
        write_i16(display + display_list::OPEN_POPUP_AREA, popup);
        write_u32(G_MOUSE_LEFT_BUTTON_DOWN, 0);
    }
}

/// Puts what was typed in the draft; false when it is no value of the field, which stays chosen and says what it takes.
unsafe fn take() -> bool {
    let typing = TYPING.swap(0, Relaxed) != 0;
    let Some((cell, mut draft)) = session().filter(|_| typing).and_then(|s| Some((s.chosen?, s.draft))) else { return true };
    let words = from_game(LETTERS.as_ptr() as u32);
    if words == *BEFORE.lock().unwrap_or_else(|e| e.into_inner()) {
        return true;
    }
    match FIELDS[cell.field as usize].meant(whose(cell.who), &words) {
        Ok(value) => {
            change(&mut draft, cell.who, cell.field, value);
            with_session(|s| s.draft = draft);
            true
        }
        Err(why) => {
            with_session(|s| s.said = why);
            false
        }
    }
}

/// The field after another, of those that are typed. In a squad (`across`), Tab goes to the one beside it and Enter to the player below;
/// in a page both go down the column. At the end of a line or of a column comes the next one.
fn after(all: &[Drawn], from: Cell, key: u32, across: bool) -> Option<Cell> {
    let here = all.iter().find(|d| d.cell == from)?;
    let by_line = |d: &Drawn| (d.line, d.column);
    let by_column = |d: &Drawn| (d.column, d.line);
    let typed = all.iter().filter(|d| FIELDS[d.cell.field as usize].kind.typed());
    let next = match key {
        TAB if across => typed.filter(|d| by_line(d) > by_line(here)).min_by_key(|d| by_line(d)),
        TAB | ENTER | DOWN => typed.filter(|d| by_column(d) > by_column(here)).min_by_key(|d| by_column(d)),
        UP => typed.filter(|d| by_column(d) < by_column(here)).max_by_key(|d| by_column(d)),
        _ => None,
    };
    next.map(|d| d.cell)
}

/// The item a text was left for, when a click on it has an answer. The menu of a button opens after the screen is drawn again.
pub(super) unsafe fn under_the_mouse() -> Option<i16> {
    let other = at_the_mouse(|item| read_u32(item + display_item::ID) != 0);
    CLICKED.store(other.is_none() as u32, Relaxed);
    other
}

/// The item the mouse is on, of some that a click may be on, as the game looks for it: the free ones, then the ones of the areas.
unsafe fn at_the_mouse(is_one: impl Fn(u32) -> bool) -> Option<i16> {
    let display = current_human_display();
    let answers = |k: i16| {
        let item = display_item_at(display, k);
        read_u32(item + display_item::FLAGS) & 2 != 0 && is_one(item) && display_mouse_on(item)
    };
    let mut found = (0..read_i16(display + display_list::ITEM_ORDER_COUNT)).map(|b| read_i16(display + display_list::ITEM_ORDER + b as u32 * 2)).filter(|k| answers(*k)).last();
    for s in 0..read_i16(display + display_list::AREA_ORDER_COUNT) {
        let area = display_area_at(display, read_i16(display + display_list::AREA_ORDER + s as u32 * 2));
        if read_u32(area + area_fields::IS_OPEN) != 0 && read_i16(area + area_fields::OWNER_ITEM) == -1 {
            write_i16(area + display_area::WALK, read_i16(area + area_fields::FIRST_VISIBLE_ITEM));
            while let Some(k) = display_area_next_visible(display, area) {
                if answers(k) {
                    found = Some(k);
                }
            }
        }
    }
    found
}

// The answers.

/// The answer to an item of a player's screen or of a club's; `None`: it is for the screen.
pub(crate) unsafe fn answer(item: u32, on: Screen) -> Option<i32> {
    let editing = match on {
        Screen::Person(p) => !p.is_null() && editing_person(id_of(p)),
        Screen::Club(c) => !c.is_null() && editing_club(read_i32(c.addr())),
    };
    let ended = ENDED.swap(0, Relaxed);
    if let (true, Screen::Club(_)) = (editing && (item as i16 != -1 || ended != 0), on) {
        opt_editor_squad::keep_the_scroll();
    }
    if !editing {
        return if item as i16 == -1 { None } else { from_the_button(item, on) };
    }
    if ended != 0 {
        return Some(end_of_typing(ended, on));
    }
    let id = tel26_item_id(item as i16) as u32;
    if id == 0 {
        if left_alone() {
            typing(None);
            with_session(|s| s.chosen = None);
            return Some(-11);
        }
        open_the_list();
        return None;
    }
    if id == TYPED {
        // the mouse went to something else: it is what was clicked
        if !take() {
            return Some(-11);
        }
        with_session(|s| s.chosen = None);
        return Some(match under_the_mouse() {
            Some(other) if other != item as i16 => pass_on(other as u16 as u32, on),
            _ => -11,
        });
    }
    if !take() {
        return Some(-11); // what is wrong with it is told where it is
    }
    let value = tel26_item_value(item as i16) as u32;
    with_session(|s| {
        s.chosen = None;
        s.said.clear();
    });
    match id {
        CELL => {
            let cell = drawn().get(value as usize).map(|d| d.cell);
            with_session(|s| s.chosen = cell);
            write_u32(G_MOUSE_LEFT_BUTTON_DOWN, 0);
            Some(-11)
        }
        VALUE => {
            choose_value(value);
            Some(-11)
        }
        DO => {
            if let Screen::Person(p) = on {
                add_deed(&[id_of(p)], value);
            }
            Some(-11)
        }
        PAGE => {
            with_session(|s| s.everything = Some(value.saturating_sub(1)));
            Some(-11)
        }
        CANCEL | CONFIRM => Some(finish(id == CONFIRM)),
        _ => {
            if let Some(answer) = opt_editor_squad::answer(item, id, value) {
                return Some(answer);
            }
            let stays: &[u32] = match on {
                Screen::Person(_) => &[0x11, 0x12, 0x3c, 0x3d],
                Screen::Club(_) => &[2, 7, 8, 9, 0xc, 0xd, 0xe],
            };
            if stays.contains(&id) {
                return None;
            }
            leave()
        }
    }
}

/// Gives an item to the screen it is of, as a click on it.
unsafe fn pass_on(item: u32, on: Screen) -> i32 {
    match on {
        Screen::Person(_) => staff_screens_profile_input(item),
        Screen::Club(_) => club_screen_input(item),
    }
}

/// Goes to another screen: with something waiting it says so and stays.
unsafe fn leave() -> Option<i32> {
    if something_waits() {
        return Some(-11);
    }
    end();
    None
}

/// Whether something waits to be confirmed, which is told then. (The game settings, which open from the bar at the left, ask it too: other
/// screens open from them.)
pub(crate) unsafe fn something_waits() -> bool {
    let words = tr("Confirm or cancel what you changed before you leave this screen.", "Confirme ou cancele o que mudou antes de sair desta tela.");
    with_session(|s| {
        let waits = s.waiting() > 0;
        if waits {
            s.said = words.to_string();
        }
        waits
    }) == Some(true)
}

/// "Cancel" and "Confirm". From a player opened from the squad, "Back" goes to the squad with the draft as it is.
unsafe fn finish(confirmed: bool) -> i32 {
    let Some(s) = session() else { return -11 };
    if !confirmed && s.visiting.is_some() {
        with_session(|s| s.visiting = None);
        return -2;
    }
    end();
    if confirmed {
        apply(&s.draft, &s.deeds);
    }
    -11
}

unsafe fn end_of_typing(key: u32, on: Screen) -> i32 {
    let from = session().and_then(|s| s.chosen);
    if key == ESCAPE {
        typing(None);
        with_session(|s| {
            s.chosen = None;
            s.said.clear();
        });
    } else if take() {
        let across = matches!(on, Screen::Club(_));
        let next = from.and_then(|from| after(&drawn(), from, key, across));
        with_session(|s| {
            s.said.clear();
            s.chosen = next;
        });
        if let Some(cell) = next.filter(|cell| across && cell.who >= 0) {
            opt_editor_squad::bring_to_sight(drawn().iter().find(|d| d.cell == cell).map_or(0, |d| d.line));
        }
    }
    -11
}

/// One of the list of a field: its value, or a place of the player turned on or off, whose list stays open.
unsafe fn choose_value(n: u32) {
    let listed = *LISTED.lock().unwrap_or_else(|e| e.into_inner());
    let Some((cell, mut draft)) = listed.zip(session().map(|s| s.draft)) else { return };
    match FIELDS[cell.field as usize].kind {
        Kind::List(..) | Kind::Colour | Kind::Yes(_) => {
            // (as the list was drawn: with the draft, which some lists hang on)
            if let Some((value, _)) = with_the_draft(|| FIELDS[cell.field as usize].choices(whose(cell.who))).get(n as usize) {
                change(&mut draft, cell.who, cell.field, *value);
            }
        }
        _ => {
            turn_place(&mut draft, cell.who, n);
            with_session(|s| s.chosen = Some(cell));
        }
    }
    with_session(|s| s.draft = draft);
}

/// What may be done to several at once: the deeds, then the condition and the morale, which are fields.
pub(super) const FIT: u32 = DEEDS.len() as u32;
pub(super) const GLAD: u32 = FIT + 1;

pub(super) unsafe fn deed_words(n: u32) -> &'static str {
    match n {
        FIT => tr("Condition at 100%", "Condição em 100%"),
        GLAD => tr("Morale at its best", "Moral no máximo"),
        _ => DEEDS[n as usize].words(false),
    }
}

/// Whether there is anything of it to do to a player.
pub(super) unsafe fn deed_applies(n: u32, p: Staff) -> bool {
    match n {
        FIT | GLAD if !plays(p) => false,
        FIT => FIELDS[field("condition") as usize].now(p) < if exe::injury_get_player_injury_status(read_usize(G_INJURY), p) == 0 { 100 } else { 90 }, // (the game's most for who is recovering)
        GLAD => FIELDS[field("morale") as usize].now(p) < 18,
        _ => DEEDS[n as usize].applies(p),
    }
}

/// Puts one in the draft for some players; one that is there already goes.
pub(super) unsafe fn add_deed(who: &[i32], n: u32) {
    let Some(s) = session() else { return };
    let (mut draft, mut deeds) = (s.draft, s.deeds);
    let there = who.iter().all(|id| n < FIT && deeds.contains(&(*id, DEEDS[n as usize])));
    for id in who {
        let p = staff_at(*id as i32);
        match n {
            FIT => change(&mut draft, *id, field("condition"), 100),
            GLAD => change(&mut draft, *id, field("morale"), 20),
            _ => {
                deeds.retain(|d| *d != (*id, DEEDS[n as usize]));
                if !there && DEEDS[n as usize].applies(p) {
                    deeds.push((*id, DEEDS[n as usize]));
                }
            }
        }
    }
    with_session(|s| (s.draft, s.deeds) = (draft, deeds));
}

/// The entries of the button, out of the edition.
unsafe fn from_the_button(item: u32, on: Screen) -> Option<i32> {
    let (id, value) = (tel26_item_id(item as i16) as u32, tel26_item_value(item as i16) as u32);
    if ![BEGIN, DO, UNDO, HISTORY, MOVE, BRING].contains(&id) || !on_screen(on) {
        return None;
    }
    let who: Vec<i32> = match on {
        Screen::Person(p) => vec![id_of(p)],
        Screen::Club(c) => {
            opt_editor_squad::keep_the_scroll();
            squad_of(c).into_iter().map(|p| id_of(p)).collect()
        }
    };
    match id {
        BEGIN => {
            begin(match on {
                Screen::Person(p) => Session { person: Some(id_of(p)), everything: value.checked_sub(1), ..Session::default() },
                Screen::Club(c) => Session { club: Some(read_i32(c.addr())), everything: Some(opt_editor_club::page_for(value == 1)), ..Session::default() },
            });
            if let Screen::Club(_) = on {
                opt_editor_squad::begins();
            }
        }
        DO => {
            // at once, as a "Confirm" of it alone
            begin(Session::default());
            add_deed(&who, value);
            let s = session().unwrap_or_default();
            end();
            apply(&s.draft, &s.deeds);
        }
        MOVE | BRING => {
            match on {
                Screen::Club(c) => opt_editor_move::open(Vec::new(), Some(c), opt_editor_move::MOVES[0]),
                Screen::Person(_) => opt_editor_move::open(who, None, opt_editor_move::MOVES[value.min((opt_editor_move::MOVES.len() - 1) as u32) as usize]),
            }
            return Some(-4);
        }
        _ => {
            open_history(if id == UNDO { undo_the_last() } else { String::new() });
            return Some(-4);
        }
    }
    Some(-11)
}

/// Whether the button is on a screen, and may be used.
unsafe fn on_screen(on: Screen) -> bool {
    self::on() && may_edit() && match on {
        Screen::Person(p) => is_editable(p),
        Screen::Club(c) => !squad_of(c).is_empty() || exe::database_is_national_team(c) == 0,
    }
}

// The button and what is around the fields.

/// "Edit" at the top of a screen, with its menu, in the colours of the screen's own button.
unsafe fn edit_button(at: [i32; 4], colour: u32, ink: u32, on: Screen) {
    if !self::on() {
        return;
    }
    let words = tr("Edit", "Editar");
    if !on_screen(on) {
        let there = matches!(on, Screen::Club(_)) || matches!(on, Screen::Person(p) if is_editable(p));
        if there {
            Place::On(at).item(1, BUTTON, colour, 0x2c, 1, ink, bytes(words).as_ptr() as u32, 0, 0, 0); // greyed: a match is going on
        }
        return;
    }
    let [x1, y1, x2, y2] = at.map(|n| n as u32);
    let menu = menu_of(tel26_add_button([x1, y1, x2, y2, BUTTON, colour, CENTRE, 1, ink, bytes(words).as_ptr() as u32, 0, 0]), true);
    let (this, who): (bool, Vec<Staff>) = match on {
        Screen::Person(p) => (get_screen_param(1) as u8 != 5, vec![p]),
        Screen::Club(c) => (matches!((get_screen_param(4), exe::database_is_national_team(c)), (1, _) | (5, 0)), squad_of(c)),
    };
    entry_or_grey(menu, tr("Edit this screen", "Editar esta tela"), this, BEGIN, 0);
    match on {
        Screen::Person(_) => _ = entry(menu, tr("All his data", "Todos os dados"), false, BEGIN, 1),
        Screen::Club(c) => entry_or_grey(menu, tr("All the club's data", "Todos os dados do clube"), exe::database_is_national_team(c) == 0, BEGIN, 1),
    }
    separator(menu);
    if !matches!(on, Screen::Person(p) if !plays(p)) {
        let all = if matches!(on, Screen::Club(_)) { tr(" (everybody)", " (todos)") } else { "" };
        for n in [0, 1, FIT, GLAD, 2] {
            entry_or_grey(menu, &format!("{}{all}", deed_words(n)), who.iter().any(|p| deed_applies(n, *p)), DO, n as u32);
        }
    }
    match on {
        Screen::Person(p) => {
            let n = if is_frozen(id_of(p)) { 4 } else { 3 };
            entry(menu, deed_words(n), false, DO, n as u32);
            separator(menu);
            entry(menu, tr("Move to another club...", "Mudar de clube..."), false, MOVE, 0);
            if plays(p) {
                let back = opt_editor_move::moves(p, opt_editor_move::MOVES[2]);
                if back {
                    entry(menu, tr("End the loan", "Encerrar o empréstimo"), false, MOVE, 2);
                } else {
                    entry_or_grey(menu, tr("Loan out...", "Emprestar..."), opt_editor_move::moves(p, opt_editor_move::MOVES[1]), MOVE, 1);
                }
            }
            entry_or_grey(menu, tr("Renew the contract...", "Renovar o contrato..."), !terms_of(p).is_null(), BEGIN, 4);
            entry_or_grey(menu, tr("Release", "Rescindir o contrato"), opt_editor_move::moves(p, opt_editor_move::MOVES[3]), MOVE, 3);
            if DEEDS[7].applies(p) {
                entry(menu, deed_words(7), false, DO, 7);
            }
        }
        Screen::Club(c) => entry_or_grey(menu, tr("Bring a player...", "Trazer jogador..."), exe::database_is_national_team(c) == 0, BRING, 0),
    }
    separator(menu);
    let (last, words) = (to_undo(), tr("Undo the last edit", "Desfazer a última edição"));
    entry_or_grey(menu, &last.as_ref().map_or(words.to_string(), |who| format!("{words} ({who})")), last.is_some(), UNDO, 0);
    entry_or_grey(menu, tr("Edit history", "Histórico das edições"), !history().is_empty(), HISTORY, 0);
}

/// The one of a player's screen, left of "Action", and the one of a club's, left of "Print".
pub(crate) unsafe fn profile_button(p: Staff, colour: u32, ink: u32) {
    if is_editable(p) {
        edit_button([0x228, 4, 0x291, 0x18], colour, ink, Screen::Person(p));
    }
}

/// (in the ink of "Print")
pub(crate) unsafe fn club_button(c: Club, colour: u32) {
    if exe::is_current_manager_being_created() == 0 {
        let black = job_colour(G_GUI_COLOUR_BLACK);
        let ink = if colour as u16 as u32 == black { job_colour(G_GUI_COLOUR_PALE_GREY) } else { black };
        edit_button([0x27a, 0xf, 0x2c3, 0x23], colour, ink, Screen::Club(c));
    }
}

/// In its place while the screen is in edition.
unsafe fn sign(at: [i32; 4], words: &str) {
    text(at, BUTTON, rgb(170, 0, 0), CENTRE, font_for(words, at, 1, 1), rgb(255, 255, 255), words);
}

pub(crate) unsafe fn club_sign() {
    sign([0x27a, 0xf, 0x2c3, 0x23], tr("EDITING", "EDITANDO"));
}

/// What a line of help says: what was wrong, what the chosen field takes, or how to go on; and what waits for "Confirm".
pub(super) unsafe fn help(s: &Session, idle: &str) -> [(String, u32); 2] {
    HELPED.store(1, Relaxed);
    let (yellow, pale, red, green) = (job_colour(G_GUI_COLOUR_YELLOW), job_colour(G_GUI_COLOUR_PALE_GREY), rgb(255, 120, 60), rgb(60, 230, 60));
    let first = if !s.said.is_empty() {
        (s.said.clone(), red)
    } else if let Some(cell) = s.chosen.filter(|c| FIELDS[c.field as usize].kind.typed()) {
        let f = &FIELDS[cell.field as usize];
        let was = s.change_of(cell.who, cell.field).map(|c| format!("{} {}", tr("was", "era"), c.was));
        let of = (s.club.is_some() && s.visiting.is_none() && cell.who >= 0).then(|| called(whose(cell.who)));
        let more: Vec<String> = of.into_iter().chain(was).collect();
        // (the end is what does not fit)
        (format!("{}: {}{}", f.name(false), f.takes(), if more.is_empty() { String::new() } else { format!(" ({})", more.join(", ")) }), yellow)
    } else {
        (idle.to_string(), pale)
    };
    let waiting = match s.waiting() {
        0 => (tr("Nothing changed yet.", "Nada mudou ainda.").to_string(), pale),
        1 => (tr("1 change. Press Confirm to apply it.", "1 mudança. Vale com Confirmar.").to_string(), green),
        n => (format!("{n} {}", tr("changes. Press Confirm to apply them.", "mudanças. Valem com Confirmar.")), green),
    };
    [first, waiting]
}

/// Whether the screen being drawn has a line of help.
static HELPED: AtomicU32 = AtomicU32::new(0);

/// At the end of a screen in edition. A page of the game's own, with nothing to edit, has no line of help: what there is to tell goes over
/// the buttons at the foot.
pub(crate) unsafe fn told() {
    let said = session().map_or(String::new(), |s| s.said);
    if HELPED.swap(0, Relaxed) == 0 && !said.is_empty() {
        let at = [0x64, 0x20c, 0x316, 0x222];
        text(at, BUTTON, rgb(110, 0, 0), CENTRE, font_for(&said, at, 1, 2), rgb(255, 255, 255), &said);
    }
}

/// The two buttons at the foot. They go before what the screen shows: it has room for so many items, and the last ones of a great squad
/// may not fit.
pub(crate) unsafe fn foot() {
    let (visiting, waiting) = session().map_or((false, 0), |s| (s.visiting.is_some(), s.waiting()));
    let back = if visiting { tr("Back to the squad", "Voltar ao elenco") } else { tr("Cancel", "Cancelar") };
    foot_buttons([back, tr("Confirm", "Confirmar")], [CANCEL, CONFIRM]);
    if waiting > 0 {
        // there is something to confirm: in green
        button([0x26c, 0x22b, 0x316, 0x24e], BUTTON, rgb(0, 100, 0), 3, job_colour(G_GUI_COLOUR_YELLOW), tr("Confirm", "Confirmar"), CONFIRM, 0);
    }
}

// A player's screen in edition.

/// An entry of a menu that turns to a page.
pub(super) unsafe fn page_entry(menu: u32, words: &str, on: bool, page: u32) {
    entry(menu, words, on, PAGE, page as u32 + 1);
}

/// The page of those with everything that is on it, when it is one of them.
pub(crate) fn everything() -> Option<u32> {
    session().and_then(|s| s.everything)
}

/// The top of it: the sign, in the place of the button and of "Action".
pub(crate) unsafe fn profile_sign() {
    no_fields();
    let words = if everything().is_some() { tr("ALL DATA", "TODOS OS DADOS") } else { tr("EDITING", "EDITANDO") };
    sign([0x294, 4, 0x311, 0x18], words);
}

/// The names of the pages, in the place of the screen's own (`items`: the game's records of them).
pub(crate) unsafe fn page_bar(items: u32, page: u32, y: &mut i32, bottom: &mut i32) {
    let names = [tr("Attributes", "Atributos"), tr("Ability", "Capacidade"), tr("Person", "Pessoa"), tr("Contract", "Contrato"), tr("Condition", "Situação")];
    for (k, name) in names.into_iter().enumerate() {
        let at = items + ((k * (PROFILE_TAB_ITEM as usize)) as u32);
        copy_text((at + gui_blocks_button::TEXT) as *mut u8, bytes(name).as_ptr());
        write_u32(at + gui_blocks_button::GROUP, PAGE);
        write_u32(at + gui_blocks_button::ID, k as u32 + 1);
    }
    exe::menubar_build(4, 0);
    exe::gui_add_tab_bar(items, names.len() as u32, page as i32 + 1, y, bottom, 1);
}

/// Whether the page of the attributes is about who works without playing: he has no other, or that is the view that was chosen.
unsafe fn at_work(p: Staff) -> bool {
    !p.non_player().is_null() && (!plays(p) || get_screen_param(4) as u8 == 1)
}

/// The lines of who somebody is and of where he plays open the pages with that. (The button with the views, of who has more than one, is
/// at the left of the first.)
pub(crate) unsafe fn who_he_is(p: Staff, top: i32, foot: i32) {
    let views = plays(p) && !p.non_player().is_null() || exe::scout_manager_find_club_search_entry(read_usize(G_SCOUT_MANAGER), p) != 0;
    goes_to(2, [if views { 0x86 } else { 0x6e }, top, 0x30c, top + 0x1e]);
    goes_to(1, [0x6e, foot + 5, 0x30c, foot + 0x23]);
}

/// Over a line of the screen that is edited in a page of those with everything.
unsafe fn goes_to(page: u32, at: [i32; 4]) {
    let area = tel26_add_area(current_human_display(), [at[0] as u32, at[1] as u32, at[2] as u32, at[3] as u32, 1, 0, 1, 0, 1, 0, u32::MAX]);
    Place::In(area, 0, 0).item(2, BARE | FRAME, 0, CENTRE, 1, 0, bytes("").as_ptr() as u32, 0, PAGE, page as u32 + 1);
}

/// What is between the names of the pages and the foot, with the draft in the game.
pub(crate) unsafe fn profile_page(p: Staff, tab: i32, y: i32, bottom: i32) {
    let Some(s) = session() else { return };
    match s.everything {
        Some(page) => pages(&s, p, page, y, bottom),
        None if tab == 1 && at_work(p) => {
            let height = exe::font_get_height(2) * 5;
            working(&s, p, y);
            let more = tr("Click the line with his birth date to change it or his country, and his job for his ability and character.", "O nascimento e o país abrem com um clique na linha deles; o cargo abre a capacidade e a personalidade.");
            panel(&s, bottom - height, bottom, tr("Click a field to change it: Enter or Tab goes to the next one.", "Clique num campo para mudar: Enter ou Tab vai para o seguinte."), &if works_for_a_club(p) { vec![more, held()] } else { vec![more] });
        }
        None if tab == 1 => {
            let height = exe::font_get_height(2) * 7;
            attributes(&s, p, y, bottom - height - 5);
            let idle = tr("Click a number and type another: Enter or Tab goes to the next one.", "Clique num número e digite outro: Enter ou Tab vai para o seguinte.");
            let more = tr("Click the line with his birth date to change it or his country. The other tabs can be edited too.", "O nascimento e o país abrem com um clique na linha deles, e as outras abas também estão em edição.");
            panel(&s, bottom - height, bottom, idle, &[more, tr("Click his position for his ability, his character and everything that no screen shows.", "Um clique na posição abre a capacidade, a personalidade e tudo o que nenhuma tela mostra.")]);
        }
        None => pages(&s, p, if tab == 3 { 3 } else { 4 }, y, bottom),
    }
}

/// The lines of help at the foot of a page.
pub(super) unsafe fn panel(s: &Session, top: i32, bottom: i32, idle: &str, more: &[&str]) {
    text([0x6e, top, 0x30c, bottom], FILLED, rgb(24, 32, 24), AT_LEFT, 1, 0, "");
    let [first, waiting] = help(s, idle);
    let pale = job_colour(G_GUI_COLOUR_PALE_GREY);
    let mut lines = vec![first];
    lines.extend(more.iter().map(|words| (words.to_string(), pale)));
    lines.push(waiting);
    let height = (bottom - top) / lines.len() as i32;
    for (n, (words, ink)) in lines.into_iter().enumerate() {
        let at = [0x76, top + height * n as i32, 0x304, top + height * (n as i32 + 1)];
        text(at, BARE, 0, AT_LEFT, font_for(&words, at, 1, 2), ink, &words);
    }
}

/// The attributes of who works without playing, by their names, and how his teams play, as the game has them (`profile_tab_non_player`);
/// for a chairman, what the game tells of one.
unsafe fn working(s: &Session, p: Staff, top: i32) {
    let chairman = p.job_for_club() == 1;
    let mut all = crafts(chairman);
    if !chairman {
        all.push((FIELDS[field("coaching_style") as usize].name(false), field("coaching_style")));
    }
    let y = table(s, p, all, &[3, 2, 3, 2], top);
    let play = ["formation", "style", "pressing", "offside", "man_marking"].map(|key| (FIELDS[field(key) as usize].name(false), field(key)));
    table(s, p, play.into(), &[3, 7], y + 5);
}

/// His attributes, or those of a chairman, by their names.
unsafe fn crafts(chairman: bool) -> Vec<(String, u32)> {
    let keys: &[&str] = if chairman { &CHAIRMAN } else { &CRAFTS };
    let mut all: Vec<(String, u32)> = keys.iter().map(|key| (FIELDS[field(key) as usize].name(false), field(key))).collect();
    all.sort_by_key(|(name, _)| plain(name));
    all
}
const CRAFTS: [&str; 12] = ["adaptability", "coaching_goalkeepers", "coaching", "determination", "judging_ability", "judging_potential", "discipline", "man_management", "motivating", "physiotherapy",
    "tactical_knowledge", "youngsters"];
const CHAIRMAN: [&str; 7] = ["business", "discipline", "interference", "man_management", "patience", "resources", "ambition"];

/// Names and fields in pairs of columns, as high as they need; where it ends.
unsafe fn table(s: &Session, p: Staff, all: Vec<(String, u32)>, weights: &'static [u8], top: i32) -> i32 {
    let rows = all.len().div_ceil(weights.len() / 2);
    let bottom = top + exe::font_get_height(2) * rows as i32;
    let area = tel26_add_area(current_human_display(), [0x6e, top as u32, 0x30c, bottom as u32, weights.len() as u32, weights.as_ptr() as u32, rows as u32, 0, 1, 0, u32::MAX]);
    let whole: i32 = weights.iter().map(|w| *w as i32).sum();
    for (n, (name, k)) in all.into_iter().enumerate() {
        let (column, row) = (2 * (n / rows), (n % rows) as i32);
        staff_tab_cell(area, column as u32, row, 2, 0, 1, 2, G_GUI_COLOUR_PALE_GREY, bytes(&format!("  {name}")).as_ptr() as u32);
        cell(s, Place::In(area, column as i32 + 1, row), p, k, [row, column as i32], (0x30c - 0x6e) * weights[column + 1] as i32 / whole);
    }
    bottom
}

/// What there is to know of the staff of the clubs.
unsafe fn held() -> &'static str {
    tr("What you change in his work stays frozen: otherwise the game evens out the staff of the clubs every day.", "O que você mudar no trabalho dele fica congelado: sem isso o jogo nivela a comissão todos os dias.")
}

/// The table of the attributes as the game has it (`profile_tab_player_attributes`), each a field.
unsafe fn attributes(s: &Session, p: Staff, top: i32, bottom: i32) {
    const WEIGHTS: [u8; 6] = [3, 2, 3, 2, 3, 2];
    let rows = staff_tab_rows(top, bottom, 2);
    let area = tel26_add_area(current_human_display(), [0x6e, top as u32, 0x30c, bottom as u32, 6, WEIGHTS.as_ptr() as u32, rows as u32, 0, 1, 0, u32::MAX]);
    // in the order of the game: by their names, and then the rest
    for n in 1..=31u32 {
        exe::database_get_player_attribute_name(n, profile_row(n as u32 - 1), 100, 0);
        write_u8(profile_row(n as u32 - 1) + PROFILE_ROW_VALUE, n as u8);
    }
    exe::crt_qsort(PROFILE_TABLE, 0x1f, PROFILE_ROW as u32, PROFILE_ROW_COMPARER);
    let of_number = |n: u8| FIELDS.iter().position(|f| matches!(f.kind, Kind::Rating(of) if of == n as u32)).unwrap_or(0);
    let mut all: Vec<(String, u32)> = (0..31).map(|k| (from_game(profile_row(k)), of_number(read_u8(profile_row(k) + PROFILE_ROW_VALUE)))).map(|x| (x.0, x.1 as u32)).collect();
    all.extend(["foot", "morale", "condition"].map(|key| (FIELDS[field(key) as usize].name(false), field(key))));
    let (each, wide) = (all.len().div_ceil(3), (0x30c - 0x6e) * 2 / 15);
    for (n, (name, k)) in all.into_iter().enumerate() {
        let (column, row) = (2 * (n / each) as u32, (n % each) as i32);
        staff_tab_cell(area, column, row, 2, 0, 1, 2, G_GUI_COLOUR_PALE_GREY, bytes(&format!("  {name}")).as_ptr() as u32);
        cell(s, Place::In(area, column as i32 + 1, row), p, k, [row, column as i32], wide);
    }
}

/// A part of a page: its column, its title and its fields.
pub(super) type Part = (u32, [&'static str; 2], &'static [&'static str]);

/// The pages with everything: how wide each column is and its fields are, and the parts.
pub(super) type Page = (&'static [(i32, i32)], &'static [Part]);
const THREE: &[(i32, i32)] = &[(222, 78); 3];
const TWO: &[(i32, i32)] = &[(335, 150); 2];

const PERSON: Page = (&[(335, 180); 2], &[
    (0, ["Person", "Pessoa"], &["first_name", "second_name", "common_name", "born", "nation", "second_nation"]),
    (0, ["National team", "Seleção"], &["caps", "goals"]),
    (1, ["Likes and dislikes", "Preferências"], &["liked_club", "liked_club_2", "liked_club_3", "disliked_club", "disliked_club_2", "disliked_club_3", "liked_person", "liked_person_2", "liked_person_3",
        "disliked_person", "disliked_person_2", "disliked_person_3"]),
]);

/// Those of who works without playing.
static AT_WORK: [Page; 5] = [
    (&[(262, 78), (408, 230)], &[(0, ["", ""], &[]), (1, ["How his teams play", "Como jogam os times dele"], &["formation", "style", "pressing", "offside", "man_marking", "attacking", "directness", "free_roles"])]),
    (THREE, &[
        (0, ["Ability and reputation", "Capacidade e reputação"], &["work_ability", "work_potential", "work_home_reputation", "work_reputation", "work_world_reputation"]),
        (1, ["Character", "Personalidade"], &["adaptability", "ambition", "determination", "loyalty", "pressure", "professionalism", "sportsmanship", "temperament"]),
        (2, CHAIR, &["business", "interference", "patience", "resources"]),
    ]),
    PERSON,
    (TWO, &[(0, ["Contract", "Contrato"], &["wage", "expires"])]),
    (TWO, &[]),
];
/// A part for a chairman alone.
const CHAIR: [&str; 2] = ["As a chairman", "Como presidente"];

/// Those of a player.
static PAGES: [Page; 5] = [
    (THREE, &[(0, ["", ""], &[]), (2, ["Feet", "Pés"], &["left_foot", "right_foot", "foot"])]),
    (THREE, &[
        (0, ["Ability and reputation", "Capacidade e reputação"], &["ability", "potential", "home_reputation", "reputation", "world_reputation"]),
        (0, ["Hidden", "Ocultos"], &["consistency", "big_matches", "dirtiness", "injury_proneness", "natural_fitness", "versatility", "corners", "penalties", "one_on_ones"]),
        (1, ["Character", "Personalidade"], &["adaptability", "ambition", "loyalty", "pressure", "professionalism", "sportsmanship", "temperament"]),
        (2, ["Positions and sides", "Posições e lados"], &["goalkeeper", "sweeper", "defender", "defensive_midfielder", "midfielder", "attacking_midfielder", "attacker", "wing_back", "free_role", "right_side", "left_side", "central"]),
    ]),
    PERSON,
    (TWO, &[
        (0, ["Contract", "Contrato"], &["wage", "expires", "squad_status", "number", "listed"]),
        (1, ["Clauses and bonuses", "Cláusulas e prêmios"], &["clause", "release_fee", "goal_bonus", "assist_bonus", "clean_sheet_bonus"]),
    ]),
    (TWO, &[(0, ["Condition", "Condição"], &["condition", "morale"]), (1, ["Transfer", "Transferência"], &["listed"])]),
];

/// The height of a line of a page.
pub(super) const LINE: i32 = 21;

/// Where a column of a page begins.
fn left_of(columns: &[(i32, i32)], column: u32) -> i32 {
    0x6e + columns[..column as usize].iter().map(|(width, _)| width).sum::<i32>()
}

/// A field with its name in the next line of a column; `lines` has how many each column has.
unsafe fn put(s: &Session, p: Staff, columns: &[(i32, i32)], column: u32, [name, top]: [(&str, i32); 2], k: u32, lines: &mut [i32]) {
    let ((name, _), (_, top), (width, wide), x) = (name, top, columns[column as usize], left_of(columns, column));
    let y = top + LINE * lines[column as usize];
    let label = [x + 8, y, x + width - wide - 6, y + LINE - 3];
    text(label, BARE, 0, AT_LEFT, font_for(name, label, 1, 2), job_colour(G_GUI_COLOUR_PALE_GREY), name);
    cell(s, Place::On([x + width - wide - 4, y, x + width - 4, y + LINE - 3]), p, k, [lines[column as usize], column as i32], wide);
    lines[column as usize] += 1;
}

/// The parts of a page, each under its title, after the lines its column has already.
pub(super) unsafe fn lay(s: &Session, p: Staff, (columns, parts): Page, top: i32, lines: &mut [i32]) {
    for (column, title, keys) in parts.iter().filter(|part| !part.2.is_empty() && (part.1 != CHAIR || p.job_for_club() == 1)) {
        if lines[*column as usize] > 0 {
            lines[*column as usize] += 1;
        }
        let (x, y) = (left_of(columns, *column), top + LINE * lines[*column as usize]);
        let (at, words) = ([x + 4, y, x + columns[*column as usize].0 - 4, y + LINE - 3], tr(title[0], title[1]));
        text(at, BARE, 0, AT_LEFT, font_for(words, at, 1, 2), job_colour(G_GUI_COLOUR_ORANGE), words);
        lines[*column as usize] += 1;
        for key in keys.iter() {
            put(s, p, columns, *column, [(&FIELDS[field(key) as usize].name(false), 0), ("", top)], field(key), lines);
        }
    }
}

unsafe fn pages(s: &Session, p: Staff, page: u32, top: i32, bottom: i32) {
    let page = page.min((PAGES.len() - 1) as u32);
    let at_work = at_work(p);
    let (columns, parts) = if at_work { AT_WORK[page as usize] } else { PAGES[page as usize] };
    let foot = bottom - 0x2a;
    let pale = job_colour(G_GUI_COLOUR_PALE_GREY);
    text([0x6e, top, 0x30c, foot - 4], FILLED, rgb(38, 52, 22), AT_LEFT, 1, pale, "");
    let mut lines = vec![0; columns.len()];
    let mut own = |column: u32, name: &str, k: u32| put(s, p, columns, column, [(name, 0), ("", top + 6)], k, &mut lines);
    if page == 0 && at_work {
        crafts(false).iter().chain([(FIELDS[field("coaching_style") as usize].name(false), field("coaching_style"))].iter()).for_each(|(name, k)| own(0, name, *k));
    } else if page == 0 {
        // the attributes of the game's own screen, by their names
        let mut all: Vec<(String, u32)> = (0..FIELDS.len()).filter(|k| matches!(FIELDS[*k].kind, Kind::Rating(_))).map(|k| (FIELDS[k].name(false), k)).map(|x| (x.0, x.1 as u32)).collect();
        all.sort_by_key(|(name, _)| plain(name));
        for (n, (name, k)) in all.iter().enumerate() {
            own((n / 13).min(2) as u32, name, *k);
        }
    }
    lay(s, p, (columns, parts), top + 6, &mut lines);
    if page == 4 {
        happenings(s, p, top + 6 + LINE * 5);
    }
    let idle = tr("Click a field to change it: Enter or Tab goes to the next one.", "Clique num campo para mudar: Enter ou Tab vai para o seguinte.");
    let more: &[&str] = match page {
        0 | 1 if at_work && works_for_a_club(p) => &[held()],
        0 | 1 if at_work => &[],
        1 => &[tr("The attributes go up and down with the current ability, as in the game.", "Os atributos sobem e descem com a capacidade atual, como no jogo.")],
        3 if terms_of(p).is_null() => &[tr("He has no contract in the game: managers and directors never do.", "Ele não tem contrato no jogo: técnicos e dirigentes nunca têm.")],
        _ => &[],
    };
    panel(s, foot, bottom, idle, more);
}

/// What happens to him, each with what the editor can do about it: the injury, the bans, how unhappy he is and the frozen attributes.
unsafe fn happenings(s: &Session, p: Staff, top: i32) {
    let injuries = read_usize(G_INJURY);
    let none = || tr("None", "Nenhuma").to_string();
    let injury = if exe::injury_get_player_injury_status(injuries, p) == 0 {
        none()
    } else {
        let what = said_by(|out| _ = exe::injury_describe_player_injury(injuries, p, out, 200, 0));
        let days = said_by(|out| _ = exe::injury_format_days_out(injuries, p, out, 200, 1, 1));
        format!("{what}, {days}")
    };
    let mut bans: Vec<String> = Vec::new();
    if Deed::Unban.applies(p) {
        let discipline = read_usize(G_DISCIPLINE);
        for k in (0..4u32).chain(central_discipline::own_sets()) {
            let words = said_by(|out| _ = exe::discipline_get_slot_text(discipline, p, k, out, 200));
            if !words.is_empty() && !bans.contains(&words) {
                bans.push(words);
            }
        }
    }
    let frozen = is_frozen(id_of(p));
    let rows = [
        (tr("Injury", "Lesão"), injury, 0),
        (tr("Bans", "Suspensões"), if bans.is_empty() { none() } else { bans.join(", ") }, 1),
        (tr("Unhappiness", "Insatisfação"), if Deed::Content.applies(p) { tr("Yes", "Há").to_string() } else { none() }, 2),
        (tr("Attributes", "Atributos"), tr(if frozen { "Frozen" } else { "They change with time" }, if frozen { "Congelados" } else { "Mudam com o tempo" }).to_string(), if frozen { 4 } else { 3 }),
    ];
    let (pale, yellow, grey) = (job_colour(G_GUI_COLOUR_PALE_GREY), job_colour(G_GUI_COLOUR_YELLOW), job_colour(G_GUI_COLOUR_GREY));
    for (n, (label, now, deed)) in rows.into_iter().filter(|(.., deed)| plays(p) || *deed > 2).enumerate() {
        let y = top + (LINE + 5) * n as i32;
        let at = [[0x76, y, 0xdc, y + LINE], [0xe0, y, 0x240, y + LINE], [0x244, y, 0x308, y + LINE]];
        text(at[0], BARE, 0, AT_LEFT, font_for(label, at[0], 1, 2), pale, label);
        text(at[1], BARE, 0, AT_LEFT, font_for(&now, at[1], 1, 2), yellow, &now);
        let there = s.deeds.contains(&(id_of(p), DEEDS[deed]));
        let words = deed_words(deed as u32);
        if there {
            button(at[2], BUTTON | FRAME, rgb(0, 90, 0), font_for(words, at[2], 1, 1), rgb(60, 230, 60), words, DO, deed as u32);
        } else if DEEDS[deed].applies(p) {
            button(at[2], BUTTON, grey, font_for(words, at[2], 1, 1), pale, words, DO, deed as u32);
        }
    }
}

// What was edited in the career.

/// What the last undoing said, and the page.
static TOLD: Mutex<String> = Mutex::new(String::new());
static TURN: AtomicU32 = AtomicU32::new(0);
const LINES: u32 = 18;

unsafe fn open_history(told: String) {
    if exe::screenmanager_open_screen(SCREEN_MANAGER, build_history as *const () as u32, answer_history as *const () as u32, 1, 0u32, 0) != 0 {
        *TOLD.lock().unwrap_or_else(|e| e.into_inner()) = told;
        TURN.store(0, Relaxed);
    }
}

/// The most lines of an entry; one with more ends by how many they are.
const OF_ONE: u32 = 4;

/// A line for each thing that was edited, the last first: the day, who and what, and whether it was undone.
unsafe fn edited() -> Vec<([String; 3], bool)> {
    let mut lines = Vec::new();
    for entry in history().iter().rev() {
        let undone = !entry.get("undone").is_null();
        let mut said: Vec<String> = entry.get("said").arr().iter().map(|words| words.str().unwrap_or_default().to_string()).collect();
        if said.len() > (OF_ONE as usize) {
            let more = said.len() - ((OF_ONE - 1) as usize);
            said.truncate((OF_ONE - 1) as usize);
            said.push(format!("{} {more}{}", tr("and", "e mais"), tr(" more", "")));
        }
        for (n, said) in said.into_iter().enumerate() {
            let first = |words: String| if n == 0 { words } else { String::new() };
            lines.push(([first(day_said(entry)), first(entry.get("name").str().unwrap_or_default().to_string()), said], undone));
        }
    }
    lines
}

unsafe extern "C" fn build_history() {
    let (grey, pale, yellow) = (rgb(130, 130, 130), job_colour(G_GUI_COLOUR_PALE_GREY), job_colour(G_GUI_COLOUR_YELLOW));
    crate::rng::put_back(|| exe::background_set_random_picture());
    exe::screenmanager_add_screen_title(SCREEN_MANAGER, rgb(0, 0, 90), yellow, bytes(tr("Edit history", "Histórico das edições")).as_ptr() as u32);
    exe::menubar_build(4, 0);
    text([0x64, 0x4c, 0x316, 0x226], BUTTON, rgb(30, 34, 44), AT_LEFT, 1, pale, "");
    let all = edited();
    let last = all.len().saturating_sub(1) / (LINES as usize);
    let page = (TURN.load(Relaxed) as u32).min(last as u32);
    if last > 0 {
        exe::gui_add_page_buttons(0x304, 0x206, page as u32 + 1, last as u32 + 1, ARROWS, ARROWS + 1, ARROWS + 2, ARROWS + 3);
    }
    let columns = [[0x6e, 0xfa], [0xfa, 0x18a], [0x18a, 0x30c]];
    for (words, [x1, x2]) in [tr("Day", "Dia"), tr("Who", "Quem"), tr("What changed", "O que mudou")].into_iter().zip(columns) {
        let at = [x1 + 4, 0x54, x2, 0x68];
        text(at, BARE, 0, AT_LEFT, font_for(words, at, 1, 2), job_colour(G_GUI_COLOUR_ORANGE), words);
    }
    for (n, (words, undone)) in all.iter().skip((page * LINES) as usize).take(LINES as usize).enumerate() {
        let y = 0x6c + 0x16 * n as i32;
        for (c, words) in words.iter().enumerate() {
            let words = if c == 2 && *undone { format!("{words} ({})", tr("undone", "desfeito")) } else { words.clone() };
            let at = [columns[c][0] + 4, y, columns[c][1], y + 0x14];
            text(at, BARE, 0, AT_LEFT, font_for(&words, at, 1, 2), if *undone { grey } else if c == 2 { yellow } else { pale }, &words);
        }
    }
    let told = TOLD.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let words = if all.is_empty() { tr("Nothing was edited in this career.", "Nada foi editado nesta carreira.").to_string() } else { told };
    let at = [0x6e, 0x206, 0x280, 0x220];
    text(at, BARE, 0, AT_LEFT, font_for(&words, at, 1, 2), rgb(60, 230, 60), &words);
    foot_buttons([tr("Back", "Voltar"), tr("Undo the last", "Desfazer a última")], [CANCEL, UNDO]);
}

unsafe extern "C" fn answer_history(item: u32) -> i32 {
    let id = tel26_item_id(item as i16) as u32;
    match id {
        CANCEL => -9,
        UNDO => {
            let told = undo_the_last();
            *TOLD.lock().unwrap_or_else(|e| e.into_inner()) = told;
            -11
        }
        _ if (ARROWS..ARROWS + 4).contains(&id) => {
            let last = edited().len().saturating_sub(1) / (LINES as usize);
            TURN.store(turned((id - ARROWS) as u16, (TURN.load(Relaxed) as u32).min(last as u32), last as u32) as u32, Relaxed);
            -11
        }
        _ => comp_click_menubar(item),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keys_go_from_field_to_field() {
        let cell = |who: i32, key: &str| Cell { who, field: field(key) };
        // two players, the pace, the morale (which is chosen from a list) and the condition of each
        let all: Vec<Drawn> = (0..2).flat_map(|line| [("pace", 0), ("morale", 1), ("condition", 2)].map(|(key, column)| Drawn { cell: cell(line, key), line, column })).collect();
        let next = |from: (i32, &str), key: u32, across: bool| after(&all, cell(from.0, from.1), key, across);
        assert_eq!(next((0, "pace"), TAB, true), Some(cell(0, "condition")), "the one beside it that is typed");
        assert_eq!(next((0, "condition"), TAB, true), Some(cell(1, "pace")), "and at the end of the line the next one");
        assert_eq!((next((0, "pace"), ENTER, true), next((1, "pace"), DOWN, true)), (Some(cell(1, "pace")), Some(cell(0, "condition"))));
        assert_eq!((next((1, "pace"), UP, true), next((0, "pace"), UP, true), next((1, "condition"), TAB, true)), (Some(cell(0, "pace")), None, None));
        assert_eq!(next((0, "pace"), TAB, false), Some(cell(1, "pace")), "in a page both go down");
    }

    #[test]
    fn the_pages_have_their_fields() {
        let mut keys: Vec<&str> = PAGES.iter().chain(&AT_WORK).flat_map(|page| page.1.iter()).flat_map(|part| part.2.iter().copied()).collect();
        keys.extend(CRAFTS.iter().chain(&CHAIRMAN).chain(&["coaching_style"]));
        assert!(keys.iter().all(|key| field(key) < (FIELDS.len() as u32)));
        for f in FIELDS[..field("club_reputation") as usize].iter().filter(|f| !matches!(f.kind, Kind::Rating(_) | Kind::Places)) {
            assert!(keys.contains(&f.key), "{} is in no page", f.key);
        }
        for (columns, parts) in PAGES.iter().chain(&AT_WORK) {
            assert!(parts.iter().all(|part| part.0 < (columns.len() as u32)) && columns.iter().map(|(width, _)| width).sum::<i32>() <= 0x30c - 0x6e);
        }
    }
}
