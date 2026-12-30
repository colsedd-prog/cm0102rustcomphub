//! The rules a file may change in a competition the game has code for: where the competition's object keeps each and the
//! values the game takes. The engine writes by this list, the check compares by it, and what a file changes outside it is
//! told to the player (`unread`) instead of being ignored in silence.

use crate::discipline::OWN;
use crate::database::folded;
use crate::json::Json;
use crate::pack::{club_refs, original, CLUB_NAMES};
use crate::season::{changes, stage_at, stage_value, value, Season};

/// A rule: its place in the file (a stage has it by its last name), its place in the object (offset, size) and the
/// game's value for the file's (`None`: the game has no place for it).
pub struct Rule {
    pub path: &'static str,
    pub at: usize,
    pub size: usize,
    pub raw: fn(&Json) -> Option<u32>,
}

const fn rule(path: &'static str, at: usize, size: usize, raw: fn(&Json) -> Option<u32>) -> Rule {
    Rule { path, at, size, raw }
}

fn within(v: &Json, first: i64, last: i64) -> Option<u32> {
    v.int().filter(|n| (first..=last).contains(n)).map(|n| n as u32)
}

/// A ground minimum: `null` is none.
fn ground(v: &Json) -> Option<u32> {
    if v.is_null() { Some(0xffff) } else { within(v, 0, 0x7fff) }
}

pub const TIEBREAKS: [&str; 6] = ["goal_difference", "goals_for", "wins", "head_to_head", "away_goals", "stored_order"];

/// Up to four tie-breaks, a byte each (1..6, 0 = no more): the ones the game has, without the others (the cards, the lots).
fn tiebreaks(v: &Json) -> Option<u32> {
    let codes: Vec<u32> = v.arr().iter().filter_map(|t| TIEBREAKS.iter().position(|n| Some(*n) == t.str())).map(|i| i as u32 + 1).take(4).collect();
    (!codes.is_empty()).then(|| codes.iter().rev().fold(0, |all, code| all << 8 | code))
}

/// The rules a file changes.
pub const RULES: [Rule; 14] = [
    rule("constructor.discipline", 0x50, 1, |v| within(v, 0, 127).or(within(v, 255, 255))),
    rule("constructor.importance", 0x51, 1, |v| within(v, 0, 20)),
    rule("constructor.ground_capacity", 0xe2, 2, ground),
    rule("constructor.ground_seated", 0xe4, 2, ground),
    rule("rules.bench", 0x49, 1, |v| within(v, 0, 9)),
    rule("rules.subs", 0x4a, 1, |v| within(v, 0, 9)),
    rule("rules.fixed_numbers", 0x52, 1, |v| within(v, 0, 0).or(within(v, 2, 2))),
    rule("rules.points_win", 0xc2, 1, |v| within(v, 0, 9)),
    rule("rules.points_draw", 0xc3, 1, |v| within(v, 0, 9)),
    rule("rules.tiebreaks", 0xc5, 4, tiebreaks),
    rule("rules.promotion.direct", 0xbe, 1, |v| within(v, 0, 20)),
    rule("rules.promotion.relegated", 0xc1, 1, |v| within(v, 0, 20)),
    rule("table.prize_fund", 0x28, 4, |v| within(v, 0, i32::MAX as i64)),
    rule("table.prize_mode", 0xe1, 1, |v| within(v, 1, 2)),
];

/// The structure, which the competition's own code is written for: the check compares it, a change of it does not go in.
pub const STRUCTURE: [Rule; 12] = [
    rule("rules.legs", 0x3c, 2, |v| within(v, 0, 0x7fff)),
    rule("rules.club_type", 0x42, 1, |v| within(v, 0, 255)),
    rule("rules.match_category", 0xc4, 1, |v| within(v, 0, 255)),
    rule("rules.promotion.playoff_up", 0xbf, 1, |v| within(v, 0, 127)),
    rule("rules.promotion.playoff_down", 0xc0, 1, |v| within(v, 0, 127)),
    rule("rules.bits", 0xd9, 2, |v| within(v, 0, 0xffff)),
    rule("rules.word_ab", 0xab, 2, |v| within(v, 0, 0xffff)),
    rule("rules.word_db", 0xdb, 2, |v| within(v, 0, 0xffff)),
    rule("rules.games_per_club", 0xa7, 2, |v| within(v, -1, 0x7fff).map(|n| n & 0xffff)),
    rule("rules.tiebreak_matches", 0xe6, 4, |v| within(v, 0, 1)),
    rule("table.clubs", 0x3e, 2, |v| within(v, 0, 0x7fff)),
    rule("qualify", 0xbe, 1, |v| within(v, 0, 127)),
];

/// Whether a competition is one of national teams, and not of clubs.
pub fn of_nations(file: &Json) -> bool {
    file.at("rules.club_type").int() == Some(4)
}

/// The first offset only a league's object has (a cup's keeps other things from there on).
pub const LEAGUE_ONLY: usize = 0xa3;

