//! What the options of the club have in common: what a career keeps of them, the turn of the day, their news, their pages
//! in the "View" menu of Finances & Info and how those are drawn. With all of them off nothing here writes, draws a number
//! or shows. A new option of these adds its own to `day`, `NEWS` and `PAGES`.
use core::sync::atomic::Ordering::{Acquire, Release};
use super::*;
pub(crate) use super::central_cup::today;
use super::central_gate::language;
use cm0102_central::database::bytes;
use cm0102_central::json::{object, Json};
use cm0102_central::lang::Lang;
use cm0102_central::rounds::Day;
use std::sync::{Mutex, MutexGuard};

// What the career keeps: one JSON in its save, `our_club.tmp`, with a member for each option (`sponsors`, `tickets`...).
// A career that keeps nothing has no such file, and its save is the one of before. A version of ours that does not know
// the file, or one of its members, leaves it alone: the member is written again as it came.

/// The form of the file, for a change that an older version could not read; a new member is none.
const VERSION: i64 = 1;

static KEPT: Mutex<Json> = Mutex::new(Json::Obj(Vec::new()));

/// How many times what is kept changed: a list worked out from it holds while this stays (`Listed`).
static CHANGES: AtomicU32 = AtomicU32::new(1);

/// The numbers some member has in what is kept under a name (the players the tasks are about), for a question asked for every player a
/// club looks at, on every thread: each thread has the list, and looks again only when something changed.
pub(crate) struct Listed {
    of: u32,
    numbers: Vec<i32>,
}

impl Listed {
    pub(crate) const fn new() -> Listed {
        Listed { of: 0, numbers: Vec::new() }
    }

    pub(crate) fn has(&mut self, name: &str, member: &str, number: i32) -> bool {
        let now = CHANGES.load(Acquire);
        if self.of != now {
            self.numbers = recall(name, |all| all.arr().iter().filter_map(|v| v.get(member).int().map(|n| n as i32)).collect());
            self.numbers.sort_unstable();
            self.of = now;
        }
        self.numbers.binary_search(&number).is_ok()
    }
}

fn kept() -> MutexGuard<'static, Json> {
    KEPT.lock().unwrap_or_else(|e| e.into_inner())
}

/// What the career keeps under a name, given to `f` (`Null`: nothing).
pub(crate) fn recall<T>(name: &str, f: impl FnOnce(&Json) -> T) -> T {
    f(kept().get(name))
}

/// Keeps it from now on (`Null`: no longer).
pub(crate) fn keep(name: &str, value: Json) {
    let mut all = kept();
    if value.is_null() {
        all.remove(name);
    } else {
        all.set(name, value);
    }
    CHANGES.fetch_add(1, Release);
}

/// A day as it is kept: day, month and year.
pub(crate) fn day_json(day: Day) -> Json {
    let (d, m, y) = day.date();
    vec![(d as i64).into(), (m as i64).into(), (y as i64).into()].into()
}

pub(crate) fn json_day(v: &Json) -> Option<Day> {
    let n = |k: u32| v.arr().get(k as usize)?.int().map(|n| n as i32);
    Some(Day::new(n(0)?, n(1)?, n(2)?))
}

/// The text of the file, `None` for a career that keeps nothing.
fn written() -> Option<String> {
    let all = kept();
    (!all.members().is_empty()).then(|| object([("version", VERSION.into()), ("club", all.clone())]).text())
}

/// What the file of a save says goes in force; what was wrong with it.
fn read(file: &[u8]) -> Result<(), String> {
    let file = Json::read(file)?;
    match file.get("version").int() {
        Some(v) if v <= VERSION => {
            *kept() = file.get("club").clone();
            CHANGES.fetch_add(1, Release);
        }
        v => return Err(format!("its version is {:?} and this game reads {}", v, VERSION)),
    }
    Ok(())
}

/// A new career, or the start of a load: nothing is kept yet.
pub(crate) fn forget() {
    *kept() = object([]);
    CHANGES.fetch_add(1, Release);
    opt_editor::forget();
    opt_difficulty::of_the_career();
    opt_tweaks_regens::forget();
    opt_tweaks_contest::forget();
}

