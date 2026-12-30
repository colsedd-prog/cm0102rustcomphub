//! The calendar generator (docs/COMPETITION_FILES.md, section 4.1): the rounds of a league and of a cup
//! from the dates a competition states, the rounds written in a file read for a season, and the conflicts between
//! competitions.
//!
//! A written round is a day and month, the years after the season's and a weekday. Every season the engine moves the
//! date to the nearest such weekday (rust/src/date.rs), so one list serves every season; `Day` does the same.

use crate::json::{object, Json};
use crate::lang::{pick, Lang};
use crate::library::LIBRARY;
use crate::pairs::Table;
use crate::rounds::{self, day_month, day_of, leap, time, weekday, LEAGUE_RECORD, TIMES};
use crate::rules::of_nations;
use crate::season::{self, Season};
use core::ops::{Range, RangeInclusive};

pub use crate::rounds::{Day, WEEKDAYS};

const SUNDAY: u8 = 6;

/// What a file that says nothing gets: the weekdays, the midweek days, the days of rest and the days from a draw to
/// its matches (the original cups' most frequent).
const DEFAULT_WEEKDAYS: [u8; 2] = [5, SUNDAY];
const DEFAULT_MIDWEEK: [u8; 2] = [2, 1];
const DEFAULT_REST: i32 = 2;
const DEFAULT_DRAW_DAYS: i32 = 6;
const DEFAULT_LEGS: i64 = 2;

/// The members of the blocks a request is read from.
const BLOCKS: [(&str, &[&str]); 3] = [
    ("dates", &["setup", "start", "end", "close", "year"]),
    ("generator", &["weekdays", "midweek", "min_rest_days", "breaks", "legs", "rounds", "slot", "midweek_slot", "tv", "draw_days"]),
    ("conflicts", &["national_team_dates", "banned_dates"]),
];

/// The confederations and their continents.
const CONFEDERATIONS: [(&str, &str); 6] =
    [("uefa", "europe"), ("conmebol", "south_america"), ("concacaf", "north_america"), ("caf", "africa"), ("afc", "asia"), ("ofc", "oceania")];

/// A national-team date of a continent: weekday, day, month and year of the World Cup's cycle (0 = the World Cup's).
type NationalDate = (u8, i32, i32, i32);

/// The original's national-team dates (`INTERNATIONAL_DATES` of rust/src/motor/comp/friendly.rs).
const NATIONAL_TEAM_DATES: [(&str, &[NationalDate]); 6] = [
    ("africa", &[(5, 10, 10, 0), (2, 18, 11, 0), (6, 15, 12, 0), (6, 12, 1, 1), (6, 24, 2, 1), (2, 24, 3, 1),
        (2, 28, 4, 1), (2, 9, 6, 1), (6, 24, 7, 1), (2, 18, 8, 1), (5, 9, 10, 1), (5, 1, 6, 2), (5, 15, 6, 2),
        (6, 1, 10, 2), (6, 10, 11, 2), (6, 12, 1, 3), (6, 24, 2, 3), (5, 5, 4, 3), (6, 27, 4, 3), (5, 7, 6, 3),
        (6, 24, 7, 3), (6, 17, 8, 3), (6, 28, 9, 3), (5, 20, 10, 3)]),
    ("south_america", &[(2, 16, 8, 0), (2, 6, 9, 0), (2, 7, 10, 0), (2, 15, 11, 0), (2, 29, 3, 1), (2, 26, 4, 1),
        (2, 16, 8, 1), (2, 6, 9, 1), (2, 7, 10, 1), (2, 26, 4, 2), (6, 26, 7, 2), (2, 6, 9, 2), (5, 7, 10, 2),
        (2, 15, 11, 2), (2, 26, 4, 3), (6, 4, 6, 3), (6, 26, 7, 3), (2, 16, 8, 3), (2, 6, 9, 3), (2, 7, 10, 3),
        (2, 15, 11, 3)]),
    ("oceania", &[(5, 10, 10, 0), (2, 18, 11, 0), (6, 15, 12, 0), (6, 10, 1, 1), (2, 24, 3, 1), (6, 25, 7, 1),
        (1, 7, 9, 1), (5, 9, 10, 1), (2, 17, 11, 1), (6, 10, 12, 2), (6, 1, 2, 3), (5, 10, 4, 3), (5, 15, 4, 3),
        (5, 10, 7, 3), (5, 17, 9, 3), (5, 29, 10, 3), (5, 29, 11, 3)]),
    ("europe", &[(5, 24, 3, 0), (2, 25, 4, 0), (5, 2, 9, 0), (5, 7, 10, 0), (2, 15, 11, 0), (5, 24, 3, 1),
        (2, 25, 4, 1), (2, 6, 6, 1), (5, 2, 9, 1), (2, 6, 9, 1), (2, 15, 11, 1), (5, 24, 3, 2), (2, 25, 4, 2),
        (5, 7, 10, 2), (2, 15, 11, 2), (5, 24, 3, 3), (2, 25, 4, 3), (2, 6, 6, 3), (5, 2, 9, 3), (2, 6, 9, 3),
        (5, 7, 10, 3), (2, 15, 11, 3)]),
    ("north_america", &[(5, 25, 8, 0), (2, 18, 11, 0), (6, 15, 12, 0), (6, 10, 1, 1), (6, 23, 2, 1), (2, 24, 3, 1),
        (2, 28, 4, 1), (1, 7, 9, 1), (5, 9, 10, 1), (5, 25, 7, 2), (5, 25, 8, 2), (6, 17, 11, 2), (6, 26, 1, 3),
        (6, 23, 2, 3), (6, 2, 3, 3), (5, 15, 3, 3), (6, 20, 4, 3), (6, 29, 6, 3), (2, 9, 9, 3), (2, 1, 10, 3),
        (6, 16, 11, 3)]),
    ("asia", &[(2, 9, 6, 1), (1, 7, 9, 1), (2, 4, 6, 3), (5, 13, 9, 3)]),
];

/// A text in the language, with the same names filled in.
macro_rules! say {
    ($lang:expr, $en:literal, $pt:literal) => {
        match $lang {
            Lang::En => format!($en),
            Lang::Pt => format!($pt),
        }
    };
}

/// A round of a league's calendar in one season.
#[derive(Clone, Debug, PartialEq)]
pub struct Round {
    /// The day it is played on in the season.
    pub day: Day,
    /// Day and month as the file writes them, before the move to the weekday.
    pub date: (i32, i32),
    /// The years after the season's.
    pub year: i32,
    /// 0 = Monday; `None` for a date that does not move.
    pub weekday: Option<u8>,
    /// The place in `TIMES`.
    pub slot: u8,
    pub tv: Vec<Tv>,
}

/// A match of a round moved for television (the game draws one, by the reputation of the clubs) to the nearest `weekday`.
/// The files' `matches` is not how many: the game keeps it, 0 to 4, as the kind of broadcast, and pays the clubs by it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tv {
    pub weekday: Option<u8>,
    pub slot: u8,
    pub matches: i64,
}

/// What to do with a round on a date the competition does not play on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Policy {
    Keep,
    /// The next free day of any weekday.
    NextFreeDay,
    /// The next free day of the competition's weekdays, midweek ones included.
    Postpone,
}

/// What a season's calendar is made from.
#[derive(Clone, Debug)]
pub struct Request {
    /// The season's year: the one the rounds with `"year": 0` fall in.
    pub year: i32,
    /// The day after the end of the nation's last season, for the dates after a 29 February (`written`).
    pub first: Day,
    /// When the competition is built and closed; `None` = with the nation's season.
    pub setup: Option<Day>,
    pub close: Option<Day>,
    /// The first and the last day a match may be on, and whether the file states both (the nation's season otherwise).
    pub start: Day,
    pub end: Day,
    pub dated: bool,
    /// The rounds of a league or of a group stage (0 = the file does not say).
    pub rounds: usize,
    /// The weekdays it plays on, the preferred first, and the ones it uses only when those are not enough.
    pub weekdays: Vec<u8>,
    pub midweek: Vec<u8>,
    /// The days without a match between two rounds.
    pub rest: i32,
    /// The slot of the rounds on `weekdays` and of the others; `None` = afternoon on Saturdays and Sundays, evening on
    /// the other days.
    pub slot: Option<u8>,
    pub midweek_slot: Option<u8>,
    /// The television matches of each round on `weekdays`.
    pub tv: Vec<Tv>,
    /// The days from a cup's draw to its matches.
    pub draw_days: i32,
    /// The first and last days of the breaks, of the nation's banned dates and of the national teams' (the day before
    /// to the day after each match).
    pub breaks: Vec<(Day, Day)>,
    pub banned: Vec<(Day, Day)>,
    pub national: Vec<(Day, Day)>,
    pub on_banned: Policy,
    pub on_national: Policy,
    /// The days of the other competitions of the same clubs.
    pub taken: Vec<Day>,
    pub lang: Lang,
}

/// The place of a weekday or of a time of day in its list, `None` for none.
fn index(n: Result<i32, String>) -> Option<u8> {
    u8::try_from(n.ok()?).ok()
}

/// Day and month of a "DD/MM" that some year has.
fn real_date(v: &Json) -> Option<(i32, i32)> {
    day_month(v).filter(|&(d, m)| Day::new(d, m, 2000).date().1 == m)
}

/// A round of a file in the season of `year`; `None` when the engine refuses it.
fn round_of(r: &rounds::Round, year: i32) -> Option<Round> {
    rounds::write_league(r, year, &mut [0; LEAGUE_RECORD]).ok()?;
    let v = r.json;
    let tv = r.slots.iter().map(|t| {
        Some(Tv { weekday: index(weekday(t.get("weekday"))), slot: index(time(t.get("slot")))?, matches: t.get("matches").int()? })
    });
    let day = r.day(year).ok()?;
    // (one that goes by Easter is written as the day it has in this season)
    let fixed = day_month(v.get("date")).filter(|_| r.moved.is_none());
    Some(Round {
        day,
        date: fixed.unwrap_or((day.date().0, day.date().1)),
        year: if fixed.is_some() { v.get("year").int().unwrap_or(0) as i32 } else { day.year() - year },
        weekday: fixed.map_or(Some(day.weekday()), |_| index(weekday(v.get("weekday")))),
        slot: index(time(v.get("slot")))?,
        tv: tv.collect::<Option<_>>()?,
    })
}

/// The rounds of a calendar in a season, as the engine reads it: none where it has none, and an error where a part of it
/// cannot be read (the engine then keeps the code's calendar).
fn read_calendar(calendar: &Json, season: &Season, lang: Lang) -> Result<Vec<Round>, String> {
    if !matches!(calendar, Json::Null | Json::Obj(_)) {
        return Err(wrong(lang, "calendar", calendar, "an object", "um objeto"));
    }
    items(lang, "calendar.rounds", calendar.get("rounds"))?;
    let year = season.year;
    let rounds = rounds::calendar(calendar, season).map_err(|_| say!(lang,
        "calendar: its year-end block (christmas) or its parts (segments) have no rounds for the season of {year}; with \"calendar\": {{}} the generator makes them all",
        "calendar: o bloco de fim de ano (christmas) ou os trechos (segments) não têm rodadas para a temporada de {year}; com \"calendar\": {{}} o gerador faz todas"))?;
    rounds.unwrap_or_default().iter().enumerate().map(|(i, r)| {
        let n = i + 1;
        round_of(r, year).ok_or_else(|| wrong(lang, &say!(lang, "calendar: round {n}", "calendar: rodada {n}"), r.json,
            "a round the game reads: date (DD/MM), year (-1 to 5), weekday (mon to sun), slot (morning, afternoon or evening), tv (up to 8, each with a slot and matches from 0 to 4)",
            "uma rodada que o jogo lê: date (DD/MM), year (-1 a 5), weekday (mon a sun), slot (morning, afternoon ou evening), tv (até 8, cada um com slot e matches de 0 a 4)"))
    }).collect()
}

/// The rounds of a calendar in a season; none when a part of it cannot be read.
fn rounds_in(calendar: &Json, season: &Season) -> Vec<Round> {
    read_calendar(calendar, season, Lang::En).unwrap_or_default()
}

/// The rounds of a calendar in the season of `year`. Not of one with `by_legs`, whose rounds are chosen by the legs of the
/// league: `league_rounds`.
pub fn rounds_of(calendar: &Json, year: i32) -> Vec<Round> {
    rounds_in(calendar, &Season { year, ..Season::default() })
}

/// The rounds of a league's file in the season of `year`, by its variants, its legs and its clubs.
pub fn league_rounds(file: &Json, year: i32) -> Vec<Round> {
    rounds_in(in_season(file, year).get("calendar"), &Season::of(file, year))
}

fn date_json(date: (i32, i32), year: i32, weekday: Option<u8>) -> Json {
    let weekday = weekday.map_or(Json::Null, |w| WEEKDAYS[w as usize % 7].into());
    object([("date", format!("{:02}/{:02}", date.0, date.1).into()), ("year", (year as i64).into()), ("weekday", weekday)])
}

/// The rounds as `calendar.rounds` writes them.
pub fn to_json(rounds: &[Round]) -> Json {
    let slot = |s: u8| Json::from(TIMES[s.min(2) as usize]);
    rounds.iter().map(|r| {
        let tv: Vec<Json> = r.tv.iter().map(|t| {
            let weekday = t.weekday.map_or(Json::Null, |w| WEEKDAYS[w as usize % 7].into());
            object([("weekday", weekday), ("slot", slot(t.slot)), ("matches", t.matches.into())])
        }).collect();
        let mut v = date_json(r.date, r.year, r.weekday);
        v.set("slot", slot(r.slot));
        v.set("tv", tv);
        v
    }).collect::<Vec<_>>().into()
}

/// How a day is written in the lists of the season of `year`, which has the days from `first` on: day and month, and the
/// years after the season's. After a 29 February of the season the date is written a day later, the one of a common
/// year, and the weekday brings it back. So two dates of the season's lists keep their order and the days between them in
/// every other season, or have 7 more with a 29 February between them.
fn written(day: Day, first: Day, year: i32) -> ((i32, i32), i32) {
    let leaps = (first.year()..=day.year()).filter(|&y| leap(y)).map(|y| Day::new(29, 2, y));
    let (d, m, y) = day.plus(leaps.filter(|&l| first <= l && l <= day).count() as i32).date();
    ((d, m), y - year)
}

fn within(spans: &[(Day, Day)], day: Day) -> bool {
    spans.iter().any(|&(from, to)| from <= day && day <= to)
}

/// The first and last days, in the year, of a `{"from", "to"}` (`to` is the first such date after `from`, so a winter
/// break goes over the new year) or of a `{"date"}`, moved to its `weekday` when it has one, with `around` days on each
/// side.
fn span(v: &Json, year: i32, around: i32) -> Option<(Day, Day)> {
    let (d, m) = real_date(v.get(if v.has("from") { "from" } else { "date" }))?;
    let day = Day::new(d, m, year);
    if v.has("from") {
        return Some((day, day.next(real_date(v.get("to"))?)));
    }
    let day = u8::try_from(weekday(v.get("weekday")).ok()?).map_or(day, |w| day.nearest(w));
    Some((day.plus(-around), day.plus(around)))
}

/// The year of the World Cup's cycle (0 = the World Cup's).
fn cycle_year(year: i32) -> i32 {
    (year - 2).rem_euclid(4)
}

/// That a value, or the beginning of a long one, is not what its place takes.
fn wrong(lang: Lang, path: &str, v: &Json, en: &str, pt: &str) -> String {
    let text = v.text().split_whitespace().collect::<Vec<_>>().join(" ");
    let mut v: String = text.chars().take(120).collect();
    if v.len() < text.len() {
        v += "...";
    }
    say!(lang, "{path}: {v} is not {en}", "{path}: {v} não é {pt}")
}

/// The items of a list that may be absent.
fn items<'j>(lang: Lang, path: &str, v: &'j Json) -> Result<&'j [Json], String> {
    match v {
        Json::Null => Ok(&[]),
        Json::Arr(a) => Ok(a),
        _ => Err(wrong(lang, path, v, "a list", "uma lista")),
    }
}

/// An integer in the range.
fn number(lang: Lang, path: &str, v: &Json, range: RangeInclusive<i64>) -> Result<i32, String> {
    v.int().filter(|n| range.contains(n)).map(|n| n as i32).ok_or_else(|| {
        let (a, b) = (range.start(), range.end());
        wrong(lang, path, v, &format!("a number from {a} to {b}"), &format!("um número de {a} a {b}"))
    })
}

/// The value at a path of the first of the files that has one there: a stage, then its competition.
fn first_of<'j>(from: &[&'j Json], path: &str) -> &'j Json {
    from.iter().map(|f| f.at(path)).find(|v| !v.is_null()).unwrap_or(&Json::Null)
}

/// The files the legs and the rounds of a `generator` are read from: a league's are of its table, not of its stages.
fn counted_by<'a, 'j>(from: &'a [&'j Json]) -> &'a [&'j Json] {
    if from.last().is_some_and(|f| is_league(f)) { &from[..1] } else { from }
}

/// How many rounds a competition's table, or a stage (before its competition in `from`), has by its file (0 = it does not
/// say): the number itself, or what the matches of its clubs take, all together or in groups that play inside, against
/// another, against all the others or as many times as a table says.
fn rounds_needed(from: &[&Json], lang: Lang) -> Result<i64, String> {
    let (stage, file) = (from.first().filter(|_| from.len() > 1), from.last().map_or(&Json::Null, |f| f));
    // 0 = not said
    let mut legs = 0;
    for (path, least, v) in [("legs", 0, first_of(from, "legs")), ("generator.legs", 1, first_of(counted_by(from), "generator.legs")),
        ("rules.legs", 0, first_of(from, "rules.legs"))] {
        let said = if v.is_null() { 0 } else { number(lang, path, v, least..=8)? as i64 };
        legs = if legs == 0 { said } else { legs };
    }
    let legs = if legs == 0 { DEFAULT_LEGS } else { legs };

    let count = |v: &Json| v.int().or_else(|| v.str()?.parse().ok()).filter(|n| (1..=366).contains(n));
    // of a list, or of the one there is
    let counts = |v: &Json| match v {
        Json::Arr(list) => list.iter().filter_map(count).collect::<Vec<i64>>(),
        v => count(v).into_iter().collect(),
    };
    let table = count(file.at("table.clubs"));
    // the table's clubs are all of the competition's or each group's
    let each = !file.at("table.clubs_per").is_null();
    let (rules, groups) = stage.map_or((file.get("rules"), file.get("groups")), |s| (*s, *s));
    let many = count(groups.get("count")).unwrap_or(1);
    let sizes: Vec<i64> = match (&counts(groups.get(if stage.is_some() { "size" } else { "sizes" }))[..], stage) {
        ([one], _) => vec![*one; many as usize],
        (said @ [_, ..], _) => said.to_vec(),
        // as equal as they can be
        (_, None) => {
            let clubs = table.unwrap_or(0);
            (0..many).map(|i| if each { clubs } else { (clubs + i) / many }).collect()
        }
        // the sides of each group, and one more from each pot
        (_, Some(s)) if !s.get("groups").arr().is_empty() => {
            s.get("groups").arr().iter().map(|g| (g.arr().len() + s.get("pots").arr().len()) as i64).collect()
        }
        (_, Some(s)) => {
            // or the sides named one by one (of a group, where each has its list), or all the division
            let sides = s.at("sides.0").arr().first().map_or(s.get("sides"), |_| s.at("sides.0")).arr();
            let named = Some(sides.len() as i64).filter(|n| *n > 1 && sides.iter().all(|side| side.str().is_some()));
            let parent = table.filter(|_| s.get("clubs").str() == Some("parent") || s.get("sides").has("division") && !s.get("sides").has("section"));
            count(s.get("clubs")).or(parent).or(named).into_iter().collect()
        }
    };
    let matrix = |v: &Json| v.arr().iter().map(|row| counts(row).iter().sum::<i64>()).max();
    let opponents = stage.map_or(file.at("table.opponents"), |s| s.get("opponents"));
    if !opponents.is_null() {
        let (clubs, games) = (sizes.first().copied().unwrap_or(0) as usize, count(rules.get("games_per_club")));
        return match (Table::read(opponents, clubs, games.map(|n| n as usize)), games) {
            (Ok(table), _) => Ok(table.games() as i64),
            (_, Some(n)) if clubs == 0 => Ok(n), // the file does not say how many come
            (Err((en, pt)), _) => Err(format!("opponents: {}", pick(lang, en, pt))),
        };
    }
    // the matches of a club are the rounds when none is out of one
    let even = sizes.iter().all(|n| n % 2 == 0);
    let said = count(rules.get("round_count")).or(count(rules.get("games_per_club")).filter(|_| even));
    if let Some(n) = said.or(matrix(groups.get("play"))) {
        return Ok(n);
    }
    let clubs: i64 = sizes.iter().sum();
    if let Some(said) = table.filter(|&n| stage.is_none() && !each && n != clubs) {
        return Err(say!(lang, "groups.sizes: the groups have {clubs} clubs, and table.clubs says {said}",
            "groups.sizes: os grupos têm {clubs} clubes, e table.clubs diz {said}"));
    }

    let play = groups.get("play").str().unwrap_or("");
    let plays = |k: &str, clz: &str| (stage.is_none() && groups.get(k).int() == Some(1)) || play.contains(k) || play.contains(clz);
    let (cross, others) = (plays("cross", "cruzamento"), plays("others", "outros"));
    let own = counts(groups.get("legs"));
    // every club against each other once a leg, one of them out of each round when they are odd
    let inside = sizes.iter().enumerate().map(|(i, &n)| if n < 2 { 0 } else { (n - 1 + n % 2) * own.get(i).or(own.first()).unwrap_or(&legs) }).max().unwrap_or(0);
    let inside = if plays("within", "dentro") || !(cross || others) { inside } else { 0 };
    let (most, least) = (sizes.iter().max().unwrap_or(&0), sizes.iter().min().unwrap_or(&0));
    // against every club of the other groups: as many rounds as a club of the smallest has matches, or one more when the
    // clubs are odd and the matches do not fit in them
    let (pairs, half) = ((clubs * clubs - sizes.iter().map(|n| n * n).sum::<i64>()) / 2, (clubs / 2).max(1));
    let outside = (clubs - least).max((pairs + half - 1) / half);
    let of_groups = match matrix(groups.get("against")) {
        Some(n) => n * legs,
        None => inside + if cross { most * legs } else { 0 } + if others { outside * legs } else { 0 },
    };
    // the derbies are a round more in each leg, and the only one of a table whose groups are stages
    Ok(match stage.is_none() && !groups.get("derbies").arr().is_empty() {
        true if matches!(file.at("table.screen").str(), Some("fases" | "stages")) => legs,
        true => of_groups + legs,
        false => of_groups,
    })
}

/// How many rounds the original's file has written for the same table or stage, when its clubs, groups and legs count as
/// many there as here (`count`): in the game a league may be in parts, or have rounds to spare.
fn original_rounds(from: &[&Json], count: i64, year: i32) -> Option<i64> {
    let (stage, id) = (from.first().filter(|_| from.len() > 1), from.last()?.get("id").str()?);
    let was = in_season(&Json::parse(LIBRARY.iter().find(|f| f.0 == id)?.1).ok()?, year);
    let same = |s: &&Json| matches!(s.get("type").str(), Some("league" | "groups")) && stage.is_some_and(|x| ["stage", "type"].iter().all(|k| x.get(k) == s.get(k)));
    let part = was.get("stages").arr().iter().find(same);
    let written = match (stage, part) {
        (None, _) => rounds_in(was.get("calendar"), &Season::of(&was, year)).len(),
        (_, part) => ["rounds", "rounds_by_group.0", "rounds_by_group_half.0"].iter().map(|k| part.map_or(0, |s| s.at(k).arr().len())).max().unwrap_or(0),
    };
    let from: Vec<&Json> = part.into_iter().chain([&was]).collect();
    (written > 0 && rounds_needed(&from, Lang::En) == Ok(count)).then_some(written as i64)
}

