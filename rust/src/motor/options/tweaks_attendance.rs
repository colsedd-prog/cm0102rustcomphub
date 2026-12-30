//! Rust Tweaks options: attendance and stadium (the tweaks.cfg keys of the Publico tab; their spec, range and default in the Tweaks' configurador/src/chaves.rs).
//! Value 0 is always the Tweaks DLL without the line, the original game; a number's list starts with that value.
//!
//! The Tweaks' src/publico.rs and src/jogo/estadio_crise.rs (docs/OPTIONS.md): with `attendance`
//! on, the match crowd (`match_attendance`, around `calculate_match_attendance` 0x85cba0 at the engine's call) and the
//! league's season-end average (`season_average`, around 0x5d6280 at the season pass); with `stadium` on, the season-end
//! stadium works (`stadium_works`, around `season_end_club_update` 0x59cfa0 at `fin_prm_end_season_for_nation`); with
//! `stadium_shrink` = No, `process_club_finance_events` (0x59ed70) closes no stand. Each wrapper calls our routine once,
//! as the Tweaks call the original; with the switch off it is only that call.
//! ponytail: the Tweaks keep the original-game floor and the full-season count in a `.publico` file next to the save;
//! here they live in memory (cleared by `free_game_data`), so after a load they start again from the current averages,
//! the Tweaks' own fallback without the file.
use super::*;
use std::collections::BTreeMap;
use std::sync::Mutex;

pub(crate) static OPTIONS: &[GameOption] = &[
    GameOption { key: "attendance", label: "Attendance: our rule", choices: OFF_ON },
    GameOption { key: "attendance_toward_real", label: "Avg toward real crowd %", choices: &["50", "0", "10", "25", "75", "100"] },
    GameOption { key: "attendance_per_place", label: "Each place worth %", choices: &["3", "0", "1", "2", "4", "5", "6", "8", "10"] },
    GameOption { key: "tradition_per_place", label: "Old crowd back/place %", choices: &["2.5", "0", "1", "2", "5", "7.5", "10"] },
    GameOption { key: "attendance_floor", label: "Original game's floor", choices: &["On", "Off"] },
    GameOption { key: "attendance_cap_weak", label: "Avg cap/level: level 1-7", choices: AVERAGE_CAPS },
    GameOption { key: "attendance_cap_mid", label: "Avg cap/level: level 8-12", choices: AVERAGE_CAPS },
    GameOption { key: "attendance_cap_strong", label: "Avg cap/level: level 13+", choices: AVERAGE_CAPS },
    GameOption { key: "weak_league_limit", label: "Cut/level: level 1-4", choices: &["None", "500", "1000", "1500", "2000", "3000", "5000"] },
    GameOption { key: "weak_league_keep", label: "Kept above the cut %", choices: &["20", "0", "10", "30", "50", "100"] },
    GameOption { key: "attendance_record", label: "Club record", choices: &["Real", "Fixed"] },
    GameOption { key: "pent_up_demand", label: "Left out to record %", choices: &["10", "0", "5", "15", "20", "30", "50"] },
    GameOption { key: "knockout_ceiling", label: "Knockout ceiling", choices: &["Stadium", "Record"] },
    GameOption { key: "title_race", label: "Big match by the table", choices: &["On", "Off"] },
    GameOption { key: "title_race_max", label: "Big match: last round %", choices: &["50", "0", "25", "75", "100", "150"] },
    GameOption { key: "title_race_top2", label: "Big match: 1st v 2nd %", choices: &["25", "0", "10", "50", "75", "100"] },
    GameOption { key: "stadium", label: "Stadium: our rule", choices: OFF_ON },
    GameOption { key: "stadium_seating_growth", label: "Seating adds capacity", choices: &["No", "Yes"] },
    GameOption { key: "stadium_reputation_trigger", label: "Expand by reputation", choices: &["No", "Yes"] },
    GameOption { key: "stadium_occupancy_min", label: "Full season: occupancy %", choices: &["92", "50", "60", "70", "75", "80", "85", "90", "95", "100"] },
    GameOption { key: "stadium_full_seasons", label: "Full seasons to expand", choices: &["2", "1", "3", "4", "5"] },
    GameOption { key: "stadium_occupancy", label: "Occupancy counts", choices: &["All", "League"] },
    GameOption { key: "stadium_reserve", label: "Cash the build keeps", choices: &["5250000", "0", "1000000", "2500000", "10000000", "20000000", "50000000"] },
    GameOption { key: "stadium_size", label: "Size of the build", choices: &["Demand", "Original"] },
    GameOption { key: "stadium_seat_cost", label: "Cost per new place", choices: &["Auto", "Original", "500", "1000", "1500", "2500", "3500"] },
    GameOption { key: "stadium_ceiling_zero", label: "No ceiling in database", choices: &["Demand", "Original"] },
    GameOption { key: "stadium_max", label: "Largest that expands", choices: &["125000", "30000", "50000", "75000", "100000", "150000", "200000"] },
    GameOption { key: "stadium_shrink", label: "Stand closed in a crisis", choices: &["Yes", "No"] },
];

