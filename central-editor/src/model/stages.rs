//! The stages of a competition: the numbers the game gives them, the places that name them ("stage:0:1") and adding,
//! moving and taking one out, with everything that names a stage renumbered.
//!
//! A stage takes one number, and a stage of groups one per group. In a list numbered by position the other groups are
//! items without a type; a file that writes the numbers has them in `stage` (-1 is the competition itself).
//!
//! The places are in the words of `sides`, the ones the game plays. The converted files have a notation of their own
//! ("L:3", "0:v", "e2:1", "s2:1@0-3"), and a file that has it goes on with it.

use super::dates;
use super::years::by_place;
use crate::hub::json::{object, Json};
use crate::hub::lang::{pick, Lang};
use crate::hub::sides::{List, Side, BANDS};
use crate::hub::validate::phases;

/// A stage with the items its other groups take.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    /// The place in `stages`.
    pub at: usize,
    /// How many items of `stages` it has.
    pub len: usize,
    /// Its numbers, one per group; the Swedish cup's do not run on (-1, 1, 3, 5).
    pub numbers: Vec<i64>,
}

impl Block {
    pub fn count(&self) -> i64 {
        self.numbers.len() as i64
    }

    /// The first number.
    pub fn first(&self) -> i64 {
        self.numbers[0]
    }

    fn place(&self, number: i64) -> Option<usize> {
        self.numbers.iter().position(|n| *n == number)
    }
}

/// The groups of a stage, each place with its path in the stage: the lists of `groups`, or of `sides` when it has one for
/// each group. In a list that is not split, a comma at the end of a place closes the group.
pub fn groups_of(stage: &Json) -> Vec<Vec<(String, String)>> {
    let key = if matches!(stage.at("sides.0"), Json::Arr(_)) { "sides" } else { "groups" };
    let mut out = Vec::new();
    for (i, list) in stage.get(key).arr().iter().enumerate() {
        let mut group = Vec::new();
        for (k, place) in list.arr().iter().enumerate() {
            let place = place.str().unwrap_or("");
            group.push((format!("{key}.{i}.{k}"), place.trim_end_matches(',').to_string()));
            if place.ends_with(',') {
                out.push(std::mem::take(&mut group));
            }
        }
        if !group.is_empty() {
            out.push(group);
        }
    }
    out
}

/// More groups than any competition has: a number out of reason in a file made by hand stops here.
const MOST_GROUPS: i64 = 128;

/// How many groups a stage has; 1 for the other types.
pub fn group_count(stage: &Json) -> i64 {
    if stage.get("type").str() != Some("groups") {
        return 1;
    }
    let count = match groups_of(stage).len() as i64 {
        0 => stage.get("groups").int().or(stage.get("count").int()).unwrap_or(1),
        n => n,
    };
    count.clamp(1, MOST_GROUPS)
}

/// The rule of a tie that keeps the bracket: the winners meet by their places, without a draw.
pub const FIXED: i64 = 0x200;

/// How many ties the last round of a knockout has; none in a table or in groups.
pub fn ties(stage: &Json) -> i64 {
    match stage.get("type").str() {
        None | Some("groups" | "league") => 0,
        _ => stage.get("rounds").arr().last().and_then(|r| r.at("teams.1").int()).unwrap_or(1).clamp(1, 64),
    }
}

/// Whether the sides of a knockout are drawn: with the fixed bracket, and with one tie, their order says who meets whom.
pub fn drawn(stage: &Json) -> bool {
    let fixed = stage.at("rounds.0.bits").arr().iter().filter_map(Json::int).any(|n| n & FIXED != 0);
    matches!(stage.get("first_round").str(), Some("draw" | "draw_day")) && !fixed && stage.get("sides").arr().len() > 2
}

pub fn blocks(file: &Json) -> Vec<Block> {
    let stages = file.get("stages").arr();
    let empty = |s: &Json| s.get("type").is_null();
    let (mut out, mut at, mut next) = (Vec::new(), 0, 0);
    while let Some(stage) = stages.get(at) {
        let (count, mut len) = (group_count(stage), 1);
        while !empty(stage) && (len as i64) < count && stages.get(at + len).is_some_and(empty) {
            len += 1;
        }
        let written: Vec<i64> = stage.get("stage").arr().iter().filter_map(Json::int).collect();
        let numbers: Vec<i64> = match (stage.get("stage").int(), &written[..]) {
            (Some(n), _) => vec![n],
            (_, [first, last]) if first < last => (*first..=*last).take(MOST_GROUPS as usize).collect(),
            (_, []) => (next..next + count).collect(),
            _ => written,
        };
        next = numbers.iter().max().map_or(next, |n| n + 1);
        out.push(Block { at, len, numbers });
        at += len;
    }
    out
}

/// The block of a number.
pub fn block_of(blocks: &[Block], number: i64) -> Option<usize> {
    blocks.iter().position(|b| b.place(number).is_some())
}

// ------------------------------------------------------------------------------------------------ the places that name one

/// A place in the words the game plays ("table:3", "stage:0:1", "nor_prm:12"); `None` in the notation of the converted
/// files, whose words before the ":" have no "_", which the id of a competition has.
pub fn side(place: &str) -> Option<Side<'_>> {
    Side::read(place).filter(|s| s.of.is_none_or(|id| id.contains('_')))
}

/// Whether the file has the notation of the converted files. `end`, the closing of the season, is only in those.
pub fn converted(file: &Json) -> bool {
    fn other(v: &Json) -> bool {
        v.str().is_some_and(|p| side(p).is_none()) || v.arr().iter().any(other)
    }
    file.has("end") || file.get("stages").arr().iter().any(|s| other(s.get("sides")) || other(s.get("groups")))
}

/// A place with its stage's number changed: "stage:3:1", "3:1", "0:v2", "e2:4", "s3:1@0-3"; the others ("g1:2", "L:5",
/// "@477", "7") stay, and "-1:3" where no stage is number -1. What the game's words call the table is the stage -1 in a cup
/// with groups.
fn renumbered(place: &str, map: &dyn Fn(i64) -> i64) -> String {
    let own = |n: i64, rest: &str| if n == -1 { format!("table:{rest}") } else { format!("stage:{n}:{rest}") };
    if let Some(rest) = place.strip_prefix("table:") {
        return own(map(-1), rest);
    }
    let (body, comma) = place.split_at(place.trim_end_matches(',').len());
    let (body, range) = body.split_once('@').filter(|x| !x.0.is_empty()).map_or((body, None), |(a, b)| (a, Some(b)));
    let (e, core) = ["stage:", "e"].iter().find_map(|e| Some((*e, body.strip_prefix(e)?))).unwrap_or(("", body));
    let body = match core.split_once(':').and_then(|(n, rest)| Some((n.parse::<i64>().ok()?, rest))) {
        Some((n, rest)) if e == "stage:" => own(map(n), rest),
        Some((n, rest)) => format!("{e}{}:{rest}", map(n)),
        None => body.to_string(),
    };
    let range = range.map(|r| match r.split_once('-').and_then(|(a, b)| Some((a.parse::<i64>().ok()?, b.parse::<i64>().ok()?))) {
        Some((a, b)) => format!("@{}-{}", map(a), map(b)),
        None => format!("@{r}"),
    });
    format!("{body}{}{comma}", range.unwrap_or_default())
}

fn all_places(text: &str, map: &dyn Fn(i64) -> i64) -> String {
    text.split(' ').map(|p| renumbered(p, map)).collect::<Vec<_>>().join(" ")
}

fn every_text(v: &mut Json, change: &dyn Fn(&str) -> String) {
    match v {
        Json::Str(s) => *s = change(s),
        Json::Arr(a) => a.iter_mut().for_each(|x| every_text(x, change)),
        // a list that is drawn
        Json::Obj(m) => m.iter_mut().for_each(|x| every_text(&mut x.1, change)),
        _ => {}
    }
}

fn every_number(v: &mut Json, map: &dyn Fn(i64) -> i64) {
    v.arr_mut().into_iter().flatten().for_each(|n| *n = n.int().map_or(n.clone(), |k| map(k).into()));
}

