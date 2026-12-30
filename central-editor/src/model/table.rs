//! The table of a competition on the game's screen (docs/COMPETITION_FILES.md §3.8): the tables a file has, what
//! its rules give for the places of each one, and what is done to its lines (`lines`) and to the way it is shown (`show`).
//! Both are for the screen alone: who goes up and who goes down is in the rules, and `wrong` says where a line does not
//! agree with them.

use super::bracket::Bracket;
use super::project::{clubs, is_comp, Project, CONTINENTS};
use super::stages::{blocks, clubs_in, played, Block};
use super::tree::{cited, fold};
use super::wizard::clubs_of;
use super::years::in_year;
use crate::hub::calendar::league_rounds;
use crate::hub::database::{Database, Nation};
use crate::hub::entrants::{given_by_the_table, given_out, Given};
use crate::hub::json::{object, Json};
use crate::hub::lang::{pick, Lang};
use crate::hub::menu::text;
use crate::hub::points::averages;
use crate::hub::rules::of_nations;
use crate::hub::schema::words::{CONFEDERATIONS, STAGE_NAMES};
use crate::hub::schema::Text2;
use crate::hub::season::{value, Season};
use crate::hub::table_view::{self, by_the_rules, in_a_cup, lines_with, Column, Groups, Line, View, BESIDE, COLUMNS, COUNTS, FIRST_COLUMN};
use crate::hub::validate::phases;
use std::collections::BTreeSet;
use std::ops::Range;

/// A table of a competition, or the tables of its groups, that share the same lines.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    /// Where its `lines` and its `show` are: "table", or "stages.3".
    pub at: String,
    pub name: String,
    /// The file gives the name in its own words, and it goes before the one of a group.
    pub named: bool,
    pub groups: Vec<Group>,
    /// How many places the rules give, by `COUNTS`.
    pub gives: [i64; 4],
    /// How many go down by the averages of several seasons: they may be anywhere in the table.
    pub by_average: i64,
    /// Where the rules say it.
    pub rules: String,
    /// The first place is the champion's.
    pub champion: bool,
    /// The season's own table of a league.
    pub league: bool,
    /// Its first places go up; otherwise they go through to what comes after.
    pub up: bool,
    /// No other stage takes its clubs from it.
    pub last: bool,
    /// How many times each pair meets, how many days there are for its matches (0: not said), and the points of a win and of a
    /// draw.
    pub legs: i64,
    pub days: i64,
    pub points: [i64; 2],
    /// How many clubs are placed above it at the end of the season: the ones of the groups before it.
    pub before: i64,
    /// The cups between nations that take clubs by the place in it (`cups`), and the season they are of.
    pub cups: Vec<Cup>,
    pub year: i32,
    /// Where the groups inside the season's own table are, the ones that are only shown, for that table and for them. While the
    /// file says nothing of groups the screen is the table's, and otherwise theirs.
    pub within: Option<String>,
    /// Where its `show` goes.
    pub show: String,
}

/// A cup between nations, for one table.
#[derive(Clone, Debug, PartialEq)]
pub struct Cup {
    pub id: String,
    pub name: String,
    /// Its file, with only the sources that are of this table.
    asks: Json,
    /// How many it takes when the game's own code gives its places out.
    by_code: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    /// Empty for a table alone.
    pub name: String,
    pub clubs: i64,
}

impl Table {
    /// The clubs of its longest group.
    pub fn clubs(&self) -> i64 {
        self.groups.iter().map(|g| g.clubs).max().unwrap_or(0)
    }

    fn path(&self, member: &str) -> String {
        format!("{}.{member}", self.at)
    }

    pub fn lines_at(&self) -> String {
        self.path("lines")
    }

    pub fn show_at(&self) -> String {
        self.show.clone()
    }

    /// The groups inside the season's own table that are only shown.
    pub fn inside(&self) -> bool {
        self.within.as_ref() == Some(&self.at)
    }

    /// Where the file says a member (`lines`, `show`): in its own place or, while that says nothing, in the season's table's, for
    /// every stage is shown as that one is, and the groups inside it have its lines too.
    pub fn said_at(&self, file: &Json, member: &str) -> String {
        let own = self.path(member);
        if file.at(&own).is_null() && (member == "show" || self.inside()) { format!("table.{member}") } else { own }
    }

    pub fn said<'a>(&self, file: &'a Json, member: &str) -> &'a Json {
        file.at(&self.said_at(file, member))
    }

    /// How many matches a club of a group of so many has played at the end.
    pub fn games(&self, clubs: i64) -> i64 {
        let all = (clubs - 1) * self.legs;
        match self.days {
            0 => all,
            days if self.inside() => days, // against the other groups too
            days => all.min(days),
        }
    }

    /// Which of some cups each place of the season gives, from the first one down, and the round the club comes into.
    fn given(&self, cups: &[&str]) -> Vec<Given> {
        let of = |id: &str| self.cups.iter().find(|c| c.id == id);
        let files: Vec<&Json> = cups.iter().map(|id| of(id).map_or(&Json::Null, |c| &c.asks)).collect();
        given_by_the_table(&files, &Season { year: self.year + 1, ..Season::default() }, &|_| true, &|k| of(cups[k]).map_or(0, |c| c.by_code))
    }

    /// The places of the table that each cup takes, all of them asked in their order.
    pub fn berths(&self) -> Vec<(&Cup, Vec<i64>)> {
        let given = self.given(&self.cups.iter().map(|c| c.id.as_str()).collect::<Vec<_>>());
        let of = |k: usize| given.iter().enumerate().filter(|(_, g)| g.is_some_and(|g| g.0 == k)).map(|(at, _)| at as i64 + 1 - self.before).filter(|n| (1..=self.clubs()).contains(n)).collect::<Vec<_>>();
        self.cups.iter().enumerate().map(|(k, c)| (c, of(k))).filter(|b| !b.1.is_empty()).collect()
    }

    /// The places of a line that follows a cup: the clubs that come into its last round (`main`), or the others. `None` for a cup
    /// that takes nobody from this table; null when it has no others.
    fn in_cup(&self, cup: &str, main: bool) -> Option<Json> {
        let rounds: BTreeSet<i64> = self.given(&[cup]).into_iter().flatten().map(|g| g.1).collect();
        let last = *rounds.last()?;
        Some(match (rounds.len() > 1, main) {
            (true, true) => object([("cup", cup.into()), ("round", last.into())]),
            (false, false) => Json::Null,
            _ => object([("cup", cup.into())]),
        })
    }

    /// The ways a line may follow the cups: the places it would have for each, and whether they are only the ones of its last
    /// round.
    pub fn by_the_cups(&self) -> Vec<(&Cup, Json, bool)> {
        self.berths().into_iter().flat_map(|(c, _)| {
            let (main, others) = (self.in_cup(&c.id, true), self.in_cup(&c.id, false).filter(|v| !v.is_null()));
            let several = others.is_some();
            main.map(|v| (c, v, several)).into_iter().chain(others.map(|v| (c, v, false)))
        }).collect()
    }
}

/// The table of a place of a file: "table.lines.2.places", "stages.3.show"; none for a place of something else.
pub fn of_path(path: &str) -> Option<String> {
    let parts: Vec<&str> = path.split('.').collect();
    match parts[..] {
        ["table", "lines" | "show", ..] => Some("table".to_string()),
        ["stages", k, "lines" | "show", ..] => Some(format!("stages.{k}")),
        _ => None,
    }
}

/// The member of a stage that says what its places give; none where the league's own bands do.
fn given_by(stage: &Json, league: bool) -> &'static str {
    match ["places", "bands", "qualify"].into_iter().find(|m| !stage.get(m).is_null()) {
        Some(member) => member,
        None if league => "",
        None => "qualify",
    }
}

