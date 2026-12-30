//! The safeguard of the competitions (docs/COMPETITION_FILES.md, "The safeguard"): what would leave one
//! broken is put right where it is made (`central_mend`), and day by day where it is played (`central_watch`). The log has
//! every repair and the player hears of them in one notice (`central_copy`). Where nothing is wrong nothing changes: with
//! no file of the player's on the original's database a career is the same, draw by draw.
use super::central_play::Play;
use std::sync::{Mutex, OnceLock};

/// The repairs the player was not told of yet.
static MENDED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// A repair of a competition, in the language of the game (`central_gate::language`).
pub(crate) fn mended(play: &Play, what: String) {
    play.log(&format!("mended: {}", what));
    MENDED.lock().unwrap_or_else(|e| e.into_inner()).push(what);
}

/// The repairs since the last time it was asked.
pub(crate) fn taken() -> Vec<String> {
    std::mem::take(&mut *MENDED.lock().unwrap_or_else(|e| e.into_inner()))
}

/// What a test breaks on purpose, to see it put right: `CM_CENTRAL_QUEBRA=WHAT:ID:N,...`. The number for this break of this
/// competition; `None` when nobody asked for it.
pub(crate) fn broken(what: &str, id: &str) -> Option<i64> {
    static ASKED: OnceLock<Vec<(String, String, i64)>> = OnceLock::new();
    let asked = ASKED.get_or_init(|| read(&std::env::var("CM_CENTRAL_QUEBRA").unwrap_or_default()));
    asked.iter().find(|a| a.0 == what && a.1 == id).map(|a| a.2)
}

fn read(asked: &str) -> Vec<(String, String, i64)> {
    asked.split(',').filter_map(|one| {
        let mut words = one.trim().split(':');
        Some((words.next()?.to_string(), words.next()?.to_string(), words.next().map_or(Some(1), |n| n.parse().ok())?))
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_test_breaks() {
        assert_eq!(read("empty:eng_prm:3, twice:eng_fa_cup,x"), [("empty".to_string(), "eng_prm".to_string(), 3), ("twice".to_string(), "eng_fa_cup".to_string(), 1)]);
        assert!(read("").is_empty());
    }

    #[test]
    fn a_career_is_not_told_of_the_one_before() {
        MENDED.lock().unwrap().push("a repair".to_string());
        crate::motor::central_store::central_from_folder(); // a new career
        assert!(taken().is_empty());
    }
}
