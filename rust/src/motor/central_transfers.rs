//! The transfer, squad and season rules of every nation from the hub (docs/COMPETITION_FILES.md): the
//! `transfers`, `squad` and `season` blocks of the nation files, and the bench of each competition's file.
//!
//! The game's own routines give every rule, whatever its options made of it; only what the player's file changes of the
//! original library's goes over it, member by member (`Member::settle`), with one line in the log. Under
//! `CM_CENTRAL_CHECK=1` the library's rules are compared with the code's at the same places.
//!
//! The files are read once into a small table (`table`), again only when the files in force or the database change; the
//! hooks look their rule up in it and nothing else. A value that cannot be used (wrong type, out of range, an unknown
//! name) is left out with a line. null is no limit, or never.
//!
//! A playable nation of ours (`central_nation`) has a rules object of the game's general class in a place after the 28
//! (`own_rules`), and every rule its file gives goes over that class's.

use super::central_store::{announce, any, comp_ids, edited, file, generation, nations, original};
use super::*;
use cm0102_central::country::TAKEN;
use cm0102_central::json::{object, Json};
use cm0102_central::rounds::WEEKDAYS;
use cm0102_central::season::{changes, overlay, stage_at, stage_value, value, Season};
use core::cell::RefCell;
use core::fmt::Debug;
use core::sync::atomic::AtomicPtr;
use core::sync::atomic::Ordering::{Acquire, Release};
use std::sync::Arc;

pub(super) type Read<T> = Result<T, String>;

/// No limit, in the rules objects and in a match's restrictions.
const NO_LIMIT: u8 = 0xff;

/// The seasons the table tells apart. ponytail: a season outside them has the rules of the nearest one.
const SEASONS: core::ops::RangeInclusive<i32> = 1990..=2099;

/// One value of a nation's file: the one in force and the original library's (None: absent, or left out with a line), and
/// whether the player's file changes it.
pub(super) struct Member<T> {
    pub(super) name: &'static str,
    now: Option<T>,
    was: Option<T>,
    changed: bool,
}

impl<T> Member<T> {
    /// The value the player's file puts in the original's place.
    pub(super) fn over(&self) -> Option<&T> {
        self.now.as_ref().filter(|_| self.changed)
    }

    /// The safety rule: what `of` the value in force gives goes over the code's only where the original library's gives
    /// something else (None: it says nothing about the case).
    fn settle<A: PartialEq + Debug>(&self, key: &str, of: impl Fn(&T) -> Option<A>, code: A) -> A {
        if central_check::on() {
            if let Some(library) = self.was.as_ref().and_then(&of).filter(|v| *v != code) {
                announce(format!("central check: {}: {} is {:?} in the library, {:?} in the game", key, self.name, library, code));
            }
        }
        self.instead(of).unwrap_or(code)
    }

    /// The same without the comparison, for what the library only sums up: what `of` the value in force gives, where the original
    /// library's gives something else.
    pub(super) fn instead<'m, A: PartialEq>(&'m self, of: impl Fn(&'m T) -> Option<A>) -> Option<A> {
        self.over().and_then(&of).filter(|now| Some(now) != self.was.as_ref().and_then(&of).as_ref())
    }
}

// ---------- the values of a file ----------

/// A JSON value on one line, for the log.
pub(super) fn compact(v: &Json) -> String {
    v.text().split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The value at `path`; None when it is absent. A null on the way is the value: nothing below it applies.
fn find<'a>(doc: &'a Json, path: &str) -> Option<&'a Json> {
    let mut v = doc;
    for name in path.split('.') {
        if v.is_null() {
            break;
        }
        if !v.has(name) {
            return None;
        }
        v = v.get(name);
    }
    Some(v)
}

pub(super) fn whole(v: &Json, from: i64, to: i64) -> Read<i64> {
    v.int().filter(|n| (from..=to).contains(n)).ok_or_else(|| format!("{} is not a whole number from {} to {}", compact(v), from, to))
}

/// A number of players, null = no limit.
fn limit(v: &Json) -> Read<u8> {
    if v.is_null() { Ok(NO_LIMIT) } else { whole(v, 0, 100).map(|n| n as u8) }
}

/// true or false, null = never.
pub(super) fn yes(v: &Json) -> Read<bool> {
    if v.is_null() { Ok(false) } else { v.bool().ok_or_else(|| format!("{} is not true or false", compact(v))) }
}

/// "dd/mm": the day and the month from 0, a day that exists.
pub(super) fn day_month(v: &Json) -> Read<(u8, u8)> {
    let date = v.str().and_then(|s| s.split_once('/')).and_then(|(d, m)| Some((d.parse::<u8>().ok()?, m.parse::<u8>().ok()?)));
    date.filter(|&(d, m)| (1..=12).contains(&m) && d >= 1 && d <= [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][(m as u32 - 1) as usize])
        .map(|(d, m)| (d, m - 1))
        .ok_or_else(|| format!("{} is not a date (\"dd/mm\")", compact(v)))
}

/// The day of a year of 365 days, from 0, as the engine's dates hold it.
fn day_of_year((day, month): (u8, u8)) -> i16 {
    [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334][month as u32 as usize] + day as i16 - 1
}

/// The weekday a date moves to, 0 = Monday as the engine counts them; 0xffff (null): it stays.
pub(super) fn weekday(v: &Json) -> Read<u16> {
    if v.is_null() {
        return Ok(0xffff);
    }
    WEEKDAYS.iter().position(|d| Some(*d) == v.str()).map(|d| d as u16).ok_or_else(|| format!("{} is not a weekday (\"mon\" to \"sun\")", compact(v)))
}

/// The year of a season bound: the game's, the start date's or a fixed one.
fn year(v: &Json) -> Read<EntryYear> {
    known(v, &["base", "offset", "year"])?;
    let offset = if v.has("offset") { whole(v.get("offset"), -1, 2)? } else { 0 };
    match v.get("base").str() {
        Some("game") => Ok(EntryYear::Current(offset as u16)),
        Some("start_date") => Ok(EntryYear::Start(offset as u16)),
        Some("start_date_plus_4_weeks") if offset == 0 => Ok(EntryYear::StartPlus4Weeks),
        Some("fixed") => whole(v.get("year"), 0, 2999).map(|y| EntryYear::Fixed(y as u16)),
        _ => Err(format!("{} is not a year", compact(v))),
    }
}

/// Refuses a member this version does not know, so that a mistyped name never passes in silence.
pub(super) fn known(v: &Json, names: &[&str]) -> Read<()> {
    match v.members().iter().find(|(name, _)| !names.contains(&name.as_str())) {
        Some((name, _)) => Err(format!("unknown member \"{}\"", name)),
        None => Ok(()),
    }
}

/// The kind of rule: the text itself or its `mode`.
fn mode_of(v: &Json) -> Read<&str> {
    v.str().or(v.get("mode").str()).ok_or_else(|| format!("{} has no mode", compact(v)))
}

/// A value by competition: the ones listed (database rows), the reserve matches and the others.
#[derive(PartialEq, Debug)]
struct ByComp<T> {
    listed: Vec<(u32, T)>,
    reserve: Option<T>,
    default: Option<T>,
}

impl<T: Copy> ByComp<T> {
    /// The value in the competition at row `comp`; None when the file has nothing for it.
    fn of(&self, comp: Option<u32>, reserve: bool) -> Option<T> {
        let own = if reserve { self.reserve } else { self.listed.iter().find(|(row, _)| Some(*row) == comp).map(|(_, v)| *v) };
        own.or(self.default)
    }
}

/// At most so many named players older than an age: the age, and how many by competition.
type AgePart = Option<(u8, ByComp<u8>)>;

#[derive(PartialEq, Debug)]
struct AgeRule {
    general: AgePart,
    reserves: AgePart,
    /// The reserve matches of the clubs of the nation's top league.
    reserves_of_premier_clubs: AgePart,
}

impl AgeRule {
    /// The age and how many over it in a match; `NO_LIMIT` twice for none.
    fn of(&self, comp: u32, reserve: bool, premier_home: bool) -> (u8, u8) {
        let parts = [(reserve && premier_home, &self.reserves_of_premier_clubs), (reserve, &self.reserves), (true, &self.general)];
        let part = parts.into_iter().filter(|(applies, _)| *applies).find_map(|(_, part)| part.as_ref());
        part.and_then(|(age, over)| Some((*age, over.of(Some(comp), reserve).filter(|n| *n != NO_LIMIT)?))).unwrap_or((NO_LIMIT, NO_LIMIT))
    }
}

/// A player who played a competition for another club may not play it for this one.
#[derive(PartialEq, Debug)]
struct CupTied {
    /// In every competition but `competitions`, or only in those.
    every: bool,
    competitions: Vec<u32>,
    /// Only in the rounds before the player's last one plus this.
    rounds: Option<u8>,
    code: u8,
}

/// A player who came after the first window closed, or a few days ago, may not play.
#[derive(PartialEq, Debug)]
struct Late {
    window_code: Option<u8>,
    days: u16,
    days_code: u8,
}

/// When a club may take a player on loan: every refusal of the original's national rules, each one off until a file
/// gives it.
#[derive(PartialEq, Debug)]
struct Loans {
    /// Only while one of these windows is open (from 0; none listed: any).
    windows: Option<Vec<u8>>,
    /// Whether a loan inside the same division is allowed, by division.
    same_division: Option<ByComp<bool>>,
    per_season: Option<u8>,
    /// The day of the year the count of the season goes back to 0.
    season_reset: i16,
    max_other_on_loan: Option<u8>,
    serie_c_max_on_loan: Option<u8>,
    /// Inside the same division, not after more league matches than this.
    after_matches: Option<u8>,
    /// The days of the year and the months (from 1) in which the AI's clubs may.
    ai_days: Option<(i16, i16)>,
    ai_months: Option<(u8, u8)>,
}

/// The loan rule of the game's general class.
static NO_LOAN_RULE: Loans = Loans { windows: None, same_division: None, per_season: None, season_reset: 0, max_other_on_loan: None, serie_c_max_on_loan: None,
    after_matches: None, ai_days: None, ai_months: None };

/// When a loan may end.
#[derive(PartialEq, Debug)]
enum LoanEnd {
    AnyTime,
    /// While one of these windows is open (none listed: any), and in June when `june`.
    InWindow { june: bool, windows: Vec<u8> },
    NotBetween((u8, u8), (u8, u8)),
    NotBeforeEnd,
}

/// The months between which a loan ends.
#[derive(PartialEq, Debug)]
struct Period {
    /// The first month, counted from today's; None: only the month the season ends.
    first: Option<u8>,
    /// The first month never after the last.
    clamp: bool,
    /// The last month, counted from the first; None: the month the season ends.
    months: Option<u8>,
    /// Under this age (and after this day of the year): from the next month to the season's end.
    young: Option<(u8, Option<i16>)>,
}

#[derive(PartialEq, Debug, Clone, Copy)]
enum Permit {
    Never,
    UkAndIreland,
    Always,
}

/// When the years at a club make a person a citizen of its nation.
#[derive(PartialEq, Debug)]
pub(super) struct Citizenship {
    /// None: never.
    years: Option<u8>,
    /// In Europe, also of a national of the European Union, who has no need of it to play.
    pub(super) eu_too: bool,
    /// The nation is the one of the city of the club's ground.
    pub(super) by_ground: bool,
    /// Other years by the first nationality: the first list that has it.
    by_origin: Vec<(Vec<u32>, Option<u8>)>,
}

impl Citizenship {
    /// The years for a person of the nation `origin`; None: never.
    pub(super) fn years_for(&self, origin: u32) -> Option<u8> {
        self.by_origin.iter().find(|(nations, _)| nations.contains(&origin)).map_or(self.years, |(_, years)| *years)
    }
}

/// Reads such a rule, null for never; `rows` gives the rows of a list of nations.
pub(super) fn citizenship(v: &Json, rows: &dyn Fn(&Json) -> Read<Vec<u32>>) -> Read<Citizenship> {
    let years = |v: &Json| if v.is_null() { Ok(None) } else { whole(v, 1, 50).map(|n| Some(n as u8)) };
    known(v, &["years", "eu_too", "country_of", "by_origin"])?;
    let by_origin = v.get("by_origin").arr().iter().map(|o| {
        known(o, &["nations", "years"])?;
        Ok((rows(o.get("nations"))?, years(o.get("years"))?))
    }).collect::<Read<_>>()?;
    let by_ground = match (v.get("country_of"), v.get("country_of").str()) {
        (Json::Null, _) | (_, Some("club")) => false,
        (_, Some("stadium")) => true,
        (other, _) => return Err(format!("{} is not \"club\" or \"stadium\"", compact(other))),
    };
    Ok(Citizenship { years: years(v.get("years"))?, eu_too: yes(v.get("eu_too"))?, by_ground, by_origin })
}

/// Clubs that sign only players of some nations: rows of the database.
#[derive(PartialEq, Debug)]
pub(super) struct SignsOnly {
    pub(super) clubs: Vec<u32>,
    pub(super) nations: Vec<u32>,
    /// Only the players of the club's own nation have to be of one of them: a foreigner is free.
    pub(super) nationals: bool,
}

/// The squad block of a season.
pub(super) struct Squad {
    limits: Vec<Member<ByComp<u8>>>,
    age: Member<Option<AgeRule>>,
    cup_tied: Member<Option<CupTied>>,
    late: Member<Option<Late>>,
    /// The nations whose players are no foreigners.
    pub(super) not_foreign: Member<Vec<u32>>,
    pub(super) signs_only: Member<Vec<SignsOnly>>,
    pub(super) citizenship: Member<Citizenship>,
    /// The nations whose players do not count as from outside the European Union, in order.
    pub(super) not_counted: Member<Vec<u32>>,
    /// Places of a match and of a squad for foreigners of some nations, besides the limit: the nations, in order, and how many.
    pub(super) extra_slots: Member<Vec<(Vec<u32>, u8)>>,
}

/// The rules of one nation.
pub(super) struct Rules {
    pub(super) key: &'static str,
    /// Where the row of the nation is: the address of its fixed key, or of a number of ours.
    nation: u32,
    /// The line of its `create_*_comps` in setup.cpp (`exe.setup_row`).
    setup_row: Option<u32>,
    top_league: Option<u32>,
    /// The squad blocks its variants make, and which one each of `SEASONS` has.
    squads: Vec<Squad>,
    seasons: Vec<u8>,
    /// Two rows a window, the opening and the close: weekday (0xff none), day, month, 1 or 0.
    windows: Member<Vec<[u8; 4]>>,
    loans: Member<Loans>,
    loan_end: Member<LoanEnd>,
    loan_period: Member<Period>,
    free_transfer: Member<bool>,
    work_permit: Member<Permit>,
    contract_type_5: Member<bool>,
    /// In %; no file of the original's has it.
    player_value: Member<i64>,
    signings: Vec<Member<u8>>,
    dates: Vec<Member<(u8, u8)>>,
    weekdays: Vec<Member<u16>>,
    years: Vec<Member<EntryYear>>,
    flags: Vec<Member<bool>>,
}

/// The limits by competition; the last three only of the nations whose file has them (their own routines ask).
const LIMITS: [&str; 7] = ["squad.foreigners_squad", "squad.non_eu_squad", "squad.foreigners_named", "squad.non_eu_named",
    "squad.foreigners_outside_top", "squad.foreigners_signing", "squad.non_eu_squad_by_division"];
/// The numbers of the restricted window, of the nations whose file has them.
const SIGNINGS: [&str; 3] = ["transfers.signing_limits.max_signings", "transfers.signing_limits.max_purchases", "transfers.signing_limits.max_free"];
const DATES: [&str; 6] = ["season.start", "season.end", "season.end_day", "season.unselected.start", "season.unselected.end", "season.unselected.end_day"];
const SEASON_WEEKDAYS: [&str; 4] = ["season.start_weekday", "season.end_weekday", "season.unselected.start_weekday", "season.unselected.end_weekday"];
const YEARS: [&str; 3] = ["season.start_year", "season.end_year", "season.season_year"];
const FLAGS: [&str; 4] = ["season.calendar_year", "season.start_moved_4_weeks", "season.unselected.start_next_year", "season.unselected.end_next_year"];
/// The limits on signings of a nation: without a number in Belgium, Germany, Italy and Spain.
const SIGNING_LIMITS: &str = "transfers.signing_limits";

/// The fewest windows a file may give the nations whose routines take one by its position without asking how many there
/// are, by rules id.
fn least_windows(id: u32) -> u32 {
    match id {
        0x1 | 0x9 | 0xe => 2,  // Argentina, France, Italy
        0x3 | 0xa | 0x11 => 1, // Belgium, Germany, Norway
        _ => 0,
    }
}

/// The rows of the database of what a file cites.
trait Rows {
    /// Of a competition (an id or `{"db": name}`); None when the database has no such competition.
    fn comp(&self, v: &Json) -> Read<Option<u32>>;
    /// Of the nations of a list, in order, without the ones the database does not have.
    fn nations(&self, list: &Json) -> Read<Vec<u32>>;
    fn club(&self, v: &Json) -> Option<u32>;
}