impl Request {
    /// The request of a season from the blocks `dates`, `generator` and `conflicts` of `from` (a competition, or a stage and
    /// its competition) and from the nation's file (Null without one): its season, banned dates and national-team dates. What
    /// the stage's `generator` and `conflicts` do not say is the competition's. `year` is the season's.
    pub fn read(from: &[&Json], nation: &Json, year: i32, lang: Lang) -> Result<Request, String> {
        let from: Vec<Json> = from.iter().map(|f| in_season(f, year)).collect();
        let from: Vec<&Json> = from.iter().collect();
        let nation = &in_season(nation, year);
        for (name, members) in BLOCKS {
            for block in from.iter().map(|f| f.get(name)).filter(|v| !v.is_null()) {
                if !matches!(block, Json::Obj(_)) {
                    return Err(wrong(lang, name, block, "an object", "um objeto"));
                }
                if let Some((k, _)) = block.members().iter().find(|(k, _)| !members.contains(&k.as_str())) {
                    let members = members.join(", ");
                    return Err(say!(lang, "{name}.{k}: there is no such member, only {members}", "{name}.{k}: esse membro não existe, só {members}"));
                }
            }
        }
        let (dates, season) = (first_of(&from, "dates"), nation.get("season"));
        let made = |k: &str| first_of(&from, &format!("generator.{k}"));
        let date = |path: &str, v: &Json| real_date(v).ok_or_else(|| wrong(lang, path, v, "a date (DD/MM)", "uma data (DD/MM)"));
        let or = |k: &str, range: RangeInclusive<i64>, default: i32| match made(k) {
            Json::Null => Ok(default),
            v => number(lang, &format!("generator.{k}"), v, range),
        };

        let stage = from.first().filter(|_| from.len() > 1);
        // a stage with dates of its own states both
        let own = stage.is_some_and(|s| !s.get("dates").is_null());
        let bound = |k: &str| match (dates.get(k), season.get(k)) {
            (Json::Null, v) if own || v.is_null() => Err(say!(lang, "dates.{k} is missing", "falta dates.{k}")),
            (Json::Null, v) => date(&format!("season.{k}"), v),
            (v, _) => date(&format!("dates.{k}"), v),
        };
        // the nation's own dates move to their weekdays
        let moved = |k: &str, day: Day| match index(weekday(season.get(&format!("{k}_weekday")))) {
            Some(w) if dates.get(k).is_null() => day.nearest(w),
            _ => day,
        };
        let ((d, m), last) = (bound("start")?, bound("end")?);
        // the first and the last day of the nation's season, the month first
        let ends = |k: &str| day_month(season.get(k)).map(|(d, m)| (m, d));
        let ends = ends("start").zip(ends("end"));
        // the competition of a stage
        let whole = from.last().copied().filter(|f| stage.is_some() && !f.at("dates.start").is_null());
        let whole = whole.map(|f| Request::read(&[f], nation, year, lang)).transpose()?;
        let start = match (dates.get("year"), &whole) {
            // a stage's dates are the first ones from the start of its competition's (or the day before it) on
            (Json::Null, Some(whole)) => whole.start.plus(-1).next((d, m)),
            // where the season goes over the new year, a start up to the day it ends on is in the second year
            (Json::Null, None) => Day::new(d, m, year + ends.is_some_and(|(from, to)| from > to && (m, d) <= to) as i32),
            (v, _) => Day::new(d, m, year + number(lang, "dates.year", v, 0..=1)?),
        };
        let start = moved("start", start);
        let end = moved("end", start.next(last));
        // a stage is built and closed with its competition
        let close = match first_of(&from, "dates.close") {
            Json::Null => None,
            v => Some(end.next(date("dates.close", v)?)),
        };
        // the day of the draw is the one the edition starts on
        let made_on = if first_of(&from, "dates.draw").is_null() { "dates.setup" } else { "dates.draw" };
        let setup = match first_of(&from, made_on) {
            Json::Null => None,
            v => {
                let (d, m) = date(made_on, v)?;
                let day = Day::new(d, m, start.year());
                Some(if day > start { Day::new(d, m, start.year() - 1) } else { day })
            }
        };
        // no match on the day the competition is built, and a cup's first draw is of the season's year
        let start = start.max(setup.unwrap_or(Day::new(1, 1, year)).plus(1));
        let draw_days = or("draw_days", 1..=60, DEFAULT_DRAW_DAYS)?;
        let first = match (ends, whole) {
            (Some((from, to)), _) => Day::new(to.1 + 1, to.0, if from > to { year } else { year - 1 }),
            // without a nation, the competition's own first draw
            (None, Some(whole)) => whole.first,
            (None, None) => setup.unwrap_or(start.plus(-draw_days)).min(Day::new(31, 12, year)),
        };

        // a date or a period of every year, or of one of the World Cup's cycle, in the years around the season
        let every_year = |path: &str, v: &Json, around: i32| -> Result<Vec<(Day, Day)>, String> {
            let cycle = match v.get("cycle_year") {
                Json::Null => None,
                c => Some(number(lang, &format!("{path}.cycle_year"), c, 0..=3)?),
            };
            let mut out = Vec::new();
            for y in start.year() - 1..=end.year() + 1 {
                let span = span(v, y, around).ok_or_else(|| {
                    wrong(lang, path, v, "a date or a period ({\"date\"} or {\"from\", \"to\"}, DD/MM)",
                        "uma data ou um período ({\"date\"} ou {\"from\", \"to\"}, DD/MM)")
                })?;
                out.extend(cycle.is_none_or(|c| c == cycle_year(y)).then_some(span));
            }
            Ok(out)
        };
        let of_nation = |k: &str, around: i32| -> Result<Vec<(Day, Day)>, String> {
            let mut out = Vec::new();
            for (i, v) in items(lang, k, nation.get(k))?.iter().enumerate() {
                out.extend(every_year(&format!("{k}.{i}"), v, around)?);
            }
            Ok(out)
        };
        let policy = |k: &str| {
            let v = first_of(&from, &format!("conflicts.{k}"));
            match (v, v.str()) {
                (Json::Null, _) | (_, Some("keep")) => Ok(Policy::Keep),
                (_, Some("next_free_day")) => Ok(Policy::NextFreeDay),
                (_, Some("postpone")) => Ok(Policy::Postpone),
                _ => Err(wrong(lang, &format!("conflicts.{k}"), v, "keep, next_free_day or postpone", "keep, next_free_day ou postpone")),
            }
        };
        let (on_banned, on_national) = (policy("banned_dates")?, policy("national_team_dates")?);
        let given = items(lang, "generator.breaks", made("breaks"))?;
        let fifa_dates = |v: &Json| v.str() == Some("fifa_dates");
        let national = if !nation.get("national_team_dates").is_null() {
            of_nation("national_team_dates", 1)?
        } else {
            let confederation = first_of(&from, "identity.confederation").str();
            let continent = nation.at("identity.continent").str().or(CONFEDERATIONS.iter().find(|c| Some(c.0) == confederation).map(|c| c.1));
            let table = NATIONAL_TEAM_DATES.iter().find(|t| Some(t.0) == continent);
            if table.is_none() && (on_national != Policy::Keep || given.iter().any(fifa_dates)) {
                let [continents, confederations] = [NATIONAL_TEAM_DATES.map(|t| t.0), CONFEDERATIONS.map(|c| c.0)].map(|l| l.join(", "));
                return Err(say!(lang, "national_team_dates: fifa_dates and conflicts.national_team_dates need them, and nothing says which they are: \
                     the nation's file, by the list ([] = none) or by its identity.continent ({continents}), or a continental competition, by its \
                     identity.confederation ({confederations})",
                    "national_team_dates: fifa_dates e conflicts.national_team_dates precisam delas, e nada diz quais são: \
                     o arquivo da nação, pela lista ([] = nenhuma) ou pelo identity.continent ({continents}), ou uma competição continental, pela \
                     identity.confederation ({confederations})"));
            }
            (start.year() - 1..=end.year() + 1).flat_map(|y| {
                table.into_iter().flat_map(|t| t.1).filter(move |t| t.3 == cycle_year(y)).map(move |&(w, d, m, _)| {
                    let day = Day::new(d, m, y).nearest(w);
                    (day.plus(-1), day.plus(1))
                })
            }).collect()
        };
        let mut banned = of_nation("banned_dates", 0)?;
        if nation.at("calendar_roles.no_sunday").bool() == Some(true) {
            let sunday = start.nearest(SUNDAY);
            banned.extend((0..=(close.unwrap_or(end) - sunday) / 7).map(|w| (sunday.plus(7 * w), sunday.plus(7 * w))));
        }
        let mut breaks = Vec::new();
        for (i, v) in given.iter().enumerate() {
            breaks.extend(if fifa_dates(v) { national.clone() } else { every_year(&format!("generator.breaks.{i}"), v, 0)? });
        }

        let weekdays = |k: &str, default: &[u8]| {
            let (path, v) = (format!("generator.{k}"), made(k));
            let days: Option<Vec<u8>> = items(lang, &path, v)?.iter().map(|w| index(weekday(w))).collect();
            let days = days.ok_or_else(|| wrong(lang, &path, v, "a list of weekdays (mon to sun)", "uma lista de dias da semana (mon a sun)"))?;
            Ok::<Vec<u8>, String>(if v.is_null() { default.to_vec() } else { days })
        };
        let slot = |k: &str| match made(k) {
            Json::Null => Ok(None),
            v => index(time(v)).map(Some).ok_or_else(|| {
                wrong(lang, &format!("generator.{k}"), v, "a slot (morning, afternoon or evening)", "um turno (morning, afternoon ou evening)")
            }),
        };
        items(lang, "generator.tv", made("tv"))?;
        // what the engine takes in a round
        let round = object([("date", "01/01".into()), ("slot", 0i64.into()), ("tv", made("tv").clone())]);
        let tv = rounds_of(&object([("rounds", vec![round].into())]), year).pop().map(|r| r.tv).ok_or_else(|| {
            wrong(lang, "generator.tv", made("tv"), "a list of up to 8 television days (weekday, slot, matches from 0 to 4)",
                "uma lista de até 8 dias de TV (weekday, slot, matches de 0 a 4)")
        })?;
        let rounds = match first_of(counted_by(&from), "generator.rounds") {
            Json::Null => {
                let count = rounds_needed(&from, lang)?;
                original_rounds(&from, count, year).unwrap_or(count) as usize
            }
            v => number(lang, "generator.rounds", v, 1..=366)? as usize,
        };
        Ok(Request {
            year,
            first,
            setup,
            close,
            start,
            end,
            dated: !dates.get("start").is_null() && !dates.get("end").is_null(),
            rounds,
            weekdays: weekdays("weekdays", &DEFAULT_WEEKDAYS)?,
            midweek: weekdays("midweek", &DEFAULT_MIDWEEK)?,
            rest: or("min_rest_days", 0..=14, DEFAULT_REST)?,
            slot: slot("slot")?,
            midweek_slot: slot("midweek_slot")?,
            tv,
            draw_days,
            breaks,
            banned,
            national,
            on_banned,
            on_national,
            taken: Vec::new(),
            lang,
        })
    }

    /// Whether no match may be on the day: a break, a banned date, a national-team date the competition does not keep,
    /// or a day too near another competition's.
    fn closed(&self, day: Day) -> bool {
        within(&self.breaks, day)
            || within(&self.banned, day)
            || (self.on_national != Policy::Keep && within(&self.national, day))
            || self.taken.iter().any(|&t| (t - day).abs() <= self.rest)
    }

    fn free(&self, day: Day) -> bool {
        self.start <= day && day <= self.end && !self.closed(day)
    }

    /// Whether a match of the round `i` of `days` may be shown on the day: its own, or one that is free and has the rest from
    /// the other rounds.
    fn shown(&self, days: &[Day], i: usize, on: Day) -> bool {
        on == days[i] || (self.free(on) && days.iter().enumerate().all(|(j, &d)| j == i || (d - on).abs() > self.rest))
    }

    /// Whether a tie may begin on the day, with its second leg `second` days later (0 = none).
    fn holds(&self, day: Day, second: i32) -> bool {
        self.free(day) && (second == 0 || self.free(day.plus(second)))
    }

    /// The free playing days in order: the day, whether it is only a midweek one, and its place in its list.
    fn playing_days(&self) -> Vec<(Day, i64, i64)> {
        (0..=self.end - self.start).map(|k| self.start.plus(k)).filter(|&d| self.free(d)).filter_map(|d| {
            let place = |list: &[u8]| list.iter().position(|&w| w == d.weekday()).map(|i| i as i64);
            place(&self.weekdays).map(|i| (d, 0, i)).or(place(&self.midweek).map(|i| (d, 1, i)))
        }).collect()
    }

    /// How many of the rounds have a day, each on the first it can: no other choice has more.
    fn fit(&self, ties: &[Ties]) -> usize {
        let (mut fit, mut over): (usize, Option<Day>) = (0, None);
        for (day, ..) in self.playing_days() {
            let Some(t) = ties.get(fit) else { break };
            if over.is_none_or(|o| day - o > self.rest.max(t.draw)) && self.holds(day, t.second) {
                over = Some(day.plus(t.end));
                fit += 1;
            }
        }
        fit
    }

    /// The day of each round (one or more), in order. An error only when no choice of days has them all.
    fn place(&self, ties: &[Ties]) -> Result<Vec<Day>, String> {
        let (days, n) = (self.playing_days(), ties.len());
        if days.len() < n {
            return Err(self.does_not_fit(ties));
        }
        // the first and the last rounds go on the first and the last of the main days (the midweek ones without any)
        let main = days.iter().map(|d| d.1).min().unwrap_or(0);
        let first = days.iter().position(|d| d.1 == main && self.holds(d.0, ties[0].second)).unwrap_or(0);
        let last = days.iter().rposition(|d| d.1 == main && self.holds(d.0, ties[n - 1].second)).unwrap_or(days.len() - 1);
        // the time the rounds spread over: a unit for each week with a free main day, whatever is closed between two of them,
        // and a midweek day halfway between two
        let week = |d: Day| (d - Day::new(3, 1, 2000)).div_euclid(7); // a Monday
        let mut weeks: Vec<Day> = days.iter().filter(|d| d.1 == main).map(|d| d.0).collect();
        weeks.dedup_by_key(|d| week(*d));
        let time: Vec<i64> = days.iter().map(|&(d, m, _)| {
            let before = weeks.partition_point(|&w| w < d && (m != main || week(w) < week(d)));
            2 * before as i64 + (m == main) as i64
        }).collect();
        // for each round and day, the least cost of having it there, and the day of the round before it. The costs, in
        // order: the days the first and last rounds are off theirs, the midweek days, the places in the weekday lists
        // and the squares of the distances to an even spread
        let mut cost: Vec<Option<[i64; 4]>> = Vec::new();
        let mut before: Vec<Vec<usize>> = Vec::new();
        for i in 0..n {
            let (mut row, mut from) = (vec![None; days.len()], vec![0; days.len()]);
            let (mut best, mut k): (Option<([i64; 4], usize)>, usize) = (None, 0);
            for (j, &(day, midweek, place)) in days.iter().enumerate() {
                while i > 0 && day - days[k].0.plus(ties[i - 1].end) > self.rest.max(ties[i].draw) {
                    if let Some(c) = cost[k].filter(|c| best.is_none_or(|b| *c < b.0)) {
                        best = Some((c, k));
                    }
                    k += 1;
                }
                if (i > 0 && best.is_none()) || !self.holds(day, ties[i].second) {
                    continue;
                }
                let (sum, k) = best.unwrap_or_default();
                let off = match i {
                    _ if i + 1 == n => (days[last].0 - day).abs(),
                    0 => (day - days[first].0).abs(),
                    _ => 0,
                };
                let spread = (time[j] - time[first]) * (n as i64 - 1) - i as i64 * (time[last] - time[first]);
                row[j] = Some([sum[0] + off as i64, sum[1] + midweek, sum[2] + place, sum[3] + spread * spread]);
                from[j] = k;
            }
            cost = row;
            before.push(from);
        }
        let Some(mut j) = (0..days.len()).filter(|&j| cost[j].is_some()).min_by_key(|&j| cost[j]) else {
            return Err(self.does_not_fit(ties));
        };
        let mut out = vec![self.start; n];
        for i in (0..n).rev() {
            out[i] = days[j].0;
            j = before[i][j];
        }
        Ok(out)
    }

    /// How many rounds have a day, and how many would with each thing loosened.
    fn does_not_fit(&self, ties: &[Ties]) -> String {
        let (lang, start, end, n, fit) = (self.lang, self.start, self.end, ties.len(), self.fit(ties));
        let with = |rest| Request { rest, ..self.clone() };
        // the most rest that has room for all, or none
        let rest = (0..self.rest).rev().find(|&rest| with(rest).fit(ties) == n).unwrap_or(0);
        let ways: Vec<String> = [
            (Request { midweek: vec![1, 2, 3], ..self.clone() }, say!(lang, "midweek days", "dias no meio da semana")),
            (Request { breaks: Vec::new(), on_national: Policy::Keep, ..self.clone() }, say!(lang, "no breaks", "sem as pausas")),
            (with(rest), say!(lang, "days of rest: {rest}", "dias de descanso: {rest}")),
            (Request { taken: Vec::new(), ..self.clone() },
                say!(lang, "over the other competitions' days", "por cima dos dias das outras competições")),
        ].into_iter().map(|(r, text)| (r.fit(ties), text)).filter(|w| w.0 > fit).map(|(more, text)| format!("{text} ({more})")).collect();
        let loosen = if ways.is_empty() { String::new() } else {
            let ways = ways.join(", ");
            say!(lang, " What makes room, and how many then fit: {ways}.", " O que abre espaço, e quantas então cabem: {ways}.")
        };
        say!(lang, "rounds to place from {start} to {end}: {n}; that fit: {fit}.{loosen} An earlier start, a later end or fewer rounds also make room.",
            "rodadas a marcar de {start} a {end}: {n}; cabem: {fit}.{loosen} Começar antes, acabar depois ou ter menos rodadas também abre espaço.")
    }

    fn round(&self, day: Day, tv: Vec<Tv>) -> Round {
        let slot = if self.weekdays.contains(&day.weekday()) { self.slot } else { self.midweek_slot };
        let (date, year) = written(day, self.first, self.year);
        Round { day, date, year, weekday: Some(day.weekday()), slot: slot.unwrap_or(if day.weekday() >= 5 { 1 } else { 2 }), tv }
    }

    /// The rounds of a league on the days `mine` of `days`.
    fn league(&self, days: &[Day], mine: Range<usize>) -> Vec<Round> {
        mine.clone().map(|i| {
            // the last round has all its matches together
            let tv = self.tv.iter().filter(|t| i + 1 < mine.end && self.weekdays.contains(&days[i].weekday())
                && t.weekday.is_none_or(|w| self.shown(days, i, days[i].nearest(w))));
            self.round(days[i], tv.copied().collect())
        }).collect()
    }

    /// The rounds of a cup on their days, with the first draw from `over` on.
    fn knockout(&self, rounds: &[Json], days: &[Day], mut over: Day) -> Json {
        rounds.iter().zip(days).map(|(v, &day)| {
            let draw = day.plus(-self.draw_days).max(over).min(day.plus(-1));
            over = day.plus(takes(v).1 + 1);
            let (date, year) = written(draw, self.first, self.year);
            let round = self.round(day, Vec::new());
            let mut game = date_json(round.date, round.year, round.weekday);
            game.set("slot", TIMES[round.slot as usize]);
            let dates = [("draw", date_json(date, year, Some(draw.weekday()))), ("match", game)].map(|(k, v)| (k.to_string(), v));
            let rest = v.members().iter().filter(|(k, _)| k != "draw" && k != "match").cloned();
            Json::Obj(dates.into_iter().chain(rest).collect())
        }).collect::<Vec<_>>().into()
    }

    /// The rounds of some stages, one stage after the other: a cup's as the file has them, or how many a league or a
    /// group stage has.
    fn lay(&self, stages: &[Stage]) -> Result<Vec<Json>, String> {
        let mut ties: Vec<Ties> = Vec::new();
        for stage in stages {
            ties.extend(stage.ties(self.lang)?);
        }
        let days = self.place(&ties)?;
        let (mut at, mut over) = (0, self.setup.map_or(Day::new(1, 1, self.year), |d| d.plus(1)));
        Ok(stages.iter().map(|stage| {
            let from = at;
            at += match stage {
                Stage::League(n) => *n,
                Stage::Cup(rounds) => rounds.len(),
            };
            let out = match stage {
                Stage::League(_) => to_json(&self.league(&days, from..at)),
                Stage::Cup(rounds) => self.knockout(rounds, &days[from..at], over),
            };
            over = days[at - 1].plus(ties[at - 1].end + 1);
            out
        }).collect())
    }

    /// What is wrong with a match on the day, but for the rounds beside it.
    fn faults(&self, day: Day) -> Vec<String> {
        let (lang, start, end) = (self.lang, self.start, self.end);
        let mut out = Vec::new();
        if self.dated && (day < start || day > end) {
            out.push(say!(lang, "{day} is outside the competition's dates ({start} to {end})", "{day} está fora das datas da competição ({start} a {end})"));
        }
        if within(&self.banned, day) {
            out.push(say!(lang, "{day} is a date the nation does not play on", "{day} é uma data em que a nação não joga"));
        }
        if within(&self.breaks, day) {
            out.push(say!(lang, "{day} is in a break", "{day} está numa pausa"));
        } else if self.on_national != Policy::Keep && within(&self.national, day) {
            out.push(say!(lang, "{day} is a national-team date", "{day} é uma data de seleção"));
        }
        for other in self.taken.iter().filter(|&&t| (t - day).abs() <= self.rest) {
            out.push(say!(lang, "{day} is too near another competition's match ({other})",
                "{day} está perto demais de um jogo de outra competição ({other})"));
        }
        out
    }
}

/// What a round takes: the days from its first match to its second leg (0 = none) and to the end of its ties, and the ones
/// its draw needs after the round before it.
#[derive(Clone, Copy, Default)]
struct Ties {
    second: i32,
    end: i32,
    draw: i32,
}

/// A stage to give days to.
enum Stage<'f> {
    League(usize),
    Cup(&'f [Json]),
}

impl Stage<'_> {
    /// What each of its rounds takes.
    fn ties(&self, lang: Lang) -> Result<Vec<Ties>, String> {
        match self {
            Stage::League(0) => Err(say!(lang,
                "how many rounds there are is not said: by the clubs of the table (table.clubs) or of the stage (size, groups or clubs), or by generator.rounds",
                "não se sabe quantas são as rodadas: dizem os clubes da tabela (table.clubs) ou da fase (size, groups ou clubs), ou generator.rounds")),
            Stage::League(n) if *n > 366 => Err(say!(lang, "the clubs, the groups and the legs make {n} rounds, more than a season has days",
                "os clubes, os grupos e os turnos dão {n} rodadas, mais do que os dias de uma temporada")),
            Stage::League(n) => Ok(vec![Ties::default(); *n]),
            Stage::Cup([]) => Err(say!(lang, "the stage needs its rounds, each with its pairing", "a fase precisa das rodadas, cada uma com o seu pairing")),
            Stage::Cup(rounds) => rounds.iter().enumerate().map(|(i, v)| {
                let (second, end) = takes(v);
                if v.at("pairing.1").int() == Some(2) && second == 0 {
                    return Err(say!(lang, "rounds.{i}.pairing: two legs need the days between them",
                        "rounds.{i}.pairing: ida e volta precisam dos dias entre os jogos"));
                }
                Ok(Ties { second, end, draw: 1 })
            }).collect(),
        }
    }
}

/// The rounds of a league's season.
pub fn generate(r: &Request) -> Result<Vec<Round>, String> {
    let days = r.place(&Stage::League(r.rounds).ties(r.lang)?)?;
    Ok(r.league(&days, 0..days.len()))
}

/// The `pairing` of a cup's round: its replays, its legs and the days to the second leg or to a replay.
fn pairing(round: &Json) -> [i32; 3] {
    [0, 1, 2].map(|k| round.get("pairing").arr().get(k).and_then(Json::int).unwrap_or(0).clamp(0, 366) as i32)
}

/// What a cup's round takes: the days from its first match to its second leg (0 = none) and to the end of its ties. With a
/// replay, the pairing's days and a week more: the engine looks for the replay's day from the third on.
fn takes(round: &Json) -> (i32, i32) {
    let [replays, legs, days] = pairing(round);
    let second = if legs == 2 { days } else { 0 };
    (second, if replays > 0 { days + 7 * replays } else { second })
}

/// The rounds of a stage of a cup, in order, with the `draw` and the `match` of the season; the other members of each
/// stay. A round comes after the ties of the one before it are over, its draw included.
pub fn cup(r: &Request, rounds: &[Json]) -> Result<Json, String> {
    Ok(r.lay(&[Stage::Cup(rounds)])?.remove(0))
}

/// Where a round has its date: its `match` in a cup, itself in a league.
fn game(round: &Json) -> &Json {
    if round.has("match") { round.get("match") } else { round }
}

/// The rounds of a calendar or of a stage, as the file has them, with those that have a match, the second leg's too, on a
/// banned or a national-team date moved as `conflicts` says: to the first day free for all their matches until the
/// competition closes, or until the next draw in a cup; without one, the round stays. The television days a move leaves
/// closed or too near another round go. A league's rounds go in the order of the days: the engine finds a round by a binary
/// search of its date.
pub fn settle(rounds: &[Json], r: &Request) -> Vec<Json> {
    let mut out = rounds.to_vec();
    let Ok(mut days) = rounds.iter().map(|v| day_of(game(v), r.year)).collect::<Result<Vec<Day>, _>>() else { return out };
    let ties: Vec<(i32, i32)> = rounds.iter().map(takes).collect();
    let mut moved = Vec::new();
    for i in 0..out.len() {
        let (day, (second, over)) = (days[i], ties[i]);
        let on = |spans: &[(Day, Day)]| within(spans, day) || within(spans, day.plus(second));
        let policies = [(&r.banned, r.on_banned), (&r.national, r.on_national)];
        let Some((_, policy)) = policies.into_iter().find(|(spans, policy)| *policy != Policy::Keep && on(spans)) else { continue };
        let until = match rounds.get(i + 1).and_then(|v| day_of(v.get("draw"), r.year).ok()) {
            Some(draw) => draw.plus(-over - 1),
            None => r.close.unwrap_or(r.end).plus(-second),
        };
        let to = (1..=until - day).map(|k| day.plus(k)).find(|&d| {
            let plays = r.weekdays.contains(&d.weekday()) || r.midweek.contains(&d.weekday());
            (plays || policy == Policy::NextFreeDay)
                && !r.closed(d)
                && (second == 0 || !r.closed(d.plus(second)))
                && days.iter().zip(&ties).enumerate().all(|(j, (&x, t))| j == i || x - d.plus(over) > r.rest || d - x.plus(t.0) > r.rest)
        });
        let Some(to) = to else { continue };
        let at = if out[i].has("match") { out[i].at_mut("match") } else { Some(&mut out[i]) };
        let Some(at) = at else { continue };
        let round = r.round(to, Vec::new());
        for (k, v) in date_json(round.date, round.year, round.weekday).members() {
            at.set(k, v.clone());
        }
        // on another weekday the round has that day's slot, and none of the television's
        if to.weekday() != day.weekday() {
            at.set("slot", TIMES[round.slot as usize]);
            if at.has("tv") {
                at.set("tv", Vec::new());
            }
        }
        days[i] = to;
        moved.push(i);
    }
    for (i, v) in out.iter_mut().enumerate().filter(|(_, v)| v.has("tv")) {
        let touched = |on: Day| moved.iter().any(|&j| j == i || (days[j] - on).abs() <= r.rest);
        if let Some(tv) = v.at_mut("tv").and_then(Json::arr_mut) {
            tv.retain(|t| index(weekday(t.get("weekday"))).map(|w| days[i].nearest(w)).is_none_or(|on| !touched(on) || r.shown(&days, i, on)));
        }
    }
    if !rounds.iter().any(|v| v.has("match")) {
        let mut order: Vec<usize> = (0..out.len()).collect();
        order.sort_by_key(|&i| days[i]);
        out = order.iter().map(|&i| out[i].clone()).collect();
    }
    out
}

/// What is wrong with a league's season: the place of the round in the list, and the text.
pub fn problems(rounds: &[Round], r: &Request) -> Vec<(usize, String)> {
    let lang = r.lang;
    let mut out = Vec::new();
    for (i, x) in rounds.iter().enumerate() {
        let day = x.day;
        out.extend(r.faults(day).into_iter().map(|text| (i, text)));
        let Some(last) = i.checked_sub(1).map(|b| rounds[b].day) else { continue };
        let (rest, least) = (day - last - 1, r.rest);
        if day < last {
            out.push((i, say!(lang, "{day} comes before the round above it ({last})", "{day} vem antes da rodada de cima ({last})")));
        } else if day == last {
            out.push((i, say!(lang, "{day} is also the day of the round above it", "{day} é também o dia da rodada de cima")));
        } else if rest < least {
            out.push((i, say!(lang, "{day} comes too soon after {last}: days of rest: {rest}, the least: {least}",
                "{day} vem cedo demais depois de {last}: dias de descanso: {rest}, o mínimo: {least}")));
        }
    }
    out
}

/// What is wrong with the rounds of a stage of a cup in the season: the place of the round in the list, and the text.
pub fn cup_problems(rounds: &[Json], r: &Request) -> Vec<(usize, String)> {
    let lang = r.lang;
    let mut out = Vec::new();
    // the last match of the round above, and the day its replays are over
    let mut above: Option<(Day, Day)> = None;
    for (i, v) in rounds.iter().enumerate() {
        let on = |k: &str| day_of(v.get(k), r.year).ok().filter(|_| !v.get(k).get("weekday").is_null());
        let (Some(draw), Some(day)) = (on("draw"), on("match")) else {
            out.push((i, say!(lang, "the draw and the matches need a date and a weekday", "o sorteio e os jogos precisam de data e dia da semana")));
            continue;
        };
        if draw >= day {
            out.push((i, say!(lang, "the draw ({draw}) is not before the matches ({day})", "o sorteio ({draw}) não é antes dos jogos ({day})")));
        }
        if let Some((last, over)) = above {
            if draw <= last {
                out.push((i, say!(lang, "the draw ({draw}) is not after the matches of the round above it ({last})",
                    "o sorteio ({draw}) não é depois dos jogos da rodada de cima ({last})")));
            }
            let least = r.rest;
            if day - over <= least {
                out.push((i, say!(lang, "{day} comes too soon after the round above it, which is over on {over}: the least days of rest: {least}",
                    "{day} vem cedo demais depois da rodada de cima, que acaba em {over}: o mínimo de dias de descanso: {least}")));
            }
        }
        let [replays, legs, days] = pairing(v);
        let second = if legs == 2 { day.plus(days) } else { day };
        let both = if second == day { vec![day] } else { vec![day, second] };
        out.extend(both.into_iter().flat_map(|d| r.faults(d)).map(|text| (i, text)));
        above = Some((second, if replays > 0 { day.plus(days) } else { second }));
    }
    out
}

