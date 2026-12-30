//! What changes between two versions of a file, and the ready-made options applied to one.

use super::project::{Project, WORLD};
use super::tree::cited;
use crate::hub::json::{object, Json};
use crate::hub::schema::words::{SLOTS, WEEKDAYS};
use crate::hub::schema::{self, Field, Kind, Word};
use crate::hub::season::overlay;
use std::collections::BTreeMap;

/// The paths where two values differ, as deep as both have the same shape.
pub fn differences(a: &Json, b: &Json) -> Vec<String> {
    fn walk(a: &Json, b: &Json, path: &str, out: &mut Vec<String>) {
        let join = |k: &str| if path.is_empty() { k.to_string() } else { format!("{path}.{k}") };
        match (a, b) {
            _ if a == b => {}
            (Json::Obj(x), Json::Obj(y)) => {
                x.iter().for_each(|(k, v)| walk(v, b.get(k), &join(k), out));
                y.iter().filter(|(k, _)| !a.has(k)).for_each(|(k, _)| out.push(join(k)));
            }
            (Json::Arr(x), Json::Arr(y)) if x.len() == y.len() => x.iter().zip(y).enumerate().for_each(|(i, (v, w))| walk(v, w, &join(&i.to_string()), out)),
            _ => out.push(path.to_string()),
        }
    }
    let mut out = Vec::new();
    walk(a, b, "", &mut out);
    out
}

/// The members of `new` over those of `old`. `places` is for the stages and their rounds: a list of as many items, or a
/// map by place, changes them one by one, and an item without members stays as it is.
fn merge(old: &Json, new: &Json, places: bool) -> Json {
    match (old, new) {
        (Json::Obj(_), Json::Obj(m)) => {
            let mut out = old.clone();
            for (k, v) in m {
                let v = merge(old.get(k), v, places || k == "stages");
                if let Json::Obj(o) = &mut out {
                    match o.iter_mut().find(|x| x.0 == *k) {
                        Some(x) => x.1 = v,
                        None => o.push((k.clone(), v)),
                    }
                }
            }
            out
        }
        (Json::Arr(a), Json::Obj(m)) if m.iter().all(|x| x.0.parse::<usize>().is_ok()) => {
            let mut out = a.clone();
            for (k, v) in m {
                if let Some(x) = k.parse::<usize>().ok().and_then(|i| out.get_mut(i)) {
                    *x = merge(x, v, places);
                }
            }
            Json::Arr(out)
        }
        (Json::Arr(a), Json::Arr(b)) if places && a.len() == b.len() && b.iter().all(|x| matches!(x, Json::Obj(_))) => {
            Json::Arr(a.iter().zip(b).map(|(x, y)| merge(x, y, places)).collect())
        }
        _ => new.clone(),
    }
}

/// The parts of a calendar that hold the rounds of its season: who gives one gives them all.
const SEASON: [&str; 6] = ["rounds", "christmas", "after_christmas", "segments", "by_legs", "by_stage"];

/// Where each round of a calendar is, in the game's order. One of the year's end is in the list of every case.
fn places_of_rounds(calendar: &Json) -> Vec<Vec<String>> {
    let list = |path: String| (0..calendar.at(&path).arr().len()).map(move |i| vec![format!("{path}.{i}")]);
    let cases = calendar.at("christmas.cases").members();
    let most = cases.iter().map(|x| x.1.arr().len()).max().unwrap_or(0);
    let of_cases = (0..most).map(|i| cases.iter().filter(|x| x.1.arr().len() > i).map(|x| format!("christmas.cases.{}.{i}", x.0)).collect());
    let segments = (0..calendar.get("segments").arr().len()).flat_map(|i| list(format!("segments.{i}.rounds")));
    list("rounds".into()).chain(of_cases).chain(list("after_christmas".into())).chain(segments).collect()
}

