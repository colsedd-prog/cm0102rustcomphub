//! The screens of switches (docs/OPTIONS.md §3): a whole screen of the game for each set of `opt_texts::SETS`, opened from the
//! Game Settings box, before a career or in one. A page is a group of options: what the game uses now, what the player chooses
//! and, at the foot, what the option under the mouse does. A choice counts, and goes to `options.cfg`, with OK alone.
use super::central_gate::language;
use super::central_table::{turned, width};
use super::opt_texts::{Row, Set, SETS};
use super::*;
use crate::screen_size::{self, SIZES};
use cm0102_central::database::bytes;
use cm0102_central::lang::{pick, Lang};
use std::sync::Mutex;

/// The ids of its items, after the Game Settings box's (0x27..0x3d). The first is in that box: the button of a screen, whose
/// number is the value; of the arrows, the first page, the one before, the next and the last.
pub(crate) const ID_OPEN_SET: u32 = 0x60;
const ID_CHOICE: u32 = 0x61; // option << 8 | value
const ID_BACK: u32 = 0x62;
const ID_OK: u32 = 0x63;
const ID_ALL: u32 = 0x64; // 1 on, 0 off
const ID_PAGE: u32 = 0x65;
const ID_ARROWS: u32 = 0x66;
const ID_TEXT: u32 = 0x6a;
const ID_COLOURS: u32 = 0x6b;
/// In the Game Settings box too: a size of the screen, by its place in `screen_size::SIZES`.
pub(crate) const ID_SCREEN_SIZE: u32 = 0x6c;

/// The parameters of the screen: its set and its page.
const PARAM_SET: u32 = 0;
const PARAM_PAGE: u32 = 1;

/// The rows of a page.
const ROWS: u32 = 16;

/// Where things go, in the 800 × 600 layout: the panel, the table and its columns.
const PANEL: [i32; 4] = [0x64, 0x4c, 0x316, 0x226];
const LEFT: i32 = 0x6e;
const RIGHT: i32 = 0x30c;
const NOW: [i32; 2] = [0x1a4, 0x210];
const CHOICE: [i32; 2] = [0x216, 0x304];
const TABLE: i32 = 0x7a;
const ROW: i32 = 0x14;
/// How much a finer setting comes to the right.
const FINER: i32 = 0x12;

/// The values being chosen, the player's own when the screen opens.
static PENDING: [AtomicU32; MAX_OPTIONS as usize] = [const { AtomicU32::new(0) }; MAX_OPTIONS as usize];

/// What the foot is about: the rows on the screen (the item over the whole of each and its option), the items of the two texts
/// and the option they tell of.
struct Foot {
    rows: Vec<(i16, u32)>,
    texts: [i16; 2],
    shown: Option<u32>,
}

static FOOT: Mutex<Foot> = Mutex::new(Foot { rows: Vec::new(), texts: [0; 2], shown: None });

/// Whether the one that was left last is one of these.
static LEFT_ONE: AtomicU32 = AtomicU32::new(0);

/// What is behind the Game Settings box: the screen it opened over, or a picture over what one of these left there.
pub(crate) unsafe fn behind_the_box() {
    if LEFT_ONE.swap(0, Relaxed) == 0 {
        exe::background_set_picture(0);
    } else {
        crate::rng::put_back(|| exe::background_set_random_picture());
    }
}

/// The size of the screen chosen in the Game Settings box, waiting for its OK: its place in `SIZES`, plus one.
static SIZE_CHOSEN: AtomicU32 = AtomicU32::new(0);

/// The Game Settings box is opening, or a size was chosen in it.
pub(crate) fn choose_screen_size(place: Option<u32>) {
    SIZE_CHOSEN.store(place.map_or(0, |k| k as u32 + 1), Relaxed);
}

/// The OK of the box: the size and the switch of the editor.
pub(crate) fn confirm_of_the_box() {
    let size = (SIZE_CHOSEN.swap(0, Relaxed) as u32).checked_sub(1).and_then(|k| SIZES.get(k as usize)).copied();
    confirm_of_the_computer(size, opt_editor::confirm_switch());
}

