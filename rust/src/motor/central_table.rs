//! The Table tab of a competition whose file says how its tables come on the screen (docs/COMPETITION_FILES.md
//! §3.8): the lines, with their colours, letters and names (`lines`, or the older `zones`), the columns and the groups of a
//! stage (`show`), each on a screen of its own or all of them, picked from a list. What goes in each row is worked out by
//! `cm0102_central::table_view`, which the editor draws by too; here it goes on the game's screen. A competition without such
//! a file has the game's own drawing (`comp_screens_draw_league_table_tab`).

use super::central_play::Play;
use super::*;
use cm0102_central::database::bytes;
use cm0102_central::json::Json;
use cm0102_central::lang::pick;
use cm0102_central::season::{stage_value, value};
use cm0102_central::table_view::{cups, game_lines, in_a_cup, line_of, lines_with, Column, Groups, Line, Mark, Rgb, Stroke, View, What, COUNTS, FIRST_COLUMN};
use core::ops::Range;
use std::sync::Arc;

/// Where a table keeps the four counts of its bands, in the order of `COUNTS`.
const BANDS: [u32; 4] = [league::PROMOTED_COUNT, league::PROMOTION_PLAYOFF_COUNT, league::RELEGATION_PLAYOFF_COUNT, league::RELEGATED_COUNT];

/// The sides of the area of the table on the screen, its margin, and the bar it scrolls by.
const LEFT: i32 = 0x6e;
const RIGHT: i32 = 0x30c;
const MARGIN: i32 = 2;
const SCROLL_BAR: i32 = 0x16;
/// The height of a row of the names of the lines.
const NAMES_ROW: i32 = 0x12;

/// Where the letters beside the clubs of a table come from.
enum Letters {
    /// The lines of the file.
    Lines,
    /// The older `zones`: the game's letters, by them.
    Zones([i32; 4]),
    /// The game's own, by the status of each club.
    Game,
}

struct Table {
    table: League,
    /// The name it goes by among the groups.
    name: Vec<u8>,
    lines: Vec<Line>,
    letters: Letters,
}

/// What the tab shows: all the groups of a stage, or one table.
pub(crate) struct Shown {
    view: View,
    /// For one table, or for one of the groups by itself.
    alone: View,
    tables: Vec<Table>,
    all: bool,
}

static NONE: Json = Json::Null;

/// What says how the tables of a competition come: the file of the folder as it is now, when it has one, for the career's own
/// stays in the save (`central_store::on_the_screen`); then the career's.
struct Says {
    play: Play,
    now: Option<Arc<Json>>,
}

impl Says {
    unsafe fn of(comp: League) -> Option<Says> {
        if !central::any() || comp.is_null() {
            return None;
        }
        let play = Play::at(comp.addr())?;
        let now = central_store::on_the_screen(play.id);
        (now.is_some() || central::edited(play.id)).then_some(Says { play, now })
    }

    /// A member of `table`.
    fn table(&self, member: &str) -> &Json {
        let file = self.now.as_ref().unwrap_or(&self.play.file);
        value(file, &format!("table.{member}"), &self.play.season).unwrap_or(&NONE)
    }

    /// A member of an item of the stages; the folder's file has to have the same stage there.
    fn stage(&self, item: u32, member: &str) -> &Json {
        let of = |file: &Json, member: &str| file.at(&format!("stages.{item}.{member}")).clone();
        let same = |now: &Json| ["type", "stage"].iter().all(|m| of(now, m) == of(&self.play.file, m));
        let file = self.now.as_ref().filter(|now| same(now)).unwrap_or(&self.play.file);
        stage_value(file, item as usize, member, &self.play.season).filter(|v| v.str() != Some("parent")).unwrap_or(&NONE)
    }

    /// `lines` or `show` of a table: its stage's own; the table's, for the ones the clubs start the season in; and how they are
    /// shown holds for the later stages that do not say it.
    unsafe fn said(&self, comp: League, table: League, member: &str) -> &Json {
        let own = self.play.item_of(comp, table).map_or(&NONE, |item| self.stage(item, member));
        let first = || table.addr() == comp.addr() || central_stages::tables(comp).iter().chain(&central_stages::shown_groups(comp)).any(|t| t.addr() == table.addr());
        if own.is_null() && (member == "show" || first()) { self.table(member) } else { own }
    }

    /// What the screen of a table's stage opens on, when it has groups.
    unsafe fn groups(&self, comp: League, table: League) -> Groups {
        let older = if self.table("screen").str() == Some("groups") { Groups::Together } else { Groups::One };
        View::new(Vec::new(), self.said(comp, table, "show"), older).groups
    }
}