/// The database in memory.
struct InTheGame;

impl Rows for InTheGame {
    fn comp(&self, v: &Json) -> Read<Option<u32>> {
        unsafe { row_of_comp(v) }
    }

    fn nations(&self, list: &Json) -> Read<Vec<u32>> {
        unsafe { central_people::nation_rows(list) }
    }

    fn club(&self, v: &Json) -> Option<u32> {
        central_names::club(v, None)
    }
}

/// Reads the members of one nation's file in force beside the original library's.
struct Reader<'a> {
    key: &'static str,
    file: &'a Json,
    library: &'a Json,
    /// The first season they are of, for the log (empty: every one).
    when: String,
    /// Where the database has what the file cites.
    rows: &'a dyn Rows,
    /// The members of the nation read so far, and the changes told.
    seen: &'a RefCell<(Vec<&'static str>, Vec<String>)>,
}

/// What a changed member says in the log: each value that is another, and the original's; empty when none is.
pub(super) fn told(name: &str, was: Option<&Json>, now: Option<&Json>) -> String {
    let (was, now) = (was.unwrap_or(&Json::Null), now.unwrap_or(&Json::Null));
    let at = |v: &Json, path: &str| if path.is_empty() { compact(v) } else { v.find(path).map_or("none".into(), compact) };
    let one = |path: &String| format!("{}{}{} {} (the original {})", name, if path.is_empty() { "" } else { "." }, path, at(now, path), at(was, path));
    changes(was, now).iter().map(one).collect::<Vec<_>>().join(", ")
}

impl Reader<'_> {
    /// Whether the nation is one of ours: the library has no file of it.
    fn new(&self) -> bool {
        self.library.members().is_empty()
    }

    /// The file that says which members the nation has and whose its top league is: a player's does not for a nation of
    /// the game's.
    fn says(&self) -> &Json {
        if self.new() { self.file } else { self.library }
    }

    fn member<T: PartialEq>(&self, name: &'static str, read: impl Fn(&Json) -> Read<T>) -> Member<T> {
        let mut seen = self.seen.borrow_mut();
        seen.0.push(name);
        let (now, was) = (find(self.file, name), find(self.library, name));
        let library = was.and_then(|v| read(v).ok());
        let value = now.and_then(|v| read(v).map_err(|why| announce(format!("central: {} {}{} left out: {}: the {} holds", self.key, name, self.when, why, if self.new() { "general rule" } else { "original's" }))).ok());
        let changed = value.is_some() && value != library;
        let told = told(name, was, now);
        if !self.new() && value.is_some() && !told.is_empty() && !seen.1.contains(&told) {
            announce(format!("central: {} {}{}{}", self.key, told, self.when, if changed { "" } else { ": the same rule for the game" }));
            seen.1.push(told);
        }
        Member { name, now: value, was: library, changed }
    }

    /// The members of a list of names that this nation has.
    fn own<T: PartialEq>(&self, names: &[&'static str], read: impl Fn(&Json) -> Read<T>) -> Vec<Member<T>> {
        names.iter().filter(|name| find(self.says(), name).is_some_and(|v| !v.is_null())).map(|&name| self.member(name, &read)).collect()
    }

    fn by_comp<T>(&self, v: &Json, read: fn(&Json) -> Read<T>) -> Read<ByComp<T>> {
        let mut out = ByComp { listed: Vec::new(), reserve: None, default: None };
        if v.members().is_empty() {
            out.default = Some(read(v)?);
        }
        for (name, v) in v.members() {
            match name.as_str() {
                "reserve" => out.reserve = Some(read(v)?),
                "default" => out.default = Some(read(v)?),
                id => {
                    let value = read(v)?;
                    out.listed.extend(self.rows.comp(&Json::from(id))?.map(|row| (row, value)));
                }
            }
        }
        Ok(out)
    }

    /// The rows of a list of competitions, without the ones the database does not have.
    fn comps<'j>(&self, list: impl Iterator<Item = &'j Json>) -> Read<Vec<u32>> {
        list.filter_map(|c| self.rows.comp(c).transpose()).collect()
    }

    /// The rows of a list of nations, in order; none for null.
    fn sorted_nations(&self, v: &Json) -> Read<Vec<u32>> {
        if !v.is_null() && !matches!(v, Json::Arr(_)) {
            return Err("not a list".into());
        }
        let mut rows = self.rows.nations(v)?;
        rows.sort_unstable();
        Ok(rows)
    }

    fn extra_slots(&self, v: &Json) -> Read<Vec<(Vec<u32>, u8)>> {
        if !v.is_null() && !matches!(v, Json::Arr(_)) {
            return Err("not a list".into());
        }
        v.arr().iter().map(|e| {
            known(e, &["nations", "count"])?;
            Ok((self.sorted_nations(e.get("nations"))?, whole(e.get("count"), 1, 11)? as u8))
        }).collect()
    }

    /// The clubs that sign only players of some nations; the clubs the database does not have are left out.
    fn signs_only(&self, v: &Json) -> Read<Vec<SignsOnly>> {
        if !v.is_null() && !matches!(v, Json::Arr(_)) {
            return Err("not a list".into());
        }
        v.arr().iter().map(|e| {
            known(e, &["clubs", "nations", "applies_to"])?;
            let nationals = match e.get("applies_to") {
                Json::Null => false,
                who if who.str() == Some("everyone") => false,
                who if who.str() == Some("nationals") => true,
                who => return Err(format!("{} is not \"everyone\" or \"nationals\"", compact(who))),
            };
            let (clubs, nations) = (e.get("clubs").arr().iter().filter_map(|c| self.rows.club(c)).collect(), self.rows.nations(e.get("nations"))?);
            if nations.is_empty() { Err("no nation of the database to sign from".into()) } else { Ok(SignsOnly { clubs, nations, nationals }) }
        }).collect()
    }

    fn age_rule(&self, v: &Json) -> Read<Option<AgeRule>> {
        if v.is_null() {
            return Ok(None);
        }
        let part = |v: &Json, original: &Json| -> Read<AgePart> {
            if !v.has("age") {
                return Ok(None);
            }
            let rule = (whole(v.get("age"), 15, 60)? as u8, self.by_comp(v.get("over"), limit)?);
            // false: the original writes this limit where no routine reads it; another one holds
            let unread = v.get("read_by_engine").bool() == Some(false) && (self.new() || ["age", "over"].iter().all(|k| v.get(k) == original.get(k)));
            Ok(Some(rule).filter(|_| !unread))
        };
        known(v, &["age", "over", "read_by_engine", "reserves", "reserves_of_premier_clubs"])?;
        for of in ["reserves", "reserves_of_premier_clubs"] {
            known(v.get(of), &["age", "over", "read_by_engine"])?;
        }
        let original = self.library.at("squad.age_rule");
        let of = |name: &str| part(v.get(name), original.get(name));
        Ok(Some(AgeRule { general: part(v, original)?, reserves: of("reserves")?, reserves_of_premier_clubs: of("reserves_of_premier_clubs")? }))
    }

    fn cup_tied(&self, v: &Json) -> Read<Option<CupTied>> {
        let mode = if v.is_null() { "none" } else { mode_of(v)? };
        known(v, &["mode", "competitions", "except", "rounds", "code"])?;
        let every = match mode {
            "none" => return Ok(None),
            "every_competition" => true,
            "listed" | "listed_for_rounds" => false,
            _ => return Err(format!("unknown mode \"{}\"", mode)),
        };
        let list = if every { v.get("except") } else { v.get("competitions") }.arr();
        if !every && list.is_empty() {
            return Err("no competitions".into());
        }
        // friendlies and reserve matches never tie a player
        let competitions = self.comps(list.iter().filter(|c| !matches!(c.str(), Some("friendly" | "reserve"))))?;
        let rounds = if mode == "listed_for_rounds" || v.has("rounds") { Some(whole(v.get("rounds"), 1, 32)? as u8) } else { None };
        Ok(Some(CupTied { every, competitions, rounds, code: code(v, "code", 1)? }))
    }

    /// The numbers of transfer windows (from 1) of `v.windows`, from 0; empty without the member.
    fn windows(&self, v: &Json) -> Read<Vec<u8>> {
        let count = self.file.at("transfers.windows").arr().len() as i64;
        v.get("windows").arr().iter().map(|n| whole(n, 1, count).map(|n| n as u8 - 1)).collect()
    }

    fn loans(&self, v: &Json) -> Read<Loans> {
        let mode = if v.is_null() { "always" } else { mode_of(v)? };
        known(v, &["mode", "refusal", "window_only", "windows", "per_season", "season_reset", "max_other_on_loan", "same_division", "serie_c_max_on_loan",
            "same_division_after_league_matches", "ai_days", "ai_months"])?;
        let in_window = match mode {
            "always" | "ireland" | "italy" | "scotland" => false,
            "window_only" | "england" | "finland" | "spain" => true,
            _ => return Err(format!("unknown mode \"{}\"", mode)),
        };
        if v.has("refusal") {
            whole(v.get("refusal"), 9, 9)?; // the refusal outside the window
        }
        if v.has("serie_c_max_on_loan") && self.key != "nation:ita" && !self.new() {
            return Err("serie_c_max_on_loan is of Italy's Serie C clubs".into());
        }
        let windows = self.windows(v)?;
        let in_window = if v.has("window_only") { yes(v.get("window_only"))? } else { in_window || !windows.is_empty() };
        let number = |name: &str| if find(v, name).is_none_or(Json::is_null) { Ok(None) } else { limit(v.get(name)).map(Some) };
        let pair = |name: &str, from: i64, to: i64| -> Read<Option<(i16, i16)>> {
            match find(v, name) {
                None | Some(Json::Null) => Ok(None),
                Some(p) if p.arr().len() == 2 => Ok(Some((whole(&p.arr()[0], from, to)? as i16, whole(&p.arr()[1], from, to)? as i16))),
                Some(p) => Err(format!("{} is not a pair", compact(p))),
            }
        };
        Ok(Loans {
            windows: in_window.then_some(windows),
            same_division: if v.has("same_division") { Some(self.by_comp(v.get("same_division"), |v| if v.is_null() { Ok(true) } else { yes(v) })?) } else { None },
            per_season: number("per_season")?,
            season_reset: if v.has("season_reset") { day_of_year(day_month(v.get("season_reset"))?) } else { day_of_year((20, 5)) },
            max_other_on_loan: number("max_other_on_loan")?,
            serie_c_max_on_loan: number("serie_c_max_on_loan")?,
            after_matches: number("same_division_after_league_matches")?,
            ai_days: pair("ai_days", 0, 365)?,
            ai_months: pair("ai_months", 1, 12)?.map(|(a, b)| (a as u8, b as u8)),
        })
    }

    fn loan_end(&self, v: &Json) -> Read<LoanEnd> {
        let mode = if v.is_null() { "any_time" } else { mode_of(v)? };
        known(v, &["mode", "windows", "from", "to"])?;
        match mode {
            "any_time" => Ok(LoanEnd::AnyTime),
            "window_only" | "june_or_windows" => Ok(LoanEnd::InWindow { june: mode == "june_or_windows", windows: self.windows(v)? }),
            "not_between" => Ok(LoanEnd::NotBetween(day_month(v.get("from"))?, day_month(v.get("to"))?)),
            "not_before_end" => Ok(LoanEnd::NotBeforeEnd),
            _ => Err(format!("unknown mode \"{}\"", mode)),
        }
    }

    /// The windows of the nation: `least` is what its routines need.
    fn transfer_windows(&self, v: &Json, least: u32) -> Read<Vec<[u8; 4]>> {
        if !v.is_null() && !matches!(v, Json::Arr(_)) || v.arr().len() > 12 {
            return Err("not a list of up to 12 windows".into());
        }
        if v.arr().len() < (least as usize) {
            return Err(format!("the nation's rules need {} windows", least));
        }
        let mut rows = Vec::new();
        for w in v.arr() {
            known(w, &["open", "open_moves_to", "close", "close_moves_to"])?;
            for (date, moves, open) in [("open", "open_moves_to", 1), ("close", "close_moves_to", 0)] {
                let (day, month) = day_month(w.get(date))?;
                rows.push([weekday(w.get(moves))? as u8, day, month, open]);
            }
        }
        Ok(rows)
    }

    fn squad(&self) -> Squad {
        // the last two are asked by the routines of the nations that have them alone
        let mut limits = self.own(if self.new() { &LIMITS[4..5] } else { &LIMITS[4..] }, |v| self.by_comp(v, limit));
        // the original counts the players from outside the EU only in Europe, and in Spain only by division
        let by_nation = self.new() || self.library.at("identity.continent").str() == Some("europe") && self.key != "nation:spa";
        limits.extend(LIMITS[..4].iter().filter(|name| by_nation || **name != "squad.non_eu_squad").map(|name| self.member(name, |v| self.by_comp(v, limit))));
        Squad {
            limits,
            age: self.member("squad.age_rule", |v| self.age_rule(v)),
            cup_tied: self.member("squad.cup_tied", |v| self.cup_tied(v)),
            late: self.member("squad.late_signing", late),
            not_foreign: self.member("squad.not_foreign", |v| {
                let mut rows = self.rows.nations(v)?;
                rows.sort_unstable(); // looked up for every question about foreigners
                Ok(rows)
            }),
            signs_only: self.member("squad.clubs_sign_only", |v| self.signs_only(v)),
            citizenship: self.member("squad.naturalisation", |v| citizenship(v, &|list| self.rows.nations(list))),
            not_counted: self.member("squad.not_counted", |v| { known(v, &["non_eu"])?; self.sorted_nations(v.get("non_eu")) }),
            extra_slots: self.member("squad.extra_slots", |v| self.extra_slots(v)),
        }
    }

    /// Whether the limits on signings of a nation are off, for the ones without a number: null, the only change there is.
    fn signings_off(&self) -> Vec<Member<bool>> {
        if self.new() || SIGNINGS.iter().any(|name| find(self.library, name).is_some_and(|v| !v.is_null())) {
            return Vec::new();
        }
        self.own(&[SIGNING_LIMITS], |v| match v {
            Json::Null => Ok(true),
            v if Some(v) == find(self.library, SIGNING_LIMITS) => Ok(false),
            _ => Err("null is the only change the game takes".into()),
        })
    }

    fn rules(&self, id: u32, nation: u32, squads: Vec<Squad>, seasons: Vec<u8>) -> Rules {
        // of a nation of ours the game reads the days, their weekdays and the kind of year alone (`central_nation`); of the legends' the day
        // before it is chosen too
        let (dates, weekdays, years, flags) = if self.new() { (&DATES[..(3 + opt_legends::alone() as u32) as usize], &SEASON_WEEKDAYS[..2], &YEARS[..0], &FLAGS[..1]) } else { (&DATES[..], &SEASON_WEEKDAYS[..], &YEARS[..], &FLAGS[..]) };
        TAKEN.iter().for_each(|t| _ = self.member(t.1, |v| whole(v, 0, 9))); // the competitions take them (`central_store`)
        Rules {
            key: self.key,
            nation,
            setup_row: self.library.at("exe.setup_row").str().and_then(|s| u32::from_str_radix(s.trim_start_matches("0x"), 16).ok()),
            top_league: self.rows.comp(self.says().at("roles.top_league")).ok().flatten(),
            squads,
            seasons,
            windows: self.member("transfers.windows", |v| self.transfer_windows(v, least_windows(id))),
            loans: self.member("transfers.loans", |v| self.loans(v)),
            loan_end: self.member("transfers.loan_end", |v| self.loan_end(v)),
            loan_period: self.member("transfers.loan_period", period),
            free_transfer: self.member("transfers.free_transfer", yes),
            work_permit: self.member("transfers.work_permit", permit),
            contract_type_5: self.member("squad.contract_type_5_plays", yes),
            player_value: self.member("transfers.player_value", |v| whole(v, 10, 500)),
            signings: if self.new() { Vec::new() } else { self.own(&SIGNINGS, limit) },
            dates: dates.iter().map(|name| self.member(name, day_month)).collect(),
            weekdays: weekdays.iter().map(|name| self.member(name, weekday)).collect(),
            years: years.iter().map(|name| self.member(name, year)).collect(),
            flags: flags.iter().map(|name| self.member(name, yes)).chain(self.signings_off()).collect(),
        }
    }

    /// The changes of the player's file to the three blocks of `base`, the file it goes over, that no routine reads.
    fn unread(&self, base: &Json) -> Vec<String> {
        let seen = self.seen.borrow();
        let within = |path: &str, of: &str| path.strip_prefix(of).is_some_and(|rest| rest.is_empty() || rest.starts_with('.'));
        let unread = |path: &str| ["transfers", "squad", "season"].iter().any(|block| within(path, block)) && !seen.0.iter().any(|name| within(path, name) || within(name, path));
        let mut out: Vec<String> = changes(base, self.file).into_iter().filter(|path| unread(path)).collect();
        // a variant gives its seasons the squad block, and of it only what the squads read
        let old = base.get("variants").arr();
        for (k, v) in self.file.get("variants").arr().iter().enumerate().filter(|(_, v)| !old.contains(v)) {
            let squad = v.get("squad").members().iter().map(|(name, _)| format!("squad.{}", name)).filter(|path| unread(path) || path == "squad.contract_type_5_plays" || TAKEN.iter().any(|t| t.1 == path));
            let blocks = ["transfers", "season"].into_iter().filter(|block| v.has(block)).map(String::from);
            out.extend(squad.chain(blocks).map(|path| format!("variants.{}.{}", k, path)));
        }
        out
    }
}