/// The season average's caps, people per point of the division's level (the original: 2000, 3000 and 5000).
const AVERAGE_CAPS: &[&str] = &["None", "1000", "1500", "2000", "2500", "3000", "4000", "5000", "7500", "10000"];

/// The number chosen for option `$key` (its value's name; "None" and the names that are not numbers are 0).
macro_rules! number {
    ($key:literal) => {{
        static INDEX: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
        let k = *INDEX.get_or_init(|| option_index($key));
        options()[k as usize].choices[option_value(k) as usize].parse::<f64>().unwrap_or(0.0)
    }};
}

/// The rules of the Tweaks' `Publico` for the options chosen (attendance on: the league caps of the original are gone).
#[derive(Clone, Copy)]
struct Rules {
    record_real: bool,
    pent_up: f64,
    tradition: f64,
    knockout_stadium: bool,
    title_race: bool,
    toward_real: f64,
    per_place: f64,
    floor: bool,
    cap_weak: f64,
    cap_mid: f64,
    cap_strong: f64,
    weak_limit: f64,
    weak_keep: f64,
    race_max: f64,
    race_top2: f64,
    seating_grows: bool,
    reputation_trigger: bool,
    full_seasons: u32,
    occupancy_all: bool,
    size_demand: bool,
    /// 0 the original's, −1 `auto`, else per place
    seat_cost: f64,
    ceiling_demand: bool,
    max: i32,
    occupancy_min: f64,
    reserve: f64,
}

fn rules() -> Rules {
    Rules {
        record_real: option_value!("attendance_record") == 0,
        pent_up: number!("pent_up_demand") / 100.0,
        tradition: number!("tradition_per_place") / 100.0,
        knockout_stadium: option_value!("knockout_ceiling") == 0,
        title_race: option_value!("title_race") == 0,
        toward_real: number!("attendance_toward_real"),
        per_place: number!("attendance_per_place"),
        floor: option_value!("attendance_floor") == 0,
        cap_weak: number!("attendance_cap_weak"),
        cap_mid: number!("attendance_cap_mid"),
        cap_strong: number!("attendance_cap_strong"),
        weak_limit: number!("weak_league_limit"),
        weak_keep: number!("weak_league_keep"),
        race_max: number!("title_race_max"),
        race_top2: number!("title_race_top2"),
        seating_grows: option_on!("stadium_seating_growth"),
        reputation_trigger: option_on!("stadium_reputation_trigger"),
        full_seasons: number!("stadium_full_seasons") as u32,
        occupancy_all: option_value!("stadium_occupancy") == 0,
        size_demand: option_value!("stadium_size") == 0,
        seat_cost: match option_value!("stadium_seat_cost") {
            0 => -1.0,
            1 => 0.0,
            _ => number!("stadium_seat_cost"),
        },
        ceiling_demand: option_value!("stadium_ceiling_zero") == 0,
        max: number!("stadium_max") as i32,
        occupancy_min: number!("stadium_occupancy_min"),
        reserve: number!("stadium_reserve"),
    }
}