/// The tables of a competition in a season: its own, with the ones the clubs start the season in beside it, and each stage
/// that is a table or groups. None in a cup of ties alone.
pub fn tables(file: &Json, b: &Bracket, year: i32, lang: Lang) -> Vec<Table> {
    let now = in_year(file, year);
    let (stages, when) = (now.get("stages").arr(), phases(&now));
    let gives = |stage: Option<usize>| COUNTS.map(|c| by_the_rules(&now, &Season::default(), stage, c).max(0));
    let league = matches!(now.at("class.type").str(), Some("league" | "friendly_league"));
    let named = |n: i64| b.numbers.iter().find(|x| x.0 == n).map(|x| x.1.clone());
    let points = |stage: &Json| {
        let of = |k: &str, usual: i64| stage.get(k).int().or(now.at("rules").get(k).int()).unwrap_or(usual);
        [of("points_win", 3), of("points_draw", 1)]
    };
    let is = |k: usize, kind: &str| stages[k].get("type").str() == Some(kind);
    let only_shown = |k: usize| stages[k].get("display_only").int() == Some(1);
    // beside the season's own table from the first day
    let beside = |k: usize| league && is(k, "league") && when[k] == Some(0) && stages[k].get("rounds_from_main").is_null() && !only_shown(k);
    let legs = |stage: &Json| stage.get("legs").int().or(now.at("rules.legs").int()).unwrap_or(2).clamp(1, 8);
    // the groups inside the season's own table: no other table that has groups comes before them
    let all = blocks(&now);
    let has_groups = |b: &Block| !b.numbers.contains(&-1) && !only_shown(b.at) && stages[b.at].get("opponents").has("groups");
    let within = all.iter().find(|b| only_shown(b.at) && played(&stages[b.at]) && b.numbers.len() > 1 && !all.iter().any(|o| o.at < b.at && has_groups(o))).map(|b| format!("stages.{}", b.at));
    let show_of_groups = within.as_ref().map(|at| format!("{at}.show")).filter(|at| !now.at(at).is_null()).unwrap_or_else(|| "table.show".to_string());
    // they are on the screen in its place, by the name the file gives it
    let instead = within.is_some() && (now.at(&show_of_groups).has("groups") || now.at("table.screen").str() == Some("groups"));
    let label = now.at("table.label");
    let coded = || STAGE_NAMES.iter().find(|c| c.0 != 0 && label.int() == Some(c.0)).map(|c| pick(lang, c.1, c.2).to_string());
    let in_words = |labels: &Json, label: &Json| [labels.get("stage"), label].into_iter().find_map(|v| text(v, lang)).map(str::to_string);
    let words_of_table = in_words(now.at("table.labels"), label);
    let own_name = words_of_table.clone().or_else(coded);
    let mut days_of_table = 0;
    let mut out = Vec::new();
    if league {
        let size = now.at("table.clubs");
        let size = size.int().or_else(|| size.members().iter().rfind(|m| m.0.parse::<i32>().is_ok_and(|y| y <= year)).or(size.members().first())?.1.int()).unwrap_or(20);
        let names = now.at("table.labels.groups").arr();
        let name = |i: usize, own: Option<String>| names.get(i).and_then(|n| text(n, lang)).map(str::to_string).or(own).unwrap_or_else(|| format!("{} {}", pick(lang, "Group", "Grupo"), i + 1));
        let mut groups = vec![Group { name: name(0, None), clubs: size }];
        for block in all.iter().filter(|b| beside(b.at)) {
            groups.push(Group { name: name(groups.len(), named(block.first())), clubs: clubs_in(&now, &stages[block.at], 0) });
        }
        if groups.len() == 1 {
            groups[0].name.clear();
        }
        let by_average = averages(|path| now.at(path)).map_or(0, |a| a.down as i64);
        let gives = gives(None);
        days_of_table = league_rounds(&now, year).len() as i64;
        out.push(Table {
            at: "table".to_string(),
            name: own_name.clone().unwrap_or_else(|| pick(lang, "League Table", "Tabela").to_string()),
            named: words_of_table.is_some(),
            groups,
            gives,
            by_average,
            rules: "rules.promotion".to_string(),
            champion: now.at("rules.bits").int().map_or(stages.is_empty(), |b| b & 1 != 0),
            league,
            // (8 without 2: they only qualify)
            up: now.at("rules.bits").int().is_none_or(|b| b & 10 != 8),
            last: !stages.iter().enumerate().any(|(k, _)| !beside(k)),
            legs: legs(&Json::Null),
            days: days_of_table,
            points: points(&Json::Null),
            before: 0,
            cups: Vec::new(),
            year,
            within: within.clone(),
            show: "table.show".to_string(),
        });
    }
    // the groups a table splits into are placed one after the other
    let mut placed = 0;
    for (i, block) in all.iter().enumerate() {
        let stage = &stages[block.at];
        if !played(stage) || beside(block.at) || !is(block.at, "groups") && !is(block.at, "league") {
            continue;
        }
        let at = if !league && block.numbers.contains(&-1) { "table".to_string() } else { format!("stages.{}", block.at) };
        let member = given_by(stage, league);
        let settles = stage.get("decides").str() == Some("places");
        let before = if settles { placed } else { 0 };
        placed += if settles { clubs_in(&now, stage, 0) } else { 0 };
        let (inside, days) = (within.as_ref() == Some(&at), stage.get("rounds").arr().len() as i64);
        if at == "table" {
            days_of_table = days;
        }
        out.push(Table {
            name: own_name.clone().filter(|_| inside && instead).unwrap_or_else(|| b.title(i).unwrap_or_default().to_string()),
            named: if inside && instead && own_name.is_some() { words_of_table.is_some() } else { in_words(stage.get("labels"), stage.get("label")).is_some() },
            groups: block.numbers.iter().enumerate().map(|(k, n)| Group { name: if block.numbers.len() > 1 { named(*n).unwrap_or_default() } else { String::new() }, clubs: clubs_in(&now, stage, k) }).collect(),
            gives: gives(Some(block.at)),
            by_average: 0,
            rules: if member.is_empty() { "rules.promotion".to_string() } else { format!("stages.{}.{member}", block.at) },
            champion: stage.get("decides").str() == Some("title"),
            league: false,
            up: false,
            last: false,
            legs: legs(stage),
            days: if inside { days_of_table } else { days },
            points: points(stage),
            before,
            cups: Vec::new(),
            year,
            within: within.clone().filter(|_| inside || at == "table"),
            show: if inside { show_of_groups.clone() } else { format!("{at}.show") },
            at,
        });
    }
    out.retain(|t| !instead || t.at != "table");
    // a file made by hand may have no club in a table
    out.iter_mut().flat_map(|t| &mut t.groups).for_each(|g| g.clubs = g.clubs.clamp(2, 64));
    out
}

/// The countries of a confederation, or of the world ("fifa"), in the order they are in when a career begins.
fn ranking(db: &Database, of: &str) -> Vec<i32> {
    let continent = CONFEDERATIONS.iter().position(|c| c.0 == of).and_then(|i| CONTINENTS.get(i)).filter(|n| !n.is_empty());
    let continent = continent.and_then(|n| db.continents.iter().find(|c| c.1 == **n)).map(|c| c.0);
    let mut all: Vec<_> = db.nations.iter().filter(|n| of == "fifa" || Some(n.continent) == continent).collect();
    let points = |n: &Nation| if of == "uefa" { n.uefa } else { n.fifa };
    all.sort_by(|a, b| points(b).total_cmp(&points(a)).then(b.reputation.cmp(&a.reputation)));
    all.into_iter().map(|n| n.id).collect()
}

/// How many clubs the game's own code gives to a country of Europe, by its place in the ranking (from 0): the UEFA Cup's
/// without the one of the winner of the country's cup.
fn by_the_code(cup: &str, place: usize) -> usize {
    let bands: &[(usize, usize)] = match cup {
        "uefa_champions_league" => &[(3, 4), (6, 3), (15, 2), (48, 1)],
        "uefa_cup" => &[(6, 2), (8, 3), (15, 1), (21, 2), (48, 1)],
        _ => &[],
    };
    bands.iter().find(|b| place < b.0).map_or(0, |b| b.1)
}