/// A reason a player may not play: one the game has a text for.
fn code(v: &Json, name: &str, default: i64) -> Read<u8> {
    if v.has(name) { whole(v.get(name), 1, 11).map(|n| n as u8) } else { Ok(default as u8) }
}

fn late(v: &Json) -> Read<Option<Late>> {
    if v.is_null() {
        return Ok(None);
    }
    known(v, &["after_first_window_close", "code", "arrived_days_under", "arrived_code"])?;
    let window_code = if yes(v.get("after_first_window_close"))? { Some(code(v, "code", 5)?) } else { None };
    let days = if v.get("arrived_days_under").is_null() { 0 } else { whole(v.get("arrived_days_under"), 0, 365)? as u16 };
    Ok(Some(Late { window_code, days, days_code: code(v, "arrived_code", 2)? }))
}

fn period(v: &Json) -> Read<Period> {
    let mode = mode_of(v)?;
    known(v, &["mode", "months", "after", "under_age", "then", "young", "others_months"])?;
    let plain = |first, clamp| Ok(Period { first, clamp, months: None, young: None });
    let months = |name: &str| whole(v.get(name), 1, 36).map(|n| Some(n as u8));
    let young = |after| whole(v.get("under_age"), 0, 100).map(|age| Some((age as u8, after)));
    let only = |name: &str, value: &str| if v.has(name) && v.get(name).str() != Some(value) { Err(format!("{} can only be \"{}\"", name, value)) } else { Ok(()) };
    match mode {
        "season_end_month" => plain(None, false),
        "next_month_to_season_end" => plain(Some(1), false),
        "month_plus_3" => plain(Some(3), false),
        "month_plus_3_clamped" => plain(Some(3), true),
        "england" => {
            only("then", "next_month_to_season_end")?;
            Ok(Period { first: Some(1), clamp: false, months: months("months")?, young: young(Some(day_of_year(day_month(v.get("after"))?)))? })
        }
        "scotland" => {
            only("young", "season_end")?;
            Ok(Period { first: Some(1), clamp: false, months: months("others_months")?, young: young(None)? })
        }
        _ => Err(format!("unknown mode \"{}\"", mode)),
    }
}

fn permit(v: &Json) -> Read<Permit> {
    match v {
        Json::Null | Json::Bool(false) => Ok(Permit::Never),
        Json::Bool(true) => Ok(Permit::Always),
        v if v.str() == Some("db_region_uk_and_ireland") => Ok(Permit::UkAndIreland),
        v => Err(format!("{} is not true, false or \"db_region_uk_and_ireland\"", compact(v))),
    }
}

/// The file with what the variants `held` give the squad block, the later one in the list over the others.
fn in_season(doc: &Json, held: &[u32]) -> Json {
    let variants = doc.get("variants").arr();
    held.iter().fold(doc.clone(), |out, &k| overlay(&out, &object([("squad", variants[k as usize].get("squad").clone())])))
}

/// Reads the rules of a nation of the game's: its file in force beside the original library's.
fn read_nation(key: &'static str, file: &Json, library: &Json, rows: &dyn Rows) -> Option<(u32, Rules)> {
    // the library says whose rules they are: a file cannot give them to another nation
    let id = library.at("transfers.rules_id").int().filter(|id| (1..28).contains(id))? as u32;
    let nation = NATIONAL_TRANSFER_RULES.iter().find(|r| r.1 as u32 == id).map_or(0, |r| r.3);
    Some((id, read_rules(key, file, library, library, (id, nation), rows)))
}

/// Reads the rules of the nation of ours in place `id`, whose row is at `nation`: `like` is the original's file it starts from.
fn read_new_nation(key: &'static str, file: &Json, like: &Json, (id, nation): (u32, u32), rows: &dyn Rows) -> Rules {
    read_rules(key, file, &Json::Obj(Vec::new()), like, (id, nation), rows)
}

fn read_rules(key: &'static str, file: &Json, library: &Json, base: &Json, (id, nation): (u32, u32), rows: &dyn Rows) -> Rules {
    let seen = RefCell::default();
    let held = |doc: &Json, year: i32| -> Vec<u32> {
        let season = Season { year, ..Season::default() };
        doc.get("variants").arr().iter().enumerate().filter(|(_, v)| v.has("squad") && season.holds(v)).map(|(k, _)| k).map(|x| x as u32).collect()
    };
    let (mut squads, mut sets) = (Vec::new(), Vec::new());
    let seasons = SEASONS.map(|year| {
        let set = [held(file, year), held(library, year)];
        let at = sets.iter().position(|s| *s == set).unwrap_or_else(|| {
            let when = if sets.is_empty() { String::new() } else { format!(" from season {}", year) };
            squads.push(Reader { key, file: &in_season(file, &set[0]), library: &in_season(library, &set[1]), when, rows, seen: &seen }.squad());
            sets.push(set);
            sets.len() - 1
        });
        at as u8
    }).collect();
    let whole = Reader { key, file, library, when: String::new(), rows, seen: &seen };
    let rules = whole.rules(id, nation, squads, seasons);
    for member in whole.unread(base) {
        announce(format!("central: {} {}: the game does not read this change", key, member));
    }
    rules
}

// ---------- the table ----------

/// A competition with a file of the player's: its database row and both files.
struct Bench {
    row: u32,
    id: &'static str,
    now: Arc<Json>,
    was: Arc<Json>,
}

struct Table {
    /// The generation of the files and the database it was built over: its fixed keys are found after its tables are read, and a new
    /// career then leaves clubs out, so the others change rows.
    stamp: (u32, u32, i32, u32, i32, u32),
    /// The nations with a file of the player's, by rules id, the ones of ours last; every one under the check.
    rules: Vec<Option<Rules>>,
    benches: Vec<Bench>,
    /// Whether some nation's file changes who is a foreigner in it, for the question the game asks the most.
    foreigners: bool,
    /// The place in `rules` of each nation of the database, 0xff for one with none (`rules_of_nation`, asked for every player a club looks at).
    by_nation: Vec<u8>,
}

/// The row of a competition by its hub id, by its name in the game's own list of them (`CLUB_COMPETITION_KEYS`) or by its
/// names in the database.
unsafe fn row_of_comp(v: &Json) -> Read<Option<u32>> {
    let named = |name: &str| {
        let is = |text: u32| text != 0 && core::ffi::CStr::from_ptr(text as *const _).to_bytes().eq_ignore_ascii_case(name.as_bytes());
        let row = |key: u32| Some(read_u32(key as u32)).filter(|row| *row < read_i32(G_CLUB_COMP_COUNT).max(0) as u32);
        CLUB_COMPETITION_KEYS.iter().flat_map(|chain| chain.iter()).find(|(text, _)| is(*text as u32)).map(|(_, key)| row(*key))
    };
    let row = match (v.str(), v.get("db").str()) {
        (Some(id), _) => file(id).map(|_| central::row_of(id)),
        (_, Some(name)) => named(name).or_else(|| central_names::row(central_names::COMPETITIONS, &central_names::names_of(v)).map(Some)),
        _ => None,
    };
    row.ok_or_else(|| format!("{} is not a competition of the game", compact(v)))
}

/// The rules of the files in force, over the database in memory.
fn table() -> &'static Table {
    static TABLE: AtomicPtr<Table> = AtomicPtr::new(core::ptr::null_mut());
    static BUILD: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let stamp = unsafe { (generation(), read_usize(G_CLUB_COMP_TABLE), read_i32(G_CLUB_COMP_COUNT), read_u32(KEY_CLUB_COMP_RESERVE), read_i32(G_CLUB_COUNT), central_nation::generation()) };
    let current = || unsafe { TABLE.load(Acquire).as_ref() }.filter(|t| t.stamp == stamp);
    if let Some(t) = current() {
        return t;
    }
    let _one = BUILD.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(t) = current() {
        return t;
    }
    let ours = central_nation::ours();
    let mut rules: Vec<Option<Rules>> = (0..28 + ours.len()).map(|_| None).collect();
    let mut benches = Vec::new();
    let check = central_check::on();
    if check || any() {
        for (key, now) in nations().into_iter().filter(|(key, _)| check || edited(key)) {
            let read = match (original(key), ours.iter().position(|o| o.0 == key)) {
                (Some(was), _) => read_nation(key, &now, &was, &InTheGame),
                (None, Some(k)) => {
                    let like = central_store::like(&now).unwrap_or_else(|| Arc::new(Json::Obj(Vec::new())));
                    let nation: &'static u32 = Box::leak(Box::new(ours[k].1)); // stays, as the table it is of
                    Some((28 + k, read_new_nation(key, &now, &like, ((28 + k) as u32, nation as *const u32 as u32), &InTheGame))).map(|x| (x.0 as u32, x.1))
                }
                (None, None) => None, // not in the game: `central_nation` says why
            };
            if let Some((id, r)) = read {
                rules[id as usize] = Some(r);
            }
        }
        let row = |id| unsafe { central::row_of(id) };
        benches = comp_ids().into_iter().filter(|id| check || edited(id)).filter_map(|id| Some(Bench { row: row(id)?, id, now: file(id)?, was: original(id)? })).collect();
    }
    // ponytail: the table before stays in memory (some kilobytes per career or loaded save), a hook may be reading it
    let foreigners = rules.iter().flatten().any(|r| r.squads.iter().any(|s| s.not_foreign.changed));
    let mut by_nation = vec![u8::MAX; (unsafe { read_i32(G_NATION_COUNT) }.max(0) as u32) as usize];
    for (k, r) in rules.iter().enumerate().rev() {
        if let Some(at) = r.as_ref().and_then(|r| by_nation.get_mut((unsafe { read_u32(r.nation) } as u32) as usize)) {
            *at = k as u8;
        }
    }
    let table: &'static Table = Box::leak(Box::new(Table { stamp, rules, benches, foreigners, by_nation }));
    TABLE.store(table as *const Table as *mut Table, Release);
    table
}

/// The rules of a transfer rules object (its id at +9; the European ones have none).
unsafe fn rules_of(object: u32) -> Option<&'static Rules> {
    if object == 0 { None } else { table().rules.get(read_u8(object + 9) as u32 as usize)?.as_ref() }
}

/// Whether some nation's file changes who is a foreigner in it.
pub(super) fn foreigners_by_file() -> bool {
    table().foreigners
}

/// The rules of a nation's record (with an option that gives them to another nation, that one's).
pub(super) unsafe fn rules_of_nation(nation: u32) -> Option<&'static Rules> {
    if nation == 0 {
        return None;
    }
    let row = read_u32(nation);
    // asked for every player a club looks at: the options are asked once, and not for each nation of the list
    let given = option_on!("ni_to_austria") || option_on!("china_for_korea");
    let table = table();
    if !given {
        return table.rules.get(*table.by_nation.get(row as u32 as usize)? as u32 as usize)?.as_ref();
    }
    table.rules.iter().flatten().find(|r| read_u32(opt_start::nation(r.nation)) == row)
}

impl Rules {
    /// The squad block of the season `year`.
    fn squad(&self, year: u16) -> &Squad {
        let k = (year as i32).clamp(*SEASONS.start(), *SEASONS.end()) - SEASONS.start();
        &self.squads[self.seasons[k as u32 as usize] as u32 as usize]
    }

    /// `code` or what the member `name` of `list` puts over it.
    fn over<T: Copy + PartialEq + Debug>(&self, list: &[Member<T>], name: &str, code: T) -> T {
        list.iter().find(|m| m.name == name).map_or(code, |m| m.settle(self.key, |v| Some(*v), code))
    }
}

/// The windows as the rules object `rule` holds them.
fn window_rows(windows: &[[u8; 4]], rule: u8) -> Vec<[u8; 6]> {
    windows.iter().enumerate().map(|(k, w)| [rule, (k / 2) as u8, w[0], w[1], w[2], w[3]]).collect()
}

impl Squad {
    /// The limit `name` in a competition over the code's (`NO_LIMIT` none).
    fn limit(&self, key: &str, name: &str, comp: Option<u32>, reserve: bool, code: u8) -> u8 {
        self.limits.iter().find(|m| m.name == name).map_or(code, |m| m.settle(key, |v| v.of(comp, reserve), code))
    }
}

// ---------- the season ----------

/// The season of a nation's competitions (`key_nation_create_comps`, once the options moved it) by its file.
pub(super) unsafe fn season(spec: &KeyNationComps) -> KeyNationComps {
    let Some(n) = table().rules.iter().flatten().find(|n| n.setup_row == Some(spec.rows.0)) else { return *spec };
    let s = n.season_of(spec);
    let length = |s: &KeyNationComps| {
        let weeks = key_nation_weeks(s);
        let day = |b: SeasonBound| entry_year(b.2, &weeks) as u16 as i32 * 365 + day_of_year((b.0 as u8, b.1)) as i32;
        day(s.end) - day(s.start)
    };
    let (days, was) = (length(&s), length(spec));
    // the first season of Finland and of Norway ends a year later in the original too
    let fits = |days: i32| (28..=500).contains(&days);
    if (s.start, s.end) != (spec.start, spec.end) && !fits(days) && !(was > 500 && fits(days - 365)) {
        announce(format!("central: {} season left out: it would last {} days: the original's holds", n.key, days));
        return *spec;
    }
    s
}

impl Rules {
    fn season_of(&self, spec: &KeyNationComps) -> KeyNationComps {
        let bound = |name: &str, b: SeasonBound| -> SeasonBound {
            let (day, month) = self.over(&self.dates, name, (b.0 as u8, b.1));
            (day as u16, month, self.over(&self.years, &format!("{}_year", name), b.2), self.over(&self.weekdays, &format!("{}_weekday", name), b.3))
        };
        let (start, end) = (bound("season.start", spec.start), bound("season.end", spec.end));
        let (day, month) = self.over(&self.dates, "season.end_day", (spec.end_day.0 as u8, spec.end_day.1 as u8));
        let season_year = self.over(&self.years, "season.season_year", spec.season_year);
        KeyNationComps {
            start,
            end,
            end_day: (day as u32, month as u32),
            season_year,
            weeks: self.over(&self.flags, "season.start_moved_4_weeks", spec.weeks) || [start.2, end.2, season_year].contains(&EntryYear::StartPlus4Weeks),
            ..*spec
        }
    }

    fn row_of(&self, row: &KeyNationRow) -> KeyNationRow {
        let bound = |name: &str, d: KeyNationDate| {
            let (day, month) = self.over(&self.dates, name, (d.day as u8, d.month as u8));
            let weekday = self.over(&self.weekdays, &format!("{}_weekday", name), if d.weekday < 0 { 0xffff } else { d.weekday as u16 });
            KeyNationDate {
                day: day as u32,
                month: month as u32,
                next_year: self.over(&self.flags, &format!("{}_next_year", name), d.next_year),
                weekday: if weekday == 0xffff { -1 } else { weekday as i32 },
            }
        };
        KeyNationRow {
            season_end: row.season_end.map(|(d, m)| self.over(&self.dates, "season.unselected.end_day", (d as u8, m as u8))).map(|(d, m)| (d as u32, m as u32)),
            split_season: !self.over(&self.flags, "season.calendar_year", !row.split_season),
            start: bound("season.unselected.start", row.start),
            end: bound("season.unselected.end", row.end),
            ..*row
        }
    }
}

/// A nation's row of the key nation table (`key_nation_build_table`, before the options that move it) by its file: the
/// season of a nation without a league in the career, and whether a season of its is of one year or of two.
pub(super) fn key_nation_row(row: &KeyNationRow) -> KeyNationRow {
    table().rules.iter().flatten().find(|n| n.nation == row.nation).map_or(*row, |n| n.row_of(row))
}

// ---------- the windows and the squad ----------

/// The transfer windows of the rules `rule` by the nation's file (`set_transfer_windows`, once the options changed
/// them); None: the ones of the code hold.
pub(crate) fn transfer_windows(rule: u8, code: &[[u8; 6]]) -> Option<Vec<[u8; 6]>> {
    let n = table().rules.get(rule as u32 as usize)?.as_ref()?;
    let rows = n.windows.settle(n.key, |w| Some(window_rows(w, rule)), code.to_vec());
    (rows != code).then_some(rows)
}

/// A nation's rules object as its constructor left it (`setup_transfer_rules`): the windows of a nation the original
/// gives none, and whether a player on trial (a contract of type 5) may play.
pub(crate) unsafe fn rules_built(object: u32) {
    let Some(n) = rules_of(object) else { return };
    if read_u8(object + 8) == 0 && read_usize(object + 4) == 0 {
        if let Some(rows) = transfer_windows(read_u8(object + 9), &[]) {
            set_transfer_windows(object, (rows.len() / 2) as u8, &rows, 0xa8d514, 0); // transfer_manager.cpp
        }
    }
    let plays = object + transfer_rules::SKIP_CONTRACT_TYPE_5_INELIGIBILITY;
    let code = read_u32(plays) != 0;
    let hub = n.contract_type_5.settle(n.key, |v| Some(*v), code);
    if hub != code {
        write_u32(plays, hub as u32);
    }
}