/// The groups of a stage, for the list they are picked from.
pub(crate) struct List {
    /// The screen opens on all of them, not on one.
    pub(crate) all: bool,
    tables: Vec<League>,
}

impl List {
    pub(crate) fn len(&self) -> u32 {
        (self.tables.len() as u32)
    }

    /// The number of the stage each one is, and its name.
    pub(crate) unsafe fn rows(&self) -> Vec<(i32, Vec<u8>)> {
        (0..self.tables.len()).map(|k| (number(self.tables[k]), bytes(&name_of(&self.tables, k as u32)))).collect()
    }

    /// Which of them a stage is.
    pub(crate) unsafe fn at(&self, stage: i32) -> Option<u32> {
        self.tables.iter().position(|t| number(*t) == stage).map(|x| x as u32)
    }

    /// The title over the table of one of them, when the file has a name for the stage: "League B, Group A". The game's "Group Stage"
    /// says nothing more than the name of the group.
    pub(crate) unsafe fn title(&self, comp: League, stage: i32) -> Option<Vec<u8>> {
        let (k, over) = (self.at(stage)?, self.name(comp));
        central_labels::parent(over)?;
        Some(bytes(&format!("{}, {}", stage_name(over as u32), name_of(&self.tables, k))))
    }

    /// The name they go by together, as a number of the game's names: of the ones that stand for the season's own table on the screen,
    /// the one the file gives the table (`table.label`: "Taça Guanabara"); otherwise the one over theirs, or the one they all have.
    pub(crate) unsafe fn name(&self, comp: League) -> i32 {
        let label = |table: League| table.stage_id() as u16 as i32;
        let first = self.tables[0];
        if label(comp) != 0 && stands_for(comp).is_some_and(|group| group.addr() == first.addr()) {
            return label(comp);
        }
        match exe::comp_util_get_parent_stage_id(label(first)) {
            -1 if label(first) != 0 && shared(&self.tables, 0) => label(first),
            -1 => central_labels::GROUP_STAGE as i32,
            over => over,
        }
    }

    /// Whether there is nothing else to choose, no other stage nor another competition: the list goes where the chooser of stages would.
    pub(crate) unsafe fn alone(&self, comp: League) -> bool {
        let (own, all) = (comp.competition().addr(), comp.current_stage() as i32 + 2);
        self.tables.len() as i32 == all - stands_for(comp).is_some() as i32 && central_screens::stage_menu(own).iter().all(|record| *record == own)
    }
}

/// The number of the stage a table is: the season's own is −1.
unsafe fn number(table: League) -> i32 {
    table.stage_index() as i8 as i32
}

/// The groups of the stage a table is one of; `None` when it is alone, and for a competition without a file of the player's, whose
/// groups go by the game's own chooser.
pub(crate) unsafe fn groups(comp: League, table: League) -> Option<List> {
    let says = Says::of(comp)?;
    let tables = central_stages::group_tables(comp, table);
    let several = tables.len() > 1 && tables.iter().any(|t| t.addr() == table.addr());
    several.then(|| List { all: says.groups(comp, table) != Groups::One, tables })
}

/// The group that stands for the season's own table on the screen, where there are groups inside it (`display_only`) and the file says
/// what they open on: the first one.
pub(crate) unsafe fn stands_for(comp: League) -> Option<League> {
    let says = Says::of(comp)?;
    let inside = central_stages::shown_groups(comp);
    let said = |first: League| says.said(comp, first, "show").has("groups") || says.table("screen").str() == Some("groups");
    inside.first().copied().filter(|first| inside.len() > 1 && said(*first))
}

/// The group the screen opens on, by the stage it would open on: the one of a club of the player's, or the first of them all. (The game
/// opens on the first that is not over: in the middle of a round it may be any.)
pub(crate) unsafe fn opens_on(comp: League, stage: i32) -> Option<i32> {
    let list = groups(comp, League(exe::comp_get_stage(comp, stage)))?;
    let club = |table: League, k: u32| Club(read_usize(table.table() + k * league_table_row::SIZE + league_table_row::CLUB));
    let of_the_player = |table: &&League| (0..table.club_count().max(0) as u32).any(|k| exe::human_manager_is_human_club(club(**table, k), 0, 1, 0, 0) != 0);
    Some(number(*list.tables.iter().find(of_the_player).unwrap_or(&list.tables[0])))
}

