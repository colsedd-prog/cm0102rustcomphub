//! What the Table tab shows of a table (docs/COMPETITION_FILES.md, 3.8): its lines (`lines`, or the four of the
//! older `zones`), each a band of places with a colour, letters, a name and the line that parts it from the next ones; and
//! how the groups, the columns and the names of the lines come (`show`). The game draws by it (`central_table`) and so does
//! the editor, so that what a person arranges there is what the game shows.

use crate::entrants::Given;
use crate::json::Json;
use crate::lang::{pick, Lang};
use crate::menu::text;
use crate::points::averages;
use crate::season::{stage_value, value, Season};
use std::ops::Range;

pub type Rgb = [u8; 3];

/// The game's own colours on this screen: the button with the place, the one with the letters, the text on them, the lines
/// of the ones that go up or down and of the play-offs, the headings and the points.
pub const PLACE: Rgb = [0, 0, 0x80];
pub const LETTERS: Rgb = [0x80, 0, 0];
pub const PALE: Rgb = [0xe0, 0xe0, 0xe0];
pub const BLACK: Rgb = [0, 0, 0];
pub const YELLOW: Rgb = [0xff, 0xff, 0];
pub const ORANGE: Rgb = [0xff, 0x80, 0];
pub const HEADINGS: Rgb = [0x80, 0x80, 0x80];
pub const POINTS: Rgb = [0x40, 0, 0x40];

/// A colour of a line by its name in the file: the one of the buttons with the place and the letters, the text on them, and
/// a lighter one for the line and its name, which are on the dark ground of the table.
#[derive(Debug, PartialEq)]
pub struct Colour {
    pub name: &'static str,
    pub button: Rgb,
    pub text: Rgb,
    pub line: Rgb,
}

pub static COLOURS: [Colour; 11] = [
    Colour { name: "gold", button: [0xd8, 0xa0, 0x10], text: BLACK, line: [0xf0, 0xb8, 0x20] },
    Colour { name: "blue", button: [0x10, 0x60, 0xd8], text: PALE, line: [0x50, 0x98, 0xff] },
    Colour { name: "cyan", button: [0x00, 0xa8, 0xc8], text: BLACK, line: [0x30, 0xd0, 0xf0] },
    Colour { name: "green", button: [0x00, 0x80, 0x20], text: PALE, line: [0x20, 0xc0, 0x40] },
    Colour { name: "lime", button: [0x80, 0xd0, 0x20], text: BLACK, line: [0xa0, 0xf0, 0x40] },
    Colour { name: "yellow", button: [0xf0, 0xe0, 0x00], text: BLACK, line: YELLOW },
    Colour { name: "orange", button: [0xf0, 0x80, 0x10], text: BLACK, line: [0xff, 0x98, 0x20] },
    Colour { name: "red", button: [0xc0, 0x00, 0x00], text: PALE, line: [0xff, 0x48, 0x40] },
    Colour { name: "purple", button: [0x88, 0x20, 0xb0], text: PALE, line: [0xc8, 0x70, 0xf0] },
    Colour { name: "grey", button: [0x60, 0x60, 0x60], text: PALE, line: [0xa8, 0xa8, 0xa8] },
    Colour { name: "white", button: [0xe8, 0xe8, 0xe8], text: BLACK, line: [0xff, 0xff, 0xff] },
];

/// How a line is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stroke {
    Dashed,
    Solid,
}

/// What stands beside a club: letters of the file, or the game's own in its language (Q, P, Pl, R).
#[derive(Clone, Debug, PartialEq)]
pub enum Mark {
    Letters(String),
    Game(&'static str),
}

/// A line: a band of so many places, from the first one down or, with `bottom`, from the last one up.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub places: usize,
    pub bottom: bool,
    pub name: Option<String>,
    pub mark: Option<Mark>,
    /// The letters from the first day, decided or not.
    pub always: bool,
    /// None: the game's buttons.
    pub colour: Option<&'static Colour>,
    pub stroke: Option<Stroke>,
    /// The colour of the line itself.
    pub drawn_in: Rgb,
}

/// What the screen of a stage with groups opens on; from there the list of the groups goes to any of them, and to all.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Groups {
    /// One group, and the arrows go to the next.
    One,
    Together,
    SideBySide,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Column {
    Played,
    Won,
    Drawn,
    Lost,
    For,
    Against,
    Difference,
    Points,
}