/// Whether the game's code can send another number of clubs up or down (`path`, the promoted or the relegated) between the
/// original's two leagues: it moves each side on its own count, so only where both files have the same number (France's not
/// in the years it changes size), no place of a play-off and each other as neighbour. Anywhere else, and for no club at all, the hub plays it.
fn moved_by_the_code(was: &Json, path: &str) -> bool {
    let of = |f: &Json, path: &str, year| value(f, path, &Season { year, ..Season::default() }).cloned().unwrap_or(Json::Null);
    let down = path == "rules.promotion.relegated";
    (2001..2005).any(|y| {
        let beside = of(was, if down { "rules.league_below" } else { "rules.league_above" }, y);
        let Some(other) = beside.str().or(beside.get("id").str()).and_then(original) else { return false };
        let (upper, lower) = if down { (was, other) } else { (other, was) };
        let (n, back) = (|f, k: &str| of(f, &format!("rules.promotion.{k}"), y).int().unwrap_or(0), of(upper, "rules.league_below", y));
        n(upper, "relegated") == n(lower, "direct") && n(upper, "playoff_down") == 0 && n(lower, "playoff_up") == 0
            && back.str().or(back.get("id").str()) == lower.get("id").str()
    })
}

/// What a file says of a rule for the object of stage `stage` (−1 the competition's own) in a season: the main members,
/// then the stage's (the first group of a cup is the competition's own object).
pub fn said<'f>(file: &'f Json, rule: &Rule, stage: i32, league: bool, season: &Season) -> [Option<&'f Json>; 2] {
    let main = if stage == -1 { value(file, rule.path, season) } else { None };
    let member = rule.path.rsplit('.').next().unwrap_or(rule.path);
    [main, stage_at(file, stage, league).and_then(|(k, _)| stage_value(file, k, member, season))]
}

/// Whether the game takes a rule's new value (`old` is the original's there), the competition's own (`main`) or a
/// stage's. The clubs a stage sends on are the ones the next has room for. Outside a league each stage has points of its
/// own, and the code is ready for `head_to_head` only where the original has it.
fn taken(was: &Json, rule: &Rule, main: bool, old: Option<&Json>, new: &Json) -> bool {
    let band = rule.path.starts_with("rules.promotion.");
    if was.at("class.type").str() == Some("league") {
        return main || !band;
    }
    let by_matches = |v: &Json| v.arr().iter().any(|t| t.str() == Some("head_to_head"));
    !band && !(main && rule.at >= LEAGUE_ONLY) && (!by_matches(new) || old.or(was.find(rule.path)).is_some_and(by_matches))
}

/// What the player's file changes of the original's rules for an object of the game: the rule and its new value, or a
/// value the game has no place for. The code builds some stages from the main object: when a rule of it changes, a stage
/// with a value of its own gives it again.
pub fn changed<'f>(was: &Json, now: &'f Json, stage: i32, league: bool, season: &Season) -> Vec<(&'static Rule, &'f Json, Option<u32>)> {
    let main = if stage == -1 { Vec::new() } else { changed(was, now, -1, league, season) };
    let rules = RULES.iter().filter(|r| league || r.at < LEAGUE_ONLY);
    rules.flat_map(|r| {
        let (old, new) = (said(was, r, stage, league, season), said(now, r, stage, league, season));
        let again = main.iter().any(|(m, _, raw)| m.at == r.at && raw.is_some());
        (0..2).filter_map(move |i| {
            let v = new[i].filter(|v| v.members().is_empty())?; // an object holds other values
            let raw = (r.raw)(v);
            let given = if new[i] == old[i] { again && raw.is_some() } else { taken(was, r, i == 0, old[i], v) };
            given.then_some((r, v, raw))
        })
    }).collect()
}

/// The money the code hands out as it goes: the file changes the amount, not whether the code pays.
const MONEY: [&str; 5] = ["table.prize_share", "table.tv", "table.match_prize.win", "table.match_prize.draw", "stages.1.prize_fund.share"];

/// The bench of the final, which the engine takes of any competition.
const FINAL_BENCH: [&str; 2] = ["rules.final_bench", "rules.final_subs"];

/// Whether an amount goes in: a whole one, where the original's file has one (on TV, a division's too).
fn paid(was: &Json, path: &str, amount: &Json) -> bool {
    let old = was.at(path);
    (MONEY.contains(&path) || path.starts_with("table.tv.")) && !old.is_null() && old.int() != Some(0) && within(amount, 0, i32::MAX as i64).is_some()
}

/// Whether `rounds` reads a member of a league's calendar, or of the one for a number of round robins.
fn of_calendar(path: &str, irish: bool) -> bool {
    let path = path.strip_prefix("by_legs.").and_then(|p| p.split_once('.')).map_or(path, |(_, member)| member);
    match path.strip_prefix("christmas.cases.") {
        Some(case) => case.parse::<u32>().is_ok() || irish && ["midweek", "default"].contains(&case),
        None => ["rounds", "segments", "after_christmas", "christmas.reference", "christmas.adjust"].contains(&path)
            || irish && path == "christmas.mode" || path.starts_with("by_stage."),
    }
}

/// For the reader, and what the hub itself reads, whoever plays the competition.
pub(crate) const TEXTS: [&str; 17] = ["format", "version", "kind", "id", "identity", "source", "status", "label", "about", "notes", "note", "name", "presets", "generator", "conflicts",
    "new_competition", "keep_final_table"];
