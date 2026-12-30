//! A league whose table splits into groups when the regular season is over: the groups, their clubs, their days and what
//! each one decides, made in one step.

use super::dates::FIRST_YEAR;
use super::stages::converted;
use super::years::{in_year, places};
use crate::hub::calendar::{generate, league_rounds, to_json, Request, Round};
use crate::hub::json::{object, Json};
use crate::hub::lang::{pick, Lang};
use crate::hub::season::Season;
use crate::hub::validate::rounds_for;

/// How the table splits.
#[derive(Clone, Debug, PartialEq)]
pub struct Split {
    /// How many clubs each group has, from the top of the table down.
    pub sizes: Vec<i64>,
    /// How many times each pair of a group meets.
    pub legs: i64,
    /// How many times each pair of the league meets before.
    pub season_legs: i64,
    /// The points the clubs bring to their group (`carry`); none when they start from zero.
    pub carry: Option<&'static str>,
}

/// The most groups the page makes.
pub const MOST: usize = 4;
/// More rounds than this in a season leave no week for the cups; a proposal stays within them.
const COMFORTABLE: i64 = 44;
/// What says how many rounds the table has, beside its legs, or that the original's code splits it.
const COUNTS: [&str; 2] = ["rules.round_count", "rules.games_per_club"];

/// The clubs shared among so many groups, an even number in each while there are enough.
pub fn share(clubs: i64, groups: usize) -> Vec<i64> {
    let mut left = clubs;
    (1..=groups as i64).rev().map(|g| {
        let size = if g == 1 { left } else { (left / g + 1) / 2 * 2 };
        left -= size;
        size
    }).collect()
}

/// The clubs of the league, when the file can be split; else why not.
fn clubs_of(file: &Json, year: i32, lang: Lang) -> Result<i64, String> {
    let no = |en: &'static str, pt: &'static str| Err(pick(lang, en, pt).to_string());
    if file.at("class.type").str() != Some("league") || converted(file) {
        return no("only the table of a league splits", "só a tabela de uma liga se divide");
    }
    if !file.get("stages").arr().is_empty() {
        return no("this league already has stages: take them out first", "esta liga já tem fases: tire-as antes");
    }
    let clubs = in_year(file, year).at("table.clubs").int().filter(|n| (4..=256).contains(n));
    let same = |y: i32| in_year(file, y).at("table.clubs").int() == clubs;
    if file.has("by_club_count") || file.at("groups.count").int().is_some_and(|n| n > 1) || !(FIRST_YEAR..=FIRST_YEAR.max(year) + 12).all(same) {
        return no("the number of clubs of the table changes from season to season, or it is in groups already", "o número de clubes da tabela muda de uma temporada para outra, ou ela já é em grupos");
    }
    clubs.ok_or_else(|| pick(lang, "say how many clubs the league has first (4 or more)", "diga antes quantos clubes a liga tem (4 ou mais)").to_string())
}

impl Split {
    /// The usual two groups, for the title and for the relegation, with the regular season kept when both fit in a year.
    pub fn propose(file: &Json, nation: &Json, year: i32, lang: Lang) -> Result<Split, String> {
        let clubs = clubs_of(file, year, lang)?;
        let legs = in_year(file, year).at("rules.legs").int().unwrap_or(2).clamp(1, 8);
        let mut split = Split { sizes: share(clubs, 2), legs: 1, season_legs: 1, carry: Some("half") };
        let calendars = places(file, "calendar", year);
        for (season_legs, legs) in (1..=legs).rev().flat_map(|l| [(l, 2), (l, 1)]) {
            (split.season_legs, split.legs) = (season_legs, legs);
            let rounds = split.season_rounds() + split.group_rounds();
            if rounds <= COMFORTABLE && calendars.iter().all(|(_, y)| *y < FIRST_YEAR || days(file, nation, *y, rounds as usize, lang).is_ok()) {
                break;
            }
        }
        Ok(split)
    }

    pub fn season_rounds(&self) -> i64 {
        rounds_for(self.sizes.iter().sum(), self.season_legs)
    }

    /// The rounds of the group with the most of them.
    pub fn group_rounds(&self) -> i64 {
        self.sizes.iter().map(|n| rounds_for(*n, self.legs)).max().unwrap_or(0)
    }
}

