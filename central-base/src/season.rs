//! What a hub file says: the player's file over the original's (`overlay`), and in one season its own values with the
//! variants that hold that year over them (FORMATO §4), one at a time (`value`, `stage_value`) or the whole file
//! (`in_season`). Between variants the later one in the list wins, member by member (`calendar` and each list whole).

use crate::json::{object, Json};
use crate::rules::TEXTS;

/// The blocks taken whole: half of a calendar of one file and half of another make no season.
const WHOLE: [&str; 4] = ["calendar", "stages", "entrants", "variants"];

/// The player's file over the original's: it may hold only what it changes. What it gives holds in every season, with any
/// number of clubs and of round robins: the original's exceptions (`variants`, `by_club_count`, `calendar.by_legs`) give
/// way to it, also the ones a copy of the original repeats, but not the ones a file with only its changes says again. The
/// list of `stages` comes whole: in it, what is as in the original is no change, and a stage's own `variants` give way, as
/// the `by_legs` of a calendar do. `variants` of its own go after the original's; a list that repeats some of these, or an
/// empty one, is the whole list.
///
/// One of the original's whose code has another shape than the one the hub plays has the hub's in `by_data`, which goes over it when
/// the player asks for it (`"engine": "data"`).
pub fn overlay(original: &Json, edit: &Json) -> Json {
    if original.has("by_data") && edit.get("engine").str() == Some("data") {
        /// What a file says that the original's does not (it may be a copy of it).
        fn own(edit: &Json, was: &Json) -> Json {
            let Json::Obj(m) = edit else { return edit.clone() };
            let said = m.iter().filter(|(k, v)| k != "by_data" && was.find(k) != Some(v));
            Json::Obj(said.map(|(k, v)| (k.clone(), if WHOLE.contains(&k.as_str()) { v.clone() } else { own(v, was.get(k)) })).collect())
        }
        let mut was = original.clone();
        was.remove("by_data");
        return overlay(&overlay(&was, original.get("by_data")), &own(edit, &was));
    }
    fn over(original: &Json, edit: &Json) -> Json {
        let (Json::Obj(a), Json::Obj(b)) = (original, edit) else { return edit.clone() };
        let mut out = a.clone();
        for (k, v) in b {
            match out.iter_mut().find(|(n, _)| n == k) {
                Some((_, old)) => *old = if WHOLE.contains(&k.as_str()) { v.clone() } else { over(old, v) },
                None => out.push((k.clone(), v.clone())),
            }
        }
        Json::Obj(out)
    }
    /// Takes out of `v` the members `given` has, but for the ones that are as in `same`; of a list of stages, each one's.
    fn without(v: &mut Json, given: &Json, same: &Json) {
        let Json::Obj(m) = v else { return };
        m.retain_mut(|(k, old)| match (given.find(k), old) {
            (Some(g @ Json::Obj(_)), old @ Json::Obj(_)) if !WHOLE.contains(&k.as_str()) => {
                without(old, g, same.get(k));
                !old.members().is_empty()
            }
            (Some(g), Json::Arr(stages)) if k == "stages" => {
                stages.iter_mut().enumerate().for_each(|(i, s)| without(s, g.at(&i.to_string()), same.get(k).at(&i.to_string())));
                stages.iter().any(|s| !s.members().is_empty())
            }
            (g, _) => g.is_none() || g == same.find(k),
        });
    }
    /// A member the file has (`at_mut` alone makes it).
    fn there<'f>(file: &'f mut Json, path: &str) -> Option<&'f mut Json> {
        if file.find(path).is_some() { file.at_mut(path) } else { None }
    }
    let (variants, counts) = (original.get("variants").arr(), original.get("by_club_count"));
    let (mut base, mut mine) = (original.clone(), edit.clone());
    if let Some(one) = there(&mut mine, "variants").filter(|v| !matches!(v, Json::Arr(_) | Json::Null)) {
        *one = Json::Arr(vec![one.clone()]); // a variant outside a list
    }
    let edit = &mine.clone();
    // a copy repeats more of the original's than what says which file it is, the texts and the exceptions
    let other = |k: &str| !TEXTS.contains(&k) && !["identity", "optional", "needs", "variants", "by_club_count"].contains(&k);
    let copy = original.members().iter().any(|(k, v)| other(k) && edit.find(k) == Some(v));
    let list = if copy { Json::Null } else { object([("stages", original.get("stages").clone())]) };
    for (file, same) in [(&mut base, &list)].into_iter().chain(copy.then_some((&mut mine, original))) {
        if let Some(Json::Arr(all)) = there(file, "variants") {
            all.retain_mut(|v| {
                if !variants.contains(v) {
                    return true;
                }
                without(v, edit, same);
                v.members().iter().any(|(k, _)| !["from", "until", "when", "note"].contains(&k.as_str()))
            });
        }
        if let Some(Json::Obj(all)) = there(file, "by_club_count") {
            all.iter_mut().filter(|(n, v)| counts.find(n) == Some(v)).for_each(|(_, v)| without(v, edit, same));
        }
    }
    let (was, now) = (original.get("calendar"), edit.get("calendar"));
    if changes(was, now).iter().any(|path| !path.starts_with("by_legs")) {
        if let Some(Json::Obj(all)) = there(&mut mine, "calendar.by_legs") {
            all.retain(|(n, v)| was.get("by_legs").find(n) != Some(v));
            if all.is_empty() {
                mine.remove("calendar.by_legs");
            }
        }
    }
    let mut out = over(&base, &mine);
    let own = edit.get("variants").arr();
    if !own.is_empty() && !own.iter().any(|v| variants.contains(v)) {
        out.set("variants", [base.get("variants").arr(), own].concat());
    }
    let stages = original.get("stages").arr();
    let numbered = stages.iter().any(|s| !s.get("stage").is_null());
    if let Some(Json::Arr(all)) = there(&mut out, "stages") {
        let same = all.len() == stages.len();
        for (k, s) in all.iter_mut().enumerate() {
            let (was, given) = (stages.get(k).unwrap_or(&Json::Null), s.clone());
            if let Some(Json::Arr(own)) = there(s, "variants") {
                own.iter_mut().filter(|v| was.get("variants").arr().contains(v)).for_each(|v| without(v, &given, was));
            }
            // one without its number has the one of the original's at its place; in a list of another length, nobody's
            let number = if same { was.get("stage").clone() } else { Json::Arr(Vec::new()) };
            if numbered && given.get("stage").is_null() && !number.is_null() {
                s.set("stage", number);
            }
        }
    }
    out
}