/// The same of the members of a table: what the screens show.
const SHOWN: [&str; 5] = ["table.screen", "table.zones", "table.lines", "table.show", "table.stage_menu"];

/// What the game reads of a nation's file (a list of ruling bodies whole, and the engine tells the few members of a block
/// it does not read), and of its changes by year.
const NATION: [&str; 14] = ["season", "transfers", "squad", "discipline", "awards", "menu", "lower_divisions_name", "b_teams", "clubs_abroad", "club_swaps",
    "roles", "calendar_roles", "national_team_dates", "banned_dates"]; // (the last four by the hub: the places of a ranking, and the calendars it makes)
const NATION_BY_YEAR: [&str; 1] = ["squad"];

/// Whether the member of `at` is one of `TEXTS`, or the years or the condition of a variant, with a value that reads.
fn text(was: &Json, at: &str, member: &str, v: &Json) -> bool {
    let season = Season::default();
    let of_variant = at.trim_end_matches(|c: char| c == '.' || c.is_ascii_digit()).ends_with("variants");
    TEXTS.contains(&member) || of_variant && match member {
        "from" | "until" => v.is_null() || v.int().is_some(),
        "when" => v.is_null() || v.str().is_some_and(|w| season.by_year(w).is_some() || season.open_conditions(was).contains(&w)),
        _ => false,
    }
}

/// Adds the members of `new`, a list whole, that are not as in the original's (the first of `old` that has each) and that
/// `read` does not take; `new` itself when it can have none. A name with a dot in it only looks like a path: the game
/// finds nothing by it.
fn look(old: &[&Json], new: &Json, at: &str, read: &dyn Fn(&str, &Json) -> bool, out: &mut Vec<String>) {
    if !matches!(new, Json::Obj(_) | Json::Null) {
        out.push(at.trim_end_matches('.').to_string());
    }
    for (k, v) in new.members() {
        let (path, dotted) = (format!("{}{}", at, k), k.contains('.'));
        let same = old.iter().find(|o| o.has(k)).is_some_and(|o| o.get(k) == v);
        if same || !dotted && read(&path, v) {
            continue;
        }
        if dotted || v.members().is_empty() {
            out.push(path);
        } else {
            look(&old.iter().map(|o| o.get(k)).collect::<Vec<_>>(), v, &format!("{}.", path), read, out);
        }
    }
}

/// The variants of `now`, each after the original's of the same years, if any.
fn variants<'f>(was: &'f Json, now: &'f Json) -> impl Iterator<Item = (String, &'f Json, &'f Json)> {
    let same = |a: &Json, b: &Json| ["from", "until", "when"].iter().all(|k| a.get(k) == b.get(k));
    let old = move |v: &Json| was.get("variants").arr().iter().find(|o| same(o, v)).unwrap_or(&Json::Null);
    now.get("variants").arr().iter().enumerate().map(move |(k, v)| (format!("variants.{}.", k), old(v), v))
}

/// What goes over the `rounds` of a stage.
const OVER_ROUNDS: [&str; 3] = ["rounds_from_main", "rounds_by_group", "rounds_by_group_half"];

/// What `new[0]` changes of the stage at `path` that the game does not read. `old` and `new` are what the original's file
/// and the player's say of the stage, what holds over the others first.
fn unread_of_stage(was: &Json, path: &str, old: [&Json; 3], new: [&Json; 3], at: &str, out: &mut Vec<String>) {
    let table = was.at(path).get("type").str().is_none_or(|t| ["league", "groups"].contains(&t));
    let has = |member: &str| new.iter().find(|s| s.has(member)).is_some_and(|s| !s.get(member).is_null());
    let hidden = OVER_ROUNDS.into_iter().any(has);
    look(&old, new[0], at, &|full, v| match &full[at.len()..] {
        "rounds" => !hidden && matches!(v, Json::Arr(_)),
        "group_matches" | "lines" | "show" => true,
        "variants" => matches!(v, Json::Arr(_) | Json::Null),
        member => OVER_ROUNDS.contains(&member) || text(was, at, member, v) || paid(was, &format!("{}.{}", path, member), v)
            || v.members().is_empty() && RULES.iter().any(|r| r.path.rsplit('.').next() == Some(member) && (table || r.at < LEAGUE_ONLY)
                && taken(was, r, false, was.at(path).find(member), v)),
    }, out);
    // in a round the code has its own numbers of clubs, a `home` it draws, and the TV of matches listed by group; it looks
    // at the days of the matches only with the bit 0x100
    let (old, new) = (old.iter().map(|s| s.get("rounds").arr()).find(|r| !r.is_empty()).unwrap_or(&[]), new[0].get("rounds").arr());
    for (i, (a, b)) in old.iter().zip(new).enumerate().filter(|_| !hidden && old.len() == new.len()) {
        let members = [("teams", true), ("regions", true), ("wipe_bookings", true), ("home", b.get("home").str().is_some_and(|word| crate::rounds::GROUNDS.iter().all(|g| g.0 != word))), ("tv", has("group_matches")),
            ("match_days", b.at("bits.1").int().is_some_and(|n| n & 0x100 == 0))];
        let own = members.iter().filter(|(m, own)| *own && !b.get(m).is_null() && b.get(m) != a.get(m));
        out.extend(own.map(|(m, _)| format!("{}rounds.{}.{}", at, i, m)));
    }
}

