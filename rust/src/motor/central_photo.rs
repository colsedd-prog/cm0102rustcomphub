//! What a career keeps of the database by row number, written by name in `foto.txt`, in the game's folder, on the first day
//! of a new or loaded career (`CM_CENTRAL_FOTO=1`) or on the day asked for (`=AAAA-MM-DD`): who is in charge of each national team, its rivals, the histories of
//! the competitions and of the awards, and where each club plays. The ones of a career with competitions and nations of the
//! hub's have to be the ones of a career without them (tools/central/foto.py compares two).
use super::central_names::text;
use super::*;
use std::fmt::Write;

/// The award history row: its award, the year and the three placed, each with a first name, a second name, the person and
/// one number more.
const AWARD_HISTORY_ROW: u32 = 0x3a;

/// A record's name, when the address is one of the table's.
unsafe fn name(at: u32, table: u32, count: u32, size: u32) -> Option<String> {
    let k = at.checked_sub(read_usize(table)).filter(|d| d % size == 0)? / size;
    (k < read_i32(count).max(0) as u32).then(|| text(at + 4))
}

unsafe fn club(at: u32) -> String {
    name(at, G_CLUB_TABLE, G_CLUB_COUNT, club::SIZE).unwrap_or_else(|| "-".to_string())
}

unsafe fn competition(at: u32) -> String {
    name(at, G_CLUB_COMP_TABLE, G_CLUB_COMP_COUNT, 0x6b).unwrap_or_else(|| "-".to_string())
}

/// A person: the number and the name.
unsafe fn person(at: u32) -> String {
    if at.checked_sub(read_usize(G_STAFF_TABLE)).is_none_or(|d| d % staff::SIZE != 0 || d / staff::SIZE >= read_i32(G_STAFF_COUNT).max(0) as u32) {
        return "-".to_string();
    }
    let mut out = [0u8; 200];
    exe::database_format_staff_name(at, out.as_mut_ptr() as u32, out.len() as u32, 1); // first name and surname
    format!("{} {}", read_i32(at), out.iter().take_while(|c| **c != 0).map(|c| *c as char).collect::<String>())
}

/// Writes it once for each career of the session, on its first day or on the day asked for.
pub(crate) unsafe fn take() {
    static LAST: AtomicU32 = AtomicU32::new(0);
    let career = central_store::generation() + 1;
    if !crate::win::ambiente("CM_CENTRAL_FOTO") || LAST.load(Relaxed) == career {
        return;
    }
    let [day, year] = *(G_CURRENT_DATE as *const [u16; 2]);
    if crate::simulation::interpret(&crate::win::texto_ambiente("CM_CENTRAL_FOTO")).is_some_and(|asked| (year, day) < asked) {
        return;
    }
    LAST.store(career, Relaxed);
    let mut out = String::new();
    let clubs = |k: u32| read_usize(G_CLUB_TABLE) + k * club::SIZE;
    let all = read_i32(G_CLUB_COUNT).max(0) as u32;
    let teams = 2 * read_i32(G_NATION_COUNT).max(0) as u32; // two for each nation, after the clubs
    for p in (0..read_i32(G_STAFF_COUNT).max(0) as u32).map(|k| read_usize(G_STAFF_TABLE) + k * staff::SIZE) {
        if read_usize(p + staff::NATIONAL_JOB) != 0 {
            let _ = writeln!(out, "job\t{}\t{}", person(p), club(read_usize(p + staff::NATIONAL_JOB)));
        }
    }
    for (n, c) in (all.saturating_sub(teams)..all).map(clubs).enumerate() {
        let rivals = [club::RIVAL1, club::RIVAL2, club::RIVAL3].map(|r| club(read_usize(c + r)));
        let _ = writeln!(out, "team\t{} {}\t{}\t{}", n, club(c), person(read_usize(c + club::MANAGER)), rivals.join(", "));
    }
    for (table, count) in [(G_CLUB_COMP_HISTORY_TABLE, G_CLUB_COMP_HISTORY_COUNT), (G_NATION_COMP_HISTORY_TABLE, G_NATION_COMP_HISTORY_COUNT)] {
        for r in (0..read_i32(count).max(0) as u32).map(|k| read_usize(table) + k * 0x1a) {
            let placed = [comp_history_row::CHAMPION, comp_history_row::RUNNER_UP, comp_history_row::THIRD_PLACE].map(|at| club(read_usize(r + at)));
            let _ = writeln!(out, "history\t{} {}\t{}", competition(read_usize(r + 4)), read_i16(r + 8), placed.join(", "));
        }
    }
    for r in (0..read_i32(G_STAFF_COMP_HISTORY_COUNT).max(0) as u32).map(|k| read_usize(G_STAFF_COMP_HISTORY_TABLE) + k * AWARD_HISTORY_ROW) {
        let award = read_usize(r + 4);
        let placed = [0x12, 0x22, 0x32].map(|at| person(read_usize(r + at)));
        let _ = writeln!(out, "award\t{} {}\t{}", if award == 0 { "-".to_string() } else { text(award + 4) }, read_i16(r + 8), placed.join(", "));
    }
    for c in (0..all.saturating_sub(teams)).map(clubs) {
        let _ = writeln!(out, "club\t{} {}\t{}, last {}", read_i32(c), club(c), competition(read_usize(c + club::DIVISION)), competition(read_usize(c + club::LAST_DIVISION)));
    }
    let path = std::env::current_exe().map(|p| p.with_file_name("foto.txt")).unwrap_or_else(|_| "foto.txt".into());
    let done = std::fs::write(path, &out);
    linha(&format!("central photo: {} lines{}", out.lines().count(), done.err().map_or(String::new(), |e| format!(", not written: {}", e))));
}