/// Changes the numbers of the stages in everything a stage says about others.
fn renumber_stage(stage: &mut Json, map: &dyn Fn(i64) -> i64) {
    let Json::Obj(members) = stage else { return };
    for (k, v) in members {
        match k.as_str() {
            "sides" | "groups" | "qualified" | "order" | "pots" | "bonus" | "within_points" => every_text(v, &|t| all_places(t, map)),
            "after" => every_number(v, map),
            "seeds" | "cross" if v.has("without") => every_number(v.at_mut("without").unwrap_or(&mut Json::Null), map),
            // "somada sem 0 1": the campaign without these stages
            "cross" | "home" | "advantage" | "carry" => every_text(v, &|t| match t.split_once(" sem ") {
                Some((mode, list)) => format!("{mode} sem {}", list.split(' ').map(|n| n.parse().map_or(n.to_string(), |n| map(n).to_string())).collect::<Vec<_>>().join(" ")),
                None => t.to_string(),
            }),
            "variants" => v.arr_mut().into_iter().flatten().for_each(|x| renumber_stage(x, map)),
            _ => {}
        }
    }
}

/// The same in the closing of the season.
fn renumber_end(end: &mut Json, map: &dyn Fn(i64) -> i64) {
    let Json::Obj(members) = end else { return };
    for (k, v) in members {
        match k.as_str() {
            "champion" => every_text(v, &|t| match t.split_once(' ').and_then(|(w, n)| Some((w, n.parse::<i64>().ok()?))) {
                Some((what, n)) => format!("{what} {}", map(n)),
                None => t.to_string(),
            }),
            "third" => {
                if let Some(n) = v.int() {
                    *v = map(n).into();
                }
            }
            "keep" => every_text(v, &|t| all_places(t, map)),
            "moves" => every_text(v, &|t| match t.split_once('>') {
                Some((who, to)) => format!("{}>{to}", all_places(who, map)),
                None => t.to_string(),
            }),
            _ => {}
        }
    }
}

/// The numbers a value names.
fn named_by(v: &Json, renumber: fn(&mut Json, &dyn Fn(i64) -> i64)) -> Vec<i64> {
    let found = std::cell::RefCell::new(Vec::new());
    renumber(&mut v.clone(), &|n| {
        found.borrow_mut().push(n);
        n
    });
    found.into_inner()
}

// ------------------------------------------------------------------------------------------------ changing the list

/// Puts the blocks in this order, the new one last; a block left out goes away.
fn arrange(file: &Json, order: &[usize], new: Option<Json>, lang: Lang) -> Result<Json, String> {
    let old = blocks(file);
    let stages = file.get("stages").arr();
    let written = stages.is_empty() || stages.iter().any(|s| s.has("stage"));
    // the first stage of a file: the stages of a league come after its table, a cup is its own
    let first = if stages.is_empty() && file.at("class.type").str() != Some("league") { -1 } else { 0 };
    let base = old.iter().map(Block::first).min().filter(|_| written).unwrap_or(first);
    let mut next = base;
    let kept = order.iter().copied().eq(0..old.len());
    let mut numbers: Vec<(usize, Vec<i64>)> = Vec::new();
    for &b in order {
        let own: Vec<i64> = if kept { old[b].numbers.clone() } else { (next..next + old[b].count()).collect() };
        next = own.iter().max().map_or(next, |n| next.max(n + 1));
        numbers.push((b, own));
    }
    let map = |n: i64| numbers.iter().find_map(|(b, own)| Some(own[old[*b].place(n)?])).unwrap_or(n);
    let gone = |n: &i64| block_of(&old, *n).is_some_and(|b| !order.contains(&b));
    let mut out: Vec<Json> = Vec::new();
    for (place, (b, own)) in numbers.iter().enumerate() {
        let block = &old[*b];
        let named = named_by(&stages[block.at], renumber_stage);
        if named.iter().any(gone) {
            return Err(pick(lang, "a stage after it uses its clubs", "uma fase depois dela usa os clubes dela").to_string());
        }
        if named.iter().filter_map(|n| block_of(&old, *n)).any(|from| !order[..place].contains(&from)) {
            return Err(pick(lang, "a stage must come after the ones its clubs come from", "a fase tem de vir depois daquelas de onde vêm os clubes dela").to_string());
        }
        for (i, item) in stages[block.at..block.at + block.len].iter().enumerate() {
            let mut item = item.clone();
            renumber_stage(&mut item, &map);
            if i == 0 && item.has("stage") {
                item.set("stage", number_of(own));
            }
            out.push(item);
        }
    }
    if named_by(file.get("end"), renumber_end).iter().any(gone) {
        return Err(pick(lang, "the closing of the season uses its clubs", "o fim da temporada usa os clubes dela").to_string());
    }
    let place = |at: usize| {
        let b = old.iter().position(|b| (b.at..b.at + b.len).contains(&at))?;
        let before: usize = order.iter().take_while(|o| **o != b).map(|o| old[*o].len).sum();
        order.contains(&b).then_some(before + at - old[b].at)
    };
    let named_by_year = |v: &Json| {
        let stages = by_place(v.get("stages")).filter(|s| place(s.0).is_some()).flat_map(|s| named_by(s.1, renumber_stage));
        stages.chain(named_by(v.get("end"), renumber_end)).any(|n| gone(&n))
    };
    if file.get("variants").arr().iter().any(named_by_year) {
        return Err(pick(lang, "a change by year uses its clubs", "uma mudança por ano usa os clubes dela").to_string());
    }
    let mut file = file.clone();
    let count = |blocks: &mut dyn Iterator<Item = &Block>| blocks.map(Block::count).sum::<i64>();
    let mut change = count(&mut order.iter().map(|b| &old[*b])) - count(&mut old.iter());
    if let Some(mut stage) = new {
        let count = group_count(&stage);
        if written {
            stage.set("stage", number_of(&(next..next + count).collect::<Vec<_>>()));
        }
        out.push(stage);
        out.extend((1..count).filter(|_| !written).map(|_| object([("type", Json::Null)])));
        change += count;
    }
    file.set("stages", out);
    each_end(&mut file, &map);
    each_sparse(&mut file, &map, &place);
    if let Some(n) = file.at("constructor.stages").int().filter(|_| change != 0) {
        file.set("constructor.stages", (n + change).max(0));
    }
    Ok(file)
}

/// The numbers as `stage` writes them: one, the first and the last, or all of them when they do not run on.
fn number_of(numbers: &[i64]) -> Json {
    match numbers {
        [n] => (*n).into(),
        [first, .., last] if last - first + 1 == numbers.len() as i64 => vec![Json::from(*first), Json::from(*last)].into(),
        all => all.iter().map(|n| Json::from(*n)).collect::<Vec<_>>().into(),
    }
}

/// The closing of the season, in the file and in the years that change it.
fn each_end(file: &mut Json, map: &dyn Fn(i64) -> i64) {
    if file.has("end") {
        file.at_mut("end").into_iter().for_each(|e| renumber_end(e, map));
    }
    for v in list_of(file, "variants") {
        if v.has("end") {
            v.at_mut("end").into_iter().for_each(|e| renumber_end(e, map));
        }
    }
}

/// The items of a list the file may not have (`at_mut` alone would make the member).
fn list_of<'f>(file: &'f mut Json, key: &str) -> impl Iterator<Item = &'f mut Json> {
    let list = if file.has(key) { file.at_mut(key) } else { None };
    list.and_then(Json::arr_mut).into_iter().flatten()
}

/// The stages that a change by year or a ready-made option writes one by one follow their places in the list, and the
/// numbers in them the new ones. The whole list of an option has numbers of its own.
fn each_sparse(file: &mut Json, map: &dyn Fn(i64) -> i64, place: &dyn Fn(usize) -> Option<usize>) {
    for (list, at) in [("variants", "stages"), ("presets", "patch.stages")] {
        for part in list_of(file, list) {
            let listed = matches!(part.at(at), Json::Arr(_));
            if part.at(at).is_null() || listed && list == "presets" {
                continue;
            }
            let mut moved: Vec<(usize, Json)> = by_place(part.at(at)).filter_map(|(k, s)| Some((place(k)?, s.clone()))).collect();
            moved.iter_mut().for_each(|s| renumber_stage(&mut s.1, map));
            let new = match listed && moved.iter().enumerate().all(|(i, s)| s.0 == i) {
                true => Json::Arr(moved.into_iter().map(|s| s.1).collect()),
                false => Json::Obj(moved.into_iter().filter(|s| !listed || !s.1.members().is_empty()).map(|(k, s)| (k.to_string(), s)).collect()),
            };
            part.set(at, new);
        }
    }
}