/// The cups between nations that take clubs by the place in the table of a league, in the season after this one: by the files
/// of the cups and the ranking a career begins with, which may change in it. The ones the editor has a line for come first.
pub fn cups(p: &Project, key: &str, year: i32) -> Vec<Cup> {
    let (Some(file), Some(db)) = (p.file(key), &p.db) else { return Vec::new() };
    let nation = format!("nation:{}", file.at("identity.nation").str().unwrap_or(""));
    let Some(own) = p.nation_id(&nation).filter(|_| file.at("class.type").str() == Some("league")) else { return Vec::new() };
    let top = p.file(&nation).and_then(|n| cited(n.at("roles.top_league"))) == Some(key);
    let season = Season { year: year + 1, ..Season::default() };
    let place = |of: &str, without: &[i32]| ranking(db, of).into_iter().filter(|n| !without.contains(n)).position(|n| n == own);
    let asks = |from: &Json| {
        if !from.has("rank") {
            return cited(from) == Some(key);
        }
        let without: Vec<i32> = from.get("without").arr().iter().filter_map(|n| db.nation(n.str()?)).map(|n| n.id).collect();
        let of_the_league = top && from.get("role").str().is_none_or(|r| r == "nation.top_league") && !without.contains(&own);
        let between = |place: usize| from.at("rank.0").int().is_some_and(|n| n <= place as i64 + 1) && from.at("rank.1").int().is_some_and(|n| place as i64 + 1 <= n);
        of_the_league && place(from.get("of").str().unwrap_or("uefa"), &without).is_some_and(between)
    };
    let of = |(id, f): (&String, &Json)| {
        let sources = value(f, "entrants", &season).map_or(&[][..], Json::arr);
        let given_out = given_out(f, sources);
        let mine: Vec<Json> = sources.iter().filter(|s| given_out || asks(s.get("from"))).cloned().collect();
        let by_code = if given_out && top { place("uefa", &[]).map_or(0, |n| by_the_code(id, n)) } else { 0 };
        let asks = object([("id", id.as_str().into()), ("entrants", mine.into())]);
        (!sources.is_empty()).then(|| Cup { id: id.clone(), name: p.name(id), asks, by_code })
    };
    let between = |f: &Json| f.at("identity.nation").is_null() && f.at("class.type").str() != Some("league");
    let mut out: Vec<(usize, usize, Cup)> = p.files().filter(|(k, f)| is_comp(k) && between(f) && !p.is_off(k) && !p.is_absent(k)).filter_map(of).filter_map(|cup| {
        let given = given_by_the_table(&[&cup.asks], &season, &|_| true, &|_| cup.by_code);
        let known = READY.iter().position(|r| r.cup.is_some_and(|c| c.0 == cup.id)).unwrap_or(READY.len());
        Some((known, given.iter().position(Option::is_some)?, cup))
    }).collect();
    out.sort_by_key(|c| (c.0, c.1));
    out.into_iter().map(|c| c.2).collect()
}

// ---------------------------------------------------------------------------------------------------------- the lines

/// The lines as the game reads them, with how many places each one has.
fn read(lines: &[Json], table: &Table, lang: Lang) -> Vec<Line> {
    let list = Json::Arr(lines.to_vec());
    let count = |word: &str| COUNTS.iter().position(|c| *c == word).map_or(0, |k| table.gives[k]);
    let cups = table_view::cups(&list);
    let given = if cups.is_empty() { Vec::new() } else { table.given(&cups) };
    lines_with(&list, lang, &count, &|of, above| in_a_cup(of, table.before as usize + above, &cups, &given))
}

/// How many places each line has: its number, the count of the rules it follows, or what the table gives in its cup from the
/// lines above down.
pub fn counts(lines: &[Json], table: &Table) -> Vec<i64> {
    read(lines, table, Lang::En).iter().map(|l| l.places as i64).collect()
}

/// Whether it is counted from the last place up.
pub fn from_bottom(line: &Json) -> bool {
    line.get("from").str() == Some("bottom")
}

/// A line there is a name for: what it is for a person, and how it looks until that is changed.
pub struct Ready {
    pub id: &'static str,
    pub name: Text2,
    mark: Text2,
    pub color: &'static str,
    /// The count of the rules it follows, when they have it.
    band: Option<usize>,
    /// The cup it follows, when it takes clubs from the table: the ones of its last round, or the others.
    cup: Option<(&'static str, bool)>,
    pub bottom: bool,
}

const fn ready(id: &'static str, en: &'static str, pt: &'static str, mark: Text2, color: &'static str) -> Ready {
    Ready { id, name: (en, pt), mark, color, band: None, cup: None, bottom: false }
}

impl Ready {
    const fn in_cup(self, cup: &'static str, main: bool) -> Ready {
        Ready { cup: Some((cup, main)), ..self }
    }

    const fn by(self, band: usize) -> Ready {
        Ready { band: Some(band), bottom: band > 1, ..self }
    }
}

/// The lines most tables have, to be chosen rather than typed.
pub static READY: &[Ready] = &[
    ready("champion", "Champions", "Campeão", ("C", "C"), "gold"),
    ready("libertadores", "Libertadores", "Libertadores", ("L", "L"), "blue").in_cup("conmebol_libertadores", true),
    ready("libertadores_q", "Libertadores, qualifying", "Pré-Libertadores", ("PL", "PL"), "cyan").in_cup("conmebol_libertadores", false),
    ready("sudamericana", "Sudamericana", "Sul-Americana", ("S", "S"), "green").in_cup("conmebol_sudamericana", true),
    ready("champions_league", "Champions League", "Liga dos Campeões", ("CL", "LC"), "blue").in_cup("uefa_champions_league", true),
    ready("champions_league_q", "Champions League, qualifying", "Pré-Liga dos Campeões", ("CQ", "PLC"), "cyan").in_cup("uefa_champions_league", false),
    ready("europa_league", "Europa League", "Liga Europa", ("EL", "LE"), "orange").in_cup("uefa_cup", true),
    ready("conference_league", "Conference League", "Liga Conferência", ("CO", "CO"), "green").in_cup("uefa_conference_league", true),
    ready("uefa_cup", "UEFA Cup", "Copa da UEFA", ("U", "U"), "orange").in_cup("uefa_cup", true),
    ready("next", "Next stage", "Próxima fase", ("Q", "Q"), "green").by(0),
    ready("up", "Promoted", "Acesso", ("P", "A"), "green").by(0),
    ready("play_off_up", "Promotion play-off", "Play-off do acesso", ("PO", "PO"), "cyan").by(1),
    ready("play_off", "Play-off", "Play-off", ("PO", "PO"), "cyan").by(1),
    ready("play_off_down", "Relegation play-off", "Play-off da permanência", ("PO", "PO"), "orange").by(2),
    ready("down", "Relegated", "Rebaixados", ("R", "R"), "red").by(3),
];

/// A text for both languages where they are the same.
fn both((en, pt): Text2) -> Json {
    if en == pt { en.into() } else { object([("pt", pt.into()), ("en", en.into())]) }
}

/// The ready line of a cup: of two for the same one, the one whose name it has (the UEFA Cup, or the Europa League).
fn ready_of<'a>(table: &Table, cup: &'a str, main: bool) -> Option<&'static Ready> {
    let own = || READY.iter().filter(|r| r.cup.is_some_and(|c| c == (cup, main)));
    let name = table.cups.iter().find(|c| c.id == cup).map_or(String::new(), |c| fold(&c.name));
    own().find(|r| name.contains(&fold(r.name.0))).or_else(|| own().next())
}

/// One of the ready lines, with so many places; it follows the rules, or its cup, where they give any to the table. Null for the
/// one of the clubs that come into a cup before the others, when they all come into it together.
pub fn of_ready(id: &str, places: i64, table: &Table) -> Json {
    let Some(r) = READY.iter().find(|r| r.id == id) else { return Json::Null };
    let by_rules = || r.band.filter(|k| table.gives[*k] > 0).map(|k| Json::from(COUNTS[k]));
    let places = by_rules().or_else(|| r.cup.and_then(|(cup, main)| table.in_cup(cup, main))).unwrap_or(places.into());
    if places.is_null() {
        return Json::Null;
    }
    let mut out = object([("places", places), ("name", both(r.name)), ("mark", both(r.mark)), ("color", r.color.into())]);
    if r.bottom {
        out.set("from", "bottom");
    }
    out
}

/// The sets a table may start from.
pub const SETS: [(&str, Text2); 4] = [
    ("brazil", ("Brazilian league", "Brasileirão")), ("europe", ("European league", "Liga europeia")), ("up_and_down", ("Promotion and relegation", "Acesso e queda")), ("champion", ("Champions only", "Só o campeão")),
];

