//! The days a competition is played on in a season, and new dates for a cup.

use super::project::Edit;
use super::stages::{blocks, played as is_played};
use super::years::{in_year, places, written_at};
use crate::hub::calendar::{cup, generate, league_rounds, rounds_of, to_json, Day, Request, Round, WEEKDAYS};
use crate::hub::json::{object, Json};
use crate::hub::lang::Lang;
use crate::hub::pack::original;
use crate::hub::season::Season;
use crate::hub::validate::{phases, rounds_for};

/// The first season the game plays.
pub const FIRST_YEAR: i32 = 2001;

/// A day with matches, by the member of the file that says it.
#[derive(Clone, Debug, PartialEq)]
pub struct Played {
    pub day: Day,
    pub path: String,
}

/// The day of one round written alone.
pub fn day_of(round: &Json, year: i32) -> Option<Day> {
    // a day of a cup's draw has no time
    let mut r = round.clone();
    if r.get("slot").str().is_none() {
        r.set("slot", "afternoon");
    }
    r.remove("tv");
    rounds_of(&object([("rounds", vec![r].into())]), year).first().map(|r| r.day)
}

/// The year-end dates are counted from the last round before them (`reference`): it goes with the list of a `calendar`
/// that grows or shrinks.
pub fn settle(before: &Json, file: &mut Json, calendar: &str) {
    let at = format!("{calendar}.christmas.reference");
    let last = |f: &Json| f.at(&format!("{calendar}.rounds")).arr().len() as i64 - 1;
    let (was, now) = (before.at(&at).int(), last(file).max(0));
    if was == Some(last(before)) && file.at(&at).int() == was {
        file.set(&at, now);
    }
}

/// The lists of a stage with a date for each group or match, besides its rounds.
const BY_GROUP: [&str; 3] = ["rounds_by_group", "rounds_by_group_half", "group_matches"];

/// The days of the main table and of the stages in the season of `year`, in the order of the file.
pub fn played(file: &Json, year: i32) -> Vec<Played> {
    let mut out = Vec::new();
    let mut add = |v: &Json, path: String| {
        if let Some(day) = day_of(v, year) {
            out.push(Played { day, path });
        }
    };
    let calendar = file.get("calendar");
    let main = rounds_of(calendar, year);
    if main.is_empty() {
        for (i, r) in calendar.get("rounds").arr().iter().enumerate() {
            add(r, format!("calendar.rounds.{i}"));
        }
    }
    for (i, stage) in file.get("stages").arr().iter().enumerate() {
        for list in ["matchdays", "rounds"] {
            for (k, r) in stage.get(list).arr().iter().enumerate() {
                let path = format!("stages.{i}.{list}.{k}");
                if r.has("match") { add(r.get("match"), path + ".match") } else { add(r, path) }
            }
        }
        for list in BY_GROUP {
            for (g, group) in stage.get(list).arr().iter().enumerate() {
                group.arr().iter().enumerate().for_each(|(k, r)| add(r, format!("stages.{i}.{list}.{g}.{k}")));
            }
        }
    }
    for (k, r) in file.at("playoff.rounds").arr().iter().enumerate() {
        add(r.get("match"), format!("playoff.rounds.{k}.match"));
    }
    let listed = calendar.get("rounds").arr().len();
    let of_main = main.iter().enumerate().map(|(i, r)| Played { day: r.day, path: if i < listed { format!("calendar.rounds.{i}") } else { "calendar".to_string() } });
    of_main.chain(out).collect()
}

/// The stages that take dates, in the order they are played: the list of rounds, whether they are knockout rounds, and
/// how many.
fn dated(file: &Json) -> Vec<(String, bool, usize)> {
    let stages = file.get("stages").arr();
    blocks(file).iter().filter_map(|b| {
        let list = ["matchdays", "rounds"].into_iter().find(|l| !stages[b.at].get(l).arr().is_empty())?;
        let rounds = stages[b.at].get(list).arr();
        let knockout = rounds[0].has("match");
        (knockout || rounds[0].has("date")).then(|| (format!("stages.{}.{list}", b.at), knockout, rounds.len()))
    }).collect()
}

