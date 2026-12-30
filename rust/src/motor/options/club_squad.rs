//! The squad tab of the human's club. A team kept under a name (option `squad_presets`): the tactic with all its
//! instructions, and the line-up with the bench, the captain and the takers, for the first team and for the reserves; the
//! manager puts it back with a click. And a second thing told of each player in the positions view, beside the one that
//! sorts the list (option `squad_second_column`). On the screen that enters the players in a European competition, which of
//! them the list shows (option `euro_squad_filter`).
use super::central_names::text as from_game;
use super::opt_club::{keep, keep_of, note, recall, recall_of, tr, Table};
use super::*;
use cm0102_central::database::bytes;
use cm0102_central::json::{object, Json};

pub(crate) static OPTIONS: &[GameOption] = &[
    GameOption { key: "squad_presets", label: "Teams kept by name", choices: OFF_ON },
    GameOption { key: "squad_second_column", label: "Second column of the squad", choices: OFF_ON },
    GameOption { key: "euro_squad_filter", label: "Filter of the European list", choices: OFF_ON },
];

/// The ids of the items: in the tab, a kept team, the screen that keeps one, the second column; in that screen, the rest.
const USE: u32 = 0x640;
const OPEN: u32 = 0x641;
const COLUMN: u32 = 0x642;
const ENTRY: u32 = 0x643;
const PICK: u32 = 0x644;
const CANCEL: u32 = 0x645;
const DELETE: u32 = 0x646;
const SAVE: u32 = 0x647;
/// On the screen of the European list: whom it shows.
const SHOW: u32 = 0x648;

// The teams kept: under the club, a list in the order they were saved.

const TEAMS: &str = "teams";
/// How many for the first team, and as many for the reserves.
const MOST: u32 = 10;
/// The letters of a name.
const LONGEST: u32 = 24;

/// The parts of a tactic that are its own: the names, the places and the instructions, then the shape and the orders of
/// each place. Between them come the opponents marked by name, of one match, and what the game works out from the places.
const PARTS: [core::ops::Range<u32>; 2] = [0..formation_fields::DESIGNATED_PEOPLE, formation_fields::FORMATION_MASK..formation_fields::SIZE];
/// The people of the line-up's row: twenty places, the captain, two playmakers and ten takers; then the order of the kicks.
const PEOPLE: u32 = (tactics_row::SHOOTOUT_ORDER - tactics_row::SELECTION) / 4;
const ROW: u32 = 0x91;

#[derive(Clone, PartialEq, Debug)]
struct Team {
    name: String,
    reserves: bool,
    tactic: Vec<u8>,
    /// Each with the day he was born, for the number of who gives up goes to somebody else; -1 is nobody.
    people: Vec<[i32; 2]>,
    order: Vec<u8>,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    let digits: Vec<u8> = text.chars().map(|c| c.to_digit(16).map(|d| d as u8)).collect::<Option<_>>()?;
    (digits.len() % 2 == 0).then(|| digits.chunks(2).map(|d| d[0] << 4 | d[1]).collect())
}

impl Team {
    fn json(&self) -> Json {
        let people: Vec<Json> = self.people.iter().flatten().map(|n| (*n as i64).into()).collect();
        object([("name", self.name.as_str().into()), ("reserves", self.reserves.into()), ("tactic", hex(&self.tactic).into()), ("people", people.into()), ("order", hex(&self.order).into())])
    }

    /// `None` for one that is not whole.
    fn read(v: &Json) -> Option<Team> {
        let numbers: Vec<i32> = v.get("people").arr().iter().filter_map(|n| n.int().map(|n| n as i32)).collect();
        let team = Team { name: v.get("name").str()?.to_string(), reserves: v.get("reserves").bool()?, tactic: unhex(v.get("tactic").str()?)?, people: numbers.chunks_exact(2).map(|p| [p[0], p[1]]).collect(),
            order: unhex(v.get("order").str()?)? };
        (team.tactic.len() == (PARTS.iter().map(|p| p.len()).map(|x| x as u32).sum::<u32>() as usize) && team.people.len() == (PEOPLE as usize) && team.order.len() == ((ROW - tactics_row::SHOOTOUT_ORDER) as usize)).then_some(team)
    }

