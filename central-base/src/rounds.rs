//! The rounds of a stage in a season, written as the game keeps them: a league's round table (records of 0x41 bytes: the
//! date, the time of day, up to eight match slots, the venue) and a cup's (0x68 bytes: the draw, the match, the tie
//! rules, the teams, the match days, the prizes). Everything a file says is checked here: a value the game has no place
//! for refuses the whole table, with the reason.

use crate::entrants::bracket_to;
use crate::json::Json;
use crate::season::{stage_at, stage_value, value, Season};

pub const LEAGUE_RECORD: usize = 0x41;
pub const CUP_RECORD: usize = 0x68;

/// A round of a file and its match slots: its own (`tv`) or the ones its group has for it (`group_matches`).
#[derive(Clone)]
pub struct Round<'f> {
    pub json: &'f Json,
    pub slots: Vec<&'f Json>,
    /// The day it goes to when its own is near Easter (`at_easter`).
    pub moved: Option<&'f str>,
}

impl Round<'_> {
    /// The day of a league round in the season of `year`.
    pub fn day(&self, year: i32) -> Result<Day, String> {
        let own = day_of(self.json, year)?;
        self.moved.map_or(Ok(own), |to| from_easter(to).map(|days| easter(own.year()).plus(days)).ok_or_else(|| format!("at_easter \"{to}\"")))
    }
}

/// The rounds of a list of the file.
fn plain(list: &Json) -> Vec<Round<'_>> {
    list.arr().iter().map(|r| Round { json: r, slots: r.get("tv").arr().iter().collect(), moved: None }).collect()
}

/// Easter Sunday of a year, as the Church counts it (Meeus, Jones and Butcher).
pub fn easter(year: i32) -> Day {
    let (golden, century, of_century) = (year % 19, year / 100, year % 100);
    let epact = (19 * golden + century - century / 4 - (century - (century + 8) / 25 + 1) / 3 + 15) % 30;
    let sunday = (32 + 2 * (century % 4) + 2 * (of_century / 4) - epact - of_century % 4) % 7;
    let n = epact + sunday - 7 * ((golden + 11 * epact + 22 * sunday) / 451) + 114;
    Day::new(n % 31 + 1, n / 31, year)
}

/// How many days after Easter Sunday a date of a round is: "easter", "easter-2" (Good Friday), "easter+1"; `None` for a day of
/// the year.
pub fn from_easter(date: &str) -> Option<i32> {
    let days = date.strip_prefix("easter")?;
    if days.is_empty() {
        return Some(0);
    }
    days.parse().ok().filter(|n| days.starts_with(['+', '-']) && (-60..=70).contains(n))
}

/// The date of a round so many days after Easter Sunday, as `from_easter` reads it.
pub fn easter_text(days: i32) -> String {
    if days == 0 { "easter".to_string() } else { format!("easter{days:+}") }
}

/// A round is near Easter less than so many days from its Sunday.
const NEAR_EASTER: i32 = 4;

/// The rounds of a league in the season of `year`, when some of them go by Easter: one near it goes to the days of its
/// `at_easter` (as many rounds as days), one that is there `only_at_easter` goes in every other season, and all come in the
/// order of their days, by which the game looks for one.
fn at_easter(rounds: Vec<Round<'_>>, year: i32) -> Result<Vec<Round<'_>>, String> {
    let by_easter = |r: &Round| r.json.has("at_easter") || r.json.has("only_at_easter") || r.json.get("date").str().is_some_and(|d| from_easter(d).is_some());
    if !rounds.iter().any(by_easter) {
        return Ok(rounds);
    }
    let mut out: Vec<(Day, Round)> = Vec::new();
    for r in rounds {
        let day = r.day(year)?;
        let near = (day - easter(day.year())).abs() < NEAR_EASTER;
        let to = r.json.get("at_easter");
        if near && !to.is_null() {
            for to in if to.arr().is_empty() { core::slice::from_ref(to) } else { to.arr() } {
                let r = Round { moved: Some(to.str().unwrap_or("")), ..r.clone() };
                out.push((r.day(year)?, r));
            }
        } else if near || r.json.get("only_at_easter").bool() != Some(true) {
            out.push((day, r));
        }
    }
    out.sort_by_key(|(day, _)| *day);
    Ok(out.into_iter().map(|(_, r)| r).collect())
}

/// 0 = Monday, as the game counts.
pub const WEEKDAYS: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];
pub const TIMES: [&str; 3] = ["morning", "afternoon", "evening"];

/// The ground of the host of a group: in a table, of the first of its clubs; in a tie, the one where its first club had its group.
/// The engine finds which; the upper half is past every place of a stadium (`named`).
pub const HOST_GROUND: u32 = 0xffff_0010;

/// The grounds a round may ask for in words, and the game's number of each (`Stadium::set_fixture_venue`): the home club's, no ground,
/// the national stadium, a neutral one of the nation, one of 50,000 places, and the nation's largest ones that are free, but for the national stadium.
pub const GROUNDS: [(&str, u32); 15] = [("home", 0), ("host", HOST_GROUND), ("none", 1), ("national_stadium", 4), ("neutral", 8), ("neutral_50k", 0x20), ("largest", 0x40), ("largest_2", 0x80), ("largest_3", 0x100),
    ("largest_4", 0x200), ("largest_5", 0x400), ("largest_6", 0x800), ("largest_7", 0x1000), ("largest_8", 0x2000), ("largest_9", 0x4000)];

/// The game's number of a ground of its own for the competition.
const NAMED: u32 = 0x10;

/// The place of a ground (`{"stadium": name}`) in the table of the running game, which sets this; before a game there is none.
pub static STADIUM: std::sync::OnceLock<fn(&Json) -> Option<u32>> = std::sync::OnceLock::new();

/// The number of a ground with the place of its stadium in the upper half (from 1), where the game's own numbers have nothing.
fn named(venue: &Json) -> u32 {
    match STADIUM.get().map(|find| find(venue)) {
        None => NAMED,
        Some(None) => 8, // the database does not have it: a neutral ground
        Some(Some(k)) => NAMED | (k + 1) << 16,
    }
}

/// The ground a round, or a match of it, asks for: its `venue` by the name, or the word or the number of `member`. `None`: the code of
/// the cup draws it.
fn ground(o: &Json, member: &str, default: Option<i64>) -> Result<Option<u32>, String> {
    if !o.at("venue.stadium").is_null() {
        return Ok(Some(named(o.get("venue"))));
    }
    match o.get(member).str() {
        Some("drawn") => Ok(None),
        Some(word) => GROUNDS.iter().find(|g| g.0 == word).map(|g| Some(g.1)).ok_or_else(|| format!("\"{member}\": \"{word}\" is no ground")),
        None => number(o, member, 0..=u32::MAX as i64, default).map(|n| Some(n as u32)),
    }
}

const BEFORE_MONTH: [i32; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];

pub(crate) fn leap(year: i32) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

/// The days before 1 January of `year`.
fn before_year(year: i32) -> i32 {
    year * 365 + (year + 3).div_euclid(4) - (year + 99).div_euclid(100) + (year + 399).div_euclid(400)
}

/// A day of the calendar, by its number.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Day(i32);

impl Day {
    /// The day of a date (`month` 1 to 12); a day over the month's end runs into the next month, as in the game's `Date`.
    pub fn new(day: i32, month: i32, year: i32) -> Day {
        let m = (month - 1).clamp(0, 11);
        Day(before_year(year) + BEFORE_MONTH[m as usize] + (m > 1 && leap(year)) as i32 + day - 1)
    }

    pub fn year(self) -> i32 {
        // 146,097 days in 400 years: the year or the one beside it
        let mut y = (self.0 as i64 * 400).div_euclid(146_097) as i32;
        while before_year(y) > self.0 {
            y -= 1;
        }
        while before_year(y + 1) <= self.0 {
            y += 1;
        }
        y
    }

    /// Day, month (1 to 12) and year.
    pub fn date(self) -> (i32, i32, i32) {
        let year = self.year();
        let month = (2..=12).rev().find(|&m| Day::new(1, m, year) <= self).unwrap_or(1);
        (self - Day::new(1, month, year) + 1, month, year)
    }

