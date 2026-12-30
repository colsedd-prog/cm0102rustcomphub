//! Rust Tweaks options: the regens' intake, ages and names (the tweaks.cfg keys of the Fornada, Idades and Nomes tabs,
//! and age_15..age_26; their spec, range and default in the Tweaks' configurador/src/chaves.rs).
//! Value 0 is always the Tweaks DLL without the line, the original game; a number's list starts with that value.
//! The code sits in the game's routines (player_regen.rs, database.rs, game.rs, setup.rs, news.rs) and calls the
//! functions below; docs/OPTIONS.md says where each key went in.
use super::*;
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

pub(crate) static OPTIONS: &[GameOption] = &[
    // Fornada (src/regens/fornada.rs)
    GameOption { key: "intake", label: "Intake (new career)", choices: OFF_ON },
    GameOption { key: "intake_per_club", label: "Intake: regens per club", choices: &["3", "1", "2", "4", "5", "6", "8", "10", "15", "20"] },
    GameOption { key: "intake_day", label: "Intake: day", choices: &["Each nation's season end", "1 July", "1 January"] },
    GameOption { key: "intake_clubs", label: "Intake: clubs", choices: &["Playable leagues", "Background leagues too"] },
    GameOption { key: "intake_news", label: "Intake: inbox message", choices: &["On", "Off"] },
    GameOption { key: "intake_news_numbers", label: "Intake message: CA and PA", choices: OFF_ON },
    GameOption { key: "retire_day", label: "Retirement day", choices: &["Game's", "24 Jun", "1 Aug", "24 Dec"] },
    // Idades (src/regens/idades.rs, ca_minimo.rs and the unattached patch of lib.rs)
    GameOption { key: "ages", label: "Regen ages", choices: &["Original", "Table"] },
    GameOption { key: "younger_from_age", label: "Younger: from age", choices: &["22", "14", "15", "16", "17", "18", "19", "20", "21", "23", "24", "25", "26", "27", "28", "29", "30", "31", "32", "33", "34", "35"] },
    GameOption { key: "younger_by", label: "Younger: years less", choices: &["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15"] },
    GameOption { key: "ages_out_of_game", label: "Ages: other nations", choices: &["Original draw", "The table too"] },
    GameOption { key: "ca_cap_skip", label: "No CA cap: young %", choices: &["0.5", "0", "0.1", "0.25", "1", "2", "3", "5"] },
    GameOption { key: "regen_ca_min", label: "Regen's minimum CA", choices: &["0", "30", "40", "50", "60", "70", "80", "90", "100", "110", "120"] },
    GameOption { key: "contest_max_age", label: "Contest max age", choices: &["18", "14", "15", "16", "17", "19", "20", "21", "22", "23", "24", "25"] },
    GameOption { key: "unattached", label: "Who goes to the contest", choices: &["Original", "Clubless only w/o room"] },
    // the age table (age_NN = chance; the CA cap of each age stays the original's, AGE_CAPS)
    GameOption { key: "age_15", label: "Age 15: chance", choices: &["0.0025", "0", "0.04", "1", "5", "10", "15", "20", "30"] },
    GameOption { key: "age_16", label: "Age 16: chance", choices: &["16.67", "0", "1", "5", "10", "15", "20", "25", "30", "40"] },
    GameOption { key: "age_17", label: "Age 17: chance", choices: &["29.11", "0", "5", "10", "15", "20", "25", "35", "40"] },
    GameOption { key: "age_18", label: "Age 18: chance", choices: &["29.11", "0", "5", "10", "15", "20", "25", "35", "40"] },
    GameOption { key: "age_19", label: "Age 19: chance", choices: &["12.44", "0", "1", "5", "10", "15", "20", "25", "30"] },
    GameOption { key: "age_20", label: "Age 20: chance", choices: &["12.44", "0", "1", "5", "10", "15", "20", "25", "30"] },
    GameOption { key: "age_21", label: "Age 21: chance", choices: &["0.04", "0", "0.01", "0.1", "1", "5", "10"] },
    GameOption { key: "age_22", label: "Age 22: chance", choices: &["0.04", "0", "0.01", "0.1", "1", "5", "10"] },
    GameOption { key: "age_23", label: "Age 23: chance", choices: &["0.04", "0", "0.01", "0.1", "1", "5", "10"] },
    GameOption { key: "age_24", label: "Age 24: chance", choices: &["0.04", "0", "0.01", "0.1", "1", "5", "10"] },
    GameOption { key: "age_25", label: "Age 25: chance", choices: &["0.04", "0", "0.01", "0.1", "1", "5", "10"] },
    GameOption { key: "age_26", label: "Age 26: chance", choices: &["0.04", "0", "0.01", "0.1", "1", "5", "10"] },
    // Nomes (src/regens/nomes.rs)
    GameOption { key: "regen_names", label: "New people's names", choices: &["Original (above 100)", "The nation's own"] },
    GameOption { key: "regen_names_min", label: "Own names from", choices: &["20", "1", "5", "10", "15", "25", "30", "40", "50", "75", "100", "101"] },
];

/// The label of the value chosen for option `$key`; a number's labels are the numbers themselves.
macro_rules! chosen {
    ($key:literal) => {{
        static INDEX: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
        let k = *INDEX.get_or_init(|| option_index($key));
        options()[k as usize].choices[option_value(k) as usize]
    }};
}

fn number(label: &str) -> f64 {
    label.parse().unwrap_or(0.0)
}

// ---- Ages (idades.rs) ----

/// The ages of the table: 14 to 35, as the Tweaks' (`age_14` and `age_27`..`age_35` are 0 there and not options here).
const FIRST_AGE: u32 = 14;
/// The CA cap of each age from 14 (−1: none), the original's (the Tweaks' `teto_da_idade` default).
const AGE_CAPS: [i16; 22] = [80, 80, 80, 80, 100, 110, 110, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1];

/// ages = Table.
pub(crate) fn ages_on() -> bool {
    option_on!("ages")
}

/// The chance of each age from 14 (`age_15`..`age_26`; the others 0).
fn age_weights() -> [f64; 22] {
    let chosen = [
        chosen!("age_15"), chosen!("age_16"), chosen!("age_17"), chosen!("age_18"), chosen!("age_19"), chosen!("age_20"),
        chosen!("age_21"), chosen!("age_22"), chosen!("age_23"), chosen!("age_24"), chosen!("age_25"), chosen!("age_26"),
    ];
    let mut w = [0.0; 22];
    for (k, c) in chosen.iter().enumerate() {
        w[k + 1] = number(c).max(0.0);
    }
    w
}

/// An age from the table, by the game's draw: the weights as integers of up to 60000 in all (the draw's 16-bit
/// branch); no weight at all, 17 (the original's most common age). The Tweaks' `idade_da_tabela`.
unsafe fn table_draw() -> u32 {
    let w = age_weights();
    let sum: f64 = w.iter().sum();
    if sum <= 0.0 {
        return 17;
    }
    let ints: Vec<i32> = w.iter().map(|p| (p / sum * 60000.0).round() as i32).collect();
    let total: i32 = ints.iter().sum();
    if total <= 0 {
        return 17;
    }
    let mut x = exe::utils_random(total);
    for (k, &p) in ints.iter().enumerate() {
        if x < p {
            return FIRST_AGE + (k as u32);
        }
        x -= p;
    }
    17
}