/// The lines of a table, and where its letters come from: `lines`, `zones`, or the game's own.
unsafe fn lines_of(says: &Says, comp: League, table: League) -> (Vec<Line>, Letters) {
    let counts = BANDS.map(|at| read_i8(table.addr() + at) as i64);
    let list = says.said(comp, table, "lines");
    if matches!(list, Json::Arr(_)) {
        let count = |word: &str| COUNTS.iter().position(|w| *w == word).map_or(0, |k| counts[k]);
        let cups = cups(list);
        let given = if cups.is_empty() { Vec::new() } else { central_places::of_the_table(comp, &cups) };
        // the places of a later table come after the ones of the tables before it: the relegation group's, after the championship's
        let before: u32 = central_stages::settled(comp).iter().take_while(|t| t.addr() != table.addr()).map(|t| t.club_count().max(0) as u32).sum();
        let before = if central_stages::settled(comp).iter().any(|t| t.addr() == table.addr()) { before } else { 0 };
        return (lines_with(list, central_gate::language(), &count, &|of, above| in_a_cup(of, (before + (above as u32)) as usize, &cups, &given)), Letters::Lines);
    }
    let champion = table.league_flags() & 1 != 0;
    match zones(says, comp, table) {
        Some(zones) => (game_lines(zones.map(i64::from), champion, "Q"), Letters::Zones(zones)),
        None => (game_lines(counts, champion, "Q"), Letters::Game),
    }
}

/// How the tab shows a table, or `all` the groups of its stage; `None` for the game's own drawing: no file of the player's, or one that
/// says nothing of it.
pub(crate) unsafe fn of(comp: u32, stage: u32, all: bool) -> Option<Shown> {
    let (comp, stage) = (League(comp), League(stage));
    let says = Says::of(comp)?;
    let shown = if all { central_stages::group_tables(comp, stage) } else { vec![stage] };
    let tables: Vec<Table> = (0..shown.len()).map(|k| {
        let (lines, letters) = lines_of(&says, comp, shown[k]);
        Table { table: shown[k], name: bytes(&name_of(&shown, k as u32)), lines, letters }
    }).collect();
    let show = says.said(comp, stage, "show");
    if !all && matches!(tables[0].letters, Letters::Game) && show.is_null() {
        return None;
    }
    let alone = View::alone(tables[0].lines.clone(), show);
    Some(Shown { view: if all { View::all(tables[0].lines.clone(), show) } else { alone.clone() }, alone, tables, all })
}

/// Whether other groups of the stage have the name of one: the file names the stage, and not them.
unsafe fn shared(tables: &[League], k: u32) -> bool {
    tables.iter().filter(|t| t.stage_id() == tables[k as usize].stage_id()).count() > 1
}

/// The name of a group of a stage: its own, or which one it is, where it has none.
unsafe fn name_of(tables: &[League], k: u32) -> String {
    let name = if shared(tables, k) { String::new() } else { stage_name(tables[k as usize].stage_id() as u16 as u32) };
    if name.is_empty() { format!("{} {}", pick(central_gate::language(), "Group", "Grupo"), k + 1) } else { name }
}

/// A name of the game's list, or of a file, by its number; empty for 0.
unsafe fn stage_name(label: u32) -> String {
    let mut name = [0u8; 0x80];
    if label != 0 {
        exe::comp_util_get_stage_name(name.as_mut_ptr(), 0x80, label, 0);
    }
    central_names::text(name.as_ptr() as u32)
}

/// The table of a competition that has a row: with all the groups on the screen, not always the one of the stage the tab is on.
pub(crate) unsafe fn table_of_row(comp: League, row: u32) -> Option<u32> {
    let stages = (0..(comp.current_stage() as i32 + 1).max(0) as u32).filter_map(|k| central_stages::stage_object(comp, k)).map(League);
    let has = |t: &League| t.comp_type() == comp_type::LEAGUE && (t.table()..t.table() + t.club_count().max(0) as u32 * league_table_row::SIZE).contains(&row);
    stages.chain([comp]).find(has).map(|t| t.addr())
}

/// The lines the file draws on a table of the season in the older way (`table.zones`): how many places go through, play off
/// for it, play off to stay and go down.
unsafe fn zones(says: &Says, comp: League, table: League) -> Option<[i32; 4]> {
    let zones = says.table("zones");
    if zones.is_null() || !central_stages::tables(comp).iter().any(|t| t.addr() == table.addr()) {
        return None;
    }
    let of = core::array::from_fn(|k| zones.arr().get(k).unwrap_or(zones.get(COUNTS[k])).int().unwrap_or(0) as i32);
    of.iter().all(|n| *n >= 0).then_some(of)
}