/// A new stage at the end: a copy of the last one of the type, or a first one.
pub fn add(file: &Json, kind: &str, lang: Lang) -> Result<Json, String> {
    let last = file.get("stages").arr().iter().rev().find(|s| s.get("type").str() == Some(kind)).cloned();
    let mut new = arrange(file, &(0..blocks(file).len()).collect::<Vec<_>>(), Some(last.unwrap_or_else(|| first(file, kind))), lang)?;
    side_by_side(file, &mut new);
    Ok(new)
}

/// The first stage of a kind: a final between the first two of the table, or a table of its first four, played after the
/// last day of the file. In a cup nothing says who plays: the clubs come from its entrants or from the stage before.
fn first(file: &Json, kind: &str) -> Json {
    let table = ["groups", "league"].contains(&kind);
    let text = match converted(file) {
        true => if table { FIRST_GROUPS } else { FIRST_TIES },
        false => if table { TABLE } else { FINAL },
    };
    let mut stage = Json::parse(text).unwrap_or(Json::Null);
    stage.set("type", kind);
    if converted(file) {
        return stage;
    }
    dates::after(file, &mut stage);
    if file.at("class.type").str() != Some("league") {
        ["sides", "decides", "places"].iter().for_each(|k| {
            stage.remove(k);
        });
    }
    if kind == "groups" {
        [("count", 2i64), ("size", 4), ("qualify", 1)].iter().for_each(|(k, n)| {
            stage.set(k, *n);
        });
    }
    stage
}

const FINAL: &str = r#"{"type": "", "label": 0, "sides": ["table:1", "table:2"], "decides": "title", "rounds": [{"draw": {}, "match": {"slot": "afternoon"},
    "home": 0, "name": 150, "bits": [0, 3, 3], "match_category": 5, "teams": [2, 1, 2, 0], "pairing": [0, 2, 7], "prizes": [0, 0, 0]}]}"#;
const TABLE: &str = r#"{"type": "", "label": 0, "sides": ["table:1", "table:2", "table:3", "table:4"], "legs": 1, "decides": "title",
    "places": {"direct": 1, "playoff_up": 0, "playoff_down": 0, "relegated": 0},
    "rounds": [{"slot": "afternoon", "tv": []}, {"slot": "afternoon", "tv": []}, {"slot": "afternoon", "tv": []}]}"#;
const FIRST_GROUPS: &str = r#"{"type": "groups", "groups": [["1", "2", "3", "4"]], "legs": 2, "points": [3, 1], "tiebreaks": ["goal_difference", "goals_for"],
    "match_category": 5, "bands": [1, 0, 0, 0], "bits": 2, "matchdays": []}"#;
const FIRST_TIES: &str = r#"{"type": "knockout", "sides": ["-1:1", "-1:2"], "word_3a": 0, "rounds": [{
    "draw": {"date": "07/12", "year": 0, "weekday": "wed"}, "match": {"date": "13/12", "year": 0, "weekday": "sun", "slot": "afternoon"},
    "home": 0, "name": 150, "bits": [0, 3, 3], "match_category": 5, "teams": [2, 1, 2, 0], "pairing": [0, 2, 7], "prizes": [0, 0, 0]}]}"#;

pub fn remove(file: &Json, block: usize, lang: Lang) -> Result<Json, String> {
    let mut new = arrange(file, &(0..blocks(file).len()).filter(|b| *b != block).collect::<Vec<_>>(), None, lang)?;
    if let Some(b) = blocks(file).get(block) {
        places_back(&file.get("stages").arr()[b.at], &mut new);
    }
    Ok(new)
}

/// The groups a table splits into have who goes up and down from it: those of one that is taken out are the table's again
/// and, when no other group is left, so is the champion.
fn places_back(stage: &Json, file: &mut Json) {
    let of_the_season = |s: &Json| played(s) && s.get("decides").str() == Some("places");
    if file.at("class.type").str() != Some("league") || !of_the_season(stage) {
        return;
    }
    for (band, _) in BANDS {
        let at = format!("rules.promotion.{band}");
        if let (Some(n @ 1..), 0) = (stage.get("places").get(band).int(), file.at(&at).int().unwrap_or(0)) {
            file.set(&at, n);
        }
    }
    let marks = file.at("rules.bits").int().filter(|_| !file.get("stages").arr().iter().any(|s| of_the_season(s) || s.get("decides").str() == Some("title")));
    if let Some(marks) = marks {
        file.set("rules.bits", marks | 1);
    }
}

/// Moves a stage to the place of another.
pub fn shift(file: &Json, block: usize, to: usize, lang: Lang) -> Result<Json, String> {
    let mut order: Vec<usize> = (0..blocks(file).len()).collect();
    if block >= order.len() || to >= order.len() {
        return Err(String::new());
    }
    let b = order.remove(block);
    order.insert(to, b);
    arrange(file, &order, None, lang)
}

/// The place of a table ("table:2", "stage:3:2"): its number, the competition's own being -1, and the place.
fn place_in(place: &str) -> Option<(i64, usize)> {
    let side = side(place).filter(|s| s.of.is_none())?;
    match side.list {
        List::Table => Some((-1, side.nth)),
        List::Stage(k) => Some((k as i64, side.nth)),
        _ => None,
    }
}

/// After the number of groups of a stage changed: the items of its groups or the numbers it writes, the list of their sizes
/// and the numbers after it follow. The places of a group that is no more go to the next ones of the groups that stay: with
/// two groups for four, the first two of the third group are the 3rd and the 4th of the first.
pub fn settle(before: &Json, file: &mut Json) {
    let (old, was, stages) = (blocks(before), before.get("stages").arr(), file.get("stages").arr().to_vec());
    if was.len() != stages.len() {
        return;
    }
    let changed = |b: &&Block| group_count(&was[b.at]) != group_count(&stages[b.at]) && (stages[b.at].has("stage") || b.len as i64 == b.count());
    let Some(block) = old.iter().find(changed) else { return };
    let count = group_count(&stages[block.at]);
    let (end, more) = (block.first() + block.count(), count - block.count());
    // numbers that do not run on have others between them: the new ones go after all
    let runs_on = block.numbers.last() == Some(&(end - 1));
    let map = |n: i64| if runs_on && n >= end { n + more } else { n };
    let after_all = old.iter().flat_map(|b| &b.numbers).max().map_or(0, |n| n + 1);
    let own: Vec<i64> = if runs_on { (block.first()..end + more).collect() } else { block.numbers.iter().copied().chain(after_all..).take(count as usize).collect() };
    let sides = || stages[block.at + block.len..].iter().flat_map(|s| s.get("sides").arr()).filter_map(|p| place_in(p.str()?));
    let each = sides().filter(|p| block.numbers.contains(&p.0)).map(|p| p.1).max().unwrap_or(0);
    // and back: with more groups, a place that does not go through is of the group it came from
    let through = stages[block.at].get("qualify").int().and_then(|n| usize::try_from(n).ok()).filter(|n| *n > 0).unwrap_or(usize::MAX);
    let stays = |text: &str| {
        let Some((group, nth)) = place_in(text).and_then(|(n, nth)| Some((block.place(n)?, nth))) else { return text.to_string() };
        let (group, nth) = match group + (nth.max(1) - 1) / through * block.numbers.len() {
            _ if group >= own.len() => (group % own.len(), nth + group / own.len() * each),
            of if (block.numbers.len()..own.len()).contains(&of) => (of, (nth - 1) % through + 1),
            _ => return text.to_string(),
        };
        if own[group] == -1 { format!("table:{nth}") } else { format!("stage:{}:{nth}", own[group]) }
    };
    let mut out = Vec::new();
    for (i, stage) in stages.iter().enumerate() {
        if i > block.at && i < block.at + block.len {
            continue;
        }
        let mut stage = stage.clone();
        renumber_stage(&mut stage, &map);
        if i > block.at && stage.has("sides") {
            // a place of another group has its new number already
            let mut sides = stages[i].get("sides").clone();
            every_text(&mut sides, &|t| Some(stays(t)).filter(|new| new != t).unwrap_or_else(|| all_places(t, &map)));
            stage.set("sides", sides);
        }
        if let Some(b) = old.iter().find(|b| b.at == i && stage.has("stage")) {
            stage.set("stage", if i == block.at { number_of(&own) } else { number_of(&b.numbers.iter().map(|n| map(*n)).collect::<Vec<_>>()) });
        }
        for list in ["size", "sizes"].iter().filter(|_| i == block.at) {
            if let Some(last) = stage.get(list).arr().last().cloned() {
                stage.at_mut(list).and_then(Json::arr_mut).into_iter().for_each(|sizes| sizes.resize(count as usize, last.clone()));
            }
        }
        let listed = !stage.has("stage");
        out.push(stage);
        if i == block.at && listed {
            out.extend((1..count).map(|_| object([("type", Json::Null)])));
        }
    }
    let grown = out.len() as i64 - stages.len() as i64;
    file.set("stages", out);
    each_end(file, &map);
    let after = block.at + block.len;
    each_sparse(file, &map, &|at| Some(if at >= after { (at as i64 + grown) as usize } else { at }));
    if let Some(n) = file.at("constructor.stages").int() {
        file.set("constructor.stages", (n + more).max(0));
    }
}