pub fn set(id: &str, table: &Table) -> Vec<Json> {
    let of = |list: &[(&'static str, i64)]| {
        // where one of its cups takes clubs from the table, one that takes none has no line
        let in_cup = |id: &str| READY.iter().find(|r| r.id == id).and_then(|r| r.cup).map(|(cup, main)| table.in_cup(cup, main).is_some());
        let known = list.iter().any(|(id, _)| in_cup(id) == Some(true));
        let named = |id: &'static str| READY.iter().find(|r| r.id == id).and_then(|r| r.cup).and_then(|(cup, main)| ready_of(table, cup, main)).filter(|_| known).map_or(id, |r| r.id);
        // (none: only where it follows its cup)
        list.iter().filter(|(id, n)| if known { in_cup(id) != Some(false) } else { *n > 0 }).map(|(id, n)| of_ready(named(id), *n, table)).filter(|l| !l.is_null()).collect::<Vec<_>>()
    };
    let gives = |k: usize| table.gives[k] > 0;
    match id {
        "brazil" => of(&[("champion", 1), ("libertadores", 3), ("libertadores_q", 1), ("sudamericana", 6), ("down", 4)]),
        "europe" => {
            let mut out = of(&[("champion", 1), ("champions_league", 3), ("champions_league_q", 0), ("europa_league", 2), ("conference_league", 1)]);
            out.extend(gives(2).then(|| of_ready("play_off_down", 1, table)));
            out.extend(of(&[("down", 3)]));
            out
        }
        "champion" => of(&[("champion", 1)]),
        // what the rules give or, of a file that says nothing, two up and two down
        _ if table.gives == [0; 4] => of(&[("up", 2), ("down", 2)]),
        _ => [if table.up { "up" } else { "next" }, if table.up { "play_off_up" } else { "play_off" }, "play_off_down", "down"].into_iter().enumerate().filter(|(k, _)| gives(*k)).map(|(_, id)| of_ready(id, 1, table)).collect(),
    }
}

/// The lines on the screen: the file's own (`true`) or, while it has none, the ones the game draws by itself.
pub fn lines(file: &Json, table: &Table) -> (Vec<Json>, bool) {
    if let Json::Arr(own) = table.said(file, "lines") {
        return (own.clone(), true);
    }
    let zones = file.at(&table.path("zones"));
    let of = |k: usize| zones.arr().get(k).unwrap_or(zones.get(COUNTS[k])).int().unwrap_or(0);
    let counts: [i64; 4] = if zones.is_null() { table.gives } else { std::array::from_fn(of) };
    let mut out = Vec::new();
    // the first place has a line of its own, inside the play-off's when there is one
    let alone = counts[0] == 0 && table.champion;
    if alone {
        out.push(object([("places", 1i64.into()), ("name", both(("Champions", "Campeão"))), ("mark", "C".into())]));
    }
    let first = if table.up { (("Promoted", "Acesso"), "P") } else { (("Go through", "Passam de fase"), "Q") };
    for (k, (name, mark)) in [first, (if table.up { ("Promotion play-off", "Play-off do acesso") } else { ("Play-off", "Play-off") }, "Pl"), (("Relegation play-off", "Play-off da permanência"), "Pl"), (("Relegated", "Rebaixados"), "R")].into_iter().enumerate() {
        let n = if alone && k == 1 { counts[k] - 1 } else { counts[k] };
        if n > 0 {
            let mut line = object([("places", if zones.is_null() && n == counts[k] { COUNTS[k].into() } else { n.into() }), ("name", both(name)), ("mark", mark.into())]);
            if k > 1 {
                line.set("from", "bottom");
            }
            out.push(line);
        }
    }
    (out, false)
}

/// What the screen of a table with groups opens on, which its list of groups changes; `None` for the season's own table while the file
/// says nothing of the groups inside it.
pub fn opens(file: &Json, table: &Table) -> Option<Groups> {
    let (show, older) = (table.said(file, "show"), file.at("table.screen").str() == Some("groups"));
    let said = table.within.is_none() || show.has("groups") || older;
    said.then(|| View::new(Vec::new(), show, if older { Groups::Together } else { Groups::One }).groups)
}

/// The table as the game shows it, with these lines and what the file says of its columns: one group of it, or `all` of them.
pub fn view(file: &Json, table: &Table, lines: &[Json], own: bool, all: bool, lang: Lang) -> View {
    let mut read = read(lines, table, lang);
    if !own {
        // the game's own: the line of a play-off is orange, and it has no names
        for (line, l) in read.iter_mut().zip(lines).filter(|(_, l)| text(l.get("mark"), lang) == Some("Pl")) {
            line.drawn_in = if l.has("color") { line.drawn_in } else { table_view::ORANGE };
        }
    }
    let show = table.said(file, "show");
    let mut view = if all { View::all(read, show) } else { View::alone(read, show) };
    view.legend &= own;
    view
}

/// The groups of each page of the screen with all of them: as many as it takes, by the things drawn for each as the game counts them
/// (`Shown::pages` in central_table.rs), and no more than the file says. `others`: how many competitions the country has, which that
/// screen has a menu of.
pub fn pages(view: &View, table: &Table, others: usize) -> Vec<Range<usize>> {
    const SCREEN: usize = 1199; // the things a screen takes, and the ones the rest of this one has
    const REST: usize = 180;
    let columns = view.columns.len();
    let things = |g: &Group| g.clubs as usize * (FIRST_COLUMN + columns) + columns + 2 + view.lines.len();
    let room = SCREEN.saturating_sub(REST + table.groups.len() + 2 * (others + view.names().len()));
    let most = view.per_page.unwrap_or(16).clamp(1, 16);
    let mut out: Vec<Range<usize>> = Vec::new();
    let mut taken = 0;
    for (k, g) in table.groups.iter().enumerate() {
        match out.last_mut().filter(|page| page.len() < most && taken + things(g) <= room) {
            Some(page) => (page.end, taken) = (k + 1, taken + things(g)),
            None => {
                out.push(k..k + 1);
                taken = things(g);
            }
        }
    }
    out
}

/// `show` with something else in a member; null takes it out.
pub fn shown(show: &Json, member: &str, v: impl Into<Json>) -> Json {
    let (mut out, v) = (if show.is_null() { object([]) } else { show.clone() }, v.into());
    if v.is_null() { _ = out.remove(member) } else { _ = out.set(member, v) }
    if out.members().is_empty() { Json::Null } else { out }
}

/// The columns as `show` says them; nothing when they are the usual ones, of a table or of two groups in a row.
pub fn of_columns(columns: &[Column], beside: bool) -> Json {
    use crate::hub::schema::competition::COLUMNS as WORDS;
    let word = |c: &Column| WORDS.iter().map(|w| w.0).find(|w| Column::read(w) == Some(*c)).map(Json::from);
    if columns == if beside { &BESIDE[..] } else { &COLUMNS[..] } { Json::Null } else { columns.iter().filter_map(word).collect::<Vec<_>>().into() }
}

/// The lines from the top of the table down, by their places in the list: the ones counted from the first place, then the
/// ones counted from the last.
pub fn in_order(lines: &[Json]) -> (Vec<usize>, Vec<usize>) {
    let (bottom, top) = (0..lines.len()).partition(|k| from_bottom(&lines[*k]));
    (top, bottom)
}

/// The list with its lines in this order of the table, and the new place in it of one of them.
fn arranged(lines: &[Json], (top, bottom): (Vec<usize>, Vec<usize>), of: usize) -> (Vec<Json>, usize) {
    let order: Vec<(usize, bool)> = top.into_iter().map(|k| (k, false)).chain(bottom.into_iter().map(|k| (k, true))).collect();
    let line = |(k, up): &(usize, bool)| {
        let mut line = lines[*k].clone();
        if *up { _ = line.set("from", "bottom") } else { _ = line.remove("from") }
        line
    };
    (order.iter().map(line).collect(), order.iter().position(|x| x.0 == of).unwrap_or(0))
}

/// A line taken to another place of the table: among the ones counted from the first place, or from the last. The list, and the
/// new place of the line in it.
pub fn moved(lines: &[Json], line: usize, bottom: bool, to: usize) -> (Vec<Json>, usize) {
    let (mut top, mut low) = in_order(lines);
    let from = |v: &mut Vec<usize>| v.iter().position(|k| *k == line).map(|i| { v.remove(i); i });
    let (a, b) = (from(&mut top), from(&mut low));
    let list = if bottom { &mut low } else { &mut top };
    // without it, the ones after it in the same part are one up
    let was = if bottom { b } else { a };
    let to = if was.is_some_and(|i| i < to) { to - 1 } else { to };
    list.insert(to.min(list.len()), line);
    arranged(lines, (top, low), line)
}

/// The list with one more line, at the end of its part of the table: next to the places that have none.
pub fn with(lines: &[Json], line: Json) -> (Vec<Json>, usize) {
    let bottom = from_bottom(&line);
    let all: Vec<Json> = lines.iter().cloned().chain([line]).collect();
    let end = in_order(lines).0.len();
    moved(&all, lines.len(), bottom, if bottom { 0 } else { end })
}

/// How many places a line may have: with the others as they are, the clubs of the table. The ones that follow a cup give way.
pub fn most(lines: &[Json], line: usize, table: &Table) -> i64 {
    let others: i64 = counts(lines, table).into_iter().enumerate().filter(|(k, _)| *k != line && !lines[*k].get("places").has("cup")).map(|(_, n)| n).sum();
    (table.clubs() - others).max(1)
}

/// The list with another number of places for a line; the same count of the rules stays theirs.
pub fn resized(lines: &[Json], line: usize, places: i64, table: &Table) -> Vec<Json> {
    let mut out = lines.to_vec();
    let places = places.clamp(1, most(lines, line, table));
    if let Some(l) = out.get_mut(line).filter(|_| counts(lines, table)[line] != places) {
        l.set("places", places);
    }
    out
}

/// Something else in a member of a line; null takes it out.
pub fn changed(lines: &[Json], line: usize, member: &str, v: impl Into<Json>) -> Vec<Json> {
    let (mut out, v) = (lines.to_vec(), v.into());
    if let Some(l) = out.get_mut(line) {
        if v.is_null() { _ = l.remove(member) } else { _ = l.set(member, v) }
    }
    out
}

/// The texts of a line's name or letters, in Portuguese and in English: the second one is empty when one is for both.
pub fn texts(v: &Json) -> [String; 2] {
    match v.str() {
        Some(one) => [one.to_string(), String::new()],
        None => ["pt", "en"].map(|l| v.get(l).str().unwrap_or("").to_string()),
    }
}

/// The value of two texts, as `texts` gives them.
pub fn of_texts([pt, en]: [&str; 2]) -> Json {
    match (pt, en) {
        ("", "") => Json::Null,
        (one, "") => one.into(),
        ("", _) => object([("en", en.into())]),
        _ if pt == en => pt.into(),
        _ => object([("pt", pt.into()), ("en", en.into())]),
    }
}

/// What a line is called, for a person.
pub fn name_of(line: &Json, lang: Lang) -> String {
    text(line.get("name"), lang).or(text(line.get("mark"), lang)).unwrap_or(pick(lang, "without a name", "sem nome")).to_string()
}

/// A colour no line has yet.
pub fn free_color(lines: &[Json]) -> &'static str {
    use crate::hub::schema::competition::COLOURS;
    COLOURS.iter().map(|c| c.0).find(|c| !lines.iter().any(|l| l.get("color").str() == Some(c))).unwrap_or(COLOURS[0].0)
}