/// `now` with the clubs that `was` has in the same places cited as there: a club's ID written into a file changes nothing.
fn as_cited(was: &Json, now: &Json) -> Json {
    let rest = |v: &Json| v.members().iter().filter(|m| !CLUB_NAMES.contains(&m.0.as_str())).cloned().collect::<Vec<_>>();
    let (old, mut out) = (club_refs(was), now.clone());
    for r in club_refs(now) {
        let same = old.iter().any(|o| o.path == r.path && o.names.iter().any(|a| r.names.iter().any(|b| folded(a) == folded(b))));
        if same && rest(was.at(&r.path)) == rest(now.at(&r.path)) {
            out.set(&r.path, was.at(&r.path).clone());
        }
    }
    out
}

/// The types of competition the hub plays from their files (`"engine": "data"`, or one the game has no code of).
pub const PLAYED: [&str; 4] = ["league", "cup", "super_cup", "group_cup"];
/// The blocks of the structure, besides `STRUCTURE`.
const BLOCKS: [&str; 13] = ["class", "groups", "stages", "entrants", "deal", "entrants_rules", "turnover", "club_status", "playoff", "end", "records", "modes_params", "starting_points"];

/// What the player's file changes of the structure of a competition the hub can play: only with `"engine": "data"` does it
/// go into the game.
pub fn structure(was: &Json, now: &Json) -> Vec<String> {
    if !now.at("class.type").str().is_some_and(|t| PLAYED.contains(&t)) {
        return Vec::new();
    }
    let of_year = |path: &str| ["variants.", "by_club_count."].iter().find_map(|p| path.strip_prefix(p)?.split_once('.')).map_or(path.to_string(), |p| p.1.to_string());
    let mut now = now.clone();
    now.remove("engine"); // whoever plays it, the structure is what the code of the competition does not take
    unread(was, &now).into_iter().filter(|path| {
        let path = of_year(path);
        ["dates.setup", "dates.draw", "table.place_prizes", "rules.tiebreaks_three"].contains(&path.as_str()) || path.starts_with("rules.promotion.") || STRUCTURE.iter().any(|r| r.path == path) || BLOCKS.contains(&path.split('.').next().unwrap_or(""))
    }).collect()
}

/// The cups whose places by nation (`entrants[].by_nation`) the game reads.
const PLACES_BY_NATION: [&str; 4] = ["uefa_champions_league", "uefa_cup", "uefa_intertoto_cup", "conmebol_libertadores"];

/// The sources of entrants without their places by nation.
fn but_places(entrants: &Json) -> Vec<Json> {
    entrants.arr().iter().cloned().map(|mut s| { s.remove("by_nation"); s }).collect()
}

/// Whether the list of competitions of a nation only gained some: the game creates them after its own, which stay its code's.
fn only_more(was: &Json, now: &Json) -> bool {
    let ids = |list: &Json| list.arr().iter().filter_map(|c| c.str().or(c.get("id").str()).map(str::to_string)).collect::<Vec<_>>();
    let now = ids(now);
    ids(was).iter().all(|id| now.contains(id))
}