/// The squad block of a nation in its season now: the one before until the day the seasons turn, as a club of it counts them
/// (`key_nation_get_club_season_year`).
pub(super) unsafe fn squad_of_nation(n: &'static Rules, nation: Nation) -> &'static Squad {
    if n.squads.len() == 1 {
        return &n.squads[0];
    }
    let (row, year) = (key_row(exe::key_nation_index_of_nation(nation) as u8 as i32), read_u16(G_CURRENT_DATE_YEAR));
    let end = read_u16(row + key_nation_record::SEASON_END_DAY);
    let before = (read_usize(row + key_nation_record::SPLIT_SEASON_FLAG) != 0 || end < 0x3c) && (read_i16(G_CURRENT_DATE) as i32) < end as i32;
    n.squad(year - before as u16)
}

/// The club's season for the squad block's variants (only looked up for a nation that has them).
pub(super) unsafe fn squad_of_club(n: &'static Rules, club: Club) -> &'static Squad {
    if n.squads.len() == 1 { &n.squads[0] } else { n.squad(exe::key_nation_get_club_season_year(club)) }
}

unsafe fn division_row(club: Club) -> Option<u32> {
    let division = club.division().addr();
    (division != 0).then(|| read_u32(division))
}

/// A limit of the clubs of a nation (`name`, a member of the squad block or of the signing limits), by the club's
/// division, over the code's; `NO_LIMIT` is a number no squad reaches.
pub(crate) unsafe fn club_limit(club: Club, name: &str, code: u8) -> u8 {
    let Some(n) = rules_of_nation(club.nation().addr()) else { return code };
    if name.starts_with("squad.") { squad_of_club(n, club).limit(n.key, name, division_row(club), false, code) } else { n.over(&n.signings, name, code) }
}

/// Whether the file of a rules object's nation takes off the limits its routines put on signings: the base rules hold,
/// and the stories of a window without restrictions.
pub(crate) unsafe fn signings_off(object: u32) -> bool {
    rules_of(object).is_some_and(Rules::signings_off)
}

impl Rules {
    fn signings_off(&self) -> bool {
        self.over(&self.flags, SIGNING_LIMITS, false) || !self.signings.is_empty() && self.signings.iter().all(|m| m.now == Some(NO_LIMIT))
    }
}

/// How many foreigners a club may hold (−1 no limit), over the code's: Turkey has another number for the clubs outside
/// its top league.
pub(crate) unsafe fn foreigners_limit(club: Club, code: i8) -> i8 {
    const OUTSIDE: &str = "squad.foreigners_outside_top";
    let outside = rules_of_nation(club.nation().addr()).is_some_and(|n| n.top_league != division_row(club) && n.squads[0].limits.iter().any(|m| m.name == OUTSIDE));
    club_limit(club, if outside { OUTSIDE } else { "squad.foreigners_squad" }, code as u8) as i8
}

/// Whether a nation lets a player leave for nothing at the end of his contract before the new FIFA rules
/// (`nation_allows_free_transfers`), over the code's.
pub(crate) unsafe fn free_transfer(nation: u32, code: bool) -> bool {
    rules_of_nation(nation).map_or(code, |n| n.free_transfer.settle(n.key, |v| Some(*v), code))
}

/// How much of the usual value the clubs of a nation put on a player by its file, over what the code does in France, Portugal and
/// South Korea; `None`: the code's.
pub(crate) unsafe fn player_value(nation: u32) -> Option<f64> {
    rules_of_nation(nation)?.player_value.over().map(|percent| *percent as f64 / 100.0)
}

/// Whether the clubs of a nation need a work permit for a player from outside the EU, over the code's: the original's
/// rule is the region of the nation in the database (`off`: an option asks for none).
pub(crate) unsafe fn permit_needed(nation: Nation, off: bool) -> bool {
    let region = nation.actual_region() == world_region::UK_AND_IRELAND;
    let Some(n) = rules_of_nation(nation.addr()) else { return region && !off };
    let by = |p: &Permit| match p {
        Permit::Never => false,
        Permit::UkAndIreland => region,
        Permit::Always => true,
    };
    n.work_permit.settle(n.key, |p| Some(by(p)), region && !off)
}

// ---------- a match ----------

/// The limits of the named players of a match (`fill_squad_restrictions`, once the nation's routine filled the 42 bytes
/// at `t`): from outside the EU, foreigners and over an age. The engine keeps only the first one there is.
pub(crate) unsafe fn match_limits(object: u32, fixture: u32, t: *mut u8) {
    let Some(n) = rules_of(object) else { return };
    let game = Fixture(fixture);
    let comp = game.comp_id() as u32;
    let reserve = comp == read_u32(KEY_CLUB_COMP_RESERVE);
    let premier_home = reserve && n.top_league.is_some() && division_row(game.home_club()) == n.top_league;
    n.squad(game.season_year()).restrict(n.key, comp, reserve, premier_home, core::slice::from_raw_parts_mut(t, 42));
}

impl Squad {
    /// Puts the limits of a match in the competition at row `comp` over the ones of the code in the table `t`.
    fn restrict(&self, key: &str, comp: u32, reserve: bool, premier_home: bool, t: &mut [u8]) {
        // the engine reads the first of each pair, else the second
        for (name, first, second) in [("squad.non_eu_named", 5, 3), ("squad.foreigners_named", 2, 0)] {
            let code = if t[first] != NO_LIMIT { t[first] } else { t[second] };
            let hub = self.limit(key, name, Some(comp), reserve, code);
            if hub != code {
                (t[first], t[second]) = (hub, NO_LIMIT);
            }
        }
        let code = (t[0x16], t[0x17]);
        (t[0x16], t[0x17]) = self.age.settle(key, |rule| Some(rule.as_ref().map_or((NO_LIMIT, NO_LIMIT), |r| r.of(comp, reserve, premier_home))), code);
    }
}

/// Why a player may not play a match (`get_ineligibility_code`, `code` the nation's routine's answer), over the code's:
/// tied to another club in the competition, else arrived too late, else the rules every nation has. Friendlies and
/// reserve matches keep the code's answer.
pub(crate) unsafe fn ineligibility(object: u32, player: u32, fixture: u32, code: u8) -> u8 {
    let Some(n) = rules_of(object) else { return code };
    let game = Fixture(fixture);
    let squad = n.squad(game.season_year());
    if !(squad.cup_tied.changed || squad.late.changed || central_check::on()) {
        return code;
    }
    let comp = game.competition().addr();
    if comp == 0 || read_u32(comp) == read_u32(KEY_CLUB_COMP_RESERVE) || exe::friendly_is_friendly_competition(read_usize(G_FRIENDLY), comp) != 0 {
        return code;
    }
    // the codes only a nation's own rule gives, by the one the original has
    let own = if matches!(code, 1 | 2 | 4 | 5) { code } else { 0 };
    let (tied, late) = if matches!(squad.late.was, Some(Some(_))) { (0, own) } else { (own, 0) };
    let tied = squad.cup_tied.settle(n.key, |rule| Some(rule.as_ref().map_or(0, |r| r.code_of(player, game))), tied);
    let answer = if tied != 0 { tied } else { squad.late.settle(n.key, |rule| Some(rule.as_ref().map_or(0, |r| r.code_of(object, Staff(player), game))), late) };
    if answer == own {
        code
    } else if answer != 0 {
        answer
    } else {
        base_ineligibility_code(object, player, fixture) as u8
    }
}

impl CupTied {
    unsafe fn code_of(&self, player: u32, game: Fixture) -> u8 {
        let comp = game.competition().addr();
        if self.every == self.competitions.contains(&read_u32(comp)) {
            return 0;
        }
        let object = League(read_usize(read_usize(G_COMP_OBJECT_TABLE) + read_u32(comp) as u32 * 4));
        if object.is_null() || object.comp_stats() == 0 {
            return 0;
        }
        let entry = cup_tied_entry(player, game.addr(), &[comp]);
        let in_time = |rounds: u8| (game.round_number() as i32) < read_u8(entry + comp_stats_player::NEW_MARK) as i8 as i32 + rounds as i32;
        if entry != 0 && self.rounds.is_none_or(in_time) { self.code } else { 0 }
    }
}

impl Late {
    unsafe fn code_of(&self, object: u32, player: Staff, game: Fixture) -> u8 {
        let joined = player.addr() + staff::DATE_JOINED_CLUB;
        let mut date = [0u16; 4];
        if let Some(code) = self.window_code.filter(|_| read_u8(object + 8) as i8 > 0) {
            let close = exe::transfer_window_get_date(read_usize(object + 4) + 6, date.as_mut_ptr() as u32, game.season_year() as u32);
            if window_date_before(read_i16(close), read_u16(close + cm_date::YEAR), joined) {
                return code;
            }
        }
        if self.days > 0 && read_i32(player.addr()) < read_i32(G_STAFF_COUNT) && exe::contract_manager_get_loan_contract(read_usize(G_CONTRACT_MANAGER), player) == 0 {
            let ready = exe::date_add_days(joined, date.as_mut_ptr() as u32, self.days as u32);
            if window_date_before(read_i16(G_CURRENT_DATE), read_u16(G_CURRENT_DATE_YEAR), ready) {
                return self.days_code;
            }
        }
        0
    }
}

/// The bench of a competition's file over the one its object `comp` just wrote on the fixture (the low byte of
/// `fixture::SQUAD_RULES`: substitutes named, then substitutions allowed).
pub(crate) unsafe fn bench(comp: League, fixture: Fixture) {
    let record = comp.competition().addr();
    if record == 0 {
        return;
    }
    let row = read_u32(record);
    let Some(b) = table().benches.iter().find(|b| b.row == row) else { return };
    let (season, rules) = (central::season(comp, &b.was), fixture.squad_rules());
    let at = fixture.stage_index() as i8 as i32;
    let stage = super::central_play::Play::at(comp.addr()).and_then(|play| play.season.number(at)).unwrap_or(at); // by its number in the file
    let places = |name: &str, shift: u16| (b.places(name, fixture.round_name(), stage, &season, (rules >> shift & 0xf) as u8) as u16) << shift;
    fixture.set_squad_rules(rules & 0xff00 | places("subs", 4) | places("bench", 0));
}

/// What a competition's file says of the `name` (`bench`, `subs`) of a match in the season: of the final (a round of the
/// name `round`), of the stage `stage` (−1 the competition's own), else of every match; None leaves it to the code.
fn bench_of<'f>(file: &'f Json, name: &str, round: i16, stage: i32, season: &Season) -> Option<&'f Json> {
    let said = |v: Option<&'f Json>| v.filter(|v| !v.is_null() && v.str() != Some("parent"));
    // the final's replay and legs follow its code
    let last = if round - round % 10 == round_name::FINAL { said(value(file, &format!("rules.final_{}", name), season)) } else { None };
    let own = || said(stage_value(file, stage_at(file, stage, round == 0)?.0, name, season));
    last.or_else(own).or_else(|| said(value(file, &format!("rules.{}", name), season)))
}

impl Bench {
    /// The `name` of a match over the code's.
    fn places(&self, name: &str, round: i16, stage: i32, season: &Season, code: u8) -> u8 {
        let [now, was] = [&self.now, &self.was].map(|file| bench_of(file, name, round, stage, season));
        if central_check::on() {
            if let Some(library) = was.and_then(Json::int).filter(|n| *n != code as i64) {
                announce(format!("central check: {} round {} stage {}: {} is {} in the library, {} in the game", self.id, round, stage, name, library, code));
            }
        }
        let Some(new) = now.filter(|_| now != was) else { return code };
        let Ok(n) = whole(new, 0, 9) else {
            announce(format!("central: {}: rules.{} {} has no place in the game: the code's holds", self.id, name, compact(new)));
            return code;
        };
        if n != code as i64 {
            announce(format!("central: {}: {} {} over the {} of the code", self.id, name, n, code));
        }
        n as u8
    }
}

// ---------- loans ----------

/// Why a loan is refused, with the number the text says.
#[derive(Clone, Copy)]
enum Refusal {
    SameDivision,
    PerSeason(u8),
    AtOnce(u8),
    SerieC(u8),
    AfterMatches(u8),
    Window,
    AiDays,
}

/// The byte of a club's row of the season's table (16 bytes; the original uses the first two, in five nations) that
/// counts its loans of the season under an edited file, in any nation.
const LOANS_OF_THE_SEASON: u32 = 2;

/// Whether one of the `windows` of the rules (from 0; none: any) is open on `date`.
unsafe fn window_open(object: u32, date: u32, windows: &[u8]) -> bool {
    let count = read_u8(object + 8);
    windows.is_empty() && exe::transfer_rules_find_open_window(object, date, 0) != 0
        || windows.iter().any(|&w| w < count && exe::transfer_window_contains_date(object, date, read_usize(object + 4) + w as u32 * 12) != 0)
}

/// The club of the player's contract, without storing the lookup as the game's routines do.
unsafe fn owner_of(player: u32) -> Club {
    let c = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), player));
    if c.is_null() || (c.club() as i32) < 0 { Club(0) } else { Club(england_rules_club_of_contract(c)) }
}

/// How many players of other clubs the club has on loan.
unsafe fn others_on_loan(club: Club) -> u8 {
    let on_loan = |p: u32| p != 0 && read_i32(p) < read_i32(G_STAFF_COUNT) && exe::contract_manager_get_loan_contract(read_usize(G_CONTRACT_MANAGER), p) != 0;
    (0..50).map(|k| club.squad(k)).filter(|&p| on_loan(p) && owner_of(p) != club).count() as u8
}

/// What the options of the game make of the loan rule of a nation, in its own routine: loans inside the same division,
/// the loans of a season and the players of other clubs on loan at the same time.
#[derive(Default)]
struct LoanOptions {
    same_division: bool,
    per_season: Option<u8>,
    at_once: Option<u8>,
}

fn loan_options(nation: u32) -> LoanOptions {
    let pack = opt_packs::pack_on;
    match nation {
        KEY_NATION_ENGLAND => LoanOptions {
            same_division: option_on!("loans_same_division"),
            per_season: option_on!("loans_increase").then_some(9),
            at_once: (opt_season::loans_more() || pack(opt_packs::S1)).then_some(8),
        },
        KEY_NATION_SCOTLAND => LoanOptions { same_division: option_on!("loans_same_division"), ..LoanOptions::default() },
        KEY_NATION_REPUBLIC_OF_IRELAND => LoanOptions { same_division: pack(opt_packs::S1), per_season: (option_on!("loans_increase") || pack(opt_packs::S4)).then_some(9), at_once: None },
        _ => LoanOptions::default(),
    }
}

/// The part of a loan rule the options change.
#[derive(PartialEq, Debug)]
struct LoanLimits {
    same_division: bool,
    per_season: Option<u8>,
    at_once: Option<u8>,
}

impl Loans {
    /// The limits of a club of a division: the file's where it is not the original's (`was`), else an option's, else the
    /// original's.
    fn limits(&self, was: &Loans, options: LoanOptions, division: Option<u32>) -> LoanLimits {
        let allowed = |l: &Loans| l.same_division.as_ref().and_then(|d| d.of(division, false)) != Some(false);
        let number = |of: fn(&Loans) -> Option<u8>, option: Option<u8>| if of(self) != of(was) { of(self) } else { option.or(of(was)) };
        LoanLimits {
            same_division: if allowed(self) != allowed(was) { allowed(self) } else { allowed(was) || options.same_division },
            per_season: number(|l| l.per_season, options.per_season),
            at_once: number(|l| l.max_other_on_loan, options.at_once),
        }
    }

    /// Why `club` may not take `player` of `owner` on loan now; `season` is how many it took this season.
    unsafe fn refusal(&self, limits: LoanLimits, object: u32, club: Club, owner: Club, player: u32, season: u8) -> Option<Refusal> {
        let same_division = !owner.is_null() && club.division() == owner.division();
        if same_division && !limits.same_division {
            return Some(Refusal::SameDivision);
        }
        if let Some(most) = limits.per_season.filter(|&most| season >= most) {
            return Some(Refusal::PerSeason(most));
        }
        if let Some(most) = limits.at_once.filter(|&most| others_on_loan(club) > most) {
            return Some(Refusal::AtOnce(most));
        }
        let serie_c = [KEY_CLUB_COMP_ITALIAN_SERIE_C1_A, KEY_CLUB_COMP_ITALIAN_SERIE_C1_B, KEY_CLUB_COMP_ITALIAN_SERIE_C2_A, KEY_CLUB_COMP_ITALIAN_SERIE_C2_B, KEY_CLUB_COMP_ITALIAN_SERIE_C2_C];
        if let Some(most) = self.serie_c_max_on_loan.filter(|&most| serie_c.iter().any(|&k| division_row(club) == Some(read_u32(k))) && others_on_loan(club) >= most) {
            return Some(Refusal::SerieC(most));
        }
        // the league matches of the player this season, as Spain's routine asks for them
        let matches = || exe::playerstats_get_stat(read_usize(G_PLAYER_STATS), Staff(player).player(), 2, 1, 6.5);
        if let Some(most) = self.after_matches.filter(|&most| same_division && matches() > most as f64) {
            return Some(Refusal::AfterMatches(most));
        }
        if self.windows.as_ref().is_some_and(|w| !window_open(object, G_CURRENT_DATE, w)) {
            return Some(Refusal::Window);
        }
        let day = read_i16(G_CURRENT_DATE);
        if self.ai_days.is_some_and(|(from, to)| day < from || day > to) && !club.is_null() && exe::human_manager_is_human_club(club, 1, 1, 0, 0) == 0 {
            return Some(Refusal::AiDays);
        }
        None
    }