/// The game's seven.
pub const COLUMNS: [Column; 7] = [Column::Played, Column::Won, Column::Drawn, Column::Lost, Column::For, Column::Against, Column::Points];
/// The ones two groups in a row have room for.
pub const BESIDE: [Column; 3] = [Column::Played, Column::Difference, Column::Points];
/// The most columns two groups in a row take.
pub const MOST_BESIDE: usize = 4;

impl Column {
    pub fn read(word: &str) -> Option<Column> {
        const WORDS: [(&str, Column); 8] = [("played", Column::Played), ("won", Column::Won), ("drawn", Column::Drawn), ("lost", Column::Lost), ("for", Column::For),
            ("against", Column::Against), ("difference", Column::Difference), ("points", Column::Points)];
        WORDS.iter().find(|w| w.0 == word).map(|w| w.1)
    }

    /// Its heading, as the game writes the ones it has.
    pub fn heading(self, lang: Lang) -> &'static str {
        let (en, pt) = match self {
            Column::Played => ("Pld", "J"),
            Column::Won => ("Won", "V"),
            Column::Drawn => ("Drn", "E"),
            Column::Lost => ("Lst", "D"),
            Column::For => ("For", "M"),
            Column::Against => ("Ag", "S"),
            Column::Difference => ("Dif", "SG"),
            Column::Points => ("Pts", "P"),
        };
        pick(lang, en, pt)
    }
}

/// How a table, or the groups of a stage, come on the screen.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub lines: Vec<Line>,
    pub groups: Groups,
    pub per_page: Option<usize>,
    pub gap: bool,
    /// The headings of the columns in the row of each group's name; otherwise once, at the top.
    pub each: bool,
    pub columns: Vec<Column>,
    pub legend: bool,
}

/// The names of the four counts of the rules, in the order of the older `zones`.
pub const COUNTS: [&str; 4] = ["direct", "playoff_up", "playoff_down", "relegated"];

/// How many places a count of the rules has in a table of a file: by the bands of the item of `stages` it is (`places`,
/// `qualify`), or by the league's (`rules.promotion`), without the clubs that go down by the average of several seasons, whose
/// place in the table does not tell. The game asks its own table.
pub fn by_the_rules(file: &Json, season: &Season, stage: Option<usize>, count: &str) -> i64 {
    let of_stage = |member: &str| stage.and_then(|k| stage_value(file, k, member, season)).unwrap_or(&Json::Null);
    if !of_stage("places").members().is_empty() {
        return of_stage("places").get(count).int().unwrap_or(0);
    }
    if let Some(through) = of_stage("qualify").int().filter(|_| count == COUNTS[0]) {
        return through;
    }
    let said = |path: &str| value(file, path, season).unwrap_or(&Json::Null);
    let of_league = |count: &str| said(&format!("rules.promotion.{count}")).int().unwrap_or(0);
    let by_averages = averages(said).map_or(0, |a| a.down as i64);
    let by_table = (of_league("relegated") - by_averages).max(0);
    match count {
        "relegated" => by_table,
        "playoff_down" if by_averages > 0 && by_table == 0 => 0, // the next ones of the averages play for it
        _ => of_league(count),
    }
}

/// The lines of `lines`; `count` answers for a count of the league's own rules by its name.
pub fn lines(list: &Json, lang: Lang, count: &dyn Fn(&str) -> i64) -> Vec<Line> {
    lines_with(list, lang, count, &|_, _| 0)
}

