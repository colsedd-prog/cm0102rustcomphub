//! The discipline of a ruling body as a rule of numbers (FORMATO §8.4): read from the `discipline` list of a nation's file or of the
//! world's, and judged for one player after a match: his cards, the day and his counts go in, the bans come out. It knows nothing of
//! the game's classes: the game's own bodies keep their routines (`central_discipline.rs` in the engine puts an edited rule in the
//! place of one), and a new body needs nothing but its rule.

use crate::json::Json;
use crate::library::LIBRARY;
use crate::rounds::{Day, WEEKDAYS};
use std::cell::LazyCell;
use std::ops::RangeInclusive;

/// The key of the file of the world and the continents (`world.json`), neither a competition nor a nation.
pub const WORLD: &str = "world";

/// The rule set of the first body of the hub's own, after the game's 43, and the last one there may be: the game reads it as
/// a signed byte.
pub const OWN_BODIES: i64 = 43;
const LAST_BODY: i64 = 127;
/// What a competition whose cards count in it alone says in `constructor.discipline`.
pub const OWN: &str = "own";

/// The card rule of a competition of its own whose nation or continent has no body: every second match with a yellow card, and a
/// red card, a match out.
const PLAIN: &str = r#"{"scale": 10, "mode": "per_yellows", "params": {"counted": "one_per_match", "counted_with_red": true, "when": "crossed", "bans": [],
    "then": {"from": 2, "every": 2, "matches": 1}, "amount": "since_last", "starts": 0, "red": {"matches": 1, "offence_ban": null}, "reason_of_both": "count",
    "new_season": "clear", "warning": null}}"#;

/// What a body keeps of a player between two matches (the fields of his entry).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Count {
    pub yellows: u8,
    pub reds: u8,
    pub points: u16,
    /// The matches of late with a card (`clean_matches`) or a booking (`match_window`), or the points bans of this season
    /// and the last two with the year they last moved back (`grows_with_seasons`).
    pub history: [u8; 3],
}

/// A player's cards of one match: the bookings (two with a second yellow card), whether he was sent off and the offence
/// codes of the first and the second card.
#[derive(Clone, Copy, Debug)]
pub struct Cards {
    pub bookings: u8,
    pub red: bool,
    pub offences: [i8; 2],
}

/// The day of a match: its year, the day of the year from 0 and the year of its season.
#[derive(Clone, Copy, Debug)]
pub struct MatchDay {
    pub year: i32,
    pub day: i32,
    pub season: i32,
}

/// When a ban starts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Start {
    /// So many days from today.
    In(u32),
    /// The first such weekday after today (0 = Monday).
    Next(u16),
    /// The first such weekday, today included.
    FromToday(u16),
    /// This day of the month, of the next month when it is past.
    DayOfMonth(u32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ban {
    pub matches: i32,
    /// 0 points, 1 bookings, 2 a red card, with the number the text shows.
    pub reason: u8,
    pub amount: i32,
    /// `None`: the rule's `starts`.
    pub start: Option<Start>,
}

/// What a rule decides for one player after a match.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Verdict {
    /// The ban handed out on the spot, and whether it holds in the league and in the cup alike.
    pub ban: Option<Ban>,
    pub in_both: bool,
    /// The start of the red card's ban by offence, whose length is the engine's (`ban_matches`, by the body's scale).
    pub offence_ban: Option<Start>,
    /// The ban of the booked matches, which waits for its day.
    pub window_ban: Option<Ban>,
    /// The points a cup's red card puts on the league's count.
    pub league_points: i32,
}

/// A number, or one that depends on the cards of the match.
#[derive(Debug)]
enum Quantity {
    Fixed(i32),
    /// For no booking in the match, one, two...; the last one holds from there on.
    ByBookings(Vec<i32>),
    /// From each offence code on; a code below the first one takes its number.
    ByOffence(Vec<(i32, i32)>),
}

impl Quantity {
    fn of(&self, bookings: u8, offence: i8) -> i32 {
        match self {
            Quantity::Fixed(n) => *n,
            Quantity::ByBookings(v) => v[(bookings as usize).min(v.len() - 1)],
            Quantity::ByOffence(v) => v.iter().rev().find(|x| x.0 <= offence as i32).unwrap_or(&v[0]).1,
        }
    }

    /// The offence code of the smallest number above 0 (the lightest booking).
    fn lightest(&self) -> i8 {
        match self {
            Quantity::ByOffence(v) => v.iter().filter(|x| x.1 > 0).min_by_key(|x| x.1).map_or(0, |x| x.0 as i8),
            _ => 0,
        }
    }
}

/// The day a ban of the table stops counting: a date or the nth weekday of a month, so many years after the season's.
#[derive(Clone, Copy, Debug)]
struct Limit {
    day: i32,
    month: i32,
    /// (which one, the weekday), counted from the 1st.
    nth: Option<(i32, i32)>,
    year: i32,
    /// Whether that day still counts.
    included: bool,
}

impl Limit {
    fn open(&self, m: &MatchDay) -> bool {
        let mut last = Day::new(self.day, self.month, m.season + self.year);
        if let Some((n, weekday)) = self.nth {
            last = last.plus((weekday - last.weekday() as i32).rem_euclid(7) + 7 * (n - 1));
        }
        Day::new(1, 1, m.year).plus(m.day) < last.plus(self.included as i32)
    }
}

/// One ban of the table.
#[derive(Clone, Copy, Debug)]
struct Step {
    /// The total of cards or points at which it comes, and how many since the ban before it.
    at: i32,
    since: i32,
    matches: i32,
    /// What it takes off the count.
    take_off: i32,
    /// The number its text shows, when not the rule's.
    amount: Option<i32>,
    limit: Option<Limit>,
}

impl Step {
    /// Whether it still comes on `day` (`None`: whatever the day).
    fn open(&self, day: Option<&MatchDay>) -> bool {
        self.limit.zip(day).is_none_or(|(l, m)| l.open(m))
    }
}

/// The bans past the table: the first one, then one at every so many, each with so many more matches.
#[derive(Debug)]
struct Then {
    first: Step,
    every: i32,
    more: i32,
}

#[derive(Clone, Copy, Debug)]
enum Bookings {
    OnePerMatch,
    All,
    /// Only a match with exactly one.
    Single,
}

/// What the bans are counted by.
#[derive(Debug)]
enum Counted {
    /// The yellow cards, and whether those of a match with a red card count.
    Yellows { bookings: Bookings, with_red: bool },
    /// The points of each booking and of a red card.
    Points { booking: Quantity, red: Quantity },
    /// The booked matches among the last ones: the matches before this one as a mask of `Count::history`, how many
    /// ban and for how long.
    Window { mask: u32, booked: u32, matches: i32 },
}

/// Which bans of the table a match gives.
#[derive(Clone, Copy, Debug, PartialEq)]
enum When {
    /// Every one passed in the match.
    Crossed,
    /// Only one whose total is the count after the match.
    Exact,
    /// The highest one passed in the match.
    HighestCrossed,
    /// The highest one at or under the count, at every match with a card.
    HighestHeld,
    /// The same, again and again while the count (less what each takes off) reaches one.
    WhileHeld,
}

/// The number the text of a count's ban shows.
#[derive(Clone, Copy, Debug)]
enum Amount {
    SinceLast,
    AtBan,
    AfterMatch,
}

#[derive(Debug)]
struct Red {
    matches: Quantity,
    /// More matches for each red card before this one, and from which one on so many more.
    per_earlier: i32,
    more_from: Option<(i32, i32)>,
    /// The ban by offence: its start, from which offence code and from which red card on.
    offence_ban: Option<(Start, i32, i32)>,
    /// The start of the ban of a match with a red card, when not the rule's.
    starts: Option<Start>,
    straight_in_both: bool,
    league_points: Option<Quantity>,
}

/// What the new season does with the counts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NewSeason {
    Clear,
    Keep,
    ClearPoints,
    RollBans,
}

/// The "one booking away from a ban" text.
#[derive(Debug)]
struct Warning {
    /// The counts at which it shows: the first one and then every so many; `None`: when one more booking bans.
    every: Option<(i32, i32)>,
    /// Whether that goes by the totals of the table alone, whatever the day and `wraps_from`.
    by_table: bool,
    up_to: i32,
    /// The matches it says, when not the ban's own.
    matches: Option<i32>,
    /// Not under this count on these days of the year.
    silent: Option<(i32, RangeInclusive<i32>)>,
    /// Another warning by competition (its hub id).
    by_comp: Vec<(String, Warning)>,
}

/// Shown when one more booking bans, with the ban's matches.
const DERIVED_WARNING: Warning = Warning { every: None, by_table: false, up_to: i32::MAX, matches: None, silent: None, by_comp: Vec::new() };

/// The card rules of one ruling body.
#[derive(Debug)]
pub struct Rule {
    /// The severity of the ban by offence, 0 to 20.
    pub scale: u8,
    counted: Counted,
    when: When,
    bans: Vec<Step>,
    then: Option<Then>,
    /// From this count before the match on, the ban of the table is number (count mod its length), whatever was passed.
    wraps_from: i32,
    /// Matches in a row without a card (as a mask of `Count::history`) and what each one from there on takes off.
    clean: Option<(u8, u8)>,
    /// One more match for each points ban before, of this season and of the last n.
    seasons: Option<i32>,
    amount: Amount,
    pub starts: Start,
    /// Whether the player's file says `starts` anew (`edited_rules`): the original's may be an option's in the game.
    pub own_start: bool,
    red: Red,
    /// Whether the ban of a match with a red card always has the red card as its reason.
    red_reason: bool,
    pub new_season: NewSeason,
    warning: Warning,
}

impl Rule {
    /// Whether the players without a card count too.
    pub fn every_player(&self) -> bool {
        self.clean.is_some() || matches!(self.counted, Counted::Window { .. })
    }