    /// 0 = Monday.
    pub fn weekday(self) -> u8 {
        (self.0 + 5).rem_euclid(7) as u8
    }

    pub fn plus(self, days: i32) -> Day {
        Day(self.0 + days)
    }

    /// The nearest day of that weekday, at most three days away, as the game's `Date` moves to it.
    pub fn nearest(self, weekday: u8) -> Day {
        self.plus((weekday as i32 - self.weekday() as i32 + 3).rem_euclid(7) - 3)
    }

    /// The first day with that day and month, from this one on.
    pub(crate) fn next(self, (day, month): (i32, i32)) -> Day {
        let d = Day::new(day, month, self.year());
        if d < self {
            Day::new(day, month, self.year() + 1)
        } else {
            d
        }
    }
}

/// The days between two days.
impl core::ops::Sub for Day {
    type Output = i32;
    fn sub(self, other: Day) -> i32 {
        self.0 - other.0
    }
}

impl core::fmt::Display for Day {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        let (d, m, y) = self.date();
        write!(f, "{:02}/{:02}/{}", d, m, y)
    }
}

/// The place of a name in a list, or a number in the list's range; `null` and an absent member are −1 (none).
fn choice(v: &Json, names: &[&str], what: &str) -> Result<i32, String> {
    match v {
        Json::Null => Ok(-1),
        Json::Str(s) => names.iter().position(|n| n == s).map(|i| i as i32).ok_or_else(|| format!("{} \"{}\"", what, s)),
        n => n.int().filter(|i| (-1..names.len() as i64).contains(i)).map(|i| i as i32).ok_or_else(|| format!("{} {}", what, n.text().trim())),
    }
}

pub(crate) fn weekday(v: &Json) -> Result<i32, String> {
    choice(v, &WEEKDAYS, "weekday")
}

pub(crate) fn time(v: &Json) -> Result<i32, String> {
    choice(v, &TIMES, "time of day")
}

/// The time of day of a match, by its `slot`: the game keeps the matches of a day in a list by it, so there must be one.
fn time_of(v: &Json) -> Result<u8, String> {
    u8::try_from(time(v.get("slot"))?).map_err(|_| "a match without \"slot\"".to_string())
}

/// An integer within a range; `default` when the member is absent.
fn number(o: &Json, member: &str, range: std::ops::RangeInclusive<i64>, default: Option<i64>) -> Result<i64, String> {
    let v = o.get(member);
    match (v.int(), default) {
        (Some(n), _) if range.contains(&n) => Ok(n),
        (None, Some(d)) if v.is_null() => Ok(d),
        _ => Err(format!("\"{}\" is {} (from {} to {})", member, v.text().trim(), range.start(), range.end())),
    }
}

/// The matches of a list in the order of their numbers (`member`, 0 to 7; without one, after those before it). The game
/// has room for eight and goes over them from the first to an end mark (code -1): a number nobody has leaves no gap.
fn in_order<'f>(list: impl Iterator<Item = &'f Json>, member: &str) -> Result<Vec<&'f Json>, String> {
    let mut all: Vec<(i64, &Json)> = Vec::new();
    for x in list {
        if weekday(x.get("weekday"))? < 0 && x.get("code").int() != Some(-1) {
            return Err("a match with a day of its own without \"weekday\"".to_string()); // the game takes it to the Sunday
        }
        let next = all.iter().map(|(k, _)| k + 1).max().unwrap_or(0);
        all.push((number(x, member, 0..=7, Some(next))?, x));
    }
    if all.len() > 8 {
        return Err(format!("{} matches with a day of their own, the game has room for 8", all.len()));
    }
    all.sort_by_key(|(k, _)| *k);
    Ok(all.into_iter().map(|(_, x)| x).collect())
}

/// Day and month of a "DD/MM"; the 31st of any month is read (the original has a "31/04").
pub(crate) fn day_month(v: &Json) -> Option<(i32, i32)> {
    let (d, m) = v.str()?.split_once('/')?;
    let (d, m) = (d.parse().ok()?, m.parse().ok()?);
    ((1..=31).contains(&d) && (1..=12).contains(&m)).then_some((d, m))
}

/// The day of a date of a file (`date`, `year` after the competition's, `weekday` it moves to) in the season of `year`.
pub(crate) fn day_of(v: &Json, year: i32) -> Result<Day, String> {
    let text = v.get("date").str().ok_or("a round without \"date\"")?;
    let year = year + number(v, "year", -1..=5, Some(0))? as i32;
    let day = match day_month(v.get("date")) {
        Some((d, m)) => Day::new(d, m, year),
        None => easter(year).plus(from_easter(text).ok_or_else(|| format!("date \"{}\"", text))?),
    };
    Ok(u8::try_from(weekday(v.get("weekday"))?).map_or(day, |w| day.nearest(w)))
}

/// A date of a file as the day of the year and the year after the competition's.
fn date(v: &Json, year: i32) -> Result<(i32, i32), String> {
    day_of(v, year).map(|day| in_the_year(day, year))
}

fn in_the_year(day: Day, year: i32) -> (i32, i32) {
    (day - Day::new(1, 1, day.year()), day.year() - year)
}

fn put(record: &mut [u8], at: usize, bytes: &[u8]) {
    record[at..at + bytes.len()].copy_from_slice(bytes);
}

/// Writes a league round over a record of the game's.
pub fn write_league(r: &Round, year: i32, record: &mut [u8]) -> Result<(), String> {
    let (day, years) = in_the_year(r.day(year)?, year);
    put(record, 0, &(day as u16).to_le_bytes());
    put(record, 2, &(years as u16).to_le_bytes());
    record[4] = time_of(r.json)?;
    let all = ground(r.json, "value", Some(0))?.unwrap_or(0);
    put(record, 0x3d, &all.to_le_bytes());
    let mut slot = |k: usize, weekday: i32, time: i32, matches: i64, value: u32| {
        let at = 5 + k * 7;
        put(record, at, &value.to_le_bytes());
        put(record, at + 4, &[weekday as u8, time as u8, matches as u8]);
    };
    let matches = in_order(r.slots.iter().copied(), "match")?;
    for (k, s) in matches.iter().enumerate() {
        slot(k, weekday(s.get("weekday"))?, time_of(s)? as i32, number(s, "matches", 0..=4, None)?, ground(s, "value", Some(if s.has("value") || all >> 16 == 0 { 0 } else { all as i64 }))?.unwrap_or(0));
    }
    if matches.len() < 8 {
        slot(matches.len(), -1, -1, -1, 0);
    }
    Ok(())
}

