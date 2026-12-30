//! A country as the person starts it: from its set in the catalogue, from the rules of another country in a season there is a
//! file of, or from the clubs of the database alone. All is made in a copy of the project, where it is seen and changed, and
//! goes into the project in one step (`put`). Also the season of the database, and a new division under another.

use super::catalogue::{Catalogue, Take};
use super::project::{clubs, is_comp, Project, Status};
use super::tree::{cited, fold};
use super::wizard::{self, other_comps, NewNation};
use crate::hub::json::Json;
use crate::hub::lang::{pick, Lang};
use crate::hub::pack::{names, tables};
use crate::hub::validate::{down_and_up, has_source};
use std::collections::{BTreeMap, BTreeSet};

/// The season the original game starts in.
const FIRST: i32 = 2001;

/// Where a file of a country, or of a competition, comes from: each is of a season.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Source {
    /// As the project has it now.
    Game,
    /// A set of the catalogue, by its place there.
    Set(usize),
    /// The original game's.
    Original,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Start {
    /// The country's own set.
    Set(usize),
    /// The rules of another country ("arg") in one of its seasons.
    Rules(String, Source),
    /// Tables of all against all, with the clubs of the database.
    Bare,
}

/// The season a career on this folder starts in: the one a pack asks for, the one the options of the game say, or the original's.
pub fn first_season(p: &Project) -> i32 {
    let of = |v: &Json| v.int().or_else(|| v.str()?.trim().parse().ok());
    let packs = p.packs.iter().filter_map(|x| of(x.json.at("options.start_year")));
    let cfg = p.folder.as_ref().and_then(|f| std::fs::read(f.join("options.cfg")).ok()).map(|b| String::from_utf8_lossy(&b).to_string());
    let said = cfg.and_then(|t| t.lines().find_map(|l| l.split_once('=').filter(|(k, _)| k.trim() == "start_year")?.1.trim().parse::<i64>().ok()));
    packs.max().or(said).filter(|y| (1990..=2100).contains(y)).map_or(FIRST, |y| y as i32)
}

/// "2026/27", or "2026" for a season inside one year.
pub fn season_name(year: i32, file: Option<&Json>) -> String {
    match file.and_then(|f| f.at("season.calendar_year").bool()) {
        Some(true) => year.to_string(),
        _ => format!("{year}/{:02}", (year + 1) % 100),
    }
}

/// The sets of the catalogue for a nation of the database, the newest first.
pub fn sets_of(c: &Catalogue, p: &Project, nation: i32) -> Vec<usize> {
    let Some(db) = &p.db else { return Vec::new() };
    let is = |x: &super::catalogue::Place| x.country && match &x.nation {
        Some(names) => names.iter().find_map(|n| db.nation(n)).is_some_and(|n| n.id == nation),
        None => db.nations.iter().any(|n| n.id == nation && fold(&n.name) == fold(&x.name[0])),
    };
    c.places.iter().find(|x| is(x)).map_or(Vec::new(), |x| x.sets.clone())
}

pub fn id_of(set: &str) -> &str {
    set.split('/').next().unwrap_or(set)
}

/// The countries there are rules of, by their ids, and the seasons of each one: only the ones with a file.
pub fn rules(c: Option<&Catalogue>, p: &Project, lang: Lang) -> Vec<(String, String, Vec<(Source, String)>)> {
    let mut out: BTreeMap<String, (String, Vec<(Source, String)>)> = BTreeMap::new();
    for place in c.iter().flat_map(|c| &c.places).filter(|x| x.country) {
        let c = c.unwrap();
        for set in &place.sets {
            let of = out.entry(id_of(&c.sets[*set].id).to_string()).or_insert_with(|| (place.name[lang as usize].clone(), Vec::new()));
            if c.sets[*set].nation {
                of.1.push((Source::Set(*set), c.era(*set, lang)));
            }
        }
    }
    for (key, _) in p.files().filter(|(k, _)| k.starts_with("nation:")) {
        let (Some(e), id) = (p.entry(key), &key["nation:".len()..]) else { continue };
        let of = out.entry(id.to_string()).or_insert_with(|| (p.name(key), Vec::new()));
        if e.status() != Status::Original {
            of.1.insert(0, (Source::Game, format!("{}, {}", season_name(first_season(p), None), pick(lang, "your game", "do seu jogo"))));
        }
        if e.original.is_some() {
            of.1.push((Source::Original, format!("{}, {}", season_name(FIRST, None), pick(lang, "original game", "jogo original"))));
        }
    }
    let mut out: Vec<_> = out.into_iter().filter(|x| !x.1 .1.is_empty()).map(|(id, (name, of))| (id, name, of)).collect();
    out.sort_by_key(|x| fold(&x.1));
    out
}