/// A calendar with the rounds an option adds at its end (`append_rounds`) and the ones it corrects (`round_fixes`). A
/// correction says the round by its number, or -1 for the first that is as it was; what it was; and what it becomes: a
/// round, or one of its matches on television in the game's numbers. A round that is not as it was stays.
fn settled(calendar: &Json, option: &Json) -> Json {
    let mut out = calendar.clone();
    let end = match calendar.get("segments").arr().iter().rposition(|s| s.has("rounds")) {
        Some(i) => format!("segments.{i}.rounds"),
        None if calendar.has("christmas") => "after_christmas".to_string(),
        None => "rounds".to_string(),
    };
    let (old, more) = (calendar.at(&end).arr(), option.get("append_rounds").arr());
    if !old.ends_with(more) {
        out.set(&end, [old, more].concat());
    }
    let word = |of: &[Word], n: &Json| n.int().and_then(|n| of.get(n as usize)).map_or(Json::Null, |w| w.0.into());
    let side = |fix: &Json, k: &str| match fix.get(k).arr() {
        [day, time, kind, ..] => object([("weekday", word(WEEKDAYS, day)), ("slot", word(SLOTS, time)), ("matches", kind.clone())]),
        _ => fix.get(k).clone(),
    };
    let at = |fix: &Json, round: &str| fix.get("slot").int().map_or(round.to_string(), |i| format!("{round}.tv.{i}"));
    let is = |fix: &Json, k: &str, round: &str| side(fix, k).members().iter().all(|(m, v)| m == "tv" || calendar.at(&at(fix, round)).get(m) == v);
    let (places, fixes) = (places_of_rounds(calendar), option.get("round_fixes").arr());
    // a second time the first round that is as it was would be another one
    let made = fixes.iter().filter(|x| x.get("round").int() == Some(-1)).all(|x| places.iter().flatten().any(|r| is(x, "to", r)));
    for fix in fixes {
        let rounds = match fix.get("round").int() {
            Some(-1) => places.iter().find(|p| !made && p.iter().any(|r| is(fix, "from", r))),
            n => n.and_then(|n| places.get(n as usize)),
        };
        let (was, now) = (side(fix, "from"), side(fix, "to"));
        for round in rounds.into_iter().flatten().filter(|r| is(fix, "from", r)) {
            for (k, v) in now.members().iter().filter(|(k, v)| was.find(k) != Some(v)) {
                out.set(&format!("{}.{k}", at(fix, round)), v.clone());
            }
        }
    }
    out
}

/// A file with a ready-made option applied: its members in place of the file's, block by block, in every year; then the
/// changes by year it brings. `cycle` belongs to the calendar; rounds added and corrected are so in every calendar of the
/// file.
pub fn with_option(file: &Json, patch: &Json) -> Json {
    let whole = |calendar: &Json| SEASON.iter().any(|k| calendar.has(k));
    let calendar = patch.get("calendar");
    let (mut base, mut given) = (file.clone(), patch.clone());
    for k in ["variants", "cycle", "calendar.append_rounds", "calendar.round_fixes"] {
        given.remove(k);
    }
    if given.get("calendar").members().is_empty() {
        given.remove("calendar");
    }
    if whole(calendar) {
        for k in SEASON {
            base.remove(&format!("calendar.{k}"));
        }
    }
    let mut out = merge(&base, &given, false);
    if patch.has("cycle") {
        out.set("calendar.cycle", merge(file.at("calendar.cycle"), patch.get("cycle"), false));
    }
    // once more over the whole, for the changes by year to give way to it; these two blocks go whole
    for (k, there) in [("calendar", whole(calendar)), ("stages", !matches!(patch.get("stages"), Json::Null) && patch.get("stages") != &Json::Obj(Vec::new()))] {
        if there {
            given.set(k, out.get(k).clone());
        } else {
            given.remove(k);
        }
    }
    let mut out = overlay(&out, &given);
    let years = (0..out.get("variants").arr().len()).map(|i| format!("variants.{i}.calendar"));
    let clubs = out.get("by_club_count").members().iter().map(|x| format!("by_club_count.{}.calendar", x.0));
    let calendars: Vec<String> = std::iter::once("calendar".to_string()).chain(years).chain(clubs).filter(|p| out.find(p).is_some()).collect();
    for path in calendars {
        let new = settled(out.at(&path), calendar);
        out.set(&path, new);
    }
    for v in patch.get("variants").arr() {
        // over the file's change for the same years, if it has one; corrected rounds are those of the calendar in force
        let mut all = out.get("variants").arr().to_vec();
        let same = all.iter().position(|x| ["from", "until", "when"].iter().all(|k| x.get(k) == v.get(k)));
        let mut old = same.map_or(Json::Obj(Vec::new()), |i| all.remove(i));
        if v.has("calendar") && !old.has("calendar") && !whole(v.get("calendar")) {
            old.set("calendar", out.get("calendar").clone());
        }
        all.insert(same.unwrap_or(all.len()), with_option(&old, v));
        out.set("variants", all);
    }
    out
}