/// Before the `*.tmp` files are packed.
pub(crate) unsafe fn to_save(temporary: *const u8) {
    let file = save_file(temporary, c"our_club.tmp");
    let _ = std::fs::remove_file(&file); // another save's
    if let Some(text) = written() {
        if std::fs::write(file, text).is_err() {
            linha("club: our_club.tmp could not be written: the save goes without its contracts and prices");
        }
    }
}

/// After the `*.tmp` files are unpacked.
pub(crate) unsafe fn from_save(temporary: *const u8) {
    forget();
    let Ok(file) = std::fs::read(save_file(temporary, c"our_club.tmp")) else { return };
    match read(&file) {
        Ok(()) => linha(&format!("club: the saved game keeps: {}", kept().members().iter().map(|m| m.0.as_str()).collect::<Vec<_>>().join(", "))),
        Err(why) => linha(&format!("club: our_club.tmp does not read: {}: the career goes on without it", why)),
    }
    opt_difficulty::of_the_career();
}

// The turn of the day and the clubs it is for.

/// The turn of the day, before the books of the day (`finance_daily_update`), from the career's first day on.
pub(crate) unsafe fn day() {
    opt_club_sponsors::day();
    opt_club_loan::day();
    opt_club_youth::day();
    opt_club_partner::day();
    opt_club_tasks::day();
    opt_club_training::day();
}

/// A day in the words of the game's language: "1st July 2001".
pub(crate) unsafe fn spelled(day: Day) -> String {
    let (mut date, mut text) = ([0u32; 2], [0u8; 200]);
    let at = date.as_mut_ptr() as u32;
    exe::new_date(at, (day - Day::new(1, 1, day.year())) as u32, day.year() as u32);
    exe::date_get_date_string_no_weekday(at, text.as_mut_ptr() as u32, text.len() as u32, 0xff);
    central_names::text(text.as_ptr() as u32)
}

/// What is kept of a club under a name, and keeping it (`Null`: no longer).
pub(crate) unsafe fn recall_of(name: &str, club: Club) -> Json {
    let id = read_u32(club.addr()).to_string();
    recall(name, |clubs| clubs.get(&id).clone())
}

pub(crate) unsafe fn keep_of(name: &str, club: Club, value: Json) {
    let id = read_u32(club.addr()).to_string();
    let mut clubs = recall(name, Json::clone);
    if value.is_null() {
        clubs.remove(&id);
    } else {
        clubs.set(&id, value);
    }
    keep(name, if clubs.members().is_empty() { Json::Null } else { clubs });
}

/// The human managers with a club, and their clubs (not a national team).
pub(crate) unsafe fn human_clubs() -> Vec<(Staff, Club)> {
    let managers = (0..16).filter_map(|i| active_human_manager(i)).map(|p| (Staff(p), Staff(p).club_job()));
    managers.filter(|(_, club)| !club.is_null() && exe::database_is_national_team(*club) == 0).collect()
}

/// Whether a human manager runs the club.
pub(crate) unsafe fn is_human(club: Club) -> bool {
    human_clubs().iter().any(|(_, c)| *c == club)
}

// Their news. An item is the game's message between managers (type 5000), from the manager to himself, with two marks: a
// game without these options shows the short line as the message.

/// A piece of news: its numbers are in the item, and so in the save.
#[derive(Clone, Copy)]
pub(crate) struct Item(u32);

/// What a piece of news says, and the words in it that open a screen (the words, the kind of link, on what).
#[derive(Default)]
pub(crate) struct Said {
    pub(crate) text: String,
    pub(crate) links: Vec<(String, u32, u32)>,
}