/// The row of the size of the screen in the Game Settings box: the one it has, or the one chosen, and the others in a menu.
pub(crate) unsafe fn screen_size_row(area: u32, row: u32, read_only: bool) {
    let name = |(w, h): (i32, i32)| format!("{w} x {h}\0");
    let (label, original) = match language() {
        Lang::Pt => (" Resolução (ao reabrir)", "original"),
        Lang::En => (" Resolution (on reopening)", "original"),
    };
    copy_text(SETUP_TEXT as *mut u8, bytes(label).as_ptr());
    exe::screenmanager_add_area_text(SCREEN_MANAGER, area, 0, row, 1, 0, 1, 3, setup_colour(G_GUI_COLOUR_SILVER), SETUP_TEXT);
    let menu = settings_dropdown(area, row, read_only);
    let now = (SIZE_CHOSEN.load(Relaxed) as u32).checked_sub(1).map_or_else(|| screen_size::asked().unwrap_or_else(screen_size::by_name), |k| SIZES[k as usize]);
    for (k, size) in SIZES.into_iter().enumerate().filter(|_| !read_only) {
        let text = if k == 0 { name(size).replace('\0', &format!(" ({original})\0")) } else { name(size) };
        settings_choice(menu, text.as_ptr() as u32, 1, ID_SCREEN_SIZE as u32, k as u32);
    }
    let mut buffer = [0u8; 0xc8];
    let text = name(now);
    buffer[..text.len()].copy_from_slice(text.as_bytes());
    settings_current(area, row, &buffer);
}

/// Opens a screen over the one there is, with the player's choices to change.
pub(crate) unsafe fn open_option_screen(set: u32) {
    if set >= (SETS.len() as u32) || exe::screenmanager_open_screen(SCREEN_MANAGER, option_screen_build as *const () as u32, option_screen_input as *const () as u32, 1, 0u32, 0) == 0 {
        return;
    }
    set_screen_param(PARAM_SET, set);
    set_screen_param(PARAM_PAGE, 0);
    (0..options().len()).for_each(|k| PENDING[k].store(own_value(k as u32), Relaxed));
    FOOT.lock().unwrap_or_else(|e| e.into_inner()).shown = None;
}

/// The pages of a screen: the group of each and its rows. One that begins among the finer settings of a feature has it over them.
fn pages(set: &'static Set) -> Vec<(u32, Vec<&'static Row>)> {
    let mut pages = Vec::new();
    for (g, group) in set.groups.iter().enumerate() {
        let mut left = group.rows;
        while let Some(first) = left.first() {
            let feature = first.of.first().map(|key| text_of(option_index(key)));
            let (here, rest) = left.split_at(left.len().min((ROWS - feature.is_some() as u32) as usize));
            pages.push((g as u32, feature.into_iter().chain(here).collect()));
            left = rest;
        }
    }
    pages
}

/// The features of a group: its own and the ones its finer settings are of.
fn features(set: &'static Set, group: u32) -> Vec<u32> {
    let mut all: Vec<u32> = set.groups[group as usize].rows.iter().map(|row| option_index(row.of.first().unwrap_or(&row.key))).collect();
    all.dedup();
    all
}

/// What is chosen for an option, or asked for it by a pack of the hub's.
fn chosen(k: u32) -> u32 {
    asked(k).unwrap_or(PENDING[k as usize].load(Relaxed))
}

/// The NickPatcher pack among the chosen ones that brings an option.
fn brought_by(k: u32) -> Option<u32> {
    implied_by_packs()[k as usize].iter().copied().find(|p| chosen(*p) != 0)
}

/// Whether a finer setting counts, by the value of each option: one of its features is on.
fn counts(row: &Row, on: impl Fn(u32) -> bool) -> bool {
    row.of.is_empty() || row.of.iter().any(|key| on(option_index(key)))
}

/// The options with another choice than the one there was.
fn changes() -> Vec<u32> {
    (0..options().len()).filter(|k| PENDING[*k].load(Relaxed) != own_value(*k as u32)).map(|x| x as u32).collect()
}

