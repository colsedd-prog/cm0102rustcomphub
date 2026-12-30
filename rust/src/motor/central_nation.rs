//! The playable nations of the hub's own (docs/COMPETITION_FILES.md, 8): a file with `"playable": true`
//! whose nation the database has, and which is none of the game's 27, gets a row of the key nation table after the
//! original's 35. The game does the rest by the row: the nation is in the list of leagues to choose, its competitions
//! are created and its seasons turn over. All the competitions of such a nation are played from their files.

use super::central_data::DataComp;
use super::*;
use cm0102_central::json::{object, Json};
use cm0102_central::rounds::WEEKDAYS;
use std::sync::{Arc, Mutex, MutexGuard};

/// The rows of the original's nations and international competitions, before ours.
pub(crate) const ORIGINAL_ROWS: u32 = 0x23;

/// A nation of the hub's: the key of its file (`nation:aut`), the file and its row in the database.
#[derive(Clone)]
struct Made {
    key: &'static str,
    file: Arc<Json>,
    row: u32,
}

/// A day of the season: the day, the month from 0 and the weekday it moves to (0 = Monday, -1 for none).
type Day = (u16, u8, i16);

/// The nations of the rows after the original's, in their order.
static ROWS: Mutex<Vec<Made>> = Mutex::new(Vec::new());

/// Changes when the table of key nations is made, with the nations of ours in it.
static GENERATION: AtomicU32 = AtomicU32::new(0);

/// The years the season of each nation of ours started and ends in when the loaded career was saved: its file has the
/// days alone, and the game makes the table again on a load.
static SAVED: Mutex<Vec<(String, [i32; 2])>> = Mutex::new(Vec::new());