    /// Refuses a loan as the original's routines do: the text (when there is where to write it), the reason and 0.
    unsafe fn refuse(&self, why: Refusal, object: u32, club: Club, msg: u32, reason: *mut u16) -> u32 {
        let text: unsafe extern "C" fn(u32, u32, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF as usize);
        let nation = read_usize(object + transfer_rules::NATION_ID);
        let (format, code) = match why {
            Refusal::Window => return refuse_outside_window(object, msg, reason),
            Refusal::AiDays => return 0, // no text and no reason, as in Finland
            Refusal::SameDivision => {
                // by division: "between clubs in the <competition>", else "in the same division in <nation>"
                let by_division = self.same_division.as_ref().is_some_and(|d| !d.listed.is_empty()) && !club.division().is_null();
                let (format, record) = if by_division { (0x9c4590, club.division().addr()) } else { (0x9ea168, nation) };
                return refuse_loan(msg, reason, format, record, 0x1d);
            }
            Refusal::AfterMatches(n) => return refuse_loan(msg, reason, number_text(0xa82b00, "5 league games", n), nation, 0x1f),
            Refusal::PerSeason(n) => (number_text(0x9c4534, "five players", n), 0x1e),
            Refusal::AtOnce(n) => (number_text(0x9c44d4, "two players", n.saturating_add(1)), 0x26),
            Refusal::SerieC(n) => (number_text(0x9ea9dc, "four players", n), 0x25),
        };
        if msg != 0 {
            let g = club.short_gender_name() as i8 as i32;
            text(msg, format, g, g, club.addr() + club::SHORT_NAME);
        }
        if !reason.is_null() {
            *reason = code;
        }
        0
    }
}

/// Whether `club` may take the player on loan by its nation's rules (their `CAN_LOAN_PLAYER`): the nation's own routine,
/// or the rule of a player's file in its place.
pub(crate) unsafe fn can_loan_player(object: u32, club: u32, player: u32, msg: u32, reason: *mut u16) -> u32 {
    let national = || rules_vfunc_20(object)(object, club, player, msg, reason as u32 as u32);
    let Some(n) = rules_of(object) else { return national() };
    let was = n.loans.was.as_ref().unwrap_or(&NO_LOAN_RULE);
    let (club, owner) = (Club(club), owner_of(player));
    if owner.is_null() {
        return national(); // a player without a club is no loan: each nation answers in its own way
    }
    let refusal = |loans: &Loans, byte: u32| loans.refusal(loans.limits(was, loan_options(n.nation), division_row(club)), object, club, owner, player, read_u8(season_loans_entry(club) + byte));
    if let Some(loans) = n.loans.over() {
        return refusal(loans, LOANS_OF_THE_SEASON).map_or(1, |why| loans.refuse(why, object, club, msg, reason));
    }
    let code = national();
    if central_check::on() {
        n.loans.settle(n.key, |library| Some(refusal(library, 0).is_none()), code != 0);
    }
    code
}

/// The loan rule of a player's file that limits the loans of a season.
unsafe fn counted_loans(object: u32) -> Option<&'static Loans> {
    rules_of(object)?.loans.over().filter(|l| l.per_season.is_some())
}

/// A move was made (the nation's `RECORD_TRANSFER` or `RECORD_LOAN`, `object` the rules of the buying club's nation): a
/// loan counts for a file that limits them by season. The log has the 1st, the 2nd, the 4th, the 8th... of the nations of
/// ours.
pub(crate) unsafe fn loan_recorded(object: u32, offer: Offer) {
    central_people::signed(offer);
    static MOVES: AtomicU32 = AtomicU32::new(0);
    if let Some(n) = rules_of(object).filter(|_| read_u8(object + 9) >= 28) {
        let k = MOVES.fetch_add(1, Relaxed) + 1;
        if k.is_power_of_two() {
            linha(&format!("central: {}: move {}: player {} {} on {}/{:02}, the window {}", n.key, k, offer.target_staff_id(), if offer.offer_type() == 0 { "bought" } else { "on loan" },
                exe::date_get_day_of_month(G_CURRENT_DATE) as u8, exe::date_get_month(G_CURRENT_DATE) + 1, if window_open(object, G_CURRENT_DATE, &[]) { "open" } else { "closed" }));
        }
    }
    if offer.offer_type() != 0 && counted_loans(object).is_some() {
        let count = season_loans_entry(club_at(offer.buyer_club_id() as i32)) + LOANS_OF_THE_SEASON;
        write_u8(count, read_u8(count).saturating_add(1));
    }
}

/// The daily pass of a nation's rules: on the day a player's file says, its clubs' loans of the season go back to 0.
pub(crate) unsafe fn daily_update(object: u32, today: u32) {
    if counted_loans(object).is_some_and(|l| l.season_reset == read_i16(today)) {
        for club in (0..read_i32(G_CLUB_COUNT) as i32).map(|k| club_at(k)) {
            if club.nation().addr() == read_usize(object + transfer_rules::NATION_ID) {
                write_u8(season_loans_entry(club) + LOANS_OF_THE_SEASON, 0);
            }
        }
    }
}

/// Whether the AI's clubs of a nation make no loan offer in the month `month` (from 0), over the code's.
pub(crate) unsafe fn ai_month_closed(nation: u32, month: u8, code: bool) -> bool {
    let closed = |l: &Loans| l.ai_months.is_some_and(|(from, to)| !(from..=to).contains(&(month + 1)));
    rules_of_nation(nation).map_or(code, |n| n.loans.settle(n.key, |l| Some(closed(l)), code))
}

/// Whether a loan may end on `date` (0: today) by the rules of the nation of the player's own club (their
/// `CAN_END_LOAN`): the nation's own routine, or the rule of a player's file in its place. `flag`: the day a loan is
/// agreed to end, not an early end.
pub(crate) unsafe fn can_end_loan(object: u32, club: u32, player: u32, msg: u32, date: u32, flag: u32) -> u32 {
    let national = || rules_vfunc_24(object)(object, club, player, msg as u32, date, flag);
    let Some(n) = rules_of(object) else { return national() };
    let day = if date == 0 { G_CURRENT_DATE } else { date };
    let Some(rule) = n.loan_end.over() else {
        let code = national();
        if central_check::on() {
            n.loan_end.settle(n.key, |rule| Some(rule.allows(n, object, player, day, flag)), code != 0);
        }
        return code;
    };
    if rule.allows(n, object, player, day, flag) {
        return 1;
    }
    if msg != 0 {
        let text: unsafe extern "C" fn(u32, u32, ...) -> i32 = core::mem::transmute(FN_LANGLIB_SPRINTF as usize);
        let sent_back = Staff(player).club_job().addr() == club;
        match rule {
            LoanEnd::NotBetween(_, to) => {
                text(msg, text_with(if sent_back { 0x9cc1a4 } else { 0x9cc170 }, "15th November", &long_date(*to)));
            }
            LoanEnd::NotBeforeEnd => {
                let mut adjective = [0u8; 100];
                exe::nation_get_nationality_adjective(read_usize(object + transfer_rules::NATION_ID), adjective.as_mut_ptr() as u32, 100, 2);
                text(msg, if sent_back { 0x9cd5cc } else { 0x9cd574 }, 100, 100, adjective.as_ptr());
            }
            _ => loan_end_refusal_text(n.nation, club, player, msg),
        }
    }
    0
}

impl LoanEnd {
    unsafe fn allows(&self, n: &Rules, object: u32, player: u32, date: u32, flag: u32) -> bool {
        match self {
            LoanEnd::AnyTime => true,
            LoanEnd::InWindow { june, windows } => *june && flag != 0 && exe::date_get_month(date) == 5 || window_open(object, date, windows),
            LoanEnd::NotBetween(from, to) => !between((exe::date_get_month(date), exe::date_get_day_of_month(date) as u8), (from.1, from.0), (to.1, to.0)),
            LoanEnd::NotBeforeEnd => {
                // the original's other half: a player whose club is in another nation
                let nation = Club(Staff(player).club_job().addr());
                flag != 0 || !nation.is_null() && !nation.nation().is_null() && read_u32(nation.nation().addr()) != read_u32(n.nation)
            }
        }
    }
}

/// Whether the date (month, day) is after `from` and before `to`, over the year's end when `to` comes first.
fn between(date: (u8, u8), from: (u8, u8), to: (u8, u8)) -> bool {
    if from <= to { date > from && date < to } else { date > from || date < to }
}

impl Period {
    /// (first month, its year, last month, its year), months from 0: `today` is the day of the year, the month and the
    /// year, `season_end` the month the borrowing club's season ends.
    fn span(&self, today: (i16, i32, i32), season_end: i32, age: i32) -> (i32, i32, i32, i32) {
        let (day, month, year) = today;
        let young = self.young.is_some_and(|(under, after)| age < under as i32 && after.is_none_or(|a| day > a));
        let start = month + self.first.unwrap_or(1) as i32;
        let (first, first_year) = (start % 12, year + start / 12);
        if let Some(months) = self.months.filter(|_| !young) {
            let end = start + months as i32;
            return (first, first_year, end % 12, year + end / 12);
        }
        let end_year = if first < season_end { first_year } else { year + 1 };
        if self.first.is_none() || self.clamp && (first_year, first) > (end_year, season_end) {
            return (season_end, end_year, season_end, end_year);
        }
        (first, first_year, season_end, end_year)
    }
}

/// The months between which a loan ends (the nation's `GET_LOAN_PERIOD`, `object` the rules of the borrowing club's
/// nation): the nation's own routine, or the rule of a player's file in its place.
pub(crate) unsafe fn loan_period(object: u32, club: u32, seller: u32, start_month: *mut i8, start_year: *mut u16, month: *mut i8, year: *mut u16, player: u32) {
    let national = || {
        let f: unsafe extern "thiscall" fn(u32, u32, u32, *mut i8, *mut u16, *mut i8, *mut u16, u32) = core::mem::transmute((read_usize(read_usize(object) + transfer_rules_vtable::GET_LOAN_PERIOD)) as usize);
        f(object, club, seller, start_month, start_year, month, year, player)
    };
    let Some(n) = rules_of(object) else { return national() };
    let span = |rule: &Period| {
        let today = (read_i16(G_CURRENT_DATE), exe::date_get_month(G_CURRENT_DATE) as i32, read_u16(G_CURRENT_DATE_YEAR) as i32);
        rule.span(today, exe::contract_manager_season_end_month(read_usize(G_CONTRACT_MANAGER), club) as i8 as i32, Staff(player).age() as u8 as i8 as i32)
    };
    let Some(rule) = n.loan_period.over() else {
        national();
        if central_check::on() {
            n.loan_period.settle(n.key, |rule| Some(span(rule)), (*start_month as i32, *start_year as i32, *month as i32, *year as i32));
        }
        return;
    };
    let hub = span(rule);
    (*start_month, *start_year, *month, *year) = (hub.0 as i8, hub.1 as u16, hub.2 as i8, hub.3 as u16);
}

// ---------- the texts ----------

/// The game's text at `addr` with `to` in the place of `from` (its first place), kept for the run.
unsafe fn text_with(addr: u32, from: &str, to: &str) -> u32 {
    static MADE: std::sync::Mutex<Vec<(u32, String, &'static [u8])>> = std::sync::Mutex::new(Vec::new());
    if from == to {
        return addr;
    }
    let mut made = MADE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(m) = made.iter().find(|m| m.0 == addr && m.1 == to) {
        return m.2.as_ptr() as u32;
    }
    let mut text = replaced(&c_string_bytes(addr), from, to);
    text.push(0);
    made.push((addr, to.into(), text.leak()));
    made[made.len() - 1].2.as_ptr() as u32
}

fn replaced(text: &[u8], from: &str, to: &str) -> Vec<u8> {
    match text.windows(from.len()).position(|w| w == from.as_bytes()) {
        Some(at) => [&text[..at], to.as_bytes(), &text[at + from.len()..]].concat(),
        None => text.to_vec(),
    }
}

/// The text at `addr` with another number in its `phrase`.
unsafe fn number_text(addr: u32, phrase: &str, n: u8) -> u32 {
    text_with(addr, phrase, &phrase_with(phrase, n))
}

/// A phrase that counts ("five players", "1 player") with another number, in words or in figures as it was.
fn phrase_with(phrase: &str, n: u8) -> String {
    let (old, noun) = phrase.split_once(' ').unwrap_or((phrase, ""));
    let number = if old.parse::<u8>().is_ok() { n.to_string() } else { number_word(n) };
    format!("{} {}{}", number, noun.trim_end_matches('s'), if n == 1 { "" } else { "s" })
}

/// A number as the game's texts write it: in words up to ten.
fn number_word(n: u8) -> String {
    match ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"].get((n as u32).wrapping_sub(1) as usize) {
        Some(word) => word.to_string(),
        None => n.to_string(),
    }
}

/// "15th November".
fn long_date((day, month): (u8, u8)) -> String {
    let suffix = match day {
        1 | 21 | 31 => "st",
        2 | 22 => "nd",
        3 | 23 => "rd",
        _ => "th",
    };
    let months = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    format!("{}{} {}", day, suffix, months[month as u32 as usize])
}

/// The text of a cancelled loan (`write_loan_cancelled_news_text`, `addr` the one for the reason `reason`) with the
/// number of a player's file: `club` is the borrowing club.
pub(crate) unsafe fn loan_news_text(club: Club, reason: u8, addr: u32) -> u32 {
    let Some((loans, was)) = rules_of_nation(club.nation().addr()).and_then(|n| Some((n.loans.over()?, n.loans.was.as_ref().unwrap_or(&NO_LOAN_RULE)))) else { return addr };
    let other = |of: fn(&Loans) -> Option<u8>| of(loans).filter(|n| Some(*n) != of(was));
    match reason {
        0x1e => other(|l| l.per_season).map(|n| number_text(0xa9ca18, "five players", n)),
        0x26 => other(|l| l.max_other_on_loan).map(|n| number_text(0xa9cae0, "two players", n.saturating_add(1))),
        0x25 => other(|l| l.serie_c_max_on_loan).map(|n| number_text(0xa9c958, "four players", n)),
        0x1f => other(|l| l.after_matches).map(|n| number_text(0xa9c7c8, "5 games", n)),
        _ => None,
    }.unwrap_or(addr)
}

/// The text of a refused signing (`addr`: on the confirmation screen or in the news of a collapsed transfer) with the
/// number of an edited file: `club` is the one that may not sign.
pub(crate) unsafe fn signing_text(club: Club, addr: u32) -> u32 {
    let (name, code, phrase) = match addr {
        0xa9fd7c | 0xa9ac44 | 0xa9ab68 => (SIGNINGS[0], 2, "2 players"),
        0xa9fb3c => (SIGNINGS[1], 1, "1 player"),
        0xa9a3d4 => (SIGNINGS[1], 1, "one player"),
        0xa9fb94 => (SIGNINGS[2], 1, "1 player"),
        0xa9a4d0 => (SIGNINGS[2], 1, "one player"),
        0xa9fae0 => ("squad.foreigners_signing", 5, "five foreign players"),
        0xa9a2e4 | 0xa9a220 => ("squad.foreigners_signing", 5, "five foreigners"),
        _ => return addr,
    };
    number_text(addr, phrase, club_limit(club, name, code))
}

/// The story of the day Argentina's or France's restricted window opens (`addr`) with the numbers of an edited file;
/// without a limit, the story of a window without restrictions (0x98a148).
pub(crate) unsafe fn window_story_text(object: u32, addr: u32) -> u32 {
    let number = |k: u32, code: u8| rules_of(object).map_or(code, |n| n.over(&n.signings, SIGNINGS[k as usize], code));
    let (signings, purchases, free) = (number(0, 2), number(1, 1), number(2, 1));
    if [signings, purchases, free].contains(&NO_LIMIT) {
        return 0x98a148;
    }
    let text = number_text(number_text(addr, "two players", signings), "one player", purchases);
    if (purchases, free) == (1, 1) { text } else { text_with(text, "sign another", &format!("sign {}", number_word(free))) }
}