    /// The row of the line-up as it goes back: `here` says whether somebody is still who he was, and in the squad; the place of
    /// who is not stays empty.
    fn row(&self, tactic: i16, here: impl Fn([i32; 2]) -> bool) -> [u8; ROW as usize] {
        let mut row = [0xffu8; ROW as usize];
        row[..tactics_row::SELECTION as usize].copy_from_slice(&tactic.to_le_bytes());
        for (k, person) in self.people.iter().enumerate().filter(|(_, p)| p[0] >= 0 && here(**p)) {
            row[(tactics_row::SELECTION + ((4 * k) as u32)) as usize..][..4].copy_from_slice(&person[0].to_le_bytes());
        }
        row[tactics_row::SHOOTOUT_ORDER as usize..].copy_from_slice(&self.order);
        row
    }
}

/// The list with a team in it: in the place of the one of the same name and side, or at the end. False: there is no room.
fn put(all: &mut Vec<Team>, team: Team) -> bool {
    let same = |t: &Team| t.reserves == team.reserves && t.name.to_lowercase() == team.name.to_lowercase();
    if let Some(k) = all.iter().position(same) {
        all[k] = team;
    } else if all.iter().filter(|t| t.reserves == team.reserves).count() < (MOST as usize) {
        all.push(team);
    } else {
        return false;
    }
    true
}

unsafe fn teams(club: Club) -> Vec<Team> {
    recall_of(TEAMS, club).arr().iter().filter_map(Team::read).collect()
}

unsafe fn keep_teams(club: Club, all: &[Team]) {
    keep_of(TEAMS, club, if all.is_empty() { Json::Null } else { all.iter().map(Team::json).collect::<Vec<_>>().into() });
}

unsafe fn born(p: Staff) -> i32 {
    p.date_of_birth_year() as i32 * 1000 + p.date_of_birth() as i32
}

/// Somebody has another day of birth from now on (the editor): the kept teams go on knowing him.
pub(crate) unsafe fn born_again(who: i32, was: i64, born: i64) {
    for (_, club) in opt_club::human_clubs() {
        let mut all = teams(club);
        let mut his: Vec<&mut [i32; 2]> = all.iter_mut().flat_map(|team| team.people.iter_mut()).filter(|p| **p == [who, was as i32]).collect();
        if !his.is_empty() {
            his.iter_mut().for_each(|p| p[1] = born as i32);
            keep_teams(club, &all);
        }
    }
}

/// The tactic the club of a human manager has in use for the first team or for the reserves.
unsafe fn tactic_in_use(club: Club, reserves: bool) -> u32 {
    let manager = club.manager();
    if manager.is_null() {
        return 0;
    }
    exe::human_manager_select_tactic_slot(read_usize(G_HUMAN_MANAGER), reserves as i32, club, manager);
    exe::human_manager_get_active_tactic(read_usize(G_HUMAN_MANAGER), manager)
}

unsafe fn row_in_use(club: Club, reserves: bool) -> Option<[u8; ROW as usize]> {
    let mut row = [0u8; ROW as usize];
    (read_tactics_row(read_usize(G_TACTICS), club.addr(), row.as_mut_ptr(), reserves as u32) != 0).then_some(row)
}

/// The team as it is now, under a name.
unsafe fn team_now(club: Club, reserves: bool, name: &str) -> Option<Team> {
    let (row, tactic) = (row_in_use(club, reserves)?, tactic_in_use(club, reserves));
    if tactic == 0 {
        return None;
    }
    let person = |id: i32| if id < 0 { [-1, 0] } else { [id, born(staff_at(id as i32))] };
    let people = row[tactics_row::SELECTION as usize..tactics_row::SHOOTOUT_ORDER as usize].chunks_exact(4).map(|b| person(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))).collect();
    let tactic = PARTS.iter().flat_map(|p| core::slice::from_raw_parts((tactic + p.start) as *const u8, p.len()).to_vec()).collect();
    Some(Team { name: name.to_string(), reserves, tactic, people, order: row[tactics_row::SHOOTOUT_ORDER as usize..].to_vec() })
}