/// Whether a file is one of the targets of a ready-made option: "eng_*" is every one whose id starts so, "*" every one,
/// "!eng_*" none of those.
pub fn is_target(option: &Json, key: &str) -> bool {
    let id = key.trim_start_matches("nation:");
    let is = |target: &str| target.strip_suffix('*').map_or(target == id, |start| id.starts_with(start));
    let (out, of): (Vec<&str>, Vec<&str>) = option.get("targets").arr().iter().filter_map(Json::str).partition(|t| t.starts_with('!'));
    key != WORLD && of.iter().any(|t| is(t)) && !out.iter().any(|t| is(&t[1..]))
}

/// The file a pack's own option shows with: the one it is for; of several, their nation's or the world's, as in the
/// library; else the first of them.
pub fn place_of(option: &Json, files: &[(String, &Json)]) -> Option<String> {
    let of: Vec<&(String, &Json)> = files.iter().filter(|f| is_target(option, &f.0)).collect();
    let nation = |f: &(String, &Json)| f.0.strip_prefix("nation:").or(f.1.at("identity.nation").str()).map(|n| format!("nation:{n}"));
    let first = of.first()?;
    let shared = nation(first).filter(|n| of.iter().all(|f| nation(f).as_ref() == Some(n))).unwrap_or(WORLD.to_string());
    Some(if of.len() > 1 && files.iter().any(|f| f.0 == shared) { shared } else { first.0.clone() })
}

/// Adds a ready-made option to those of a file; the one it has with that name gives way to it, or stays. Whether it was
/// put there.
pub fn add_option(file: &mut Json, option: &Json, over: bool) -> bool {
    let mut all = file.get("presets").arr().to_vec();
    let there = all.contains(option);
    match all.iter_mut().find(|o| o.get("name").str().is_some() && o.get("name") == option.get("name")) {
        Some(old) if over => *old = option.clone(),
        Some(_) => return false,
        None if there => return false,
        None => all.push(option.clone()),
    }
    file.set("presets", all);
    true
}