/// The line under the table: whether anything waits for OK, and how much of it only counts in a new career (`playing`: in one).
fn state_line(changed: &[u32], playing: bool, lang: Lang) -> String {
    let new = if playing { changed.iter().filter(|k| text_of(**k).new_career).count() } else { 0 };
    let line = match (changed.len(), lang) {
        (0, Lang::En) => "The game is already using these choices.".to_string(),
        (0, Lang::Pt) => "O jogo já está usando estas escolhas.".to_string(),
        (1, Lang::En) => "1 change: it counts when you confirm with OK.".to_string(),
        (1, Lang::Pt) => "1 mudança: vale quando você confirmar em OK.".to_string(),
        (n, Lang::En) => format!("{n} changes: they count when you confirm with OK."),
        (n, Lang::Pt) => format!("{n} mudanças: valem quando você confirmar em OK."),
    };
    match (new, new == changed.len(), lang) {
        (0, ..) => line,
        (_, true, Lang::En) => line + " Only in a new career.",
        (_, true, Lang::Pt) => line + " Só numa carreira nova.",
        (n, _, Lang::En) => format!("{line} {n} of them only in a new career."),
        (1, _, Lang::Pt) => line + " 1 delas só numa carreira nova.",
        (n, _, Lang::Pt) => format!("{line} {n} delas só numa carreira nova."),
    }
}

/// The two texts of the foot: the name of an option and what it does, or how to see that.
fn foot_texts(shown: Option<u32>, lang: Lang) -> [String; 2] {
    match shown {
        Some(k) => [text_of(k).name[lang as u32 as usize].to_string(), help_of(k, lang)],
        None => [String::new(), pick(lang, "Put the mouse over a feature to see what it does.", "Passe o mouse num recurso para ver o que ele faz.").to_string()],
    }
}

/// The largest font, up to `most` (in 800 × 600: the letters do not grow with the screen, so a larger one takes two more), in which
/// some words fit in a place, in so many lines.
pub(crate) unsafe fn font_for(words: &str, at: [i32; 4], lines: i32, most: u32) -> u32 {
    font_that_fits(words, at, lines, most).unwrap_or(1)
}

/// The same, or `None` when the words fit in none.
pub(crate) unsafe fn font_that_fits(words: &str, [x1, y1, x2, y2]: [i32; 4], lines: i32, most: u32) -> Option<u32> {
    let (words, room) = (bytes(words), (x2 - x1) * lines - 0x30 * (lines - 1));
    let most = if read_i32(SCREEN_WIDTH) > 800 { most + 2 } else { most };
    let drawn = |f: u32| if option_on!("font_plus_one") { opt_interface::font_plus_one(f) } else { f };
    (1..=most).rev().find(|f| exe::font_get_height(drawn(*f) as i32) * lines <= y2 - y1 + 2 && width(drawn(*f), &words) <= room)
}

pub(crate) unsafe fn text([x1, y1, x2, y2]: [i32; 4], style: u32, colour: u32, align: u32, font: u32, ink: u32, words: &str) -> i16 {
    comp_text_item([x1 as u32, y1 as u32, x2 as u32, y2 as u32, style, colour, align, font, ink, bytes(words).as_ptr() as u32, 1]) as i16
}

pub(crate) unsafe fn button([x1, y1, x2, y2]: [i32; 4], style: u32, colour: u32, font: u32, ink: u32, words: &str, id: u32, value: u32) -> u32 {
    tel26_add_button([x1 as u32, y1 as u32, x2 as u32, y2 as u32, style, colour, CENTRE, font, ink, bytes(words).as_ptr() as u32, id, value])
}

/// The styles of a text or button of the game: nothing behind it, filled, a button, and a button with the yellow frame of the chosen one;
/// and where the words go.
pub(crate) const BARE: u32 = 1;
pub(crate) const FILLED: u32 = 0x10;
pub(crate) const BUTTON: u32 = 0x30;
pub(crate) const FRAMED: u32 = 0x830;
pub(crate) const AT_LEFT: u32 = 1;
pub(crate) const CENTRE: u32 = 0xc;
/// With these the words go on to the next line, and begin at the top.
const WRAPPED: u32 = 0x100;
const AT_TOP: u32 = 2;

/// The menu that opens from a button, or from an entry of another menu.
pub(crate) unsafe fn menu_of(owner: u32, over_a_button: bool) -> u32 {
    tel26_add_area(current_human_display(), [0, 0, 0, 0, 0, 0, 0, 0, if over_a_button { 0x130 } else { 0x30 }, job_colour(G_GUI_COLOUR_GREEN), owner])
}