/// Puts a kept team in use: the tactic, then the line-up with who is still in the squad.
unsafe fn put_in_use(club: Club, team: &Team) {
    let (Some(before), tactic) = (row_in_use(club, team.reserves), tactic_in_use(club, team.reserves)) else { return };
    if tactic == 0 {
        return;
    }
    let mut from = 0;
    for part in &PARTS {
        core::ptr::copy_nonoverlapping(team.tactic[from..].as_ptr(), (tactic + part.start) as *mut u8, part.len());
        from += part.len();
    }
    exe::formation_build_position_lookup(tactic);
    let squad: Vec<Staff> = (0..50).map(|k| Staff(read_usize(club.addr() + club::SQUAD + 4 * k))).filter(|p| !p.is_null()).collect();
    let here = |[id, day]: [i32; 2]| squad.iter().any(|p| read_i32(p.addr()) == id && !p.player().is_null() && born(*p) == day);
    let row = team.row(i16::from_le_bytes([before[0], before[1]]), here);
    write_tactics_row(read_usize(G_TACTICS), club.addr(), row.as_ptr(), team.reserves as u32);
    drop_undo_copies(read_usize(G_TACTICS), club.addr(), team.reserves as u32);
    let gone = team.people.iter().take(20).filter(|p| p[0] >= 0 && !here(**p)).count();
    linha(&format!("squad: the team \"{}\" of club {} is in use, {} of its players gone", team.name, read_u32(club.addr()), gone));
}

/// For the tests: the team of the day is kept under the name of its month, and that of three months before comes back.
pub(crate) unsafe fn by_itself(club: Club, month: i32) {
    if !option_on!("squad_presets") {
        return;
    }
    let mut all = teams(club);
    if team_now(club, false, &month.to_string()).is_some_and(|team| put(&mut all, team)) {
        keep_teams(club, &all);
    }
    if let Some(team) = all.iter().find(|team| team.name == ((month + 8) % 12 + 1).to_string()) {
        put_in_use(club, team);
    }
}

// The tab.

/// The text of an item of a menu, where the game writes its own.
unsafe fn say(text: &str) {
    let text = bytes(text);
    core::ptr::copy_nonoverlapping(text.as_ptr(), INFO_TAB_TEXT as *mut u8, text.len());
}

/// In the menus of the tab, between those of the list and "Clear Squad": the kept teams.
pub(crate) unsafe fn menus(t: &SquadTab, top: i32) {
    if !option_on!("squad_presets") || exe::human_manager_current_controls_club(t.club, 0, 1) == 0 {
        return;
    }
    let bar = t.add_area([0x16d, top as u32, 0x20d, (top + 0x14) as u32, 1, 0, 1, 0, 1, 0, u32::MAX]);
    say(tr("Saved Teams", "Times Salvos"));
    let button = t.button(bar, 0, 0, 0x30, squad_colour(0xae317e), 0xc, 1, squad_colour(0xae3184), INFO_TAB_TEXT, 0, 0);
    let menu = t.add_area([0, 0, 0, 0, 0, 0, 0, 0, 0x130, squad_colour(0xae31aa), button]);
    let all = teams(Club(t.club));
    for (k, team) in all.iter().enumerate().filter(|(_, team)| team.reserves == (t.reserves != 0)) {
        say(&format!(" {}", team.name));
        t.menu_item(menu, false, USE, k as u32);
    }
    if all.iter().any(|team| team.reserves == (t.reserves != 0)) {
        t.separator(menu);
    }
    say(tr(" Save or Delete", " Salvar ou Apagar"));
    t.menu_item(menu, false, OPEN, 0);
}

/// The answer to an item of these on the tab; `None` for another.
pub(crate) unsafe fn answer(widget: u32, club: Club, reserves: bool) -> Option<i32> {
    let value = club_screen_data(widget);
    match club_tabs_action(widget as i16) as u32 {
        USE => {
            if let Some(team) = teams(club).get(value as u32 as usize).filter(|team| team.reserves == reserves) {
                put_in_use(club, team);
            }
            Some(-11)
        }
        OPEN => {
            open(club, reserves);
            Some(-4)
        }
        COLUMN => {
            choose(value);
            Some(-11)
        }
        _ => None,
    }
}

// The screen that keeps a team: its name, and those there are, to write over one or to take it away.

/// The name being written: the game writes each letter here.
static NAME: [core::sync::atomic::AtomicU8; (LONGEST + 8) as usize] = [const { core::sync::atomic::AtomicU8::new(0) }; (LONGEST + 8) as usize];
/// The club and the side whose screen it was written on: another manager's screen, open at the same time, begins with none.
static NAME_OF: AtomicU32 = AtomicU32::new(u32::MAX);

