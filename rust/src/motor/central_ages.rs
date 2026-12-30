//! The limit by age of a competition (`squad.age_rule`, docs/COMPETITION_FILES.md, 3.5), over the one of its
//! country: who passes it is not eligible for its matches or, when some may, only so many of them are named, which the game
//! already does for the reserves of England. The places it leaves are for grey players, who are young then.

use super::*;
use cm0102_central::json::Json;
use cm0102_central::season::{value, Season};
use std::sync::{Arc, Mutex};

/// The answer of `get_ineligibility_code` for a player who is "in-eligible for this match".
const NOT_ELIGIBLE: u8 = 2;

/// The bit of the age of a match's limit, in the byte the game keeps it in, that says it is the one of the year of birth.
const BY_YEAR: u8 = 0x80;

/// At most `over` named players older than `age`: on the day of the match, or in the year of the edition.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Limit {
    age: u8,
    by_year: bool,
    over: u8,
}

impl Limit {
    fn of(file: &Json, year: i32) -> Option<Limit> {
        let season = Season { year, ..Season::default() };
        let number = |path: &str, least: i64, most: i64| value(file, path, &season).and_then(Json::int).filter(|n| (least..=most).contains(n)).map(|n| n as u8);
        let by_year = value(file, "squad.age_rule.by", &season).and_then(Json::str) == Some("year");
        Some(Limit { age: number("squad.age_rule.age", 15, 60)?, by_year, over: number("squad.age_rule.over", 0, 20).unwrap_or(0) })
    }

    /// The age as the limit of a match has it, today in the year `now` of an edition of the year `year`.
    fn in_a_byte(self, year: i32, now: i32) -> u8 {
        if self.by_year { BY_YEAR | (self.age as i32 + now - year).clamp(0, 127) as u8 } else { self.age }
    }
}

/// Whether someone of so many years, born in a year, is over the age of the limit of a match in the year `now`.
fn is_over(limit: u8, age: i8, born: i32, now: i32) -> bool {
    if limit & BY_YEAR == 0 { age > limit as i8 } else { now - born > (limit & !BY_YEAR) as i32 }
}

/// The competitions with such a limit, by their rows, each with its file.
fn files() -> Arc<Vec<(u32, Arc<Json>)>> {
    type Files = Arc<Vec<(u32, Arc<Json>)>>;
    static FILES: Mutex<Option<((u32, u32), Files)>> = Mutex::new(None);
    let now = (central_store::generation(), central_names::generation());
    let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, found)) = files.as_ref().filter(|(of, _)| *of == now) {
        return found.clone();
    }
    let has = |f: &Json| core::iter::once(f).chain(f.get("variants").arr()).any(|f| !f.at("squad.age_rule").is_null());
    let ids = if central::any() { central::comp_ids() } else { Vec::new() };
    let found = ids.into_iter().filter(|id| central::edited(id)).filter_map(|id| Some((unsafe { central::row_of(id) }?, central::file(id).filter(|f| has(f))?)));
    let found: Files = Arc::new(found.collect());
    *files = Some((now, found.clone()));
    found
}

/// The limit of a match.
unsafe fn of(fixture: Fixture) -> Option<Limit> {
    if fixture.is_null() {
        return None;
    }
    let files = files();
    let (_, file) = files.iter().find(|(row, _)| *row == fixture.comp_id() as u32)?;
    Limit::of(file, fixture.season_year() as i16 as i32)
}

unsafe fn this_year() -> i32 {
    read_i16(G_CURRENT_DATE_YEAR) as i32
}

/// Whether a player is over the age of the limit of a match, in the byte the game keeps it in.
pub(crate) unsafe fn over(player: Staff, limit: u8) -> bool {
    is_over(limit, player.age() as i8, player.date_of_birth_year() as i16 as i32, this_year())
}

/// The age of that byte, for the texts.
pub(crate) fn shown(limit: u8) -> i32 {
    (limit & !BY_YEAR) as i32
}

/// The code of a player who may not play the match for his age, when nobody over it may; 0 for any other. The grey players are
/// always of the age.
pub(crate) unsafe fn ineligibility(player: u32, fixture: u32) -> u8 {
    let game = Fixture(fixture);
    let Some(limit) = of(game).filter(|limit| limit.over == 0 && read_i32(player) < read_i32(G_STAFF_COUNT)) else { return 0 };
    if over(Staff(player), limit.in_a_byte(game.season_year() as i16 as i32, this_year())) { NOT_ELIGIBLE } else { 0 }
}

/// Puts the limit of the match in the table of the limits of its named players (42 bytes at `t`), when some over the age may
/// play. The game holds one of them alone, and it is this one.
pub(crate) unsafe fn limit(fixture: u32, t: *mut u8) {
    let game = Fixture(fixture);
    if let Some(limit) = of(game).filter(|limit| limit.over > 0) {
        core::ptr::write_bytes(t, 0xff, 42);
        *t.add(0x16) = limit.in_a_byte(game.season_year() as i16 as i32, this_year());
        *t.add(0x17) = limit.over;
    }
}

/// Whether the grey players of a side are youngsters: of a youth team, or in a match with a limit by age.
pub(crate) unsafe fn young(club: Club, fixture: u32) -> bool {
    of(Fixture(fixture)).is_some() || central_youth::is_youth(club)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_is_over_the_age() {
        let file = Json::parse(r#"{"squad": {"age_rule": {"age": 21, "by": "year", "over": 0}}, "variants": [{"from": 2028, "squad": {"age_rule": {"age": 20, "by": "day", "over": 3}}}]}"#).unwrap();
        let (now, then) = (Limit::of(&file, 2027).unwrap(), Limit::of(&file, 2028).unwrap());
        assert_eq!((now, then), (Limit { age: 21, by_year: true, over: 0 }, Limit { age: 20, by_year: false, over: 3 }));
        // born from 2006 in the edition of 2027, whatever the day of the birthday
        let byte = now.in_a_byte(2027, 2027);
        assert_eq!([(20, 2006), (21, 2006), (21, 2005), (22, 2005)].map(|(age, born)| is_over(byte, age, born, 2027)), [false, false, true, true]);
        assert_eq!((shown(byte), shown(then.in_a_byte(2028, 2028))), (21, 20));
        // an edition that goes on after the new year keeps the players it began with
        let byte = now.in_a_byte(2027, 2028);
        assert_eq!([2006, 2005].map(|born| is_over(byte, 22, born, 2028)), [false, true]);
        assert_eq!([20, 21].map(|age| is_over(then.in_a_byte(2028, 2028), age, 2000, 2028)), [false, true]);
        assert!(Limit::of(&Json::parse(r#"{"squad": {"age_rule": {"over": 0}}}"#).unwrap(), 2027).is_none());
    }
}