/// The seasons there is a file of a competition for: the project's, the catalogue's and the original's.
pub fn seasons_of(c: Option<&Catalogue>, p: &Project, key: &str, lang: Lang) -> Vec<(Source, String)> {
    let mut out = Vec::new();
    if let Some(e) = p.entry(key) {
        if e.now.is_some() && e.status() != Status::Original {
            out.push((Source::Game, format!("{}, {}", season_name(first_season(p), None), pick(lang, "your game", "do seu jogo"))));
        }
    }
    if let Some(c) = c {
        let mut sets: Vec<usize> = c.comps.iter().filter(|x| x.id == key).map(|x| x.set).collect();
        sets.sort_by_key(|s| std::cmp::Reverse(c.sets[*s].year));
        out.extend(sets.into_iter().map(|s| (Source::Set(s), c.era(s, lang))));
    }
    if p.entry(key).is_some_and(|e| e.original.is_some()) {
        out.push((Source::Original, format!("{}, {}", season_name(FIRST, None), pick(lang, "original game", "jogo original"))));
    }
    out
}

/// The project with a set of the catalogue in it.
fn with_set(p: &Project, c: &mut Catalogue, set: usize, lang: Lang) -> Result<Project, String> {
    let open = c.open(set);
    let plan = c.plan(p, &open, None, Take::default());
    let mut out = p.clone();
    if !plan.goes.is_empty() || !plan.leaves.is_empty() {
        c.import(p, &open, &plan, lang)?.put(&mut out);
    }
    Ok(out)
}

/// The project with the files of a country as they are in one of its seasons.
fn with_rules(p: &Project, c: Option<&mut Catalogue>, id: &str, of: Source, lang: Lang) -> Result<Project, String> {
    match of {
        Source::Game => Ok(p.clone()),
        Source::Set(set) => with_set(p, c.ok_or("no catalogue")?, set, lang),
        Source::Original => {
            let key = format!("nation:{id}");
            let of_it = |k: &str, f: &Json| k == key || f.at("identity.nation").str() == Some(id);
            let files = p.files().filter(|(k, f)| of_it(k, f)).map(|(k, _)| (k.clone(), p.entry(k).and_then(|e| e.original.clone()))).collect();
            let mut out = p.clone();
            out.change(files, None, "");
            Ok(out)
        }
    }
}

/// The project with a competition as it is in one of its seasons, for its rules to be copied.
pub fn with_comp(p: &Project, c: Option<&mut Catalogue>, key: &str, of: Source) -> Result<Project, String> {
    let file = match of {
        Source::Game => return Ok(p.clone()),
        Source::Set(set) => c.ok_or("no catalogue")?.open(set).files.get(key).cloned(),
        Source::Original => p.entry(key).and_then(|e| e.original.clone()),
    };
    let mut out = p.clone();
    out.change(vec![(key.to_string(), Some(file.ok_or("no file")?))], None, "");
    Ok(out)
}

/// The key of the file of a nation of the database.
pub fn key_of_nation(p: &Project, nation: i32) -> Option<String> {
    p.files().map(|x| x.0).find(|k| k.starts_with("nation:") && p.nation_id(k) == Some(nation)).cloned()
}

/// The project with the country in it, made as `start` says.
pub fn draft(p: &Project, mut c: Option<&mut Catalogue>, nation: i32, start: &Start, year: i32, lang: Lang) -> Result<Project, String> {
    let (key, of) = match start {
        Start::Set(set) => return with_set(p, c.ok_or("no catalogue")?, *set, lang),
        Start::Rules(id, of) => (format!("nation:{id}"), *of),
        Start::Bare => ("nation:cro".to_string(), Source::Original),
    };
    let from = with_rules(p, c.as_deref_mut(), &key["nation:".len()..], of, lang)?;
    let mut n = NewNation::propose(&from, nation, year);
    n.rules = key;
    let files = wizard::nation(&from, &n, year, lang)?;
    let mut out = p.clone();
    out.change(files.into_iter().map(|(k, f)| (k, Some(f))).collect(), None, "");
    Ok(out)
}