pub(crate) unsafe fn entry(menu: u32, words: &str, ticked: bool, id: u32, value: u32) -> u32 {
    let (green, yellow, black) = (job_colour(G_GUI_COLOUR_GREEN), job_colour(G_GUI_COLOUR_YELLOW), job_colour(G_GUI_COLOUR_BLACK));
    let words = bytes(&format!(" {words}"));
    tel26_add_item(current_human_display(), [if ticked { 0x2002 } else { 2 }, 0, 0, 0, 0, 0, 0, FILLED, green, yellow, 1, 1, black, words.as_ptr() as u32, 0, id, value, menu])
}

/// The values of an option in the order of its list: numbers from the smallest, anything else as it comes.
fn in_order(choices: &[&str]) -> Vec<u32> {
    let numbers: Option<Vec<f64>> = choices.iter().map(|c| c.trim_start_matches('x').parse().ok()).collect();
    let mut order: Vec<u32> = (0..choices.len()).map(|x| x as u32).collect();
    if let Some(numbers) = numbers {
        order.sort_by(|a, b| numbers[*a as usize].total_cmp(&numbers[*b as usize]));
    }
    order
}

/// The list of the values of an option, from its button. (The first value of a finer setting is the one it comes with.)
unsafe fn list_of_values(owner: u32, k: u32, lang: Lang) {
    let (menu, current, n) = (menu_of(owner, true), PENDING[k as usize].load(Relaxed) as u32, options()[k as usize].choices.len());
    let mark = |v: u32| if v == 0 && !text_of(k).of.is_empty() { pick(lang, " (default)", " (padrão)") } else { "" };
    let value = |menu: u32, v: u32| entry(menu, &(value_name(k, v, lang) + mark(v)), v == current, ID_CHOICE, (k << 8 | v) as u32);
    if n <= (SHORT_LIST as usize) {
        in_order(options()[k as usize].choices).into_iter().for_each(|v| _ = value(menu, v));
        return;
    }
    // with more, each ten have a list of their own
    value(menu, 0);
    for ten in (1..n).map(|x| x as u32).collect::<Vec<u32>>().chunks(10) {
        if let [one] = ten {
            value(menu, *one);
            continue;
        }
        let words = format!("{} - {}", amount(options()[k as usize].choices[ten[0] as usize], ["", ""], lang), value_name(k, ten[ten.len() - 1], lang));
        let list = menu_of(entry(menu, &words, ten.contains(&current), 0, 0), false);
        ten.iter().for_each(|v| _ = value(list, *v));
    }
}

/// What is written in the field of the page that takes a text (the game keeps each letter here), and the option it is of, from 1 on.
static WRITTEN: [AtomicU8; 0x60] = [const { AtomicU8::new(0) }; 0x60];
static WRITTEN_FOR: AtomicU32 = AtomicU32::new(0);

/// What that field starts with: the text chosen, or how to write one.
fn in_the_field(k: u32, lang: Lang) -> Vec<u8> {
    let text = Some(PENDING[k as usize].load(Relaxed)).filter(|v| *v != 0).map(text_said);
    let words = bytes(text.as_deref().unwrap_or(pick(lang, "(click to write)", "(clique para escrever)")));
    words[..(words.len() - 1).min(WRITTEN.len() - 1)].to_vec() // (each with a zero after it)
}

/// The field, in the place of a choice.
unsafe fn field([x1, y1, x2, y2]: [i32; 4], colour: u32, ink: u32, k: u32, lang: Lang) {
    let words = in_the_field(k, lang);
    WRITTEN.iter().enumerate().for_each(|(n, b)| b.store(words.get(n).copied().unwrap_or(0), Relaxed));
    WRITTEN_FOR.store(k as u32 + 1, Relaxed);
    let most = WRITTEN.len() as i32 - 2;
    // with a length below zero the first letter takes the place of the words that are there
    let most = if PENDING[k as usize].load(Relaxed) == 0 { -most } else { most };
    let (place, font) = ([x1, y1, x2, y2].map(|n| n as u32), font_for(&central_names::text(WRITTEN.as_ptr() as u32), [x1, y1, x2, y2], 1, 1));
    tel26_add_item(current_human_display(), [0x80008, place[0], place[1], place[2], place[3], 0, 0, BUTTON, colour, 0, CENTRE, font, ink, WRITTEN.as_ptr() as u32, most as u32, ID_TEXT, 0, u32::MAX]);
}