// ------------------------------------------------------------------------------------------------- the lines and the rules

/// Where the rules cut the table and no line does: the count of `COUNTS`, how many places it has with the ones beyond it, and
/// the line that stands for it, with the places it reaches.
#[derive(Clone, Debug, PartialEq)]
pub struct Wrong {
    pub band: usize,
    pub rules: i64,
    pub line: Option<(usize, i64)>,
}

/// How many places from its end of the table each line reaches.
fn reaches(lines: &[Json], table: &Table, bottom: bool) -> Vec<(usize, i64)> {
    let ((top, low), counts) = (in_order(lines), counts(lines, table));
    let own: Vec<usize> = if bottom { low.into_iter().rev().collect() } else { top };
    own.into_iter().scan(0, |sum, k| { *sum += counts[k]; Some((k, *sum)) }).collect()
}

/// The lines that do not agree with the rules: four go down, and the line is of three. A line of the rules' own count always
/// does. In a league nobody leaves, a line at the end of the table says that somebody does.
pub fn wrong(lines: &[Json], table: &Table) -> Vec<Wrong> {
    let gives = &table.gives;
    let mut out = Vec::new();
    for (bottom, near, far) in [(false, 0, 1), (true, 3, 2)] {
        let (own, other) = (reaches(lines, table, bottom), reaches(lines, table, !bottom));
        let cut = |n: i64| own.iter().any(|x| x.1 == n) || other.iter().any(|x| table.clubs() - x.1 == n);
        for (band, before) in [(near, 0), (far, gives[near])] {
            let n = before + gives[band];
            if gives[band] > 0 && !cut(n) {
                // the first line past the ones before it; the champion has one of his own above those who go up
                let mut past = own.iter().filter(|x| x.1 > before).copied();
                let line = past.next().and_then(|x| Some(x).filter(|(k, n)| bottom || before > 0 || *n > 1 || lines[*k].get("places").str().is_some()).or_else(|| past.next()).or(Some(x)));
                out.push(Wrong { band, rules: n, line });
                break; // the next one may only have moved with it
            }
        }
        if bottom && table.league && table.last && gives[2] + gives[3] == 0 {
            let of_the_top = |n: i64| [gives[0], gives[0] + gives[1]].contains(&(table.clubs() - n));
            out.extend(own.first().filter(|x| x.1 > 0 && !of_the_top(x.1)).map(|x| Wrong { band: 3, rules: 0, line: Some(*x) }));
        }
    }
    out
}

/// The lines put right by the rules: the one that stands for a count takes it, and one that is missing is added; the names,
/// the colours and the other lines stay.
pub fn by_rules(lines: &[Json], table: &Table) -> Vec<Json> {
    let mut out = lines.to_vec();
    // each one changes what the next ones reach
    for _ in 0..COUNTS.len() {
        let Some(w) = wrong(&out, table).into_iter().next() else { break };
        let ready = ["next", if table.up { "play_off_up" } else { "play_off" }, "play_off_down", "down"][w.band];
        match w.line {
            Some((k, _)) if w.rules == 0 => _ = out.remove(k),
            Some((k, reached)) => {
                let before = reached - counts(&out, table)[k];
                let places = if w.rules - before == table.gives[w.band] { COUNTS[w.band].into() } else { Json::from((w.rules - before).max(1)) };
                out[k].set("places", places);
            }
            None => out = with(&out, of_ready(if w.band == 0 && table.up { "up" } else { ready }, table.gives[w.band], table)).0,
        }
    }
    out
}

/// The lines the rules ask for: put right, when the file has its own; made anew, with names and colours, while the table is
/// the game's: the champion, the cups between nations, who goes up and who goes down.
pub fn as_the_rules(lines: &[Json], own: bool, table: &Table) -> Vec<Json> {
    if own {
        return by_rules(lines, table);
    }
    let champion = table.champion && table.gives[0] == 0;
    let mut out: Vec<Json> = champion.then(|| of_ready("champion", 1, table)).into_iter().collect();
    for (cup, places, _) in table.by_the_cups() {
        let main = places.has("round") || table.in_cup(&cup.id, true).as_ref() == Some(&places);
        let line = ready_of(table, &cup.id, main).map(|r| of_ready(r.id, 1, table));
        out.push(line.unwrap_or_else(|| object([("places", places), ("name", cup.name.as_str().into()), ("mark", initials(&cup.name).into()), ("color", free_color(&out).into())])));
    }
    if table.gives != [0; 4] {
        out.extend(set("up_and_down", table));
    }
    by_rules(&out, table)
}

/// The first letters of the words of a name, three at the most.
fn initials(name: &str) -> String {
    name.split_whitespace().filter_map(|w| w.chars().next()).filter(|c| c.is_uppercase()).take(3).collect()
}