/// petermf23's younger regens: `younger_by` years less from `younger_from_age` (never under 14).
fn younger(age: u32) -> u32 {
    let (from, by) = (number(chosen!("younger_from_age")) as i32, number(chosen!("younger_by")) as i32);
    if by > 0 && age as i32 >= from { (age as i32 - by).max(FIRST_AGE as i32) as u32 } else { age }
}

/// In `regenerate_as_youth_player`'s big-nation branch (0x7ac597..0x7ac6f6, the age by random(10000) and the CA
/// caps): with ages = Table, the age from the table (younger rule applied) and that age's CA cap, skipped
/// `ca_cap_skip`% of the times. None: the original block.
pub(crate) unsafe fn table_age(f: PlayerSheet) -> Option<i8> {
    if !ages_on() {
        return None;
    }
    let age = younger(table_draw());
    let cap = AGE_CAPS[(age - FIRST_AGE) as usize];
    if cap >= 0 && f.current_ability() > cap && (exe::utils_random(10000) as f64) >= number(chosen!("ca_cap_skip")) * 100.0 {
        f.set_current_ability(cap);
    }
    fixed!("option ages", "regen age {} from the table (CA {})", age, f.current_ability());
    Some(age as i8)
}

/// In the small-nation branch (nations not in the game with fewer than 350 people, 0x7abeb1): with ages = Table and
/// `ages_out_of_game` = table, the age from the table; with only the younger rule, the original draw made younger.
/// Otherwise the original draw (`original`). The CA formula by age that follows is the original's.
pub(crate) unsafe fn out_of_game_age(original: impl FnOnce() -> i8) -> i8 {
    let table = option_on!("ages_out_of_game");
    if !ages_on() || (!table && number(chosen!("younger_by")) == 0.0) {
        return original();
    }
    let age = younger(if table { table_draw() } else { original() as u32 });
    fixed!("option ages", "regen age {} (nation not in the game, {})", age, if table { "table" } else { "original draw" });
    age as i8
}

/// The contest's age cut (0x7ace69, "under 19"): `contest_max_age` + 1 with ages = Table.
pub(crate) fn contest_cut() -> i8 {
    if ages_on() { number(chosen!("contest_max_age")) as i8 + 1 } else { 0x13 }
}

/// unattached = only_if_no_room (the Tweaks' nops at 0x7ace6a and 0x7ace89): every youngster of a nation in the game
/// goes to the contest, at any age and without the 1-in-4 draw.
pub(crate) fn unattached_only_if_no_room() -> bool {
    option_on!("unattached")
}

/// regen_ca_min (ca_minimo.rs, after the regen queue's call 0x7a664f): a regen born below the minimum CA rises to it,
/// the PA at least the same, and the reputations come from the new CA as `regenerate_as_youth_player` does
/// (0x7d + random(750) + CA × 15; the current one + random(50)).
pub(crate) unsafe fn regen_ca_min(p: u32) {
    let min = number(chosen!("regen_ca_min")) as i16;
    if min <= 0 || p == 0 {
        return;
    }
    let f = Staff(p).player();
    if f.is_null() || f.current_ability() >= min {
        return;
    }
    let (ca, pa) = (f.current_ability(), f.potential_ability());
    f.set_current_ability(min);
    f.set_potential_ability(pa.max(min));
    let home = 0x7d + exe::utils_random(0x2ee) + min as i32 * 15;
    f.set_home_reputation(home.min(10000) as i16);
    f.set_current_reputation((home + exe::utils_random(0x32)).min(10000) as i16);
    fixed!("option regen_ca_min", "regen {:#x}: CA {} -> {}, PA {} -> {}", p, ca, min, pa, f.potential_ability());
}

/// The regen queue's call (0x7a664f): the youth regen and, after it, `regen_ca_min`. The queue and the intake's
/// births go through here.
pub(crate) unsafe fn youth_regen(this: u32, p: u32) {
    exe::player_regen_regenerate_as_youth_player(this, p);
    regen_ca_min(p);
}

// ---- Names (nomes.rs) ----

/// regen_names = own: the fewest names a nation needs to draw from its own (`regen_names_min`); None = the original's
/// rule (only above 100).
pub(crate) fn own_names_from() -> Option<i32> {
    option_on!("regen_names").then(|| number(chosen!("regen_names_min")) as i32)
}

// ---- Retirement day (fornada.rs, `aposentar`) ----

/// In `add_retirement` (0x7a8510), on the incoming record: the retirement date (+0x10 day, +0x12 year) becomes the
/// `retire_day` of this year, or of the next when the day has passed; the game retires when today passes the date, so
/// day N is written as N − 1.
pub(crate) unsafe fn retire_day(record: u32) {
    let n: i32 = match option_value!("retire_day") {
        1 => 174,
        2 => 212,
        3 => 358,
        _ => return,
    };
    let (today, year) = (read_i16(G_CURRENT_DATE) as i32, read_i16(G_CURRENT_DATE_YEAR) as i32);
    let target = if today < n { year } else { year + 1 };
    let (day, y) = if n == 0 { (364, target - 1) } else { (n - 1, target) };
    write_u16(record + 0x10, day as u16);
    write_u16(record + 0x12, y as u16);
    fixed!("option retire_day", "person {} retires on day {} of {}", read_i32(record), day + 1, y);
}

// ---- The intake (fornada.rs) ----

pub(crate) fn intake_on() -> bool {
    option_on!("intake") && per_club() > 0
}

fn per_club() -> i32 {
    number(chosen!("intake_per_club")) as i32
}

/// The intake's reserve of people asked at the career's creation (the Tweaks' `RESERVA`); the game gives what fits in
/// the slack of the database trim.
const RESERVE: i32 = 50_000;
/// The reserve created in this session (new career): ids [start, end).
static CREATED: Mutex<(u32, u32)> = Mutex::new((0, 0));
/// During the release: the contest picks no club for the youngsters of the guarantee's nations.
static HOLD: AtomicBool = AtomicBool::new(false);
/// The year of the last release on a fixed day, in this session.
static LAST_YEAR: AtomicI32 = AtomicI32::new(-1);
/// The nations (ids) whose season ended and that have not had their intake yet (intake_day = season end).
static PENDING: Mutex<Vec<u32>> = Mutex::new(Vec::new());

/// Another career, or an earlier day of this one: neither was of it.
pub(crate) fn forget() {
    LAST_YEAR.store(-1, Relaxed);
    PENDING.lock().unwrap().clear();
}