/// A file, or a stage of one, in the season of `year`.
fn in_season(file: &Json, year: i32) -> Json {
    season::in_season(file, &Season::of(file, year))
}

/// The dates of a round in a season: its draw (the match without one), its match, the second leg (the match without one)
/// and the end of its ties.
type Dates = [Day; 4];

/// The lists of rounds a stage may have; the second and the third have one for each group, or half of them.
const LISTS: [&str; 4] = ["rounds", "rounds_by_group", "rounds_by_group_half", "groups_built_by.rounds"];

/// The rounds with a date in a list, or in the lists of a list.
fn dated(list: &Json, year: i32) -> Vec<Dates> {
    let mut out: Vec<Dates> = list.arr().iter().flat_map(|v| dated(v, year)).collect();
    if let Ok(day) = day_of(game(list), year) {
        let (second, end) = takes(list);
        out.push([day_of(list.get("draw"), year).unwrap_or(day), day, day.plus(second), day.plus(end)]);
    }
    out
}

/// The first date written in a list of rounds, or in the lists of a list, that the engine does not read.
fn check_dates(list: &Json, path: &str, year: i32, lang: Lang) -> Result<(), String> {
    for (i, v) in list.arr().iter().enumerate() {
        check_dates(v, &format!("{path}.{i}"), year, lang)?;
        for (part, v) in [("", v), (".draw", v.get("draw")), (".match", v.get("match"))] {
            let read = match v {
                Json::Obj(_) => v.get("date").is_null() || day_of(v, year).is_ok(),
                _ => part.is_empty() || v.is_null(),
            };
            if !read {
                return Err(wrong(lang, &format!("{path}.{i}{part}"), v, "a date the game reads (date DD/MM, year -1 to 5, weekday mon to sun)",
                    "uma data que o jogo lê (date DD/MM, year -1 a 5, weekday mon a sun)"));
            }
        }
    }
    Ok(())
}

/// The rounds of a calendar, with those of the other tables of the league (the MLS).
fn calendar_dates(calendar: &Json, season: &Season) -> Vec<Dates> {
    let others = calendar.get("by_stage").members().iter().flat_map(|(_, list)| dated(list, season.year));
    rounds_in(calendar, season).iter().map(|r| [r.day; 4]).chain(others).collect()
}

/// The parts of a competition's season: the calendar, each stage and the play-off outside the stages.
fn parts_of(now: &Json, year: i32) -> Vec<Vec<Dates>> {
    let stages = now.get("stages").arr().iter().map(|s| LISTS.iter().flat_map(|k| dated(s.at(k), year)).collect());
    [calendar_dates(now.get("calendar"), &Season::of(now, year))].into_iter().chain(stages).chain([dated(now.at("playoff.rounds"), year)]).collect()
}

/// The days the dates written in a competition's file have its clubs play on in the season of `year`: the calendar's
/// rounds and the stages', both legs. Not the replays and the television matches, whose days the engine finds.
pub fn days_of(file: &Json, year: i32) -> Vec<Day> {
    let mut out: Vec<Day> = parts_of(&in_season(file, year), year).concat().iter().flat_map(|d| [d[1], d[2]]).collect();
    out.sort();
    out.dedup();
    out
}

/// How many years apart the editions of a competition are (`calendar.cycle`).
pub fn every(file: &Json) -> i32 {
    file.at("calendar.cycle.every").int().unwrap_or(1).clamp(1, 8) as i32
}

/// The day the edition of `year` is set up on: the last `dates.setup` that is not after its first match. `None` for a file
/// without the day, or without matches.
pub fn set_up_on(file: &Json, year: i32) -> Option<Day> {
    let (day, month) = day_month(file.at("dates.setup"))?;
    let first = *days_of(file, year).first()?;
    [first.year(), first.year() - 1].into_iter().map(|y| Day::new(day, month, y)).find(|d| *d <= first)
}

/// The edition in force on a day of a competition with a day of its own: the last one whose day to be set up has come. `None` for
/// one without that day, or that does not say one of its years (`calendar.cycle.first`) when it is not held in every one.
pub fn edition(file: &Json, today: Day) -> Option<i32> {
    let every = every(file);
    let first = if every == 1 { 0 } else { file.at("calendar.cycle.first").int()? as i32 };
    // (an edition may be set up the year before its own, and begin some years after it)
    let last = today.year() + 1 - (today.year() + 1 - first).rem_euclid(every);
    (0..=8 / every + 1).map(|k| last - k * every).map_while(|year| Some((year, set_up_on(file, year)?))).find(|(_, day)| *day <= today).map(|e| e.0)
}

/// Whether the competition is a league: a table of its own plays, whatever its stages. A file that does not say its type (a
/// converted one) is a league's when it says the legs.
fn is_league(file: &Json) -> bool {
    file.at("class.type").str().map_or(file.at("rules.legs").int().is_some_and(|n| n > 0), |kind| kind == "league")
}

/// A division as a club says it is in one: the field of the club, the name of the division there, and the competition (by
/// its id) that has the clubs of it.
type Division = (String, Json, Option<String>);

/// The division a competition has the clubs of: a league, or one that says the field of the club. Not one that lists its
/// entrants.
fn division(file: &Json) -> Option<Division> {
    let field = match file.at("table.club_field").str() {
        _ if !file.get("entrants").arr().is_empty() => return None,
        None if !is_league(file) => return None,
        None | Some("0x57") => "division",
        Some("0x60") => "reserve_division",
        Some(field) => field,
    };
    Some((field.to_string(), file.at("table.division").clone(), file.get("id").str().map(str::to_string)))
}

/// Clubs that come into a competition together: the divisions they are in (none = not known) and some they are not in.
#[derive(Default)]
struct Source {
    of: Vec<Division>,
    not: Vec<Division>,
}

impl Source {
    /// Whether no club is surely in both. A club is in one division by each of its fields. Two names are of two divisions when
    /// two competitions have the clubs of them, or when they are of a kind: the id of a file, a number of the database ("@435")
    /// or an address of the game's program.
    fn apart(&self, other: &Source) -> bool {
        let kind = |d: &Division| match &d.1 {
            Json::Str(name) => Some(name.starts_with('@') as i32),
            v => v.int().map(|_| 2),
        };
        let same = |a: &Division, b: &Division| (&a.0, &a.1) == (&b.0, &b.1);
        let differ = |a: &Division, b: &Division| {
            let two = matches!((&a.2, &b.2), (Some(x), Some(y)) if x != y);
            a.0 == b.0 && a.1 != b.1 && kind(a).zip(kind(b)).is_some_and(|(x, y)| two || x == y)
        };
        let out = |of: &[Division], not: &[Division]| !of.is_empty() && of.iter().all(|d| not.iter().any(|n| same(d, n)));
        let divided = !self.of.is_empty() && !other.of.is_empty() && self.of.iter().all(|a| other.of.iter().all(|b| differ(a, b)));
        divided || out(&self.of, &other.not) || out(&other.of, &self.not)
    }
}

/// What the file of a competition says of its clubs.
struct Clubs {
    kind: Option<String>,
    /// Whether they are national teams.
    teams: bool,
    /// Its nation, and the continents its clubs are from (none = any, or not known).
    nation: Option<String>,
    continents: Vec<String>,
    /// Whether it has clubs from elsewhere too.
    guests: bool,
    /// A cup between clubs of several nations, one of the original's or one that marks its clubs: a club is in one of them at a time.
    continental: bool,
    from: Vec<Source>,
}

/// The members of an entrant that say only which of the clubs of its `from`, and where they go.
const WHICH_CLUBS: [&str; 20] = ["from", "by", "city", "exclude", "positions", "count", "count_each", "fill_to", "max", "total", "order", "best", "shuffle",
    "shuffle_best", "read", "round", "class", "seed", "note", "source"];

impl Clubs {
    /// The competitions and the nations it cites are looked up in `set`, then in the original library.
    fn of(file: &Json, set: &[&Json]) -> Clubs {
        let original = |id: &str| LIBRARY.iter().find(|f| f.0 == id).and_then(|f| Json::parse(f.1).ok());
        let find = |id: &str| set.iter().find(|f| f.get("id").str() == Some(id)).map(|f| (*f).clone());
        let continent = |confederation: &str| CONFEDERATIONS.iter().find(|c| c.0 == confederation).map(|c| c.1.to_string());
        let identity = file.get("identity");
        // a converted file says no place: its id begins with it
        let prefix = file.get("id").str().and_then(|id| id.split_once('_')).map_or("", |p| p.0);
        let nation = identity.get("nation").str().or(Some(prefix).filter(|p| identity.is_null() && p.len() == 3 && continent(p).is_none()));
        let continents = match nation {
            Some(n) => find(n).or_else(|| original(&format!("nation:{n}"))).and_then(|n| Some(n.at("identity.continent").str()?.to_string())).into_iter().collect(),
            None => [identity.get("confederation").str().unwrap_or(""), prefix].into_iter().filter_map(continent).collect(),
        };

        let named = |v: &Json, by: Option<&str>| -> Option<Division> {
            let id = v.str()?;
            find(id).or_else(|| original(id)).and_then(|f| division(&f)).or_else(|| {
                let field = by?;
                let of_set = set.iter().filter_map(|f| division(f)).find(|d| d.0 == field && d.1 == *v);
                Some(of_set.unwrap_or_else(|| (field.to_string(), v.clone(), None)))
            })
        };
        let entrant = |v: &Json| -> Option<Source> {
            let all = |(k, x): &(String, Json)| WHICH_CLUBS.contains(&k.as_str()) && (k != "positions" || x.str() == Some("all"));
            let (from, by) = (v.get("from"), v.get("by").str());
            if !v.members().iter().all(all) {
                return None;
            }
            // any division but these
            let not = [from.at("divisions.not"), from.get("not")].into_iter().find(|n| !n.is_null());
            if let Some(not) = not {
                let list = if let Json::Arr(list) = not { list } else { core::slice::from_ref(not) };
                return Some(Source { of: Vec::new(), not: list.iter().filter_map(|x| named(x, None)).collect() });
            }
            // divisions of a nation: not the ones of the original's leagues that the list does not name (a new league may have them)
            if let Json::Arr(list) = from.get("divisions") {
                let (nation, names) = (from.get("nation").str()?, list.iter().filter_map(|d| d.str().or(d.get("db").str())).collect::<Vec<_>>());
                let is_named = |f: &Json| {
                    let own = [f.get("id"), f.at("identity.db"), f.at("table.division")];
                    own.into_iter().chain(f.at("identity.db_aliases").arr()).any(|n| n.str().is_some_and(|n| names.contains(&n)))
                };
                let leagues = LIBRARY.iter().filter(|f| f.0.starts_with(&format!("{nation}_"))).filter_map(|f| Json::parse(f.1).ok()).filter(|f| is_league(f) && !is_named(f));
                return Some(Source { of: Vec::new(), not: leagues.filter_map(|f| division(&f)).collect() });
            }
            let list = if let Json::Arr(list) = from { list } else { core::slice::from_ref(from) };
            let not = v.get("exclude").arr().iter().filter(|x| x.members().len() == 1).filter_map(|x| named(x.get("from"), None));
            Some(Source { of: list.iter().map(|x| named(x, by)).collect::<Option<_>>()?, not: not.filter(|d| !d.1.is_null()).collect() })
        };
        let from = match file.get("entrants").arr() {
            [] => vec![Source { of: division(file).into_iter().collect(), not: Vec::new() }],
            list => list.iter().map(|v| entrant(v).unwrap_or_default()).collect(),
        };
        fn invites(v: &Json) -> bool {
            v.get("guest").bool() == Some(true) || v.arr().iter().chain(v.members().iter().map(|m| &m.1)).any(invites)
        }
        let kind = file.at("class.type").str();
        let continental = kind == Some("continental") || nation.is_none() && matches!(kind, Some("cup" | "group_cup"))
            && (file.get("source").str() == Some("3.9.68") || !matches!(file.get("mark"), Json::Null | Json::Bool(false)));
        let teams = kind == Some("international") || of_nations(file);
        Clubs { teams, kind: kind.map(str::to_string), nation: nation.map(str::to_string), continents, guests: invites(file), continental, from }
    }

    fn share(&self, other: &Clubs) -> bool {
        match (self.kind.as_deref(), other.kind.as_deref()) {
            (Some("all_star"), _) | (_, Some("all_star")) | (Some("international"), Some("international")) => return false,
            _ if self.teams != other.teams => return false,
            _ if self.continental && other.continental => return false,
            _ => {}
        }
        let nations = matches!((&self.nation, &other.nation), (Some(a), Some(b)) if a != b);
        let (a, b) = (&self.continents, &other.continents);
        let continents = !a.is_empty() && !b.is_empty() && !a.iter().any(|c| b.contains(c));
        if (nations || continents) && !self.guests && !other.guests {
            return false;
        }
        self.from.iter().any(|a| other.from.iter().any(|b| !a.apart(b)))
    }
}

/// Whether two competitions may have a club in common, by their files. Not those of two nations or of two continents, but
/// for the ones with guests; two leagues or cups that take their clubs from different divisions (the Brazilian state leagues
/// take them by another field, and do meet the national ones); two continental competitions; two of the original's of national
/// teams, or one of them and one of clubs; or one of an all-star team and any other.
pub fn share_clubs(a: &Json, b: &Json) -> bool {
    Clubs::of(a, &[a, b]).share(&Clubs::of(b, &[a, b]))
}

/// Matches of two competitions with clubs in common on the same day, or without the rest between them.
#[derive(Clone, Debug, PartialEq)]
pub struct Clash {
    /// The files' `id` and the days.
    pub a: String,
    pub day_a: Day,
    pub b: String,
    pub day_b: Day,
}

impl Clash {
    pub fn text(&self, lang: Lang) -> String {
        let (a, x, b, y, rest) = (&self.a, self.day_a, &self.b, self.day_b, (self.day_b - self.day_a).abs() - 1);
        if x == y {
            say!(lang, "{a} and {b} both play on {x}", "{a} e {b} jogam em {x}")
        } else {
            say!(lang, "{a} plays on {x} and {b} on {y}: days of rest: {rest}", "{a} joga em {x} e {b} em {y}: dias de descanso: {rest}")
        }
    }
}

/// The conflicts between the dates written in the files of a set of competitions in the season of `year`, by day. The
/// nations' files may come with them, for the continents of the ones that are not the original's.
pub fn clashes(files: &[&Json], year: i32, rest: i32) -> Vec<Clash> {
    let days: Vec<Vec<Day>> = files.iter().map(|f| days_of(f, year)).collect();
    let clubs: Vec<Clubs> = files.iter().map(|f| Clubs::of(&in_season(f, year), files)).collect();
    let id = |i: usize| files[i].get("id").str().unwrap_or_default().to_string();
    let mut out = Vec::new();
    for i in 0..files.len() {
        for j in (i + 1..files.len()).filter(|&j| clubs[i].share(&clubs[j])) {
            for &x in &days[i] {
                out.extend(days[j].iter().filter(|&&y| (y - x).abs() <= rest).map(|&y| Clash { a: id(i), day_a: x, b: id(j), day_b: y }));
            }
        }
    }
    out.sort_by_key(|c| (c.day_a.min(c.day_b), c.day_a.max(c.day_b)));
    out
}

/// Takes a member out of what goes over it in a season: the variants of the file that hold, the one of its club count and
/// those of the stage it is in.
fn uncover(v: &mut Json, path: &str, season: &Season) {
    let held = v.get("variants").arr().iter().enumerate().filter(|(_, x)| season.holds(x)).map(|(i, _)| (format!("variants.{i}"), path));
    let stage = path.strip_prefix("stages.").and_then(|p| p.split_once('.')).map(|(k, member)| (format!("stages.{k}"), member));
    let over: Vec<(String, &str)> = held.chain([(format!("by_club_count.{}", season.clubs), path)]).chain(stage).collect();
    for (at, member) in over {
        if v.at(&at).is_null() {
            continue;
        }
        if let Some(given) = v.at_mut(&at) {
            if member == path {
                given.remove(path);
            }
            uncover(given, member, season);
        }
    }
}

/// A competition's file with the dates of the season of `year` in it, written as by hand and clear of the days `taken`
/// by the other competitions of its clubs. The calendar of a league and the rounds of a stage come from the `generator`
/// when they have no dates; the ones written by hand stay as they are, but for a list `conflicts` moves a round of
/// (`settle`), so a file with all its dates comes back as it was. A part without `dates` of its own comes after the parts
/// before it in the file and before the ones after it: so the stages of a cup follow one another over the competition's
/// dates. Two stages with the days of one within the other's are at the same time. A stage of a league is made only with a
/// `generator` of its own.
pub fn fill(file: &Json, nation: &Json, year: i32, taken: &[Day], lang: Lang) -> Result<Json, String> {
    let id = file.get("id").str().unwrap_or("?");
    let named = |e: String| format!("{id}: {e}");
    // a continental competition has no nation
    let nation = if file.at("identity.confederation").is_null() { nation } else { &Json::Null };
    let league = is_league(file);
    let season = &Season::of(file, year);
    let now = &season::in_season(file, season);
    let stages = now.get("stages").arr();
    let has = |v: &Json, k: &str| !v.get(k).is_null();
    // not the places a group stage takes in the list, the groups only shown and the halves of the main table
    let plays = |s: &Json| has(s, "type") && s.get("display_only").int() != Some(1) && !has(s, "rounds_from_main");

    // a date that is not read must not pass for one that is not there
    if league {
        read_calendar(now.get("calendar"), season, lang).map_err(named)?;
    }
    let lists = stages.iter().enumerate().flat_map(|(i, s)| LISTS.map(|k| (format!("stages.{i}.{k}"), s.at(k))));
    let tables = now.at("calendar.by_stage").members().iter().map(|(k, list)| (format!("calendar.by_stage.{k}"), list));
    for (path, list) in lists.chain(tables).chain([("playoff.rounds".to_string(), now.at("playoff.rounds"))]) {
        check_dates(list, &path, year, lang).map_err(named)?;
    }
    // nor a generator with nothing to make, in this season or in another
    let any = |v: &Json| v.get("stages").arr().iter().any(plays);
    if has(now, "generator") && !league && !any(file) && !file.get("variants").arr().iter().any(any) {
        return Err(named(say!(lang, "generator: nothing to make: neither a league (class.type league; without a type, rules.legs) nor a stage with a type",
            "generator: nada a fazer: nem uma liga (class.type league; sem o tipo, rules.legs) nem uma fase com tipo")));
    }
    if let Some(i) = stages.iter().position(|s| has(s, "generator") && !plays(s)) {
        return Err(named(say!(lang, "stages.{i}.generator: nothing to make: the stage has no type, or its matches are another's (display_only, rounds_from_main)",
            "stages.{i}.generator: nada a fazer: a fase não tem tipo, ou os jogos dela são de outra (display_only, rounds_from_main)")));
    }

    let mut parts = parts_of(now, year);
    let is_table = |part: usize| part == 0 || stages.get(part - 1).is_some_and(|s| matches!(s.get("type").str(), Some("league" | "groups")));
    let matches = |dates: &[Dates]| Some((dates.iter().map(|d| d[1]).min()?, dates.iter().map(|d| d[2]).max()?));
    // the days each part is played over: a stage's own `dates`, or from the first to the last match written
    let over: Vec<Option<(Day, Day)>> = parts.iter().enumerate().map(|(p, dates)| {
        let Some((i, stage)) = p.checked_sub(1).and_then(|i| Some((i, stages.get(i)?))).filter(|(_, s)| has(s, "dates")) else { return Ok(matches(dates)) };
        Request::read(&[stage, now], nation, year, lang).map(|r| Some((r.start, r.end))).map_err(|e| named(format!("stages.{i}: {e}")))
    }).collect::<Result<_, String>>()?;

    // the request of some parts in a row, with the blocks of the `stage` first, and what cuts its days short
    let request = |stage: Option<usize>, mine: RangeInclusive<usize>, parts: &[Vec<Dates>]| -> Result<(Request, String), String> {
        let from: Vec<&Json> = stage.map(|i| &stages[i]).into_iter().chain([now]).collect();
        let mut r = Request::read(&from, nation, year, lang)?;
        r.taken.extend(taken);
        let first = *mine.start();
        let me = over[first].or((first == 0).then_some((r.start, r.end)));
        // the time of the replays after the last matches
        let replays = mine.end().checked_sub(1).and_then(|i| stages[i].get("rounds").arr().last()).map_or(0, |v| takes(v).1 - takes(v).0);
        let (mut after, mut before) = (None, None);
        for (p, dates) in parts.iter().enumerate().filter(|(p, _)| !mine.contains(p)) {
            let Some(it) = over[p].or_else(|| matches(dates)) else { continue };
            let within_me = me.is_none_or(|me| me.0 <= it.0 && it.1 <= me.1);
            let nested = me.is_some_and(|me| within_me || it.0 <= me.0 && me.1 <= it.1);
            // at the same time, of other clubs: two stages with the days of one within the other's, and two tables of a league
            // the later of which begins in the first quarter of the other's days, or in its first week; or without dates to
            // say when
            let together = me.is_none_or(|me| {
                let (first, second) = (me.min(it), me.max(it));
                (second.0 - first.0) * 4 <= (first.1 - first.0).max(24)
            });
            if nested && p > 0 && first > 0 || league && is_table(p) && is_table(first) && together {
                continue;
            }
            r.taken.extend(dates.iter().flat_map(|d| [d[1], d[2]]));
            // from its first draw to the end of its ties; one still to be made has its room only within these days
            let (from, to) = match dates.iter().map(|d| d[0]).min().zip(dates.iter().map(|d| d[3]).max()) {
                Some(days) => days,
                None if within_me => it,
                None => continue,
            };
            // by the days, or in the order of the file: the main table before what is played within its days
            if me.filter(|_| !nested).map_or(p < first, |me| it < me) {
                let start = to.plus(r.rest.max(1) + 1);
                if start > r.start {
                    (r.start, after) = (start, Some(p));
                }
                r.setup = r.setup.max(Some(to)); // the draw comes after it too
            } else {
                // with the rest after the replays too
                let end = dates.iter().map(|d| d[1].plus(-r.rest)).fold(from, Ord::min).plus(-1 - replays);
                if end < r.end {
                    (r.end, before) = (end, Some(p));
                }
                r.close = r.close.map(|c| c.min(end));
            }
        }
        let part = |p: usize| if p == 0 { "calendar".to_string() } else if p > stages.len() { "playoff".to_string() } else { format!("stages.{}", p - 1) };
        let after = after.map(part).map(|p| say!(lang, " The first of the days comes after {p}.", " O primeiro dos dias vem depois de {p}."));
        let before = before.map(part).map(|p| say!(lang, " The last of the days comes before {p}.", " O último dos dias vem antes de {p}."));
        Ok((r, after.into_iter().chain(before).collect()))
    };

    let mut out = file.clone();
    // a stage only the season's variants have
    let own = file.get("stages").arr();
    if stages.len() > own.len() {
        out.set("stages", [own, &stages[own.len()..]].concat());
    }
    let put = |out: &mut Json, path: &str, rounds: Json| {
        out.set(path, rounds);
        uncover(out, path, season);
    };

    if league {
        let list = rounds::calendar(now.get("calendar"), season).ok().flatten().unwrap_or_default();
        let list: Vec<Json> = list.iter().map(|r| r.json.clone()).collect();
        let mut made = None;
        if list.is_empty() && has(now, "generator") {
            let (r, short) = request(None, 0..=0, &parts).map_err(named)?;
            Stage::League(r.rounds).ties(lang).map_err(named)?;
            made = Some(to_json(&generate(&r).map_err(|e| named(e + &short))?));
        } else if !list.is_empty() && has(now, "conflicts") {
            made = Some(settle(&list, &request(None, 0..=0, &parts).map_err(named)?.0)).filter(|settled| *settled != list).map(Json::from);
        }
        if let Some(rounds) = made {
            let mut calendar = now.get("calendar").clone();
            calendar.set("rounds", rounds);
            ["christmas", "after_christmas", "segments", "by_legs"].iter().for_each(|k| {
                calendar.remove(k);
            });
            parts[0] = calendar_dates(&calendar, season);
            put(&mut out, "calendar", calendar);
        }
    }

    // the stages to make: the ones with `dates` of their own, then the others, with the ones beside them in the file
    let (mut windows, mut runs, mut open): (Vec<Vec<usize>>, Vec<Vec<usize>>, bool) = Default::default();
    for (i, stage) in stages.iter().enumerate().filter(|(_, s)| plays(s)) {
        let named = |e: String| named(format!("stages.{i}: {e}"));
        let made = has(stage, "generator") || (!league && has(now, "generator"));
        if parts[i + 1].is_empty() {
            if made && has(stage, "dates") {
                windows.push(vec![i]);
            } else if made {
                if !open {
                    runs.push(Vec::new());
                }
                if let Some(run) = runs.last_mut() {
                    run.push(i);
                }
            }
            open = made && !has(stage, "dates");
            continue;
        }
        open = false;
        let bare = stage.get("rounds").arr().iter().filter(|v| v.arr().is_empty() && day_of(game(v), year).is_err()).count();
        if made && bare > 0 {
            return Err(named(say!(lang, "rounds without a date: {bare}; give one to all, or to none and the generator makes them",
                "rodadas sem data: {bare}; dê uma a todas, ou a nenhuma e o gerador as faz")));
        }
        if has(stage, "conflicts") || has(now, "conflicts") {
            let (r, _) = request(Some(i), i + 1..=i + 1, &parts).map_err(named)?;
            let mut dates = Vec::new();
            for k in LISTS {
                let list = stage.at(k).arr();
                let settled: Json = if list.iter().any(|v| !v.arr().is_empty()) {
                    list.iter().map(|v| settle(v.arr(), &r).into()).collect::<Vec<Json>>().into()
                } else {
                    settle(list, &r).into()
                };
                dates.extend(dated(&settled, year));
                if settled.arr() != list {
                    put(&mut out, &format!("stages.{i}.{k}"), settled);
                }
            }
            parts[i + 1] = dates;
        }
    }
    for run in windows.into_iter().chain(runs) {
        let in_run = |e: String| named(format!("stages.{}: {e}", run.iter().map(usize::to_string).collect::<Vec<_>>().join("+")));
        if let Some(i) = run.iter().find(|&&i| run.len() > 1 && has(&stages[i], "generator")) {
            return Err(in_run(say!(lang, "stage {i} has a generator of its own and no dates of its own, and the ones beside it have none either",
                "a fase {i} tem gerador próprio e não tem datas próprias, e as vizinhas também não têm")));
        }
        let mut what = Vec::new();
        for &i in &run {
            let stage = match is_table(i + 1) {
                true => Stage::League(Request::read(&[&stages[i], now], nation, year, lang).map_err(in_run)?.rounds),
                false => Stage::Cup(stages[i].get("rounds").arr()),
            };
            stage.ties(lang).map_err(|e| named(format!("stages.{i}: {e}")))?;
            what.push(stage);
        }
        let (r, short) = request((run.len() == 1).then_some(run[0]), run[0] + 1..=run[run.len() - 1] + 1, &parts).map_err(in_run)?;
        for (&i, rounds) in run.iter().zip(r.lay(&what).map_err(|e| in_run(e + &short))?) {
            parts[i + 1] = dated(&rounds, year);
            put(&mut out, &format!("stages.{i}.rounds"), rounds);
            // the lists by group are empty, and the engine looks at them first
            for k in ["rounds_by_group", "rounds_by_group_half"].map(|k| format!("stages.{i}.{k}")) {
                out.remove(&k);
                uncover(&mut out, &k, season);
            }
        }
    }
    Ok(out)
}