/// The same with the places the table gives in a cup (`{"cup", "round"}`): `cup` is asked how many of them there are from a
/// place on, from 0 (`in_a_cup`).
pub fn lines_with(list: &Json, lang: Lang, count: &dyn Fn(&str) -> i64, cup: &dyn Fn(&Json, usize) -> usize) -> Vec<Line> {
    let mut above = 0;
    list.arr().iter().map(|l| {
        let (said, bottom) = (l.get("places"), l.get("from").str() == Some("bottom"));
        let places = if said.has("cup") { cup(said, above) } else { said.int().or_else(|| said.str().map(count)).unwrap_or(0).clamp(0, 1024) as usize };
        above += if bottom { 0 } else { places };
        let colour = l.get("color").str().and_then(|name| COLOURS.iter().find(|c| c.name == name));
        let letters = |t: &str| t.trim().chars().take(3).collect::<String>();
        Line {
            places,
            bottom,
            name: text(l.get("name"), lang).map(str::to_string),
            mark: text(l.get("mark"), lang).map(|t| Mark::Letters(letters(t))),
            always: l.get("always").bool() == Some(true),
            colour,
            stroke: match l.get("line").str() {
                Some("none") => None,
                Some("solid") => Some(Stroke::Solid),
                _ => Some(Stroke::Dashed),
            },
            drawn_in: colour.map_or(YELLOW, |c| c.line),
        }
    }).collect()
}

/// The cups whose places the lines of a list are, in the order they come: the one that takes its clubs first is the one above.
pub fn cups(list: &Json) -> Vec<&str> {
    let mut out: Vec<&str> = Vec::new();
    for cup in list.arr().iter().filter_map(|l| l.at("places.cup").str()) {
        if !out.contains(&cup) {
            out.push(cup);
        }
    }
    out
}

/// How many places from `above` on, one after the other, go to the cup of a line (and to its round), by what the table gives in
/// the ones of `cups`. A round no place of the table goes into does not count: the cup has another format than the line was
/// written for, or the game's code gives its places out and tells no round.
pub fn in_a_cup(of: &Json, above: usize, cups: &[&str], given: &[Given]) -> usize {
    let cup = cups.iter().position(|c| of.get("cup").str() == Some(c));
    let round = of.get("round").int().filter(|n| given.iter().flatten().any(|(k, r)| Some(*k) == cup && r == n));
    given.iter().skip(above).take_while(|g| g.is_some_and(|(k, r)| Some(k) == cup && round.is_none_or(|n| n == r))).count()
}

/// The game's own lines, of so many places each: the ones that go up (`up`: the letter), the ones of its play-off, the ones
/// that play to stay and the ones that go down. Where nobody goes up by the table and its first one is the champion
/// (`rules.bits`: 1), the first place has a line of its own, inside the play-off's when there is one.
pub fn game_lines([up, play_up, play_down, down]: [i64; 4], champion: bool, letter: &'static str) -> Vec<Line> {
    let of = |places: i64, bottom: bool, mark: &'static str, drawn_in: Rgb| Line { places: places.clamp(0, 1024) as usize, bottom, name: None, mark: Some(Mark::Game(mark)), always: false,
        colour: None, stroke: Some(Stroke::Dashed), drawn_in };
    let first = if champion && up == 0 { of(1, false, "C", YELLOW) } else { of(up, false, letter, YELLOW) };
    let after = if champion && up == 0 { play_up - 1 } else { play_up };
    vec![first, of(after, false, "Pl", ORANGE), of(play_down, true, "Pl", ORANGE), of(down, true, "R", YELLOW)]
}

/// The places of each line in a table of so many clubs, from 0. The list reads as the table does, from the top down: of the
/// lines counted from the bottom the last one has the last places, and the one before it the places above.
pub fn bands(lines: &[Line], clubs: usize) -> Vec<Range<usize>> {
    let at = |n: i64| n.clamp(0, clubs as i64) as usize;
    let below: usize = lines.iter().filter(|l| l.bottom).map(|l| l.places).sum();
    let (mut top, mut bottom) = (0i64, clubs as i64 - below as i64);
    lines.iter().map(|l| {
        let next = if l.bottom { &mut bottom } else { &mut top };
        let first = *next;
        *next += l.places as i64;
        at(first)..at(*next)
    }).collect()
}

/// The line a place (from 0) belongs to: the first one of the list that has it.
pub fn line_of(lines: &[Line], place: usize, clubs: usize) -> Option<usize> {
    bands(lines, clubs).iter().position(|b| b.contains(&place))
}

/// The line drawn above a place: under a band counted from the top, over one counted from the bottom.
pub fn line_above(lines: &[Line], place: usize, clubs: usize) -> Option<usize> {
    let bands = bands(lines, clubs);
    (0..bands.len()).find(|k| {
        let at = if lines[*k].bottom { bands[*k].start } else { bands[*k].end };
        lines[*k].stroke.is_some() && !bands[*k].is_empty() && at == place && (1..clubs).contains(&at)
    })
}