/// In `trim_resize_tables` (the `ftol` at 0x525f8c): the virtual staff the game makes plus the reserve, within the
/// slack of the old counts (people kept + extra + 0x52d ≤ the old count, the same for the player sheets and the
/// preferences, whose counts are still the old ones here). The reserve rows are the first `k` virtual rows made (from
/// the end of the table backwards).
pub(crate) unsafe fn intake_reserve(extra: i32, old_count: i32, kept: i32, players: i32, prefs: i32) -> i32 {
    if !intake_on() {
        return extra;
    }
    let room = (old_count - kept - 0x52d - extra).min(read_i32(G_PLAYER_DATA_COUNT) - players - extra).min(read_i32(0xae2370) - prefs - extra).max(0);
    let k = RESERVE.min(room);
    let end = (kept + extra + k - 16) as u32;
    *CREATED.lock().unwrap() = (end - k as u32, end);
    linha(&format!("intake: reserve of {} people created with the career (asked {}, room {}; the game's own extra {}; ids {}..{})", k, RESERVE, room, extra, end - k as u32, end));
    extra + k
}

/// The 79-byte record's status byte of person `id` (bit 0x40 regen, bits 0x30 retirement).
unsafe fn status(id: u32) -> *mut u8 {
    (read_usize(G_STAFF_STATE_TABLE) + staff_state::SIZE * id + staff_state::STATUS_FLAGS) as *mut u8
}

/// The person `id` (pointer).
unsafe fn person(id: u32) -> u32 {
    read_usize(G_STAFF_TABLE) + staff::SIZE * id
}

/// A youngster: a person with a player sheet and no club.
unsafe fn free(p: u32) -> bool {
    Staff(p).club_job().is_null() && !Staff(p).player().is_null()
}

/// Before `game_run_to_start_date` (0x829fd9): the reserve goes to sleep, retired (bits 0x30 = 0x20), without a club
/// and outside the regen queue.
pub(crate) unsafe fn intake_reserve_to_sleep() {
    let (start, end) = core::mem::take(&mut *CREATED.lock().unwrap());
    if end <= start {
        return;
    }
    let mut n = 0;
    for id in start..end {
        let p = person(id);
        if read_usize(p) == id && free(p) {
            *status(id) = (*status(id) & 0xcf) | 0x20;
            n += 1;
        }
    }
    linha(&format!("intake: {} of {} reserve people put to sleep (retired, outside the regen queue)", n, end - start));
}

/// The nation (pointer) gets the intake: a playable league (bit 1 of `nation::LEAGUE_SELECTED`) or, with
/// intake_clubs = background too, a background one (bit 0).
unsafe fn in_guarantee(nation: u32) -> bool {
    nation != 0 && read_u8(nation + nation::LEAGUE_SELECTED) & if option_on!("intake_clubs") { 3 } else { 2 } != 0
}

/// In `regenerate_as_youth_player`, instead of the contest (0x7acea2) and the nation's list (0x7acf4f): during the
/// release, a youngster of the guarantee's nations gets no club there (the quota hands him out afterwards).
pub(crate) unsafe fn intake_holds(p: Staff) -> bool {
    opt_grey_signing::making() || HOLD.load(Relaxed) && in_guarantee(p.nation().addr())
}

/// Whether a person of the database was made by the game, by the mark of his record.
pub(crate) unsafe fn is_regen(p: Staff) -> bool {
    *status(read_usize(p.addr())) & staff_state_status_flags::REGEN_MARK != 0
}

/// One more in the regen queue, now: the least known old player with no club retires by the game's own routine (`process_due_retirement`), for the queue
/// is empty most of the year.
unsafe fn retire_one(this: u32) {
    let transfers = read_usize(G_TRANSFER_MANAGER);
    let mut old: Vec<(i16, u32)> = (0..read_usize(G_STAFF_COUNT)).filter(|id| *status(*id) & 0x30 == 0).map(|id| Staff(person(id)))
        .filter(|p| free(p.addr()) && p.non_player().is_null() && p.national_job().is_null() && !p.nation().is_null() && p.age() as i8 >= 32)
        .map(|p| (p.player().current_reputation(), p.addr())).collect();
    old.sort_unstable();
    // (one may become a coach as he retires, and leaves nobody spare)
    for (_, p) in old.into_iter().filter(|(_, p)| !player_regen_is_on_shortlist(Staff(*p)) && exe::player_regen_is_retirement_pending(this, *p) == 0 && exe::transfer_manager_is_player_under_offer(transfers, *p, 0) == 0 && !opt_club_agents::is_going(Staff(*p))).take(10) {
        let mut entry = [0u8; retirement_entry::SIZE as usize];
        let e = RetirementEntry(entry.as_mut_ptr() as u32);
        write_usize(e.addr(), read_usize(p));
        e.set_reason(0x10);
        e.set_club_id(u32::MAX);
        add_retirement(this, e.addr());
        let last = read_usize(this + player_regen_fields::RETIREMENTS) + (read_usize(this + player_regen_fields::RETIREMENT_COUNT) - 1) * retirement_entry::SIZE;
        process_due_retirement(this, last, p, &mut [0; 3]);
        if read_i32(this + player_regen_fields::REGEN_QUEUE_COUNT) > 0 {
            fixed!("option grey_signing", "person {} retires today, for one more in the regen queue", read_i32(p));
            return;
        }
    }
}

/// A spare person of the database is born again with the sheet given, for option grey_signing, and whether he was of the regen queue: a
/// dormant one of the intake or else the head of the queue, with the first sheet of the pool, which costs the career a regen; with nobody
/// in it, an old player with no club retires (`retire_one`). `None`: nobody is spare, or the routine did not take him.
pub(crate) unsafe fn spare_person_reborn(sheet: &[u8; 70], nation: Nation) -> Option<(Staff, bool)> {
    let this = read_usize(G_PLAYER_REGEN);
    if this == 0 || nation.is_null() {
        return None;
    }
    let pool = this + player_regen_fields::PLAYER_DATA_POOL_COUNT;
    let dormant = sleepers(this).first().copied();
    let queued = || (read_i32(this + player_regen_fields::REGEN_QUEUE_COUNT) > 0 && read_i32(pool) > 0).then(|| read_usize(read_usize(this + player_regen_fields::REGEN_QUEUE)));
    if dormant.is_none() && queued().is_none() {
        retire_one(this);
    }
    let id = match dormant {
        Some(p) => read_usize(p),
        None => queued().filter(|id| *id < read_usize(G_STAFF_COUNT))?,
    };
    let p = Staff(person(id));
    if *status(id) & 0x30 == 0 || !p.club_job().is_null() {
        return None;
    }
    let row = if dormant.is_some() { read_usize(p.player().addr()) } else { read_usize(read_usize(this + player_regen_fields::PLAYER_DATA_POOL)) };
    let his = read_usize(G_PLAYER_DATA_TABLE) + 70 * row;
    core::ptr::copy_nonoverlapping(sheet.as_ptr().add(4), (his + 4) as *mut u8, 66);
    if dormant.is_some() {
        pool_push_front(this, row, read_usize(nation.addr()));
    }
    let before = read_usize(pool);
    youth_regen(this, p.addr());
    if dormant.is_none() {
        remove_entry(this, player_regen_fields::REGEN_QUEUE, 12, id);
    }
    (read_usize(pool) < before && p.club_job().is_null() && p.player().addr() == his).then_some((p, dormant.is_none()))
}

/// One born again who found no place: he waits as the dormant do.
pub(crate) unsafe fn back_to_sleep(p: Staff) {
    let at = status(read_usize(p.addr()));
    *at = *at & 0xcf | 0x20;
}