/// The button of a piece of news: a screen opened with the manager and the item's id.
pub(crate) enum Button {
    None,
    /// The game's own "Respond": the manager answers before the next day.
    Respond(unsafe extern "C" fn(u32, u32)),
    /// One he may leave alone.
    #[allow(dead_code)]
    See(&'static str, unsafe extern "C" fn(u32, u32)),
}

/// A kind of news.
pub(crate) struct News {
    /// Its number in the item, never given to another: from 1 the money, from 20 the scouts and the market.
    pub(crate) kind: u32,
    /// The headline (`body` false) or the text, in the game's language.
    pub(crate) said: unsafe fn(Item, bool) -> Said,
    pub(crate) button: unsafe fn(Item) -> Button,
    /// The answer to a `Respond` for a manager who is on holiday or leaves the club.
    pub(crate) by_itself: unsafe fn(Item, Staff),
}

/// Every kind.
static NEWS: &[&News] = &[&opt_club_sponsors::OFFERS, &opt_club_loan::NEWS, &opt_club_tasks::LETTER];

const MARK: u32 = 0x4255_4c43; // "CLUB", where the message says which other it answers
const MARK2: u32 = 0x4f55_5253; // "SRUO"
/// The slots of an item: the short line, the second mark, the kind, and from there the numbers of the news.
const LINE: u32 = 3;
const SECOND: u32 = 20;
const KIND: u32 = 21;
const DATA: u32 = 22;
/// How many numbers a piece of news holds.
pub(crate) const NUMBERS: u32 = 50 - DATA;

impl Item {
    /// The kind of an item of ours; `None` for one of the game's, or of a kind this version does not know.
    unsafe fn kind(self) -> Option<&'static News> {
        let slot = |k: u32| read_u32(action_slot(self.0, k));
        let ours = self.0 != 0 && read_u32(self.0) == 0x1388 && slot(2) == MARK && slot(SECOND) == MARK2;
        NEWS.iter().copied().find(|n| ours && n.kind == slot(KIND))
    }

    pub(crate) unsafe fn number(self, k: u32) -> i32 {
        read_i32(action_slot(self.0, DATA + k))
    }

    /// Changes one of its numbers, in the manager's inbox and in the copy that is on the screen.
    pub(crate) unsafe fn set(self, manager: Staff, k: u32, value: i32) {
        set_item_slot(read_usize(G_NEWS), manager.addr(), read_u32(self.0 + news_item::ID), (DATA + k) as i32, value as u32, self.0);
    }

    /// A text in its numbers, from one of them to the last.
    pub(crate) unsafe fn words(self, from: u32) -> String {
        let letters: Vec<u8> = (from..NUMBERS).flat_map(|k| self.number(k).to_le_bytes()).chain([0]).collect();
        central_names::text(letters.as_ptr() as u32)
    }

    pub(crate) unsafe fn set_words(self, manager: Staff, from: u32, words: &str) {
        let letters = bytes(words);
        for (k, four) in letters.chunks(4).enumerate().take((NUMBERS - from) as usize) {
            let mut number = [0u8; 4];
            number[..four.len()].copy_from_slice(four);
            self.set(manager, from + (k as u32), i32::from_le_bytes(number));
        }
    }
}

/// The news of a kind in a manager's inbox.
pub(crate) unsafe fn inbox(manager: Staff, kind: &News) -> Vec<Item> {
    let store = read_usize(G_NEWS);
    let start = manager_inbox_entry(store, manager.addr()).map_or(-1, |entry| read_i32(entry));
    let all = (0..100).filter(|_| start != -1).map(|k| Item(inbox_news_item(store, start, k)));
    all.filter(|item| read_u32(item.0 + news_item::ID) != 0 && item.kind().is_some_and(|n| n.kind == kind.kind)).collect()
}

/// Sends the club's human manager a piece of news with its numbers.
pub(crate) unsafe fn post(news: &News, club: Club, numbers: &[i32]) {
    if is_human(club) {
        post_to(news, club.manager(), numbers);
    }
}