impl View {
    /// What the file says the screen of a stage opens on: `lines` as read, and its `show`; `groups` when it does not say it.
    pub fn new(lines: Vec<Line>, show: &Json, groups: Groups) -> View {
        let groups = match show.get("groups").str() {
            Some("together") => Groups::Together,
            Some("side_by_side") => Groups::SideBySide,
            Some("one") => Groups::One,
            _ => groups,
        };
        View::with(lines, show, groups)
    }

    /// One table alone, which has the whole width whatever is said of groups.
    pub fn alone(lines: Vec<Line>, show: &Json) -> View {
        View::with(lines, show, Groups::One)
    }

    /// All the groups of a stage, whatever it opens on: two in each row where the file says so, otherwise one under the other.
    pub fn all(lines: Vec<Line>, show: &Json) -> View {
        let beside = show.get("groups").str() == Some("side_by_side");
        View::with(lines, show, if beside { Groups::SideBySide } else { Groups::Together })
    }

    /// The columns two groups in a row have no room for are not taken.
    fn with(lines: Vec<Line>, show: &Json, groups: Groups) -> View {
        let asked: Vec<Column> = show.get("columns").arr().iter().filter_map(Json::str).filter_map(Column::read).collect();
        let beside = groups == Groups::SideBySide;
        let columns = if asked.is_empty() || beside && asked.len() > MOST_BESIDE { if beside { BESIDE.to_vec() } else { COLUMNS.to_vec() } } else { asked };
        View {
            legend: show.get("legend").bool() != Some(false) && lines.iter().any(|l| l.name.is_some()),
            lines,
            groups,
            per_page: show.get("per_page").int().filter(|n| *n > 0).map(|n| n as usize),
            gap: show.get("gap").bool() != Some(false),
            each: show.get("headings").str() != Some("once"),
            columns,
        }
    }

    pub fn bands(&self, clubs: usize) -> Vec<Range<usize>> {
        bands(&self.lines, clubs)
    }

    pub fn line_of(&self, place: usize, clubs: usize) -> Option<usize> {
        line_of(&self.lines, place, clubs)
    }

    pub fn line_above(&self, place: usize, clubs: usize) -> Option<usize> {
        line_above(&self.lines, place, clubs)
    }

    /// Whether two groups come in each row.
    pub fn beside(&self) -> bool {
        self.groups == Groups::SideBySide
    }

    /// What goes in each row, for tables of so many clubs each, and how many rows there are. `named`: they are groups, with
    /// their names; one table alone has only the headings.
    pub fn plan(&self, tables: &[usize], named: bool) -> (Vec<Placed>, usize) {
        self.plan_of(&tables.iter().map(|clubs| (*clubs, &self.lines[..])).collect::<Vec<_>>(), named)
    }

    /// The same for tables that have lines of their own.
    pub fn plan_of(&self, tables: &[(usize, &[Line])], named: bool) -> (Vec<Placed>, usize) {
        let across = if self.beside() && named { 2 } else { 1 };
        let mut out = Vec::new();
        let mut top = 0;
        if !named || !self.each {
            out.extend((0..across.min(tables.len().max(1))).map(|side| Placed { row: 0, side, what: What::Headings }));
            top = 1;
        }
        for (k, row) in tables.chunks(across).enumerate() {
            let mut end = top;
            for (side, (clubs, lines)) in row.iter().enumerate() {
                let group = k * across + side;
                let mut at = top;
                let mut put = |what: What| {
                    out.push(Placed { row: at, side, what });
                    at += 1;
                };
                if named {
                    put(if self.each { What::NameAndHeadings(group) } else { What::Name(group) });
                }
                for place in 0..*clubs {
                    if let Some(line) = line_above(lines, place, *clubs) {
                        put(What::Line(group, line));
                    }
                    put(What::Club(group, place));
                }
                end = end.max(at);
            }
            top = end;
            if self.gap && named && (k + 1) * across < tables.len() {
                out.push(Placed { row: top, side: 0, what: What::Gap });
                top += 1;
            }
        }
        (out, top)
    }