/// The files of a set of competitions with the season's dates in them (`fill`), each clear of the written dates of all
/// that have clubs in common with it and of the ones made before it, in the order given. The television days made here give
/// way to the matches made after them.
pub fn fill_all(files: &[&Json], nation: &Json, year: i32, lang: Lang) -> Vec<Result<Json, String>> {
    let set: Vec<&Json> = files.iter().copied().chain([nation]).collect();
    let clubs: Vec<Clubs> = files.iter().map(|f| Clubs::of(&in_season(f, year), &set)).collect();
    let mut days: Vec<Vec<Day>> = files.iter().map(|f| days_of(f, year)).collect();
    let others = |i: usize, days: &[Vec<Day>]| -> Vec<Day> {
        (0..files.len()).filter(|&j| j != i && clubs[i].share(&clubs[j])).flat_map(|j| days[j].iter().copied()).collect()
    };
    let mut out: Vec<Result<Json, String>> = files.iter().enumerate().map(|(i, file)| {
        let made = fill(file, nation, year, &others(i, &days), lang)?;
        days[i] = days_of(&made, year);
        Ok(made)
    }).collect();
    for (i, (file, made)) in files.iter().zip(&mut out).enumerate() {
        let Ok(made) = made else { continue };
        let (written, others) = (parts_of(&in_season(file, year), year), others(i, &days));
        for p in 0..=made.get("stages").arr().len() {
            let stage = p.checked_sub(1).map(|i| (format!("stages.{i}.rounds"), made.get("stages").arr()[i].clone()));
            let (list, stage) = stage.map_or(("calendar.rounds".to_string(), None), |(list, stage)| (list, Some(stage)));
            // the ones the file had stay as they are
            if written.get(p).is_some_and(|dates| !dates.is_empty()) || made.at(&list).is_null() {
                continue;
            }
            let from: Vec<&Json> = stage.iter().chain([*file]).collect();
            let rest = Request::read(&from, nation, year, lang).map_or(DEFAULT_REST, |r| r.rest);
            for v in made.at_mut(&list).and_then(Json::arr_mut).into_iter().flatten().filter(|v| v.has("tv")) {
                let Ok(day) = day_of(v, year) else { continue };
                if let Some(tv) = v.at_mut("tv").and_then(Json::arr_mut) {
                    tv.retain(|t| index(weekday(t.get("weekday"))).map(|w| day.nearest(w))
                        .is_none_or(|on| on == day || others.iter().all(|&o| (o - on).abs() > rest)));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A day as a round that does not move.
    fn r_json(day: Day) -> Json {
        let (d, m, y) = day.date();
        json(&format!(r#"{{"date": "{d:02}/{m:02}", "year": {}, "weekday": "{}", "slot": "evening"}}"#, y - 2001, WEEKDAYS[day.weekday() as usize]))
    }

    fn json(text: &str) -> Json {
        Json::parse(text).unwrap_or_else(|e| panic!("{e}: {text}"))
    }

    /// The day of a "18/08/2001".
    fn on(date: &str) -> Day {
        let v: Vec<i32> = date.split('/').map(|n| n.parse().unwrap()).collect();
        Day::new(v[0], v[1], v[2])
    }

    fn text(days: impl IntoIterator<Item = Day>) -> String {
        days.into_iter().map(|d| format!("{} {d}", WEEKDAYS[d.weekday() as usize])).collect::<Vec<_>>().join(", ")
    }

    fn request(file: &Json, nation: &Json, year: i32) -> Request {
        Request::read(&[file], nation, year, Lang::En).unwrap_or_else(|e| panic!("{e}"))
    }

    /// A file of the original library.
    fn library(id: &str) -> Json {
        json(LIBRARY.iter().find(|f| f.0 == id).unwrap_or_else(|| panic!("{id}")).1)
    }

    /// A nation with the season of the English.
    fn england() -> Json {
        json(r#"{"identity": {"continent": "europe"},
            "season": {"start": "10/08", "start_weekday": "fri", "end": "24/05", "end_weekday": "fri"}}"#)
    }

    /// The same numbers every time (xorshift).
    struct Rng(u64);

    impl Rng {
        /// 0 to `n` - 1.
        fn below(&mut self, n: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 16) as usize % n
        }
    }

    /// A season at random in a window of up to `window` days: weekdays, rest, breaks, banned and national-team dates and
    /// other competitions.
    fn season(rng: &mut Rng, window: usize) -> Request {
        let year = 1990 + rng.below(80) as i32;
        let start = Day::new(2 + rng.below(27) as i32, 1 + rng.below(12) as i32, year);
        let mut weekdays: Vec<u8> = (0..7).collect();
        for i in 1..7 {
            weekdays.swap(i, rng.below(i + 1));
        }
        let mut spans = |most: usize, days: usize| -> Vec<(Day, Day)> {
            (0..rng.below(most + 1)).map(|_| {
                let from = start.plus(rng.below(window) as i32);
                (from, from.plus(rng.below(days) as i32))
            }).collect()
        };
        let (breaks, banned, national, taken) = (spans(2, 15), spans(3, 2), spans(4, 3), spans(5, 1));
        let main = rng.below(4);
        Request {
            year,
            first: start.plus(-20 - rng.below(60) as i32),
            start,
            end: start.plus(rng.below(window) as i32),
            rounds: 1 + rng.below(1 + window / 5),
            weekdays: weekdays[..main].to_vec(),
            midweek: weekdays[main..main + 1 + rng.below(3)].to_vec(),
            rest: rng.below(5) as i32,
            draw_days: 1 + rng.below(20) as i32,
            breaks,
            banned,
            national,
            on_national: [Policy::Keep, Policy::NextFreeDay][rng.below(2)],
            taken: taken.into_iter().map(|t| t.0).collect(),
            lang: [Lang::En, Lang::Pt][rng.below(2)],
            ..request(&json(r#"{"dates": {"start": "02/01", "end": "31/12"}}"#), &Json::Null, year)
        }
    }

    /// Whether the request leaves the day to a match, by its own words.
    fn allowed(r: &Request, day: Day) -> bool {
        let outside = |spans: &[(Day, Day)]| spans.iter().all(|s| day < s.0 || day > s.1);
        day >= r.start && day <= r.end && outside(&r.breaks) && outside(&r.banned)
            && (r.on_national == Policy::Keep || outside(&r.national)) && r.taken.iter().all(|&t| (t - day).abs() > r.rest)
    }

    /// The days left to matches on the weekdays of the lists.
    fn days_on(r: &Request, lists: &[&[u8]]) -> Vec<Day> {
        let days = (0..=r.end - r.start).map(|k| r.start.plus(k));
        days.filter(|&d| lists.iter().any(|l| l.contains(&d.weekday())) && allowed(r, d)).collect()
    }

    /// The most rounds the days hold: each on the first it can be.
    fn most(days: &[Day], rest: i32) -> usize {
        let mut last: Option<Day> = None;
        days.iter().filter(|&&d| {
            let holds = last.is_none_or(|l| d - l > rest);
            last = if holds { Some(d) } else { last };
            holds
        }).count()
    }

    /// The dates of a season's list: its days that season, and in the next 30 each on its weekday, up to 3 days from the
    /// date, with the same days between two of them or 7 more.
    fn check_every_season(dates: &[&Json], days: &[Day], year: i32) {
        let read = |y: i32| -> Vec<Day> { dates.iter().map(|v| day_of(v, y).unwrap()).collect() };
        assert_eq!(read(year), days);
        for y in year + 1..=year + 30 {
            let again = read(y);
            for (v, (a, b)) in dates.iter().zip(again.iter().zip(days)) {
                let (d, m) = day_month(v.get("date")).unwrap();
                assert!(a.weekday() == b.weekday() && (*a - Day::new(d, m, y + v.get("year").int().unwrap() as i32)).abs() <= 3);
            }
            for (a, b) in again.windows(2).zip(days.windows(2)) {
                let more = (a[1] - a[0]) - (b[1] - b[0]);
                assert!(more == 0 || more == 7, "{y}: {} for {}", text(a.to_vec()), text(b.to_vec()));
            }
        }
    }

    /// The days after a 29 February of the season are written a day later, and those of a season after it as they are.
    #[test]
    fn written_dates() {
        let of = |days: [&str; 4], first: &str, year| days.map(|d| written(on(d), on(first), year)).map(|((d, m), y)| format!("{d}/{m} {y}"));
        assert_eq!(of(["18/08/2003", "28/02/2004", "29/02/2004", "16/05/2004"], "25/05/2003", 2003), ["18/8 0", "28/2 1", "1/3 1", "17/5 1"]);
        assert_eq!(of(["14/08/2004", "31/12/2004", "28/02/2005", "15/05/2005"], "25/05/2004", 2004), ["14/8 0", "31/12 0", "28/2 1", "15/5 1"]);
    }

    /// The copy of the original's national-team dates against the engine's table.
    #[test]
    fn the_national_team_dates_are_the_engines() {
        let source = include_str!("../../rust/src/motor/comp/friendly.rs");
        let table = source.split_once("const INTERNATIONAL_DATES:").unwrap().1.split_once("];").unwrap().0;
        let mut theirs: Vec<(String, NationalDate)> = table.lines().filter(|l| l.contains("KEY_CONTINENT_")).map(|l| {
            let f: Vec<&str> = l.trim().trim_start_matches('(').split(", ").collect();
            let n = |i: usize| f[i].parse::<i32>().unwrap();
            (f[4].trim_start_matches("KEY_CONTINENT_").to_lowercase(), (n(0) as u8, n(1), n(2) + 1, n(3)))
        }).collect();
        assert_eq!(theirs.len(), 110);
        theirs.sort();
        theirs.dedup();
        let ours = NATIONAL_TEAM_DATES.iter().flat_map(|(c, t)| t.iter().map(|d| (c.to_string(), *d)));
        let mut ours: Vec<(String, NationalDate)> = ours.collect();
        ours.sort();
        assert_eq!(ours, theirs);
    }

    /// Every calendar of the original library, in the seasons 1995 to 2059: each round read and written again has the
    /// members of the file.
    #[test]
    fn the_library_is_read_without_loss() {
        let mut seen = 0;
        for (id, file) in LIBRARY.iter().map(|(id, t)| (id, json(t))) {
            let variants = file.get("variants").arr().iter().chain(file.get("by_club_count").members().iter().map(|m| &m.1));
            for calendar in [&file].into_iter().chain(variants).map(|v| v.get("calendar")) {
                let legs = calendar.get("by_legs").members().iter().map(|(legs, _)| legs.parse().unwrap()).chain([0]);
                for season in legs.flat_map(|legs| (1995..2060).map(move |year| Season { year, legs, ..Season::default() })) {
                    let list = rounds::calendar(calendar, &season).unwrap_or_else(|e| panic!("{id} {}: {e}", season.year)).unwrap_or_default();
                    let rounds = rounds_in(calendar, &season);
                    assert_eq!(rounds.len(), list.len(), "{id} {}", season.year);
                    for ((v, again), r) in list.iter().map(|r| r.json).zip(to_json(&rounds).arr()).zip(&rounds) {
                        assert_eq!(v.members().len(), again.members().len(), "{id}");
                        assert!(v.members().iter().all(|(k, x)| again.get(k) == x), "{id}: {}", v.text());
                        assert!(r.weekday.is_none_or(|w| w == r.day.weekday()));
                    }
                    seen += rounds.len();
                }
            }
        }
        assert!(seen > 100_000, "{seen}");
    }

    /// The seasons of the English Premier Division as the original has them, with the year-end block of each.
    #[test]
    fn the_english_seasons() {
        let file = library("eng_prm");
        let days = |year| rounds_of(file.get("calendar"), year).iter().map(|r| r.day).collect::<Vec<_>>();
        let year_end = |year| text(days(year).into_iter().filter(|d| (Day::new(24, 12, year)..=Day::new(3, 1, year + 1)).contains(d)));
        assert_eq!((days(2001).len(), text([days(2001)[0], days(2001)[37]])), (38, "sat 18/08/2001, sun 19/05/2002".into()));
        assert_eq!(year_end(2001), "wed 26/12/2001, sat 29/12/2001, tue 01/01/2002");
        assert_eq!(year_end(2003), "sat 27/12/2003, tue 30/12/2003, sat 03/01/2004");
        // the Irish calendar is chosen by the legs, which the calendar alone does not say
        let irish = library("ire_prm");
        assert_eq!((league_rounds(&irish, 2001).len(), rounds_of(irish.get("calendar"), 2001).len()), (34, 36));
        // and the Spanish have another in the even years
        let spanish = library("spa_first");
        let [odd, even] = ["calendar", "variants.0.calendar"].map(|k| rounds_of(spanish.at(k), 2002));
        assert!(league_rounds(&spanish, 2002) == even && even != odd);
    }

    #[test]
    fn the_parts_of_a_calendar() {
        let r = |date: &str, year: i32| format!(r#"{{"date": "{date}", "year": {year}, "weekday": "sat", "slot": "afternoon"}}"#);
        let days = |calendar: &str, year| text(rounds_of(&json(calendar), year).iter().map(|r| r.day));
        // the case: the days from 1 December to the round, and one more, less `adjust`
        let calendar = format!(
            r#"{{"rounds": [{}, {}], "after_christmas": [{}], "christmas": {{"reference": 1, "adjust": 19, "cases": {{"3": [{}], "2": []}}}}}}"#,
            r("15/12", 0), r("22/12", 0), r("05/01", 1), r("29/12", 0));
        assert_eq!(days(&calendar, 2001), "sat 15/12/2001, sat 22/12/2001, sat 29/12/2001, sat 05/01/2002");
        assert_eq!(days(&calendar, 2002), "sat 14/12/2002, sat 21/12/2002, sat 04/01/2003");
        assert_eq!(days(&calendar, 2003), "", "20/12/2003 is the case 1, which the file does not have");
        let january = calendar.replace("22/12", "01/01").replacen(r#""year": 0"#, r#""year": 1"#, 2).replace(r#""adjust": 19"#, r#""adjust": 31"#);
        assert_eq!(days(&january, 2003), "", "03/01/2004, the case 3 by its number, is not in the season's December");
        assert_eq!(days(&format!(r#"{{"rounds": [{}], "segments": null, "christmas": null}}"#, r("15/12", 0)), 2001), "sat 15/12/2001");
        // the Irish midweek round, when the Sunday nearest to 26 December is the 24th or the 25th
        let irish = format!(
            r#"{{"rounds": [{}], "christmas": {{"mode": "irish_christmas_midweek", "cases": {{"midweek": [{}], "default": []}}}}}}"#,
            r("15/12", 0), r("29/12", 0));
        assert_eq!([2001, 2004, 2005, 2006].map(|y| rounds_of(&json(&irish), y).len()), [1, 1, 2, 2]);
        // the Norwegian parts, by the days between two dates
        let parts = format!(
            r#"{{"segments": [{{"rounds": [{}]}}, {{"choose": {{"first": {}, "second": {{"date": "01/01", "year": 1}}, "below": 12, "near": [{}], "far": [{}]}}}}]}}"#,
            r("15/12", 0), r("22/12", 0), r("29/12", 0), r("05/01", 1));
        assert_eq!(days(&parts, 2001), "sat 15/12/2001, sat 29/12/2001");
        assert_eq!(days(&parts, 2003), "sat 13/12/2003, sat 03/01/2004");
        // the rounds after the year end without a block for it, and the ones for the legs of the league
        assert_eq!(days(&format!(r#"{{"rounds": [{}], "after_christmas": [{}]}}"#, r("15/12", 0), r("05/01", 1)), 2001), "sat 15/12/2001, sat 05/01/2002");
        let by_legs = json(&format!(r#"{{"rounds": [{}], "by_legs": {{"3": {{"rounds": [{}]}}}}}}"#, r("15/12", 0), r("22/12", 0)));
        let days_with = |legs| text(rounds_in(&by_legs, &Season { year: 2001, legs, ..Season::default() }).iter().map(|r| r.day));
        assert_eq!([2, 3].map(days_with), ["sat 15/12/2001", "sat 22/12/2001"]);
        // one round that cannot be read and the engine keeps the code's calendar
        for bad in [r#""date": "32/08", "slot": 1"#, r#""date": "18/08""#, r#""date": "18/08", "slot": "noon""#,
            r#""date": "18/08", "slot": 1, "weekday": "sab""#, r#""date": "18/08", "slot": 1, "year": 6"#,
            r#""date": "18/08", "slot": 1, "tv": [{"weekday": "sun"}]"#] {
            assert_eq!(rounds_of(&json(&format!(r#"{{"rounds": [{}, {{{bad}}}]}}"#, r("15/12", 0))), 2001), [], "{bad}");
        }
        assert_eq!(days(r#"{"rounds": [{"date": "18/08", "slot": 2, "weekday": 6}, {"date": "18/08", "slot": 2}, {"date": "19/08", "slot": 2, "weekday": -1}]}"#, 2001),
            "sun 19/08/2001, sat 18/08/2001, sun 19/08/2001", "the places in the lists, and dates that do not move");
    }

    /// Every place a day is written in, and the days of the two legs.
    #[test]
    fn the_days_of_a_file() {
        let r = |date: &str| format!(r#"{{"date": "{date}", "year": 0, "weekday": null, "slot": "evening"}}"#);
        let tie = |date: &str, pairing: &str| format!(r#"{{"draw": {}, "match": {}, "pairing": {pairing}}}"#, r("01/07"), r(date));
        let file = json(&format!(r#"{{"calendar": {{"rounds": [{}], "by_stage": {{"-2": [{}]}}}}, "stages": [{{"rounds": [{}, {{"match": null}}]}},
            {{"rounds_by_group": [[{}], [{}]]}}, {{"rounds_by_group_half": [[{}], [{}]]}}, {{"rounds": 14}},
            {{"groups_built_by": {{"rounds": [{}]}}}}], "playoff": {{"rounds": [{}]}}}}"#, r("01/08"), r("02/08"), tie("03/08", "[1, 1, 9]"),
            r("04/08"), r("05/08"), r("05/08"), r("06/08"), r("07/08"), tie("08/08", "[0, 2, 14]")));
        assert_eq!(days_of(&file, 2001), (1..=8).chain([22]).map(|d| Day::new(d, 8, 2001)).collect::<Vec<_>>());
    }

    /// The rounds a table or a stage takes, by its words, against the ones written in the original library. Seven differ (the
    /// leagues in parts, the one that splits, the lists with rounds to spare and the one that does not say its legs): by their ids, the original's.
    #[test]
    fn the_rounds_of_the_library() {
        for by_id in [false, true] {
            let (mut same, mut others, mut unsaid) = (0, Vec::new(), 0);
            for (id, mut file) in LIBRARY.iter().map(|(id, t)| (id, in_season(&json(t), 2001))).filter(|(_, f)| f.get("kind").str() == Some("competition")) {
                assert!(by_id || file.remove("id"));
                let league = file.at("class.type").str() == Some("league");
                let mut see = |id: String, stage: Option<&Json>, written: usize| {
                    let from: Vec<&Json> = stage.into_iter().chain([&file]).collect();
                    match Request::read(&from, &england(), 2001, Lang::En).unwrap().rounds {
                        _ if written == 0 => {}
                        0 => unsaid += 1,
                        n if n == written => same += 1,
                        n => others.push(format!("{id} {n} {written}")),
                    }
                };
                see(id.to_string(), None, if league { rounds_in(file.get("calendar"), &Season::of(&file, 2001)).len() } else { 0 });
                for (i, stage) in file.get("stages").arr().iter().enumerate().filter(|(_, s)| matches!(s.get("type").str(), Some("league" | "groups"))) {
                    let lists = ["rounds", "rounds_by_group.0", "rounds_by_group_half.0"].map(|k| stage.at(k));
                    see(format!("{id}.{i}"), Some(stage), lists.iter().map(|l| l.arr().len()).max().unwrap_or(0));
                }
            }
            others.sort();
            let differ = ["afc_champions_cup.1 6 3", "aus_nsl 39 24", "aus_nsl.0 5 10", "gre_cup.0 3 6", "gre_second 26 30", "rus_first 34 36", "sco_prm 33 38"];
            assert_eq!(others, if by_id { &[][..] } else { &differ[..] });
            assert!(same > 100 && unsaid < if by_id { 1 } else { 60 }, "{same} {unsaid}");
        }
        // the player's own clubs or legs count again
        let mut greek = library("gre_second");
        for (path, value, rounds) in [("table.prize_share", 1, 30), ("rules.legs", 4, 52), ("table.clubs", 12, 22)] {
            greek.set(path, value as i64);
            assert_eq!(request(&greek, &england(), 2001).rounds, rounds, "{path}");
            greek = library("gre_second");
        }
        // the original's of the season: the Scottish list of 1999 has 35
        assert_eq!([1999, 2001].map(|year| request(&library("sco_prm"), &england(), year).rounds), [35, 38]);
    }

    /// Leagues at random: every round on a day the request leaves, in order and with the rest between them; a midweek day
    /// only when the others are not enough, and an error only when no choice of days has every round.
    #[test]
    fn leagues_at_random() {
        let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
        let (mut made, mut refused, mut midweek) = (0, 0, 0);
        for _ in 0..4000 {
            let window = [20, 120, 400][rng.below(3)];
            let r = season(&mut rng, window);
            let (main, all) = (days_on(&r, &[&r.weekdays]), days_on(&r, &[&r.weekdays, &r.midweek]));
            let fit = most(&all, r.rest);
            let rounds = match generate(&r) {
                Ok(rounds) => rounds,
                Err(e) => {
                    let said = [format!("rounds to place from {} to {}: {}; that fit: {fit}.", r.start, r.end, r.rounds),
                        format!("rodadas a marcar de {} a {}: {}; cabem: {fit}.", r.start, r.end, r.rounds)];
                    assert!(fit < r.rounds && e.starts_with(&said[r.lang as usize]), "{e}");
                    refused += 1;
                    continue;
                }
            };
            let days: Vec<Day> = rounds.iter().map(|x| x.day).collect();
            assert_eq!(days.len(), r.rounds);
            assert!(days.iter().all(|d| all.contains(d)) && days.windows(2).all(|d| d[1] - d[0] > r.rest), "{}", text(days));
            assert_eq!(problems(&rounds, &r), []);
            if most(&main, r.rest) >= r.rounds {
                assert!(days.iter().all(|d| main.contains(d)));
                assert!(days.last() == main.last() && (days.len() == 1 || days[0] == main[0]));
            } else {
                midweek += 1;
            }
            let list = to_json(&rounds);
            check_every_season(&list.arr().iter().collect::<Vec<_>>(), &days, r.year);
            assert_eq!(rounds_of(&object([("rounds", list)]), r.year), rounds);
            made += 1;
        }
        assert!(made > 1000 && refused > 500 && midweek > 300, "{made} {refused} {midweek}");
    }

    /// Small seasons, against every choice of days: none has the ends nearer the first and the last days, or else fewer
    /// midweek days, or else days higher in their lists.
    #[test]
    fn no_better_choice() {
        fn each(days: &[Day], n: usize, rest: i32, chosen: &mut Vec<Day>, see: &mut dyn FnMut(&[Day])) {
            if chosen.len() == n {
                return see(chosen);
            }
            for (i, &d) in days.iter().enumerate() {
                if chosen.last().is_none_or(|&l| d - l > rest) {
                    chosen.push(d);
                    each(&days[i + 1..], n, rest, chosen, see);
                    chosen.pop();
                }
            }
        }
        let mut rng = Rng(0x1234_5678_9abc_def1);
        let mut seen = 0;
        for _ in 0..800 {
            let r = Request { rounds: 1 + rng.below(4), ..season(&mut rng, 22) };
            let Ok(rounds) = generate(&r) else { continue };
            let all = days_on(&r, &[&r.weekdays, &r.midweek]);
            let main = Some(days_on(&r, &[&r.weekdays])).filter(|m| !m.is_empty()).unwrap_or(all.clone());
            let cost = |days: &[Day]| {
                let first = if days.len() > 1 { (days[0] - main[0]).abs() } else { 0 };
                let off = first + (days[days.len() - 1] - main[main.len() - 1]).abs();
                let place = |l: &[u8], d: &Day| l.iter().position(|&w| w == d.weekday());
                let midweek = days.iter().filter(|d| place(&r.weekdays, d).is_none()).count();
                (off, midweek, days.iter().filter_map(|d| place(&r.weekdays, d).or(place(&r.midweek, d))).sum::<usize>())
            };
            let mut best: Option<(i32, usize, usize)> = None;
            each(&all, r.rounds, r.rest, &mut Vec::new(), &mut |days| best = best.into_iter().chain([cost(days)]).min());
            let days: Vec<Day> = rounds.iter().map(|x| x.day).collect();
            assert_eq!(Some(cost(&days)), best, "{}", text(days));
            seen += 1;
        }
        assert!(seen > 200, "{seen}");
    }

    /// With a Saturday every week the rounds are as far from one another as they can be, to a week, and so are the midweek
    /// ones, once the Saturdays are all taken.
    #[test]
    fn the_rounds_are_spread() {
        let file = json(r#"{"dates": {"start": "04/08", "end": "04/05"}, "generator": {"weekdays": ["sat"], "midweek": ["wed"]}}"#);
        let mut r = request(&file, &Json::Null, 2001);
        for n in 2..=79 {
            r.rounds = n;
            let days: Vec<Day> = generate(&r).unwrap().iter().map(|x| x.day).collect();
            let midweek: Vec<Day> = days.iter().copied().filter(|d| d.weekday() == 2).collect();
            assert_eq!(midweek.len(), n.saturating_sub(40));
            let gaps = |days: &[Day]| days.windows(2).map(|d| (d[1] - d[0]) / 7).collect::<Vec<_>>();
            let gaps = gaps(if n <= 40 { &days } else { &midweek });
            assert!(gaps.is_empty() || gaps.iter().max().unwrap() - gaps.iter().min().unwrap() <= 1, "{n}: {gaps:?}");
        }
        // the one midweek round goes in the middle, and to a week without its Saturday
        let days = |r: &Request| text(generate(r).unwrap().iter().map(|x| x.day));
        (r.rounds, r.end) = (5, on("25/08/2001"));
        assert_eq!(days(&r), "sat 04/08/2001, sat 11/08/2001, wed 15/08/2001, sat 18/08/2001, sat 25/08/2001");
        (r.end, r.banned) = (on("01/09/2001"), vec![(on("18/08/2001"), on("18/08/2001"))]);
        assert_eq!(days(&r), "sat 04/08/2001, sat 11/08/2001, wed 15/08/2001, sat 25/08/2001, sat 01/09/2001");
        // the same with the midweek day after the main one
        let turned = Request { start: on("01/08/2001"), end: on("22/08/2001"), weekdays: vec![2], midweek: vec![5], banned: Vec::new(), ..r };
        assert_eq!(days(&turned), "wed 01/08/2001, wed 08/08/2001, sat 11/08/2001, wed 15/08/2001, wed 22/08/2001");

        // with some weekends closed, and only the Sunday of others, as even over the ones that are left
        let mut rng = Rng(0x0123_4567_89ab_cdef);
        for _ in 0..500 {
            let mut r = Request { weekdays: vec![5, 6], ..request(&file, &Json::Null, 2001) };
            let open: Vec<i32> = (0..40).map(|_| rng.below(4) as i32).collect();
            r.banned = (0..40).filter(|&k| open[k] < 2).map(|k| r.start.plus(7 * k as i32)).zip(open.iter().filter(|&&o| o < 2)).map(|(d, o)| (d.plus(*o), d.plus(1))).collect();
            let weeks: Vec<i32> = (0..40).filter(|&k| open[k as usize] > 0).collect();
            r.rounds = 2 + rng.below(weeks.len() - 1);
            let places: Vec<i32> = generate(&r).unwrap().iter().map(|x| weeks.binary_search(&((x.day - r.start) / 7)).unwrap() as i32).collect();
            let gaps: Vec<i32> = places.windows(2).map(|p| p[1] - p[0]).collect();
            assert!(gaps.iter().max().unwrap() - gaps.iter().min().unwrap() <= 1, "{places:?} of {weeks:?}");
        }
    }

    /// Thirty seasons of a league like the English, of one inside the year, of one with a winter break and of a second half
    /// of the season, each made from the file and read again.
    #[test]
    fn thirty_seasons() {
        let brazil = json(r#"{"identity": {"continent": "south_america"}, "season": {"start": "18/01", "end": "14/12"}}"#);
        let league = |clubs: i64, start: &str, end: &str, generator: &str| {
            let dates = object([("start", start.into()), ("end", end.into())]);
            let (table, rules) = (object([("clubs", clubs.into())]), object([("legs", 2i64.into())]));
            object([("table", table), ("rules", rules), ("dates", dates), ("generator", json(generator))])
        };
        for (nation, file, first, last) in [
            (england(), league(20, "18/08", "19/05", r#"{"midweek": ["wed"], "breaks": ["fifa_dates", {"from": "24/12", "to": "25/12"}]}"#),
                "sat 18/08/2001", "sun 19/05/2002"),
            (brazil, league(20, "15/04", "08/12", r#"{"weekdays": ["sun", "sat"], "breaks": [{"from": "10/06", "to": "10/07", "cycle_year": 0}]}"#),
                "sun 15/04/2001", "sat 08/12/2001"),
            (england(), league(18, "28/07", "20/05", r#"{"breaks": [{"from": "20/12", "to": "25/01"}]}"#), "sat 28/07/2001", "sun 19/05/2002"),
            (england(), league(10, "15/01", "20/05", r#"{"weekdays": ["sat"], "min_rest_days": 5}"#), "sat 19/01/2002", "sat 18/05/2002"),
        ] {
            for year in 2001..2031 {
                let r = request(&file, &nation, year);
                let list = to_json(&generate(&r).unwrap());
                let again = rounds_of(&object([("rounds", list.clone())]), year);
                assert_eq!((again.len(), problems(&again, &r)), (r.rounds, vec![]));
                check_every_season(&list.arr().iter().collect::<Vec<_>>(), &again.iter().map(|x| x.day).collect::<Vec<_>>(), year);
                if year == 2001 {
                    assert_eq!([text([again[0].day]), text([again[r.rounds - 1].day])], [first, last]);
                }
            }
        }
    }

    /// What a file that says little gets, and where its days fall.
    #[test]
    fn the_request() {
        let r = request(&json(r#"{"table": {"clubs": 19}}"#), &england(), 2001);
        assert_eq!(text([r.first, r.start, r.end]), "fri 25/05/2001, fri 10/08/2001, fri 24/05/2002");
        assert_eq!((r.rounds, r.rest, r.draw_days, r.weekdays, r.midweek, r.dated), (38, 2, 6, vec![5, 6], vec![2, 1], false));
        let dates = |dates: &str, nation: &Json| {
            let r = request(&json(&format!(r#"{{"dates": {dates}}}"#)), nation, 2001);
            text([r.setup, Some(r.start), Some(r.end), r.close].into_iter().flatten())
        };
        // the second half of a season that goes over the new year, unless the file says the year
        assert_eq!(dates(r#"{"setup": "20/12", "start": "12/01", "end": "20/04", "close": "30/05"}"#, &england()),
            "thu 20/12/2001, sat 12/01/2002, sat 20/04/2002, thu 30/05/2002");
        assert_eq!(dates(r#"{"year": 0, "start": "12/01", "end": "20/04"}"#, &england()), "fri 12/01/2001, fri 20/04/2001");
        assert_eq!(dates(r#"{"start": "12/01", "end": "20/04"}"#, &Json::Null), "fri 12/01/2001, fri 20/04/2001");
        assert_eq!(dates(r#"{"start": "24/05", "end": "30/05"}"#, &england()), "fri 24/05/2002, thu 30/05/2002", "the day the season ends on");
        assert_eq!(dates(r#"{"start": "25/05", "end": "30/05"}"#, &england()), "fri 25/05/2001, wed 30/05/2001");
        assert_eq!(dates(r#"{"setup": "18/08", "start": "18/08", "end": "10/08"}"#, &Json::Null), "sat 18/08/2001, sun 19/08/2001, sat 10/08/2002");
        assert_eq!(dates(r#"{"start": "12/08", "end": "12/08", "close": "12/08"}"#, &Json::Null), "sun 12/08/2001, sun 12/08/2001, sun 12/08/2001");
        // a stage's, from the start of its competition's on, built and closed with it
        let whole = json(r#"{"dates": {"setup": "10/07", "start": "10/07", "end": "15/05", "close": "20/05"}}"#);
        let of_stage = |dates: &str, nation: &Json| Request::read(&[&json(&format!(r#"{{"dates": {dates}}}"#)), &whole], nation, 2001, Lang::En);
        let stage = |dates: &str| of_stage(dates, &Json::Null).map(|r| text([r.first, r.start, r.end])).unwrap();
        assert_eq!(stage(r#"{"start": "10/07", "end": "28/08"}"#), "tue 10/07/2001, wed 11/07/2001, tue 28/08/2001");
        assert_eq!(stage(r#"{"start": "12/02", "end": "15/05"}"#), "tue 10/07/2001, tue 12/02/2002, wed 15/05/2002");
        assert_eq!(stage(r#"{"year": 0, "start": "12/02", "end": "15/05"}"#), "tue 10/07/2001, mon 12/02/2001, tue 15/05/2001");
        for (own, built) in [("", ["10/07/2001", "20/05/2002"]), (r#", "setup": "20/12", "close": "17/05""#, ["20/12/2001", "17/05/2002"])] {
            let r = of_stage(&format!(r#"{{"start": "12/02", "end": "15/05"{own}}}"#), &Json::Null).unwrap();
            assert_eq!([r.setup, r.close], built.map(|d| Some(on(d))));
        }
        for (dates, missing) in [(r#"{"start": "12/02"}"#, "end"), (r#"{"end": "12/02"}"#, "start")] {
            assert_eq!(of_stage(dates, &england()).unwrap_err(), format!("dates.{missing} is missing"), "the nation's is not the stage's");
        }

        // which may have none
        let r = Request::read(&[&json(r#"{"dates": {"start": "10/07", "end": "28/08"}}"#), &json("{}")], &Json::Null, 2001, Lang::En).unwrap();
        assert_eq!(text([r.start, r.end]), "tue 10/07/2001, tue 28/08/2001");
        // the day after the season before, in the year before when the season is inside the year
        let brazil = json(r#"{"season": {"start": "18/01", "end": "14/12"}}"#);
        assert_eq!(text([request(&json("{}"), &brazil, 2001).first]), "fri 15/12/2000");

        // the breaks, each year's or of a year of the World Cup's cycle, over the new year or not
        let file = json(r#"{"dates": {"start": "18/08", "end": "19/05"}, "generator": {"breaks": [{"from": "20/12", "to": "05/01"},
            {"date": "01/05"}, {"date": "02/03", "weekday": "sat", "cycle_year": 0}, "fifa_dates"]}}"#);
        let mut nation = england();
        nation.set("national_team_dates", vec![json(r#"{"date": "06/10", "weekday": "sat"}"#)]);
        let r = request(&file, &nation, 2001);
        for (days, inside) in [(["20/12/2001", "05/01/2002", "01/05/2002", "02/03/2002", "05/10/2001", "07/10/2001"], true),
            (["19/12/2001", "06/01/2002", "02/05/2002", "03/03/2002", "04/10/2001", "08/10/2001"], false)] {
            assert_eq!(days.map(|d| within(&r.breaks, on(d))), [inside; 6]);
        }
        assert!(!within(&request(&file, &nation, 2002).breaks, on("01/03/2003")), "2003 is not a World Cup year");
        // a break from the year before the season's, and the day before a match of the year after it
        let r = request(&json(r#"{"dates": {"start": "02/01", "end": "31/12"}, "generator": {"breaks": [{"from": "20/12", "to": "05/01"}]}}"#),
            &json(r#"{"national_team_dates": [{"date": "01/01"}]}"#), 2001);
        assert!(within(&r.breaks, on("03/01/2001")) && within(&r.national, on("31/12/2001")));
        // the original's dates, by the continent: Saturday 1 and Wednesday 5 September 2001, and none without one
        let european = [on("01/09/2001"), on("05/09/2001"), on("15/11/2000")];
        let continental = json(r#"{"identity": {"confederation": "uefa"}, "dates": {"start": "18/08", "end": "19/05"}}"#);
        for r in [request(&json("{}"), &england(), 2001), request(&continental, &Json::Null, 2001)] {
            assert!(european.iter().all(|d| r.national.contains(&(d.plus(-1), d.plus(1)))), "{:?}", r.national);
        }
        nation.set("national_team_dates", Vec::new());
        assert_eq!(request(&json("{}"), &nation, 2001).national, []);
        // Northern Ireland's Sundays
        nation.set("calendar_roles", object([("no_sunday", true.into())]));
        nation.set("banned_dates", vec![json(r#"{"from": "24/12", "to": "25/12"}"#)]);
        let r = request(&json("{}"), &nation, 2001);
        let days = (0..=r.end - r.start).map(|k| r.start.plus(k));
        assert!(days.into_iter().all(|d| within(&r.banned, d) == (d.weekday() == SUNDAY || [on("24/12/2001"), on("25/12/2001")].contains(&d))));
        let r = request(&json(r#"{"dates": {"start": "18/08", "end": "19/05", "close": "30/06"}}"#), &nation, 2001);
        assert!(within(&r.banned, on("30/06/2002")), "a Sunday a round may be postponed to");

        // the rounds of a stage: by its size, its groups or its clubs, and not by the competition's table
        let window = r#""dates": {"start": "18/08", "end": "19/05"}"#;
        let league = json(&format!(r#"{{"table": {{"clubs": 20}}, "rules": {{"legs": 4}}, {window}}}"#));
        for (stage, n) in [(r#"{"size": 4, "legs": 2}"#, 6), (r#"{"size": [4, 5], "legs": 1}"#, 5), (r#"{"clubs": 6, "legs": 1}"#, 5),
            (r#"{"clubs": "parent"}"#, 76), (r#"{"groups": [["1", "2"], ["3", "4", "5", "6"]], "pots": [["7", "8"]], "legs": 1}"#, 5), (r#"{"groups": 7}"#, 0),
            (r#"{"size": 3, "legs": 2, "play": "cruzamento"}"#, 6), (r#"{"size": 4, "play": [["1", "2"], ["2", "3"]]}"#, 5), (r#"{"size": 4, "generator": {"legs": 1}}"#, 3),
            (r#"{"round_count": 14}"#, 14), (r#"{"size": 4, "legs": 1, "round_count": 0}"#, 3), (r#"{"size": 6, "games_per_club": 8}"#, 8), (r#"{"size": 5, "legs": 1, "games_per_club": 4}"#, 5),
            (r#"{"type": "groups"}"#, 0), (r#"{"generator": {"rounds": 7}}"#, 7), (r#"{"size": 4, "count": 3, "legs": 1, "play": "outros"}"#, 8)] {
            assert_eq!(Request::read(&[&json(stage), &league], &Json::Null, 2001, Lang::En).unwrap().rounds, n, "{stage}");
        }
        // and of a table, all against all or in groups, whose clubs may be the ones it says
        for (groups, n) in [("null", 22), (r#"{"count": 0}"#, 22), (r#"{"count": 3}"#, 6), (r#"{"count": 3, "legs": 1}"#, 3), (r#"{"count": 2, "sizes": [5, 7], "legs": [2, 1]}"#, 10), (r#"{"count": 2, "cross": 1}"#, 12),
            (r#"{"count": 3, "others": 1}"#, 16), (r#"{"count": 2, "play": "cruzamento + dentro"}"#, 22), (r#"{"count": 2, "within": 1, "cross": 1}"#, 22),
            (r#"{"count": 2, "against": [["3", "2", "2", "1"], ["2", "3", "1", "3"]]}"#, 18), (r#"{"count": 2, "sizes": 6, "cross": 1}"#, 12),
            (r#"{"count": 3, "derbies": [["a", "b"]]}"#, 8), (r#"{"count": 3, "derbies": []}"#, 6)] {
            let mut file = json(&format!(r#"{{"table": {{"clubs": 12}}, "rules": {{"legs": 2}}, "groups": {groups}, {window}}}"#));
            assert_eq!(request(&file, &Json::Null, 2001).rounds, n, "{groups}");
            // the matches of each club, when every club plays in every round
            file.set("rules.games_per_club", 38i64);
            assert_eq!(request(&file, &Json::Null, 2001).rounds, if groups.contains("7") { n } else { 38 });
        }
        for (groups, n) in [("null", 22), (r#"{"count": 3}"#, 22), (r#"{"count": 3, "others": 1}"#, 48)] {
            let file = json(&format!(r#"{{"table": {{"clubs": 12, "clubs_per": "group"}}, "groups": {groups}, {window}}}"#));
            assert_eq!(request(&file, &Json::Null, 2001).rounds, n, "{groups}");
        }
        // groups that are not equal: the clubs left over go one to each; against the others, the club of the smallest has the
        // most matches, and an odd number of clubs may take a round more
        let table = |table: &str, groups: &str| json(&format!(r#"{{"id": "x", "class": {{"type": "league"}}, "table": {table}, "rules": {{"legs": 1}}, "groups": {groups}, {window}, "generator": {{}}}}"#));
        for (clubs, groups, n) in [(13, r#"{"count": 2, "within": 1}"#, 7), (16, r#"{"count": 3, "others": 1}"#, 11), (24, r#"{"count": 2, "sizes": [14, 10], "others": 1}"#, 14),
            (15, r#"{"count": 3, "others": 1}"#, 11), (5, r#"{"count": 3, "others": 1}"#, 4), (17, r#"{"count": 2, "cross": 1}"#, 9)] {
            let file = table(&format!(r#"{{"clubs": {clubs}}}"#), groups);
            assert_eq!(request(&file, &Json::Null, 2001).rounds, n, "{clubs} {groups}");
        }
        // the table whose groups are stages plays only the derbies
        let of_derbies = table(r#"{"clubs": 16, "screen": "fases"}"#, r#"{"count": 4, "within": 1, "derbies": [["a", "b"]]}"#);
        assert_eq!(request(&of_derbies, &Json::Null, 2001).rounds, 1);
        // the sizes are those of the table's clubs
        let refused = |file: &Json| [Lang::En, Lang::Pt].map(|l| fill(file, &Json::Null, 2001, &[], l).unwrap_err());
        for clubs in [12, 16] {
            assert_eq!(refused(&table(&format!(r#"{{"clubs": {clubs}}}"#), r#"{"count": 2, "sizes": [14, 10], "others": 1}"#)),
                [format!("x: groups.sizes: the groups have 24 clubs, and table.clubs says {clubs}"), format!("x: groups.sizes: os grupos têm 24 clubes, e table.clubs diz {clubs}")]);
        }
        assert_eq!(refused(&table(r#"{"clubs": 366, "clubs_per": "group"}"#, r#"{"count": 366, "others": 1}"#)),
            ["x: the clubs, the groups and the legs make 133590 rounds, more than a season has days", "x: os clubes, os grupos e os turnos dão 133590 rodadas, mais do que os dias de uma temporada"]);
        // the legs: 0 says none, and the stage's own go first
        for (stage, rules, n) in [("{}", "0", 6), (r#"{"legs": 0}"#, "1", 3), (r#"{"legs": 4}"#, "1", 12), (r#"{"legs": 0, "generator": {"legs": 3}}"#, "1", 9)] {
            let whole = json(&format!(r#"{{"rules": {{"legs": {rules}}}, {window}}}"#));
            let mut stage = json(stage);
            stage.set("size", 4i64);
            assert_eq!(Request::read(&[&stage, &whole], &Json::Null, 2001, Lang::En).unwrap().rounds, n, "{} {rules}", stage.text());
        }
    }

    /// What a stage's blocks do not say is its competition's, but for the rounds and the legs of a league's table.
    #[test]
    fn a_stage_with_blocks_of_its_own() {
        let whole = |kind: &str| json(&format!(r#"{{"class": {{"type": "{kind}"}}, "dates": {{"start": "01/09", "end": "11/05"}}, "rules": {{"legs": 1}},
            "generator": {{"weekdays": ["wed"], "midweek": [], "min_rest_days": 6, "rounds": 30, "legs": 4, "breaks": [{{"from": "20/12", "to": "05/01"}}]}},
            "conflicts": {{"banned_dates": "postpone", "national_team_dates": "keep"}}}}"#));
        let read = |stage: &str, kind: &str| Request::read(&[&json(stage), &whole(kind)], &Json::Null, 2001, Lang::En).unwrap();
        let stage = r#"{"size": 4, "generator": {"midweek": ["thu"], "min_rest_days": 3}, "conflicts": {"national_team_dates": "postpone"}}"#;
        let mut nation = england();
        nation.remove("season");
        let r = Request::read(&[&json(stage), &whole("cup")], &nation, 2001, Lang::En).unwrap();
        assert_eq!((r.weekdays, r.midweek, r.rest, r.rounds, r.on_banned, r.on_national), (vec![2], vec![3], 3, 30, Policy::Postpone, Policy::Postpone));
        assert!(within(&r.breaks, on("01/01/2002")));
        let stage = r#"{"size": 4, "generator": {"breaks": []}}"#;
        let (cup, league) = (read(stage, "cup"), read(stage, "league"));
        assert_eq!((cup.breaks.len(), league.breaks.len(), league.rest, league.weekdays), (0, 0, 6, vec![2]));
        assert_eq!((cup.rounds, league.rounds, read(r#"{"size": 4}"#, "league").rounds), (30, 3, 3));
    }

    /// The slot of the rounds on the weekdays and of the midweek ones: the file's, or by the day.
    #[test]
    fn slots() {
        let mut file = json(r#"{"table": {"clubs": 8}, "dates": {"start": "18/08", "end": "20/10"}, "generator": {"weekdays": ["sat", "sun"], "midweek": ["wed"]}}"#);
        let of = |file: &Json| -> Vec<(u8, u8)> {
            let mut all: Vec<_> = generate(&request(file, &Json::Null, 2001)).unwrap().iter().map(|r| (r.day.weekday(), r.slot)).collect();
            all.sort();
            all.dedup();
            all
        };
        assert_eq!(of(&file), [(2, 2), (5, 1)]);
        file.set("generator.slot", "evening");
        file.set("generator.midweek_slot", "morning");
        assert_eq!(of(&file), [(2, 0), (5, 2)]);
        file.set("generator.weekdays", vec!["wed".into()]);
        file.set("generator.midweek", vec!["sat".into()]);
        assert_eq!(of(&file), [(2, 2), (5, 0)]);
    }

    /// The television matches go with the rounds on the weekdays, but where their day is closed or too near another round;
    /// the last round has none.
    #[test]
    fn television() {
        let file = |rest: i64| {
            let mut v = json(r#"{"table": {"clubs": 4}, "dates": {"start": "18/08", "end": "22/09"}, "generator": {"weekdays": ["sat"],
                "tv": [{"weekday": "sun", "slot": "evening", "matches": 1}, {"weekday": "thu", "slot": "evening", "matches": 2}]}}"#);
            v.set("generator.min_rest_days", rest);
            v
        };
        let tv = |r: &Request| -> Vec<String> {
            generate(r).unwrap().iter().map(|x| x.tv.iter().map(|t| WEEKDAYS[t.weekday.unwrap() as usize]).collect::<Vec<_>>().join(" ")).collect()
        };
        // before the first Saturday the competition has not begun
        assert_eq!(tv(&request(&file(4), &Json::Null, 2001)), ["sun", "sun thu", "sun thu", "sun thu", "sun thu", ""]);
        assert_eq!(tv(&request(&file(5), &Json::Null, 2001)), ["sun", "sun", "sun", "sun", "sun", ""], "the Thursday is 5 days after");
        let mut r = request(&file(4), &Json::Null, 2001);
        r.banned = vec![(on("26/08/2001"), on("26/08/2001"))];
        r.weekdays = vec![2];
        r.midweek = vec![5];
        r.rounds = 11;
        r.rest = 2;
        assert_eq!(generate(&r).unwrap().iter().filter(|x| !x.tv.is_empty() && x.day.weekday() == 5).count(), 0, "none midweek");
    }

    /// Cups at random, with replays and two legs: each draw after the ties of the round before it, the matches on days the
    /// request leaves, and an error only when the rounds have no place.
    #[test]
    fn cups_at_random() {
        let pairing = |v: [i64; 3]| object([("pairing", v.map(Json::from).to_vec().into())]);
        assert_eq!([[0, 1, 9], [1, 1, 10], [2, 1, 3], [0, 2, 14], [1, 2, 14]].map(|p| takes(&pairing(p))), [(0, 0), (0, 17), (0, 17), (14, 14), (14, 21)]);
        let mut rng = Rng(0x2545_f491_4f6c_dd1d);
        let (mut made, mut refused) = (0, 0);
        for _ in 0..3000 {
            let window = [60, 400][rng.below(2)];
            let mut r = season(&mut rng, window);
            r.setup = [None, Some(r.start.plus(-1 - rng.below(9) as i32))][rng.below(2)];
            let rounds: Vec<Json> = (0..1 + rng.below(6)).map(|i| {
                let days = 1 + rng.below(14) as i64;
                let mut v = pairing([[0, 1, 0], [1, 1, days], [0, 2, days], [1, 2, days], [2, 1, days]][rng.below(5)]);
                v.set("draw", Json::Null);
                v.set("name", i as i64);
                v
            }).collect();
            // each round as soon as it can be: the most that have a place
            let (mut fit, mut from) = (0, r.start);
            for (second, over) in rounds.iter().map(takes) {
                let days = days_on(&r, &[&r.weekdays, &r.midweek]);
                let Some(day) = days.into_iter().find(|&d| d >= from && allowed(&r, d.plus(second))) else { break };
                from = day.plus(over + r.rest.max(1) + 1);
                fit += 1;
            }
            let made_by = match cup(&r, &rounds) {
                Ok(v) => v,
                Err(e) => {
                    let said = [format!(": {}; that fit: {fit}.", rounds.len()), format!(": {}; cabem: {fit}.", rounds.len())];
                    assert!(fit < rounds.len() && e.contains(&said[r.lang as usize]), "{e}");
                    refused += 1;
                    continue;
                }
            };
            assert_eq!((fit, cup_problems(made_by.arr(), &r)), (rounds.len(), vec![]));
            // the first draw is of the season's year, and on the day the competition is built only with matches on the next
            let built = r.setup.unwrap_or(Day::new(1, 1, r.year).plus(-1));
            let first = ["draw", "match"].map(|k| day_of(made_by.arr()[0].get(k), r.year).unwrap());
            assert!(first[0] > built || first == [built, built.plus(1)]);
            let mut over = built.plus(-1);
            let (mut dates, mut days) = (Vec::new(), Vec::new());
            for (v, was) in made_by.arr().iter().zip(&rounds) {
                let [draw, day] = ["draw", "match"].map(|k| day_of(v.get(k), r.year).unwrap());
                let (second, end) = takes(was);
                assert!(over < draw && draw < day && day - draw <= r.draw_days, "{}", text([over, draw, day]));
                assert!(allowed(&r, day) && allowed(&r, day.plus(second)));
                assert!(r.weekdays.contains(&day.weekday()) || r.midweek.contains(&day.weekday()));
                assert_eq!(v.members().iter().map(|m| m.0.as_str()).collect::<Vec<_>>(), ["draw", "match", "pairing", "name"]);
                assert!((v.get("pairing"), v.get("name")) == (was.get("pairing"), was.get("name")) && v.at("match.slot").str().is_some());
                over = day.plus(end);
                dates.extend([v.get("draw"), v.get("match")]);
                days.extend([draw, day]);
            }
            check_every_season(&dates, &days, r.year);
            made += 1;
        }
        assert!(made > 1000 && refused > 500, "{made} {refused}");
    }

    /// Rounds on a banned date and on a national-team one, with each policy.
    #[test]
    fn conflicts() {
        let nation = json(r#"{"season": {"start": "10/08", "end": "24/05"}, "banned_dates": [{"from": "01/09", "to": "02/09"}, {"date": "10/09"}],
            "national_team_dates": [{"date": "06/10", "weekday": "sat"}]}"#);
        let tv = r#"[{"weekday": "sun", "slot": "evening", "matches": 1}]"#;
        let round = |date: &str| format!(r#"{{"date": "{date}", "year": 0, "weekday": "sat", "slot": "morning", "tv": {tv}, "value": 7}}"#);
        let rounds = json(&format!("[{}]", ["25/08", "01/09", "08/09", "06/10", "13/10"].map(round).join(", ")));
        let settled = |rounds: &Json, generator: &str, banned: &str, national: &str| {
            let conflicts = object([("banned_dates", banned.into()), ("national_team_dates", national.into())]);
            let file = object([("generator", json(generator)), ("conflicts", conflicts)]);
            settle(rounds.arr(), &request(&file, &nation, 2001))
        };
        let days = |l: &[Json]| text(l.iter().map(|v| day_of(game(v), 2001).unwrap()));
        let wed = r#"{"weekdays": ["sat"], "midweek": ["wed"]}"#;
        assert_eq!(settled(&rounds, wed, "keep", "keep"), rounds.arr());
        assert_eq!(days(&settled(&rounds, wed, "next_free_day", "keep")),
            "sat 25/08/2001, mon 03/09/2001, sat 08/09/2001, sat 06/10/2001, sat 13/10/2001");
        let l = settled(&rounds, wed, "postpone", "postpone");
        assert_eq!(days(&l), "sat 25/08/2001, wed 05/09/2001, sat 08/09/2001, wed 10/10/2001, sat 13/10/2001");
        // on another weekday, the slot of that day and no television; the other members stay
        assert_eq!(l[1], json(r#"{"date": "05/09", "year": 0, "weekday": "wed", "slot": "evening", "tv": [], "value": 7}"#));
        // after the other rounds when there is no room between them, in the order of the days, and as the round was
        let l = settled(&rounds, r#"{"weekdays": ["sat"], "midweek": [], "min_rest_days": 6}"#, "postpone", "postpone");
        assert_eq!(days(&l), "sat 25/08/2001, sat 08/09/2001, sat 15/09/2001, sat 13/10/2001, sat 20/10/2001");
        assert_eq!((l[2].get("slot").str(), l[2].get("tv")), (Some("morning"), &json(tv)));
        // the rest is of the days between: three from Wednesday to Saturday are not four
        let l = settled(&rounds, r#"{"weekdays": ["sat"], "midweek": ["wed"], "min_rest_days": 3}"#, "postpone", "keep");
        assert_eq!(days(&l), "sat 25/08/2001, sat 08/09/2001, wed 12/09/2001, sat 06/10/2001, sat 13/10/2001");
        // up to the day the competition closes, or to its last day
        for (close, last) in [(r#", "close": "20/10""#, "sat 13/10/2001, sat 20/10/2001"), ("", "sat 06/10/2001, sat 13/10/2001")] {
            let file = json(&format!(r#"{{"dates": {{"start": "25/08", "end": "13/10"{close}}}, "conflicts": {{"national_team_dates": "postpone"}},
                "generator": {{"weekdays": ["sat"], "midweek": []}}}}"#));
            assert_eq!(days(&settle(&rounds.arr()[2..], &request(&file, &nation, 2001))), format!("sat 08/09/2001, {last}"));
            // a match shown on the round's own day goes with it, after `end` too
            let own = json(&rounds.text().replace("sun", "sat"));
            assert_eq!(settle(&own.arr()[2..], &request(&file, &nation, 2001))[2].get("tv"), own.at("3.tv"));
        }
        // no free day, no change
        assert_eq!(settled(&rounds, r#"{"weekdays": ["sat"], "midweek": [], "breaks": [{"from": "03/09", "to": "24/05"}]}"#, "postpone", "keep"), rounds.arr());

        // a cup's round stays before the next draw, the second leg on a free day too
        let ties = |legs: &str| json(&format!(r#"[
            {{"draw": {{"date": "25/08", "year": 0, "weekday": "sat"}}, "match": {{"date": "01/09", "year": 0, "weekday": "sat", "slot": "afternoon"}}, "pairing": {legs}}},
            {{"draw": {{"date": "04/09", "year": 0, "weekday": "tue"}}, "match": {{"date": "15/09", "year": 0, "weekday": "sat", "slot": "afternoon"}}, "pairing": [0, 1, 0]}}]"#));
        assert_eq!(days(&settled(&ties("[0, 1, 0]"), wed, "next_free_day", "keep")), "mon 03/09/2001, sat 15/09/2001");
        for (legs, policy) in [("[0, 1, 0]", "postpone"), ("[1, 1, 3]", "next_free_day"), ("[0, 2, 7]", "next_free_day")] {
            assert_eq!(settled(&ties(legs), wed, policy, "keep"), ties(legs).arr(), "no day before the draw of the 4th");
        }
        let earlier = json(&ties("[0, 1, 0]").text().replace("04/09", "03/09").replace("tue", "mon"));
        assert_eq!(settled(&earlier, wed, "next_free_day", "keep"), earlier.arr(), "nor before the draw of the 3rd");
        let last = Json::from(ties("[0, 2, 7]").arr()[..1].to_vec());
        assert_eq!(days(&settled(&last, wed, "next_free_day", "keep")), "tue 04/09/2001", "the second leg of the 3rd is on the 10th");
        // which is not after the competition closes either, and the rest counts after the one of the round above
        for (end, moved) in [("11/09", "tue 04/09/2001"), ("10/09", "sat 01/09/2001")] {
            let file = json(&format!(r#"{{"dates": {{"start": "25/08", "end": "{end}"}}, "conflicts": {{"banned_dates": "next_free_day"}}}}"#));
            assert_eq!(days(&settle(last.arr(), &request(&file, &nation, 2001))), moved, "{end}");
        }
        let below = json(r#"[{"match": {"date": "26/08", "weekday": null, "slot": "evening"}, "pairing": [0, 2, 14]},
            {"match": {"date": "10/09", "weekday": null, "slot": "evening"}, "pairing": [0, 1, 0]}]"#);
        assert_eq!(days(&settled(&below, wed, "next_free_day", "keep")), "sun 26/08/2001, wed 12/09/2001");
        // a second leg on such a date moves the round too: the 10th is banned, and the 6th of October is not a day to play
        for (first, policies, moved) in [("27/08", ["next_free_day", "keep"], "tue 28/08/2001"), ("27/08", ["postpone", "keep"], "wed 29/08/2001"),
            ("22/09", ["keep", "next_free_day"], "mon 24/09/2001"), ("22/09", ["next_free_day", "keep"], "sat 22/09/2001"), ("27/08", ["keep", "postpone"], "mon 27/08/2001")] {
            let tie = json(&format!(r#"[{{"draw": {{"date": "20/08", "weekday": null}}, "match": {{"date": "{first}", "weekday": null, "slot": "evening"}}, "pairing": [0, 2, 14]}}]"#));
            assert_eq!(days(&settled(&tie, wed, policies[0], policies[1])), moved, "{first} {policies:?}");
        }
        // the rest counts after the replays of the round that moves: over on the 22nd, it has two days before the 25th
        let mut replayed = ties("[1, 1, 3]");
        replayed.set("1.draw", json(r#"{"date": "23/09", "year": 0, "weekday": "sun"}"#));
        for (next, moved) in [("25/09", "wed 12/09/2001"), ("24/09", "sat 01/09/2001")] {
            replayed.set("1.match", json(&format!(r#"{{"date": "{next}", "year": 0, "weekday": null, "slot": "evening"}}"#)));
            let mut file = json(&format!(r#"{{"generator": {wed}, "conflicts": {{"banned_dates": "postpone"}}}}"#));
            file.set("generator.breaks", vec![json(r#"{"from": "03/09", "to": "10/09"}"#)]);
            assert_eq!(days(&settle(replayed.arr(), &request(&file, &nation, 2001))[..1]), moved, "{next}");
        }

        // the television day of a round that moved, or beside one that did, goes when it is too near another round
        let shown = |rounds: &[(&str, &str)], generator: &str| {
            let rounds = rounds.iter().map(|(date, tv)| json(&format!(
                r#"{{"date": "{date}", "year": 0, "weekday": null, "slot": "morning", "tv": [{{"weekday": "{tv}", "slot": "evening", "matches": 1}}]}}"#)));
            let l = settled(&rounds.collect::<Vec<_>>().into(), generator, "postpone", "keep");
            l.iter().map(|v| format!("{} {}", days(core::slice::from_ref(v)), v.get("tv").arr().len())).collect::<Vec<_>>()
        };
        let sat = r#"{"weekdays": ["sat"], "midweek": []}"#;
        assert_eq!(shown(&[("01/09", "mon"), ("12/09", "tue")], sat), ["sat 08/09/2001 0", "wed 12/09/2001 1"]);
        assert_eq!(shown(&[("01/09", "sun"), ("12/09", "tue")], sat), ["sat 08/09/2001 1", "wed 12/09/2001 1"]);
        assert_eq!(shown(&[("01/09", "tue"), ("13/09", "fri")], sat), ["sat 08/09/2001 0", "thu 13/09/2001 1"], "three days after its round");
        assert_eq!(shown(&[("01/09", "sun"), ("05/09", "thu")], sat), ["wed 05/09/2001 0", "sat 08/09/2001 1"], "two days before the one that moved");
        let thu = r#"{"weekdays": ["thu"], "midweek": [], "breaks": [{"from": "05/09", "to": "07/09"}]}"#;
        assert_eq!(shown(&[("25/08", "mon"), ("01/09", "sun"), ("08/09", "mon"), ("16/09", "fri")], thu),
            ["sat 25/08/2001 1", "sat 08/09/2001 1", "thu 13/09/2001 0", "sun 16/09/2001 0"], "the 10th is banned, but as it was written");
    }

    /// What a file says wrong, by the path, in the two languages, and why the rounds do not fit.
    #[test]
    fn errors() {
        let read = |file: &Json, nation: &Json, lang| Request::read(&[file], nation, 2001, lang).and_then(|r| generate(&r)).unwrap_err();
        let both = |file: &str| [Lang::En, Lang::Pt].map(|l| read(&json(file), &Json::Null, l));
        assert_eq!(both(r#"{"dates": {"start": "18/08"}}"#), ["dates.end is missing", "falta dates.end"]);
        assert_eq!(both(r#"{"dates": {"start": "31/04", "end": "19/05"}}"#),
            [r#"dates.start: "31/04" is not a date (DD/MM)"#, r#"dates.start: "31/04" não é uma data (DD/MM)"#]);
        assert_eq!(both(r#"{"dates": {"start": "18/08", "end": "19/05"}, "generator": {"min_rest_days": 15}}"#),
            ["generator.min_rest_days: 15 is not a number from 0 to 14", "generator.min_rest_days: 15 não é um número de 0 a 14"]);
        assert!(both(r#"{"dates": {"start": "18/08", "end": "19/05"}}"#)[1].starts_with("não se sabe quantas são as rodadas"));
        let league = r#"{"table": {"clubs": 20}, "dates": {"start": "18/08", "end": "23/12"}, "generator": {"weekdays": ["sat"], "midweek": [],
            "breaks": [{"from": "01/11", "to": "30/11"}]}}"#;
        assert_eq!(both(league), [
            "rounds to place from 18/08/2001 to 23/12/2001: 38; that fit: 15. What makes room, and how many then fit: \
             midweek days (29), no breaks (19). An earlier start, a later end or fewer rounds also make room.",
            "rodadas a marcar de 18/08/2001 a 23/12/2001: 38; cabem: 15. O que abre espaço, e quantas então cabem: \
             dias no meio da semana (29), sem as pausas (19). Começar antes, acabar depois ou ter menos rodadas também abre espaço."]);
        let daily = r#"{"table": {"clubs": 4}, "dates": {"start": "01/08", "end": "16/08"}, "generator": {"min_rest_days": 4,
            "weekdays": ["mon", "tue", "wed", "thu", "fri", "sat", "sun"]}}"#;
        assert!(both(daily)[0].contains("6; that fit: 4. What makes room, and how many then fit: days of rest: 2 (6)."), "{}", both(daily)[0]);

        let file = json(r#"{"table": {"clubs": 4}, "dates": {"start": "18/08", "end": "19/05"}}"#);
        for (path, value) in [("dates.year", "2"), ("dates.close", r#""30-05""#), ("dates.setup", "7"), ("generator.weekdays", r#"["sab"]"#),
            ("generator.weekdays", r#""sat""#), ("generator.midweek", "[7]"), ("generator.slot", r#""noon""#), ("generator.midweek_slot", "3"),
            ("generator.legs", "9"), ("generator.legs", "0"), ("generator.rounds", "0"), ("generator.draw_days", "0"), ("generator.tv", r#"[{"weekday": "sun"}]"#),
            ("generator.tv", "true"), ("generator.tv", r#"[{"weekday": "sun", "slot": 1, "matches": 5}]"#),
            ("generator.breaks", "{}"), ("generator.breaks.0", r#""fifa""#), ("generator.breaks.0", r#"{"from": "01/01"}"#),
            ("generator.breaks.0", r#"{"date": "01/01", "weekday": "x"}"#), ("generator.breaks.0.cycle_year", "4"), ("conflicts.banned_dates", r#""move""#),
            ("conflicts.national_team_dates", "1"), ("generator", "true"), ("generator", "[]"), ("conflicts", r#""postpone""#), ("dates", r#""18/08""#),
            ("generator.weekday", r#"["sun"]"#), ("conflicts.national", r#""keep""#), ("dates.from", r#""18/08""#), ("rules.legs", "9"), ("rules.legs", r#""2""#), ("legs", "-1")] {
            let mut bad = file.clone();
            bad.set("generator.breaks", vec![json(r#"{"date": "01/01"}"#)]);
            assert!(bad.set(path, json(value)));
            assert!(read(&bad, &Json::Null, Lang::En).starts_with(path), "{path} {}", read(&bad, &Json::Null, Lang::En));
        }
        for (path, value) in [("season.start", r#""1/13""#), ("banned_dates.0", r#"{"date": "30/02"}"#), ("national_team_dates.0", "5")] {
            let mut nation = json(r#"{"season": {"start": "10/08", "end": "24/05"}, "banned_dates": [0], "national_team_dates": [0]}"#);
            ["banned_dates", "national_team_dates"].iter().filter(|k| !path.starts_with(*k)).for_each(|k| assert!(nation.remove(k)));
            nation.set(path, json(value));
            assert!(read(&json("{}"), &nation, Lang::En).starts_with(path), "{path}");
        }
        assert_eq!(both(r#"{"generator": {"min_rest": 5}}"#).map(|e| e.split_once(" weekdays,").unwrap().0.to_string()),
            ["generator.min_rest: there is no such member, only", "generator.min_rest: esse membro não existe, só"]);

        // a long value is cut
        let long = both(&format!(r#"{{"dates": {{"start": "18/08", "end": "19/05"}}, "generator": {{"weekdays": [{}"mon"]}}}}"#, r#""ção", "#.repeat(500)));
        assert!(long.iter().all(|e| e.chars().count() < 200 && e.contains("...")), "{long:?}");

        // the national teams' dates, when something needs them and no continent says which
        let mut nation = england();
        let needs = [r#"{"generator": {"breaks": ["fifa_dates"]}}"#, r#"{"conflicts": {"national_team_dates": "postpone"}}"#,
            r#"{"identity": {"confederation": "fifa"}, "generator": {"breaks": ["fifa_dates"]}}"#].map(json);
        for continent in [Json::Null, "South America".into()] {
            nation.set("identity.continent", continent);
            for file in &needs {
                let said = [Lang::En, Lang::Pt].map(|l| Request::read(&[file], &nation, 2001, l).unwrap_err());
                assert!(said[0].starts_with("national_team_dates: ") && said[0].contains("identity.continent (africa, south_america,") && said[1].contains("e nada diz quais são"), "{said:?}");
            }
            assert_eq!(request(&json("{}"), &nation, 2001).national, [], "nothing needs them");
        }
        nation.set("national_team_dates", Vec::new());
        assert!(needs.iter().all(|file| Request::read(&[file], &nation, 2001, Lang::En).is_ok()));
    }

    /// A round where the season has a problem, each with its text.
    #[test]
    fn the_problems_of_a_season() {
        let file = json(r#"{"dates": {"start": "18/08", "end": "30/09"}, "generator": {"weekdays": ["sat"], "breaks": [{"date": "15/09"}]},
            "conflicts": {"national_team_dates": "postpone"}}"#);
        let mut nation = england();
        nation.set("banned_dates", vec![json(r#"{"date": "22/09"}"#)]);
        let mut r = request(&file, &nation, 2001);
        r.taken = vec![on("27/08/2001")];
        let round = |date: &str| object([("date", date.into()), ("weekday", Json::Null), ("slot", 1i64.into())]);
        let list = |days: &[&str]| rounds_of(&object([("rounds", days.iter().map(|d| round(d)).collect::<Vec<_>>().into())]), 2001);
        let of = |days: &[&str]| problems(&list(days), &r).into_iter().map(|(i, t)| format!("{i} {t}")).collect::<Vec<_>>();
        assert_eq!(of(&["18/08", "22/08", "30/08"]), Vec::<String>::new());
        assert_eq!(of(&["17/08", "18/08", "18/08", "10/08"]), [
            "0 17/08/2001 is outside the competition's dates (18/08/2001 to 30/09/2001)",
            "1 18/08/2001 comes too soon after 17/08/2001: days of rest: 0, the least: 2",
            "2 18/08/2001 is also the day of the round above it",
            "3 10/08/2001 is outside the competition's dates (18/08/2001 to 30/09/2001)",
            "3 10/08/2001 comes before the round above it (18/08/2001)"]);
        assert_eq!(of(&["25/08", "01/09", "15/09", "22/09"]), [
            "0 25/08/2001 is too near another competition's match (27/08/2001)",
            "1 01/09/2001 is a national-team date",
            "2 15/09/2001 is in a break",
            "3 22/09/2001 is a date the nation does not play on"]);
        // the nation's season is not a date the file states
        assert_eq!(problems(&list(&["01/08"]), &request(&json("{}"), &nation, 2001)), []);
        // a cup's: no weekday, the draw after the matches or before the last ones are over
        let ties = json(r#"[{"draw": {"date": "18/08"}, "match": {"date": "19/08", "weekday": "sun"}},
            {"draw": {"date": "19/08", "weekday": "sun"}, "match": {"date": "19/08", "weekday": "sun"}, "pairing": [0, 2, 14]},
            {"draw": {"date": "02/09", "weekday": "sun"}, "match": {"date": "08/09", "weekday": "sat"}}]"#);
        assert_eq!(cup_problems(ties.arr(), &r).into_iter().map(|(i, t)| format!("{i} {t}")).collect::<Vec<_>>(), [
            "0 the draw and the matches need a date and a weekday",
            "1 the draw (19/08/2001) is not before the matches (19/08/2001)",
            "1 02/09/2001 is a national-team date",
            "2 the draw (02/09/2001) is not after the matches of the round above it (02/09/2001)"]);
        // the rest after the round above, its second leg and its replays too
        let r = request(&json(r#"{"dates": {"start": "18/08", "end": "19/05"}, "generator": {"min_rest_days": 3}}"#), &Json::Null, 2001);
        let after = |pairing: &str, day: &str| {
            let round = |draw: &str, day: &str| json(&format!(
                r#"{{"draw": {{"date": "{draw}", "weekday": null}}, "match": {{"date": "{day}", "weekday": null}}, "pairing": {pairing}}}"#).replace("null", r#""wed""#));
            let mut ties = vec![round("27/09", "03/10"), round("18/10", "24/10")];
            for (k, d) in [("draw", on(day).plus(-1)), ("match", on(day))] {
                ties[1].set(k, r_json(d));
            }
            cup_problems(&ties, &r).into_iter().map(|(i, t)| format!("{i} {t}")).collect::<Vec<_>>()
        };
        for (pairing, over, first) in [("[0, 1, 0]", "03/10/2001", "07/10/2001"), ("[1, 1, 10]", "13/10/2001", "17/10/2001"), ("[0, 2, 14]", "17/10/2001", "21/10/2001")] {
            let too_soon = on(first).plus(-1);
            assert_eq!(after(pairing, &too_soon.to_string()),
                [format!("1 {too_soon} comes too soon after the round above it, which is over on {over}: the least days of rest: 3")]);
            assert_eq!(after(pairing, first), Vec::<String>::new());
        }
    }

    /// The days of the stage at position `i`, both legs.
    fn stage(file: &Json, i: usize, year: i32) -> Vec<Day> {
        let mut days: Vec<Day> = parts_of(&in_season(file, year), year)[i + 1].iter().flat_map(|d| [d[1], d[2]]).collect();
        days.dedup();
        days
    }

    /// The days of the main table.
    fn table(file: &Json, year: i32) -> Vec<Day> {
        parts_of(&in_season(file, year), year)[0].iter().map(|d| d[1]).collect()
    }

    fn cup_file(id: &str, generator: &str, stages: &str) -> Json {
        json(&format!(r#"{{"id": "{id}", "class": {{"type": "cup"}}, "identity": {{"nation": "eng"}}, "dates": {{"start": "01/09", "end": "11/05"}},
            "generator": {generator}, "stages": {stages}}}"#))
    }

    fn league_file(id: &str, clubs: i64) -> Json {
        json(&format!(r#"{{"id": "{id}", "class": {{"type": "league"}}, "identity": {{"nation": "eng"}}, "table": {{"clubs": {clubs}, "division": "{id}"}},
            "rules": {{"legs": 2}}, "dates": {{"start": "18/08", "end": "19/05"}}, "generator": {{"breaks": ["fifa_dates"]}}}}"#))
    }

    /// A league's file: the season's calendar in the place of the variants' in force, the written one kept but for its
    /// conflicts, and a play-off after the league.
    #[test]
    fn filling_a_league() {
        let round = |date: &str| format!(r#"{{"date": "{date}", "year": 0, "weekday": "sat", "slot": "afternoon", "tv": []}}"#);
        let mut file = league_file("x", 20);
        file.set("calendar", json(r#"{"extra": 5}"#));
        file.set("variants", json(&format!(r#"[{{"until": 2004, "calendar": {{"rounds": [], "extra": 7}}}},
            {{"from": 2005, "calendar": {{"rounds": [{}]}}}}]"#, round("25/12"))));
        file.set("by_club_count", json(r#"{"20": {"calendar": {"rounds": []}}, "18": {"calendar": {"rounds": []}}}"#));
        let made = fill(&file, &england(), 2001, &[], Lang::En).unwrap();
        assert_eq!((made.at("calendar.rounds").arr().len(), made.at("variants.0").members().len(), made.at("by_club_count.20").members().len()), (38, 1, 0));
        assert_eq!((made.at("variants.1"), made.at("by_club_count.18")), (file.at("variants.1"), file.at("by_club_count.18")));
        assert_eq!(days_of(&made, 2001), generate(&request(&file, &england(), 2001)).unwrap().iter().map(|r| r.day).collect::<Vec<_>>());
        // the type is the one the file says, or a league's with legs
        let bare = json(r#"{"id": "x", "table": {"clubs": 20}, "rules": {"legs": 2}, "dates": {"start": "18/08", "end": "19/05"}, "generator": {}}"#);
        assert_eq!(fill(&bare, &england(), 2001, &[], Lang::En).unwrap().at("calendar.rounds").arr().len(), 38);
        for (path, value) in [("rules.legs", Json::from(0i64)), ("class.type", "cup".into()), ("class.type", "League".into())] {
            let mut file = bare.clone();
            file.set(path, value);
            assert!(fill(&file, &england(), 2001, &[], Lang::En).unwrap_err().starts_with("x: generator: nothing to make: neither a league"), "{path}");
        }
        // from 2005 the variant's rounds are there
        file.remove("by_club_count");
        assert_eq!(fill(&file, &england(), 2005, &[], Lang::En).unwrap(), file);
        file.set("conflicts", object([("banned_dates", "next_free_day".into())]));
        let mut nation = england();
        nation.set("banned_dates", vec![json(r#"{"from": "24/12", "to": "25/12"}"#)]);
        let made = fill(&file, &nation, 2005, &[], Lang::En).unwrap();
        assert_eq!((text(days_of(&made, 2005)), made.at("variants.1").has("calendar")), ("mon 26/12/2005".to_string(), false));

        // the year-end block of the season, in the list
        file.set("calendar", json(&format!(
            r#"{{"rounds": [{}], "christmas": {{"reference": 0, "adjust": 19, "cases": {{"3": [{}]}}}}}}"#,
            round("22/12"), round("25/12").replace("sat", "tue"))));
        file.remove("variants");
        let made = fill(&file, &nation, 2001, &[], Lang::En).unwrap();
        assert_eq!((text(days_of(&made, 2001)), made.get("calendar").members().len()), ("sat 22/12/2001, wed 26/12/2001".into(), 1));
        // without a round to move, the block stays
        nation.remove("banned_dates");
        assert_eq!(fill(&file, &nation, 2001, &[], Lang::En).unwrap(), file);
        nation.set("banned_dates", vec![json(r#"{"from": "24/12", "to": "25/12"}"#)]);
        // a season the block does not have
        assert!(fill(&file, &nation, 2003, &[], Lang::En).unwrap_err().starts_with("x: calendar: its year-end block (christmas) or its parts (segments) have no rounds for the season of 2003"));
        // nor does the generator take the place of a calendar in parts
        file.remove("conflicts");
        file.set("calendar", json(&format!(r#"{{"segments": [{{"rounds": [{}]}}]}}"#, round("22/12"))));
        assert_eq!(fill(&file, &nation, 2001, &[], Lang::En).unwrap(), file);

        let mut file = league_file("x", 20);
        file.set("stages", json(r#"[{"type": "playoff", "rounds": [{"pairing": [0, 2, 7]}, {"pairing": [0, 1, 0]}], "dates": {"start": "10/05", "end": "02/06"},
            "generator": {"midweek": ["wed"]}}, {"type": "knockout", "rounds": [{"pairing": [0, 1, 0]}]}]"#));
        let made = fill(&file, &england(), 2001, &[], Lang::En).unwrap();
        let days = days_of(&made, 2001);
        assert_eq!((days.len(), text(stage(&made, 0, 2001))), (41, "wed 22/05/2002, wed 29/05/2002, sun 02/06/2002".into()));
        assert_eq!(made.at("stages.1"), file.at("stages.1"), "without a generator of its own");

        // a play-off with its dates written, and the league, without dates of its own, over before its draw
        file.remove("dates");
        file.set("stages", json(r#"[{"type": "playoff", "rounds": [{"draw": {"date": "02/05", "year": 1, "weekday": "thu"},
            "match": {"date": "08/05", "year": 1, "weekday": "wed", "slot": "evening"}, "pairing": [0, 1, 0]}]}]"#));
        let made = fill(&file, &england(), 2001, &[], Lang::En).unwrap();
        assert_eq!(text(table(&made, 2001).last().copied()), "sun 28/04/2002");
        // a play-off without dates comes after the league, and the league took them all
        file.set("dates", object([("start", "18/08".into()), ("end", "19/05".into())]));
        file.set("stages", json(r#"[{"type": "playoff", "rounds": [{"pairing": [0, 1, 0]}], "generator": {}}]"#));
        assert!(fill(&file, &england(), 2001, &[], Lang::En).unwrap_err().starts_with("x: stages.0: rounds to place from 22/05/2002 to 19/05/2002: 1; that fit: 0."));
        // unless it has dates of its own among the competition's, and the league is over before them
        file.set("dates.end", "02/06");
        file.set("stages.0.dates", object([("start", "20/05".into()), ("end", "02/06".into())]));
        let made = fill(&file, &england(), 2001, &[], Lang::En).unwrap();
        assert_eq!(text([*table(&made, 2001).last().unwrap(), stage(&made, 0, 2001)[0]]), "sun 19/05/2002, sun 02/06/2002");
        // so for a table that begins later, but not for one that begins with the league's: that one is of other clubs
        file.set("stages", json(r#"[{"type": "groups", "size": 4, "legs": 2, "dates": {"start": "20/04", "end": "02/06"}, "generator": {}},
            {"type": "league", "size": 20, "legs": 2, "dates": {"start": "19/08", "end": "13/04"}, "generator": {}}]"#));
        let made = fill(&file, &england(), 2001, &[], Lang::En).unwrap();
        let ends = |days: Vec<Day>| text([days[0], *days.last().unwrap()]);
        assert_eq!([table(&made, 2001), stage(&made, 0, 2001), stage(&made, 1, 2001)].map(ends),
            ["sat 18/08/2001, sun 14/04/2002", "sat 20/04/2002, sun 02/06/2002", "sun 19/08/2001, sat 13/04/2002"]);
        // nor for one without dates, over the same days; both before a play-off with dates, made here or not
        file.set("stages", json(r#"[{"type": "league", "size": 20, "legs": 2, "generator": {"breaks": ["fifa_dates"]}},
            {"type": "playoff", "rounds": [{"pairing": [0, 1, 0]}], "dates": {"start": "20/05", "end": "02/06"}}]"#));
        let made = fill(&file, &england(), 2001, &[], Lang::En).unwrap();
        assert_eq!(stage(&made, 0, 2001), table(&made, 2001));
        assert_eq!(text(table(&made, 2001).last().copied()), "sun 19/05/2002");
        // a play-off has no days among the league's, whatever its dates
        let playoff = |file: &Json, start: &str, end: &str| {
            let mut file = file.clone();
            file.set("stages", json(&format!(r#"[{{"type": "playoff", "rounds": [{{"pairing": [0, 1, 0]}}], "dates": {{"start": "{start}", "end": "{end}"}}, "generator": {{}}}}]"#)));
            fill(&file, &england(), 2001, &[], Lang::En).map(|made| text(stage(&made, 0, 2001)))
        };
        assert!(playoff(&made, "10/05", "19/05").unwrap_err().starts_with("x: stages.0: rounds to place from 22/05/2002 to 19/05/2002: 1; that fit: 0."));
        file.set("dates", object([("start", "20/08".into()), ("end", "19/05".into())]));
        assert_eq!(playoff(&file, "20/08", "02/06").unwrap(), "sun 02/06/2002");
    }

    /// The player's dates and generator over the original's file: its calendar stays, and an empty one in its place is made.
    #[test]
    fn over_the_originals_calendar() {
        let edit = json(r#"{"dates": {"start": "18/08", "end": "19/05"}, "generator": {"breaks": ["fifa_dates"]}}"#);
        let of = |calendar: Option<&str>| {
            let mut edit = edit.clone();
            calendar.map(|c| edit.set("calendar", json(c)));
            season::overlay(&library("eng_prm"), &edit)
        };
        assert_eq!(fill(&of(None), &england(), 2001, &[], Lang::En).unwrap(), of(None));
        for calendar in ["{}", "null", r#"{"rounds": []}"#] {
            let made = fill(&of(Some(calendar)), &england(), 2001, &[], Lang::En).unwrap();
            assert_eq!((days_of(&made, 2001).len(), text(days_of(&made, 2001).last().copied())), (38, "sun 19/05/2002".into()), "{calendar}");
            assert_eq!(fill(&made, &england(), 2001, &[], Lang::En).unwrap(), made, "a file with all its dates");
        }
    }

    /// A date or a calendar that is not read is an error with its place, and not one that is not there, for `fill` to make.
    #[test]
    fn dates_that_are_not_read() {
        let round = |date: &str| format!(r#"{{"date": "{date}", "year": 0, "weekday": "sat", "slot": "afternoon"}}"#);
        let blocks = [None, Some(("generator", json("{}"))), Some(("conflicts", json(r#"{"banned_dates": "postpone"}"#)))];
        for (calendar, said) in [("[]", "calendar: [] is not an object"), ("5", "calendar: 5 is not an object"), (r#""auto""#, r#"calendar: "auto" is not an object"#),
            (r#"{"rounds": "auto"}"#, r#"calendar.rounds: "auto" is not a list"#), (r#"{"rounds": [], "christmas": {"reference": 17, "adjust": 13}}"#, "calendar: its year-end block"),
            (&format!(r#"{{"rounds": [{}, {}]}}"#, round("25/08"), round("32/09")), r#"calendar: round 2: { "date": "32/09","#),
            (r#"{"rounds": [{"slot": 1}]}"#, r#"calendar: round 1: { "slot": 1 } is not a round the game reads"#),
            (&format!(r#"{{"rounds": [{}], "by_stage": {{"-2": [{}, {{"date": 7}}]}}}}"#, round("25/08"), round("25/08")), r#"calendar.by_stage.-2.1: { "date": 7 } is not a date"#)] {
            for block in &blocks {
                let mut file = league_file("x", 20);
                file.remove("generator");
                file.set("calendar", json(calendar));
                block.iter().for_each(|(k, v)| assert!(file.set(k, v.clone())));
                let error = fill(&file, &england(), 2001, &[], Lang::En).unwrap_err();
                assert!(error.starts_with(&format!("x: {said}")), "{error}");
            }
        }
        // in a stage, for each of its lists, and in the play-off outside them; a round without a date is one to make
        let tie = |date: &str| format!(r#"{{"draw": {{"date": "01/06", "year": 1}}, "match": {{"date": "{date}", "year": 1}}, "pairing": [0, 1, 0]}}"#);
        let cup = |list: &str| cup_file("c", "{}", &format!(r#"[{{"type": "knockout", {list}}}]"#));
        for (file, said) in [(cup(&format!(r#""rounds": [{}, {}]"#, tie("20/06"), tie("31/06/2002"))), r#"stages.0.rounds.1.match: { "date": "31/06/2002","#),
            (cup(r#""rounds": [{"draw": "01/06", "pairing": [0, 1, 0]}]"#), r#"stages.0.rounds.0.draw: "01/06" is not a date"#),
            (cup(&format!(r#""rounds_by_group": [[], [{}]]"#, round("30-09"))), r#"stages.0.rounds_by_group.1.0: { "date": "30-09","#),
            (cup(&format!(r#""groups_built_by": {{"rounds": [{}]}}"#, round("01/09").replace("sat", "sab"))), "stages.0.groups_built_by.rounds.0: "),
            (season::overlay(&cup(r#""rounds": [{"pairing": [0, 1, 0]}]"#), &json(&format!(r#"{{"playoff": {{"rounds": [{}]}}}}"#, tie("1/13")))), "playoff.rounds.0.match: ")] {
            let error = fill(&file, &england(), 2001, &[], Lang::En).unwrap_err();
            assert!(error.starts_with(&format!("c: {said}")), "{error}");
        }
        assert!(fill(&cup(r#""rounds": [{"draw": null, "match": {"slot": "evening"}, "pairing": [0, 1, 0]}]"#), &england(), 2001, &[], Lang::En).is_ok());
        // a generator with nothing to make
        for (stages, said) in [("[]", "generator: nada a fazer"), (r#"[{"rounds": [{"pairing": [0, 1, 0]}]}]"#, "generator: nada a fazer"),
            (r#"[{"type": "groups", "size": 4}, {"type": "groups", "size": 4, "display_only": 1, "generator": {}}]"#, "stages.1.generator: nada a fazer"),
            (r#"[{"type": "groups", "size": 4}, {"type": "league", "rounds_from_main": [1, 11], "generator": {}}]"#, "stages.1.generator: nada a fazer")] {
            let error = fill(&cup_file("c", "{}", stages), &england(), 2001, &[], Lang::Pt).unwrap_err();
            assert!(error.starts_with(&format!("c: {said}")), "{error}");
        }
        // but for the edition that is not played this season
        let mut other = cup_file("c", "{}", "[]");
        other.set("variants", json(r#"[{"from": 2002, "stages": [{"type": "knockout", "rounds": [{"pairing": [0, 1, 0]}]}]}]"#));
        assert_eq!(fill(&other, &england(), 2001, &[], Lang::En).as_ref(), Ok(&other));
        assert_eq!(days_of(&fill(&other, &england(), 2002, &[], Lang::En).unwrap(), 2002).len(), 1);
    }

    /// The files of the original library have all their dates: each comes back as it was.
    #[test]
    fn the_library_is_filled_already() {
        for (id, file) in LIBRARY.iter().filter(|f| !f.0.starts_with("nation:")).map(|(id, t)| (id, json(t))) {
            for year in 2001..2009 {
                assert!(fill(&file, &Json::Null, year, &[], Lang::En).as_ref() == Ok(&file), "{id} {year}");
            }
        }
    }

    /// The leagues with other tables beside the main one, of other clubs and with dates of their own, with the main one made
    /// over the nation's season: on the days of the others, not before them.
    #[test]
    fn tables_side_by_side() {
        for id in ["bel_third", "ger_regional", "spa_second_b", "por_second_b"] {
            let (was, nation) = (library(id), library(&format!("nation:{}", &id[..3])));
            let mut file = was.clone();
            file.remove("calendar");
            file.set("generator", object([]));
            for year in 2001..2031 {
                let made = fill(&file, &nation, year, &[], Lang::En).unwrap_or_else(|e| panic!("{year}: {e}"));
                let (days, other) = (table(&made, year), stage(&made, 0, year));
                assert!(days.len() == table(&was, year).len() && days[days.len() - 1] >= other[other.len() - 1].plus(-21), "{id} {year}: {} {}", text(days), text(other));
            }
        }
        // the error says what the days are cut short by
        let mut file = league_file("x", 20);
        file.set("dates.end", "02/06");
        file.set("stages", json(r#"[{"type": "league", "size": 20, "dates": {"start": "20/12", "end": "02/06"}}]"#));
        let error = fill(&file, &england(), 2001, &[], Lang::En).unwrap_err();
        assert!(error.starts_with("x: rounds to place from 18/08/2001 to 19/12/2001: 38;") && error.ends_with(" The last of the days comes before stages.0."), "{error}");
        file.set("calendar", json(r#"{"rounds": [{"date": "18/08", "slot": 1}, {"date": "30/05", "year": 1, "slot": 1}]}"#));
        file.set("stages", json(r#"[{"type": "playoff", "rounds": [{"pairing": [0, 1, 0]}, {"pairing": [0, 1, 0]}], "generator": {}}]"#));
        let error = fill(&file, &england(), 2001, &[], Lang::Pt).unwrap_err();
        assert!(error.starts_with("x: stages.0: rodadas a marcar de 02/06/2002 a 02/06/2002: 2; cabem: 1.") && error.ends_with(" O primeiro dos dias vem depois de calendar."), "{error}");
    }

    /// The rounds made for a stage with empty lists by group, which the engine looks at first.
    #[test]
    fn a_table_where_they_do_not_all_meet() {
        let rounds = |file: &Json, at: &str| fill(file, &england(), 2001, &[], Lang::En).map(|made| made.at(at).arr().len());
        let mut file = league_file("x", 36);
        file.set("rules.legs", 1i64);
        file.set("rules.games_per_club", 8i64);
        file.set("table.opponents", json(r#"{"pots": 4, "sort": "strength"}"#));
        assert_eq!(rounds(&file, "calendar.rounds"), Ok(8));
        file.set("rules.games_per_club", 7i64);
        assert!(rounds(&file, "calendar.rounds").unwrap_err().contains("opponents: each club has the same matches against each pot"));
        file.set("rules.games_per_club", Json::Null);
        file.set("table.opponents", json(r#"{"groups": 3}"#));
        assert_eq!(rounds(&file, "calendar.rounds"), Ok(24));
        // of a stage: the clubs are the sides it names, and the matches say how many rounds when nobody is named
        let mut cup = json(r#"{"id": "x", "class": {"type": "group_cup"}, "identity": {"confederation": "uefa"}, "dates": {"start": "18/08", "end": "19/05"},
            "stages": [{"type": "groups", "stage": -1, "legs": 1, "sides": ["a", "b", "c", "d", "e", "f"], "opponents": {"groups": 2}, "generator": {}}]}"#);
        assert_eq!(rounds(&cup, "stages.0.rounds"), Ok(3));
        cup.remove("stages.0.sides");
        cup.set("stages.0.games_per_club", 5i64);
        assert_eq!(rounds(&cup, "stages.0.rounds"), Ok(5));
    }

    #[test]
    fn a_stage_with_empty_lists_by_group() {
        let mut file = cup_file("c", "{}", r#"[{"type": "groups", "stage": [0, 1], "size": 4, "legs": 1, "rounds_by_group": [[], []], "rounds_by_group_half": [[], []]}]"#);
        file.set("variants", json(r#"[{"from": 2000, "stages": [{"rounds_by_group": [[], []]}]}]"#));
        let made = fill(&file, &england(), 2001, &[], Lang::En).unwrap();
        for group in [0, 1] {
            let read = rounds::rounds_of(&made, group, true, &Season::of(&made, 2001), 3).unwrap().unwrap_or_default();
            assert_eq!(read.iter().map(|r| day_of(r.json, 2001).unwrap()).collect::<Vec<_>>(), stage(&made, 0, 2001), "{group}");
        }
    }

    /// A cup's file: the stages one after the other over its dates, or one with its own, beside the days it has.
    #[test]
    fn filling_a_cup() {
        let stages = r#"[{"type": "knockout", "rounds": [{"pairing": [0, 2, 14]}, {"pairing": [1, 1, 10]}]}, {"type": "groups", "size": 4, "legs": 2},
            {"type": "knockout", "rounds": [{"pairing": [0, 2, 14], "name": 1}, {"pairing": [0, 1, 0], "name": 2}]}]"#;
        let file = cup_file("c", r#"{"weekdays": ["wed"], "midweek": ["tue"], "min_rest_days": 6, "draw_days": 30}"#, stages);
        for year in 2001..2031 {
            let made = fill(&file, &england(), year, &[], Lang::En).unwrap();
            let days: Vec<Vec<Day>> = (0..3).map(|i| stage(&made, i, year)).collect();
            assert_eq!(days.iter().map(Vec::len).collect::<Vec<_>>(), [3, 6, 3]);
            let draw = day_of(made.at("stages.2.rounds.0.draw"), year).unwrap();
            // ten days and a week for the replays of the second round
            assert!(days[0][2].plus(17) < days[1][0] && days[1][5] < draw && draw < days[2][0], "{}", text(days.concat()));
            assert_eq!(made.at("stages.2.rounds.1.name").int(), Some(2));
            assert!(days.concat().iter().all(|d| d.weekday() == 2) && days[2][2] == *days_on(&request(&file, &england(), year), &[&[2]]).last().unwrap());
        }
        // a stage with its dates goes there, and the ones before and after it, on days of their own, around it
        let mut one = file.clone();
        one.set("stages.1.dates", object([("start", "14/11".into()), ("end", "20/02".into())]));
        let check = |file: &Json| -> Vec<Vec<Day>> {
            let made = fill(file, &england(), 2001, &[on("12/12/2001")], Lang::En).unwrap();
            let days: Vec<Vec<Day>> = (0..3).map(|i| stage(&made, i, 2001)).collect();
            let draw = day_of(made.at("stages.2.rounds.0.draw"), 2001).unwrap();
            assert!(days[0][2].plus(17) < days[1][0] && days[1][5] < draw && draw < days[2][0], "{}", text(days.concat()));
            assert!(days.concat().iter().all(|&d| (d - on("12/12/2001")).abs() > 6));
            days
        };
        let days = check(&one);
        assert_eq!(text([days[0][0], days[1][0], days[1][5], days[2][2]]), "wed 05/09/2001, wed 14/11/2001, wed 20/02/2002, wed 08/05/2002");
        // the same with the dates of that stage in the file, by group
        let list = |dates: &[Day]| dates.iter().map(|&d| r_json(d)).collect::<Vec<Json>>();
        let mut by_hand = file.clone();
        by_hand.set("stages.1.rounds_by_group", vec![Json::from(list(&days[1][..3])), list(&days[1][3..]).into()]);
        assert_eq!(check(&by_hand), days);
        // a generator of its own and no dates: only by itself
        by_hand.set("stages.2.generator", json(r#"{"weekdays": ["thu"], "min_rest_days": 6}"#));
        let made = fill(&by_hand, &england(), 2001, &[], Lang::En).unwrap();
        assert!(stage(&made, 0, 2001).iter().all(|d| d.weekday() == 2) && stage(&made, 2, 2001).iter().all(|d| d.weekday() == 3));
        by_hand.remove("stages.1.rounds_by_group");
        assert_eq!(fill(&by_hand, &england(), 2001, &[], Lang::En).unwrap_err(),
            "c: stages.0+1+2: stage 2 has a generator of its own and no dates of its own, and the ones beside it have none either");

        // the conflicts of a stage's dates, group by group
        let mut nation = england();
        nation.set("banned_dates", vec![json(r#"{"date": "14/11"}"#), json(r#"{"date": "19/12"}"#)]);
        let mut moved = file.clone();
        moved.set("conflicts", object([("banned_dates", "next_free_day".into())]));
        moved.set("stages.1.rounds_by_group", vec![Json::from(list(&days[1][..3])), list(&days[1][3..]).into()]);
        let days: Vec<Day> = days[1].iter().map(|&d| if d == on("14/11/2001") || d == on("19/12/2001") { d.plus(1) } else { d }).collect();
        let made = fill(&moved, &nation, 2001, &[], Lang::En).unwrap();
        assert_eq!((stage(&made, 1, 2001), made.at("stages.1.rounds_by_group").arr().len()), (days, 2));
        moved.set("stages", vec![moved.at("stages.1").clone()]);
        assert_eq!(fill(&moved, &england(), 2001, &[], Lang::En).unwrap(), moved, "no round to move");
        // a continental competition is of no nation: its own dates and the continent's national-team ones
        let mut uefa = file.clone();
        uefa.set("identity", object([("confederation", "uefa".into())]));
        uefa.set("generator.breaks", vec!["fifa_dates".into()]);
        nation.set("banned_dates", vec![json(r#"{"from": "01/01", "to": "31/12"}"#)]);
        let made = fill(&uefa, &nation, 2001, &[], Lang::En).unwrap();
        assert!([0, 1, 2].iter().flat_map(|&i| stage(&made, i, 2001)).all(|d| ![on("05/09/2001"), on("14/11/2001"), on("27/03/2002"), on("24/04/2002")].contains(&d)));

        // the stages without matches of their own are left as they are
        let mut odd = file.clone();
        let none = ["{}", r#"{"type": "groups", "display_only": 1}"#, r#"{"type": "league", "rounds_from_main": [1, 11]}"#].map(json);
        odd.at_mut("stages").and_then(Json::arr_mut).unwrap().splice(1..1, none.clone());
        let (odd, made) = (fill(&odd, &england(), 2001, &[], Lang::En).unwrap(), fill(&file, &england(), 2001, &[], Lang::En).unwrap());
        assert_eq!((&odd.get("stages").arr()[1..4], days_of(&odd, 2001)), (&none[..], days_of(&made, 2001)));

        // some rounds with a date and some without, and no rounds
        let mut half = file.clone();
        half.set("stages.0.rounds.1.match", object([("date", "10/10".into())]));
        assert_eq!(fill(&half, &england(), 2001, &[], Lang::En).unwrap_err(),
            "c: stages.0: rounds without a date: 1; give one to all, or to none and the generator makes them");
        half.set("stages.0.rounds", Vec::new());
        assert_eq!(fill(&half, &england(), 2001, &[], Lang::Pt).unwrap_err(), "c: stages.0: a fase precisa das rodadas, cada uma com o seu pairing");
        half.set("stages.0.rounds", vec![json(r#"{"pairing": [0, 2, 0]}"#)]);
        assert_eq!(fill(&half, &england(), 2001, &[], Lang::En).unwrap_err(), "c: stages.0: rounds.0.pairing: two legs need the days between them");
    }

    /// A stage with its dates written, one of them banned, beside another: it moves before the next one's draw, whatever
    /// the ones over the same days have, and the next one is made after it. And the stages and rounds only a variant has.
    #[test]
    fn stages_side_by_side() {
        let mut nation = england();
        nation.set("banned_dates", vec![json(r#"{"date": "10/10"}"#)]);
        let mut file = cup_file("c", r#"{"weekdays": ["wed"], "midweek": []}"#, "[]");
        file.set("dates.close", "30/05");
        file.set("conflicts", object([("banned_dates", "postpone".into())]));
        let written = |draw: &str, day: &str| {
            let round = object([("draw", r_json(on(draw))), ("match", r_json(on(day))), ("pairing", json("[0, 1, 0]"))]);
            object([("type", "knockout".into()), ("rounds", vec![round].into())])
        };
        let bare = json(r#"{"type": "knockout", "rounds": [{"pairing": [0, 1, 0]}, {"pairing": [0, 1, 0]}]}"#);
        let mut days = |stages: &[Json]| {
            file.set("stages", stages.to_vec());
            let made = fill(&file, &nation, 2001, &[], Lang::En).unwrap();
            text((0..stages.len()).map(|i| stage(&made, i, 2001)[0]))
        };
        let first = written("03/10/2001", "10/10/2001");
        assert_eq!(days(&[first.clone(), written("18/10/2001", "24/10/2001")]), "wed 17/10/2001, wed 24/10/2001");
        assert_eq!(days(&[first.clone(), written("17/10/2001", "24/10/2001")]), "wed 10/10/2001, wed 24/10/2001", "no Wednesday before the draw");
        assert_eq!(days(&[first.clone(), first.clone()]), "wed 17/10/2001, wed 17/10/2001", "of other clubs");
        assert_eq!(days(&[first.clone(), bare.clone()]), "wed 17/10/2001, wed 24/10/2001");
        // at the same time by the days of the matches, whatever the draws and the replays
        let beside = |a: Json, b: Json| object([("type", "knockout".into()), ("rounds", vec![a.at("rounds.0").clone(), b.at("rounds.0").clone()].into())]);
        assert_eq!(days(&[written("20/09/2001", "10/10/2001"), beside(first.clone(), written("25/10/2001", "31/10/2001"))]), "wed 17/10/2001, wed 17/10/2001");
        // the days of one only partly over the other's: a round does not move to a day of the other
        let partly = [beside(first.clone(), written("07/11/2001", "14/11/2001")), beside(written("11/10/2001", "17/10/2001"), written("15/11/2001", "21/11/2001"))];
        assert_eq!(days(&partly), "wed 24/10/2001, wed 17/10/2001");
        let mut replayed = first.clone();
        replayed.set("rounds.0.pairing", json("[1, 1, 10]"));
        assert_eq!(days(&[replayed.clone(), beside(written("27/09/2001", "03/10/2001"), written("11/10/2001", "17/10/2001"))]), "wed 17/10/2001, wed 03/10/2001");
        // the replays of the 26th are over on the 13th
        replayed.set("rounds.0.match", r_json(on("26/09/2001")));
        replayed.set("rounds.0.draw", r_json(on("20/09/2001")));
        assert_eq!(days(&[replayed, bare.clone()]), "wed 26/09/2001, wed 17/10/2001");
        // two group stages of a cup are not two tables of a league
        let groups = json(r#"{"type": "groups", "size": 4, "legs": 2}"#);
        let mut dated = groups.clone();
        dated.set("dates", object([("start", "05/09".into()), ("end", "31/10".into())]));
        assert_eq!(days(&[dated, groups]), "wed 05/09/2001, wed 07/11/2001");

        // the ones with dates of their own: within one another's at the same time, or else in the order of the dates, whatever
        // the file's; the draw is not before the competition is built
        let all = |generator: &str, windows: [[&str; 2]; 2]| {
            let mut file = cup_file("c", generator, "[]");
            file.set("dates.setup", "01/09");
            file.set("stages", windows.map(|[start, end]| {
                let mut stage = bare.clone();
                stage.set("dates", object([("start", start.into()), ("end", end.into())]));
                stage
            }).to_vec());
            let made = fill(&file, &nation, 2001, &[], Lang::En).unwrap();
            assert!(["0", "1"].iter().all(|i| day_of(made.at(&format!("stages.{i}.rounds.0.draw")), 2001).unwrap() > on("01/09/2001")));
            [0, 1].map(|i| text(stage(&made, i, 2001)))
        };
        let (long, short) = ("wed 05/09/2001, wed 31/10/2001", "wed 19/09/2001, wed 24/10/2001");
        let wed = r#"{"weekdays": ["wed"], "midweek": []}"#;
        assert_eq!(all(wed, [["05/09", "31/10"], ["05/09", "31/10"]]), [long, long]);
        assert_eq!(all(wed, [["05/09", "31/10"], ["19/09", "24/10"]]), [long, short]);
        assert_eq!(all(wed, [["19/09", "24/10"], ["05/09", "31/10"]]), [short, long]);
        assert_eq!(all(wed, [["05/09", "31/10"], ["24/10", "28/11"]]), [long, "wed 07/11/2001, wed 28/11/2001"]);
        assert_eq!(all(wed, [["05/09", "12/09"], ["19/09", "24/10"]]), ["wed 05/09/2001, wed 12/09/2001", short]);
        let earlier = ["wed 24/10/2001, wed 28/11/2001", "wed 05/09/2001, wed 17/10/2001"];
        assert_eq!(all(wed, [["24/10", "28/11"], ["05/09", "31/10"]]), earlier);
        // six days of rest from the 24th leave out Saturday the 20th, though its draw is on the 23rd
        let rested = r#"{"weekdays": ["wed", "sat"], "midweek": [], "min_rest_days": 6, "draw_days": 1}"#;
        assert_eq!(all(rested, [["24/10", "28/11"], ["05/09", "31/10"]]), earlier);

        let made = days(&[bare.clone()]);
        let variants = |k: &str, given: Json| vec![object([("from", 2000i64.into()), (k, given)])];
        let own = object([("type", "knockout".into()), ("variants", variants("rounds", bare.get("rounds").clone()).into())]);
        assert_eq!(days(&[own]), made);
        file.remove("stages");
        file.set("variants", variants("stages", vec![bare].into()));
        assert_eq!(text([stage(&fill(&file, &nation, 2001, &[], Lang::En).unwrap(), 0, 2001)[0]]), made);
    }

    /// Cups of several stages at random, some with dates of their own: each round on its stage's days, and of two stages not
    /// at the same time the second begins after the first is over, its draw included.
    #[test]
    fn stages_at_random() {
        let mut rng = Rng(0x0fed_cba9_8765_4321);
        let (mut made, mut refused, mut apart) = (0, 0, 0);
        for _ in 0..3000 {
            let rest = rng.below(5) as i32;
            let mut file = cup_file("c", &format!(r#"{{"weekdays": ["wed", "sat"], "midweek": ["tue"], "min_rest_days": {rest}}}"#), "[]");
            let stages = (0..1 + rng.below(4)).map(|_| {
                let mut stage = json([r#"{"type": "groups", "size": 4, "legs": 1}"#, r#"{"type": "final", "rounds": [{"pairing": [0, 1, 0]}]}"#,
                    r#"{"type": "knockout", "rounds": [{"pairing": [0, 2, 7]}, {"pairing": [1, 1, 10]}]}"#][rng.below(3)]);
                if rng.below(2) == 0 {
                    let from = on("01/09/2001").plus(rng.below(240) as i32);
                    let days = [from, from.plus(10 + rng.below(90) as i32)].map(|d| r_json(d.min(on("11/05/2002"))).get("date").clone());
                    stage.set("dates", object([("start", days[0].clone()), ("end", days[1].clone())]));
                }
                stage
            });
            file.set("stages", stages.collect::<Vec<_>>());
            let parts = match fill(&file, &Json::Null, 2001, &[], Lang::En) {
                Ok(made) => parts_of(&made, 2001)[1..=file.get("stages").arr().len()].to_vec(),
                Err(e) => {
                    assert!(e.contains(": rounds to place from "), "{e}");
                    refused += 1;
                    continue;
                }
            };
            let window = |p: usize| Some(&file.get("stages").arr()[p]).filter(|s| s.has("dates")).map(|s| {
                let r = Request::read(&[s, &file], &Json::Null, 2001, Lang::En).unwrap();
                (r.start, r.end)
            });
            for (p, one) in parts.iter().enumerate() {
                let (start, end) = window(p).unwrap_or((on("01/09/2001"), on("11/05/2002")));
                assert!(!one.is_empty() && one.iter().all(|d| start <= d[1] && d[2] <= end), "{}", file.text());
                for (q, other) in parts.iter().enumerate().skip(p + 1) {
                    let turned = match window(p).zip(window(q)) {
                        Some((a, b)) if a.0 <= b.0 && b.1 <= a.1 || b.0 <= a.0 && a.1 <= b.1 => continue,
                        windows => windows.is_some_and(|(a, b)| b < a),
                    };
                    let (first, second) = if turned { (other, one) } else { (one, other) };
                    let over = first.iter().map(|d| d[3]).max().unwrap();
                    assert!(second.iter().all(|d| over < d[0] && over.plus(rest) < d[1]), "{p} {q}: {}", file.text());
                    apart += 1;
                }
            }
            made += 1;
        }
        assert!(made > 1000 && refused > 500 && apart > 1000, "{made} {refused} {apart}");
    }

    /// The files are other people's: with anything in the place of some members, an answer or an error, never a panic.
    #[test]
    fn anything_in_a_file() {
        fn places(v: &Json, at: &str, out: &mut Vec<String>) {
            for (k, v) in v.members().iter().map(|(k, v)| (k.clone(), v)).chain(v.arr().iter().enumerate().map(|(i, v)| (i.to_string(), v))) {
                let at = format!("{at}{k}");
                places(v, &format!("{at}."), out);
                out.push(at);
            }
        }
        let odd = ["null", "0", "-1", "9223372036854775807", r#""""#, r#""31/02""#, r#""29/02""#, r#""league""#, "[]", "{}", "[[3], -2, 40]",
            r#"{"from": "24/12", "to": "02/01"}"#].map(json);
        let (nations, files): (Vec<_>, Vec<_>) = LIBRARY.iter().map(|(id, t)| (id, json(t))).partition(|f| f.0.starts_with("nation:"));
        let blocks = json(r#"{"dates": {"setup": "01/07", "start": "18/08", "end": "19/05", "close": "31/05"}, "conflicts": {"national_team_dates": "postpone",
            "banned_dates": "next_free_day"}, "generator": {"breaks": [{"from": "24/12", "to": "26/12"}, "fifa_dates"], "tv": [{"weekday": "sun", "slot": 1, "matches": 1}]}}"#);
        let mut rng = Rng(0x1357_9bdf_0246_8ace);
        let mut answers = [0, 0];
        for _ in 0..1000 {
            let (mut file, mut nation) = (files[rng.below(files.len())].1.clone(), nations[rng.below(nations.len())].1.clone());
            blocks.members().iter().for_each(|(k, v)| { file.set(k, v.clone()); });
            for list in ["calendar", "stages.0.rounds", "stages.1.rounds"] {
                if rng.below(2) == 0 {
                    file.remove(list);
                }
            }
            for v in [&mut file, &mut nation] {
                for _ in 0..rng.below(4) {
                    let mut all = Vec::new();
                    places(v, "", &mut all);
                    if let Some(at) = v.at_mut(&all[rng.below(all.len())]) {
                        *at = odd[rng.below(odd.len())].clone();
                    }
                }
            }
            let year = [1995, 1600, 2400][rng.below(3)] + rng.below(60) as i32;
            let made = fill_all(&[&file, &files[0].1], &nation, year, Lang::Pt);
            answers[made[0].is_ok() as usize] += 1;
            clashes(&[&file, &file], year, 2);
            if let Ok(r) = Request::read(&[&file], &nation, year, Lang::En) {
                problems(&rounds_of(file.get("calendar"), year), &r);
                cup_problems(file.at("stages.0.rounds").arr(), &r);
            }
        }
        assert!(answers.iter().all(|&n| n > 100), "{answers:?}");
    }

    /// The rounds made for files of the original library in the place of theirs are what the engine writes into its table, on
    /// the same days: a league's, a cup's and the ones of a group after a league.
    #[test]
    fn the_engine_takes_what_is_made() {
        let library = |id: &str| json(LIBRARY.iter().find(|f| f.0 == id).unwrap().1);
        for (id, nation, part, dates, stage, league) in [
            ("eng_prm", "nation:eng", 0, r#"{"start": "18/08", "end": "19/05"}"#, -1, true),
            ("eng_fa_cup", "nation:eng", 1, r#"{"start": "01/09", "end": "18/05"}"#, -1, false),
            ("hol_first", "nation:hol", 5, r#"{"start": "20/05", "end": "20/06"}"#, 4, true),
        ] {
            let mut file = library(id);
            let at = if stage == 4 { "stages.4." } else { "" };
            file.set(&format!("{at}dates"), json(dates));
            file.set(&format!("{at}generator"), json(r#"{"midweek": ["wed"], "tv": [{"weekday": "mon", "slot": "evening", "matches": 1}]}"#));
            match id {
                "eng_prm" => assert!(file.remove("calendar")),
                "eng_fa_cup" => file.at_mut("stages.0.rounds").and_then(Json::arr_mut).unwrap().iter_mut().for_each(|r| assert!(r.remove("draw") && r.remove("match"))),
                _ => assert!(file.remove("stages.4.rounds")),
            }
            for year in [2001, 2003] {
                let count = rounds::rounds_of(&library(id), stage, league, &Season::of(&library(id), year), usize::MAX).unwrap().unwrap().len();
                let made = fill(&file, &library(nation), year, &[], Lang::En).unwrap();
                let (size, day) = if league { (LEAGUE_RECORD, 0) } else { (rounds::CUP_RECORD, 3) };
                let mut table = vec![0u8; count * size];
                assert_eq!(rounds::write_stage(&made, stage, &Season::of(&made, year), league, &mut table), Ok(true), "{id}");
                let days = table.chunks(size).map(|r| Day::new(1 + u16::from_le_bytes([r[day], r[day + 1]]) as i32, 1, year + r[day + 2] as i32));
                assert_eq!(text(days), text(parts_of(&in_season(&made, year), year)[part].iter().map(|d| d[1])), "{id}");
            }
        }
    }

    /// The competitions of the original library with only the first and the last day of each part: made again, each has its
    /// rounds between them, whatever is played at the same time. Not the final stages with matches on days in a row, where
    /// a draw has no day of its own.
    #[test]
    fn the_library_made_again() {
        let (mut seen, mut no_room) = (0, Vec::new());
        for (id, now) in LIBRARY.iter().filter(|f| !f.0.starts_with("nation:")).map(|(id, t)| (id, in_season(&json(t), 2001))) {
            let days = |part: &[Dates]| {
                let mut days: Vec<Day> = part.iter().flat_map(|d| [d[1], d[2]]).collect();
                days.sort();
                days.dedup();
                days
            };
            let (was, mut bare) = (parts_of(&now, 2001), now.clone());
            let mut expected = Vec::new();
            for (p, part) in was.iter().enumerate() {
                let (days, at) = (days(part), if p == 0 { String::new() } else { format!("stages.{}.", p - 1) });
                let Some((&first, &last)) = days.first().zip(days.last()).filter(|(a, b)| (0..365).contains(&(**b - **a)) && [2001, 2002].contains(&a.year())) else { continue };
                let kind = if p == 0 { now.at("class.type").str() } else { now.at(&format!("{at}type")).str() };
                let rounds = match kind {
                    Some("league" | "groups") => {
                        let lists = if p == 0 { &["calendar"][..] } else { &LISTS[..] };
                        lists.iter().for_each(|k| { bare.remove(&format!("{at}{k}")); });
                        days.len()
                    }
                    Some("knockout" | "playoff" | "final") => {
                        let rounds = bare.at_mut(&format!("{at}rounds")).and_then(Json::arr_mut).unwrap();
                        rounds.iter_mut().for_each(|r| assert!(r.remove("draw") && r.remove("match")));
                        rounds.len()
                    }
                    _ => continue,
                };
                let of = |d: Day| Json::from(format!("{:02}/{:02}", d.date().0, d.date().1));
                bare.set(&format!("{at}dates"), object([("start", of(first)), ("end", of(last)), ("year", (first.year() as i64 - 2001).into())]));
                bare.set(&format!("{at}generator"), object([("weekdays", (0..7i64).map(Json::from).collect::<Vec<_>>().into()),
                    ("min_rest_days", 0i64.into()), ("draw_days", 1i64.into()), ("rounds", (rounds as i64).into())]));
                expected.push((p, rounds, first, last));
            }
            match fill(&bare, &Json::Null, 2001, &[], Lang::En) {
                Ok(made) => for (p, rounds, first, last) in expected {
                    let part = &parts_of(&made, 2001)[p];
                    assert_eq!(part.len(), rounds, "{id} {p}");
                    assert!(days(part)[0] >= first && *days(part).last().unwrap() <= last, "{id} {p}");
                    seen += 1;
                },
                Err(e) => no_room.push(e.split_once(": rounds").unwrap().0.to_string()),
            }
        }
        assert_eq!(no_room, ["afc_champions_cup: stages.2", "afc_cup_winners_cup: stages.1", "fifa_club_world_championship: stages.1",
            "fifa_confederations_cup: stages.1", "ofc_club_championship: stages.1", "ofc_nations_cup: stages.1"]);
        assert!(seen > 300, "{seen}");
    }

    /// What a season's variants and club count have over a member goes, wherever it is, and nothing else.
    #[test]
    fn what_is_over_a_member() {
        let of = |over: &str, nested: &str, own: &str| json(&format!(r#"{{"stages": [{{"rounds": 0, "variants": [{{{own}}}, {{"until": 2000, "rounds": 7}}]}}],
            "by_club_count": {{"20": {{"stages": {{"0": {{{over}"size": 4}}}}}}, "18": {{"stages": {{"0": {{"rounds": 8}}}}}}}},
            "variants": [{{"until": 2001, "stages": [{{{over}"variants": [{{"when": "odd_year"{nested}}}, {{"from": 2002, "rounds": 4}}]}}]}},
                {{"until": 2001, "table": {{"clubs": 20}}}}, {{"from": 2002, "stages": [{{"rounds": 5}}]}}]}}"#));
        let mut file = of(r#""rounds": 2, "#, r#", "rounds": 3"#, r#""rounds": 6"#);
        uncover(&mut file, "stages.0.rounds", &Season { year: 2001, clubs: 20, ..Season::default() });
        assert_eq!(file, of("", "", ""));
    }

    /// The nations of the original library: a season to each, from and to its weekdays, with room for a league of eighteen.
    #[test]
    fn the_nations_of_the_library() {
        let nations: Vec<Json> = LIBRARY.iter().filter(|f| f.0.starts_with("nation:")).map(|f| json(f.1)).collect();
        assert_eq!(nations.len(), 27);
        let league = json(r#"{"table": {"clubs": 18}, "generator": {"breaks": ["fifa_dates"]}}"#);
        for (nation, year) in nations.iter().flat_map(|n| (2001..2009).map(move |y| (n, y))) {
            let id = nation.get("id").text();
            let r = request(&league, nation, year);
            for (k, day) in [("start", r.start), ("end", r.end)] {
                assert_eq!(Some(WEEKDAYS[day.weekday() as usize]), nation.at(&format!("season.{k}_weekday")).str(), "{id} {day}");
                assert!((0..370).contains(&(day - r.first)), "{id} {day}");
            }
            assert!(!r.national.is_empty(), "{id}");
            let rounds = generate(&r).unwrap_or_else(|e| panic!("{id}: {e}"));
            assert_eq!((rounds.len(), problems(&rounds, &r)), (34, vec![]), "{id}");
        }
    }

    /// Three leagues and two cups of a nation: no club twice in the same days, that season (one with a 29 February among
    /// them) or, with the lists as they are, in the next 30.
    #[test]
    fn a_nation_together() {
        let cup = |id, rounds: usize| cup_file(id, r#"{"weekdays": ["wed"], "midweek": ["tue", "thu"], "breaks": ["fifa_dates"]}"#,
            &format!(r#"[{{"type": "knockout", "rounds": [{}]}}]"#, vec![r#"{"pairing": [0, 1, 0]}"#; rounds].join(", ")));
        let files = [league_file("a", 20), league_file("b", 24), league_file("c", 22), cup("d", 7), cup("e", 5)];
        for year in [2001, 2002, 2003] {
            let made = fill_all(&files.each_ref(), &england(), year, Lang::En).into_iter().collect::<Result<Vec<_>, _>>().unwrap();
            assert_eq!([0, 1, 2, 3, 4].map(|i| days_of(&made[i], year).len()), [38, 46, 42, 7, 5]);
            for y in year..=year + 30 {
                assert_eq!(clashes(&made.iter().collect::<Vec<_>>(), y, 2), []);
            }
        }
        // the league's television days give way to the cups made after it, and only where they are near
        let mut shown = league_file("a", 20);
        shown.set("generator.tv", json(r#"[{"weekday": "mon", "slot": "evening", "matches": 1}]"#));
        let tv = |league: &Json| -> Vec<Day> {
            league.at("calendar.rounds").arr().iter().flat_map(|v| v.get("tv").arr().iter().map(|_| day_of(v, 2001).unwrap().nearest(0))).collect()
        };
        let made = fill_all(&[&shown, &files[3]], &england(), 2001, Lang::En).into_iter().collect::<Result<Vec<_>, _>>().unwrap();
        let (alone, cup) = (tv(&fill(&shown, &england(), 2001, &[], Lang::En).unwrap()), days_of(&made[1], 2001));
        let left: Vec<Day> = alone.iter().copied().filter(|on| cup.iter().all(|d| (*d - *on).abs() > 2)).collect();
        assert_eq!(tv(&made[0]), left);
        assert!(left.len() > 20 && alone.len() > left.len(), "{} {}", alone.len(), left.len());
        // by the league's own rest, more than the cup's, and but for the ones on the day of their round
        let mut rested = league_file("a", 10);
        rested.set("generator", json(r#"{"weekdays": ["sat"], "min_rest_days": 4,
            "tv": [{"weekday": "sat", "slot": "evening", "matches": 1}, {"weekday": "sun", "slot": "evening", "matches": 1}]}"#));
        let made = fill_all(&[&rested, &files[3]], &england(), 2001, Lang::En).into_iter().collect::<Result<Vec<_>, _>>().unwrap();
        let (rounds, cup) = (rounds_of(made[0].get("calendar"), 2001), days_of(&made[1], 2001));
        let left: Vec<usize> = rounds[..17].iter().map(|r| 1 + cup.iter().all(|d| (*d - r.day.plus(1)).abs() > 4) as usize).collect();
        assert_eq!(rounds[..17].iter().map(|r| r.tv.len()).collect::<Vec<_>>(), left);
        assert!(left.contains(&1) && left.contains(&2), "{left:?}");
        // the ones written by hand stay
        let by_hand = fill(&shown, &england(), 2001, &[], Lang::En).unwrap();
        assert_eq!(fill_all(&[&by_hand, &files[3]], &england(), 2001, Lang::En)[0].as_ref(), Ok(&by_hand));
        // no room beside the league: the error is of that file alone
        let tight = cup_file("t", r#"{"weekdays": ["sat"], "midweek": []}"#,
            r#"[{"type": "knockout", "rounds": [{"pairing": [0, 1, 0]}, {"pairing": [0, 1, 0]}, {"pairing": [0, 1, 0]}]}]"#);
        let mut full = league_file("f", 20);
        full.set("generator", json(r#"{"weekdays": ["sat"]}"#));
        let made = fill_all(&[&full, &tight], &england(), 2001, Lang::En);
        assert!(made[0].is_ok());
        let said = "3; that fit: 2. What makes room, and how many then fit: midweek days (3), over the other competitions' days (3).";
        assert!(made[1].as_ref().unwrap_err().contains(said), "{:?}", made[1]);
    }

    /// The years of a competition held every so many: the edition in force is the last one whose day to be set up has come.
    #[test]
    fn editions() {
        let cup = |every: i32, first: &str, setup: &str, date: &str, year: i32| json(&format!(r#"{{"calendar": {{"cycle": {{"every": {every}, "first": {first}}}}}, "dates": {{"setup": "{setup}"}},
            "stages": [{{"type": "groups", "rounds": [{{"date": "{date}", "year": {year}, "weekday": null}}, {{"date": "{date}", "year": {}, "weekday": null}}]}}]}}"#, year + 2));
        let on = |f: &Json, day: i32, month: i32, year: i32| edition(f, Day::new(day, month, year));
        // in the odd years, set up in March for July
        let gold = cup(2, "2003", "10/03", "07/07", 0);
        assert_eq!([on(&gold, 1, 1, 2001), on(&gold, 9, 3, 2001), on(&gold, 10, 3, 2001), on(&gold, 31, 12, 2002), on(&gold, 10, 3, 2003)], [Some(1999), Some(1999), Some(2001), Some(2001), Some(2003)]);
        // the World Cup: set up in December of the year before
        let world = cup(4, "2006", "27/12", "09/06", 0);
        assert_eq!((set_up_on(&world, 2006), on(&world, 26, 12, 2005), on(&world, 27, 12, 2005), on(&world, 1, 1, 2001)), (Some(Day::new(27, 12, 2005)), Some(2002), Some(2006), Some(1998)));
        // an edition that begins two years after its own
        let late = cup(4, "2002", "01/08", "05/09", 2);
        assert_eq!([on(&late, 31, 7, 2004), on(&late, 1, 8, 2004), on(&late, 1, 8, 2007), on(&late, 1, 8, 2008)], [Some(1998), Some(2002), Some(2002), Some(2006)]);
        // every year, and without the year or the day
        let yearly = cup(1, "null", "10/03", "07/07", 0);
        assert_eq!([on(&yearly, 9, 3, 2004), on(&yearly, 10, 3, 2004)], [Some(2003), Some(2004)]);
        assert_eq!([on(&cup(2, "null", "10/03", "07/07", 0), 1, 1, 2004), on(&cup(2, "2003", "x", "07/07", 0), 1, 1, 2004)], [None; 2]);
        assert_eq!([every(&gold), every(&json("{}")), every(&cup(99, "1", "1", "1", 0))], [2, 1, 8]);
    }

    /// Which competitions have clubs in common, and the matches of theirs that clash.
    #[test]
    fn competitions_side_by_side() {
        let file = |t: &str| json(t);
        let league = |division: &str| file(&format!(r#"{{"class": {{"type": "league"}}, "identity": {{"nation": "bra"}}, "table": {{"division": "{division}"}}}}"#));
        let state = file(r#"{"class": {"type": "league"}, "identity": {"nation": "bra"}, "table": {"division": "sp", "club_field": "x"}}"#);
        let untyped = file(r#"{"rules": {"legs": 2}, "table": {"division": "third"}}"#);
        let of = |kind: &str, place: &str| file(&format!(r#"{{"class": {{"type": "{kind}"}}, "identity": {{{place}}}}}"#));
        let (bra, uefa, conmebol) = (r#""nation": "bra""#, r#""confederation": "uefa""#, r#""confederation": "conmebol""#);
        let teams = |place: &str| file(&format!(r#"{{"class": {{"type": "group_cup"}}, "rules": {{"club_type": 4}}, "identity": {{{place}}}, "entrants": [{{"from": {{"confederation": "uefa"}}}}]}}"#));
        for (a, b, share) in [
            (league("first"), league("second"), false),
            (league("first"), league("first"), true),
            (league("first"), state, true),
            (league("first"), untyped, false),
            (league("first"), of("cup", bra), true),
            (league("first"), of("cup", r#""nation": "arg""#), false),
            (league("first"), of("continental", conmebol), true),
            (of("continental", conmebol), of("continental", r#""confederation": "fifa""#), false),
            (of("super_cup", r#""confederation": "fifa""#), of("continental", conmebol), true),
            (of("cup", uefa), of("continental", conmebol), false),
            (of("cup", uefa), of("continental", uefa), true),
            (of("cup", bra), of("all_star", bra), false),
            (of("international", r#""confederation": "fifa""#), league("first"), false),
            (library("uefa_cup"), library("uefa_champions_league"), false),
            (library("conmebol_mercosur"), library("conmebol_libertadores"), false),
            (library("uefa_super_cup"), library("uefa_champions_league"), true),
            (file(r#"{"class": {"type": "cup"}, "identity": {"confederation": "uefa"}, "mark": true}"#), library("uefa_cup"), false),
            (teams(uefa), of("cup", uefa), false),
            (teams(uefa), of("international", r#""confederation": "fifa""#), true),
            (teams(uefa), teams(uefa), true),
            (teams(uefa), teams(conmebol), false),
        ] {
            assert_eq!((share_clubs(&a, &b), share_clubs(&b, &a)), (share, share), "{} {}", a.text(), b.text());
        }
        // the original's: by the continent of a nation, the divisions a cup takes its clubs from, and the guests
        for (a, b, share) in [("arg_prm", "afc_champions_cup", false), ("arg_prm", "conmebol_libertadores", true), ("concacaf_merconorte", "usa_mls", true),
            ("concacaf_merconorte", "arg_prm", true), ("concacaf_merconorte", "eng_prm", false), ("eng_prm", "fifa_club_world_championship", true),
            ("eng_fa_trophy", "eng_prm", false), ("eng_fa_trophy", "eng_first", false), ("eng_fa_trophy", "eng_second", false), ("eng_fa_trophy", "eng_third", false),
            ("eng_fa_trophy", "eng_conf", true), ("eng_fa_trophy", "eng_fa_cup", true), ("eng_cc_cup", "eng_third", true),
            ("sco_chal_cup", "sco_prm", false), ("sco_chal_cup", "sco_first", true), ("ita_c_cup", "ita_ser_b", false), ("ita_c_cup", "ita_ser_c1a", true),
            ("wel_prm_cup", "eng_second", true), ("wel_prm_cup", "sco_prm", true), ("eng_second", "sco_prm", false), ("bra_reg_sp", "bra_nat_first", true),
            ("bra_reg_sp", "bra_reg_rio", false)] {
            let (x, y) = (library(a), library(b));
            assert_eq!((share_clubs(&x, &y), share_clubs(&y, &x)), (share, share), "{a} {b}");
        }
        // converted files say no nation, but their ids begin with it; a state's clubs are by a field of their own, in numbers
        let league = |id: &str, division: &str| format!(r#"{{"id": "{id}", "rules": {{"legs": 2}}, "table": {{"division": {division}}}}}"#);
        let state = |id: &str, division: &str| format!(r#"{{"id": "{id}", "rules": {{"legs": 1}}, "table": {{"division": {division}, "club_field": "0x60"}}}}"#);
        let cup = r#"{"id": "bra_x_cup", "entrants": [{"from": ["@440", "@490"], "by": "reserve_division", "best": 8, "exclude": [{"from": "bra_a"}]}]}"#.to_string();
        for (b, share) in [(state("bra_x_first", r#""@440""#), true), (state("bra_x_second", r#""@490""#), true), (state("bra_y_first", r#""@437""#), false),
            (state("bra_z_first", "10287560"), true), (league("bra_a", "10287596"), false), (league("bra_b", "10287584"), true), (league("ecu_a", r#""@440""#), false),
            (r#"{"id": "bra_main_cup"}"#.to_string(), true), (r#"{"id": "ecu_main_cup"}"#.to_string(), false), (r#"{"id": "uefa_y"}"#.to_string(), false),
            (r#"{"id": "conmebol_y"}"#.to_string(), true)] {
            assert_eq!(share_clubs(&json(&cup), &json(&b)), share, "{b}");
        }
        // without some of a league's clubs is not without all of them
        let some = cup.replace(r#"{"from": "bra_a"}"#, r#"{"from": "bra_a", "positions": [1, 4]}"#);
        assert!(share_clubs(&json(&some), &json(&league("bra_a", "10287596"))));
        // the place an id begins with is a confederation's, or a nation's by its three letters when the file says none
        for (a, b) in [(r#"{"id": "afc_x"}"#, "kor_a"), (r#"{"id": "world_x"}"#, "bra_a"), (r#"{"id": "new_x", "identity": {"confederation": "fifa"}}"#, "bra_a")] {
            assert!(share_clubs(&json(a), &json(&league(b, "1"))), "{a}");
        }
        assert!(!share_clubs(&json(&state("bra_x_first", r#""@440""#)), &json(&state("bra_y_first", r#""@437""#))));
        // positions are of the season before, and a role is of any club
        for from in [r#"{"from": "eng_prm", "positions": [1, 4]}"#, r#"{"from": "eng_prm", "winner": true}"#, r#"{"from": {"role": "european_competitions"}, "count": 2}"#] {
            let cup = json(&format!(r#"{{"id": "eng_x", "entrants": [{from}]}}"#));
            assert!(share_clubs(&cup, &library("eng_first")), "{from}");
        }
        // the entrants a file lists are its clubs, and not those of a division of its own, even with a table that plays
        let listed = |entrants: &str| json(&format!(r#"{{"id": "bra_y_cup", "rules": {{"legs": 1}}, "table": {{"division": "@378"}}, "entrants": [{entrants}]}}"#));
        for (from, b, share) in [(r#"{"from": "@374", "by": "division"}"#, league("bra_c", r#""@374""#), true),
            (r#"{"from": "@374", "by": "division"}"#, league("bra_d", r#""@381""#), false), (r#"{"from": "@435", "winner": true}"#, league("bra_a", "10287596"), true)] {
            assert_eq!(share_clubs(&listed(from), &json(&b)), share, "{from} {b}");
        }
        assert!(share_clubs(&json(r#"{"id": "bra_w_cup", "entrants": [{"from": "bra_y_cup"}]}"#), &listed(r#"{"from": "@374", "by": "division"}"#)));
        // nor does the division of its own say the clubs of a cup that lists none; "0x57" is the field a league goes by
        assert!(share_clubs(&json(r#"{"id": "bra_v_cup", "table": {"division": "@378"}}"#), &json(&league("bra_c", r#""@374""#))));
        assert!(!share_clubs(&json(&state("bra_e", r#""@378""#).replace("0x60", "0x57")), &json(&league("bra_c", r#""@374""#))));
        // the clubs below the original's leagues may be in a new one
        let below = json(r#"{"id": "eng_conf_north", "identity": {"nation": "eng"}, "class": {"type": "league"}, "table": {"division": "eng_conf_north"}}"#);
        assert!(share_clubs(&below, &library("eng_fa_trophy")));

        let dated = |id: &str, dates: &[&str]| {
            let rounds: Vec<Json> = dates.iter().map(|d| object([("match", object([("date", (*d).into())])), ("pairing", json("[0, 2, 7]"))])).collect();
            object([("id", id.into()), ("stages", vec![object([("rounds", rounds.into())])].into())])
        };
        // two leagues have two divisions, in numbers of the database or of the program, and a cup by the number of one is of
        // the league of the set that has it; alone with another, whose number is of the other kind, it may be of the same
        let acre_cup = r#"{"id": "bra_ac_cup", "rules": {"legs": 1}, "table": {"division": "@480"}, "entrants": [{"from": ["@434"], "by": "reserve_division", "count": 8}]}"#;
        let played = |f: String| {
            let mut f = json(&f);
            assert!(f.set("stages", dated("", &["01/09"]).get("stages").clone()));
            f
        };
        let set = [state("bra_ac", r#""@434""#), state("bra_ba", "10287552"), acre_cup.to_string()].map(played);
        assert_eq!([(0, 1), (0, 2), (1, 2)].map(|(i, j)| share_clubs(&set[i], &set[j])), [false, true, true]);
        assert_eq!(clashes(&set.each_ref(), 2001, 2).iter().map(|c| format!("{} {}", c.a, c.b)).collect::<Vec<_>>(), ["bra_ac bra_ac_cup"; 2]);
        // without the clubs of a league that does not say its division is not without those of another that does not
        let set = [cup.replace("bra_a", "bra_q"), league("bra_q", "null"), league("bra_r", "null")].map(played);
        assert!(clashes(&set.each_ref(), 2001, 2).iter().any(|c| (&c.a[..], &c.b[..]) == ("bra_x_cup", "bra_r")));

        let (a, b) = (dated("a", &["01/09"]), dated("b", &["08/09", "20/09"]));
        let found = clashes(&[&a, &b], 2001, 2);
        assert_eq!(found.iter().map(|c| c.text(Lang::En)).collect::<Vec<_>>(), ["a and b both play on 08/09/2001"]);
        let found = clashes(&[&a, &b], 2001, 6);
        assert_eq!(found.iter().map(|c| c.text(Lang::Pt)).collect::<Vec<_>>(), ["a e b jogam em 08/09/2001"]);
        let found = clashes(&[&a, &dated("b", &["10/09"])], 2001, 2);
        assert_eq!(found.iter().map(|c| c.text(Lang::Pt)).collect::<Vec<_>>(), ["a joga em 08/09/2001 e b em 10/09/2001: dias de descanso: 1"]);
        // the continent of a new nation is its file's, with the set or as the nation of the calendars
        let nation = json(r#"{"kind": "nation", "id": "ecu", "identity": {"continent": "south_america"}, "season": {"start": "01/02", "end": "10/12"}}"#);
        let (mut a, mut b) = (dated("ecu_a", &["01/09"]), dated("uefa_b", &["01/09"]));
        assert_eq!([clashes(&[&a, &b], 2001, 2).len(), clashes(&[&a, &b, &nation], 2001, 2).len()], [2, 0]);
        [&mut a, &mut b].into_iter().for_each(|v| assert!(v.set("dates", json(r#"{"start": "01/09", "end": "10/12"}"#))));
        b.set("identity", object([("confederation", "uefa".into())]));
        b.set("stages", json(r#"[{"type": "knockout", "rounds": [{"pairing": [0, 1, 0]}]}]"#));
        b.set("generator", json(r#"{"weekdays": ["sat"], "midweek": []}"#));
        b.set("dates.end", "02/09");
        assert!(fill_all(&[&a, &b], &nation, 2001, Lang::En)[1].is_ok() && fill_all(&[&a, &b], &england(), 2001, Lang::En)[1].is_err());
    }
}
