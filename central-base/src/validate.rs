//! What is wrong with the hub's files, told before the game reads them (docs/COMPETITION_FILES.md,
//! section 10).
//!
//! An error is a file that is wrong: in itself, against the others or against the database. A warning is what the game
//! leaves out of a right one, or what was probably not meant. `schema` has the members and what each one takes, `season` what
//! the file says in a year, `rules` and `rounds` what the game has room for; here, what comes out of them together.
use crate::country::{nation_of, NATION, TAKEN};
use crate::awards;
use crate::calendar::{days_of, edition, every, set_up_on};
use crate::database::{folded, other_names, say, Database};
use crate::discipline::{body_of, of_a_stage, Rule, OWN};
use crate::entrants::{not_understood, of_the_game, wanted};
use crate::json::Json;
use crate::key_names::KEY_NAMES;
use crate::lang::{pick, Lang};
use crate::library::LIBRARY;
use crate::mend::a_leg;
use crate::menu;
use crate::nations;
use crate::pairs::{regions, Table};
use crate::pack::{club_refs, goes_with_the_leagues, header, home, key_of, names, national, needs, of_another_size, optional, original, valid_id, whole};
use crate::rounds::{rounds_of, write_stage, Day, CUP_RECORD, LEAGUE_RECORD};
use crate::rules::{self, LEAGUE_ONLY, RULES, STRUCTURE};
use crate::schema::{self, competition, words, Field, Kind};
use crate::season::{is_made, stage_at, stage_numbers, stage_value, value, with_option, within_the_year, Season};
use crate::sides::{from_the_groups, List, Side};
use crate::table_view::{by_the_rules, MOST_BESIDE};
use crate::teams;
use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Error,
    Warning,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub level: Level,
    /// The key of the file: "eng_prm", "nation:eng".
    pub file: String,
    /// The dotted path of the member (`Json::at` reads it); empty for the file as a whole.
    pub path: String,
    /// A full sentence, in the asked language.
    pub message: String,
}

/// The findings of the files `check` accepts. `files` has every file by key, for what one cites of another; each may hold
/// only what it changes of the original library's. Of two with one key the first is in force, as in the game.
pub fn validate(files: &[(String, &Json)], check: &dyn Fn(&str) -> bool, db: Option<&Database>, lang: Lang) -> Vec<Finding> {
    let over: Vec<Cow<Json>> = files.iter().map(|f| whole(f.1)).collect();
    let all: Vec<(String, &Json)> = files.iter().zip(&over).map(|(f, doc)| (f.0.clone(), &**doc)).collect();
    let mut by_key: HashMap<String, &Json> = HashMap::new();
    for ((_, doc), _) in all.iter().zip(files).filter(|(_, given)| header(given.1, lang).is_ok()) {
        if let Some(key) = key_of(doc) {
            by_key.entry(key).or_insert(doc);
        }
    }
    // in the place of a file it does not take, the game keeps its own
    for key in all.iter().filter_map(|f| key_of(f.1)) {
        if let Some(was) = original(&key) {
            by_key.entry(key).or_insert(was);
        }
    }
    let above = leagues_above(&all, &by_key);
    // as the game: a pack turns off what is optional, and what needs it goes with it
    let inactive: HashSet<&str> = files.iter().flat_map(|f| f.1.get("inactive").arr()).filter_map(Json::str).collect();
    let needs_one = |key: &str, doc: &Json| needs(key, doc).iter().filter_map(Json::str).any(|n| inactive.contains(n));
    let off = by_key.iter().filter(|(key, doc)| optional(key, doc) && (inactive.contains(key.as_str()) || needs_one(key, doc))).map(|f| f.0.clone()).collect();
    let mut c = Checker { files: &all, by_key, above, off, check, db, lang, key: "", doc: &Json::Null, was: None, said: HashSet::new(), out: Vec::new() };
    for ((key, doc), (_, given)) in all.iter().zip(files).filter(|(f, _)| check(&f.0)) {
        let own = key_of(doc).unwrap_or_default();
        let was = original(&own);
        // what the original's file is warned of is not told of one that does not write it
        let mut old = Vec::new();
        if let Some(w) = was.filter(|w| *w != *doc && c.by_key.get(&own).is_some_and(|f| std::ptr::eq(*f, *doc))) {
            c.by_key.insert(own.clone(), w);
            old = c.look(key, w, was, w);
            c.by_key.insert(own, doc);
        }
        let found = c.look(key, doc, was, given);
        c.out.extend(found.into_iter().filter(|f| f.level == Level::Error || given.find(&f.path).is_some() || !old.contains(f)));
    }
    c.out
}

/// The roles only one competition of a nation has.
const SINGLE_ROLES: [&str; 4] = ["nation.top_league", "nation.main_cup", "nation.league_cup", "nation.super_cup"];
/// The nation of the friendlies' files, which is none.
const NO_NATION: &str = "friendly";
/// The season the original starts in (the changes of before are history), and the last one the form of a year takes.
const FIRST_YEAR: i64 = 2001;
const LAST_YEAR: i64 = 2100;
/// The seasons in which the rounds are read, and again those of the ready-made options: no real file has a fifth of them, and one
/// made to be slow stops here.
const MOST_SEASONS: usize = 1_000;
/// What the counts are made of: an option without any of it closes as its competitions do.
const COUNTED: [&str; 10] = ["class", "table.clubs", "table.clubs_per", "rules.legs", "rules.promotion", "groups", "stages", "calendar", "variants", "by_club_count"];
/// The members of an entrant that say how many, which places, when or into where, but not from where.
const NO_SOURCE: [&str; 23] = ["count", "count_each", "positions", "max", "max_per_nation", "fill_to", "total", "to", "best", "shuffle_best", "shuffled", "repeat", "winner", "round", "stage",
    "class", "seed", "from_year", "until", "if_year", "unless_year", "note", "source"];
/// The members that say which clubs of the last edition a cup takes from itself.
const OF_THE_LAST: [&str; 8] = ["winner", "runner_up", "third", "holder", "positions", "count", "last_season", "season"];
/// What the engine needs of a round: of a table's and of a knockout's (without `teams` the game works them out).
const TABLE_ROUND: [&str; 2] = ["date", "slot"];
const CUP_ROUND: [&str; 9] = ["draw.date", "match.date", "match.slot", "home", "name", "bits", "match_category", "pairing", "prizes"];
/// The rules that give a drawn match a winner: penalties, the 35-yard shoot-out, the home or the away side goes through.
pub const DECIDES: i64 = 0x1 | 0x20 | 0x800 | 0x1000;
/// The maps whose keys are numbers and the ones whose keys are competitions, by the name of the key, each with the words
/// that stand for what has no line of its own.
const NUMBERED: [(&str, &[&str]); 6] = [("Clubs", &[]), ("Place", &[]), ("Legs", &[]), ("Stage", &[]), ("Stage of the original", &[]), ("Year", &["other", "other_years", "always"])];
const BY_COMPETITION: [&str; 2] = ["Competition", "Division"];
const NO_COMPETITION: [&str; 3] = ["default", "reserve", "friendly"];
/// What Windows takes in no file name: the game keeps each competition of a save in a file with its name.
const REFUSED: [char; 8] = ['\\', ':', '*', '?', '"', '<', '>', '|'];
/// The places a nation has in the cup that gives them, by the members of its entry (`by_nation`).
const PLACES_OF: [(&str, &[&str]); 4] = [("uefa_champions_league", &["groups", "qualifying_3", "qualifying_2", "qualifying_1"]), ("uefa_cup", &["first_round", "qualifying"]),
    ("uefa_intertoto_cup", &["places"]), ("conmebol_libertadores", &["places"])];

/// Whether an entrant says where its clubs come from.
pub fn has_source(entrant: &Json) -> bool {
    entrant.members().iter().any(|(m, _)| !NO_SOURCE.contains(&m.as_str()) && competition::ENTRANT.iter().any(|f| f.key == m))
}

/// The sources of a competition with their places in the file: each entrant, the ones inside it and who it leaves out.
fn sources(doc: &Json) -> Vec<(String, &Json)> {
    let mut out = Vec::new();
    for (i, e) in doc.get("entrants").arr().iter().enumerate() {
        out.push((format!("entrants.{i}"), e));
        out.extend(["if", "if.not", "if_same_club", "class_if", "exclude"].iter().map(|m| (format!("entrants.{i}.{m}"), e.at(m))));
        out.extend(e.get("exclude").arr().iter().enumerate().map(|(k, x)| (format!("entrants.{i}.exclude.{k}"), x)));
    }
    out.retain(|(_, x)| !x.members().is_empty());
    out
}

/// Whether the hub plays a competition from its file: a new one, or one of the original's that says so.
fn by_data(key: &str, doc: &Json) -> bool {
    original(key).is_none() || doc.get("engine").str() == Some("data")
}

/// Every text of a file (`folded`).
fn texts(v: &Json, out: &mut HashSet<String>) {
    out.extend(v.str().map(folded));
    v.members().iter().map(|m| &m.1).chain(v.arr()).for_each(|x| texts(x, out));
}

fn is_league(doc: &Json) -> bool {
    doc.at("class.type").str() == Some("league")
}

/// The competitions of a ladder, from the top.
fn rungs(ladder: &Json) -> Vec<&str> {
    ladder.arr().iter().flat_map(rung).collect()
}

/// The ones of a level of it.
fn rung(level: &Json) -> Vec<&str> {
    let divisions = if level.arr().is_empty() { std::slice::from_ref(level) } else { level.arr() };
    divisions.iter().filter_map(|r| r.str().or(r.get("division").str())).collect()
}

/// How far a day is from the start of a season, in months of 31 days.
fn days_from(start: (u8, u8), day: (u8, u8)) -> i32 {
    let n = |d: (u8, u8)| d.1 as i32 * 31 + d.0 as i32;
    (n(day) - n(start)).rem_euclid(372)
}

struct Checker<'a> {
    files: &'a [(String, &'a Json)],
    by_key: HashMap<String, &'a Json>,
    /// The league above each one (`leagues_above`).
    above: HashMap<&'a str, &'a str>,
    /// The competitions the player turned off.
    off: HashSet<String>,
    check: &'a dyn Fn(&str) -> bool,
    db: Option<&'a Database>,
    lang: Lang,
    /// The file being checked, and the original library's with its key.
    key: &'a str,
    doc: &'a Json,
    was: Option<&'static Json>,
    /// What was already said of it, so that a variant does not repeat what holds for the whole file.
    said: HashSet<(String, String)>,
    out: Vec<Finding>,
}

static NONE: Json = Json::Null;

/// A file in one of its seasons.
struct View<'a> {
    doc: &'a Json,
    season: Season<'a>,
    /// Said before a finding: "In 2002: ".
    when: String,
}

impl<'a> View<'a> {
    /// The season as the league's object in the game knows it: with its clubs and its legs.
    fn new(doc: &'a Json, mut season: Season<'a>, when: String) -> View<'a> {
        let number = |path: &str, season: &Season| value(doc, path, season).and_then(|v| in_year(v, season.year)).unwrap_or(0);
        if season.clubs == 0 && doc.at("class.type").str() == Some("league") {
            season.clubs = number("table.clubs", &season);
        }
        season.legs = number("rules.legs", &season);
        View { doc, season, when }
    }

    /// The season that starts in `year`, in which no condition holds that is the game's to say.
    fn of(doc: &'a Json, year: i64) -> View<'a> {
        View::new(doc, Season { year: year as i32, ..Season::default() }, String::new())
    }

    /// A member in the season. A list and a calendar are whole; of the other blocks, each member may come from another change.
    fn find(&self, path: &str) -> Option<&'a Json> {
        let stage = path.strip_prefix("stages.").and_then(|p| p.split_once('.'));
        match stage.and_then(|(k, member)| Some((k.parse().ok()?, member))) {
            Some((k, member)) => stage_value(self.doc, k, member, &self.season),
            None => value(self.doc, path, &self.season),
        }
    }

    fn at(&self, path: &str) -> &'a Json {
        self.find(path).unwrap_or(&NONE)
    }

    fn int(&self, path: &str) -> Option<i64> {
        small(self.at(path))
    }

    /// A member of the stage in place `k`.
    fn stage(&self, k: usize, member: &str) -> &'a Json {
        stage_value(self.doc, k, member, &self.season).unwrap_or(&NONE)
    }

    fn stages(&self) -> usize {
        self.doc.get("stages").arr().len()
    }

    /// The clubs of the table, or of each of its groups when the file counts them so.
    fn clubs(&self) -> Option<i64> {
        Some(self.season.clubs).filter(|n| *n > 0).or_else(|| in_year(self.at("table.clubs"), self.season.year))
    }

    /// The clubs of all the groups.
    fn total(&self) -> Option<i64> {
        let groups = self.int("groups.count").filter(|c| *c > 0 && !self.at("table.clubs_per").is_null()).unwrap_or(1);
        Some(self.clubs()? * groups)
    }

    /// Where a member of the season is written: in the change that gives it, or in the file.
    fn written(&self, path: &str) -> String {
        let keys: Vec<&str> = path.split('.').collect();
        // what `find` answers for is the calendar or goes to the first number, past the one of the stage
        let first = if keys[0] == "stages" { 2 } else { 0 };
        let whole = if keys[0] == "calendar" { 1 } else { (first..keys.len()).find(|i| keys[*i].parse::<u32>().is_ok()).unwrap_or(keys.len()) };
        let at = self.find(&keys[..whole].join(".")).and_then(|node| place_of(self.doc, node, ""));
        at.map_or(path.to_string(), |at| keys[whole..].iter().fold(at, |p, k| join(&p, k)))
    }
}

/// The path of a value of the file, by its address.
fn place_of(v: &Json, node: &Json, path: &str) -> Option<String> {
    if std::ptr::eq(v, node) {
        return Some(path.to_string());
    }
    let inside = |k: &str, x: &Json| place_of(x, node, &join(path, k));
    v.members().iter().find_map(|(k, x)| inside(k, x)).or_else(|| v.arr().iter().enumerate().find_map(|(i, x)| inside(&i.to_string(), x)))
}

/// An object with the members of a competition, or of a stage (`true`), and where it is in its file.
type Layer<'a> = (String, &'a Json, bool);

/// The file, each change by year or by number of clubs, each stage in them, each change of a stage.
fn layers(doc: &Json) -> Vec<Layer<'_>> {
    fn add<'a>(of: &'a Json, at: &str, stage: bool, out: &mut Vec<Layer<'a>>) {
        out.push((at.to_string(), of, stage));
        for (block, stage) in [("variants", stage), ("by_club_count", stage), ("stages", true)] {
            let v = of.get(block);
            let items = v.arr().iter().enumerate().map(|(i, x)| (i.to_string(), x)).chain(v.members().iter().map(|(k, x)| (k.clone(), x)));
            for (k, x) in items {
                add(x, &join(at, &format!("{block}.{k}")), stage, out);
            }
        }
    }
    let mut out = Vec::new();
    add(doc, "", false, &mut out);
    out
}

/// Whether a layer is a change by year.
fn by_year(layer: &&Layer) -> bool {
    layer.0.rsplit('.').nth(1) == Some("variants")
}

/// The years after the first one in which a change starts or ends, or the number of clubs is another.
fn years(layers: &[Layer]) -> BTreeSet<i64> {
    let ends = layers.iter().filter(by_year).flat_map(|(_, v, _)| [small(v.get("from")), small(v.get("until")).map(|y| y + 1)]).flatten();
    let counts = layers.iter().filter(|l| !l.2).flat_map(|l| l.1.at("table.clubs").members()).filter_map(|m| m.0.parse().ok()).filter(|y: &i64| (0..=LAST_YEAR).contains(y)).flat_map(|y| [y, y + 1]);
    ends.chain(counts).filter(|y| (FIRST_YEAR + 1..=LAST_YEAR).contains(y)).collect()
}

/// The years, each without a condition that is the game's to say and then with each known one of the file's.
fn every_season<'a>(doc: &'a Json, years: &BTreeSet<i64>) -> Vec<Season<'a>> {
    let conditions = Season::default().open_conditions(doc).into_iter().filter(|c| words::CONDITIONS.iter().any(|w| w.0 == *c));
    let facts: Vec<Vec<&str>> = [Vec::new()].into_iter().chain(conditions.map(|c| vec![c])).collect();
    years.iter().flat_map(|y| facts.iter().map(|f| Season { year: *y as i32, facts: f.clone(), ..Season::default() })).collect()
}

/// The numbers of clubs a file has something of its own for.
fn club_counts(doc: &Json) -> impl Iterator<Item = i64> + '_ {
    doc.get("by_club_count").members().iter().filter_map(|m| m.0.parse().ok()).filter(|n| (2..=256).contains(n))
}

/// The most clubs a competition has in a season; `None` when its file counts them by group, or does not say.
fn most_clubs(doc: &Json) -> Option<i64> {
    let layers = layers(doc);
    let said = layers.iter().filter(|l| !l.2).map(|l| l.1.at("table.clubs")).flat_map(|v| small(v).into_iter().chain(v.members().iter().filter_map(|m| small(&m.1))));
    said.chain(club_counts(doc)).max().filter(|n| *n > 0 && doc.at("table.clubs_per").is_null())
}

/// The rounds in which `size` clubs meet `legs` times; with an odd number one sits out each round.
pub fn rounds_for(size: i64, legs: i64) -> i64 {
    (size - 1 + size % 2) * legs
}

/// A number that can count clubs, rounds or groups; one out of reason is told by its range, and nothing is counted with it.
fn small(v: &Json) -> Option<i64> {
    v.int().filter(|n| (0..10_000).contains(n))
}

/// A number of clubs, which a file may give year by year.
fn in_year(v: &Json, year: i32) -> Option<i64> {
    small(v).or_else(|| [year.to_string().as_str(), "other", "other_years", "always"].iter().find_map(|k| small(v.get(k))))
}

/// The numbers of a list; empty when one of them does not count.
fn ints(list: &Json) -> Vec<i64> {
    list.arr().iter().map(small).collect::<Option<_>>().unwrap_or_default()
}

/// The numbers of the groups of a stage, which may start at -1.
fn ints_from(list: &Json) -> Vec<i64> {
    list.arr().iter().filter_map(Json::int).filter(|n| (-1..10_000).contains(n)).collect()
}

/// The known word closest to `word`, when it looks like a slip of it: at most about a third of the letters apart.
fn closest<'w>(word: &str, known: impl IntoIterator<Item = &'w str>) -> Option<&'w str> {
    let word: Vec<char> = word.to_lowercase().chars().collect();
    let apart = |k: &str| {
        let k: Vec<char> = k.chars().collect();
        let mut row: Vec<usize> = (0..=k.len()).collect();
        for (i, a) in word.iter().enumerate() {
            let mut corner = std::mem::replace(&mut row[0], i + 1);
            for (j, b) in k.iter().enumerate() {
                let up = std::mem::replace(&mut row[j + 1], 0);
                row[j + 1] = if a == b { corner } else { 1 + corner.min(up).min(row[j]) };
                corner = up;
            }
        }
        row[k.len()]
    };
    known.into_iter().map(|k| (apart(k), k)).min().filter(|(d, _)| *d <= (word.len() + 2) / 3).map(|x| x.1)
}

/// Whether a competition is the one of an option's `targets`: "eng_prm", or "eng_*" for all that begin so ("!eng_*" is for all
/// but those).
fn stands_for(target: &str, key: &str) -> bool {
    target.strip_suffix('*').map_or(target == key, |start| key.starts_with(start))
}

/// Whether two ids are of competitions of one nation: an id begins with its nation's.
fn same_nation(a: &str, b: &str) -> bool {
    a.split('_').next() == b.split('_').next()
}

/// The members a kind has; empty for one that is not an object of known members.
fn members_of(file_kind: &str, kind: Kind) -> Vec<&'static str> {
    match kind {
        Kind::Group(fields) => fields.iter().map(|f| f.key).collect(),
        Kind::Club => words::CLUB.iter().map(|f| f.key).collect(),
        Kind::Patch(own) => own.iter().chain(schema::patched(file_kind)).map(|f| f.key).collect(),
        _ => Vec::new(),
    }
}

/// The words a kind takes.
fn words_of(kind: Kind) -> Vec<&'static str> {
    match kind {
        Kind::Choice(words) => words.iter().map(|w| w.0).collect(),
        Kind::OneOf(kinds) => kinds.iter().flat_map(|k| words_of(*k)).collect(),
        _ => Vec::new(),
    }
}

fn join(path: &str, key: &str) -> String {
    if path.is_empty() { key.to_string() } else { format!("{path}.{key}") }
}

/// How many teams "3" or "5-8" stands for, and the last of them.
fn places(text: &str) -> Option<(i64, i64)> {
    let (a, b) = text.split_once('-').unwrap_or((text, text));
    let (a, b): (u16, u16) = (a.parse().ok()?, b.parse().ok()?);
    (b >= a).then(|| (i64::from(b - a) + 1, b.into()))
}

/// How many groups a stage has: their number, or the list of them.
fn group_count(s: &View, k: usize) -> Option<i64> {
    let groups = s.stage(k, "groups");
    small(groups).or(Some(groups.arr().len() as i64).filter(|n| *n > 0)).or_else(|| small(s.stage(k, "count")))
}

fn is_table(s: &View, k: usize) -> bool {
    matches!(s.stage(k, "type").str(), Some("league" | "groups"))
}

/// Whether the rounds of a list, or of the lists in it, are at the ground of the group's host.
fn at_a_host(rounds: &Json) -> bool {
    rounds.get("value").str() == Some("host") || rounds.arr().iter().any(at_a_host)
}

/// Whether a stage only shows the groups inside a table before it.
fn shown_only(s: &View, k: usize) -> bool {
    s.stage(k, "display_only").int() == Some(1)
}

/// The groups inside a table (`opponents`), of a stage or of the league's own (`None`): how many, and the clubs of the table
/// when the file says them.
fn groups_inside(s: &View, stage: Option<usize>) -> Option<(i64, Option<i64>)> {
    let named = |k: usize| Some(s.stage(k, "sides").arr().len() as i64).filter(|n| *n > 0);
    let (opponents, clubs) = stage.map_or_else(|| (s.at("table.opponents"), s.clubs()), |k| (s.stage(k, "opponents"), sizes(s, k).first().copied().or_else(|| named(k))));
    Some((small(opponents.get("groups"))?, clubs))
}

/// The size of each group of a stage played as a table; empty when the file does not say.
fn sizes(s: &View, k: usize) -> Vec<i64> {
    if !is_table(s, k) {
        return Vec::new();
    }
    let pots = s.stage(k, "pots").arr().len() as i64;
    let one_by_one = ["sizes", "size"].map(|list| ints(s.stage(k, list))).into_iter().find(|list| !list.is_empty());
    match (s.stage(k, "groups"), one_by_one, small(s.stage(k, "size"))) {
        (Json::Arr(groups), ..) => groups.iter().map(|g| g.arr().len() as i64 + pots).collect(),
        (_, Some(sizes), _) => sizes,
        (.., Some(size)) => vec![size; group_count(s, k).unwrap_or(0) as usize],
        _ => small(s.stage(k, "clubs")).into_iter().collect(),
    }
}

/// The sizes of the groups "g1", "g2"...: those of the main table or, when it has none, of the last stage before `k` played in
/// tables. `None` when the file does not say them.
fn groups_before(s: &View, k: usize) -> Option<Vec<i64>> {
    let main = ints(s.at("groups.sizes"));
    if !main.is_empty() {
        return Some(main);
    }
    if let Some(count) = s.int("groups.count").filter(|c| *c > 0) {
        return s.total().map(|n| vec![(n + count - 1) / count; count as usize]);
    }
    match (0..k).rev().find(|i| is_table(s, *i)) {
        Some(i) => Some(sizes(s, i)).filter(|x| !x.is_empty()),
        None => Some(Vec::new()),
    }
}

/// The stage a side cites, and which of its groups: by the number it has in the game or, in a file whose stages do not say it, by
/// its place in the list, where an empty item stands for one more group of the stage before it.
fn cited(s: &View, number: usize) -> Option<(usize, usize)> {
    let stages = s.doc.get("stages").arr();
    if stages.iter().any(|x| x.has("stage")) {
        return stage_at(s.doc, i32::try_from(number).ok()?, true).filter(|(k, _)| stages[*k].has("stage"));
    }
    let k = (0..=number).take(stages.len()).filter(|k| !stages[*k].get("type").is_null()).last()?;
    (number < stages.len()).then_some((k, number - k))
}

/// The ties of the last round of a knockout: how many teams win it.
fn winners(s: &View, k: usize) -> Option<i64> {
    small(s.stage(k, "rounds").arr().last()?.at("teams.1"))
}

/// What the engine does not take of the rounds of a stage in a season, and which round it is (from 0) when it is one. The
/// table of the game has as many as the original's file, or fewer by the ones that are there `only_if` something.
fn refused(was: &Json, doc: &Json, stage: i32, league: bool, season: &Season, lang: Lang) -> Option<(Level, Option<usize>, String)> {
    let wrong = |why: String| {
        let round = why.strip_prefix("round ").and_then(|r| r.split_once(':')?.0.parse::<usize>().ok()?.checked_sub(1));
        Some((Level::Error, round, say!(lang, "The game does not take these rounds, and the whole list stays out ({year}: {why}).",
            "O jogo não aceita estas rodadas, e a lista inteira fica de fora ({year}: {why}).", year = season.year, why = reason(&why, lang))))
    };
    let old = match rounds_of(was, stage, league, season, usize::MAX) {
        Ok(old) => old.filter(|r| r.first().is_some_and(|r| r.json.has("date") == league))?,
        Err(why) => return wrong(why),
    };
    let sure = old.iter().filter(|r| !r.json.has("only_if")).count();
    for n in [old.len(), sure] {
        match rounds_of(doc, stage, league, season, n).map(|r| r.map_or(0, |r| r.len())) {
            Ok(m) if m != n => return Some((Level::Warning, None, say!(lang, "The game plays {n} rounds here, and the file has {m}: the list stays out, and the game keeps its own.",
                "O jogo joga {n} rodadas aqui, e o arquivo tem {m}: a lista fica de fora, e o jogo usa a dele.", n = n, m = m))),
            Err(why) => return wrong(why),
            _ => {}
        }
        let mut table = vec![0; n * if league { LEAGUE_RECORD } else { CUP_RECORD }];
        if let Err(why) = write_stage(doc, stage, season, league, &mut table) {
            return wrong(why);
        }
    }
    None
}

/// Why `rounds` refuses a table, in the asked language.
fn reason(why: &str, lang: Lang) -> String {
    const WORDS: [(&str, &str); 30] = [
        ("a match with a day of its own without", "um jogo com dia próprio sem"),
        (" matches with a day of their own, the game has room for ", " jogos com dia próprio, e o jogo tem lugar para "),
        ("matches on days of their own (0x100 of \"bits\") without", "jogos em dias próprios (0x100 de \"bits\") sem"),
        ("a match day without", "um dia de jogos sem"),
        ("a match day after the end of the list", "um dia de jogos depois do fim da lista"),
        ("a third match needs the fourth number of", "um terceiro jogo precisa do quarto número de"),
        ("a match of a round the stage does not have", "um jogo de uma rodada que a fase não tem"),
        ("the original's file", "o arquivo do original"),
        (" rounds, the game has ", " rodadas, e o jogo tem "),
        (" is not in the season's year", " não é do ano da temporada"),
        ("a round without", "uma rodada sem"),
        ("a match without", "um jogo sem"),
        ("a segment without", "uma parte sem"),
        ("a segment's date", "a data de uma parte"),
        ("the year-end reference round falls outside the cases (case", "a rodada observada do fim do ano cai fora dos casos (caso"),
        ("the year-end reference round", "a rodada observada do fim do ano"),
        ("no year-end case", "não há o caso do fim do ano"),
        ("the main table has", "a tabela principal tem"),
        (" rounds, ", " rodadas, "),
        (", not ", ", não "),
        ("round ", "rodada "),
        ("weekday ", "dia da semana "),
        ("time of day", "horário"),
        ("date \"", "data \""),
        ("with a number out of range", "com um número fora da faixa"),
        ("\" is missing", "\" falta"),
        ("\" is ", "\" é "),
        (" (from ", " (de "),
        (" to ", " a "),
        (" has ", " tem "),
    ];
    let why = why.replace("\" is null", "\" is missing");
    match lang {
        Lang::En => why,
        Lang::Pt => WORDS.iter().fold(why, |text, (en, pt)| text.replace(en, pt)),
    }
}

impl<'a> Checker<'a> {
    fn add(&mut self, level: Level, path: &str, message: String) {
        self.out.push(Finding { level, file: self.key.to_string(), path: path.to_string(), message });
    }

    /// What is wrong in a season, once for each place and text.
    fn say(&mut self, level: Level, s: &View, path: &str, message: String) {
        let path = s.written(path);
        if self.said.insert((path.clone(), message.clone())) {
            self.add(level, &path, format!("{}{}", s.when, message));
        }
    }

    /// Whether an error was given for a value or for something in it.
    fn told(&self, path: &str) -> bool {
        self.out.iter().any(|f| f.level == Level::Error && f.file == self.key && f.path.strip_prefix(path).is_some_and(|rest| rest.is_empty() || rest.starts_with('.')))
    }

    /// " Did you mean ...?", or nothing when no known word is close.
    fn near<'w>(&self, word: &str, known: impl IntoIterator<Item = &'w str>) -> String {
        closest(word, known).map_or(String::new(), |k| say!(self.lang, " Did you mean \"{k}\"?", " Seria \"{k}\"?", k = k))
    }

    /// A competition as people know it.
    fn title(&self, id: &str) -> String {
        let doc = self.by_key.get(id).copied().unwrap_or(&Json::Null);
        ["label", "new_competition.name", "identity.db"].iter().find_map(|p| menu::text(doc.at(p), self.lang)).unwrap_or(id).to_string()
    }

    /// What is wrong with one file. `given` is the file before the original's went under it.
    fn look(&mut self, key: &'a str, doc: &'a Json, was: Option<&'static Json>, given: &Json) -> Vec<Finding> {
        (self.key, self.doc, self.was) = (key, doc, was);
        self.said.clear();
        let from = self.out.len();
        self.file(given);
        self.out.split_off(from)
    }

    fn file(&mut self, given: &Json) {
        let (doc, lang) = (self.doc, self.lang);
        if let Err(m) = header(given, lang) {
            return self.add(Level::Error, "", m);
        }
        if given.get("version").is_null() {
            self.add(Level::Warning, "version", say!(lang, "The file does not say its version: it is read as version 2.", "O arquivo não diz a versão dele: é lido como versão 2."));
        }
        let kind = doc.get("kind").str().unwrap_or("");
        match kind {
            "competition" | "nation" | "world" => {}
            "pack" => return self.pack(),
            k => return self.add(Level::Error, "kind", say!(lang, "\"{k}\" is not a kind of file: it is competition, nation, world or pack.",
                "\"{k}\" não é um tipo de arquivo: é competition, nation, world ou pack.", k = k)),
        }
        let id = doc.get("id").str().unwrap_or("");
        let own = key_of(doc).unwrap_or_default();
        if !valid_id(id) {
            self.add(Level::Error, "id", say!(lang, "\"{id}\" is not an id: only small letters, digits and \"_\".", "\"{id}\" não é um id: só letras minúsculas, números e \"_\".", id = id));
        } else if own != self.key {
            self.add(Level::Error, "id", say!(lang, "The file is \"{key}\" by its name and \"{own}\" by its id: they have to be the same.",
                "O arquivo é \"{key}\" pelo nome e \"{own}\" pelo id: os dois têm de ser iguais.", key = self.key, own = own));
        }
        if self.by_key.get(&own).is_some_and(|first| !std::ptr::eq(*first, doc)) {
            return self.add(Level::Error, "id", say!(lang, "Another file has the id \"{id}\" too: only the first one counts.",
                "Outro arquivo também tem o id \"{id}\": só o primeiro vale.", id = id));
        }
        if kind == "world" {
            // its disciplinary bodies are as a nation's; the rest of it is tables of the original, free in form
            self.other_names();
            self.part("world", "menus");
            for (name, _) in doc.get("menus").members() {
                self.menu(&join("menus", name));
            }
            self.part("world", "league_groups");
            self.world_rules();
            self.part("nation", "discipline");
            return self.discipline();
        }
        self.members();
        self.identity();
        self.complete();
        if kind == "competition" {
            let layers = layers(doc);
            self.turned_off();
            self.entrants();
            self.ruling_bodies();
            self.national_teams();
            self.cycle();
            self.hosts();
            self.places_elsewhere();
            self.changes(&layers);
            self.rules(&layers);
            self.closes(&layers);
            self.bands();
            self.ladder();
            self.areas();
            self.averages();
            self.keeps_size();
            self.ranking();
            self.played();
            self.season_end();
            self.one_after_the_other();
            self.nobody_in_a_stage();
            self.the_group_of_the_title();
            self.two_divisions();
            self.places_by_nation();
            self.made_on_one_day();
            self.ladder_goes_round();
        } else {
            self.windows();
            self.discipline();
            self.second_teams();
            self.awards();
            self.menu("menu");
        }
        self.options();
        if self.was != Some(doc) {
            self.of_the_nation();
            self.unread();
        }
        self.clubs();
    }

    /// The card rules the file changes, each as a whole: one that does not hold together leaves the game's own.
    fn discipline(&mut self) {
        let (doc, lang) = (self.doc, self.lang);
        let comps: Vec<&str> = self.by_key.keys().map(|k| &**k).collect();
        let mut wrong = Vec::new();
        for (i, body) in doc.get("discipline").arr().iter().enumerate() {
            let (at, inside) = (format!("discipline.{i}"), format!("discipline.{i}."));
            let told = self.out.iter().any(|f| f.file == self.key && (f.path == at || f.path.starts_with(&inside)));
            if !told && !self.was.is_some_and(|w| w.get("discipline").arr().contains(body)) {
                wrong.extend(Rule::read(body, &comps).err().map(|e| (at, e)));
            }
        }
        for (at, e) in wrong {
            self.add(Level::Error, &at, say!(lang, "The card rule does not hold together, and the game keeps its own: {e}.",
                "A regra de cartões não fecha, e o jogo fica com a dele: {e}.", e = e));
        }
        let new = self.was.is_none() && self.key.starts_with("nation:");
        for (i, body) in doc.get("discipline").arr().iter().enumerate() {
            if new && !body.get("rule_set").is_null() {
                self.add(Level::Error, &format!("discipline.{i}.rule_set"), say!(lang, "A new nation's body has no number of the original: take \"rule_set\" out, the game numbers it and the competitions cite it by its \"id\".",
                    "O órgão de um país novo não tem número no original: tire o \"rule_set\", o jogo numera e as competições o citam pelo \"id\"."));
            }
        }
    }

    /// The other names of the database's rows: each is of a name the game or a file looks for, this database has it, and no row
    /// is given to two names of the game's.
    fn other_names(&mut self) {
        let (doc, lang, db) = (self.doc, self.lang, self.db);
        let names = doc.get("names");
        if names.is_null() {
            return;
        }
        let kinds: Vec<&'static str> = KEY_NAMES.iter().map(|k| k.0).collect();
        if !matches!(names, Json::Obj(_)) {
            self.add(Level::Error, "names", say!(lang, "The other names of the database are given by kind: {kinds}.", "Os outros nomes da base são dados por tipo: {kinds}.", kinds = kinds.join(", ")));
        }
        let mut cited = HashSet::new();
        for file in self.by_key.values().filter(|f| f.get("kind").str() != Some("world")) {
            texts(file, &mut cited);
        }
        for (kind, given) in names.members() {
            let path = join("names", kind);
            let Some((_, keys)) = KEY_NAMES.iter().find(|k| k.0 == kind) else {
                self.unknown(kind, &path, &kinds);
                continue;
            };
            let is_name = |v: &Json| v.str().is_some_and(|n| !n.trim().is_empty());
            let wrong = |v: &Json| !v.is_null() && !is_name(v) && (v.arr().is_empty() || !v.arr().iter().all(is_name));
            if !matches!(given, Json::Obj(_)) || given.members().iter().any(|(_, v)| wrong(v)) {
                self.add(Level::Error, &path, say!(lang, "{place}: each name the game looks for has the name of the database, a list of names to be tried, or null for none.",
                    "{place}: cada nome que o jogo procura tem o nome da base, uma lista de nomes para tentar, ou null para nenhum.", place = path));
                continue;
            }
            let key = |name: &str| keys.iter().position(|k| k.split('|').any(|n| n.eq_ignore_ascii_case(name)));
            for (wanted, _) in given.members().iter().filter(|(wanted, _)| key(wanted).is_none() && !cited.contains(&folded(wanted))) {
                let near = self.near(wanted, keys.iter().flat_map(|k| k.split('|')));
                self.add(Level::Warning, &path, say!(lang, "Neither the game nor a file looks for \"{wanted}\": the other name does nothing.{near}",
                    "Nem o jogo nem um arquivo procura \"{wanted}\": o outro nome não faz nada.{near}", wanted = wanted, near = near));
            }
            let Some(db) = db.filter(|db| db.has(kind, "").is_some()) else { continue };
            let has = |name: &str| db.has(kind, name) == Some(true);
            let in_force = other_names(doc, kind, &has);
            let absent: Vec<String> = given.members().iter().filter(|m| !m.1.is_null()).map(|m| &m.0).filter(|w| !has(w) && !in_force.iter().any(|(x, _)| x == w)).map(|w| format!("\"{w}\"")).collect();
            if !absent.is_empty() {
                self.add(Level::Warning, &path, say!(lang, "This database does not have the names given for {n} of them, which stay without one: {absent}.",
                    "Esta base não tem os nomes dados para {n} deles, que ficam sem nenhum: {absent}.", n = absent.len(), absent = absent.join(", ")));
            }
            let mut rows: HashMap<String, &str> = HashMap::new();
            for (wanted, own) in in_force.into_iter().filter(|(wanted, _)| key(wanted).is_some()) {
                let first = if key(own).is_some() { own } else { rows.entry(folded(own)).or_insert(wanted) };
                if key(first) != key(wanted) {
                    self.add(Level::Warning, &path, say!(lang, "\"{own}\" is given for \"{wanted}\" and is \"{first}\" already: the game takes the two for one.",
                        "\"{own}\" é dado para \"{wanted}\" e já é \"{first}\": o jogo toma os dois por um só.", own = own, wanted = wanted, first = first));
                }
            }
        }
    }

    /// The rows of a menu of competitions: each says what it shows, and a nation's has the ones of that nation.
    fn menu(&mut self, path: &str) {
        let (doc, lang) = (self.doc, self.lang);
        let own = self.key.strip_prefix("nation:");
        for (i, row) in doc.at(path).arr().iter().enumerate() {
            let at = join(path, &i.to_string());
            if row.has("items") {
                self.menu(&join(&at, "items"));
                continue;
            }
            let of = menu::named(row);
            if of.str().is_none() {
                self.add(Level::Error, &at, say!(lang, "A row of the menu does not say what it shows: a competition (\"comp\"), a submenu (\"menu\" with \"items\") or \"-\", a line.",
                    "Uma linha do menu não diz o que mostra: uma competição (\"comp\"), um submenu (\"menu\" com \"items\") ou \"-\", uma linha separadora."));
            } else if let Some((nation, comp)) = own.zip(of.str().and_then(|id| self.by_key.get(id))).filter(|(nation, comp)| comp.at("identity.nation").str() != Some(*nation)) {
                let (id, of) = (comp.get("id").text(), comp.at("identity.nation").str().unwrap_or("-").to_string());
                self.add(Level::Warning, &at, say!(lang, "{id} is a competition of {of}, not of {nation}: it does not show in this menu.",
                    "{id} é uma competição de {of}, e não de {nation}: ela não aparece neste menu.", id = id.trim(), of = of, nation = nation));
            }
        }
    }

    /// What a pack has besides its files, which are checked one by one.
    fn pack(&mut self) {
        let (doc, lang) = (self.doc, self.lang);
        self.members();
        for (i, _) in doc.get("files").arr().iter().enumerate().filter(|f| key_of(f.1).is_none()) {
            self.add(Level::Error, &format!("files.{i}"), say!(lang, "A pack has the files of competitions and of nations, each with its id: this is none of them.",
                "Um pacote tem arquivos de competições e de países, cada um com o seu id: este não é nenhum deles."));
        }
        for (i, id) in doc.get("inactive").arr().iter().enumerate().filter_map(|(i, v)| Some((i, v.str()?))) {
            let at = format!("inactive.{i}");
            match self.by_key.get(id).copied().filter(|f| f.get("kind").str() == Some("competition")) {
                None => self.no_file(id, &at),
                Some(f) if !optional(id, f) => {
                    let title = self.title(id);
                    self.add(Level::Warning, &at, say!(lang, "{title} is not a competition that may be turned off: the game plays it all the same.",
                        "{title} não é uma competição que pode ser desligada: o jogo a joga mesmo assim.", title = title));
                }
                _ => {}
            }
        }
        self.options();
        self.clubs();
    }

    /// What a file has to say of itself when the original library has not said it.
    fn complete(&mut self) {
        let (doc, lang) = (self.doc, self.lang);
        let is_nation = doc.get("kind").str() == Some("nation");
        let any = |f: &Json, members: &[&str]| members.iter().any(|m| f.at(m).str().is_some_and(|n| !n.is_empty()));
        let says = |f: &Json, member: &str| match member {
            "identity.db" => names(f).next().is_some() || menu::texts(f.at("new_competition.name")).next().is_some(),
            "identity.nation" => any(f, &["identity.nation", "identity.confederation"]),
            _ => !f.at(member).is_null(),
        };
        let needed: &[&str] = if is_nation { &["identity.db"] } else { &["class.type", "identity.db", "identity.nation"] };
        let missing: Vec<&str> = needed.iter().copied().filter(|m| !says(doc, m) && self.was.is_none_or(|w| says(w, m))).collect();
        let Some(first) = missing.first() else { return };
        let missing: Vec<String> = missing.iter().map(|m| schema::place(doc, m, lang)).collect();
        let id = doc.get("id").str().unwrap_or("");
        let new = if self.was.is_some() { String::new() } else {
            let near = self.near(id, LIBRARY.iter().filter_map(|f| if is_nation { f.0.strip_prefix("nation:") } else { Some(f.0).filter(|k| same_nation(k, id)) }));
            say!(lang, " The original library has no \"{id}\" to take it from.{near}", " A biblioteca original não tem \"{id}\" para dar isso.{near}", id = id, near = near)
        };
        self.add(Level::Error, first, say!(lang, "The file has to say: {missing}.{new}", "O arquivo tem de dizer: {missing}.{new}", missing = missing.join(", "), new = new));
    }

    /// Whether a competition of the original may be turned off is not for a file to change; with which ones it goes, only for a
    /// file the hub plays it from (`needs`).
    fn turned_off(&mut self) {
        let (doc, lang) = (self.doc, self.lang);
        let Some(was) = self.was else { return };
        let yes = |f: &Json| f.get("optional").bool() == Some(true);
        for (member, same, more) in [("optional", yes(doc) == yes(was), ""), ("needs", doc.get("engine").str() == Some("data") || doc.get("needs") == was.get("needs"), pick(lang, " It holds with \"engine\": \"data\".", " Vale com \"engine\": \"data\"."))] {
            if !same && !self.told(member) {
                self.add(Level::Error, member, say!(lang, "{place}: in a competition of the original game this does not change, because the rest of the game rests on it. Take it out of the file.{more}",
                    "{place}: numa competição do jogo original isto não muda, porque o resto do jogo se apoia nela. Tire do arquivo.{more}", place = schema::place(doc, member, lang), more = more));
            }
        }
    }

    /// The ruling bodies the competition names: its nation has them, in its own file or in the one it is like.
    fn ruling_bodies(&mut self) {
        let (doc, lang) = (self.doc, self.lang);
        let id = doc.at("identity.nation").str().unwrap_or_default();
        let nation = |id: &str| self.by_key.get(&format!("nation:{id}")).copied();
        let bodies = nation(id).filter(|f| f.has("discipline")).or_else(|| nation(id).and_then(|f| nation(f.get("like").str()?)));
        let has: Vec<&str> = bodies.iter().flat_map(|f| f.get("discipline").arr()).filter_map(|b| b.get("id").str()).collect();
        let of = doc.at("constructor.discipline");
        let own = of.str() == Some(OWN) || of.is_null() && self.was.is_none();
        if !doc.get("discipline").is_null() {
            // not a reason to leave the competition out: the career goes on with the rules of its country
            let comps: Vec<&str> = self.by_key.keys().map(|k| &**k).collect();
            let text = match Rule::read(doc.get("discipline"), &comps) {
                _ if !own => say!(lang, "These card rules do not hold: the cards of this competition count together with others. To use them, choose \"This competition alone\" in \"Cards and bans\".",
                    "Estas regras de cartões não valem: os cartões desta competição contam junto com outros. Para usá-las, escolha \"Só esta competição\" em \"Cartões e suspensões\"."),
                Err(e) => say!(lang, "The card rules do not hold together, and the ones of its country or continent hold: {e}.",
                    "As regras de cartões não fecham, e valem as do país ou do continente dela: {e}.", e = e),
                Ok(_) => String::new(),
            };
            if !text.is_empty() {
                self.add(Level::Warning, "discipline", text);
            }
        }
        // the table of bans of one stage, in the place of the one of the body: a body by its name is one of the nation's
        let tables: Vec<usize> = (0..doc.get("stages").arr().len()).filter(|k| doc.at(&format!("stages.{k}")).has("bookings")).collect();
        if !tables.is_empty() {
            let comps: Vec<&str> = self.by_key.keys().map(|k| &**k).collect();
            let named = bodies.into_iter().flat_map(|f| f.get("discipline").arr()).find(|b| of.str().is_some() && b.get("id").str() == of.str());
            let body = named.cloned().or_else(|| body_of(doc, self.by_key.values().filter(|f| f.get("kind").str() != Some("competition")).copied())).unwrap_or_else(crate::discipline::plain);
            let wrong: Vec<(String, String)> = tables.iter().map(|k| format!("stages.{k}.bookings")).filter_map(|path| Some((of_a_stage(&body, doc.at(&path), &comps).err()?, path))).collect();
            for (e, path) in wrong {
                self.add(Level::Error, &path, say!(lang, "These bans do not hold together with the rule of the disciplinary body: {e}.", "Estas suspensões não fecham com a regra do órgão disciplinar: {e}.", e = e));
            }
        }
        let has: Vec<&str> = has.into_iter().chain(own.then_some(OWN)).collect();
        let stages = (0..doc.get("stages").arr().len()).map(|k| format!("stages.{k}.discipline"));
        for path in std::iter::once("constructor.discipline".to_string()).chain(stages) {
            if let Some(name) = doc.at(&path).str().filter(|n| !has.contains(n)) {
                self.add(Level::Error, &path, say!(lang, "The nation \"{id}\" has no disciplinary body \"{name}\" (it has: {has}): the matches would give no bans.",
                    "O país \"{id}\" não tem o órgão disciplinar \"{name}\" (tem: {has}): os jogos não dariam suspensão.", id = id, name = name, has = if has.is_empty() { "-".to_string() } else { has.join(", ") }));
            }
        }
    }

    /// A competition of national teams the hub plays: it is of no country, and its bans are the ones a national team serves.
    fn national_teams(&mut self) {
        let (doc, lang) = (self.doc, self.lang);
        if !rules::of_nations(doc) || !by_data(self.key, doc) {
            return;
        }
        if !doc.at("identity.nation").is_null() {
            self.add(Level::Error, "identity.nation", say!(lang, "A competition of national teams is of a continent or of the world (\"identity.confederation\"), and not of a country: the game would call nobody up.",
                "Uma competição de seleções é de um continente ou do mundo (\"identity.confederation\"), e não de um país: o jogo não convocaria ninguém."));
        }
        let stages = (0..doc.get("stages").arr().len()).map(|k| format!("stages.{k}.discipline"));
        for path in std::iter::once("constructor.discipline".to_string()).chain(stages).filter(|p| !doc.at(p).is_null() && !matches!(doc.at(p).int(), Some(0 | 255))) {
            self.add(Level::Error, &path, say!(lang, "A national team serves only the bans of FIFA's body (0): with another one they would never end. Take this out of the file.",
                "Uma seleção só cumpre as suspensões do órgão da FIFA (0): com outro, elas nunca acabariam. Tire isto do arquivo."));
        }
    }

    /// The hosts are of the editions there are, each one played in its own year: the game moves a past edition on at the new year.
    /// A source that takes them has where to.
    fn hosts(&mut self) {
        let (doc, lang) = (self.doc, self.lang);
        let editions = doc.at("hosts.editions").arr();
        if by_data(self.key, doc) {
            let (years, first) = (every(doc) as i64, doc.at("calendar.cycle.first").int());
            for (i, year) in editions.iter().enumerate().filter_map(|(i, e)| Some((i, e.get("year").int()?))) {
                if first.is_some_and(|first| (year - first).rem_euclid(years) != 0) {
                    self.add(Level::Warning, &format!("hosts.editions.{i}.year"), say!(lang, "There is no edition in {year}: these hosts are never asked for.",
                        "Não há edição em {year}: estas sedes nunca são usadas.", year = year));
                }
            }
            let year = editions.iter().find_map(|e| e.get("year").int()).filter(|y| (FIRST_YEAR - 20..=LAST_YEAR).contains(y)).map(|y| y as i32);
            if year.is_some_and(|year| days_of(doc, year).last().is_some_and(|last| last.year() > year)) {
                self.add(Level::Warning, "hosts.editions", say!(lang, "Matches of the year after the edition's have no host: the year of an edition with hosts is the one its matches are in (\"year\": 0 in the rounds).",
                    "Os jogos do ano seguinte ao da edição ficam sem sede: o ano de uma edição com sedes é o dos jogos dela (\"year\": 0 nas rodadas)."));
            }
        }
        let takes = |x: &Json| x.get("hosts").bool() == Some(true) || x.at("hosts.of").str().is_some();
        for (path, of) in sources(doc).into_iter().filter(|x| takes(x.1)).map(|(path, x)| (join(&path, "hosts"), x.get("hosts"))) {
            let (own, key) = (of.get("of").str().is_none(), of.get("of").str().unwrap_or(self.key));
            let has = self.by_key.get(key).is_some_and(|f| !f.at("hosts.editions").arr().is_empty()) || own && !editions.is_empty();
            if !has && (own || self.by_key.contains_key(key)) {
                let title = self.title(key);
                self.add(Level::Error, &path, say!(lang, "{title} does not say who its hosts are (\"hosts\", \"editions\"): nobody comes from here.",
                    "{title} não diz quem são as sedes (\"hosts\", \"editions\"): ninguém vem daqui.", title = title));
            }
        }
    }

    /// The places a competition takes its clubs from: words the format knows, of a competition there is, which is over on the day this
    /// one is set up; of the last edition of this one, only a cup with groups has them.
    fn places_elsewhere(&mut self) {
        let (doc, lang) = (self.doc, self.lang);
        let mut asked: Vec<&str> = Vec::new();
        let all = sources(doc).into_iter().flat_map(|(path, x)| x.get("places").arr().iter().enumerate().map(move |(k, side)| (format!("{path}.places.{k}"), side.str().unwrap_or(""))));
        for (path, word) in all.collect::<Vec<_>>() {
            match Side::read(word).map(|side| side.of) {
                None => self.add(Level::Error, &path, say!(lang, "\"{word}\" is not a place the format knows (as \"uefa_x:1\", \"uefa_x:stage:0:1\" or, of the last edition of this one, \"stage:0:1\").",
                    "\"{word}\" não é um lugar que o formato conhece (como \"uefa_x:1\", \"uefa_x:stage:0:1\" ou, da última edição desta, \"stage:0:1\").", word = word)),
                Some(None) if doc.at("class.type").str() != Some("group_cup") => self.add(Level::Error, &path, say!(lang, "\"{word}\" is a place of the last edition of this competition, and only a cup with groups keeps the tables until the next one: name the competition it is of.",
                    "\"{word}\" é um lugar da última edição desta competição, e só uma copa com grupos guarda as tabelas até a próxima: diga de que competição ele é.", word = word)),
                Some(Some(id)) if !asked.contains(&id) => {
                    asked.push(id);
                    self.cites(id, &path);
                    let (Some(of), Some(own)) = (self.by_key.get(id).copied().filter(|_| id != self.key), edition(doc, Day::new(31, 12, FIRST_YEAR as i32 + 8))) else { continue };
                    let Some(day) = set_up_on(doc, own) else { continue };
                    if edition(of, day).is_some_and(|year| days_of(of, year).last().is_some_and(|last| *last >= day)) {
                        let title = self.title(id);
                        self.add(Level::Error, &path, say!(lang, "{title} is still to be played on {day}, the day this one is set up (\"dates.setup\"): it has to be over before, and its next edition set up after.",
                            "{title} ainda tem jogos em {day}, o dia em que esta é montada (\"dates.setup\"): ela tem de acabar antes, e a próxima edição dela ser montada depois.", title = title, day = day));
                    }
                }
                _ => {}
            }
        }
    }

    /// A competition held every so many years says one of them, and the day each edition is set up on; a league is held every year.
    fn cycle(&mut self) {
        let (doc, lang) = (self.doc, self.lang);
        if !by_data(self.key, doc) || every(doc) < 2 {
            return;
        }
        if is_league(doc) {
            return self.add(Level::Error, "calendar.cycle.every", say!(lang, "A league is held every year: its clubs change with the ones of the other leagues.",
                "Uma liga é disputada todo ano: os clubes dela trocam com os das outras ligas."));
        }
        for (path, missing) in [("calendar.cycle.first", doc.at("calendar.cycle.first").int().is_none()), ("dates.setup", doc.at("dates.setup").str().and_then(schema::date).is_none())] {
            if missing && !self.told(path) {
                self.add(Level::Error, path, say!(lang, "{place} is missing: a competition held every {n} years needs one of its years (\"calendar.cycle.first\") and the day its editions are set up on (\"dates.setup\").",
                    "Falta {place}: uma competição disputada a cada {n} anos precisa de um dos anos dela (\"calendar.cycle.first\") e do dia em que as edições são montadas (\"dates.setup\").", place = schema::place(doc, path, lang), n = every(doc)));
            }
        }
    }

    /// The counts that have to close, season by season, and the rounds as the game takes them.
    fn closes(&mut self, layers: &[Layer<'a>]) {
        for s in self.seasons(layers) {
            self.calendar(&s);
            self.groups(&s);
            self.stages(&s);
            self.opponents(&s);
            self.penalties(&s);
            self.ties(&s);
            self.by_points(&s);
            self.apart(&s);
            self.on_the_screen(&s);
        }
        if self.was != Some(self.doc) {
            // the lists of what the hub plays are the file's own, and not to fit in the original's
            self.rounds(self.was.filter(|_| !by_data(self.key, self.doc)).unwrap_or(self.doc));
        }
    }

    /// What does not close in a competition by itself.
    fn faults(&self, doc: &Json) -> Vec<String> {
        let was = key_of(doc).and_then(|k| original(&k));
        let mut c = Checker { files: &[], by_key: self.by_key.clone(), above: HashMap::new(), off: HashSet::new(), check: self.check, db: None, lang: self.lang, key: "", doc, was, said: HashSet::new(), out: Vec::new() };
        c.closes(&layers(doc));
        c.out.into_iter().filter(|f| f.level == Level::Error).map(|f| f.message).collect()
    }

    /// The ready-made options, each over the competitions it is for: with it, what closed has to close.
    fn options(&mut self) {
        let (doc, lang) = (self.doc, self.lang);
        let own = doc.get("kind").str() == Some("competition");
        let mut each: Vec<(usize, &Json, &Json)> = Vec::new();
        for (i, option) in doc.get("presets").arr().iter().enumerate().filter(|o| COUNTED.iter().any(|m| o.1.get("patch").find(m).is_some())) {
            let targets = || option.get("targets").arr().iter().filter_map(Json::str);
            let named = |key: &str| targets().any(|t| stands_for(t, key)) && !targets().any(|t| t.strip_prefix('!').is_some_and(|t| stands_for(t, key)));
            let mut of: Vec<(&str, &Json)> = if own { vec![("", doc)] } else { self.by_key.iter().filter(|(key, _)| named(key)).map(|(key, f)| (key.as_str(), *f)).collect() };
            of.sort_by_key(|x| x.0);
            each.extend(of.into_iter().filter(|f| f.1.get("kind").str() == Some("competition")).map(|f| (i, option, f.1)));
        }
        let (mut told, mut left) = (None, MOST_SEASONS);
        for (i, option, f) in each {
            if told == Some(i) {
                continue;
            }
            let with = with_option(f, option.get("patch"));
            let Some(rest) = left.checked_sub(1 + with.get("variants").arr().len() + with.get("by_club_count").members().len()) else {
                return self.add(Level::Warning, &format!("presets.{i}"), say!(lang, "From this option on the counts were not checked: there are too many options for too many competitions.",
                    "Desta opção em diante as contas não foram conferidas: são opções demais para competições demais."));
            };
            left = rest;
            let faults = self.faults(&with);
            if faults.is_empty() {
                continue;
            }
            let before = self.faults(f);
            if let Some(why) = faults.into_iter().find(|m| !before.contains(m)) {
                told = Some(i);
                let name = option.get("label").str().or(option.get("name").str()).unwrap_or("");
                self.add(Level::Warning, &format!("presets.{i}"), say!(lang, "With the option \"{name}\" the counts do not close: {why}", "Com a opção \"{name}\" as contas não fecham: {why}", name = name, why = why));
            }
        }
    }

    /// A condition of a change by year as people know it.
    fn condition(&self, when: &str) -> String {
        words::CONDITIONS.iter().find(|w| w.0 == when).map_or(when.to_string(), |w| pick(self.lang, w.1, w.2).to_string())
    }

    /// The first season and each later one in which other changes hold, then each number of clubs with something of its own.
    fn seasons(&self, layers: &[Layer<'a>]) -> Vec<View<'a>> {
        let (doc, lang) = (self.doc, self.lang);
        let changes: Vec<&Json> = layers.iter().filter(by_year).map(|l| l.1).collect();
        // the kinds of year come round in four years
        let years = years(layers).into_iter().chain([FIRST_YEAR]).flat_map(|y| y..y + 4).collect();
        let (mut out, mut seen) = (Vec::new(), HashSet::new());
        for season in every_season(doc, &years) {
            let held: Vec<bool> = changes.iter().map(|v| season.holds(v)).collect();
            let when = match (season.facts.first(), season.year) {
                (Some(fact), _) => self.condition(fact) + ": ",
                (None, year) if i64::from(year) == FIRST_YEAR => String::new(),
                (None, year) => say!(lang, "In {year}: ", "Em {year}: ", year = year),
            };
            let view = View::new(doc, season, when);
            if seen.insert((held, view.clubs())) {
                out.push(view);
            }
        }
        for clubs in club_counts(doc) {
            let when = say!(lang, "With {n} clubs: ", "Com {n} clubes: ", n = clubs);
            out.push(View::new(doc, Season { year: FIRST_YEAR as i32, clubs, ..Season::default() }, when));
        }
        out
    }

    // -------------------------------------------------------------------------------------------- members and references

    /// The values against their lines, then the members without a line and what the file cites.
    fn members(&mut self) {
        let root = schema::root(self.doc.get("kind").str().unwrap_or(""));
        for (k, v) in self.doc.members() {
            if let Some(field) = root.iter().find(|f| f.key == k) {
                self.fits(field, v);
            }
        }
        self.walk(Kind::Group(root), self.doc, "");
    }

    /// One member of the file, checked as that of another kind of file.
    fn part(&mut self, file_kind: &str, key: &str) {
        let doc = self.doc;
        if let Some(line) = schema::root(file_kind).iter().find(|f| f.key == key) {
            self.fits(line, doc.get(key));
            self.walk(line.kind, doc.get(key), key);
        }
    }

    /// A member of the file against its line.
    fn fits(&mut self, field: &Field, v: &Json) {
        let (doc, lang) = (self.doc, self.lang);
        for (inside, what) in schema::misfits(doc.get("kind").str().unwrap_or(""), field, v, lang) {
            let path = if inside.is_empty() { field.key.to_string() } else { join(field.key, &inside) };
            let near = match (doc.at(&path).str(), schema::find(doc, &path)) {
                (Some(word), Some(place)) => self.near(word, words_of(place.kind)),
                _ => String::new(),
            };
            // a value of the original is kept even when it is a defect of it
            let level = if self.is_original(&path) { Level::Warning } else { Level::Error };
            self.add(level, &path, format!("{}: {}.{}", schema::place(doc, &path, lang), what, near));
        }
    }

    /// Whether the original library has this value in this place; a change by year may be at another place of its list.
    fn is_original(&self, path: &str) -> bool {
        let (Some(was), Some(v)) = (self.was, self.doc.find(path)) else { return false };
        match path.strip_prefix("variants.").and_then(|p| p.split_once('.')) {
            Some((_, inside)) => was.get("variants").arr().iter().any(|x| x.find(inside) == Some(v)),
            None => was.find(path) == Some(v),
        }
    }

    fn unknown(&mut self, key: &str, path: &str, known: &[&'static str]) {
        let near = self.near(key, known.iter().copied());
        let parent = path.rsplit_once('.').map_or("", |x| x.0);
        if parent.ends_with("class.modes") {
            return self.add(Level::Error, path, say!(self.lang, "The game has no mode \"{key}\".{near}", "O jogo não tem o modo \"{key}\".{near}", key = key, near = near));
        }
        let place = if parent.is_empty() { String::new() } else { format!(" ({})", schema::place(self.doc, parent, self.lang)) };
        self.add(Level::Warning, path, say!(self.lang, "The format has no member \"{key}\" here{place}: the game does not read it.{near}",
            "O formato não tem o campo \"{key}\" aqui{place}: o jogo não o lê.{near}", key = key, place = place, near = near));
    }

    /// The first round of a list without something the engine needs of it: the list goes in whole or not at all. Where the
    /// original's own round has nothing, the code fills it. Then the ties that may end without a winner.
    fn round_list(&mut self, fields: &'static [Field], rounds: &[Json], path: &str) {
        let needs: &[&str] = match fields {
            f if std::ptr::eq(f, competition::LEAGUE_ROUND) && !path.contains("group_matches") => &TABLE_ROUND,
            f if std::ptr::eq(f, competition::CUP_ROUND) => &CUP_ROUND,
            _ => return,
        };
        let missing = rounds.iter().enumerate().find_map(|(i, r)| {
            let at = join(path, &i.to_string());
            let filled = |m: &str| self.was.and_then(|w| w.find(&at)).is_some_and(|o| o.at(m).is_null());
            let named = |m: &str| m == "home" && !r.at("venue.stadium").is_null(); // one stadium, in the place of the ground
            needs.iter().find(|m| r.at(m).is_null() && !filled(m) && !named(m)).map(|m| (join(&at, m), at.clone()))
        });
        if let Some((member, round)) = missing {
            self.add(Level::Error, &round, say!(self.lang, "{place} is missing: the game needs it in every round of the list.",
                "Falta {place}: o jogo precisa disso em todas as rodadas da lista.", place = schema::place(self.doc, &member, self.lang)));
        }
        let third = rounds.iter().position(|r| r.get("name").int() == Some(crate::rounds::THIRD_PLACE));
        if let Some(k) = third.filter(|k| k + 1 < rounds.len()) {
            self.add(Level::Warning, &join(path, &k.to_string()), say!(self.lang, "The match for the third place is the last round of the list, after the final, even when it is played before it: the hub plays it as if it were there.",
                "O jogo do terceiro lugar é a última rodada da lista, depois da final, mesmo quando é disputado antes dela: a central o joga como se estivesse lá."));
        }
        for (i, r) in rounds.iter().enumerate() {
            let Some(legs) = small(r.at("pairing.1")) else { continue };
            let last = legs.max(1) + small(r.at("pairing.0")).unwrap_or(0);
            let (round, at) = (join(path, &i.to_string()), format!("{path}.{i}.bits.{last}"));
            let rules = |k: usize| r.get("bits").arr().get(k).and_then(Json::int).unwrap_or(0);
            let three = rules(1) & 0x10 != 0 && (legs != 2 || rules(2) & 0x10 == 0 || rules(1) & 0x21 == 0 || rules(2) & 0x21 == 0 || r.get("bits").arr().len() < 4);
            if three && !self.is_original(&join(&round, "bits")) {
                self.add(Level::Error, &join(&round, "bits"), say!(self.lang, "The best of three has two matches a tie (Pairing), the rule in both of them, penalties or a shoot-out in each (a draw would count for the away side), and the rules of the third match.",
                    "A melhor de três tem dois jogos por confronto (Confronto), a regra nos dois, pênaltis ou disputa em cada um (um empate contaria para o visitante) e as regras do terceiro jogo."));
            }
            let day = |m: &Json, plus: i64| schema::date(m.get("date").str()?).map(|(d, month)| Day::new(d as i32, month as i32, FIRST_YEAR as i32 + m.get("year").int().unwrap_or(0) as i32).plus(plus as i32));
            if day(r.get("draw"), 0).zip(day(r.get("match"), 0)).is_some_and(|(draw, first)| draw > first) {
                self.add(Level::Warning, &join(&round, "draw"), say!(self.lang, "This round is drawn after the day of its matches: they would all be played at once as the season closes. Look at the year of the draw.",
                    "Esta rodada é sorteada depois do dia dos jogos dela: eles seriam jogados todos de uma vez no fim da temporada. Confira o ano do sorteio."));
            }
            let third = day(r.get("match"), small(r.at("pairing.2")).unwrap_or(0) + 7).filter(|_| rules(1) & 0x10 != 0 && !three);
            if let (Some(third), Some(draw)) = (third, rounds.get(i + 1).and_then(|next| day(next.get("draw"), 0))) {
                if draw <= third && !self.is_original(&round) {
                    self.add(Level::Warning, &join(path, &format!("{}.draw", i + 1)), say!(self.lang, "This round is drawn before the third match of the one above it, a week after the second: it waits for it.",
                        "Esta rodada é sorteada antes do terceiro jogo da rodada de cima, uma semana depois do segundo: ela espera por ele."));
                }
            }
            let by_points = path.strip_suffix(".rounds").is_some_and(|stage| !self.doc.at(&join(stage, "extra_time")).is_null());
            let no_winner = !by_points && r.at(&format!("bits.{last}")).int().is_some_and(|rules| rules & DECIDES == 0);
            if no_winner && !(self.is_original(&join(&round, "bits")) && self.is_original(&join(&round, "pairing"))) {
                self.add(Level::Warning, &at, say!(self.lang, "{place}: when the last match of a tie is drawn nobody goes through. Choose penalties, or the side that has the advantage.",
                    "{place}: quando o último jogo de um confronto empata, ninguém passa. Escolha pênaltis, ou o lado que tem a vantagem.", place = schema::place(self.doc, &at, self.lang)));
            }
        }
    }

    fn walk(&mut self, kind: Kind, v: &'a Json, path: &str) {
        let file_kind = self.doc.get("kind").str().unwrap_or("");
        match (kind, v) {
            (Kind::List(Kind::Group(fields)), Json::Arr(items)) => self.round_list(fields, items, path),
            (Kind::Map(..), Json::Obj(cases)) if path.ends_with("christmas.cases") => {
                for (k, _) in cases.iter().filter(|(k, _)| !matches!(k.as_str(), "default" | "midweek") && !k.parse().is_ok_and(|n: u8| n < 8)) {
                    self.unknown(k, &join(path, k), &["default", "midweek"]);
                }
            }
            (Kind::Map(name, _), Json::Obj(m)) => {
                let numbers = NUMBERED.iter().find(|x| x.0 == name.0).map(|x| x.1);
                let competitions = BY_COMPETITION.contains(&name.0);
                for (k, _) in m {
                    match numbers {
                        Some(words) if k.parse::<i32>().is_err() && !words.contains(&k.as_str()) => self.unknown(k, &join(path, k), words),
                        None if competitions && !NO_COMPETITION.contains(&k.as_str()) => self.cites(k, &join(path, k)),
                        _ => {}
                    }
                }
            }
            (Kind::Group(_), Json::Obj(_)) if v.has("stadium") && v.has("town") && !v.has("nation") && file_kind == "competition" && self.doc.at("identity.nation").is_null() => {
                self.add(Level::Warning, path, say!(self.lang, "{place}: this competition is between countries, and the file does not say the one of the town (\"nation\"): a stadium the database does not have is a neutral ground without a name.",
                    "{place}: esta competição é entre países, e o arquivo não diz o da cidade (\"nation\"): um estádio que a base não tem fica um campo neutro sem nome.", place = schema::place(self.doc, path, self.lang)));
            }
            _ => {}
        }
        match (kind, v) {
            (_, Json::Null) | (Kind::Fixed, _) => {}
            (Kind::Comp, Json::Str(id)) => self.cites(id, path),
            (Kind::Nation, Json::Str(id)) => {
                if id != NO_NATION && !self.by_key.contains_key(&format!("nation:{id}")) {
                    let near = self.near(id, self.by_key.keys().filter_map(|k| k.strip_prefix("nation:")));
                    self.add(Level::Error, path, say!(self.lang, "There is no file of the nation \"{id}\".{near}", "Não há arquivo do país \"{id}\".{near}", id = id, near = near));
                }
            }
            (Kind::CompName, Json::Str(name)) if path != "identity.db" => {
                let others = path.strip_suffix(".db").map_or(&NONE, |of| self.doc.at(&format!("{of}.db_aliases"))).arr().iter().filter_map(Json::str);
                if self.db.is_some_and(|db| db.comp([name.as_str()].into_iter().chain(others)).is_none()) {
                    let place = schema::place(self.doc, path.strip_suffix(".db").unwrap_or(path), self.lang);
                    self.add(Level::Warning, path, say!(self.lang, "The competition \"{name}\", cited in {place}, is not in this database.",
                        "A competição \"{name}\", citada em {place}, não está nesta base.", name = name, place = place));
                }
            }
            (Kind::Money, _) if v.int() == Some(-1) && !path.contains(".prizes.") => {
                self.add(Level::Error, path, say!(self.lang, "{place}: only the prizes of a round may be -1, a share of the fund.", "{place}: só os prêmios de uma rodada podem ser -1, uma parte do fundo.",
                    place = schema::place(self.doc, path, self.lang)));
            }
            (Kind::Code(codes), Json::Num(_)) => {
                if !codes.iter().any(|c| Some(c.0) == v.int()) {
                    let known = codes.iter().map(|c| format!("{} = {}", c.0, pick(self.lang, c.1, c.2))).collect::<Vec<_>>().join("; ");
                    self.add(Level::Warning, path, say!(self.lang, "{place}: {n} is not one of the known values ({known}).", "{place}: {n} não é um dos valores conhecidos ({known}).",
                        place = schema::place(self.doc, path, self.lang), n = v.num().unwrap_or(0.0), known = known));
                }
            }
            (Kind::Bits(codes), Json::Num(_)) => {
                let known = codes.iter().fold(0, |all, c| all | c.0);
                if let Some(n) = v.int().filter(|n| n & !known != 0) {
                    self.add(Level::Warning, path, say!(self.lang, "{place}: {n} has rules that are not known ({rest}).", "{place}: {n} tem regras que não são conhecidas ({rest}).",
                        place = schema::place(self.doc, path, self.lang), n = n, rest = format!("{:#x}", n & !known)));
                }
            }
            (Kind::NationName, Json::Str(name)) if path != "identity.db" => self.nation_name(name, path),
            (Kind::Positions, _) => {
                let (list, mut seen) = (schema::positions(v).unwrap_or_default(), HashSet::new());
                // a range from 0 has the clubs that had no place
                if list.iter().any(|(first, last)| *first < 0 || (*first, *last) == (0, Some(0)) || last.is_some_and(|l| l < *first) || !seen.insert(*first)) && !self.is_original(path) {
                    self.add(Level::Error, path, say!(self.lang, "{place}: the places count from 1, each one is there once, and a range goes from the first to the last (\"1..4\", \"6..\").",
                        "{place}: as posições contam a partir de 1, cada uma aparece uma vez, e uma faixa vai da primeira à última (\"1..4\", \"6..\").", place = schema::place(self.doc, path, self.lang)));
                }
            }
            // a word of the format, or a sentence where a text is taken, names no file
            (Kind::OneOf(kinds), Json::Str(word)) if words_of(kind).contains(&word.as_str()) || (!valid_id(word) && kinds.iter().any(|k| matches!(k, Kind::Text))) => {}
            (Kind::OneOf(kinds), _) => {
                let file_or_name = kinds.iter().any(|k| matches!(k, Kind::Nation)) && kinds.iter().any(|k| matches!(k, Kind::NationName));
                match v {
                    Json::Str(id) if file_or_name => if !self.by_key.contains_key(&format!("nation:{id}")) && !nations::is_group(id, self.world()) {
                        match valid_id(id) {
                            true => {
                                let known = self.by_key.keys().filter_map(|k| k.strip_prefix("nation:")).chain(self.world().get("nation_groups").members().iter().map(|m| m.0.as_str()));
                                let near = self.near(id, known);
                                self.add(Level::Error, path, say!(self.lang, "\"{id}\" is neither the file of a nation nor a group of them.{near}", "\"{id}\" não é o arquivo de um país nem um grupo deles.{near}", id = id, near = near));
                            }
                            false => self.nation_name(id, path),
                        }
                    },
                    _ if schema::form_of(kinds, v).is_some() => self.walk(schema::chosen(kind, v), v, path),
                    _ => {}
                }
            }
            (_, Json::Obj(m)) => for (k, x) in m {
                let at = join(path, k);
                match schema::step(file_kind, kind, Some(v), k) {
                    Some(place) => self.walk(place.kind, x, &at),
                    None => {
                        let known = members_of(file_kind, kind);
                        if !known.is_empty() {
                            self.unknown(k, &at, &known)
                        }
                    }
                }
            },
            (_, Json::Arr(items)) => for (i, x) in items.iter().enumerate() {
                if let Some(place) = schema::step(file_kind, kind, Some(v), &i.to_string()) {
                    self.walk(place.kind, x, &join(path, &i.to_string()))
                }
            },
            _ => {}
        }
    }

    /// The rules of the whole world, and the groups of nations they may cite: a group has a name of its own.
    fn world_rules(&mut self) {
        let (doc, lang) = (self.doc, self.lang);
        for member in schema::world::WORLD {
            self.part("world", member.key);
        }
        for (k, s) in doc.get("suspended_nations").arr().iter().enumerate() {
            if let (Some(from), Some(until)) = (s.get("from").int(), s.get("until").int()) {
                if until < from {
                    self.add(Level::Error, &format!("suspended_nations.{k}.until"), say!(lang, "The suspension ends in {until}, before it starts ({from}).",
                        "A suspensão acaba em {until}, antes de começar ({from}).", until = until, from = from));
                }
            }
        }
        let money = doc.get("money");
        let numbers = std::iter::once(("money.prize_multiplier".to_string(), money.get("prize_multiplier"), schema::world::MULTIPLIER))
            .chain(money.get("rates_per_pound").members().iter().map(|(name, v)| (join("money.rates_per_pound", name), v, schema::world::RATE)));
        for (path, v, range) in numbers.filter(|(_, v, _)| !v.is_null()) {
            if !v.num().is_some_and(|n| range.contains(&n)) {
                self.add(Level::Error, &path, say!(lang, "{value} has to be a number from {from} to {to}.", "{value} tem de ser um número de {from} a {to}.", value = v.text().trim(), from = range.start(), to = range.end()));
            }
        }
        let known = |list: &[&str], name: &str| list.iter().any(|known| *known == name);
        for (name, _) in money.get("rates_per_pound").members().iter().filter(|(name, _)| !known(&schema::world::CURRENCIES, name)) {
            self.add(Level::Warning, &join("money.rates_per_pound", name), say!(lang, "The game has no currency \"{name}\"; it knows {all}.", "O jogo não tem a moeda \"{name}\"; ele conhece {all}.",
                name = name, all = schema::world::CURRENCIES.join(", ")));
        }
        for (name, _) in doc.get("national_team_dates").members().iter().filter(|(name, _)| !known(&schema::world::CONFEDERATIONS, name)) {
            self.add(Level::Error, &join("national_team_dates", name), say!(lang, "\"{name}\" is no confederation: {all}.", "\"{name}\" não é uma confederação: {all}.", name = name, all = schema::world::CONFEDERATIONS.join(", ")));
        }
        for (name, _) in doc.get("nation_groups").members() {
            let taken = nations::MADE.iter().any(|m| m.0 == name) || self.by_key.contains_key(&format!("nation:{name}"));
            if taken || !valid_id(name) {
                self.add(Level::Error, &join("nation_groups", name), say!(lang, "\"{name}\" is no name for a group of nations: small letters, digits and \"_\", and not the id of a nation nor a group the game has already.",
                    "\"{name}\" não serve de nome para um grupo de países: letras minúsculas, números e \"_\", e não o id de um país nem um grupo que o jogo já tem.", name = name));
            }
        }
    }

    /// The world's file in force.
    fn world(&self) -> &'a Json {
        self.by_key.get("world").copied().or_else(|| original("world")).unwrap_or(&NONE)
    }

    fn nation_name(&mut self, name: &str, path: &str) {
        if path.starts_with("nation_groups.") {
            return; // a group is for any database
        }
        if self.db.is_some_and(|db| db.nation(name).is_none()) {
            self.add(Level::Warning, path, say!(self.lang, "The nation \"{name}\", cited in {place}, is not in this database.",
                "O país \"{name}\", citado em {place}, não está nesta base.", name = name, place = schema::place(self.doc, path, self.lang)));
        }
    }

    /// A competition cited by its file. After ":" comes the part of it that is meant; "eng_*" stands for several.
    fn cites(&mut self, id: &str, path: &str) {
        let id = id.split(':').next().unwrap_or("");
        if path.contains("lines.") && path.ends_with(".places.cup") && valid_id(id) {
            return; // a line of a cup that is not there has no places, and is not shown
        }
        let found = if path.contains(".targets.") {
            self.by_key.keys().any(|k| stands_for(id.strip_prefix('!').unwrap_or(id), k))
        } else {
            self.by_key.contains_key(id)
        };
        if !found && self.said.insert((path.to_string(), id.to_string())) {
            self.no_file(id, path);
        }
    }

    fn no_file(&mut self, id: &str, path: &str) {
        let near = self.near(id, self.by_key.keys().map(|k| k.as_str()).filter(|k| same_nation(k, id) && *k != self.key));
        self.add(Level::Error, path, say!(self.lang, "There is no file of the competition \"{id}\", cited in {place}.{near}",
            "Não há arquivo da competição \"{id}\", citada em {place}.{near}", id = id, place = schema::place(self.doc, path, self.lang), near = near));
    }

    /// Whether a competition of the original is one that the career goes without: turned off, or a cup whose file says that nobody
    /// enters (`"entrants": []`).
    fn rests(&self) -> bool {
        let nobody = self.doc.has("entrants") && self.doc.get("entrants").arr().is_empty() && !is_league(self.doc);
        self.was.is_some() && (self.off.contains(self.key) || nobody && by_data(self.key, self.doc))
    }

    /// The competition or the nation in the database, and the roles only one competition of a nation has.
    fn identity(&mut self) {
        let (doc, lang) = (self.doc, self.lang);
        let names: Vec<&str> = names(doc).collect();
        let is_nation = doc.get("kind").str() == Some("nation");
        if let (Some(db), Some(name)) = (self.db, names.first()) {
            let there = if is_nation { names.iter().any(|n| db.nation(n).is_some()) } else { db.comp(names.iter().copied()).is_some() };
            if !there && is_nation {
                self.add(Level::Error, "identity.db", say!(lang, "The nation \"{name}\" is not in this database.", "O país \"{name}\" não está nesta base.", name = name));
            } else if !there && self.rests() {
                self.add(Level::Warning, "identity.db", say!(lang, "The competition \"{name}\" is not in this database, and it is not to be held: its file has nothing to do here.",
                    "A competição \"{name}\" não está nesta base, e não é para se realizar: o arquivo dela não tem o que fazer aqui.", name = name));
            } else if !there && doc.get("new_competition").members().is_empty() {
                self.add(Level::Error, "identity.db", say!(lang, "The competition \"{name}\" is not in this database: give it one of the database's names, or make it a new competition.",
                    "A competição \"{name}\" não está nesta base: dê a ela um nome que a base tenha, ou faça dela uma competição nova.", name = name));
            }
        }
        for (member, most) in [("name", 50), ("short_name", 25), ("abbreviation", 3)] {
            self.letters(&format!("new_competition.{member}"), most);
        }
        // the words the screens show in the place of the game's own
        let named = |(at, of): (String, &Json)| {
            let groups = of.at("labels.groups").arr().len();
            ["label".to_string(), "labels.stage".to_string()].into_iter().chain((0..groups).map(|g| format!("labels.groups.{g}"))).map(move |member| join(&at, &member)).collect::<Vec<_>>()
        };
        let stages = doc.get("stages").arr().iter().enumerate().map(|(k, stage)| (format!("stages.{k}"), stage));
        let words: Vec<String> = stages.chain([("table".to_string(), doc.get("table"))]).flat_map(named).chain(["lower_divisions_name".to_string()]).collect();
        words.iter().for_each(|at| self.letters(at, usize::MAX));
        if let Some(c) = menu::texts(doc.at("new_competition.name")).find_map(|n| n.chars().find(|c| REFUSED.contains(c))) {
            self.add(Level::Warning, "new_competition.name", say!(lang, "The name has \"{c}\", which no file of Windows may have, and the save has one with it: the game writes \"_\" in its place.",
                "O nome tem \"{c}\", que nenhum arquivo do Windows pode ter, e o save tem um com ele: o jogo escreve \"_\" no lugar.", c = c));
        }
        if !is_nation && original(self.key).is_none() {
            // the game finds a competition by the first of its names the database has, or by the new one's, cut to what it keeps
            let kept = |f: &Json| -> String {
                let there = self.db.and_then(|db| db.comp(self::names(f))).map(|c| c.name.as_str());
                let name = there.or_else(|| menu::text(f.at("new_competition.name"), Lang::En)).or_else(|| self::names(f).next());
                name.unwrap_or("").chars().take(50).collect::<String>().to_lowercase()
            };
            let own = kept(doc);
            let others = self.by_key.iter().filter(|(k, f)| f.get("kind").str() != Some("nation") && (original(k).is_some() || k.as_str() < self.key) && !own.is_empty() && kept(f) == own);
            if let Some(other) = others.map(|(k, _)| k.to_string()).min() {
                self.add(Level::Error, "identity.db", say!(lang, "The competition {other} has this name too: the game would take the two for one.",
                    "A competição {other} também tem este nome: o jogo tomaria as duas por uma só.", other = other));
            }
        }
        let nation = doc.at("identity.nation");
        for (i, role) in doc.at("identity.roles").arr().iter().enumerate() {
            if is_nation || nation.is_null() || self.off.contains(self.key) || !role.str().is_some_and(|r| SINGLE_ROLES.contains(&r)) {
                continue;
            }
            let me = self.files.iter().position(|f| std::ptr::eq(f.1, doc));
            let other = self.files.iter().enumerate().find(|(at, (key, f))| {
                // of two that are checked, the second one is told
                !std::ptr::eq(*f, doc) && f.at("identity.nation") == nation && f.at("identity.roles").arr().contains(role)
                    && self.in_force(f) && !self.off.contains(key) && (Some(*at) < me || !(self.check)(key))
            });
            if let Some((_, (key, _))) = other {
                let what = words::ROLES.iter().find(|w| Some(w.0) == role.str()).map_or("", |w| pick(lang, w.1, w.2));
                let other = self.title(key);
                self.add(Level::Error, &format!("identity.roles.{i}"), say!(lang, "\"{what}\" is already {other} ({key}): a nation has only one.",
                    "\"{what}\" já é {other} ({key}): um país só tem uma.", what = what, other = other, key = key));
            }
        }
    }

    /// A text of a file that the game shows: what does not fit is cut, and it has only the letters of its alphabet.
    fn letters(&mut self, path: &str, most: usize) {
        let (doc, lang) = (self.doc, self.lang);
        if let Some(n) = menu::texts(doc.at(path)).map(|t| t.chars().count()).max().filter(|n| *n > most) {
            let text = say!(lang, "{place} has {n} letters and the game keeps {most}: the rest is cut", "{place} tem {n} letras e o jogo guarda {most}: o resto é cortado",
                place = schema::place(doc, path, lang), n = n, most = most);
            self.add(Level::Warning, path, text + ".");
        }
        if let Some(c) = menu::texts(doc.at(path)).find_map(|n| n.chars().find(|c| *c as u32 > 0xff)) {
            self.add(Level::Warning, path, say!(lang, "The game has no letter \"{c}\": it writes \"_\" in its place.", "O jogo não tem a letra \"{c}\": ele escreve \"_\" no lugar.", c = c));
        }
    }

    fn in_force(&self, doc: &Json) -> bool {
        key_of(doc).and_then(|k| self.by_key.get(&k)).is_some_and(|f| std::ptr::eq(*f, doc))
    }

    /// Where the clubs come from: each entrant says it, by places the other competition has; one the player may turn off needs
    /// another source, unless this competition goes off with it (`needs`).
    fn entrants(&mut self) {
        let (doc, lang) = (self.doc, self.lang);
        let needs = doc.get("needs").arr();
        let by_sources = by_data(self.key, doc) && matches!(doc.at("class.type").str(), Some("cup" | "super_cup" | "group_cup"));
        // a pack has said which ones are off: the others are held
        let chosen = self.files.iter().any(|f| f.1.get("kind").str() == Some("pack") && f.1.has("inactive"));
        self.by_rank();
        for (i, e) in doc.get("entrants").arr().iter().enumerate() {
            let at = format!("entrants.{i}");
            for member in if by_sources && !of_the_game(doc, doc.get("entrants").arr(), i) { not_understood(e) } else { Vec::new() } {
                let path = join(&at, &member);
                // as `entrants::entrants` completes the list
                let left = match (doc.at("identity.nation").is_null(), wanted(doc, &View::of(doc, FIRST_YEAR).season), doc.at("class.type").str()) {
                    (false, Some(_), _) => pick(lang, "the places left over go to the best clubs of the country that are not in yet", "as vagas que sobram vão para os melhores clubes do país que ainda não entraram"),
                    (_, _, Some("group_cup")) => pick(lang, "the places left over stay empty, and the last groups go with fewer teams", "as vagas que sobram ficam vazias, e os últimos grupos ficam com menos times"),
                    _ => pick(lang, "the places left over stay empty, and the cup is played by the clubs there are", "as vagas que sobram ficam vazias, e a copa é jogada pelos clubes que houver"),
                };
                self.add(Level::Warning, &path, say!(lang, "{place}: only the game's own code knows what to do with this, and the hub passes over it. The rest of this source holds, and {left}.",
                    "{place}: só o código do próprio jogo sabe o que fazer com isto, e a central passa por cima. O resto desta origem vale, e {left}.", place = schema::place(doc, &path, lang), left = left));
            }
            let from = e.get("from").str().unwrap_or("");
            let source = self.by_key.get(from).copied();
            // (the clubs of a state are there with its championship turned off)
            if !e.has("fallback") && e.get("by").is_null() && from != self.key && !needs.iter().any(|n| n.str() == Some(from)) && source.is_some_and(|f| optional(from, f)) && (!chosen || self.off.contains(from)) {
                let title = self.title(from);
                self.add(Level::Warning, &join(&at, "from"), say!(lang, "{title} may be turned off by the player: say who enters in that case (\"fallback\").",
                    "{title} pode ser desligada pelo jogador: diga quem entra nesse caso (\"fallback\").", title = title));
            }
            if is_league(doc) && by_data(self.key, doc) && e.has("clubs") && ["if.plays", "if.not.plays"].iter().any(|m| !e.at(m).is_null()) {
                self.add(Level::Warning, &join(&at, "if"), pick(lang, "The clubs of a league are put in place before the career has any competition: \"plays\" is always no here.",
                    "Os clubes de uma liga são postos no lugar antes de a carreira ter qualquer competição: aqui \"plays\" é sempre não.").to_string());
            }
            if self.told(&at) || self.was.is_some_and(|w| w.get("entrants").arr().contains(e)) {
                continue;
            }
            if !has_source(e) {
                self.add(Level::Error, &at, say!(lang, "This entrant does not say where the clubs come from: give it a competition (\"from\") or a list (\"clubs\").",
                    "Este participante não diz de onde vêm os clubes: dê a ele uma competição (\"from\") ou uma lista (\"clubs\")."));
            }
            // (a division has clubs of its own to say more of)
            if from == self.key && doc.at("class.type").str() != Some("league") && doc.at("table.division").str() != Some(self.key) && !OF_THE_LAST.iter().any(|m| e.has(m)) {
                self.add(Level::Error, &join(&at, "from"), say!(lang, "The competition takes its clubs from itself: say which ones of the last edition (\"winner\", \"positions\").",
                    "A competição tira os clubes dela mesma: diga quais da última edição (\"winner\", \"positions\")."));
            }
            let last = schema::positions(e.get("positions")).and_then(|p| p.into_iter().map(|(first, last)| last.unwrap_or(first)).max());
            if let Some((last, clubs)) = last.zip(source.and_then(most_clubs)).filter(|(last, clubs)| last > clubs) {
                let title = self.title(from);
                self.add(Level::Error, &join(&at, "positions"), say!(lang, "{title} has {clubs} clubs: there is no place {last}.", "{title} tem {clubs} clubes: não há a posição {last}.",
                    title = title, clubs = clubs, last = last));
            }
        }
    }

    /// The pairs of a country: two clubs each, and a club in one pair alone.
    fn second_teams(&mut self) {
        let (doc, lang) = (self.doc, self.lang);
        let name = |c: &Json| c.str().or(c.get("name").str()).or(c.get("db").str()).map(folded);
        let mut seen: HashSet<String> = HashSet::new();
        for (i, pair) in doc.at("b_teams.pairs").arr().iter().enumerate().filter(|(_, p)| p.arr().len() == 2) {
            let again = pair.arr().iter().filter_map(name).find(|n| !seen.insert(n.clone()));
            if let Some(club) = again {
                self.add(Level::Error, &format!("b_teams.pairs.{i}"), say!(lang, "\"{club}\" is in another pair, or is both teams of this one: a club has one second team, and is the second team of one club.",
                    "\"{club}\" está em outro par, ou é os dois times deste: um clube tem um segundo time, e é o segundo time de um clube só.", club = club));
            }
        }
        for (i, swap) in doc.get("club_swaps").arr().iter().enumerate() {
            let clubs = swap.get("clubs").arr();
            if clubs.len() != 2 || clubs[0] == clubs[1] {
                self.add(Level::Error, &format!("club_swaps.{i}"), say!(lang, "A swap is of two different clubs.", "Uma troca é entre dois clubes diferentes."));
            }
        }
        let game = ["ger", "por", "spa"].contains(&doc.get("id").str().unwrap_or(""));
        if doc.at("b_teams.pairs").str() == Some("database") && !game {
            self.add(Level::Warning, "b_teams.pairs", say!(lang, "The game knows second teams of Germany, Portugal and Spain alone: list the pairs of this country.", "O jogo só conhece segundos times da Alemanha, da Espanha e de Portugal: liste os pares deste país."));
        }
    }

    /// The awards of a nation: each says what its kind goes by, its competition can give it, and it is there once.
    fn awards(&mut self) {
        let (doc, lang) = (self.doc, self.lang);
        let mut seen: HashSet<String> = HashSet::new();
        for (i, award) in doc.get("awards").arr().iter().enumerate() {
            let at = format!("awards.{i}");
            let of = award.get("award");
            let names: Vec<&str> = of.str().or(of.get("db").str()).into_iter().chain(of.get("aliases").arr().iter().filter_map(Json::str)).filter(|n| !n.trim().is_empty()).collect();
            let (Some(name), kind) = (names.first(), award.get("kind").str().unwrap_or("")) else {
                self.add(Level::Error, &at, say!(lang, "This award does not say which one of the database it is (\"award\").", "Este prêmio não diz qual da base ele é (\"award\")."));
                continue;
            };
            let what = |member: &str| schema::place(doc, &join(&at, member), lang).rsplit(" > ").next().unwrap_or(member).to_string();
            if !seen.insert(folded(name)) {
                self.add(Level::Error, &join(&at, "award"), say!(lang, "\"{name}\" is in the list twice: an award is given once.", "\"{name}\" está na lista duas vezes: um prêmio sai uma vez só.", name = name));
            } else if self.db.is_some_and(|db| db.has("awards", "").is_some() && !names.iter().any(|n| db.has("awards", n) == Some(true))) {
                self.add(Level::Warning, &join(&at, "award"), say!(lang, "The award \"{name}\" is not in this database: nobody wins it.", "O prêmio \"{name}\" não está nesta base: ninguém o ganha.", name = name));
            }
            if self.told(&at) || kind.is_empty() {
                continue;
            }
            for (member, _) in award.members().iter().filter(|(m, v)| !v.is_null() && !["award", "kind", "reputation"].contains(&m.as_str()) && !awards::goes_by(kind).contains(&m.as_str())) {
                self.add(Level::Warning, &join(&at, member), say!(lang, "\"{name}\" does not go by this, and the game passes over it: {member}.", "\"{name}\" não olha para isto, e o jogo passa por cima: {member}.", name = name, member = what(member)));
            }
            if let Some(member) = awards::lacks(award) {
                self.add(Level::Error, &at, say!(lang, "\"{name}\" needs one more thing to be given: {member}.", "\"{name}\" precisa de mais uma coisa para sair: {member}.", name = name, member = what(member)));
            } else if let Some((member, why)) = awards::at_odds(award) {
                self.add(Level::Error, &join(&at, member), say!(lang, "\"{name}\", {member}: the game has no such award: {why}.", "\"{name}\", {member}: o jogo não tem um prêmio assim: {why}.", name = name, member = what(member), why = pick(lang, why.0, why.1)));
            }
            // a manager is judged by a table, and the best of a month by the division his club is in
            let comp = award.get("competition").str().unwrap_or("");
            let table = |f: &Json| is_league(f) || f.at("class.type").str() == Some("group_cup") && (kind == "manager_of_year" || f.at("table.division").str() == Some(comp));
            if (kind.ends_with("month") || kind.starts_with("manager")) && self.by_key.get(comp).is_some_and(|f| !table(f)) {
                let title = self.title(comp);
                self.add(Level::Error, &join(&at, "competition"), say!(lang, "\"{name}\" is of a league, and {title} is a cup.", "\"{name}\" é de uma liga, e {title} é uma copa.", name = name, title = title));
            }
        }
    }

    /// The sources by the ranking of the countries: a ranking, its first and its last place, the winner of a cup by its role; and
    /// not the same places of the same countries twice.
    fn by_rank(&mut self) {
        let (doc, lang) = (self.doc, self.lang);
        let mut asked: Vec<(usize, i64, i64, String, Vec<i64>)> = Vec::new();
        for (i, e) in doc.get("entrants").arr().iter().enumerate() {
            let (from, at) = (e.get("from"), format!("entrants.{i}.from"));
            let role = from.get("role").str().unwrap_or("");
            if !from.has("rank") {
                continue;
            }
            let [first, last] = ints(from.get("rank"))[..] else {
                self.add(Level::Error, &join(&at, "rank"), pick(lang, "The places in the ranking are two: the first country and the last.", "Os lugares no ranking são dois: o primeiro país e o último.").to_string());
                continue;
            };
            if first < 1 || last < first {
                self.add(Level::Error, &join(&at, "rank"), say!(lang, "The places in the ranking go from the first, 1 or more, to the last: not from {first} to {last}.",
                    "Os lugares no ranking vão do primeiro, 1 ou mais, ao último: não de {first} a {last}.", first = first, last = last));
                continue;
            }
            if ["winner", "runner_up", "third"].iter().any(|m| e.get(m).bool() == Some(true)) == role.is_empty() {
                self.add(Level::Error, &join(&at, "role"), pick(lang, "The winner of a cup of each country goes with the role of the cup (\"role\": \"nation.main_cup\"), and the role with the winner.",
                    "O campeão de uma copa de cada país vai com o papel da copa (\"role\": \"nation.main_cup\"), e o papel com o campeão.").to_string());
                continue;
            }
            let places = schema::positions(e.get("positions")).map_or(vec![1], |p| p.into_iter().flat_map(|(a, b)| a..=b.unwrap_or(a + 63).min(a + 63)).collect());
            let limited = e.has("count") || e.has("max") || !role.is_empty(); // (one country to spare is how a place that is not needed goes on)
            let twice = asked.iter().find(|(_, a, b, of, p)| !limited && *of == from.get("of").text() && first <= *b && *a <= last && p.iter().any(|n| places.contains(n))).map(|x| x.0);
            if let Some(j) = twice {
                self.add(Level::Warning, &join(&at, "rank"), say!(lang, "Lines {a} and {b} ask the same places of the same countries: the second finds the clubs already in.",
                    "As linhas {a} e {b} pedem as mesmas posições dos mesmos países: a segunda acha os clubes já dentro.", a = j + 1, b = i + 1));
            }
            if !limited {
                asked.push((i, first, last, from.get("of").text(), places));
            }
        }
    }

    /// Where the clubs of a file have to be from, as IDs of the database.
    fn home_of(&self, doc: &Json, db: &Database) -> (Option<i32>, Option<i32>) {
        let nation = doc.at("identity.nation").str().and_then(|n| self.by_key.get(&format!("nation:{n}"))).copied().unwrap_or(&Json::Null);
        home(doc, nation, db)
    }

    /// The clubs against the database, and from the right place unless they are guests. Of a pack, those of its options.
    fn clubs(&mut self) {
        let (doc, lang) = (self.doc, self.lang);
        let is_pack = doc.get("kind").str() == Some("pack");
        let refs: Vec<_> = club_refs(doc).into_iter().filter(|r| !is_pack || r.path.starts_with("presets.")).collect();
        let youth = teams::youth(doc);
        if !youth && doc.get("teams").str() == Some("youth") {
            self.add(Level::Warning, "teams", say!(lang, "A division is played by the clubs themselves: the game goes without this.", "Uma divisão é jogada pelos próprios clubes: o jogo ignora isto."));
        }
        if youth && doc.at("identity.nation").str().is_none() {
            self.add(Level::Error, "teams", say!(lang, "Only a competition of a country is played by the youth teams of its clubs.", "Só uma competição de um país é jogada pelos times de base dos clubes dele."));
        }
        let mut seen = HashSet::new();
        for r in &refs {
            let Some(name) = r.names.first() else {
                self.add(Level::Error, &r.path, say!(lang, "The club has no name: the name checks the ID and finds the club in another database.",
                    "O clube está sem nome: é o nome que confere o ID e acha o clube em outra base."));
                continue;
            };
            let list = r.path.trim_end_matches(".club").rsplit_once('.').map_or("", |x| x.0);
            if list.starts_with("entrants.") && !seen.insert((list, r.id, folded(name))) {
                self.add(Level::Warning, &r.path, say!(lang, "\"{name}\" is in this list twice.", "\"{name}\" está duas vezes nesta lista.", name = name));
            }
        }
        let Some(db) = self.db else { return };
        let own = self.home_of(doc, db);
        // the place to check the clubs against is not in the database
        if own == (None, None) && refs.iter().any(|r| !r.guest && !r.path.contains("groups.")) {
            let (of, name) = if national(doc) {
                let nation = doc.at("identity.nation").str().and_then(|n| self.by_key.get(&format!("nation:{n}"))).copied();
                ("identity.nation", nation.and_then(|n| names(n).next()).map(str::to_string))
            } else {
                ("identity.confederation", doc.at("identity.confederation").str().filter(|c| *c != "fifa").map(str::to_uppercase))
            };
            if let Some(name) = name.filter(|_| !is_pack && !self.told(of)) {
                self.add(Level::Warning, of, say!(lang, "{place}: {name} was not found in this database, so nothing was checked of where the clubs come from.",
                    "{place}: {name} não foi achado nesta base, e por isso a origem dos clubes não foi conferida.", place = schema::place(doc, of, lang), name = name));
            }
        }
        // (the clubs of a ranking are of anywhere, and it goes without the ones the database lacks: told once)
        let (ranked, refs): (Vec<_>, Vec<_>) = refs.iter().partition(|r| r.path.starts_with("ranking."));
        let lacking: Vec<&str> = ranked.iter().filter(|r| db.find_club(r.id, &r.names, None, None).is_none()).filter_map(|r| r.names.first().copied()).collect();
        if !lacking.is_empty() {
            self.add(Level::Warning, "ranking.clubs", say!(lang, "{n} of the {all} clubs of the ranking are not in this database: {list}.", "{n} dos {all} clubes do ranking não estão nesta base: {list}.",
                n = lacking.len(), all = ranked.len(), list = lacking.join(", ")));
        }
        let mut unknown = Vec::new(); // the clubs whose youth team is made from the file alone: told once, for one may be a slip
        for r in refs.into_iter().filter(|r| !r.names.is_empty()) {
            let name = r.names[0];
            // the clubs of an option of a pack are from the place of the first competition it is for
            let of_option = || self.by_key.get(doc.at(&format!("presets.{}.targets.0", r.path.split('.').nth(1)?)).str()?).copied();
            let (of_nation, of_continent) = if is_pack { of_option().map_or(own, |f| self.home_of(f, db)) } else { own };
            let in_groups = r.path.contains("groups."); // the club is checked where it enters
            // a preset may be meant for the database of its own pack, and a list with a condition for another one; a derby, a pair
            // of second teams, a season before the career, who stays out or a club with a rule of its own is only left out
            let line = r.path.strip_prefix("entrants.").and_then(|p| p.split('.').next()).map(|k| self.doc.at(&format!("entrants.{k}")));
            let elsewhere = ["averages.before", ".exclude"].iter().any(|of| r.path.contains(of)) || line.is_some_and(|line| line.has("if"));
            // (the places a cup's list leaves empty are filled as any other)
            let of_a_cup = r.path.starts_with("entrants.") && matches!(self.doc.at("class.type").str(), Some("cup" | "group_cup" | "super_cup"));
            let left_out = in_groups || elsewhere || of_a_cup || ["presets.", "b_teams.", "club_swaps.", "squad."].iter().any(|of| r.path.starts_with(of));
            let [level, of_another] = [left_out, elsewhere].map(|out| if out { Level::Warning } else { Level::Error });
            let found = db.find_club(r.id, &r.names, of_nation, of_continent).filter(|f| !youth || of_nation.is_none_or(|n| n == f.club.nation));
            let Some(found) = found else {
                if youth {
                    // (an entry with more than its name says that its team is to be made)
                    if doc.at(&r.path).str().is_some() && !unknown.contains(&name) {
                        unknown.push(name);
                    }
                    continue;
                }
                let others = r.names[1..].iter().map(|n| format!("\"{n}\"")).collect::<Vec<_>>().join(", ");
                let others = if others.is_empty() { others } else { say!(lang, " (nor {others})", " (nem {others})", others = others) };
                self.add(level, &r.path, say!(lang, "The club \"{name}\"{others} is not in this database.", "O clube \"{name}\"{others} não está nesta base.", name = name, others = others));
                continue;
            };
            let club = found.club;
            if let Some(id) = r.id.filter(|_| !found.by_id) {
                self.add(Level::Warning, &r.path, say!(lang, "The ID {id} is not this club's in this database: \"{name}\" was found by its name, with the ID {found}.",
                    "O ID {id} não é deste clube nesta base: \"{name}\" foi achado pelo nome, com o ID {found}.", id = id, name = name, found = club.id));
            }
            if !found.by_id && found.same_name > 1 {
                self.add(Level::Warning, &r.path, say!(lang, "\"{name}\" is the name of {n} clubs of this database: the first one is taken (ID {found}). Give the ID to choose.",
                    "\"{name}\" é o nome de {n} clubes desta base: vale o primeiro (ID {found}). Dê o ID para escolher.", name = name, n = found.same_name, found = club.id));
            }
            if in_groups {
                continue;
            }
            if !r.guest && club.nation < 0 && of_nation.or(of_continent).is_some() {
                self.add(level, &r.path, say!(lang, "\"{name}\" is a club of no country in this database: the game goes without it.",
                    "\"{name}\" não é clube de nenhum país nesta base: o jogo fica sem ele.", name = name));
                continue;
            }
            let place = |db: &Database, nation: i32| db.nations.iter().find(|n| n.id == nation).map_or(String::new(), |n| n.name.clone());
            if !r.guest && of_nation.is_some_and(|n| n != club.nation) {
                let (theirs, ours) = (place(db, club.nation), place(db, of_nation.unwrap_or(-1)));
                self.add(of_another, &r.path, say!(lang, "\"{name}\" is a club of {theirs}, not of {ours}: mark it as a guest if it was invited.",
                    "\"{name}\" é um clube de {theirs}, não de {ours}: marque como convidado se ele foi convidado.", name = name, theirs = theirs, ours = ours));
            }
            if !r.guest && of_continent.is_some_and(|c| c != db.continent_of(club.nation)) {
                let theirs = place(db, club.nation);
                self.add(of_another, &r.path, say!(lang, "\"{name}\" is a club of {theirs}, outside the continent of the competition: mark it as a guest if it was invited.",
                    "\"{name}\" é um clube de {theirs}, fora do continente da competição: marque como convidado se ele foi convidado.", name = name, theirs = theirs));
            }
        }
        if !unknown.is_empty() {
            let list = unknown.join(", ");
            self.add(Level::Warning, "teams", say!(lang, "{n} clubs of the lists are not in this database: their youth teams are made with what the file says of them ({list}).",
                "{n} clubes das listas não estão nesta base: os times de base deles são feitos com o que o arquivo diz ({list}).", n = unknown.len(), list = list));
        }
    }

    /// Who plays the competition: nothing, for a type the hub has no class of; the hub, and with it the whole ladder the league
    /// is in; and what it does without.
    fn played(&mut self) {
        let (doc, lang, key) = (self.doc, self.lang, self.key);
        let Some(kind) = doc.at("class.type").str().filter(|_| by_data(key, doc)) else { return };
        let at = if doc.has("engine") { "engine" } else { "class.type" };
        if !rules::PLAYED.contains(&kind) {
            let types = |w: &&schema::Word| rules::PLAYED.contains(&w.0);
            let known = words::TYPES.iter().filter(types).map(|w| pick(lang, w.1, w.2)).collect::<Vec<_>>().join(", ");
            return self.add(Level::Warning, at, say!(lang, "Nobody plays a competition of this type from its file: the hub plays these: {known}.",
                "Ninguém joga pelo arquivo uma competição deste tipo: a central joga estes: {known}.", known = known));
        }
        if let Some(family) = crate::pack::FAMILIES.iter().find(|f| f.contains(&key)) {
            let of_data = |id: &&&str| self.by_key.get(**id).is_some_and(|f| by_data(id, f));
            let others: Vec<String> = family.iter().filter(|id| !of_data(id)).map(|id| self.title(id)).collect();
            if family.iter().find(of_data) == Some(&key) && !others.is_empty() {
                self.add(Level::Warning, at, say!(lang, "The finals and their qualifying competitions are played by one engine: the hub plays these too, each as its file says: {others}.",
                    "A fase final e as eliminatórias dela são jogadas por um motor só: a central também joga estas, cada uma como o arquivo dela diz: {others}.", others = others.join(", ")));
            }
        }
        let of_nation = doc.at("identity.nation").str().map(|n| format!("nation:{n}"));
        if let Some(nation) = of_nation.as_deref().filter(|k| original(k).is_none()).and_then(|k| self.by_key.get(k)) {
            let list = nation.get("competitions").arr();
            if nation.get("playable").bool() == Some(true) && !list.iter().any(|c| c.str().or(c.get("id").str()) == Some(key)) {
                self.add(Level::Warning, "identity.nation", say!(lang, "Nobody plays it: it is not in the competitions of its nation's file.",
                    "Ninguém joga esta competição: ela não está nas competições do arquivo do país dela."));
            }
        }
        for (i, id) in doc.at("table.sum_of").arr().iter().enumerate().filter_map(|(i, v)| Some((i, v.str()?))) {
            if self.by_key.get(id).is_some_and(|f| !is_league(f) || !by_data(id, f) || id == key) || kind != "league" {
                let title = self.title(id);
                self.add(Level::Error, &format!("table.sum_of.{i}"), say!(lang, "The table sums the matches of leagues the hub plays from their files, and {title} is not another one: the table would never end.",
                    "A tabela soma os jogos de ligas que a central joga pelo arquivo, e {title} não é outra delas: a tabela nunca acabaria.", title = title));
            }
        }
        // (an empty list in the file of one of the original's says that it is not held)
        let not_held = original(key).is_some() && doc.has("entrants");
        if of_nation.is_none() && kind != "league" && doc.get("entrants").arr().is_empty() && !not_held {
            self.add(Level::Warning, "entrants", say!(lang, "Nobody enters: say where the clubs come from.", "Ninguém entra: diga de onde vêm os clubes."));
        }
        if of_nation.is_none() && kind == "league" {
            self.add(Level::Error, at, say!(lang, "A league is of one nation, whose clubs have it as their division: between nations, use the type \"Cup with groups\", which takes one group alone.",
                "Uma liga é de um país só, com os clubes que têm nela a divisão deles: entre países, use o tipo \"Copa com grupos\", que aceita um grupo só."));
        }
        // the mark and the points are of the cups between nations: with a mark of its own cup a club would be spared by the others of its country
        let of_europe = doc.at("identity.confederation").str() == Some("uefa");
        if of_nation.is_some() && !matches!(doc.get("mark"), Json::Null | Json::Bool(false)) {
            self.add(Level::Error, "mark", say!(lang, "Only a cup between nations marks its clubs: the other cups of the country would spare them.",
                "Só uma copa entre países marca os clubes dela: as outras copas do país os poupariam."));
        }
        if !of_europe && doc.get("coefficient").bool() == Some(true) {
            self.add(Level::Warning, "coefficient", say!(lang, "The coefficient is of the nations of UEFA, and this cup is not of its clubs: the points of the others go nowhere.",
                "O coeficiente é dos países da UEFA, e esta copa não é dos clubes dela: os pontos dos outros não vão para lugar nenhum."));
        }
        if kind != "league" {
            return;
        }
        let ladder = self.by_key.values().map(|f| rungs(f.at("turnover.ladder"))).find(|l| l.contains(&key)).unwrap_or_default();
        let of_data = |id: &&&str| self.by_key.get(**id).is_some_and(|f| by_data(id, f));
        if ladder.iter().find(of_data).is_none_or(|first| *first == key) {
            let others: Vec<String> = ladder.iter().filter(|id| self.by_key.contains_key(**id) && !of_data(id)).map(|id| self.title(id)).collect();
            if !others.is_empty() {
                self.add(Level::Warning, at, say!(lang, "The leagues that exchange clubs with this one are played by the hub too, each as its file says: {others}.",
                    "As ligas que trocam clubes com esta também são jogadas pela central, cada uma como o arquivo dela diz: {others}.", others = others.join(", ")));
            }
        }
        let country = doc.at("identity.nation").str();
        if country.is_some() && of_another_size(key, doc) {
            let of_country = || self.by_key.iter().filter(|(_, f)| f.at("identity.nation").str() == country);
            let first = of_country().filter(|(id, f)| by_data(id, f) && of_another_size(id, f)).map(|(id, _)| id.as_str()).min();
            let mut cups: Vec<String> = of_country().filter(|(id, f)| goes_with_the_leagues(id, f) && !by_data(id, f) && !self.off.contains(id.as_str())).map(|(id, _)| self.title(id)).collect();
            cups.sort();
            if first == Some(key) && !cups.is_empty() {
                self.add(Level::Warning, at, say!(lang, "With another number of clubs in the leagues, the hub plays these cups of the country too, each as its file says: {cups}.",
                    "Com outro número de clubes nas ligas, a central também joga estas copas do país, cada uma como o arquivo dela diz: {cups}.", cups = cups.join(", ")));
            }
        }
        let top = key == "bra_nat_first" || doc.at("identity.nation").str() == Some("bra") && doc.at("identity.roles").arr().iter().any(|r| r.str() == Some("nation.top_league"));
        if top && doc.at("turnover.state_exchange").is_null() && !self.off.contains("bra_cup") && self.by_key.get("bra_cup").is_some_and(|f| !by_data("bra_cup", f)) {
            let cup = self.title("bra_cup");
            self.add(Level::Warning, at, say!(lang, "The clubs of {cup} come with the exchange between the states (turnover.state_exchange), which this league does not have: give the cup \"engine\": \"data\", or turn it off.",
                "Os clubes de {cup} vêm com a troca entre os estaduais (turnover.state_exchange), que esta liga não tem: dê à copa \"engine\": \"data\", ou a desligue.", cup = cup));
        }
    }

    /// The levels of a ladder: a league leads it, the clubs of all of them have them as the same division of theirs, a cup with
    /// groups is one when it says so, and where the relegated play below in the same year each one begins after the one above.
    fn ladder(&mut self) {
        let (doc, lang) = (self.doc, self.lang);
        let levels = rungs(doc.at("turnover.ladder"));
        if levels.is_empty() || !by_data(self.key, doc) {
            return;
        }
        if !is_league(doc) || levels[0] != self.key {
            return self.add(Level::Error, "turnover.ladder", say!(lang, "The first level of a ladder is the league whose file has it.", "O primeiro nível de uma escada é a liga do arquivo que a tem."));
        }
        let of_state = |f: &Json| f.at("table.club_field").str() == Some("reserve_division");
        let others = doc.at("turnover.ladder").arr().iter().flat_map(|l| core::iter::once(l).chain(l.arr())).any(|l| l.get("others").bool() == Some(true));
        if others && doc.at("turnover.by").str() == Some("reserve_division") {
            self.add(Level::Error, "turnover.ladder", say!(lang, "The other division of a club says no state but its own: name the divisions of the last level, each with \"db\".",
                "A outra divisão de um clube não diz de que estado ele é fora as do próprio: dê o nome das divisões do último nível, cada uma com \"db\"."));
        }
        let state = doc.at("turnover.by").str() == Some("reserve_division") || of_state(doc);
        self.same_year();
        for id in &levels {
            let Some(f) = self.by_key.get(*id).copied() else { continue };
            let title = self.title(id);
            if of_state(f) != state {
                self.add(Level::Error, "turnover.ladder", if state {
                    say!(lang, "The clubs of this ladder have its levels as their other division, and {title} says the national one: give it \"table.club_field\": \"reserve_division\".",
                        "Os clubes desta escada têm os níveis dela na outra divisão deles, e {title} diz a nacional: dê a ela \"table.club_field\": \"reserve_division\".", title = title)
                } else {
                    say!(lang, "{title} is of a state, whose clubs have it as their other division, and this ladder is of national divisions: give it \"turnover.by\": \"reserve_division\".",
                        "{title} é de um estado, com clubes que a têm na outra divisão deles, e esta escada é de divisões nacionais: dê a ela \"turnover.by\": \"reserve_division\".", title = title)
                });
            }
            if f.at("class.type").str() == Some("group_cup") && f.at("table.division").str() != Some(id) {
                self.add(Level::Error, "turnover.ladder", say!(lang, "{title} is a cup with groups: a level of a ladder is the division of its clubs, and its file has to say it (\"table.division\": \"{id}\").",
                    "{title} é uma copa com grupos: um nível de uma escada é a divisão dos clubes dele, e o arquivo dela tem de dizer isso (\"table.division\": \"{id}\").", title = title, id = id));
            }
        }
        self.regroup(&levels);
    }

    /// The clubs that change division within the year (`turnover.same_year`): between two levels side by side, the second of which
    /// starts after the first ends, and waits for one side alone of each exchange.
    fn same_year(&mut self) {
        let (doc, lang) = (self.doc, self.lang);
        let (turnover, ladder) = (doc.get("turnover"), doc.at("turnover.ladder").arr());
        let level = |v: &Json| ladder.iter().position(|l| rung(l).iter().any(|id| Some(*id) == v.str()));
        let pairs = within_the_year(turnover, ladder.len(), level);
        for (i, pair) in turnover.get("same_year").arr().iter().enumerate() {
            let (from, to) = (pair.at("0"), pair.at("1"));
            let at = format!("turnover.same_year.{i}");
            let names = [from, to].map(|v| self.title(v.str().unwrap_or("")));
            match (level(from), level(to)) {
                (Some(a), Some(b)) if pairs.contains(&(a, b)) && !pairs.contains(&(b, a)) => {}
                (Some(_), Some(0)) => self.add(Level::Error, &at, say!(lang, "{to} is the first level of the ladder, and starts with the season of the country: it waits for no other league.",
                    "{to} é o primeiro nível da escada, e começa com a temporada do país: ela não espera outra liga.", to = names[1])),
                _ => self.add(Level::Error, &at, say!(lang, "The clubs of {from} do not go to {to} in the same year: these are two leagues of the ladder, one right below the other, and each waits for the other at most once.",
                    "Os clubes de {from} não vão para {to} no mesmo ano: são duas ligas da escada, uma logo abaixo da outra, e só uma espera a outra.", from = names[0], to = names[1])),
            }
        }
        for (from, to) in pairs {
            let days = |k: usize| rung(&ladder[k]).into_iter().filter_map(|id| Some((self.title(id), days_of(self.by_key.get(id)?, FIRST_YEAR as i32)))).collect::<Vec<_>>();
            let end = days(from).into_iter().filter_map(|(title, days)| Some((*days.last()?, title))).max_by_key(|e| e.0);
            let start = days(to).into_iter().filter_map(|(title, days)| Some((*days.first()?, title))).min_by_key(|s| s.0);
            if let Some(((end, other), (first, title))) = end.zip(start).filter(|(end, first)| first.0 <= end.0) {
                self.add(Level::Error, "turnover.same_year", say!(lang, "{title} starts on {first}, and {other} ends on {end}: its season is made on that day, with the clubs that come from there.",
                    "{title} começa em {first}, e {other} acaba em {end}: a temporada dela é montada nesse dia, com os clubes que vêm de lá.", title = title, first = first, other = other, end = end));
            }
        }
    }

    /// What `turnover.regroup` splits by the map again at each turnover: divisions of the ladder, and sections its tables play in.
    /// What the original's file asks for holds under a player's that does not say it, whatever his ladder has.
    fn regroup(&mut self, levels: &[&str]) {
        let (doc, lang) = (self.doc, self.lang);
        for (i, rule) in doc.at("turnover.regroup").arr().iter().enumerate() {
            let (path, of) = (format!("turnover.regroup.{i}"), rule.get("of"));
            let named = if of.is_null() { rungs(rule.get("divisions")) } else { of.str().or(of.get("division").str()).into_iter().collect() };
            if let Some(id) = named.iter().find(|id| !levels.contains(id)) {
                self.add(Level::Warning, &path, say!(lang, "{title} is in no level of the ladder: at every turnover its clubs and the ones of the others are split by the map again, and a club that goes down may end in it. For no split at all, \"regroup\": [].",
                    "{title} não está em nenhum nível da escada: em toda virada os clubes dela e os das outras são divididos pelo mapa de novo, e um clube que cai pode parar nela. Para não dividir nada, \"regroup\": [].", title = self.title(id)));
                continue;
            }
            let Some(league) = named.first().filter(|_| !of.is_null()).and_then(|id| self.by_key.get(*id)).copied() else { continue };
            let beside = |s: &&Json| s.get("type").str() != Some("knockout") && s.get("phase").int() == Some(0) && s.get("sides").is_null() && s.get("display_only").int() != Some(1) && !s.has("rounds_from_main");
            if !league.at("table.section").is_null() && league.get("stages").arr().iter().any(|s| beside(&s)) {
                self.add(Level::Warning, &path, say!(lang, "The first group of {title} takes the clubs of one section alone (\"table.section\"), and a group beside it has no \"sides\": nobody is left for it. Give each group its section, or none to any of them and \"regroup\": [].",
                    "O primeiro grupo de {title} pega só os clubes de uma seção (\"table.section\"), e um grupo ao lado não tem \"sides\": não sobra ninguém para ele. Dê a cada grupo a seção dele, ou nenhuma a nenhum deles e \"regroup\": [].", title = self.title(named[0])));
            }
        }
    }

    /// The areas of the parallel divisions of a level: each of a division of the ladder, and one without a city beside the ones
    /// that have it, for the clubs outside every circle.
    fn areas(&mut self) {
        let (doc, lang) = (self.doc, self.lang);
        let areas = doc.at("turnover.areas").arr();
        if areas.is_empty() || !by_data(self.key, doc) {
            return;
        }
        let name = |v: &'a Json| v.str().or(v.get("db").str()).unwrap_or("");
        let levels: Vec<Vec<&str>> = doc.at("turnover.ladder").arr().iter().map(|l| if l.arr().is_empty() { vec![name(l)] } else { l.arr().iter().map(name).collect() }).collect();
        for (i, area) in areas.iter().enumerate() {
            let division = name(area.get("division"));
            let Some(level) = levels.iter().find(|l| l.contains(&division)) else {
                self.add(Level::Error, &format!("turnover.areas.{i}.division"), say!(lang, "{division} is in no level of the ladder: an area is of one of its divisions.",
                    "{division} não está em nenhum nível da escada: uma área é de uma das divisões dela.", division = division));
                continue;
            };
            let open = |d: &&str| areas.iter().filter(|a| name(a.get("division")) == *d).all(|a| a.get("city").str().is_none_or(str::is_empty));
            if !level.iter().any(|d| open(d)) {
                return self.add(Level::Warning, "turnover.areas", say!(lang, "Every division of the level has a city: a club far from all of them is of no division, and stays where the exchange puts it. Leave one without a city.",
                    "Toda divisão do nível tem uma cidade: um clube longe de todas não é de divisão nenhuma, e fica onde a troca o puser. Deixe uma sem cidade."));
            }
        }
    }

    /// The ranking of clubs (`ranking`): the list is in the file or in the one it names, and where an order goes by it there is one; the
    /// national teams have the game's own.
    fn ranking(&mut self) {
        fn uses(v: &Json, path: &str, out: &mut Vec<String>) {
            for (k, x) in v.members().iter().filter(|m| m.0 != "about") {
                let at = join(path, k);
                match k.as_str() {
                    "order" | "sort" | "seeds" | "cross" if x.str() == Some("ranking") => out.push(at),
                    "tiebreaks" => out.extend(x.arr().iter().enumerate().filter(|(_, t)| t.str() == Some("ranking")).map(|(i, _)| join(&at, &i.to_string()))),
                    _ => uses(x, &at, out),
                }
            }
            v.arr().iter().enumerate().for_each(|(i, x)| uses(x, &join(path, &i.to_string()), out));
        }
        let (doc, lang) = (self.doc, self.lang);
        let said = doc.get("ranking");
        if let Some(id) = said.str().filter(|id| self.by_key.get(*id).is_some_and(|f| !f.get("ranking").has("clubs"))) {
            let title = self.title(id);
            self.add(Level::Error, "ranking", say!(lang, "{title} has no list of clubs with points: name the competition whose file has the list, or give one.", "{title} não tem uma lista de clubes com pontos: cite a competição cujo arquivo a tem, ou dê uma.", title = title));
        }
        let mut found = Vec::new();
        uses(doc, "", &mut found);
        for at in found.iter().take(1).filter(|_| said.is_null() && !crate::rules::of_nations(doc)) {
            self.add(Level::Error, at, say!(lang, "There is no ranking to go by: give the competition a list of clubs with points (\"ranking\"), or name the one whose file has it.",
                "Não há ranking por onde ir: dê à competição uma lista de clubes com pontos (\"ranking\"), ou cite a que a tem no arquivo dela."));
        }
        if !said.is_null() && found.is_empty() && said.str().is_none() && !self.by_key.values().any(|f| f.get("ranking").str() == Some(self.key)) {
            self.add(Level::Warning, "ranking", say!(lang, "Nothing goes by this ranking: say \"ranking\" where the clubs are put in order (the pots, the seeds, the entrants, the tie-breaks).",
                "Nada vai por este ranking: diga \"ranking\" onde os clubes são postos em ordem (os potes, as cabeças de chave, os participantes, os desempates)."));
        }
    }

    /// Groups that keep their size (`rules.keeps_size`): of a level with a league above it and more than one table, or nothing changes.
    fn keeps_size(&mut self) {
        let (doc, lang, key) = (self.doc, self.lang, self.key);
        if doc.at("rules.keeps_size").bool() != Some(true) || !is_league(doc) || !by_data(key, doc) {
            return;
        }
        let level = self.by_key.values().flat_map(|f| f.at("turnover.ladder").arr()).map(rung).find(|l| l.contains(&key)).unwrap_or_default();
        let groups = (0..View::of(doc, FIRST_YEAR).stages()).any(|k| is_group(&View::of(doc, FIRST_YEAR), k));
        if !self.above.contains_key(key) || !groups && level.len() < 2 {
            self.add(Level::Warning, "rules.keeps_size", say!(lang, "Nothing changes here: it is for the groups of a league, or for leagues side by side, that take clubs from a league above.",
                "Nada muda aqui: isto é para os grupos de uma liga, ou para ligas lado a lado, que recebem clubes de uma liga de cima."));
        }
    }

    /// The relegation by the averages of several seasons: no more clubs than go down, a table the season has, and as many
    /// matches as points in the seasons before the career.
    fn averages(&mut self) {
        let (doc, lang) = (self.doc, self.lang);
        if !is_league(doc) || !by_data(self.key, doc) || doc.at("class.modes.relegation").str() != Some("average_3_seasons") {
            return;
        }
        let (of, down) = (doc.at("modes_params.averages"), doc.at("rules.promotion.relegated").int().unwrap_or(0));
        if of.get("relegated").int().is_some_and(|n| n > down) {
            self.add(Level::Error, "modes_params.averages.relegated", say!(lang, "{n} go down by the average, and the league sends {down} down in all (rules.promotion.relegated).",
                "{n} caem pela média, e a liga rebaixa {down} ao todo (rules.promotion.relegated).", n = of.get("relegated").int().unwrap_or(0), down = down));
        }
        let of_stage = |t: &str| t.strip_prefix("stage:").and_then(|k| k.parse().ok()).and_then(|k: i32| stage_at(doc, k, true)).is_some();
        if let Some(table) = of.get("table").str().filter(|t| *t != "table" && !of_stage(t)) {
            self.add(Level::Error, "modes_params.averages.table", say!(lang, "\"{table}\" is no table of this league: \"table\", or \"stage:1\" for the stage of that number.",
                "\"{table}\" não é uma tabela desta liga: \"table\", ou \"stage:1\" para a fase desse número.", table = table));
        }
        for (i, club) in of.get("before").arr().iter().enumerate().filter(|(_, c)| c.get("points").arr().len() != c.get("games").arr().len()) {
            self.add(Level::Error, &format!("modes_params.averages.before.{i}.games"), say!(lang, "{p} seasons of points and {g} of matches: each season has both.", "{p} temporadas de pontos e {g} de jogos: cada temporada tem os dois.",
                p = club.get("points").arr().len(), g = club.get("games").arr().len()));
        }
    }

    /// A league that is over only after the day its nation's season turns: the game asks once a year, on that day, whether it
    /// is over, and a league with matches to play waits for the next year.
    fn season_end(&mut self) {
        let (doc, lang) = (self.doc, self.lang);
        if !is_league(doc) || (self.is_original("calendar") && self.is_original("dates") && self.is_original("stages")) {
            return;
        }
        let nation = |id: &str| self.by_key.get(&format!("nation:{id}")).copied();
        let Some(own) = doc.at("identity.nation").str().and_then(nation) else { return };
        let like = own.get("like").str().and_then(nation).unwrap_or(&NONE);
        let day = |v: &Json| v.str().and_then(schema::date);
        let of = |m: &str| [own, like].iter().find_map(|n| day(n.get("season").get(m))); // each day it does not say is the other's
        let Some((start, over)) = of("start").zip(of("end_day").or(Some((20, 6)))) else { return };
        let s = View::of(doc, FIRST_YEAR);
        let last = |list: &Json| list.arr().last().map(|r| if r.has("date") { r.get("date").clone() } else { r.at("match.date").clone() });
        let table = ["calendar.after_christmas", "calendar.rounds"].iter().find_map(|l| last(s.at(l)).map(|d| (l.to_string(), d)));
        let played = (0..s.stages()).filter(|k| s.stage(*k, "made").bool() != Some(false)).filter_map(|k| Some((format!("stages.{k}.rounds"), last(s.stage(k, "rounds"))?)));
        let ends = table.into_iter().chain(played).chain([("dates.end".to_string(), s.at("dates.end").clone())]);
        let late: Vec<(String, (u8, u8))> = ends.filter_map(|(at, d)| Some((at, day(&d)?))).filter(|(_, d)| days_from(start, *d) > days_from(start, over)).collect();
        for (at, d) in late.into_iter().take(1) {
            let level = if at == "dates.end" { Level::Warning } else { Level::Error }; // an end is only where new dates may go
            self.add(level, &at, say!(lang, "The league goes on to {d:02}/{m:02}, and the season of its nation turns on {od:02}/{om:02}: with matches to play on that day it starts no new season until the next year. The last match has to be before it.",
                "A liga vai até {d:02}/{m:02}, e a temporada do país dela vira em {od:02}/{om:02}: com jogos por fazer nesse dia, ela só começa outra temporada no ano seguinte. O último jogo tem de ser antes.", d = d.0, m = d.1, od = over.0, om = over.1));
        }
    }

    /// The title is for the leader of the first table, after the season's own, whose places are the season's.
    fn the_group_of_the_title(&mut self) {
        let (doc, lang, phases) = (self.doc, self.lang, phases(self.doc));
        if !is_league(doc) || !by_data(self.key, doc) || self.is_original("stages") {
            return;
        }
        let made: Vec<(usize, &Json)> = doc.get("stages").arr().iter().enumerate().filter(|(k, s)| s.get("made").bool() != Some(false) && phases[*k] != Some(0)).collect();
        let decides = |s: &Json, what: &str| s.get("decides").str() == Some(what);
        if made.iter().any(|(_, s)| decides(s, "title")) {
            return;
        }
        let Some((k, first)) = made.into_iter().find(|(_, s)| decides(s, "places")) else { return };
        let sides: Vec<&str> = first.get("sides").arr().iter().filter_map(Json::str).collect();
        if !sides.is_empty() && sides.iter().all(|s| s.starts_with("table:")) && !sides.contains(&"table:1") {
            self.add(Level::Warning, &format!("stages.{k}.sides"), say!(lang, "The champion is the leader of the first group of the final places, stage {n}, and it does not have the 1st of the table: a club from lower down gets the title. Put the group with the 1st before it.",
                "O campeão é o líder do primeiro grupo das posições finais, a fase {n}, e ele não tem o 1º da tabela: um clube de mais abaixo fica com o título. Ponha antes dele o grupo que tem o 1º.", n = k + 1));
        }
    }

    /// A stage of a league is made when all that was made before is over, whatever its dates say: only two of one `phase`
    /// are played side by side.
    fn one_after_the_other(&mut self) {
        let (doc, lang) = (self.doc, self.lang);
        if !is_league(doc) || !by_data(self.key, doc) || self.is_original("stages") {
            return;
        }
        let day = |r: &Json| schema::date(r.get("date").str().or(r.at("match.date").str())?).map(|d| (r.get("year").int().or(r.at("match.year").int()).unwrap_or(0), d.1, d.0));
        let phases = phases(doc);
        let made: Vec<usize> = (0..phases.len()).filter(|k| doc.get("stages").arr()[*k].get("made").bool() != Some(false)).collect(); // the others are only dates
        let days = |k: usize| {
            let rounds = doc.get("stages").arr()[k].get("rounds").arr();
            Some((day(rounds.first()?)?, day(rounds.last()?)?))
        };
        for pair in made.windows(2) {
            let (b, k) = (pair[0], pair[1]);
            let (Some(own), Some(before), None) = (phases[k], phases[b], doc.get("stages").arr()[k].find("after")) else { continue };
            let (Some((first, _)), Some((_, last))) = (days(k), days(b)) else { continue };
            if own > before && first <= last {
                let path = format!("stages.{k}.phase");
                self.add(Level::Warning, &path, say!(lang, "Stage {n} starts on {d:02}/{m:02}, and stage {b} goes on to {ld:02}/{lm:02}: the game makes it only when that one is over, and puts its matches off. To play them side by side, give both the same \"phase\" (When it is made): {before}.",
                    "A fase {n} começa em {d:02}/{m:02}, e a fase {b} vai até {ld:02}/{lm:02}: o jogo só a monta quando essa acaba, e adia os jogos dela. Para jogá-las lado a lado, dê às duas a mesma \"phase\" (Quando é montada): {before}.",
                    n = k + 1, b = b + 1, d = first.2, m = first.1, ld = last.2, lm = last.1, before = before));
            }
        }
    }

    /// A stage of a league the hub plays has its clubs said: only a table of the first day takes the ones the division has
    /// left. In a cup with groups they may be the ones that go through (`sides::from_the_groups`).
    fn nobody_in_a_stage(&mut self) {
        let (doc, lang) = (self.doc, self.lang);
        let of_groups = doc.at("class.type").str() == Some("group_cup");
        let of_cup = matches!(doc.at("class.type").str(), Some("cup" | "super_cup"));
        if !(is_league(doc) || of_groups || of_cup) || !by_data(self.key, doc) {
            return;
        }
        for (k, (stage, phase)) in doc.get("stages").arr().iter().zip(phases(doc)).enumerate() {
            // (a cup begins with its own knockout, of the clubs that enter)
            let first_day = if of_cup { k == 0 } else { phase == Some(0) && matches!(stage.get("type").str(), Some("league" | "groups")) };
            let pots = stage.get("type").str() == Some("knockout") && !stage.get("pots").arr().is_empty() || stage.get("display_only").int() == Some(1);
            if first_day || of_groups && from_the_groups(doc, k).is_some() || stage.get("made").bool() == Some(false) || pots || ["sides", "rounds_from_main", "tie_matches"].iter().any(|m| !stage.get(m).is_null()) {
                continue;
            }
            self.add(Level::Error, &format!("stages.{k}.sides"), say!(lang, "Nobody plays stage {n}: say who comes in. In the original its own code chooses the clubs.",
                "Ninguém joga a fase {n}: diga quem entra nela. No original, é o código dela que escolhe os clubes.", n = k + 1));
        }
    }

    /// A league that is its own "league below", or two that name each other, make a ladder that never ends, and the game would wait for ever
    /// at the turnover with no word (29/12/2026: the form offered the open league itself). (A league of another country is no error: the
    /// original's French CFA has a Spanish league above it.)
    fn ladder_goes_round(&mut self) {
        let (doc, lang) = (self.doc, self.lang);
        if self.was == Some(doc) {
            return;
        }
        for path in ["rules.league_below", "rules.league_above"] {
            let (mut seen, mut at) = (vec![self.key.to_string()], doc.at(path).str().map(str::to_string));
            while let Some(id) = at.take() {
                let Some(other) = self.by_key.get(&id).copied() else { break };
                if seen.contains(&id) {
                    let other = self.title(&id);
                    self.add(Level::Error, path, say!(lang, "the leagues above and below one another come back to {other}: a ladder cannot go round.",
                        "as ligas de cima e de baixo voltam a {other}: uma escada não pode dar a volta.", other = other));
                    break;
                }
                seen.push(id);
                at = other.at(path).str().map(str::to_string);
            }
        }
    }

    /// The cups of a confederation that take their clubs out of one another's (`mark`) are made in the order of their days, and the one made
    /// first chooses first: two with one day leave the order unsaid.
    fn made_on_one_day(&mut self) {
        let (doc, lang) = (self.doc, self.lang);
        let marks = |f: &Json| !matches!(f.get("mark"), Json::Null | Json::Bool(false));
        let (Some(day), Some(of)) = (doc.at("dates.setup").str(), doc.at("identity.confederation").str()) else { return };
        if !marks(doc) || self.was == Some(doc) {
            return;
        }
        let other = self.files.iter().find(|(key, f)| !std::ptr::eq(*f, doc) && self.in_force(f) && !self.off.contains(key) && marks(f)
            && f.at("identity.confederation").str() == Some(of) && f.at("dates.setup").str() == Some(day));
        if let Some((key, _)) = other {
            let other = self.title(key);
            self.add(Level::Warning, "dates.setup", say!(lang, "{other} is made on the same day, and the two take their clubs out of one another's: the one made first chooses first. Give the main one the earlier day.",
                "{other} é montada no mesmo dia, e as duas disputam os mesmos clubes: a que é montada antes escolhe antes. Dê à principal o dia mais cedo.", other = other));
        }
    }

    /// A club in the lists of two divisions plays in the last one.
    fn two_divisions(&mut self) {
        // a state league has clubs that are of a division too
        let division = |key: &str, f: &Json| is_league(f) && f.at("table.division").str() == Some(key) && f.at("table.club_field").is_null();
        if !division(self.key, self.doc) || self.was == Some(self.doc) {
            return;
        }
        let listed = |f: &Json| club_refs(f).into_iter().filter(|r| r.path.starts_with("entrants.") && !r.path.contains(".exclude")).filter_map(|r| {
            let name = r.names.first()?.to_string();
            Some((r.path.clone(), r.id.map_or_else(|| folded(&name), |id| id.to_string()), name))
        }).collect::<Vec<_>>();
        let mine = listed(self.doc);
        // in each season the file tells apart, for a list and the size of the league are of their years: one they agree in is enough
        let sources = self.doc.get("entrants").arr();
        let mut years: Vec<i64> = [FIRST_YEAR].into_iter().chain(self.doc.get("variants").arr().iter().filter_map(|v| v.get("from").int())).chain(sources.iter().filter_map(|s| s.get("from_year").int())).collect();
        years.sort_unstable();
        let counted: Vec<(i64, i64)> = years.into_iter().map(|year| {
            let season = View::of(self.doc, year);
            let own = |k: &usize| is_group(&season, *k) && season.stage(*k, "sides").is_null();
            let beside: i64 = (0..season.stages()).filter(own).filter_map(|k| small(season.stage(k, "size")).or(season.clubs())).sum();
            let of_the_year = |path: &str| path.split('.').nth(1).and_then(|k| sources.get(k.parse::<usize>().ok()?)).is_some_and(|s| s.get("from_year").int().is_none_or(|y| y <= year) && s.get("until").int().is_none_or(|y| year <= y));
            (mine.iter().filter(|c| of_the_year(&c.0)).map(|c| &c.1).collect::<HashSet<_>>().len() as i64, season.total().unwrap_or(0) + beside)
        }).filter(|(named, plays)| *named > 0 && *plays > 0).collect();
        let differ = counted.iter().all(|(named, plays)| named != plays) && self.was.is_none_or(|w| w.get("entrants") != self.doc.get("entrants"));
        if let Some((named, plays)) = counted.first().copied().filter(|_| differ) {
            self.add(Level::Warning, "entrants", if named > plays {
                say!(self.lang, "The list has {named} clubs, and the league has {plays}: the ones too many, the worst placed of last season, go to the league below.",
                    "A lista tem {named} clubes, e a liga tem {plays}: os que sobram, os de pior colocação na última temporada, vão para a liga de baixo.", named = named, plays = plays)
            } else {
                say!(self.lang, "The list has {named} clubs, and the league has {plays}: the best of the league below come up to complete it.",
                    "A lista tem {named} clubes, e a liga tem {plays}: os melhores da liga de baixo sobem para completar.", named = named, plays = plays)
            });
        }
        let me = self.files.iter().position(|f| std::ptr::eq(f.1, self.doc));
        let others = self.files.iter().enumerate().filter(|(at, (key, f))| !mine.is_empty() && key != self.key && division(key, f) && self.in_force(f) && (Some(*at) < me || !(self.check)(key)));
        let mut told = Vec::new();
        for (at, (key, f)) in others {
            let theirs: HashSet<String> = listed(f).into_iter().map(|c| c.1).collect();
            let stays = if Some(at) < me { self.key } else { key };
            told.extend(mine.iter().filter(|c| theirs.contains(&c.1)).map(|c| (c.0.clone(), c.2.clone(), self.title(key), self.title(stays))));
        }
        for (path, club, other, stays) in told {
            self.add(Level::Warning, &path, say!(self.lang, "\"{club}\" is in the list of {other} too: it plays only in the last one, {stays}.", "\"{club}\" também está na lista de {other}: só joga na última, {stays}.",
                club = club, other = other, stays = stays));
        }
    }

    /// The continental places by nation: in the words of the cup, and as many as it has.
    fn places_by_nation(&mut self) {
        let (doc, lang) = (self.doc, self.lang);
        let Some((_, members)) = PLACES_OF.iter().find(|p| p.0 == self.key) else { return };
        let Some(was) = self.was.filter(|w| w.get("entrants") != doc.get("entrants")) else { return };
        let name = |e: &Json| {
            let id = e.get("nation").str().unwrap_or("");
            folded(self.by_key.get(&format!("nation:{id}")).and_then(|n| names(n).next()).unwrap_or(id))
        };
        let own = |list: &Json| list.arr().iter().map(|e| (name(e), small(e.get("places")).unwrap_or(0))).collect::<HashMap<String, i64>>();
        let named = was.get("entrants").arr().iter().map(|e| e.get("by_nation")).find(|b| b.has("nations")).unwrap_or(&NONE);
        let mut found = Vec::new();
        for (i, entrant) in doc.get("entrants").arr().iter().enumerate() {
            let b = entrant.get("by_nation");
            let (list, at) = if b.arr().is_empty() { (b.get("nations"), format!("entrants.{i}.by_nation.nations")) } else { (b, format!("entrants.{i}.by_nation")) };
            for (k, e) in list.arr().iter().enumerate() {
                let all = PLACES_OF.iter().flat_map(|p| p.1);
                for m in all.filter(|m| e.has(m) && !members.contains(m)).collect::<BTreeSet<_>>() {
                    found.push((Level::Warning, format!("{at}.{k}.{m}"), say!(lang, "{place}: this cup does not have it. It has: {has}.", "{place}: esta copa não tem isto. Ela tem: {has}.",
                        place = schema::place(doc, &format!("{at}.{k}.{m}"), lang), has = members.join(", "))));
                }
            }
            for m in *members {
                let sum: i64 = list.arr().iter().filter_map(|e| small(e.get(m))).sum();
                let (sum, total) = if let Some(nations) = small(named.get("max_nations")) {
                    // every nation of the cup has its places: the ones not named, the original's
                    let (code, mine, rest) = (own(named.get("nations")), own(list), small(named.get("others")).unwrap_or(0));
                    let others = small(b.get("others")).unwrap_or(rest);
                    let unsaid: Vec<i64> = code.iter().filter(|(n, _)| !mine.contains_key(*n)).map(|(_, places)| if others == rest { *places } else { others }).collect();
                    // an entry that only says who goes (`from`) has the original's too
                    let sum: i64 = list.arr().iter().map(|e| if e.has(m) { small(e.get(m)).unwrap_or(0) } else { code.get(&name(e)).copied().unwrap_or(rest) }).sum();
                    let left = nations - mine.len() as i64 - unsaid.len() as i64;
                    (sum + unsaid.iter().sum::<i64>() + left.max(0) * others, code.values().sum::<i64>() + (nations - code.len() as i64) * rest)
                } else {
                    // the bands of the ranking, when the last one, of any number of nations, has none
                    let bands: Vec<&Json> = was.get("entrants").arr().iter().flat_map(|e| e.get("by_nation_rank").arr()).collect();
                    let of = |b: &&Json| match (small(b.at("ranks.0")), small(b.at("ranks.1")), small(b.get(m)).unwrap_or(0)) {
                        (_, _, 0) => Some(0),
                        (Some(first), Some(last), n) => Some((last - first + 1) * n),
                        _ => None,
                    };
                    match bands.iter().map(of).sum::<Option<i64>>().filter(|n| *n > 0) {
                        Some(total) => (if sum > total { sum } else { total }, total),
                        None => continue,
                    }
                };
                if !list.arr().is_empty() && sum != total {
                    found.push((Level::Error, at.clone(), say!(lang, "The places add up to {sum} in \"{m}\", and the cup has {total}: the game would keep its own for every nation.",
                        "As vagas somam {sum} em \"{m}\", e a copa tem {total}: o jogo ficaria com as dele para todos os países.", sum = sum, m = m, total = total)));
                }
            }
        }
        for (level, at, text) in found {
            self.add(level, &at, text);
        }
    }

    /// The transfer windows of a nation: one without its first or its last day leaves all of them out.
    fn windows(&mut self) {
        let (doc, lang) = (self.doc, self.lang);
        for (i, w) in doc.at("transfers.windows").arr().iter().enumerate() {
            let at = format!("transfers.windows.{i}");
            if let Some(day) = ["open", "close"].into_iter().find(|d| w.get(d).is_null()).filter(|_| !self.is_original(&at)) {
                self.add(Level::Error, &at, say!(lang, "{place} is missing: the game takes all the windows of the nation or none.", "Falta {place}: o jogo usa todas as janelas do país ou nenhuma.",
                    place = schema::place(doc, &join(&at, day), lang)));
            }
        }
    }

    // -------------------------------------------------------------------------------------------- what the game has room for

    /// When each change by year holds, and the stages it changes.
    fn changes(&mut self, layers: &[Layer<'a>]) {
        let lang = self.lang;
        let own = Season::default().open_conditions(self.doc);
        let mut known = self.was.map_or(Vec::new(), |w| Season::default().open_conditions(w));
        if rules::of_nations(self.doc) && by_data(self.key, self.doc) {
            known.extend(crate::entrants::EXEMPT); // the hub counts them (`entrants::exempt`)
        }
        for (at, v, _) in layers.iter().filter(by_year) {
            if ["from", "until", "when"].iter().all(|k| v.get(k).is_null()) {
                self.add(Level::Error, at, say!(lang, "This change does not say when it holds: give it a year (\"from\", \"until\") or a kind of year (\"when\").",
                    "Esta mudança não diz quando vale: dê a ela um ano (\"from\", \"until\") ou um tipo de ano (\"when\")."));
            }
            if let Some((from, until)) = small(v.get("from")).zip(small(v.get("until"))).filter(|(from, until)| until < from) {
                self.add(Level::Error, &join(at, "until"), say!(lang, "This change ends in {until}, before it starts ({from}): it never holds.", "Esta mudança acaba em {until}, antes de começar ({from}): nunca vale.",
                    until = until, from = from));
            }
            let when = join(at, "when");
            if let Some(w) = v.get("when").str().filter(|w| own.contains(w) && !known.contains(w) && !self.told(&when)) {
                let what = self.condition(w);
                self.add(Level::Warning, &when, say!(lang, "The game does not answer \"{what}\" in this competition: the change never holds.", "O jogo não responde \"{what}\" nesta competição: a mudança nunca vale.", what = what));
            }
        }
        let n = self.doc.get("stages").arr().len();
        for (at, ..) in layers {
            if at.rsplit_once(".stages.").is_some_and(|(_, k)| k.parse::<usize>().is_ok_and(|k| k >= n)) {
                self.add(Level::Warning, at, say!(lang, "The competition has {n} stages, and this is a change of another one: it does not go into the game.",
                    "A competição tem {n} fases, e isto é a mudança de outra: ela não entra no jogo.", n = n));
            }
        }
    }

    /// The rules the engine takes from the file, where the value is not one it has room for.
    fn rules(&mut self, layers: &[Layer<'a>]) {
        let lang = self.lang;
        for (at, of, stage) in layers {
            for (rule, read) in RULES.iter().map(|r| (r, true)).chain(STRUCTURE.iter().map(|r| (r, false))) {
                let member = if *stage { rule.path.rsplit('.').next().unwrap_or(rule.path) } else { rule.path };
                let path = join(at, member);
                let Some(v) = of.find(member).filter(|_| !self.is_original(&path) && !self.told(&path)) else { continue };
                if member.ends_with("tiebreaks") {
                    self.tiebreaks(v, &path);
                }
                // a ruling body by its name, where one may be named, is looked at in `ruling_bodies`
                let named = v.str().is_some() && member.ends_with("discipline") && (at.is_empty() || *stage && at.split('.').count() == 2);
                if named || (rule.raw)(v).is_some() || !v.arr().is_empty() && member.ends_with("tiebreaks") {
                    continue;
                }
                let place = schema::place(self.doc, &path, lang);
                let shown = v.text().split_whitespace().collect::<Vec<_>>().join(" ");
                if v.int().is_some() {
                    self.add(Level::Error, &path, say!(lang, "{place}: the game has no room for {n}.", "{place}: o jogo não tem lugar para {n}.", place = place, n = shown));
                } else if read && self.was.is_some() {
                    self.add(Level::Warning, &path, say!(lang, "{place}: the game does not take {v} here and keeps its own.", "{place}: o jogo não aceita {v} aqui e fica com o dele.", place = place, v = shown));
                }
            }
        }
    }

    /// The tie-breaks of a list that the game goes without: the ones it does not have, and those after four. The hub orders the
    /// tables it plays by all of them (`order`).
    fn tiebreaks(&mut self, list: &Json, path: &str) {
        if by_data(self.key, self.doc) {
            return;
        }
        let (lang, mut taken) = (self.lang, 0);
        for (i, t) in list.arr().iter().enumerate() {
            let has = rules::TIEBREAKS.iter().any(|w| Some(*w) == t.str());
            taken += has as usize;
            let what = match words::TIEBREAKS.iter().find(|w| Some(w.0) == t.str()) {
                Some(_) if has && taken <= 4 => continue,
                Some(_) if has => say!(lang, "The game takes up to four tie-breaks: this one stays out.", "O jogo aceita até quatro desempates: este fica de fora."),
                Some(w) => say!(lang, "The game does not have the tie-break \"{t}\": it goes on to the next.", "O jogo não tem o desempate \"{t}\": passa ao seguinte.", t = pick(lang, w.1, w.2)),
                None => continue, // an unknown word is an error already
            };
            self.add(Level::Warning, &join(path, &i.to_string()), what);
        }
    }

    /// The rounds as the engine reads them, season by season: a list it does not take stays out whole. `was` is the original's
    /// file; for a competition the game has no code of, the file itself.
    fn rounds(&mut self, was: &'a Json) {
        let (doc, lang) = (self.doc, self.lang);
        // the weekdays of the dates come round in 28 years
        let years = (FIRST_YEAR..FIRST_YEAR + 28).chain(years(&layers(doc))).collect();
        let counts: Vec<i64> = [0].into_iter().chain(club_counts(was)).collect();
        let seasons: Vec<Season> = every_season(was, &years).iter().flat_map(|s| counts.iter().map(|n| View::new(was, Season { clubs: *n, ..s.clone() }, String::new()).season)).take(MOST_SEASONS).collect();
        let stages: BTreeSet<i32> = stage_numbers(was).chain([-1]).filter(|n| (-1..100).contains(n)).map(|n| n as i32).collect();
        for (stage, league) in stages.iter().flat_map(|n| [(*n, true), (*n, false)]) {
            let Some((season, (level, round, message))) = seasons.iter().find_map(|s| Some((s, refused(was, doc, stage, league, s, lang)?))) else { continue };
            let view = View { doc, season: season.clone(), when: String::new() };
            let list = match stage_at(doc, stage, league) {
                Some((k, _)) => ["rounds_from_main", "rounds_by_group", "rounds_by_group_half", "rounds"].iter().map(|m| format!("stages.{k}.{m}"))
                    .find(|p| !view.at(p).is_null()).unwrap_or(format!("stages.{k}")),
                None if stage == -1 || view.at("calendar").has("by_stage") => "calendar".to_string(),
                None => "stages".to_string(),
            };
            let one = round.and_then(|i| [format!("{list}.{i}"), format!("{list}.rounds.{i}")].into_iter().find(|p| !view.at(p).is_null()));
            if !self.told(&view.written(&list)) {
                self.add(level, &view.written(&one.unwrap_or(list)), message);
            }
        }
    }

    /// The bench of a nation holds in every season, and a competition takes it only from a nation.
    fn of_the_nation(&mut self) {
        let doc = self.doc;
        for (own, of) in TAKEN {
            if doc.at(own).str() == Some(NATION) && nation_of(doc).is_none() {
                self.add(Level::Warning, own, pick(self.lang, "This competition is of no country: write the number.", "Esta competição não é de um país: escreva o número.").to_string());
            }
            for k in (0..doc.get("variants").arr().len()).filter(|_| doc.get("kind").str() == Some("nation")) {
                let path = format!("variants.{k}.{of}");
                if doc.find(&path).is_some() {
                    self.add(Level::Warning, &path, pick(self.lang, "The bench of a country is the same in every year: the game does not read this change. A competition may have one by year.",
                        "O banco do país é o mesmo em todos os anos: o jogo não lê esta mudança. Uma competição pode ter um por ano.").to_string());
                }
            }
        }
    }

    /// What the file changes of the original's and the game does not read.
    fn unread(&mut self) {
        let (doc, lang) = (self.doc, self.lang);
        let Some(was) = self.was else { return };
        let structure = rules::structure(was, doc);
        for path in rules::unread(was, doc) {
            let told = self.told(&path) || self.out.iter().any(|f| f.file == self.key && f.path == path);
            if told || schema::find(doc, &path).is_none_or(|p| matches!(p.kind, Kind::Fixed)) {
                continue;
            }
            let place = schema::place(doc, &path, lang);
            // the points and the tie-breaks of a cup are of its stages played as tables
            let member = path.rsplit('.').next().unwrap_or("");
            let of_a_table = path.ends_with(&format!("rules.{member}")) && RULES.iter().any(|r| r.at >= LEAGUE_ONLY && r.path.strip_prefix("rules.") == Some(member));
            let table = doc.get("stages").arr().iter().position(|x| matches!(x.get("type").str(), Some("league" | "groups"))).filter(|_| of_a_table);
            let text = match table {
                _ if doc.get("kind").str() == Some("nation") => say!(lang, "{place}: the game does not read this of a nation, and the change does not go into it.",
                    "{place}: o jogo não lê isto de um país, e a mudança não entra nele.", place = place),
                Some(k) => say!(lang, "{place}: in this competition the game reads this in the stages that are tables: write it in \"stages.{k}.{member}\".",
                    "{place}: nesta competição o jogo lê isto nas fases que são tabelas: escreva em \"stages.{k}.{member}\".", place = place, k = k, member = member),
                None => say!(lang, "{place}: the competition's own code decides this, and the change does not go into the game.",
                    "{place}: quem decide isto é o código próprio da competição, e a mudança não entra no jogo.", place = place),
            };
            let data = if structure.contains(&path) { pick(lang, " It goes in with \"engine\": \"data\", when the hub plays the competition from its file.", " Ela entra com \"engine\": \"data\", quando a central joga a competição pelo arquivo.") } else { "" };
            let text = text + data;
            self.add(Level::Warning, &path, text);
        }
    }

    // -------------------------------------------------------------------------------------------- counts that have to close

    /// `n` rounds where `want` are played: fewer is a fault of the season, more are only dates to spare.
    fn round_count(&mut self, s: &View, path: &str, n: i64, want: i64, clubs: i64, legs: i64) {
        if n < want {
            self.say(Level::Error, s, path, say!(self.lang, "There are {n} rounds, and {clubs} clubs (legs: {legs}) need {want}: the last matches have no date.",
                "Há {n} rodadas, e {clubs} clubes (turnos: {legs}) precisam de {want}: os últimos jogos ficam sem data.", n = n, clubs = clubs, legs = legs, want = want));
        } else if n > want && (0..s.stages()).all(|k| s.stage(k, "carry").is_null()) { // the last days of a list are of the tables that follow it
            self.say(Level::Warning, s, path, say!(self.lang, "There are {n} rounds, and {clubs} clubs (legs: {legs}) need {want}: the ones to spare at the end have no matches.",
                "Há {n} rodadas, e {clubs} clubes (turnos: {legs}) precisam de {want}: as que sobram no fim ficam sem jogos.", n = n, clubs = clubs, legs = legs, want = want));
        }
    }

    /// The clubs the database has in the division of a league the hub plays whose file gives no number: it plays with them all.
    fn of_the_division(&self, doc: &Json) -> Option<i64> {
        let db = self.db.filter(|_| by_data(self.key, doc) && !doc.has("by_club_count"))?;
        let division = doc.at("table.division").str().and_then(|id| self.by_key.get(id).copied()).unwrap_or(doc);
        let id = db.comp(names(division))?.id;
        // (one that is its own league above has left the ladder: its clubs go to another when the career starts)
        if db.comp(doc.at("rules.league_above.db").str()).is_some_and(|c| c.id == id) {
            return None;
        }
        let state = doc.at("table.club_field").str() == Some("reserve_division");
        Some(db.clubs.iter().filter(|c| if state { c.reserve_division } else { c.division } == id).count() as i64)
    }

    /// The rounds of the main table: as many as the clubs and the legs ask for, in every case of the year's end.
    fn calendar(&mut self, s: &View<'a>) {
        // a mode of the game's own code, which the hub does without
        let by_the_mode = !by_data(self.key, s.doc) && (["format", "split", "sections", "fixtures"].iter().any(|m| !s.at(&format!("class.modes.{m}")).is_null()) || s.int("stages.0.starts_with_league") == Some(1));
        let clubs = s.clubs().or_else(|| self.of_the_division(s.doc)).filter(|c| *c > 1);
        let summed = !s.at("table.sum_of").is_null(); // the matches are of the leagues it sums
        let (Some(clubs), Some(legs), false) = (clubs, s.int("rules.legs").filter(|l| *l > 0), by_the_mode || summed) else { return };
        let whole = s.at("calendar");
        let (path, calendar) = match whole.get("by_legs").find(&legs.to_string()) {
            Some(own) => (format!("calendar.by_legs.{legs}"), own),
            None => ("calendar".to_string(), whole),
        };
        let want = main_rounds(s, s.total().unwrap_or(clubs), legs);
        let lists = || ["rounds", "after_christmas"].into_iter().flat_map(|l| calendar.get(l).arr());
        if lists().any(|r| r.has("at_easter") || r.has("only_at_easter")) {
            // Easter is on each of its 35 days in some season of a hundred years: the first ones it goes wrong in are enough
            for year in s.season.year..s.season.year + 100 {
                let of_year = crate::rounds::calendar(calendar, &Season { year, ..s.season.clone() }).ok().flatten().map_or(0, |r| r.len() as i64);
                if of_year != want {
                    let (day, month, _) = crate::rounds::easter(year + 1).date();
                    return self.say(Level::Error, s, &join(&path, "rounds"), say!(self.lang, "In the season of {year}, with Easter on {day:02}/{month:02}, there are {n} rounds, and {clubs} clubs (legs: {legs}) need {want}.",
                        "Na temporada de {year}, com a Páscoa em {day:02}/{month:02}, há {n} rodadas, e {clubs} clubes (turnos: {legs}) precisam de {want}.", year = year, day = day, month = month, n = of_year, clubs = clubs, legs = legs, want = want));
                }
            }
            return;
        }
        let counts = round_counts(&path, calendar);
        let wrong: Vec<_> = counts.iter().filter(|c| c.1 != want).collect();
        if let Some((at, n)) = wrong.first() {
            let at = if wrong.len() < counts.len() { at.clone() } else { join(&path, if calendar.has("segments") { "segments" } else { "rounds" }) };
            self.round_count(s, &at, *n, want, clubs, legs);
        }
    }

    /// The tables whose clubs do not all meet (`opponents`): whether there are such matches, and as many days for them.
    fn opponents(&mut self, s: &View<'a>) {
        let (lang, legs) = (self.lang, if is_league(s.doc) { s.int("rules.legs") } else { Some(1) });
        let own = (s.at("table.opponents"), "table.opponents".to_string(), s.clubs().into_iter().collect::<Vec<i64>>(), s.at("rules.games_per_club"), legs, s.at("rules.tiebreaks"));
        let of_stage = |k: usize| {
            let get = |member: &str| s.stage(k, member);
            let (named, given) = (get("sides").arr(), sizes(s, k));
            let clubs = if given.is_empty() && !named.is_empty() && named.iter().all(|x| x.str().is_some()) { vec![named.len() as i64] } else { given };
            let tiebreaks = Some(get("tiebreaks")).filter(|t| !t.is_null()).unwrap_or(s.at("rules.tiebreaks"));
            (get("opponents"), format!("stages.{k}.opponents"), clubs, get("games_per_club"), small(get("legs")).or(legs), tiebreaks)
        };
        for (n, (opponents, at, clubs, games, legs, tiebreaks)) in [own].into_iter().chain((0..s.stages()).map(of_stage)).enumerate().filter(|(_, t)| !t.1.is_empty() && !t.0.is_null()) {
            for clubs in clubs.into_iter().collect::<BTreeSet<i64>>() {
                match Table::with_rounds(opponents, clubs as usize, games.int().and_then(|n| usize::try_from(n).ok())) {
                    Err(why) => self.say(Level::Error, s, &at, say!(lang, "There are no such matches for {clubs} clubs: {why}.", "Não há jogos assim para {clubs} clubes: {why}.", clubs = clubs, why = pick(lang, why.0, why.1))),
                    Ok((_, rounds)) if n > 0 => {
                        let (list, want) = (format!("stages.{}.rounds", n - 1), rounds.len() as i64);
                        let days = s.at(&list).arr().len() as i64;
                        if days > 0 && days != want {
                            self.round_count(s, &list, days, want, clubs, 1);
                        }
                    }
                    Ok(_) => {} // the days of the main table are counted with it
                }
                if small(opponents.get("guests")).is_some_and(|n| n >= clubs) {
                    self.say(Level::Error, s, &format!("{at}.guests"), say!(lang, "Somebody has to play at home: the table has {clubs} clubs.", "Alguém tem de jogar em casa: a tabela tem {clubs} clubes.", clubs = clubs));
                }
            }
            if legs != Some(1) {
                self.say(Level::Error, s, &at, say!(lang, "Where not all the clubs meet, two of them meet once at most: the legs are 1.", "Onde nem todos os clubes se enfrentam, dois deles se enfrentam no máximo uma vez: os turnos são 1."));
            }
            // (after another criterion it is the regulations' own: two clubs that did not meet go on to the next one)
            if tiebreaks.arr().first().is_some_and(|t| matches!(t.str(), Some("head_to_head" | "head_to_head_away_goals"))) {
                self.say(Level::Warning, s, &at, say!(lang, "Clubs level on points may not have met: the head-to-head tells nothing of them.", "Clubes empatados em pontos podem não ter se enfrentado: o confronto direto não diz nada deles."));
            }
        }
        for k in (0..s.stages()).filter(|k| shown_only(s, *k) && s.stage(*k, "made").bool() != Some(false)) {
            let at = format!("stages.{k}");
            let table = (0..k).rev().find(|i| !shown_only(s, *i) && s.stage(*i, "opponents").has("groups"));
            let shows = Some(ints_from(s.stage(k, "stage")).len() as i64).filter(|n| *n > 0).or(group_count(s, k)).unwrap_or(1);
            match groups_inside(s, table) {
                None => self.say(Level::Error, s, &join(&at, "display_only"), say!(lang, "These groups are the ones inside a table, and none before them has any: say them in \"Who meets whom\".",
                    "Estes grupos são os de dentro de uma tabela, e nenhuma antes deles tem algum: diga quais são em \"Quem enfrenta quem\".")),
                Some((groups, _)) if groups != shows => self.say(Level::Error, s, &join(&at, "stage"), say!(lang, "The table has {groups} groups inside, and here they are {shows}.",
                    "A tabela tem {groups} grupos dentro, e aqui são {shows}.", groups = groups, shows = shows)),
                _ => {}
            }
            if small(s.stage(k, "places").get("relegated")).is_some_and(|n| n > 0) {
                self.say(Level::Error, s, &join(&at, "places.relegated"), say!(lang, "These groups are only shown: the table, or a stage with matches, says who goes down.", "Estes grupos só aparecem na tela: quem cai sai da tabela, ou de uma fase com jogos."));
            }
        }
    }

    /// The points of a win on penalties (`rules.points_shootout`), for the tables whose drawn matches go to them: the first group
    /// of a cup with groups is the competition's own table.
    fn penalties(&mut self, s: &View<'a>) {
        if s.at("rules.points_shootout").is_null() {
            return;
        }
        let others = (0..s.stages()).filter(|k| is_table(s, *k) && !shown_only(s, *k) && s.stage(*k, "stage").int() != Some(-1)).map(|k| (format!("stages.{k}.match_rules"), s.stage(k, "match_rules")));
        for (at, _) in [("rules.word_ab".to_string(), s.at("rules.word_ab"))].into_iter().chain(others).filter(|(_, rules)| rules.int().is_none_or(|n| n & 0x21 == 0)) {
            self.say(Level::Warning, s, &at, say!(self.lang, "The drawn matches of this table do not go to penalties: the points of a win there do nothing in it.",
                "Os empates desta tabela não vão para os pênaltis: os pontos de quem vence neles não fazem nada nela."));
        }
    }

    /// What the screen shows of a table (`lines`, `show`): as many places as it has clubs, letters and columns that fit, and a
    /// table to have them. The game draws what it can of the rest.
    fn on_the_screen(&mut self, s: &View<'a>) {
        let lang = self.lang;
        let first = stage_at(s.doc, -1, true).map(|(item, _)| item); // the season's own table, when it is one of its groups
        let own = first.map_or_else(|| s.clubs(), |k| sizes(s, k).into_iter().min());
        let tables = (0..s.stages()).map(|k| (format!("stages.{k}"), Some(k), s.stage(k, "lines"), s.stage(k, "show"), sizes(s, k).into_iter().min(), is_table(s, k)));
        for (at, stage, lines, show, clubs, is_table) in [("table".to_string(), first, s.at("table.lines"), s.at("table.show"), own, true)].into_iter().chain(tables) {
            if !is_table {
                for member in ["lines", "show"].iter().filter(|m| !s.at(&join(&at, m)).is_null()) {
                    self.say(Level::Warning, s, &join(&at, member), say!(lang, "This stage is a knockout and has no table to show.", "Esta fase é um mata-mata e não tem tabela para mostrar."));
                }
                continue;
            }
            let places: i64 = lines.arr().iter().filter_map(|l| small(l.get("places")).or_else(|| Some(by_the_rules(s.doc, &s.season, stage, l.get("places").str()?)))).sum();
            if let Some(clubs) = clubs.filter(|clubs| places > *clubs) {
                self.say(Level::Warning, s, &join(&at, "lines"), say!(lang, "The lines have {places} places, and the table {clubs} clubs: the first ones of the list take theirs, and the others what is left.",
                    "As linhas têm {places} posições, e a tabela {clubs} clubes: as primeiras da lista ficam com as delas, e as outras com o que sobra.", places = places, clubs = clubs));
            }
            for (i, line) in lines.arr().iter().enumerate() {
                if let Some(letters) = menu::texts(line.get("mark")).find(|t| t.trim().chars().count() > 3) {
                    let shown: String = letters.trim().chars().take(3).collect();
                    self.say(Level::Warning, s, &format!("{at}.lines.{i}.mark"), say!(lang, "Three letters fit beside a club: of \"{letters}\" the game shows \"{shown}\".",
                        "Cabem três letras ao lado do clube: de \"{letters}\" o jogo mostra \"{shown}\".", letters = letters, shown = shown));
                }
            }
            let columns = show.get("columns").arr().len();
            if show.get("groups").str() == Some("side_by_side") && columns > MOST_BESIDE {
                self.say(Level::Warning, s, &join(&at, "show.columns"), say!(lang, "Two groups in a row have room for {most} columns, and here are {columns}: the game shows the matches, the goal difference and the points.",
                    "Dois grupos numa linha têm lugar para {most} colunas, e aqui são {columns}: o jogo mostra os jogos, o saldo e os pontos.", most = MOST_BESIDE, columns = columns));
            }
            // (`show` of a stage may be of the table's lines, and the other way round)
            if show.get("legend").bool() == Some(true) && lines.arr().iter().all(|l| menu::texts(l.get("name")).next().is_none()) && at == "table" && (0..s.stages()).all(|k| s.stage(k, "lines").is_null()) {
                self.say(Level::Warning, s, &join(&at, "show.legend"), say!(lang, "The row has the names of the lines, and none of them has a name.", "A linha de nomes mostra os nomes das linhas, e nenhuma tem nome."));
            }
        }
    }

    /// What goes together in a knockout: the classes and who plays at home by them, the fixed bracket, the pots.
    fn ties(&mut self, s: &View<'a>) {
        let lang = self.lang;
        for k in (0..s.stages()).filter(|k| s.stage(*k, "type").str() == Some("knockout")) {
            let (get, at) = (|member: &str| s.stage(k, member), format!("stages.{k}"));
            let rounds = get("rounds").arr();
            let rules = |r: &Json, n: usize| r.get("bits").arr().get(n).and_then(Json::int).unwrap_or(0);
            // the one stage of a cup has the entrants as they come, each with its class
            let cup = by_data(self.key, s.doc) && (s.at("class.type").str() == Some("super_cup") || s.at("class.type").str() == Some("cup") && k == 0);
            let entrants = s.at("entrants").arr().iter().any(|e| ["class", "seed"].iter().any(|m| e.has(m)));
            let by_ranking = get("seeds").str() == Some("ranking"); // (the entrants of a cup too)
            let classes = entrants || by_ranking || !cup && (!get("seeds").is_null() || get("by_order").bool() == Some(true));
            for member in ["pots", "seeds", "apart", "halves", "cross"] {
                if !cup || get(member).is_null() || by_ranking && member == "seeds" || self.is_original(&join(&at, member)) {
                    continue;
                }
                self.say(Level::Warning, s, &join(&at, member), say!(lang, "It does nothing in a cup: the clubs are its entrants, and who plays at home goes by the class each line gives them.",
                    "Não faz nada numa copa: os clubes são os participantes dela, e o mando sai da classe que cada linha dá a eles."));
            }
            let hosts = (0..k).any(|j| is_table(s, j) && ["rounds", "rounds_by_group", "rounds_by_group_half"].iter().any(|m| at_a_host(s.stage(j, m))));
            for (i, r) in rounds.iter().enumerate() {
                let home = format!("{at}.rounds.{i}.home");
                if r.get("home").str() == Some("host") && !hosts && !self.is_original(&home) {
                    self.say(Level::Warning, s, &home, say!(lang, "Round {n}: no group was played at the ground of its host: put \"host\" in the \"value\" of the rounds of the groups.",
                        "Rodada {n}: nenhum grupo foi jogado no estádio da sede dele: ponha \"host\" no \"value\" das rodadas dos grupos.", n = i + 1));
                }
                let bits = format!("{at}.rounds.{i}.bits");
                if self.is_original(&bits) {
                    continue;
                }
                if rules(r, 0) & 0x18 == 0x18 {
                    self.say(Level::Error, s, &bits, say!(lang, "Round {n}: the greater class at home, or the smaller one, not both.", "Rodada {n}: a classe maior em casa, ou a menor, não as duas.", n = i + 1));
                } else if rules(r, 0) & 0x18 != 0 && !classes {
                    self.say(Level::Warning, s, &bits, say!(lang, "Round {n}: who plays at home goes by the classes, and the clubs have none: give the stage its seeds.", "Rodada {n}: o mando sai das classes, e os clubes não têm nenhuma: dê à fase as cabeças de chave.", n = i + 1));
                }
                if i > 0 && get("tree").bool() == Some(true) && rules(r, 1) & 0x200 == 0 {
                    self.say(Level::Warning, s, &bits, say!(lang, "Round {n}: the winners are drawn into it. For the fixed bracket, put \"Fixed bracket, no draw\" in the first match of every round.", "Rodada {n}: os vencedores são sorteados para ela. Para a chave fixa, ponha \"Chave fixa, sem sorteio\" no primeiro jogo de cada rodada.", n = i + 1));
                }
            }
            if cup || !by_data(self.key, s.doc) {
                continue;
            }
            if rounds.first().is_some_and(|r| !regions(r).is_empty()) && !matches!(get("first_round").str(), Some("draw" | "draw_day")) {
                self.say(Level::Error, s, &format!("{at}.rounds.0.regions"), say!(lang, "The first round of this stage is by the order of the sides, and nobody draws it: put \"first_round\": \"draw\".", "A primeira rodada desta fase vai pela ordem dos lados, e ninguém a sorteia: ponha \"first_round\": \"draw\"."));
            }
            for member in ["seeds", "cross"] {
                for (i, n) in get(member).get("without").arr().iter().enumerate().filter_map(|(i, n)| Some((i, small(n)?))) {
                    let before = n == -1 || [true, false].iter().any(|league| stage_at(s.doc, n as i32, *league).is_some_and(|(item, _)| item < k && is_made(s.doc, item, &s.season)));
                    if !before {
                        self.say(Level::Error, s, &format!("{at}.{member}.without.{i}"), say!(lang, "The campaign leaves out stage {n}, which is not played before this one (the first stage is 0).", "A campanha deixa de fora a fase {n}, que não é jogada antes desta (a primeira fase é a 0).", n = n));
                    }
                }
            }
            if let Some(by) = get("cross").str().or(get("cross").get("by").str()) {
                if !["places", "campaign", "ranking"].contains(&by) {
                    self.say(Level::Error, s, &join(&at, "cross"), say!(lang, "\"{by}\" puts nobody in order here: it is \"places\", \"campaign\" or \"ranking\".", "\"{by}\" não põe ninguém em ordem aqui: é \"places\", \"campaign\" ou \"ranking\".", by = by));
                } else if rounds.iter().skip(1).any(|r| small(r.at("teams.2")).is_some_and(|n| n > 0)) {
                    self.say(Level::Error, s, &join(&at, "cross"), say!(lang, "The best meets the worst of the ones that play the first round, and here some come in later: make a stage of each round.",
                        "O melhor enfrenta o pior entre os que jogam a primeira rodada, e aqui alguns entram depois: faça uma fase de cada rodada."));
                }
            }
            let pots = get("pots").arr();
            if pots.is_empty() {
                continue;
            }
            let at = join(&at, "pots");
            let sizes: Vec<usize> = pots.iter().map(|p| p.arr().len()).collect();
            if !matches!(sizes[..], [a, b] if a == b) && !matches!(sizes[..], [n] if n > 0 && n % 2 == 0) {
                self.say(Level::Error, s, &at, say!(lang, "The ties are drawn from two pots of as many clubs, or from one of an even number.", "Os confrontos são sorteados de dois potes com tantos clubes um quanto o outro, ou de um só, com um número par."));
            } else if ["sides", "first_round", "cross"].iter().any(|m| !get(m).is_null()) {
                self.say(Level::Error, s, &at, say!(lang, "The pots say who plays and draw the first round: take the sides, \"cross\" and \"first_round\" out.", "Os potes dizem quem joga e sorteiam a primeira rodada: tire os lados, o \"cross\" e o \"first_round\"."));
            }
            let (n, want) = (sizes.iter().sum::<usize>() as i64, rounds.iter().filter_map(|r| small(r.at("teams.2"))).sum::<i64>());
            if want > 0 && n != want && pots.iter().all(|p| p.arr().iter().all(|x| x.str().is_some())) {
                self.say(Level::Error, s, &at, say!(lang, "Teams named by stage {k}: {n}. Its rounds take {want}.", "Times citados pela fase {k}: {n}. As rodadas dela pedem {want}.", k = k + 1, n = n, want = want));
            }
        }
    }

    /// What goes by the points of two clubs in the table of the season: whether they play the stage at all, and its extra time. And the
    /// matches between clubs level on the tie-breaks too: the ones of a table that has them, and at places it gives.
    fn by_points(&mut self, s: &View<'a>) {
        for k in 0..s.stages() {
            let (at, within) = (format!("stages.{k}"), s.stage(k, "within_points"));
            let own = matches!(s.at("class.type").str(), Some("cup" | "super_cup")) && k == 0;
            let ties = s.stage(k, "tie_matches");
            for (path, level) in [("level", s.stage(k, "level")), ("tie_matches.level", ties.get("level"))] {
                self.level_on(s, k, &join(&at, path), level);
            }
            if ties.has("level") {
                self.cuts(s, &join(&at, "tie_matches.between"), ties.get("between"));
                if s.at("rules.tiebreak_matches").int().unwrap_or(0) != 0 {
                    self.say(Level::Error, s, "rules.tiebreak_matches", say!(self.lang, "With a \"level\" in \"tie_matches\", the table itself says at its end who plays: this rule, of the matches on points alone, is 0.", "Com um \"level\" no \"tie_matches\", a própria tabela diz no fim quem joga: esta regra, dos jogos só por pontos, é 0."));
                }
            }
            if !s.stage(k, "level").is_null() && within.is_null() && s.stage(k, "sides").arr().len() != 2 {
                self.say(Level::Error, s, &join(&at, "level"), say!(self.lang, "It is two clubs that are level, and here are {n}.", "Quem está igual são dois clubes, e aqui são {n}.", n = s.stage(k, "sides").arr().len()));
            }
            for member in ["within_points", "level", "extra_time"].iter().filter(|m| own && !s.stage(k, m).is_null()) {
                self.say(Level::Warning, s, &join(&at, member), say!(self.lang, "It does nothing here: the clubs of this knockout come from no table of the competition.", "Não faz nada aqui: os clubes deste mata-mata não vêm de nenhuma tabela da competição."));
            }
            let two = match within.get("between").arr() { [] => s.stage(k, "sides").arr(), between => between };
            if !own && !within.is_null() && two.len() != 2 {
                self.say(Level::Error, s, &join(&at, "within_points"), say!(self.lang, "The points compared are of two clubs, and here are {n}: say which ones of the table (\"between\": [\"table:3\", \"table:4\"]).",
                    "Os pontos comparados são de dois clubes, e aqui são {n}: diga quais da tabela (\"between\": [\"table:3\", \"table:4\"]).", n = two.len()));
            }
        }
    }

    /// How far two clubs have to be level to play: up to a tie-break of the list of a table before the stage.
    fn level_on(&mut self, s: &View<'a>, k: usize, path: &str, level: &Json) {
        let Some(name) = level.str().filter(|name| !["all", "points"].contains(name) && words::TIEBREAKS.iter().any(|w| w.0 == *name)) else { return };
        let has = |list: &Json| list.arr().iter().any(|t| t.str().or(t.get("by").str()) == Some(name));
        if !has(s.at("rules.tiebreaks")) && !(0..k).any(|j| has(s.stage(j, "tiebreaks"))) {
            let word = words::TIEBREAKS.iter().find(|w| w.0 == name).map_or(name, |w| pick(self.lang, w.1, w.2));
            self.say(Level::Error, s, path, say!(self.lang, "\"{word}\" is not among the tie-breaks of the table: say one that is, or \"all\".", "\"{word}\" não está entre os desempates da tabela: diga um que esteja, ou \"all\".", word = word));
        }
    }

    /// The cuts where level clubs play: each one at places that a table of the league gives.
    fn cuts(&mut self, s: &View<'a>, path: &str, between: &Json) {
        for (i, cut) in between.arr().iter().enumerate() {
            let band = match cut.str() { Some("promotion") => "direct", Some("relegation") => "relegated", Some(band @ ("playoff_up" | "playoff_down")) => band, _ => continue };
            let given = small(s.at(&format!("rules.promotion.{band}"))).into_iter().chain((0..s.stages()).filter_map(|k| small(s.stage(k, "places").get(band))));
            if given.sum::<i64>() == 0 {
                self.say(Level::Warning, s, &format!("{path}.{i}"), say!(self.lang, "No table of this league gives these places: nobody plays for them.", "Nenhuma tabela desta liga dá essas posições: ninguém joga por elas."));
            }
        }
    }

    /// The draws that keep clubs apart (`apart`, `halves`, `most`): each with places to change, the halves of a bracket that stays as
    /// it is drawn, and the number for the confederations.
    fn apart(&mut self, s: &View<'a>) {
        let lang = self.lang;
        let steps = s.at("deal").arr();
        let together = steps.iter().rev().find_map(|step| step.get("pots").int()).unwrap_or(1) > 1;
        let mut all: Vec<(String, &Json, bool)> = steps.iter().enumerate().map(|(k, step)| (format!("deal.{k}"), step, together)).collect();
        all.push(("table.opponents".to_string(), s.at("table.opponents"), true));
        for k in 0..s.stages() {
            all.push((format!("stages.{k}.opponents"), s.stage(k, "opponents"), true));
            let (own, sides) = (s.doc.at(&format!("stages.{k}")), s.stage(k, "sides"));
            let mut draws = vec![(format!("stages.{k}.sides"), sides, !sides.get("drawn").arr().is_empty())];
            draws.extend((own.has("apart") || own.has("halves")).then(|| (format!("stages.{k}"), own, !s.stage(k, "pots").arr().is_empty())));
            // the halves of a bracket nobody draws again
            let again = s.stage(k, "rounds").arr().iter().skip(1).position(|r| r.at("bits.1").int().unwrap_or(0) & 0x200 == 0);
            for (at, ..) in draws.iter().filter(|(_, said, drawn)| *drawn && said.has("halves")) {
                if is_table(s, k) {
                    self.say(Level::Error, s, &join(at, "halves"), say!(lang, "Only a knockout has halves, and this is a table.", "Só um mata-mata tem lados, e isto é uma tabela."));
                } else if let Some(i) = again {
                    self.say(Level::Warning, s, &join(at, "halves"), say!(lang, "Round {n} is drawn again, and the halves do not hold: put \"Fixed bracket, no draw\" in the first match of every round.",
                        "A rodada {n} é sorteada de novo, e os lados não valem mais: ponha \"Chave fixa, sem sorteio\" no primeiro jogo de cada rodada.", n = i + 2));
                }
            }
            all.extend(draws);
        }
        for (at, said, drawn) in all.into_iter().filter(|(_, said, _)| ["apart", "halves", "most"].iter().any(|m| said.has(m))) {
            for member in ["apart", "halves"].iter().filter(|m| said.has(m) && !drawn) {
                self.say(Level::Error, s, &join(&at, member), say!(lang, "Nothing is drawn here: to keep clubs apart, the pots say which ones may change places.", "Nada é sorteado aqui: para separar clubes, os potes dizem quais podem trocar de lugar."));
            }
            if said.has("most") && !["apart", "halves"].iter().any(|m| said.get(m).arr().iter().any(|w| w.str() == Some("confederation"))) {
                self.say(Level::Error, s, &join(&at, "most"), say!(lang, "It counts clubs of a confederation: put \"confederation\" in \"apart\".", "Ele conta clubes de uma confederação: ponha \"confederation\" em \"apart\"."));
            }
        }
    }

    /// The groups of the main table and its four bands against the number of clubs.
    fn groups(&mut self, s: &View<'a>) {
        let lang = self.lang;
        let (Some(clubs), Some(table)) = (s.total(), s.clubs()) else { return };
        if let Some(count) = s.int("groups.count").filter(|c| *c > 0) {
            for list in ["sizes", "legs", "against"] {
                let at = join("groups", list);
                let n = s.at(&at).arr().len() as i64;
                if n > 0 && n != count {
                    let place = schema::place(s.doc, &at, lang);
                    self.say(Level::Error, s, &at, say!(lang, "{place} has one item for each group: there are {count} groups, not {n}.", "{place} tem um item para cada grupo: são {count} grupos, não {n}.", place = place, n = n, count = count));
                }
            }
            if s.at("groups.sizes").arr().is_empty() && clubs % count != 0 {
                self.say(Level::Error, s, "groups.count", say!(lang, "{clubs} clubs do not make {count} equal groups: give the size of each one.",
                    "{clubs} clubes não formam {count} grupos iguais: diga o tamanho de cada um.", clubs = clubs, count = count));
            }
        }
        for list in ["sizes", "pots"] {
            let at = join("groups", list);
            let sizes = ints(s.at(&at));
            let n: i64 = sizes.iter().sum();
            if !sizes.is_empty() && n != clubs {
                let place = schema::place(s.doc, &at, lang);
                self.say(Level::Error, s, &at, say!(lang, "{place} adds up to {n} clubs, and the competition has {clubs}.", "{place} soma {n} clubes, e a competição tem {clubs}.", place = place, n = n, clubs = clubs));
            }
        }
        let bands: i64 = ["direct", "playoff_up", "playoff_down", "relegated"].iter().filter_map(|b| s.int(&format!("rules.promotion.{b}"))).sum();
        if bands > table {
            self.say(Level::Error, s, "rules.promotion", say!(lang, "Those who go up, go down and play for it are {bands}, and the table has {clubs} clubs.",
                "Os que sobem, os que caem e os que disputam somam {bands}, e a tabela tem {clubs} clubes.", bands = bands, clubs = table));
        }
    }

    /// The stages: knockouts that close round by round, groups with their rounds, and who comes from one to the next.
    fn stages(&mut self, s: &View<'a>) {
        let lang = self.lang;
        let mut entering = Vec::new();
        for k in 0..s.stages() {
            let at = format!("stages.{k}");
            let [enter, ..] = ["rounds", "matchdays", "pairs"].map(|list| self.knockout(s, &join(&at, list), s.stage(k, list).arr()));
            let named = !s.stage(k, "sides").arr().is_empty();
            let sides = self.sides(s, k, &at);
            self.thirds(s, k, &at);
            if let (Some(n), Some(want), true) = (sides, enter, named) {
                if n != want {
                    self.say(Level::Error, s, &join(&at, "sides"), say!(lang, "Teams named by stage {k}: {n}. Its rounds take {want}.", "Times citados pela fase {k}: {n}. As rodadas dela pedem {want}.",
                        k = k + 1, n = n, want = want));
                }
            }
            self.fund(s, k, &at);
            let sizes = self.table_stage(s, k, &at);
            // the place for the ones that come: named one by one, they were checked already
            entering.push(if named || shown_only(s, k) || matches!(s.stage(k, "groups"), Json::Arr(_)) { None } else if sizes.is_empty() { enter } else { Some(sizes.iter().sum()) });
        }
        for k in (0..s.stages()).filter(|k| s.stage(*k, "type").str() == Some("groups")) {
            self.numbers_of_groups(s, k);
            let (Some(groups), Some(each)) = (group_count(s, k), small(s.stage(k, "qualify"))) else { continue };
            let through = groups * each + ["best_runners_up", "best_thirds"].iter().filter_map(|b| small(s.stage(k, b))).sum::<i64>();
            // the next stage, or the one after it when two stages of groups are side by side; one that names its teams was checked already
            if let Some(takes) = entering[k + 1..].iter().map_while(Option::as_ref).max().filter(|n| **n < through) {
                self.say(Level::Error, s, &format!("stages.{k}.qualify"), say!(lang, "Teams that go through from stage {k}: {through}. The stage after it takes {takes}.",
                    "Times que passam da fase {k}: {through}. A fase seguinte recebe {takes}.", through = through, k = k + 1, takes = takes));
            }
        }
        let Some(clubs) = s.total() else { return };
        if let (Some("cup" | "super_cup"), [Some(n), later @ ..]) = (s.at("class.type").str(), &entering[..]) {
            // (with stages to come, the clubs the first one does not take wait for theirs)
            if if later.is_empty() { *n != clubs } else { *n > clubs } {
                self.say(Level::Error, s, "stages.0.rounds", say!(lang, "The rounds take {n} teams, and the cup has {clubs}.", "As rodadas pedem {n} times, e a copa tem {clubs}.", n = n, clubs = clubs));
            }
        } else if let (Some("groups"), Some(Some(n))) = (s.stage(0, "type").str(), entering.first()) {
            if *n > clubs && (s.at("table.clubs_per").is_null() || !s.at("groups.count").is_null()) { // (a number for each group says nothing of them all)
                self.say(Level::Error, s, "stages.0", say!(lang, "The groups take {n} teams, and the competition has {clubs}.", "Os grupos pedem {n} times, e a competição tem {clubs}.", n = n, clubs = clubs));
            }
        }
    }

    /// The table that says whom the best thirds meet (`thirds`): a word for each set of so many groups, and a side of the stage for each of
    /// its letters.
    fn thirds(&mut self, s: &View, k: usize, path: &str) {
        let (lang, at) = (self.lang, join(path, "thirds"));
        let rows: Vec<&str> = s.stage(k, "thirds").arr().iter().filter_map(Json::str).collect();
        let named = [s.stage(k, "sides"), s.stage(k, "pots")].into_iter().flat_map(Json::arr).flat_map(crate::sides::names).filter_map(Side::read);
        let mut places: Vec<usize> = named.filter(|side| side.of.is_none() && side.list == List::Thirds).map(|side| side.nth).collect();
        places.sort_unstable();
        if rows.is_empty() && places.is_empty() {
            return;
        }
        let (each, groups) = (rows.first().map_or(0, |row| row.len()), groups_before(s, k).map_or(0, |sizes| sizes.len().min(26)));
        let last = char::from(b'A' + groups.max(1) as u8 - 1);
        let sets: Vec<BTreeSet<u8>> = rows.iter().map(|row| row.bytes().collect()).collect();
        let wrong = (0..rows.len()).find(|i| rows[*i].len() != each || sets[*i].len() != each || !sets[*i].iter().all(|letter| (b'A'..=last as u8).contains(letter)));
        if let Some(i) = wrong {
            return self.say(Level::Error, s, &format!("{at}.{i}"), say!(lang, "\"{row}\" is not {each} different groups from A to {last}.", "\"{row}\" não são {each} grupos diferentes, de A a {last}.", row = rows[i], each = each, last = last));
        }
        let (found, want) = (sets.iter().collect::<BTreeSet<_>>().len(), (0..each).fold(1, |n, i| n * groups.saturating_sub(i) / (i + 1)));
        if !rows.is_empty() && (found != rows.len() || found != want) {
            self.say(Level::Error, s, &at, say!(lang, "The table of the best thirds has {rows} rows, for {found} sets of groups: {each} of {groups} groups take {want}, one each.",
                "A tabela dos melhores terceiros tem {rows} linhas, para {found} conjuntos de grupos: {each} de {groups} grupos pedem {want}, uma para cada um.", rows = rows.len(), found = found, each = each, groups = groups, want = want));
        }
        if places != (1..=each).collect::<Vec<_>>() {
            let named = places.iter().map(|n| format!("thirds:{n}")).collect::<Vec<_>>().join(", ");
            let named = if named.is_empty() { pick(lang, "none", "nenhum").to_string() } else { named };
            self.say(Level::Error, s, &at, say!(lang, "Each letter of the table of the best thirds is a side of the stage: its rows have {each}, and the sides are: {named}.",
                "Cada letra da tabela dos melhores terceiros é um lado da fase: as linhas têm {each}, e os lados são: {named}.", each = each, named = named));
        }
    }

    /// Prizes that are a share of the fund (-1) of a stage without one: the competition's own is of the knockout a cup begins with
    /// alone, and the original's cups pay nothing after their groups. Of rounds that are the original's nothing is said.
    fn fund(&mut self, s: &View, k: usize, path: &str) {
        let (rounds, fund) = (s.stage(k, "rounds"), s.stage(k, "prize_fund"));
        let share = rounds.arr().iter().any(|r| r.get("prizes").arr().iter().any(|p| p.int() == Some(-1)));
        let own = matches!(self.doc.at("class.type").str(), Some("cup" | "super_cup")) && stage_at(self.doc, -1, false).is_some_and(|(item, _)| item == k);
        if share && !own && by_data(self.key, self.doc) && (fund.is_null() || fund.int() == Some(0)) && self.was.is_none_or(|w| w.at(&join(path, "rounds")) != rounds) {
            self.say(Level::Warning, s, &join(path, "prize_fund"), say!(self.lang, "Prizes of stage {k} are a share (-1) of its fund, and it has none: nobody gets anything. The fund of the competition is not for it: give the stage its own (\"prize_fund\").",
                "Prêmios da fase {k} são uma parte (-1) do fundo dela, e ela não tem nenhum: ninguém recebe nada. O fundo da competição não é para ela: dê à fase o seu (\"prize_fund\").", k = k + 1));
        }
    }

    /// The game counts the groups of a stage by the numbers it writes ("stage": [first, last]), and takes the clubs of each one
    /// from the list of the sizes: as many as the file says there are.
    fn numbers_of_groups(&mut self, s: &View, k: usize) {
        let (lang, at) = (self.lang, format!("stages.{k}"));
        let Some(count) = group_count(s, k) else { return };
        let written = s.stage(k, "stage");
        let numbers = match ints_from(written)[..] {
            [first, last] if first < last => last - first + 1,
            [] => i64::from(written.int().is_some()),
            ref all => all.len() as i64,
        };
        if numbers > 0 && numbers != count {
            self.say(Level::Error, s, &join(&at, "stage"), say!(lang, "Stage {k} has {count} groups, and its numbers in the game (\"stage\") are for {numbers}: the game makes {numbers}.",
                "A fase {k} tem {count} grupos, e os números dela no jogo (\"stage\") são para {numbers}: o jogo monta {numbers}.", k = k + 1, count = count, numbers = numbers));
        }
        // the game keeps what each team did against each other one only when the tie-break by it is among the rules
        let ties = Some(s.stage(k, "tiebreaks")).filter(|t| !t.is_null()).unwrap_or(s.at("rules.tiebreaks"));
        if !s.stage(k, "best_against").is_null() && !ties.arr().iter().any(|t| t.str() == Some("head_to_head")) {
            self.say(Level::Error, s, &join(&at, "best_against"), say!(lang, "Stage {k} compares teams by their matches against the first ones of the group, which the game keeps only with \"head_to_head\" among the \"tiebreaks\" (it may be the last of them).",
                "A fase {k} compara times pelos jogos contra os primeiros do grupo, que o jogo só guarda com \"head_to_head\" entre os \"tiebreaks\" (pode ser o último deles).", k = k + 1));
        }
        let sizes = s.stage(k, "size").arr().len() as i64;
        if sizes > 0 && sizes != count {
            self.say(Level::Error, s, &join(&at, "size"), say!(lang, "Stage {k} has {count} groups, and the list has the size of {sizes}: say how many clubs each one has.",
                "A fase {k} tem {count} grupos, e a lista tem o tamanho de {sizes}: diga quantos clubes cada um tem.", k = k + 1, count = count, sizes = sizes));
        }
    }

    /// The rounds of a knockout: two teams a tie, and in each round the winners of the one before with the teams that enter
    /// there, taken from the entry list in order. How many enter in all; `None` when the file leaves a round to the game.
    fn knockout(&mut self, s: &View, path: &str, rounds: &[Json]) -> Option<i64> {
        let lang = self.lang;
        let teams: Vec<Vec<i64>> = rounds.iter().map(|r| ints(r.get("teams"))).collect();
        let (mut entered, mut before) = (Some(0), Some(0));
        for (i, t) in teams.iter().enumerate() {
            self.come_later(s, &rounds[i], &format!("{path}.{i}.sides"));
            let at = format!("{path}.{i}.teams");
            // no teams: the game works them out
            let &[teams_in, ties, new, first] = &t[..] else { (entered, before) = (None, None); continue };
            if teams_in == 0 || (i == 0 && new == 0) {
                (entered, before) = (None, Some(teams_in - ties).filter(|_| teams_in > 0));
                continue;
            }
            let number = i + 1;
            let cuts = regions(&rounds[i]);
            let parts: usize = cuts.iter().map(|r| r.1.len()).product();
            let held: i64 = cuts.first().map_or(0, |r| r.1.iter().sum::<usize>() as i64);
            if held > 0 && held != ties {
                self.say(Level::Error, s, &format!("{path}.{i}.regions"), say!(lang, "The regions of round {number} have {held} ties, and it has {ties}.", "As regiões da rodada {number} têm {held} confrontos, e ela tem {ties}.",
                    number = number, held = held, ties = ties));
            }
            if parts as i64 > ties {
                self.say(Level::Error, s, &format!("{path}.{i}.regions"), say!(lang, "Round {number} is drawn in {parts} regions, and it has {ties} ties: each region needs one at least.", "A rodada {number} é sorteada em {parts} regiões, e tem {ties} confrontos: cada região precisa de pelo menos um.",
                    number = number, parts = parts, ties = ties));
            }
            if ties != teams_in / 2 {
                self.say(Level::Error, s, &format!("{at}.1"), say!(lang, "Ties of round {number}: its {teams} teams make {want}, not {ties}.", "Confrontos da rodada {number}: os {teams} times dela formam {want}, não {ties}.",
                    number = number, teams = teams_in, want = teams_in / 2, ties = ties));
            }
            if teams_in % 2 != 0 && new > 0 {
                self.say(Level::Error, s, &format!("{at}.0"), say!(lang, "Round {number} has an odd number of teams, {teams}, and clubs that enter in it: one of them has no match. Let one more or one fewer enter.",
                    "A rodada {number} tem um número ímpar de times, {teams}, e clubes que entram nela: um deles fica sem jogo. Ponha um a mais ou a menos.", number = number, teams = teams_in));
            }
            // the final after the match for the third place: both have the teams of the semi-finals
            let final_after_third = i >= 2 && t[..3] == [2, 1, 0] && teams[i - 1].starts_with(&[2, 1, 0]) && teams[i - 2].starts_with(&[4, 2]);
            if let Some(w) = before.filter(|w| !final_after_third && w + new != teams_in) {
                self.say(Level::Error, s, &format!("{at}.0"), say!(lang, "Teams of round {number}: {w} from the round before and {new} that enter in it make {want}, not {teams}.",
                    "Times da rodada {number}: {w} da rodada anterior e {new} que entram nela somam {want}, não {teams}.", number = number, teams = teams_in, w = w, new = new, want = w + new));
            }
            if let Some(e) = entered.filter(|e| new > 0 && *e != first) {
                self.say(Level::Error, s, &format!("{at}.3"), say!(lang, "The teams that enter in round {number} start at place {first} of the entry list, and {e} entered before it: they start at place {e}.",
                    "Os times que entram na rodada {number} começam no lugar {first} da lista, e {e} entraram antes dela: eles começam no lugar {e}.", number = number, first = first, e = e));
            }
            (entered, before) = (entered.map(|e| e + new), Some(teams_in - ties));
        }
        entered.filter(|_| !rounds.is_empty())
    }

    /// The clubs that come into a round of a cup's own knockout from other competitions.
    fn come_later(&mut self, s: &View, round: &Json, path: &str) {
        let (lang, sides) = (self.lang, round.get("sides").arr());
        for (i, side) in sides.iter().enumerate() {
            let (at, word) = (format!("{path}.{i}"), side.str().unwrap_or(""));
            let Some((side, id)) = Side::read(word).and_then(|side| Some((side, side.of?))).filter(|_| path.starts_with("stages.0.")) else {
                self.say(Level::Error, s, &at, say!(lang, "\"{word}\" is not a place of another competition (as \"uefa_champions_league:stage:0:3\"): only from there do clubs come into a round, and only of the knockout a cup begins with.",
                    "\"{word}\" não é uma posição de outra competição (como \"uefa_champions_league:stage:0:3\"): só dali vêm clubes para uma rodada, e só do mata-mata com que uma copa começa.", word = word));
                continue;
            };
            self.cites(id, &at);
            self.of_another(s, Some(round), &at, word, id, &side);
        }
        if let Some(new) = round.at("teams.2").int().filter(|new| *new < sides.len() as i64) {
            self.say(Level::Error, s, path, say!(lang, "{n} teams come into this round from other competitions, and only {new} enter in it.", "{n} times vêm de outras competições para esta rodada, e só {new} entram nela.", n = sides.len(), new = new));
        }
    }

    /// The rounds of a stage played as a table; the size of each of its groups.
    fn table_stage(&mut self, s: &View, k: usize, path: &str) -> Vec<i64> {
        let (get, sizes) = (|member: &str| s.stage(k, member), sizes(s, k));
        // a table only shown, or whose clubs play as many matches as the file says
        let by_itself = get("display_only").int() == Some(1) || !get("opponents").is_null() || get("games_per_club").int().is_some_and(|n| n > 0);
        // a whole division that plays again: the hub does not hold a table without the days of one round robin (`central_stages`)
        let again = get("sides").get("division").str().filter(|_| get("sides").get("section").is_null());
        let clubs = again.and_then(|of| if of == self.key { s.clubs() } else { self.by_key.get(of).and_then(|f| f.at("table.clubs").int()) });
        let n = get("rounds").arr().len() as i64;
        if let Some(clubs) = clubs.filter(|clubs| n > 0 && n < a_leg(*clubs)) {
            self.say(Level::Warning, s, &join(path, "rounds"), say!(self.lang, "Stage {k} has {n} rounds, and {clubs} clubs need {want} for one round robin: it is not played, and the table decides it.",
                "A fase {k} tem {n} rodadas, e {clubs} clubes precisam de {want} para um turno: ela não é jogada, e a tabela decide.", k = k + 1, n = n, clubs = clubs, want = a_leg(clubs)));
        }
        let (Some(size), Some(legs), false) = (sizes.iter().max().filter(|n| **n > 1), small(get("legs")).filter(|l| *l > 0), by_itself) else { return sizes };
        let want = if get("play").str() == Some("cruzamento") { size * legs } else { rounds_for(*size, legs) };
        for list in ["rounds", "matchdays"] {
            let rounds = get(list);
            let n = if rounds.at("0.teams").is_null() { small(rounds).unwrap_or(rounds.arr().len() as i64) } else { 0 };
            if n > 0 {
                self.round_count(s, &join(path, list), n, want, *size, legs);
            }
        }
        sizes
    }

    /// The words of a stage's sides ("table:1", "L:1", "g2:1 / 3:v"): each one readable, from a stage before this one, of a
    /// file that exists. How many teams its `sides` name; `None` when a word does not say.
    fn sides(&mut self, s: &View, k: usize, path: &str) -> Option<i64> {
        let mut total = Some(0);
        let mut lists: Vec<(String, &Json)> = ["sides", "qualified", "order"].iter().map(|l| (join(path, l), s.stage(k, l))).collect();
        for l in ["groups", "pots", "sides", "sides.drawn", "sides.one_of", "within_points.between"] {
            let list = l.split('.').skip(1).fold(s.stage(k, l.split('.').next().unwrap_or(l)), |v, m| v.get(m));
            lists.push((format!("{path}.{l}"), list));
            lists.extend(list.arr().iter().enumerate().map(|(i, x)| (format!("{path}.{l}.{i}"), x)));
            lists.extend(list.arr().iter().enumerate().filter(|(_, x)| x.has("first_of")).flat_map(|(i, x)| ["first_of", "without"].map(|m| (format!("{path}.{l}.{i}.{m}"), x.get(m)))));
            lists.extend(list.arr().iter().enumerate().filter(|(_, x)| x.has("places")).map(|(i, x)| (format!("{path}.{l}.{i}.places"), x.get("places"))));
        }
        let mut seen: HashMap<&str, usize> = HashMap::new();
        let next = s.stage(k, "repeated").str() == Some("next"); // one already in gives its place to the next
        for (n, (at, list)) in lists.into_iter().enumerate() {
            for (i, item) in list.arr().iter().enumerate() {
                let at = format!("{at}.{i}");
                if n == 0 && item.has("first_of") {
                    total = total.map(|all| all + 1);
                } else if n == 0 && item.str().is_none() {
                    total = None; // a source, or a list for each group
                }
                for word in item.str().unwrap_or("").split_whitespace() {
                    let teams = self.side(s, k, &at, word);
                    if n > 0 {
                        continue;
                    }
                    total = total.zip(teams).map(|(a, b)| a + b);
                    if !matches!(word, "/" | ";") && !word.starts_with("draw") {
                        let times = seen.entry(word).or_default();
                        *times += 1;
                        if *times == 2 && !next {
                            self.say(Level::Warning, s, &at, say!(self.lang, "\"{word}\" is there more than once: one team would play in several places of the stage.",
                                "\"{word}\" aparece mais de uma vez: um time jogaria em vários lugares da fase.", word = word));
                        }
                    }
                }
            }
        }
        total
    }

    /// A place of another competition: the stage it names is one the other has, with so many clubs. The stage of it, or the draw of
    /// the round (`round`), waits until that one is over, on its last day or on the next, so its first match comes three days later at
    /// the least.
    fn of_another(&mut self, s: &View, round: Option<&Json>, path: &str, word: &str, id: &str, side: &Side) {
        let (Some(other), lang) = (self.by_key.get(id).copied(), self.lang) else { return };
        let (List::Stage(_) | List::StageBand(..) | List::Table) = side.list else { return };
        let theirs = View::new(other, s.season.clone(), String::new());
        let title = self.title(id);
        let item = match side.list {
            List::Stage(n) | List::StageBand(n, _) => {
                let Some((item, _)) = [true, false].iter().find_map(|league| stage_at(other, n as i32, *league)) else {
                    return self.say(Level::Error, s, path, say!(lang, "\"{word}\" takes a team from stage {n} of {title}, which has none with this number.",
                        "\"{word}\" tira um time da fase {n} de {title}, que não tem nenhuma com este número.", word = word, n = n, title = title));
                };
                item
            }
            _ if is_league(other) => return, // its table: `season_end` has its last day
            _ => 0,
        };
        let rounds = theirs.stage(item, "rounds").arr();
        let teams = |r: &Json, n: usize| r.get("teams").arr().get(n).and_then(Json::int).unwrap_or(0);
        let clubs = if is_table(&theirs, item) { sizes(&theirs, item).iter().max().copied().unwrap_or(0) } else { rounds.last().map_or(0, |r| teams(r, 0)) };
        if clubs > 0 && matches!(side.list, List::Stage(_) | List::Table) && side.nth as i64 > clubs {
            return self.say(Level::Error, s, path, say!(lang, "\"{word}\" is place {nth} of a stage of {title} that ends with {clubs} teams.", "\"{word}\" é o lugar {nth} de uma fase de {title} que acaba com {clubs} times.",
                word = word, nth = side.nth, title = title, clubs = clubs));
        }
        let day = |r: &Json, days: i64| {
            let at = if r.has("date") { r } else { r.get("match") };
            let (d, m) = schema::date(at.get("date").str()?)?;
            Some(Day::new(d as i32, m as i32, s.season.year + at.get("year").int().unwrap_or(0) as i32).plus(days as i32))
        };
        // (the second leg and the replays come so many days after)
        let last = rounds.last().and_then(|r| day(r, if r.at("pairing.1").int().unwrap_or(1) > 1 { r.at("pairing.2").int().unwrap_or(0) } else { 0 }));
        let first = round.and_then(|r| day(r, 0));
        if let Some((last, first)) = last.zip(first).filter(|(last, first)| *first < last.plus(3)) {
            self.say(Level::Warning, s, path, say!(lang, "\"{word}\" is known on {last}, and it plays from {first} on: the game takes it on the next day, and its first match has to come three days later at the least.",
                "\"{word}\" só se sabe em {last}, e joga a partir de {first}: o jogo o recebe no dia seguinte, e o primeiro jogo dele tem de vir três dias depois, no mínimo.", word = word, last = last, first = first));
        }
    }

    /// How many teams a word of the sides stands for.
    fn side(&mut self, s: &View, k: usize, path: &str, word: &str) -> Option<i64> {
        let lang = self.lang;
        if matches!(word, "/" | ";") {
            return Some(0);
        }
        let (from, which) = word.split_once(':').unwrap_or(("", word));
        let old = matches!(from, "" | "a" | "rank" | "Q" | "R" | "L" | "-1" | "draw" | "campeao" | "vice" | "terceiro")
            || from.trim_start_matches(['g', 'e', 'a', 's']).parse::<u32>().is_ok();
        if let Some(side) = Side::read(word).filter(|_| !old) {
            let clubs = s.clubs().filter(|c| side.of.is_none() && side.list == List::Table && side.nth as i64 > *c);
            match (side.of, side.list) {
                (Some(id), _) => {
                    self.cites(id, path);
                    let first = s.stage(k, "rounds").arr().first().cloned();
                    self.of_another(s, first.as_ref(), path, word, id, &side);
                }
                (None, List::Stage(n) | List::StageBand(n, _) | List::StageGroup(n, _)) if is_made(s.doc, k, &s.season)
                    && [true, false].iter().all(|league| stage_at(s.doc, n as i32, *league).is_none_or(|(item, _)| item >= k || !is_made(s.doc, item, &s.season))) => {
                    self.say(Level::Error, s, path, say!(lang, "\"{word}\" takes teams from stage {stage}, which is not played before this one (the first stage is 0).",
                        "\"{word}\" tira times da fase {stage}, que não é jogada antes desta (a primeira fase é a 0).", word = word, stage = n));
                }
                _ => {}
            }
            let inside = match (side.of, side.list) {
                (None, List::Group(g)) => Some((g as i64, -1)),
                (None, List::StageGroup(n, g)) => Some((g as i64, n as i32)),
                _ => None,
            }.filter(|_| is_made(s.doc, k, &s.season)).map(|(g, n)| (g, groups_inside(s, stage_at(s.doc, n, true).map(|(item, _)| item).filter(|item| n >= 0 || !s.stage(*item, "opponents").is_null()))));
            let clubs = clubs.or(inside.and_then(|(_, table)| table).and_then(|(groups, clubs)| Some(clubs? / groups.max(1))).filter(|n| side.nth as i64 > *n));
            match inside {
                Some((_, None)) => self.say(Level::Error, s, path, say!(lang, "\"{word}\" is of a group inside a table, and that table has none: say them in \"Who meets whom\".",
                    "\"{word}\" é de um grupo de dentro de uma tabela, e essa tabela não tem nenhum: diga quais são em \"Quem enfrenta quem\".", word = word)),
                Some((group, Some((groups, _)))) if group > groups =>
                    self.say(Level::Error, s, path, say!(lang, "\"{word}\" is of group {group}, and there are {n} groups.", "\"{word}\" é do grupo {group}, e há {n} grupos.", word = word, group = group, n = groups)),
                _ => {}
            }
            if let Some(clubs) = clubs {
                self.say(Level::Error, s, path, say!(lang, "\"{word}\" is place {last} of a table with {clubs} clubs.", "\"{word}\" é a posição {last} de uma tabela com {clubs} clubes.",
                    word = word, last = side.nth, clubs = clubs));
            }
            return Some(1);
        }
        let number = |letters: &str| from.strip_prefix(|c| letters.contains(c)).and_then(|n| n.parse::<usize>().ok());
        let place = places(which);
        let count = place.map(|p| p.0);
        // the teams of the table the place is of, when the file says how many
        let mut size = None;
        let teams = match from {
            "" | "a" | "rank" | "Q" | "R" => count,
            "L" | "-1" => {
                size = s.total();
                count
            }
            // "campeao:x@8" holds for a club among the first 8 of the table
            "campeao" | "vice" | "terceiro" => {
                self.cites(which.split_once('@').map(|x| x.0).filter(|id| !id.is_empty()).unwrap_or(which), path);
                Some(1)
            }
            // a whole group of the draw
            "draw" if place.is_some() => return None,
            // the best of the places i, by the campaign in the groups after "@"
            _ if number("s").is_some() => places(which.split('@').next().unwrap_or("")).map(|p| p.0),
            _ if number("a").is_some() => count,
            _ if number("g").is_some() => {
                let group = number("g").unwrap_or(0);
                if let Some(groups) = groups_before(s, k).filter(|_| place.is_some()) {
                    size = group.checked_sub(1).and_then(|g| groups.get(g)).copied();
                    if size.is_none() {
                        self.say(Level::Error, s, path, say!(lang, "\"{word}\" is of group {group}, and there are {n} groups.", "\"{word}\" é do grupo {group}, e há {n} grupos.", word = word, group = group, n = groups.len()));
                    }
                }
                count
            }
            _ if from.parse::<usize>().is_ok() || number("e").is_some() => {
                let stage = from.parse().ok().or(number("e")).unwrap_or(k);
                let Some((at, group)) = cited(s, stage).filter(|c| c.0 < k) else {
                    self.say(Level::Error, s, path, say!(lang, "\"{word}\" takes teams from stage {stage}, which is not played before this one (the first stage is 0).",
                        "\"{word}\" tira times da fase {stage}, que não é jogada antes desta (a primeira fase é a 0).", word = word, stage = stage));
                    return None;
                };
                match which {
                    "v" | "p" => return winners(s, at),
                    "todos" => return None,
                    _ if which.strip_prefix(['v', 'p']).is_some_and(|n| n.parse::<u32>().is_ok()) => Some(1),
                    _ => {
                        let groups = sizes(s, at);
                        // groups that play against each other share one order
                        size = if s.stage(at, "play").str() == Some("cruzamento") { Some(groups.iter().sum()) } else { groups.get(group).copied() };
                        count
                    }
                }
            }
            _ if valid_id(from) && place.is_some() => {
                self.cites(from, path);
                count
            }
            _ => None,
        };
        if teams.is_none() {
            self.say(Level::Error, s, path, say!(lang, "\"{word}\" is not a side the format knows (as \"table:1\", \"stage:0:1\" or \"L:1\").", "\"{word}\" não é um lado que o formato conhece (como \"table:1\", \"stage:0:1\" ou \"L:1\").", word = word));
        }
        if let Some((last, clubs)) = place.map(|p| p.1).zip(size).filter(|(last, clubs)| last > clubs) {
            self.say(Level::Error, s, path, say!(lang, "\"{word}\" is place {last} of a table with {clubs} clubs.", "\"{word}\" é a posição {last} de uma tabela com {clubs} clubes.",
                word = word, last = last, clubs = clubs));
        }
        teams
    }

    // -------------------------------------------------------------------------------------------- up and down

    fn tier(&self, id: &str) -> Option<i64> {
        self.by_key.get(id).and_then(|f| small(f.at("identity.tier")))
    }

    /// Those who go down from a division against those who come up to it, from every league that feeds it, season by season.
    /// Told once for each boundary, in the first of its files that is checked.
    fn bands(&mut self) {
        let lang = self.lang;
        let ids: Vec<&'a str> = self.files.iter().filter(|(key, f)| !key.starts_with("nation:") && self.by_key.get(key).is_some_and(|x| std::ptr::eq(*x, *f))).map(|f| f.0.as_str()).collect();
        let me = self.key;
        for upper in [Some(me), self.above.get(me).copied()].into_iter().flatten() {
            let level: Vec<&str> = ids.iter().copied().filter(|i| *i == upper || (self.tier(i).is_some() && self.tier(i) == self.tier(upper) && self.above.get(i) == self.above.get(upper)
                && self.by_key[*i].at("identity.nation") == self.by_key[upper].at("identity.nation"))).collect();
            let feeders: Vec<&str> = ids.iter().copied().filter(|i| self.above.get(i).is_some_and(|a| level.contains(a))).collect();
            if feeders.is_empty() || level.iter().chain(&feeders).find(|i| (self.check)(i)) != Some(&me) {
                continue;
            }
            let mut higher = vec![upper];
            while let Some(a) = self.above.get(higher[higher.len() - 1]).filter(|a| !higher.contains(a)) {
                higher.push(a);
            }
            let doc = |i: &str| self.by_key[i];
            // those who go up the year before fill the places a change makes, and the kinds of year come round in four
            let years: BTreeSet<i64> = level.iter().chain(&feeders).chain(&higher).flat_map(|i| years(&layers(doc(i)))).flat_map(|y| y - 1..y + 4).chain(FIRST_YEAR..FIRST_YEAR + 4).collect();
            for y in years {
                // (of a season counted by the group, the clubs of them all: one table of eight that becomes two groups of four is as many)
                let clubs = |i: &str, y: i64| {
                    let s = View::of(doc(i), y);
                    s.clubs().unwrap_or(0) * if s.at("table.clubs_per").is_null() { 1 } else { tables(&s).unwrap_or(1) }
                };
                let growth: i64 = level.iter().chain(&higher[1..]).map(|i| clubs(i, y + 1) - clubs(i, y)).sum();
                let Some(down) = level.iter().map(|i| going_down(&View::of(doc(i), y))).sum::<Option<i64>>() else { continue };
                let mut up = BTreeSet::from([0]);
                for f in &feeders {
                    let each = coming_up(&View::of(doc(f), y));
                    up = up.iter().flat_map(|a| each.iter().map(move |b| a + b)).collect();
                }
                if up.is_empty() || up.contains(&(down + growth)) {
                    continue;
                }
                let names = |list: &[&str]| list.iter().map(|i| self.title(i)).collect::<Vec<_>>().join(", ");
                let (at, field) = if level.contains(&me) { (names(&feeders), "relegated") } else { (names(&level), "direct") };
                let path = View::of(self.doc, y).written(&format!("rules.promotion.{field}"));
                let up = up.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(pick(lang, " or ", " ou "));
                let grows = if growth == 0 { String::new() } else { say!(lang, " (places in the division from {y} on: {n:+})", " (vagas na divisão a partir de {y}: {n:+})", n = growth, y = y + 1) };
                let text = if level.contains(&me) {
                    say!(lang, "Down from here: {down}{grows}. Up from {at}: {up}. The numbers have to match.", "Caem daqui: {down}{grows}. Sobem de {at}: {up}. Os números têm de bater.",
                        down = down, up = up, grows = grows, at = at)
                } else {
                    say!(lang, "Up from here: {up}. Down from {at}: {down}{grows}. The numbers have to match.", "Sobem daqui: {up}. Caem de {at}: {down}{grows}. Os números têm de bater.",
                        down = down, up = up, grows = grows, at = at)
                };
                let when = if y == FIRST_YEAR { String::new() } else { say!(lang, "In {y}: ", "Em {y}: ", y = y) };
                self.add(Level::Error, &path, when + &text);
                break;
            }
        }
    }
}

/// The rounds a season takes in the main calendar, with what makes each count: the parts chosen by the date, or the cases of
/// the year's end (the weekday, 0 to 6, or Ireland's two). Empty when the calendar has no list of rounds of its own.
fn round_counts(path: &str, calendar: &Json) -> Vec<(String, i64)> {
    let count = |v: &Json| v.arr().len() as i64;
    if calendar.has("by_stage") && calendar.get("rounds").arr().is_empty() {
        return Vec::new();
    }
    if calendar.has("segments") {
        let mut sums = BTreeSet::from([0]);
        for part in calendar.get("segments").arr() {
            let choice = part.get("choose");
            let options = if choice.is_null() { vec![0] } else { vec![count(choice.get("near")), count(choice.get("far"))] };
            sums = sums.iter().flat_map(|n| options.iter().map(|o| n + o + count(part.get("rounds"))).collect::<Vec<_>>()).collect();
        }
        return sums.into_iter().map(|n| (join(path, "segments"), n)).collect();
    }
    let main = count(calendar.get("rounds"));
    if main == 0 {
        return Vec::new();
    }
    let main = main + count(calendar.get("after_christmas"));
    let cases = calendar.at("christmas.cases");
    if cases.is_null() {
        return vec![(join(path, "rounds"), main)];
    }
    // a case the file does not have is one without rounds
    let names: Vec<String> = if calendar.at("christmas.mode").is_null() { (0..7).map(|n| n.to_string()).collect() } else { cases.members().iter().map(|m| m.0.clone()).collect() };
    names.iter().map(|n| (format!("{path}.christmas.cases.{n}"), main + count(cases.get(n)))).collect()
}

/// The rounds the main table needs: the clubs all against all, or split in groups that play inside, against another group,
/// against all the others or as a table says.
fn main_rounds(s: &View, clubs: i64, legs: i64) -> i64 {
    let opponents = s.at("table.opponents");
    if let Some(table) = Some(opponents).filter(|o| !o.is_null()).and_then(|o| Table::read(o, clubs as usize, s.int("rules.games_per_club").map(|n| n as usize)).ok()) {
        return table.games() as i64;
    }
    let get = |member: &str| s.at(&join("groups", member));
    let count = small(get("count")).unwrap_or(1).max(1);
    let sizes = if ints(get("sizes")).is_empty() { vec![clubs / count; count as usize] } else { ints(get("sizes")) };
    let size = sizes.iter().copied().max().unwrap_or(clubs);
    let play = get("play").str().unwrap_or("");
    let on = |k: &str| get(k).int() == Some(1);
    let against = get("against").arr().iter().map(|row| row.arr().iter().filter_map(|n| small(n).or_else(|| n.str()?.parse::<u8>().ok().map(i64::from))).sum::<i64>()).max();
    let (cross, others) = (on("cross") || play.contains("cruzamento"), on("others"));
    let within = on("within") || play.contains("dentro") || !(cross || others);
    against.unwrap_or_else(|| {
        let inside = sizes.iter().enumerate().map(|(i, n)| rounds_for(*n, get("legs").arr().get(i).and_then(small).unwrap_or(legs))).max().unwrap_or(0);
        (if within { inside } else { 0 }) + (if cross { size * legs } else { 0 }) + (if others { (clubs - size) * legs } else { 0 })
    })
}

/// The league the promoted of each league go to: its league above, or the one that names it below or in a swap, past the ones
/// side by side with it (Italy's C1 A and B are of one tier, one linked below the other). None to a league of another
/// nation, or more than a tier above.
fn leagues_above<'a>(files: &[(String, &'a Json)], by_key: &HashMap<String, &'a Json>) -> HashMap<&'a str, &'a str> {
    let mut linked: HashMap<&'a str, &'a str> = HashMap::new();
    let id = |v: &'a Json| v.str().or(v.get("id").str()).map(|l| l.split(':').next().unwrap_or(l)).filter(|l| by_key.contains_key(*l));
    let all = || files.iter().map(|f| f.1).filter(|f| f.get("id").str().and_then(|i| by_key.get(i)).is_some_and(|x| std::ptr::eq(*x, *f)));
    let swaps = all().flat_map(|f| f.at("turnover.swaps").arr()).filter_map(|s| Some((id(s.at("1"))?, id(s.at("0"))?)));
    let level = |l: &'a Json| if l.arr().is_empty() { core::slice::from_ref(l) } else { l.arr() }.iter().filter_map(id).collect::<Vec<_>>();
    let ladders: Vec<_> = all().flat_map(|f| f.at("turnover.ladder").arr().windows(2)).flat_map(|w| {
        let upper = level(&w[0]).first().copied();
        level(&w[1]).into_iter().filter_map(move |low| Some((low, upper?)))
    }).collect();
    let below = all().filter_map(|f| Some((id(f.at("rules.league_below"))?, id(f)?)));
    let above = all().filter_map(|f| Some((id(f)?, id(f.at("rules.league_above"))?)));
    linked.extend(swaps.chain(below).chain(above).chain(ladders)); // the last one said holds
    let of = |i: &str, member: &str| by_key[i].at(member);
    linked.keys().filter_map(|low| {
        let tier = small(of(low, "identity.tier"));
        let mut up = linked.get(low)?;
        for _ in 0..linked.len() {
            if tier.is_none() || small(of(up, "identity.tier")) != tier {
                break;
            }
            up = linked.get(up)?;
        }
        let next = tier.zip(small(of(up, "identity.tier"))).is_none_or(|(a, b)| a == b + 1);
        (next && of(up, "identity.nation") == of(low, "identity.nation")).then_some((*low, *up))
    }).collect()
}

/// Whether a stage is one of the tables the clubs start the season in, beside the league's own (in this season: one table may become
/// two groups in another).
fn is_group(s: &View, k: usize) -> bool {
    s.stage(k, "type").str() == Some("league") && s.stage(k, "made").bool() != Some(false) && s.stage(k, "phase").int() == Some(0) && s.stage(k, "rounds_from_main").is_null() && !shown_only(s, k)
}

/// What the stages that say it (`decides`) give in a direction: how many clubs, and whether a table of theirs takes the
/// place of the league's own bands. `None` when no stage of the file says what it decides, one says nothing of itself, or
/// one does not say how many.
fn decided(s: &View, what: &str, band: &str) -> Option<(Option<i64>, bool)> {
    // (groups only shown are inside a table, whose places say it)
    let made: Vec<usize> = (0..s.stages()).filter(|k| s.stage(*k, "made").bool() != Some(false) && !shown_only(s, *k) && s.stage(*k, "tie_matches").is_null()).collect();
    let silent = |k: &usize| ["decides", "sides", "pots", "winner"].iter().all(|m| s.stage(*k, m).is_null()) && !is_group(s, *k);
    if made.iter().all(|k| s.stage(*k, "decides").is_null()) || made.iter().any(silent) {
        return None;
    }
    let of = |what: &str| -> Vec<usize> { made.iter().copied().filter(|k| s.stage(*k, "decides").str() == Some(what)).collect() };
    let is_table = |k: usize| s.stage(k, "type").str() == Some("league");
    let in_band = |k: usize| small(s.stage(k, "places").get(band)).or_else(|| s.int(&format!("rules.promotion.{band}")));
    let mut count = None;
    for k in of(what) {
        let n = if is_table(k) { in_band(k).unwrap_or(0) } else { winners(s, k)? }; // each tie has a winner and a loser
        count = Some(count.unwrap_or(0) + n);
    }
    // a final for the title may send its champion up, or both, and a last table for it its first ones
    for up in of("title").into_iter().filter(|_| what == "promotion").filter_map(|k| small(s.stage(k, "places").get(band))) {
        count = Some(count.unwrap_or(0) + up);
    }
    for k in of("places").into_iter().filter(|k| !s.stage(*k, "places").is_null()) {
        // those of its relegation play-off leave with the relegated when no stage of the league decides it: another's does
        let play_down = small(s.stage(k, "places").get("playoff_down")).filter(|_| what == "relegation" && of(what).is_empty()).unwrap_or(0);
        count = Some(count.unwrap_or(0) + in_band(k).unwrap_or(0) + play_down);
    }
    Some((count, of(what).into_iter().any(is_table)))
}

/// How many tables the bands of a league are for; `None` when a format of its own decides who moves.
fn tables(s: &View) -> Option<i64> {
    let split = match s.at("class.modes.format").str() {
        None | Some("two_halves_and_final" | "periods") => 1,
        Some("regional_north_south") => 2,
        _ => return None,
    };
    let groups = (0..s.stages()).filter(|k| is_group(s, *k)).count() as i64;
    if groups > 0 {
        return Some(groups + 1);
    }
    if !s.at("class.modes.sections").is_null() || s.int("groups.count").is_some_and(|c| c > 1) {
        return None;
    }
    if s.at("table.clubs_per").is_null() {
        return Some(split);
    }
    let side_by_side = (0..s.stages()).filter(|k| matches!(s.stage(*k, "role").str(), Some("group" | "section" | "conference"))).count() as i64;
    ["groups", "zones", "sections"].iter().find_map(|k| s.int(&format!("modes_params.regroup.{k}"))).or(Some(side_by_side + 1))
}

/// When each stage of a league is made (`season::phases`) in its first season.
pub fn phases(doc: &Json) -> Vec<Option<i64>> {
    crate::season::phases(doc, &Season { year: FIRST_YEAR as i32, ..Season::default() })
}

/// How many clubs a league sends down in a season, and up: `None`, or no number, when its file does not say it.
pub fn down_and_up(doc: &Json, year: i32) -> (Option<i64>, Vec<i64>) {
    let season = View::of(doc, year.into());
    (going_down(&season), coming_up(&season))
}

/// How many clubs a league sends down, and up, when its own season ends (`turnover.same_year`): one of a relegation play-off that no
/// stage of the league decides goes later, for another league's does.
pub fn when_it_ends(doc: &Json, year: i32) -> (i64, i64) {
    let s = &View::of(doc, year.into());
    let stages = |what: &'static str| (0..s.stages()).filter(move |k| s.stage(*k, "decides").str() == Some(what));
    let later = if stages("relegation").next().is_some() { 0 } else {
        stages("places").filter_map(|k| small(s.stage(k, "places").get("playoff_down"))).sum::<i64>().max(s.int("rules.promotion.playoff_down").unwrap_or(0))
    };
    ((going_down(s).unwrap_or(0) - later).max(0), coming_up(s).first().copied().unwrap_or(0))
}

/// The clubs that leave a league downwards: the relegated and the ones of the relegation play-off, or the losers of its own
/// play-out.
fn going_down(s: &View) -> Option<i64> {
    // (a mode is of the code of the original's competition; the hub sends as many down by the averages as the file says)
    let by_the_code = !s.at("class.modes.relegation").is_null() && !by_data(s.doc.get("id").str().unwrap_or(""), s.doc);
    if by_the_code || s.at("rules.promotion").is_null() {
        return None;
    }
    let own = |band: &str| s.int(&format!("rules.promotion.{band}")).unwrap_or(0);
    // the bands are of each table, and who goes down by the averages is of the whole league
    let by_average = crate::points::averages(|path| s.at(path)).map_or(0, |a| a.down as i64);
    let relegated = |tables: i64| tables * (own("relegated") - by_average).max(0) + by_average;
    let play_offs = |tables: i64| if by_average > 0 && own("relegated") <= by_average { own("playoff_down") } else { tables * own("playoff_down") };
    if let Some((play, by_table)) = decided(s, "relegation", "relegated") {
        let tables = tables(s)?;
        return Some(if by_table { by_average } else { relegated(tables) } + play.unwrap_or_else(|| play_offs(tables)));
    }
    let n = tables(s)?;
    let playout = (0..s.stages()).find(|k| s.stage(*k, "role").str() == Some("relegation_playout"));
    Some(relegated(n) + playout.map_or(Some(play_offs(n)), |k| Some(n * winners(s, k)?))?)
}

/// How many clubs leave a league down and up in its first season; no number for a file that does not say it.
pub fn moves(doc: &Json) -> (Option<i64>, Option<i64>) {
    let s = View::of(doc, FIRST_YEAR);
    (going_down(&s), coming_up(&s).first().copied())
}

/// How many clubs leave a league upwards: the promoted with the winners of the play-off. Two numbers when a knockout does not
/// say whether it is one; none when the file does not say how many go up.
fn coming_up(s: &View) -> Vec<i64> {
    let (Some(tables), false) = (tables(s), s.at("rules.promotion").is_null()) else { return Vec::new() };
    let band = |b: &str| s.int(&format!("rules.promotion.{b}")).unwrap_or(0);
    if let Some((play, by_table)) = decided(s, "promotion", "direct") {
        // the table's own places go up too, unless they only qualify for the stage (rules.bits without 2: the Serie C)
        let replaced = s.int("rules.bits").map_or(by_table, |b| b & 10 == 8 || by_table && b & 2 == 0);
        return vec![if replaced { 0 } else { tables * band("direct") } + play.unwrap_or(0)];
    }
    let (mut play, mut perhaps) = (0, 0);
    for k in (0..s.stages()).filter(|k| s.stage(*k, "tie_matches").is_null()) { // (these are for a place of the table)
        let role = s.stage(k, "role").str();
        // the places of the main table it is for: of clubs already promoted, it is the final for the title
        let places: Vec<i64> = s.stage(k, "sides").arr().iter().filter_map(|x| x.str()?.strip_prefix("L:").or(x.str()?.strip_prefix("-1:"))?.parse().ok()).collect();
        let count = match (s.stage(k, "type").str(), role) {
            (Some("groups"), _) | (_, Some("promotion_group")) => return Vec::new(),
            _ if role == Some("promotion_playoff_group") || s.stage(k, "club_list").str() == Some("play_off_groups") => {
                play += 1;
                continue;
            }
            (Some("playoff"), _) if band("playoff_up") == 0 => continue, // in the calendar only: the rules never ask for it
            (Some("playoff"), _) | (_, Some("promotion_playoff")) => &mut play,
            (Some("knockout"), None) if places.is_empty() => &mut perhaps,
            (Some("knockout"), None) if places.iter().any(|p| *p > band("direct")) => &mut play,
            _ => continue,
        };
        match winners(s, k) {
            Some(n) => *count += n,
            None => return Vec::new(),
        }
    }
    if band("playoff_up") > 0 {
        play = play.max(1); // a play-off without its stages is the original's, of one winner
    }
    let sure = tables * band("direct") + play;
    if perhaps == 0 { vec![sure] } else { vec![sure, sure + perhaps] }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::tests::{folder, CLUBS};
    use crate::json::object;

    fn library() -> Vec<(String, Json)> {
        LIBRARY.iter().map(|f| (f.0.to_string(), Json::parse(f.1).unwrap())).collect()
    }

    fn of(files: &[(String, Json)], check: &dyn Fn(&str) -> bool, db: Option<&Database>, lang: Lang) -> Vec<Finding> {
        validate(&files.iter().map(|f| (f.0.clone(), &f.1)).collect::<Vec<_>>(), check, db, lang)
    }

    /// The original library gives no error: its few warnings are what the original has (dates to spare, 31 April, clubs that
    /// come from a cup that may be turned off), and each one leads to its place, in both languages. Its options all close.
    #[test]
    fn the_original_library() {
        let files = library();
        let found = of(&files, &|_| true, None, Lang::En);
        let warned = |options: bool| found.iter().filter(|f| f.path.starts_with("presets.") == options).map(|f| f.file.as_str()).collect::<Vec<_>>();
        assert_eq!(warned(false), ["eng_fa_cup", "gre_cup", "gre_second", "ire_first", "ire_first", "ire_prm", "jap_j2", "rus_first", "wel_prm_cup"], "{found:#?}");
        assert_eq!(warned(true), [""; 0], "{found:#?}");
        assert!(found.iter().all(|f| f.level == Level::Warning && !files.iter().find(|x| x.0 == f.file).unwrap().1.at(&f.path).is_null()));
        let same = of(&files, &|_| true, None, Lang::Pt);
        assert!(found.iter().zip(&same).all(|(a, b)| a.path == b.path && a.message != b.message) && found.len() == same.len());
    }

    /// What a file of the library with these members changed (JSON text, empty to take it out) says more than before.
    fn with(files: &[(String, Json)], key: &str, changes: &[(&str, &str)], db: Option<&Database>) -> Vec<(Level, String, String)> {
        let mut files = files.to_vec();
        let before = of(&files, &|k| k == key, db, Lang::En);
        let doc = &mut files.iter_mut().find(|f| f.0 == key).unwrap().1;
        for (path, value) in changes {
            let done = if value.is_empty() { doc.remove(path) } else { doc.set(path, Json::parse(value).unwrap()) };
            assert!(done, "{key} {path}");
        }
        of(&files, &|k| k == key, db, Lang::En).into_iter().filter(|f| !before.contains(f)).map(|f| (f.level, f.path, f.message)).collect()
    }

    /// One mistake for each check: (file, members changed, level, where, what is said).
    #[test]
    fn mistakes() {
        use Level::*;
        type Mistake<'a> = (&'a str, &'a [(&'a str, &'a str)], Level, &'a str, &'a str);
        let mistakes: &[Mistake] = &[
            ("eng_prm", &[("format", r#""x""#)], Error, "", "not a file of the competition hub"),
            ("eng_prm", &[("version", "1")], Error, "", "has to be converted to version 2"),
            ("eng_prm", &[("kind", r#""league""#)], Error, "kind", "\"league\" is not a kind of file"),
            ("eng_prm", &[("id", r#""Eng Prm""#)], Error, "id", "is not an id"),
            ("eng_prm", &[("id", r#""eng_prem""#)], Error, "id", "\"eng_prm\" by its name and \"eng_prem\" by its id"),
            // values and members
            ("eng_prm", &[("rules.bench", "13")], Error, "rules.bench", "must be between 0 and 9."),
            ("eng_prm", &[("rules.bench", r#""five""#)], Error, "rules.bench", "not in the form this field takes"),
            ("eng_prm", &[("calendar.rounds.2.date", r#""31/09""#)], Error, "calendar.rounds.2.date", "Calendar > Rounds > 3 > Date: invalid date \"31/09\"."),
            ("eng_prm", &[("calendar.rounds.2.weekday", r#""sad""#)], Error, "calendar.rounds.2.weekday", "unknown word \"sad\". Did you mean \"sat\"?"),
            ("eng_prm", &[("class.modes", r#"{"turnover": "pyramid_chian"}"#)], Error, "class.modes.turnover", "Did you mean \"pyramid_chain\"?"),
            ("eng_prm", &[("class.modes", r#"{"turnovr": "pairs"}"#)], Error, "class.modes.turnovr", "The game has no mode \"turnovr\". Did you mean \"turnover\"?"),
            ("eng_prm", &[("calendr", "{}")], Warning, "calendr", "no member \"calendr\" here: the game does not read it. Did you mean \"calendar\"?"),
            ("eng_prm", &[("rules.promotion.relegatd", "3")], Warning, "rules.promotion.relegatd", "here (Rules > Promotion and relegation): the game does not read it. Did you mean \"relegated\"?"),
            ("eng_prm", &[("rules.club_type", "3")], Warning, "rules.club_type", "3 is not one of the known values (1 = Clubs of one nation"),
            ("eng_prm", &[("table.clubs", r#"{"2001": 20, "othr": 22}"#)], Warning, "table.clubs.othr", "no member \"othr\" here (Clubs and money > Clubs): the game does not read it. Did you mean \"other\"?"),
            ("eng_prm", &[("new_competition", r#"{"name": "English Premier Division", "abbreviation": "PREM"}"#)], Warning, "new_competition.abbreviation", "has 4 letters and the game keeps 3"),
            ("eng_prm", &[("variants", r#"[{"rules": {"bench": 7}}]"#)], Error, "variants.0", "does not say when it holds"),
            ("eng_prm", &[("variants", r#"[{"from": 2010, "until": 2005, "rules": {"points_win": 2}}]"#)], Error, "variants.0.until", "ends in 2005, before it starts (2010): it never holds."),
            ("eng_first", &[("stages.0.variants", r#"[{"from": 2010, "until": 2005, "bench": 5}]"#)], Error, "stages.0.variants.0.until", "it never holds"),
            ("eng_prm", &[("optional", "true")], Error, "optional", "May be turned off: in a competition of the original game this does not change"),
            ("eng_cc_cup", &[("needs", r#"["eng_prm"]"#)], Error, "needs", "Depends on: in a competition of the original game this does not change, because the rest of the game rests on it. Take it out of the file. It holds with"),
            ("eng_prm", &[("class.type", "null")], Error, "class.type", "The file has to say: Type and modes > Type."),
            // what one file cites of another
            ("eng_first", &[("rules.league_above", r#""eng_prn""#)], Error, "rules.league_above", "no file of the competition \"eng_prn\", cited in Rules > League above. Did you mean \"eng_prm\"?"),
            ("eng_first", &[("rules.league_below", r#""eng_first""#)], Error, "rules.league_below", "a ladder cannot go round"),
            ("eng_first", &[("rules.league_above", r#""eng_*""#)], Error, "rules.league_above", "no file of the competition \"eng_*\", cited in Rules > League above."),
            ("nation:eng", &[("presets.0", r#"{"label": "x", "name": "x", "targets": ["eng_*", "!eng_conf"], "patch": {"rules": {"legs": 4}}}"#)], Warning, "presets.0", "With the option \"x\" the counts do not close: There are 46 rounds, and 24 clubs (legs: 4)"),
            ("eng_first", &[("identity.nation", r#""engl""#)], Error, "identity.nation", "no file of the nation \"engl\". Did you mean \"eng\"?"),
            ("eng_first", &[("identity.roles", r#"["nation.top_league"]"#)], Error, "identity.roles.0", "\"Top league of the nation\" is already English Premier Division (eng_prm)"),
            ("eng_charity", &[("entrants.0", r#"{"from": "eng_thrid", "count": 4}"#)], Error, "entrants.0.from", "Did you mean \"eng_third\"?"),
            ("eng_fa_cup", &[("entrants", r#"[{"form": "eng_prm", "count": 4}, {"from": "eng_prm", "cuont": 4}]"#)], Warning, "entrants.0.form", "Did you mean \"from\"?"),
            ("eng_fa_cup", &[("entrants", r#"[{"form": "eng_prm", "count": 4}, {"from": "eng_prm", "cuont": 4}]"#)], Warning, "entrants.1.cuont", "Did you mean \"count\"?"),
            ("eng_charity", &[("entrants.0", r#"{"from": "eng_prm", "positions": [25]}"#)], Error, "entrants.0.positions", "English Premier Division has 20 clubs: there is no place 25."),
            ("eng_charity", &[("entrants.0", r#"{"from": "eng_prm", "positions": "18..21"}"#)], Error, "entrants.0.positions", "there is no place 21."),
            ("eng_charity", &[("entrants.0", r#"{"from": "eng_prm", "positions": [0]}"#)], Error, "entrants.0.positions", "Entrants > 1 > Places: the places count from 1"),
            ("eng_charity", &[("entrants.0", r#"{"from": "eng_prm", "positions": -3}"#)], Error, "entrants.0.positions", "the places count from 1"),
            ("eng_charity", &[("entrants.0", r#"{"from": "eng_prm", "positions": "9..3"}"#)], Error, "entrants.0.positions", "a range goes from the first to the last"),
            ("eng_charity", &[("entrants.0", r#"{"from": "eng_prm", "positions": [1, 2, 1]}"#)], Error, "entrants.0.positions", "each one is there once"),
            ("eng_charity", &[("entrants.0", r#"{"from": ""}"#)], Error, "entrants.0.from", "There is no file of the competition \"\", cited in Entrants > 1 > From."),
            ("eng_charity", &[("entrants.0", r#"{"from": "@378"}"#)], Error, "entrants.0.from", "There is no file of the competition \"@378\", cited in Entrants > 1 > From."),
            ("eng_charity", &[("entrants.0", "{}")], Error, "entrants.0", "does not say where the clubs come from"),
            ("eng_charity", &[("entrants.0", r#"{"form": "eng_prm", "count": 2}"#)], Error, "entrants.0", "does not say where the clubs come from"),
            ("eng_charity", &[("entrants.0", r#"{"count": 2, "round": 1}"#)], Error, "entrants.0", "does not say where the clubs come from"),
            ("eng_charity", &[("entrants.0", r#"{"from": "eng_charity"}"#)], Error, "entrants.0.from", "takes its clubs from itself"),
            ("eng_charity", &[("entrants.0", r#"{"clubs": ["Chelsea", {"name": "chelsea"}]}"#)], Warning, "entrants.0.clubs.1", "\"chelsea\" is in this list twice."),
            ("eng_prm", &[("constructor.discipline", r#""owm""#)], Error, "constructor.discipline", "has no disciplinary body \"owm\""),
            ("eng_prm", &[("variants", r#"[{"from": 2002, "constructor": {"discipline": "own"}}]"#)], Warning, "variants.0.constructor.discipline", "the game does not take \"own\" here"),
            ("kor_fa_cup", &[("engine", r#""data""#), ("stages.0.rounds.1.regions", r#"{"latitude": 4, "longitude": 3}"#)], Error, "stages.0.rounds.1.regions", "Round 2 is drawn in 12 regions, and it has 8 ties"),
            ("kor_fa_cup", &[("engine", r#""data""#), ("stages.0.rounds.1.regions", r#"{"latitude": [5, 4]}"#)], Error, "stages.0.rounds.1.regions", "The regions of round 2 have 9 ties, and it has 8."),
        ("eng_cc_cup", &[("stages.0.rounds.0.regions", r#"{"latitude": 4}"#)], Warning, "stages.0.rounds.0.regions", "It goes in with \"engine\": \"data\""),
            ("eng_cc_cup", &[("stages.0.rounds.5.wipe_bookings", "true")], Warning, "stages.0.rounds.5.wipe_bookings", "It goes in with \"engine\": \"data\""),
            ("eng_first", &[("stages.0.wipe_bookings", "true")], Warning, "stages.0.wipe_bookings", "It goes in with \"engine\": \"data\""),
            ("eng_first", &[("engine", r#""data""#), ("stages.0.rounds.1.wipe_bookings", "1")], Error, "stages.0.rounds.1.wipe_bookings", "not in the form this field takes"),
            ("eng_first", &[("engine", r#""data""#), ("stages.0.bookings", r#"{"bans": [{"at": 3, "matches": 1}], "then": {"from": 2, "every": 2, "matches": 1}}"#)], Error, "stages.0.bookings", "do not hold together with the rule of the disciplinary body"),
            ("eng_first", &[("engine", r#""data""#), ("stages.0.rounds.0.regions", r#"{"latitude": 2}"#)], Error, "stages.0.rounds.0.regions", "nobody draws it"),
            ("nir_lge_cup", &[("engine", r#""data""#), ("stages.1.rounds.0.prizes", "[0, -1, 1000]")], Warning, "stages.1.prize_fund", "are a share (-1) of its fund, and it has none"),
            ("eng_third", &[("engine", r#""data""#), ("entrants", r#"[{"if": {"not": {"plays": "eng_conf"}}, "clubs": ["Bury"]}]"#)], Warning, "entrants.0.if", "before the career has any competition"),
            ("nation:eng", &[("transfers.windows", r#"[{"open": "01/07", "close": "31/08"}, {"open": "01/01"}]"#)], Error, "transfers.windows.1", "is missing: the game takes all the windows of the nation or none."),
            ("nation:eng", &[("competition_count.count", "3")], Warning, "competition_count.count", "the game does not read this of a nation"),
            ("nation:eng", &[("roles.main_cup", r#""eng_fa_cupp""#)], Error, "roles.main_cup", "Did you mean \"eng_fa_cup\"?"),
            ("nation:eng", &[("banned_dates", r#"[{"date": "32/12"}]"#)], Error, "banned_dates.0.date", "invalid date \"32/12\""),
            // the rounds
            ("sco_second", &[("rules.legs", "3")], Warning, "calendar.rounds", "There are 36 rounds, and 10 clubs (legs: 3) need 27: the ones to spare"),
            ("eng_prm", &[("table.clubs", "22")], Error, "calendar.rounds", "There are 38 rounds, and 22 clubs (legs: 2) need 42: the last matches have no date."),
            ("arg_prm", &[("table.clubs", "22")], Warning, "stages.0.rounds", "Stage 1 has 19 rounds, and 22 clubs need 21 for one round robin: it is not played"),
            ("eng_prm", &[("table.clubs", r#"{"2001": 22, "other": 20}"#)], Error, "calendar.rounds", "There are 38 rounds, and 22 clubs"),
            ("eng_prm", &[("table.clubs", r#"{"2002": 22, "other": 20}"#)], Error, "calendar.rounds", "In 2002: There are 38 rounds, and 22 clubs"),
            ("eng_prm", &[("table.clubs", r#"{"2002": 20, "other": 22}"#)], Error, "calendar.rounds", "There are 38 rounds, and 22 clubs"),
            ("eng_prm", &[("calendar.christmas.cases.3", "")], Error, "calendar.christmas.cases.3", "rounds, and 20 clubs (legs: 2) need 38"),
            ("eng_prm", &[("calendar.christmas.cases.padrao", "[]")], Warning, "calendar.christmas.cases.padrao", "no member \"padrao\" here"),
            ("eng_prm", &[("calendar.rounds.4.slot", "")], Error, "calendar.rounds.4", "Calendar > Rounds > 5 > Time is missing: the game needs it in every round of the list."),
            ("nor_first", &[("calendar.segments.0.rounds.0", "")], Error, "calendar.segments", "There are 29 rounds, and 16 clubs (legs: 2) need 30"),
            ("fra_first", &[("table.clubs", "22")], Error, "calendar.rounds", "In 2002: There are 38 rounds, and 22 clubs (legs: 2) need 42"),
            ("fra_first", &[("variants.0.table.clubs", "20")], Error, "variants.0.calendar.rounds", "There are 34 rounds, and 20 clubs (legs: 2) need 38"),
            ("ger_cup", &[("variants.0.stages.0.rounds.0.teams", "[64, 31, 64, 0]")], Error, "variants.0.stages.0.rounds.0.teams.1", "Ties of round 1: its 64 teams make 32, not 31."),
            ("ger_cup", &[("stages.0.rounds.0.teams", "[64, 31, 64, 0]")], Error, "stages.0.rounds.0.teams.1", "Ties of round 1: its 64 teams make 32, not 31."),
            ("eng_prm", &[("variants", r#"[{"until": 2003, "table": {"clubs": 22}}]"#)], Error, "calendar.rounds", "There are 38 rounds, and 22 clubs"),
            ("eng_prm", &[("variants", r#"[{"until": 2000}, {"when": "even_year", "from": 2003, "table": {"clubs": 22}}]"#)], Error, "calendar.rounds", "In 2004: There are 38 rounds, and 22 clubs"),
            ("eng_prm", &[("variants", r#"[{"when": "nation_at_finals", "rules": {"legs": 3}}]"#)], Error, "calendar.rounds", "Years the national team is in the finals: There are 38 rounds"),
            ("ire_first", &[("by_club_count.9.rules.legs", "5")], Error, "calendar.rounds", "With 9 clubs: There are 36 rounds, and 9 clubs (legs: 5) need 45"),
            // groups, knockouts and sides
            ("eng_prm", &[("groups", r#"{"count": 3}"#)], Error, "groups.count", "20 clubs do not make 3 equal groups"),
            ("eng_prm", &[("groups", r#"{"count": 2, "sizes": [10, 9]}"#)], Error, "groups.sizes", "adds up to 19 clubs, and the competition has 20"),
            ("eng_prm", &[("groups", r#"{"count": 2, "sizes": [5, 5, 10]}"#)], Error, "groups.sizes", "there are 2 groups, not 3."),
            ("eng_prm", &[("groups", r#"{"count": 2}"#)], Warning, "calendar.rounds", "There are 38 rounds, and 20 clubs (legs: 2) need 18"),
            ("eng_prm", &[("rules.promotion.relegated", "21")], Error, "rules.promotion", "are 21, and the table has 20 clubs"),
            ("eng_first", &[("stages.0.rounds.0.match", "")], Error, "stages.0.rounds.0", "Rounds > 1 > Match > Date is missing: the game needs it in every round of the list."),
            ("eng_first", &[("stages.0.rounds.0.teams", "[4, 1, 4, 0]")], Error, "stages.0.rounds.0.teams.1", "Ties of round 1: its 4 teams make 2, not 1."),
            ("eng_first", &[("stages.0.rounds.1.teams", "[4, 2, 0, 0]")], Error, "stages.0.rounds.1.teams.0", "Teams of round 2: 2 from the round before and 0 that enter in it make 2, not 4."),
            ("bra_cup", &[("stages.0.rounds.2.teams", "[23, 11, 6, 61]")], Error, "stages.0.rounds.2.teams.0", "Round 3 has an odd number of teams, 23, and clubs that enter in it"),
            ("eng_first", &[("stages.0.rounds.1.teams", "[4, 2, 2, 0]")], Error, "stages.0.rounds.1.teams.3", "start at place 0 of the entry list, and 4 entered before it"),
            ("eng_charity", &[("table.clubs", "4")], Error, "stages.0.rounds", "The rounds take 2 teams, and the cup has 4."),
            ("eng_first", &[("stages.0.sides", r#"["L:3", "L:6"]"#)], Error, "stages.0.sides", "Teams named by stage 1: 2. Its rounds take 4."),
            ("eng_first", &[("stages.0.sides", r#"["L:3", "L:6", "L:4", "L:25"]"#)], Error, "stages.0.sides.3", "\"L:25\" is place 25 of a table with 24 clubs."),
            ("eng_first", &[("stages.0.sides", r#"["L:3", "L:6", "L:4", "-1:25"]"#)], Error, "stages.0.sides.3", "\"-1:25\" is place 25 of a table with 24 clubs."),
            ("eng_first", &[("stages.0.sides", r#"["L:3", "L:6", "L:4", "0:v"]"#)], Error, "stages.0.sides.3", "takes teams from stage 0, which is not played before this one"),
            ("jap_j1", &[("variants", r#"[{"from": 2003, "stages": {"0": {"made": false}}}]"#)], Error, "stages.2.sides.0", "In 2003: \"stage:0:1\" takes teams from stage 0, which is not played before this one"),
            ("eng_first", &[("stages.0.sides", r#"["L:3", "L:6", "L:4", "g1:4,"]"#)], Error, "stages.0.sides.3", "\"g1:4,\" is not a side the format knows"),
            ("eng_first", &[("stages.0.sides", r#"["L:3", "L:6", "L:4", "campeao:eng_fa_cp"]"#)], Error, "stages.0.sides.3", "Did you mean \"eng_fa_cup\"?"),
            ("eng_first", &[("stages.0.sides", r#"["L:3", "L:6", "campeao:eng_fa_cup@8", "campeao:@435"]"#)], Error, "stages.0.sides.3", "no file of the competition \"@435\""),
            ("hol_cup", &[("stages.0.qualify", "3")], Error, "stages.0.qualify", "Teams that go through from stage 1: 60. The stage after it takes 46."),
            // up and down
            ("eng_prm", &[("rules.promotion.relegated", "4")], Error, "rules.promotion.relegated", "Down from here: 4. Up from English First Division: 3. The numbers have to match."),
            ("eng_third", &[("rules.promotion.relegated", "2")], Error, "rules.promotion.relegated", "Down from here: 2. Up from English Conference: 1."),
            ("eng_prm", &[("variants", r#"[{"when": "even_year", "rules": {"promotion": {"relegated": 5}}}]"#)], Error, "variants.0.rules.promotion.relegated", "In 2002: Down from here: 5. Up from English First Division: 3."),
            ("eng_prm", &[("variants", r#"[{"when": "world_cup_year", "from": 2004, "rules": {"promotion": {"relegated": 5}}}]"#)], Error, "variants.0.rules.promotion.relegated", "In 2006: Down from here: 5."),
            ("bra_nat_first", &[("rules.promotion.relegated", "5")], Error, "rules.promotion.relegated", "Down from here: 5. Up from"),
            ("bel_first", &[("rules.promotion.relegated", "3")], Error, "rules.promotion.relegated", "Up from Belgian Second Division: 2."),
            ("ger_second", &[("rules.promotion.relegated", "3")], Error, "rules.promotion.relegated", "Down from here: 3. Up from"),
            ("ita_ser_c1a", &[("rules.promotion.relegated", "2")], Error, "rules.promotion.relegated", "Down from here: 7. Up from"),
            ("fra_second", &[("variants.0.rules.promotion.relegated", "4")], Error, "variants.0.rules.promotion.relegated", "Down from here: 4"),
            ("fra_first", &[("table.clubs", "21")], Error, "variants.0.rules.promotion.relegated", "Down from here: 2. Up from French Second Division: 4."),
            ("eng_first", &[("rules.promotion.direct", "3")], Error, "rules.promotion.direct", "Up from here: 4. Down from English Premier Division: 3."),
            // what the engine has no room for or leaves out
            ("eng_prm", &[("rules.promotion.relegated", "24")], Error, "rules.promotion.relegated", "Relegated: the game has no room for 24."),
            ("eng_prm", &[("rules.tiebreaks", r#"["goal_difference", "fair_play", "wins", "goals_for", "away_goals"]"#)], Warning, "rules.tiebreaks.1", "does not have the tie-break \"Fair play\": it goes on to the next."),
            ("eng_prm", &[("rules.tiebreaks", r#"["goal_difference", "wins", "goals_for", "away_goals", "head_to_head"]"#)], Warning, "rules.tiebreaks.4", "takes up to four tie-breaks: this one"),
            ("eng_first", &[("stages.0.points_win", r#""parent""#)], Warning, "stages.0.points_win", "Points for a win: the game does not take \"parent\" here and keeps its own."),
            ("eng_prm", &[("class.modes", r#"{"turnover": "pairs"}"#)], Warning, "class.modes.turnover", "the competition's own code decides this, and the change does not go into the game."),
            ("eng_prm", &[("rules.legs", "1")], Warning, "rules.legs", "It goes in with \"engine\": \"data\""),
            // what the hub plays
            ("eng_prm", &[("engine", r#""data""#)], Warning, "engine", "are played by the hub too, each as its file says: English First Division, "),
            ("bra_nat_first", &[("engine", r#""data""#), ("turnover.state_exchange", "null")], Warning, "engine", "The clubs of Brazilian Cup come with"),
            ("den_prm", &[("engine", r#""data""#), ("table.clubs", "10")], Warning, "engine", "the hub plays these cups of the country too, each as its file says: Danish Cup."),
            ("eng_prm", &[("engine", r#""data""#), ("table.clubs", "22")], Warning, "engine", "each as its file says: English Charity Shield, English FA Trophy, English League Cup."),
            ("aus_nsl", &[("engine", r#""data""#), ("rules.bench", "6")], Error, "calendar.rounds", "There are 24 rounds, and 13 clubs (legs: 3) need 39"),
            ("fifa_olympics", &[("engine", r#""data""#)], Warning, "engine", "Nobody plays a competition of this type"),
            ("eng_prm", &[("dates", r#"{"start": "18/08", "end": "01/07"}"#)], Warning, "dates.end", "goes on to 01/07, and the season of its nation turns on 20/06"),
            ("eng_prm", &[("calendar.after_christmas.15.date", r#""25/06""#), ("calendar.after_christmas.15.weekday", "null")], Error, "calendar.after_christmas", "goes on to 25/06, and the season of its nation turns on 20/06"),
            ("eng_prm", &[("new_competition", r#"{"name": "English Championship: the very first division of the country"}"#)], Warning, "new_competition.name", "letters and the game keeps 50: the rest is cut."),
            ("eng_prm", &[("new_competition", r#"{"name": "Who wins?"}"#)], Warning, "new_competition.name", "The name has \"?\""),
            ("eng_prm", &[("new_competition", r#"{"name": "Liga", "short_name": "Čech"}"#)], Warning, "new_competition.short_name", "The game has no letter \"Č\""),
            ("eng_prm", &[("new_competition", r#"{"name": {"en": "Top Flight", "pt": "Čech"}, "gender": "f"}"#)], Warning, "new_competition.name", "The game has no letter \"Č\""),
            ("aus_nsl", &[("stages.0.labels", r#"{"stage": "Finals", "groups": ["A", {"pt": "Grupo Ž", "en": "Group Z"}]}"#)], Warning, "stages.0.labels.groups.1", "The game has no letter \"Ž\""),
            ("bra_nat_third", &[("table.labels", r#"{"stage": {"pt": "Fase de grupos", "en": "Groups Š"}, "groups": ["A"]}"#)], Warning, "table.labels.stage", "The game has no letter \"Š\""),
            ("nation:bra", &[("lower_divisions_name", r#""Ligas Š""#)], Warning, "lower_divisions_name", "The game has no letter \"Š\""),
            ("eng_prm", &[("constructor.discipline", r#""primera""#)], Error, "constructor.discipline", "has no disciplinary body \"primera\""),
            ("uefa_champions_league", &[("entrants.1.by_nation", r#"[{"nation": "eng", "groups": 15}, {"nation": "Spain", "groups": 2}]"#)], Error, "entrants.1.by_nation", "add up to 17 in \"groups\", and the cup has 16"),
            ("uefa_champions_league", &[("entrants.1.by_nation", r#"[{"nation": "eng", "groups": 1, "places": 2}]"#)], Warning, "entrants.1.by_nation.0.places", "this cup does not have it. It has: groups, "),
            ("conmebol_libertadores", &[("entrants.2.by_nation.nations.0.places", "5")], Error, "entrants.2.by_nation.nations", "add up to 32 in \"places\", and the cup has 31"),
            ("conmebol_libertadores", &[("entrants.2.by_nation", r#"[{"nation": "bra", "places": 6}]"#)], Error, "entrants.2.by_nation", "add up to 33 in \"places\""),
            ("eng_cc_cup", &[("deal", r#"[{"entries": [1, 8], "shuffel": true}]"#)], Warning, "deal.0.shuffel", "Did you mean \"shuffle\"?"),
            ("eng_fa_cup", &[("rules.points_win", "2")], Warning, "rules.points_win", "the competition's own code decides this, and the change does not go into the game."),
            ("conmebol_libertadores", &[("rules.points_win", "2")], Warning, "rules.points_win", "the game reads this in the stages that are tables: write it in \"stages.0.points_win\"."),
            ("uefa_champions_league", &[("variants", r#"[{"from": 2002, "rules": {"tiebreaks": ["wins"]}}]"#)], Warning, "variants.0.rules.tiebreaks", "write it in \"stages.1.tiebreaks\"."),
            ("eng_prm", &[("presets", r#"[{"label": "Bigger", "name": "bigger", "patch": {"table": {"clubs": 22}}}]"#)], Warning, "presets.0", "With the option \"Bigger\" the counts do not close: There are 38 rounds, and 22 clubs"),
            ("eng_prm", &[("variants", r#"[{"when": "world_cup_year", "table": {"clubs": 20}}, {"when": "nation_at_finals", "from": 2002}]"#)], Warning, "variants.1.when", "does not answer \"Years the national team is in the finals\" in this competition"),
            ("eng_first", &[("variants", r#"[{"from": 2002, "stages": [{}, {"bench": 7}]}]"#)], Warning, "variants.0.stages.1", "The competition has 1 stages, and this is a change of another one"),
            ("eng_fa_cup", &[("stages.0.rounds.8.bits", "[0, 0, 0]")], Warning, "stages.0.rounds.8.bits.1", "when the last match of a tie is drawn nobody goes through"),
            ("kor_fa_cup", &[("stages.0.rounds.3.name", "140")], Warning, "stages.0.rounds.3", "is the last round of the list, after the final"),
            ("kor_fa_cup", &[("stages.0.rounds.1.draw", r#"{"date": "10/12", "year": 1, "weekday": null}"#)], Warning, "stages.0.rounds.1.draw", "drawn after the day of its matches"),
            ("eng_prm", &[("calendar.rounds.3.tv", r#"[{"weekday": "sun", "slot": "evening"}]"#)], Error, "calendar.rounds.3", "the whole list stays out (2001: round 4: \"matches\" is missing (from 0 to 4))."),
            ("eng_prm", &[("calendar.rounds.17.date", r#""24/11""#)], Error, "calendar", "no year-end case "),
            ("eng_first", &[("stages.0.rounds.1.match_days", r#"[{"slot": 0, "venue": 0}]"#)], Error, "stages.0.rounds.1", "(2001: round 2: a match with a day of its own without \"weekday\")"),
            ("eng_charity", &[("table.prize_fund", "-1")], Error, "table.prize_fund", "Prize fund"),
        ];
        let files = library();
        let mut missed = String::new();
        for (key, changes, level, path, text) in mistakes {
            let found = with(&files, key, changes, None);
            if found.iter().filter(|f| f.0 == *level && f.1 == *path && f.2.contains(text)).count() != 1 {
                missed += &format!("{key} {changes:?}\n{found:#?}\n");
            }
        }
        assert!(missed.is_empty(), "{missed}");
        // cards of its own, the last edition of itself, the places inside another source and the order of last season are nothing to tell
        for (key, path, value) in [("eng_prm", "constructor.discipline", r#""own""#), ("eng_prm", "table.order", r#""last_season""#), ("eng_charity", "entrants.0", r#"{"from": "eng_charity", "runner_up": true}"#),
            ("eng_charity", "entrants.0", r#"{"from": "eng_prm", "winner": true, "if_same_club": {"from": "eng_prm", "last_season": true, "places": ["eng_prm:2"]}, "if": {"from": "eng_prm", "section": "none"}}"#)] {
            let found = with(&files, key, &[("engine", r#""data""#), (path, value)], None);
            assert!(!found.iter().any(|f| f.1.starts_with(path)), "{path}: {found:#?}");
        }
        // a stage with a fund of its own shares it, and the one of the cup is of the knockout it begins with
        let fund = |key: &str, changes: &[(&str, &str)]| with(&files, key, changes, None).iter().any(|f| f.1.ends_with("prize_fund"));
        let share = [("engine", r#""data""#), ("stages.1.rounds.0.prizes", "[0, -1, 1000]"), ("stages.1.prize_fund", "50000")];
        assert_eq!((fund("nir_lge_cup", &share), fund("nir_lge_cup", &share[..1]), fund("eng_charity", &[share[0], ("stages.0.rounds.0.prizes", "[0, -1, 1]")])), (false, false, false));
        // what a competition is not held without is its file's to say when the hub plays it from the file, its role in the country with it
        let alone = [("engine", r#""data""#), ("needs", "[]")];
        let role = |changes: &[(&str, &str)]| {
            let mut files = files.clone();
            let cup = &mut files.iter_mut().find(|f| f.0 == "bra_champ_cup").unwrap().1;
            changes.iter().for_each(|(path, value)| assert!(cup.set(path, Json::parse(value).unwrap())));
            cup.set("identity.roles", Json::parse(r#"["nation.main_cup"]"#).unwrap());
            files.push(("off".to_string(), object([("format", "cm0102-central".into()), ("version", 2i64.into()), ("kind", "pack".into()), ("id", "off".into()), ("inactive", vec![Json::from("bra_reg_rio")].into())])));
            of(&files, &|k| k == "bra_champ_cup", None, Lang::En).into_iter().filter(|f| f.path == "needs" || f.path.starts_with("identity.roles")).map(|f| f.path).collect::<Vec<_>>()
        };
        assert_eq!((role(&[]), role(&alone[..1]), role(&alone)), (vec![], vec![], vec!["identity.roles.0".to_string()]));
        // a stadium by its name answers for the ground of the round
        let named = [("stages.0.rounds.0.home", ""), ("stages.0.rounds.0.venue", r#"{"stadium": "Wembley"}"#)];
        let ground = |changes: &[(&str, &str)]| with(&files, "eng_charity", changes, None).iter().any(|f| f.2.contains("Ground is missing"));
        assert_eq!((ground(&named), ground(&named[..1])), (false, true));
        // one to be made, in a competition between countries: in the country the file says
        let abroad = |venue: &str| with(&files, "uefa_super_cup", &[("stages.0.rounds.0.venue", venue)], None).iter().any(|f| f.1 == "stages.0.rounds.0.venue" && f.0 == Warning);
        assert_eq!((abroad(r#"{"stadium": "X", "town": "Munich"}"#), abroad(r#"{"stadium": "X", "town": "Munich", "nation": "ger"}"#), abroad(r#"{"stadium": "X"}"#)), (true, false, false));
        // of two files with one id the first is in force, and the second is not looked into
        let mut files = files;
        files.push(("eng_first".to_string(), object([("format", "cm0102-central".into()), ("version", 2i64.into()), ("kind", "competition".into()), ("id", "eng_first".into()), ("x", 1i64.into())])));
        let found = of(&files, &|k| k == "eng_first", None, Lang::En);
        assert_eq!(found.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), ["id"], "{found:#?}");
        // the ones that cite a file the game does not take have the game's own of it
        let mut files = library();
        files.iter_mut().find(|f| f.0 == "eng_prm").unwrap().1.set("version", 1i64);
        let found = of(&files, &|_| true, None, Lang::En);
        assert_eq!(found.iter().filter(|f| f.level == Error).map(|f| f.file.as_str()).collect::<Vec<_>>(), ["eng_prm"], "{found:#?}");
    }

    /// What the members of the rules by data take, and a club in the lists of two divisions.
    #[test]
    fn what_the_hub_plays() {
        let mut files = library();
        let set = |files: &mut Vec<(String, Json)>, key: &str, path: &str, v: &str| assert!(files.iter_mut().find(|f| f.0 == key).unwrap().1.set(path, Json::parse(v).unwrap()), "{path}");
        for (key, path, v) in [
            ("gre_cup", "deal", r#"[{"entries": [1, 16], "sort": "reputation"}, {"shuffle_each": 8}, {"pots": 4}, {"sort": "latitude"}, {"shuffle": true}]"#),
            ("gre_cup", "dates", r#"{"setup": "01/08"}"#),
            ("jap_j1", "records", r#"{"qualified": [20, 130, 20], "knocked_out": false}"#), ("jap_j1", "modes_params.progress_codes.current", r#"{"2": 1}"#),
            ("jap_j2", "rules.points_extra_time", "2"),
            ("uefa_cup", "entrants.1.by_nation", r#"[{"nation": "sco", "first_round": 1, "qualifying": 2, "from": [{"from": "sco_prm", "positions": "1..4"}]}, {"nation": "Malta", "from": [{"clubs": ["Valletta FC"]}]}]"#),
            ("conmebol_libertadores", "entrants.2.by_nation", r#"[{"nation": "bra", "places": 5}, {"nation": "Mexico", "places": 0}]"#),
            ("conmebol_libertadores", "entrants.2.by_nation", r#"[{"nation": "bra", "from": [{"from": "bra_nat_first", "positions": "1..4"}]}]"#),
            ("ger_first", "turnover.pairs", "[true, false]"), ("ger_first", "turnover.regroup", r#"[{"divisions": [{"db": "German Regional Division North"}, {"db": "German Regional Division South"}], "as_the_game": true}]"#),
        ] {
            set(&mut files, key, path, v);
            let found = of(&files, &|k| k == key, None, Lang::En).into_iter().filter(|f| f.path.starts_with(path) && !f.message.contains("own code decides")).collect::<Vec<_>>();
            assert!(found.is_empty(), "{path}: {found:#?}");
        }
        let files = library();
        // its lists of rounds do not have to be as long as the original's
        let shorter = |engine: &str| {
            let rounds = files.iter().find(|f| f.0 == "sco_second").unwrap().1.at("calendar.rounds").arr()[..18].to_vec();
            let changes = [("engine", engine), ("rules.legs", "2"), ("calendar", &object([("rounds", rounds.into())]).text())];
            with(&files, "sco_second", &changes, None).iter().any(|f| f.2.contains("the game keeps its own"))
        };
        assert!(shorter("null") && !shorter(r#""data""#));
        let mut files = library();
        for key in ["eng_third", "eng_second"] {
            set(&mut files, key, "entrants", r#"[{"clubs": [{"id": 5, "name": "Wrexham"}, "Bury"]}]"#);
        }
        // the dates of a year of its own are no other number of clubs
        let dates = files.iter().find(|f| f.0 == "den_prm").unwrap().1.get("variants").text();
        assert!(!with(&files, "den_prm", &[("engine", r#""data""#), ("rules.legs", "2"), ("variants", &format!("{}, {}", dates.trim_end().trim_end_matches(']'), dates.trim_start().trim_start_matches('[')))], None).iter().any(|f| f.2.contains("these cups")));
        let twice = |files: &[(String, Json)], check: &[&str]| of(files, &|k| check.contains(&k), None, Lang::En).into_iter().filter(|f| f.message.contains("in the list of")).map(|f| (f.file, f.path, f.message)).collect::<Vec<_>>();
        let found = twice(&files, &["eng_second", "eng_third"]);
        assert!(found.len() == 2 && found.iter().all(|f| f.0 == "eng_third" && f.2.ends_with("it plays only in the last one, English Third Division.")), "{found:#?}");
        assert_eq!(twice(&files, &["eng_second"]).len(), 2, "the other one is not checked");
        // a cup nobody plays: out of its new nation's list, or a new one between nations that nobody enters
        let file = |text: &str| Json::parse(&format!(r#"{{"format": "cm0102-central", "version": 2, {text}}}"#)).unwrap();
        files.push(("nation:chi".into(), file(r#""kind": "nation", "id": "chi", "like": "arg", "playable": true, "competitions": [{"id": "chi_a"}]"#)));
        for (id, place) in [("chi_a", r#""nation": "chi""#), ("chi_b", r#""nation": "chi""#), ("uefa_a", r#""confederation": "uefa""#)] {
            files.push((id.into(), file(&format!(r#""kind": "competition", "id": "{id}", "identity": {{{place}}}, "class": {{"type": "cup"}}"#))));
        }
        let nobody: Vec<_> = of(&files, &|k| ["chi_a", "chi_b", "uefa_a"].contains(&k), None, Lang::En).into_iter().filter(|f| f.message.to_lowercase().contains("nobody ")).map(|f| (f.file, f.path)).collect();
        assert_eq!(nobody, [("chi_b", "identity.nation"), ("uefa_a", "entrants")].map(|x| (x.0.to_string(), x.1.to_string())));
        assert!(with(&library(), "uefa_intertoto_cup", &[("engine", r#""data""#), ("entrants", "[]")], None).iter().all(|f| f.1 != "entrants"), "it is not held");
        for (clubs, said) in [(2, None), (4, Some("The list has 2 clubs, and the league has 4: the best of")), (1, Some("The list has 2 clubs, and the league has 1: the ones too many"))] {
            set(&mut files, "eng_third", "table.clubs", &clubs.to_string());
            let found = of(&files, &|k| k == "eng_third", None, Lang::En).into_iter().find(|f| f.path == "entrants" && f.message.starts_with("The list")).map(|f| f.message);
            assert!(match said { Some(said) => found.as_ref().is_some_and(|m| m.starts_with(said)), None => found.is_none() }, "{clubs}: {found:?}");
        }
        for changes in [r#"[{"from": 2027, "until": 2027, "table": {"clubs": 2}}]"#, r#"[{"from": 2027, "table": {"clubs": 3}}]"#] {
            set(&mut files, "eng_third", "variants", changes);
            assert_eq!(of(&files, &|k| k == "eng_third", None, Lang::En).iter().any(|f| f.message.starts_with("The list")), changes.contains('3'), "{changes}");
        }
    }

    /// The ladders, the areas, the averages, the second teams and the rounds by Easter: each mistake is told where it is, and what
    /// is right is told of nothing.
    #[test]
    fn what_a_season_turns_on() {
        let files = library();
        let data = ("engine", r#""data""#);
        let told = |key: &str, changes: &[(&str, &str)], at: &str| {
            let found = with(&files, key, changes, None);
            found.into_iter().filter(|f| f.1.starts_with(at)).map(|f| (f.0, f.2)).collect::<Vec<_>>()
        };
        let one = |key: &str, changes: &[(&str, &str)], at: &str, level: Level, says: &str| {
            let found = told(key, changes, at);
            assert!(found.len() == 1 && found[0].0 == level && found[0].1.contains(says), "{key} {at}: {found:#?}");
        };
        let state = |ladder: &str| format!(r#"{{"by": "reserve_division", "ladder": {ladder}}}"#);
        let (minas, lower) = ("bra_reg_minas_gerais", r#"{"db": "Brazilian Minas Gerais Lower Division"}"#);
        assert_eq!(told(minas, &[data, ("turnover", &state(&format!(r#"["{minas}", {lower}]"#)))], "turnover"), []);
        one(minas, &[data, ("turnover", &state(&format!(r#"["bra_reg_rio", "{minas}"]"#)))], "turnover", Level::Error, "The first level of a ladder is the league");
        one(minas, &[data, ("turnover", &state(&format!(r#"["{minas}", "bra_nat_second"]"#)))], "turnover", Level::Error, "says the national one");
        one(minas, &[data, ("turnover", &state(&format!(r#"["{minas}", {{"others": true}}]"#)))], "turnover", Level::Error, "says no state but its own");
        one("bra_nat_first", &[data, ("turnover.ladder", &format!(r#"["bra_nat_first", "{minas}"]"#))], "turnover.ladder", Level::Error, "whose clubs have it as their other division");
        let within = |same_year: &str| [data, ("turnover", Box::leak(format!(r#"{{"by": "reserve_division", "same_year": {same_year}, "ladder": ["bra_reg_rio", "bra_reg_minas_gerais", "bra_reg_sp"]}}"#).into_boxed_str()) as &str)];
        for whole in ["true", r#"[["bra_reg_rio", "bra_reg_minas_gerais"]]"#, r#"[["bra_reg_sp", "bra_reg_minas_gerais"]]"#] {
            let found = told("bra_reg_rio", &within(whole), "turnover.same_year");
            assert!(!found.is_empty() && found.iter().all(|f| f.0 == Level::Error && f.1.contains("its season is made on that day")), "{whole}: {found:#?}");
        }
        assert_eq!(told("bra_reg_rio", &within("[]"), "turnover.same_year"), []);
        one("bra_reg_rio", &within(r#"[["bra_reg_minas_gerais", "bra_reg_rio"]]"#), "turnover.same_year.0", Level::Error, "is the first level of the ladder");
        one("bra_reg_rio", &within(r#"[["bra_reg_rio", "bra_reg_sp"]]"#), "turnover.same_year.0", Level::Error, "one right below the other");
        // what the original's file splits by the map, under a ladder without it
        let one_second = ("turnover.ladder", r#"["cro_a1", "cro_a2a", {"db": "A Lower Division"}]"#);
        one("cro_a1", &[data, one_second], "turnover.regroup", Level::Warning, "is in no level of the ladder");
        assert_eq!((told("cro_a1", &[data, one_second, ("turnover.regroup", "[]")], "turnover.regroup"), told("cro_a1", &[data], "turnover.regroup")), (vec![], vec![]));
        // the areas
        let areas = |list: &str| [data, ("turnover.areas", Box::leak(list.to_string().into_boxed_str()) as &str)];
        assert_eq!(told("arg_prm", &areas(r#"[{"division": {"db": "Argentine Third Division"}, "city": "Buenos Aires", "km": 80}, {"division": "arg_second"}]"#)[..1], "turnover.areas"), []);
        one("arg_prm", &areas(r#"[{"division": "eng_prm", "city": "Buenos Aires", "km": 80}]"#), "turnover.areas.0.division", Level::Error, "is in no level of the ladder");
        one("arg_prm", &areas(r#"[{"division": "arg_second", "city": "Buenos Aires", "km": 80}]"#), "turnover.areas", Level::Warning, "Leave one without a city");
        // the groups that keep their size
        let sized = |key: &str| told(key, &[data, ("rules.keeps_size", "true")], "rules.keeps_size");
        assert_eq!((sized("ger_regional"), sized("ger_first").len(), sized("ger_second").len()), (vec![], 1, 1));
        // the averages
        let averages = |of: &str| [data, ("modes_params", Box::leak(format!(r#"{{"averages": {of}}}"#).into_boxed_str()) as &str)];
        assert_eq!(told("arg_prm", &averages(r#"{"seasons": 2, "relegated": 1, "table": "stage:1", "before": [{"club": "River Plate", "points": [86, 78], "games": [38, 38]}]}"#), "modes_params"), []);
        one("arg_prm", &averages(r#"{"relegated": 5}"#), "modes_params", Level::Error, "sends 2 down in all");
        // of two parallel tables: two in all by the averages, or one by them and one of each table
        // (and the one of a play-off, the next of the averages when they send every one that goes down)
        let down = |of: &str| down_and_up(&Json::parse(&format!(r#"{{"id": "new", "class": {{"type": "league", "modes": {{"relegation": "average_3_seasons"}}}}, "rules": {{"promotion": {{"relegated": 2, "playoff_down": 1}}}},
            "modes_params": {{"averages": {of}}}, "stages": [{{"type": "league", "stage": 0, "phase": 0}}]}}"#)).unwrap(), 2002).0;
        assert_eq!((down("{}"), down(r#"{"relegated": 1}"#), down(r#"{"relegated": 0}"#)), (Some(2 + 1), Some(3 + 2), Some(4 + 2)));
        one("arg_prm", &averages(r#"{"table": "stage:9"}"#), "modes_params", Level::Error, "is no table of this league");
        one("arg_prm", &averages(r#"{"before": [{"club": "River Plate", "points": [86, 78], "games": [38]}]}"#), "modes_params", Level::Error, "2 seasons of points and 1 of matches");
        // the second teams
        let pairs = |of: &str| [("b_teams", Box::leak(format!(r#"{{"pairs": {of}}}"#).into_boxed_str()) as &str)];
        assert_eq!((told("nation:bel", &pairs(r#"[["Club Brugge", "Cercle Brugge"]]"#), "b_teams"), told("nation:spa", &pairs(r#""database""#), "b_teams")), (vec![], vec![]));
        one("nation:bel", &pairs(r#"[["A", "B"], ["C", "a"]]"#), "b_teams", Level::Error, "is in another pair");
        one("eng_prm", &[data, ("teams", r#""youth""#)], "teams", Level::Warning, "by the clubs themselves");
        assert_eq!(told("nation:bel", &[("club_swaps", r#"[{"clubs": ["Club Brugge", "Cercle Brugge"]}]"#)], "club_swaps"), []);
        one("nation:bel", &[("club_swaps", r#"[{"clubs": ["Club Brugge"]}]"#)], "club_swaps", Level::Error, "two different clubs");
        one("nation:bel", &pairs(r#""database""#), "b_teams", Level::Warning, "Germany, Portugal and Spain alone");
        // Easter: Good Friday in the place of a date, the Saturday near it in two rounds (one too many in a list that has them all)
        let april = "calendar.rounds.29.at_easter";
        assert_eq!(told("ita_ser_a", &[data, ("calendar.rounds.29.date", r#""easter-2""#)], "calendar"), []);
        one("ita_ser_a", &[data, ("calendar.rounds.29.date", r#""easter-99""#)], "calendar", Level::Error, "invalid date");
        one("ita_ser_a", &[data, (april, r#"["easter-2", "easter+1"]"#)], "calendar", Level::Error, "there are 35 rounds, and 18 clubs (legs: 2) need 34");
        assert_eq!(told("ita_ser_a", &[data, (april, r#""easter-1""#)], "calendar"), []);
    }

    /// The places by the ranking of the countries.
    #[test]
    fn the_places_by_the_ranking() {
        let mut files = library();
        let mut found = |entrants: &str| {
            files.retain(|f| f.0 != "uefa_r");
            files.push(("uefa_r".into(), Json::parse(&format!(r#"{{"format": "cm0102-central", "version": 2, "kind": "competition", "id": "uefa_r", "identity": {{"db": "uefa_r", "confederation": "uefa"}}, "class": {{"type": "cup"}}, "mark": true, "entrants": [{entrants}]}}"#)).unwrap()));
            of(&files, &|k| k == "uefa_r", None, Lang::En).into_iter().filter(|f| f.path.starts_with("entrants")).map(|f| (f.level, f.path)).collect::<Vec<_>>()
        };
        let good = [r#"{"from": {"rank": [1, 3], "of": "uefa"}, "positions": [1, 2]}"#, r#"{"from": {"rank": [4, 9], "of": "uefa"}, "positions": "1..2"}"#, r#"{"from": {"rank": [1, 9], "of": "uefa"}, "positions": [3]}"#,
            r#"{"from": {"rank": [1, 9], "of": "uefa", "role": "nation.main_cup"}, "winner": true, "repeat": ["runner_up", "next_in_table"]}"#, r#"{"from": {"rank": [3, 9], "of": "uefa"}, "positions": [1], "count": 2}"#].join(", ");
        assert_eq!(found(&good), vec![]);
        for (one, level, path) in [(r#"{"from": {"rank": [1], "of": "uefa"}}"#, Level::Error, "entrants.5.from.rank"), (r#"{"from": {"rank": [9, 3], "of": "uefa"}}"#, Level::Error, "entrants.5.from.rank"),
            (r#"{"from": {"rank": [1, 9], "of": "uefa"}, "winner": true}"#, Level::Error, "entrants.5.from.role"), (r#"{"from": {"rank": [1, 9], "of": "uefa", "role": "nation.main_cup"}}"#, Level::Error, "entrants.5.from.role"),
            (r#"{"from": {"rank": [9, 12], "of": "uefa"}}"#, Level::Warning, "entrants.5.from.rank"), (r#"{"from": {"rank": [1, 9], "of": "uefa"}, "repeat": "place_lost"}"#, Level::Warning, "entrants.5.repeat")] {
            let found = found(&format!("{good}, {one}"));
            assert!(found.contains(&(level, path.to_string())), "{one}: {found:?}");
        }
    }

    /// A cup with stages after its own knockout: clubs that wait for them, and the ones that come from a stage of another cup.
    #[test]
    fn a_cup_goes_on_after_its_knockout() {
        let mut files = library();
        let round = |date: &str, teams: &str| format!(r#"{{"draw": {{"date": "{date}"}}, "match": {{"date": "{date}", "slot": "evening"}}, "home": 0, "name": 120, "bits": [0, 0, 3], "match_category": 8, "teams": {teams}, "pairing": [0, 2, 14], "prizes": [0, 0, 0]}}"#);
        let cup = |id: &str, clubs: i64, next: &str| Json::parse(&format!(r#"{{"format": "cm0102-central", "version": 2, "kind": "competition", "id": "{id}", "identity": {{"db": "{id}", "confederation": "uefa"}}, "class": {{"type": "cup"}},
            "table": {{"clubs": {clubs}}}, "entrants": [{{"from": {{"nation": "eng"}}}}], "stages": [{{"type": "knockout", "stage": -1, "rounds": [{}]}}{next}]}}"#, round("01/08", "[8, 4, 8, 0]"))).unwrap();
        files.push(("uefa_a".into(), cup("uefa_a", 12, r#", {"type": "groups", "stage": [0, 1], "count": 2, "size": 4, "sides": [["table:1", "entrant:9", "table:2", "entrant:10"], ["table:3", "entrant:11", "table:4", "entrant:12"]]}"#)));
        let second = |sides: &str, date: &str| cup("uefa_b", 8, &format!(r#", {{"type": "knockout", "stage": 0, "sides": {sides}, "rounds": [{}]}}"#, round(date, "[4, 2, 4, 0]")));
        let mut found = |b: Json, id: &str| {
            files.retain(|f| f.0 != "uefa_b");
            files.push(("uefa_b".into(), b));
            of(&files, &|k| k == id, None, Lang::En).into_iter().filter(|f| f.path != "identity.db").map(|f| (f.level, f.path, f.message)).collect::<Vec<_>>()
        };
        let good = r#"["table:1", "table:2", "uefa_a:5", "uefa_a:8"]"#;
        assert_eq!((found(second(good, "20/08"), "uefa_a"), found(second(good, "20/08"), "uefa_b")), (vec![], vec![]));
        for (sides, date, level, path, text) in [
            (good, "16/08", Level::Warning, "stages.1.sides.2", "\"uefa_a:5\" is known on"),
            (r#"["table:1", "table:2", "uefa_a:5", "uefa_a:9"]"#, "20/08", Level::Error, "stages.1.sides.3", "ends with 8 teams"),
            (r#"["table:1", "table:2", "uefa_a:stage:0:3", "uefa_a:stage:2:3"]"#, "20/08", Level::Error, "stages.1.sides.3", "none with this number"),
            (r#"["table:1", "table:2", "uefa_a:stage:0:3", "uefa_a:stage:1:5"]"#, "20/08", Level::Error, "stages.1.sides.3", "ends with 4 teams"),
        ] {
            let found = found(second(sides, date), "uefa_b");
            assert!(found.iter().any(|f| f.0 == level && f.1 == path && f.2.contains(text)), "{sides} {date}: {found:?}");
        }
        assert!(found(cup("uefa_b", 8, r#", {"type": "knockout", "stage": 0, "rounds": []}"#), "uefa_b").iter().any(|f| f.1 == "stages.1.sides"));
        // the same places in a round of the first knockout
        let late = |sides: &str, date: &str| {
            let mut b = cup("uefa_b", 8, "");
            let mut next = b.at("stages.0.rounds.0").clone();
            next.set("teams", Json::parse("[8, 4, 4, 8]").unwrap());
            next.set("match.date", date);
            next.set("sides", Json::parse(sides).unwrap());
            b.at_mut("stages.0.rounds").and_then(Json::arr_mut).unwrap().push(next);
            b.set("table.clubs", 12i64);
            b
        };
        assert_eq!(found(late(r#"["uefa_a:5", "uefa_a:8"]"#, "20/08"), "uefa_b"), vec![]);
        for (sides, date, level, path) in [(r#"["uefa_a:5", "uefa_a:9"]"#, "20/08", Level::Error, "stages.0.rounds.1.sides.1"), (r#"["uefa_a:5"]"#, "16/08", Level::Warning, "stages.0.rounds.1.sides.0"),
            (r#"["table:5"]"#, "20/08", Level::Error, "stages.0.rounds.1.sides.0"), (r#"["uefa_a:4", "uefa_a:5", "uefa_a:6", "uefa_a:7", "uefa_a:8"]"#, "20/08", Level::Error, "stages.0.rounds.1.sides")] {
            let found = found(late(sides, date), "uefa_b");
            assert!(found.iter().any(|f| f.0 == level && f.1 == path), "{sides} {date}: {found:?}");
        }
        assert!(found(cup("uefa_b", 6, r#", {"type": "knockout", "stage": 0, "sides": ["table:1", "table:2"], "rounds": []}"#), "uefa_b").iter().any(|f| f.1 == "stages.0.rounds"));
    }

    /// The mark of a continental cup and the coefficient are of the cups between nations.
    #[test]
    fn the_mark_of_a_cup() {
        let mut files = library();
        for (id, place) in [("chi_a", r#""nation": "chi""#), ("uefa_a", r#""confederation": "uefa""#), ("con_a", r#""confederation": "conmebol""#)] {
            files.push((id.into(), Json::parse(&format!(r#"{{"format": "cm0102-central", "version": 2, "kind": "competition", "id": "{id}", "identity": {{{place}}}, "class": {{"type": "cup"}},
                "mark": true, "coefficient": true, "stages": [{{"type": "knockout", "stage": -1, "coefficient": 1, "prize_on_entry": 5}}]}}"#)).unwrap()));
        }
        let of = |id: &str| of(&files, &|k| k == id, None, Lang::En).into_iter().filter(|f| f.path == "mark" || f.path.ends_with("coefficient") || f.path.ends_with("prize_on_entry")).map(|f| (f.level, f.path)).collect::<Vec<_>>();
        assert_eq!(of("chi_a"), [(Level::Error, "mark".to_string()), (Level::Warning, "coefficient".to_string())]);
        assert_eq!((of("uefa_a"), of("con_a")), (vec![], vec![(Level::Warning, "coefficient".to_string())]));
        // of the original's own cup, only when the hub plays it
        let marked = |engine: &str| with(&library(), "uefa_super_cup", &[("engine", engine), ("mark", "true")], None).iter().any(|f| f.1 == "mark");
        assert!(marked("null") && !marked(r#""data""#));
    }

    /// The files that are not a competition's or a nation's, and what a pack turns off.
    #[test]
    fn packs_and_the_world() {
        let mut files = library();
        let file = |text: &str| Json::parse(&format!(r#"{{"format": "cm0102-central", "version": 2, {text}}}"#)).unwrap();
        files.retain(|f| f.0 != "world"); // the library's: the player's goes in its place
        files.push(("world".to_string(), file(r#""kind": "world", "id": "world", "anything": [1], "discipline": [{"id": "uefa", "slot": "continental", "mode": "per_yellows", "scale": 400}]"#)));
        files.push(("off".to_string(), file(r#""kind": "pack", "label": 5, "era": [], "files": [{"format": "cm0102-central", "kind": "pack", "id": "inner"},
            {"format": "cm0102-central", "kind": "world", "id": "world"}],
            "inactive": ["new_cup", "eng_auto_cup", "eng_secnd", "eng_third", "nation:eng", "", 5], "presents": [], "presets": [
            {"label": "x", "name": "x", "patch": {"rules": {"bench": 13}}, "targets": ["eng_prmm"]}, {"label": "y", "name": "y", "patch": {"table": {"clubs": 22}}, "targets": ["eng_p*"]},
            {"label": "z", "name": "z", "patch": {"table": {"clubs": 22}}, "targets": ["eng_p*", "!eng_prm"]}, {"label": "w", "name": "w", "patch": {}, "targets": ["*", "!eng_x*"]}]"#)));
        // a cup that is off gives up its role: one that a pack turns off, and one that needs it
        let new = |id: &str, more: &str| (id.to_string(), file(&format!(r#""kind": "competition", "id": "{id}", "identity": {{"db": "{id}", "nation": "bra", "roles": ["nation.league_cup"]}}, "class": {{"type": "cup"}}, {more}"#)));
        files.push(new("new_cup", r#""optional": true"#));
        files.push(new("next_cup", r#""optional": true, "needs": ["new_cup"]"#));
        files.push(new("last_cup", r#""optional": false, "entrants": [{"from": "new_cup", "winner": true}, {"from": "eng_prm", "positions": "1..4"}]"#));
        let found = of(&files, &|k| ["world", "off", "new_cup", "next_cup", "last_cup"].contains(&k), None, Lang::En);
        let expected = [
            (Level::Error, "world", "discipline.0.scale", "must be between 0 and 20."),
            (Level::Error, "off", "label", "Name: is not in the form this field takes."),
            (Level::Error, "off", "era", "Era: is not in the form this field takes."),
            (Level::Error, "off", "inactive.6", "Turned off > 7: is not in the form this field takes."),
            (Level::Error, "off", "presets.0.patch.rules.bench", "must be between 0 and 9."),
            (Level::Error, "off", "presets.0.targets.0", "Did you mean \"eng_prm\"?"),
            (Level::Warning, "off", "presents", "Did you mean \"presets\"?"),
            (Level::Error, "off", "files.0", "A pack has the files of competitions and of nations"),
            (Level::Error, "off", "inactive.2", "no file of the competition \"eng_secnd\", cited in Turned off > 3."),
            (Level::Warning, "off", "inactive.3", "English Third Division is not a competition that may be turned off"),
            (Level::Error, "off", "inactive.4", "no file of the competition \"nation:eng\", cited in"),
            (Level::Error, "off", "inactive.5", "no file of the competition \"\", cited in"),
            (Level::Warning, "off", "presets.1", "With the option \"y\" the counts do not close: There are 38 rounds, and 22 clubs"),
            (Level::Error, "off", "presets.3.targets.1", "no file of the competition \"!eng_x*\", cited in"),
            (Level::Warning, "last_cup", "entrants.0.from", "new_cup may be turned off by the player: say who enters in that case"),
        ];
        assert_eq!(found.len(), expected.len(), "{found:#?}");
        assert!(expected.iter().all(|x| found.iter().any(|f| f.level == x.0 && f.file == x.1 && f.path == x.2 && f.message.contains(x.3))), "{found:#?}");
    }

    /// What only the screens show goes in whoever plays the competition; the words of a stage, and a table that sums others,
    /// only when the hub does. And what a pack asks of the options of the game.
    #[test]
    fn names_lines_and_sums() {
        let files = library();
        let told = |key: &str, path: &str, v: &str| with(&files, key, &[(path, v)], None).into_iter().map(|(level, at, _)| (level, at)).collect::<Vec<_>>();
        for (path, v) in [("table.zones", r#"{"direct": 4, "relegated": 3}"#), ("table.zones", "[4, 0, 0, 3]"), ("table.screen", "\"groups\""), ("table.screen", "\"fases\""), ("table.stage_menu", "[\"eng_first\"]"),
            ("keep_final_table", "true"), ("new_competition", r#"{"name": {"pt": "Série A", "en": "Top Flight"}, "short_name": "Série A", "gender": "f", "abbreviation": {"en": "TOP"}, "reputation": 9}"#)] {
            assert_eq!(told("eng_prm", path, v), [], "{path}: {v}");
        }
        for (path, v, level) in [("table.screen", "\"tables\"", Level::Error), ("table.zones", r#"{"direct": 99}"#, Level::Error), ("table.sum_of", "[\"eng_first\"]", Level::Warning), ("new_competition.gender", "\"x\"", Level::Error)] {
            assert_eq!(told("eng_prm", path, v).iter().map(|f| f.0).collect::<Vec<_>>(), [level], "{path}: {v}");
        }
        // the lines of a table and how it comes: whoever plays it, and of a stage too
        let lines = r#"[{"places": 1, "name": {"pt": "Campeão", "en": "Champions"}, "mark": "C", "color": "gold"}, {"places": 16, "mark": "CL", "line": "solid"}, {"places": "relegated", "from": "bottom", "always": true, "color": "red"}]"#;
        let show = r#"{"groups": "together", "per_page": 4, "gap": false, "headings": "once", "columns": ["played", "difference", "points"], "legend": true}"#;
        for (key, path, v) in [("eng_prm", "table.lines", lines), ("eng_prm", "table.lines", "[]"), ("eng_prm", "table.lines", r#"[{"places": {"cup": "uefa_champions_league"}, "mark": "CL"}, {"places": {"cup": "uefa_conference_league", "round": 1}}]"#), ("eng_prm", "table.show", &show.replace(", \"legend\": true", "")), ("uefa_champions_league", "stages.1.lines", r#"[{"places": "direct", "name": "Next round"}]"#),
            ("uefa_champions_league", "stages.1.show", show)] {
            assert_eq!(told(key, path, v), [], "{key} {path}: {v}");
        }
        for (path, v, at, level) in [("table.lines", r#"[{"places": 18}, {"places": "relegated", "from": "bottom"}]"#, "table.lines", Level::Warning), ("table.lines", r#"[{"places": 1, "mark": {"pt": "LIBE", "en": "L"}}]"#, "table.lines.0.mark", Level::Warning),
            ("table.lines", r#"[{"places": {"cup": "The Cup"}}]"#, "table.lines.0.places.cup", Level::Error), ("table.lines", r#"[{"places": 1, "color": "pink"}]"#, "table.lines.0.color", Level::Error), ("table.lines", r#"[{"places": "champion"}]"#, "table.lines.0.places", Level::Error), ("table.show", r#"{"columns": ["played", "goals"]}"#, "table.show.columns.1", Level::Error),
            ("table.show", r#"{"groups": "side_by_side", "columns": ["played", "won", "drawn", "lost", "points"]}"#, "table.show.columns", Level::Warning), ("table.show", r#"{"legend": true}"#, "table.show.legend", Level::Warning), ("table.show", r#"{"per_page": 0}"#, "table.show.per_page", Level::Error)] {
            assert_eq!(told("eng_prm", path, v), [(level, at.to_string())], "{path}: {v}");
        }
        let league = |id: &str, text: &str| (id.to_string(), Json::parse(&format!(r#"{{"format": "cm0102-central", "version": 2, "kind": "competition", "id": "{id}", "identity": {{"nation": "eng", "db": "{id}"}},
            "new_competition": {{"name": "{id}"}}, "class": {{"type": "league"}}, {text}}}"#)).unwrap());
        let half = r#""table": {"clubs": 4, "division": "eng_prm"}, "rules": {"legs": 1}, "calendar": {"rounds": [{"date": "01/09", "slot": "evening"}, {"date": "08/09", "slot": "evening"}, {"date": "15/09", "slot": "evening"}]}"#;
        let year = |of: &str| league("eng_year", &format!(r#""rules": {{"legs": 2}}, "table": {{"clubs": 4, "sum_of": {of}, "label": {{"pt": "Tabela acumulada", "en": "Aggregate Table"}}}}, "stages": [{{"stage": 0, "type": "knockout", "sides": ["table:1", "table:2"],
            "labels": {{"stage": "Final Four", "gender": "f", "groups": ["A", {{"pt": "B"}}]}}}}]"#));
        let errors = |of_year: &str| {
            let all = [library(), vec![league("eng_half", half), year(of_year)]].concat();
            of(&all, &|k| k == "eng_year", None, Lang::En).into_iter().filter(|f| f.level == Level::Error && ["table.sum_of", "calendar"].iter().any(|at| f.path.starts_with(at))).map(|f| f.path).collect::<Vec<_>>()
        };
        assert_eq!((errors(r#"["eng_half"]"#), errors(r#"["eng_half", "eng_first"]"#), errors(r#"["eng_year"]"#)), (vec![], vec!["table.sum_of.1".to_string()], vec!["table.sum_of.0".to_string()]));
        let pack = Json::parse(r#"{"format": "cm0102-central", "version": 2, "kind": "pack", "id": "p", "label": "P", "era": "2026", "files": [], "options": {"start_year": 2026, "manage_any_team": true, "x": "On", "y": [1]}}"#).unwrap();
        let found = of(&[library(), vec![("p".to_string(), pack)]].concat(), &|k| k == "p", None, Lang::En);
        assert_eq!(found.iter().map(|f| (f.level, f.path.as_str())).collect::<Vec<_>>(), [(Level::Error, "options.y")]);
    }

    #[test]
    fn the_menus_of_competitions() {
        let files = library();
        let of = |key: &str, path: &str, rows: &str| with(&files, key, &[(path, rows)], None).into_iter().map(|(level, at, _)| (level, at)).collect::<Vec<_>>();
        let rows = r#"["bra_cup", "-", {"menu": {"pt": "Estaduais"}, "items": [{"comp": "bra_reg_rio", "label": "Rio"}, "eng_prm", {"label": "x"}]}, {"comp": "bra_reg_sp", "hidden": true}, "nope"]"#;
        assert_eq!(of("nation:bra", "menu", rows), [(Level::Error, "menu.4".to_string()), (Level::Warning, "menu.2.items.1".to_string()), (Level::Error, "menu.2.items.2".to_string())]);
        assert_eq!(of("nation:bra", "menu", r#"["bra_cup", {"comp": "bra_reg_rio", "label": "Rio"}]"#), []);
        let world = r#"{"main": [{"menu": "South", "items": ["bra", {"nation": "arg"}, "conmebol"]}, "nowhere"], "conmebol": ["conmebol_libertadores", {"items": []}]}"#;
        assert_eq!(of("world", "menus", world), [(Level::Error, "menus.main.1".to_string())]);
        let groups = |rows: &str| of("world", "league_groups", rows).into_iter().map(|(level, _)| level).collect::<Vec<_>>();
        assert_eq!(groups(r#"[{"continent": "conmebol"}, {"label": {"pt": "Os 5 maiores", "en": "Top 5"}, "nations": ["eng", "ita"]}]"#), []);
        assert_eq!(groups(r#"[{"continent": "south"}, {"nations": ["england"]}]"#), [Level::Error; 2]);
        assert_eq!(of("nation:bra", "menu", r#"["bra_cup", {"menu": "x", "items": ["bra_reg_rio"]}]"#), []);
        assert_eq!(of("nation:bra", "lower_divisions_name", r#"{"pt": "Sub-20", "en": "Under 20"}"#), []);
    }

    /// The options for every competition take no time when they change no count, so the ones after them are looked into too;
    /// when there are too many of the others, it is told.
    #[test]
    fn many_options() {
        let found = |targets: &str, patch: &str| {
            let option = |targets: &str, patch: &str| format!(r#"{{"label": "x", "name": "x", "targets": ["{targets}"], "patch": {patch}}}"#);
            let options = [vec![option(targets, patch); 20], vec![option("eng_prm", r#"{"table": {"clubs": 22}}"#)]].concat().join(", ");
            let pack = Json::parse(&format!(r#"{{"format": "cm0102-central", "version": 2, "kind": "pack", "id": "p", "label": "P", "era": "2026", "files": [], "presets": [{options}]}}"#)).unwrap();
            let files = [library(), vec![("p".to_string(), pack)]].concat();
            of(&files, &|k| k == "p", None, Lang::En).into_iter().map(|f| (f.level, f.path, f.message)).collect::<Vec<_>>()
        };
        for (patch, at, text) in [(r#"{"rules": {"bench": 7}}"#, "presets.20", "the counts do not close: There are 38 rounds, and 22 clubs"), (r#"{"calendar": {}}"#, "presets.4", "were not checked")] {
            let told = found("*", patch);
            assert!(told.len() == 1 && told[0].0 == Level::Warning && told[0].1 == at && told[0].2.contains(text), "{told:#?}");
        }
    }

    /// A new nation has its own ruling bodies, or the ones of the nation it is like, and its competitions name them.
    /// The nations of a list by their files, their names or a group, and the clubs that sign only from some.
    #[test]
    fn the_nations_of_a_rule() {
        let files = library();
        let (error, warning) = (Level::Error, Level::Warning);
        let found = |changes: &[(&str, &str)]| with(&files, "nation:spa", changes, None).into_iter().map(|f| (f.0, f.1)).collect::<Vec<_>>();
        assert_eq!(found(&[("squad.not_foreign", r#"[{"db": "Pays Basque"}, "por", "Andorra", "conmebol"]"#)]), []);
        assert_eq!(found(&[("squad.not_foreign", r#"["portugal"]"#)]), [(error, "squad.not_foreign.0".to_string())]);
        assert_eq!(found(&[("squad.clubs_sign_only", r#"[{"clubs": ["Athletic Club de Bilbao"], "nations": ["eu"], "applies_to": "nationals"}]"#)]), []);
        assert_eq!(found(&[("squad.clubs_sign_only.0.applies_to", r#""some""#)]), [(error, "squad.clubs_sign_only.0.applies_to".to_string())]);
        assert_eq!(found(&[("squad.basque_clubs", r#""database_list_23""#)]), [(warning, "squad.basque_clubs".to_string())]);
        assert_eq!(found(&[("squad.naturalisation", r#"{"years": 10, "eu_too": true, "country_of": "stadium", "by_origin": [{"nations": ["hispanic_america", "Andorra"], "years": 2}]}"#)]), []);
        assert_eq!(found(&[("squad.naturalisation.years", "0"), ("squad.not_foreign", r#"["nordics"]"#)]), [(error, "squad.naturalisation.years".to_string()), (error, "squad.not_foreign.0".to_string())]);
        assert_eq!(found(&[("squad.non_eu_squad", r#"{"bel_first": 4, "default": null}"#), ("squad.foreigners_squad", r#"{"bel_first": 9, "default": 5}"#)]), []);
        assert_eq!(found(&[("squad.not_counted", r#"{"non_eu": ["cotonou", "Peru"]}"#), ("squad.extra_slots", r#"[{"nations": ["afc"], "count": 1}]"#)]), []);
        assert_eq!(found(&[("squad.not_counted", r#"{"non_eu": ["cotonu"]}"#), ("squad.extra_slots", r#"[{"nations": ["afc"], "count": 0}]"#)]), [(error, "squad.extra_slots.0.count".to_string()), (error, "squad.not_counted.non_eu.0".to_string())]);
        // the world's, whose groups the others cite
        let of_the_world = |changes: &[(&str, &str)]| with(&files, "world", changes, None).into_iter().map(|f| (f.0, f.1)).collect::<Vec<_>>();
        assert_eq!(of_the_world(&[("nation_groups.mine", r#"["nordic", "Estonia"]"#), ("naturalisation.nations", r#"[{"of": ["mine", "caf"], "years": null}]"#)]), []);
        assert_eq!(of_the_world(&[("nation_groups.eng", "[]"), ("nation_groups.uefa", "[]"), ("naturalisation.nations.0.of", r#"["mine"]"#)]),
            [(error, "naturalisation.nations.0.of.0".to_string()), (error, "nation_groups.eng".to_string()), (error, "nation_groups.uefa".to_string())]);
        assert_eq!(of_the_world(&[("suspended_nations", r#"[{"nation": "rus", "from": 2022, "until": 2025}, {"nation": "Belarus", "from": 2022, "until": null, "clubs": false}]"#)]), []);
        assert_eq!(of_the_world(&[("registration.european", r#"{"limit": 30, "free_up_to_age": 21, "january_signings": true}"#), ("registration.national_squad_finals", "26")]), []);
        assert_eq!(of_the_world(&[("registration.national_squad_finals", "40")]), [(error, "registration.national_squad_finals".to_string())]);
        assert_eq!(of_the_world(&[("money", r#"{"prize_multiplier": 1.5, "rates_per_pound": {"EUR": 1.16, "BRL": 6.93}}"#), ("national_ranking", r#"{"mode": "elo_600", "importance": {"friendly": 5, "world_cup": [50, 60]}}"#),
            ("national_team_dates.uefa", r#"[{"date": "28/03", "weekday": "fri"}, {"date": "06/09", "weekday": null, "year": 2}]"#)]), []);
        assert_eq!(of_the_world(&[("money", r#"{"prize_multiplier": 0, "rates_per_pound": {"EUR": "x", "MXN": 20}}"#)]),
            [(error, "money.prize_multiplier".to_string()), (error, "money.rates_per_pound.EUR".to_string()), (warning, "money.rates_per_pound.MXN".to_string())]);
        assert_eq!(of_the_world(&[("national_ranking", r#"{"mode": "elo"}"#), ("national_team_dates", r#"{"uefa": [{"date": "31/02"}], "europe": []}"#)]),
            [(error, "national_ranking.mode".to_string()), (error, "national_team_dates.uefa.0.date".to_string()), (error, "national_team_dates.europe".to_string())]);
        assert_eq!(of_the_world(&[("suspended_nations", r#"[{"nation": "rus", "from": 2022, "until": 2020}, {"nation": 7}]"#)]),
            [(error, "suspended_nations.1.nation".to_string()), (error, "suspended_nations.0.until".to_string())]);
    }

    /// The awards of a nation, each with what its kind goes by: from a competition of the kind that can give it, or of the whole
    /// nation, once each, and in the database.
    #[test]
    fn the_awards_of_a_nation() {
        let files = library();
        let (error, warning) = (Level::Error, Level::Warning);
        let of = |awards: &str, db: Option<&Database>| with(&files, "nation:eng", &[("awards", awards)], db).into_iter().filter(|f| f.1.starts_with("awards")).collect::<Vec<_>>();
        let found = |awards: &str| of(awards, None).into_iter().map(|f| (f.0, f.1)).collect::<Vec<_>>();
        assert_eq!(found(r#"[{"award": "A", "kind": "team_of_week", "competition": "eng_prm", "reputation": [4000, 500]},
            {"award": {"db": "B", "aliases": ["Be"]}, "kind": "player_of_year", "competition": "eng_prm", "national": true, "age": 21, "day": "05/04"},
            {"award": "C", "kind": "manager_of_month", "competition": "eng_prm", "months": [8, 5]}, {"award": "D", "kind": "player_of_month", "months": [8, 5]},
            {"award": "E", "kind": "player_of_year", "players": "nationals", "matches": "calendar_year", "by": "personality", "day": "30/12"},
            {"award": "F", "kind": "player_of_year", "competition": "eng_fa_cup", "by": "goals", "day": "20/05"}]"#), []);
        // the kind and the numbers
        assert_eq!(found(r#"[{"award": "A", "kind": "team", "competition": "eng_prm"}, {"award": "B", "kind": "team_of_week", "competition": "eng_prm", "reputation": [4000, 50000]}, {"award": "C", "kind": "player_of_month", "months": [8, 13]}]"#),
            [(error, "awards.0.kind".to_string()), (error, "awards.1.reputation.1".to_string()), (error, "awards.2.months.1".to_string())]);
        // no name, the same one again, no day, a member of another kind, and two that do not go together
        assert_eq!(found(r#"[{"kind": "team_of_week", "competition": "eng_prm"}, {"award": "A", "kind": "player_of_year"}, {"award": "a", "kind": "team_of_week", "competition": "eng_prm"},
            {"award": "B", "kind": "manager_of_year", "competition": "eng_prm", "day": "30/05", "by": "goals"}, {"award": "C", "kind": "player_of_year", "day": "30/05", "by": "man_of_match"}]"#),
            [(error, "awards.0".to_string()), (error, "awards.1".to_string()), (error, "awards.2.award".to_string()), (warning, "awards.3.by".to_string()), (error, "awards.4.by".to_string())]);
        // a manager is of a league
        assert!(of(r#"[{"award": "A", "kind": "manager_of_year", "competition": "eng_fa_cup", "day": "30/05"}]"#, None).iter().any(|f| f.1 == "awards.0.competition" && f.2.contains("is of a league")));
        let here = folder("awards", CLUBS);
        let db = Database::open(&here.0).unwrap();
        let told = of(r#"[{"award": "Golden Shoe", "kind": "player_of_month", "months": [8, 5]}, {"award": {"db": "X", "aliases": ["golden shoe"]}, "kind": "player_of_month", "months": [8, 5]}, {"award": "Y", "kind": "player_of_month", "months": [8, 5]}]"#, Some(&db));
        assert!(matches!(&told[..], [(Level::Warning, at, text)] if at == "awards.2.award" && text.contains("nobody wins it")), "{told:#?}");
    }

    #[test]
    fn a_new_nations_ruling_bodies() {
        let mut files = library();
        let file = |text: &str| Json::parse(&format!(r#"{{"format": "cm0102-central", "version": 2, {text}}}"#)).unwrap();
        let cup = |id: &str, nation: &str, body: &str| (id.to_string(), file(&format!(r#""kind": "competition", "id": "{id}", "identity": {{"nation": "{nation}", "db": "x"}}, "constructor": {{"discipline": "{body}"}}"#)));
        let mut body = files.iter().find(|f| f.0 == "nation:cro").unwrap().1.at("discipline.0").clone();
        files.push(("nation:chi".to_string(), file(r#""kind": "nation", "id": "chi", "like": "cro""#)));
        files.push(("nation:per".to_string(), file(r#""kind": "nation", "id": "per", "like": "cro""#)));
        assert!(files.last_mut().unwrap().1.set("discipline", vec![body.clone(), { body.remove("rule_set"); body.set("id", "cup"); body }]));
        files.extend([cup("chi_a", "chi", "national"), cup("chi_b", "chi", "cup"), cup("per_a", "per", "cup"), cup("per_b", "per", "league")]);
        let found: Vec<_> = of(&files, &|k| k.contains("chi") || k.contains("per_") || k == "nation:per", None, Lang::En).into_iter()
            .filter(|f| f.path.contains("discipline")).map(|f| (f.file, f.path)).collect();
        assert_eq!(found, [("nation:per", "discipline.0.rule_set"), ("chi_b", "constructor.discipline"), ("per_b", "constructor.discipline")].map(|x| (x.0.to_string(), x.1.to_string())));
    }

    /// A file may hold only what it changes of the original's: the rest of it is not missing, and it is checked with the rest.
    #[test]
    fn a_part_of_a_file() {
        let found = |text: &str| {
            let doc = Json::parse(&format!(r#"{{"format": "cm0102-central", "kind": "competition", {text}}}"#)).unwrap();
            let mut files = library();
            let at = files.iter().position(|f| Some(f.0.as_str()) == doc.get("id").str()).unwrap();
            files[at].1 = doc;
            let key = files[at].0.clone();
            of(&files, &|k| k == key, None, Lang::Pt).into_iter().map(|f| (f.level, f.path, f.message)).collect::<Vec<_>>()
        };
        assert_eq!(found(r#""version": 2, "id": "eng_prm", "rules": {"bench": 7}"#), []);
        // what the original's file is warned of is not theirs to be told: a cup that may be turned off, 31 April
        assert_eq!(found(r#""version": 2, "id": "eng_fa_cup", "rules": {"subs": 5}"#), []);
        assert_eq!(found(r#""version": 2, "id": "jap_j2", "rules": {"points_win": 2}"#), []);
        let written = found(r#""version": 2, "id": "eng_fa_cup", "entrants": [{"from": "eng_fa_trophy", "winner": true}]"#);
        assert!(written.iter().any(|f| f.1 == "entrants.0.from" && f.2.contains("pode ser desligada")), "{written:#?}");
        let without = found(r#""id": "eng_prm", "rules": {"bench": 7}"#);
        assert!(without.len() == 1 && without[0].0 == Level::Warning && without[0].1 == "version" && without[0].2.contains("é lido como versão 2"), "{without:#?}");
        let clubs = found(r#""version": 2, "id": "eng_prm", "table": {"clubs": 22}"#);
        assert!(clubs.iter().any(|f| f.1 == "calendar.rounds" && f.2.contains("Há 38 rodadas, e 22 clubes")), "{clubs:#?}");
        let rounds = found(r#""version": 2, "id": "eng_charity", "stages": [{"rounds": []}]"#);
        assert!(rounds.iter().any(|f| f.0 == Level::Warning && f.1.starts_with("stages.0") && f.2.contains("O jogo joga 1 rodadas aqui, e o arquivo tem 0")), "{rounds:#?}");
    }

    /// What a file of the players' own says of itself, and what comes out of it: `text` is what goes after the header.
    fn new_file(id: &str, kind: &str, text: &str) -> Vec<(Level, String, String)> {
        let mut files = library();
        let doc = Json::parse(&format!(r#"{{"format": "cm0102-central", "version": 2, "kind": "{kind}", "id": "{id}"{text}}}"#)).unwrap();
        let key = key_of(&doc).unwrap();
        files.push((key.clone(), doc));
        of(&files, &|k| k == key, None, Lang::En).into_iter().map(|f| (f.level, f.path, f.message)).collect()
    }

    /// A file with only its header lacks everything the game needs of a competition, or of a nation.
    #[test]
    fn a_new_file_says_what_it_is() {
        let says = |at: &str, text: &str| vec![(Level::Error, at.to_string(), text.to_string())];
        assert_eq!(new_file("eng_prem", "competition", ""), says("class.type", "The file has to say: Type and modes > Type, Identity > Competition in the database, Identity > Nation. \
            The original library has no \"eng_prem\" to take it from. Did you mean \"eng_prm\"?"));
        assert!(new_file("bra_serie_a", "competition", "")[0].2.ends_with("The original library has no \"bra_serie_a\" to take it from."));
        assert_eq!(new_file("qqq", "nation", ""), says("identity.db", "The file has to say: Identity > Nation in the database. The original library has no \"qqq\" to take it from."));
        let nobody = (Level::Warning, "entrants".to_string(), "Nobody enters: say where the clubs come from.".to_string());
        assert_eq!(new_file("qqq", "competition", r#", "new_competition": {"name": "Q"}, "identity": {"confederation": "uefa"}, "class": {"type": "cup"}"#), [nobody]);
        let twice = new_file("qqq", "competition", r#", "new_competition": {"name": "english FA Cup"}, "identity": {"confederation": "uefa"}, "class": {"type": "cup"}"#);
        assert!(twice.iter().any(|(level, at, why)| *level == Level::Error && at == "identity.db" && why.starts_with("The competition eng_fa_cup has this name too")), "{twice:?}");
        let league = new_file("qqq", "competition", r#", "new_competition": {"name": "Q"}, "identity": {"confederation": "uefa"}, "class": {"type": "league"}"#);
        assert!(league.iter().any(|(level, at, why)| *level == Level::Error && at == "class.type" && why.starts_with("A league is of one nation")), "{league:?}");
    }

    /// A competition of national teams is of no country, and its bans are the ones a national team serves.
    #[test]
    fn national_teams() {
        let told = |identity: &str, more: &str| {
            let text = format!(r#", "new_competition": {{"name": "Q"}}, "identity": {{{identity}}}, "class": {{"type": "group_cup"}}, "rules": {{"club_type": 4}}, "entrants": [{{"from": "fifa_world_cup", "winner": true}}]{more}"#);
            new_file("qqq", "competition", &text).into_iter().filter(|f| f.0 == Level::Error).map(|f| f.1).collect::<Vec<_>>()
        };
        assert_eq!(told(r#""confederation": "concacaf""#, ""), [""; 0]);
        assert_eq!(told(r#""confederation": "concacaf""#, r#", "constructor": {"discipline": 0}"#), [""; 0]);
        assert_eq!(told(r#""confederation": "concacaf""#, r#", "constructor": {"discipline": "own"}"#), ["constructor.discipline"]);
        assert_eq!(told(r#""nation": "eng""#, r#", "constructor": {"discipline": 1}"#), ["identity.nation", "constructor.discipline"]);
        // every so many years
        let cycle = |cycle: &str| told(r#""confederation": "concacaf""#, &format!(r#", "calendar": {{"cycle": {cycle}}}"#));
        assert_eq!((cycle(r#"{"every": 1}"#), cycle(r#"{"every": 2}"#), cycle(r#"{"every": 2, "first": 2003}"#)), (vec![], vec!["calendar.cycle.first".to_string(), "dates.setup".to_string()], vec!["dates.setup".to_string()]));
        assert_eq!(told(r#""confederation": "concacaf""#, r#", "calendar": {"cycle": {"every": 4, "first": 2002}}, "dates": {"setup": "01/02"}"#), [""; 0]);
    }

    /// The original's national teams in the hub's shape: no error in any, everyone who asks for the finals takes the qualifying ones,
    /// and the finals have as many places as teams, whatever nations are exempt.
    #[test]
    fn the_national_teams_the_hub_plays() {
        use crate::entrants::in_year;
        use crate::season::overlay;
        use crate::sides::{complete, taken};
        let files = library();
        let shaped: Vec<&str> = files.iter().filter(|(_, f)| f.has("by_data")).map(|(k, _)| k.as_str()).collect();
        assert_eq!(shaped.len(), 16, "{shaped:?}");
        for id in &shaped {
            let found = with(&files, id, &[("engine", r#""data""#)], None);
            assert!(found.iter().all(|f| f.0 != Level::Error), "{id}: {found:?}");
            let family = found.iter().any(|f| f.1 == "engine" && f.2.contains("one engine"));
            assert_eq!(family, crate::pack::FAMILIES.iter().any(|f| f.contains(id)), "{id}: {found:?}");
        }
        let played = |id: &str| { let mut f = overlay(original(id).unwrap(), &Json::parse(r#"{"engine": "data"}"#).unwrap()); complete(&mut f); f };
        // the first edition of a career that begins in 2001, as the original's code has it: the qualifying of 2000 is of the real finals
        // of 2002, whose teams the file has
        let start = Day::new(1, 1, 2001);
        let first = |f: &Json| (0..).map(|k| edition(f, start).unwrap() + k * every(f)).find(|year| set_up_on(f, *year).unwrap() > start && f.get("entrants").arr().iter().any(|s| in_year(s, *year as i64)));
        for id in &shaped {
            let year = match *id {
                "conmebol_copa_america" | "ofc_club_championship" => 2001,
                "fifa_world_cup" | "caf_african_nations_cup" | "ofc_nations_cup" | "uefa_euro_qualifying" => 2002,
                "fifa_club_world_championship" | "fifa_confederations_cup" => 2003,
                _ => 2004,
            };
            assert_eq!(first(&played(id)), Some(year), "{id}");
        }
        // how many each section sends, by how many of its nations are exempt
        let sends = |id: &str, exempt: usize| {
            let (f, facts) = (played(id), [vec![], vec!["one_exempt"], vec!["two_or_more_exempt"]][exempt].clone());
            let season = Season { year: 2004, facts, ..Season::default() };
            let finals = played(if id.starts_with("fifa") { "fifa_world_cup" } else { "uefa_euro" });
            taken(&finals, id, 2004).into_iter().filter(|side| match Side::read(side).unwrap() {
                Side { list: List::StageBand(k, 5), nth, .. } => nth as i64 <= stage_value(&f, stage_at(&f, k as i32, false).unwrap().0, "rounds", &season).unwrap().at("0.teams.1").int().unwrap(),
                Side { list: List::StageBand(k, 0), nth, .. } => nth as i64 <= stage_value(&f, stage_at(&f, k as i32, true).unwrap().0, "places", &season).unwrap().get("direct").int().unwrap(),
                Side { list: List::Band(0), nth, .. } => nth as i64 <= value(&f, "rules.promotion.direct", &season).unwrap().int().unwrap(),
                _ => true,
            }).count()
        };
        let of = |id: &str| [0, 1, 2].map(|exempt| sends(id, exempt));
        assert_eq!((of("fifa_wcq_europe"), of("fifa_wcq_africa"), of("fifa_wcq_south_america"), of("fifa_wcq_concacaf")), ([14, 13, 12], [5, 4, 3], [4, 3, 2], [3, 2, 1]));
        assert_eq!((of("fifa_wcq_asia"), of("fifa_wcq_oceania"), of("uefa_euro_qualifying")), ([5, 3, 3], [1, 1, 1], [15, 15, 14]));
        // the sides of a knockout are as many as its first round takes, in every case
        for id in &shaped {
            let f = played(id);
            for facts in [vec![], vec!["one_exempt"], vec!["two_or_more_exempt"]] {
                let season = Season { year: 2004, facts, ..Season::default() };
                for (k, stage) in f.get("stages").arr().iter().enumerate().filter(|(_, s)| s.get("type").str() == Some("knockout")) {
                    let of = |m: &str| stage_value(&f, k, m, &season).unwrap_or_else(|| panic!("{id} {k} {m}"));
                    assert_eq!(of("sides").arr().len() as i64, of("rounds").at("0.teams.2").int().unwrap(), "{id} {k} {stage:?}");
                }
            }
        }
    }

    /// The best of the groups against the first ones of each: only where the game keeps the matches between two teams.
    #[test]
    fn compared_against_the_first() {
        let told = |ties: &str| {
            let text = format!(r#", "new_competition": {{"name": "Q"}}, "identity": {{"confederation": "uefa"}}, "class": {{"type": "group_cup"}}, "rules": {{"club_type": 4}}, "entrants": [{{"from": {{"confederation": "uefa"}}}}],
                "stages": [{{"type": "groups", "stage": [-1, 0], "count": 2, "size": [4, 3], "best_against": 3, "tiebreaks": [{ties}]}}]"#);
            new_file("qqq", "competition", &text).into_iter().filter(|f| f.1.contains("best_against")).map(|f| (f.0, f.1)).collect::<Vec<_>>()
        };
        assert_eq!(told(r#""goal_difference", "head_to_head""#), []);
        assert_eq!(told(r#""goal_difference""#), [(Level::Error, "stages.0.best_against".to_string())]);
        // or by the matches each played
        let by = |word: &str| with(&library(), "eng_first", &[("engine", r#""data""#), ("stages.0.best_by", word)], None).into_iter().filter(|f| f.1.contains("best_by")).count();
        assert_eq!((by(r#""average""#), by(r#""points""#), by(r#""mean""#)), (0, 0, 1));
    }

    /// The places of other competitions: over when this one is set up. Of the last edition of this one, in a cup with groups alone.
    #[test]
    fn places_of_another_competition() {
        let told = |kind: &str, setup: &str, side: &str| {
            let one = |id: &str, kind: &str, first: i32, setup: &str, dates: [&str; 2], entrants: &str| Json::parse(&format!(r#"{{"format": "cm0102-central", "version": 2, "kind": "competition", "id": "{id}",
                "new_competition": {{"name": "{id}"}}, "identity": {{"confederation": "ofc"}}, "class": {{"type": "{kind}"}}, "rules": {{"club_type": 4}}, "calendar": {{"cycle": {{"every": 2, "first": {first}}}}},
                "dates": {{"setup": "{setup}"}}, "entrants": [{entrants}], "stages": [{{"type": "groups", "rounds": [{{"date": "{}", "year": 0}}, {{"date": "{}", "year": 0}}]}}]}}"#, dates[0], dates[1])).unwrap();
            let mut files = library();
            files.push(("ofc_q".into(), one("ofc_q", "group_cup", 2002, "01/02", ["01/03", "10/11"], r#"{"from": {"confederation": "ofc"}}"#)));
            files.push(("ofc_f".into(), one("ofc_f", kind, 2003, setup, ["01/07", "20/07"], &format!(r#"{{"places": ["{side}"]}}, {{"from": {{"confederation": "ofc"}}, "exclude": {{"places": ["ofc_q:9"]}}}}"#))));
            of(&files, &|k| k == "ofc_f", None, Lang::En).into_iter().filter(|f| f.path.contains("places") && f.level == Level::Error).map(|f| (f.level, f.path)).collect::<Vec<_>>()
        };
        let wrong = vec![(Level::Error, "entrants.0.places.0".to_string())];
        assert_eq!(told("group_cup", "01/03", "ofc_q:1"), []);
        assert_eq!(told("group_cup", "01/11", "ofc_q:1"), wrong, "the last match is on the 10th");
        assert_eq!(told("group_cup", "01/03", "ofc_z:1"), wrong);
        assert_eq!(told("group_cup", "01/03", "first"), wrong);
        assert_eq!((told("group_cup", "01/03", "stage:0:1"), told("cup", "01/03", "stage:0:1")), (vec![], wrong));
    }

    /// The hosts are of an edition there is, played in its year, and a source of hosts has where to take them from.
    #[test]
    fn the_hosts() {
        let told = |year: i32, entrants: &str, hosts: &str| {
            let text = format!(r#", "new_competition": {{"name": "Q"}}, "identity": {{"confederation": "concacaf"}}, "class": {{"type": "group_cup"}}, "rules": {{"club_type": 4}}, "entrants": [{entrants}],
                "calendar": {{"cycle": {{"every": 2, "first": 2003}}}}, "dates": {{"setup": "01/03"}}, "hosts": {{"editions": [{hosts}]}},
                "stages": [{{"type": "groups", "stage": -1, "count": 1, "size": 2, "legs": 1, "rounds": [{{"date": "07/01", "year": {year}, "weekday": null, "slot": "evening", "tv": []}}]}}]"#);
            new_file("qqq", "competition", &text).into_iter().filter(|f| f.1.contains("hosts")).map(|f| (f.0, f.1)).collect::<Vec<_>>()
        };
        let mexico = r#"{"year": 2003, "bids": [["Mexico"]], "status": "fixed"}"#;
        let one = |level: Level, path: &str| vec![(level, path.to_string())];
        assert_eq!(told(0, r#"{"hosts": true}, {"from": {"confederation": "concacaf"}, "exclude": [{"hosts": {"of": "fifa_world_cup", "years": 2}}]}"#, mexico), []);
        assert_eq!(told(1, r#"{"hosts": true}"#, mexico), one(Level::Warning, "hosts.editions"));
        assert_eq!(told(0, r#"{"hosts": true}"#, &mexico.replace("2003", "2004")), one(Level::Warning, "hosts.editions.0.year"));
        assert_eq!(told(0, r#"{"hosts": true}"#, ""), one(Level::Error, "entrants.0.hosts"));
        assert_eq!(told(0, r#"{"nations": ["Mexico"], "exclude": {"hosts": {"of": "eng_prm"}}}"#, mexico), one(Level::Error, "entrants.0.exclude.hosts"));
    }

    /// A number of clubs said by group is not divided by the groups again.
    #[test]
    fn clubs_by_group() {
        let league = |clubs: i64, rounds: usize| {
            let rounds = vec![r#"{"date": "10/08", "weekday": "sat", "slot": "afternoon", "year": 0}"#; rounds].join(", ");
            let text = format!(r#", "identity": {{"db": "New League", "nation": "bra"}}, "class": {{"type": "league"}}, "table": {{"clubs": {clubs}, "clubs_per": "group"}},
                "groups": {{"count": 2}}, "rules": {{"legs": 2, "promotion": {{"direct": 1, "relegated": 2}}}}, "calendar": {{"rounds": [{rounds}]}}"#);
            new_file("new_league", "competition", &text)
        };
        assert_eq!((league(10, 18), league(9, 18)), (vec![], vec![]));
        let short = league(10, 17);
        assert!(short.len() == 1 && short[0].0 == Level::Error && short[0].2.contains("There are 17 rounds, and 10 clubs (legs: 2) need 18"), "{short:#?}");
    }

    /// A table whose clubs do not all meet: a cup of one group of 36, and a league of 16.
    #[test]
    fn who_meets_whom() {
        let days = |n: usize| vec![r#"{"date": "10/08", "weekday": "sat", "slot": "afternoon", "year": 0}"#; n].join(", ");
        let cup = |opponents: &str, clubs: usize, more: &str, rounds: usize| {
            let text = format!(r#", "new_competition": {{"name": "Q"}}, "identity": {{"confederation": "uefa"}}, "class": {{"type": "group_cup"}}, "entrants": [{{"from": {{"outside_divisions": true}}, "order": "strength", "count": {clubs}}}],
                "rules": {{"bench": 5}}, "stages": [{{"type": "groups", "stage": -1, "count": 1, "size": {clubs}, "legs": 1, "opponents": {opponents}{more}, "rounds": [{}]}}]"#, days(rounds));
            new_file("qqq", "competition", &text)
        };
        let league = |opponents: &str, more: &str, rounds: usize| {
            let text = format!(r#", "identity": {{"db": "New League", "nation": "bra"}}, "class": {{"type": "league"}}, "table": {{"clubs": 16, "opponents": {opponents}}},
                "rules": {{"promotion": {{"direct": 1, "relegated": 2}}{more}}}, "calendar": {{"rounds": [{}]}}"#, days(rounds));
            new_file("new_league", "competition", &text)
        };
        let sp = r#"{"pots": 4, "sort": "last_season", "matrix": [[3, 2, 2, 1], [2, 3, 1, 2], [2, 1, 3, 2], [1, 2, 2, 3]]}"#;
        let pots = r#"{"pots": 4, "sort": "strength", "apart": ["nation"], "of_a_nation": 2}"#;
        assert_eq!((cup(pots, 36, r#", "games_per_club": 8"#, 8), league(sp, r#", "legs": 1"#, 8), league(r#"{"groups": 4}"#, r#", "legs": 1, "games_per_club": 12"#, 12)), (vec![], vec![], vec![]));
        let one = |found: Vec<(Level, String, String)>, level: Level, at: &str, text: &str| assert!(found.len() == 1 && found[0].0 == level && found[0].1 == at && found[0].2.contains(text), "{found:#?}");
        one(cup(pots, 36, r#", "games_per_club": 7"#, 7), Level::Error, "stages.0.opponents", "There are no such matches for 36 clubs: each club has the same matches against each pot");
        one(cup(pots, 36, "", 8), Level::Error, "stages.0.opponents", "There are no such matches for 36 clubs");
        one(cup(pots, 35, r#", "games_per_club": 8"#, 8), Level::Error, "stages.0.opponents", "for 35 clubs: the clubs are an even number");
        one(cup(pots, 36, r#", "games_per_club": 8"#, 7), Level::Error, "stages.0.rounds", "There are 7 rounds, and 36 clubs (legs: 1) need 8");
        one(cup(pots, 36, r#", "games_per_club": 8, "tiebreaks": ["head_to_head"]"#, 8), Level::Warning, "stages.0.opponents", "the head-to-head tells nothing");
        one(league(sp, r#", "legs": 1"#, 7), Level::Error, "calendar.rounds", "There are 7 rounds, and 16 clubs (legs: 1) need 8");
        one(league(sp, r#", "legs": 1"#, 9), Level::Warning, "calendar.rounds", "There are 9 rounds, and 16 clubs (legs: 1) need 8");
        one(league(sp, r#", "legs": 2"#, 8), Level::Error, "table.opponents", "two of them meet once at most");
        one(league(r#"{"groups": 3}"#, r#", "legs": 1"#, 15), Level::Error, "table.opponents", "each pot or group has as many as the others");
        // the guests of a group, always away, and a point more for who wins the shoot-out
        assert_eq!(cup(r#"{"guests": 1}"#, 4, r#", "games_per_club": 3"#, 3), []);
        one(cup(r#"{"guests": 4}"#, 4, r#", "games_per_club": 3"#, 3), Level::Error, "stages.0.opponents.guests", "Somebody has to play at home: the table has 4 clubs.");
        assert_eq!(league(sp, r#", "legs": 1, "word_ab": 1, "points_shootout": 2"#, 8), []);
        // more tie-breaks than the game's table holds, the cards and the lots
        assert_eq!(league(sp, r#", "legs": 1, "tiebreaks": ["wins", "goal_difference", "goals_for", "away_goals", "fewest_reds", {"by": "fewest_cards", "red": 4}, "lots"]"#, 8), []);
        assert!(league(sp, r#", "legs": 1, "tiebreaks": ["wins", {"by": "cards"}]"#, 8).iter().any(|f| f.0 == Level::Error && f.1.starts_with("rules.tiebreaks")));
        one(league(sp, r#", "legs": 1, "points_shootout": 2"#, 8), Level::Warning, "rules.word_ab", "do not go to penalties");
        assert!(league(r#"{"groups": 4, "against": "other_group"}"#, r#", "legs": 1"#, 12).iter().any(|f| f.1 == "table.opponents.against" && f.2.contains("Did you mean \"other_groups\"?")));
    }

    /// The groups inside a league's one table, the stage that shows them, and the ties that come from them: who hosts by the
    /// season so far, a series, a draw from pots.
    #[test]
    fn groups_inside_a_table_and_the_ties_after() {
        let days = vec![r#"{"date": "10/01", "weekday": "sun", "slot": "afternoon", "year": 0}"#; 6].join(", ");
        let tie = |teams: &str, bits: &str, pairing: &str, draw: &str| format!(r#"{{"draw": {{"date": "{draw}", "weekday": "mon", "year": 0}}, "match": {{"date": "{}", "weekday": "sun", "slot": "afternoon", "year": 0}},
            "home": 0, "name": 130, "bits": {bits}, "match_category": 6, "teams": {teams}, "pairing": {pairing}, "prizes": [0, 0, 0]}}"#, if draw == "05/03" { "10/03" } else { "10/04" });
        let league = |shown: &str, knockout: &str, rounds: &str| {
            let text = format!(r#", "identity": {{"db": "New League", "nation": "bra"}}, "class": {{"type": "league"}}, "table": {{"clubs": 12, "opponents": {{"groups": 2, "sort": "drawn"}}}},
                "rules": {{"legs": 1, "promotion": {{"relegated": 2}}}}, "calendar": {{"rounds": [{days}]}}, "stages": [{{"type": "groups", "display_only": 1, {shown}}},
                {{"type": "knockout", "stage": 2, "decides": "title", {knockout}, "rounds": [{rounds}]}}]"#);
            new_file("new_league", "competition", &text)
        };
        let (groups, sides, two) = (r#""stage": [0, 1], "count": 2, "size": 6, "label_base": 1055, "places": {"direct": 2}, "bits": 40"#, r#""sides": ["group:1:1", "group:2:2", "group:2:1", "group:1:2"]"#, "[2, 1, 0, 0]");
        let ties = |bits: &str, pairing: &str, draw: &str| [tie("[4, 2, 4, 0]", bits, pairing, "05/03"), tie(two, bits, pairing, draw)].join(", ");
        let single = ties("[0, 513, 0]", "[0, 1, 0]", "11/03");
        assert_eq!(league(groups, sides, &single), []);
        assert_eq!(league(groups, &format!(r#"{sides}, "seeds": "campaign""#), &ties("[16, 513, 0]", "[0, 1, 0]", "11/03")), []);
        assert_eq!(league(groups, r#""pots": [["group:1:1", "group:2:1"], ["group:1:2", "group:2:2"]], "apart": ["group"], "seeds": "places""#, &ties("[8, 512, 1]", "[0, 2, 7]", "20/03")), []);
        assert_eq!(league(groups, sides, &ties("[0, 561, 49, 33]", "[0, 2, 7]", "28/03")), []);
        let one = |found: Vec<(Level, String, String)>, level: Level, at: &str, text: &str| assert!(found.len() == 1 && found[0].0 == level && found[0].1 == at && found[0].2.contains(text), "{text}: {found:#?}");
        use Level::*;
        one(league(r#""stage": [0, 1, 2], "count": 3"#, &sides.replace("group:1:2", "table:3"), &single), Error, "stages.0.stage", "The table has 2 groups inside, and here they are 3.");
        one(league(&groups.replace(r#""direct": 2"#, r#""direct": 2, "relegated": 1"#), sides, &single), Error, "stages.0.places.relegated", "These groups are only shown");
        one(league(groups, &sides.replace("group:1:2", "group:3:1"), &single), Error, "stages.1.sides.3", "\"group:3:1\" is of group 3, and there are 2 groups.");
        one(league(groups, &sides.replace("group:1:2", "group:1:7"), &single), Error, "stages.1.sides.3", "\"group:1:7\" is place 7 of a table with 6 clubs.");
        one(league(groups, &sides.replace("group:1:2", "stage:0:group:1:1"), &single), Error, "stages.1.sides.3", "is of a group inside a table, and that table has none");
        one(league(groups, sides, &ties("[24, 513, 0]", "[0, 1, 0]", "11/03").replacen("[24,", "[0,", 1)), Error, "stages.1.rounds.1.bits", "Round 2: the greater class at home, or the smaller one, not both.");
        one(league(groups, sides, &ties("[16, 513, 0]", "[0, 1, 0]", "11/03").replacen("[16,", "[0,", 1)), Warning, "stages.1.rounds.1.bits", "the clubs have none: give the stage its seeds");
        one(league(groups, &format!(r#"{sides}, "tree": true"#), &single.replacen("[0, 513, 0]", "[0, 1, 0]", 1).replace("[0, 513, 0]", "[0, 1, 0]").replacen("[0, 1, 0]", "[0, 513, 0]", 1)), Warning, "stages.1.rounds.1.bits", "the winners are drawn into it");
        one(league(groups, sides, &ties("[0, 561, 49, 33]", "[0, 2, 7]", "24/03")), Warning, "stages.1.rounds.1.draw", "before the third match of the one above it");
        one(league(groups, sides, &ties("[0, 561, 33, 33]", "[0, 2, 7]", "28/03").replacen("33, 33]", "49, 33]", 1)), Error, "stages.1.rounds.1.bits", "The best of three has two matches a tie");
        one(league(groups, r#""pots": [["group:1:1", "group:2:1", "group:1:3"], ["group:1:2"]]"#, &single), Error, "stages.1.pots", "two pots of as many clubs");
        one(league(groups, r#""pots": [["group:1:1", "group:2:1"]]"#, &single), Error, "stages.1.pots", "Teams named by stage 2: 2. Its rounds take 4.");
        one(league(groups, &format!(r#"{sides}, "apart": ["nation"]"#), &single), Error, "stages.1.apart", "Nothing is drawn here");
        // the two of a group in opposite halves, of a bracket that is not drawn again
        let halves = r#""pots": [["group:1:1", "group:2:1"], ["group:1:2", "group:2:2"]], "halves": ["group"], "apart": ["state"]"#;
        assert_eq!(league(groups, halves, &single), []);
        one(league(groups, halves, &single.replace("[2, 1, 0, 0]", "[2, 1, 0, 0 ]").replacen(r#""bits": [0, 513, 0], "match_category": 6, "teams": [2, 1, 0, 0 ]"#, r#""bits": [0, 1, 0], "match_category": 6, "teams": [2, 1, 0, 0]"#, 1)), Warning, "stages.1.halves", "Round 2 is drawn again");
        one(league(groups, &format!(r#"{sides}, "halves": ["group"]"#), &single), Error, "stages.1.halves", "Nothing is drawn here");
        one(league(groups, &halves.replace("\"state\"", "\"town\""), &single), Error, "stages.1.apart.0", "unknown word");
        let table = new_file("new_league", "competition", &format!(r#", "identity": {{"db": "New League", "nation": "bra"}}, "class": {{"type": "league"}}, "table": {{"clubs": 4}}, "rules": {{"legs": 1}}, "calendar": {{"rounds": [{days}]}},
            "stages": [{{"type": "league", "stage": 0, "sides": {{"drawn": ["table:1", "table:2"], "halves": ["state"]}}, "rounds": [{{"date": "10/04", "weekday": "sun", "slot": "afternoon", "year": 0}}]}}]"#));
        assert!(table.iter().any(|f| f.0 == Error && f.1 == "stages.0.sides.halves" && f.2.contains("Only a knockout has halves")), "{table:#?}");
        // the best against the worst: of the ones that play the first round
        assert_eq!(league(groups, &format!(r#"{sides}, "cross": "campaign""#), &single), []);
        one(league(groups, &format!(r#"{sides}, "cross": "somada""#), &single), Error, "stages.1.cross", "\"somada\" puts nobody in order here");
        // the campaign without a stage before it
        let without = |member: &str, n: i64| league(groups, &format!(r#"{sides}, "{member}": {{"by": "campaign", "without": [{n}]}}"#), &single);
        assert_eq!((without("cross", -1), without("seeds", 1)), (vec![], vec![]));
        one(without("seeds", 2), Error, "stages.1.seeds.without.0", "leaves out stage 2, which is not played before this one");
        one(league(groups, &format!(r#"{sides}, "cross": "places""#), &[("[2, 1, 2, 0]", "05/03"), ("[2, 1, 1, 2]", "11/03"), ("[2, 1, 1, 3]", "11/03")].map(|(teams, draw)| tie(teams, "[0, 513, 0]", "[0, 1, 0]", draw)).join(", ")), Error, "stages.1.cross", "make a stage of each round");
        one(league(groups, r#""sides": {"drawn": [["group:1:1", "group:2:1"], ["group:1:2", "group:2:2"]], "apart": ["group"], "most": {"default": 2}}"#, &single), Error, "stages.1.sides.most", "put \"confederation\" in \"apart\"");
        let cup = |stage: &str, class: &str| new_file("new_cup", "competition", &format!(r#", "new_competition": {{"name": "New Cup"}}, "identity": {{"nation": "bra"}}, "class": {{"type": "cup"}}, "table": {{"clubs": 4}},
            "stages": [{{"type": "knockout", "stage": -1{stage}, "rounds": [{}]}}], "entrants": [{{"from": "bra_nat_first", "count": 4{class}}}]"#, ties("[8, 513, 0]", "[0, 1, 0]", "11/03")));
        assert_eq!(cup("", r#", "class": 1"#), []);
        assert_eq!(cup("", "").iter().filter(|f| f.2.contains("the clubs have none")).count(), 2);
        one(cup(r#", "seeds": "places""#, r#", "class": 1"#), Warning, "stages.0.seeds", "It does nothing in a cup");
        one(cup(r#", "seeds": "ranking""#, ""), Error, "stages.0.seeds", "There is no ranking to go by"); // its entrants have the classes it gives
    }

    /// A stage only clubs close in the table play: its own two, or two the file names. And extra time by the points, which leaves no
    /// draw without a winner.
    #[test]
    fn played_by_the_points() {
        let days = vec![r#"{"date": "10/01", "weekday": "sun", "slot": "afternoon", "year": 0}"#; 6].join(", ");
        let league = |sides: &str, teams: &str, more: &str| {
            let text = format!(r#", "identity": {{"db": "New League", "nation": "bra"}}, "class": {{"type": "league"}}, "table": {{"clubs": 6}}, "rules": {{"legs": 1, "promotion": {{"relegated": 1}}}}, "calendar": {{"rounds": [{days}]}},
                "stages": [{{"type": "knockout", "stage": 0, "decides": "relegation", "sides": [{sides}]{more}, "rounds": [{{"draw": {{"date": "05/03", "weekday": "mon", "year": 0}},
                "match": {{"date": "10/03", "weekday": "sun", "slot": "afternoon", "year": 0}}, "home": 0, "name": 130, "bits": [0, 512, 0], "match_category": 6, "teams": {teams}, "pairing": [0, 1, 0], "prizes": [0, 0, 0]}}]}}]"#);
            new_file("new_league", "competition", &text).into_iter().filter(|f| f.1.starts_with("stages.0")).map(|f| (f.0, f.1)).collect::<Vec<_>>()
        };
        let (two, one) = ((r#""table:4", "table:5""#, "[2, 1, 2, 0]"), |level: Level, at: &str| vec![(level, format!("stages.0.{at}"))]);
        assert_eq!(league(two.0, two.1, ""), one(Level::Warning, "rounds.0.bits.1"));
        let by_points = r#", "extra_time": "if_level""#;
        assert_eq!(league(two.0, two.1, by_points), []);
        assert_eq!(league(two.0, two.1, &format!(r#"{by_points}, "within_points": 4"#)), []);
        let four = (r#""table:2", "table:5", "table:3", "table:4""#, "[4, 2, 4, 0]");
        assert_eq!(league(four.0, four.1, &format!(r#"{by_points}, "within_points": 4"#)), one(Level::Error, "within_points"));
        let between = |sides: &str| league(four.0, four.1, &format!(r#"{by_points}, "within_points": {{"points": 14, "between": [{sides}]}}"#));
        assert_eq!((between(r#""table:2", "table:3""#), between(r#""table:2", "table:9""#), between(r#""table:2""#)), (vec![], one(Level::Error, "within_points.between.1"), one(Level::Error, "within_points")));
        assert_eq!(league(two.0, two.1, &format!(r#"{by_points}, "within_points": 201"#))[0].0, Level::Error);
        // and level on the tie-breaks: on all of them, or up to one the table has
        assert_eq!(["all", "points"].map(|level| league(two.0, two.1, &format!(r#"{by_points}, "within_points": 0, "level": "{level}""#))), [vec![], vec![]]);
        assert_eq!(league(two.0, two.1, &format!(r#"{by_points}, "level": "wins""#)), one(Level::Error, "level"));
        assert_eq!(league(four.0, four.1, &format!(r#"{by_points}, "level": "all""#)), one(Level::Error, "level"));
        assert_eq!(league(two.0, two.1, &format!(r#"{by_points}, "level": "coin""#)), one(Level::Error, "level"));
    }

    /// The matches between clubs level on everything, before the play-off: they give no place of their own, and are at places the table gives.
    #[test]
    fn played_by_the_level() {
        let days = vec![r#"{"date": "10/01", "weekday": "sun", "slot": "afternoon", "year": 0}"#; 6].join(", ");
        let told = |rule: i64, between: &str, level: &str| {
            let round = |day: &str, teams: &str| format!(r#"{{"draw": {{"date": "{day}/03", "year": 0}}, "match": {{"date": "{day}/03", "weekday": "sun", "slot": "afternoon", "year": 0}}, "home": 40, "name": 160, "bits": [0, 513, 0],
                "match_category": 5, "teams": {teams}, "pairing": [0, 1, 0], "prizes": [0, 0, 0]}}"#);
            let text = format!(r#", "identity": {{"db": "New League", "nation": "bra"}}, "class": {{"type": "league"}}, "table": {{"clubs": 6}}, "rules": {{"legs": 1, "bits": 3, "tiebreaks": ["goal_difference", "head_to_head", "lots"], "tiebreak_matches": {rule},
                "promotion": {{"direct": 1, "playoff_up": 2}}}}, "calendar": {{"rounds": [{days}]}}, "stages": [{{"type": "knockout", "stage": 9, "tie_matches": {{"between": {between}, "level": {level}}}, "rounds": [{}]}},
                {{"type": "knockout", "stage": 0, "decides": "promotion", "sides": ["table:playoff_up:1", "table:playoff_up:2"], "rounds": [{}]}}]"#, round("10", "[2, 1, 2, 0]"), round("20", "[2, 1, 2, 0]"));
            let doc = Json::parse(&format!(r#"{{"format": "cm0102-central", "version": 2, "kind": "competition", "id": "new_league"{text}}}"#)).unwrap();
            (moves(&doc), new_file("new_league", "competition", &text).into_iter().filter(|f| f.1.starts_with("stages.0") || f.1.ends_with("tiebreak_matches")).map(|f| (f.0, f.1)).collect::<Vec<_>>())
        };
        assert_eq!(told(0, r#"["title", "promotion", "playoff_up"]"#, r#""all""#), ((Some(0), Some(2)), vec![]));
        assert_eq!(told(0, r#"["title"]"#, r#""head_to_head""#).1, []);
        assert_eq!(told(0, r#"["promotion", "relegation"]"#, r#""all""#).1, [(Level::Warning, "stages.0.tie_matches.between.1".to_string())]);
        assert_eq!(told(0, r#"["title"]"#, r#""wins""#).1, [(Level::Error, "stages.0.tie_matches.level".to_string())]);
        assert_eq!(told(1, r#"["title"]"#, r#""all""#).1, [(Level::Error, "rules.tiebreak_matches".to_string())]);
    }

    /// A place kept for the first of some clubs: it counts as one team, and each of the clubs has to be somewhere.
    #[test]
    fn a_place_kept() {
        let told = |sides: &str| with(&library(), "eng_first", &[("engine", r#""data""#), ("stages.0.sides", sides)], None).into_iter().filter(|f| f.1.starts_with("stages.0.sides")).map(|f| (f.0, f.1)).collect::<Vec<_>>();
        let kept = |side: &str, without: &str| told(&format!(r#"["table:3", "table:4", "table:5", {{"first_of": ["table:6", "{side}"], "without": ["{without}"]}}]"#));
        assert_eq!(kept("table:7", "table:1"), []);
        assert_eq!(kept("table:7", "eng_cc_cup:1"), []);
        assert_eq!(kept("table:7", "eng_fa_cup:1"), [(Level::Warning, "stages.0.sides.3.without.0".to_string())], "its final comes after");
        assert_eq!((kept("table:25", "table:1"), kept("table:7", "eng_fa_cp:1")), (vec![(Level::Error, "stages.0.sides.3.first_of.1".to_string())], vec![(Level::Error, "stages.0.sides.3.without.0".to_string())]));
        assert_eq!(told(r#"["table:3", "table:4", {"first_of": ["table:5"]}]"#), [(Level::Error, "stages.0.sides".to_string())], "three teams for four places");
        // the stage waits for the places a source takes from another competition too
        let source = |place: &str| told(&format!(r#"["table:3", "table:4", "table:5", {{"from": "eng_fa_cup", "places": ["{place}"], "count": 1}}]"#));
        assert_eq!((source("eng_cc_cup:1"), source("eng_fa_cup:1")), (vec![], vec![(Level::Warning, "stages.0.sides.3.places.0".to_string())]));
        assert_eq!((source("table:6"), source("table:25")), (vec![], vec![(Level::Error, "stages.0.sides.3.places.0".to_string())]), "of this season");
        let kept = r#"["table:3", "table:4", "table:5", {"from": "eng_first", "places": ["table:6"], "if": {"not": {"from": "eng_first", "places": ["table:7"]}}, "count": 1}]"#;
        assert_eq!(told(kept), []);
    }

    /// The sides of a knockout after groups: eight groups of four, and then four (the stages of the Champions League).
    #[test]
    fn who_goes_from_the_groups_to_the_ties() {
        let sides = |sides: &str| {
            let mut doc = original("uefa_champions_league").unwrap().clone();
            assert!(doc.set("id", "new_cup") && doc.set("stages.3.sides", Json::parse(sides).unwrap()));
            of(&[("new_cup".to_string(), doc)], &|_| true, None, Lang::En).into_iter().filter(|f| f.path.starts_with("stages.3.sides")).map(|f| (f.level, f.message)).collect::<Vec<_>>()
        };
        assert_eq!(sides(r#"["g1:1", "g2:2", "g3:1", "g4:2", "g2:1", "g1:2", "g4:1", "g3:2"]"#), []);
        assert_eq!(sides(r#"["8:1", "9:2", "10:1", "11:2", "9:1", "8:2", "11:1", "10:2"]"#), []);
        assert_eq!(sides(r#"["g1:1", "g2:2", "g3:1", "g4:2", "g2:1", "g1:2", "g4:1", "campeao:new_cup@2"]"#), []);
        assert_eq!(sides(&format!("[{}]", [r#""g1:1""#; 8].join(", "))).len(), 1);
        let rest = r#""g2:2", "g3:1", "g4:2", "g2:1", "g1:2", "g4:1", "g3:2""#;
        for (one, level, text) in [
            ("g99:1", Level::Error, "\"g99:1\" is of group 99, and there are 4 groups."),
            ("g0:1", Level::Error, "is of group 0, and there are 4 groups."),
            ("g1:7", Level::Error, "\"g1:7\" is place 7 of a table with 4 clubs."),
            ("2:9", Level::Error, "\"2:9\" is place 9 of a table with 4 clubs."),
            ("12:1", Level::Error, "takes teams from stage 12, which is not played before this one"),
            ("g1:2", Level::Warning, "\"g1:2\" is there more than once"),
        ] {
            let found = sides(&format!(r#"["{one}", {rest}]"#));
            assert!(found.len() == 1 && found[0].0 == level && found[0].1.contains(text), "{one}: {found:#?}");
        }
    }

    /// The ranking of clubs: a list of its own or another competition's, where something goes by it.
    #[test]
    fn the_ranking_of_clubs() {
        let told = |ranking: &str, rest: &str| {
            let text = format!(r#", "new_competition": {{"name": "Q"}}, "identity": {{"confederation": "uefa"}}, "class": {{"type": "cup"}}, "ranking": {ranking}, "entrants": [{{"from": {{"rank": [1, 8], "of": "uefa"}}{rest}}}]"#);
            new_file("qqq", "competition", &text).into_iter().filter(|f| f.1.contains("ranking") || f.1.contains("order")).collect::<Vec<_>>()
        };
        let one = |found: Vec<(Level, String, String)>, level: Level, at: &str, says: &str| assert!(found.len() == 1 && found[0].0 == level && found[0].1 == at && found[0].2.contains(says), "{at} {says}: {found:#?}");
        let (list, by) = (r#"{"clubs": [{"club": "Real Madrid", "points": 144500}, {"club": {"name": "Liverpool", "id": 5}, "points": 130000}], "seasons": 5}"#, r#", "order": "ranking""#);
        assert_eq!(told(list, by), []);
        one(told("null", by), Level::Error, "entrants.0.order", "There is no ranking to go by");
        one(told(list, ""), Level::Warning, "ranking", "Nothing goes by this ranking");
        one(told(r#""uefa_cup""#, by), Level::Error, "ranking", "has no list of clubs with points");
        one(told(r#"{"clubs": [{"club": "Real Madrid", "points": 144.5}]}"#, by), Level::Error, "ranking.clubs.0.points", "is not in the form");
        // the national teams have the game's own
        let world_cup = with(&library(), "fifa_world_cup", &[("engine", r#""data""#), ("deal", r#"[{"sort": "ranking"}, {"pots": 8}]"#)], None);
        assert!(world_cup.iter().all(|f| !f.1.starts_with("deal")), "{world_cup:#?}");
    }

    /// The table of the best thirds: a word for each set of groups, and a side for each of its letters.
    #[test]
    fn the_table_of_the_thirds() {
        let told = |thirds: &str, sides: &str| {
            let text = format!(r#", "new_competition": {{"name": "Q"}}, "identity": {{"confederation": "uefa"}}, "class": {{"type": "group_cup"}}, "rules": {{"club_type": 4}}, "entrants": [{{"from": {{"confederation": "uefa"}}}}],
                "stages": [{{"type": "groups", "stage": [-1, 1], "count": 3, "size": 4}}, {{"type": "knockout", "stage": 2, "phase": 1, "sides": {sides}, "thirds": {thirds}}}]"#);
            new_file("qqq", "competition", &text).into_iter().filter(|f| f.1.contains("thirds")).collect::<Vec<_>>()
        };
        let sides = r#"["table:1", "thirds:1", "stage:0:1", "thirds:2"]"#;
        assert_eq!(told(r#"["BA", "CA", "CB"]"#, sides), []);
        for (thirds, sides, at, says) in [
            (r#"["BA", "CA", "CC"]"#, sides, "stages.1.thirds.2", "\"CC\" is not 2 different groups from A to C"),
            (r#"["BA", "CA", "CD"]"#, sides, "stages.1.thirds.2", "from A to C"),
            (r#"["BA", "CA"]"#, sides, "stages.1.thirds", "has 2 rows, for 2 sets of groups: 2 of 3 groups take 3"),
            (r#"["BA", "CA", "AC"]"#, sides, "stages.1.thirds", "has 3 rows, for 2 sets"),
            (r#"["BA", "CA", "CB"]"#, r#"["table:1", "thirds:1", "stage:0:1", "best:3:1"]"#, "stages.1.thirds", "its rows have 2, and the sides are: thirds:1."),
            ("null", sides, "stages.1.thirds", "its rows have 0, and the sides are: thirds:1, thirds:2."),
        ] {
            let found = told(thirds, sides);
            assert!(found.len() == 1 && found[0].0 == Level::Error && found[0].1 == at && found[0].2.contains(says), "{thirds} {sides}: {found:#?}");
        }
    }

    /// The rules of `rules`, wherever a file may write them: told exactly when the engine has no room for the value.
    #[test]
    fn the_engines_ranges() {
        let numbers = [-1, 0, 1, 2, 3, 9, 10, 20, 21, 42, 43, 255, 256, 32_767, 32_768, i64::from(i32::MAX), i64::from(i32::MAX) + 1].map(|n| n.to_string());
        let values: Vec<String> = numbers.into_iter().chain([r#""parent""#, "null", "[]", r#"["wins"]"#, r#"["wins", "drawn"]"#, r#"["wins", "wins", "wins", "wins", "wins"]"#, r#"{"share": 7}"#].map(str::to_string)).collect();
        let file = library().into_iter().find(|f| f.0 == "eng_first").unwrap().1;
        let blank = [("variants", r#"[{"from": 2001, "stages": [{}]}]"#), ("by_club_count", r#"{"9": {"stages": {"0": {}}}}"#), ("stages.0.variants", r#"[{"from": 2001}]"#)];
        for (rule, read) in RULES.iter().map(|r| (r, true)).chain(STRUCTURE.iter().map(|r| (r, false))) {
            let last = rule.path.rsplit('.').next().unwrap();
            let places = ["", "variants.0", "by_club_count.9"].map(|p| join(p, rule.path)).into_iter().chain(["stages.0", "stages.0.variants.0", "variants.0.stages.0", "by_club_count.9.stages.0"].map(|p| join(p, last)));
            let places: Vec<String> = places.collect();
            for text in &values {
                let (mut doc, v) = (file.clone(), Json::parse(text).unwrap());
                for (block, x) in blank {
                    assert!(doc.set(block, Json::parse(x).unwrap()));
                }
                let set: Vec<&String> = places.iter().filter(|p| doc.find(p) != Some(&v) && schema::find(&doc, p).is_some()).collect();
                assert!(set.len() > 1 && set.iter().all(|p| doc.set(p, v.clone())), "{} {text}", rule.path);
                let found = of(&[("eng_first".to_string(), doc)], &|_| true, None, Lang::En);
                for path in set {
                    let about: Vec<&Finding> = found.iter().filter(|f| f.path.strip_prefix(path.as_str()).is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))).collect();
                    let no_room = about.iter().any(|f| ["has no room for", "does not take", "the whole list stays out"].iter().any(|t| f.message.contains(t)));
                    match (rule.raw)(&v) {
                        Some(_) => assert!(!no_room, "{path} {text}\n{about:#?}"),
                        None => assert!(!about.is_empty() || !read && v.int().is_none(), "{path} {text}"),
                    }
                }
            }
        }
    }

    /// Every reason `rounds` gives, in Portuguese without a word of English.
    #[test]
    fn why_not() {
        for (en, pt) in [
            ("round 3: weekday \"x\"", "rodada 3: dia da semana \"x\""),
            ("round 3: time of day \"x\"", "rodada 3: horário \"x\""),
            ("round 3: a round without \"date\"", "rodada 3: uma rodada sem \"date\""),
            ("round 3: date \"30/02\"", "rodada 3: data \"30/02\""),
            ("round 3: \"home\" is 300 (from 0 to 255)", "rodada 3: \"home\" é 300 (de 0 a 255)"),
            ("round 3: \"matches\" is missing (from 0 to 4)", "rodada 3: \"matches\" falta (de 0 a 4)"),
            ("round 3: \"teams\" with a number out of range", "rodada 3: \"teams\" com um número fora da faixa"),
            ("the year-end reference round falls outside the cases (case 8)", "a rodada observada do fim do ano cai fora dos casos (caso 8)"),
            ("a segment without \"below\"", "uma parte sem \"below\""),
            ("the main table has 38 rounds, not 1 to 40", "a tabela principal tem 38 rodadas, não 1 a 40"),
            ("round 3: a match with a day of its own without \"weekday\"", "rodada 3: um jogo com dia próprio sem \"weekday\""),
            ("round 3: 9 matches with a day of their own, the game has room for 8", "rodada 3: 9 jogos com dia próprio, e o jogo tem lugar para 8"),
            ("round 3: a match day without \"time\"", "rodada 3: um dia de jogos sem \"time\""),
            ("round 3: a match day after the end of the list (\"code\": -1)", "rodada 3: um dia de jogos depois do fim da lista (\"code\": -1)"),
            ("the original's file: 38 rounds, the game has 40", "o arquivo do original: 38 rodadas, e o jogo tem 40"),
            ("36 rounds, the original's file has 38", "36 rodadas, o arquivo do original tem 38"),
            ("round 3: a third match needs the fourth number of \"bits\"", "rodada 3: um terceiro jogo precisa do quarto número de \"bits\""),
            ("round 3: matches on days of their own (0x100 of \"bits\") without \"match_days\"", "rodada 3: jogos em dias próprios (0x100 de \"bits\") sem \"match_days\""),
            ("a match of a round the stage does not have", "um jogo de uma rodada que a fase não tem"),
            ("the year-end reference round is not in the season's year", "a rodada observada do fim do ano não é do ano da temporada"),
        ] {
            assert_eq!((reason(en, Lang::Pt).as_str(), reason(en, Lang::En).as_str()), (pt, en));
        }
    }

    /// Numbers no file should have are told, and nothing is counted with them.
    #[test]
    fn absurd_numbers() {
        let files = library();
        for (key, path, value) in [
            ("eng_prm", "groups", r#"{"count": 1000000000}"#), ("eng_prm", "table.clubs", "-9e18"), ("eng_prm", "variants", r#"[{"from": 1e300, "until": -1e300}]"#),
            ("eng_prm", "rules.legs", "9999999999"), ("eng_prm", "identity.tier", "9223372036854775807"), ("eng_first", "stages.0.rounds.0.teams", "[1e18, 1e18, 1e18, 1e18]"),
            ("eng_first", "stages.0.sides", r#"["L:9-1", "L:99999999999", "7:v"]"#), ("hol_cup", "stages.0.groups", "1e12"), ("eng_prm", "by_club_count", r#"{"99999999999": {"table": 1}}"#),
        ] {
            assert!(!with(&files, key, &[(path, value)], None).is_empty(), "{key} {path}");
        }
    }

    /// Clubs, competitions and nations against a database (the small one of `database`).
    #[test]
    fn against_a_database() {
        let data = folder("validate", CLUBS);
        let mut db = Database::open(&data.0).unwrap();
        db.clubs[3].nation = -1;
        let file = |kind: &str, text: &str| Json::parse(&format!(r#"{{"format": "cm0102-central", "version": 2, "kind": "{kind}", {text}}}"#)).unwrap();
        let files = vec![
            ("nation:brz".to_string(), file("nation", r#""id": "brz", "identity": {"db": "Brazil"}, "clubs": [{"name": "Santos FC"}, {"name": "Leeds United"}], "b_teams": {"pairs": [["Santos FC", {"name": "Santos FC B", "aliases": ["Santos II"]}]]}"#)),
            ("nation:xxx".to_string(), file("nation", r#""id": "xxx", "identity": {"db": "Atlantis"}"#)),
            ("brz_a".to_string(), file("competition", r#""id": "brz_a", "identity": {"db": "Série A", "nation": "brz"}, "class": {"type": "league"}, "entrants": [{"clubs": [
                {"id": 0, "name": "Grêmio FC"}, "santos fc", {"name": "Leeds United"}, {"club": {"name": "Leeds United"}, "guest": true}, {"id": 5, "name": "Nacional"},
                {"name": "Atlantis FC", "aliases": ["Atlantis"]}, {"id": 1, "name": ""}, {"id": 3, "name": "O’Higgins"}]}], "groups": {"derbies": [["Leeds United", "Atlantis FC"]]}"#)),
            ("con_cup".to_string(), file("competition", r#""id": "con_cup", "identity": {"db": "No Cup", "db_aliases": ["Nor This"], "confederation": "conmebol"}, "class": {"type": "continental"},
                "entrants": [{"clubs": [{"name": "Leeds United"}, {"name": "Nacional"}]}]"#)),
            ("new_cup".to_string(), file("competition", r#""id": "new_cup", "identity": {"db": "New Cup", "nation": "brz"}, "new_competition": {"name": "New Cup"}, "class": {"type": "cup"}"#)),
            // where the clubs have to be from is not in the database, or is anywhere
            ("xxx_cup".to_string(), file("competition", r#""id": "xxx_cup", "identity": {"nation": "xxx"}, "new_competition": {"name": "X"}, "class": {"type": "cup"}, "entrants": [{"clubs": [{"id": 99, "name": "Nacional"}]}]"#)),
            ("ofc_cup".to_string(), file("competition", r#""id": "ofc_cup", "identity": {"confederation": "ofc"}, "new_competition": {"name": "O"}, "class": {"type": "cup"}, "entrants": [{"clubs": ["Santos FC"]}]"#)),
            ("all_cup".to_string(), file("competition", r#""id": "all_cup", "identity": {"confederation": "fifa"}, "new_competition": {"name": "A"}, "class": {"type": "cup"}, "entrants": [{"clubs": ["Santos FC"]}]"#)),
            // the options of a pack are for the clubs of their competitions
            ("bra".to_string(), file("pack", r#""id": "bra", "label": "B", "era": "2026", "files": [], "clubs": [{"id": 77, "name": "Of another database"}],
                "presets": [{"label": "x", "name": "x", "targets": ["brz_a"], "patch": {"entrants": [{"clubs": ["Leeds United", "Nobody", "Nacional"]}]}}]"#)),
        ];
        let found: Vec<_> = of(&files, &|_| true, Some(&db), Lang::En).into_iter().map(|f| (f.level, format!("{} {}", f.file, f.path), f.message)).collect();
        let expected = [
            (Level::Error, "nation:brz clubs.1", "\"Leeds United\" is a club of England, not of Brazil"),
            (Level::Warning, "nation:brz b_teams.pairs.0.1", "The club \"Santos FC B\" (nor \"Santos II\") is not in this database."),
            (Level::Error, "nation:xxx identity.db", "The nation \"Atlantis\" is not in this database."),
            (Level::Warning, "brz_a entrants.0.clubs.3.club", "\"Leeds United\" is in this list twice."),
            (Level::Error, "brz_a entrants.0.clubs.6", "The club has no name"),
            (Level::Error, "brz_a entrants.0.clubs.2", "\"Leeds United\" is a club of England, not of Brazil: mark it as a guest"),
            (Level::Warning, "brz_a entrants.0.clubs.4", "The ID 5 is not this club's in this database: \"Nacional\" was found by its name, with the ID 2."),
            (Level::Error, "brz_a entrants.0.clubs.5", "The club \"Atlantis FC\" (nor \"Atlantis\") is not in this database."),
            (Level::Error, "brz_a entrants.0.clubs.7", "\"O’Higgins\" is a club of no country in this database: the game goes without it"),
            (Level::Warning, "brz_a groups.derbies.0.1", "The club \"Atlantis FC\" is not in this database."),
            (Level::Error, "con_cup identity.db", "The competition \"No Cup\" is not in this database: give it one of the database's names"),
            (Level::Warning, "con_cup class.type", "Nobody plays a competition of this type from its file: the hub plays these: League, Cup, Super cup, Cup with groups."),
            (Level::Error, "con_cup entrants.0.clubs.0", "outside the continent of the competition"),
            (Level::Warning, "xxx_cup identity.nation", "Identity > Nation: Atlantis was not found in this database, so nothing was checked of where the clubs come from."),
            (Level::Warning, "xxx_cup entrants.0.clubs.0", "The ID 99 is not this club's in this database"),
            (Level::Warning, "xxx_cup entrants.0.clubs.0", "\"Nacional\" is the name of 2 clubs of this database"),
            (Level::Warning, "ofc_cup identity.confederation", "Identity > Confederation: OFC was not found in this database"),
            (Level::Error, "bra presets.0.patch.entrants.0.clubs.0", "\"Leeds United\" is a club of England, not of Brazil"),
            (Level::Warning, "bra presets.0.patch.entrants.0.clubs.1", "The club \"Nobody\" is not in this database."),
        ];
        assert_eq!(found.len(), expected.len(), "{found:#?}");
        for ((level, at, text), f) in expected.iter().zip(&found) {
            assert!(f.0 == *level && f.1 == *at && f.2.contains(text), "{at}\n{f:#?}");
        }
    }

    /// A competition only cited has its other names looked for too, and one of the original's that is not to be held may be missing.
    #[test]
    fn what_a_database_may_lack() {
        let here = folder("lack", CLUBS);
        let db = Database::open(&here.0).unwrap();
        let told = |key: &str, changes: &[(&str, &str)], at: &str| {
            let mut files = library();
            let doc = &mut files.iter_mut().find(|f| f.0 == key).unwrap().1;
            changes.iter().for_each(|(path, value)| assert!(doc.set(path, Json::parse(value).unwrap()), "{path}"));
            of(&files, &|k| k == key, Some(&db), Lang::En).into_iter().filter(|f| f.path == at).map(|f| f.level).collect::<Vec<_>>()
        };
        let (data, nobody) = (("engine", r#""data""#), ("entrants", "[]"));
        let cited = |names: &str| told("eng_prm", &[data, ("table.section", &format!(r#"{{"db": "Nothing"{names}}}"#))], "table.section.db");
        assert_eq!((cited(""), cited(r#", "db_aliases": ["No", "Nor this"]"#), cited(r#", "db_aliases": ["No", "English Cup"]"#)), (vec![Level::Warning], vec![Level::Warning], vec![]));
        let missing = |changes: &[(&str, &str)]| told("conmebol_mercosur", changes, "identity.db");
        assert_eq!((missing(&[]), missing(&[data]), missing(&[data, nobody])), (vec![Level::Error], vec![Level::Error], vec![Level::Warning]));
        // a division that leaves the ladder has no rounds to count
        let rounds = |above: &str| told("eng_prm", &[data, ("identity.db", "\"Série A\""), ("table.clubs", "null"), ("rules.league_above", above)], "calendar.rounds").len();
        assert_eq!((rounds("null"), rounds("{\"db\": \"Série A\"}")), (1, 0));
    }

    /// A competition of youth teams makes the ones of the clubs the database lacks, and says where its matches are.
    #[test]
    fn a_competition_of_youth_teams() {
        let data = folder("youth", CLUBS);
        let db = Database::open(&data.0).unwrap();
        let file = |kind: &str, text: &str| Json::parse(&format!(r#"{{"format": "cm0102-central", "version": 2, "kind": "{kind}", {text}}}"#)).unwrap();
        let tie = |date: &str, ground: &str, teams: &str| format!(r#"{{"draw": {{"date": "{date}/01", "year": 0}}, "match": {{"date": "{date}/01", "year": 0, "slot": "evening"}}, {ground}, "name": 130, "bits": [0, 513, 0],
            "match_category": 6, "teams": {teams}, "pairing": [0, 1, 0], "prizes": [0, 0, 0]}}"#);
        let told = |ground: &str, more: &str| {
            let cup = format!(r#""id": "cup", "teams": "youth", "identity": {{"db": "Cup", "nation": "brz"}}, "new_competition": {{"name": "Cup"}}, "class": {{"type": "group_cup"}}, "table": {{"clubs": 8}}{more},
                "stages": [{{"type": "groups", "stage": [-1, 0], "count": 2, "size": 4, "legs": 1, "qualify": 2, "bits": 40, "rounds": [{{"date": "02/01", "year": 0, "slot": "evening", "tv": []{ground}}}, {{"date": "05/01", "year": 0, "slot": "evening", "tv": []{ground}}},
                {{"date": "08/01", "year": 0, "slot": "evening", "tv": []{ground}}}]}}, {{"type": "knockout", "stage": 1, "decides": "title", "sides": ["table:1", "stage:0:2", "stage:0:1", "table:2"], "tree": true, "rounds": [{}, {}]}}],
                "entrants": [{{"clubs": ["Santos FC", {{"name": "Voltaço", "town": "Volta Redonda", "ground": "Raulino"}}, {{"name": "Leeds United", "ground": {{"stadium": "Elland Road", "capacity": 9000}}}}, "Voltaço"]}}]"#,
                tie("10", r#""home": "host""#, "[4, 2, 4, 0]"), tie("12", r#""venue": {"stadium": "Pacaembu", "town": "São Paulo", "capacity": 26000}"#, "[2, 1, 0, 0]"));
            let files = [("nation:brz".to_string(), file("nation", r#""id": "brz", "identity": {"db": "Brazil"}"#)), ("cup".to_string(), file("competition", &cup))];
            of(&files, &|k| k == "cup", Some(&db), Lang::En).into_iter().map(|f| (f.level, f.path, f.message)).collect::<Vec<_>>()
        };
        let one = |found: Vec<(Level, String, String)>, level: Level, path: &str, text: &str| assert!(found.iter().filter(|f| f.0 == level && f.1 == path && f.2.contains(text)).count() == 1 && found.len() == 3, "{path}\n{found:#?}");
        // a namesake of another country is not the club; one is there twice
        let right = || told(r#", "value": "host""#, r#", "squad": {"age_rule": {"age": 21, "by": "year", "over": 0}, "grey_players": {"ability": 30, "reputation_per_point": 90}}"#);
        assert_eq!(right().iter().map(|f| (f.0, f.1.as_str())).collect::<Vec<_>>(), [(Level::Warning, "entrants.0.clubs.3"), (Level::Warning, "teams")], "{:#?}", right());
        // (the one written with its name alone may be a slip; the others say what their teams are made of)
        assert!(right()[1].2.contains("are not in this database") && right()[1].2.contains("(Voltaço)"), "{:#?}", right());
        one(told("", ""), Level::Warning, "stages.1.rounds.0.home", "Round 1: no group was played at the ground of its host");
        one(told(r#", "value": "host""#, r#", "squad": {"age_rule": {"age": 9, "over": 0}}"#), Level::Error, "squad.age_rule.age", "must be between 15 and 60");
        let between = new_file("cup", "competition", r#", "teams": "youth", "identity": {"db": "Cup", "confederation": "uefa"}, "new_competition": {"name": "Cup"}, "class": {"type": "cup"}, "entrants": [{"from": "eng_prm", "winner": true}]"#);
        assert!(between.iter().any(|f| (f.0, f.1.as_str()) == (Level::Error, "teams")), "{between:#?}");
    }

    #[test]
    fn the_other_names_of_a_database() {
        use crate::database::tests::{folder, CLUBS};
        let data = folder("names", CLUBS);
        let mut db = Database::open(&data.0).unwrap();
        let mut files = library();
        let told = |files: &[(String, Json)], db: Option<&Database>| of(files, &|k| k == "world", db, Lang::En).into_iter().map(|f| (f.level, f.path, f.message)).collect::<Vec<_>>();
        let mut world = |names: &str| {
            files.retain(|f| f.0 != "world");
            let file = Json::parse(&format!(r#"{{"format": "cm0102-central", "version": 2, "kind": "world", "id": "world", "names": {names}}}"#)).unwrap();
            files.push(("world".to_string(), file.clone()));
            (files.clone(), file)
        };
        let (right, file) = world(r#"{"competitions": {"Brazilian National First Division": ["No such", "Série A"], "Turkish 2. Division Category A": "English Cup"}, "awards": {"FIFA World Player of the Year": "Golden Shoe", "European Footballer of the Year": null}}"#);
        db.learn([&file]);
        assert_eq!(told(&right, Some(&db)), []);
        assert_eq!(told(&right, None), []);
        // the library's file finds the row by the name the world's gives
        let league = |db: &Database| of(&right, &|k| k == "bra_nat_first", Some(db), Lang::En).iter().any(|f| f.path == "identity.db");
        assert!(!league(&db) && { db.learn([]); league(&db) });
        let (wrong, _) = world(r#"{"competitions": {"German First Divison": "Série A", "English Third Division": "Série A", "English Second Division": "série a", "French CFA": "Nothing"},
            "clubs": {"Leeds": 5}, "nations": {"Italy": []}, "award": {}}"#);
        let found = told(&wrong, Some(&db));
        for (level, path, text) in [
            (Level::Warning, "names.competitions", "looks for \"German First Divison\": the other name does nothing. Did you mean \"German First Division\"?"),
            (Level::Warning, "names.competitions", "does not have the names given for 1 of them, which stay without one: \"French CFA\""),
            (Level::Warning, "names.competitions", "\"série a\" is given for \"English Second Division\" and is \"English Third Division\" already"),
            (Level::Error, "names.clubs", "names.clubs: each name"),
            (Level::Error, "names.nations", "names.nations: each name"),
            (Level::Warning, "names.award", "Did you mean \"awards\"?"),
        ] {
            assert!(found.iter().any(|f| f.0 == level && f.1 == path && f.2.contains(text)), "{text}\n{found:#?}");
        }
        assert_eq!(found.len(), 6, "{found:#?}");
    }

    #[test]
    fn slips() {
        assert_eq!(closest("relegatd", ["direct", "relegated"]), Some("relegated"));
        assert_eq!(closest("Weekday", ["weekday"]), Some("weekday"));
        assert_eq!(closest("padrao", ["default", "midweek"]), None);
        assert_eq!((places("5-8"), places("3"), places("8-5"), places("x")), (Some((4, 8)), Some((1, 3)), None, None));
    }

    /// Who goes up from a last table for the title, and who goes down from a league with groups only shown.
    #[test]
    fn who_leaves_when_the_season_ends() {
        // Rio's first division: of its table of the last four one goes down and one plays a stage of the second division, after that one's season
        let of = |stages: &str, band: &str| when_it_ends(&Json::parse(&format!(r#"{{"class": {{"type": "league"}}, "rules": {{"promotion": {{{band}}}}}, "table": {{"clubs": 12}}, "stages": [{stages}]}}"#)).unwrap(), 2026);
        let last_four = r#"{"type": "league", "stage": 0, "decides": "places", "sides": ["table:9", "table:10", "table:11", "table:12"], "places": {"relegated": 1, "playoff_down": 1}}"#;
        assert_eq!((of(last_four, ""), of("", r#""relegated": 2, "direct": 1"#), of("", r#""relegated": 2, "playoff_down": 1"#)), ((1, 0), (2, 1), (2, 0)));
        let own = r#"{"type": "knockout", "stage": 0, "decides": "relegation", "sides": ["table:9", "table:10"], "rounds": [{"teams": [2, 1, 2, 0]}]}"#;
        assert_eq!(of(own, r#""relegated": 2, "playoff_down": 2"#), (3, 0), "its own play-off is over when it is");
    }

    #[test]
    fn who_goes_up_and_down() {
        let league = |stages: &str| down_and_up(&Json::parse(&format!(r#"{{"id": "x", "class": {{"type": "league"}}, "table": {{"clubs": 20}}, "rules": {{"bits": 8, "promotion": {{"direct": 8, "relegated": 4}}}}, "stages": [{stages}]}}"#)).unwrap(), 2001);
        let last = |kind: &str, places: &str| format!(r#"{{"type": "{kind}", "decides": "title", "sides": ["table:1", "table:2"]{places}}}"#);
        let shown = r#"{"type": "groups", "stage": [0, 1], "count": 2, "size": 10, "display_only": 1, "places": {"direct": 4}}, "#;
        for (kind, up) in [("league", 2), ("knockout", 1)] {
            let of = last(kind, &format!(r#", "places": {{"direct": {up}}}"#));
            assert_eq!((league(&of), league(&(shown.to_string() + &of))), ((Some(4), vec![up]), (Some(4), vec![up])), "{kind}");
            assert_eq!(league(&last(kind, "")), (Some(4), vec![0]), "{kind}");
        }
    }

    /// Two groups of a league on the same days, with nothing that says they are played side by side.
    #[test]
    fn stages_one_after_the_other() {
        let group = |phase: &str| format!(r#"{{"type": "league", {phase} "sides": ["table:1", "table:2"], "legs": 1, "rounds": [{{"date": "28/05", "year": 1}}, {{"date": "01/06", "year": 1}}]}}"#);
        let told = |phase: &str| with(&library(), "den_prm", &[("engine", r#""data""#), ("stages", &format!("[{}, {}]", group(phase), group(phase)))], None).into_iter().any(|x| x.1 == "stages.1.phase" && x.2.contains("side by side"));
        assert!(told("") && !told(r#""phase": 1,"#));
        // one that is only dates holds nobody back
        assert!(!told(r#""made": false,"#));
        // the first group of the final places gives the champion
        let group = |from: i64| format!(r#"{{"type": "league", "phase": 1, "decides": "places", "sides": ["table:{from}", "table:{}"]}}"#, from + 1);
        let title = |stages: String| with(&library(), "den_prm", &[("engine", r#""data""#), ("stages", &stages)], None).into_iter().any(|x| x.1 == "stages.0.sides" && x.2.contains("gets the title"));
        assert!(title(format!("[{}, {}]", group(3), group(1))) && !title(format!("[{}, {}]", group(1), group(3))));
    }

    /// What only the original's code does with the clubs of a cup is told when the hub plays it, and what comes of it.
    #[test]
    fn entrants_that_are_not_understood() {
        let told = |key: &str, changes: &[(&str, &str)]| {
            let mut doc = original(key).unwrap().clone();
            doc.set("id", "new_cup");
            changes.iter().for_each(|(k, v)| { doc.set(k, Json::parse(v).unwrap()); });
            of(&[("new_cup".to_string(), doc)], &|_| true, None, Lang::En).into_iter().filter(|f| f.level == Level::Warning && f.message.contains("own code knows")).map(|f| (f.path, f.message)).collect::<Vec<_>>()
        };
        let found = told("eng_fa_cup", &[]);
        assert_eq!(found.iter().map(|f| f.0.as_str()).collect::<Vec<_>>(), ["entrants.5.shuffle", "entrants.7.nation", "entrants.7.same_year", "entrants.7.exclude_from_above"]);
        assert!(found[0].1.contains("best clubs of the country"));
        assert_eq!(told("nir_lge_cup", &[]), []);
        let odd = r#"[{"from": "eng_prm", "positions": "all", "if": {"not": {"from": "eng_first", "winner": "yes"}}}]"#;
        let found = told("nir_lge_cup", &[("entrants", odd), ("identity", r#"{"db": "X", "confederation": "uefa"}"#)]);
        assert!(found.len() == 1 && found[0].0 == "entrants.0.if.not.winner" && found[0].1.contains("go with fewer teams"), "{found:?}");
        // the original itself is played by its code
        let files = library();
        assert!(!of(&files, &|_| true, None, Lang::En).iter().any(|f| f.message.contains("own code knows")));
    }

    /// The game counts the groups by the numbers of the stage, and their clubs by the list of the sizes.
    #[test]
    fn as_many_groups_as_numbers() {
        let files = library();
        let told = |key: &str, changes: &[(&str, &str)]| with(&files, key, changes, None).into_iter().filter(|x| x.0 == Level::Error && ["stages.0.stage", "stages.0.size"].contains(&x.1.as_str())).map(|x| (x.0, x.1)).collect::<Vec<_>>();
        let wrong = |path: &str| vec![(Level::Error, path.to_string())];
        assert_eq!(told("nir_lge_cup", &[("stages.0.count", "2")]), wrong("stages.0.stage"));
        assert_eq!(told("nir_lge_cup", &[("stages.0.count", "2"), ("stages.0.stage", "[-1, 0]")]), []);
        assert_eq!(told("ire_lge_cup", &[("stages.0.size", "[3, 3, 4]")]), wrong("stages.0.size"));
        assert_eq!(told("bra_champ_cup", &[("stages.0.count", "2")]), wrong("stages.0.stage"));
    }
}