/// After `FinanceTable::end_season_for_nation` (0x59cdd0, at 0x5d5ea2) with intake_day = season end: the nation waits
/// for the next regen queue. Before the start date (the career's set-up runs every nation's season) nothing.
pub(crate) unsafe fn intake_season_end(entry: u32) {
    if !intake_on() || option_value!("intake_day") != 0 {
        return;
    }
    let start: [u16; 4] = core::array::from_fn(|k| read_u16(G_GAME_START_DATE + ((2 * k) as u32)));
    if before_start_date(&start) {
        return;
    }
    let nation = read_usize(entry);
    let id = if nation != 0 { read_usize(nation) } else { 0 };
    let mut pending = PENDING.lock().unwrap();
    if id != 0 && !pending.contains(&id) {
        pending.push(id);
    }
}

/// The day loop's regen queue (0x5cda7a): with the intake on, the queue runs with its count zeroed (no births; the
/// spare coaches go on), then, on intake day, the release.
pub(crate) unsafe fn intake_regen_queue(this: u32) {
    let queue: unsafe extern "thiscall" fn(u32) = core::mem::transmute(0x7a65d0u32 as usize);
    if !intake_on() {
        return queue(this);
    }
    let n = read_usize(this + player_regen_fields::REGEN_QUEUE_COUNT);
    write_usize(this + player_regen_fields::REGEN_QUEUE_COUNT, 0);
    queue(this);
    write_usize(this + player_regen_fields::REGEN_QUEUE_COUNT, n);
    let (day, year) = (read_i16(G_CURRENT_DATE) as i32, read_i16(G_CURRENT_DATE_YEAR) as i32);
    let fixed_day = match option_value!("intake_day") {
        0 => None,
        1 => Some(181),
        _ => Some(0),
    };
    match fixed_day {
        None => {
            let pending = core::mem::take(&mut *PENDING.lock().unwrap());
            if !pending.is_empty() {
                release(this, &|id| pending.contains(&id));
            }
            // the nations outside the key-nation table: on day 181
            if day == 181 && LAST_YEAR.swap(year, Relaxed) != year {
                let key: Vec<u32> = (0..key_rows()).map(|i| read_usize(key_table() + 72 * i)).filter(|&n| n != 0).map(|n| read_usize(n)).collect();
                release(this, &|id| !key.contains(&id));
            }
        }
        Some(d) => {
            if day == d && LAST_YEAR.swap(year, Relaxed) != year {
                release(this, &|_| true);
            }
        }
    }
}

/// The squad places taken (`club::SQUAD`, 50).
unsafe fn squad(c: u32) -> u32 {
    (0..50).filter(|&k| read_usize(c + club::SQUAD + 4 * k) != 0).count() as u32
}

/// The sleeping reserve: retired (bits 0x30 = 0x20), no club, with a player sheet, outside the regen queue and below
/// the human managers.
unsafe fn sleepers(this: u32) -> Vec<u32> {
    let queue: HashSet<u32> = (0..read_usize(this + player_regen_fields::REGEN_QUEUE_COUNT))
        .map(|k| read_usize(read_usize(this + player_regen_fields::REGEN_QUEUE) + 12 * k)).collect();
    (0..read_usize(G_STAFF_COUNT).saturating_sub(16))
        .filter(|&id| *status(id) & 0x30 == 0x20 && !queue.contains(&id))
        .map(|id| person(id))
        .filter(|&p| read_usize(p) == (p - read_usize(G_STAFF_TABLE)) / staff::SIZE && free(p))
        .collect()
}

/// The entry {sheet, nation, 0, −1} at the front of the player data pool, growing by 250 as `add_player_data_to_pool`.
unsafe fn pool_push_front(this: u32, sheet: u32, nation: u32) {
    let at = player_regen_fields::PLAYER_DATA_POOL;
    let (mut v, q, mut cap) = (read_usize(this + at), read_usize(this + at + 4), read_usize(this + at + 8));
    if q >= cap {
        cap += 250;
        v = exe::crt_realloc(v, (cap * 16) as u32);
        write_usize(this + at, v);
        write_usize(this + at + 8, cap);
    }
    core::ptr::copy(v as *const u8, (v + 16) as *mut u8, (q * 16) as usize);
    write_i32(v, sheet as i32);
    write_i32(v + 4, nation as i32);
    write_i32(v + 8, 0);
    write_i32(v + 12, -1);
    write_usize(this + at + 4, q + 1);
}

/// Moves the pool entries of the chosen nations (+4 the nation id) to the front, in the same order; returns how many.
unsafe fn pool_to_front(this: u32, of_nation: &dyn Fn(u32) -> bool) -> u32 {
    let at = player_regen_fields::PLAYER_DATA_POOL;
    let (v, q) = (read_usize(this + at), read_usize(this + at + 4));
    let mut entries: Vec<[u8; 16]> = (0..q).map(|k| *((v + 16 * k) as *const [u8; 16])).collect();
    let nation = |e: &[u8; 16]| u32::from_le_bytes([e[4], e[5], e[6], e[7]]) as u32;
    entries.sort_by_key(|e| !of_nation(nation(e))); // stable: the chosen first
    let n = entries.iter().take_while(|e| of_nation(nation(e))).count();
    for (k, e) in entries.iter().enumerate() {
        *((v + ((16 * k) as u32)) as *mut [u8; 16]) = *e;
    }
    (n as u32)
}

/// Removes the entry with dword `key` from a game vector (base at `this+at`, count at `this+at+4`, `size` bytes each);
/// the last slot gets −1 and zeros, as `process_regen_queue` leaves the queue.
unsafe fn remove_entry(this: u32, at: u32, size: u32, key: u32) {
    let (v, q) = (read_usize(this + at), read_usize(this + at + 4));
    let Some(k) = (0..q).find(|&k| read_usize(v + size * k) == key) else { return };
    core::ptr::copy((v + size * (k + 1)) as *const u8, (v + size * k) as *mut u8, (size * (q - k - 1)) as usize);
    core::ptr::write_bytes((v + size * (q - 1)) as *mut u8, 0, size as usize);
    write_i32(v + size * (q - 1), -1);
    write_usize(this + at + 4, q - 1);
}

/// The queued regens are born now, the first `n` pool entries, each by the queue's call (`youth_regen`), whatever the
/// queue date. Returns how many were born and the youngsters without a club (those with one go to `arrived`).
unsafe fn born_from_queue(this: u32, n: u32, arrived: &mut HashMap<u32, Vec<u32>>) -> (u32, Vec<u32>) {
    let pool = this + player_regen_fields::PLAYER_DATA_POOL_COUNT;
    let goal = read_usize(pool).saturating_sub(n);
    let (mut born, mut youngsters) = (0, Vec::new());
    while read_usize(this + player_regen_fields::REGEN_QUEUE_COUNT) > 0 && read_usize(pool) > goal {
        let id = read_usize(read_usize(this + player_regen_fields::REGEN_QUEUE));
        if id < read_usize(G_STAFF_COUNT) {
            let p = person(id);
            let before = read_usize(pool);
            youth_regen(this, p);
            if read_usize(pool) < before {
                born += 1;
                if free(p) {
                    youngsters.push(p);
                } else {
                    arrived.entry(Staff(p).club_job().addr()).or_default().push(p);
                }
            }
        }
        remove_entry(this, player_regen_fields::REGEN_QUEUE, 12, id);
    }
    (born, youngsters)
}