/// Whether the dates are the ones of the stages, not of a main table.
pub fn by_stages(file: &Json) -> bool {
    rounds_of(file.get("calendar"), 2001).is_empty() && !dated(file).is_empty()
}

/// Writes a day of the season of `year` in a round.
fn put(round: &mut Json, day: Day, year: i32) {
    let (d, m, y) = day.date();
    round.set("date", format!("{d:02}/{m:02}"));
    round.set("year", (y - year) as i64);
    round.set("weekday", WEEKDAYS[day.weekday() as usize]);
}

/// Puts the rounds of a new stage a week apart after the last day of the file; the draw of a tie is five days before it.
pub fn after(file: &Json, stage: &mut Json) {
    const YEAR: i32 = 2001; // any: the days of a file hold for every season
    let last = played(file, YEAR).iter().map(|p| p.day).max().unwrap_or(Day::new(25, 5, YEAR + 1));
    for (round, week) in stage.at_mut("rounds").and_then(Json::arr_mut).into_iter().flatten().zip(1..) {
        let day = last.plus(7 * week);
        if round.has("match") {
            round.at_mut("match").into_iter().for_each(|m| put(m, day, YEAR));
            round.at_mut("draw").into_iter().for_each(|d| put(d, day.plus(-5), YEAR));
        } else {
            put(round, day, YEAR);
        }
    }
}

/// The date of a round in place of the one it has; what else it says stays.
fn with_date(old: &Json, new: &Json) -> Json {
    let mut v = old.clone();
    for k in ["date", "year", "weekday", "slot"] {
        v.set(k, new.get(k).clone());
    }
    v
}

/// New rounds for the main table in the season of `year`, to the end of it, in place of the calendar that holds then; and
/// what was asked. The calendar of another year goes along when its rounds are too few for the clubs and the legs of now.
pub fn table_dates(file: &Json, nation: &Json, year: i32, lang: Lang) -> Result<(Vec<Edit>, Vec<Round>, Request), String> {
    let mut edits = Vec::new();
    let mut put = |calendar: &str, now: &Json, r: &Request| {
        let rounds = generate(r)?;
        edits.push(Edit { path: format!("{calendar}.rounds"), value: Some(to_json(&rounds)) });
        for k in ["christmas", "after_christmas", "segments", "by_legs"] {
            if now.get("calendar").has(k) {
                edits.push(Edit { path: format!("{calendar}.{k}"), value: None });
            }
        }
        Ok::<_, String>(rounds)
    };
    let was = file.get("id").str().and_then(original);
    let ask = |y: i32| {
        let mut now = in_year(file, y); // whole already: over the original's once more it would lose its changes by year
        // the original's count of rounds is for its clubs and its round robins
        if let Some(was) = was.map(|f| in_year(f, y)) {
            if !now.at("table.clubs").is_null() && ["table.clubs", "rules.legs"].iter().any(|k| now.at(k) != was.at(k)) {
                for k in ["rules.round_count", "rules.games_per_club"] {
                    if now.find(k) == was.find(k) {
                        now.remove(k);
                    }
                }
            }
        }
        // as many clubs as the division has: rounds for the most it may have
        if let (true, Some(most)) = (now.at("table.clubs").is_null(), now.at("table.clubs_allowed").arr().iter().filter_map(Json::int).max()) {
            now.set("table.clubs", most);
        }
        let mut r = Request::read(&[&now], nation, y, lang)?;
        // fewer clubs may meet more times (Ireland: ten meet four times, and twelve three)
        let legs = |own: &Json| own.at("rules.legs").int().or(now.at("rules.legs").int()).filter(|n| (1..=8).contains(n));
        let each = |(n, own): &(String, Json)| Some(rounds_for(n.parse().ok().filter(|n| (2..=128).contains(n))?, legs(own)?) as usize);
        r.rounds = r.rounds.max(now.get("by_club_count").members().iter().filter_map(each).max().unwrap_or(0));
        // the table is over before the first match of a stage that comes after it, as it was
        let last = league_rounds(file, y).last().map(|x| x.day);
        let phases = phases(&now);
        let later = |x: &&Played| x.path.strip_prefix("stages.").and_then(|p| p.split('.').next()?.parse::<usize>().ok()).is_some_and(|k| phases[k].is_some_and(|p| p > 0) && is_played(now.at(&format!("stages.{k}"))));
        if let Some(first) = played(&now, y).iter().filter(later).map(|x| x.day).min().filter(|d| last.is_none_or(|last| last < *d)).map(|d| d.plus(-r.rest - 1)).filter(|d| *d > r.start) {
            r.end = r.end.min(first);
        }
        Ok::<_, String>((now, r))
    };
    let (own, (now, request)) = (written_at(file, "calendar", year), ask(year)?);
    let rounds = put(&own, &now, &request)?;
    for (calendar, y) in places(file, "calendar", year).iter().filter(|x| x.0 != own) {
        let (now, r) = ask(*y)?;
        if rounds_of(now.get("calendar"), *y).len() < r.rounds {
            put(calendar, &now, &r)?;
        }
    }
    // the years only the game knows (Russia's, with the national team in the finals) have no season of their own to ask for
    for (i, v) in file.get("variants").arr().iter().enumerate() {
        let few = |v: &Json| (1..rounds.len()).contains(&rounds_of(v.get("calendar"), year).len());
        if v.get("when").str().is_some_and(|w| Season::default().by_year(w).is_none()) && few(v) {
            edits.push(Edit { path: format!("variants.{i}.calendar.rounds"), value: Some(to_json(&rounds)) });
        }
    }
    // the halves and the periods of the season keep their share of it
    let (was, now) = (league_rounds(file, year).len() as i64, rounds.len() as i64);
    for (k, stage) in file.get("stages").arr().iter().enumerate().filter(|_| was > 0 && was != now) {
        if let [Some(first), Some(last)] = stage.get("rounds_from_main").arr().iter().map(|n| n.int().filter(|n| (1..=was).contains(n))).collect::<Vec<_>>()[..] {
            let share = |n: i64| (2 * n * now + was) / (2 * was);
            let stretch = vec![Json::from(share(first - 1) + 1), share(last).into()];
            edits.push(Edit { path: format!("stages.{k}.rounds_from_main"), value: Some(stretch.into()) });
        }
    }
    Ok((edits, rounds, request))
}