    /// The highest ban of the table at or under `total`, of those that come on `day`.
    fn highest(&self, total: i32, day: Option<&MatchDay>) -> Option<Step> {
        match &self.then {
            Some(t) if total >= t.first.at => {
                let k = (total - t.first.at) / t.every;
                Some(Step { at: t.first.at + k * t.every, since: if k > 0 { t.every } else { t.first.since }, matches: t.first.matches + k * t.more, ..t.first })
            }
            _ => self.bans.iter().rev().find(|b| b.at <= total && b.open(day)).copied(),
        }
    }

    /// The bans of a match that took the count from `before` to `total`: their matches and the number of their text.
    /// What they take off goes out of `total`.
    fn bans(&self, before: i32, total: &mut i32, day: &MatchDay, history: &mut [u8; 3]) -> (i32, i32) {
        let reached = *total;
        let mut hits: Vec<Step> = Vec::new();
        if before >= self.wraps_from {
            let b = self.bans[before as usize % self.bans.len()];
            hits.extend((reached > before && reached >= b.at && b.open(Some(day))).then_some(b));
        } else {
            let mut next = reached;
            while let Some(b) = self.highest(next, Some(day)) {
                let comes = match self.when {
                    When::Crossed | When::HighestCrossed => b.at > before,
                    When::Exact => b.at == reached && reached > before,
                    When::HighestHeld | When::WhileHeld => true,
                };
                hits.extend(comes.then_some(b));
                next = match self.when {
                    When::Crossed if comes => b.at - 1,
                    When::WhileHeld => next.saturating_sub(b.take_off),
                    _ => break,
                };
            }
        }
        let mut matches = 0;
        for b in &hits {
            matches = (matches + b.matches).min(MOST_MATCHES);
            *total = total.saturating_sub(b.take_off).max(0);
            if let Some(seasons) = self.seasons {
                let season = ((history[1] & 7) + 1).min(7);
                history[1] = history[1] & !7 | season;
                matches += season as i32 - 1 + past_bans(history, seasons);
            }
        }
        let amount = hits.first().map_or(0, |b| b.amount.unwrap_or(match self.amount {
            Amount::SinceLast => hits.iter().map(|b| b.since).sum(),
            Amount::AtBan => b.at,
            Amount::AfterMatch => reached,
        }));
        (matches.min(MOST_MATCHES), amount.min(MOST_AMOUNT))
    }

    /// The bans of so many points more on the count: their matches and the number of their text.
    fn bans_of_points(&self, points: i32, day: &MatchDay, c: &mut Count) -> (i32, i32) {
        let before = c.points as i32;
        let mut total = before + points;
        let bans = self.bans(before, &mut total, day, &mut c.history);
        c.points = total as u16;
        bans
    }

    /// The ban of the points that the red card of another body's match puts on the count (`league_points`: the Scottish cup's on
    /// the league's), as that of a match with a red card; none in a body that does not count points.
    pub fn red_card_points(&self, points: i32, day: &MatchDay, c: &mut Count) -> Option<Ban> {
        let (matches, amount) = if matches!(self.counted, Counted::Points { .. }) { self.bans_of_points(points, day, c) } else { (0, 0) };
        (matches > 0).then_some(Ban { matches, reason: 0, amount, start: self.red.starts })
    }

    /// The rule's verdict on a player's cards; his counts move with it. A player without a card only moves the counts
    /// of the matches (`every_player`).
    pub fn judge(&self, cards: &Cards, day: &MatchDay, c: &mut Count) -> Verdict {
        let mut v = Verdict::default();
        let carded = cards.bookings > 0 || cards.red;
        if let Some((mask, take_off)) = self.clean {
            let h = c.history[0];
            c.history[0] = h & 0xe0 | h >> 1 & 0xf | (carded as u8) << 4;
            if c.history[0] & mask == 0 {
                c.yellows = c.yellows.saturating_sub(take_off);
            }
        }
        if let Counted::Window { mask, booked, matches } = self.counted {
            let before = window(&c.history) >> 1;
            c.history = [before as u8, c.history[1] & 0xfe | (before >> 8) as u8, c.history[2] & 0xfe | (cards.bookings > 0) as u8];
            if cards.bookings > 0 && (before & mask).count_ones() + 1 >= booked {
                v.window_ban = Some(Ban { matches, reason: 1, amount: booked as i32, start: None });
                c.history = [0, c.history[1] & 0xfe, c.history[2] & 0xfe];
            }
        }
        if !carded {
            return v;
        }
        let red = &self.red;
        let offence = match cards.bookings {
            0 => cards.offences[0],
            1 => cards.offences[1],
            _ => -1,
        };
        let mut matches = 0;
        if cards.red {
            let nth = c.reds as i32 + 1;
            matches = red.matches.of(cards.bookings, offence) + red.per_earlier * c.reds as i32 + red.more_from.filter(|m| nth >= m.0).map_or(0, |m| m.1);
            v.offence_ban = red.offence_ban.filter(|b| offence as i32 >= b.1 && nth >= b.2).map(|b| b.0);
            v.in_both = red.straight_in_both && cards.bookings == 0;
            v.league_points = red.league_points.as_ref().map_or(0, |p| p.of(cards.bookings, offence));
            if red.per_earlier != 0 || red.more_from.is_some() || red.offence_ban.is_some_and(|b| b.2 > 1) {
                c.reds = nth as u8;
            }
        }
        let (reason, (by_count, amount)) = match &self.counted {
            Counted::Yellows { bookings, with_red } => {
                let before = c.yellows as i32;
                let mut total = before + match bookings {
                    _ if cards.red && !with_red => 0,
                    Bookings::OnePerMatch => (cards.bookings > 0) as i32,
                    Bookings::All => cards.bookings as i32,
                    Bookings::Single => (cards.bookings == 1) as i32,
                };
                let bans = self.bans(before, &mut total, day, &mut c.history);
                c.yellows = total as u8;
                (1, bans)
            }
            Counted::Points { booking, red } => {
                let points = if cards.red { red.of(cards.bookings, offence) } else { 0 }
                    + (0..cards.bookings).map(|k| booking.of(cards.bookings, cards.offences[(k > 0) as usize])).sum::<i32>();
                (0, self.bans_of_points(points, day, c))
            }
            Counted::Window { .. } => (1, (0, 0)),
        };
        matches += by_count;
        let (reason, amount) = if cards.red && (self.red_reason || by_count == 0) { (2, 1) } else { (reason, amount) };
        v.ban = (matches > 0).then_some(Ban { matches: matches.min(MOST_MATCHES), reason, amount, start: red.starts.filter(|_| cards.red) });
        v
    }

    /// What the new season does with a player's counts in the rules that keep his entry (`ClearPoints` and `RollBans`). It comes
    /// once for each competition of the body that starts again, and the bans move back only the first time in a year.
    pub fn start_season(&self, c: &mut Count, year: i32) {
        if self.new_season == NewSeason::RollBans {
            let moved = year.rem_euclid(255) as u8 + 1; // never the 0 of a new entry
            if c.history[2] == moved {
                return;
            }
            c.history = [c.history[0] & 0xc0 | (c.history[1] & 7) << 3 | c.history[0] >> 3 & 7, c.history[1] & !7, moved];
        }
        (c.points, c.reds) = (0, 0);
    }

    /// The bookings of a player start again (`wipe_bookings`): the yellow cards, the points or the booked matches, whatever the rule
    /// counts.
    pub fn wipe(&self, c: &mut Count) {
        (c.yellows, c.points) = (0, 0);
        if let Counted::Window { .. } = self.counted {
            c.history = [0, c.history[1] & 0xfe, c.history[2] & 0xfe];
        }
    }

    /// The matches the warning "one booking away from a ban" says for these counts on the day `today`, `None` for no warning.
    /// `comp`: the hub id of the competition asked about.
    pub fn one_booking(&self, c: &Count, today: &MatchDay, comp: impl FnOnce() -> Option<&'static str>) -> Option<i32> {
        let mut w = &self.warning;
        if !w.by_comp.is_empty() {
            let id = comp();
            w = w.by_comp.iter().find(|x| id == Some(x.0.as_str())).map_or(w, |x| &x.1);
        }
        let (count, more, offence) = match &self.counted {
            Counted::Yellows { .. } => (c.yellows as i32, 1, 0),
            Counted::Points { booking, .. } => (c.points as i32, booking.of(1, booking.lightest()), booking.lightest()),
            Counted::Window { mask, .. } => ((window(&c.history) >> 1 & mask).count_ones() as i32, 1, 0),
        };
        if count > w.up_to || w.silent.as_ref().is_some_and(|(under, days)| count < *under && within(days, today.day)) {
            return None;
        }
        let ban = if w.by_table {
            self.highest(count + more, None).filter(|b| b.at > count && b.matches > 0).map(|b| b.matches)
        } else {
            let v = self.judge(&Cards { bookings: 1, red: false, offences: [offence, -1] }, today, &mut c.clone());
            v.ban.or(v.window_ban).map(|b| b.matches)
        };
        let said = match w.every {
            Some((from, every)) => (count >= from && (count - from) % every == 0).then(|| ban.unwrap_or(1)),
            None => ban,
        };
        said.map(|m| w.matches.unwrap_or(m).min(MOST_MATCHES))
    }
}

/// Whether a day of the year is in a range that may go over the new year.
fn within(days: &RangeInclusive<i32>, day: i32) -> bool {
    if days.start() <= days.end() { days.contains(&day) } else { day >= *days.start() || day <= *days.end() }
}

/// The booked matches of `Count::history` as one number: bit 9 the last match, bit 0 the one nine before it.
fn window(history: &[u8; 3]) -> u32 {
    history[0] as u32 | (history[1] as u32 & 1) << 8 | (history[2] as u32 & 1) << 9
}

/// The points bans of the last `seasons` seasons (up to two): `history[0]` keeps last season's in bits 3 to 5 and those
/// of the one before in bits 0 to 2.
fn past_bans(history: &[u8; 3], seasons: i32) -> i32 {
    (if seasons > 0 { history[0] >> 3 & 7 } else { 0 }) as i32 + (if seasons > 1 { history[0] & 7 } else { 0 }) as i32
}

// ---------- the rule of a file ----------