/// The main position of a player (goalkeeper, defender, midfielder, forward: the highest rating); of one who is only a coach by now, the
/// midfielder's.
unsafe fn position(p: u32) -> u32 {
    let f = Staff(p).player().addr();
    if f == 0 {
        return 2;
    }
    ([0xf, 0x11, 0x13, 0x15].iter().enumerate().max_by_key(|&(_, &o)| read_i8(f + o)).map(|(i, _)| i).unwrap_or(2) as u32)
}

/// A new regen of nation `nation` from reserve person `p`: his sheet becomes the mix of `a`'s and one of `same`'s
/// (`a`'s positions and feet, each attribute from one of the two, the PA drawn between theirs); the sheet goes to the
/// front of the pool and the queue's call makes the regen. True when one was born.
unsafe fn make_regen(this: u32, p: u32, nation: u32, a: u32, same: &[u32]) -> bool {
    let b = Staff(if same.is_empty() { a } else { same[exe::utils_random(same.len() as i32) as u32 as usize] }).player().addr();
    let a = Staff(a).player().addr();
    let sheet = Staff(p).player().addr();
    let id = read_usize(sheet);
    core::ptr::copy_nonoverlapping(a as *const u8, sheet as *mut u8, 70);
    write_usize(sheet, id);
    write_u8(sheet + 4, 0); // squad number
    write_u8(sheet + 0x45, 10); // morale
    for o in 0x1b..=0x44u32 {
        // the feet (+0x30 left, +0x3b right) stay the first's, as the positions
        if o != 0x30 && o != 0x3b && exe::utils_random(2) == 1 {
            write_u8(sheet + o, read_u8(b + o));
        }
    }
    let (pa_a, pa_b) = ((read_i16(a + 7) as i32).clamp(1, 200), (read_i16(b + 7) as i32).clamp(1, 200));
    let (lo, hi) = (pa_a.min(pa_b), pa_a.max(pa_b));
    write_i16(sheet + 7, (lo + exe::utils_random(hi - lo + 1)) as i16);
    pool_push_front(this, id, read_usize(nation));
    let pool = this + player_regen_fields::PLAYER_DATA_POOL_COUNT;
    let before = read_usize(pool);
    youth_regen(this, p);
    read_usize(pool) < before
}

// The curve the intake hands the youngsters out by is the contest's (the Tweaks' `peso_na_fornada`: the Disputa tab's
// parameters, `opt_tweaks_contest::contest_weight`, even with `rule` off), without season_cap and squad_limit (the
// quota is the limit) and only the clubs that pass the contest's filters with a squad under 50.

/// The Basque youngster (first or second nation the Basque Country).
unsafe fn basque(p: u32) -> bool {
    let e = |n: u32| n != 0 && read_usize(n) == read_usize(KEY_NATION_PAYS_BASQUE);
    e(read_usize(p + staff::NATION)) || e(read_usize(p + staff::SECOND_NATION))
}

/// The B team of another club (`club_get_linked_b_team`: has a partner and is not the A team).
unsafe fn b_team(c: u32) -> bool {
    let mut is_a = 0u32;
    exe::club_get_linked_b_team(c, &mut is_a, 1) != 0 && is_a == 0
}

/// The contest's filters: not a foreigner (a Basque is not one in Spain), not a B team, not a Basque at a club that
/// does not take Basques, may approach him.
// ponytail: the same filters as opt_tweaks_contest's private `eligible`; share it if a third user appears.
unsafe fn eligible(p: u32, c: u32) -> bool {
    let nation = read_usize(c + club::NATION);
    let spanish = nation != 0 && read_usize(nation) == read_usize(KEY_NATION_SPAIN) && basque(p);
    if (exe::database_is_staff_foreign(p, nation, 1) != 0 && !spanish) || b_team(c) {
        return false;
    }
    let id = read_usize(c);
    if basque(p) && ![0x9d0120u32, 0x9d0134, 0x9d0128, 0x9d01a0, 0x9d0124].iter().any(|&g| read_usize(g) == id) && exe::database_is_basque_club(c) == 0 {
        return false;
    }
    can_club_bid(p, c)
}

/// The club plays a competition that runs in the game (its division in `G_COMP_OBJECT_TABLE`).
unsafe fn in_competition(c: u32) -> bool {
    let comp = read_usize(c + club::DIVISION);
    comp != 0 && read_usize(read_usize(G_COMP_OBJECT_TABLE) + 4 * read_usize(comp)) != 0
}

/// The contest's parameters for the intake: no season cap, and the squad room does not weigh (limit 50, exponent 0).
fn intake_rules() -> opt_tweaks_contest::ContestRules {
    let mut r = opt_tweaks_contest::contest_rules();
    r.squad_limit = 50.0;
    r.squad_exp = 0.0;
    r.season_cap = 0.0;
    r
}

/// The club's weight for the youngster; None: the club cannot take him (filters, or a full squad).
unsafe fn weight(r: &opt_tweaks_contest::ContestRules, p: u32, c: u32, surprise: bool) -> Option<f64> {
    if !eligible(p, c) || squad(c) >= 50 {
        return None;
    }
    let f = Staff(p).player();
    Some(opt_tweaks_contest::contest_weight(r, f.potential_ability() as f64, f.current_ability() as f64, c, squad(c) as i32, surprise))
}

/// Draws a club by the curve's weight among `clubs`; no positive weight among the eligible ones: one of them evenly.
unsafe fn draw_club(p: u32, clubs: &[u32]) -> Option<u32> {
    let r = intake_rules();
    let surprise = r.surprise > 0.0 && (exe::utils_random(10000) as f64) < r.surprise * 100.0;
    let mut weights: Vec<(u32, f64)> = clubs.iter().filter_map(|&c| weight(&r, p, c, surprise).map(|x| (c, x))).collect();
    if weights.is_empty() {
        return None;
    }
    let sum: f64 = weights.iter().map(|x| x.1).sum();
    if sum <= 0.0 {
        return Some(weights[exe::utils_random(weights.len() as i32) as u32 as usize].0);
    }
    let uniform = ((exe::utils_random(0x8000) as u32) << 15 | exe::utils_random(0x8000) as u32) as f64 / (1u32 << 30) as f64;
    let mut x = uniform * sum;
    let last = weights.pop().map(|x| x.0);
    for (c, w) in weights {
        x -= w;
        if x < 0.0 {
            return Some(c);
        }
    }
    last
}

/// Signs `p` for `c`; true when he is there.
pub(crate) unsafe fn sign(p: u32, c: u32) -> bool {
    exe::player_regen_sign_for_club(p, c);
    Staff(p).club_job().addr() == c
}