/// The rounds the clubs of a stage played as a table need; 0 when the file does not say how many meet, or how often.
fn needed(stage: &Json) -> usize {
    let size = stage.get("size").arr().iter().chain([stage.get("size"), stage.get("clubs")]).filter_map(Json::int).max();
    let by_itself = stage.has("games_per_club") || stage.get("display_only").int() == Some(1) || stage.get("play").str().is_some();
    match (size, stage.get("legs").int()) {
        (Some(size @ 2..=128), Some(legs @ 1..=8)) if !by_itself => rounds_for(size, legs) as usize,
        _ => 0,
    }
}

/// New dates for every round of the stages, in every place the file writes them for some year; those of the season of `year`
/// first.
pub fn stage_dates(file: &Json, nation: &Json, year: i32, lang: Lang) -> Result<Vec<Edit>, String> {
    let mut edits: Vec<Edit> = Vec::new();
    for y in (0..=12).flat_map(|d| [year + d, year - d]) {
        let now = in_year(file, y);
        let place = |path: &str| written_at(file, path, y);
        if dated(&now).iter().all(|p| edits.iter().any(|e| e.path == place(&p.0))) {
            continue;
        }
        match season_dates(&now, nation, y, lang) {
            Ok(made) => made.into_iter().for_each(|e| {
                let path = place(&e.path);
                if !edits.iter().any(|x| x.path == path) {
                    edits.push(Edit { path, ..e });
                }
            }),
            Err(_) if y < FIRST_YEAR => {} // a season of before the game
            Err(e) => return Err(if y == year { e } else { format!("{y}: {e}") }),
        }
    }
    Ok(edits)
}