/// The competitions of a country, the leagues from the top and then the cups.
pub fn comps_of(p: &Project, nation: &str) -> Vec<String> {
    let id = nation.trim_start_matches("nation:");
    let mut out: Vec<(u8, i64, String)> = p.files().filter(|(k, f)| is_comp(k) && f.at("identity.nation").str() == Some(id)).map(|(k, f)| {
        let kind = match f.at("class.type").str() {
            Some("league") => 0,
            Some("super_cup") => 2,
            _ => 1,
        };
        (kind, super::tree::tier(p, f).unwrap_or(99), k.clone())
    }).collect();
    out.sort();
    out.into_iter().map(|x| x.2).collect()
}

/// How many clubs a competition takes, and how many the database has for it: the ones its file names, or those of its division.
pub fn clubs_of(p: &Project, key: &str) -> (Option<i64>, Option<i64>) {
    let Some(f) = p.file(key) else { return (None, None) };
    let f = &super::years::in_year(f, first_season(p));
    let named: i64 = f.get("entrants").arr().iter().map(|e| e.get("clubs").arr().len() as i64).sum();
    let league = f.at("class.type").str() == Some("league");
    let row = p.db.as_ref().and_then(|db| Some(clubs(db).filter(|c| Some(c.division) == db.comp(names(f)).map(|c| c.id)).count() as i64)).filter(|n| *n > 0);
    (f.at("table.clubs").int().map(|n| n * tables(f)), if named > 0 { Some(named) } else { row.filter(|_| league) })
}

/// How many clubs the leagues of a country ask for, and how many the database has of it, when those are fewer: the game leaves the last
/// divisions short.
pub fn short<'a>(p: &Project, nation: i32, files: impl Iterator<Item = &'a Json>, year: i32) -> Option<(i64, i64)> {
    let db = p.db.as_ref()?;
    let asked: i64 = files.filter(|f| f.at("class.type").str() == Some("league")).map(|f| super::years::in_year(f, year))
        .filter(|f| f.at("table.club_field").str() != Some("reserve_division") && !f.at("identity.roles").arr().iter().any(|r| r.str() == Some("nation.state_league")))
        .filter_map(|f| Some(f.at("table.clubs").int()? * tables(&f))).sum();
    let here = clubs(db).filter(|c| c.nation == nation).count() as i64;
    (asked > here).then_some((asked, here))
}

/// The clubs the database has in the division of a league whose file names none.
pub fn clubs_there(p: &Project, key: &str) -> Vec<String> {
    let (Some(f), Some(db)) = (p.file(key), &p.db) else { return Vec::new() };
    let named = f.get("entrants").arr().iter().any(|e| !e.get("clubs").arr().is_empty());
    let Some(row) = db.comp(names(f)).filter(|_| !named && f.at("class.type").str() == Some("league")) else { return Vec::new() };
    let mut out: Vec<_> = clubs(db).filter(|c| c.division == row.id).collect();
    out.sort_by_key(|c| (-c.reputation, c.id));
    out.into_iter().map(|c| c.name.clone()).collect()
}