/// The same for a human manager, with a club or without.
pub(crate) unsafe fn post_to(news: &News, manager: Staff, numbers: &[i32]) {
    if manager.is_null() || read_usize(G_NEWS) == 0 {
        return;
    }
    let mut item = [0u8; 0xe0];
    let at = item.as_mut_ptr() as u32;
    exe::new_newsitem(at, 0x1388, 1);
    let slot = |k: u32, v: u32| write_u32(action_slot(at, k), v);
    for (k, v) in [(0, read_u32(manager.addr())), (1, 1), (2, MARK), (SECOND, MARK2), (KIND, news.kind)] {
        slot(k, v);
    }
    numbers.iter().take(NUMBERS as usize).enumerate().for_each(|(k, v)| slot(DATA + (k as u32), *v as u32));
    let line = bytes(&(news.said)(Item(at), false).text);
    let room = (SECOND - LINE) * 4 - 1; // and its zero
    core::ptr::copy_nonoverlapping(line.as_ptr(), action_slot(at, LINE) as *mut u8, line.len().min(room as usize));
    write_u8(at + news_item::REACH, 0); // for him alone
    exe::news_deliver_to_manager(read_usize(G_NEWS), at, manager, 0);
}

/// In `NewsItem::write_text`: the headline or the text of a piece of news of ours; false for the game's own.
pub(crate) unsafe fn news_text(item: u32, out: u32, body: u32) -> bool {
    let Some(news) = Item(item).kind().filter(|_| out != 0) else { return false };
    let said = (news.said)(Item(item), body != 0);
    exe::text_clear(out as *mut u32);
    exe::text_set_string(out, bytes(&said.text).as_ptr());
    for (words, link, target) in said.links {
        exe::text_add_link(out, bytes(&words).as_ptr(), link, target);
    }
    true
}

/// In `NewsItem::get_action_button`: its button; `None` for the game's own news.
pub(crate) unsafe fn news_button(item: u32, label: u32, handler: *mut u32) -> Option<u8> {
    let news = Item(item).kind()?;
    if label == 0 || handler.is_null() {
        return Some(0);
    }
    write_u8(label, 0);
    *handler = 0;
    Some(match (news.button)(Item(item)) {
        Button::None => 0,
        Button::Respond(screen) => respond_button(label, handler, screen as u32 as u32),
        Button::See(words, screen) => {
            let words = bytes(words);
            core::ptr::copy_nonoverlapping(words.as_ptr(), label as *mut u8, words.len());
            *handler = screen as u32 as u32;
            1
        }
    })
}

/// In `NewsItem::auto_respond`: the answer for a manager who is away; false for the game's own news. `national`: it is his country he
/// is away from, or leaves, and the news of the club waits for him.
pub(crate) unsafe fn news_by_itself(item: u32, manager: u32, national: bool) -> bool {
    let Some(news) = Item(item).kind() else { return false };
    if !national && matches!((news.button)(Item(item)), Button::Respond(_)) {
        (news.by_itself)(Item(item), Staff(manager));
    }
    true
}

// Their pages.

/// A page of an option in the "View" menu of Finances & Info, for the human's own club alone.
pub(crate) struct Page {
    /// Its bit in the view of the club's screen (parameter 0x1b); the game's own go from 1 to 0x10.
    pub(crate) view: u32,
    pub(crate) name: (&'static str, &'static str),
    /// Whether the club has it: its option is on, or it still has something of the club's to show.
    pub(crate) on: unsafe fn(Club) -> bool,
    /// Draws it between two heights, under its name.
    pub(crate) draw: unsafe fn(Club, i32, i32),
    /// The answer to an item of the screen by its id and value (−11 draws the screen again); `None` for one that is not the page's.
    pub(crate) answer: unsafe fn(Club, u16, u32) -> Option<i32>,
}

/// Every page, in the order of the menu.
static PAGES: &[&Page] = &[&opt_club_sponsors::PAGE, &opt_club_tickets::PAGE, &opt_club_loan::PAGE, &opt_club_partner::PAGE];

/// The views a page may have: one at a time with the game's own.
pub(crate) const VIEWS: u32 = 0xffe0;

/// The parameters of the club's screen that hold what the manager is choosing on a page, 0 when he comes to it (the game uses them up to
/// 0x23).
const CHOICES: core::ops::Range<u32> = 0x28..0x30;

pub(crate) unsafe fn choice(k: u32) -> i32 {
    get_screen_param(CHOICES.start + k) as i32
}

pub(crate) unsafe fn choose(k: u32, value: i32) {
    set_screen_param(CHOICES.start + k, value as u32);
}