/// The members of a body.
const BODY: [&str; 9] = ["id", "name", "rule_set", "scale", "slot", "rules", "mode", "params", "exe"];
/// The matches of a ban and of a red card.
const MATCHES: RangeInclusive<i64> = 0..=40;
/// The most matches of one ban: the byte of the game's record is read as signed, and a ban adds to the one being served.
pub const MOST_MATCHES: i32 = 80;
/// The highest number the text of a ban shows: the news reads its byte as signed too.
pub const MOST_AMOUNT: i32 = 127;

type Read<T> = Result<T, String>;

/// A value of the file and its path, for the messages.
struct At<'a>(&'a Json, String);

impl<'a> At<'a> {
    fn wrong<T>(&self, what: &str) -> Read<T> {
        Err(format!("{} {} {}", self.1, one_line(self.0), what))
    }

    /// Refuses a value that is not an object, or one with a member outside `known`.
    fn only(&self, known: &[&str]) -> Read<()> {
        match self.0 {
            Json::Obj(m) => m.iter().find(|(k, _)| !known.contains(&k.as_str()))
                .map_or(Ok(()), |(k, _)| Err(format!("{} has an unknown member \"{}\"", if self.1.is_empty() { "the body" } else { &self.1 }, k))),
            _ => self.wrong("is not an object"),
        }
    }

    /// The member `k`; `None` when it is not there or null.
    fn get(&self, k: &str) -> Option<At<'a>> {
        Some(self.0.get(k)).filter(|v| !v.is_null()).map(|v| At(v, join(&self.1, k)))
    }

    fn need(&self, k: &str) -> Read<At<'a>> {
        self.get(k).ok_or_else(|| format!("{} is missing", join(&self.1, k)))
    }

    fn number(&self, range: RangeInclusive<i64>) -> Read<i32> {
        match self.0.int() {
            Some(n) if range.contains(&n) => Ok(n as i32),
            _ => self.wrong(&format!("is not a whole number from {} to {}", range.start(), range.end())),
        }
    }

    /// The number of the member `k`, `absent` without it.
    fn number_or(&self, k: &str, absent: i32, range: RangeInclusive<i64>) -> Read<i32> {
        self.get(k).map_or(Ok(absent), |v| v.number(range))
    }

    fn word<T: Copy>(&self, words: &[(&str, T)]) -> Read<T> {
        match self.0.str().and_then(|s| words.iter().find(|w| w.0 == s)) {
            Some(w) => Ok(w.1),
            None => self.wrong(&format!("is not one of: {}", words.iter().map(|w| w.0).collect::<Vec<_>>().join(", "))),
        }
    }

    fn flag(&self) -> Read<bool> {
        self.0.bool().map_or_else(|| self.wrong("is not true or false"), Ok)
    }

    fn items(&self) -> Read<Vec<At<'a>>> {
        match self.0 {
            Json::Arr(a) => Ok(a.iter().enumerate().map(|(i, v)| At(v, join(&self.1, &i.to_string()))).collect()),
            _ => self.wrong("is not a list"),
        }
    }

    fn weekday(&self) -> Read<i32> {
        self.word(&WEEKDAYS.into_iter().zip(0..).collect::<Vec<_>>())
    }

    /// "dd/mm" as the day and the month.
    fn date(&self) -> Read<(i32, i32)> {
        let (d, m) = self.0.str().and_then(|s| s.split_once('/')).unwrap_or_default();
        match (d.parse::<i32>(), m.parse::<i32>()) {
            (Ok(d), Ok(m)) if (1..=12).contains(&m) && (1..=31).contains(&d) && Day::new(d, m, 2000) < Day::new(1, m % 12 + 1, 2000 + m / 12) => Ok((d, m)),
            _ => self.wrong("is not a date \"dd/mm\""),
        }
    }

    fn start(&self) -> Read<Start> {
        if self.0.int().is_some() {
            return Ok(Start::In(self.number(0..=365)? as u32));
        }
        self.only(&["next", "from_today", "day_of_month"])?;
        match (self.get("next"), self.get("from_today"), self.get("day_of_month")) {
            (Some(d), None, None) => Ok(Start::Next(d.weekday()? as u16)),
            (None, Some(d), None) => Ok(Start::FromToday(d.weekday()? as u16)),
            (None, None, Some(d)) => Ok(Start::DayOfMonth(d.number(1..=28)? as u32)),
            _ => self.wrong("is not a number of days, a \"next\" or \"from_today\" weekday or a \"day_of_month\""),
        }
    }

    fn quantity(&self, range: RangeInclusive<i64>) -> Read<Quantity> {
        if self.0.int().is_some() {
            return Ok(Quantity::Fixed(self.number(range)?));
        }
        self.only(&["by_bookings", "by_offence"])?;
        match (self.get("by_bookings"), self.get("by_offence")) {
            (Some(b), None) if !b.0.arr().is_empty() => Ok(Quantity::ByBookings(b.items()?.iter().map(|v| v.number(range.clone())).collect::<Read<_>>()?)),
            (None, Some(o)) if !o.0.arr().is_empty() => {
                let mut codes: Vec<(i32, i32)> = Vec::new();
                for x in o.items()? {
                    x.only(&["from", "value"])?;
                    let above = codes.last().map_or(-1, |c| c.0 as i64 + 1);
                    codes.push((x.need("from")?.number(above..=12)?, x.need("value")?.number(range.clone())?));
                }
                Ok(Quantity::ByOffence(codes))
            }
            _ => self.wrong("is not a number, a \"by_bookings\" list or a \"by_offence\" list"),
        }
    }

    /// What a ban at `total` takes off the count.
    fn take_off(&self, total: i32) -> Read<i32> {
        match self.get("take_off") {
            Some(v) if v.0.str() == Some("all") => Ok(i32::MAX),
            Some(v) => v.number(1..=total as i64),
            None => Ok(0),
        }
    }

    /// The last day of a ban of the table: "until" a day (which still counts) or "before" it.
    fn limit(&self) -> Read<Option<Limit>> {
        let (l, included) = match (self.get("before"), self.get("until")) {
            (None, None) => return Ok(None),
            (Some(l), None) => (l, false),
            (None, Some(l)) => (l, true),
            _ => return self.wrong("has both \"before\" and \"until\""),
        };
        let year = l.need("year")?.number(0..=2)?;
        if let Some(date) = l.get("date") {
            l.only(&["date", "year"])?;
            let (day, month) = date.date()?;
            return Ok(Some(Limit { day, month, nth: None, year, included }));
        }
        l.only(&["nth", "weekday", "month", "year"])?;
        let nth = (l.need("nth")?.number(1..=4)?, l.need("weekday")?.weekday()?);
        Ok(Some(Limit { day: 1, month: l.need("month")?.number(1..=12)?, nth: Some(nth), year, included }))
    }

    fn red(&self, points: bool) -> Read<(Red, Option<Quantity>)> {
        let r = self.need("red")?;
        let known = ["matches", "offence_ban", "starts", "per_earlier_red", "more_from_red", "straight_in_both", "league_points", "points"];
        r.only(&known[..known.len() - !points as usize])?;
        let offence_ban = match r.get("offence_ban") {
            Some(b) => {
                b.only(&["starts", "from_offence", "from_red"])?;
                Some((b.need("starts")?.start()?, b.number_or("from_offence", -1, -1..=12)?, b.number_or("from_red", 1, 1..=250)?))
            }
            None => None,
        };
        let more_from = match r.get("more_from_red") {
            Some(m) => {
                m.only(&["red", "matches"])?;
                Some((m.need("red")?.number(1..=250)?, m.need("matches")?.number(MATCHES)?))
            }
            None => None,
        };
        Ok((Red {
            matches: r.need("matches")?.quantity(MATCHES)?,
            per_earlier: r.number_or("per_earlier_red", 0, MATCHES)?,
            more_from,
            offence_ban,
            starts: r.get("starts").map(|s| s.start()).transpose()?,
            straight_in_both: r.get("straight_in_both").map_or(Ok(false), |b| b.flag())?,
            league_points: r.get("league_points").map(|p| p.quantity(0..=200)).transpose()?,
        }, r.get("points").map(|p| p.quantity(0..=200)).transpose()?))
    }

    /// `comps`: the ids "in" may name, for a warning that may have it.
    fn warning(&self, comps: Option<&[&str]>) -> Read<Warning> {
        let known = ["matches", "up_to", "from", "every", "by_table", "silent", "in"];
        self.only(&known[..known.len() - comps.is_none() as usize])?;
        let every = match (self.get("from"), self.get("every")) {
            (None, None) => None,
            _ => Some((self.need("from")?.number(0..=1000)?, self.need("every")?.number(1..=1000)?)),
        };
        let silent = match self.get("silent") {
            Some(s) => {
                s.only(&["under", "from", "to"])?;
                let of_year = |k: &str| s.need(k)?.date().map(|(d, m)| Day::new(d, m, 2001) - Day::new(1, 1, 2001)); // a common year's
                Some((s.need("under")?.number(1..=1000)?, of_year("from")?..=of_year("to")?))
            }
            None => None,
        };
        let mut others = Vec::new();
        if let Some(others_in) = self.get("in") {
            for (id, v) in others_in.0.members() {
                if comps.is_none_or(|c| !c.contains(&id.as_str())) {
                    return others_in.wrong(&format!("has \"{}\", not the id of a competition", id));
                }
                others.push((id.clone(), At(v, join(&others_in.1, id)).warning(None)?));
            }
        }
        Ok(Warning { every, by_table: self.get("by_table").map_or(Ok(false), |b| b.flag())?, up_to: self.number_or("up_to", i32::MAX, 0..=1000)?, matches: self.get("matches").map(|m| m.number(1..=40)).transpose()?, silent, by_comp: others })
    }
}