/// The project without some of the competitions a country was made with; what cited them no longer does.
pub fn without(d: &Project, out: &BTreeSet<String>, before: &Project, year: i32, lang: Lang) -> Project {
    let mut p = d.clone();
    if out.is_empty() {
        return p;
    }
    let map: BTreeMap<String, Option<String>> = out.iter().map(|k| (k.clone(), None)).collect();
    let mut files: Vec<(String, Option<Json>)> = out.iter().map(|k| (k.clone(), before.file(k).cloned())).collect();
    for (k, f) in d.files().filter(|(k, f)| !out.contains(*k) && before.file(k) != Some(*f)) {
        // of the words of a file that only say something, nothing is taken
        let Some(mut now) = other_comps(f, &map) else { continue };
        for said in ["id", "about", "identity", "label", "new_competition", "table"].into_iter().filter(|m| f.has(m)) {
            now.set(said, f.get(said).clone());
        }
        // a line of clubs that lost where they came from is of nobody
        if let Some(lines) = now.at_mut("entrants").and_then(Json::arr_mut) {
            lines.retain(has_source);
        }
        if now != *f {
            files.push((k.clone(), Some(now)));
        }
    }
    p.change(files, None, "");
    joined(&mut p, d, out);
    // the cup of a country made here is of all the clubs of its leagues
    let of_all = |f: &Json| f.get("source").str() == Some("editor") && f.at("class.type").str() == Some("cup") && f.get("stages").arr().len() == 1
        && !f.get("entrants").arr().is_empty() && f.get("entrants").arr().iter().all(|e| e.get("positions").str() == Some("all"));
    let cups: Vec<(String, Json)> = p.files().filter(|(k, f)| d.file(k).is_some_and(|was| was.get("entrants") != f.get("entrants")) && of_all(f)).map(|(k, f)| (k.clone(), f.clone())).collect();
    for (key, mut cup) in cups {
        let leagues: Vec<&Json> = cup.get("entrants").arr().iter().filter_map(|e| p.file(e.get("from").str()?)).collect();
        let teams = leagues.iter().filter_map(|f| f.at("table.clubs").int()).sum();
        let nation = p.file(&format!("nation:{}", cup.at("identity.nation").str().unwrap_or(""))).cloned().unwrap_or(Json::Null);
        let like = cup.at("stages.0.rounds.0").clone();
        if wizard::knockout(&mut cup, teams, &like, &nation, &leagues, year, lang).is_ok() {
            p.change(vec![(key, Some(cup))], None, "");
        }
    }
    p
}

/// The divisions that are left of a ladder, one under the other: the first of them is the top one, and nobody goes down from the last
/// when none is under it (one of the database alone may be).
fn joined(p: &mut Project, d: &Project, out: &BTreeSet<String>) {
    let ladders: Vec<Vec<Json>> = d.files().map(|x| x.1.at("turnover.ladder").arr().to_vec()).filter(|l| l.iter().any(|x| x.str().is_some_and(|k| out.contains(k)))).collect();
    for was in ladders {
        let left: Vec<Json> = was.iter().filter(|x| !x.str().is_some_and(|k| out.contains(k) || p.file(k).is_none())).cloned().collect();
        let Some(top) = left.first().and_then(|x| x.str()).map(str::to_string) else { continue };
        for (i, key) in left.iter().enumerate().filter_map(|(i, x)| Some((i, x.str()?))) {
            let mut f = p.file(key).cloned().unwrap_or(Json::Null);
            f.set("rules.league_above", i.checked_sub(1).map_or(Json::Null, |i| left[i].clone()));
            f.set("rules.league_below", left.get(i + 1).cloned().unwrap_or(Json::Null));
            let mut gone = Vec::new();
            if i == 0 {
                gone.extend(["direct", "playoff_up"]);
                f.set("turnover.ladder", left.clone());
            }
            if i + 1 == left.len() {
                gone.extend(["relegated", "playoff_down"]);
            }
            // a play-off with the one that is out has a side less, and is of nobody
            let sides = |f: &Json, k: usize| f.at(&format!("stages.{k}.sides")).arr().len();
            // and nobody plays to go up from the first division, or to go down from the last
            let of_nobody = |f: &Json, k: usize| match f.at(&format!("stages.{k}.decides")).str() {
                Some("promotion") => i == 0,
                Some("relegation") => i + 1 == left.len(),
                _ => false,
            };
            while let Some(k) = f.at("stages").arr().len().checked_sub(1).filter(|k| of_nobody(&f, *k) || d.file(key).is_some_and(|was| sides(&f, *k) < sides(was, *k))) {
                f.at_mut("stages").and_then(Json::arr_mut).map(|s| s.remove(k));
                f.set("constructor.stages", k as i64);
                gone.extend(match i { 0 => ["direct", "playoff_up"], _ => ["playoff_down", "playoff_up"] });
            }
            for path in gone.iter().flat_map(|k| [format!("rules.promotion.{k}")].into_iter().chain(deciding(&f).into_iter().map(move |s| format!("stages.{s}.places.{k}")))).collect::<Vec<_>>() {
                f.set(&path, 0i64);
            }
            p.change(vec![(key.to_string(), Some(f))], None, "");
        }
        // of two that were not one under the other, as many go down as come up from the lower one, by its own rules
        for pair in left.windows(2).filter(|x| !was.windows(2).any(|w| w == *x)) {
            let (Some(upper), Some(lower)) = (pair[0].str(), pair[1].str()) else { continue };
            let up = p.file(lower).map_or(Vec::new(), |f| down_and_up(f, first_season(p)).1);
            let clubs = p.file(upper).and_then(|f| f.at("table.clubs").int()).unwrap_or(0);
            let mut two = exchange(p, upper, lower, 1);
            if let Some(n) = up.first().copied().filter(|n| *n > 0 && 2 * *n < clubs) {
                two = exchange(p, upper, lower, n);
                two.truncate(1);
            }
            p.change(two.into_iter().map(|(k, f)| (k, Some(f))).collect(), None, "");
        }
        // the first division of the country is another one
        let Some(first) = was[0].str().filter(|k| *k != top) else { continue };
        let nation = format!("nation:{}", p.file(&top).and_then(|f| f.at("identity.nation").str()).unwrap_or(""));
        if d.file(&nation).and_then(|n| n.at("roles.top_league").str()) == Some(first) {
            let (mut f, mut n) = (p.file(&top).cloned().unwrap_or(Json::Null), p.file(&nation).cloned().unwrap_or(Json::Null));
            f.set("identity.roles", vec![Json::from("nation.top_league")]);
            n.set("roles.top_league", top.as_str());
            p.change(vec![(top.clone(), Some(f)), (nation, Some(n))], None, "");
        }
    }
}

