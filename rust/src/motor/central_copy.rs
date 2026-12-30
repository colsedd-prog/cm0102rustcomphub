//! The automatic copy of the career before each turnover of the season, and what the player hears of the repairs
//! (docs/COMPETITION_FILES.md, "The safeguard").
//!
//! The copy is the game's own save (`save_game_data`), made where the game itself may make one: in the turn of the human
//! managers (`game_run_human_turn`), which comes in every slice of the day, on holiday too, with the day and the slice
//! already marked as done, so that a load goes on from there. The turnover is in the last slice of the day the season of a
//! country ends (`game_season_update_pass`): the copy is made at the end of the turn before it. Nothing of what the game
//! knows of the career's own save changes, and what goes wrong is one line of the log.
use super::central_gate::language;
use super::*;
use cm0102_central::lang::{pick, Lang};
use std::path::PathBuf;
use std::sync::Mutex;

/// The game's own save is being made for the copy.
static MAKING: AtomicBool = AtomicBool::new(false);
/// What went wrong in it, the first thing.
static WRONG: Mutex<Option<String>> = Mutex::new(None);
/// A copy that was not made and the player has not heard of yet (`tell`): whether it was for want of room on the disk.
static NOT_MADE: Mutex<Option<bool>> = Mutex::new(None);

/// What the game knows of the career's own save, and the marks of a save without room or memory: the dwords the copy puts
/// back as they were.
const KEPT: [u32; 7] = [G_GAME_HAS_SAVE_FILE_FLAG, G_GAME_UNSAVED_CHANGES_FLAG, G_LAST_AUTOSAVE_DATE, G_LAST_AUTOSAVE_DATE + 4, G_GAME_IN_PROGRESS_FLAG,
    G_GAME_SESSION_STARTED_FLAG, G_GAME_DATA_VERSION];

/// The most a path of the game's may have, without the zero.
const PATH_MAX: u32 = 0x103;

/// Whether the copy is being made: the hall of fame, a file of all the careers, is not written for it.
pub(crate) fn making() -> bool {
    MAKING.load(Relaxed)
}

/// Something of the save that did not go well while the copy is made, instead of the game's box, which would stop a career
/// that nobody asked to save; false when the box is the game's to show.
pub(crate) fn went_wrong(what: impl FnOnce() -> String) -> bool {
    if !making() {
        return false;
    }
    WRONG.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(what);
    true
}

/// Whether the season of a country turns over today: of one a human manager works in or, when he works in none of the
/// career's, of any.
unsafe fn turns_over_today() -> bool {
    let rows: Vec<u32> = (0..key_rows() as i32).map(|k| key_row(k)).filter(|r| read_usize(*r) != 0 && Nation(read_usize(*r)).league_selected() != 0).collect();
    let ends = |row: &u32| read_u16(row + key_nation_record::SEASON_END_DAY) as i32 == read_i16(G_CURRENT_DATE) as i32;
    if !rows.iter().any(ends) {
        return false;
    }
    let managers = (0..16).map(|k| human_turn_person(k)).filter(|p| p.classification() != 0);
    let nations: Vec<u32> = managers.flat_map(|p| [p.club_job(), p.national_job()]).filter(|c| !c.is_null()).map(|c| c.nation().addr()).collect();
    let mine: Vec<u32> = rows.iter().copied().filter(|r| nations.contains(&read_usize(*r))).collect();
    (if mine.is_empty() { &rows } else { &mine }).iter().any(ends)
}

/// The words that name a copy.
fn words(lang: Lang) -> &'static [u8] {
    pick(lang, "before the turnover", "antes da virada").as_bytes()
}

/// The name of the career a copy is of; `None` for a name that is no copy's.
fn copied(own: &[u8], lang: Lang) -> Option<&[u8]> {
    let base = own.strip_suffix(b" 2").unwrap_or(own).strip_suffix(words(lang))?;
    Some(base.strip_suffix(b" - ").unwrap_or(base))
}

/// The name of the copy beside a career saved as `own` (empty: never saved), in the letters of the game. A career that goes
/// on from a copy has the copy's name: its own copy is another file, for that one is now its save.
fn copy_name(own: &[u8], lang: Lang) -> Vec<u8> {
    let base = copied(own, lang).unwrap_or(own);
    let mut name = if base.is_empty() { words(lang).to_vec() } else { [base, b" - ", words(lang)].concat() };
    if name.eq_ignore_ascii_case(own) {
        name.extend(b" 2");
    }
    name
}