impl Rule {
    /// The rule of a body of a file (its `scale`, `mode` and `params`), or what is wrong with it. `comps`: the ids of the
    /// competitions, which a warning may name.
    pub fn read(body: &Json, comps: &[&str]) -> Read<Rule> {
        let body = At(body, String::new());
        body.only(&BODY)?;
        let mode = body.need("mode")?.word(&[("per_yellows", 0usize), ("points", 1), ("match_window", 2)])?;
        let p = body.need("params")?;
        let common = ["starts", "red", "new_season", "warning", "when", "bans", "then", "amount", "reason_of_both"]; // the last five go with a table
        let (own, common, seasons): (&[&str], _, &[(&str, NewSeason)]) = match mode {
            0 => (&["counted", "counted_with_red", "wraps_from", "clean_matches"], &common[..], &[("clear", NewSeason::Clear), ("keep", NewSeason::Keep)]),
            1 => (&["booking_points", "grows_with_seasons"], &common[..], &[("clear", NewSeason::Clear), ("clear_points", NewSeason::ClearPoints), ("roll_bans", NewSeason::RollBans)]),
            _ => (&["window", "booked", "matches"], &common[..4], &[("clear", NewSeason::Clear)]),
        };
        p.only(&[own, common].concat())?;
        let (red, red_points) = p.red(mode == 1)?;
        let mut rule = Rule {
            scale: body.need("scale")?.number(0..=20)? as u8,
            counted: match mode {
                0 => Counted::Yellows {
                    bookings: p.need("counted")?.word(&[("one_per_match", Bookings::OnePerMatch), ("all", Bookings::All), ("single", Bookings::Single)])?,
                    with_red: p.need("counted_with_red")?.flag()?,
                },
                1 => Counted::Points { booking: p.need("booking_points")?.quantity(0..=200)?, red: red_points.unwrap_or(Quantity::Fixed(0)) },
                _ => {
                    let window = p.need("window")?.number(1..=10)?;
                    Counted::Window { mask: 0x1ff >> (10 - window) << (10 - window), booked: p.need("booked")?.number(1..=window as i64)? as u32, matches: p.need("matches")?.number(1..=40)? }
                }
            },
            when: When::Crossed,
            bans: Vec::new(),
            then: None,
            wraps_from: i32::MAX,
            clean: None,
            seasons: None,
            amount: Amount::SinceLast,
            starts: p.need("starts")?.start()?,
            own_start: false,
            red,
            red_reason: false,
            new_season: p.need("new_season")?.word(seasons)?,
            warning: p.get("warning").map_or(Ok(DERIVED_WARNING), |w| w.warning(Some(comps)))?,
        };
        if mode == 2 {
            // the bans that wait for their day are handed out in the order they came
            if rule.red.offence_ban.is_some_and(|b| b.0 != rule.starts) {
                return p.wrong("starts the ban by offence and the ban of the booked matches on different days");
            }
            return Ok(rule);
        }
        rule.read_table(&p, if mode == 0 { 250 } else { 1000 })?;
        Ok(rule)
    }

    /// The table of the bans, with totals up to `most`, and what goes with it.
    fn read_table(&mut self, p: &At, most: i64) -> Read<()> {
        self.when = p.need("when")?.word(&[("crossed", When::Crossed), ("exact", When::Exact), ("highest_crossed", When::HighestCrossed),
                                           ("highest_held", When::HighestHeld), ("while_held", When::WhileHeld)])?;
        self.amount = p.need("amount")?.word(&[("since_last", Amount::SinceLast), ("at_ban", Amount::AtBan), ("after_match", Amount::AfterMatch)])?;
        self.red_reason = p.need("reason_of_both")?.word(&[("count", false), ("red", true)])?;
        let mut last = 0;
        for b in p.need("bans")?.items()? {
            b.only(&["at", "matches", "take_off", "amount", "before", "until"])?;
            let at = b.need("at")?.number(last as i64 + 1..=most)?;
            self.bans.push(Step { at, since: at - last, matches: b.need("matches")?.number(MATCHES)?, take_off: b.take_off(at)?,
                                  amount: b.get("amount").map(|a| a.number(0..=MOST_AMOUNT as i64)).transpose()?, limit: b.limit()? });
            last = at;
        }
        if let Some(t) = p.get("then") {
            t.only(&["from", "every", "matches", "more", "take_off"])?;
            let at = t.need("from")?.number(last as i64 + 1..=most)?;
            let first = Step { at, since: at - last, matches: t.need("matches")?.number(MATCHES)?, take_off: t.take_off(at)?, amount: None, limit: None };
            self.then = Some(Then { first, every: t.need("every")?.number(1..=most)?, more: t.number_or("more", 0, MATCHES)? });
        }
        if self.when == When::WhileHeld && self.bans.iter().chain(self.then.iter().map(|t| &t.first)).any(|b| b.take_off == 0) {
            return p.wrong("has a ban without \"take_off\", which \"while_held\" would give for ever");
        }
        if let Some(w) = p.get("wraps_from") {
            if self.bans.is_empty() || self.then.is_some() || self.when != When::Crossed {
                return w.wrong("is only for a table of \"bans\" without \"then\", \"crossed\"");
            }
            self.wraps_from = w.number(1..=most)?;
        }
        if let Some(c) = p.get("clean_matches") {
            c.only(&["matches", "take_off"])?;
            let matches = c.need("matches")?.number(1..=5)?;
            self.clean = Some((0x1f >> (5 - matches) << (5 - matches), c.need("take_off")?.number(1..=250)? as u8));
        }
        self.seasons = p.get("grows_with_seasons").map(|s| s.number(0..=2)).transpose()?;
        if self.seasons.is_some() != (self.new_season == NewSeason::RollBans) {
            return p.wrong("must have \"grows_with_seasons\" and \"new_season\": \"roll_bans\" together or neither");
        }
        Ok(())
    }
}

/// The rule of a stage with a table of bans of its own (`bookings`: the `bans` and the `then` of a body): the one of the ruling body
/// of its competition in everything else.
pub fn of_a_stage(body: &Json, table: &Json, comps: &[&str]) -> Result<Rule, String> {
    let mut body = body.clone();
    let bans = Json::Arr(table.get("bans").arr().to_vec());
    for (member, v) in [("bans", bans), ("then", table.get("then").clone()), ("when", "crossed".into()), ("wraps_from", Json::Null), ("warning", Json::Null)] {
        body.set(&format!("params.{member}"), v);
    }
    Rule::read(&body, comps)
}

/// The body that rules a competition, among the ones of the files (each with its key) and of the library: its own, or the one of the
/// number its file gives.
pub fn body_of<'a>(file: &'a Json, files: impl Iterator<Item = &'a Json>) -> Option<Json> {
    let set = file.at("constructor.discipline").int();
    if file.at("discipline.rule_set").int() == set && set.is_some() || file.at("constructor.discipline").str() == Some(OWN) && !file.get("discipline").is_null() {
        return Some(file.get("discipline").clone());
    }
    let of = |b: &&Json| b.get("rule_set").int() == set && set.is_some();
    files.flat_map(|f| f.get("discipline").arr()).find(of).cloned().or_else(|| library_bodies().into_iter().map(|b| b.1).find(|b| of(&b)))
}

fn join(path: &str, k: &str) -> String {
    if path.is_empty() { k.to_string() } else { format!("{}.{}", path, k) }
}

/// A value on one line, cut when long.
fn one_line(v: &Json) -> String {
    let mut text = v.text().split_whitespace().collect::<Vec<_>>().join(" ");
    if let Some((cut, _)) = text.char_indices().nth(70) {
        text.truncate(cut);
        text.push_str("...");
    }
    text
}

/// What a file has different from the original library's, as "params.bans.0.at 3 (code 5)".
fn changes(path: &str, was: &Json, is: &Json, out: &mut Vec<String>) {
    match (was, is) {
        _ if was == is => {}
        (Json::Obj(a), Json::Obj(b)) => a.iter().map(|x| &x.0).chain(b.iter().map(|x| &x.0).filter(|k| !was.has(k)))
            .for_each(|k| changes(&join(path, k), was.get(k), is.get(k), out)),
        (Json::Arr(a), Json::Arr(b)) => (0..a.len().max(b.len())).for_each(|i| changes(&join(path, &i.to_string()), a.get(i).unwrap_or(&Json::Null), b.get(i).unwrap_or(&Json::Null), out)),
        _ => out.push(format!("{} {} (code {})", path, one_line(is), one_line(was))),
    }
}

/// The body of a competition without any (`PLAIN`).
pub(crate) fn plain() -> Json {
    Json::parse(PLAIN).unwrap_or(Json::Null)
}

/// The bodies of the original library by their rule set, each with the key of its file.
pub fn library_bodies() -> Vec<(&'static str, Json)> {
    let files = LIBRARY.iter().filter(|x| x.0 == WORLD || x.0.starts_with("nation:")).filter_map(|x| Some((x.0, Json::parse(x.1).ok()?)));
    let mut all: Vec<_> = files.flat_map(|(key, f)| f.get("discipline").arr().iter().map(|b| (key, b.clone())).collect::<Vec<_>>()).collect();
    all.sort_by_key(|(_, b)| b.get("rule_set").int());
    all
}

/// The bodies of a file: a nation's list, or the one of a competition whose cards count in it alone.
fn bodies(file: &Json) -> &[Json] {
    match file.get("discipline") {
        one @ Json::Obj(_) if file.get("kind").str() == Some("competition") => std::slice::from_ref(one),
        list => list.arr(),
    }
}

/// The number of a file's body.
fn number_of(bodies: &[Json], id: &str) -> Option<i64> {
    bodies.iter().filter(|b| b.get("id").str() == Some(id)).find_map(|b| b.get("rule_set").int())
}