/// The same in one season: each stage takes its share of it, one after the other, with the rounds its clubs need.
fn season_dates(file: &Json, nation: &Json, year: i32, lang: Lang) -> Result<Vec<Edit>, String> {
    let mut parts = dated(file);
    for (path, _, count) in parts.iter_mut().filter(|p| !p.1) {
        *count = needed(file.at(path.rsplit_once('.').map_or("", |p| p.0))).max(*count);
    }
    let whole = Request::read(&[file], nation, year, lang)?;
    let total: usize = parts.iter().map(|p| p.2).sum();
    let days = (0..).take_while(|d| whole.start.plus(*d) < whole.end).count() as i32 + 1;
    let (mut before, mut edits) = (0, Vec::new());
    for (path, knockout, count) in parts {
        let mut r = Request::read(&[file], nation, year, lang)?;
        let at = |n: usize| whole.start.plus((days as i64 * n as i64 / total as i64) as i32);
        (r.start, r.end, r.rounds) = (at(before), at(before + count).plus(-1), count);
        before += count;
        let old = file.at(&path).arr();
        if knockout {
            edits.push(Edit { value: Some(cup(&r, old)?), path });
            continue;
        }
        let rounds = generate(&r)?;
        let stage = path.rsplit_once('.').map_or("", |p| p.0);
        // a round the list did not have is as its last one, with nothing moved for television
        let more = |list: &[Json]| -> Vec<Json> {
            let Some(last) = list.last() else { return Vec::new() };
            to_json(&rounds).arr()[old.len()..].iter().map(|new| {
                let mut v = with_date(last, new);
                if v.has("tv") {
                    v.set("tv", Vec::new());
                }
                v
            }).collect()
        };
        for list in BY_GROUP.iter().filter(|l| file.at(stage).has(l)) {
            // a match of a group moves with the round nearest to it
            let moved = |v: &Json| {
                let own = day_of(v, year)?;
                let gap = |d: Day| (0..400).find(|k| own.plus(*k) == d || own.plus(-*k) == d).unwrap_or(400);
                let (k, was) = old.iter().enumerate().filter_map(|(k, r)| Some((k, day_of(r, year)?))).min_by_key(|(_, d)| gap(*d))?;
                let apart = if own.plus(gap(was)) == was { -gap(was) } else { gap(was) };
                let mut v = v.clone();
                put(&mut v, rounds.get(k)?.day.plus(apart), year);
                Some(v)
            };
            let new: Vec<Json> = file.at(stage).get(list).arr().iter().map(|g| {
                let own = g.arr().iter().map(|v| moved(v).unwrap_or(v.clone()));
                own.chain(if *list == "group_matches" { Vec::new() } else { more(g.arr()) }).collect::<Vec<_>>().into()
            }).collect();
            edits.push(Edit { path: format!("{stage}.{list}"), value: Some(new.into()) });
        }
        let new: Vec<Json> = old.iter().zip(to_json(&rounds).arr()).map(|(old, new)| with_date(old, new)).chain(more(old)).collect();
        edits.push(Edit { path, value: Some(new.into()) });
    }
    Ok(edits)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub::library::LIBRARY;

    fn library(key: &str) -> Json {
        Json::parse(LIBRARY.iter().find(|x| x.0 == key).unwrap().1).unwrap()
    }

    #[test]
    fn days_of_a_season() {
        let p = played(&library("eng_prm"), 2001);
        assert_eq!((p.len(), p[0].day.date().2, p[0].path.as_str()), (38, 2001, "calendar.rounds.0"));
        assert!(p.windows(2).filter(|w| w[0].day > w[1].day).count() == 0, "the rounds of a league go on in time");
        let cup = library("fifa_world_cup");
        assert!(by_stages(&cup) && !by_stages(&library("eng_prm")));
        assert!(played(&cup, 2002).iter().all(|x| x.path.starts_with("stages.")));
        // every file of the library is read, whatever it says
        LIBRARY.iter().for_each(|(_, t)| {
            played(&Json::parse(t).unwrap(), 2001);
        });
    }

    /// Germany has a calendar for 2001 and one for the other years: with more clubs both are too short.
    #[test]
    fn every_calendar_too_short_takes_new_dates() {
        let (mut league, nation) = (library("ger_first"), library("nation:ger"));
        let made = |f: &Json| -> Vec<(String, usize)> {
            let (edits, rounds, _) = table_dates(f, &nation, 2001, Lang::En).unwrap();
            assert_eq!(edits[0].value.as_ref().unwrap().arr().len(), rounds.len());
            edits.into_iter().map(|e| (e.path, e.value.unwrap_or(Json::Null).arr().len())).collect()
        };
        assert_eq!(made(&league), [("variants.0.calendar.rounds".to_string(), 34)]);
        league.set("table.clubs", 20i64);
        assert_eq!(made(&league), [("variants.0.calendar.rounds".to_string(), 38), ("calendar.rounds".to_string(), 38)]);
        // a count of rounds of the original's, for its 18 clubs
        let (mut league, nation) = (library("por_second"), library("nation:por"));
        league.set("table.clubs", 20i64);
        assert_eq!(table_dates(&league, &nation, 2001, Lang::En).unwrap().1.len(), 38);
        // ten clubs or twelve
        let (mut league, nation) = (library("ire_prm"), library("nation:ire"));
        league.set("rules.legs", 4i64);
        league.remove("by_club_count"); // which says how often each number of clubs meets, whatever the file's own
        assert_eq!(table_dates(&league, &nation, 2001, Lang::En).unwrap().1.len(), 44);
        // the number of clubs of a season, not the one the file has for the years that say none
        let (mut league, nation) = (library("pol_second"), library("nation:pol"));
        league.set("table.clubs", 16i64);
        assert_eq!(table_dates(&league, &nation, 2001, Lang::En).unwrap().1.len(), 38);
        // ten clubs meet four times, and twelve three: the days are for both, and the league can be saved
        let mut p = super::super::project::Project::new();
        let nation = library("nation:ire");
        for key in ["ire_prm", "ire_first"] {
            let edits = table_dates(p.file(key).unwrap(), &nation, 2001, Lang::En).unwrap().0;
            p.edit(key, &edits);
            assert_eq!((p.file(key).unwrap().at("calendar.rounds").arr().len(), p.file(key).unwrap().at("calendar.by_legs").is_null()), (36, true));
        }
        assert!(!p.findings(Lang::En).iter().any(|f| p.blocks(f)), "{:?}", p.findings(Lang::En));
        // two clubs fewer, or more: the halves and the periods of the season are still all of it
        for (key, more, stretches) in [("bra_reg_rio", -2i64, vec![[1, 9], [10, 18]]), ("jap_j1", 2, vec![[1, 17], [18, 34]]), ("rus_prm", 2, vec![]), ("bel_second", -2, vec![[1, 9], [10, 19], [20, 30]])] {
            let mut p = super::super::project::Project::new();
            let clubs = p.file(key).unwrap().at("table.clubs").int().unwrap();
            p.edit(key, &[Edit { path: "table.clubs".into(), value: Some((clubs + more).into()) }]);
            let nation = p.file(&format!("nation:{}", &key[..3])).unwrap().clone();
            let edits = table_dates(p.file(key).unwrap(), &nation, 2001, Lang::En).unwrap().0;
            p.edit(key, &edits);
            let now: Vec<Vec<i64>> = p.file(key).unwrap().get("stages").arr().iter().map(|s| s.get("rounds_from_main").arr().iter().filter_map(Json::int).collect()).filter(|x: &Vec<i64>| !x.is_empty()).collect();
            assert_eq!(now, stretches, "{key}");
            assert!(!p.findings(Lang::En).iter().any(|f| p.blocks(f)), "{key}: {:?}", p.findings(Lang::En));
        }
        // the days before the play-offs
        let (league, nation) = (library("eng_first"), library("nation:eng"));
        let (_, rounds, _) = table_dates(&league, &nation, 2001, Lang::En).unwrap();
        let first = played(&league, 2001).iter().filter(|x| x.path.starts_with("stages.")).map(|x| x.day).min().unwrap();
        assert!(rounds.len() == 46 && rounds.iter().all(|r| r.day.plus(2) < first));
        // dates in parts, and a play-off with its own
        assert!(!by_stages(&library("nor_first")));
    }

    #[test]
    fn the_stages_take_new_dates() {
        let mut cup = library("fifa_world_cup");
        cup.set("dates", Json::parse(r#"{"start": "01/03", "end": "30/06"}"#).unwrap());
        cup.set("generator", Json::parse(r#"{"weekdays": ["wed", "sat"], "min_rest_days": 1}"#).unwrap());
        let edits = stage_dates(&cup, &Json::Null, 2002, Lang::En).unwrap();
        assert_eq!(edits.iter().map(|e| e.path.as_str()).collect::<Vec<_>>(), ["stages.0.group_matches", "stages.0.rounds", "stages.1.rounds"]);
        let mut new = cup.clone();
        edits.iter().for_each(|e| {
            new.set(&e.path, e.value.clone().unwrap());
        });
        let days = played(&new, 2002);
        assert_eq!(days.len(), played(&cup, 2002).len());
        let (first, last) = (Day::new(1, 3, 2002), Day::new(30, 6, 2002));
        assert!(days.iter().all(|x| first <= x.day && x.day <= last), "{days:?}");
        let rounds: Vec<Day> = days.iter().filter(|x| x.path.contains(".rounds.")).map(|x| x.day).collect();
        assert!(rounds.windows(2).all(|w| w[0] < w[1]), "{rounds:?}");
        assert_eq!(new.at("stages.1.rounds.0.teams"), cup.at("stages.1.rounds.0.teams"), "the rest of the round stays");
        cup.remove("dates");
        assert!(stage_dates(&cup, &Json::Null, 2002, Lang::En).is_err());

        // groups of ten have nine rounds: the four that were missing are made, and the file closes
        let mut p = super::super::project::Project::new();
        p.edit("nir_lge_cup", &[Edit { path: "stages.0.count".into(), value: Some(2i64.into()) }, Edit { path: "stages.0.size".into(), value: Some(10i64.into()) },
            Edit { path: "stages.0.qualify".into(), value: Some(4i64.into()) }]);
        let nation = p.file("nation:nir").unwrap().clone();
        let edits = stage_dates(p.file("nir_lge_cup").unwrap(), &nation, 2001, Lang::En).unwrap();
        p.edit("nir_lge_cup", &edits);
        assert_eq!(p.file("nir_lge_cup").unwrap().at("stages.0.rounds").arr().len(), 9);
        assert!(!p.findings(Lang::En).iter().any(|f| p.blocks(f)), "{:?}", p.findings(Lang::En));
        // the season of 2001 of the Polish League Cup has its own rounds, and the other years the file's: both are made
        let (cup, nation) = (library("pol_lge_cup"), library("nation:pol"));
        for year in [2001, 2003] {
            let edits = stage_dates(&cup, &nation, year, Lang::En).unwrap();
            let mut new = cup.clone();
            edits.iter().for_each(|e| {
                new.set(&e.path, e.value.clone().unwrap());
            });
            let mut paths: Vec<_> = edits.into_iter().map(|e| e.path).collect();
            paths.sort();
            assert_eq!(paths, ["stages.0.rounds", "variants.0.stages.0.rounds"]);
            assert!([2001, 2003].iter().all(|y| played(&in_year(&new, *y), *y).windows(2).all(|w| w[0].day < w[1].day)));
        }

        // the matches of each group go with the rounds
        let mut cup = library("afc_asian_cup");
        cup.set("dates", Json::parse(r#"{"start": "01/02", "end": "30/05"}"#).unwrap());
        let edits = stage_dates(&cup, &Json::Null, 2004, Lang::En).unwrap();
        let mut new = cup.clone();
        edits.iter().for_each(|e| {
            new.set(&e.path, e.value.clone().unwrap());
        });
        assert!(edits.iter().any(|e| e.path.ends_with("rounds_by_group")));
        let days = played(&new, 2004);
        assert_eq!(days.len(), played(&cup, 2004).len());
        assert!(days.iter().all(|x| x.day.date().1 < 6), "{days:?}");
    }
}
