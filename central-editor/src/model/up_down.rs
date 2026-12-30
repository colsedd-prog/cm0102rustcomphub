//! The other half of a change in who goes down from a league, or in how many clubs it has: the league below sends up as many
//! clubs as come down to it, and the play-offs between the two name the places of a table that is now another.

use super::bracket::counted;
use super::dates::FIRST_YEAR;
use super::project::Project;
use super::tree::cited;
use super::years::{in_year, places};
use crate::hub::json::Json;
use crate::hub::lang::{pick, Lang};
use crate::hub::validate::down_and_up;

/// The seasons that are looked at: the kinds of year and the changes of the original are all in them.
const SEASONS: std::ops::Range<i32> = FIRST_YEAR..FIRST_YEAR + 12;
/// The most clubs that go straight up, in the game's rules.
const MOST_UP: i64 = 20;

/// Whether an edit at this path may change who goes down, or the places counted from the end of the table.
pub fn concerns(path: &str) -> bool {
    // the whole block, also of a change by year, or the change itself
    let own = path.strip_prefix("variants.").map_or(path, |p| p.split_once('.').map_or("variants", |x| x.1));
    ["promotion", "places", "relegated", "playoff_down", "table.clubs"].iter().any(|k| path.contains(k)) || ["table", "rules", "variants"].contains(&own)
}

/// The places of a table that a stage takes its clubs from, moved by so many; `table` is how the sides call it. The ones up
/// to the place `after` stay.
fn move_places(stage: &mut Json, tables: &[&str], after: i64, by: i64) -> bool {
    let mut moved = false;
    if !stage.has("sides") {
        return false; // `at_mut` would make it
    }
    for side in stage.at_mut("sides").and_then(Json::arr_mut).into_iter().flatten() {
        let Some((table, n)) = side.str().and_then(|s| s.rsplit_once(':')).and_then(|(t, n)| Some((t, n.parse::<i64>().ok()?))) else { continue };
        if tables.contains(&table) && n > after && n + by > 0 {
            *side = format!("{table}:{}", n + by).into();
            moved = true;
        }
    }
    moved
}

/// How many clubs the table, or the groups it splits into, send straight down.
fn relegated(file: &Json) -> i64 {
    let groups = file.get("stages").arr().iter().filter(|s| s.get("decides").str() == Some("places")).map(|s| s.at("places.relegated"));
    groups.chain([file.at("rules.promotion.relegated")]).filter_map(Json::int).sum()
}

fn decides(stage: &Json, what: &str) -> bool {
    stage.get("decides").str() == Some(what) || stage.get("role").str().is_some_and(|r| r.starts_with(what))
}