/// The ruling bodies of the hub's own in the files of a career, each with its key, numbered after the game's in the order of
/// the files: first the ones a nation's file has without "rule_set", then the ones of the competitions whose cards count in them
/// alone ("discipline": "own"; `body_of_its_own`). A competition that names a body of its nation ("discipline": "national") gets
/// the number; a new one that names none, or that found no number left, goes by the nation's. Between nations the bodies are
/// the world's, and it goes by its continent's: with none, as the ones of North America, of Africa and of the world, its cards
/// give no bans, as in the original's. Returns what the log is to say.
pub fn number_bodies(files: &mut [(&str, Json)]) -> Vec<String> {
    let comps: Vec<String> = LIBRARY.iter().map(|x| x.0).chain(files.iter().map(|f| f.0)).map(String::from).collect();
    let comps: Vec<&str> = comps.iter().map(String::as_str).collect();
    let given = |f: &(&str, Json)| f.1.get("discipline").arr().iter().filter_map(|b| b.get("rule_set").int()).collect::<Vec<_>>();
    let taken: Vec<i64> = files.iter().flat_map(given).collect(); // the numbers a nation's file gives by itself
    let mut free = (OWN_BODIES..=LAST_BODY).filter(|n| !taken.contains(n));
    let mut owners = Vec::new();
    for (key, file) in files.iter_mut().filter(|(key, f)| (key.starts_with("nation:") || *key == WORLD) && !f.get("discipline").arr().is_empty()) {
        for body in file.at_mut("discipline").and_then(Json::arr_mut).into_iter().flatten().filter(|b| *key != WORLD && b.get("rule_set").is_null()) {
            body.set("rule_set", free.next().map_or(Json::Null, Json::from));
        }
        owners.push((key.to_string(), bodies(file).to_vec()));
    }
    let library = |key: &str| LIBRARY.iter().find(|x| x.0 == key).and_then(|x| Json::parse(x.1).ok());
    let mut said = Vec::new();
    for (key, file) in files.iter_mut().filter(|(_, f)| f.get("kind").str() == Some("competition")) {
        let nation = file.at("identity.nation").str().map_or(WORLD.to_string(), |n| format!("nation:{n}"));
        let has = LazyCell::new(|| {
            let mut has = owners.iter().find(|n| n.0 == nation).map(|n| n.1.clone()).unwrap_or_default();
            if has.is_empty() || nation == WORLD { // the world's file may have only the ones it changes
                has.extend(library(&nation).map(|f| bodies(&f).to_vec()).unwrap_or_default());
            }
            has
        });
        let number = |id: &str| number_of(&has, id);
        let continent = file.at("identity.confederation").str().filter(|c| nation == WORLD && *c != "fifa").map(String::from); // FIFA's are for national teams
        file.remove("discipline.rule_set"); // the numbers are given here: one it brings would be of another body
        if file.at("constructor.discipline").str() == Some(OWN) {
            if let Some(next) = free.next() {
                let (mut body, wrong) = body_of_its_own(file, &has, continent.as_deref(), &comps);
                said.extend(wrong.map(|e| format!("central: {}: discipline: {}: the rule of its country or continent holds", key, e)));
                body.set("id", OWN);
                body.set("rule_set", next);
                file.set("discipline", body);
                file.set("constructor.discipline", next);
            } else {
                said.push(format!("central: {}: there are {} ruling bodies already: its cards count with the ones of its country or continent", key, LAST_BODY + 1));
                file.remove("discipline");
                file.set("constructor.discipline", library(key).map_or(Json::Null, |f| f.at("constructor.discipline").clone()));
            }
        }
        if file.at("constructor.discipline").is_null() && LIBRARY.iter().all(|x| x.0 != *key) {
            let cup = file.at("class.type").str() == Some("cup");
            if let Some(n) = cup.then(|| number("cup")).flatten().or_else(|| number("national")).or_else(|| number("league")).or_else(|| number(continent.as_deref()?)) {
                file.set("constructor.discipline", n);
            }
        }
        let own = file.at("constructor.discipline").int(); // its own body, or the one it adds up with when no number was left
        name_bodies(file, &|id| if id == OWN { own } else { number(id) }, &mut |id| said.push(format!("central: {}: {} has no ruling body \"{}\": the matches give no bans", key, nation, id)));
    }
    said
}

/// The body of a competition whose cards count in it alone: the one its file gives (`discipline`), or the one of its nation for the
/// cups or the leagues, or its continent's (`has` them), or `PLAIN`; and what is wrong with the file's own.
fn body_of_its_own(file: &Json, has: &[Json], continent: Option<&str>, comps: &[&str]) -> (Json, Option<String>) {
    let given = file.get("discipline");
    let wrong = match Rule::read(given, comps) {
        _ if given.is_null() => None,
        Ok(r) if r.red.league_points.is_none() => return (given.clone(), None),
        Ok(_) => Some("only the Scottish cup's red card has \"league_points\"".to_string()),
        Err(e) => Some(e),
    };
    let ids = if file.at("class.type").str() == Some("league") { ["league", "national"] } else { ["cup", "national"] };
    let like = ids.into_iter().chain(["league"]).chain(continent).find_map(|id| has.iter().find(|b| b.get("id").str() == Some(id)));
    let like = like.cloned().map(|mut b| {
        ["rules", "slot", "name", "exe", "params.red.league_points"].iter().for_each(|k| _ = b.remove(k));
        b
    });
    (like.filter(|b| Rule::read(b, comps).is_ok()).unwrap_or_else(plain), wrong)
}

/// Puts the numbers where a file names the bodies: the members "discipline" of the competition, its stages and its variants.
fn name_bodies(v: &mut Json, number: &impl Fn(&str) -> Option<i64>, missing: &mut impl FnMut(&str)) {
    match v {
        Json::Obj(members) => for (k, v) in members {
            if let Some(id) = v.str().filter(|_| k == "discipline") {
                let n = number(id);
                if n.is_none() {
                    missing(id);
                }
                *v = n.unwrap_or(0xff).into();
            } else {
                name_bodies(v, number, missing);
            }
        },
        Json::Arr(items) => items.iter_mut().for_each(|v| name_bodies(v, number, missing)),
        _ => {}
    }
}