/// Puts what was changed in a copy of the project, since it was made from `from`, into the project, as one step.
pub fn put(p: &mut Project, d: &Project, from: &Project) -> usize {
    let keys: BTreeSet<String> = from.files().chain(d.files()).map(|x| x.0.clone()).collect();
    let files: Vec<(String, Option<Json>)> = keys.into_iter().filter(|k| from.file(k) != d.file(k)).map(|k| (k.clone(), d.file(&k).cloned())).collect();
    let n = files.len();
    let mut off = p.off().clone();
    off.retain(|k| d.off().contains(k) || !from.off().contains(k));
    off.extend(d.off().difference(from.off()).cloned());
    p.change(files, Some(off), "");
    n
}

// ------------------------------------------------------------------------------------------------ a division under another

/// Whether an item of a ladder is this one league.
fn is_step(item: &Json, key: &str) -> bool {
    cited(item) == Some(key)
}

fn ladder_of<'a>(p: &'a Project, key: &str) -> Option<(&'a String, usize)> {
    p.files().find_map(|(k, f)| Some((k, f.at("turnover.ladder").arr().iter().position(|x| is_step(x, key))?)))
}

/// The leagues of a country a new division may go under: the ones with none below that has a file.
pub fn bottoms(p: &Project, nation: &str) -> Vec<String> {
    let leagues: Vec<String> = comps_of(p, nation).into_iter().filter(|k| p.file(k).is_some_and(|f| f.at("class.type").str() == Some("league"))).collect();
    let under = |k: &str| p.file(k).and_then(|f| cited(f.at("rules.league_below"))).is_some_and(|b| p.file(b).is_some());
    let over = |k: &str| leagues.iter().any(|x| p.file(x).and_then(|f| cited(f.at("rules.league_above"))) == Some(k));
    let state = |k: &str| p.file(k).is_some_and(|f| f.at("identity.roles").arr().iter().any(|r| r.str() == Some("nation.state_league")));
    leagues.iter().filter(|k| !under(k) && !over(k) && !state(k) && (ladder_of(p, k).is_some() || leagues.len() == 1)).cloned().collect()
}