unsafe fn written() -> String {
    from_game(NAME.as_ptr() as u32).trim().to_string()
}

unsafe fn write_name(name: &str) {
    let name = bytes(name);
    NAME.iter().enumerate().for_each(|(k, b)| b.store(name.get(k).copied().filter(|_| k < (LONGEST as usize)).unwrap_or(0), Relaxed));
}

unsafe fn open(club: Club, reserves: bool) {
    if exe::screenmanager_open_screen(SCREEN_MANAGER, build as *const () as u32, answer_name as *const () as u32, 1, 0u32, 0) != 0 {
        set_screen_param(0, club.addr());
        set_screen_param(1, reserves as u32);
        write_name("");
    }
}

/// The teams of the screen's side, and the place in it of the one of the written name.
unsafe fn listed() -> (Vec<Team>, Option<u32>) {
    let all: Vec<Team> = teams(Club(get_screen_param(0))).into_iter().filter(|t| t.reserves == (get_screen_param(1) != 0)).collect();
    let name = written().to_lowercase();
    let same = all.iter().position(|t| t.name.to_lowercase() == name);
    (all, same.map(|x| x as u32))
}

unsafe extern "C" fn build() {
    let (club, reserves) = (Club(get_screen_param(0)), get_screen_param(1) != 0);
    let of = read_u32(club.addr()) << 1 | reserves as u32;
    if NAME_OF.swap(of, Relaxed) != of {
        write_name("");
    }
    let (all, same) = listed();
    let (mut fore, mut back) = (0u32, 0u32);
    exe::background_set_random_picture();
    exe::database_get_club_kit_colours(club, 1, &mut fore, &mut back);
    exe::screenmanager_add_screen_title(G_SCREEN_MANAGER, back, fore, bytes(&opt_club_scouts::club_name(club)).as_ptr() as u32);
    exe::screenmanager_add_screen_subtitle(G_SCREEN_MANAGER, bytes(if reserves { tr("Saved Teams of the Reserves", "Times Salvos dos Reservas") } else { tr("Saved Teams", "Times Salvos") }).as_ptr() as u32, 1);
    let line = exe::font_get_height(3);
    let under = 0x8c + 4 * line + 0x10;
    note(0x8c, under, tr("Write a name to save the team as it is now: the tactic, the eleven and the bench, the captain, and who takes the free kicks, the corners and the penalties. Click a saved team to write over it or to delete it.",
        "Escreva um nome para salvar o time como está agora: a tática, os titulares e os reservas, o capitão e quem bate as faltas, os escanteios e os pênaltis. Clique num time salvo para salvar por cima dele ou apagar."));
    let entry = under + 0xa;
    tel26_add_item(current_human_display(), [0x80018, 0x6e, entry as u32, 0x30c, (entry + 0x24) as u32, 0, 0, 0x22, job_colour(JOB_COLOUR_BE04), 0, 0xc, 4, job_colour(JOB_COLOUR_3184), NAME.as_ptr() as u32, LONGEST as u32, ENTRY, 0,
        u32::MAX]);
    let table = Table::new(entry + 0x2e, 0x221, &[3, 2]);
    table.titles(&[tr("  Saved teams", "  Times salvos"), tr("Tactic", "Tática")]);
    for (k, team) in all.iter().enumerate() {
        let colour = if same == Some(k as u32) { G_GUI_COLOUR_YELLOW } else { G_GUI_COLOUR_PALE_GREY };
        table.link(0, (k + 1) as u32, false, colour, &format!("  {}", team.name), PICK, k as u32);
        table.text(1, (k + 1) as u32, true, colour, &from_game(team.tactic.as_ptr() as u32));
    }
    exe::menubar_build(4, 0);
    let widths: [u8; 4] = [2, 1, 1, 0];
    let bar = tel26_add_area(current_human_display(), [0x64, 0x22b, 0x316, 0x24e, 3, widths.as_ptr() as u32, 1, 0, 1, back, u32::MAX]);
    let (grey, pale) = (job_colour(JOB_COLOUR_317E), job_colour(JOB_COLOUR_3184));
    let room = !written().is_empty() && (same.is_some() || all.len() < (MOST as usize));
    let save = if same.is_some() { tr("Replace", "Substituir") } else { tr("Save", "Salvar") };
    for (column, words, id, on) in [(0, tr("Back", "Voltar"), CANCEL, true), (1, tr("Delete", "Apagar"), DELETE, same.is_some()), (2, save, SAVE, room)] {
        let words = bytes(words);
        if on {
            tel26_area_button([bar, column, 0, 0x30, grey, 0xc, 3, pale, words.as_ptr() as u32, id, 0]);
        } else {
            tel26_area_text([bar, column, 0, 0x30, grey, 0x2c, 3, pale, words.as_ptr() as u32]);
        }
    }
}