/// The file with the values of a ready-made option, which go over it as those of a file with only its changes. But the stages,
/// and the rounds of a stage, go one by one over those of the file, by their order in a list or by their number (from 0) in an
/// object; and `append_rounds` and `round_fixes` are no calendar: they go into each one the file has, the first after its rounds.
pub fn with_option(file: &Json, patch: &Json) -> Json {
    fn over(old: &Json, new: &Json, at: &str) -> Json {
        let mut out = old.clone();
        match (&mut out, new) {
            (Json::Arr(a), Json::Arr(_) | Json::Obj(_)) if ["stages", "stages.rounds"].contains(&at) => {
                let by_number = new.members().iter().filter_map(|(k, v)| Some((k.parse().ok()?, v)));
                for (i, v) in new.arr().iter().enumerate().chain(by_number) {
                    match a.get_mut(i) {
                        Some(old) => *old = over(old, v, at),
                        None => a.push(v.clone()),
                    }
                }
            }
            (Json::Obj(a), Json::Obj(b)) => for (k, v) in b {
                match a.iter_mut().find(|m| m.0 == *k) {
                    Some((_, old)) => *old = over(old, v, &format!("{at}.{k}")),
                    None => a.push((k.clone(), v.clone())),
                }
            },
            _ => return new.clone(),
        }
        out
    }
    let mut edit = patch.clone();
    if patch.has("stages") {
        edit.set("stages", over(file.get("stages"), patch.get("stages"), "stages"));
    }
    let calendar = patch.get("calendar").members();
    let whole = calendar.iter().any(|(k, _)| !["append_rounds", "round_fixes"].contains(&k.as_str()));
    if whole {
        return overlay(file, &edit);
    }
    edit.remove("calendar");
    let mut out = overlay(file, &edit);
    let by_year = (0..out.get("variants").arr().len()).map(|i| format!("variants.{i}.calendar"));
    for at in ["calendar".to_string()].into_iter().chain(by_year) {
        for (k, v) in calendar.iter().filter(|_| !out.at(&at).is_null()).collect::<Vec<_>>() {
            let last = ["segments", "after_christmas"].into_iter().find(|l| !out.at(&at).get(l).arr().is_empty()).unwrap_or("rounds");
            match out.at_mut(&format!("{at}.{last}")) {
                Some(Json::Arr(parts)) if k == "append_rounds" && last == "segments" => parts.push(object([("rounds", v.clone())])),
                Some(Json::Arr(rounds)) if k == "append_rounds" => rounds.extend_from_slice(v.arr()),
                _ => {
                    out.set(&format!("{at}.{k}"), v.clone());
                }
            }
        }
    }
    out
}

/// The paths where two files differ, a block or a list taken whole.
pub fn changes(a: &Json, b: &Json) -> Vec<String> {
    fn walk(a: &Json, b: &Json, path: &str, out: &mut Vec<String>) {
        if a == b {
            return;
        }
        let last = path.rsplit('.').next().unwrap_or("");
        let (Json::Obj(x), Json::Obj(y), false) = (a, b, WHOLE.contains(&last)) else { return out.push(path.to_string()) };
        let names = x.iter().chain(y.iter().filter(|(k, _)| !x.iter().any(|(n, _)| n == k)));
        for (k, _) in names.filter(|(k, _)| k != "by_data") { // (the original's word on itself)
            let at = if path.is_empty() { k.clone() } else { format!("{}.{}", path, k) };
            match (a.has(k), b.has(k)) {
                (true, true) => walk(a.get(k), b.get(k), &at, out),
                _ => out.push(at),
            }
        }
    }
    let mut out = Vec::new();
    walk(a, b, "", &mut out);
    out
}

/// The season of a competition, as its object in the game knows it.
#[derive(Clone, Debug, Default)]
pub struct Season<'a> {
    pub year: i32,
    /// The round robins of the league (`calendar.by_legs`); 0 when not a league's.
    pub legs: i64,
    /// The clubs of the league (`by_club_count`); 0 when not known yet.
    pub clubs: i64,
    /// The `when` conditions that hold among the ones the year does not answer (`group_format_1`: only the code knows).
    pub facts: Vec<&'a str>,
    /// The numbers of the stages the hub plays, when they do not run on from 0 (`numbered`); empty when they do.
    pub stages: Vec<i32>,
    /// Whether it has the matches between clubs its table leaves level (`level_ties`): the table says it when it ends.
    pub ties: bool,
}