    /// The columns of the grid with their weights: the place, the letters, the club, the nation of a national team, and the
    /// ones of `columns`; the other half after a narrow one, when two groups come in a row.
    pub fn weights(&self, national: bool) -> Vec<u8> {
        let wide = self.lines.iter().any(|l| matches!(&l.mark, Some(Mark::Letters(t)) if t.chars().count() > 2)) as u8;
        if !self.beside() {
            let nation = if national { 4 } else { 0 };
            return [&[4, 2 + wide, 16 - wide - nation, nation][..], &vec![4; self.columns.len()]].concat();
        }
        let half = [&[5, 4 + wide, 37 - wide - 5 * self.columns.len() as u8, 0][..], &vec![5; self.columns.len()]].concat();
        [&half[..], &[2], &half].concat()
    }

    /// The place in the grid of the first column of a half: its place, then the letters, the club, the nation and the columns.
    pub fn side(&self, side: usize) -> usize {
        side * (FIRST_COLUMN + self.columns.len() + 1)
    }

    /// The names of the lines for the row under the table, with their colours.
    pub fn names(&self) -> Vec<(&str, &Line)> {
        if !self.legend {
            return Vec::new();
        }
        self.lines.iter().filter(|l| l.places > 0).filter_map(|l| Some((l.name.as_deref()?, l))).collect()
    }
}

/// How many columns of a half come before the ones of `columns`.
pub const FIRST_COLUMN: usize = 4;