/// The other competitions of the project whose lines can be copied, with the table that has them.
pub fn others(p: &Project, key: &str) -> Vec<(String, String)> {
    let of = |f: &Json| {
        let stages = (0..f.get("stages").arr().len()).map(|k| format!("stages.{k}"));
        std::iter::once("table".to_string()).chain(stages).find(|at| !f.at(&format!("{at}.lines")).arr().is_empty())
    };
    p.files().filter(|(k, _)| *k != key).filter_map(|(k, f)| Some((k.clone(), of(f)?))).collect()
}

// ------------------------------------------------------------------------------------------------- a season to look at

/// A club of the table on the page: made up, or one of the database, with the results of a season.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub club: String,
    pub won: i64,
    pub drawn: i64,
    pub lost: i64,
    pub scored: i64,
    pub conceded: i64,
    pub points: i64,
}

const MADE_UP: [&str; 24] = ["Atlético", "Nacional", "União", "Estrela", "Real", "Ferroviário", "Sporting", "Olímpico", "Central", "Racing", "Progresso", "Comercial", "Juventude", "Independente", "Operário", "Marítimo", "Ypiranga", "Guarani", "Botafogo", "Rio Branco", "América", "Náutico", "Vitória", "Paysandu"];

/// The names of so many clubs for the drawing: the ones of the competition in the database, then others of its place, the
/// best first; made up without a database.
pub fn names(p: &Project, key: &str, count: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if let (Some(db), Some(file)) = (&p.db, p.file(key)) {
        let short = |c: &crate::hub::database::Club| if c.short.is_empty() { c.name.clone() } else { c.short.clone() };
        let nation = file.at("identity.nation").str().and_then(|n| p.nation_id(&format!("nation:{n}")));
        let area = p.area(file);
        if of_nations(file) {
            let mut all: Vec<_> = db.nations.iter().filter(|n| !n.name.is_empty() && area.has(n.id, n.continent)).collect();
            all.sort_by_key(|n| (-n.reputation, n.id));
            out.extend(all.into_iter().map(|n| n.name.clone()));
        } else {
            let comp = p.comp_id(key);
            let mut all: Vec<_> = match nation {
                Some(n) => clubs_of(db, n),
                None => {
                    let mut all: Vec<_> = clubs(db).filter(|c| p.is_of(c, area)).collect();
                    all.sort_by_key(|c| (-c.reputation, c.id));
                    all
                }
            };
            all.sort_by_key(|c| comp.is_none_or(|id| c.division != id && c.reserve_division != id));
            out.extend(all.into_iter().take(count).map(short));
        }
    }
    out.truncate(count);
    let missing = count - out.len();
    out.extend((0..missing).map(|k| if k < MADE_UP.len() { MADE_UP[k].to_string() } else { format!("{} {}", MADE_UP[k % MADE_UP.len()], k / MADE_UP.len() + 1) }));
    out
}