impl Season<'_> {
    /// The season of a file by its own words, where there is no game to ask: the legs and the clubs it says.
    pub fn of(file: &Json, year: i32) -> Season<'static> {
        let mut season = Season { year, ..Season::default() };
        season.clubs = value(file, "table.clubs", &season).and_then(Json::int).unwrap_or(0);
        season.legs = value(file, "rules.legs", &season).and_then(Json::int).unwrap_or(0);
        season
    }

    /// The number in the file of the stage in place `k` of the game's object (−1: the competition's own), which has no holes: the k-th of
    /// the ones the season has. `None` past the last one.
    pub fn number(&self, k: i32) -> Option<i32> {
        if k < 0 || self.stages.is_empty() { Some(k) } else { self.stages.get(k as usize).copied() }
    }

    /// The other way round: the place of the stage of a number; `None` for one the season does not have.
    pub fn place(&self, number: i32) -> Option<i32> {
        if number < 0 || self.stages.is_empty() { Some(number) } else { self.stages.iter().position(|n| *n == number).map(|k| k as i32) }
    }

    /// Whether the year answers the condition, and how.
    pub fn by_year(&self, when: &str) -> Option<bool> {
        match when {
            "even_year" => Some(self.year % 2 == 0),
            "odd_year" => Some(self.year % 2 != 0),
            "world_cup_year" => Some(self.year % 4 == 2),
            "euro_year" => Some(self.year % 4 == 0),
            _ => None,
        }
    }

    /// Whether a variant is in force; one whose `from`, `until` or `when` does not read never is.
    pub fn holds(&self, variant: &Json) -> bool {
        let (year, from, until, when) = (self.year as i64, variant.get("from"), variant.get("until"), variant.get("when"));
        (from.is_null() || from.int().is_some_and(|y| year >= y))
            && (until.is_null() || until.int().is_some_and(|y| year <= y))
            && (when.is_null() || when.str().is_some_and(|w| self.by_year(w).unwrap_or_else(|| self.facts.contains(&w))))
    }

    /// The conditions of a file that only the game's code can answer.
    pub fn open_conditions<'f>(&self, file: &'f Json) -> Vec<&'f str> {
        let own = file.get("variants").arr().iter();
        let stages = file.get("stages").arr().iter().flat_map(|s| s.get("variants").arr());
        let mut out: Vec<&str> = own.chain(stages).filter_map(|v| v.get("when").str()).filter(|w| self.by_year(w).is_none()).collect();
        out.sort_unstable();
        out.dedup();
        out
    }
}

/// The variants of a file or of a stage that hold, the winning one first, and then the one of the club count.
fn in_force<'f>(of: &'f Json, season: &Season) -> impl DoubleEndedIterator<Item = &'f Json> {
    let mut held: Vec<&Json> = of.get("by_club_count").find(&season.clubs.to_string()).into_iter().collect();
    held.extend(of.get("variants").arr().iter().filter(|v| season.holds(v)));
    held.into_iter().rev()
}

/// The value at a dotted path in the season, `None` when nobody gives it (a `null` is a value).
pub fn value<'f>(file: &'f Json, path: &str, season: &Season) -> Option<&'f Json> {
    in_force(file, season).find_map(|v| v.find(path)).or_else(|| file.find(path))
}

/// A member of the stage at position `k` of `stages` in the season (the stage has variants of its own).
pub fn stage_value<'f>(file: &'f Json, k: usize, member: &str, season: &Season) -> Option<&'f Json> {
    let path = format!("stages.{}", k);
    let of = |stage: &'f Json| in_force(stage, season).find_map(|v| v.find(member)).or_else(|| stage.find(member));
    in_force(file, season).filter_map(|v| v.find(&path)).find_map(of).or_else(|| of(file.at(&path)))
}

/// A file, or a stage of one, as it is in the season: each member is what `value` and `stage_value` say. A stage only a
/// variant has comes after the others; the variants themselves are left out.
pub fn in_season(file: &Json, season: &Season) -> Json {
    fn over(v: &mut Json, given: &Json) {
        let (m, given) = match (v, given) {
            (Json::Obj(m), Json::Obj(given)) => (m, given),
            (v, given) => return *v = given.clone(),
        };
        for (k, x) in given {
            match m.iter_mut().find(|(n, _)| n == k).map(|(_, old)| old) {
                None => m.push((k.clone(), x.clone())),
                Some(Json::Arr(stages)) if k == "stages" => {
                    // a list, or an object by place
                    let by_place = x.members().iter().filter_map(|(place, stage)| Some((place.parse().ok()?, stage)));
                    for (place, stage) in x.arr().iter().enumerate().chain(by_place).filter(|(_, stage)| !stage.is_null()) {
                        let end = stages.len();
                        match stages.get_mut(place) {
                            Some(old) => over(old, stage),
                            None if place == end => stages.push(stage.clone()),
                            None => {}
                        }
                    }
                }
                Some(old) if WHOLE.contains(&k.as_str()) => *old = x.clone(),
                Some(old) => over(old, x),
            }
        }
    }
    let Json::Obj(own) = file else { return file.clone() };
    let own = own.iter().filter(|(k, _)| k != "variants" && k != "by_club_count").map(|(k, v)| {
        let v = match v {
            Json::Arr(stages) if k == "stages" => stages.iter().map(|s| in_season(s, season)).collect::<Vec<_>>().into(),
            Json::Obj(stages) if k == "stages" => Json::Obj(stages.iter().map(|(k, s)| (k.clone(), in_season(s, season))).collect()),
            v => v.clone(),
        };
        (k.clone(), v)
    });
    let mut out = Json::Obj(own.collect());
    for given in in_force(file, season).rev() {
        let mut given = in_season(given, season);
        ["from", "until", "when"].iter().for_each(|k| {
            given.remove(k);
        });
        over(&mut out, &given);
    }
    out
}

/// The position in `stages` of the game's stage number `stage` (−1, 0, 1...), and which of its groups it is. A stage says
/// its number, the first and the last of a group stage (`"stage": [-1, 2]`) or, when they do not run on, all of them; a
/// stage whose number depends on the edition says none and is found by its kind (a `league`'s table or a cup's), when it
/// is the only one.
pub fn stage_at(file: &Json, stage: i32, league: bool) -> Option<(usize, usize)> {
    let (stages, n) = (file.get("stages").arr(), stage as i64);
    let numbered = stages.iter().enumerate().find_map(|(k, s)| match s.get("stage") {
        Json::Arr(r) if r.len() == 2 => (r[0].int()?..=r[1].int()?).contains(&n).then(|| (k, n.abs_diff(r[0].int().unwrap_or(n)) as usize)),
        Json::Arr(r) => r.iter().position(|x| x.int() == Some(n)).map(|group| (k, group)),
        x => (x.int()? == n).then_some((k, 0)),
    });
    let by_kind = |s: &Json| s.get("stage").is_null() && matches!(s.get("type").str(), Some("league" | "groups")) == league;
    let own_rounds = ["rounds", "segments", "by_legs", "by_stage"].iter().any(|k| file.get("calendar").has(k));
    numbered.or_else(|| {
        let mut of_kind = stages.iter().enumerate().filter(|(_, s)| !own_rounds && by_kind(s)).map(|(k, _)| (k, 0));
        of_kind.next().filter(|_| of_kind.next().is_none())
    })
}