/// The best and the worst place each club may still end in, `rows` being the points and the matches to play of each and
/// `win` the points of a win: a club that could be level with it may end above it.
fn reach(rows: &[(i32, i32)], win: i32) -> Vec<(u32, u32)> {
    let over = rows.iter().all(|r| r.1 <= 0);
    let most = |r: &(i32, i32)| r.0 + win * r.1.max(0);
    rows.iter().enumerate().map(|(k, own)| {
        let others = || rows.iter().enumerate().filter(move |(j, _)| *j != k).map(|(_, r)| r);
        if over { (k + 1, k + 1) } else { (1 + others().filter(|r| r.0 > most(own)).count(), 1 + others().filter(|r| most(r) >= own.0).count()) }
    }).map(|x| (x.0 as u32, x.1 as u32)).collect()
}

/// Which of the zones of a table of `clubs` both places are in.
fn zone([up, play_up, play_down, down]: [i32; 4], (best, worst): (u32, u32), clubs: u32) -> Option<u32> {
    let (best, worst, clubs) = (best as i32, worst as i32, clubs as i32);
    let zones = [(1, up), (up + 1, up + play_up), (clubs - down - play_down + 1, clubs - down), (clubs - down + 1, clubs)];
    zones.iter().position(|(first, last)| (*first..=*last).contains(&best) && (*first..=*last).contains(&worst)).map(|x| x as u32)
}

/// The line each club is marked with, by its place in the table: the one it is sure of by the places it may still end in, or
/// the one it is in now where the letters come from the first day.
fn marked(lines: &[Line], reach: &[(u32, u32)]) -> Vec<Option<u32>> {
    let clubs = reach.len();
    reach.iter().enumerate().map(|(k, (best, worst))| {
        let sure = line_of(lines, (best - 1) as usize, clubs).filter(|line| line_of(lines, (worst - 1) as usize, clubs) == Some(*line));
        sure.or_else(|| line_of(lines, k, clubs).filter(|line| lines[*line].always)).filter(|line| lines[*line].mark.is_some())
    }).map(|x| x.map(|x| x as u32)).collect()
}

/// How many groups a page has at the most.
const GROUPS_PER_PAGE: u32 = 16;

/// The groups of each page, by the items each one takes: as many as the screen has room for, no more than the file says, and
/// one at the least.
fn pages(groups: &[u32], room: u32, most: u32) -> Vec<Range<u32>> {
    let mut out: Vec<Range<u32>> = Vec::new();
    let mut taken = 0;
    for (k, items) in groups.iter().enumerate() {
        match out.last_mut().filter(|page| page.len() < (most.clamp(1, GROUPS_PER_PAGE) as usize) && taken + items <= room) {
            Some(page) => (page.end, taken) = (k as u32 + 1, taken + items),
            None => {
                out.push((k as u32)..((k + 1) as u32));
                taken = *items;
            }
        }
    }
    out
}

/// Where an arrow of the groups goes from `at`: to the first (0), the one before (1), the next (2) or the last (3).
pub(crate) fn turned(arrow: u16, at: u32, last: u32) -> u32 {
    [0, at.saturating_sub(1), at + 1, last][arrow as u32 as usize].min(last)
}

/// Where each name of the lines goes under the table, as (left, row), by the width each one takes: one after the other, the
/// ones that do not fit in the row in the next.
fn names_in_rows(widths: &[i32], room: i32) -> Vec<(i32, i32)> {
    let (mut x, mut row) = (0, 0);
    widths.iter().map(|w| {
        if x > 0 && x + w > room {
            (x, row) = (0, row + 1);
        }
        let at = (x, row);
        x += w;
        at
    }).collect()
}

/// The width of a text in a font, in the measure the screens are laid out in (800 across, whatever the resolution).
pub(crate) unsafe fn width(font: u32, text: &[u8]) -> i32 {
    (exe::font_text_width(font as u32, text.as_ptr()) as i64 * 800 / read_i32(SCREEN_WIDTH).max(1) as i64) as i32 + 1
}

/// The largest font from `font` down in which a text fits.
pub(crate) unsafe fn fits(text: &[u8], room: i32, font: u32) -> u32 {
    (1..=font).rev().find(|f| width(*f, text) <= room).unwrap_or(1)
}

unsafe fn colour([r, g, b]: Rgb) -> u32 {
    exe::graphics_rgb_to_pixel(r as u32, g as u32, b as u32, 0)
}

impl Shown {
    /// The groups of each page, by the items the screen has left.
    pub(crate) unsafe fn pages(&self, room: u32) -> Vec<Range<u32>> {
        let columns = self.view.columns.len();
        let items: Vec<u32> = self.tables.iter().map(|t| t.table.club_count().max(0) as u32 * ((FIRST_COLUMN + columns) as u32) + (columns as u32) + 2 + (t.lines.len() as u32)).collect();
        pages(&items, room.saturating_sub((2 + 2 * self.view.names().len()) as u32), self.view.per_page.unwrap_or(GROUPS_PER_PAGE as usize) as u32)
    }