/// The manager goes to another view of the screen.
pub(crate) unsafe fn no_choices() {
    CHOICES.for_each(|k| set_screen_param(k, 0));
}

/// The pages of a club's menu. A youth team has none: its money and its deals are the club's.
pub(crate) unsafe fn pages(club: u32) -> impl Iterator<Item = &'static Page> {
    let own = club != 0 && !opt_club_youth::is_team(club) && PAGES.iter().any(|p| (p.on)(Club(club))) && exe::human_manager_current_controls_club(club, 0, 1) != 0 && exe::database_is_national_team(club) == 0;
    PAGES.iter().copied().filter(move |p| own && (p.on)(Club(club)))
}

/// The page a view shows.
pub(crate) unsafe fn page_of(club: u32, view: u32) -> Option<&'static Page> {
    pages(club).find(|p| p.view & view != 0)
}

/// The line of a page in the menu, as the game's own (a space before it), into the text at `out`.
pub(crate) unsafe fn page_line(page: &Page, out: u32) {
    let line = bytes(&format!(" {}", tr(page.name.0, page.name.1)));
    core::ptr::copy_nonoverlapping(line.as_ptr(), out as *mut u8, line.len());
}

/// Opens the club's screen on a page.
pub(crate) unsafe fn open_page(club: Club, page: &Page) {
    exe::open_club_squad_screen(club, 0u32, 0, 1, 0);
    set_screen_param(0x1b, page.view as u32);
}

/// An amount as the game shows it, in the player's currency: `ROUNDED` as in the news, `WHOLE` as in the finances.
pub(crate) unsafe fn money(amount: i64, how: u32) -> String {
    let (mut cash, mut text) = ([0u32; 2], [0u8; 200]);
    cash_set_wide(cash.as_mut_ptr() as u32, amount);
    exe::cash_format_money(text.as_mut_ptr() as u32, text.len() as u32, exe::cash_get_display_amount(cash.as_ptr(), how), how);
    central_names::text(text.as_ptr() as u32)
}
pub(crate) const ROUNDED: u32 = 4;
pub(crate) const WHOLE: u32 = 0x22;

/// The greatest of 1, 2, 5, 10, 20... that is not over `most`: a step for the amounts of a page.
pub(crate) fn round_step(most: i64) -> i64 {
    let mut unit = 1;
    while unit * 10 <= most {
        unit *= 10;
    }
    [5, 2, 1].map(|n| n * unit).into_iter().find(|s| *s <= most).unwrap_or(1)
}

/// A text in the game's language.
pub(crate) unsafe fn tr(en: &'static str, pt: &'static str) -> &'static str {
    if language() == Lang::Pt { pt } else { en }
}

/// A text of some lines on the game's dark panel, between two heights.
pub(crate) unsafe fn note(top: i32, bottom: i32, text: &str) {
    let lines = ((bottom - top - 0x10) / exe::font_get_height(3)).max(1) as u32;
    tel26_text_area([0x6e, top as u32, 0x30c, bottom as u32, 2, 0, lines, 3, colour_word(G_GUI_COLOUR_PALE_GREY) as u32, bytes(text).as_ptr() as u32, 0]);
}

/// The lines of a page over the game's dark panel, as in its money views.
pub(crate) struct Table {
    area: u32,
    /// How many there are room for.
    pub(crate) lines: u32,
}

impl Table {
    /// Between two heights, with columns of these widths (parts of the whole).
    pub(crate) unsafe fn new(top: i32, bottom: i32, widths: &[u8]) -> Table {
        let add_area: DisplayListFn = core::mem::transmute(FN_DISPLAY_ADD_AREA as usize);
        let lines = ((bottom - top - 0x10) / exe::font_get_height(3)).max(1) as u32;
        let mut widths = widths.to_vec();
        let area = |right: u32, how: u32, widths: &mut Vec<u8>| add_area(current_human_display(), 0x6e, top as u32, right, bottom as u32, widths.len() as u32, widths.as_mut_ptr() as u32, lines, 0, how, 0, u32::MAX);
        area(0x30c, 2, &mut widths); // the panel
        Table { area: area(0x302, 1, &mut widths), lines }
    }