/// Writes the cup round number `i` over a record of the game's.
pub fn write_cup(r: &Round, i: usize, year: i32, record: &mut [u8]) -> Result<(), String> {
    let three = |member: &str, range: std::ops::RangeInclusive<i64>| -> Result<Vec<i64>, String> {
        let v: Option<Vec<i64>> = r.json.get(member).arr().iter().map(|x| x.int().filter(|n| range.contains(n))).collect();
        v.filter(|v| v.len() == 3 || v.len() == 4 && member == "bits").ok_or_else(|| format!("\"{}\" is {}", member, r.json.get(member).text().split_whitespace().collect::<String>()))
    };
    const WORD: std::ops::RangeInclusive<i64> = 0..=0xffff;
    let byte = |v: i32| v as u8;
    let (day, years) = date(r.json.get("draw"), year)?;
    put(record, 0, &(day as u16).to_le_bytes());
    record[2] = byte(years);
    let game = r.json.get("match");
    let (day, years) = date(game, year)?;
    put(record, 3, &(day as u16).to_le_bytes());
    record[5] = byte(years);
    record[6] = time_of(game)?;
    let name = number(r.json, "name", WORD, None)?;
    put(record, 7, &(if i == 0 && name == THIRD_PLACE { THIRD_PLACE_ALONE } else { name } as u16).to_le_bytes());
    put(record, 9, &(i as u16).to_le_bytes());
    for (k, b) in three("bits", WORD)?.iter().enumerate() {
        put(record, 0xb + k * 2, &(*b as u16).to_le_bytes()); // the draw, the match, the second leg, the third match
    }
    let all = ground(r.json, "home", None)?;
    if let Some(all) = all {
        put(record, 0x13, &all.to_le_bytes());
    }
    record[0x17] = number(r.json, "match_category", 0..=255, None)? as u8;
    for (k, n) in r.json.get("teams").arr().iter().take(4).enumerate().filter(|(_, n)| !n.is_null() && n.str().is_none()) {
        let n = n.int().filter(|n| WORD.contains(n)).ok_or("\"teams\" with a number out of range")?; // null, a text ("2n"): the code counts them
        put(record, 0x18 + k * 2, &(n as u16).to_le_bytes());
    }
    for (k, n) in three("pairing", -128..=255)?.iter().enumerate() {
        record[0x20 + k] = *n as u8;
    }
    for (k, n) in three("prizes", -1..=i32::MAX as i64)?.iter().enumerate() {
        put(record, 0x5c + k * 4, &(*n as u32).to_le_bytes());
    }
    let days = in_order(r.json.get("match_days").arr().iter(), "slot")?;
    for (k, d) in days.iter().enumerate() {
        let (at, time, code) = (0x23 + k * 7, time(d.get("time"))?, number(d, "code", -1..=3, None)?);
        if time < 0 && code >= 0 {
            return Err("a match day without \"time\"".to_string());
        }
        if code < 0 && k + 1 < days.len() {
            return Err("a match day after the end of the list (\"code\": -1)".to_string());
        }
        put(record, at, &ground(d, "venue", Some(all.filter(|all| all >> 16 != 0).unwrap_or(0) as i64))?.unwrap_or(0).to_le_bytes());
        put(record, at + 4, &[byte(weekday(d.get("weekday"))?), byte(time), code as u8]);
    }
    // each match takes the next day until one of code -1; the game looks at them only with this bit
    let ended = days.len() == 8 || days.last().is_some_and(|d| d.get("code").int() == Some(-1));
    if !r.json.get("match_days").is_null() && record[0xe] & 1 != 0 && !ended {
        put(record, 0x23 + days.len() * 7, &[0, 0, 0, 0, 0xff, 0xff, 0xff]);
    }
    Ok(())
}

/// The parts of a record that say one thing each (offset, size): what `merge` takes from the hub or leaves alone. The
/// teams of a cup round (+0x18..+0x1f) are not in it: the code that enters them counts on its own numbers.
fn parts(league: bool) -> Vec<(usize, usize)> {
    let slots = |first: usize| (0..8).map(move |k| (first + k * 7, 7));
    if league {
        [(0, 4), (4, 1), (0x3d, 4)].into_iter().chain(slots(5)).collect()
    } else {
        [(0, 3), (3, 3), (6, 1), (7, 2), (0xb, 2), (0xd, 2), (0xf, 2), (0x11, 2), (0x13, 4), (0x17, 1), (0x20, 1), (0x21, 1), (0x22, 1), (0x5c, 4), (0x60, 4),
            (0x64, 4)].into_iter().chain(slots(0x23)).collect()
    }
}

/// Puts into the code's table what the hub's file changes of the original's: `original` and `hub` are copies of `code`
/// with each file written over. What neither changes stays the code's, whatever an option made of it. The rounds changed.
pub fn merge(code: &mut [u8], original: &[u8], hub: &[u8], league: bool) -> Vec<usize> {
    let size = if league { LEAGUE_RECORD } else { CUP_RECORD };
    let parts = parts(league);
    let mut changed = Vec::new();
    for (i, record) in code.chunks_exact_mut(size).enumerate() {
        for &(at, n) in &parts {
            let of = i * size + at..i * size + at + n;
            if original[of.clone()] != hub[of.clone()] && record[at..at + n] != hub[of.clone()] {
                record[at..at + n].copy_from_slice(&hub[of]);
                changed.push(i);
            }
        }
    }
    changed.dedup();
    changed
}

/// Puts into the code's round table what the player's file (`now`) changes of the original's (`was`). The rounds changed.
/// Of the conditions only the code knows (`group_format_1`), and of the numbers of clubs while the league has not counted
/// its own, the one holds whose original rounds are the code's.
pub fn edit(was: &Json, now: &Json, stage: i32, season: &Season, league: bool, code: &mut [u8]) -> Result<Vec<usize>, String> {
    let written = |file: &Json, season: &Season| {
        let mut table = code.to_vec();
        write_stage(file, stage, season, league, &mut table).map(|_| table)
    };
    let mut cases = vec![season.clone()];
    cases.extend(season.open_conditions(was).into_iter().map(|c| Season { facts: vec![c], ..season.clone() }));
    if season.clubs == 0 {
        let counts = was.get("by_club_count").members().iter().filter_map(|(n, _)| n.parse().ok());
        cases.extend(counts.map(|clubs| Season { clubs, ..season.clone() }));
    }
    let mut found: Result<(usize, Season, Vec<u8>), String> = Err(String::new());
    for case in cases {
        match (written(was, &case), &found) {
            (Ok(original), _) => {
                let far = original.iter().zip(&*code).filter(|(a, b)| a != b).count();
                if found.as_ref().map_or(true, |f| far < f.0) {
                    found = Ok((far, case, original));
                }
            }
            (Err(e), Err(none)) if none.is_empty() => found = Err(e),
            _ => {}
        }
    }
    let (_, season, original) = found.map_err(|e| format!("the original's file: {}", e))?;
    let rounds = |file, count| rounds_of(file, stage, league, &season, count).map(Option::unwrap_or_default);
    let (old, new) = (rounds(was, usize::MAX)?, rounds(now, usize::MAX)?);
    if !old.is_empty() && new.len() != old.len() {
        return Err(format!("{} rounds, the original's file has {}", new.len(), old.len()));
    }
    let hub = written(now, &season)?;
    if !league {
        let count = code.len() / CUP_RECORD;
        let old = rounds(was, count)?;
        for (i, r) in rounds(now, count)?.iter().enumerate() {
            let (a, b) = (&original[i * CUP_RECORD..], &hub[i * CUP_RECORD..]);
            // the code leaves both unwritten in a round that has no use for them
            let third_match = |t: &[u8]| t[0x20] as i8 as i32 + t[0x21] as i8 as i32 > 2;
            if third_match(b) && !third_match(a) && r.json.get("bits").arr().len() < 4 {
                return Err(format!("round {}: a third match needs the fourth number of \"bits\"", i + 1));
            }
            let days_by_code = |t: &[u8], r: Option<&Round>| t[0xe] & 1 != 0 && r.is_none_or(|r| r.json.get("match_days").is_null());
            if days_by_code(b, Some(r)) && !days_by_code(a, old.get(i)) {
                return Err(format!("round {}: matches on days of their own (0x100 of \"bits\") without \"match_days\"", i + 1));
            }
        }
    }
    Ok(merge(code, &original, &hub, league))
}

/// Where two tables differ first, in what the file says of a round: (round, offset in the record).
pub fn first_difference(a: &[u8], b: &[u8], league: bool) -> Option<(usize, usize)> {
    let size = if league { LEAGUE_RECORD } else { CUP_RECORD };
    (0..a.len().min(b.len())).find(|&i| a[i] != b[i]).map(|i| (i / size, i % size))
}