    /// Puts some of the tables on the screen between `top` and `bottom`: the area of the game's table with the rows of
    /// `View::plan`, and the names of the lines under it. With `low` the area is as high as its rows, for what comes after
    /// it. Answers the area and where all of it ends.
    pub(crate) unsafe fn draw(&self, comp: League, which: Range<u32>, [top, bottom]: [i32; 2], table_type: u32, low: bool) -> (u32, i32) {
        let display = current_human_display();
        let [pale, grey, yellow] = [G_GUI_COLOUR_PALE_GREY, G_GUI_COLOUR_GREY, G_GUI_COLOUR_YELLOW].map(|c| job_colour(c));
        let tables = &self.tables[which.start as usize..which.end as usize];
        let view = if tables.len() > 1 { &self.view } else { &self.alone };
        // the letters go by the table in the order of all the matches, before it is put in the one of the matches shown
        let letters: Vec<Vec<(u32, Beside)>> = tables.iter().map(|t| t.letters(comp)).collect();
        for t in tables {
            t.table.set_table_column(table_type);
            exe::league_sort_table(t.table, 0u32);
        }
        let of: Vec<(usize, &[Line])> = tables.iter().map(|t| (t.table.club_count().max(0) as usize, &t.lines[..])).collect();
        let (plan, rows) = view.plan_of(&of, self.all);

        // the names of the lines take their rows at the foot
        let names: Vec<(Vec<u8>, Vec<u8>, &Line)> = view.names().into_iter().map(|(name, line)| (bytes(name), letters_text(line.mark.as_ref()), line)).collect();
        let button = |letters: &[u8]| (width(1, letters) + 8).max(0x10);
        let widths: Vec<i32> = names.iter().map(|(name, letters, _)| button(letters) + 4 + width(1, name) + 0xc).collect();
        let places = names_in_rows(&widths, RIGHT - LEFT - 8 + 0xc);
        let foot = places.last().map_or(0, |(_, row)| (row + 1) * NAMES_ROW + 6);
        let height = exe::font_get_height(3);
        let (visible, end) = if low { (rows as i32, top + height * rows as i32 + 0x10) } else { ((bottom - foot - top - 0x10) / height, bottom - foot) };

        let weights = view.weights(comp.club_sides() == 2);
        let area = tel26_add_area(display, [LEFT as u32, top as u32, RIGHT as u32, end as u32, weights.len() as u32, weights.as_ptr() as u32, visible as u8 as u32, 0, 2, 0, u32::MAX]);
        // where the columns of the grid begin and end (`area_layout`), for what goes over several
        let across = RIGHT - LEFT + 1 - 2 * MARGIN - if rows as i32 > visible { SCROLL_BAR } else { 0 };
        let sum: i32 = weights.iter().map(|w| *w as i32).sum();
        let ends = |k: u32| LEFT + MARGIN - 1 + weights[..=k as usize].iter().map(|w| *w as i32).sum::<i32>() * across / sum;
        let begins = |k: u32| if k == 0 { LEFT + MARGIN } else { ends(k - 1) + 2 };
        let last = FIRST_COLUMN + view.columns.len() - 1;

        let headings = |row: u32, first: u32| {
            let rules = tables.first().map_or(0, |t| t.table.match_rules());
            for (n, column) in view.columns.iter().enumerate() {
                heading(*column, rules);
                tel26_area_text([area, (first + (FIRST_COLUMN as u32) + (n as u32)) as u32, row as u32, 0x30, grey, 0xc, 1, pale, JOB_TEXT as u32]);
            }
        };
        let name = |k: u32, row: u32, first: u32| {
            let (x1, x2) = (begins(first), ends(first + (FIRST_COLUMN as u32) - 2));
            let name = &tables[k as usize].name;
            tel26_add_item(display, [1, x1 as u32, 0, x2 as u32, 0, 0, row as u32, 1, 0, 0, 1, fits(name, x2 - x1, 3), yellow, name.as_ptr() as u32, 0, 0, 0, area]);
        };
        for placed in &plan {
            let (row, first) = (placed.row, view.side(placed.side));
            match placed.what {
                What::Headings => headings(row as u32, first as u32),
                What::NameAndHeadings(k) => {
                    name(k as u32, row as u32, first as u32);
                    headings(row as u32, first as u32);
                }
                What::Name(k) => name(k as u32, row as u32, first as u32),
                What::Line(k, n) => {
                    let line = &tables[k].lines[n];
                    let style = if line.stroke == Some(Stroke::Solid) { 0x4400 } else { 0x6400 };
                    tel26_add_item(display, [1, begins(first as u32) as u32, 0, ends((first + last) as u32) as u32, 0, 0, row as u32, style, colour(line.drawn_in), 0, 0, 0, 0, 0, 0, 0, 0, area]);
                }
                // (an item in it: the bar scrolls from item to item)
                What::Gap => { tel26_area_text([area, 0, row as u32, 1, 0, 0xc, 1, pale, 0]); }
                What::Club(k, place) => {
                    let room = ends((first + 2) as u32) - begins((first + 2) as u32);
                    club(comp, view, &tables[k], place as u32, table_type, &letters[k], [area, row as u32, first as u32], room);
                }
            }
        }

        if !names.is_empty() {
            let y = end + 4;
            comp_text_item([LEFT as u32, y as u32, RIGHT as u32, (end + foot) as u32, 2, 0, 0xc, 1, pale, STR_EMPTY as u32, 1]);
            for ((name, letters, line), (x, row)) in names.iter().zip(places) {
                let (x, y) = (LEFT + 5 + x, y + 1 + row * NAMES_ROW);
                let [back, front] = buttons(line);
                let right = x + button(letters);
                comp_text_item([x as u32, y as u32, right as u32, (y + NAMES_ROW - 3) as u32, 0x30, back, 0xc, 1, front, letters.as_ptr() as u32, 1]);
                comp_text_item([(right + 4) as u32, y as u32, (right + 4 + width(1, name) + 4) as u32, (y + NAMES_ROW - 3) as u32, 1, 0, 1, 1, colour(line.drawn_in), name.as_ptr() as u32, 1]);
            }
        }
        (area, end + foot)
    }
}