unsafe extern "C" fn answer_name(raw: u32) -> i32 {
    let (club, reserves) = (Club(get_screen_param(0)), get_screen_param(1) != 0);
    match tel26_item_id(raw as i16) as u32 {
        ENTRY => -11,
        PICK => {
            if let Some(team) = listed().0.get(tel26_item_value(raw as i16) as u32 as usize) {
                write_name(&team.name);
            }
            -11
        }
        CANCEL => -9,
        DELETE => {
            let name = written().to_lowercase();
            let left: Vec<Team> = teams(club).into_iter().filter(|t| t.reserves != reserves || t.name.to_lowercase() != name).collect();
            keep_teams(club, &left);
            write_name("");
            -11
        }
        SAVE => {
            let mut all = teams(club);
            let team = team_now(club, reserves, &written()).filter(|t| !t.name.is_empty());
            if team.is_some_and(|team| put(&mut all, team)) {
                keep_teams(club, &all);
                -9
            } else {
                -11
            }
        }
        _ => manager_menu_bar(raw),
    }
}

// The second column.

const SECOND: &str = "squad_column";

/// What it may tell, by the game's own bits of "Sort By": those whose text is short.
const COLUMNS: [(u32, &str, &str); 8] = [(0x20, "Squad Number", "Numeração"), (0x80, "Form", "Forma"), (0x100, "Morale", "Moral"), (0x200, "Condition", "Condição"), (0x2000, "Nationality", "Nacionalidade"),
    (0x4000, "Age", "Idade"), (0x80000, "Value", "Valor"), (0x800000, "Average Rating", "Nota Média")];

/// The widths of a player's five columns, as many times as there are players in a line: the four of the game (12, 10, 60, 32)
/// with room made for one more, nearly all of it from the name.
pub(crate) static WIDTHS: [u8; 15] = [12, 10, 42, 31, 19, 12, 10, 42, 31, 19, 12, 10, 42, 31, 19];
const WHOLE: i32 = 12 + 10 + 60 + 32;

/// The font of the names beside a second column: the list's own (3) at 1920x1080, one that takes less room at 800x600.
pub(crate) unsafe fn name_font() -> u32 {
    if read_u8(0x45c018) > 4 { 3 } else { 2 }
}

/// The room for text in a column of the list, when it is long and has a scroll bar.
unsafe fn room(column: i32) -> i32 {
    let players_in_a_line = read_u8(0x45c018) as i32 / 4 + 1; // 4, or 8 in the 1080 exe
    (0x2f6 - 0x6e) / players_in_a_line * WIDTHS[(column as u32 % 5) as usize] as i32 / WHOLE - 4
}

/// The font for the game's text in a cell beside a second column: the game leaves out the words that do not fit.
pub(crate) unsafe fn cell_font(view: u32, column: i32, font: u32) -> u32 {
    if second(view).is_some() { central_table::fits(&bytes(&from_game(INFO_TAB_TEXT)), room(column), font) } else { font }
}

/// The name in the game's text, cut to its place beside a second column: the game shows nothing of one that is too long.
pub(crate) unsafe fn fit_name() {
    let room = room(2);
    let name = from_game(INFO_TAB_TEXT);
    let fits = |text: &str| central_table::width(name_font(), &bytes(text)) <= room;
    if fits(&name) {
        return;
    }
    let letters: Vec<char> = name.chars().collect();
    let cut = |n: usize| format!("{}...", letters[..n as usize].iter().collect::<String>().trim_end());
    say(&(1..letters.len()).rev().map(cut).find(|text| fits(text)).unwrap_or_default());
}

/// The manager of the screen, by his place among the sixteen: each has his own choice.
unsafe fn chooser() -> String {
    let manager = tel26_slot_manager();
    if manager.is_null() { 0 } else { read_i32(manager.addr()) - read_i32(G_STAFF_COUNT) + 16 }.to_string()
}