/// The rounds of the game's stage `stage` in a season (−1 the main table), a `league`'s or a cup's; `None` when the file
/// has none for it. `count` is how many the game's table has: with more in the file, the ones that are there `only_if`
/// something go out.
pub fn rounds_of<'f>(file: &'f Json, stage: i32, league: bool, season: &Season, count: usize) -> Result<Option<Vec<Round<'f>>>, String> {
    static NONE: Json = Json::Null;
    let main = |season: &Season| value(file, "calendar", season).map_or(Ok(None), |c| calendar(c, season));
    let Some((k, group)) = stage_at(file, stage, league) else {
        return if stage == -1 { main(season) } else { value(file, "calendar", season).and_then(|c| c.get("by_stage").find(&stage.to_string())).map(|l| at_easter(plain(l), season.year)).transpose() };
    };
    let of = |member: &str| stage_value(file, k, member, season).unwrap_or(&NONE);
    if let [first, last] = of("rounds_from_main").arr() {
        let (first, last) = (first.int().unwrap_or(0).max(1) as usize - 1, last.int().unwrap_or(0).max(0) as usize);
        let rounds = main(season)?.unwrap_or_default();
        return rounds.get(first..last).filter(|r| !r.is_empty()).map(|r| Some(r.to_vec())).ok_or(format!("the main table has {} rounds, not {} to {}", rounds.len(), first + 1, last));
    }
    let halves = of("rounds_by_group_half").arr();
    let list = match of("rounds_by_group").arr().get(group) {
        Some(own) => own,
        None if halves.len() == 2 => &halves[(group as i64 >= of("count").int().unwrap_or(0) / 2) as usize],
        None => of("rounds"),
    };
    let mut rounds = plain(list);
    if rounds.is_empty() {
        return Ok(None);
    }
    if !league {
        rounds.sort_by_key(|r| is_third_place(r.json));
    }
    if rounds.len() > count {
        rounds.retain(|r| !r.json.has("only_if"));
    }
    if let Some(games) = of("group_matches").arr().get(group) {
        rounds.iter_mut().for_each(|r| r.slots.clear());
        for g in games.arr() {
            let i = g.get("round").int().and_then(|i| usize::try_from(i).ok());
            i.and_then(|i| rounds.get_mut(i)).ok_or("a match of a round the stage does not have")?.slots.push(g);
        }
    }
    if league {
        rounds = at_easter(rounds, season.year)?;
    }
    Ok(Some(rounds))
}

/// The rounds of a league's calendar: a list, the year-end block chosen by the date of a round, or segments chosen by
/// the days between two dates.
pub(crate) fn calendar<'f>(c: &'f Json, season: &Season) -> Result<Option<Vec<Round<'f>>>, String> {
    let c = c.get("by_legs").find(&season.legs.to_string()).unwrap_or(c);
    if !c.get("segments").is_null() {
        let mut all = Vec::new();
        for s in c.get("segments").arr() {
            let Some(choose) = s.find("choose") else {
                all.extend(plain(s.get("rounds")));
                continue;
            };
            let days = day_of(choose.get("second"), season.year)? - day_of(choose.get("first"), season.year)?;
            let below = choose.get("below").int().ok_or("a segment without \"below\"")?;
            all.extend(plain(choose.get(if (days as i64) < below { "near" } else { "far" })));
        }
        return at_easter(all, season.year).map(Some);
    }
    let mut all = plain(c.get("rounds"));
    let x = c.get("christmas");
    if !x.is_null() {
        let case = if x.get("mode").str() == Some("irish_christmas_midweek") {
            // the midweek round when 24 or 25 December is the Sunday nearest to 26 December
            let (sunday, ..) = Day::new(26, 12, season.year).nearest(6).date();
            if (24..=25).contains(&sunday) { "midweek".to_string() } else { "default".to_string() }
        } else {
            let at = x.get("reference").int().and_then(|i| all.get(i as usize)).ok_or("the year-end reference round")?;
            let day = day_of(at.json, season.year)?;
            if day.year() != season.year {
                return Err("the year-end reference round is not in the season's year".to_string());
            }
            (day - Day::new(1, 12, season.year) + 1 - number(x, "adjust", 0..=31, None)? as i32).to_string()
        };
        all.extend(plain(x.get("cases").find(&case).ok_or_else(|| format!("no year-end case \"{}\"", case))?));
    }
    all.extend(plain(c.get("after_christmas")));
    Ok(if all.is_empty() { None } else { Some(at_easter(all, season.year)?) })
}

/// Writes the rounds of a stage over a copy of the game's table of `count` records; `false` when the file has none for it.
pub fn write_stage(file: &Json, stage: i32, season: &Season, league: bool, table: &mut [u8]) -> Result<bool, String> {
    let size = if league { LEAGUE_RECORD } else { CUP_RECORD };
    let count = table.len() / size;
    let Some(rounds) = rounds_of(file, stage, league, season, count)? else { return Ok(false) };
    if rounds.len() != count {
        return Err(format!("{} rounds, the game has {}", rounds.len(), count));
    }
    for (i, (r, record)) in rounds.iter().zip(table.chunks_exact_mut(size)).enumerate() {
        if league { write_league(r, season.year, record) } else { write_cup(r, i, season.year, record) }.map_err(|e| format!("round {}: {}", i + 1, e))?;
    }
    Ok(true)
}

/// The bit of a cup round's match rules for matches with days of their own (`match_days`).
const FIXED_DATES: u8 = 1;

/// The round table of a stage of a competition the game has no code of: every round of the file, what it does not say 0;
/// `None` when it has none. A round that gives no days of its own is played on its date (empty days are Monday mornings).
pub fn table(file: &Json, stage: i32, season: &Season, league: bool) -> Result<Option<Vec<u8>>, String> {
    let Some(rounds) = rounds_of(file, stage, league, season, usize::MAX)? else { return Ok(None) };
    let mut table = vec![0; rounds.len() * if league { LEAGUE_RECORD } else { CUP_RECORD }];
    write_stage(file, stage, season, league, &mut table)?;
    if !league {
        for (_, record) in rounds.iter().zip(table.chunks_exact_mut(CUP_RECORD)).filter(|(r, _)| r.json.get("match_days").is_null()) {
            record[0xe] &= !FIXED_DATES;
        }
    }
    Ok(Some(table))
}

/// The match for the third place: the last record of a cup's table, outside the bracket.
pub const THIRD_PLACE: i64 = 0x8c;

/// Whether a round of a file is that match: the game has it after the final, wherever the file lists it.
pub fn is_third_place(round: &Json) -> bool {
    round.get("name").int() == Some(THIRD_PLACE)
}

/// The name of that match in a stage of its own: with the other one the game waits for the losers of a round before it, and nobody plays.
pub const THIRD_PLACE_ALONE: i64 = 310;

/// The numbers of a cup's rounds for the clubs there are, `late[r]` of them waiting for the round `r` (from 0): the file's
/// when they add up to those clubs, else a bracket's, without the first rounds the clubs are too few for, with as many
/// winners as the last round has ties, or fewer when some would have no rival. `Err` with the most clubs the rounds hold.
pub fn fit(table: &mut Vec<u8>, clubs: usize, late: &[usize]) -> Result<(), usize> {
    let word = |t: &[u8], r: usize, at: usize| u16::from_le_bytes([t[r * CUP_RECORD + at], t[r * CUP_RECORD + at + 1]]) as usize;
    let count = table.len() / CUP_RECORD;
    let rounds = count - (count > 1 && word(table, count - 1, 7) == THIRD_PLACE as usize) as usize;
    let new: Vec<usize> = (0..rounds).map(|r| word(table, r, 0x1c)).collect();
    let waiting = |r: usize| late.get(r).copied().unwrap_or(0);
    // (the second round has the ones who wait for it and the ones without a rival in the first; when nobody says a round, the
    // first of the list enter in the first one and the others as the file's numbers go)
    let said = (1..rounds).any(|r| waiting(r) > 0);
    if new.iter().sum::<usize>() == clubs && (!said || (1..rounds).all(|r| if r == 1 { new[r] >= waiting(r) } else { new[r] == waiting(r) })) {
        return Ok(());
    }
    let winners = if rounds == 0 { 1 } else { word(table, rounds - 1, 0x1a) };
    let (skip, numbers) = bracket_to(winners, clubs, late, rounds).or_else(|most| if most == 0 && clubs > 1 { bracket_to(clubs / 2, clubs - clubs % 2, late, rounds) } else { Err(most) })?;
    if numbers.len() < 2 {
        table.truncate(rounds * CUP_RECORD); // only the final: nobody for a third place
    }
    table.drain(..skip * CUP_RECORD);
    for (r, record) in table.chunks_exact_mut(CUP_RECORD).enumerate() {
        put(record, 9, &(r as u16).to_le_bytes());
        for (k, n) in numbers.get(r).into_iter().flatten().enumerate() {
            put(record, 0x18 + 2 * k, &(*n as u16).to_le_bytes());
        }
    }
    Ok(())
}