/// The row of a club.
#[allow(clippy::too_many_arguments)]
unsafe fn club(comp: League, view: &View, t: &Table, place: u32, table_type: u32, letters: &[(u32, Beside)], [area, row, first]: [u32; 3], room: i32) {
    use league_table_row as r;
    let [pale, yellow] = [G_GUI_COLOUR_PALE_GREY, G_GUI_COLOUR_YELLOW].map(|c| job_colour(c));
    let clubs = t.table.club_count().max(0) as u32;
    let at = exe::league_get_table_row(t.table, place as i32);
    let club = Club(read_usize(at + r::CLUB));
    let [back, front] = line_of(&t.lines, place as usize, clubs as usize).map(|n| &t.lines[n]).filter(|l| l.colour.is_some()).map_or([job_colour(G_GUI_COLOUR_DARK_BLUE), pale], |l| buttons(l));
    let ordinal = exe::utils_format_ordinal(place as i32 + 1, 3);
    if t.table.legs() != 0 {
        tel26_area_button([area, first, row, 0x30, back, 0xc, 1, front, ordinal as u32, 7, at as u32]);
    } else {
        tel26_area_text([area, first, row, 0x30, back, 0xc, 1, front, ordinal as u32]);
    }
    if let Some((_, beside)) = letters.iter().find(|(c, _)| *c == club.addr()) {
        let ((text, line), dark_red) = (beside, [job_colour(G_GUI_COLOUR_DARK_RED), pale]);
        let [back, front] = line.map(|n| &t.lines[n as usize]).filter(|l| l.colour.is_some()).map_or(dark_red, |l| buttons(l));
        tel26_area_text([area, first + 1, row, 0x30, back, 0xc, 1, front, text.as_ptr() as u32]);
    }
    let club_colour = if exe::human_manager_is_human_club(club, 0, 1, 0, 0) != 0 { yellow } else { pale };
    let name = club.addr() + club::SHORT_NAME;
    let font = if view.beside() { fits(core::ffi::CStr::from_ptr(name as *const core::ffi::c_char).to_bytes_with_nul(), room, 2) } else { 3 };
    tel26_area_button([area, first + 2, row, 1, 0, 1, font, club_colour, name as u32, 0x7d5, club.addr() as u32]);
    if comp.club_sides() == 2 && club.nation().addr() != 0 && !view.beside() {
        let nation = exe::database_get_national_team(club.nation().addr());
        tel26_area_button([area, first + 3, row, 1, 0, 0xc, 2, job_colour(JOB_COLOUR_BDD4), (club.nation().addr() + nation::THREE_LETTER_NAME) as u32, 0x7d5, nation as u32]);
    }
    let of = at + table_type * 14; // all the matches, the ones at home or the ones away
    let goals = || (read_i16(of + r::GOALS_FOR) as i32, read_i16(of + r::GOALS_AGAINST) as i32);
    for (n, column) in view.columns.iter().enumerate() {
        let value = match column {
            Column::Played => league_tab_played(t.table, at, table_type),
            Column::Won => read_i8(of + r::WON) as i32,
            Column::Drawn => read_i8(of + r::DRAWN) as i32,
            Column::Lost => read_i8(of + r::LOST) as i32,
            Column::For => goals().0,
            Column::Against => goals().1,
            Column::Difference => goals().0 - goals().1,
            Column::Points => read_i16(of + r::POINTS) as i32,
        };
        comp_crt_format()(JOB_TEXT, 0x98806c, value); // "%d"
        let [style, back, font] = if *column == Column::Points { [0x30, job_colour(JOB_COLOUR_3192), 1] } else { [1, 0, 2] };
        tel26_area_text([area, first + (FIRST_COLUMN + n) as u32, row, style, back, 0xc, font, pale, JOB_TEXT as u32]);
    }
}