/// After a league changed: its own play-outs follow the end of its table, and the league below gets as many places for who
/// goes up as clubs come down to it. The file of that one, when it changes, and what is to be told.
pub fn other_half(p: &Project, key: &str, before: &Json, after: &mut Json, lang: Lang) -> (Option<(String, Json)>, Option<String>) {
    if after.at("class.type").str() != Some("league") {
        return (None, None);
    }
    let down = |f: &Json, y: i32| down_and_up(f, y).0;
    let clubs = |f: &Json, y: i32| in_year(f, y).at("table.clubs").int();
    // ponytail: the places move by what changes in the first season; a file whose play-outs change by year is for the hand
    let now = |f: &Json| in_year(f, FIRST_YEAR);
    let longer = clubs(after, FIRST_YEAR).zip(clubs(before, FIRST_YEAR)).map_or(0, |(a, b)| a - b);
    let by = longer - (relegated(&now(after)) - relegated(&now(before)));
    if by == 0 && SEASONS.into_iter().all(|y| down(before, y) == down(after, y) && clubs(before, y) == clubs(after, y)) {
        return (None, None);
    }
    let stages = |f: &mut Json, change: &mut dyn FnMut(&mut Json) -> bool| f.has("stages") && f.at_mut("stages").and_then(Json::arr_mut).into_iter().flatten().fold(false, |any, s| change(s) | any);
    if by != 0 {
        stages(after, &mut |s| decides(s, "relegation") && move_places(s, &["table", "L", "-1"], 0, by));
    }
    // the last of the groups the table splits into takes the clubs up to the new end of it
    if let Some(end) = clubs(after, FIRST_YEAR).filter(|_| longer != 0) {
        let last = after.get("stages").arr().iter().rposition(|s| s.get("decides").str() == Some("places") && s.get("sides").arr().iter().all(|x| x.str().is_some_and(|x| x.starts_with("table:"))));
        let first = last.and_then(|k| after.at(&format!("stages.{k}.sides.0")).str()?.strip_prefix("table:")?.parse::<i64>().ok());
        if let Some((k, first)) = last.zip(first).filter(|x| x.1 < end) {
            after.set(&format!("stages.{k}.sides"), (first..=end).map(|n| Json::from(format!("table:{n}"))).collect::<Vec<_>>());
        }
    }
    // the original has some that name a league of another nation
    let nation = after.at("identity.nation").clone();
    let above = |f: &Json| cited(f.at("rules.league_above")).filter(|_| *f.at("identity.nation") == nation).map(str::to_string);
    // the one it names or, when it names none, the one that names it
    let named = cited(after.at("rules.league_below")).or_else(|| p.files().find(|x| above(x.1).as_deref() == Some(key)).map(|x| x.0.as_str())).map(str::to_string);
    let Some(low) = named else { return (None, None) };
    let Some(lower) = p.file(&low).filter(|f| above(f).as_deref() == Some(key)) else { return (None, None) };
    let by_hand = |want: i64| (None, Some(match lang {
        Lang::En => format!("{want} clubs go down to {}, and as many have to come up from it: say there who they are", p.name(&low)),
        Lang::Pt => format!("{want} clubes caem para {}, e de lá têm de subir outros tantos: diga lá quem são", p.name(&low)),
    }));
    // several leagues side by side share the places: whose they are is for the person to say
    let tier = |f: &Json| f.at("identity.tier").int();
    let beside = |f: &Json| match (tier(f), tier(lower)) {
        (Some(a), Some(b)) => a == b && *f.at("identity.nation") == nation,
        _ => above(f).as_deref() == Some(key),
    };
    if p.files().any(|(k, f)| *k != low && beside(f)) {
        let same = down(after, FIRST_YEAR) == down(before, FIRST_YEAR);
        // the one it names may be the one at its side (the Serie C1/B): those a division below
        let under = |f: &Json| *f.at("identity.nation") == nation && tier(f).is_some() && tier(f) == tier(after).map(|t| t + 1);
        let names: Vec<String> = p.files().filter(|x| under(x.1) && x.1.at("class.type").str() == Some("league")).map(|x| p.name(x.0)).collect();
        let names = if names.is_empty() { p.name(&low) } else { names.join(", ") };
        return (None, Some(match lang {
            Lang::En => format!("Another number of clubs goes down, and as many have to come up from below: say who they are in {names}"),
            Lang::Pt => format!("Mudou quantos caem, e de baixo têm de subir outros tantos: diga quem são em {names}"),
        }).filter(|_| !same));
    }
    let mut new = lower.clone();
    let mut moved = by != 0 && stages(&mut new, &mut |s| move_places(s, &[key], 0, by));

    // the places a change by year makes in the leagues from here up are for those of below too
    let mut higher = vec![&*after];
    while let Some(f) = higher.last().and_then(|f| p.file(cited(f.at("rules.league_above"))?)).filter(|_| higher.len() < 9) {
        higher.push(f);
    }
    let growth = |y: i32| higher.iter().map(|f| clubs(f, y + 1).unwrap_or(0) - clubs(f, y).unwrap_or(0)).sum::<i64>();
    // those of a league that splits into groups are in the places of the first group
    let of_table = in_year(lower, FIRST_YEAR).at("rules.promotion.direct").int().unwrap_or(0) > 0;
    let group = lower.get("stages").arr().iter().position(|s| s.get("decides").str() == Some("places") && s.at("places.direct").int().is_some_and(|n| n > 0));
    let direct = group.filter(|_| !of_table).map_or("rules.promotion.direct".to_string(), |k| format!("stages.{k}.places.direct"));
    let (mut said, mut wrong) = (None, None);
    for (path, y) in places(lower, &direct, FIRST_YEAR).into_iter().filter(|x| SEASONS.contains(&x.1)) {
        let Some(want) = down(after, y).map(|n| n + growth(y)) else { continue };
        let up = down_and_up(&new, y).1;
        let Some(first) = up.first().filter(|_| !up.contains(&want)) else { continue };
        let (old, more) = (new.at(&path).int().unwrap_or(0), want - first);
        // the same number of each of the tables of a league in groups
        let fits = (1..=8).filter(|t| more % t == 0).map(|t| old + more / t).filter(|n| (0..=MOST_UP).contains(n)).find(|n| {
            let mut one = new.clone();
            one.set(&path, *n);
            down_and_up(&one, y).1.contains(&want)
        });
        let Some(n) = fits else {
            wrong = Some(want);
            break;
        };
        new.set(&path, n);
        // its play-off begins after the ones that go straight up
        if said.is_none() {
            moved |= stages(&mut new, &mut |s| (decides(s, "promotion") || s.get("type").str() == Some("playoff")) && move_places(s, &["table", "L", "-1"], old, n - old));
            said = Some(n);
        }
    }
    let name = p.name(&low);
    if let Some(want) = wrong {
        return by_hand(want);
    }
    let numbers = said.map(|n| match lang {
        Lang::En => format!("{n} straight up"),
        Lang::Pt => counted(n, "sobe direto", "sobem direto"),
    });
    let ties = moved.then_some(pick(lang, "the places of the play-off", "as posições do play-off").to_string());
    let what: Vec<String> = numbers.into_iter().chain(ties).collect();
    if what.is_empty() {
        return (None, None);
    }
    let text = format!("{} {name}: {}", pick(lang, "Changed too in", "Mudou também em"), what.join(pick(lang, " and ", " e ")));
    (Some((low, new)), Some(text))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::project::tests::set;

    /// More or fewer clubs that go down, in every league of the library with one below: the save is not refused after it, and
    /// one step of undo takes both back.
    #[test]
    fn the_league_below_follows() {
        let library = Project::new();
        let (mut done, mut by_hand, mut wrong) = (Vec::new(), Vec::new(), Vec::new());
        let leagues: Vec<String> = library.files().filter(|x| cited(x.1.at("rules.league_below")).is_some_and(|k| library.file(k).is_some()) || x.0 == "tur_first").map(|x| x.0.clone()).collect();
        for key in &leagues {
            for more in [1, -1] {
                let mut p = Project::new();
                let edits: Vec<_> = places(p.file(key).unwrap(), "rules.promotion.relegated", FIRST_YEAR).into_iter().filter(|x| SEASONS.contains(&x.1))
                    .filter_map(|(path, _)| Some(set(&path, p.file(key).unwrap().at(&path).int()? + more))).filter(|e| e.value.as_ref().and_then(Json::int).is_some_and(|n| n >= 0)).collect();
                let said = p.edit(key, &edits);
                let errors: Vec<_> = p.findings(Lang::En).into_iter().filter(|f| p.blocks(f)).map(|f| format!("{key} {more:+}: {} {} {}", f.file, f.path, f.message)).collect();
                match (said, errors.is_empty()) {
                    (Some(_), true) => done.push(key.as_str()),
                    (_, true) => {}
                    (Some(t), _) if t.contains("have to come up") => by_hand.push(key.as_str()),
                    _ => wrong.extend(errors),
                }
                p.undo();
                assert!(p.files().all(|(k, f)| library.file(k) == Some(f)), "{key}: one step");
            }
        }
        let follows = |k: &&str| done.contains(k);
        assert!(wrong.is_empty() && done.len() > 20 && ["spa_first", "tur_first", "eng_prm"].iter().all(follows), "{done:?}\nby hand {by_hand:?}\n{}", wrong.join("\n"));
    }

    #[test]
    fn the_play_offs_follow() {
        let mut p = Project::new();
        // the 3rd to the 6th play for the last place: with one fewer that goes down, the 2nd to the 5th
        let said = p.edit("eng_prm", &[set("rules.promotion.relegated", 2i64)]).unwrap();
        assert!(said.contains(&p.name("eng_first")) && said.contains(": 1 ") && said.contains("play-off"), "{said}");
        let first = p.file("eng_first").unwrap();
        assert_eq!(first.at("rules.promotion.direct").int(), Some(1));
        assert_eq!(first.at("stages.0.sides").arr().iter().filter_map(|s| s.str()?.split(':').nth(1)).collect::<Vec<_>>(), ["5", "2", "4", "3"]);
        // a longer table: the place of the play-out with the league below is still the one before those who go down
        let mut p = Project::new();
        let place = |p: &Project, n: i64| p.file("bel_third").unwrap().text().contains(&format!("\"bel_second:{n}\""));
        assert!(place(&p, 16));
        let said = p.edit("bel_second", &[set("table.clubs", 20i64)]).unwrap();
        assert!(place(&p, 18) && said.contains("play-off"), "{said}");
        // a table in groups: the last one is two clubs shorter, and its relegated are the ones the league below replaces
        let mut p = Project::new();
        let (league, nation) = (p.file("eng_prm").unwrap().clone(), p.file("nation:eng").unwrap().clone());
        let how = crate::model::split::Split::propose(&league, &nation, FIRST_YEAR, Lang::En).unwrap();
        let split = crate::model::split::split(&league, &nation, &how, FIRST_YEAR, Lang::En).unwrap();
        p.change(vec![("eng_prm".to_string(), Some(split))], None, "");
        p.edit("eng_prm", &[set("table.clubs", 18i64)]);
        let sides = p.file("eng_prm").unwrap().at("stages.1.sides").arr();
        assert_eq!((sides.len(), sides.last().and_then(Json::str)), (8, Some("table:18")));
        assert!(p.edit("eng_prm", &[set("stages.1.places.relegated", 4i64)]).is_some_and(|t| t.contains("3 ")));
        assert!(!p.findings(Lang::En).iter().any(|f| p.blocks(f)), "{:?}", p.findings(Lang::En));
        // the person had already said it in the league below
        let mut p = Project::new();
        p.edit("eng_second", &[set("rules.promotion.direct", 3i64)]);
        assert_eq!(p.edit("eng_first", &[set("rules.promotion.relegated", 4i64)]), None);
    }

    /// A number typed ("18" is 1, or the least there may be, and then 18) leaves the files as the number in one go does, and
    /// one step back or the original's number leaves them as they were.
    #[test]
    fn a_number_as_it_is_typed() {
        let (library, mut typed, mut at_once) = (Project::new(), Project::new(), Project::new());
        for (key, path, first, last) in [("bel_second", "table.clubs", 2i64, 20i64), ("nir_lge_cup", "stages.0.count", 1, 12), ("hol_prm", "rules.promotion.relegated", 0, 3), ("tur_second_b", "table.clubs", 2, 18)] {
            let said = at_once.edit(key, &[set(path, last)]);
            typed.edit(key, &[set(path, first)]);
            assert_eq!(typed.edit(key, &[set(path, last)]), said);
            assert!(typed.files().eq(at_once.files()), "{key}");
            typed.edit(key, &[set("label", "x")]);
            typed.reset(key, path);
            typed.edit(key, &[super::super::project::Edit { path: "label".into(), value: None }]);
            let other: Vec<_> = typed.files().filter(|(k, f)| *k != key && library.file(k) != Some(*f)).map(|x| x.0).collect();
            assert!(other.is_empty(), "{key}: {other:?}");
            // so does the whole block, or the whole file, of the original
            at_once.edit(key, &[set("label", "x")]);
            let block = path.split('.').next().unwrap();
            if block == "rules" { at_once.reset(key, block) } else { at_once.restore(key) };
            let other: Vec<_> = at_once.files().filter(|(k, f)| *k != key && library.file(k) != Some(*f)).map(|x| x.0).collect();
            assert!(other.is_empty(), "{key} {block}: {other:?}");
            while typed.undo().is_some() || at_once.undo().is_some() {}
            assert!(typed.files().eq(library.files()), "{key}");
        }
    }

    /// The Serie C1/A names the C1/B below it: those who come up are of the three tables of the Serie C2.
    #[test]
    fn leagues_side_by_side() {
        let mut p = Project::new();
        let said = p.edit("ita_ser_c1a", &[set("rules.promotion.relegated", 4i64)]).unwrap();
        assert!(["ita_ser_c2a", "ita_ser_c2b", "ita_ser_c2c"].iter().all(|k| said.contains(&p.name(k))) && !said.contains(&p.name("ita_ser_c1b")), "{said}");
    }
}