/// Two stages of a league that a change puts on one day are played side by side, as the tree draws them: they are made
/// together (`phase`), or the game would make the second one when the first is over.
pub fn side_by_side(before: &Json, file: &mut Json) {
    if file.at("class.type").str() != Some("league") {
        return;
    }
    let day = |of: &Json, k: usize| of.find(&format!("stages.{k}.rounds.0")).and_then(|r| r.get("date").str().or(r.at("match.date").str())).map(str::to_string);
    let one = |of: &Json, k: usize| day(of, k).is_some() && day(of, k) == day(of, k - 1);
    for k in 1..file.get("stages").arr().len() {
        let (phases, stages) = (phases(file), file.get("stages").arr());
        let number = |i: usize| stages[i].get("stage").int().unwrap_or(i as i64);
        let named: Vec<i64> = named_by(&stages[k], renumber_stage).into_iter().filter(|n| *n >= 0).collect(); // the table is -1
        // its clubs come from a stage it is made with: it waits for that one again
        if stages[k].has("phase") && (0..k).any(|i| phases[i] == phases[k] && named.contains(&number(i))) {
            file.remove(&format!("stages.{k}.phase"));
            continue;
        }
        let free = named.is_empty() && !["phase", "after", "rounds_from_main"].iter().any(|m| stages[k].has(m));
        let Some(phase) = phases[k - 1].filter(|_| free && one(file, k) && !one(before, k)) else { continue };
        file.set(&format!("stages.{}.phase", k - 1), phase);
        file.set(&format!("stages.{k}.phase"), phase);
    }
}

/// Whether the game plays a stage: some are only dates in the calendar.
pub fn played(stage: &Json) -> bool {
    stage.get("made").bool() != Some(false)
}

/// The first so many places of a list: "stage:0:1", "stage:0:2".
fn listed(list: String, count: i64) -> impl Iterator<Item = String> {
    (1..=count.min(256)).map(move |n| format!("{list}:{n}"))
}

/// The places of a table, then those of its bands ("table:playoff_up:1"). `table` is how a side calls it: also another
/// competition, by its id.
pub fn of_table(table: &str, clubs: i64, bands: &Json) -> Vec<String> {
    let zones = BANDS.iter().flat_map(|b| listed(format!("{table}:{}", b.0), bands.get(b.0).int().unwrap_or(0)));
    listed(table.to_string(), clubs).chain(zones).collect()
}

/// How many clubs a stage played as a table has, or one of its groups: as it says, or as many as its sides name; else as
/// the main table.
pub(super) fn clubs_in(file: &Json, stage: &Json, group: usize) -> i64 {
    let (sides, stages) = (stage.get("sides"), file.get("stages").arr());
    // a source counts the clubs it gives
    let named = |list: &Json| list.arr().iter().map(|s| s.get("count").int().unwrap_or(1)).sum::<i64>();
    let count = match sides.get("drawn") {
        Json::Arr(pots) if matches!(pots.first(), Some(Json::Arr(_))) => pots.len() as i64,
        list if !list.is_null() => named(list) / stages.iter().filter(|s| s.get("sides") == sides).count().max(1) as i64,
        _ => named(sides).max(named(sides.at("one_of.0"))),
    };
    let size = stage.get("size");
    let said = size.arr().get(group).unwrap_or(size).int().or(stage.get("clubs").int()).or(Some(count).filter(|n| *n > 0));
    // groups that are only shown have among them the clubs of the table they are inside: the last one before them with groups, or
    // the main one
    let only_shown = |s: &Json| s.get("display_only").int() == Some(1);
    let main = || match only_shown(stage) {
        false => file.at("table.clubs").int(),
        true => {
            let table = stages.iter().take_while(|s| *s != stage).filter(|s| !only_shown(s) && s.get("opponents").has("groups")).last();
            table.map(|s| clubs_in(file, s, 0)).or(file.at("table.clubs").int()).map(|n| n / group_count(stage))
        }
    };
    said.or_else(main).unwrap_or(32)
}

/// The places a stage may take its teams from: the table and the stages before it, and the list of those that enter a cup
/// with groups.
pub fn places(file: &Json, before: usize) -> Vec<String> {
    if converted(file) {
        return converted_places(file, before);
    }
    let clubs = file.at("table.clubs").int().unwrap_or(32);
    let is = |kind: &str| file.at("class.type").str() == Some(kind);
    let mut out = if is("league") { of_table("table", clubs, file.at("rules.promotion")) } else { Vec::new() };
    // the tables the season starts with: the competition's own and the ones beside it
    let mut parallel = 1;
    for block in blocks(file).iter().take(before) {
        let stage = &file.get("stages").arr()[block.at];
        if !played(stage) {
            continue;
        }
        for (group, n) in block.numbers.iter().enumerate() {
            match (*n, ties(stage)) {
                // the first of the groups of a cup is the competition's own table; a knockout that is its own has no word
                (-1, 0) => out.extend(of_table("table", clubs_in(file, stage, group), stage.get("places"))),
                (-1, _) => {}
                (n, 0) => out.extend(of_table(&format!("stage:{n}"), clubs_in(file, stage, group), stage.get("places"))),
                (n, ties) => out.extend(listed(format!("stage:{n}"), 2 * ties)),
            }
        }
        let own = block.numbers.contains(&-1);
        if ties(stage) == 0 && (own || stage.get("phase").int() == Some(0)) {
            parallel += block.count() - own as i64;
        }
    }
    // the best of the same places of the tables the season starts with
    if parallel > 1 {
        for (a, b) in (1..=4).flat_map(|a| (a..=4).map(move |b| (a, b))) {
            let list = if a == b { format!("best:{a}") } else { format!("best:{a}-{b}") };
            out.extend(listed(list, parallel * (b - a + 1)));
        }
    }
    if is("group_cup") {
        out.extend(listed("entrant".to_string(), clubs));
    }
    out
}