/// The last moment of the turn before the turnover (`game_run_human_turn`): the career is copied beside its own save. A
/// simulated career makes none unless it is asked (`CM_CENTRAL_COPIA=1`).
pub(crate) unsafe fn before_turnover() {
    if read_u8(G_CURRENT_DAY_SLICE) != 1 || option_on!("no_turnover_copy") || !turns_over_today() {
        return;
    }
    if std::env::var_os("CM_PARAR_EM").is_some() && !crate::win::ambiente("CM_CENTRAL_COPIA") {
        return;
    }
    let (config, start) = (read_usize(G_CONFIG), std::time::Instant::now());
    let bytes = |at: u32| core::ffi::CStr::from_ptr(at as *const core::ffi::c_char).to_bytes().to_vec();
    let own = if read_u32(G_GAME_HAS_SAVE_FILE_FLAG) != 0 { bytes(config + config::SAVE_NAME) } else { Vec::new() };
    if copied(&own, language()).is_some() && menubar_command_saved_up_to_date() {
        return; // the career was loaded from the copy of this very turn, and nothing is new
    }
    let name = copy_name(&own, language());
    let mut folder = bytes(config + MENUBAR_CONFIG_SAVE_FOLDER);
    if folder.last().is_some_and(|b| !matches!(b, b'\\' | b'/' | b':')) {
        folder.push(b'\\');
    }
    let file = |name: &[u8], end: &[u8]| [&folder[..], name, end, b"\0"].concat();
    match make(&folder, &file(&name, b".sav"), &file(&name, b".new"), &file(&own, b".sav")) {
        Ok(size) => linha(&format!("central: the career before the turnover is in {}.sav ({} MB, {} ms)", latin(&name), size >> 20, start.elapsed().as_millis())),
        Err(why) => {
            linha(&format!("central: no copy of the career before the turnover: {}", why));
            *NOT_MADE.lock().unwrap_or_else(|e| e.into_inner()) = Some(why.contains("free on the disk"));
        }
    }
}

/// What the player hears of a copy that was not made (the log says why).
fn not_made(lang: Lang, room: bool) -> &'static str {
    match (lang, room) {
        (Lang::En, true) => "The copy from before the turnover was not made: there is no room on the disk. Free some space and save the career under another name.",
        (Lang::Pt, true) => "A cópia de antes da virada não foi feita: falta espaço no disco. Libere espaço e salve a carreira com outro nome.",
        (Lang::En, false) => "The copy from before the turnover was not made. Save the career under another name, to have a copy of your own.",
        (Lang::Pt, false) => "A cópia de antes da virada não foi feita. Salve a carreira com outro nome, para ter uma cópia sua.",
    }
}

fn latin(text: &[u8]) -> String {
    text.iter().take_while(|b| **b != 0).map(|b| *b as char).collect()
}

/// Makes the copy under the name `new` and gives it its own, `path`, once it is whole: the last one stays until then. The
/// paths end in zero.
unsafe fn make(folder: &[u8], path: &[u8], new: &[u8], own: &[u8]) -> Result<u64, String> {
    #[link(name = "kernel32")]
    extern "system" {
        fn MoveFileExA(from: *const u8, to: *const u8, flags: u32) -> i32;
    }
    if path.len() > (PATH_MAX as usize) {
        return Err("its path is too long".to_string());
    }
    let size = |file: &[u8]| std::fs::metadata(PathBuf::from(latin(file))).map(|m| m.len()).ok();
    let need = (size(path).or(size(own)).unwrap_or(0) >> 20).saturating_mul(2).clamp(100, 4000) as i32; // the game counts up to 4096
    *WRONG.lock().unwrap_or_else(|e| e.into_inner()) = None;
    let before = KEPT.map(|at| read_u32(at));
    MAKING.store(true, Relaxed);
    let saved = save(&[folder, b"\0"].concat(), new, need);
    MAKING.store(false, Relaxed);
    KEPT.iter().zip(before).for_each(|(at, was)| write_u32(*at, was));
    let wrong = WRONG.lock().unwrap_or_else(|e| e.into_inner()).take();
    let made = size(new).unwrap_or(0);
    match wrong.map_or(saved, Err) {
        Ok(()) if MoveFileExA(new.as_ptr(), path.as_ptr(), 1 | 8) != 0 => Ok(made), // over the last one, written through
        failed => {
            exe::crt_remove(new.as_ptr());
            exe::crt_remove([folder, b"temp_save_file.new\0"].concat().as_ptr()); // what the game itself writes first (Config)
            Err(failed.err().unwrap_or("the last one could not be replaced".to_string()))
        }
    }
}