/// The player's choice is what he wrote in it.
unsafe fn take_the_field() {
    let Some(k) = (WRITTEN_FOR.load(Relaxed) as u32).checked_sub(1) else { return };
    let now: Vec<u8> = WRITTEN.iter().map(|b| b.load(Relaxed)).take_while(|b| *b != 0).collect();
    if in_the_field(k, language()) != now {
        // (what comes after a # would be a comment in the file)
        PENDING[k as usize].store(said(central_names::text(WRITTEN.as_ptr() as u32).replace('#', "").trim()), Relaxed);
    }
}

/// Draws the screen.
pub(crate) unsafe extern "C" fn option_screen_build() {
    let lang = language();
    let set = &SETS[get_screen_param(PARAM_SET) as usize];
    let pages = pages(set);
    let page = get_screen_param(PARAM_PAGE).min((pages.len() - 1) as u32);
    let (group, rows) = &pages[page as usize];
    let rgb = |r, g, b| exe::graphics_rgb_to_pixel(r, g, b, 0);
    let (panel, band, cell) = (rgb(0, 0x38, 0), rgb(0, 0x4c, 0), rgb(0, 0x28, 0));
    let (on, off) = (rgb(0x60, 0xe8, 0x60), rgb(0x98, 0xa0, 0x98));
    let [grey, pale, yellow] = [G_GUI_COLOUR_GREY, G_GUI_COLOUR_PALE_GREY, G_GUI_COLOUR_YELLOW].map(|c| job_colour(c));

    // the picture behind is drawn by lot, and the career must not feel it
    crate::rng::put_back(|| exe::background_set_random_picture());
    exe::screenmanager_add_screen_title(SCREEN_MANAGER, rgb(0, 0x58, 0), yellow, bytes(set.title).as_ptr() as u32);
    exe::menubar_build(4, 0);
    text(PANEL, BUTTON, panel, AT_LEFT, 1, pale, "");

    let top = [LEFT, 0x50, RIGHT, 0x60];
    let sentence = pick(lang, "Choose what to turn on and confirm with OK. Off is the original game.", "Escolha o que ligar e confirme em OK. Desligado é o jogo original.");
    text(top, BARE, 0, CENTRE, font_for(sentence, top, 1, 3), pale, sentence);
    let y = 0x64;
    let name = [LEFT + 4, y, 0x1cc, y + 0x14];
    text(name, BARE, 0, AT_LEFT, font_for(set.groups[*group as usize].name[lang as u32 as usize], name, 1, 5), yellow, set.groups[*group as usize].name[lang as u32 as usize]);
    if pages.len() > 1 {
        exe::gui_add_page_buttons(0x28b, y as u32, page as u32 + 1, pages.len() as u32, ID_ARROWS, ID_ARROWS + 1, ID_ARROWS + 2, ID_ARROWS + 3);
        let (at, words) = ([0x28f, y, RIGHT, y + 0x14], pick(lang, "Groups", "Grupos"));
        let menu = menu_of(button(at, BUTTON, grey, font_for(words, at, 1, 1), pale, words, 0, 0), true);
        for (g, of) in set.groups.iter().enumerate() {
            entry(menu, of.name[lang as u32 as usize], g == (*group as usize), ID_PAGE, pages.iter().position(|p| p.0 == (g as u32)).unwrap_or(0) as u32);
        }
    }

    for (x, words) in [([LEFT + 8, NOW[0]], ["Feature", "Recurso"]), (NOW, ["In force", "Em vigor"]), (CHOICE, ["Your choice", "Escolha"])] {
        let place = [x[0], TABLE, x[1], TABLE + ROW - 2];
        text(place, BARE, 0, if x[0] < NOW[0] { AT_LEFT } else { CENTRE }, font_for(words[lang as u32 as usize], place, 1, 4), yellow, words[lang as u32 as usize]);
    }
    let mut foot = FOOT.lock().unwrap_or_else(|e| e.into_inner());
    foot.rows.clear();
    WRITTEN_FOR.store(0, Relaxed);
    for (n, row) in rows.iter().enumerate() {
        let k = option_index(row.key);
        let (y, finer) = (TABLE + ROW * (n as i32 + 1), !row.of.is_empty());
        let place = |[x1, x2]: [i32; 2]| [x1, y, x2, y + ROW - 2];
        foot.rows.push((text([LEFT, y - 1, RIGHT, y + ROW - 2], FILLED, if n % 2 == 0 { band } else { panel }, AT_LEFT, 1, pale, ""), k));
        let counts_now = counts(row, |f| option_value(f) != 0);
        let will_count = counts(row, |f| chosen(f) != 0 || brought_by(f).is_some());
        let name = place([LEFT + 8 + if finer { FINER } else { 0 }, NOW[0] - 4]);
        text(name, BARE, 0, AT_LEFT, font_for(row.name[lang as u32 as usize], name, 1, if finer { 2 } else { 3 }), if will_count { pale } else { off }, row.name[lang as u32 as usize]);
        if counts_now {
            let (value, at) = (option_value(k), place(NOW));
            // (a text is in its field, and has no room here)
            let words = if is_text(options()[k as usize]) && value != 0 && row.values.is_empty() { pick(lang, "On", "Ligado").to_string() } else { value_name(k, value as u32, lang) };
            text(at, BARE, 0, CENTRE, font_for(&words, at, 1, if finer { 2 } else { 3 }), if is_on(k, value) { on } else { off }, &words);
        }
        let current = PENDING[k as usize].load(Relaxed);
        let says = |words: &str, ink| text(place(CHOICE), BARE, 0, CENTRE, font_for(words, place(CHOICE), 1, 2), ink, words);
        if asked(k).is_some() {
            // a pack of the hub's asks for it: the player's own choice comes back without the pack
            says(pick(lang, "by the pack", "pelo pacote"), pale);
        } else if let Some(pack) = brought_by(k).filter(|_| current == 0) {
            says(&format!("{} {}", pick(lang, "comes with:", "vem com:"), text_of(pack).name[lang as u32 as usize]), pale);
        } else if !will_count {
            says(&value_name(k, current as u32, lang), off);
        } else if is_switch(k) {
            let half = (CHOICE[1] - CHOICE[0]) / 2;
            for (x, value) in [(CHOICE[0], row.on), (CHOICE[0] + half + 2, 1 - row.on)] {
                let (style, ink) = if value as u32 == current { (FRAMED, yellow) } else { (BUTTON, on) };
                let at = [x + 1, y, x + half - 3, y + ROW - 3];
                let words = value_name(k, value, lang);
                button(at, style, cell, font_for(&words, at, 1, 2), ink, &words, ID_CHOICE, (k << 8 | value) as u32);
            }
        } else if row.key == "theme_colours" {
            let (at, words) = ([CHOICE[0] + 1, y, CHOICE[1] - 1, y + ROW - 3], pick(lang, "Change them...", "Mudar..."));
            button(at, BUTTON, grey, font_for(words, at, 1, 2), pale, words, ID_COLOURS, 0);
        } else if is_text(options()[k as usize]) {
            field([CHOICE[0] + 1, y, CHOICE[1] - 1, y + ROW - 3], cell, if current == 0 { on } else { yellow }, k, lang);
        } else {
            let at = [CHOICE[0] + 1, y, CHOICE[1] - 1, y + ROW - 3];
            let words = value_name(k, current as u32, lang);
            list_of_values(button(at, BUTTON, grey, font_for(&words, [at[0] + 8, at[1], at[2] - 0x14, at[3]], 1, 2), pale, &words, 0, 0), k, lang);
        }
    }

    let [title, help] = foot_texts(foot.shown, lang);
    let y = TABLE + ROW * (ROWS as i32 + 1);
    let place = [LEFT + 8, y + 0x10, RIGHT - 8, y + 0x33];
    let longest = foot.rows.iter().map(|(_, k)| help_of(*k, lang)).max_by_key(String::len).unwrap_or_default();
    foot.texts = [
        text([LEFT + 8, y, RIGHT - 8, y + 0x10], BARE, 0, AT_LEFT, font_for("X", [0, y, RIGHT, y + 0x10], 1, 4), yellow, &title),
        text(place, BARE, 0, AT_LEFT | AT_TOP | WRAPPED, font_for(&longest, place, 2, 2), pale, &help),
    ];

    let y = PANEL[3] - 0x1e;
    let all = [(set.all_on, 1, ["Turn all on", "Ligar tudo"]), (true, 0, ["Turn all off", "Desligar tudo"])];
    let mut x = LEFT;
    for (_, value, words) in all.iter().filter(|b| b.0) {
        let (at, words) = ([x, y, x + 0x70, y + 0x18], words[lang as u32 as usize]);
        button(at, BUTTON, grey, font_for(words, at, 1, 1), pale, words, ID_ALL, *value);
        x += 0x76;
    }
    let changed = changes();
    let (line, at) = (state_line(&changed, read_u32(G_INTERACTIVE_MODE_FLAG) != 0, lang), [x + 6, y - 6, RIGHT, y + 0x1e]);
    let lines = if width(2, &bytes(&line)) > at[2] - at[0] { 2 } else { 1 };
    text(at, BARE, 0, CENTRE | WRAPPED, font_for(&line, at, lines, 2), if changed.is_empty() { on } else { yellow }, &line);

    foot_buttons([pick(lang, "Back", "Voltar"), "OK"], [ID_BACK, ID_OK]);
}