/// What he chose. (Until 25/12/2026 the career kept one, for all of them.)
fn chosen(kept: &Json, who: &str) -> Option<i64> {
    kept.int().or(kept.get(who).int())
}

/// The same with his choice of now; the one he had, chosen again, is no longer.
fn with_choice(kept: &Json, who: &str, value: i64) -> Json {
    let again = chosen(kept, who) == Some(value);
    let mut all = if kept.int().is_some() || kept.is_null() { object([]) } else { kept.clone() };
    if again { all.remove(who) } else { all.set(who, value) };
    if all.members().is_empty() { Json::Null } else { all }
}

unsafe fn choose(value: u32) {
    let who = chooser();
    keep(SECOND, recall(SECOND, |kept| with_choice(kept, &who, value as i64)));
}

/// The one the manager chose, for the positions view.
pub(crate) unsafe fn second(view: u32) -> Option<u32> {
    if view & 1 == 0 || !option_on!("squad_second_column") {
        return None;
    }
    let who = chooser();
    recall(SECOND, |kept| chosen(kept, &who)).and_then(|bit| COLUMNS.iter().map(|c| c.0).find(|c| *c as i64 == bit))
}

unsafe fn column_name(t: &SquadTab, (bit, en, pt): (u32, &'static str, &'static str)) -> &'static str {
    if bit == 0x2000 && exe::nationalteams_is_national_or_all_star_team(read_usize(G_NATIONAL_TEAMS), t.club) != 0 { tr("Club", "Clube") } else { tr(en, pt) }
}

/// At the end of the "Sort By" menu: what else to tell of each; and it goes in the title.
pub(crate) unsafe fn sort_menu(t: &mut SquadTab, menu: u32) {
    if !option_on!("squad_second_column") {
        return;
    }
    let chosen = second(t.view);
    t.separator(menu);
    say(tr(" And Show:", " E Mostrar:"));
    t.add_item([1, 0, 0, 0, 0, 0, 0, 0x10, squad_colour(0xae31aa), squad_colour(0xaebdec), 1, 1, squad_colour(0xaebdd4), INFO_TAB_TEXT as u32, 0, 0, 0, menu]);
    for column in COLUMNS {
        let name = column_name(t, column);
        say(&format!(" {name}"));
        t.menu_item(menu, chosen == Some(column.0), COLUMN, column.0);
        if chosen == Some(column.0) {
            let title = bytes(&format!("{} {} {}", from_game(t.title.as_ptr() as u32), tr("and", "e"), name));
            let room = title.len().min(t.title.len() - 1);
            t.title[..room].copy_from_slice(&title[..room]);
            t.title[room] = 0;
        }
    }
}

// The European list.

/// The parameter of its screen that says whom it shows: 0 everybody (as it opens), 1 the first team, 2 the others.
const SHOWN: u32 = 0x28;

/// Its menu, between those of the list and "Auto".
pub(crate) unsafe fn euro_menu() {
    if !option_on!("euro_squad_filter") {
        return;
    }
    let (display, shown) = (current_human_display(), get_screen_param(SHOWN));
    let (grey, pale, back, yellow) = (squad_colour(0xae317e), squad_colour(0xae3184), squad_colour(0xae31aa), squad_colour(0xaebdec));
    let bar = tel26_add_area(display, [0x16d, 0x91, 0x20d, 0xa5, 1, 0, 1, 0, 1, 0, u32::MAX]);
    say([tr("Show: Everybody", "Mostrar: Todos"), tr("Show: First Team", "Mostrar: Principal"), tr("Show: The Others", "Mostrar: Os Outros")][shown.min(2) as usize]);
    let button = tel26_area_button([bar, 0, 0, 0x30, grey, 0xc, 1, pale, INFO_TAB_TEXT as u32, 0, 0]);
    let menu = tel26_add_area(display, [0, 0, 0, 0, 0, 0, 0, 0, 0x130, back, button]);
    for (k, line) in [tr(" Everybody", " Todos"), tr(" First Team", " Time Principal"), tr(" The Others", " Os Outros")].iter().enumerate() {
        say(line);
        tel26_add_item(display, [if k == (shown as usize) { 0x2002 } else { 2 }, 0, 0, 0, 0, 0, 0, 0x10, back, yellow, 1, 1, squad_colour(0xaebdea), INFO_TAB_TEXT as u32, 0, SHOW, k as u32, menu]);
    }
}