/// The rules the player's files (each with its key) change, by the body's rule set, and what the log says of them. A rule that
/// does not read is left out: the body keeps its routine.
pub fn edited_rules(files: &[(&str, &Json)], comps: &[&str]) -> (Vec<(u8, Rule)>, Vec<String>) {
    let (mut rules, mut said) = (Vec::<(u8, Rule)>::new(), Vec::new());
    let library = LazyCell::new(library_bodies);
    for (key, f) in files {
        if key.starts_with("nation:") && !matches!(f.get("discipline"), Json::Null | Json::Arr(_)) {
            said.push(format!("central: {}: \"discipline\" is not a list: the code's rules hold", key));
        }
        if f.get("variants").arr().iter().any(|v| v.has("discipline")) {
            said.push(format!("central: {}: a variant has a \"discipline\", left out: the rules are the same in every season", key));
        }
    }
    for (key, body) in files.iter().flat_map(|(key, f)| bodies(f).iter().map(move |b| (key, b))) {
        let name = format!("central: {} discipline {}", key, body.get("id").str().unwrap_or("?"));
        let Some(set) = body.get("rule_set").int().filter(|n| (0..0x80).contains(n)) else { // the game reads it as a signed byte
            said.push(format!("{}: no \"rule_set\" from 0 to 127, left out", name));
            continue;
        };
        let (owner, was) = library.iter().find(|(_, b)| b.get("rule_set").int() == Some(set)).map_or((*key, &Json::Null), |(k, b)| (*k, b));
        if owner != *key {
            // a nation made from the owner has the owner's rule in its file: only a changed one is worth a line
            if ["scale", "mode", "params"].iter().any(|k| was.get(k) != body.get(k)) {
                said.push(format!("{}: rule set {} is of {}, left out", name, set, owner));
            }
            continue;
        }
        if rules.iter().any(|r| r.0 as i64 == set) {
            said.push(format!("{}: rule set {} again, left out", name, set));
            continue;
        }
        let mut diff = Vec::new();
        if was.is_null() {
            diff.push(format!("rule set {}, new", set));
        } else {
            ["scale", "mode", "params"].iter().for_each(|k| changes(k, was.get(k), body.get(k), &mut diff));
            ["slot", "rules"].iter().filter(|k| was.get(k) != body.get(k)).for_each(|k| said.push(format!("{}: \"{}\" stays the code's", name, k)));
        }
        if diff.is_empty() && At(body, String::new()).only(&BODY).is_ok() {
            continue;
        }
        match Rule::read(body, comps) {
            Ok(r) if r.red.league_points.is_some() && was.at("params.red.league_points").is_null() => {
                said.push(format!("{}: only the Scottish cup's red card has \"league_points\": the code's rule holds", name))
            }
            Ok(mut r) => {
                r.own_start = ["mode", "params.starts"].iter().any(|k| was.at(k) != body.at(k));
                let more = diff.len().saturating_sub(12);
                diff.truncate(12);
                said.push(format!("{}: {}{}", name, diff.join("; "), if more > 0 { format!("; and {} more", more) } else { String::new() }));
                rules.push((set as u8, r));
            }
            Err(e) => said.push(format!("{}: {}: the code's rule holds", name, e)),
        }
    }
    (rules, said)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::object;

    const BOOKED: Cards = Cards { bookings: 1, red: false, offences: [0, -1] };

    fn comps() -> Vec<&'static str> {
        LIBRARY.iter().map(|x| x.0).collect()
    }

    /// The rules and the lines of one file of the library with some values changed.
    fn edit(key: &str, changes: &[(&str, &str)]) -> (Vec<(u8, Rule)>, Vec<String>) {
        let mut doc = Json::parse(LIBRARY.iter().find(|x| x.0 == key).unwrap().1).unwrap();
        for (path, value) in changes {
            assert!(doc.set(path, Json::parse(value).unwrap()), "{}", path);
        }
        edited_rules(&[(key, &doc)], &comps())
    }

    #[test]
    fn an_edited_rule_goes_over_the_code() {
        let keys: std::collections::BTreeSet<_> = library_bodies().iter().map(|b| b.0).collect();
        for key in keys {
            let (rules, said) = edit(key, &[]);
            assert_eq!((rules.len(), said), (0, Vec::new())); // an unchanged file changes nothing
        }

        let (rules, said) = edit("nation:eng", &[("discipline.0.params.bans.0.at", "3")]);
        assert_eq!(said, ["central: nation:eng discipline national: params.bans.0.at 3 (code 5)"]);
        assert_eq!((rules.len(), rules[0].0, rules[0].1.own_start), (1, 9, false));
        let (mut count, day) = (Count::default(), MatchDay { year: 2001, day: 250, season: 2001 });
        let bans: Vec<_> = (0..10).map(|_| rules[0].1.judge(&BOOKED, &day, &mut count).ban.map_or(0, |b| b.matches)).collect();
        assert_eq!(bans, [0, 0, 1, 0, 0, 0, 0, 0, 0, 2]);

        let (rules, _) = edit("nation:ger", &[("discipline.0.params.then", r#"{"from": 2, "every": 2, "matches": 1}"#), ("discipline.0.params.starts", "3")]);
        let mut count = Count::default();
        assert_eq!((0..4).map(|_| rules[0].1.judge(&BOOKED, &day, &mut count).ban.is_some()).collect::<Vec<_>>(), [false, true, false, true]);
        assert_eq!(rules[0].1.one_booking(&Count { yellows: 1, ..count }, &day, || None), Some(1));
        assert_eq!((rules[0].1.starts, rules[0].1.own_start), (Start::In(3), true));
        // the points of another body's red card: only where points are counted
        assert_eq!(rules[0].1.red_card_points(12, &day, &mut count), None);
        let (rules, _) = edit("nation:sco", &[("discipline.0.params.red.starts", "2")]);
        let ban = rules[0].1.red_card_points(12, &day, &mut Count { points: 5, ..Count::default() });
        assert_eq!(ban, Some(Ban { matches: 1, reason: 0, amount: 16, start: Some(Start::In(2)) }));

        let (rules, said) = edit(WORLD, &[("discipline.1.scale", "20"), ("discipline.1.slot", "\"cup\"")]);
        assert_eq!((rules[0].0, rules[0].1.scale), (1, 20));
        assert_eq!(said, ["central: world discipline uefa: \"slot\" stays the code's", "central: world discipline uefa: scale 20 (code 10)"]);

        // the text of a ban shows no more than the news can read
        let (rules, _) = edit("nation:nir", &[("discipline.0.params.bans.3.at", "151")]);
        let v = rules[0].1.judge(&BOOKED, &day, &mut Count { points: 150, ..Count::default() });
        assert_eq!(v.ban.map(|b| (b.matches, b.amount)), Some((6, 127)));

        // another mode is another rule, with a start of its own even when it is the same as the code's
        let mut points = library_bodies().into_iter().find(|b| b.1.get("rule_set").int() == Some(36)).unwrap().1.get("params").clone();
        assert!(points.set("starts", 14i64));
        let (rules, said) = edit("nation:eng", &[("discipline.0.mode", "\"points\""), ("discipline.0.params", &points.text())]);
        assert_eq!((rules.len(), rules[0].1.starts, rules[0].1.own_start), (1, Start::In(14), true), "{:?}", said);

        // a body the code does not have
        let (rules, said) = edit("nation:ger", &[("discipline.0.rule_set", "43")]);
        assert_eq!((rules[0].0, rules[0].1.own_start, said), (43, true, vec!["central: nation:ger discipline league: rule set 43, new".to_string()]));

        // a nation made from England has England's rule in its file: nothing to say of it, and England's own file still holds
        let made = Json::parse(LIBRARY.iter().find(|x| x.0 == "nation:eng").unwrap().1).unwrap();
        let mut eng = made.clone();
        assert!(eng.set("discipline.0.params.bans.0.at", 3i64));
        for files in [[("nation:eng", &eng), ("nation:aut", &made)], [("nation:aut", &made), ("nation:eng", &eng)]] {
            let (rules, said) = edited_rules(&files, &comps());
            assert_eq!((rules.len(), rules[0].0, said.len()), (1, 9, 1), "{:?}", said);
        }
    }

    /// A play-off whose third booking bans, in a league whose fifth does; the red card and the rest stay the league's.
    #[test]
    fn a_stage_with_bans_of_its_own() {
        let library = |set: i64| library_bodies().into_iter().find(|b| b.1.get("rule_set").int() == Some(set)).unwrap().1;
        let table = |text: &str| Json::parse(text).unwrap();
        let rule = |set: i64, text: &str| of_a_stage(&library(set), &table(text), &comps());
        let bans = |rule: &Rule, first: u8| (0..8).scan(Count { yellows: first, ..Count::default() }, |c, _| Some(rule.judge(&BOOKED, &MatchDay { year: 2002, day: 150, season: 2001 }, c).ban.map_or(0, |b| b.matches))).collect::<Vec<_>>();
        let spain = rule(26, r#"{"then": {"from": 3, "every": 3, "matches": 1}}"#).unwrap();
        assert_eq!((bans(&spain, 0), bans(&Rule::read(&library(26), &comps()).unwrap(), 0)), (vec![0, 0, 1, 0, 0, 1, 0, 0], vec![0, 0, 0, 0, 1, 0, 0, 0]));
        let holland = rule(15, r#"{"bans": [{"at": 2, "matches": 1}], "then": {"from": 4, "every": 1, "matches": 1}}"#).unwrap();
        assert_eq!((bans(&holland, 0), holland.scale), (vec![0, 1, 0, 1, 1, 1, 1, 1], 17));
        // the ones by the last matches have no table, and England's starts over at the end of its own
        let france = library_bodies().into_iter().find(|b| b.1.get("mode").str() == Some("match_window")).unwrap().1;
        assert!(of_a_stage(&france, &table(r#"{"then": {"from": 3, "every": 3, "matches": 1}}"#), &comps()).is_err());
        assert_eq!(bans(&rule(9, r#"{"then": {"from": 2, "every": 2, "matches": 1}}"#).unwrap(), 14), [0, 1, 0, 1, 0, 1, 0, 1]);
        assert!(rule(26, r#"{"then": {"from": 3, "matches": 1}}"#).unwrap_err().contains("every"));
        // whose body it is: the competition's own, the one of the number in the files, or the library's
        let file = |text: &str| Json::parse(&format!(r#"{{"kind": "competition", {text}}}"#)).unwrap();
        let nation = Json::parse(r#"{"discipline": [{"rule_set": 26, "scale": 3}]}"#).unwrap();
        let scale = |f: &Json, files: &[Json]| body_of(f, files.iter()).and_then(|b| b.get("scale").int());
        let league = file(r#""constructor": {"discipline": 26}"#);
        assert_eq!((scale(&league, &[]), scale(&league, &[nation]), scale(&file(r#""constructor": {"discipline": 50}, "discipline": {"rule_set": 50, "scale": 7}"#), &[]), scale(&file(r#""id": "x""#), &[])), (Some(10), Some(3), Some(7), None));
    }

    /// Bookings wiped just before a ban: the next one takes as many matches as a new player's, by every rule of the library.
    #[test]
    fn the_bookings_start_again() {
        let day = MatchDay { year: 2001, day: 250, season: 2001 };
        let banned = |rule: &Rule, count: &mut Count, most: usize| (1..=most).find(|_| { let v = rule.judge(&BOOKED, &day, count); v.ban.is_some() || v.window_ban.is_some() });
        let mut seen = 0;
        for (key, body) in library_bodies() {
            let rule = Rule::read(&body, &comps()).unwrap();
            let Some(first) = banned(&rule, &mut Count::default(), 60).filter(|n| *n > 1) else { continue };
            let mut count = Count::default();
            assert_eq!(banned(&rule, &mut count, first - 1), None, "{key}");
            rule.wipe(&mut count);
            assert_eq!(banned(&rule, &mut count, 60), Some(first), "{key}");
            seen += matches!(rule.counted, Counted::Window { .. }) as usize + 100;
        }
        assert!(seen > 3000 && seen % 100 > 0, "{seen}");
    }

    #[test]
    fn the_bodies_of_the_hubs_own() {
        let file = |text: &str| Json::parse(text).unwrap();
        let body = LIBRARY.iter().find(|x| x.0 == "nation:cro").map(|x| file(x.1)).unwrap().at("discipline.0").clone();
        let named = |id: &str, own: bool| {
            let mut b = body.clone();
            b.set("id", id);
            assert!(!own || b.remove("rule_set"));
            b
        };
        let nation = |id: &str, bodies: Vec<Json>| object([("kind", "nation".into()), ("id", id.into()), ("discipline", bodies.into())]);
        let comp = |nation: &str, kind: &str, more: &str| file(&format!(r#"{{"kind": "competition", "identity": {{"nation": "{nation}"}}, "class": {{"type": "{kind}"}}{more}}}"#));
        let mut files = [
            ("nation:aut", nation("aut", vec![named("national", true)])),
            ("chi_cup", comp("chi", "cup", "")),
            ("nation:chi", nation("chi", vec![named("league", true), named("cup", true)])),
            ("chi_league", comp("chi", "league", r#", "stages": [{"discipline": "cup"}]"#)),
            ("aut_league", comp("aut", "league", r#", "constructor": {"discipline": "national"}, "variants": [{"from": 2003, "constructor": {"discipline": "cup"}}]"#)),
            ("eng_new", comp("eng", "cup", r#", "constructor": {"discipline": "national"}"#)),
            ("eng_prm", comp("eng", "league", "")),
            ("uefa_new", file(r#"{"kind": "competition", "identity": {"confederation": "uefa"}, "class": {"type": "cup"}}"#)),
            ("caf_new", file(r#"{"kind": "competition", "identity": {"confederation": "caf"}, "class": {"type": "cup"}}"#)),
            ("fifa_new", file(r#"{"kind": "competition", "identity": {"confederation": "fifa"}, "class": {"type": "cup"}}"#)),
        ];
        let said = number_bodies(&mut files);
        assert_eq!(said, ["central: aut_league: nation:aut has no ruling body \"cup\": the matches give no bans"]);
        let at = |k: usize, path: &str| files[k].1.at(path).int();
        assert_eq!([at(0, "discipline.0.rule_set"), at(2, "discipline.0.rule_set"), at(2, "discipline.1.rule_set")], [Some(43), Some(44), Some(45)]);
        assert_eq!([at(1, "constructor.discipline"), at(3, "constructor.discipline"), at(3, "stages.0.discipline")], [Some(45), Some(44), Some(45)]);
        assert_eq!([at(4, "constructor.discipline"), at(4, "variants.0.constructor.discipline"), at(5, "constructor.discipline")], [Some(43), Some(255), Some(9)]);
        assert_eq!(at(6, "constructor.discipline"), None); // the library's competition: its own file has it
        assert_eq!([at(7, "constructor.discipline"), at(8, "constructor.discipline"), at(9, "constructor.discipline")], [Some(1), None, None]);
        let refs: Vec<_> = files.iter().filter(|f| f.0.starts_with("nation:")).map(|f| (f.0, &f.1)).collect();
        let (rules, said) = edited_rules(&refs, &comps());
        assert_eq!((rules.iter().map(|r| r.0).collect::<Vec<_>>(), said.len()), (vec![43, 44, 45], 3), "{:?}", said);
    }

    /// The cards of a competition that says "own" count in it alone, by its rule, by the one of its country or continent, or by a plain
    /// one; the ones past the last number go by the country's.
    #[test]
    fn a_competition_counts_its_own_cards() {
        let comp = |place: &str, kind: &str, more: &str| Json::parse(&format!(r#"{{"kind": "competition", "identity": {{{place}}}, "class": {{"type": "{kind}"}}, "constructor": {{"discipline": "own"}}{more}}}"#)).unwrap();
        let (eng, sco, ita) = (r#""nation": "eng""#, r#""nation": "sco""#, r#""nation": "ita""#);
        let mut rule = Json::parse(PLAIN).unwrap();
        assert!(rule.set("params.then", Json::parse(r#"{"from": 3, "every": 3, "matches": 2}"#).unwrap()));
        let mut world = Json::parse(LIBRARY.iter().find(|x| x.0 == WORLD).unwrap().1).unwrap();
        assert!(world.set("discipline.1.params.then.from", 4i64));
        world.at_mut("discipline").and_then(Json::arr_mut).unwrap().truncate(2);
        let mut files = [
            ("world", world),
            ("eng_new", comp(eng, "cup", r#", "stages": [{"discipline": "own"}, {"discipline": "national"}]"#)),
            ("eng_rule", comp(eng, "group_cup", &format!(r#", "discipline": {}"#, rule.text()))),
            ("eng_bad", comp(eng, "cup", r#", "discipline": {"mode": "by_magic"}"#)),
            ("sco_new", comp(sco, "super_cup", "")),
            ("ita_new", comp(ita, "league", "")),
            ("uefa_new", comp(r#""confederation": "uefa""#, "cup", "")),
            ("afc_new", comp(r#""confederation": "afc""#, "cup", "")),
            ("caf_new", comp(r#""confederation": "caf""#, "cup", "")),
            ("eng_stage", Json::parse(r#"{"kind": "competition", "identity": {"nation": "eng"}, "constructor": {"discipline": "national"}, "stages": [{"discipline": "own"}]}"#).unwrap()),
        ];
        let said = number_bodies(&mut files);
        assert_eq!(said, ["central: eng_bad: discipline: mode \"by_magic\" is not one of: per_yellows, points, match_window: the rule of its country or continent holds",
            "central: eng_stage: nation:eng has no ruling body \"own\": the matches give no bans"]);
        for (k, (key, file)) in files[1..9].iter().enumerate() {
            let number = Some(OWN_BODIES + k as i64);
            assert_eq!((file.at("constructor.discipline").int(), file.at("discipline.rule_set").int()), (number, number), "{key}");
        }
        assert_eq!([files[1].1.at("stages.0.discipline").int(), files[1].1.at("stages.1.discipline").int()], [Some(43), Some(9)]);
        let refs: Vec<_> = files.iter().map(|f| (f.0, &f.1)).collect();
        let (rules, _) = edited_rules(&refs, &comps());
        let day = MatchDay { year: 2001, day: 250, season: 2001 };
        // the matches of the ban each booking brings
        let bans = |set: u8| {
            let (rule, mut count) = (&rules.iter().find(|r| r.0 == set).unwrap().1, Count::default());
            (0..5).map(|_| rule.judge(&BOOKED, &day, &mut count).ban.map_or(0, |b| b.matches)).collect::<Vec<_>>()
        };
        assert_eq!(rules.len(), 9, "the eight and UEFA's, which the player changed");
        assert_eq!([43u8, 44, 45].map(bans), [vec![0, 0, 0, 0, 1], vec![0, 0, 2, 0, 0], vec![0, 0, 0, 0, 1]]);
        assert_eq!([48u8, 49, 50].map(bans), [vec![0, 0, 0, 1, 0], vec![0, 1, 0, 1, 0], vec![0, 1, 0, 1, 0]]);
        assert!(!files[4].1.text().contains("league_points"));
        assert!(rules.iter().filter(|r| r.0 >= 43).all(|r| r.1.red.league_points.is_none()));

        let mut many: Vec<_> = (0..87).map(|_| ("eng_many", comp(eng, "cup", r#", "stages": [{"discipline": "own"}]"#))).collect();
        let said = number_bodies(&mut many);
        assert_eq!(said, ["central: eng_many: there are 128 ruling bodies already: its cards count with the ones of its country or continent"; 2]);
        for path in ["constructor.discipline", "stages.0.discipline"] {
            assert_eq!([84, 85, 86].map(|k| many[k].1.at(path).int()), [Some(127), Some(9), Some(9)], "{path}");
        }

        // a number a file gives by itself is no other body's: two bodies of one number would read each other's lists of a save
        let mut aut = LIBRARY.iter().find(|x| x.0 == "nation:cro").map(|x| Json::parse(x.1).unwrap()).unwrap();
        aut.at_mut("discipline").and_then(Json::arr_mut).unwrap()[0].set("rule_set", 44i64);
        let stray = Json::parse(&format!(r#"{{"kind": "competition", "identity": {{{eng}}}, "constructor": {{"discipline": "national"}}, "discipline": {}}}"#, PLAIN)).unwrap();
        let mut files = [("nation:aut", aut), ("eng_a", comp(eng, "cup", "")), ("eng_stray", stray), ("eng_b", comp(eng, "cup", ""))];
        files[2].1.set("discipline.rule_set", 43i64);
        number_bodies(&mut files);
        assert_eq!([1, 2, 3].map(|k| files[k].1.at("constructor.discipline").int()), [Some(43), Some(9), Some(45)]);
        assert_eq!([1, 2, 3].map(|k| files[k].1.at("discipline.rule_set").int()), [Some(43), None, Some(45)]);
    }

    #[test]
    fn a_wrong_rule_keeps_the_code() {
        for (key, path, value, why) in [
            ("nation:ger", "discipline.0.mode", "\"by_magic\"", "mode \"by_magic\" is not one of: per_yellows, points, match_window"),
            ("nation:ger", "discipline.0.scale", "21", "scale 21 is not a whole number from 0 to 20"),
            ("nation:ger", "discipline.0.params.then.every", "0", "params.then.every 0 is not a whole number from 1 to 250"),
            ("nation:ger", "discipline.0.params.then.matches", "-1", "params.then.matches -1 is not a whole number from 0 to 40"),
            ("nation:ger", "discipline.0.params.starts", "{\"next\": \"thursday\"}", "params.starts.next \"thursday\" is not one of: mon, tue, wed, thu, fri, sat, sun"),
            ("nation:ger", "discipline.0.params.bans", "null", "params.bans is missing"),
            ("nation:ger", "discipline.0.params.banns", "[]", "params has an unknown member \"banns\""),
            ("nation:ger", "discipline.0.params.wraps_from", "5", "params.wraps_from 5 is only for a table of \"bans\" without \"then\", \"crossed\""),
            ("nation:eng", "discipline.0.params.bans.1.at", "5", "params.bans.1.at 5 is not a whole number from 6 to 250"),
            ("nation:eng", "discipline.0.params.bans.0.before.date", "\"30/02\"", "params.bans.0.before.date \"30/02\" is not a date \"dd/mm\""),
            ("nation:eng", "discipline.0.params.bans.0.before.date", "\"32/12\"", "is not a date \"dd/mm\""),
            ("nation:sco", "discipline.0.params.new_season", "\"clear\"", "\"grows_with_seasons\" and \"new_season\": \"roll_bans\" together or neither"),
            ("nation:sco", "discipline.1.params.bans.0.take_off", "null", "a ban without \"take_off\", which \"while_held\" would give for ever"),
            ("nation:eng", "discipline.0.params.red.league_points", "12", "only the Scottish cup's red card has \"league_points\""),
            ("nation:fra", "discipline.0.params.starts", "1", "on different days"),
            ("nation:por", "discipline.0.params.warning.in", "{\"por_nothing\": {}}", "has \"por_nothing\", not the id of a competition"),
            // a member in the wrong place
            ("nation:ger", "discipline.0.starts", "3", "league: the body has an unknown member \"starts\""),
            ("nation:ger", "discipline.0.new_season", "\"keep\"", "league: the body has an unknown member \"new_season\""),
            ("nation:ger", "discipline.0.paramss", "{\"starts\": 3}", "league: the body has an unknown member \"paramss\""),
            // the news of a ban reads the number of its text as a signed byte
            ("nation:nir", "discipline.0.params.bans.0.amount", "128", "params.bans.0.amount 128 is not a whole number from 0 to 127"),
        ] {
            let (rules, said) = edit(key, &[(path, value)]);
            assert!(rules.is_empty() && said.len() == 1 && said[0].contains(why) && said[0].ends_with("the code's rule holds"), "{} {}: {:?}", path, value, said);
        }
        // the number of another file's body, or none
        assert!(edit("nation:ger", &[("discipline.0.rule_set", "9")]).1[0].ends_with("rule set 9 is of nation:eng, left out"));
        for none in ["-1", "128", "null"] {
            assert!(edit("nation:ger", &[("discipline.0.rule_set", none)]).1[0].ends_with("no \"rule_set\" from 0 to 127, left out"));
        }
        let twice = edit("nation:ger", &[("discipline.0.scale", "20"), ("discipline.1.rule_set", "13")]);
        assert_eq!((twice.0.len(), twice.0[0].1.scale, twice.1[1].as_str()), (1, 20, "central: nation:ger discipline cup: rule set 13 again, left out"));
        // rules out of the list of the file
        assert_eq!(edit("nation:ger", &[("discipline", "{\"mode\": \"points\"}")]).1, ["central: nation:ger: \"discipline\" is not a list: the code's rules hold"]);
        assert_eq!(edit("nation:ger", &[("variants", "[{\"from\": 2003, \"discipline\": []}]")]).1, ["central: nation:ger: a variant has a \"discipline\", left out: the rules are the same in every season"]);
        // the last day of the year is a date
        assert_eq!(edit("nation:eng", &[("discipline.0.params.bans.0.before.date", "\"31/12\"")]).0.len(), 1);
    }

    /// A ban out of its days is as if it were not in the table: the one under it comes.
    #[test]
    fn a_ban_out_of_its_days_is_not_in_the_table() {
        let [december, march] = [(2001, 340), (2002, 70)].map(|(year, day)| MatchDay { year, day, season: 2001 });
        // 32 points in one match, with the ban at 32 over: the red card's match and the ban at 20
        let (rules, _) = edit("nation:nir", &[("discipline.0.params.bans.1.until", r#"{"date": "31/01", "year": 1}"#)]);
        let v = rules[0].1.judge(&Cards { red: true, ..BOOKED }, &march, &mut Count { points: 16, ..Count::default() });
        assert_eq!(v.ban.map(|b| (b.matches, b.amount)), Some((2, 20)));
        for (when, bans) in [("highest_held", r#"[{"at": 5, "matches": 1}, {"at": 10, "matches": 2, "until": {"date": "31/12", "year": 0}}]"#),
                             ("while_held", r#"[{"at": 5, "matches": 1, "take_off": 5}, {"at": 10, "matches": 2, "take_off": 10, "until": {"date": "31/12", "year": 0}}]"#)] {
            let (rules, said) = edit("nation:ger", &[("discipline.0.params.then", "null"), ("discipline.0.params.bans", bans), ("discipline.0.params.when", &format!("\"{}\"", when))]);
            assert_eq!(rules.len(), 1, "{:?}", said);
            let after = |day, yellows| rules[0].1.judge(&BOOKED, day, &mut Count { yellows, ..Count::default() }).ban.map_or(0, |b| b.matches);
            assert_eq!([3, 4, 8, 9].map(|n| after(&december, n)), [0, 1, 1, 2], "{}", when);
            assert_eq!([3, 4, 8, 9].map(|n| after(&march, n)), [0, 1, 1, if when == "while_held" { 2 } else { 1 }], "{}", when);
        }
        // England's last days, and its first totals again from 15 bookings on, with the same days
        let (rules, _) = edit("nation:eng", &[("discipline.0.scale", "20")]);
        let after = |(yellows, day)| rules[0].1.judge(&BOOKED, &MatchDay { year: 2002, day, season: 2001 }, &mut Count { yellows, ..Count::default() }).ban.map_or(0, |b| b.matches);
        assert_eq!([(4, 58), (4, 59), (9, 103), (9, 104), (20, 58), (20, 59)].map(after), [1, 0, 2, 0, 1, 0]);
    }

    /// Without a warning of its own, a rule says what one more booking brings on the day.
    #[test]
    fn the_warning_is_what_one_more_booking_brings() {
        for (_, mut body) in library_bodies() {
            body.set("params.warning", Json::Null);
            let rule = Rule::read(&body, &comps()).unwrap();
            for (year, day, n, history) in [(2001, 249), (2002, 100), (2002, 130)].into_iter().flat_map(|(y, d)| (0..=60u8).flat_map(move |n| [[0; 3], [0x0a, 1, 1]].map(|h| (y, d, n, h)))) {
                let day = MatchDay { year, day, season: 2001 };
                let count = Count { yellows: n, reds: 0, points: n as u16, history };
                let v = rule.judge(&BOOKED, &day, &mut count.clone());
                assert_eq!(rule.one_booking(&count, &day, || None), v.ban.or(v.window_ban).map(|b| b.matches), "{} {:?} {:?}", body.get("name").text(), count, day);
            }
        }
        let points = |points| Count { points, ..Count::default() };
        let day = MatchDay { year: 2001, day: 249, season: 2001 };
        // the points of one booking, not of two
        let (rules, _) = edit("nation:nir", &[("discipline.0.params.booking_points", r#"{"by_bookings": [0, 6, 4]}"#)]);
        assert_eq!([13, 14, 19].map(|n| rules[0].1.one_booking(&points(n), &day, || None)), [None, Some(1), Some(1)]);
        // of the lightest offence that has any
        let (rules, _) = edit("nation:nir", &[("discipline.0.params.booking_points", r#"{"by_offence": [{"from": -1, "value": 0}, {"from": 4, "value": 9}, {"from": 5, "value": 2}]}"#)]);
        assert_eq!([17, 18].map(|n| rules[0].1.one_booking(&points(n), &day, || None)), [None, Some(1)]);
        // England's own goes by the totals alone, as the original, and follows the table the player changes
        let (rules, _) = edit("nation:eng", &[("discipline.0.params.bans.0.at", "3")]);
        let says = |yellows, day| rules[0].1.one_booking(&Count { yellows, ..Count::default() }, &MatchDay { year: 2002, day, season: 2001 }, || None);
        assert_eq!([2, 4, 9, 15, 19, 24].map(|n| says(n, 80)), [Some(1), None, Some(1), None, Some(1), None]);
        assert_eq!((says(2, 120), says(9, 120)), (None, Some(1))); // the days without it
    }

    /// Days without a warning that go over the new year.
    #[test]
    fn the_warning_is_silent_over_the_new_year() {
        let (rules, _) = edit("nation:arg", &[("discipline.0.params.warning", r#"{"silent": {"under": 200, "from": "20/12", "to": "10/01"}}"#)]);
        let says = |day| rules[0].1.one_booking(&Count { yellows: 4, ..Count::default() }, &MatchDay { year: 2001, day, season: 2001 }, || None);
        assert_eq!([352, 353, 364, 0, 9, 10].map(says), [Some(1), None, None, None, None, Some(1)]);
    }

    /// The new season comes once for each competition of the body that starts again: the bans move to the season before only at
    /// the first one of the year.
    #[test]
    fn the_bans_move_back_once_a_year() {
        let (rules, said) = edit("nation:nir", &[("discipline.0.params.new_season", "\"roll_bans\""), ("discipline.0.params.grows_with_seasons", "2")]);
        assert_eq!(rules.len(), 1, "{:?}", said);
        let rule = &rules[0].1;
        let mut count = Count { reds: 2, points: 30, history: [0, 3, 0], ..Count::default() };
        (0..4).for_each(|_| rule.start_season(&mut count, 2002));
        assert_eq!((count.reds, count.points, past_bans(&count.history, 1), past_bans(&count.history, 2)), (0, 0, 3, 3));
        let day = MatchDay { year: 2002, day: 250, season: 2002 };
        assert_eq!(rule.judge(&BOOKED, &day, &mut Count { points: 19, ..count }).ban.map(|b| b.matches), Some(4));
        for year in 2003..2300 {
            count.history[1] = 1;
            (0..2).for_each(|_| rule.start_season(&mut count, year));
            assert_eq!((past_bans(&count.history, 1), count.history[1] & 7), (1, 0), "{}", year);
        }
        // the season's red cards go with the points
        let (rules, _) = edit("nation:nir", &[("discipline.0.params.red.more_from_red", r#"{"red": 3, "matches": 1}"#)]);
        let mut count = Count { reds: 2, points: 30, ..Count::default() };
        rules[0].1.start_season(&mut count, 2002);
        assert_eq!(count, Count::default());
    }

    /// Any value of the library's rules replaced by one that makes no sense: the rule is refused, or it judges without a
    /// panic or a loop without end.
    #[test]
    fn no_value_of_a_file_breaks_the_judge() {
        fn paths(at: &str, v: &Json, out: &mut Vec<String>) {
            out.extend((!at.is_empty()).then(|| at.to_string()));
            v.members().iter().for_each(|(k, v)| paths(&join(at, k), v, out));
            v.arr().iter().enumerate().for_each(|(k, v)| paths(&join(at, &k.to_string()), v, out));
        }
        let nasty = ["null", "true", "\"\"", "\"all\"", "[]", "{}", "[{}]", "-1", "0", "1", "2.5", "40", "250", "1000", "4294967296", "-9223372036854775808", "1e300"];
        let nasty: Vec<Json> = nasty.iter().map(|v| Json::parse(v).unwrap()).collect();
        let (mut read, mut refused) = (0, 0);
        for (_, body) in library_bodies() {
            let mut all = Vec::new();
            ["scale", "mode", "params"].iter().for_each(|k| paths(k, body.get(k), &mut all));
            for (path, value) in all.iter().flat_map(|p| nasty.iter().map(move |v| (p, v))) {
                let mut other = body.clone();
                other.set(path, value.clone());
                let Ok(rule) = Rule::read(&other, &comps()) else {
                    refused += 1;
                    continue;
                };
                read += 1;
                for total in [0u16, 1, 4, 14, 15, 60, 254, 255, 999, 65535] {
                    for (bookings, red, offence) in [(0, false, -1), (0, true, 12), (1, false, 0), (1, true, -1), (2, true, 9), (255, true, -128)] {
                        let mut count = Count { yellows: total.min(255) as u8, reds: total.min(255) as u8, points: total, history: [total as u8; 3] };
                        for (day, year) in [(0, 0), (59, 2004), (365, 65535), (-32768, 32768)] {
                            let v = rule.judge(&Cards { bookings, red, offences: [offence; 2] }, &MatchDay { year, day, season: year }, &mut count);
                            assert!(v.ban.is_none_or(|b| (1..=MOST_MATCHES).contains(&b.matches)));
                            rule.one_booking(&count, &MatchDay { year, day, season: year }, || Some("por_second_b"));
                            rule.start_season(&mut count, year);
                        }
                    }
                }
            }
        }
        assert!(read > 1000 && refused > read, "{} read, {} refused", read, refused);
    }
}