/// The days of the regular season and then of the groups, spread between the first and the last match the league has now or,
/// where they do not fit, to the end of its nation's season.
fn days(file: &Json, nation: &Json, year: i32, count: usize, lang: Lang) -> Result<Vec<Round>, String> {
    let (now, had) = (in_year(file, year), league_rounds(file, year));
    let mut r = Request::read(&[&now], nation, year, lang)?;
    let season_end = r.end;
    if now.at("generator.weekdays").is_null() {
        // the day most of its rounds are on, before the others
        r.weekdays.sort_by_key(|w| std::cmp::Reverse(had.iter().filter(|x| x.day.weekday() == *w).count()));
        let most = (0..7u8).max_by_key(|w| had.iter().filter(|x| x.day.weekday() == *w).count()).filter(|w| !had.is_empty() && !r.weekdays.contains(w));
        r.weekdays.splice(0..0, most);
    }
    if let (Some(first), Some(last)) = (had.first(), had.last()) {
        (r.start, r.end) = (first.day, last.day);
    }
    r.rounds = count;
    generate(&r).or_else(|e| {
        let more = season_end > r.end;
        r.end = season_end;
        if more { generate(&r) } else { Err(e) }
    })
}

/// What the first group and the last one give of the places of the table: those who go up, those who go down.
fn given(bands: &Json) -> [Json; 2] {
    [["direct", "playoff_up"], ["playoff_down", "relegated"]].map(|own| {
        let of = |k: &str| own.iter().find(|o| **o == k).and_then(|k| bands.get(k).int()).unwrap_or(0);
        object(["direct", "playoff_up", "playoff_down", "relegated"].map(|k| (k, of(k).into())))
    })
}

/// A member of a stage in a change by year.
fn put_by_year(file: &mut Json, change: &str, stage: usize, member: &str, v: Json) {
    let at = format!("{change}.stages");
    let mut own = if file.at(&at).is_null() { object([]) } else { file.at(&at).clone() };
    let mut one = own.get(&stage.to_string()).clone();
    if one.is_null() {
        one = object([]);
    }
    one.set(member, v);
    own.set(&stage.to_string(), one);
    file.set(&at, own);
}