impl Rules {
    /// The Tweaks' `assume_obra`: some stadium rule differs from the original, so the build is decided here.
    fn takes_the_build(&self) -> bool {
        !self.reputation_trigger || self.full_seasons != 1 || self.occupancy_all || self.size_demand || self.seat_cost != 0.0
            || self.ceiling_demand || self.max != 125_000 || self.occupancy_min != 92.0 || self.reserve != 5_250_000.0
    }
}

/// A club's home matches this season, as the wrapper counted them.
#[derive(Default, Clone, Copy)]
struct Tally {
    matches: i32,
    demand: i64,
    /// league matches without the derby's and the big match's extra: the season average's target
    plain: i32,
    plain_crowd: i64,
}

/// What the Tweaks keep in the DLL, by club id: this season's tally, the one that ended (the stadium may come after the
/// league's average), the original game's average (the floor) and the full seasons in a row.
struct State {
    tally: BTreeMap<u32, Tally>,
    last: BTreeMap<u32, Tally>,
    shadow: BTreeMap<u32, i32>,
    full: BTreeMap<u32, u32>,
}
static STATE: Mutex<State> = Mutex::new(State { tally: BTreeMap::new(), last: BTreeMap::new(), shadow: BTreeMap::new(), full: BTreeMap::new() });

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// The game freed its data: the next career starts afresh.
pub(crate) fn forget() {
    let mut s = state();
    s.tally.clear();
    s.last.clear();
    s.shadow.clear();
    s.full.clear();
}

unsafe fn id(club: u32) -> u32 {
    read_u32(club) as u32
}

unsafe fn rival(a: u32, b: u32) -> bool {
    read_usize(a + club::RIVAL1) == b || read_usize(a + club::RIVAL2) == b || read_usize(a + club::RIVAL3) == b
}

/// The competition object of the database record `comp`, or 0.
unsafe fn comp_object(comp: u32) -> u32 {
    if comp == 0 || read_usize(G_COMP_OBJECT_TABLE) == 0 {
        return 0;
    }
    read_usize(read_usize(G_COMP_OBJECT_TABLE) + 4 * read_usize(comp))
}

/// The club's entry in the competition's statistics, or 0.
unsafe fn stats_entry(object: u32, club: u32) -> u32 {
    if object == 0 || read_usize(object + league::COMP_STATS) == 0 {
        return 0;
    }
    exe::comp_stats_find_club_entry(read_usize(object + league::COMP_STATS), club)
}