/// What the player's file changes of the original's that the game does not read: the competition's code does its own. The
/// rules of a table are read in a league and in the stages that are tables: of a cup, the main members do not reach them.
pub fn unread(was: &Json, now: &Json) -> Vec<String> {
    if now.get("engine").str() == Some("data") && now.at("class.type").str().is_some_and(|t| PLAYED.contains(&t)) {
        return Vec::new(); // the hub plays it from the file
    }
    let now = &as_cited(was, now);
    if was.get("kind").str() == Some("nation") {
        let read = |block: &str, blocks: &[&str]| TEXTS.contains(&block) || blocks.contains(&block);
        let more = |path: &str| path == "competitions" && only_more(was.get(path), now.get(path));
        let mut out: Vec<String> = changes(was, now).into_iter().filter(|path| path != "variants" && !more(path) && (path == "transfers.rules_id" || !read(path.split('.').next().unwrap_or(path), &NATION))).collect();
        for (at, old, new) in variants(was, now) {
            look(&[old], new, &at, &|full, v| read(&full[at.len()..], &NATION_BY_YEAR) || text(was, &at, &full[at.len()..], v), &mut out);
        }
        return out;
    }
    let league = was.at("class.type").str() == Some("league");
    let irish = [was, now].iter().any(|f| f.at("calendar.christmas.mode").str() == Some("irish_christmas_midweek"));
    let stages = now.get("stages").arr().len();
    let same_stages = was.get("stages").arr().len() == stages;
    let counts = now.get("by_club_count").members().iter().map(|(n, v)| (format!("by_club_count.{}.", n), was.get("by_club_count").get(n), v));
    let mut out = Vec::new();
    for (at, old, new) in std::iter::once((String::new(), was, now)).chain(variants(was, now)).chain(counts) {
        look(&[old, was], new, &at, &|full, v| match &full[at.len()..] {
            "stages" => matches!(v, Json::Arr(_) | Json::Obj(_)) && (same_stages || !at.is_empty()),
            "variants" => at.is_empty() && matches!(v, Json::Arr(_) | Json::Null),
            "by_club_count" => at.is_empty() && matches!(v, Json::Obj(_) | Json::Null),
            "deductions" => league && matches!(v, Json::Arr(_) | Json::Null),
            "squad" => matches!(v, Json::Obj(_) | Json::Null),
            "discipline" => at.is_empty() && (now.at("constructor.discipline").str() == Some(OWN) || v.has("rule_set")), // numbered already
            "entrants" => was.get("id").str().is_some_and(|id| PLACES_BY_NATION.contains(&id)) && but_places(v) == but_places(was.get("entrants")),
            "hosts.editions" => at.is_empty() && matches!(v, Json::Arr(_)), // the game's own table of hosts
            path => text(was, &at, path, v) || SHOWN.contains(&path) || FINAL_BENCH.contains(&path) || paid(was, path, v) || league && path.strip_prefix("calendar.").is_some_and(|c| of_calendar(c, irish))
                || v.members().is_empty() && RULES.iter().any(|r| r.path == path && taken(was, r, true, None, v))
                    && (!["rules.promotion.direct", "rules.promotion.relegated"].contains(&path) || v.int() != Some(0) && moved_by_the_code(was, path)),
        }, &mut out);
        if at.is_empty() && !same_stages {
            continue; // which one is which?
        }
        let places: Vec<String> = match new.get("stages") {
            Json::Arr(all) => (0..all.len()).map(|k| k.to_string()).collect(),
            all => all.members().iter().map(|(k, _)| k.clone()).collect(),
        };
        for path in places.iter().map(|k| format!("stages.{}", k)) {
            if (0..stages).all(|k| path != format!("stages.{}", k)) {
                out.push(format!("{}{}", at, path));
                continue;
            }
            let (own, stage) = (was.at(&path), new.at(&path));
            for (year, exception, given) in std::iter::once((String::new(), &Json::Null, stage)).chain(variants(own, stage)) {
                unread_of_stage(was, &path, [exception, old.at(&path), own], [given, stage, now.at(&path)], &format!("{}{}.{}", at, path, year), &mut out);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::LIBRARY;
    use crate::season::overlay;

    fn file(id: &str) -> Json {
        Json::parse(LIBRARY.iter().find(|(k, _)| *k == id).unwrap().1).unwrap()
    }

    fn edited(id: &str, edit: &str) -> (Json, Json) {
        let was = file(id);
        let now = overlay(&was, &Json::parse(edit).unwrap());
        (was, now)
    }

    /// The same with a whole copy of the original's file where one value is another.
    fn copied(id: &str, path: &str, value: &str) -> (Json, Json) {
        let (was, mut now) = (file(id), file(id));
        assert!(now.set(path, Json::parse(value).unwrap()), "{} {}", id, path);
        let now = overlay(&was, &now);
        (was, now)
    }

    /// The list of a nation with one more competition of the library is read; one that loses some is not.
    #[test]
    fn a_nation_with_one_more_competition() {
        let told = |change: &dyn Fn(&mut Vec<Json>)| {
            let mut list = file("nation:spa").get("competitions").arr().to_vec();
            change(&mut list);
            let (was, now) = copied("nation:spa", "competitions", &Json::from(list).text());
            unread(&was, &now)
        };
        assert_eq!(told(&|list| list.push(Json::parse(r#"{"id": "spa_lower"}"#).unwrap())), Vec::<String>::new());
        assert_eq!(told(&|list| { list.remove(0); }), ["competitions"]);
    }

    /// England's leagues have a play-off between them, Germany's and Spain's first two only exchange clubs.
    #[test]
    fn who_moves_the_clubs() {
        for (id, side, hub) in [("eng_prm", "relegated", true), ("eng_first", "direct", true), ("ger_first", "relegated", false), ("ger_second", "direct", false), ("spa_first", "relegated", false)] {
            let asks = |n: i64| {
                let (was, now) = edited(id, &format!(r#"{{"rules": {{"promotion": {{"{side}": {n}}}}}}}"#));
                (!structure(&was, &now).is_empty(), !unread(&was, &now).is_empty())
            };
            assert_eq!((asks(4), asks(0)), ((hub, hub), (true, true)), "{id}");
        }
    }

    #[test]
    fn only_what_the_player_changes() {
        let season = Season { year: 2001, ..Season::default() };
        let (was, now) = edited("eng_prm", r#"{"rules": {"points_win": 2, "points_draw": 1, "tiebreaks": ["wins", "goal_difference"], "legs": 1},
            "constructor": {"discipline": 200}, "table": {"tv": 5, "clubs": 18}, "calendar": {"rounds": []}, "status": "x"}"#);
        let got: Vec<_> = changed(&was, &now, -1, true, &season).into_iter().map(|(r, _, raw)| (r.path, raw)).collect();
        assert_eq!(got, [("constructor.discipline", None), ("rules.points_win", Some(2)), ("rules.tiebreaks", Some(0x0103))]);
        assert_eq!(unread(&was, &now), ["rules.legs", "table.clubs"]);
        assert!(changed(&was, &was, -1, true, &season).is_empty() && unread(&was, &was).is_empty());
        assert_eq!(structure(&was, &now), ["rules.legs", "table.clubs"]);
        assert!(structure(&was, &edited("eng_prm", r#"{"dates": {"start": "01/08"}, "rules": {"bench": 7}, "calendar": {"rounds": []}, "generator": {"legs": 1}}"#).1).is_empty());
        assert_eq!(structure(&was, &edited("eng_prm", r#"{"variants": [{"from": 2002, "table": {"clubs": 18}}]}"#).1), ["variants.1.table.clubs"]);
        // a cup's object has no points
        assert!(changed(&was, &now, -1, false, &season).iter().all(|(r, _, _)| r.path != "rules.points_win"));
        // the hub plays all of a file of its own; of a continental cup the game reads the places by nation alone
        let of_the_hub = overlay(&now, &Json::parse(r#"{"engine": "data"}"#).unwrap());
        assert!(unread(&was, &of_the_hub).is_empty() && structure(&was, &of_the_hub) == structure(&was, &now) && !structure(&was, &now).is_empty());
        // of a type the hub does not play, the mark does nothing and the code decides as before
        let (cup, marked) = edited("fifa_olympics", r#"{"engine": "data", "rules": {"legs": 5}}"#);
        assert_eq!(unread(&cup, &marked), ["rules.legs", "engine"]);
        let (cup, places) = copied("conmebol_libertadores", "entrants.2.by_nation", r#"[{"nation": "Brazil", "places": 5}]"#);
        assert!(unread(&cup, &places).is_empty());
        assert_eq!(unread(&cup, &copied("conmebol_libertadores", "entrants.2.pool", "\"x\"").1), ["entrants"]);
    }

    #[test]
    fn a_group_of_a_cup_and_a_variant() {
        let season = Season { year: 2001, ..Season::default() };
        let (was, mut now) = (file("ita_cup"), file("ita_cup"));
        assert!(now.set("stages.0.points_win", 2i64) && now.set("stages.0.qualify", 2i64));
        for stage in [-1, 3] {
            let got: Vec<_> = changed(&was, &now, stage, true, &season).into_iter().map(|(r, _, raw)| (r.path, raw)).collect();
            assert_eq!(got, [("rules.points_win", Some(2))], "stage {}", stage);
        }
        assert_eq!(unread(&was, &now), ["stages.0.qualify"]);
        let (was, now) = edited("ita_cup", r#"{"variants": [{"from": 2005, "rules": {"bench": 9, "legs": 3}, "stages": {"1": {"rounds": []}}}]}"#);
        assert_eq!(unread(&was, &now), ["variants.0.rules.legs"]);
        assert_eq!(changed(&was, &now, -1, false, &Season { year: 2006, ..Season::default() }).len(), 1);
    }

    /// Outside a league: no bands, no league's rule of the competition's own and no `head_to_head` that was not there.
    #[test]
    fn what_goes_in_outside_a_league() {
        let given = |id: &str, path: &str, value: &str, stage: i32| {
            let (was, now) = copied(id, path, value);
            let rules = changed(&was, &now, stage, true, &Season { year: 2001, ..Season::default() });
            (rules.into_iter().map(|(_, _, raw)| raw).collect::<Vec<_>>(), unread(&was, &now))
        };
        for (id, path, value) in [
            ("conmebol_mercosur", "rules.promotion.direct", "2"),
            ("conmebol_mercosur", "rules.promotion.relegated", "1"),
            ("conmebol_mercosur", "stages.0.direct", "2"),
            ("pol_first", "stages.0.direct", "2"),
            ("conmebol_mercosur", "rules.points_win", "2"),
            ("conmebol_copa_america", "stages.0.tiebreaks", r#"["head_to_head", "goals_for"]"#),
        ] {
            assert_eq!(given(id, path, value, -1), (vec![], vec![path.to_string()]), "{}", id);
        }
        assert_eq!(given("conmebol_copa_america", "stages.0.tiebreaks", r#"["wins", "goals_for"]"#, -1), (vec![Some(0x0203)], vec![]));
        assert_eq!(given("fifa_world_cup", "stages.0.tiebreaks", r#"["goals_for", "head_to_head"]"#, -1), (vec![Some(0x0402)], vec![]));
        // the code builds the later groups from the first one's object: they get their own points again
        for (id, stage) in [("bra_champ_cup", 0)] {
            let points = |value, stage| given(id, "stages.0.points_win", value, stage).0;
            assert_eq!((points("2", -1), points("2", stage)), (vec![Some(2)], vec![Some(3)]), "{}", id);
            assert_eq!((points("99", -1), points("99", stage)), (vec![None], vec![]), "{}", id);
        }
    }

    /// A value the game does not read is told by its path, and nothing else is.
    #[test]
    fn what_the_game_does_not_read_is_told() {
        let told = |(was, now): (Json, Json)| unread(&was, &now);
        for (id, path, value) in [
            // a league's rules in a cup
            ("eng_fa_cup", "constructor.ground_capacity", "4000"),
            ("eng_fa_cup", "table.prize_mode", "2"),
            ("eng_fa_cup", "stages.0.points_win", "2"),
            ("uefa_champions_league", "rules.points_win", "2"),
            // an amount that is none, or that the code does not pay
            ("eng_prm", "table.tv", "null"),
            ("eng_prm", "table.tv", "\"500000\""),
            ("eng_prm", "table.tv", "5.5"),
            ("eng_prm", "table.tv", "-5"),
            ("eng_prm", "table.tv", "3000000000"),
            ("eng_prm", "table.prize_share", "-5"),
            ("eng_prm", "table.tv_until_1999", "5"),
            ("eng_first", "table.tv.eng_third", "5"),
            ("ire_prm", "table.tv", "5"),
            ("uefa_champions_league", "table.match_prize.each_side_on_draw", "false"),
            // a calendar without rounds, and what the code does of it
            ("eng_prm", "calendar", "[]"),
            ("eng_prm", "calendar", "{}"),
            ("eng_prm", "calendar", "5"),
            ("eng_prm", "calendar", "null"),
            ("eng_prm", "calendar.christmas.rule", "\"x\""),
            ("eng_prm", "calendar.christmas.mode", "\"x\""),
            ("eng_prm", "calendar.christmas.cases.default", "[]"),
            ("eng_fa_cup", "calendar.rounds", "[]"),
            ("fifa_world_cup", "calendar.cycle.every", "2"),
            ("fifa_world_cup", "calendar.setup", "\"x\""),
            // years and conditions that do not read
            ("eng_prm", "variants.0.from", "\"2005\""),
            ("eng_prm", "variants.0.from", "2002.5"),
            ("eng_prm", "variants.0.until", "\"2003\""),
            ("eng_prm", "variants.0.when", "true"),
            ("eng_prm", "variants.0.when", "\"leap_year\""),
            ("ire_prm", "by_club_count", "5"),
            ("ire_prm", "by_club_count.12.rules.legs", "2"),
            ("ire_prm", "by_club_count.12.rules.promotion.relegated", "2"), // a play-off with the first division
            // the stages and their rounds
            ("eng_prm", "stages", "5"),
            ("bra_champ_cup", "stages", r#"[{"type": "knockout"}]"#),
            ("eng_fa_cup", "stages.0.rounds.2.teams", "[40, 20, 8, 4]"),
            ("eng_fa_cup", "stages.0.rounds.2.home", "\"x\""),
            ("eng_fa_cup", "stages.0.rounds.2.match_days", "[]"), // without the bit 0x100
            ("fifa_world_cup", "stages.0.rounds.0.tv", "[{}]"),
            ("uefa_champions_league", "stages.1.rounds", "[]"),
            ("hol_first", "stages.0.rounds", "5"),
        ] {
            assert_eq!(told(copied(id, path, value)), [path], "{} {}", id, value);
        }
        for (id, path, value) in [
            ("eng_first", "table.tv.eng_prm", "5"),
            ("eng_first", "table.tv", "5"),
            ("uefa_champions_league", "table.match_prize.win", "5"),
            ("pol_first", "stages.1.prize_fund.share", "60000"),
            ("pol_first", "rules.points_win", "2"), // its stages say "parent"
            ("eng_prm", "calendar.christmas.cases.6", "[]"),
            ("eng_prm", "calendar.christmas.mode", "\"irish_christmas_midweek\""),
            ("ire_prm", "calendar.christmas.mode", "\"x\""),
            ("ire_prm", "calendar.christmas.cases.midweek", "[]"),
            ("ire_prm", "calendar.by_legs.3.after_christmas", "[]"),
            ("ire_prm", "calendar.rounds.0.date", "\"22/08\""),
            ("nor_first", "calendar.segments", "[]"),
            ("eng_prm", "variants.0.when", "\"even_year\""),
            ("eng_prm", "variants.0.until", "null"),
            // another number of rounds: `rounds::edit` refuses the list
            ("eng_prm", "calendar", r#"{"rounds": []}"#),
            ("eng_fa_cup", "stages.0.rounds", r#"[{"teams": [1, 2, 3, 4]}]"#),
            ("fifa_world_cup", "stages.1.rounds.0.match_days", "[]"),
            // the rest of a variant is the original's
            ("sco_prm", "rules.promotion.relegated", "2"),
            ("sco_prm", "variants.2.calendar.rounds.0.date", "\"29/07\""),
        ] {
            let (was, now) = copied(id, path, value);
            assert_eq!(unread(&was, &now), [""; 0], "{} {} {}", id, path, value);
            let refused = |stage| changed(&was, &now, stage, true, &Season::default()).iter().any(|(_, _, raw)| raw.is_none());
            assert!(!(-1..3).any(refused), "{} {}", id, path);
        }
        for (id, edit, path) in [
            ("eng_prm", r#"{"rules.points_win": 2}"#, "rules.points_win"),
            ("eng_prm", r#"{"rules": {"promotion.relegated": 2}}"#, "rules.promotion.relegated"),
            ("eng_first", r#"{"table": {"tv": {"eng_firts": 5}}}"#, "table.tv.eng_firts"),
            ("eng_prm", r#"{"table": {"tv": {"eng_prm": 5}}}"#, "table.tv.eng_prm"), // its code pays all the same
            ("ita_cup", r#"{"variants": [{"from": 2005, "stages": {"9": {"qualify": 2}}}]}"#, "variants.0.stages.9"),
            ("ita_cup", r#"{"variants": [{"from": 2005, "stages": {"1": 5}}]}"#, "variants.0.stages.1"),
            ("eng_prm", r#"{"variants": 5}"#, "variants.1"), // after the original's
            ("ire_prm", r#"{"by_club_count": {"12": 5}}"#, "by_club_count.12"),
            // years outside a variant: the file holds in every season
            ("eng_prm", r#"{"from": 2005, "rules": {"points_win": 2}}"#, "from"),
            ("uefa_champions_league", r#"{"variants": [{"from": 2005, "stages": {"1": {"rounds": []}}}]}"#, "variants.0.stages.1.rounds"),
        ] {
            assert_eq!(told(edited(id, edit)), [path]);
        }
        for (id, edit) in [
            ("fra_first", r#"{"rules": {"promotion": {"relegated": 4}}}"#),
            ("uefa_champions_league", r#"{"variants": [{"from": 2005, "stages": {"1": {"rounds": [], "rounds_by_group_half": null}}}]}"#),
        ] {
            assert_eq!(told(edited(id, edit)), [""; 0], "{}", id);
        }
    }

    /// The points and the tie-breaks of a cup are the ones of its stages of groups: written in the main members, or in a
    /// stage of ties, they go nowhere.
    #[test]
    fn the_rules_of_a_table() {
        let points = r#"{"rules": {"points_win": 2, "bench": 7}, "variants": [{"from": 2005, "rules": {"tiebreaks": ["wins"]}}]}"#;
        for id in ["eng_fa_cup", "conmebol_libertadores"] {
            let (was, now) = edited(id, points);
            assert_eq!(unread(&was, &now), ["rules.points_win", "variants.0.rules.tiebreaks"], "{id}");
        }
        let (was, now) = edited("eng_prm", points);
        assert_eq!(unread(&was, &now), [""; 0]);
        let (was, mut now) = (file("uefa_champions_league"), file("uefa_champions_league"));
        assert!(now.set("stages.0.points_win", 2i64) && now.set("stages.1.points_win", 2i64));
        assert_eq!(unread(&was, &now), ["stages.0.points_win"]);
        assert_eq!(changed(&was, &now, 7, true, &Season { year: 2001, ..Season::default() }).len(), 1);
    }

    /// Only the original says what may be turned off and whose transfer rules a nation has, and by year a nation changes its squads.
    #[test]
    fn what_is_the_originals_to_say() {
        let (was, now) = edited("eng_prm", r#"{"optional": true, "needs": ["eng_first"]}"#);
        assert_eq!(unread(&was, &now), ["optional", "needs"]);
        let (was, now) = edited("nation:eng", r#"{"label": "x", "season": {"start": "01/08"}, "squad": {"foreigners_squad": 5}, "transfers": {"windows": [], "rules_id": 1},
            "discipline": [], "roles": 5, "variants": [{"from": 2005, "transfers": {"windows": []}, "squad": {"foreigners_squad": 5}}]}"#);
        assert_eq!(unread(&was, &now), ["transfers.rules_id", "variants.0.transfers.windows"]);
    }

    /// A club cited with its ID is the club the original cites by name; another club, or a guest that was none, is a change.
    #[test]
    fn a_club_with_its_id_is_the_same_club() {
        let was = file("bra_cup");
        let with = |club: &str| {
            let mut now = was.clone();
            assert!(now.set(&club_refs(&was)[0].path, Json::parse(club).unwrap()));
            unread(&was, &now)
        };
        let name = club_refs(&was)[0].names[0];
        assert_eq!(with(&format!(r#"{{"id": 7, "name": "Other Name", "aliases": ["{name}"]}}"#)), [""; 0]);
        assert_eq!(with(r#"{"id": 7, "name": "Other Name"}"#), ["entrants"]);
        assert_eq!(with(&format!(r#"{{"name": "{name}", "guest": true}}"#)), ["entrants"]);
    }

    /// Every value of the original library is one the game has a place for, and a copy of a file changes nothing.
    #[test]
    fn the_library_has_the_games_values() {
        let mut wrong = Vec::new();
        for (id, text) in LIBRARY.iter().filter(|(k, _)| !k.starts_with("nation")) {
            let f = Json::parse(text).unwrap();
            assert!(overlay(&f, &f) == f && unread(&f, &f).is_empty(), "{}", id);
            for year in [1999, 2000, 2001, 2002, 2003] {
                let season = Season { year, ..Season::default() };
                for r in RULES.iter().chain(&STRUCTURE) {
                    let unknown = |v: &&Json| (r.raw)(v).is_none() && !v.is_null(); // null: the code works it out
                    for v in said(&f, r, -1, true, &season).into_iter().flatten().filter(unknown) {
                        wrong.push(format!("{} {} = {}", id, r.path, v.text().trim()));
                    }
                }
            }
        }
        wrong.sort();
        wrong.dedup();
        assert!(wrong.is_empty(), "{:#?}", wrong);
    }
}