/// The files a ready-made option is for, each with the blocks its kind has: the file itself, its targets and the division
/// it exchanges clubs with.
fn parts(p: &Project, key: &str, option: &Json) -> Vec<(String, Json)> {
    let mut parts = BTreeMap::from([(key.to_string(), option)]);
    parts.extend(p.files().map(|x| x.0).filter(|k| is_target(option, k)).map(|k| (k.clone(), option)));
    // who goes up from one goes down from the other: each file has its part of the option, under the same name
    let (name, moves) = (option.get("name"), |o: &Json| o.at("patch.rules").has("promotion"));
    for side in ["rules.league_above", "rules.league_below"].into_iter().filter(|_| moves(option) && !name.is_null()) {
        let Some(other) = p.file(key).and_then(|f| cited(f.at(side))) else { continue };
        let part = p.file(other).and_then(|f| f.get("presets").arr().iter().find(|o| o.get("name") == name && moves(o)));
        parts.extend(part.map(|o| (other.to_string(), o)));
    }
    parts.into_iter().filter_map(|(k, option)| {
        let kind = p.file(&k)?.get("kind").str().unwrap_or("competition");
        // the rules an option of a nation gives are for its competitions, not for its own file; and of a block of both kinds
        // (`squad`), each has its own members
        let has = |f: &Field, v: &Json| match f.kind {
            Kind::Group(all) => v.members().is_empty() || v.members().iter().any(|x| all.iter().any(|f| f.key == x.0)),
            _ => true,
        };
        let of_kind = |m: &str, v: &Json| schema::root(kind).iter().any(|f| f.key == m && has(f, v) && !(kind == "nation" && m == "rules")) || m == "cycle" && kind == "competition";
        let own: Vec<_> = option.get("patch").members().iter().filter(|m| of_kind(&m.0, &m.1)).cloned().collect();
        (!own.is_empty()).then_some((k, Json::Obj(own)))
    }).collect()
}

/// The files a ready-made option of a file changes, with it applied. Empty when the option is already in force.
pub fn applied(p: &Project, key: &str, option: &Json) -> Vec<(String, Json)> {
    parts(p, key, option).into_iter().filter_map(|(k, own)| {
        let file = p.file(&k)?;
        let new = with_option(file, &own);
        (new != *file).then_some((k, new))
    }).collect()
}

/// Whether an option of a file gives a member the hub knows to one of these: the original has some for what nothing reads
/// yet.
fn gives(p: &Project, key: &str, option: &Json, to: impl Fn(&str) -> bool) -> bool {
    fn known(of: &Json, path: &str, v: &Json) -> bool {
        schema::find(of, path).is_some_and(|x| !matches!(x.kind, Kind::Fixed)) && (v.members().is_empty() || v.members().iter().any(|(k, x)| known(of, &format!("{path}.{k}"), x)))
    }
    parts(p, key, option).iter().filter(|x| to(&x.0)).any(|(k, own)| {
        let of = object([("kind", p.file(k).map_or(Json::Null, |f| f.get("kind").clone()))]);
        own.members().iter().any(|(m, v)| known(&of, &format!("presets.0.patch.{m}"), v))
    })
}

pub fn has_place(p: &Project, key: &str, option: &Json) -> bool {
    gives(p, key, option, |_| true)
}

/// The other files with a ready-made option that changes this one.
pub fn options_elsewhere(p: &Project, key: &str) -> Vec<String> {
    let has = |k: &str, f: &Json| f.get("presets").arr().iter().any(|o| is_target(o, key) && gives(p, k, o, |x| x == key));
    p.files().filter(|(k, f)| *k != key && has(k, f)).map(|x| x.0.clone()).collect()
}