/// The intake of the chosen nations (`of_nation`, by nation id); the Tweaks' `soltar` (PESSOAS_NOVAS.md, "O desenho
/// final"): the quota of each club, the queue born at once, the missing ones made from the reserve, the hand-out from
/// the highest PA down, the leftovers to the nation's normal contest, and the message.
unsafe fn release(this: u32, of_nation: &dyn Fn(u32) -> bool) {
    let total = (read_i32(G_CLUB_COUNT) - 2 * read_i32(G_NATION_COUNT)).max(0) as u32;
    let all: Vec<u32> = (0..total).map(|i| read_usize(G_CLUB_TABLE) + club::SIZE * i).collect();
    // 1. the quota: the competition clubs of the guarantee's nations, but the B teams; intake_per_club up to the room
    let clubs: Vec<u32> = all.iter().copied().filter(|&c| {
        let n = read_usize(c + club::NATION);
        n != 0 && of_nation(read_usize(n)) && in_guarantee(n) && in_competition(c) && !b_team(c)
    }).collect();
    let level: HashMap<u32, i32> = clubs.iter().map(|&c| (c, squad_level(c))).collect();
    let mut quota: HashMap<u32, i32> = clubs.iter().map(|&c| (c, per_club().min(50 - squad(c) as i32).max(0))).collect();
    let no_room: Vec<u32> = clubs.iter().copied().filter(|c| quota[c] == 0).collect();
    let mut by_nation: HashMap<u32, Vec<u32>> = HashMap::new();
    for &c in &clubs {
        by_nation.entry(read_usize(c + club::NATION)).or_default().push(c);
    }
    // HashMap order differs from run to run: the nations go in a fixed order (the draws follow it)
    let mut nations: Vec<u32> = by_nation.keys().copied().collect();
    nations.sort_unstable();
    // 2. the day's regens: the nations' queue born at once, the contest held for the guarantee's
    let mut arrived: HashMap<u32, Vec<u32>> = HashMap::new();
    HOLD.store(true, Relaxed);
    let k = pool_to_front(this, of_nation);
    let (from_queue, born) = born_from_queue(this, k, &mut arrived);
    let today: HashSet<u32> = born.iter().copied().collect();
    let nation_of = |p: u32| read_usize(p + staff::NATION);
    let mut group: HashMap<u32, Vec<u32>> = HashMap::new();
    for &p in &born {
        if free(p) && by_nation.contains_key(&nation_of(p)) {
            group.entry(nation_of(p)).or_default().push(p);
        }
    }
    // the free regens up to 21 left from earlier intakes (not with an agreed contract pending: no club may bid for him)
    let mut free_before = 0;
    for id in 0..read_usize(G_STAFF_COUNT).saturating_sub(16) {
        let p = person(id);
        if !today.contains(&p) && free(p) && read_i8(p + staff::AGE) <= 21 && *status(id) & 0x70 == 0x40 && by_nation.contains_key(&nation_of(p))
            && exe::contract_manager_find_agreed_contract_offer(read_usize(G_CONTRACT_MANAGER), read_i32(p)) == 0
        {
            group.entry(nation_of(p)).or_default().push(p);
            free_before += 1;
        }
    }
    // 3. the missing ones: reserve people with a sheet mixed from two of the same position; the parents are the day's
    // regens of the nation (fewer than 50: the other nations' of the day too; still fewer: the nation's players of 30+)
    const MIN_PARENTS: u32 = 50;
    let mut reserve = sleepers(this);
    let all_today: Vec<u32> = born.iter().copied().filter(|&p| !Staff(p).player().is_null()).collect();
    let mut parents: HashMap<u32, Vec<u32>> = HashMap::new();
    for &p in &all_today {
        if by_nation.contains_key(&nation_of(p)) {
            parents.entry(nation_of(p)).or_default().push(p);
        }
    }
    let mut short: HashSet<u32> = HashSet::new();
    for &n in &nations {
        let own = parents.entry(n).or_default();
        if own.len() < (MIN_PARENTS as usize) {
            let had: HashSet<u32> = own.iter().copied().collect();
            own.extend(all_today.iter().copied().filter(|p| !had.contains(p)));
            if own.len() < (MIN_PARENTS as usize) {
                short.insert(n);
            }
        }
    }
    if !short.is_empty() {
        for id in 0..read_usize(G_STAFF_COUNT).saturating_sub(16) {
            let p = person(id);
            if short.contains(&nation_of(p)) && !Staff(p).player().is_null() && *status(id) & 0x30 == 0 && read_i8(p + staff::AGE) >= 30 && !today.contains(&p) {
                parents.entry(nation_of(p)).or_default().push(p);
            }
        }
    }
    let mut by_position: HashMap<(u32, u32), Vec<u32>> = HashMap::new();
    for (&n, l) in &parents {
        for &p in l {
            by_position.entry((n, position(p))).or_default().push(p);
        }
    }
    let mut created = 0;
    for &n in &nations {
        let missing = by_nation[&n].iter().map(|c| quota[c]).sum::<i32>() - group.get(&n).map_or(0, |g| g.len()) as i32;
        let Some(list) = parents.get(&n).filter(|x| !x.is_empty()) else { continue };
        // ponytail: up to 3 tries a place; the making can fail or come out in another nation
        let (mut made, mut tries) = (0, 0);
        while made < missing && tries < 3 * missing {
            tries += 1;
            let Some(p) = reserve.pop() else { break };
            let a = list[exe::utils_random(list.len() as i32) as u32 as usize];
            let same = by_position.get(&(n, position(a))).map(|v| v.as_slice()).unwrap_or(&[]);
            if make_regen(this, p, n, a, same) && free(p) {
                created += 1;
                if nation_of(p) == n {
                    made += 1;
                }
                if by_nation.contains_key(&nation_of(p)) {
                    group.entry(nation_of(p)).or_default().push(p);
                }
            }
        }
    }
    HOLD.store(false, Relaxed);
    // 4. the hand-out: from the highest PA down, each by the curve among the nation's clubs with quota left
    let (mut given, mut leftovers_signed, mut leftovers_free) = (0, 0, 0);
    for &n in &nations {
        let Some(mut g) = group.remove(&n) else { continue };
        g.sort_by_key(|&p| core::cmp::Reverse(read_i16(Staff(p).player().addr() + 7)));
        let cs = &by_nation[&n];
        for p in g {
            let open: Vec<u32> = cs.iter().copied().filter(|c| quota[c] > 0).collect();
            let mut placed = !open.is_empty() && draw_club(p, &open).is_some_and(|c| sign(p, c) && { *quota.get_mut(&c).unwrap() -= 1; arrived.entry(c).or_default().push(p); true });
            // the Basque clubs: when only they have quota left, the Spanish youngster gets the Basque second nation
            let open: Vec<u32> = cs.iter().copied().filter(|c| quota[c] > 0).collect();
            if !placed && !open.is_empty() && read_usize(n) == read_usize(KEY_NATION_SPAIN) && free(p) {
                let old = read_usize(p + staff::SECOND_NATION);
                write_usize(p + staff::SECOND_NATION, read_usize(G_NATION_TABLE) + nation::SIZE * read_usize(KEY_NATION_PAYS_BASQUE));
                placed = draw_club(p, &open).is_some_and(|c| sign(p, c) && { *quota.get_mut(&c).unwrap() -= 1; arrived.entry(c).or_default().push(p); true });
                if !placed {
                    write_usize(p + staff::SECOND_NATION, old);
                }
            }
            if placed {
                given += 1;
                continue;
            }
            // 5. the day's leftovers: the nation's normal contest among the clubs with room (any division); only a
            // youngster still without a club (at a human club sign_for_club may send him to the B team)
            if today.contains(&p) && free(p) {
                let of_n: Vec<u32> = all.iter().copied().filter(|&c| read_usize(c + club::NATION) == n).collect();
                if let Some(c) = draw_club(p, &of_n) {
                    sign(p, c);
                }
                if free(p) { leftovers_free += 1 } else { leftovers_signed += 1 }
            }
        }
    }
    // 6. the message: who arrived, and the no-room notice
    if option_value!("intake_news") == 0 {
        for &c in &clubs {
            if let Some(v) = arrived.get(&c).filter(|v| !v.is_empty()) {
                intake_news(c, level.get(&c).copied().unwrap_or(0), v);
            }
        }
        for &c in &no_room {
            intake_news(c, 0, &[]);
        }
    }
    if clubs.is_empty() && from_queue == 0 {
        return;
    }
    let missing: i32 = quota.values().sum();
    fixed!("option intake", "{}-{:03}: clubs {}, born from the queue {}, free regens up to 21 {}, created {}, given to clubs {}, missing {}, no room {}, leftovers signed {}, leftovers without a club {}, reserve left {}",
        read_i16(G_CURRENT_DATE_YEAR), read_i16(G_CURRENT_DATE), clubs.len(), from_queue, free_before, created, given, missing, no_room.len(), leftovers_signed, leftovers_free, reserve.len());
}