/// The match crowd: `exe::stadium_calculate_match_attendance(this, game, out)` with `attendance` on runs with the home
/// club's record and the stadium's capacity out of the way and returns the demand; the ceilings are set here: the record
/// in an ordinary match (× 1.5 in a derby, × the big match's factor), the stadium in a knockout tie
/// (`knockout_ceiling`), the away crowd up to 15% of the capacity. The original's cut of the leagues of level up to 4
/// goes (`weak_league_limit` puts one back); `attendance_record` Real: the record becomes the largest crowd that came;
/// `pent_up_demand`: the share of the demand above the record (up to the capacity) that becomes record.
pub(crate) unsafe fn match_attendance(this: u32, game: u32, out: u32) -> u32 {
    let original = || exe::stadium_calculate_match_attendance(this, game, out);
    if !option_on!("attendance") || game == 0 || out == 0 {
        return original();
    }
    let (home, away, est) = (read_usize(game + fixture::HOME_CLUB), read_usize(game + fixture::AWAY_CLUB), read_usize(game + fixture::STADIUM));
    // only at the home club's ground, off neutral ground; a stadium below 1,500 the original rewrites
    if home == 0 || away == 0 || est == 0 || read_u8(game + fixture::NEUTRAL_VENUE) != 0 || read_usize(home + club::STADIUM) != est || read_i32(est + stadium::CAPACITY) < 1500 {
        return original();
    }
    let r = rules();
    let cap = read_i32(est + stadium::CAPACITY);
    let record = read_i32(home + club::MAX_ATTENDANCE);
    let owner = read_u8(home + club::OWN_STADIUM);
    let comp = read_usize(game + fixture::COMPETITION);
    let level = if comp != 0 { read_i16(comp + competition::REPUTATION) as i32 } else { 0 };
    let in_league = comp != 0 && read_usize(home + club::DIVISION) == comp;
    write_i32(home + club::MAX_ATTENDANCE, 50_000_000);
    write_i32(est + stadium::CAPACITY, 50_000_000);
    if in_league && level <= 4 {
        write_u8(home + club::OWN_STADIUM, 0); // the weak leagues' cut is only for the ground's owner
    }
    let mut s = [0i32; 3];
    exe::stadium_calculate_match_attendance(this, game, s.as_mut_ptr() as u32);
    write_i32(home + club::MAX_ATTENDANCE, record);
    write_i32(est + stadium::CAPACITY, cap);
    write_u8(home + club::OWN_STADIUM, owner);
    opt_club_tickets::at_most(Fixture(game), cap); // option ticket_prices: the crowd at the regular price, for the gate
    let (mut demand, away_demand) = (s[1].max(0), s[2].max(0));
    let knockout = is_knockout(game, in_league);
    let derby = rival(home, away);
    if in_league && level <= 4 && r.weak_limit > 0.0 {
        let limit = (r.weak_limit * level.max(1) as f64) as i32;
        if demand > limit {
            demand = limit + ((demand - limit) as f64 * r.weak_keep / 100.0) as i32;
        }
    }
    let race = if r.title_race && in_league { title_race_factor(&r, comp_object(comp), home, away) } else { 1.0 };
    let demand = (demand as f64 * race) as i32;
    let ceiling = if knockout && r.knockout_stadium {
        cap
    } else if derby || race > 1.0 {
        (record as f64 * race * if derby { 1.5 } else { 1.0 }) as i32
    } else {
        record
    };
    let visitors = away_demand.min((cap as f64 * 0.15) as i32);
    let locals = demand.min(ceiling).min(cap - visitors).max(1);
    let total = locals + visitors;
    write_i32(out, total);
    write_i32(out + 4, locals);
    write_i32(out + 8, visitors);
    let mut new_record = record;
    if r.record_real && locals > new_record {
        new_record = locals;
    }
    let target = demand.min(cap);
    if r.pent_up > 0.0 && target > new_record {
        new_record += ((target - new_record) as f64 * r.pent_up) as i32;
    }
    if new_record != record {
        write_i32(home + club::MAX_ATTENDANCE, new_record);
    }
    {
        let mut st = state();
        let t = st.tally.entry(id(home)).or_default();
        t.matches += 1;
        t.demand += demand as i64;
        if in_league {
            // the league match counts toward the average without what the derby (× 1.5) and the big match added
            t.plain += 1;
            t.plain_crowd += (locals as f64 / (race * if derby { 1.5 } else { 1.0 }).max(1.0)) as i64;
        }
    }
    fixed!("option attendance", "club {} at home: demand {}, ceiling {}, crowd {} + {}, record {} -> {}, big match {:.2}", id(home), demand, ceiling, locals, visitors, record, new_record, race);
    total as u32
}