/// A value on one line, for a tooltip or a list of changes.
pub fn short(v: &Json, max: usize) -> String {
    let text = v.text();
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ").replace("{ ", "{").replace(" }", "}").replace("[ ", "[").replace(" ]", "]");
    match line.char_indices().nth(max) {
        Some((i, _)) => format!("{}…", &line[..i]),
        None => line,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub::lang::Lang;
    use crate::hub::library::LIBRARY;
    use crate::hub::rounds;
    use crate::hub::season::Season;

    fn library(key: &str) -> Json {
        Json::parse(LIBRARY.iter().find(|x| x.0 == key).unwrap().1).unwrap()
    }

    #[test]
    fn options_applied() {
        let f = Json::parse(r#"{"rules": {"bench": 5, "subs": 3}, "calendar": {"rounds": [1, 2]}, "stages": [{"a": 1}, {"a": 2, "b": 3}]}"#).unwrap();
        let patch = Json::parse(r#"{"rules": {"bench": 7}, "calendar": {"append_rounds": [3]}, "stages": {"1": {"a": 9}}, "cycle": {"every": 2}}"#).unwrap();
        let g = with_option(&f, &patch);
        assert_eq!(short(&g, 999), r#"{"rules": {"bench": 7, "subs": 3}, "calendar": {"rounds": [1, 2, 3], "cycle": {"every": 2}}, "stages": [{"a": 1}, {"a": 9, "b": 3}]}"#);
        assert_eq!(differences(&f, &g), ["rules.bench", "calendar.rounds", "calendar.cycle", "stages.1.a"]);
        assert_eq!(short(&g, 5), r#"{"rul…"#);
        assert!(differences(&g, &g).is_empty());
        // the numbers of the Scottish play-offs change by year in the original: the option's hold in all of them
        let f = library("sco_first");
        let option = f.get("presets").arr().iter().find(|p| p.get("name").str() == Some("saturn_v3_scottish_playoffs")).unwrap();
        let up = |f: &Json, year| super::super::years::in_year(f, year).at("rules.promotion.playoff_up").int();
        let wanted = option.at("patch.rules.promotion.playoff_up").int();
        assert!(wanted.is_some() && up(&f, 2001) != wanted);
        assert!((1998..2005).all(|y| up(&with_option(&f, option.get("patch")), y) == wanted));
    }

    /// The rounds of a season, and the ones an option corrects, adds or changes by year.
    #[test]
    fn options_with_rounds() {
        let of = |key: &str, option: &str| {
            let f = library(key);
            let g = with_option(&f, f.get("presets").arr().iter().find(|p| p.get("name").str() == Some(option)).unwrap().get("patch"));
            (differences(&f, &g), g)
        };
        let is = |v: &Json, text: &str| assert_eq!(short(v, 999), text);
        // the rounds of a cup one by one: the ones the option has nothing for stay
        assert_eq!(of("eng_fa_cup", "pack_fa_cup_fifth_round").0, ["stages.0.rounds.5.bits.1", "stages.0.rounds.5.pairing.0"]);
        // a season of 38 rounds in place of one in three parts
        let count = |f: &Json| rounds::rounds_of(f, -1, true, &Season { year: 2001, ..Season::default() }, usize::MAX).unwrap().unwrap().len();
        assert_eq!((count(&library("eng_prm")), count(&of("eng_prm", "pack:S8").1)), (38, 38));
        // corrected: by its number; the first that is as it was, in the calendar of each number of clubs
        assert_eq!(of("hol_prm", "saturn_v4").0, ["calendar.rounds.12.date"]);
        let g = of("nor_first", "saturn_v4").1;
        for (path, dates) in [("calendar.segments.4.rounds", ["21/06", "17/06", "24/06"]), ("by_club_count.14.calendar.segments.4.rounds", ["", "21/06", "24/06"])] {
            let at = if dates[0].is_empty() { 3 } else { 5 };
            let now: Vec<&str> = g.at(path).arr()[at..at + 3].iter().map(|r| r.get("date").str().unwrap()).collect();
            assert!(now.iter().zip(dates).all(|(a, b)| b.is_empty() || *a == b), "{path}: {now:?}");
        }
        assert_eq!(g.at("calendar.segments.4.rounds.5.weekday").str(), Some("sun"));
        // in the even years, whose calendar is another, after the year's end; in the odd ones, which had no change
        let g = of("spa_second", "saturn_v4").1;
        is(g.at("variants.0.calendar.after_christmas.14.date"), r#""07/04""#);
        is(g.at("variants.0.calendar.after_christmas.14.tv.2"), r#"{"weekday": "wed", "slot": "evening", "matches": 3}"#);
        is(g.at("variants.1.when"), r#""odd_year""#);
        is(g.at("variants.1.calendar.rounds.37.date"), r#""07/05""#);
        is(g.at("calendar.rounds.37.date"), r#""07/04""#);
        // rounds after the last part of each calendar, and a change of one year beside the file's
        let (f, g) = (library("nor_prm"), of("nor_prm", "saturn_v7_eliteserien_16").1);
        for path in ["calendar", "variants.0.calendar"] {
            assert_eq!(places_of_rounds(g.at(path)).len(), places_of_rounds(f.at(path)).len() + 4, "{path}");
        }
        assert_eq!(of("eng_first", "pack:Y2020").1.get("variants").arr().iter().map(|v| v.get("from").int()).collect::<Vec<_>>(), [None, Some(2020)]);
    }

    #[test]
    fn an_option_for_several_files() {
        let mut p = Project::new();
        let option = p.file("nation:eng").unwrap().get("presets").arr().iter().find(|x| x.get("name").str() == Some("subs_england_9_5")).unwrap().clone();
        let new = applied(&p, "nation:eng", &option);
        assert_eq!(new.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["eng_conf", "eng_fa_trophy", "eng_first", "eng_prm", "eng_second", "eng_third"]);
        assert!(new.iter().all(|x| x.1.at("rules.bench").int() == Some(9)));
        p.change(new.into_iter().map(|(k, f)| (k, Some(f))).collect(), None, "");
        assert!(applied(&p, "nation:eng", &option).is_empty(), "already in force");
        let all = Json::parse(r#"{"targets": ["eng_*"], "patch": {"rules": {"bench": 8}}}"#).unwrap();
        assert!(applied(&p, "nation:eng", &all).len() > 8);
        // two go up from the Conference and two go down to it; the calendars of the same name are each one's
        let named = |key: &str, name: &str| applied(&p, key, p.file(key).unwrap().get("presets").arr().iter().find(|x| x.get("name").str() == Some(name)).unwrap());
        for key in ["eng_conf", "eng_third"] {
            let new = named(key, "conference_two_up");
            assert_eq!(new.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["eng_conf", "eng_third"]);
            assert_eq!((new[0].1.at("rules.promotion.direct").int(), new[1].1.at("rules.promotion.relegated").int()), (Some(2), Some(2)));
        }
        assert_eq!(named("eng_third", "pack:S8").len(), 1);
        // besides the general rules, which have some for all
        let elsewhere = |key: &str| options_elsewhere(&p, key).into_iter().filter(|k| k != WORLD).collect::<Vec<_>>();
        assert_eq!((elsewhere("eng_prm"), elsewhere("ita_ser_a")), (vec!["nation:eng".to_string()], vec!["ita_ser_b".to_string(), "nation:ita".to_string()]));
        // where a pack's go, without a file of the general rules
        let files: Vec<(String, &Json)> = p.files().filter(|x| x.0 != WORLD).map(|(k, f)| (k.clone(), f)).collect();
        for (targets, place) in [(r#"["eng_prm"]"#, Some("eng_prm")), (r#"["eng_*"]"#, Some("nation:eng")), (r#"["eng_prm", "eng"]"#, Some("nation:eng")), (r#"["sco_prm", "eng_prm"]"#, Some("eng_prm")), (r#"["nowhere"]"#, None)] {
            assert_eq!(place_of(&object([("targets", Json::parse(targets).unwrap())]), &files).as_deref(), place, "{targets}");
        }
    }

    /// No option of the library leaves an error behind it, in any of the files it changes: the game's folder takes it.
    #[test]
    fn every_option_can_be_saved() {
        let library = Project::new();
        let mut wrong = Vec::new();
        for (key, file) in library.files() {
            for option in file.get("presets").arr() {
                let files = applied(&library, key, option);
                // each one alone; the shared ones change only the bench, which no count looks at
                if files.is_empty() || files.len() > 8 {
                    continue;
                }
                let mut p = Project::new();
                p.change(files.into_iter().map(|(k, f)| (k, Some(f))).collect(), None, "");
                wrong.extend(p.findings(Lang::En).into_iter().filter(|f| p.blocks(f)).map(|f| format!("{key} {}: {} {} {}", option.get("name").text(), f.file, f.path, f.message)));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// The options of the world's file are for the files their targets say, each with what its kind has.
    #[test]
    fn options_for_every_file() {
        let f = super::super::project::tests::Folder::new("options");
        std::fs::create_dir_all(f.0.join("central")).unwrap();
        std::fs::write(f.0.join("central/world.json"), include_str!("../../../central/biblioteca/world.json")).unwrap();
        let p = Project::open(&f.0);
        let of = |name: &str| {
            let option = p.file(WORLD).unwrap().get("presets").arr().iter().find(|x| x.get("name").str() == Some(name)).unwrap();
            let files: Vec<String> = applied(&p, WORLD, option).into_iter().map(|x| x.0).collect();
            (files, has_place(&p, WORLD, option))
        };
        let (all, but_england, foreign) = (of("subs_all_9_5").0, of("subs_all_but_england_9_5").0, of("foreign_none_all").0);
        assert!(all.len() > 100 && all.iter().all(|k| super::super::project::is_comp(k)) && all.contains(&"eng_prm".to_string()));
        assert!(but_england.len() < all.len() && !but_england.iter().any(|k| k.starts_with("eng_")));
        // every nation with another limit than the option's
        let limited = p.files().filter(|(_, f)| f.get("kind").str() == Some("nation") && f.at("squad.foreigners_squad").int() != Some(50));
        assert_eq!(foreign, limited.map(|x| x.0.clone()).collect::<Vec<_>>());
        assert!(foreign.contains(&"nation:bra".to_string()));
        // on the page of a competition, not the ones that are for the nations alone
        assert_eq!(options_elsewhere(&p, "sco_first"), [WORLD]);
        assert_eq!(options_elsewhere(&p, "nation:sco"), [WORLD]);
        let files: Vec<(String, &Json)> = p.files().map(|(k, f)| (k.clone(), f)).collect();
        assert_eq!(place_of(&object([("targets", vec!["*".into()].into())]), &files).as_deref(), Some(WORLD));
        for (name, place) in [("subs_all_9_5", true), ("foreign_none_eu", true), ("b_teams_50", false), ("fitness_nick_v3", false), ("no_work_permits", false)] {
            assert_eq!(of(name).1, place, "{name}");
        }
    }

    /// Every option of the library that has values changes its file, or one of the others it is for; the file is still a
    /// good one, no stage or round lost a member, and a second time changes nothing.
    #[test]
    fn the_options_of_the_library() {
        let mut count = 0;
        for (key, text) in LIBRARY {
            let f = Json::parse(text).unwrap();
            let kind = f.get("kind").str().unwrap();
            for p in f.get("presets").arr().iter().filter(|p| !p.get("patch").members().is_empty()) {
                let (name, g) = (p.get("name").text(), with_option(&f, p.get("patch")));
                assert_eq!(differences(&g, &with_option(&g, p.get("patch"))), [""; 0], "{key}: {name}: a second time");
                let lost = |a: &Json, b: &Json| a.arr().len() != b.arr().len() || a.arr().iter().zip(b.arr()).any(|(x, y)| x.members().iter().any(|(k, _)| !y.has(k)));
                assert!(!lost(f.get("stages"), g.get("stages")), "{key}: {name}: a stage");
                assert!(f.get("stages").arr().iter().zip(g.get("stages").arr()).all(|(x, y)| !lost(x.get("rounds"), y.get("rounds"))), "{key}: {name}: a round");
                for (k, v) in g.members().iter().filter(|(k, v)| k != "presets" && f.get(k) != v) {
                    assert!(!["round_fixes", "append_rounds"].iter().any(|k| v.text().contains(k)), "{key}: {name}: {k}");
                    if let Some(line) = schema::root(kind).iter().find(|l| l.key == k) {
                        assert_eq!(schema::misfits(kind, line, v, Lang::En), [], "{key}: {name}: {k}");
                    }
                }
                count += (g != f) as usize;
            }
        }
        assert!(count > 40, "{count}");
    }
}