fn locked<T>(of: &'static Mutex<T>) -> MutexGuard<'static, T> {
    of.lock().unwrap_or_else(|e| e.into_inner())
}

impl Made {
    /// The day `name` of the season; `common`, what most of Europe has, when the file gives none.
    fn day(&self, name: &str, common: Day) -> Day {
        self.day_of(self.file.get("season"), name, common)
    }

    fn day_of(&self, season: &Json, name: &str, common: Day) -> Day {
        let Ok((day, month)) = central_transfers::day_month(season.get(name)) else { return common };
        let weekday = season.get(&format!("{}_weekday", name)).str().and_then(|w| WEEKDAYS.iter().position(|x| *x == w));
        (day as u16, month, weekday.map_or(-1, |w| w as i16))
    }

    fn start(&self) -> Day {
        self.day("start", (24, 6, 5))
    }

    /// The start before the nation is chosen, which the first day of the career goes by: the season's own, but for the legends, whose file
    /// says it. (A file made from another nation's has that one's.)
    fn first_start(&self) -> Day {
        if opt_legends::alone() { self.day_of(self.file.at("season.unselected"), "start", self.start()) } else { self.start() }
    }

    fn end(&self) -> Day {
        self.day("end", (14, 4, 5))
    }

    /// Whether the season goes with the calendar year: 2001, not 2001/02.
    fn calendar_year(&self) -> bool {
        self.file.at("season.calendar_year").bool() == Some(true)
    }

    /// The years the season that starts in `year` starts and ends in.
    fn years(&self, year: i32) -> [i32; 2] {
        let ((sd, sm, _), (ed, em, _)) = (self.start(), self.end());
        [year, year + ((em, ed) < (sm, sd)) as i32]
    }

    /// The competitions the file gives the nation and the database has, but the ones turned off: their records, the leagues
    /// from the top down and then the cups, whatever the order of the file.
    unsafe fn competitions(&self) -> Vec<u32> {
        let ids = self.file.get("competitions").arr().iter().filter_map(|c| c.str().or(c.get("id").str()));
        let mut list: Vec<DataComp> = ids.filter_map(|id| {
            let comp = DataComp::of(id);
            if comp.is_none() {
                central::announce(format!("central: {}: the database has no {}", self.key, id));
            }
            comp
        }).filter(|c| !central::off_comp(c.record)).collect();
        list.sort_by_key(DataComp::order);
        list.into_iter().map(|c| c.record).collect()
    }

    /// The record of the competition with a role in the nation; 0 for none.
    unsafe fn role(&self, role: &str) -> u32 {
        self.file.get("roles").get(role).str().and_then(|id| central::row_of(id)).map_or(0, |row| club_comp_record(row as u32))
    }
}

/// The nations of the player's files that go in the table: the ones this database has, the game's own left out.
unsafe fn made() -> Vec<Made> {
    if !central::any() {
        return Vec::new();
    }
    let of_the_game: Vec<u32> = KEY_NATION_ROWS.iter().filter(|r| r.nation != 0).map(|r| read_u32(opt_start::nation(r.nation))).collect();
    let mut out: Vec<Made> = Vec::new();
    for (key, file) in super::central_store::nations() {
        if !central::edited(key) {
            continue;
        }
        if file.get("playable").bool() != Some(true) {
            if central::original(key).is_none() {
                central::announce(format!("central: {} is not \"playable\": its file does nothing", key));
            }
            continue;
        }
        match central::nation_row(&key["nation:".len()..]) {
            None => central::announce(format!("central: {}: the database has no such nation", key)),
            Some(row) if of_the_game.contains(&row) || out.iter().any(|m| m.row == row) => central::announce(format!("central: {}: the game has the nation already", key)),
            Some(row) => out.push(Made { key, file, row }),
        }
    }
    out.sort_by_key(|m| m.key); // the same order in every career with the same files
    out.truncate((KEY_ROWS_MAX - ORIGINAL_ROWS) as usize);
    out
}

/// Finds the nations of ours and says how many rows they take (`key_nation_build_table`).
pub(crate) unsafe fn count() -> u32 {
    let mut rows = locked(&ROWS);
    *rows = made();
    GENERATION.fetch_add(1, Relaxed);
    rows.len() as u32
}

pub(crate) fn generation() -> u32 {
    GENERATION.load(Relaxed)
}

/// The nations of ours in the order of their rows: the key of each file and the nation's row in the database.
pub(crate) fn ours() -> Vec<(&'static str, u32)> {
    locked(&ROWS).iter().map(|m| (m.key, m.row)).collect()
}

/// Writes the season's days, with the years given, as the parts and the dates of a row.
unsafe fn write_season(entry: u32, start: Day, made: &Made, years: [i32; 2]) {
    for ((day, month, weekday), year, parts) in [(start, years[0], KEY_NATION_RECORD_START_DAY), (made.end(), years[1], KEY_NATION_RECORD_END_DAY)] {
        write_u16(entry + parts, day);
        write_u8(entry + parts + 2, month);
        write_u16(entry + parts + 3, year as u16);
        write_u16(entry + parts + 5, weekday as u16);
    }
    set_key_nation_season_dates(entry);
}

/// The rows of the nations of ours, as `key_nation_build_table` writes the original's (the table is clear).
pub(crate) unsafe fn write_rows() {
    for (k, made) in locked(&ROWS).iter().enumerate() {
        let entry = key_row((ORIGINAL_ROWS + (k as u32)) as i32);
        write_usize(entry, read_usize(G_NATION_TABLE) + made.row as u32 * nation::SIZE);
        write_usize(entry + 8, create_competitions as *const () as u32);
        write_u32(entry + key_nation_record::SPLIT_SEASON_FLAG, !made.calendar_year() as u32);
        write_usize(entry + KEY_NATION_CUP, made.role("main_cup"));
        write_usize(entry + KEY_NATION_LEAGUE_CUP, made.role("league_cup"));
        write_u16(entry + key_nation_record::SEASON_END_DAY, end_day(made));
        // a career that starts in the nation starts with its next season: of next year for one of the calendar year
        write_season(entry, made.first_start(), made, made.years(read_u16(G_CURRENT_DATE_YEAR) as i32 + made.calendar_year() as i32));
        central::announce(format!("central: {} is a playable nation (row {})", made.key, ORIGINAL_ROWS + (k as u32)));
    }
}

/// The name of the choice of the lower divisions of the nation in row `nation`, when its file gives one
/// (`lower_divisions_name`), in the language of the game.
pub(crate) unsafe fn lower_divisions_name(nation: u32) -> Option<String> {
    if !central::any() {
        return None;
    }
    let key = central_store::edited_keys().into_iter().find(|key| key.strip_prefix("nation:").and_then(central::nation_row) == Some(nation))?;
    cm0102_central::menu::text(central::file(key)?.get("lower_divisions_name"), central_gate::language()).map(str::to_string)
}

/// The day of the year the seasons turn over.
unsafe fn end_day(made: &Made) -> u16 {
    let (day, month, _) = made.day("end_day", (20, 5, -1));
    let mut date = [0u16; 4];
    exe::date_date_549f70(&mut date, day as u32, month as u32, opt_start::year_or("key_nation_build_table", 0x7d1, 0) as u32, u32::MAX);
    date[0]
}

/// The year a season of the calendar year starts in at the start of a career: the one of four weeks after the career's
/// first day (it starts four weeks before the season of the nation it is led from).
pub(crate) unsafe fn first_calendar_year() -> i32 {
    let mut date = [0u8; 8];
    exe::date_add_weeks(G_GAME_START_DATE, &mut date, 4);
    u16::from_le_bytes([date[2], date[3]]) as i32
}

/// The competitions of a row of ours, with the season's years and links: what `key_nation_create_comps` does for the
/// original's rows. The routine of the row, so the game calls it as the others (cdecl); it never stops the career: a
/// competition that cannot be held is left out, and the log says why.
unsafe extern "C" fn create_competitions(entry: u32) -> u32 {
    let k = (entry - key_table()) / KEY_NATION_RECORD_SIZE - ORIGINAL_ROWS;
    let Some(made) = locked(&ROWS).get(k as usize).cloned() else { return 1 };
    let saved = locked(&SAVED).iter().find(|(id, _)| *id == made.key).map(|(_, years)| *years);
    let years = saved.unwrap_or_else(|| made.years(if made.calendar_year() { first_calendar_year() } else { read_u16(G_CURRENT_DATE_YEAR) as i32 }));
    write_season(entry, made.start(), &made, years);
    let records = made.competitions();
    let list = exe::crt_calloc((records.len() as u32 * 4).max(4), 1);
    if list == 0 {
        show_error_at(central_play::source_file(), 31);
        return 0;
    }
    write_u32(entry + KEY_NATION_RECORD_COMP_COUNT, records.len() as u32);
    write_usize(entry + KEY_NATION_RECORD_COMPS, list);
    let mut held = Vec::new();
    for (slot, record) in records.iter().enumerate() {
        let comp = make(*record, years[0] as u32);
        write_usize(list + ((4 * slot) as u32), comp);
        if comp != 0 {
            held.push(*record);
        }
    }
    let row = KeyNationRecord(entry);
    row.set_season_end_day(end_day(&made));
    write_u16(entry + KEY_NATION_RECORD_SEASON_YEAR, years[0] as u16);
    row.set_season_spans_year(1);
    // the game reads the object of a cup linked here: only one that is held
    let link = |role: &str| Some(made.role(role)).filter(|record| held.contains(record)).unwrap_or(0);
    row.set_league_comp(link("super_cup"));
    write_usize(entry + KEY_NATION_CUP, link("main_cup"));
    write_usize(entry + KEY_NATION_LEAGUE_CUP, link("league_cup"));
    1
}

/// The object of a competition played from its file; 0 for one that is not, or that cannot be held (the log says why).
pub(crate) unsafe fn make(record: u32, year: u32) -> u32 {
    let Some(class) = central::class_of(record) else {
        central::announce(format!("central: {} is not played from its file", central::id_of(record).unwrap_or_default()));
        return 0;
    };
    let p = exe::crt_operator_new(class.size as u32);
    if p == 0 { 0 } else { central_play::whole((class.construct)(p, central_foreign::year_of(record, year), record)) }
}

/// The competitions of the career's files that a row of the game's own gets after its own: the new ones that say the
/// nation (`identity.nation`), or the ones between nations of its continent or of the world, but the ones turned off. One
/// of the library that the original's list of the nation leaves out (Spain's Tercera) comes when the player's file of the
/// nation lists it.
pub(crate) unsafe fn added(entry: u32) -> Vec<u32> {
    use super::central_data::{played_between, played_in};
    let comps = match read_usize(entry) {
        0 => played_between((entry - key_table()) / KEY_NATION_RECORD_SIZE),
        nation => played_in(read_u32(nation)),
    };
    let lists = |nation: Option<Arc<Json>>, id: &str| nation.is_some_and(|f| f.get("competitions").arr().iter().any(|c| c.str().or(c.get("id").str()) == Some(id)));
    let left_out = |c: &DataComp| c.file.at("identity.nation").str().map(|n| format!("nation:{n}")).is_some_and(|key| !lists(central::original(&key), c.id) && lists(central::file(&key), c.id));
    comps.into_iter().filter(|c| central::original(c.id).is_none() || left_out(c)).map(|c| c.record).collect()
}

/// Whether the nation in a row of the database has a row of ours in the key nation table.
pub(crate) fn is_ours(nation: u32) -> bool {
    locked(&ROWS).iter().any(|m| m.row == nation)
}

/// Whether the seasons of a nation of ours are of the calendar year.
pub(crate) fn of_the_calendar(nation: u32) -> bool {
    locked(&ROWS).iter().any(|m| m.row == nation && m.calendar_year())
}

/// Whether the season of a row is to move on, on its turnover day in the year `now`: the original asks for another year
/// than the season's start, and so moves one that is still ahead too (a career led from a nation of the calendar year
/// starts with next year's).
pub(crate) fn is_behind(row: u32, start: u16, now: u16) -> bool {
    if row < ORIGINAL_ROWS { start != now } else { start < now }
}

/// The seasons of the nations of ours in a career that another version saved (`central_foreign`), whose competitions alone say them: `season`, the
/// year of the one a nation's row is in.
pub(crate) unsafe fn go_on(season: impl Fn(u32) -> Option<i32>) {
    let years = made().into_iter().filter_map(|m| Some((m.key.to_string(), m.years(season(m.row)?)))).collect();
    *locked(&SAVED) = years;
}

/// A new career, or the start of a load: no season is saved yet.
pub(crate) fn forget() {
    locked(&SAVED).clear();
}

/// Before the `*.tmp` files are packed: the years of the seasons of the nations of ours, in `our_nations.tmp`; a career
/// without them has no such file. False when it could not be written.
pub(crate) unsafe fn to_save(temporary: *const u8) -> bool {
    let years = |k: u32| {
        let entry = key_row((ORIGINAL_ROWS + k) as i32);
        Json::from(vec![(read_u16(entry + KEY_NATION_RECORD_START_YEAR) as i64).into(), (read_u16(entry + KEY_NATION_RECORD_END_YEAR) as i64).into()])
    };
    let seasons: Vec<Json> = locked(&ROWS).iter().enumerate().map(|(k, m)| object([("nation", m.key.into()), ("years", years(k as u32))])).collect();
    let file = save_file(temporary, c"our_nations.tmp");
    let _ = std::fs::remove_file(&file); // another save's
    if !seasons.is_empty() && std::fs::write(file, Json::from(seasons).text()).is_err() {
        linha("central: our_nations.tmp could not be written: the career is not saved");
        return false;
    }
    true
}

/// After the `*.tmp` files are unpacked.
pub(crate) unsafe fn from_save(temporary: *const u8) {
    let read = std::fs::read(save_file(temporary, c"our_nations.tmp")).ok().and_then(|text| Json::read(&text).ok());
    let of = |s: &Json| Some((s.get("nation").str()?.to_string(), [s.get("years").arr().first()?.int()? as i32, s.get("years").arr().get(1)?.int()? as i32]));
    *locked(&SAVED) = read.iter().flat_map(|r| r.arr()).filter_map(of).collect();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_season_of_a_nation_by_its_file() {
        let nation = |season: &str| Made { key: "nation:x", row: 0, file: Arc::new(Json::parse(&format!(r#"{{"season": {}}}"#, season)).unwrap()) };
        let split = nation(r#"{"start": "10/07", "start_weekday": "tue", "end": "24/05"}"#);
        assert_eq!((split.start(), split.end(), split.years(2001)), ((10, 6, 1), (24, 4, -1), [2001, 2002]));
        let calendar = nation(r#"{"start": "12/04", "end": "31/10", "calendar_year": true}"#);
        assert_eq!((calendar.years(2001), calendar.calendar_year()), ([2001, 2001], true));
        // over the new year, and dates that are none
        assert_eq!(nation(r#"{"start": "22/03", "end": "06/01", "calendar_year": true}"#).years(2001), [2001, 2002]);
        assert_eq!((nation(r#"{"start": "31/02"}"#).start(), nation("{}").end()), ((24, 6, 5), (14, 4, 5)));
        // the original's rows move on whenever the years differ, ours only when behind
        assert_eq!([(34, 2002, 2001), (35, 2002, 2001), (35, 2001, 2002), (35, 2002, 2002)].map(|(k, s, n)| is_behind(k, s, n)), [true, false, true, false]);
    }
}