/// A knockout tie: a cup category (4 domestic cup, 5 league play-off, 6 final stage, 7/8 continental, 23 club world
/// cups) outside the home club's league, with a knockout round code (10 to 0xe1, variant 0 to 5), outside the groups
/// (prefix 0x418 to 0x426).
unsafe fn is_knockout(game: u32, in_league: bool) -> bool {
    let category = read_u8(game + fixture::CATEGORY);
    let prefix = read_u16(game + fixture::ROUND_PREFIX);
    let code = read_u16(game + fixture::ROUND_NAME) as i32;
    !in_league && matches!(category, 4..=8 | 23) && !(0x418..=0x426).contains(&prefix) && (10..=0xe1).contains(&code) && code % 10 <= 5
}

/// The big match by the table (`title_race`): both can still be champions (best position possible, +0x39 of the table
/// row, = 1). The factor grows with the season, 1 + max × played / the season's games, plus top2 with both in the
/// first two places.
unsafe fn title_race_factor(r: &Rules, object: u32, home: u32, away: u32) -> f64 {
    if object == 0 || read_usize(object + league::TABLE) == 0 {
        return 1.0;
    }
    let n = read_i16(object + league::CLUB_COUNT).max(0) as u32;
    let season = read_i16(object + league::GAMES_PER_CLUB) as f64;
    let (mut a, mut b) = (0u32, 0u32);
    for k in 0..n.min(200) {
        let row = read_usize(object + league::TABLE) + league_table_row::SIZE * k;
        if read_usize(row + league_table_row::CLUB) == home {
            a = row;
        } else if read_usize(row + league_table_row::CLUB) == away {
            b = row;
        }
    }
    if a == 0 || b == 0 || season <= 0.0 {
        return 1.0;
    }
    if read_u8(a + 0x39) != 1 || read_u8(b + 0x39) != 1 {
        return 1.0;
    }
    // the Tweaks read a word at +0x11 (played and won); the games played are its byte
    let played = read_u8(a + league_table_row::PLAYED).max(read_u8(b + league_table_row::PLAYED)) as f64;
    let mut f = 1.0 + r.race_max / 100.0 * (played / season).clamp(0.0, 1.0);
    if read_u8(a + league_table_row::POSITION) <= 2 && read_u8(b + league_table_row::POSITION) <= 2 {
        f += r.race_top2 / 100.0;
    }
    f
}