/// The file with its table split: the regular season as long as was said, the groups made together when it is over (`phase`),
/// their clubs by the places of the table, and what the table gave given by them: the first group has the title and those who
/// go up, the last one those who go down. The days are made for every calendar of the file.
pub fn split(file: &Json, nation: &Json, how: &Split, year: i32, lang: Lang) -> Result<Json, String> {
    let clubs = clubs_of(file, year, lang)?;
    let sum: i64 = how.sizes.iter().sum();
    if sum != clubs || how.sizes.iter().any(|n| *n < 2) {
        return Err(match lang {
            Lang::En => format!("the groups have {sum} clubs, and the league has {clubs}: each group takes 2 or more"),
            Lang::Pt => format!("os grupos têm {sum} clubes, e a liga tem {clubs}: cada grupo leva 2 ou mais"),
        });
    }
    let (bands, now) = (given(file.at("rules.promotion")), given(in_year(file, year).at("rules.promotion")));
    let last = how.sizes.len() - 1;
    for (group, places) in [0, last].into_iter().zip(&bands).chain([0, last].into_iter().zip(&now)) {
        let moved: i64 = places.members().iter().filter_map(|x| x.1.int()).sum();
        if moved > how.sizes[group] {
            let (n, clubs) = (group + 1, how.sizes[group]);
            return Err(match lang {
                Lang::En => format!("group {n} has {clubs} clubs, and {moved} of the league go up or down from it"),
                Lang::Pt => format!("o grupo {n} tem {clubs} clubes, e {moved} da liga sobem ou caem por ele"),
            });
        }
    }

    let mut out = file.clone();
    // the table only says who goes to each group now: neither the champion (the first of the marks) nor who moves
    let marks = out.at("rules.bits").int().unwrap_or(3) & !1;
    out.set("rules.bits", marks);
    out.set("rules.legs", how.season_legs);
    for k in COUNTS.into_iter().chain(["class.modes.split", "class.modes.format", "generator.rounds"]) {
        out.remove(k);
    }
    if out.at("generator").has("legs") {
        out.set("generator.legs", how.season_legs);
    }
    let [none, _] = given(&Json::Null);
    out.set("rules.promotion", none.clone());
    for (i, v) in file.get("variants").arr().iter().enumerate() {
        // a year with other numbers going up and down
        if let Some(y) = (FIRST_YEAR..FIRST_YEAR + 12).find(|y| Season { year: *y, ..Season::default() }.holds(v)).filter(|_| v.at("rules").has("promotion")) {
            let own = given(in_year(file, y).at("rules.promotion"));
            [0, last].into_iter().zip(own).for_each(|(k, places)| put_by_year(&mut out, &format!("variants.{i}"), k, "places", places));
        }
        for k in COUNTS.into_iter().chain(["rules.legs", "rules.promotion", "rules.bits"]) {
            out.remove(&format!("variants.{i}.{k}"));
        }
    }
    if out.at("constructor.stages").int().is_some() {
        out.set("constructor.stages", how.sizes.len() as i64);
    }

    let mut before = 0;
    let stages: Vec<Json> = how.sizes.iter().enumerate().map(|(k, n)| {
        let label = if k == 0 { 1099 } else if k == last { 1100 } else { 1140 + k as i64 };
        let gives = if k == 0 { &bands[0] } else if k == last { &bands[1] } else { &none };
        let mut stage = object([("type", "league".into()), ("stage", (k as i64).into()), ("phase", 1i64.into()), ("label", label.into()),
            ("sides", (before + 1..=before + n).map(|p| Json::from(format!("table:{p}"))).collect::<Vec<_>>().into()), ("legs", how.legs.into())]);
        if let Some(carry) = how.carry {
            stage.set("carry", carry);
        }
        stage.set("decides", "places");
        stage.set("places", gives.clone());
        before += n;
        stage
    }).collect();
    out.set("stages", stages);

    // the calendar of now first: its days are the ones of the file when no season has the file's own
    let season = how.season_rounds() as usize;
    let of_group = |rounds: &[Round], k: usize| to_json(&rounds[season..season + rounds_for(how.sizes[k], how.legs) as usize]);
    let mut calendars = places(file, "calendar", year);
    calendars.sort_by_key(|x| (x.1 - year).abs());
    if !calendars.iter().any(|x| x.0 == "calendar") {
        calendars.push(("calendar".to_string(), year));
    }
    for (calendar, y) in calendars {
        let rounds = match days(file, nation, y, season + how.group_rounds() as usize, lang) {
            Err(_) if y < FIRST_YEAR => continue, // a season of before the game
            made => made?,
        };
        for k in ["christmas", "after_christmas", "segments", "by_legs", "by_stage"] {
            out.remove(&format!("{calendar}.{k}"));
        }
        out.set(&format!("{calendar}.rounds"), to_json(&rounds[..season]));
        for k in 0..how.sizes.len() {
            match calendar.strip_suffix(".calendar") {
                Some(change) => put_by_year(&mut out, change, k, "rounds", of_group(&rounds, k)),
                None => _ = out.set(&format!("stages.{k}.rounds"), of_group(&rounds, k)),
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub::validate::Level;
    use crate::model::project::Project;
    use crate::model::stages::blocks;

    fn nation(p: &Project, file: &Json) -> Json {
        p.file(&format!("nation:{}", file.at("identity.nation").str().unwrap())).cloned().unwrap()
    }

    /// The usual two groups in every league of the library that has only its table: nothing is wrong in the files after it,
    /// and the seasons end before the nation's.
    #[test]
    fn every_league_of_the_library() {
        let p = Project::new();
        let mut split_ = Vec::new();
        for (key, file) in p.files().filter(|x| x.1.at("class.type").str() == Some("league")) {
            let Ok(mut how) = Split::propose(file, &nation(&p, file), 2001, Lang::En) else { continue };
            for (groups, carry, legs) in [(2, Some("half"), how.legs), (3, None, 1)] {
                (how.sizes, how.carry, how.legs) = (share(how.sizes.iter().sum(), groups), carry, legs);
                let new = match split(file, &nation(&p, file), &how, 2001, Lang::En) {
                    Ok(new) => new,
                    Err(e) => panic!("{key} {how:?}: {e}"),
                };
                let mut p = Project::new();
                p.change(vec![(key.clone(), Some(new.clone()))], None, "");
                let found: Vec<_> = p.findings(Lang::En).into_iter().filter(|f| f.level == Level::Error || f.path.starts_with("stages")).collect();
                let said: Vec<_> = found.iter().map(|f| format!("{} {} {}", f.file, f.path, f.message)).collect();
                assert!(found.is_empty(), "{key} {how:?}: {said:#?}");
                assert_eq!((p.file(key).unwrap().get("engine").str(), blocks(&new).len()), (Some("data"), groups), "{key}");
            }
            split_.push(key.as_str());
        }
        assert!(split_.len() > 20 && ["eng_prm", "bel_first", "kor_league", "ger_first", "den_prm"].iter().all(|k| split_.contains(k)), "{split_:?}");
    }

    #[test]
    fn a_split_table() {
        assert_eq!((share(12, 2), share(18, 2), share(14, 2), share(11, 2), share(20, 3), share(8, 4)), (vec![6, 6], vec![10, 8], vec![8, 6], vec![6, 5], vec![6, 8, 6], vec![2, 2, 2, 2]));
        let p = Project::new();
        let file = p.file("eng_prm").unwrap();
        let mut how = Split::propose(file, &nation(&p, file), 2001, Lang::En).unwrap();
        assert_eq!((how.season_legs, how.legs, how.season_rounds(), how.group_rounds()), (1, 2, 19, 18), "two legs and the groups do not fit in a year");
        let new = split(file, &nation(&p, file), &how, 2001, Lang::En).unwrap();
        assert_eq!((new.at("calendar.rounds").arr().len(), new.at("stages.0.rounds").arr().len(), new.at("rules.legs").int()), (19, 18, Some(1)));
        assert_eq!((new.at("stages.1.sides.0").str(), new.at("stages.1.places.relegated").int(), new.at("rules.promotion.relegated").int()), (Some("table:11"), Some(3), Some(0)));
        assert_eq!((new.at("rules.bits").int().map(|n| n & 1), new.at("stages.0.phase"), new.at("stages.1.phase").int()), (Some(0), new.at("stages.0.phase"), Some(1)));
        let drawn = crate::model::bracket::bracket(&new, &|id| id.to_uppercase(), Lang::Pt);
        assert!(drawn.end.contains(&"3 caem  →  ENG_FIRST".to_string()) && drawn.items[2].lines.iter().any(|l| l.text == "3 caem"));
        // the days made again for the regular season stay before those of the groups
        let (_, rounds, _) = crate::model::dates::table_dates(&new, &nation(&p, file), 2001, Lang::En).unwrap();
        let first = crate::model::dates::day_of(new.at("stages.0.rounds.0"), 2001).unwrap();
        assert!(rounds.len() == 19 && rounds.iter().all(|r| r.day < first));
        // the groups taken out one by one: who goes down, and the champion, are the table's again
        let one = crate::model::stages::remove(&new, 1, Lang::En).unwrap();
        assert_eq!((one.at("rules.promotion.relegated").int(), one.at("rules.bits").int().map(|n| n & 1)), (Some(3), Some(0)));
        let none = crate::model::stages::remove(&one, 0, Lang::En).unwrap();
        assert_eq!((none.at("rules.promotion"), none.at("rules.bits")), (file.at("rules.promotion"), file.at("rules.bits")));
        // what cannot be said is not made
        how.sizes = vec![10, 11];
        assert!(split(file, &nation(&p, file), &how, 2001, Lang::Pt).unwrap_err().contains("21 clubes"));
        how.sizes = vec![18, 2];
        assert!(split(file, &nation(&p, file), &how, 2001, Lang::Pt).unwrap_err().contains("grupo 2"));
        assert!(Split::propose(&new, &Json::Null, 2001, Lang::Pt).unwrap_err().contains("já tem fases"));
        assert!(Split::propose(p.file("ire_prm").unwrap(), &Json::Null, 2001, Lang::En).is_err() && Split::propose(p.file("eng_fa_cup").unwrap(), &Json::Null, 2001, Lang::En).is_err());
        // eighteen clubs from 2002 on, whatever the season that is seen; and a number no table has
        assert!([2001, 2004].iter().all(|y| Split::propose(p.file("fra_first").unwrap(), &Json::Null, *y, Lang::En).is_err()));
        let mut huge = file.clone();
        huge.set("table.clubs", i64::MAX);
        assert!(Split::propose(&huge, &nation(&p, file), 2001, Lang::En).is_err());
        // a calendar of its own in 2002 has its own days for the groups
        let file = p.file("kor_league").unwrap();
        let new = split(file, &nation(&p, file), &Split::propose(file, &nation(&p, file), 2001, Lang::En).unwrap(), 2001, Lang::En).unwrap();
        let day = |y: i32| in_year(&new, y).at("stages.1.rounds.0.date").text();
        assert!(day(2001) != day(2002) && in_year(&new, 2002).at("stages.1.sides.0").str() == Some("table:7"));
    }
}