/// The two buttons at the foot of a screen of these.
pub(crate) unsafe fn foot_buttons(words: [&str; 2], ids: [u32; 2]) {
    let widths: [u8; 2] = [3, 1];
    let foot = tel26_add_area(current_human_display(), [0x64, 0x22b, 0x316, 0x24e, 2, widths.as_ptr() as u32, 1, 0, 1, 0, u32::MAX]);
    let (grey, pale) = (job_colour(G_GUI_COLOUR_GREY), job_colour(G_GUI_COLOUR_PALE_GREY));
    for (column, (words, id)) in words.into_iter().zip(ids).enumerate() {
        tel26_area_button([foot, column as u32, 0, BUTTON, grey, CENTRE, 3, pale, bytes(words).as_ptr() as u32, id, 0]);
    }
}

/// What is chosen for an option and waits for OK, for a screen that opens over this one.
pub(crate) fn pending(key: &str) -> u32 {
    PENDING[option_index(key) as usize].load(Relaxed)
}

pub(crate) fn set_pending(key: &str, value: u32) {
    PENDING[option_index(key) as usize].store(value, Relaxed);
}

/// Tells of the option the mouse went to. (The screen asks for its input all the time, with no item when nothing was clicked.)
unsafe fn follow_the_mouse() {
    let display = current_human_display();
    if read_u32(display + display_list::INPUT_MODE) != 0 {
        return; // a list is open over the rows
    }
    let mut foot = FOOT.lock().unwrap_or_else(|e| e.into_inner());
    let under = foot.rows.iter().find(|(item, _)| display_mouse_on(display_item_at(display, *item))).map(|row| row.1);
    if under.is_none() || under == foot.shown {
        return;
    }
    foot.shown = under;
    for (item, words) in foot.texts.iter().zip(foot_texts(under, language())) {
        exe::guio_set_text_and_refresh(display_item_at(display, *item), bytes(&words).as_ptr(), 1);
    }
}