/// The one round of the matches between clubs level on points: every pair is a tie of it, the last included.
pub fn fit_ties(table: &mut Vec<u8>, clubs: usize) {
    table.truncate(CUP_RECORD);
    for (k, n) in [clubs, clubs / 2, clubs, 0].into_iter().enumerate() {
        put(table, 0x18 + 2 * k, &(n as u16).to_le_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::LIBRARY;

    #[test]
    fn the_rounds_for_the_clubs_there_are() {
        let word = |t: &[u8], r: usize, at: usize| u16::from_le_bytes([t[r * CUP_RECORD + at], t[r * CUP_RECORD + at + 1]]);
        let numbers = |t: &[u8]| (0..t.len() / CUP_RECORD).map(|r| [0x18, 0x1a, 0x1c, 0x1e].map(|at| word(t, r, at))).collect::<Vec<_>>();
        let whole = table(&file("kor_fa_cup"), -1, &Season { year: 2001, ..Season::default() }, false).unwrap().unwrap();
        let mut t = whole.clone();
        assert_eq!((fit(&mut t, 32, &[]), t == whole), (Ok(()), true)); // the file's own
        assert_eq!((fit(&mut t.clone(), 24, &[0, 0, 4]), fit(&mut t, 20, &[0, 0, 4])), (Err(20), Ok(())));
        assert_eq!(numbers(&t), [[16, 8, 16, 0], [8, 4, 0, 0], [8, 4, 4, 16], [4, 2, 0, 0], [2, 1, 0, 0]]);
        let mut t = whole.clone();
        assert_eq!(fit(&mut t, 6, &[]), Ok(()));
        assert_eq!(numbers(&t), [[4, 2, 4, 0], [4, 2, 2, 4], [2, 1, 0, 0]]);
        assert_eq!((word(&t, 0, 9), word(&t, 0, 7), word(&t, 2, 7)), (0, word(&whole, 2, 7), 150)); // counted from 0, with their names
        assert_eq!(fit(&mut whole.clone(), 33, &[]), Err(32));
        // the Intertoto Cup: 60 clubs that enter in three rounds and three finals, as the file says when nobody waits for a round
        let toto = table(&file("uefa_intertoto_cup"), -1, &Season { year: 2001, ..Season::default() }, false).unwrap().unwrap();
        let mut t = toto.clone();
        assert_eq!((fit(&mut t, 60, &[]), t == toto, fit(&mut t, 59, &[]), numbers(&t)[4]), (Ok(()), true, Ok(()), [6, 3, 0, 0]));
        // the UEFA Cup: the numbers of its rounds depend on how many enter; two are one round more, for one club over
        let uefa = table(&file("uefa_cup"), -1, &Season { year: 2001, ..Season::default() }, false).unwrap().unwrap();
        let mut late = vec![0, 0, 55, 0, 8];
        let mut t = uefa.clone();
        assert_eq!((fit(&mut t, 145, &late), numbers(&t)), (Ok(()), vec![[82, 41, 82, 0], [96, 48, 55, 82], [48, 24, 0, 0], [32, 16, 8, 137], [16, 8, 0, 0], [8, 4, 0, 0], [4, 2, 0, 0], [2, 1, 0, 0]]));
        let mut t = uefa.clone();
        assert_eq!((fit(&mut t, 146, &late), &numbers(&t)[..3]), (Ok(()), &[[2, 1, 2, 0], [82, 41, 81, 2], [96, 48, 55, 83]][..]));
        late[2] = 57; // two clubs too few in the qualifying round: two go through without a rival
        let mut t = uefa.clone();
        assert_eq!((fit(&mut t, 143, &[0, 0, 55, 0, 8]), &numbers(&t)[..2]), (Ok(()), &[[78, 39, 78, 0], [96, 48, 57, 78]][..]));
        // as many winners as the clubs make: 26 for a round of fourteen ties
        let mut t = uefa[CUP_RECORD..2 * CUP_RECORD].to_vec();
        assert_eq!((fit(&mut t, 27, &[]), numbers(&t)), (Ok(()), vec![[26, 13, 26, 0]]));
        // the match for the third place is the last of the game's, wherever the file has it
        let mut f = file("kor_fa_cup");
        for (k, name) in [(3, THIRD_PLACE), (4, 150)] {
            f.set(&format!("stages.0.rounds.{k}.name"), name);
        }
        let moved = table(&f, -1, &Season { year: 2001, ..Season::default() }, false).unwrap().unwrap();
        assert_eq!([3, 4].map(|r| (word(&moved, r, 7), word(&moved, r, 9))), [(150, 3), (THIRD_PLACE as u16, 4)]);
        // it stays with a semi-final and goes with the final alone
        let mut t = [&whole[3 * CUP_RECORD..], &whole[4 * CUP_RECORD..]].concat();
        t[2 * CUP_RECORD + 7] = THIRD_PLACE as u8;
        let mut two = t.clone();
        assert_eq!((fit(&mut t, 4, &[]), fit(&mut two, 2, &[]), t.len(), two.len()), (Ok(()), Ok(()), 3 * CUP_RECORD, CUP_RECORD));
        assert_eq!(numbers(&t)[..2], [[4, 2, 4, 0], [2, 1, 0, 0]]);
    }

    fn file(id: &str) -> Json {
        Json::parse(LIBRARY.iter().find(|(k, _)| *k == id).unwrap().1).unwrap()
    }

    /// Every day of four centuries: its date, against a walk from month to month, and its weekday, against Sakamoto's
    /// formula and the engine's (`weekday` of rust/src/date.rs).
    #[test]
    fn days_and_weekdays() {
        let of = |d, m, y| format!("{} {}", WEEKDAYS[Day::new(d, m, y).weekday() as usize], Day::new(d, m, y));
        assert_eq!([of(18, 8, 2001), of(29, 2, 2004), of(1, 1, 2000)], ["sat 18/08/2001", "sun 29/02/2004", "sat 01/01/2000"]);
        assert_eq!([of(29, 2, 2001), of(31, 4, 2002)], ["thu 01/03/2001", "wed 01/05/2002"]);
        let mut day = Day::new(1, 1, 1800);
        for year in 1800..2200 {
            let leap = if year % 100 == 0 { year % 400 == 0 } else { year % 4 == 0 } as i32;
            let mut of_year = 0;
            for (i, days) in [31, 28 + leap, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31].into_iter().enumerate() {
                let month = i as i32 + 1;
                for date in 1..=days {
                    assert_eq!((day.date(), day), ((date, month, year), Day::new(date, month, year)));
                    let y = year - (month < 3) as i32;
                    let sakamoto = (y + y / 4 - y / 100 + y / 400 + [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4][i] + date + 6) % 7;
                    let e = year - 1600;
                    let engine = (e / 400 + e * 365 - e / 100 + e / 4 + of_year - leap) % 7;
                    let engine = if engine > 0 { engine - 1 } else { 6 };
                    assert_eq!([day.weekday() as i32, engine], [sakamoto; 2], "{day}");
                    (day, of_year) = (day.plus(1), of_year + 1);
                }
            }
        }
        // `adjust_week` of rust/src/date.rs
        for (k, weekday) in (0..14).flat_map(|k| (0..7).map(move |w| (k, w))) {
            let day = Day::new(18, 8, 2001).plus(k);
            let mut back = day.weekday() as i32 - weekday as i32;
            if back < -3 {
                back += 7;
            } else if back > 3 {
                back -= 7;
            }
            assert_eq!(day.nearest(weekday), day.plus(-back));
        }
    }

    #[test]
    fn dates_as_the_game_counts_them() {
        let at = |v: &str| date(&Json::parse(v).unwrap(), 2001);
        assert_eq!((at(r#"{"date": "01/01"}"#), at(r#"{"date": "31/12", "year": -1}"#)), (Ok((0, 0)), Ok((365, -1))));
        assert_eq!(at(r#"{"date": "31/04", "weekday": null}"#), at(r#"{"date": "01/05", "weekday": -1}"#));
        assert_eq!(at(r#"{"date": "19/08", "weekday": "sat"}"#), at(r#"{"date": "18/08"}"#)); // a Sunday, to the Saturday before
        assert_eq!(at(r#"{"date": "31/12", "year": 1, "weekday": "fri"}"#), Ok((2, 2))); // a Tuesday, to the Friday of the next year
        for bad in [r#""date": "32/01""#, r#""date": "01/13""#, r#""date": "x""#, r#""year": 0"#, r#""date": "01/01", "year": 6"#, r#""date": "01/01", "weekday": "sab""#] {
            assert!(at(&format!("{{{bad}}}")).is_err(), "{bad}");
        }
    }

    /// The Easters of the game's first seasons and of the first and last days it can be on; and the rounds that go by it.
    #[test]
    fn rounds_by_easter() {
        let on = |y: i32| easter(y).to_string();
        assert_eq!([on(2001), on(2002), on(2008), on(2011), on(2026)], ["15/04/2001", "31/03/2002", "23/03/2008", "24/04/2011", "05/04/2026"]);
        assert_eq!([on(1818), on(1943), on(1900), on(2100)], ["22/03/1818", "25/04/1943", "15/04/1900", "28/03/2100"]);
        assert!((1600..2600).all(|y| easter(y).weekday() == 6 && (Day::new(22, 3, y)..=Day::new(25, 4, y)).contains(&easter(y))));
        assert_eq!(["easter", "easter-2", "easter+39", "easter2", "easter+", "easter+99", "Easter", "10/04"].map(from_easter), [Some(0), Some(-2), Some(39), None, None, None, None, None]);
        assert!((-60..=70).all(|n| from_easter(&easter_text(n)) == Some(n)));
        let at = |v: &str, year: i32| day_of(&Json::parse(v).unwrap(), year).map(|d| d.to_string());
        assert_eq!((at(r#"{"date": "easter+1", "year": 1}"#, 2001), at(r#"{"date": "easter+39", "weekday": "sat"}"#, 2002)), (Ok("01/04/2002".to_string()), Ok("11/05/2002".to_string())));
        // England: the Saturday near Easter becomes Good Friday and the Monday; a round of only those years; all in the order of the days
        let list = r#"[{"date": "28/03", "year": 1, "weekday": "sat", "slot": 1, "only_at_easter": true}, {"date": "04/04", "year": 1, "weekday": "sat", "slot": 1, "at_easter": ["easter-2", "easter+1"]},
            {"date": "11/04", "year": 1, "weekday": "sat", "slot": 1, "at_easter": "easter-1"}, {"date": "easter+3", "year": 1, "slot": 2}]"#;
        let file = Json::parse(&format!(r#"{{"calendar": {{"rounds": {list}}}}}"#)).unwrap();
        let days = |year: i32| calendar(file.get("calendar"), &Season { year, ..Season::default() }).unwrap().unwrap().iter().map(|r| { let (d, m, _) = r.day(year).unwrap().date(); format!("{d}/{m}") }).collect::<Vec<_>>().join(" ");
        assert_eq!([2001, 2013, 2014, 2003].map(days), ["30/3 3/4 6/4 13/4", "5/4 12/4 23/4", "3/4 6/4 8/4 11/4", "3/4 10/4 14/4"]);
    }

    /// A stretch of the main table with nothing in it is no table: its first record would be read.
    /// A play-off that ends with two ties has two winners, whoever enters.
    #[test]
    fn several_winners() {
        let cup = table(&file("kor_fa_cup"), -1, &Season { year: 2001, ..Season::default() }, false).unwrap().unwrap();
        let mut t = cup[2 * CUP_RECORD..4 * CUP_RECORD].to_vec();
        assert_eq!(fit(&mut t, 7, &[]), Ok(()));
        let numbers: Vec<u8> = t.chunks_exact(CUP_RECORD).flat_map(|r| [r[0x18], r[0x1a], r[0x1c], r[0x1e]]).collect();
        assert_eq!(numbers, [6, 3, 6, 0, 4, 2, 1, 6]);
    }

    #[test]
    fn a_stretch_of_the_main_table() {
        let of = |stretch: &str| {
            let round = r#"{"date": "18/08", "slot": 1}"#;
            let file = format!(r#"{{"calendar": {{"rounds": [{round}, {round}]}}, "stages": [{{"stage": 0, "type": "league", "rounds_from_main": {stretch}}}]}}"#);
            table(&Json::parse(&file).unwrap(), 0, &Season { year: 2001, ..Season::default() }, true).map(|t| t.unwrap_or_default().len() / LEAGUE_RECORD)
        };
        assert_eq!((of("[1, 2]"), of("[2, 2]")), (Ok(2), Ok(1)));
        assert!(["[2, 1]", "[1, 3]", "[1, []]", "[3, 2]"].iter().all(|s| of(s).is_err()));
    }

    /// The matches of a round have a time of day, and eight of them may move.
    #[test]
    fn what_a_round_has_no_place_for() {
        let league = |round: &str, moved: &str, n: usize| {
            let (round, moved) = (Json::parse(round).unwrap(), Json::parse(moved).unwrap());
            let mut record = [0; LEAGUE_RECORD];
            write_league(&Round { json: &round, slots: vec![&moved; n], moved: None }, 2001, &mut record).map(|_| record)
        };
        let (round, moved) = (r#"{"date": "18/08", "slot": 1}"#, r#"{"weekday": "sun", "slot": 2, "matches": 3}"#);
        let full = league(round, moved, 8).unwrap();
        assert_eq!((full[..5].to_vec(), &full[0x36..0x3d]), (vec![229, 0, 0, 0, 1], &[0, 0, 0, 0, 6, 2, 3][..]));
        assert!(league(round, moved, 9).is_err());
        assert!(league(r#"{"date": "18/08"}"#, moved, 0).is_err() && league(round, r#"{"weekday": "sun", "matches": 3}"#, 1).is_err());
        assert!(league(round, r#"{"slot": 2, "matches": 5}"#, 1).is_err() && league(round, r#"{"slot": 2}"#, 1).is_err());
    }

    #[test]
    fn a_league_round_and_a_cup_round() {
        let f = file("eng_first");
        let mut t = vec![0xaau8; 46 * LEAGUE_RECORD];
        let season = Season { year: 2001, legs: 2, ..Season::default() };
        assert_eq!(write_stage(&f, -1, &season, true, &mut t), Ok(true));
        // 12 August 2001 moved to Saturday the 11th, in the afternoon, two matches on Sunday afternoon
        assert_eq!(t[..5], [222, 0, 0, 0, 1]);
        assert_eq!(t[5..19], [0, 0, 0, 0, 6, 1, 2, 0, 0, 0, 0, 0xff, 0xff, 0xff]);
        let mut short = vec![0u8; 38 * LEAGUE_RECORD];
        assert!(write_stage(&f, -1, &season, true, &mut short).is_err());
        let whole = table(&f, -1, &season, true).unwrap().unwrap();
        assert_eq!((whole.len(), &whole[..19]), (46 * LEAGUE_RECORD, &t[..19]));
        assert_eq!(table(&f, 7, &season, true), Ok(None));
        // its matches on television go one after the other, in the order of their numbers, then the end mark
        let league = |slot: &str, tv: &[&str]| {
            let list = Json::parse(&format!(r#"[{{"date": "18/08", "tv": [{}] {}}}]"#, tv.join(","), slot)).unwrap();
            let mut record = [0xaau8; LEAGUE_RECORD];
            write_league(&plain(&list)[0], 2001, &mut record).map(|_| record)
        };
        let (slot, match_3, sunday) = (r#", "slot": 1"#, r#"{"match": 3, "weekday": 5, "slot": 2, "matches": 1}"#, r#"{"weekday": 6, "slot": 2, "matches": 1}"#);
        assert_eq!(league(slot, &[match_3, sunday]).unwrap()[5..26], [0, 0, 0, 0, 5, 2, 1, 0, 0, 0, 0, 6, 2, 1, 0, 0, 0, 0, 0xff, 0xff, 0xff]);
        assert!(league(slot, &[sunday; 8]).is_ok() && league(slot, &[sunday; 9]).is_err());
        assert!(league("", &[]).is_err() && league(slot, &[r#"{"weekday": 6, "matches": 1}"#]).is_err()); // without a time of day
        assert!(league(slot, &[r#"{"slot": 2, "matches": 1}"#]).is_err()); // without its weekday

        // a round has room for eight matches of its own day
        let nine = Json::Arr(vec![Json::parse(r#"{"weekday": "sun", "slot": "evening", "matches": 1}"#).unwrap(); 9]);
        let date = f.at("calendar.rounds.0");
        assert!(write_league(&Round { json: date, slots: nine.arr()[..8].iter().collect(), moved: None }, 2001, &mut t[..LEAGUE_RECORD]).is_ok());
        assert!(write_league(&Round { json: date, slots: nine.arr().iter().collect(), moved: None }, 2001, &mut t[..LEAGUE_RECORD]).is_err());

        let mut round = Json::parse(r#"{"draw": {"date": "01/12", "year": 0, "weekday": null}, "match": {"date": "05/01", "year": 1, "weekday": "sat", "slot": "afternoon"},
            "home": 0, "name": 103, "bits": [0, 131, 2], "match_category": 5, "teams": [64, 32, 44, 20], "pairing": [0, 1, 0], "prizes": [0, 30000, -1]}"#).unwrap();
        let cup = |round: &Json| {
            let mut record = [0xaau8; CUP_RECORD];
            write_cup(&Round { json: round, slots: vec![], moved: None }, 2, 2001, &mut record).map(|_| record)
        };
        let record = cup(&round).unwrap();
        assert_eq!(record[..0xb], [0x4e, 1, 0, 4, 0, 1, 1, 103, 0, 2, 0]);
        assert_eq!(record[0xb..0x13], [0, 0, 131, 0, 2, 0, 0xaa, 0xaa]); // the third match's rules only when the file gives them
        assert_eq!(record[0x64..], [0xff; 4]);
        let without = |path: &str, v: Json| {
            let mut round = round.clone();
            round.set(path, v);
            cup(&round).is_err()
        };
        assert!(without("match.weekday", "someday".into()) && without("match.slot", Json::Null));
        assert!(without("prizes.1", 3_000_000_000i64.into()) && without("prizes.1", (-5i64).into()));
        let named = |i: usize, name: i64| {
            let (mut round, mut record) = (round.clone(), [0u8; CUP_RECORD]);
            round.set("name", name);
            write_cup(&Round { json: &round, slots: vec![], moved: None }, i, 2001, &mut record).unwrap();
            u16::from_le_bytes([record[7], record[8]]) as i64
        };
        assert_eq!([named(0, THIRD_PLACE), named(2, THIRD_PLACE), named(0, 150)], [THIRD_PLACE_ALONE, THIRD_PLACE, 150]);
        let zeros = |n: usize| Json::Arr(vec![0i64.into(); n]);
        assert!(without("prizes", zeros(4)) && without("pairing", zeros(4)) && without("bits", zeros(5)) && !without("bits", zeros(4)));
        // the days of its matches end after the last one, where the game looks at them
        round.set("match_days", Json::parse(r#"[{"slot": 1, "weekday": 6, "time": 2, "code": 3}, {"slot": 0, "weekday": 5, "time": 1, "code": 3}]"#).unwrap());
        assert_eq!(cup(&round).unwrap()[0x23..0x38], [0, 0, 0, 0, 5, 1, 3, 0, 0, 0, 0, 6, 2, 3, 0xaa, 0xaa, 0xaa, 0xaa, 0xaa, 0xaa, 0xaa]);
        round.set("bits.1", 0x100i64);
        assert_eq!(cup(&round).unwrap()[0x31..0x38], [0, 0, 0, 0, 0xff, 0xff, 0xff]);
        // a day needs its time and its weekday, and none comes after the end of the list
        for (path, v) in [("match_days.0.time", Json::Null), ("match_days.0.weekday", Json::Null), ("match_days.1.code", (-1i64).into())] {
            let mut round = round.clone();
            assert!(round.set(path, v) && cup(&round).is_err(), "{}", path);
        }
    }

    /// The ground of a round in words, and one by its name, whose place in the game's table goes in the upper half.
    #[test]
    fn a_ground_in_words_and_by_its_name() {
        let read = |record: &[u8], at: usize| u32::from_le_bytes(record[at..at + 4].try_into().unwrap());
        let cup = |more: &str| {
            let round = Json::parse(&format!(r#"{{"match": {{"date": "05/01", "slot": "afternoon"}}, "draw": {{"date": "01/12"}}, "name": 150, "bits": [0, 257, 0], "match_category": 5, "pairing": [0, 1, 0], "prizes": [0, 0, 0], {more}}}"#)).unwrap();
            let mut record = [0xaau8; CUP_RECORD];
            write_cup(&Round { json: &round, slots: vec![], moved: None }, 0, 2001, &mut record).map(|_| (read(&record, 0x13), read(&record, 0x23)))
        };
        let day = |more: &str| format!(r#""match_days": [{{"weekday": "sat", "time": "evening", "code": 3 {more}}}]"#);
        assert_eq!(cup(&format!(r#""home": "national_stadium", {}"#, day(r#", "venue": "largest_2""#))), Ok((4, 0x80)));
        assert_eq!((cup(&format!(r#""home": 32, {}"#, day(""))), cup(&format!(r#""home": "drawn", {}"#, day("")))), (Ok((32, 0)), Ok((0xaaaa_aaaa, 0))));
        assert!(cup(&format!(r#""home": "moon", {}"#, day(""))).is_err() && cup(&day("")).is_err());
        let named = |v: &Json| (v.get("stadium").str() == Some("Wembley")).then_some(7);
        assert!(STADIUM.set(named).is_ok());
        assert_eq!(cup(&format!(r#""home": 0, "venue": {{"stadium": "Wembley"}}, {}"#, day(""))), Ok((8 << 16 | 0x10, 8 << 16 | 0x10)));
        assert_eq!(cup(&format!(r#""home": 0, {}"#, day(r#", "venue": {"stadium": "Nowhere"}"#))), Ok((0, 8)));
        let league = |more: &str| {
            let list = Json::parse(&format!(r#"[{{"date": "18/08", "slot": 1, "tv": [{{"weekday": "sun", "slot": 2, "matches": 1}}] {more}}}]"#)).unwrap();
            let mut record = [0u8; LEAGUE_RECORD];
            write_league(&plain(&list)[0], 2001, &mut record).map(|_| (read(&record, 0x3d), read(&record, 5)))
        };
        // the host of the group, which holds for the matches moved to another day too
        assert_eq!((cup(&format!(r#""home": "host", {}"#, day(""))), league(r#", "value": "host""#)), (Ok((HOST_GROUND, HOST_GROUND)), Ok((HOST_GROUND, HOST_GROUND))));
        assert_eq!((league(r#", "value": "neutral_50k""#), league(r#", "venue": {"stadium": "Wembley"}"#)), (Ok((0x20, 0)), Ok((8 << 16 | 0x10, 8 << 16 | 0x10))));
    }

    #[test]
    fn the_matches_of_a_group_and_the_rounds_of_a_half() {
        let season = Season { year: 2002, ..Season::default() };
        let f = file("fifa_world_cup");
        let mut t = vec![0u8; 3 * LEAGUE_RECORD];
        assert_eq!(write_stage(&f, 1, &season, true, &mut t), Ok(true)); // the third group
        let first = f.at("stages.0.group_matches.2").arr().iter().find(|g| g.get("round").int() == Some(1)).unwrap();
        let at = LEAGUE_RECORD + 5 + 7 * first.get("match").int().unwrap() as usize;
        assert_eq!(t[at + 4] as i32, weekday(first.get("weekday")).unwrap());
        assert_eq!(t[at..at + 4], (first.get("value").int().unwrap() as u32).to_le_bytes());
        let f = file("bra_reg_rio");
        let half = rounds_of(&f, 1, true, &season, 11).unwrap().unwrap();
        assert_eq!(half.len(), 11);
        assert_eq!(half[0].json, f.at("calendar.rounds.11"));
    }

    #[test]
    fn only_what_the_hub_changes_goes_in() {
        let f = file("eng_first");
        let mut hub = f.clone();
        assert!(hub.set("calendar.rounds.1.date", "26/08"));
        let season = Season { year: 2001, legs: 2, ..Season::default() };
        let mut code = vec![0u8; 46 * LEAGUE_RECORD];
        write_stage(&f, -1, &season, true, &mut code).unwrap();
        code[LEAGUE_RECORD + 4] = 2; // an option of the game moved the second and the third round to the evening
        code[2 * LEAGUE_RECORD + 4] = 2;
        let (mut a, mut b) = (code.clone(), code.clone());
        write_stage(&f, -1, &season, true, &mut a).unwrap();
        write_stage(&hub, -1, &season, true, &mut b).unwrap();
        let before = code.clone();
        assert_eq!(merge(&mut code, &a, &b, true), [1]);
        assert_eq!(first_difference(&before, &code, true), Some((1, 0)));
        assert_eq!((code[LEAGUE_RECORD + 4], code[2 * LEAGUE_RECORD + 4]), (2, 2)); // the option's evening stays
        assert_eq!(code[LEAGUE_RECORD..LEAGUE_RECORD + 4], b[LEAGUE_RECORD..LEAGUE_RECORD + 4]);
    }

    #[test]
    fn the_condition_only_the_code_knows() {
        let f = file("fifa_wcq_south_america");
        let season = Season { year: 2002, ..Season::default() };
        let conditions = season.open_conditions(&f);
        assert_eq!(conditions, ["two_or_more_exempt"]);
        let own = Season { facts: conditions, ..season.clone() };
        let (stage, league) = (-3..20).flat_map(|s| [(s, true), (s, false)]).find(|&(s, l)| {
            let of = |season: &Season| rounds_of(&f, s, l, season, usize::MAX).unwrap().map(|r| r.iter().map(|r| r.json.text()).collect::<String>());
            of(&own) != of(&season)
        }).expect("a stage the condition changes");
        let n = rounds_of(&f, stage, league, &own, usize::MAX).unwrap().unwrap().len();
        let mut code = vec![0u8; n * if league { LEAGUE_RECORD } else { CUP_RECORD }];
        write_stage(&f, stage, &own, league, &mut code).unwrap();
        let before = code.clone();
        assert_eq!(edit(&f, &f, stage, &season, league, &mut code), Ok(vec![]));
        assert_eq!(code, before);
        let mut short = code[..code.len() - if league { LEAGUE_RECORD } else { CUP_RECORD }].to_vec();
        assert!(edit(&f, &f, stage, &season, league, &mut short).is_err());
    }

    /// Changes of the player's over the code's table, which has the rounds the original's file says, or `less`.
    #[test]
    fn what_the_code_has_no_room_for() {
        let edited = |id: &str, stage: i32, league: bool, clubs: i64, less: usize, change: &dyn Fn(&mut Json)| {
            let (was, mut now) = (file(id), file(id));
            change(&mut now);
            let season = Season { year: 2001, clubs, ..Season::default() };
            let count = rounds_of(&was, stage, league, &season, usize::MAX).unwrap().unwrap().len() - less;
            let mut code = vec![0xaau8; count * if league { LEAGUE_RECORD } else { CUP_RECORD }];
            assert_eq!(write_stage(&was, stage, &season, league, &mut code), Ok(true), "{}", id);
            edit(&was, &now, stage, &Season { clubs: 0, ..season }, league, &mut code)
        };
        // the UEFA Cup has 9 rounds, or 8 without the first
        let rounds = |change: fn(&mut Vec<Json>)| move |f: &mut Json| change(f.at_mut("stages.0.rounds").unwrap().arr_mut().unwrap());
        assert!(edited("uefa_cup", -1, false, 0, 1, &rounds(|r| drop(r.remove(3)))).is_err());
        assert!(edited("uefa_cup", -1, false, 0, 0, &rounds(|r| r.push(r[3].clone()))).is_err());
        for none in [Json::Null, Json::Obj(Vec::new())] {
            assert!(edited("eng_prm", -1, true, 0, 0, &|f| assert!(f.set("calendar", none.clone()))).is_err());
        }
        // a third match and days of their own, in the quarter-finals of the FA Cup, which have neither
        let cup = |changes: &[(&str, Json)]| edited("eng_fa_cup", -1, false, 0, 0, &|f| {
            changes.iter().for_each(|(k, v)| assert!(f.at_mut("stages.0.rounds.6").unwrap().set(k, v.clone())));
        });
        let bits = |b: &[i64]| Json::Arr(b.iter().map(|n| (*n).into()).collect());
        assert!(cup(&[("pairing.0", 2i64.into())]).is_err());
        assert_eq!(cup(&[("pairing.0", 2i64.into()), ("bits", bits(&[0, 0, 0, 3]))]), Ok(vec![6]));
        assert!(cup(&[("bits.1", 0x100i64.into())]).is_err());
        assert_eq!(cup(&[("bits.1", 0x100i64.into()), ("match_days", bits(&[]))]), Ok(vec![6]));
        // fewer days than the original's
        assert_eq!(edited("fifa_world_cup", 7, false, 0, 0, &|f| assert!(f.remove("stages.1.rounds.0.match_days.7"))), Ok(vec![0]));
        // a match of a round its group does not have
        assert!(edited("fifa_world_cup", -1, true, 0, 0, &|f| assert!(f.set("stages.0.group_matches.0.0.round", 7i64))).is_err());
        // 14 clubs in the First Division of Norway, not counted yet
        assert_eq!(edited("nor_first", -1, true, 14, 0, &|f| assert!(f.set("by_club_count.14.calendar.segments.0.rounds.0.date", "29/04"))), Ok(vec![0]));
    }

    /// Every stage of every file of the original library has its rounds written in every season.
    #[test]
    fn the_library_writes_in_every_season() {
        let (mut stages, mut wrong, mut main) = (0, Vec::new(), Vec::new());
        for (id, text) in LIBRARY.iter().filter(|(k, _)| !k.starts_with("nation")) {
            let f = Json::parse(text).unwrap();
            let conditions = Season::default().open_conditions(&f);
            let numbers = |path: &str| [0].into_iter().chain(f.at(path).members().iter().filter_map(|(k, _)| k.parse().ok())).collect::<Vec<i64>>();
            let (legs, clubs) = (&numbers("calendar.by_legs"), &numbers("by_club_count"));
            for (year, legs, clubs) in (1999..2016).flat_map(|y| legs.iter().flat_map(move |l| clubs.iter().map(move |c| (y, *l, *c)))) {
                for fact in 0..=conditions.len() {
                    let season = Season { year, legs, clubs, facts: conditions.get(fact).copied().into_iter().collect(), ..Season::default() };
                    for (stage, league) in (-3..40).flat_map(|s| [(s, true), (s, false)]) {
                        let rounds = rounds_of(&f, stage, league, &season, usize::MAX).unwrap_or_else(|e| panic!("{} stage {} in {}: {}", id, stage, year, e));
                        let Some(rounds) = rounds.filter(|r| r[0].json.has("date") == league) else { continue };
                        if !league && rounds.iter().any(|r| r.json.at("bits.1").int().is_some_and(|b| b & 0x100 != 0) && r.json.get("match_days").is_null()) {
                            wrong.push(format!("{} stage {}: matches with days of their own (0x100), and no match_days", id, stage));
                        }
                        let mut table = vec![0u8; rounds.len() * if league { LEAGUE_RECORD } else { CUP_RECORD }];
                        if let Err(e) = write_stage(&f, stage, &season, league, &mut table) {
                            wrong.push(format!("{} stage {}: {}", id, stage, e));
                        }
                        stages += 1;
                        if stage == -1 {
                            main.push((*id, rounds.len()));
                        }
                    }
                }
            }
        }
        wrong.sort();
        wrong.dedup();
        assert!(wrong.is_empty(), "{:#?}", wrong);
        assert!(stages > 3000, "{}", stages);
        // the calendars of another number of round robins or of clubs too
        assert!([("ire_first", 34), ("ire_first", 36), ("ire_prm", 34), ("ire_prm", 36), ("nor_first", 26), ("nor_first", 30)].iter().all(|x| main.contains(x)));
    }
}