/// The numbers an item of `stages` has in the game; of a range, no more than the 256 of any competition.
fn numbers_of(stage: &Json) -> Vec<i64> {
    numbers(stage.get("stage"))
}

fn numbers(said: &Json) -> Vec<i64> {
    match said {
        Json::Arr(r) if r.len() == 2 => (r[0].int().unwrap_or(0)..=r[1].int().unwrap_or(-1)).take(256).collect(),
        Json::Arr(r) => r.iter().filter_map(Json::int).collect(),
        x => x.int().into_iter().collect(),
    }
}

/// The numbers the stages of a file have in the game.
pub fn stage_numbers(file: &Json) -> impl Iterator<Item = i64> + '_ {
    let by_stage = file.at("calendar.by_stage").members().iter().filter_map(|(k, _)| k.parse().ok());
    file.get("stages").arr().iter().flat_map(numbers_of).chain(by_stage)
}

/// The position in `stages` of the matches between clubs level on points and on the tie-breaks (`tie_matches` with a `level`): only a
/// season whose table ends with such a pair has them (`Season::ties`).
pub fn level_ties(file: &Json) -> Option<usize> {
    file.get("stages").arr().iter().position(|s| s.get("tie_matches").has("level"))
}

/// Whether the season has the stage at position `k` of `stages`: not one that is only in the calendar, or of another season (`made`),
/// nor the matches between level clubs when it has none.
pub fn is_made(file: &Json, k: usize, season: &Season) -> bool {
    stage_value(file, k, "made", season).and_then(Json::bool) != Some(false) && (season.ties || level_ties(file) != Some(k))
}

/// The numbers from 0 on of the stages the season has, when one is missing before others (`Season::stages`). Empty when they run on. The
/// matches between level clubs are before the stages that come after them in the list, whatever their number. A group stage may have
/// fewer groups in some seasons (`stage` in a variant).
pub fn numbered(file: &Json, season: &Season) -> Vec<i32> {
    let stages = file.get("stages").arr();
    let ties = level_ties(file).filter(|_| season.ties);
    let of = |after: usize| {
        let made = stages.iter().enumerate().skip(after).filter(|(k, _)| Some(*k) != ties && is_made(file, *k, season));
        made.flat_map(|(k, _)| stage_value(file, k, "stage", season).map_or_else(Vec::new, numbers)).filter(|n| *n >= 0).map(|n| n as i32).collect::<Vec<i32>>()
    };
    let mut numbers = of(0);
    numbers.sort_unstable();
    numbers.dedup();
    if let Some(k) = ties.filter(|k| is_made(file, *k, season)) {
        let later = of(k);
        let at = numbers.iter().position(|n| later.contains(n)).unwrap_or(numbers.len());
        numbers.splice(at..at, numbers_of(&stages[k]).into_iter().map(|n| n as i32));
        return numbers;
    }
    if numbers.iter().zip(0..).all(|(n, k)| *n == k) { Vec::new() } else { numbers }
}

/// When each stage is made: 0 with the season's table, then one more each time all that was made before is over. The groups beside the
/// season's own table (its item is the one of stage −1) are made with it, and the ones only shown with the table before them. `None` for
/// one the season does not have, which counts for nothing, and for a table of a stretch of the season that says no phase: the first of
/// its results makes it.
pub fn phases(file: &Json, season: &Season) -> Vec<Option<i64>> {
    let mut phase = 0;
    file.get("stages").arr().iter().enumerate().map(|(k, stage)| {
        let said = |member: &str| stage_value(file, k, member, season).filter(|v| !v.is_null());
        let own = numbers_of(stage).first() == Some(&-1);
        let shown = said("display_only").and_then(Json::int) == Some(1);
        let when = said("phase").and_then(Json::int).or(own.then_some(0)).or(shown.then_some(phase));
        if !is_made(file, k, season) || when.is_none() && said("rounds_from_main").is_some() {
            return None;
        }
        phase = when.unwrap_or(phase + 1);
        Some(phase)
    }).collect()
}