/// The answer to a click: −11 draws the screen again, −9 goes back to the one before.
pub(crate) unsafe extern "C" fn option_screen_input(item: u32) -> i32 {
    let (id, value) = (tel26_item_id(item as i16) as u32, tel26_item_value(item as i16) as u32);
    let set = &SETS[get_screen_param(PARAM_SET) as usize];
    if id != 0 {
        take_the_field();
    }
    match id {
        ID_TEXT => -11,
        ID_COLOURS => {
            opt_theme::open();
            -4
        }
        ID_CHOICE => {
            let (k, choice) = (value >> 8, value as u32 & 0xff);
            PENDING[k as usize].store(choice, Relaxed);
            FOOT.lock().unwrap_or_else(|e| e.into_inner()).shown = Some(k);
            -11
        }
        ID_ALL => {
            let group = pages(set)[get_screen_param(PARAM_PAGE) as usize].0;
            for k in features(set, group).into_iter().filter(|k| asked(*k).is_none()) {
                // off is the original, the first value of every feature; a list has no "on" of its own
                if value == 0 || is_switch(k) {
                    PENDING[k as usize].store(value as u32, Relaxed);
                }
            }
            -11
        }
        _ if id == ID_PAGE || (ID_ARROWS..ID_ARROWS + 4).contains(&id) => {
            let turn = |arrow| turned(arrow, get_screen_param(PARAM_PAGE), (pages(set).len() - 1) as u32);
            set_screen_param(PARAM_PAGE, if id == ID_PAGE { value } else { turn((id - ID_ARROWS) as u16) });
            FOOT.lock().unwrap_or_else(|e| e.into_inner()).shown = None;
            -11
        }
        ID_BACK | ID_OK => {
            if id == ID_OK {
                confirm(&changes().into_iter().map(|k| (k, PENDING[k as usize].load(Relaxed))).collect::<Vec<_>>());
                options_changed();
            }
            LEFT_ONE.store(1, Relaxed);
            -9
        }
        _ => {
            follow_the_mouse();
            comp_click_menubar(item)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The one who changes the values of the screen: the tests run together.
    static ONE: Mutex<()> = Mutex::new(());

    fn choose(key: &str, value: u32) {
        PENDING[option_index(key) as usize].store(value, Relaxed);
    }

    #[test]
    fn a_page_has_its_group_and_no_setting_without_its_feature() {
        for set in SETS {
            let pages = pages(set);
            assert_eq!(pages.iter().map(|p| p.0).collect::<std::collections::BTreeSet<_>>().len(), set.groups.len(), "every group is reached");
            for (group, rows) in &pages {
                assert!(rows.len() <= (ROWS as usize) && rows[0].of.is_empty(), "{}", set.groups[*group as usize].name[0]);
                let mut feature = "";
                for row in rows {
                    match row.of.first() {
                        None => feature = row.key,
                        Some(of) => assert_eq!(*of, feature, "{} comes under its feature", row.key),
                    }
                }
            }
            let shown: std::collections::BTreeSet<&str> = pages.iter().flat_map(|p| p.1.iter().map(|r| r.key)).collect();
            assert_eq!(shown.len(), set.groups.iter().map(|g| g.rows.len()).map(|x| x as u32).sum::<u32>() as usize);
        }
    }

    #[test]
    fn a_list_of_numbers_goes_from_the_smallest() {
        assert_eq!(in_order(&["180", "90", "365"]), [1, 0, 2]);
        assert_eq!(in_order(&["x2", "x1", "x16", "x4"]), [1, 0, 3, 2]);
        assert_eq!(in_order(&["Off", "0.50", "0.25"]), [0, 1, 2]);
    }

    #[test]
    fn what_waits_for_ok() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        (0..options().len()).for_each(|k| PENDING[k].store(own_value(k as u32), Relaxed));
        assert!(changes().is_empty());
        assert_eq!(state_line(&changes(), true, Lang::Pt), "O jogo já está usando estas escolhas.");
        choose("no_work_permits", 1);
        assert_eq!(state_line(&changes(), true, Lang::Pt), "1 mudança: vale quando você confirmar em OK.");
        choose("start_year", 77);
        assert_eq!(state_line(&changes(), true, Lang::Pt), "2 mudanças: valem quando você confirmar em OK. 1 delas só numa carreira nova.");
        assert_eq!(state_line(&changes(), false, Lang::En), "2 changes: they count when you confirm with OK.", "before a career every option is for a new one");
        choose("no_work_permits", 0);
        assert_eq!(state_line(&changes(), true, Lang::En), "1 change: it counts when you confirm with OK. Only in a new career.");
        choose("start_year", 0);
        assert!(changes().is_empty());
    }

    #[test]
    fn a_pack_brings_its_options_and_a_finer_setting_waits_for_its_feature() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let brought = option_index("loans_increase");
        assert_eq!(brought_by(brought), None);
        choose("pack_2026", 1);
        assert_eq!(brought_by(brought), Some(option_index("pack_2026")));
        choose("pack_2026", 0);
        let row = text_of(option_index("target_k"));
        assert!(!counts(row, |f| chosen(f) != 0));
        choose("intake", 1);
        assert!(counts(row, |f| chosen(f) != 0), "the yearly intake hands its regens out by it too");
        choose("intake", 0);
    }

    #[test]
    fn a_group_all_on_and_all_off() {
        let tweaks = &SETS[1];
        let group = tweaks.groups.iter().position(|g| g.name[0] == "Regens: the chance of each age").unwrap();
        assert_eq!(features(tweaks, group as u32), [option_index("ages")], "the feature of the finer settings, once");
        for set in SETS {
            for g in 0..set.groups.len() {
                for k in features(set, g as u32) {
                    let (row, first) = (text_of(k), value_name(k, 0, Lang::En));
                    assert!(row.of.is_empty() && if is_switch(k) { row.on == 1 } else { ["Off", "Original", "2001 (original)", "100% (original)"].contains(&&first[..]) }, "{}: the first value of a feature is the original game", row.key);
                }
            }
        }
    }
}