/// The same in the notation of the converted files, with the list of entrants and the groups of the main table.
fn converted_places(file: &Json, before: usize) -> Vec<String> {
    let teams = file.at("table.clubs").int().unwrap_or(32).clamp(2, 64);
    // a file that writes the places of the table without the "L:" goes on that way
    let bare = |s: &Json| s.get("sides").arr().iter().chain(s.get("groups").arr().iter().flat_map(Json::arr)).any(|p| p.str().is_some_and(|p| p.trim_end_matches(',').parse::<i64>().is_ok()));
    let list = if file.get("stages").arr().iter().any(bare) { "" } else { "L:" };
    let mut out: Vec<String> = (1..=teams).map(|n| format!("{list}{n}")).collect();
    let groups = file.at("groups.count").int().unwrap_or(0).clamp(0, 64);
    for g in 0..groups {
        let size = file.at(&format!("groups.sizes.{g}")).int().unwrap_or((teams + groups - 1) / groups);
        out.extend((1..=size.min(256)).map(|n| format!("g{g}:{n}")));
    }
    for block in blocks(file).iter().take(before) {
        let stage = &file.get("stages").arr()[block.at];
        let first = block.first();
        match stage.get("type").str() {
            Some("groups") => {
                let lists = groups_of(stage);
                for (i, n) in block.numbers.iter().enumerate() {
                    let size = lists.get(i).map(|l| l.len() as i64).or(stage.get("size").int()).unwrap_or(4);
                    out.extend((1..=size.min(256)).map(|p| format!("{n}:{p}")));
                }
            }
            Some("league") => out.extend((1..=stage.get("clubs").int().unwrap_or(teams).min(256)).map(|p| format!("{first}:{p}"))),
            Some(_) => {
                let ties = ties(stage);
                for side in ["v", "p"] {
                    out.extend((1..=ties).map(|k| if ties == 1 { format!("{first}:{side}") } else { format!("{first}:{side}{k}") }));
                }
            }
            None => {}
        }
    }
    out
}

/// Two places change with each other; the comma that closes a group stays where it is.
pub fn swap(file: &mut Json, a: &str, b: &str) {
    let of = |p: &str| file.at(p).str().map(|t| (t.trim_end_matches(',').to_string(), t[t.trim_end_matches(',').len()..].to_string()));
    if let (Some(x), Some(y)) = (of(a), of(b)) {
        file.set(a, y.0 + &x.1);
        file.set(b, x.0 + &y.1);
    }
}

// ------------------------------------------------------------------------------------------------ in words

/// "3rd", "3º".
pub fn ordinal(n: i64, lang: Lang) -> String {
    if lang == Lang::Pt {
        return format!("{n}º");
    }
    let suffix = match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
}

/// What gives the names for a place in words.
pub struct Names<'a> {
    /// A stage by its number, with how many ties its last round has (none in a table).
    pub stage: &'a dyn Fn(i64) -> Option<(String, i64)>,
    /// A competition by its id.
    pub comp: &'a dyn Fn(&str) -> String,
    /// In a league the list of the entrants is the table.
    pub league: bool,
    /// For a box of the diagram, which has room for some 30 letters.
    pub short: bool,
    pub lang: Lang,
}

/// A place of the game's words as people say it; `None` when no stage has its number.
fn said(side: &Side, names: &Names) -> Option<String> {
    let lang = names.lang;
    let nth = |n: usize| ordinal(n as i64, lang);
    let (n, comp) = (nth(side.nth), side.of.map(names.comp));
    // of another competition a stage has only its place
    let stage = |k: usize| match &comp {
        Some(c) => Some((format!("{c}, {} {}", pick(lang, "stage", "fase"), k + 1), 0)),
        None => (names.stage)(k as i64),
    };
    let zone = |mark: u8| match mark {
        0 => format!("{n} {}", pick(lang, "of those who go up", "dos que sobem")),
        1 => format!("{n} {}", pick(lang, "for the promotion play-off", "para o play-off do acesso")),
        2 => format!("{n} {}", pick(lang, "for the relegation play-off", "para o play-off do rebaixamento")),
        3 => format!("{n} {}", pick(lang, "of those who go down", "dos que caem")),
        _ => pick(lang, "champion", "campeão").to_string(),
    };
    let of = |mark: u8, name: &str| match mark {
        1 | 2 if names.short => format!("{n} (play-off): {name}"),
        _ => format!("{}: {name}", zone(mark)),
    };
    // in a cup with groups the competition's own table is the first of them
    let own = (names.stage)(-1).filter(|s| s.1 == 0).map(|s| s.0);
    Some(match (side.list, comp.as_ref().or(own.as_ref().filter(|_| matches!(side.list, List::Table | List::Band(_))))) {
        (List::Table, None) => format!("{n} {}", pick(lang, "of the table", "da tabela")),
        (List::Table, Some(c)) => format!("{n}: {c}"),
        (List::Entrant, None) => format!("{n} {}", pick(lang, "of the entrants", "dos participantes")),
        (List::Entrant, Some(c)) => format!("{n} {}: {c}", pick(lang, "of the entrants", "dos participantes")),
        (List::Band(mark), None) => zone(mark),
        (List::Band(mark), Some(c)) => of(mark, c),
        (List::StageBand(k, mark), _) => of(mark, &stage(k)?.0),
        (List::Group(g), None) => format!("{n} {} {g}", pick(lang, "of group", "do grupo")),
        (List::Group(g), Some(c)) => format!("{n} {} {g}: {c}", pick(lang, "of group", "do grupo")),
        (List::StageGroup(k, g), _) => format!("{n} {} {g}: {}", pick(lang, "of group", "do grupo"), stage(k)?.0),
        (List::Stage(k), _) => {
            let (name, ties) = stage(k)?;
            let which = |n: usize, en, pt| if ties == 1 { pick(lang, en, pt).to_string() } else { format!("{} {}", nth(n), pick(lang, en, pt)) };
            match side.nth.checked_sub(ties as usize + 1) {
                _ if ties == 0 => format!("{n}: {name}"),
                None => format!("{}: {name}", which(side.nth, "winner", "vencedor")),
                Some(lost) => format!("{}: {name}", which(lost + 1, "loser", "perdedor")),
            }
        }
        (List::Thirds, _) => format!("{n} {}", pick(lang, "of the best thirds, by the table", "dos melhores terceiros, pela tabela")),
        (List::Best(a, b), _) => match (a == b, lang) {
            (true, Lang::En) => format!("{n} best {} place", nth(a)),
            (true, Lang::Pt) => format!("{n} melhor {} colocado", nth(a)),
            (false, Lang::En) => format!("{n} best of {} to {} place", nth(a), nth(b)),
            (false, Lang::Pt) => format!("{n} melhor do {} ao {} lugar", nth(a), nth(b)),
        },
    })
}