/// Puts the new league of `files` under another one: `n` clubs go up and down between the two, every year.
pub fn connect(p: &Project, files: &mut Vec<(String, Json)>, above: &str, n: i64) {
    let Some((key, new)) = files.first_mut() else { return };
    let key = key.clone();
    let tier = p.file(above).and_then(|f| super::tree::tier(p, f)).unwrap_or(1);
    new.set("rules.league_above", above);
    new.set("rules.promotion.direct", n);
    new.set("identity.tier", tier + 1);
    // one that was of a state is of the country's ladder now
    let upper = p.file(above).cloned().unwrap_or(Json::Null);
    if upper.at("table.club_field").is_null() {
        new.remove("table.club_field");
    }
    let year = first_season(p);
    let nation = new.at("identity.nation").str().and_then(|n| p.file(&format!("nation:{n}"))).map(|f| super::years::in_year(f, year)).unwrap_or(Json::Null);
    // who goes up and down is the table's to say, where the stages it was copied with give other numbers
    let moves = down_and_up(new, year);
    if moves.1 != [n] || moves.0.unwrap_or(0) > 0 || !wizard::has_its_rounds(new, &nation, year) {
        ["relegated", "playoff_up", "playoff_down"].iter().for_each(|k| _ = new.set(&format!("rules.promotion.{k}"), 0i64));
        new.remove("stages");
        new.set("constructor.stages", 0i64);
        ["opponents", "clubs_per", "section"].iter().for_each(|k| { new.remove(&format!("table.{k}")); });
        let marks = new.at("rules.bits").int().unwrap_or(0) & 0xc0 | 3;
        new.set("rules.bits", marks);
    }
    wizard::whole_season(new, &upper, &nation, year);
    let mut change = |k: &str, with: &dyn Fn(&mut Json)| {
        match files.iter_mut().find(|f| f.0 == k) {
            Some(f) => with(&mut f.1),
            None => if let Some(mut f) = p.file(k).cloned() {
                with(&mut f);
                // the game's own code of a league knows no other below it
                if p.entry(k).is_some_and(|e| e.original.is_some()) {
                    f.set("engine", "data");
                }
                files.push((k.to_string(), f));
            },
        }
    };
    change(above, &|f| {
        f.set("rules.league_below", key.as_str());
        f.set("rules.promotion.relegated", n);
        for i in deciding(f) {
            f.set(&format!("stages.{i}.places.relegated"), n);
        }
    });
    match ladder_of(p, above) {
        Some((top, at)) => change(top, &|f| {
            let mut ladder = f.at("turnover.ladder").arr().to_vec();
            ladder.insert(at + 1, key.as_str().into());
            f.set("turnover.ladder", ladder);
        }),
        None => change(above, &|f| _ = f.set("turnover.ladder", vec![Json::from(above), Json::from(key.as_str())])),
    }
}

/// The stages of a league whose table says the places of the season.
fn deciding(f: &Json) -> Vec<usize> {
    f.at("stages").arr().iter().enumerate().filter(|(_, s)| s.at("decides").str() == Some("places") && !s.at("places").is_null()).map(|x| x.0).collect()
}

/// How many clubs go down from the division `upper` and up from `lower`, where one number says it all. None: a play-off, a group or a
/// final decides some of the places, and each league says how in its stages; or it is of each of several tables.
pub fn exchanged(p: &Project, upper: &str, lower: &str) -> Option<i64> {
    let side = |k: &str, place: &str, playoff: &str, by: &str| {
        let f = p.file(k)?;
        let of = |j: &Json, at: String| j.at(&at).int().unwrap_or(0);
        let n = of(f, format!("rules.promotion.{place}"));
        let plain = of(f, format!("rules.promotion.{playoff}")) == 0 && f.at("stages").arr().iter().all(|s| {
            let here = of(s, format!("places.{place}"));
            s.at("decides").str() != Some(by) && here == if s.at("decides").str() == Some("places") && !s.at("places").is_null() { n } else { 0 }
        });
        // (nor where other seasons have numbers of their own)
        let same = !f.get("variants").text().contains("promotion") && !f.get("variants").text().contains("places");
        (plain && same && tables(f) == 1).then_some(n)
    };
    side(upper, "relegated", "playoff_down", "relegation").filter(|n| side(lower, "direct", "playoff_up", "promotion") == Some(*n))
}