/// The colours of the buttons of a line, the ground and the text; the game's dark red for one without a colour.
unsafe fn buttons(line: &Line) -> [u32; 2] {
    line.colour.map_or_else(|| [job_colour(G_GUI_COLOUR_DARK_RED), job_colour(G_GUI_COLOUR_PALE_GREY)], |c| [colour(c.button), colour(c.text)])
}

/// What stands beside a club: the letters, and the line they are of when it is one of the file's.
type Beside = (Vec<u8>, Option<u32>);

/// The letters as they go on a button: the file's own, or the game's in its language.
unsafe fn letters_text(mark: Option<&Mark>) -> Vec<u8> {
    let of_the_game = |letter: &str| {
        let at = match letter {
            "C" => 0x99c228u32,
            "Q" => 0x99c1b8,
            "P" => 0x99c20c,
            "Pl" => 0x99c1d4,
            _ => 0x99c1f0, // "R"
        };
        write_u8(JOB_TEXT, 0);
        comp_lang_format()(JOB_TEXT, at, 0xad9c64u32);
        core::ffi::CStr::from_ptr(JOB_TEXT as *const core::ffi::c_char).to_bytes_with_nul().to_vec()
    };
    match mark {
        Some(Mark::Letters(t)) => bytes(t),
        Some(Mark::Game(letter)) => of_the_game(letter),
        None => vec![0],
    }
}

/// The game's letter of a status.
fn letter(status: u8) -> Option<&'static str> {
    match status {
        table_status::CHAMPIONS => Some("C"),
        6..=8 => Some("Q"),
        0 => Some("P"),
        1 | 2 => Some("Pl"),
        3 => Some("R"),
        _ => None,
    }
}

impl Table {
    /// The letters beside the clubs, by the lines of the file, by its `zones`, or as the game has them. The table is left in
    /// the order of all the matches.
    unsafe fn letters(&self, comp: League) -> Vec<(u32, Beside)> {
        let table = self.table;
        table.set_table_column(0);
        exe::league_sort_table(table, 0u32);
        let games = table.games_per_club() as i32;
        let at: Vec<u32> = (0..table.club_count().max(0) as u32).map(|k| table.table() + k * league_table_row::SIZE).collect();
        let rows: Vec<(i32, i32)> = at.iter().map(|r| (read_i16(r + league_table_row::POINTS) as i32, games - read_u8(r + league_table_row::PLAYED) as i32)).collect();
        let reach = || reach(&rows, table.win_points() as i32);
        let own = |r: u32| read_u8(r + league_table_row::STATUS);
        let of_game = |status: Vec<u8>| at.iter().zip(status).filter_map(|(r, s)| Some((read_usize(*r), (letters_text(Some(&Mark::Game(letter(s)?))), None)))).filter(|b| b.1.0.len() > 1).collect();
        match self.letters {
            Letters::Lines => {
                let marked = marked(&self.lines, &reach());
                at.iter().zip(marked).filter_map(|(r, line)| Some((read_usize(*r), (letters_text(self.lines[line? as usize].mark.as_ref()), line)))).collect()
            }
            Letters::Zones(zones) => {
                // the first ones go up only where the rules of the season send somebody up by the table: otherwise they go through
                let up = if Play::at(comp.addr()).is_some_and(|play| play.value("rules.promotion.direct").int().unwrap_or(0) > 0) { table_status::PROMOTED } else { table_status::QUALIFIED };
                let of_zone = [up, table_status::PROMOTION_PLAYOFF, table_status::RELEGATION_PLAYOFF, table_status::RELEGATED];
                let status = at.iter().zip(reach()).map(|(r, places)| if own(*r) == table_status::CHAMPIONS { own(*r) } else { zone(zones, places, at.len() as u32).map_or(table_status::UNDECIDED, |z| of_zone[z as usize]) });
                of_game(status.collect())
            }
            Letters::Game => of_game(at.iter().map(|r| own(*r)).collect()),
        }
    }
}