/// The league's season-end average (`season_pass::FN_UPDATE_AVERAGE_ATTENDANCE`, cdecl(league)). With `attendance`
/// on, the original runs on each club's shadow (the average the original game would have: the floor of a fall) and our
/// rule moves from the real average: `attendance_toward_real` % of the way to the season's real crowd of the plain
/// league matches, × (1 + `attendance_per_place` % × (predicted − final place, −5 to 5)); 2 places or more above the
/// prediction, `tradition_per_place` % per place of the way to the record; the caps per division level; between the
/// minimum (at least 500) and the record and capacity.
pub(crate) unsafe fn season_average(league: u32) {
    let original: unsafe extern "C" fn(u32) = core::mem::transmute(season_pass::FN_UPDATE_AVERAGE_ATTENDANCE as usize);
    if !option_on!("attendance") {
        return original(league);
    }
    let r = rules();
    // the sorted table: 0x76-byte entries, +0 club id, +5 home matches, +6 summed crowd, +0x72 predicted, +0x73 final
    let mut n = 0i32;
    let table = if read_usize(league + league::COMP_STATS) != 0 { exe::comp_stats_get_sorted_team_table(read_usize(league + league::COMP_STATS), 1, &mut n, 1000) } else { 0 };
    let n = if table != 0 { n.max(0) as u32 } else { 0 };
    struct Before {
        club: u32,
        average: i32,
        minimum: i32,
        predicted: i32,
        last: i32,
        matches: i32,
        crowd: i32,
    }
    let mut before = Vec::with_capacity(n as usize);
    for k in 0..n {
        let e = table + 0x76 * k;
        let c = read_usize(G_CLUB_TABLE) + club::SIZE * read_usize(e);
        before.push(Before {
            club: c,
            average: read_i32(c + club::ATTENDANCE),
            minimum: read_i32(c + club::MIN_ATTENDANCE),
            predicted: read_u8(e + comp_stats_club::FINAL_POSITION) as i32,
            last: read_u8(e + comp_stats_club::CURRENT_POSITION) as i32,
            matches: read_u8(e + comp_stats_club::HOME_MATCHES_PLAYED) as i32,
            crowd: read_i32(e + comp_stats_club::HOME_ATTENDANCE_TOTAL),
        });
    }
    // the original on the shadows: its result is the new shadow, the floor
    let mut st = state();
    for b in &before {
        let s = *st.shadow.entry(id(b.club)).or_insert(b.average);
        write_i32(b.club + club::ATTENDANCE, s);
    }
    drop(st);
    original(league);
    let mut st = state();
    let mut shadows = Vec::with_capacity(before.len());
    for b in &before {
        let s = read_i32(b.club + club::ATTENDANCE);
        shadows.push(s);
        st.shadow.insert(id(b.club), s);
        write_i32(b.club + club::ATTENDANCE, b.average);
    }
    let level = read_i16(read_usize(league + league::COMPETITION) + competition::REPUTATION) as i32;
    for (k, b) in before.iter().enumerate() {
        let c = b.club;
        let record = read_i32(c + club::MAX_ATTENDANCE);
        let est = read_usize(c + club::STADIUM);
        let cap = if est != 0 { read_i32(est + stadium::CAPACITY) } else { 0 };
        let t = st.tally.remove(&id(c)).unwrap_or_default();
        // the target: the real crowd of the plain league matches; without the wrapper's count (a save loaded during the
        // season), the league statistics'
        let real = if t.plain > 0 {
            (t.plain_crowd / t.plain as i64) as i32
        } else if b.matches > 0 {
            b.crowd / b.matches
        } else {
            b.average
        };
        let places = (b.predicted - b.last).clamp(-5, 5);
        let mut new = (b.average as f64 + (real - b.average) as f64 * r.toward_real / 100.0) * (1.0 + r.per_place / 100.0 * places as f64);
        if r.tradition > 0.0 && places >= 2 && (record as f64) > new {
            new += (r.tradition * places as f64).min(1.0) * (record as f64 - new);
        }
        let cap_per_level = if level <= 7 { r.cap_weak } else if level <= 12 { r.cap_mid } else { r.cap_strong };
        if cap_per_level > 0.0 {
            new = new.min(cap_per_level * level.max(1) as f64);
        }
        let mut ceiling = record;
        if cap > 0 {
            ceiling = ceiling.min(cap);
        }
        // the floor of a fall: what the original game would give, never below; who was already below it falls no more
        let mut new = new as i32;
        if r.floor && new < b.average {
            new = new.max(shadows[k].min(b.average));
        }
        let floor = b.minimum.max(500);
        let new = new.min(ceiling).max(floor.min(ceiling.max(500)));
        write_i32(c + club::ATTENDANCE, new);
        st.last.insert(id(c), t);
        fixed!("option attendance", "season end: club {} average {} -> {} (real {}, place {} for {}, original {})", id(c), b.average, new, real, b.last, b.predicted, shadows[k]);
    }
    if table != 0 {
        exe::crt_free(table);
    }
}

/// The club's average crowd this season and its matches: the league only, or every competition (by each one's
/// statistics, home matches and summed crowd).
unsafe fn season_crowd(c: u32, all: bool) -> (i32, i32) {
    let (mut matches, mut crowd) = (0i64, 0i64);
    let mut add = |object: u32| {
        let e = stats_entry(object, c);
        if e != 0 {
            matches += read_u8(e + comp_stats_club::HOME_MATCHES_PLAYED) as i64;
            crowd += read_i32(e + comp_stats_club::HOME_ATTENDANCE_TOTAL) as i64;
        }
    };
    if all {
        for k in 0..read_usize(G_CLUB_COMP_COUNT).min(10_000) {
            let object = read_usize(read_usize(G_COMP_OBJECT_TABLE) + 4 * k);
            if object != 0 {
                add(object);
            }
        }
    } else {
        add(comp_object(read_usize(c + club::DIVISION)));
    }
    (if matches > 0 { (crowd / matches) as i32 } else { 0 }, matches as i32)
}

