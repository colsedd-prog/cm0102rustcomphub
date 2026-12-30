//! The errors of the game that it goes on from: a line of the log, and no box in the way (`errors_in_log`).
//!
//! The game tells what it did not expect in a box with its version and the file and line of its source, and from most of
//! them it goes on as if nothing had happened. With the option on such an error is a line of `ddraw.log`: the day of the
//! game, what the box says and how many times it was said. A box that asks or explains something is shown as ever, and so
//! is the one before the game closes itself.
use super::*;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub(crate) static OPTIONS: &[GameOption] = &[GameOption { key: "errors_in_log", label: "Errors in the log only", choices: OFF_ON }];

/// How often each error was held back, and the last one with its hour.
#[derive(Default)]
struct Held {
    times: HashMap<String, u32>,
    last: Option<(String, Instant)>,
    closing: bool,
}

static HELD: Mutex<Option<Held>> = Mutex::new(None);

/// Whether what a box says is an error of the game's own source: "v3.9.68 Database..cpp 17353".
fn of_the_source(title: &str, text: &str) -> bool {
    title == "Error" && text.starts_with('v') && text.contains(".cpp ")
}

/// Whether a line of the log is due for the nth time of an error: the first five, then the 8th, the 16th, the 32nd...
fn told(times: u32) -> bool {
    times <= 5 || times.is_power_of_two()
}

/// In `gui_show_message_box`: whether the box is one of these errors, which then goes to the log and is not shown.
pub(crate) unsafe fn held_back(title: u32, text: u32) -> bool {
    if !option_on!("errors_in_log") {
        return false;
    }
    let said = central_names::text(text);
    let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
    let held = held.get_or_insert_with(Held::default);
    if held.closing || !of_the_source(&central_names::text(title), &said) {
        return false;
    }
    let times = held.times.entry(said.clone()).or_insert(0);
    *times += 1;
    if told(*times) {
        linha(&format!("error held back {}-{:03}: {} (time {}); the game goes on", read_u16(G_CURRENT_DATE + 2), read_u16(G_CURRENT_DATE), said, times));
    }
    held.last = Some((said, Instant::now()));
    true
}

/// In `game_fatal_cleanup`, before the game closes itself: the error it closes for, when it was held back a moment ago, is
/// shown after all.
pub(crate) unsafe fn give_back() {
    let last = HELD.lock().unwrap_or_else(|e| e.into_inner()).as_mut().and_then(|h| {
        h.closing = true;
        h.last.take()
    });
    if let Some((said, _)) = last.filter(|(_, at)| at.elapsed() < Duration::from_secs(5)) {
        linha(&format!("the game closes itself after: {}", said));
        if let Ok(text) = std::ffi::CString::new(said) {
            exe::gui_show_message_box(0x9870e0, text.as_ptr() as u32, 0);
        }
    }
}

// What the game was at, for the log of a fall: the competition whose day it was and the last match. Two numbers written as each
// begins, and nothing goes to the log while the game stands.

/// The rows, in the database, of the competition whose day it is, and of the competition and the two clubs of the match.
static AT: [AtomicI32; 4] = [const { AtomicI32::new(-1) }; 4];

/// The day of a competition begins (its record in the database).
pub(crate) unsafe fn at_the_day_of(competition: u32) {
    if competition != 0 {
        AT[0].store(read_i32(competition), Relaxed);
    }
}

/// A match is played (the fixture).
pub(crate) unsafe fn at_the_match(fixture: u32) {
    if fixture != 0 {
        AT[1..].iter().zip([fixture::COMP_ID, fixture::HOME_CLUB_ID, fixture::AWAY_CLUB_ID]).for_each(|(row, of)| row.store(read_i32(fixture + of), Relaxed));
    }
}

/// What the game was at, in words. The names are read where the memory can still be read, since the game is falling.
pub(crate) unsafe fn what_was_on() -> String {
    let readable = |at: u32| crate::vc6crt::probe_read4(at) != 0;
    let name = |table: u32, size: u32, row: u32| {
        let row = AT[row as usize].load(Relaxed);
        if row < 0 {
            return "none".to_string(); // a friendly, or nothing yet
        }
        let at = if readable(table) { read_usize(table).wrapping_add(row as u32 * size + 4) } else { 0 };
        let letters = if readable(at) && readable(at + 48) { (0..51).map(|k| read_u8(at + k)).take_while(|b| *b != 0).map(char::from).collect() } else { String::new() };
        format!("{letters} (row {row})")
    };
    let (competition, club) = (|row| name(G_CLUB_COMP_TABLE, 0x6b, row), |row| name(G_CLUB_TABLE, club::SIZE, row));
    format!("the day of {}; the last match: {} x {}, {}", competition(0), club(2), club(3), competition(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_errors_of_the_source_are_held_back() {
        assert!(of_the_source("Error", "v3.9.68 Database..cpp 17353"));
        assert!(!of_the_source("Error", "Can't load a Mac format search file"));
        assert!(!of_the_source("Memory Allocation Error", "v3.9.68 Cup..cpp 5169"));
        assert_eq!((1..=40).filter(|n| told(*n)).collect::<Vec<u32>>(), [1, 2, 3, 4, 5, 8, 16, 32]);
    }
}