    /// A text on the left of its column, or on its right.
    pub(crate) unsafe fn text(&self, column: u32, line: u32, right: bool, colour: u32, text: &str) {
        let cell: ListCellTextFn = core::mem::transmute(FN_SCREENMANAGER_ADD_AREA_TEXT as usize);
        cell(SCREEN_MANAGER, self.area, column, line, 1, colour_word(G_GUI_COLOUR_BLACK), if right { 0x40 } else { 1 }, 3, colour_word(colour), bytes(text).as_ptr() as u32);
    }

    /// A line of titles, in orange over a line.
    pub(crate) unsafe fn titles(&self, titles: &[&str]) {
        for (k, title) in titles.iter().enumerate() {
            self.text(k as u32, 0, k > 0, G_GUI_COLOUR_ORANGE, title);
        }
        let add_line: DisplayLineFn = core::mem::transmute(FN_DISPLAY_ADD_ITEM as usize);
        add_line(current_human_display(), 1, 0x7d, 0, 0x2fd, 0, 0, 1, 0xc400, colour_word(G_GUI_COLOUR_ORANGE), 0, 0, 0, 0, 0, 0, 0, 0, self.area);
    }

    /// A button in a cell.
    pub(crate) unsafe fn button(&self, column: u32, line: u32, text: &str, id: u32, value: u32) {
        exe::screenmanager_add_area_button(SCREEN_MANAGER, self.area, column as u32, line as u32, 0x30, colour_word(G_GUI_COLOUR_GREY), 0xc, 2, colour_word(G_GUI_COLOUR_PALE_GREY), bytes(text).as_ptr() as u32, id, value);
    }

    /// A text that is a button, as the game's own lists have them.
    pub(crate) unsafe fn link(&self, column: u32, line: u32, right: bool, colour: u32, text: &str, id: u32, value: u32) {
        let cell: ListCellFn = core::mem::transmute(FN_SCREENMANAGER_ADD_AREA_BUTTON as usize);
        cell(SCREEN_MANAGER, self.area, column, line, 1, colour_word(G_GUI_COLOUR_BLACK), if right { 0x40 } else { 1 }, 3, colour_word(colour), bytes(text).as_ptr() as u32, id as u32, value as u32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One test for what is kept: the tests run together and there is one keeper.
    #[test]
    fn what_a_career_keeps() {
        forget();
        assert_eq!(written(), None, "a career that keeps nothing has no file");
        let day = Day::new(29, 2, 2004);
        keep("sponsors", object([("paid", day_json(day)), ("amount", 3_220_612i64.into())]));
        keep("tickets", Json::from(vec![1i64.into()]));
        keep("tickets", Json::Null);
        let file = written().unwrap();
        forget();
        read(file.as_bytes()).unwrap();
        assert_eq!(recall("sponsors", |s| (json_day(s.get("paid")), s.get("amount").int())), (Some(day), Some(3_220_612)));
        assert!(recall("tickets", Json::is_null));
        // a member of another version comes and goes as it is, a file of a form this one does not know does not come in
        read(br#"{"version": 1, "club": {"later": {"a": [1, 2]}}}"#).unwrap();
        assert!(written().unwrap().contains("\"later\""));
        assert!(read(br#"{"version": 2, "club": {}}"#).is_err() && read(b"{").is_err());
        forget();
    }

    #[test]
    fn the_steps_of_a_page() {
        assert_eq!([10_000_000, 5_200_000, 26_000, 1_999, 9, 1, 0].map(round_step), [10_000_000, 5_000_000, 20_000, 1_000, 5, 1, 1]);
    }

    #[test]
    fn each_has_its_own_place() {
        assert!(PAGES.iter().all(|p| p.view.is_power_of_two() && p.view & VIEWS != 0));
        let mut views: Vec<u32> = PAGES.iter().map(|p| p.view).chain(NEWS.iter().map(|n| n.kind << 16)).collect();
        views.sort_unstable();
        assert!(views.windows(2).all(|w| w[0] != w[1]));
    }
}