/// The game's save into the file `new`, when there is room for it (`need` MB) in the folder of the saves and in the one the
/// game puts its parts together in.
/// ponytail: a disk that another program fills while the save runs is only seen in the save's own file, not in the parts.
unsafe fn save(folder: &[u8], new: &[u8], need: i32) -> Result<(), String> {
    for place in [folder.as_ptr() as u32, exe::utils_build_file_path(0x987da0, 0xad9c64)] { // "CM3_TEMP", ""
        let place = if read_u8(place) == 0 { 0 } else { place }; // no folder: the game's own
        let free = central_guard::broken("disk", "copy").map_or_else(|| exe::os_get_free_disk_space_mb(place as u32), |mb| mb as i32);
        if free < need {
            return Err(format!("{} MB free on the disk, {} needed", free, need));
        }
    }
    let file = exe::crt_fopen(new.as_ptr() as u32, 0x9a7f28u32); // "wb": a folder that takes no file is known before anything runs
    if file == 0 || exe::crt_fclose(file) != 0 {
        return Err("the folder of the saves takes no file".to_string());
    }
    // (a pair of careers, with the copy and without, keeps one heap)
    let saved = crate::allocator::apart(|| exe::save_game_data(new.as_ptr(), 0x16)) != 0;
    if saved { Ok(()) } else { Err("the game did not save".to_string()) }
}

/// The repairs since the last time (`central_guard::taken`), told once in a box over the screens of the turn that starts;
/// on holiday they wait for the player to be back. So does the notice of a career that another version of the game saved.
pub(crate) unsafe fn tell() {
    if all_humans_on_holiday() && std::env::var_os("CM_PARAR_EM").is_none() {
        return;
    }
    central_foreign::tell();
    static TRIED: AtomicBool = AtomicBool::new(false);
    let mut lines = central_guard::taken();
    if let Some(n) = central_guard::broken("notice", "box").filter(|_| !TRIED.swap(true, Relaxed)) {
        lines.extend((1..=n).map(|k| format!("{} {}", pick(language(), "A repair that a test asked for:", "Um conserto que um teste pediu: a vaga"), k))); // the box, seen
    }
    let sentence = |line: &String| line.chars().take(1).flat_map(char::to_uppercase).chain(line.chars().skip(1)).collect::<String>();
    central_gate::show(pick(language(), "Competitions put right", "Competições consertadas"), &lines.iter().map(sentence).collect::<Vec<_>>());
    if let Some(room) = NOT_MADE.lock().unwrap_or_else(|e| e.into_inner()).take() {
        central_gate::show(pick(language(), "No copy of the career", "Sem cópia da carreira"), &[not_made(language(), room).to_string()]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_of_the_copy() {
        let of = |own: &str, lang| String::from_utf8(copy_name(own.as_bytes(), lang)).unwrap();
        assert_eq!(of("", Lang::Pt), "antes da virada");
        assert_eq!(of("Santos", Lang::Pt), "Santos - antes da virada");
        assert_eq!(of("Santos", Lang::En), "Santos - before the turnover");
        // a career that goes on from the copy never writes over it
        assert_eq!(of("Santos - antes da virada", Lang::Pt), "Santos - antes da virada 2");
        assert_eq!(of("Santos - antes da virada 2", Lang::Pt), "Santos - antes da virada");
        assert_eq!(of("antes da virada", Lang::Pt), "antes da virada 2");
        assert_eq!(of("antes da virada 2", Lang::Pt), "antes da virada");
        assert_eq!(of("Career 2", Lang::Pt), "Career 2 - antes da virada");
    }
}