// ---- The intake's inbox message ----

/// Slot 2 of the news item (the quoted reply of a manager-to-manager message; no item has this id) and slot 20: the mark.
const MARK: u32 = 0x4e524f46; // "FORN"
const MARK2: u32 = 0x4b544e49; // "INTK"
/// Slots: 3..19 the short text (what the game shows without the option), 20 the mark, 21 how many, 22.. two per
/// youngster (id and the verdict).
const MAX_IN_MESSAGE: u32 = 14;

/// The squad's level: the average CA of the 11 best.
unsafe fn squad_level(c: u32) -> i32 {
    let mut cas: Vec<i32> = (0..50).map(|k| read_usize(c + club::SQUAD + 4 * k)).filter(|&p| p != 0 && !Staff(p).player().is_null())
        .map(|p| Staff(p).player().current_ability() as i32).collect();
    cas.sort_unstable_by(|a, b| b.cmp(a));
    cas.truncate(11);
    if cas.is_empty() { 0 } else { cas.iter().sum::<i32>() / cas.len() as i32 }
}

/// The band of the current level (0 ready .. 3 raw), by the distance to the squad's level.
fn now_band(ca: i32, level: i32) -> u32 {
    match ca - level {
        x if x >= -5 => 0,
        x if x >= -20 => 1,
        x if x >= -40 => 2,
        _ => 3,
    }
}

/// The band of the potential (0 one of the world's best .. 4 lower divisions).
fn potential_band(pa: i32) -> u32 {
    match pa {
        x if x >= 170 => 0,
        x if x >= 150 => 1,
        x if x >= 130 => 2,
        x if x >= 100 => 3,
        _ => 4,
    }
}

/// The phrase `key` in the game's language (English, Portuguese or Spanish; the others English).
// ponytail: the built-in phrases only; the Tweaks' intake_news.txt (to edit or translate them) when someone asks.
unsafe fn phrase(key: &str) -> &'static str {
    let i = read_i32(G_LANGLIB_LANGUAGE);
    let code: Vec<u8> = if (0..19).contains(&i) { c_string_bytes(read_usize(0x9eb244 + 4 * i as u32)) } else { Vec::new() };
    let l = if code.starts_with(b"POR") { 1 } else if code.starts_with(b"ESP") { 2 } else { 0 };
    let t: [&str; 3] = match key {
        "title" => ["Youth intake: {n} youngsters have arrived", "Fornada da base: {n} jovens chegaram", "Hornada de juveniles: llegaron {n} jóvenes"],
        "intro" => ["The youth coach has presented the youngsters joining the squad in this intake:", "O treinador da base apresentou os jovens que sobem para o elenco nesta fornada:", "El entrenador de las inferiores presentó a los jóvenes que suben a la plantilla en esta hornada:"],
        "player" => ["{name} ({age}, {position}): {now} and {potential}.", "{name} ({age} anos, {position}): {now} e {potential}.", "{name} ({age} años, {position}): {now} y {potential}."],
        "numbers" => ["(CA {ca}, PA {pa})", "(CA {ca}, PA {pa})", "(CA {ca}, PA {pa})"],
        "short" => ["Youth intake: {n} youngsters joined from the youth team.", "Fornada: {n} jovens chegaram da base.", "Hornada: {n} juveniles llegaron de la cantera."],
        "goalkeeper" => ["goalkeeper", "goleiro", "portero"],
        "defender" => ["defender", "zagueiro", "defensa"],
        "midfielder" => ["midfielder", "meio-campista", "centrocampista"],
        "forward" => ["forward", "atacante", "delantero"],
        "now_0" => ["is already ready for the first team", "já está pronto para o time principal", "ya está listo para el primer equipo"],
        "now_1" => ["could get chances in the first team soon", "pode ganhar chances no time principal em breve", "puede tener oportunidades en el primer equipo pronto"],
        "now_2" => ["needs a year or two in the youth team", "precisa de um ou dois anos na base", "necesita uno o dos años en las inferiores"],
        "now_3" => ["is still very raw and will take time", "ainda está muito cru, vai levar tempo", "todavía está muy verde, llevará tiempo"],
        "potential_0" => ["could become one of the best in the world", "pode virar um dos melhores do mundo", "puede llegar a ser uno de los mejores del mundo"],
        "potential_1" => ["has the potential to play for his country", "tem potencial para a seleção", "tiene potencial para la selección"],
        "potential_2" => ["could be a regular at a big club", "pode ser titular de um clube grande", "puede ser titular en un club grande"],
        "potential_3" => ["should make a career in the top flight", "deve fazer carreira na primeira divisão", "debería hacer carrera en primera división"],
        "potential_4" => ["is unlikely to go beyond the lower divisions", "dificilmente passará das divisões de baixo", "difícilmente pasará de las divisiones inferiores"],
        "no_room_title" => ["Youth intake: no youngsters this year", "Fornada da base: nenhum jovem este ano", "Hornada de juveniles: ningún juvenil este año"],
        "no_room" => ["The youth coach had youngsters ready to step up, but the squad is full (50 players), so none of them could join in this intake. Free some places before the next one.", "O treinador da base tinha jovens prontos para subir, mas o elenco está cheio (50 jogadores), e nenhum pôde chegar nesta fornada. Libere vagas antes da próxima.", "El entrenador de las inferiores tenía juveniles listos para subir, pero la plantilla está llena (50 jugadores) y ninguno pudo llegar en esta hornada. Libera plazas antes de la próxima."],
        _ => ["", "", ""],
    };
    t[l]
}