/// Writes the heading of a column into the text buffer: the game's own; the draws are of wins on penalties, or after
/// extra time, by the rules of the match.
unsafe fn heading(column: Column, rules: i16) {
    let (format, comment) = (comp_lang_format(), 0xad9c64u32);
    match column {
        Column::Played => format(JOB_TEXT, 0x990b3c),
        Column::Won => format(JOB_TEXT, 0x990b1c, comment),
        Column::Drawn => format(JOB_TEXT, if rules & 0x20 != 0 { 0x990b18 } else if rules & 1 != 0 { 0x99c24c } else { 0x990b14 }),
        Column::Lost => format(JOB_TEXT, 0x990af4, comment),
        Column::For => format(JOB_TEXT, 0x990af0),
        Column::Against => format(JOB_TEXT, 0x990aec),
        Column::Points => format(JOB_TEXT, 0x990ae8),
        Column::Difference => {
            copy_c_string(JOB_TEXT, bytes(column.heading(central_gate::language())).as_ptr() as u32);
            0
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_marks_of_the_lines() {
        // four clubs, three matches each: the first two go through, the last one goes down
        let zones = [2, 0, 0, 1];
        let of = |rows: &[(i32, i32)]| reach(rows, 3).into_iter().map(|places| zone(zones, places, rows.len() as u32)).collect::<Vec<_>>();
        assert_eq!(of(&[(9, 0), (4, 0), (3, 0), (1, 0)]), [Some(0), Some(0), None, Some(3)], "at the end by the places alone");
        assert_eq!(of(&[(9, 0), (4, 0), (4, 0), (4, 0)]), [Some(0), Some(0), None, Some(3)]);
        assert_eq!(of(&[(6, 1), (3, 1), (3, 1), (0, 1)]), [None; 4], "all may still be second, and three may still be last");
        assert_eq!(of(&[(7, 1), (4, 1), (3, 1), (0, 1)]), [Some(0), None, None, None], "one club alone may still go over it");
        assert_eq!((zone([1, 2, 1, 1], (2, 3), 8), zone([1, 2, 1, 1], (7, 7), 8), zone([1, 2, 1, 1], (6, 7), 8)), (Some(1), Some(2), None));
        assert_eq!(zone([0, 0, 0, 0], (1, 1), 8), None);
    }

    #[test]
    fn the_groups_of_a_page() {
        assert_eq!(pages(&[5; 32], 47, 99), [0..9, 9..18, 18..27, 27..32]);
        assert_eq!(pages(&[5, 5, 21, 5], 10, 99), [0..2, 2..3, 3..4], "one too long for a page has it alone");
        assert_eq!(pages(&[5; 32], 1000, 99), [0..16, 16..32], "no more than sixteen");
        assert_eq!((pages(&[5; 6], 1000, 4), pages(&[5; 2], 1000, 0), pages(&[], 47, 4)), (vec![0..4, 4..6], vec![0..1, 1..2], vec![]), "no more than the file says");
    }

    #[test]
    fn the_arrows_of_the_groups() {
        let from = |at: u32| [0, 1, 2, 3].map(|arrow| turned(arrow, at, 15));
        assert_eq!((from(0), from(7), from(15)), ([0, 0, 1, 15], [0, 6, 8, 15], [0, 14, 15, 15]));
        assert_eq!(turned(2, 3, 1), 1, "the pages may be fewer than before");
    }

    #[test]
    fn the_line_a_club_is_marked_with() {
        let of = |json: &str, reach: &[(u32, u32)]| marked(&cm0102_central::table_view::lines(&Json::parse(json).unwrap(), cm0102_central::lang::Lang::En, &|_| 0), reach);
        let list = r#"[{"places": 1, "mark": "C"}, {"places": 2, "mark": "L"}, {"places": 1}, {"places": 1, "from": "bottom", "mark": "R"}]"#;
        assert_eq!(of(list, &[(1, 1), (2, 3), (2, 4), (4, 4), (5, 6), (6, 6)]), [Some(0), Some(1), None, None, None, Some(3)], "only the line both ends are in, and one without letters gives none");
        let list = r#"[{"places": 2, "mark": "Q", "always": true}, {"places": 1, "from": "bottom", "mark": "R"}]"#;
        assert_eq!(of(list, &[(1, 4), (1, 4), (1, 4), (1, 4)]), [Some(0), Some(0), None, None], "from the first day, by the place of now");
    }

    #[test]
    fn the_names_under_the_table() {
        assert_eq!(names_in_rows(&[40, 50, 30, 80], 100), [(0, 0), (40, 0), (0, 1), (0, 2)]);
        assert_eq!(names_in_rows(&[200, 10], 100), [(0, 0), (0, 1)], "one too wide has a row alone");
    }
}