/// `n` clubs go down from the division `upper` and as many come up from `lower` (`exchanged`): in the rules of the two and in the table that
/// decides who goes, where a season has more than one (Mexico's, of the Apertura and the Clausura together).
pub fn exchange(p: &Project, upper: &str, lower: &str, n: i64) -> Vec<(String, Json)> {
    let (Some(mut up), Some(mut low)) = (p.file(upper).cloned(), p.file(lower).cloned()) else { return Vec::new() };
    for (f, place) in [(&mut up, "relegated"), (&mut low, "direct")] {
        let paths: Vec<_> = deciding(f).into_iter().map(|i| format!("stages.{i}.places.{place}")).chain([format!("rules.promotion.{place}")]).collect();
        for path in paths {
            f.set(&path, n);
        }
    }
    vec![(upper.to_string(), up), (lower.to_string(), low)]
}

#[cfg(test)]
mod tests {
    use super::super::project::tests::{set, Folder};
    use super::super::wizard::tests::with_database;
    use super::super::wizard::NewCompetition;
    use super::*;

    /// A career starts in the season the files of the folder ask for, not in the original's.
    #[test]
    fn the_season_of_the_folder() {
        let f = Folder::new("season");
        let mut p = with_database(&f);
        assert_eq!(first_season(&p), 2001);
        std::fs::write(f.0.join("options.cfg"), "speed = 2\r\nstart_year = 2015\r\n").unwrap();
        assert_eq!(first_season(&p), 2015);
        std::fs::create_dir_all(f.0.join("central")).unwrap();
        std::fs::write(f.0.join("central/a.json"), r#"{"format": "cm0102-central", "version": 2, "kind": "pack", "id": "a", "options": {"start_year": 2026}, "files": []}"#).unwrap();
        p = Project::open(&f.0);
        assert_eq!(first_season(&p), 2026);
        assert_eq!((season_name(2026, None), season_name(2099, None)), ("2026/27".to_string(), "2099/00".to_string()));
    }

    /// The rules of another country in a season, in a copy: the project changes only when it is put there, and the ones left out go
    /// with what cited them.
    #[test]
    fn a_country_in_a_copy() {
        let f = Folder::new("draft");
        let mut p = with_database(&f);
        p.edit("nation:por", &[set("squad.subs_named", 9i64)]);
        let bench = |d: &Project| d.file("nation:aut").unwrap().at("squad.subs_named").int();
        let of = |s: Source| draft(&p, None, 2, &Start::Rules("por".into(), s), 2026, Lang::En).unwrap();
        assert_eq!((bench(&of(Source::Game)), bench(&of(Source::Original))), (Some(9), Some(7)));
        assert!(p.file("nation:aut").is_none());
        let (from, d) = (p.clone(), of(Source::Game));
        assert_eq!(comps_of(&d, "nation:aut"), ["aut_first", "aut_second", "aut_cup"]);
        let less = without(&d, &["aut_second".to_string()].into(), &p, 2026, Lang::En);
        assert_eq!(comps_of(&less, "nation:aut"), ["aut_first", "aut_cup"]);
        assert!(!less.file("aut_first").unwrap().text().contains("aut_second") && !less.file("nation:aut").unwrap().text().contains("aut_second"));
        let held = |d: &Project| d.findings(Lang::En).into_iter().filter(|f| d.blocks(f)).map(|f| f.message).collect::<Vec<_>>();
        assert!(held(&less).is_empty(), "{:?}", held(&less));
        let teams = |d: &Project| (d.file("aut_cup").unwrap().at("table.clubs").int(), d.file("aut_cup").unwrap().get("entrants").arr().len());
        assert_eq!((teams(&d).1, teams(&less).1), (2, 1));
        assert!(teams(&less).0 < teams(&d).0);
        // without the first one, the second is the top
        let low = without(&d, &["aut_first".to_string()].into(), &p, 2026, Lang::En);
        assert!(held(&low).is_empty(), "{:?}", held(&low));
        assert_eq!(low.file("nation:aut").unwrap().at("roles.top_league").str(), Some("aut_second"));
        assert_eq!(low.file("aut_second").unwrap().at("rules.promotion.direct").int(), Some(0));
        // what was changed in the project while the copy was open stays
        p.edit("eng_prm", &[set("rules.bench", 9i64)]);
        assert_eq!(put(&mut p, &less, &from), 3);
        assert_eq!(p.file("eng_prm").unwrap().at("rules.bench").int(), Some(9));
        assert_eq!(comps_of(&p, "nation:aut").len(), 2);
        p.undo();
        assert!(p.file("nation:aut").is_none());
        assert!(rules(None, &p, Lang::En).iter().any(|x| x.0 == "por" && x.2.len() == 2) && rules(None, &p, Lang::En).iter().any(|x| x.0 == "cro" && x.2.len() == 1));
    }

    /// The rules of the countries of the catalogue make a country that can be saved: nothing of the other's own goes with them.
    #[test]
    fn the_rules_of_the_catalogue() {
        let f = Folder::new("rules_of");
        let p = with_database(&f);
        let mut c = Catalogue::read(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../central/catalogo")));
        for id in ["arg", "bel", "bra", "eng", "ger", "ita", "sco", "usa"] {
            let set = rules(Some(&c), &p, Lang::En).into_iter().find(|x| x.0 == id).unwrap().2[0].0;
            let d = draft(&p, Some(&mut c), 2, &Start::Rules(id.into(), set), 2026, Lang::En).unwrap();
            let held: Vec<String> = d.findings(Lang::En).into_iter().filter(|f| d.blocks(f)).map(|f| format!("{} {}: {}", f.file, f.path, f.message)).collect();
            assert!(held.is_empty(), "{id}: {held:?}");
        }
    }

    /// A new division under the last one of a country is a step of its ladder, and the two exchange the same number of clubs.
    #[test]
    fn a_division_under_another() {
        let f = Folder::new("under");
        let mut p = with_database(&f);
        assert_eq!(bottoms(&p, "nation:eng"), ["eng_conf"]);
        let n = NewCompetition { from: "eng_conf".into(), nation: Some("eng".into()), confederation: None, comp: None, name: "National South".into(), short: String::new(), abbreviation: String::new(), reputation: 5 };
        let mut files = wizard::competition(&p, &n, 2001, Lang::En).unwrap();
        connect(&p, &mut files, "eng_conf", 3);
        p.change(files.into_iter().map(|(k, f)| (k, Some(f))).collect(), None, "");
        let of = |k: &str, at: &str| p.file(k).unwrap().at(at).clone();
        assert_eq!((of("eng_conf", "rules.league_below").str(), of("eng_conf", "rules.promotion.relegated").int(), of("eng_national_south", "rules.promotion.direct").int()), (Some("eng_national_south"), Some(3), Some(3)));
        assert_eq!((of("eng_prm", "turnover.ladder.5").str(), of("eng_national_south", "identity.tier").int(), of("eng_conf", "engine").str()), (Some("eng_national_south"), Some(6), Some("data")));
        assert_eq!(bottoms(&p, "nation:eng"), ["eng_national_south"]);
        let wrong: Vec<_> = p.findings(Lang::En).into_iter().filter(|f| f.level == crate::hub::validate::Level::Error && f.path != "identity.db").collect(); // (the test's database has few competitions)
        assert!(wrong.is_empty(), "{wrong:?}");
        // the number between two divisions is written on both sides, and in the table that decides
        let (key, mut south) = ("eng_national_south".to_string(), p.file("eng_national_south").unwrap().clone());
        south.set("stages", vec![Json::parse(r#"{"type": "league", "decides": "places", "places": {"direct": 3, "relegated": 0}}"#).unwrap()]);
        p.change(vec![(key.clone(), Some(south))], None, "");
        assert_eq!(exchanged(&p, "eng_conf", &key), Some(3));
        assert_eq!(exchanged(&p, "eng_third", "eng_conf"), Some(1));
        assert_eq!(exchanged(&p, "eng_second", "eng_third"), None); // a play-off gives one of the places
        let two = exchange(&p, "eng_conf", &key, 1);
        assert_eq!((two[0].1.at("rules.promotion.relegated").int(), two[1].1.at("rules.promotion.direct").int(), two[1].1.at("stages.0.places.direct").int()), (Some(1), Some(1), Some(1)));
    }
}