/// The squad of the list (50 places) with only whom it shows; `None`: all of it.
pub(crate) unsafe fn euro_shown(squad: u32) -> Option<[u32; 50]> {
    let shown = get_screen_param(SHOWN);
    let first = |p: u32| Staff(p).playing_squad() & (playing_squad::FIRST_TEAM | playing_squad::RESERVES) == playing_squad::FIRST_TEAM;
    let kept = |p: u32| if p != 0 && first(p) == (shown == 1) { p } else { 0 };
    (option_on!("euro_squad_filter") && matches!(shown, 1 | 2)).then(|| core::array::from_fn(|k| kept(read_usize(squad + ((4 * k) as u32)))))
}

/// The answer to its menu; false for another item.
pub(crate) unsafe fn euro_answer(id: u16, value: u32) -> bool {
    if id as u32 != SHOW {
        return false;
    }
    set_screen_param(SHOWN, value as u32);
    set_screen_param(7, 0); // the list from its first line
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn team(name: &str, reserves: bool) -> Team {
        let tactic = (0..PARTS.iter().map(|p| p.len()).sum::<usize>()).map(|k| (k * 7) as u8).collect();
        Team { name: name.into(), reserves, tactic, people: (0..PEOPLE as i32).map(|k| if k % 5 == 4 { [-1, 0] } else { [k + 100, 1_980_001 + k] }).collect(), order: (0..11).collect() }
    }

    #[test]
    fn a_team_goes_to_the_save_and_back() {
        assert_eq!((PEOPLE, PARTS[0].len() + PARTS[1].len()), (33, 1575));
        let one = team("Titular, fora de casa", false);
        assert_eq!(Team::read(&Json::parse(&one.json().text()).unwrap()), Some(one.clone()));
        let mut cut = one.json();
        cut.set("tactic", "00ff");
        assert_eq!(Team::read(&cut), None, "one that is not whole is not put in use");
        assert_eq!((unhex("0aff"), unhex("0a1"), unhex("zz")), (Some(vec![10, 255]), None, None));
    }

    #[test]
    fn who_left_leaves_his_place_empty() {
        let row = team("A", false).row(7, |[id, day]| id != 101 && (id != 102 || day == 0));
        let at = |k: u32| i32::from_le_bytes(row[(2 + 4 * k) as usize..(6 + 4 * k) as usize].try_into().unwrap());
        assert_eq!((row[0], at(0), at(1), at(2), at(3), at(4), at(32)), (7, 100, -1, -1, 103, -1, 132));
        assert_eq!(row[tactics_row::SHOOTOUT_ORDER as usize..], [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
    }

    #[test]
    fn a_name_is_one_team_and_there_is_an_end_to_them() {
        let mut all = Vec::new();
        assert!((0..MOST).all(|k| put(&mut all, team(&k.to_string(), false))) && !put(&mut all, team("more", false)));
        assert!(put(&mut all, team("more", true)), "the reserves have their own");
        assert!(put(&mut all, Team { order: vec![9; 11], ..team("3", false) }) && all.len() == ((MOST + 1) as usize) && all[3].order[0] == 9);
    }

    #[test]
    fn each_manager_has_his_second_column() {
        let one = with_choice(&Json::Null, "0", 0x80);
        let both = with_choice(&one, "1", 0x200);
        assert_eq!([(&one, "0"), (&one, "1"), (&both, "0"), (&both, "1")].map(|(kept, who)| chosen(kept, who)), [Some(0x80), None, Some(0x80), Some(0x200)]);
        assert_eq!((chosen(&with_choice(&both, "1", 0x200), "1"), with_choice(&one, "0", 0x80)), (None, Json::Null), "the same again takes it away");
        let old = Json::from(0x100i64); // a save of before
        assert_eq!((chosen(&old, "3"), with_choice(&old, "3", 0x100), chosen(&with_choice(&old, "3", 0x20), "3")), (Some(0x100), Json::Null, Some(0x20)));
    }

    #[test]
    fn the_second_column_takes_no_room_from_the_others() {
        assert!(WIDTHS.chunks(5).all(|w| w[..2] == [12, 10] && w.iter().map(|w| *w as i32).sum::<i32>() == WHOLE));
    }
}