/// A place in words. One that is not known stays as it is.
pub fn words(place: &str, names: &Names) -> String {
    if let Some(side) = side(place) {
        return said(&side, names).unwrap_or_else(|| place.to_string());
    }
    let (stage, lang) = (names.stage, names.lang);
    let place = place.trim_end_matches(',');
    // "3", or "3-5"
    let nth = |n: &str| Some(match n.split_once('-') {
        Some((a, b)) => format!("{} {} {}", ordinal(a.parse().ok()?, lang), pick(lang, "to", "ao"), ordinal(b.parse().ok()?, lang)),
        None => ordinal(n.parse().ok()?, lang),
    });
    // "@27-32": only among these stages
    let among = |list: &str| {
        let name = |n: &str| n.parse().ok().and_then(stage).map_or(n.to_string(), |s| s.0);
        let parts = list.split(',').filter(|r| !r.is_empty()).map(|r| r.split_once('-').map_or_else(|| name(r), |(a, b)| format!("{} – {}", name(a), name(b))));
        let text = parts.collect::<Vec<_>>().join(", ");
        if text.is_empty() { text } else { format!(" ({text})") }
    };
    let read = || {
        let of = |n: String, en: &'static str, pt: &'static str| Some(format!("{n} {}", pick(lang, en, pt)));
        if let Some(n) = nth(place) {
            return of(n, "of the table", "da tabela");
        }
        let (a, b) = place.split_once(':')?;
        match a {
            "campeao" => return Some(format!("{}: {}", pick(lang, "champion", "campeão"), (names.comp)(b))),
            "vice" => return Some(format!("{}: {}", pick(lang, "runner-up", "vice-campeão"), (names.comp)(b))),
            "terceiro" => return Some(format!("{}: {}", pick(lang, "3rd place", "3º lugar"), (names.comp)(b))),
            _ if a.contains('_') => return Some(format!("{}: {}", nth(b)?, (names.comp)(a))),
            _ => {}
        }
        let (b, list) = b.split_once('@').unwrap_or((b, ""));
        // -1 is the table, or the first stage of a tournament
        if let Some(k) = a.strip_prefix('e').unwrap_or(a).parse::<i64>().ok().filter(|k| *k >= 0 || stage(*k).is_some()) {
            let name = stage(k)?.0;
            let which = |w: &'static str, n: &str| nth(n).map_or(w.to_string(), |n| format!("{n} {w}"));
            return match b.chars().next()? {
                'v' => Some(format!("{}: {name}", which(pick(lang, "winner", "vencedor"), &b[1..]))),
                'p' => Some(format!("{}: {name}", which(pick(lang, "loser", "perdedor"), &b[1..]))),
                _ => Some(format!("{}: {name}", nth(b)?)),
            };
        }
        let n = nth(b)?;
        match (a.chars().next()?, &a[1..]) {
            _ if a == "-1" || names.league && a == "L" => of(n, "of the table", "da tabela"),
            ('L', "") => of(n, "of the list", "da lista"),
            ('R', "") => of(n, "of the ordered list", "da lista ordenada"),
            ('Q', "") => of(n, "of the qualifiers", "dos classificados"),
            ('a', "") => of(n, "continental place", "vaga continental"),
            ('g', g) => Some(format!("{n} {} {}", pick(lang, "of group", "do grupo"), g.parse::<i64>().ok()?)),
            ('s', k) => Some(format!("{n} {}{}", if lang == Lang::En { format!("best {} place", nth(k)?) } else { format!("melhor {} colocado", nth(k)?) }, among(list))),
            ('a', k) => Some(format!("{n} {}{}", if lang == Lang::En { format!("best {} place by percentage", nth(k)?) } else { format!("melhor {} colocado pelo aproveitamento", nth(k)?) }, among(list))),
            _ if a == "rank" => of(n, "of the ranking", "do ranking"),
            _ if a == "draw" => of(n, "drawn", "do sorteio"),
            _ => None,
        }
    };
    read().unwrap_or_else(|| place.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub::library::LIBRARY;

    fn league() -> Json {
        Json::parse(r#"{"constructor": {"stages": 4}, "stages": [
            {"type": "groups", "groups": [["1", "4", "2,", "3", "5"]]}, {"type": null},
            {"type": "knockout", "sides": ["0:1", "1:1"], "home": "somada sem 0 1"},
            {"type": "final", "sides": ["2:v"]}],
            "end": {"champion": "final 3", "moves": ["3:v -1:8 > @1"], "keep": ["@477 3:v 3:p", "s2:1@0-1"]},
            "variants": [{"from": 2002, "stages": {"2": {"home": "somada sem 0"}}, "end": {"champion": "final 2"}}],
            "presets": [{"patch": {"stages": {"2": {"home": "tabela"}}}}]}"#).unwrap()
    }

    #[test]
    fn numbers_and_groups() {
        let f = league();
        let b = blocks(&f);
        assert_eq!(b.iter().map(|b| (b.at, b.len, b.numbers.clone())).collect::<Vec<_>>(), [(0, 2, vec![0, 1]), (2, 1, vec![2]), (3, 1, vec![3])]);
        let g = groups_of(&f.get("stages").arr()[0]);
        assert_eq!(g[1][0], ("groups.0.3".to_string(), "3".to_string()));
        // every stage of the library that writes its numbers follows the one before
        for (key, text) in LIBRARY {
            let f = Json::parse(text).unwrap();
            let b = blocks(&f);
            assert_eq!(b.iter().map(|b| b.len).sum::<usize>(), f.get("stages").arr().len(), "{key}");
        }
    }

    #[test]
    fn adding_moving_and_taking_out() {
        let f = league();
        assert!(remove(&f, 0, Lang::En).is_err(), "the next stage uses its clubs");
        assert!(remove(&f, 2, Lang::En).is_err(), "the champion comes from it");
        assert!(shift(&f, 1, 0, Lang::En).is_err());
        let more = add(&f, "knockout", Lang::En).unwrap();
        assert_eq!((more.at("constructor.stages").int(), more.get("stages").arr().len()), (Some(5), 5));
        assert_eq!(more.at("stages.4.sides.0").str(), Some("0:1"));
        // before the groups: the numbers of the groups, and of everything that names them, go up
        let mut free = more.clone();
        free.set("stages.4.sides", vec![Json::from("-1:1"), Json::from("-1:2")]);
        free.set("stages.4.home", "tabela");
        let moved = shift(&free, 3, 0, Lang::En).unwrap();
        assert_eq!(moved.at("stages.3.sides").text(), Json::from(vec![Json::from("1:1"), Json::from("2:1")]).text());
        assert_eq!(moved.at("stages.3.home").str(), Some("somada sem 1 2"));
        assert_eq!(moved.at("end.champion").str(), Some("final 4"));
        assert_eq!(moved.at("end.moves.0").str(), Some("4:v -1:8 > @1"));
        assert_eq!((moved.at("end.keep.0").str(), moved.at("end.keep.1").str()), (Some("@477 4:v 4:p"), Some("s2:1@1-2")));
        assert_eq!(moved.at("presets.0.patch.stages").members()[0].0, "3");
        assert_eq!((moved.at("variants.0.stages.3.home").str(), moved.at("variants.0.end.champion").str()), (Some("somada sem 1"), Some("final 3")));
        assert_eq!(remove(&shift(&moved, 0, 3, Lang::En).unwrap(), 3, Lang::En).unwrap(), f);
        // a year that writes the stages as a list, and one that needs a stage of the others
        free.set("variants.0.stages", vec![object([]), object([]), object([("legs", 1i64.into())])]);
        assert_eq!(remove(&free, 3, Lang::En).unwrap().at("variants.0.stages.2.legs").int(), Some(1));
        assert_eq!(shift(&free, 3, 0, Lang::En).unwrap().at("variants.0.stages").members(), [("3".to_string(), object([("legs", 1i64.into())]))]);
        free.set("variants.0.end.champion", "final 4");
        assert!(remove(&free, 3, Lang::En).unwrap_err().contains("by year"));
    }

    #[test]
    fn one_more_group() {
        let f = league();
        let mut g = f.clone();
        g.set("stages.0.groups", vec![Json::from(vec![Json::from("1,"), Json::from("4,"), Json::from("2")])]);
        settle(&f, &mut g);
        assert_eq!(g.get("stages").arr().len(), 5);
        assert_eq!((g.at("constructor.stages").int(), g.at("end.champion").str()), (Some(5), Some("final 4")));
        assert_eq!(g.at("stages.3.sides").text(), Json::from(vec![Json::from("0:1"), Json::from("1:1")]).text());
        assert_eq!(g.at("stages.4.sides.0").str(), Some("3:v"));
        g.set("stages.0.groups", f.at("stages.0.groups").clone());
        let before = {
            let mut b = f.clone();
            b.set("stages.0.groups", vec![Json::from(vec![Json::from("1,"), Json::from("4,"), Json::from("2")])]);
            settle(&f, &mut b);
            b
        };
        settle(&before, &mut g);
        assert_eq!(g, f);
    }

    /// A stage that writes its numbers has as many as its groups, and the ones after it follow; so do the sizes of a list. A
    /// number of groups out of reason is not made.
    #[test]
    fn more_and_fewer_groups_with_their_numbers() {
        let library = |key: &str| Json::parse(LIBRARY.iter().find(|x| x.0 == key).unwrap().1).unwrap();
        let of = |f: &Json, count: i64| {
            let mut g = f.clone();
            g.set("stages.0.count", count);
            settle(f, &mut g);
            g
        };
        let numbers = |f: &Json| blocks(f).into_iter().map(|b| b.numbers).collect::<Vec<_>>();
        for key in ["nir_lge_cup", "ire_lge_cup", "ita_cup", "gre_cup"] {
            let f = library(key);
            let count = f.at("stages.0.count").int().unwrap();
            for new in [count - 1, count + 2] {
                let g = of(&f, new);
                assert_eq!(numbers(&g), [(-1..new - 1).collect(), vec![new - 1]], "{key}");
                assert_eq!((g.at("constructor.stages").int(), g.get("stages").arr().len()), (f.at("constructor.stages").int().map(|n| n + new - count), 2), "{key}");
                assert!(g.at("stages.0.size").arr().is_empty() || g.at("stages.0.size").arr().len() as i64 == new, "{key}");
                let mut back = of(&g, count);
                if new < count {
                    back.set("stages.0.size", f.at("stages.0.size").clone()); // the last sizes of a list are gone
                }
                assert!(back == f, "{key} {new}: and back");
            }
        }
        // the places of the groups that are no more: two groups with four through, for four with two
        let sides: Vec<String> = of(&library("nir_lge_cup"), 2).at("stages.1.sides").arr().iter().filter_map(|s| s.str().map(str::to_string)).collect();
        let mut sorted = sides.clone();
        sorted.sort();
        assert_eq!(sorted, ["stage:0:1", "stage:0:2", "stage:0:3", "stage:0:4", "table:1", "table:2", "table:3", "table:4"], "{sides:?}");
        // numbers with others between them
        let f = Json::parse(r#"{"stages": [{"type": "groups", "stage": [-1, 1, 3], "count": 3}, {"type": "groups", "stage": [0, 2, 4], "count": 3}]}"#).unwrap();
        assert_eq!(numbers(&of(&f, 4)), [vec![-1, 1, 3, 5], vec![0, 2, 4]]);
        for huge in [r#"{"stages": [{"type": "groups", "count": 99999999999}]}"#, r#"{"stages": [{"type": "groups", "stage": [0, 200000000]}]}"#] {
            assert_eq!(blocks(&Json::parse(huge).unwrap())[0].count(), MOST_GROUPS);
        }
    }

    /// In a tournament the numbers are written, from -1.
    #[test]
    fn a_tournament() {
        let f = Json::parse(LIBRARY.iter().find(|x| x.0 == "fifa_world_cup").unwrap().1).unwrap();
        let b = blocks(&f);
        assert_eq!((b[0].first(), b[0].count(), b[1].first()), (-1, 8, 7));
        let more = add(&f, "knockout", Lang::En).unwrap();
        assert_eq!((more.at("stages.2.stage").int(), more.at("constructor.stages").int()), (Some(8), Some(9)));
        assert_eq!(remove(&more, 2, Lang::En).unwrap(), f);
        // numbers that do not run on stay as they are while the order does
        let f = Json::parse(r#"{"stages": [{"stage": [-1, 1, 3], "type": "knockout"}, {"stage": [0, 2, 4], "type": "knockout", "sides": ["3:v"]}]}"#).unwrap();
        assert_eq!(blocks(&f).iter().map(|b| b.numbers.clone()).collect::<Vec<_>>(), [vec![-1, 1, 3], vec![0, 2, 4]]);
        let more = add(&f, "groups", Lang::En).unwrap();
        assert_eq!((more.at("stages.0.stage"), more.at("stages.2.stage").int()), (f.at("stages.0.stage"), Some(5)));
        assert_eq!(more.at("stages.1.sides.0").str(), Some("3:v"));
    }

    fn names<'a>(lang: Lang) -> Names<'a> {
        Names { stage: &|n| Some((format!("stage {n}"), (n.abs() == 1) as i64 * 2)), comp: &|id| id.to_uppercase(), league: true, short: false, lang }
    }

    /// The places offered to a stage come from before it, and each one has its words.
    #[test]
    fn places_offered() {
        assert_eq!(places(&league(), 1)[32..], ["0:1", "0:2", "0:3", "1:1", "1:2"], "the table without L:, then the two groups");
        for (key, text) in LIBRARY.iter().filter(|x| super::super::project::is_comp(x.0)) {
            let f = Json::parse(text).unwrap();
            for p in places(&f, usize::MAX) {
                assert_ne!(words(&p, &names(Lang::En)), p, "{key}");
                assert!(converted(&f) || side(&p).is_some(), "{key}: {p}");
            }
        }
    }

    /// A league in the words the game plays: two tables side by side, ties and a table of their winners.
    fn own_words() -> Json {
        Json::parse(r#"{"class": {"type": "league"}, "table": {"clubs": 3}, "rules": {"promotion": {"direct": 1, "playoff_up": 0, "playoff_down": 2, "relegated": 0}},
            "calendar": {"rounds": [{"date": "19/05", "year": 1, "weekday": "sun", "slot": "afternoon"}]}, "stages": [
            {"type": "league", "stage": 0, "phase": 0, "size": 3, "places": {"direct": 1}},
            {"type": "knockout", "stage": 1, "sides": ["stage:0:direct:1", {"from": "x_y", "count": 2}, "best:1-2:3"], "rounds": [{"teams": [4, 2, 4, 0]}]},
            {"type": "league", "stage": 2, "sides": {"drawn": ["stage:1:1", "stage:1:2", "pol_first:stage:1:2"]}, "after": [1]}]}"#).unwrap()
    }

    #[test]
    fn the_words_the_game_plays() {
        let mut f = own_words();
        assert!(!converted(&f) && converted(&league()));
        let all = places(&f, usize::MAX).join(" ");
        let own = "table:1 table:2 table:3 table:direct:1 table:playoff_down:1 table:playoff_down:2 stage:0:1 stage:0:2 stage:0:3 stage:0:direct:1 stage:1:1 stage:1:2 stage:1:3 stage:1:4 stage:2:1 stage:2:2 stage:2:3 best:1:1 best:1:2 best:1-2:1";
        assert!(all.starts_with(own), "{all}");
        assert_eq!(places(&f, 0).len(), 6);
        f.set("stages.0.made", false);
        assert!(!places(&f, usize::MAX).iter().any(|p| p.starts_with("stage:0") || p.starts_with("best")), "nobody plays the first stage");
        f.remove("stages.0.made");
        for (place, en, pt) in [
            ("table:3", "3rd of the table", "3º da tabela"),
            ("table:playoff_down:2", "2nd for the relegation play-off", "2º para o play-off do rebaixamento"),
            ("stage:0:2", "2nd: stage 0", "2º: stage 0"),
            ("stage:0:direct:1", "1st of those who go up: stage 0", "1º dos que sobem: stage 0"),
            ("stage:1:2", "2nd winner: stage 1", "2º vencedor: stage 1"),
            ("stage:1:3", "1st loser: stage 1", "1º perdedor: stage 1"),
            ("best:2:1", "1st best 2nd place", "1º melhor 2º colocado"),
            ("best:1-2:3", "3rd best of 1st to 2nd place", "3º melhor do 1º ao 2º lugar"),
            ("group:2:3", "3rd of group 2", "3º do grupo 2"),
            ("stage:0:group:1:2", "2nd of group 1: stage 0", "2º do grupo 1: stage 0"),
            ("entrant:33", "33rd of the entrants", "33º dos participantes"),
            ("ita_cup:entrant:5", "5th of the entrants: ITA_CUP", "5º dos participantes: ITA_CUP"),
            ("nor_prm:12", "12th: NOR_PRM", "12º: NOR_PRM"),
            ("nor_prm:playoff_down:1", "1st for the relegation play-off: NOR_PRM", "1º para o play-off do rebaixamento: NOR_PRM"),
            ("pol_first:stage:1:14", "14th: POL_FIRST, stage 2", "14º: POL_FIRST, fase 2"),
            ("pol_first:stage:1:champion:1", "champion: POL_FIRST, stage 2", "campeão: POL_FIRST, fase 2"),
        ] {
            assert_eq!((words(place, &names(Lang::En)).as_str(), words(place, &names(Lang::Pt)).as_str()), (en, pt));
        }
        assert_eq!(words("nor_prm:playoff_down:1", &Names { short: true, ..names(Lang::Pt) }), "1º (play-off): NOR_PRM");

        // what names a stage follows its number, also in a draw and in what it waits for; another competition's stays
        let more = add(&f, "league", Lang::En).unwrap();
        assert_eq!((more.at("stages.3.stage").int(), more.at("stages.3.after.0").int()), (Some(3), Some(1)));
        let mut free = more.clone();
        free.set("stages.3", Json::parse(r#"{"type": "league", "stage": 3, "sides": ["table:1", "table:2"]}"#).unwrap());
        free.set("stages.2.within_points", Json::parse(r#"{"points": 3, "between": ["stage:1:1", "table:3"]}"#).unwrap());
        free.set("stages.2.seeds", Json::parse(r#"{"by": "campaign", "without": [-1, 1]}"#).unwrap());
        let moved = shift(&free, 3, 1, Lang::En).unwrap();
        assert_eq!(moved.at("stages.3.sides.drawn").text(), Json::from(["stage:2:1", "stage:2:2", "pol_first:stage:1:2"].map(Json::from).to_vec()).text());
        assert_eq!((moved.at("stages.3.after.0").int(), moved.at("stages.2.sides.0").str(), moved.at("stages.1.stage").int()), (Some(2), Some("stage:0:direct:1"), Some(1)));
        assert_eq!((moved.at("stages.3.within_points.between.0").str(), moved.at("stages.3.within_points.points").int()), (Some("stage:2:1"), Some(3)));
        assert_eq!(moved.at("stages.3.seeds.without").text(), Json::from(vec![Json::from(-1), Json::from(2)]).text());
        assert!(remove(&f, 1, Lang::En).is_err() && shift(&f, 2, 1, Lang::En).is_err());

        // the first of a kind: after the last day of the league, and numbered
        let mut bare = f.clone();
        bare.set("stages", Vec::new());
        let last = add(&add(&bare, "knockout", Lang::En).unwrap(), "league", Lang::En).unwrap();
        assert_eq!((last.at("stages.0.stage").int(), last.at("stages.1.stage").int(), last.at("stages.0.sides.1").str()), (Some(0), Some(1), Some("table:2")));
        assert_eq!((last.at("stages.0.rounds.0.match.date").str(), last.at("stages.0.rounds.0.match.weekday").str(), last.at("stages.0.rounds.0.draw.date").str()), (Some("26/05"), Some("sun"), Some("21/05")));
        assert_eq!((last.at("stages.1.rounds.2.date").str(), last.at("stages.1.rounds.2.year").int()), (Some("16/06"), Some(1)));
        bare.set("class.type", "group_cup");
        assert_eq!(places(&bare, usize::MAX).join(" "), "entrant:1 entrant:2 entrant:3", "the clubs that wait for the knockout are in no group");
        bare.set("class.type", "cup");
        let cup = add(&bare, "knockout", Lang::En).unwrap();
        assert_eq!((cup.at("stages.0.stage").int(), cup.at("stages.0").has("sides")), (Some(-1), false));
    }

    /// The first group of a cup is the table of the game's words, and keeps its clubs' places when it gets another number.
    #[test]
    fn a_cup_with_groups() {
        let f = Json::parse(r#"{"class": {"type": "group_cup"}, "table": {"clubs": 7}, "stages": [{"type": "groups", "stage": [-1, 0], "count": 2, "size": [3, 4]},
            {"type": "knockout", "stage": 1, "sides": ["table:1", "stage:0:1"], "rounds": [{"teams": [2, 1, 2, 0]}]}, {"type": "groups", "stage": [2, 3], "count": 2, "size": 4}]}"#).unwrap();
        let all = places(&f, 1).join(" ");
        assert!(all.starts_with("table:1 table:2 table:3 stage:0:1 stage:0:2 stage:0:3 stage:0:4 best:1:1 best:1:2 best:1-2:1") && all.ends_with("entrant:6 entrant:7"), "{all}");
        let name = |k: i64| Some((format!("Group {}", k + 2), 0));
        let said = |p: &str| words(p, &Names { stage: &name, comp: &|id| id.to_uppercase(), league: false, short: false, lang: Lang::En });
        assert_eq!(["table:2", "table:direct:1", "gre_cup:1", "entrant:7"].map(said), ["2nd: Group 1", "1st of those who go up: Group 1", "1st: GRE_CUP", "7th of the entrants"]);
        assert!(remove(&f, 0, Lang::En).is_err() && shift(&f, 0, 1, Lang::En).is_err(), "the knockout uses their clubs");
        let mut free = f.clone();
        free.remove("stages.1.sides");
        free.set("stages.2.sides", vec![Json::from("table:1"), "stage:1:1".into()]);
        let moved = shift(&free, 1, 0, Lang::En).unwrap();
        assert_eq!(moved.at("stages.2.sides").text(), Json::from(["stage:0:1", "table:1"].map(Json::from).to_vec()).text());
    }

    /// A stage with a list of sides for each of its groups.
    #[test]
    fn a_list_for_each_group() {
        let f = Json::parse(r#"{"class": {"type": "league"}, "stages": [{"type": "groups", "stage": [0, 1], "sides": [["table:1", "table:4"], ["table:2", "table:3"]]},
            {"type": "knockout", "stage": 2, "sides": ["stage:0:1", "stage:1:1"], "rounds": [{"teams": [2, 1, 2, 0]}]}]}"#).unwrap();
        assert_eq!((group_count(f.at("stages.0")), blocks(&f)[1].first()), (2, 2));
        assert_eq!(groups_of(f.at("stages.0"))[1][0], ("sides.1.0".to_string(), "table:2".to_string()));
        assert!(!converted(&f));
        assert_eq!(places(&f, 1)[32..], ["stage:0:1", "stage:0:2", "stage:1:1", "stage:1:2"]);
    }

    #[test]
    fn places_in_words() {
        let name = |k: i64| (0..3).contains(&k).then(|| (["Group A", "Group B", "Final"][k as usize].to_string(), 0));
        let say = |p: &str, league, lang| words(p, &Names { stage: &name, comp: &|id| id.to_uppercase(), league, short: false, lang });
        let en = |p: &str| say(p, false, Lang::En);
        let pt = |p: &str| say(p, false, Lang::Pt);
        assert_eq!((en("-1:3"), pt("3")), ("3rd of the table".into(), "3º da tabela".into()));
        assert_eq!((en("1:2,"), pt("2:v")), ("2nd: Group B".into(), "vencedor: Final".into()));
        assert_eq!((en("0:p2"), pt("g4:1")), ("2nd loser: Group A".into(), "1º do grupo 4".into()));
        assert_eq!((en("s2:1"), pt("a3:2")), ("1st best 2nd place".into(), "2º melhor 3º colocado pelo aproveitamento".into()));
        assert_eq!((en("L:22"), en("x:y"), en("9:1")), ("22nd of the list".into(), "x:y".into(), "9:1".into()));
        assert_eq!((say("L:6", true, Lang::Pt), pt("L:48-51")), ("6º da tabela".into(), "48º ao 51º da lista".into()));
        assert_eq!((pt("campeao:per_apertura"), en("vice:per_apertura")), ("campeão: PER_APERTURA".into(), "runner-up: PER_APERTURA".into()));
        assert_eq!((en("ven_apertura:1-8"), pt("Q:2")), ("1st to 8th: VEN_APERTURA".into(), "2º dos classificados".into()));
        assert_eq!((en("s2:1@0-1"), pt("s2:1@7-9,2")), ("1st best 2nd place (Group A – Group B)".into(), "1º melhor 2º colocado (7 – 9, Final)".into()));
        let mut f = league();
        swap(&mut f, "stages.0.groups.0.2", "stages.0.groups.0.3");
        assert_eq!((f.at("stages.0.groups.0.2").str(), f.at("stages.0.groups.0.3").str()), (Some("3,"), Some("2")));
    }

    /// A group for the title and one for the relegation, on the same days.
    #[test]
    fn stages_of_one_day_are_made_together() {
        let of = |second: &str| Json::parse(&format!(r#"{{"class": {{"type": "league"}}, "stages": [
            {{"type": "league", "stage": 0, "sides": ["table:1", "table:2"], "rounds": [{{"date": "28/05", "year": 1}}]}}, {second}]}}"#)).unwrap();
        let phase = |file: &Json, k: usize| file.at(&format!("stages.{k}.phase")).int();
        let mut split = of(r#"{"type": "league", "stage": 1, "sides": ["table:3", "table:4"], "rounds": [{"date": "28/05", "year": 1}]}"#);
        side_by_side(&Json::Null, &mut split);
        assert_eq!((phase(&split, 0), phase(&split, 1)), (Some(1), Some(1)));
        // the winners of the first in it: made when it is over
        split.set("stages.1.sides", Json::parse(r#"["stage:0:1", "table:3"]"#).unwrap());
        side_by_side(&Json::Null, &mut split);
        assert_eq!((phase(&split, 0), phase(&split, 1)), (Some(1), None));
        let mut later = of(r#"{"type": "league", "stage": 1, "sides": ["table:3", "table:4"], "rounds": [{"date": "05/06", "year": 1}]}"#);
        side_by_side(&Json::Null, &mut later);
        assert_eq!(phase(&later, 1), None);
    }
}