/// The rules objects of the nations of ours, in the order of their rows, and how many there are. They are the transfer
/// manager's, which there is one of: made with it and freed with it. The last place stays empty.
static OWN_RULES: [AtomicU32; (KEY_ROWS_MAX - central_nation::ORIGINAL_ROWS + 1) as usize] = [const { AtomicU32::new(0) }; (KEY_ROWS_MAX - central_nation::ORIGINAL_ROWS + 1) as usize];
static OWN_COUNT: AtomicU32 = AtomicU32::new(0);

/// How many places of transfer rules there are: the game's 28, then the ones of the nations of ours.
pub(crate) fn rule_slots() -> u32 {
    28 + OWN_COUNT.load(Relaxed)
}

/// Where the transfer manager keeps the rules of place `k`: its own table, then a list of ours.
pub(crate) fn rules_slot(manager: u32, k: u32) -> u32 {
    match k.checked_sub(28) {
        Some(k) => OWN_RULES[k.min((OWN_RULES.len() - 1) as u32) as usize].as_ptr() as u32,
        None => manager + transfer_manager_fields::TRANSFER_RULES + 4 * k,
    }
}

/// Makes the rules of the nations of ours, before the windows of all of them are gathered: the game's general class, which
/// limits a club to 50 foreigners and lets every loan be made, with what the nation's file says over it.
pub(crate) unsafe fn own_rules(_manager: u32) {
    OWN_COUNT.store(0, Relaxed);
    for (k, (key, row)) in central_nation::ours().into_iter().enumerate() {
        let object = exe::crt_operator_new(TRANSFER_RULES_OBJECT_SIZE);
        if object == 0 {
            return;
        }
        exe::new_transfer_rules(object, 28 + k as u32, row, u32::MAX, 1, 0);
        write_u8(object + 8, 0); // the class leaves the number of windows to each nation's own
        rules_built(object);
        OWN_RULES[k].store(object, Relaxed);
        OWN_COUNT.store((k + 1) as u32, Relaxed);
        announce(format!("central: {} has the transfer rules of place {}, with {} windows", key, 28 + k, read_u8(object + 8)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cm0102_central::library::LIBRARY;

    fn library(key: &str) -> Json {
        Json::parse(LIBRARY.iter().find(|(k, _)| *k == key).unwrap().1).unwrap()
    }

    fn nation_keys() -> impl Iterator<Item = &'static str> {
        LIBRARY.iter().map(|(k, _)| *k).filter(|k| k.starts_with("nation:"))
    }

    /// Rows without a game: of a competition or a nation, the place of its file in the library; of a name of the database, the sum
    /// of its letters from 10,000 up.
    struct InTheLibrary;

    fn by_name(v: &Json) -> u32 {
        10_000 + v.str().or(v.get("db").str()).or(v.get("name").str()).unwrap_or_default().bytes().map(u32::from).sum::<u32>()
    }

    impl Rows for InTheLibrary {
        fn comp(&self, v: &Json) -> Read<Option<u32>> {
            match v.str() {
                Some(id) => LIBRARY.iter().position(|(k, _)| *k == id).map(|k| Some(k as u32)).ok_or(format!("no competition file \"{}\"", id)),
                None => v.get("db").str().map(|_| Some(by_name(v))).ok_or("not a competition".into()),
            }
        }

        fn nations(&self, list: &Json) -> Read<Vec<u32>> {
            let one = |v: &Json| match v.str().filter(|word| cm0102_central::pack::valid_id(word)) {
                Some(id) => LIBRARY.iter().position(|(k, _)| k.strip_prefix("nation:") == Some(id)).map(|k| k as u32).ok_or_else(|| format!("\"{}\" is neither a nation nor a group of them", id)),
                None => Ok(by_name(v)),
            };
            cm0102_central::nations::said(list, &library("world")).iter().filter_map(|s| match s {
                cm0102_central::nations::Said::Nation(v) => Some(one(v)),
                _ => None,
            }).collect()
        }

        fn club(&self, v: &Json) -> Option<u32> {
            Some(by_name(v))
        }
    }

    fn library_row(key: &str) -> u32 {
        LIBRARY.iter().position(|(k, _)| *k == key).unwrap() as u32
    }

    fn comp(id: &str) -> u32 {
        InTheLibrary.comp(&Json::from(id)).unwrap().unwrap()
    }

    fn json(text: &str) -> Json {
        Json::parse(text).unwrap()
    }

    fn read(key: &'static str, file: &Json) -> (u32, Rules) {
        read_nation(key, file, &library(key), &InTheLibrary).unwrap()
    }

    /// The rules of a nation's file with the values at `paths` in the original's place.
    fn with(key: &'static str, values: &[(&str, &str)]) -> Rules {
        let mut file = library(key);
        for (path, value) in values {
            assert!(file.set(path, json(value)), "{} {}", key, path);
        }
        read(key, &file).1
    }

    /// What a nation's file changes and no routine reads.
    fn unread(key: &'static str, file: &Json) -> Vec<String> {
        let (library, seen) = (library(key), RefCell::default());
        let r = Reader { key, file, library: &library, when: String::new(), rows: &InTheLibrary, seen: &seen };
        r.rules(1, 0, vec![r.squad()], vec![0]);
        r.unread(&library)
    }

    /// The original rules of a nation as if every one were the player's: what the file gives, not what it changes.
    fn hub(key: &'static str) -> Rules {
        fn given<T>(m: &mut Member<T>) {
            (m.was, m.changed) = (None, true);
        }
        let mut r = read(key, &library(key)).1;
        r.dates.iter_mut().for_each(given);
        r.weekdays.iter_mut().for_each(given);
        r.years.iter_mut().for_each(given);
        r.flags.iter_mut().for_each(given);
        for s in &mut r.squads {
            s.limits.iter_mut().for_each(given);
            given(&mut s.age);
        }
        r
    }

    /// Every member of the rules: its name, whether it has a value, whether the player's file changes it.
    fn members(r: &Rules) -> Vec<(&'static str, bool, bool)> {
        fn all<'a, T: 'a>(list: impl IntoIterator<Item = &'a Member<T>>) -> Vec<(&'static str, bool, bool)> {
            list.into_iter().map(|m| (m.name, m.now.is_some(), m.changed)).collect()
        }
        let mut out = [all([&r.windows]), all([&r.loans]), all([&r.loan_end]), all([&r.loan_period]), all([&r.free_transfer, &r.contract_type_5]), all([&r.work_permit]),
            all(&r.signings), all(&r.dates), all(&r.weekdays), all(&r.years), all(&r.flags)].concat();
        for s in &r.squads {
            out.extend([all(&s.limits), all([&s.age]), all([&s.cup_tied]), all([&s.late]), all([&s.not_foreign]), all([&s.signs_only]), all([&s.citizenship]), all([&s.not_counted]), all([&s.extra_slots])].concat());
        }
        out
    }

    #[test]
    fn the_original_files_read_whole() {
        let mut ids = Vec::new();
        for key in nation_keys() {
            let (id, r) = read(key, &library(key));
            for (name, has, changed) in members(&r) {
                assert!(has && !changed, "{} {}", key, name);
            }
            assert!(r.nation != 0 && r.top_league.is_some() && r.setup_row.is_some(), "{}", key);
            ids.push(id);
        }
        ids.sort_unstable();
        assert_eq!(ids, (1..28).collect::<Vec<_>>());
    }

    #[test]
    fn the_windows_are_the_codes() {
        let tables: [&[[u8; 6]]; 25] = [&ARGENTINA_TRANSFER_WINDOWS, &AUSTRALIA_TRANSFER_WINDOWS, &BELGIUM_TRANSFER_WINDOWS, &BRAZIL_TRANSFER_WINDOWS, &CROATIA_TRANSFER_WINDOWS,
            &ENGLAND_TRANSFER_WINDOWS, &FINLAND_TRANSFER_WINDOWS, &FRANCE_TRANSFER_WINDOWS, &GERMANY_TRANSFER_WINDOWS, &GREECE_TRANSFER_WINDOWS, &HOLLAND_TRANSFER_WINDOWS,
            &IRELAND_TRANSFER_WINDOWS, &ITALY_TRANSFER_WINDOWS, &JAPAN_TRANSFER_WINDOWS, &NORTHERN_IRELAND_TRANSFER_WINDOWS, &NORWAY_TRANSFER_WINDOWS, &POLAND_TRANSFER_WINDOWS,
            &PORTUGAL_TRANSFER_WINDOWS, &RUSSIA_TRANSFER_WINDOWS, &SCOTLAND_TRANSFER_WINDOWS, &SPAIN_TRANSFER_WINDOWS, &TURKEY_TRANSFER_WINDOWS, &USA_TRANSFER_WINDOWS,
            &WALES_TRANSFER_WINDOWS, &SOUTH_KOREA_TRANSFER_WINDOWS];
        for key in nation_keys() {
            let (id, r) = read(key, &library(key));
            // Denmark and Sweden have none: always open
            let code = tables.iter().find(|t| t[0][0] as u32 == id).map_or(&[][..], |t| *t);
            assert_eq!(code.is_empty(), ["nation:den", "nation:swe"].contains(&key), "{}", key);
            assert_eq!(window_rows(r.windows.now.as_ref().unwrap(), id as u8), code, "{}", key);
        }
    }

    #[test]
    fn the_seasons_are_the_codes() {
        let all: Vec<Rules> = nation_keys().map(hub).collect();
        let specs = [&ARGENTINE_COMPS, &AUSTRALIAN_COMPS, &BELGIAN_COMPS, &BRAZILIAN_COMPS, &CROATIAN_COMPS, &DANISH_COMPS, &ENGLISH_COMPS, &FINNISH_COMPS, &FRENCH_COMPS, &GERMAN_COMPS,
            &GREEK_COMPS, &DUTCH_COMPS, &IRISH_COMPS, &ITALIAN_COMPS, &JAPANESE_COMPS, &NORTHERN_IRISH_COMPS, &NORWEGIAN_COMPS, &POLISH_COMPS, &PORTUGUESE_COMPS, &RUSSIAN_COMPS,
            &SCOTTISH_COMPS, &SOUTH_KOREAN_COMPS, &SPANISH_COMPS, &SWEDISH_COMPS, &TURKISH_COMPS, &UNITED_STATES_COMPS, &WELSH_COMPS];
        for spec in specs {
            let n = all.iter().find(|n| n.setup_row == Some(spec.rows.0)).unwrap();
            let s = n.season_of(spec);
            assert_eq!((s.start, s.end, s.end_day, s.season_year, s.spans, s.weeks), (spec.start, spec.end, spec.end_day, spec.season_year, spec.spans, spec.weeks), "{}", n.key);
        }
        // the row of the nation in the key nation table: its season without a league in the career
        let date = |d: KeyNationDate| (d.day, d.month, d.next_year, d.weekday);
        for n in &all {
            let row = KEY_NATION_ROWS.iter().find(|r| r.nation == n.nation).unwrap();
            let r = n.row_of(row);
            assert_eq!((date(r.start), date(r.end), r.season_end, r.split_season), (date(row.start), date(row.end), row.season_end, row.split_season), "{}", n.key);
        }
    }

    /// 18 August 2001 was a Saturday, for the engine's dates and for the files.
    #[test]
    fn sat_is_a_saturday() {
        let day = crate::date::Data { day: day_of_year((18, 7)), year: 2001, is_leap_year: 0 };
        assert_eq!(weekday(&Json::from("sat")), Ok(unsafe { crate::date::weekday(&day) } as u16));
    }

    /// The routines of the original that give a match its limits, the ones that run without a match, against the files.
    #[test]
    fn the_match_limits_are_the_codes() {
        let routines: [(&str, unsafe extern "thiscall" fn(u32, u32, u32)); 21] = [("arg", argentina_rules_fill_squad_restrictions), ("aus", australia_rules_fill_squad_restrictions),
            ("bel", belgium_rules_fill_squad_restrictions), ("cro", croatia_rules_fill_squad_restrictions), ("den", england_rules_fill_squad_restrictions),
            ("eng", england_rules_fill_squad_restrictions), ("swe", england_rules_fill_squad_restrictions), ("ger", germany_rules_fill_squad_restrictions),
            ("gre", greece_rules_fill_squad_restrictions), ("fin", ireland_rules_fill_squad_restrictions), ("hol", ireland_rules_fill_squad_restrictions),
            ("ire", ireland_rules_fill_squad_restrictions), ("nir", ireland_rules_fill_squad_restrictions), ("wel", ireland_rules_fill_squad_restrictions),
            ("jap", japan_rules_fill_squad_restrictions), ("kor", korea_rules_fill_squad_restrictions), ("nor", norway_rules_fill_squad_restrictions),
            ("pol", poland_rules_fill_squad_restrictions), ("por", portugal_rules_fill_squad_restrictions), ("rus", russia_rules_fill_squad_restrictions),
            ("usa", usa_rules_fill_squad_restrictions)];
        for (id, fill) in routines {
            let key = nation_keys().find(|k| k[7..] == *id).unwrap();
            let mut code = [0u8; 42];
            unsafe { fill(0, 0, code.as_mut_ptr() as u32) };
            let mut t = code;
            // the USA's rule asks for the match: without one it gives no limit, as in the all-star match
            hub(key).squads[0].restrict(key, if id == "usa" { comp("usa_mls_all_stars") } else { u32::MAX }, false, false, &mut t);
            assert_eq!(t, code, "{}", key);
        }
    }

    /// (from outside the EU, foreigners, the age and how many over it) of a match, over a code that gives nothing.
    fn limits(r: &Rules, year: u16, comp: u32, reserve: bool, premier_home: bool) -> (u8, u8, u8, u8) {
        let mut t = [NO_LIMIT; 42];
        r.squad(year).restrict(r.key, comp, reserve, premier_home, &mut t);
        (t[5], t[2], t[0x16], t[0x17])
    }

    #[test]
    fn a_match_takes_the_rule_of_its_competition_and_season() {
        const NONE: u8 = NO_LIMIT;
        let spa = hub("nation:spa");
        assert_eq!([2000, 2001, 2002, 2003, 2010].map(|y| (limits(&spa, y, comp("spa_first"), false, false).0, limits(&spa, y, comp("spa_second"), false, false).0)), [(4, 4), (3, 3), (3, 3), (3, 2), (3, 2)]);
        let sco = hub("nation:sco");
        assert_eq!(limits(&sco, 2001, 0xffff, true, true), (NONE, NONE, 21, 3)); // the reserves of a Premier Division club
        assert_eq!(limits(&sco, 2001, 0xffff, true, false), (NONE, NONE, NONE, NONE));
        assert_eq!(limits(&sco, 2001, comp("sco_prm"), false, false), (NONE, NONE, NONE, NONE)); // written, but no routine reads it
        let edited = |path, v| limits(&with("nation:sco", &[(path, v)]), 2001, comp("sco_prm"), false, false);
        assert_eq!([edited("squad.age_rule.over", "3"), edited("squad.age_rule.age", "23"), edited("squad.age_rule.read_by_engine", "true")], [(21, 3), (23, 2), (21, 2)].map(|(age, over)| (NONE, NONE, age, over)));
        assert_eq!(limits(&hub("nation:tur"), 2001, 0xffff, true, false), (NONE, NONE, 21, 0));
        let bra = hub("nation:bra");
        assert_eq!((limits(&bra, 2001, 0xffff, true, false).1, limits(&bra, 2001, comp("bra_cup"), false, false).1), (NONE, 2));
        // an edited file: by competition, no limit in one, another in the reserve matches, an age for everybody
        let eng = with("nation:eng", &[("squad.non_eu_named", r#"{"eng_prm": null, "reserve": 1, "default": 2}"#), ("squad.foreigners_named", "4"), ("squad.age_rule", r#"{"age": 21, "over": {"eng_fa_cup": 3}}"#)]);
        assert_eq!(limits(&eng, 2001, comp("eng_prm"), false, false), (NONE, 4, NONE, NONE));
        assert_eq!(limits(&eng, 2001, comp("eng_fa_cup"), false, false), (2, 4, 21, 3));
        assert_eq!(limits(&eng, 2001, 0xffff, true, false), (1, 4, NONE, NONE));
        // the same number in the byte the code used
        let mut t = [NONE; 42];
        t[3] = 4;
        hub("nation:por").squads[0].restrict("nation:por", comp("por_prm"), false, false, &mut t);
        assert_eq!((t[5], t[3]), (NONE, 4));
        // a part of the age rule taken off: no limit there
        let tur = with("nation:tur", &[("squad.age_rule.reserves", "null")]);
        let mut t = [NONE; 42];
        (t[0x16], t[0x17]) = (21, 0);
        tur.squads[0].restrict(tur.key, 0xffff, true, false, &mut t);
        assert_eq!((t[0x16], t[0x17]), (NONE, NONE));
        // a variant of the player's, over its base: where the file says what the original does, the code's holds
        let spa = with("nation:spa", &[("variants", r#"[{"from": 2002, "squad": {"non_eu_named": 1}}]"#)]);
        assert_eq!([2000, 2001, 2002].map(|y| limits(&spa, y, comp("spa_first"), false, false).0), [NONE, 4, 1]);
        // one competition changed: the others stay with the code
        let fra = with("nation:fra", &[("squad.non_eu_named.fra_first", "7")]);
        assert_eq!(["fra_first", "fra_second"].map(|id| limits(&fra, 2001, comp(id), false, false).0), [7, NONE]);
        // variants add up, the later one in the list wins; "until" and "when" hold as in every file
        let eng = with("nation:eng", &[("variants", r#"[{"from": 2002, "squad": {"non_eu_named": 1, "foreigners_named": 6}}, {"from": 2003, "until": 2004, "squad": {"non_eu_named": 2}}, {"when": "world_cup_year", "squad": {"foreigners_named": 8}}]"#)]);
        assert_eq!([2001, 2002, 2003, 2005, 2006, 3000].map(|y| limits(&eng, y, comp("eng_prm"), false, false)).map(|l| (l.0, l.1)), [(NONE, NONE), (1, 8), (2, 6), (1, 6), (1, 8), (1, 6)]);
    }

    #[test]
    fn a_file_with_only_what_it_changes() {
        let of = |key: &'static str, edit: &str| read(key, &overlay(&library(key), &json(edit))).1;
        let eng = of("nation:eng", r#"{"transfers": {"loans": {"per_season": 2}, "free_transfer": true}, "squad": {"foreigners_named": null}}"#);
        assert_eq!(members(&eng).iter().filter(|m| m.2).map(|m| m.0).collect::<Vec<_>>(), ["transfers.loans"]);
        let (loans, was) = (eng.loans.over().unwrap(), eng.loans.was.as_ref().unwrap());
        assert_eq!((loans.per_season, loans.max_other_on_loan, loans.season_reset), (Some(2), Some(1), was.season_reset));
        // the base's value holds in every season, over the variants of the original
        let spa = of("nation:spa", r#"{"squad": {"non_eu_named": 1}}"#);
        assert!([2000, 2001, 2003].iter().all(|&y| limits(&spa, y, comp("spa_first"), false, false).0 == 1));
    }

    /// Who is no foreigner and whom a club may sign: only where the file says something else than the original's does it answer.
    #[test]
    fn who_is_at_home_and_whom_a_club_signs() {
        let of = |key: &'static str, edit: &str| read(key, &overlay(&library(key), &json(edit))).1;
        let (basque, brazil) = (by_name(&"Pays Basque".into()), by_name(&"Brazil".into()));
        let at_home = |r: &Rules, row: u32| r.squads[0].not_foreign.instead(|list| Some(list.contains(&row)));
        let spa = of("nation:spa", r#"{"squad": {"not_foreign": [{"db": "Pays Basque"}, "Brazil", "sco"]}}"#);
        let sco = library_row("nation:sco");
        assert_eq!([basque, brazil, sco, 7].map(|row| at_home(&spa, row)), [Some(true), Some(true), Some(true), None]);
        assert!(spa.squads[0].not_foreign.now.as_ref().unwrap().is_sorted());
        // the British are at home in England by the code: a file without one of them says he is not, and nothing of the others
        let eng = of("nation:eng", r#"{"squad": {"not_foreign": ["eng", "wel", "nir", "ire"]}}"#);
        assert_eq!([sco, library_row("nation:wel"), basque].map(|row| at_home(&eng, row)), [Some(false), None, None]);
        assert_eq!(at_home(&of("nation:eng", r#"{"squad": {"not_foreign": null}}"#), sco), Some(false));
        assert!(!of("nation:eng", r#"{"squad": {"foreigners_named": 3}}"#).squads[0].not_foreign.changed);

        let rule = |r: &Rules, club: &str| {
            let row = by_name(&club.into());
            r.squads[0].signs_only.instead(|list| Some(list.iter().find(|e| e.clubs.contains(&row)).map(|e| (e.nations.clone(), e.nationals))))
        };
        let (athletic, sociedad) = ("Athletic Club de Bilbao", "Real Sociedad C.F.");
        assert_eq!((rule(&spa, athletic), rule(&spa, sociedad)), (None, None)); // the original's list: the code's holds
        let library = &spa.squads[0].signs_only.was.as_ref().unwrap();
        assert_eq!((library.len(), library[0].clubs.len(), library[0].nationals, library[1].nationals), (2, 23, false, true));
        let none = of("nation:spa", r#"{"squad": {"clubs_sign_only": null}}"#);
        assert_eq!((rule(&none, athletic), rule(&none, sociedad), rule(&none, "Getafe C.F.")), (Some(None), Some(None), None));
        let mine = of("nation:spa", r#"{"squad": {"clubs_sign_only": [{"clubs": ["Athletic Club de Bilbao"], "nations": [{"db": "Pays Basque"}]},
            {"clubs": [{"name": "Getafe C.F."}], "nations": ["Brazil", "sco"], "applies_to": "nationals"}]}}"#);
        assert_eq!(rule(&mine, athletic), None); // as the original has it, in a list of its own
        assert_eq!((rule(&mine, "S.D. Éibar"), rule(&mine, "Getafe C.F.")), (Some(None), Some(Some((vec![brazil, sco], true)))));
        for bad in [r#"{"clubs": []}"#, r#"[{"clubs": ["x"], "nations": ["spa"], "applies_to": "some"}]"#, r#"[{"clubs": ["x"], "nations": []}]"#, r#"[{"club": "x", "nations": ["spa"]}]"#] {
            assert!(of("nation:spa", &format!(r#"{{"squad": {{"clubs_sign_only": {bad}}}}}"#)).squads[0].signs_only.over().is_none(), "{bad}");
        }
    }

    /// Who does not count as from outside the Union, and the places besides the limit.
    #[test]
    fn who_does_not_count_and_the_extra_places() {
        let of = |edit: &str| read("nation:spa", &overlay(&library("nation:spa"), &json(edit))).1.squads.remove(0);
        let mine = of(r#"{"squad": {"not_counted": {"non_eu": ["cotonou", "Peru"]}, "extra_slots": [{"nations": ["afc"], "count": 1}, {"nations": ["Cuba"], "count": 2}]}}"#);
        let row = |nation: &str| by_name(&nation.into());
        let free = mine.not_counted.over().unwrap();
        assert!(free.binary_search(&row("Peru")).is_ok() && free.binary_search(&row("Senegal")).is_ok() && free.binary_search(&row("Brazil")).is_err());
        assert_eq!(mine.extra_slots.over().unwrap().iter().map(|e| e.1).collect::<Vec<_>>(), [1, 2]);
        assert!(of("{}").not_counted.over().is_none() && of("{}").extra_slots.over().is_none());
        for bad in [r#"{"not_counted": ["Peru"]}"#, r#"{"not_counted": {"non_eu": ["nowhere"]}}"#, r#"{"extra_slots": [{"nations": ["afc"]}]}"#, r#"{"extra_slots": [{"nations": ["afc"], "count": 12}]}"#] {
            let squad = of(&format!(r#"{{"squad": {bad}}}"#));
            assert!(squad.not_counted.over().is_none() && squad.extra_slots.over().is_none(), "{bad}");
        }
    }

    /// The years that make a citizen, by the first nationality too.
    #[test]
    fn who_becomes_a_citizen() {
        let of = |edit: &str| read("nation:spa", &overlay(&library("nation:spa"), &json(edit))).1.squads.remove(0).citizenship;
        assert_eq!(of("{}").now, Some(Citizenship { years: Some(2), eu_too: false, by_ground: false, by_origin: vec![] }));
        let mine = of(r#"{"squad": {"naturalisation": {"years": 10, "country_of": "stadium", "by_origin": [{"nations": ["Brazil", "por"], "years": 2}, {"nations": ["Cuba"], "years": null}, {"nations": ["Brazil", "Peru"], "years": 1}]}}}"#);
        let rule = mine.over().unwrap();
        let years = |nation: &str| rule.years_for(by_name(&nation.into()));
        assert_eq!((years("Brazil"), years("Cuba"), years("Peru"), years("France"), rule.years_for(library_row("nation:por"))), (Some(2), None, Some(1), Some(10), Some(2)));
        assert!(rule.by_ground && !rule.eu_too);
        assert_eq!(of(r#"{"squad": {"naturalisation": null}}"#).over().map(|r| r.years), Some(None), "never");
        for bad in [r#"{"years": 0}"#, r#"{"years": 51}"#, r#"{"country_of": "city"}"#, r#"{"by_origin": [{"nation": "por", "years": 2}]}"#, r#"{"eu_too": 1}"#] {
            assert!(of(&format!(r#"{{"squad": {{"naturalisation": {bad}}}}}"#)).over().is_none(), "{bad}");
        }
    }

    /// A nation of ours: what its file leaves out is the one's it is like, and all of it goes over the general class.
    #[test]
    fn a_nation_of_ours() {
        let none = Json::Obj(Vec::new());
        let of = |like: &'static str, edit: &str| read_new_nation("nation:aut", &overlay(&library(like), &json(edit)), &library(like), (28, 1), &InTheLibrary);
        let r = of("nation:cro", r#"{"roles": {"top_league": "eng_prm"}, "transfers": {"windows": [{"open": "01/07", "close": "31/08"}]}, "squad": {"foreigners_named": {"eng_prm": 3, "default": null}}}"#);
        assert!(members(&r).iter().all(|(_, has, changed)| has == changed), "{:?}", members(&r)); // nothing beside an original
        assert_eq!((r.nation, r.setup_row, r.top_league), (1, None, Some(comp("eng_prm"))));
        assert_eq!(window_rows(r.windows.over().unwrap(), 28), [[28, 0, 0xff, 1, 6, 1], [28, 0, 0xff, 31, 7, 0]]);
        assert_eq!(limits(&r, 2001, comp("eng_prm"), false, false), (NO_LIMIT, 3, NO_LIMIT, NO_LIMIT));
        assert_eq!(limits(&r, 2001, comp("eng_first"), false, false).1, NO_LIMIT);
        let cro = read("nation:cro", &library("nation:cro")).1;
        assert_eq!((r.loan_period.over(), r.loan_end.over(), r.work_permit.over()), (cro.loan_period.now.as_ref(), cro.loan_end.now.as_ref(), cro.work_permit.now.as_ref()));
        assert_eq!(r.over(&r.dates, "season.start", (1, 1)), cro.dates[0].now.unwrap());
        // like each of the 27, and like none
        for like in nation_keys() {
            let r = of(like, "{}");
            assert!(r.signings.is_empty() && !r.signings_off() && members(&r).iter().all(|(_, has, changed)| *has && *changed), "{} {:?}", like, members(&r));
        }
        // Scotland's age limit that no routine reads is none of a nation that is like it
        assert_eq!(limits(&of("nation:sco", "{}"), 2001, comp("sco_prm"), false, false), (NO_LIMIT, NO_LIMIT, NO_LIMIT, NO_LIMIT));
        let r = read_new_nation("nation:aut", &json(r#"{"squad": {"foreigners_squad": 5}}"#), &none, (28, 1), &InTheLibrary);
        assert_eq!(members(&r).into_iter().filter(|m| m.1).collect::<Vec<_>>(), [("squad.foreigners_squad", true, true)]);
        assert_eq!(r.squads[0].limit(r.key, "squad.foreigners_squad", None, false, 50), 5);
        // of its season the game does not read the dates of a nation without a league
        let (cro, seen) = (library("nation:cro"), RefCell::default());
        let file = overlay(&cro, &json(r#"{"season": {"start": "02/07", "unselected": {"start": "02/07"}}}"#));
        let r = Reader { key: "nation:aut", file: &file, library: &none, when: String::new(), rows: &InTheLibrary, seen: &seen };
        r.rules(28, 1, vec![r.squad()], vec![0]);
        assert_eq!(r.unread(&cro), ["season.unselected.start"]);
        // the places after the game's 28, each at its own address
        assert_eq!((rules_slot(1000, 27), rules_slot(1000, 29) - rules_slot(1000, 28)), (1000 + transfer_manager_fields::TRANSFER_RULES + 108, 4));
        assert_eq!(rules_slot(1000, u32::MAX), rules_slot(1000, (28 + OWN_RULES.len() - 1) as u32));
    }

    #[test]
    fn the_safety_rule() {
        let member = |now, was| Member { name: "transfers.free_transfer", now: Some(now), was: Some(was), changed: now != was };
        let of = |v: &bool| Some(*v);
        assert!(!member(true, true).settle("nation:x", of, false)); // the original's file never changes the code
        assert!(member(true, false).settle("nation:x", of, false));
        assert!(!member(true, false).settle("nation:x", |_| None, false)); // nothing said about the case
        assert!(!member(true, false).settle("nation:x", |_| Some(true), false)); // nor another answer
        assert!(member(true, true).over().is_none() && member(true, false).over().is_some());
    }

    #[test]
    fn the_value_of_a_player_is_the_codes_without_the_member() {
        let of = |v: &str| with("nation:kor", &[("transfers.player_value", v)]).player_value.over().copied();
        assert_eq!([of("100"), of("5"), of("\"half\""), of("null")], [Some(100), None, None, None]);
        assert!(nation_keys().all(|key| read(key, &library(key)).1.player_value.over().is_none()));
    }

    #[test]
    fn a_wrong_value_is_left_out() {
        for (path, bad) in [
            ("squad.foreigners_named", "-1"),
            ("squad.foreigners_named", "1000000000000"),
            ("squad.foreigners_named", "2.5"),
            ("squad.foreigners_named", "\"five\""),
            ("squad.non_eu_named", r#"{"no_such_competition": 3, "default": 3}"#),
            ("squad.age_rule", r#"{"age": 200, "over": 3}"#),
            ("squad.age_rule", r#"{"age": 21, "over": 3, "under": 5}"#),
            ("squad.cup_tied", r#"{"mode": "sometimes"}"#),
            ("squad.cup_tied", r#"{"mode": "listed", "competitions": []}"#),
            ("squad.cup_tied", r#"{"mode": "listed", "competitions": ["eng_fa_cup"], "code": 40}"#),
            ("squad.cup_tied", r#"{"mode": "listed_for_rounds", "competitions": ["eng_fa_cup"]}"#),
            ("squad.late_signing", r#"{"after_first_window_close": 3}"#),
            ("squad.late_signing", r#"{"arrived_days_under": 366}"#),
            ("squad.contract_type_5_plays", "7"),
            ("transfers.windows", "3"),
            ("transfers.windows", r#"[{"open": "31/02", "close": "01/09"}]"#),
            ("transfers.windows", r#"[{"open": "01/07"}]"#),
            ("transfers.windows", r#"[{"open": "01/07", "close": "01/09", "closes": null}]"#),
            ("transfers.windows", r#"[{"open": "01/07", "open_moves_to": "sabado", "close": "01/09"}]"#),
            ("transfers.loans", "\"norway\""),
            ("transfers.loans", r#"{"mode": "england", "per_season": -5}"#),
            ("transfers.loans", r#"{"mode": "italy", "windows": [0]}"#),
            ("transfers.loans", r#"{"mode": "italy", "windows": [2]}"#), // England has one window
            ("transfers.loans", r#"{"mode": "always", "serie_c_max_on_loan": 3}"#),
            ("transfers.loans", r#"{"mode": "always", "ai_months": [4]}"#),
            ("transfers.loan_end", r#"{"mode": "not_between", "from": "18/08"}"#),
            ("transfers.loan_period", "5"),
            ("transfers.loan_period", r#"{"mode": "england", "months": 0, "after": "19/06", "under_age": 24}"#),
            ("transfers.free_transfer", "1"),
            ("transfers.work_permit", "\"uk\""),
            ("season.start", "\"32/01\""),
            ("season.start_weekday", "\"sabado\""),
            ("season.start_year", r#"{"base": "fixed", "year": -1}"#),
            ("season.calendar_year", "3"),
        ] {
            for (name, has, changed) in members(&with("nation:eng", &[(path, bad)])) {
                assert!(!changed && has == (name != path), "{} {}: {}", path, bad, name);
            }
        }
        // the windows a nation's own routines take by position
        let one = r#"[{"open": "01/07", "close": "01/09"}]"#;
        for (key, windows) in [("nation:nor", "null"), ("nation:bel", "[]"), ("nation:ger", "[]"), ("nation:arg", one), ("nation:fra", one), ("nation:ita", one)] {
            assert!(with(key, &[("transfers.windows", windows)]).windows.now.is_none(), "{}", key);
        }
        assert!(["nation:nor", "nation:bel", "nation:ger", "nation:eng"].iter().all(|key| with(key, &[("transfers.windows", one)]).windows.changed));
        // the limits on signings without a number
        for path in ["transfers.signing_limits.window", "transfers.signing_limits"] {
            let r = with("nation:ger", &[(path, "1")]);
            assert!(r.flags.iter().any(|m| m.name == SIGNING_LIMITS && m.now.is_none() && !m.changed), "{}", path);
        }
        // blocks of the wrong kind
        for key in nation_keys() {
            for block in ["transfers", "squad", "season"] {
                for bad in ["null", "5", "[]", "{}", "\"none\""] {
                    with(key, &[(block, bad)]);
                }
            }
        }
    }

    #[test]
    fn a_change_no_routine_reads_is_said() {
        let unread = |key: &'static str, values: &[(&str, &str)]| {
            let mut file = library(key);
            for (path, value) in values {
                assert!(file.set(path, json(value)));
            }
            unread(key, &file)
        };
        assert!(nation_keys().all(|key| unread(key, &[]).is_empty()));
        assert_eq!(unread("nation:bra", &[("squad.non_eu_squad", "3"), ("squad.mistyped", "true"), ("squad.subs_named", "9"), ("squad.foreigners_squad", "9")]), ["squad.non_eu_squad", "squad.mistyped"]);
        assert_eq!(unread("nation:fra", &[("transfers.signing_limits.max_free", "2"), ("transfers.signing_limits.window", "1")]), ["transfers.signing_limits.window"]);
        assert_eq!(unread("nation:fra", &[("season.start", "\"01/08\""), ("season.unselected.end", "null"), ("squad.mistyped", "1"), ("transfers", "5"), ("notes", "\"x\"")]), ["squad.mistyped"]);
        assert_eq!(unread("nation:eng", &[("variants", r#"[{"from": 2003, "squad": {"non_eu_named": 1, "subs_named": 3, "contract_type_5_plays": true}, "season": {}}]"#)]),
            ["variants.0.squad.subs_named", "variants.0.squad.contract_type_5_plays", "variants.0.season"]);
    }

    /// What the editor lets a person change in these blocks is read of some nation at least.
    #[test]
    fn nothing_to_edit_is_read_of_no_nation() {
        use cm0102_central::schema::{nation, Kind};
        let of = |block: &'static str, fields: &'static [cm0102_central::schema::Field]| fields.iter().filter(|f| !matches!(f.kind, Kind::Fixed)).map(move |f| format!("{block}.{}", f.key));
        let mut left: Vec<String> = of("transfers", nation::TRANSFERS).chain(of("squad", nation::SQUAD)).chain(of("season", nation::SEASON)).collect();
        for key in nation_keys() {
            let file = library(key);
            left.retain(|path| {
                let mut other = file.clone();
                other.set(path, if file.at(path).is_null() { Json::from(1i64) } else { Json::Null });
                !unread(key, &other).is_empty()
            });
        }
        assert_eq!(left, Vec::<String>::new());
    }

    /// The options the nation files bring ready are values the game takes, each one another rule than the original's.
    #[test]
    fn the_ready_made_options_are_rules_of_the_game() {
        let mut count = 0;
        for key in nation_keys() {
            let original = library(key);
            for option in original.get("presets").arr().iter().filter(|o| ["transfers", "squad", "season"].iter().any(|block| o.get("patch").has(block))) {
                let (name, file) = (option.get("name").str().unwrap(), overlay(&original, option.get("patch")));
                assert!(unread(key, &file).is_empty(), "{} {}", key, name);
                let rules = members(&read(key, &file).1);
                assert!(rules.iter().all(|(_, has, _)| *has), "{} {}: {:?}", key, name, rules);
                assert!(rules.iter().any(|(_, _, changed)| *changed), "{} {}", key, name);
                count += 1;
            }
        }
        assert!(count > 60, "{}", count);
    }

    #[test]
    fn the_log_says_what_changed() {
        let was = json(r#"{"mode": "england", "per_season": 5, "windows": [1]}"#);
        let now = json(r#"{"mode": "england", "per_season": 1, "windows": [1, 2], "ai_days": null}"#);
        assert_eq!(told("transfers.loans", Some(&was), Some(&now)), "transfers.loans.per_season 1 (the original 5), transfers.loans.windows [ 1, 2 ] (the original [ 1 ]), transfers.loans.ai_days null (the original none)");
        assert_eq!(told("squad.non_eu_named", Some(&json("3")), Some(&json(r#"{"default": 1}"#))), r#"squad.non_eu_named { "default": 1 } (the original 3)"#);
        assert_eq!(told("squad.non_eu_named", Some(&was), Some(&was)), "");
    }

    #[test]
    fn any_nation_may_take_any_rule() {
        let original = read("nation:eng", &library("nation:eng")).1.loans.now.unwrap();
        assert_eq!(original, Loans { windows: Some(vec![]), same_division: Some(ByComp { listed: vec![(comp("eng_prm"), false)], reserve: None, default: Some(true) }), per_season: Some(5), season_reset: 170,
            max_other_on_loan: Some(1), serie_c_max_on_loan: None, after_matches: None, ai_days: None, ai_months: None });
        for key in nation_keys() {
            let r = with(key, &[
                ("transfers.loans", r#"{"mode": "always", "per_season": 3, "max_other_on_loan": null, "same_division": false, "ai_months": [4, 10], "same_division_after_league_matches": 6}"#),
                ("transfers.loan_end", r#"{"mode": "not_between", "from": "01/12", "to": "15/02"}"#),
                ("transfers.loan_period", "\"month_plus_3_clamped\""),
                ("transfers.work_permit", "true"),
                ("squad.cup_tied", r#"{"mode": "every_competition", "except": ["friendly", "eng_charity"]}"#),
                ("squad.late_signing", r#"{"after_first_window_close": true}"#),
            ]);
            let loans = r.loans.over().unwrap();
            assert_eq!((&loans.windows, loans.per_season, loans.max_other_on_loan, loans.ai_months, loans.after_matches), (&None, Some(3), None, Some((4, 10)), Some(6)), "{}", key);
            assert_eq!(loans.same_division.as_ref().unwrap().of(Some(1), false), Some(false));
            assert_eq!(r.loan_end.over(), Some(&LoanEnd::NotBetween((1, 11), (15, 1))));
            assert_eq!(r.work_permit.over(), Some(&Permit::Always));
            let tied = r.squads[0].cup_tied.over().unwrap().as_ref().unwrap();
            assert!(tied.every && tied.competitions == [comp("eng_charity")] && tied.code == 1 && tied.rounds.is_none());
            let late = r.squads[0].late.over().unwrap().as_ref().unwrap();
            assert_eq!((late.window_code, late.days), (Some(5), 0));
        }
        // null: no limit, or never
        let r = with("nation:fra", &[("transfers.signing_limits", "null"), ("squad.non_eu_squad", "null"), ("transfers.work_permit", "null"), ("transfers.free_transfer", "null")]);
        assert_eq!((r.over(&r.signings, SIGNINGS[1], 1), r.over(&r.signings, SIGNINGS[2], 1)), (NO_LIMIT, NO_LIMIT));
        assert_eq!(r.squads[0].limit(r.key, "squad.non_eu_squad", None, false, 30), NO_LIMIT);
        assert_eq!((r.free_transfer.over(), r.work_permit.now), (Some(&false), Some(Permit::Never)));
        // a number for each division, of foreigners and of players from outside the Union
        let r = with("nation:bel", &[("squad.non_eu_squad", r#"{"bel_first": 4, "default": null}"#), ("squad.foreigners_squad", r#"{"bel_first": 9, "default": 5}"#)]);
        let of = |name, division| r.squads[0].limit(r.key, name, Some(comp(division)), false, NO_LIMIT); // as the code has it there
        assert_eq!((of("squad.non_eu_squad", "bel_first"), of("squad.non_eu_squad", "bel_second")), (4, NO_LIMIT));
        assert_eq!((of("squad.foreigners_squad", "bel_first"), of("squad.foreigners_squad", "bel_second")), (9, 5));
        for key in nation_keys() {
            let limits = ["nation:arg", "nation:bel", "nation:fra", "nation:ger", "nation:ita", "nation:spa"].contains(&key);
            assert_eq!((with(key, &[]).signings_off(), with(key, &[(SIGNING_LIMITS, "null")]).signings_off()), (false, limits), "{}", key);
        }
        assert!(!with("nation:fra", &[(SIGNINGS[1], "null")]).signings_off()); // the free transfers still have theirs
    }

    #[test]
    fn a_loan_rule_over_an_option() {
        let of = |edit: &str| read("nation:eng", &overlay(&library("nation:eng"), &json(edit))).1.loans;
        let limits = |m: &Member<Loans>, on: bool, division| {
            let options = if on { LoanOptions { same_division: true, per_season: Some(9), at_once: Some(8) } } else { LoanOptions::default() };
            let l = m.now.as_ref().unwrap().limits(m.was.as_ref().unwrap(), options, Some(comp(division)));
            (l.same_division, l.per_season, l.at_once)
        };
        let original = of("{}");
        assert_eq!((limits(&original, false, "eng_prm"), limits(&original, false, "eng_first"), limits(&original, true, "eng_prm")), ((false, Some(5), Some(1)), (true, Some(5), Some(1)), (true, Some(9), Some(8))));
        // the file changes one number: the option's others hold
        let mine = of(r#"{"transfers": {"loans": {"per_season": 2}}}"#);
        assert_eq!((limits(&mine, false, "eng_prm"), limits(&mine, true, "eng_prm")), ((false, Some(2), Some(1)), (true, Some(2), Some(8))));
        let mine = of(r#"{"transfers": {"loans": {"same_division": {"eng_first": false}, "max_other_on_loan": null}}}"#);
        assert_eq!((limits(&mine, true, "eng_first"), limits(&mine, true, "eng_prm")), ((false, Some(9), None), (true, Some(9), None)));
    }

    /// Dates in the original's routines: the month is counted from 0, the day of the year too.
    #[test]
    fn the_period_of_a_loan() {
        let rule = |key: &'static str| read(key, &library(key)).1.loan_period.now.unwrap();
        let (aug, nov, mar, jan) = ((212, 7, 2001), (304, 10, 2001), (59, 2, 2002), (9, 0, 2002)); // the 1st of the month; 10 January
        // the next month to the end of the season
        let arg = rule("nation:arg");
        assert_eq!([aug, nov, mar].map(|today| arg.span(today, 4, 30)), [(8, 2001, 4, 2002), (11, 2001, 4, 2002), (3, 2002, 4, 2002)]);
        assert_eq!(arg.span((334, 11, 2001), 4, 30), (0, 2002, 4, 2002)); // over the year's end
        assert_eq!(arg.span(aug, 10, 30), (8, 2001, 10, 2001)); // a season inside the year
        assert_eq!(rule("nation:wel").span(aug, 4, 30), (4, 2002, 4, 2002));
        assert_eq!(rule("nation:bra").span(aug, 11, 30), (10, 2001, 11, 2001));
        assert_eq!(rule("nation:nir").span(aug, 4, 30), (10, 2001, 4, 2002));
        assert_eq!(rule("nation:nir").span(nov, 0, 30), (0, 2002, 0, 2002)); // the first month held at the last
        // England: the young ones after 19 June as in Argentina, the others for three months
        let eng = rule("nation:eng");
        assert_eq!([(aug, 23), (aug, 24), (nov, 30), (jan, 23)].map(|(today, age)| eng.span(today, 4, age)), [(8, 2001, 4, 2002), (8, 2001, 11, 2001), (11, 2001, 2, 2002), (1, 2002, 4, 2002)]);
        let sco = rule("nation:sco");
        assert_eq!([21, 22].map(|age| sco.span(jan, 4, age)), [(1, 2002, 4, 2002), (1, 2002, 4, 2002)]);
        assert_eq!([21, 22].map(|age| sco.span(aug, 4, age)), [(8, 2001, 4, 2002), (8, 2001, 11, 2001)]);
    }

    #[test]
    fn the_days_a_loan_may_not_end() {
        let finland = |date| between(date, (7, 18), (10, 15)); // 18 August to 15 November
        assert_eq!([(7, 18), (7, 19), (9, 1), (10, 14), (10, 15), (0, 5)].map(finland), [false, true, true, true, false, false]);
        let winter = |date| between(date, (11, 1), (1, 15)); // over the year's end
        assert_eq!([(11, 1), (11, 2), (0, 31), (1, 14), (1, 15), (6, 1)].map(winter), [false, true, true, true, false, false]);
    }

    #[test]
    fn the_texts_follow_the_number() {
        let phrases = [("five players", 5, "five players"), ("five players", 3, "three players"), ("two players", 1, "one player"), ("1 player", 3, "3 players"), ("one player", 12, "12 players"),
            ("five foreign players", 1, "one foreign player"), ("five foreigners", 4, "four foreigners"), ("5 league games", 1, "1 league game"), ("5 games", 10, "10 games"), ("2 players", 0, "0 players")];
        for (phrase, n, text) in phrases {
            assert_eq!(phrase_with(phrase, n), text);
        }
        assert_eq!(replaced(b"cannot loan more than two players at one time.", "two players", "3 players"), b"cannot loan more than 3 players at one time.");
        assert_eq!(replaced(b"without it", "two players", "3 players"), b"without it");
        assert_eq!([(1, 0), (22, 1), (3, 11), (11, 10), (15, 10)].map(long_date), ["1st January", "22nd February", "3rd December", "11th November", "15th November"]);
    }

    #[test]
    fn the_bench_of_a_match() {
        let at = |year| Season { year, ..Season::default() };
        let comps: Vec<_> = LIBRARY.iter().map(|(k, _)| (*k, library(k))).filter(|(_, f)| f.get("kind").str() == Some("competition")).collect();
        // every competition of the library: a bench the game has a place for, or what its constructor writes
        for (key, file) in &comps {
            for (name, stage, round) in ["bench", "subs"].iter().flat_map(|name| (-1..12).flat_map(move |stage| [0, 150].map(|round| (name, stage, round)))) {
                let v = bench_of(file, name, round, stage, &at(2001));
                assert!(v.is_none_or(|v| whole(v, 0, 9).is_ok()), "{} {} {} {}", key, name, stage, round);
            }
        }
        let bench = |id: &'static str, values: &[(&str, &str)]| {
            let (was, mut now) = (library(id), library(id));
            values.iter().for_each(|(path, v)| assert!(now.set(path, json(v))));
            Bench { row: 0, id, now: Arc::new(now), was: Arc::new(was) }
        };
        let said = |b: &Bench, round, stage| ["bench", "subs"].map(|name| bench_of(&b.was, name, round, stage, &at(2001)).and_then(Json::int));
        // the French Cup names five in the final; its legs, replays and decider carry the round's code
        let fra = bench("fra_cup", &[]);
        assert_eq!([140, 149, 150, 151, 155, 0].map(|round| said(&fra, round, -1)[0]), [3, 3, 5, 5, 5, 3].map(Some));
        // the Australian finals series
        let aus = bench("aus_nsl", &[]);
        assert_eq!([-1, 0, 2].map(|stage| said(&aus, 0, stage)), [[4, 3], [5, 3], [5, 3]].map(|b| b.map(Some)));
        // the original's file leaves the code's number; the player's goes over it, in the matches it changes
        let places = |b: &Bench, name, round, stage| b.places(name, round, stage, &at(2001), 6);
        assert_eq!(places(&fra, "bench", 150, -1), 6);
        let fra = bench("fra_cup", &[("rules.final_bench", "9")]);
        assert_eq!([140, 150].map(|round| places(&fra, "bench", round, -1)), [6, 9]);
        let aus = bench("aus_nsl", &[("rules.bench", "7")]);
        assert_eq!([-1, 0].map(|stage| places(&aus, "bench", 0, stage)), [7, 6]);
        let eng = bench("eng_prm", &[("rules.bench", "7"), ("rules.subs", "null")]);
        assert_eq!((places(&eng, "bench", 0, -1), places(&eng, "subs", 0, -1)), (7, 6));
        for bad in ["10", "-1", "\"seven\"", "2.5", "[]"] {
            assert_eq!(places(&bench("eng_prm", &[("rules.bench", bad)]), "bench", 0, -1), 6, "{}", bad);
        }
        assert_eq!(places(&bench("eng_prm", &[("rules", "null")]), "bench", 0, -1), 6);
    }

    #[test]
    fn nothing_of_a_file_stops_the_game() {
        // a member of the wrong kind anywhere in the three blocks and in the variants
        let kinds = [Json::Null, Json::from(-1i64), Json::from(i64::MAX), Json::from(0.5), Json::from(""), Json::from("99/99"), json("[null, {}]"), object([("mode", Json::Null), ("default", Json::from(1e300))])];
        fn paths(v: &Json, at: &str, out: &mut Vec<String>) {
            for (name, v) in v.members() {
                let path = if at.is_empty() { name.clone() } else { format!("{}.{}", at, name) };
                paths(v, &path, out);
                out.push(path);
            }
        }
        for key in ["nation:eng", "nation:fra", "nation:ita", "nation:nor", "nation:spa"] {
            let file = library(key);
            for block in ["transfers", "squad", "season", "variants", "identity", "roles", "exe"] {
                let mut all = vec![block.to_string()];
                paths(file.get(block), block, &mut all);
                for path in all {
                    for v in &kinds {
                        let mut file = file.clone();
                        file.set(&path, v.clone());
                        let r = read(key, &file).1;
                        // and whatever was read gives sane numbers
                        let day = KEY_NATION_ROWS.iter().find(|row| row.nation == r.nation).map(|row| r.row_of(row)).unwrap();
                        assert!((1..=31).contains(&day.start.day) && day.start.month < 12 && (-1..7).contains(&day.start.weekday), "{} {}", key, path);
                        assert!(r.windows.now.iter().flatten().all(|w| (1..=31).contains(&w[1]) && w[2] < 12), "{} {}", key, path);
                    }
                }
            }
        }
    }
}