/// Latin-1, the game's text.
fn latin1(s: &str) -> Vec<u8> {
    s.chars().map(|c| if (c as u32) < 256 { c as u8 } else { b'?' }).collect()
}

/// Posts the news item: `NewsItem::NewsItem` (type 0x1388, a manager-to-manager message, important), the slots, and
/// `News::send_to_club_manager`, which delivers only to a human manager.
unsafe fn intake_news(c: u32, level: i32, youngsters: &[u32]) {
    let manager = read_usize(c + club::MANAGER);
    if manager == 0 || read_usize(manager) < read_usize(G_STAFF_COUNT).saturating_sub(16) || read_usize(0xb7431c) == 0 {
        return;
    }
    let mut item = [0u8; 0xe0];
    let it = item.as_mut_ptr() as u32;
    let new: unsafe extern "thiscall" fn(u32, u32, u32) -> u32 = core::mem::transmute(FN_NEWSITEM_NEWSITEM as usize);
    new(it, 0x1388, 1);
    let slot = |k: u32, v: u32| core::ptr::write_unaligned((it + 5 + 4 * k) as *mut u32, v);
    slot(0, read_u32(manager)); // from the manager himself (the title without the option)
    slot(1, 1); // private
    slot(2, MARK);
    let mut short = latin1(&if youngsters.is_empty() { phrase("no_room_title").to_string() } else { phrase("short").replace("{n}", &youngsters.len().to_string()) });
    short.truncate(67);
    core::ptr::copy_nonoverlapping(short.as_ptr(), (it + 5 + 4 * 3) as *mut u8, short.len());
    slot(20, MARK2);
    let n = youngsters.len().min(MAX_IN_MESSAGE as usize);
    slot(21, n as u32);
    for (i, &p) in youngsters.iter().take(n).enumerate() {
        let f = Staff(p).player();
        let (ca, pa) = (f.current_ability() as i32, f.potential_ability() as i32);
        slot((22 + 2 * i) as u32, read_u32(p));
        slot((23 + 2 * i) as u32, (ca.clamp(0, 255) as u32) | ((pa.clamp(0, 255) as u32) << 8) | (now_band(ca, level) << 16) | (potential_band(pa) << 24));
    }
    exe::news_send_to_club_manager(read_usize(0xb7431c), it, c);
    fixed!("option intake_news", "club {:#x}: {} youngsters", c, youngsters.len());
}

/// The intake's news item (type 0x1388 with both marks)?
unsafe fn ours(item: u32) -> bool {
    let slot = |k: u32| core::ptr::read_unaligned((item + 5 + 4 * k) as *const u32);
    option_on!("intake") && item != 0 && read_u32(item) == 0x1388 && slot(2) == MARK && slot(20) == MARK2
}

/// In `NewsItem::get_action_button` (0x782b70): the intake's message has no button (the manager-to-manager Reply has
/// no one to reply to). None: the original.
pub(crate) unsafe fn intake_news_button(item: u32, label: u32, handler: *mut u32) -> Option<u8> {
    if !ours(item) {
        return None;
    }
    if label != 0 {
        write_u8(label, 0);
    }
    if !handler.is_null() {
        *handler = 0;
    }
    Some(0)
}

/// In `NewsItem::write_text` (0x77bc80): the intake's message gets its full text in the game's language. False: the
/// original.
pub(crate) unsafe fn intake_news_text(item: u32, out: u32, body: u32) -> bool {
    if out == 0 || !ours(item) {
        return false;
    }
    let slot = |k: u32| core::ptr::read_unaligned((item + 5 + 4 * k) as *const u32);
    let n = (slot(21) as u32).min(MAX_IN_MESSAGE);
    let mut s: Vec<u8> = Vec::new();
    let mut links: Vec<(Vec<u8>, u32)> = Vec::new();
    if n == 0 {
        s = latin1(phrase(if body == 0 { "no_room_title" } else { "no_room" }));
    } else if body == 0 {
        s = latin1(&phrase("title").replace("{n}", &n.to_string()));
    } else {
        s.extend(latin1(phrase("intro")));
        const POSITIONS: [&str; 4] = ["goalkeeper", "defender", "midfielder", "forward"];
        for i in 0..n {
            let id = slot(22 + 2 * i) as u32;
            let verdict = slot(23 + 2 * i);
            if id >= read_usize(G_STAFF_COUNT) {
                continue;
            }
            let p = person(id);
            let mut buf = [0u8; 128];
            exe::database_format_staff_name(p, buf.as_mut_ptr() as u32, 120, 1);
            let name: Vec<u8> = buf.iter().copied().take_while(|&c| c != 0).collect();
            let (fca, fpa) = (((verdict >> 16) & 0xff).min(3), ((verdict >> 24) & 0xff).min(4));
            let mut line = phrase("player")
                .replace("{age}", &read_i8(p + staff::AGE).to_string())
                .replace("{position}", phrase(POSITIONS[position(p) as usize]))
                .replace("{now}", phrase(&format!("now_{}", fca)))
                .replace("{potential}", phrase(&format!("potential_{}", fpa)));
            if option_on!("intake_news_numbers") {
                line += " ";
                line += &phrase("numbers").replace("{ca}", &(verdict & 0xff).to_string()).replace("{pa}", &((verdict >> 8) & 0xff).to_string());
            }
            // the name comes from the game, already Latin-1: it goes in place of {name} unconverted
            s.extend(b"\n\n");
            let mut parts = line.split("{name}");
            s.extend(latin1(parts.next().unwrap_or("")));
            for rest in parts {
                s.extend(&name);
                s.extend(latin1(rest));
            }
            if !name.is_empty() {
                links.push((name, p));
            }
        }
    }
    s.push(0);
    exe::text_clear(out as *mut u32);
    exe::text_set_string(out, s.as_ptr());
    for (mut name, p) in links {
        name.push(0);
        exe::text_add_link(out, name.as_ptr(), 0x7d8, p); // 0x7d8: a person's link, as in the contract news
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_lists_start_with_the_tweaks_default_and_parse() {
        let defaults = [("intake_per_club", "3"), ("younger_from_age", "22"), ("younger_by", "0"), ("ca_cap_skip", "0.5"), ("regen_ca_min", "0"),
            ("contest_max_age", "18"), ("age_16", "16.67"), ("age_21", "0.04"), ("regen_names_min", "20")];
        for (key, default) in defaults {
            let o = OPTIONS.iter().find(|o| o.key == key).unwrap();
            assert_eq!(o.choices[0], default, "{}", key);
            assert!(o.choices.iter().all(|c| c.parse::<f64>().is_ok()), "{}", key);
        }
        assert!(OPTIONS.iter().all(|o| o.label.len() <= 28), "a label too long");
    }

    #[test]
    fn bands() {
        assert_eq!((now_band(60, 60), now_band(50, 60), now_band(30, 60), now_band(10, 60)), (0, 1, 2, 3));
        assert_eq!((potential_band(170), potential_band(150), potential_band(99)), (0, 1, 4));
    }
}