/// Where a thing goes: the row, and the half when two groups come in each.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub row: usize,
    pub side: usize,
    pub what: What,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What {
    /// The headings of the columns alone.
    Headings,
    /// The name of a group, at the left, and the headings in the same row.
    NameAndHeadings(usize),
    Name(usize),
    /// A club: its group and its place, from 0.
    Club(usize, usize),
    /// A line of `lines`, in a group.
    Line(usize, usize),
    Gap,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json(text: &str) -> Json {
        Json::parse(text).unwrap()
    }

    const BRASILEIRAO: &str = r#"[{"places": 1, "name": {"pt": "Campeão", "en": "Champions"}, "mark": "C", "color": "gold"}, {"places": 3, "name": "Libertadores", "mark": "L", "color": "blue"},
        {"places": 6, "mark": "S", "color": "green", "line": "none"}, {"places": 1, "from": "bottom", "line": "solid"}, {"places": "relegated", "mark": {"pt": "R"}, "color": "red", "from": "bottom"}]"#;

    fn view(list: &str, show: &str) -> View {
        View::new(lines(&json(list), Lang::Pt, &|word| if word == "relegated" { 4 } else { 0 }), &json(show), Groups::One)
    }

    #[test]
    fn the_places_of_the_lines() {
        let v = view(BRASILEIRAO, "{}");
        assert_eq!(v.bands(20), [0..1, 1..4, 4..10, 15..16, 16..20], "the last one counted from the bottom has the last places");
        assert_eq!((0..20).map(|k| v.line_of(k, 20)).filter(Option::is_none).count(), 5);
        // under a band from the top, over one from the bottom, none where the file says none
        let drawn: Vec<(usize, usize)> = (0..20).filter_map(|k| Some((k, v.line_above(k, 20)?))).collect();
        assert_eq!(drawn, [(1, 0), (4, 1), (15, 3), (16, 4)]);
        // a table with fewer clubs than places: the ones of the top first, and no line before the first club or after the last
        assert_eq!(v.bands(6), [0..1, 1..4, 4..6, 1..2, 2..6]);
        assert_eq!((v.line_of(3, 6), v.line_of(5, 6)), (Some(1), Some(2)));
        assert_eq!(v.bands(3), [0..1, 1..3, 3..3, 0..0, 0..3]);
        assert_eq!((0..3).filter_map(|k| v.line_above(k, 3)).collect::<Vec<_>>(), [0]);
        assert_eq!((v.lines[0].name.as_deref(), &v.lines[4].mark, v.lines[3].stroke), (Some("Campeão"), &Some(Mark::Letters("R".into())), Some(Stroke::Solid)));
        assert_eq!((v.lines[3].drawn_in, v.lines[4].drawn_in), (YELLOW, COLOURS[7].line));
        assert_eq!(v.names().iter().map(|n| n.0).collect::<Vec<_>>(), ["Campeão", "Libertadores"]);
    }

    /// Brazil's lines in a year with five places in the Libertadores, one of them in the second round, and six in the other cup.
    #[test]
    fn the_places_in_the_cups() {
        let list = json(r#"[{"places": 1, "mark": "C"}, {"places": {"cup": "a", "round": 4}, "mark": "L"}, {"places": {"cup": "a", "round": 2}, "mark": "PL"}, {"places": {"cup": "b"}, "mark": "S"},
            {"places": {"cup": "none"}, "name": "None"}, {"places": "relegated", "from": "bottom"}]"#);
        let given = [vec![Some((0, 4)); 4], vec![Some((0, 2))], vec![Some((1, 1)); 6], vec![None, Some((1, 1))]].concat();
        assert_eq!(cups(&list), ["a", "b", "none"]);
        let lines = lines_with(&list, Lang::Pt, &|_| 4, &|of, above| in_a_cup(of, above, &cups(&list), &given));
        assert_eq!(lines.iter().map(|l| l.places).collect::<Vec<_>>(), [1, 3, 1, 6, 0, 4]);
        // a cup that tells no such rounds: its first line has all of them
        let of_the_code = [vec![Some((0, 1)); 5], vec![Some((1, 1)); 6]].concat();
        let lines_then = lines_with(&list, Lang::Pt, &|_| 4, &|of, above| in_a_cup(of, above, &cups(&list), &of_the_code));
        assert_eq!(lines_then.iter().map(|l| l.places).collect::<Vec<_>>(), [1, 4, 0, 6, 0, 4]);
        assert!(View::new(lines, &Json::Null, Groups::One).names().is_empty(), "a cup with no place of this table has no name in the row");
        assert_eq!(lines_places(&list), [1, 0, 0, 0, 0, 4], "nobody to ask");
    }

    fn lines_places(list: &Json) -> Vec<usize> {
        lines(list, Lang::Pt, &|_| 4).iter().map(|l| l.places).collect()
    }

    #[test]
    fn the_counts_of_the_rules() {
        let file = json(r#"{"rules": {"promotion": {"direct": 2, "relegated": 4}}, "variants": [{"from": 2026, "rules": {"promotion": {"relegated": 3}}}],
            "stages": [{"type": "groups", "qualify": 1}, {"type": "league", "places": {"playoff_up": 2}}, {"type": "league"}]}"#);
        let of = |year: i32, stage: Option<usize>| COUNTS.map(|c| by_the_rules(&file, &Season { year, ..Season::default() }, stage, c));
        assert_eq!((of(2025, None), of(2026, None)), ([2, 0, 0, 4], [2, 0, 0, 3]));
        assert_eq!((of(2025, Some(0)), of(2025, Some(1)), of(2025, Some(2))), ([1, 0, 0, 4], [0, 2, 0, 0], [2, 0, 0, 4]));
        // two of the three that go down, or all of them, by the averages
        let league = |down: &str| {
            let file = json(&format!(r#"{{"class": {{"modes": {{"relegation": "average_3_seasons"}}}}, "modes_params": {{"averages": {{{down}}}}}, "rules": {{"promotion": {{"playoff_down": 2, "relegated": 3}}}}}}"#));
            COUNTS.map(|c| by_the_rules(&file, &Season { year: 2025, ..Season::default() }, None, c))
        };
        assert_eq!((league(r#""relegated": 2"#), league("")), ([0, 0, 2, 1], [0, 0, 0, 0]));
    }

    /// The older `zones` and the game's own counts give the lines the game draws.
    #[test]
    fn the_games_lines() {
        let drawn = |places: [i64; 4], champion: bool| {
            let v = View::new(game_lines(places, champion, "Q"), &Json::Null, Groups::One);
            assert!(v.names().is_empty() && !v.legend);
            (0..8).filter_map(|k| Some((k, v.lines[v.line_above(k, 8)?].drawn_in))).collect::<Vec<_>>()
        };
        assert_eq!(drawn([2, 1, 0, 1], true), [(2, YELLOW), (3, ORANGE), (7, YELLOW)]);
        assert_eq!((drawn([0, 4, 1, 1], true), drawn([0, 1, 0, 0], true), drawn([0, 0, 0, 0], true)), (vec![(1, YELLOW), (4, ORANGE), (6, ORANGE), (7, YELLOW)], vec![(1, YELLOW)], vec![(1, YELLOW)]));
        assert_eq!(drawn([0, 4, 0, 0], false), [(4, ORANGE)]);
    }

    #[test]
    fn the_rows_of_the_groups() {
        let one = |v: &View, tables: &[usize], named: bool| v.plan(tables, named).0.iter().map(|p| (p.row, p.side, p.what)).collect::<Vec<_>>();
        let first = r#"[{"places": 1}]"#;
        // one table alone, as the game's: the headings, and the clubs
        assert_eq!(one(&view(first, "{}"), &[2], false), [(0, 0, What::Headings), (1, 0, What::Club(0, 0)), (2, 0, What::Line(0, 0)), (3, 0, What::Club(0, 1))]);
        // two groups: each with its headings, and an empty row between them
        let v = view("[]", r#"{"groups": "together"}"#);
        assert_eq!(one(&v, &[1, 1], true), [(0, 0, What::NameAndHeadings(0)), (1, 0, What::Club(0, 0)), (2, 0, What::Gap), (3, 0, What::NameAndHeadings(1)), (4, 0, What::Club(1, 0))]);
        let v = view("[]", r#"{"groups": "together", "gap": false, "headings": "once"}"#);
        assert_eq!(one(&v, &[1, 1], true), [(0, 0, What::Headings), (1, 0, What::Name(0)), (2, 0, What::Club(0, 0)), (3, 0, What::Name(1)), (4, 0, What::Club(1, 0))]);
        // two in a row: the next two after the longer of them
        let v = view(first, r#"{"groups": "side_by_side"}"#);
        let (placed, rows) = v.plan(&[3, 2, 2], true);
        let starts: Vec<_> = placed.iter().filter(|p| matches!(p.what, What::NameAndHeadings(_))).map(|p| (p.row, p.side)).collect();
        assert_eq!((starts, rows, placed.iter().filter(|p| p.what == What::Gap).map(|p| p.row).collect::<Vec<_>>()), (vec![(0, 0), (0, 1), (6, 0)], 10, vec![5]));
    }

    #[test]
    fn the_columns() {
        let v = view("[]", "{}");
        assert_eq!((v.weights(false), v.weights(true)), (vec![4, 2, 16, 0, 4, 4, 4, 4, 4, 4, 4], vec![4, 2, 12, 4, 4, 4, 4, 4, 4, 4, 4]), "the game's own");
        let v = view(r#"[{"places": 1, "mark": "CSA"}]"#, r#"{"columns": ["played", "difference", "points", "x"]}"#);
        assert_eq!((v.columns.clone(), v.weights(false)), (vec![Column::Played, Column::Difference, Column::Points], vec![4, 3, 15, 0, 4, 4, 4]));
        // two in a row take four at the most
        let v = view("[]", r#"{"groups": "side_by_side", "columns": ["played", "won", "drawn", "lost", "points"]}"#);
        assert_eq!((v.columns.clone(), v.weights(false).len(), v.side(1)), (BESIDE.to_vec(), 15, 8));
        let show = json(r#"{"groups": "side_by_side"}"#);
        assert_eq!((View::alone(Vec::new(), &show).columns, View::alone(Vec::new(), &show).groups), (COLUMNS.to_vec(), Groups::One));
        assert_eq!((View::all(Vec::new(), &show).groups, View::all(Vec::new(), &json(r#"{"groups": "one"}"#)).groups), (Groups::SideBySide, Groups::Together));
    }

    /// The colours of the schema are the ones drawn, and so are the columns.
    #[test]
    fn the_words_of_the_schema() {
        use crate::schema::competition as words;
        assert_eq!(words::COLOURS.iter().map(|w| w.0).collect::<Vec<_>>(), COLOURS.iter().map(|c| c.name).collect::<Vec<_>>());
        assert!(words::COLUMNS.iter().all(|w| Column::read(w.0).is_some()));
        assert_eq!(words::OF_THE_RULES.iter().map(|w| w.0).collect::<Vec<_>>(), COUNTS);
    }
}