/// The table of these clubs after so many matches each: numbers that a season could have, always the same ones.
pub fn season(names: &[String], games: i64, points: [i64; 2], seed: usize) -> Vec<Row> {
    let last = (names.len().max(2) - 1) as f64;
    let mut out: Vec<Row> = names.iter().enumerate().map(|(k, name)| {
        // a little to one side or the other, by the place and the group
        let luck = |n: usize| ((k * 7 + seed * 5 + n * 11) % 9) as f64 / 8.0 - 0.5;
        let (g, at) = (games as f64, k as f64 / last);
        let won = (g * (0.66 - 0.48 * at) + luck(1) * 1.6).round().clamp(0.0, g) as i64;
        let drawn = (g * 0.24 + luck(2) * g * 0.12).round().clamp(0.0, (games - won) as f64) as i64;
        let scored = (g * (1.8 - 0.95 * at) + luck(3) * g * 0.2).round().max(won as f64) as i64;
        let lost = games - won - drawn;
        let conceded = (g * (0.75 + 0.95 * at) + luck(4) * g * 0.2).round().max(lost as f64) as i64;
        Row { club: name.clone(), won, drawn, lost, scored, conceded, points: points[0] * won + points[1] * drawn }
    }).collect();
    out.sort_by_key(|r| (-r.points, -r.won, r.conceded - r.scored));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub::schema::{find, misfits};
    use crate::model::bracket::bracket;

    fn of<'a>(p: &'a Project, key: &str) -> (&'a Json, Vec<Table>) {
        let file = p.file(key).unwrap();
        (file, tables(file, &bracket(file, &|id| id.to_string(), Lang::Pt), 2001, Lang::Pt))
    }

    fn json(text: &str) -> Vec<Json> {
        Json::parse(text).unwrap().arr().to_vec()
    }

    /// A league of so many clubs, by its rules.
    fn league(clubs: i64, gives: [i64; 4]) -> Table {
        Table { at: "table".into(), name: "Tabela".into(), named: false, groups: vec![Group { name: String::new(), clubs }], gives, by_average: 0, rules: "rules.promotion".into(), champion: true, league: true, up: true, last: true, legs: 2, days: 0, points: [3, 1], before: 0, cups: Vec::new(), year: 2001, within: None, show: "table.show".into() }
    }

    fn said(lines: &[Json], t: &Table) -> String {
        lines.iter().zip(counts(lines, t)).map(|(l, n)| format!("{}{n}{}", text(l.get("mark"), Lang::Pt).unwrap_or("?"), if from_bottom(l) { "v" } else { "" })).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn the_tables_of_a_competition() {
        let p = Project::new();
        let (file, all) = of(&p, "eng_first");
        assert_eq!((all.len(), all[0].at.as_str(), all[0].clubs(), all[0].gives, all[0].rules.as_str()), (1, "table", 24, [2, 4, 0, 3], "rules.promotion"));
        assert_eq!((said(&lines(file, &all[0]).0, &all[0]), lines(file, &all[0]).1), ("P2 Pl4 R3v".to_string(), false));
        let (file, all) = of(&p, "eng_prm");
        assert_eq!(said(&lines(file, &all[0]).0, &all[0]), "C1 R3v");
        // eight groups, with their names, and the two that go through
        let (file, all) = of(&p, "fifa_world_cup");
        assert_eq!((all.len(), all[0].groups.len(), all[0].groups[1].name.as_str(), all[0].groups[1].clubs, all[0].gives), (1, 8, "Grupo B", 4, [2, 0, 0, 0]));
        assert_eq!((said(&lines(file, &all[0]).0, &all[0]), all[0].rules.as_str()), ("Q2".to_string(), "stages.0.qualify"));
        // the two halves a table splits into are tables of their own
        let all = of(&p, "sco_prm").1;
        assert_eq!(all.iter().map(|t| t.at.as_str()).collect::<Vec<_>>(), ["table", "stages.0", "stages.1"]);
        assert!(of(&p, "eng_fa_cup").1.is_empty());
        assert_eq!([of_path("table.lines.2.places"), of_path("stages.3.show"), of_path("table.clubs"), of_path("stages.3")], [Some("table".into()), Some("stages.3".into()), None, None]);
    }

    /// In every table of the library the game's own lines, the ones made from the rules and each ready set put right agree with
    /// the rules, and are what the format takes. With HUB_EXTRA_FILES, in those of a folder too.
    #[test]
    fn the_lines_agree_with_the_rules() {
        let p = Project::new();
        let mut files: Vec<(String, Json)> = p.files().map(|(k, f)| (k.clone(), f.clone())).collect();
        let mut folders: Vec<_> = std::env::var_os("HUB_EXTRA_FILES").map(std::path::PathBuf::from).into_iter().collect();
        while let Some(folder) = folders.pop() {
            for path in std::fs::read_dir(folder).unwrap().flatten().map(|e| e.path()) {
                match path.is_dir() {
                    true => folders.push(path),
                    false => files.extend(super::super::project::read_file(&path).ok().map(|f| (path.display().to_string(), f))),
                }
            }
        }
        let field = find(p.file("eng_prm").unwrap(), "table.lines").unwrap().field.unwrap();
        let mut seen = 0;
        for (key, f) in files.iter().filter(|x| x.1.get("kind").str() == Some("competition")) {
            for lang in [Lang::En, Lang::Pt] {
                for t in tables(f, &bracket(f, &|id| id.to_string(), lang), 2001, lang) {
                    assert!(!t.groups.is_empty() && t.clubs() > 1, "{key} {t:?}");
                    let names: BTreeSet<&str> = t.groups.iter().map(|g| g.name.as_str()).collect();
                    assert!(names.len() == t.groups.len() && (names.len() == 1 || !names.contains("")), "{key} {} {names:?}", t.at);
                    let own = lines(f, &t).0;
                    let made = as_the_rules(&own, false, &t);
                    // (the ones a file gives the game's lines, `zones`, are its own choice)
                    let games = f.at(&t.path("zones")).is_null().then(|| ("the game's", own.clone()));
                    for (what, list) in games.into_iter().chain([("the rules'", by_rules(&[], &t)), ("made anew", made)]).chain(SETS.iter().map(|s| (s.0, by_rules(&set(s.0, &t), &t)))) {
                        let fits: i64 = counts(&list, &t).into_iter().sum();
                        // (a set of a long table does not fit in a group of four)
                        assert!(fits > t.clubs() || wrong(&list, &t).is_empty(), "{key} {} {what} {} {:?}: {:?}", t.at, said(&list, &t), t.gives, wrong(&list, &t));
                        assert!(misfits("competition", field, &Json::Arr(list), Lang::En).is_empty(), "{key} {what}");
                    }
                    // (a file of the folder may have its own)
                    if t.said(f, "lines").is_null() && t.said(f, "show").is_null() {
                        let [one, every] = [false, true].map(|all| view(f, &t, &own, false, all, lang));
                        assert!(one.names().is_empty() && one.columns == COLUMNS && every.groups == Groups::Together);
                        assert_eq!(pages(&every, &t, 40).last().map(|p| p.end), Some(t.groups.len()), "{key}");
                    }
                    seen += 1;
                }
            }
        }
        assert!(seen > 150, "{seen}");
    }

    /// The groups inside the season's table that are only shown: they have its clubs among them and its matches, and take its place on
    /// the screen once the file says how they come.
    #[test]
    fn the_groups_inside_a_table() {
        let p = Project::new();
        let mut file = p.file("eng_prm").unwrap().clone();
        let parse = |text: &str| Json::parse(text).unwrap();
        file.set("table.clubs", 12i64);
        let rounds = file.at("calendar.rounds").arr()[..8].to_vec();
        file.set("calendar", object([("rounds", rounds.into())]));
        file.set("stages", json(r#"[{"type": "groups", "stage": [0, 1, 2], "phase": 0, "count": 3, "display_only": 1, "places": {"direct": 1}}, {"type": "knockout", "stage": 3, "phase": 1}]"#));
        let of = |f: &Json| tables(f, &bracket(f, &|id| id.to_string(), Lang::Pt), 2001, Lang::Pt);
        let all = of(&file);
        assert_eq!(all.iter().map(|t| (t.at.as_str(), t.groups.len(), t.clubs(), t.inside())).collect::<Vec<_>>(), [("table", 1, 12, false), ("stages.0", 3, 4, true)]);
        assert_eq!((all[0].games(12), all[1].games(4), all[1].gives), (8, 8, [1, 0, 0, 0]), "against the other groups too");
        assert!(all.iter().all(|t| opens(&file, t).is_none() && t.show_at() == "table.show"));
        // said in the table, it is of the groups, and the lines are too
        file.set("table.show", parse(r#"{"groups": "side_by_side", "legend": false}"#));
        file.set("table.lines", json(r#"[{"places": "direct", "mark": "SF"}]"#));
        let all = of(&file);
        assert_eq!((all.len(), all[0].at.as_str(), opens(&file, &all[0])), (1, "stages.0", Some(Groups::SideBySide)));
        assert_eq!((said(&lines(&file, &all[0]).0, &all[0]), all[0].said_at(&file, "lines"), all[0].lines_at()), ("SF1".to_string(), "table.lines".to_string(), "stages.0.lines".to_string()));
        let of_all = view(&file, &all[0], &lines(&file, &all[0]).0, true, true, Lang::Pt);
        assert_eq!((of_all.columns, view(&file, &all[0], &[], true, false, Lang::Pt).columns), (BESIDE.to_vec(), COLUMNS.to_vec()));
        // the older way to say it, and a name for the table
        file.set("table.show", Json::Null);
        file.set("table.screen", "groups");
        file.set("table.label", "Taça");
        let all = of(&file);
        assert_eq!((all.len(), all[0].name.as_str(), all[0].named, opens(&file, &all[0])), (1, "Taça", true, Some(Groups::Together)));
    }

    /// The groups of a page, as the game counts them: no more than it has room for, nor than the file says.
    #[test]
    fn the_pages_of_the_groups() {
        let of = |groups: usize, clubs: i64, show: &str, others: usize| {
            let t = Table { groups: vec![Group { name: "A".into(), clubs }; groups], ..league(clubs, [2, 0, 0, 0]) };
            pages(&View::all(Vec::new(), &Json::parse(show).unwrap()), &t, others).iter().map(|p| p.len()).collect::<Vec<_>>()
        };
        assert_eq!((of(8, 4, "{}", 40), of(16, 6, r#"{"per_page": 4}"#, 40), of(16, 6, "{}", 40)), (vec![8], vec![4; 4], vec![12, 4]));
        assert_eq!((of(3, 60, "{}", 0), of(2, 4, r#"{"per_page": 1}"#, 600)), (vec![1; 3], vec![1, 1]), "one at the least");
    }

    #[test]
    fn four_go_down_and_the_line_is_of_three() {
        let t = league(20, [0, 0, 0, 4]);
        let mut list = set("brazil", &t);
        assert_eq!((said(&list, &t), wrong(&list, &t)), ("C1 L3 PL1 S6 R4v".to_string(), vec![]));
        assert_eq!(list[4].get("places").str(), Some("relegated"), "it follows the rules");
        list = resized(&list, 4, 3, &t);
        assert_eq!(wrong(&list, &t), [Wrong { band: 3, rules: 4, line: Some((4, 3)) }]);
        let right = by_rules(&list, &t);
        assert_eq!((said(&right, &t), right[4].get("places").str(), right[4].get("name")), ("C1 L3 PL1 S6 R4v".to_string(), Some("relegated"), list[4].get("name")));
        // while the table is the game's they are made anew: the champion, and those who go up and down
        let of = |gives: [i64; 4]| { let t = league(20, gives); let list = as_the_rules(&[], false, &t); (said(&list, &t), list.iter().all(|l| l.has("color"))) };
        assert_eq!((of([0, 0, 0, 4]), of([2, 4, 0, 3]), of([0, 4, 0, 0]), of([0; 4])), (("C1 R4v".into(), true), ("A2 PO4 R3v".into(), true), ("C1 PO3".into(), true), ("C1".into(), true)));
        // no line for them: one more
        list.pop();
        assert_eq!(wrong(&list, &t), [Wrong { band: 3, rules: 4, line: None }]);
        assert_eq!(said(&by_rules(&list, &t), &t), "C1 L3 PL1 S6 R4v");
        // nobody goes down: a line that says so goes; but not in a league with stages after the table
        let t = league(20, [0; 4]);
        assert_eq!(said(&by_rules(&set("brazil", &t), &t), &t), "C1 L3 PL1 S6");
        assert!(wrong(&set("brazil", &t), &Table { last: false, ..t.clone() }).is_empty());
        // the champion is one of those who go up, and the line below him is of the others
        let t = league(24, [3, 4, 1, 2]);
        let list = json(r#"[{"places": 1, "mark": "C"}, {"places": 1, "mark": "A"}, {"places": 4, "mark": "PO"}, {"places": 3, "mark": "R", "from": "bottom"}]"#);
        assert_eq!(wrong(&list, &t).iter().map(|w| (w.band, w.line)).collect::<Vec<_>>(), [(0, Some((1, 2))), (3, Some((3, 3)))]);
        assert_eq!(said(&by_rules(&list, &t), &t), "C1 A2 PO4 PO1v R2v");
        // the last sixteen of twenty, or the first four: it is the same line
        let t = league(20, [4, 0, 0, 0]);
        assert!(wrong(&json(r#"[{"places": 16, "from": "bottom"}]"#), &t).is_empty());
    }

    #[test]
    fn what_is_done_to_the_lines() {
        let t = league(20, [0, 0, 0, 4]);
        let list = set("brazil", &t);
        // one more, next to the places without a line
        let (more, k) = with(&list, of_ready("europa_league", 2, &t));
        assert_eq!((said(&more, &t), k), ("C1 L3 PL1 S6 LE2 R4v".to_string(), 4));
        let (more, k) = with(&more, of_ready("play_off_down", 1, &t));
        assert_eq!((said(&more, &t), k), ("C1 L3 PL1 S6 LE2 PO1v R4v".to_string(), 5));
        // the others keep their places
        assert_eq!(said(&resized(&list, 1, 5, &t), &t), "C1 L5 PL1 S6 R4v");
        assert_eq!((said(&resized(&list, 1, 99, &t), &t), most(&list, 1, &t)), ("C1 L8 PL1 S6 R4v".to_string(), 8));
        assert_eq!(resized(&list, 4, 4, &t)[4].get("places").str(), Some("relegated"), "the same number is still the rules'");
        // to another place, down to the end of the table and back
        let (new, k) = moved(&list, 3, false, 1);
        assert_eq!((said(&new, &t), k), ("C1 S6 L3 PL1 R4v".to_string(), 1));
        let (new, k) = moved(&list, 1, false, 3);
        assert_eq!((said(&new, &t), k), ("C1 PL1 L3 S6 R4v".to_string(), 2));
        let (new, k) = moved(&list, 1, true, 0);
        assert_eq!((said(&new, &t), k), ("C1 PL1 S6 L3v R4v".to_string(), 3));
        assert_eq!(said(&moved(&new, 3, false, 1).0, &t), said(&list, &t));
        assert_eq!(moved(&list, 4, true, 1).0, list);
        assert_eq!((free_color(&list), free_color(&[])), ("lime", "gold"));
        // a text for both languages, or one for each
        assert_eq!(texts(&of_texts(["Rebaixados", "Relegated"])), ["Rebaixados".to_string(), "Relegated".into()]);
        assert_eq!((of_texts(["Libertadores", ""]).str(), of_texts(["R", "R"]).str(), of_texts(["", ""])), (Some("Libertadores"), Some("R"), Json::Null));
        assert_eq!(changed(&list, 1, "color", "red")[1].get("color").str(), Some("red"));
        assert!(!changed(&list, 1, "color", Json::Null)[1].has("color"));
        let show = shown(&Json::Null, "groups", "one");
        assert_eq!((show.get("groups").str(), shown(&show, "groups", Json::Null)), (Some("one"), Json::Null));
        assert_eq!((of_columns(&COLUMNS, false), of_columns(&[Column::Points, Column::Difference], false).arr().len()), (Json::Null, 2));
        assert_eq!((of_columns(&BESIDE, true), of_columns(&COLUMNS, true).arr().len()), (Json::Null, 7));
    }

    /// The places a table gives in the cups, by the ranking of the countries: the lines that follow them, and the ones that do not.
    #[test]
    fn the_places_in_the_cups() {
        use crate::model::project::tests::{set as put, Folder};
        let folder = Folder::new("table_cups");
        crate::model::wizard::tests::with_database(&folder);
        // Portugal before England
        let path = folder.0.join("Data/nation.dat");
        let mut nations = std::fs::read(&path).unwrap();
        for (k, points) in [30.0f64, 40.0, 10.0].into_iter().enumerate() {
            nations[290 * k + 0xe0..][..8].copy_from_slice(&points.to_le_bytes());
        }
        nations[290 * 2 + 0x71..][..4].copy_from_slice(&1i32.to_le_bytes()); // Austria in another continent
        std::fs::write(&path, nations).unwrap();
        let mut p = Project::open(&folder.0);
        let new = |name: &str| object([("name", name.into())]);
        p.edit("uefa_champions_league", &[put("new_competition", new("UEFA Champions League")), put("entrants", json(r#"[{"from": {"rank": [1, 1], "of": "uefa"}, "positions": [1, 2], "round": 3}, {"from": {"rank": [2, 3], "of": "uefa"}, "positions": [1], "round": 3},
            {"from": {"rank": [1, 3], "of": "uefa"}, "positions": [2], "repeat": "next_in_table", "round": 1}, {"from": {"rank": [1, 9], "of": "uefa", "role": "nation.main_cup"}, "winner": true}]"#))]);
        p.edit("uefa_cup", &[put("new_competition", new("UEFA Europa League")), put("entrants", json(r#"[{"from": {"rank": [1, 5], "of": "uefa", "without": ["Portugal"]}, "positions": [3, 4]}, {"from": "eng_prm", "positions": [6]}]"#))]);
        let of = |p: &Project, key: &str| Table { cups: cups(p, key, 2001), ..of(p, key).1[0].clone() };
        let berths = |t: &Table| t.berths().into_iter().map(|(c, places)| (c.id.clone(), places)).collect::<Vec<_>>();
        let england = of(&p, "eng_prm");
        assert_eq!(berths(&england), [("uefa_champions_league".to_string(), vec![1, 2]), ("uefa_cup".to_string(), vec![3, 4, 6])]);
        assert_eq!(berths(&of(&p, "por_prm")), [("uefa_champions_league".to_string(), vec![1, 2, 3])]);
        assert!(cups(&p, "eng_first", 2001).is_empty() && cups(&Project::new(), "eng_prm", 2001).is_empty());
        // the only place in the last round is the champion's; the names go by the cups
        let ruled = as_the_rules(&[], false, &england);
        assert_eq!(said(&ruled, &england), "C1 LC0 PLC1 LE2 R3v");
        assert_eq!((ruled[1].at("places.round").int(), ruled[2].get("places"), ruled[3].at("places.cup").str()), (Some(3), &object([("cup", "uefa_champions_league".into())]), Some("uefa_cup")));
        assert_eq!(set("europe", &england), ruled);
        // a cup that takes nobody from here has a number, and what is dragged is the person's
        assert_eq!(said(&set("brazil", &england), &england), "C1 L3 PL1 S6 R3v");
        let more = resized(&ruled, 2, 2, &england);
        assert_eq!((said(&more, &england), more[2].get("places").int()), ("C1 LC0 PLC2 LE1 R3v".to_string(), Some(2)));
        // a group that comes after another one has the places after those of its clubs
        let second = Table { before: 2, ..england.clone() };
        assert_eq!((berths(&second)[0].clone(), said(&ruled[3..], &second)), (("uefa_cup".to_string(), vec![1, 2, 4]), "LE2 R3v".to_string()));
        // the drawing of a confederation's competition has its own countries, and then made-up ones
        p.edit("fifa_world_cup", &[put("identity.confederation", "uefa")]);
        assert_eq!(names(&p, "fifa_world_cup", 3), ["England", "Portugal", MADE_UP[0]]);
        // the ones the game's own code gives out
        assert_eq!([0, 3, 6, 47, 48].map(|n| by_the_code("uefa_champions_league", n)), [4, 3, 2, 1, 0]);
        assert_eq!((by_the_code("uefa_cup", 6), by_the_code("conmebol_libertadores", 0)), (3, 0));
    }

    /// A season that could be: every match is won, drawn or lost, and the first has the most points.
    #[test]
    fn a_season_to_look_at() {
        let p = Project::new();
        let clubs = names(&p, "eng_prm", 30);
        assert!(clubs.len() == 30 && clubs[0] == MADE_UP[0] && clubs[29] != clubs[5]);
        for (n, games) in [(20, 38), (4, 6), (2, 1), (30, 29)] {
            let table = season(&clubs[..n], games, [3, 1], 1);
            assert!(table.iter().all(|r| r.won + r.drawn + r.lost == games && [r.won, r.drawn, r.lost].iter().all(|x| *x >= 0) && r.points == 3 * r.won + r.drawn && r.scored >= r.won), "{table:?}");
            assert!(table.windows(2).all(|w| w[0].points >= w[1].points));
        }
    }
}