/// The exchanges of a ladder of so many `levels` that are made within the year (`turnover.same_year`): the level the clubs leave
/// and the one beside it that they play in the same year, whose season begins when that of the first ends. `true` is from each level
/// to the one below. `level`: the level of a league. The first level turns over with the country, and waits for none.
pub fn within_the_year(turnover: &Json, levels: usize, level: impl Fn(&Json) -> Option<usize>) -> Vec<(usize, usize)> {
    let said = turnover.get("same_year");
    if said.bool() == Some(true) {
        return (1..levels).map(|k| (k - 1, k)).collect();
    }
    let pairs = said.arr().iter().filter_map(|pair| Some((level(pair.at("0"))?, level(pair.at("1"))?)));
    pairs.filter(|(from, to)| *to > 0 && from.abs_diff(*to) == 1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::LIBRARY;

    /// The stages a season has, in places without a hole, and when each is made: a format of some years among the ones of others.
    #[test]
    fn the_stages_of_a_season() {
        let file = Json::parse(r#"{"stages": [{"type": "groups", "stage": [-1, 1]}, {"type": "knockout", "stage": 2, "variants": [{"from": 2006, "made": false}]}, {"type": "knockout", "stage": 3},
            {"type": "groups", "stage": [4, 5], "made": false}, {"type": "groups", "stage": 6}],
            "variants": [{"from": 2006, "stages": {"2": {"made": false}, "3": {"made": true}, "4": {"phase": 4}}}]}"#).unwrap();
        let of = |year: i32| {
            let mut season = Season { year, ..Season::default() };
            season.stages = numbered(&file, &season);
            (phases(&file, &season), season)
        };
        let ((before, first), (after, then)) = (of(2005), of(2006));
        assert_eq!((before, &first.stages[..]), (vec![Some(0), Some(1), Some(2), None, Some(3)], &[0, 1, 2, 3, 6][..]));
        assert_eq!((after, &then.stages[..]), (vec![Some(0), None, None, Some(1), Some(4)], &[0, 1, 4, 5, 6][..]));
        assert_eq!([-1, 1, 2, 4, 5].map(|k| then.number(k)), [Some(-1), Some(1), Some(4), Some(6), None]);
        assert_eq!([-1, 1, 2, 4, 6].map(|n| then.place(n)), [Some(-1), Some(1), None, Some(2), Some(4)]);
        // the matches between level clubs are of the seasons that have a pair: before the play-off that comes after them
        let level = Json::parse(r#"{"stages": [{"stage": [0, 1], "type": "league"}, {"stage": 9, "type": "knockout", "tie_matches": {"between": ["title"], "level": "all"}}, {"stage": 2, "type": "knockout"}]}"#).unwrap();
        let with = Season { ties: true, ..Season::default() };
        assert_eq!((numbered(&level, &Season::default()), numbered(&level, &with)), (vec![], vec![0, 1, 9, 2]));
        assert_eq!((phases(&level, &Season::default()), phases(&level, &with)), (vec![Some(1), None, Some(2)], vec![Some(1), Some(2), Some(3)]));
        let alone = Json::parse(r#"{"stages": [{"stage": 0, "tie_matches": {"between": ["title"], "level": "points"}}]}"#).unwrap();
        assert_eq!((numbered(&alone, &with), is_made(&alone, 0, &Season::default())), (vec![0], false));
        // the last ones missing leave no hole
        let tail = Json::parse(r#"{"stages": [{"stage": 0}, {"stage": 1, "made": false}]}"#).unwrap();
        assert_eq!((numbered(&tail, &first), Season::default().number(3), Season::default().place(3)), (vec![], Some(3), Some(3)));
        // three groups that are two from a year on: the third number is nobody's, and the stages after it keep theirs
        let fewer = Json::parse(r#"{"stages": [{"type": "groups", "stage": [0, 1, 2]}, {"stage": 3}], "variants": [{"from": 2027, "stages": {"0": {"stage": [0, 1]}}}]}"#).unwrap();
        assert_eq!((numbered(&fewer, &Season::of(&fewer, 2026)), numbered(&fewer, &Season::of(&fewer, 2027))), (vec![], vec![0, 1, 3]));
    }

    /// The leagues whose clubs play another in the same year: a whole ladder from the top down, or the pairs of a list, down or up.
    #[test]
    fn who_changes_division_within_the_year() {
        let of = |said: &str| {
            let turnover = Json::parse(&format!(r#"{{"same_year": {said}}}"#)).unwrap();
            within_the_year(&turnover, 5, |v| ["a", "b", "c", "d", "e"].iter().position(|id| v.str() == Some(id)))
        };
        assert_eq!((of("true"), of("false"), of("null")), (vec![(0, 1), (1, 2), (2, 3), (3, 4)], vec![], vec![]));
        assert_eq!(of(r#"[["b", "c"], ["e", "d"]]"#), [(1, 2), (4, 3)]);
        // not the first level, which starts with the country, nor one further away, nor a league of no level
        assert_eq!(of(r#"[["b", "a"], ["a", "c"], ["b", "x"], ["b"]]"#), []);
    }

    /// The shape the hub plays goes under the player's file only when he asks for it.
    #[test]
    fn the_shape_the_hub_plays() {
        let was = Json::parse(r#"{"id": "q", "class": {"type": "international"}, "stages": [{"type": "knockout"}, {"type": "groups"}], "rules": {"bench": 7},
            "by_data": {"class": {"type": "group_cup"}, "stages": [{"type": "groups", "count": 10}]}}"#).unwrap();
        let of = |edit: &str| overlay(&was, &Json::parse(edit).unwrap());
        let (plain, played) = (of(r#"{"rules": {"bench": 5}}"#), of(r#"{"engine": "data", "rules": {"bench": 5}}"#));
        assert_eq!((plain.at("class.type").str(), plain.get("stages").arr().len(), plain.at("rules.bench").int(), overlay(&was, &was) == was), (Some("international"), 2, Some(5), true));
        assert_eq!((played.at("class.type").str(), played.at("stages.0.count").int(), played.get("stages").arr().len(), played.at("rules.bench").int(), played.has("by_data")), (Some("group_cup"), Some(10), 1, Some(5), false));
        // a copy of the original's that asks for it says nothing else
        let mut copy = was.clone();
        copy.set("engine", "data");
        assert_eq!((overlay(&was, &copy).at("class.type").str(), overlay(&was, &copy).at("stages.0.count").int()), (Some("group_cup"), Some(10)));
    }

    #[test]
    fn the_later_variant_wins_member_by_member() {
        let f = Json::parse(r#"{"rules": {"legs": 2, "promotion": {"direct": 1, "relegated": 3}}, "stages": [{"stage": [-1, 1], "size": 4,
            "variants": [{"when": "world_cup_year", "size": 5}, {"when": "format_2", "size": 6}]}, {"stage": 2}],
            "variants": [{"from": 2001, "until": 2002, "rules": {"promotion": {"relegated": 6}}}, {"from": 2002, "rules": {"legs": 4}},
            {"from": 2003, "rules": {"promotion": {"relegated": null}}}]}"#).unwrap();
        let at = |year| Season { year, ..Season::default() };
        let n = |path: &str, year| value(&f, path, &at(year)).and_then(Json::int);
        assert_eq!((n("rules.promotion.relegated", 2000), n("rules.promotion.relegated", 2001), n("rules.promotion.relegated", 2002)), (Some(3), Some(6), Some(6)));
        assert_eq!((n("rules.legs", 2001), n("rules.legs", 2002), n("rules.promotion.direct", 2002)), (Some(2), Some(4), Some(1)));
        assert_eq!(value(&f, "rules.promotion.relegated", &at(2003)), Some(&Json::Null));
        assert_eq!(value(&f, "rules.nothing", &at(2003)), None);
        let size = |season: &Season| stage_value(&f, 0, "size", season).and_then(Json::int);
        assert_eq!((size(&at(2001)), size(&at(2002)), size(&Season { year: 2002, legs: 0, facts: vec!["format_2"], ..Season::default() })), (Some(4), Some(5), Some(6)));
        assert_eq!(at(2001).open_conditions(&f), ["format_2"]);
        assert_eq!((stage_at(&f, 1, true), stage_at(&f, 2, true), stage_at(&f, 3, true)), (Some((0, 2)), Some((1, 0)), None));
        let f = Json::parse(r#"{"stages": [{"stage": [-1, 1, 3], "type": "knockout"}, {"type": "groups"}, {"type": "playoff"}]}"#).unwrap();
        assert_eq!((stage_at(&f, 3, false), stage_at(&f, 0, true), stage_at(&f, 0, false)), (Some((0, 2)), Some((1, 0)), Some((2, 0))));
        assert_eq!(stage_numbers(&f).collect::<Vec<_>>(), [-1, 1, 3]);
        let f = Json::parse(r#"{"stages": [{"stage": null, "type": "groups"}, {"type": "playoff"}, {"type": "knockout"}]}"#).unwrap();
        assert_eq!((stage_at(&f, 0, true), stage_at(&f, 0, false)), (Some((0, 0)), None)); // which of the last two?
        // the list's order, not the years'
        let f = Json::parse(r#"{"variants": [{"from": 2005, "rules": {"legs": 5}}, {"from": 2002, "rules": {"legs": 2}}]}"#).unwrap();
        assert_eq!(value(&f, "rules.legs", &at(2006)).and_then(Json::int), Some(2));
        assert_eq!([2004, 2006, 2008].map(|y| at(y).by_year("euro_year")), [Some(true), Some(false), Some(true)]);
        let holds = |when: &str| at(2003).holds(&Json::parse(when).unwrap());
        assert!(holds(r#"{"from": 2003, "until": 2003, "when": null}"#));
        for wrong in [r#"{"from": "2003"}"#, r#"{"from": 2002.5}"#, r#"{"until": "2003"}"#, r#"{"when": true}"#, r#"{"when": "leap_year"}"#] {
            assert!(!holds(wrong), "{}", wrong);
        }
        let f = Json::parse(r#"{"stages": [{"stage": [0, 9223372036854775807]}, {"stage": 7}]}"#).unwrap();
        assert_eq!(stage_numbers(&f).count(), 257);
        assert!(stage_at(&Json::parse(r#"{"stages": [{"stage": [-1e300, 1e300]}]}"#).unwrap(), 5, true).is_some());
    }

    /// The library in seventeen seasons: every member of a file in a season is what `value` and `stage_value` say, and
    /// there are none besides. The same for the stages a variant changes by place.
    #[test]
    fn a_file_in_a_season() {
        fn leaves(v: &Json, path: &str, out: &mut Vec<String>) {
            match v {
                Json::Obj(m) if !m.is_empty() && path != "calendar" => {
                    m.iter().for_each(|(k, v)| leaves(v, &if path.is_empty() { k.clone() } else { format!("{path}.{k}") }, out));
                }
                _ => out.push(path.to_string()),
            }
        }
        let by_place = r#"{"rules": {"legs": 2, "subs": 3}, "table": {"clubs": 12}, "calendar": {"rounds": [], "extra": 5},
            "by_club_count": {"14": {"rules": {"legs": 1}}},
            "stages": [{"size": 4, "legs": 2, "variants": [{"when": "odd_year", "size": 5}]}, {"type": "knockout", "places": {"direct": 1, "relegated": 2}}],
            "variants": [{"from": 2002, "stages": {"1": {"places": {"relegated": 3}, "variants": [{"when": "even_year", "size": 8}]}, "7": {"type": "final"}}, "table": {"clubs": 14}},
                {"until": 2003, "stages": [{"size": 6, "variants": [{"when": "world_cup_year", "size": 7}]}, null], "calendar": {"rounds": [1]}}]}"#;
        let mut seen = 0;
        for text in crate::library::LIBRARY.iter().map(|f| f.1).chain([by_place]) {
            let f = Json::parse(text).unwrap();
            for year in 1999..2016 {
                let season = Season::of(&f, year);
                let now = in_season(&f, &season);
                let (mut own, mut all) = (Vec::new(), Vec::new());
                leaves(&now, "", &mut own);
                for path in own.iter().filter(|p| *p != "stages") {
                    assert_eq!(value(&f, path, &season), now.find(path), "{path} in {year}");
                }
                for (k, stage) in now.get("stages").arr().iter().enumerate().take(f.get("stages").arr().len()) {
                    let mut own = Vec::new();
                    leaves(stage, "", &mut own);
                    for path in &own {
                        assert_eq!(stage_value(&f, k, path, &season), stage.find(path), "stages.{k}.{path} in {year}");
                    }
                    seen += own.len();
                }
                // nothing of the file or of a variant that holds is missing
                for v in in_force(&f, &season).chain([&f]) {
                    leaves(v, "", &mut all);
                }
                all.retain(|p| !["variants", "by_club_count", "from", "until", "when", "stages"].contains(&p.split('.').next().unwrap()));
                // (a number may take the place of a whole block)
                let there = |p: &String| p.split('.').try_fold(&now, |v, k| if v.members().is_empty() { Some(v) } else { v.find(k) }).is_some();
                assert!(all.iter().all(there), "{year}");
                seen += own.len();
            }
        }
        assert!(seen > 100_000, "{seen}");
        let f = Json::parse(by_place).unwrap();
        let at = |path: &str| [2001, 2002, 2003, 2004].map(|y| in_season(&f, &Season::of(&f, y)).at(path).int());
        assert_eq!(at("stages.0.size"), [Some(6), Some(7), Some(6), Some(4)]);
        assert_eq!(at("stages.1.size"), [None, Some(8), None, Some(8)]);
        assert_eq!((at("stages.1.places.relegated"), at("stages.1.places.direct")), ([Some(2), Some(3), Some(3), Some(3)], [Some(1); 4]));
        assert_eq!((at("rules.legs"), at("rules.subs"), at("calendar.extra")), ([Some(2), Some(1), Some(1), Some(1)], [Some(3); 4], [None, None, None, Some(5)]));
        assert_eq!(in_season(&f, &Season::of(&f, 2002)).get("stages").arr().len(), 2, "there is no place 7");
        assert_eq!((Season::of(&f, 2001).legs, Season::of(&f, 2002).legs, Season::of(&f, 2002).clubs), (2, 1, 14));
        assert!(["from", "variants", "by_club_count"].iter().all(|k| !in_season(&f, &Season::of(&f, 2002)).has(k)));
        let mut more = f.clone();
        more.set("variants", vec![Json::parse(r#"{"stages": {"2": {"type": "final"}}}"#).unwrap()]);
        assert_eq!(in_season(&more, &Season::of(&more, 2001)).at("stages.2.type").str(), Some("final"));
    }

    #[test]
    fn a_file_with_only_what_it_changes() {
        let f = Json::parse(r#"{"id": "x", "rules": {"legs": 2, "points_win": 3}, "calendar": {"rounds": [1, 2], "extra": 5},
            "variants": [{"from": 2002, "rules": {"points_win": 3, "legs": 4}, "calendar": {"rounds": [7]}}]}"#).unwrap();
        let edit = Json::parse(r#"{"id": "x", "rules": {"points_win": 2}, "calendar": {"rounds": [3]}}"#).unwrap();
        let mine = overlay(&f, &edit);
        let at = |year| Season { year, ..Season::default() };
        assert_eq!(value(&mine, "rules.points_win", &at(2003)).and_then(Json::int), Some(2)); // over the variant's too
        assert_eq!(value(&mine, "rules.legs", &at(2003)).and_then(Json::int), Some(4));
        assert_eq!(value(&mine, "calendar", &at(2003)).map(|c| c.text()), Some(edit.get("calendar").text())); // whole: no "extra"
        assert_eq!(changes(&f, &mine), ["rules.points_win", "calendar", "variants"]);
        let whole = overlay(&f, &overlay(&f, &Json::parse(r#"{"rules": {"legs": 1}, "variants": []}"#).unwrap()));
        assert_eq!(changes(&f, &whole), ["rules.legs", "variants"]);
        assert_eq!(value(&whole, "rules.legs", &at(2003)).and_then(Json::int), Some(1));
        assert_eq!(overlay(&edit, &edit), edit);
    }

    /// The exceptions of the original's file give way to what the player changes, given alone or in a copy of the file.
    #[test]
    fn the_player_goes_over_the_originals_exceptions() {
        let file = |id: &str| Json::parse(LIBRARY.iter().find(|(k, _)| *k == id).unwrap().1).unwrap();
        let alone = |id: &str, edit: &str| overlay(&file(id), &Json::parse(edit).unwrap());
        let copy = |id: &str, change: &dyn Fn(&mut Json) -> bool| {
            let mut mine = file(id);
            assert!(change(&mut mine));
            overlay(&file(id), &mine)
        };
        let (win, legs, up, down) = ("rules.points_win", "rules.legs", "rules.promotion.direct", "rules.promotion.relegated");
        let n = |f: &Json, path: &str, year, clubs| value(f, path, &Season { year, clubs, ..Season::default() }).and_then(Json::int);
        // the Irish Premier Division relegates 3 of 12 clubs after 3 round robins, and plays 4 with 10 clubs
        let by_legs = |f: &Json| f.find("calendar.by_legs.3").is_some();
        for f in [alone("ire_prm", r#"{"rules": {"promotion": {"relegated": 2}}}"#), copy("ire_prm", &|f| f.set(down, 2i64))] {
            assert_eq!((n(&f, down, 2001, 12), n(&f, legs, 2001, 12), n(&f, legs, 2001, 10), by_legs(&f)), (Some(2), Some(3), Some(4), true));
        }
        let f = alone("ire_prm", r#"{"rules": {"promotion": {"relegated": 2}}, "by_club_count": {"12": {"rules": {"promotion": {"relegated": 4}}}},
            "variants": [{"from": 2003, "rules": {"legs": 2}}]}"#);
        assert_eq!((n(&f, down, 2001, 12), n(&f, down, 2001, 10), n(&f, legs, 2001, 12), n(&f, legs, 2003, 12)), (Some(4), Some(2), Some(3), Some(2)));
        assert!(!by_legs(&copy("ire_prm", &|f| f.set("calendar.rounds.0.date", "22/08"))));
        assert!(by_legs(&copy("ire_prm", &|f| f.set("calendar.rounds.0.date", "22/08") && f.set("calendar.by_legs.3.rounds.0.date", "22/08"))));
        // the variant of 2000 of the Scottish Premier Division says all of it again; the one of 1999 has 4 round robins
        let f = copy("sco_prm", &|f| f.set(down, 2i64));
        assert_eq!((n(&f, down, 2001, 0), n(&f, legs, 1999, 0)), (Some(2), Some(4)));
        // in a file with only its changes the exceptions are there to stay
        let again = |id: &str, member: &str| {
            let all = file(id).get(member).text();
            alone(id, &format!(r#"{{"id": "{id}", "rules": {{"promotion": {{"relegated": 2}}}}, "{member}": {all}}}"#))
        };
        let (sco, ire) = (again("sco_prm", "variants"), again("ire_prm", "by_club_count"));
        assert_eq!((n(&sco, down, 1998, 0), n(&sco, down, 2001, 0), n(&ire, down, 2001, 10), n(&ire, down, 2001, 12)), (Some(2), Some(1), Some(2), Some(3)));
        assert!(alone("fra_second", r#"{"rules": {"promotion": {"direct": 5, "relegated": 1}}}"#).get("variants").arr().is_empty());
        // variants of the player's own: after the original's, unless the list has some of these or is empty
        let f = alone("fra_second", r#"{"variants": [{"from": 2005, "rules": {"points_win": 2}}]}"#);
        assert_eq!((n(&f, up, 2001, 0), n(&f, win, 2001, 0), n(&f, win, 2005, 0)), (Some(4), Some(3), Some(2)));
        assert_eq!(n(&alone("fra_second", r#"{"variants": []}"#), up, 2001, 0), Some(3));
        let f = copy("pol_second", &|f| f.set(win, 2i64) && f.set("variants.0.rules.points_win", 1i64));
        assert_eq!((n(&f, win, 2000, 0), n(&f, win, 2001, 0)), (Some(2), Some(1)));
        assert_eq!(copy("pol_second", &|f| f.remove("variants.0")).get("variants").arr().len(), 1);
        let f = alone("fra_second", r#"{"variants": {"from": 2005, "rules": {"points_win": 2}}}"#); // outside a list
        assert_eq!((n(&f, up, 2001, 0), n(&f, win, 2005, 0)), (Some(4), Some(2)));
        // what says which file it is, and the texts, do not make it a copy
        let (was, mut f) = (file("sco_prm"), Json::parse(r#"{"rules": {"promotion": {"relegated": 2}}}"#).unwrap());
        assert!(["source", "identity", "status", "variants"].iter().all(|k| f.set(k, was.get(k).clone())));
        let f = overlay(&was, &f);
        assert_eq!((n(&f, down, 1998, 0), n(&f, down, 2001, 0)), (Some(2), Some(1)));
        // of the list of stages only what differs is a change: the dates of even years stay when another member does...
        let rounds = |f: &Json, k, year| stage_value(f, k, "rounds", &Season { year, ..Season::default() }).cloned();
        let (was, bench) = (file("ger_lge_cup"), |f: &mut Json| f.set("stages.0.bench", 9i64));
        let mut stages = was.clone();
        assert!(bench(&mut stages) && rounds(&was, 0, 2001) != rounds(&was, 0, 2002));
        let list = alone("ger_lge_cup", &format!(r#"{{"stages": {}}}"#, stages.get("stages").text()));
        for f in [list, copy("ger_lge_cup", &bench)] {
            assert_eq!((rounds(&f, 0, 2001), rounds(&f, 0, 2002)), (rounds(&was, 0, 2001), rounds(&was, 0, 2002)));
        }
        // ...and a stage's own exceptions give way to its rounds
        let f = copy("uefa_champions_league", &|f| f.set("stages.3.rounds.2.match.date", "25/05"));
        assert!(rounds(&f, 3, 2000) == rounds(&f, 3, 2001) && rounds(&f, 3, 2000) != rounds(&file("uefa_champions_league"), 3, 2000));
        // a copy says all of it: the variant it changed does not come back
        let f = copy("ger_cup", &|f| f.set("variants.0.from", 2003i64) && f.set("variants.0.until", 2003i64));
        assert_eq!((rounds(&f, 0, 2001), rounds(&f, 0, 2003)), (rounds(&f, 0, 2002), rounds(&file("ger_cup"), 0, 2001)));
        // a stage without its number: the original's at its place, or none in a list of another length
        let numberless = |f: &mut Json| (0..4).all(|k| f.remove(&format!("stages.{}.stage", k)));
        let (f, cup) = (file("uefa_champions_league"), copy("uefa_champions_league", &numberless));
        assert!((-1..14).flat_map(|k| [(k, true), (k, false)]).all(|(k, league)| stage_at(&cup, k, league) == stage_at(&f, k, league)));
        assert_eq!(stage_at(&copy("uefa_champions_league", &|f| numberless(f) && f.remove("stages.0")), 12, false), None);
    }

    #[test]
    fn a_ready_made_option() {
        let with = |file: &str, patch: &str| with_option(&Json::parse(file).unwrap(), &Json::parse(patch).unwrap()).text().split_whitespace().collect::<String>();
        let f = r#"{"table":{"clubs":14,"tv":5},"calendar":{"rounds":[1,2],"christmas":{"cases":{}}},"stages":[{"size":4,"legs":2},{"size":5}]}"#;
        assert_eq!((with(f, "{}"), with(f, r#"{"rules": {"bench": 7}}"#)), (f.to_string(), format!(r#"{},"rules":{{"bench":7}}}}"#, &f[..f.len() - 1])));
        // a calendar is whole, and the stages go one by one
        assert_eq!(with(f, r#"{"table": {"clubs": 16}, "calendar": {"rounds": [7]}, "stages": [{}, {"legs": 1}, {"size": 9}]}"#),
            r#"{"table":{"clubs":16,"tv":5},"calendar":{"rounds":[7]},"stages":[{"size":4,"legs":2},{"size":5,"legs":1},{"size":9}]}"#);
        assert_eq!(with(f, r#"{"stages": {"1": {"size": 6}}}"#), f.replace(r#"{"size":5}"#, r#"{"size":6}"#));
        // the rounds of a stage, each with what changes in it
        let cup = r#"{"stages":[{"rounds":[{"home":0,"match":{"date":"19/10","year":0}},{"home":1}]}]}"#;
        for patch in [r#"{"stages": [{"rounds": [{"match": {"date": "22/11"}}, {}]}]}"#, r#"{"stages": {"0": {"rounds": {"0": {"match": {"date": "22/11"}}}}}}"#] {
            assert_eq!(with(cup, patch), cup.replace("19/10", "22/11"));
        }
        // it holds in every season, and what is no calendar goes into each one
        let f = r#"{"table":{"clubs":14},"calendar":{"rounds":[1],"after_christmas":[2]},"variants":[{"from":2002,"table":{"clubs":12,"tv":1},"calendar":{"segments":[{"rounds":[1]}]}},{"from":2003,"calendar":{"rounds":[4]}}]}"#;
        assert_eq!(with(f, r#"{"table": {"clubs": 16}, "calendar": {"append_rounds": [3], "round_fixes": []}}"#),
            r#"{"table":{"clubs":16},"calendar":{"rounds":[1],"after_christmas":[2,3],"round_fixes":[]},"variants":[{"from":2002,"table":{"tv":1},"calendar":{"segments":[{"rounds":[1]},{"rounds":[3]}],"round_fixes":[]}},{"from":2003,"calendar":{"rounds":[4,3],"round_fixes":[]}}]}"#);
        assert_eq!(with(f, r#"{"calendar": {"rounds": [9]}}"#), r#"{"table":{"clubs":14},"calendar":{"rounds":[9]},"variants":[{"from":2002,"table":{"clubs":12,"tv":1}}]}"#);
    }
}