/// The club's season-end finances (`exe::financetable_season_end_club_update(this, club)`). With `stadium` on:
/// `stadium_seating_growth` No keeps the seating conversion off the capacity; any other rule off the original takes the
/// build from the original (the ceiling equals the capacity during the call) and decides it here: eligible after
/// `stadium_full_seasons` seasons in a row above `stadium_occupancy_min` % (`stadium_occupancy`: every home match or the
/// league's), or by reputation (`stadium_reputation_trigger`); a build of the measured demand (`stadium_size`) up to the
/// database ceiling (none: the demand, `stadium_ceiling_zero`), a third of it and `stadium_max`, at
/// `stadium_seat_cost` per place, within the balance above `stadium_reserve`.
pub(crate) unsafe fn stadium_works(this: u32, c: u32) {
    let original = || exe::financetable_season_end_club_update(this, c);
    if !option_on!("stadium") {
        return original();
    }
    let r = rules();
    let takes = r.takes_the_build();
    let est = if c != 0 { read_usize(c + club::STADIUM) } else { 0 };
    if (r.seating_grows && !takes) || est == 0 || read_u8(c + club::OWN_STADIUM) == 0 || read_usize(c + club::DIVISION) == 0 {
        return original();
    }
    let (cap0, seats0, ceiling0) = (read_i32(est + stadium::CAPACITY), read_i32(est + stadium::SEATING_CAPACITY), read_i32(est + stadium::EXPANSION_CAPACITY));
    if !r.seating_grows {
        write_i32(est + stadium::SEATING_CAPACITY, cap0); // no standing places: no conversion
    }
    if takes {
        write_i32(est + stadium::EXPANSION_CAPACITY, cap0); // no room under the ceiling: the original builds nothing
    }
    original();
    let cap1 = read_i32(est + stadium::CAPACITY);
    if !r.seating_grows {
        let seats1 = read_i32(est + stadium::SEATING_CAPACITY);
        write_i32(est + stadium::SEATING_CAPACITY, if cap1 != cap0 { seats0 + (seats1 - cap0) } else { seats0 });
    }
    if !takes {
        return;
    }
    write_i32(est + stadium::EXPANSION_CAPACITY, ceiling0);
    let (crowd, matches) = season_crowd(c, r.occupancy_all);
    let occupancy = if cap0 > 0 { crowd as f64 / cap0 as f64 } else { 0.0 };
    let rep = read_i16(c + club::REPUTATION) as i32;
    let full = matches > 0 && occupancy * 100.0 >= r.occupancy_min;
    let mut st = state();
    let in_a_row = if full { st.full.get(&id(c)).copied().unwrap_or(0) + 1 } else { 0 };
    st.full.insert(id(c), in_a_row);
    let mut eligible = full && in_a_row >= r.full_seasons;
    if r.reputation_trigger && rep * 2 > cap0 && rep > 4250 {
        eligible = true;
    }
    // this season's tally (the stadium before the league's average) or the one that ended (after)
    let t = match st.tally.get(&id(c)).copied() {
        Some(t) => t,
        None => st.last.remove(&id(c)).unwrap_or_default(),
    };
    drop(st);
    fixed!("option stadium", "season end: club {} capacity {} -> {} in the original's part, occupancy {:.0}%, {} full seasons in a row", id(c), cap0, cap1, occupancy * 100.0, in_a_row);
    let demand = if t.matches > 0 { (t.demand / t.matches as i64) as i32 } else { (crowd as f64 * 1.1) as i32 };
    let mut a = 0u32;
    let fin = finance_of_parent_club(this, Club(c), &mut a);
    let balance = read_i64(fin.addr());
    let reserve = r.reserve as i64 - if fin_prm_is_human_club(Club(c)) != 0 { rep as i64 * 1000 } else { 0 };
    let professional = read_u8(c + club::PROFESSIONAL_STATUS) == 1;
    let unit = if r.seat_cost < 0.0 { auto_seat_cost() } else { r.seat_cost };
    if !eligible || balance <= reserve || cap0 > r.max {
        return;
    }
    let wanted = if r.size_demand {
        demand - cap0
    } else if balance > 20_000_000 {
        if professional { 16000 } else { 21000 }
    } else if professional {
        (balance as f64 * 0.1) as i32 / 125
    } else {
        (balance as f64 * 0.2) as i32 / 50
    };
    let ceiling = if ceiling0 > cap0 { ceiling0 } else if r.ceiling_demand { cap0 + wanted.max(0) } else { ceiling0 };
    let third = (ceiling / 3).max(5000);
    let mut places = wanted.min(ceiling - cap0).min(third).min(r.max - cap0);
    if unit > 0.0 {
        places = places.min(((balance - reserve) as f64 / unit) as i32);
    }
    places = places / 500 * 500;
    if places < 1000 {
        if !r.ceiling_demand && cap0 < 30000 && ceiling0 <= cap0 {
            write_i32(est + stadium::EXPANSION_CAPACITY, ceiling0 + 1500); // as the original
        }
        return;
    }
    // the cost: the option's per place, or the original's (professional: ((n/1000+1)×6000 + n) × 125; else (n + (n/1000+1)×1000) × 50)
    let cost = if unit > 0.0 {
        (places as f64 * unit) as i64
    } else if professional {
        (((places / 1000 + 1) * 6000 + places) as i64) * 125
    } else {
        ((places + (places / 1000 + 1) * 1000) as i64) * 50
    };
    write_i32(est + stadium::CAPACITY, cap0 + places);
    if professional {
        write_i32(est + stadium::SEATING_CAPACITY, read_i32(est + stadium::SEATING_CAPACITY) + places);
    }
    charge_expense(fin, finance::MONTH_GROUND_COSTS, finance::SEASON_GROUND_COSTS, cost.min(i32::MAX as i64) as i32);
    post_works_news(this, Club(c), places, if professional { 1 } else { 2 });
    fixed!("option stadium", "club {}: {} -> {} places for {} (occupancy {:.0}%, {} full seasons, demand {})", id(c), cap0, cap0 + places, cost, occupancy * 100.0, in_a_row, demand);
}

/// The `auto` cost per place: 1,500 in the 2001 database (a real build of the time, 1,000 to 3,500 pounds a place), in
/// proportion to the median cash of the database's clubs of reputation 8,000 or more (15.4 million in 2001's).
/// Computed once.
unsafe fn auto_seat_cost() -> f64 {
    static COST: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
    *COST.get_or_init(|| {
        let (base, n) = (read_usize(G_CLUB_TABLE), read_usize(G_CLUB_COUNT));
        let mut cash: Vec<i32> = (0..n.min(100_000)).map(|k| base + club::SIZE * k)
            .filter(|&c| read_i16(c + club::REPUTATION) >= 8000 && read_i32(c + club::CASH) > 0).map(|c| read_i32(c + club::CASH)).collect();
        cash.sort_unstable();
        let median = cash.get(cash.len() / 2).copied().unwrap_or(15_400_000);
        let v = (1500.0 * median as f64 / 15_400_000.0).clamp(100.0, 1e6);
        linha(&format!("option stadium_seat_cost auto: {:.0} per place (median cash of the {} clubs with reputation 8000+: {})", v, cash.len(), median));
        v
    })
}
