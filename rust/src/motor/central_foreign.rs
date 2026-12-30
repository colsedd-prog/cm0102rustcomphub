//! A career saved by another version of the game that gives the database names of its own and plays the competitions in other shapes
//! (docs/COMPETITION_FILES.md, stage 4). The people, the clubs, the contracts and the money are the save's.
//! The competitions are played by the files of the folder, as in a new career, and each takes of the save as much as fits the season
//! its file gives: all of it, its tables with the stages the file has after them, its tables alone, or nothing; then it begins again while its
//! season is still ahead, and otherwise rests until the next one. What the game reads and does not close (the individual awards, whose number is
//! another in each version) is made as in a new career. Nothing refuses the save: the log has a line for each, and the player one notice.
//!
//! A save of the original's, of its patches or of ours is none of these: this does nothing in it. From the first save on the career is ours.

use super::central_play::Play;
use super::*;
use cm0102_central::calendar::{days_of, every};
use cm0102_central::database::{put_names, Database};
use cm0102_central::entrants::Entrant;
use cm0102_central::json::{object, Json};
use cm0102_central::lang::{pick, Lang};
use cm0102_central::rounds::CUP_RECORD;
use cm0102_central::rules::of_nations;
use cm0102_central::saved::{lateness, Part, Saved};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Whether a career of these is being loaded.
static LOADING: AtomicBool = AtomicBool::new(false);
/// Whether the save just asked for was not loaded for want of the files of its competitions (`refused`).
static REFUSED: AtomicBool = AtomicBool::new(false);

/// The save is not to be loaded, and the player was told why.
pub(crate) fn refuse() {
    REFUSED.store(true, Relaxed);
}
/// Whether a box of the game's was asked for since the last object was read (`out_of_step`).
static BOXED: AtomicBool = AtomicBool::new(false);
/// The items of the save closed before their end, or past it.
static NOT_CLOSED: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// What general.dat has of the career: the day it is at, as the game keeps a date.
static TODAY: Mutex<[u8; 8]> = Mutex::new([0; 8]);
/// By row: the year of the season each competition is made in, and the ones that rest until the next.
static YEARS: Mutex<BTreeMap<u32, i32>> = Mutex::new(BTreeMap::new());
static AT_REST: Mutex<BTreeSet<u32>> = Mutex::new(BTreeSet::new());
/// By row: who entered a cup that begins again before its first match, each club with how late it comes in.
static ENTERED: Mutex<BTreeMap<u32, Vec<(u32, u32)>>> = Mutex::new(BTreeMap::new());
/// What the player is told, by row: what became of each competition, and whether matches already played are given up.
static TOLD: Mutex<BTreeMap<u32, (Fate, bool)>> = Mutex::new(BTreeMap::new());
/// The notice, until the player's first turn in the career (`tell`).
static NOTICE: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn locked<T>(of: &'static Mutex<T>) -> std::sync::MutexGuard<'static, T> {
    of.lock().unwrap_or_else(|e| e.into_inner())
}

/// The names in the career's state of the seasons that go on in the shape the save had, and of the continents whose cups it plays without a country
/// of theirs (by their rows).
const SEASONS: &str = "seasons_of_before";
const CONTINENTS: &str = "continents_of_before";

/// The number, in the file, of a stage the file does not have: `Play::stage` finds none.
const NOT_IN_THE_FILE: i32 = 1000;

/// How many days ago the first match of a season made again may have been: the watch gives the ones left behind another day.
const JUST_BEGUN: i32 = 7;

/// Other names the rows of a database have for competitions that the files of today call by another, and that the game has no key of
/// (`places` finds the ones it has).
const OTHER_NAMES: [(&str, &str); 29] = [
    ("Brazilian North Regional Cup", "Copa Verde"),
    ("Brazilian Acre Série B", "Brazilian Campeonato Acreano Série B"),
    ("Brazilian Amazonas Série B", "Brazilian Campeonato Amazonense Série B"),
    ("Brazilian Amapá Série B", "Brazilian Campeonato Amapaense Série B"),
    ("Brazilian Bahia Série B", "Brazilian Campeonato Baiano Série B"),
    ("Brazilian Ceará Série B", "Brazilian Campeonato Cearense Série B"),
    ("Brazilian Ceará Série C", "Brazilian Campeonato Cearense Série C"),
    ("Brazilian Brasília Série B", "Brazilian Campeonato Brasiliense Série B"),
    ("Brazilian Goiás Divisão de Acesso", "Brazilian Campeonato Goiano Divisão de Acesso"),
    ("Brazilian Maranhão Série B", "Brazilian Campeonato Maranhense Série B"),
    ("Brazilian Mato Grosso do Sul Série B", "Brazilian Campeonato Sul-Mato-Grossense Série B"),
    ("Brazilian Mato Grosso do Sul State Championship", "Brazilian Campeonato Sul-Mato-Grossense"),
    ("Brazilian Mato Grosso Segunda Divisão", "Brazilian Campeonato Mato-Grossense Segunda Divisã"),
    ("Brazilian Pará Série A2", "Brazilian Campeonato Paraense Série A2"),
    ("Brazilian Pará Série A3", "Brazilian Campeonato Paraense Série A3"),
    ("Brazilian Paraíba Segunda Divisão", "Brazilian Campeonato Paraibano Segunda Divisão"),
    ("Brazilian Piauí Série B", "Brazilian Campeonato Piauiense Série B"),
    ("Brazilian Paraná Segunda Divisão", "Brazilian Campeonato Paranaense Segunda Divisão"),
    ("Brazilian Paraná Terceira Divisão", "Brazilian Campeonato Paranaense Terceira Divisão"),
    ("Brazilian Rio de Janeiro Série A2", "Campeonato Carioca Série A2"),
    ("Brazilian Rio Grande do Norte Segunda Divisão", "Brazilian Campeonato Potiguar Segunda Divisão"),
    ("Brazilian Gaúcho Série A2", "Brazilian Campeonato Gaúcho Série A2"),
    ("Brazilian Gaúcho Série B", "Brazilian Campeonato Gaúcho Série B"),
    ("Copa Governo do Estado de Sergipe", "Brazilian Copa Governo do Estado SE"),
    ("Brazilian Tocantins Segunda Divisão", "Brazilian Campeonato Tocantinense Segunda Divisão"),
    ("Colombian First Division", "Liga BetPlay"),
    ("Colombian Second Division", "Torneo BetPlay"),
    ("Colombian Cup", "Copa BetPlay"),
    ("Chilean League Cup", "Chilean Copa de la Liga"),
];

/// What becomes of a competition of the save.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Fate {
    /// It goes on, and the stages to come are the file's.
    GoesOn,
    /// It goes on with the tables and the knockout it has, and no stage after them.
    AsItStands,
    /// Its season begins again by the file.
    Again,
    /// Nobody plays it until its next season.
    Rests,
    /// The files do not have it, or this career has no place for it.
    Gone,
}

/// Whether the load that failed was one `recognise` did not want: the player was told, and is still at the menu. (Asked once for each.)
pub(crate) fn refused() -> bool {
    REFUSED.swap(false, Relaxed)
}

pub(crate) fn loading() -> bool {
    LOADING.load(Relaxed)
}

/// The load of a save, whole or not: what it asks of the game ends with it.
pub(crate) struct Load;

impl Drop for Load {
    fn drop(&mut self) {
        LOADING.store(false, Relaxed);
    }
}

/// A box of the game's while such a career is loaded: what did not read is in the log and is made again, so nobody is stopped by it.
pub(crate) fn boxed() -> bool {
    let quiet = loading();
    BOXED.fetch_or(quiet, Relaxed);
    quiet
}

/// An item of the save being closed: how many bytes of it were read.
pub(crate) fn closed(name: &str, read: u32, size: u32) {
    if loading() && read != size {
        locked(&NOT_CLOSED).push(format!("{name} ({read} of {size} bytes)"));
    }
}

/// Whether the object just read did not close: with a box of the game's, or with an item of the save not read to its end. It is made
/// again as in a new career. (Asked once for each.)
pub(crate) fn out_of_step(object: u32) -> bool {
    let (items, boxed) = (core::mem::take(&mut *locked(&NOT_CLOSED)), BOXED.swap(false, Relaxed));
    if items.is_empty() && !boxed {
        return false;
    }
    linha(&format!("central: another version's save: what {object:#x} reads does not close ({}): made as in a new career", if items.is_empty() { "a box of the game's".to_string() } else { items.join(", ") }));
    true
}

/// The first bytes of an item of the save, the whole of it when it is shorter; empty when it is not there.
unsafe fn item(save: *const u8, name: &core::ffi::CStr, most: u32) -> Vec<u8> {
    let (mut out, mut block) = (Vec::new(), vec![0u8; 0x30d40]);
    let mut z = exe::zopen(save as u32, name.as_ptr() as u32, 0, 0x15, 4);
    while z != 0 && out.len() < (most as usize) {
        match exe::zread(block.as_mut_ptr() as u32, 1, block.len() as u32, z) as i32 {
            n @ 1.. => out.extend_from_slice(&block[..n as u32 as usize]),
            _ => break,
        }
    }
    if z != 0 {
        exe::zclose(&mut z);
    }
    out
}

/// The save's own database, as the files of a Data folder are read, with the names the game looks for: the tables' own or, in a save whose names are in
/// another language, the English ones. The rows the game keeps for the friendlies are not of it.
unsafe fn database(save: *const u8, folder: &Path) -> Option<Database> {
    const COMP: u32 = 0x6b;
    let folder = folder.join("our_database");
    let _ = std::fs::create_dir_all(&folder);
    // index.dat ends with the place in the language's files of each club (after its count) and the language of the names
    let index = item(save, c"index.dat", u32::MAX);
    let word = |at: u32| index.get(at as usize..(at + 4) as usize).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as u32);
    let places = 8 + LOAD_DB_INDEX_SLOTS * LOAD_DB_ENTRY_SIZE + 1 + 0x1cc;
    let english = if index.len() > ((places + 8) as usize) && word((index.len() - 4) as u32) != 0 { item(save, c"eng.lng", u32::MAX) } else { Vec::new() };
    for name in [c"club.dat", c"nat_club.dat", c"nation.dat", c"club_comp.dat", c"nation_comp.dat", c"staff_comp.dat", c"continent.dat"] {
        let (mut table, name) = (item(save, name, u32::MAX), name.to_string_lossy());
        if name == "nation_comp.dat" {
            table.truncate((COMP * ((table.len() / (COMP as usize)).saturating_sub(LOAD_DB_RESERVE_COMPS as u32 as usize) as u32)) as usize);
        }
        if !english.is_empty() {
            put_names(&name, &mut table, &english, |k| if name == "club.dat" { word(places + 4 + ((4 * k) as u32)) as usize } else { k });
        }
        if !table.is_empty() && std::fs::write(folder.join(name.as_ref()), table).is_err() {
            break;
        }
    }
    let database = Database::open_in(&folder, central_gate::language());
    let _ = std::fs::remove_dir_all(&folder);
    database.map_err(|why| linha(&format!("central: the save's own database does not read: {why}"))).ok()
}

/// The folder a path of the game's names.
unsafe fn folder_of(temporary: *const u8) -> PathBuf {
    // (the game's own folder has no name)
    save_file(temporary, c"x").parent().filter(|f| !f.as_os_str().is_empty()).map_or(PathBuf::from("."), Path::to_path_buf)
}

/// The ruling bodies of the save that no nation of this career has here: the one of a continent of the original's, made although none of its countries
/// is played, and how many more after the game's own.
static MORE_BODIES: Mutex<(bool, u32)> = Mutex::new((false, 0));

/// How many ruling bodies come one after the other in the bytes of discipline.dat after its people, with the three lists that close it (of 20, 8 and
/// 10 bytes each); `None` for bytes that end in no such way.
fn bodies_in(bytes: &[u8]) -> Option<u32> {
    let word = |at: u32| bytes.get(at as usize..(at + 2) as usize).map(|b| i16::from_le_bytes([b[0], b[1]]));
    let list = |at: u32, size: u32| Some(at + 2 + u32::try_from(word(at)?).ok()? * size);
    let closes = |at: u32| list(at, 20).and_then(|at| list(at, 8)).and_then(|at| list(at, 10)) == Some(bytes.len() as u32);
    let mut at = 0;
    (0..=0x80).find(|_| closes(at) || {
        let players = bytes.get(at as usize..(at + 4) as usize).map_or(u32::MAX, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as u32);
        at = players.checked_mul(14).and_then(|n| n.checked_add(at + 4)).and_then(|at| list(at, 0x70)).unwrap_or(bytes.len() as u32);
        false
    })
}

/// Before discipline.dat is read: how many bodies it has besides the ones this career makes (`made`), `continent` of them being of one nobody plays in.
pub(crate) unsafe fn count_bodies(save: u32, made: u32, continent: u32) {
    if !loading() {
        return;
    }
    let file = item(save as *const u8, c"discipline.dat", u32::MAX);
    let more = file.get((read_u32(G_STAFF_COUNT) as u32 * 0x1d) as usize..).and_then(bodies_in).map_or(0, |all| all.saturating_sub(made));
    *locked(&MORE_BODIES) = (more >= continent && continent > 0, more.saturating_sub(continent));
    if more > 0 {
        linha(&format!("central: another version's save: {more} ruling bodies more than this career has: their cards are left out"));
    }
}

/// Passes over a body this career does not have in the open item (`file`: the game's address of it): the players, then the bans to come.
unsafe fn pass_over_a_body(file: u32) {
    let stream = read_usize(file);
    let mut count = [0u8; 4];
    exe::zread(count.as_mut_ptr() as u32, 4, 1, stream);
    let mut entry = [0u8; 0x70];
    (0..u32::from_le_bytes(count)).take_while(|_| exe::zread(entry.as_mut_ptr() as u32, 14, 1, stream) == 1).for_each(|_| ());
    exe::zread(count.as_mut_ptr() as u32, 2, 1, stream);
    (0..i16::from_le_bytes([count[0], count[1]])).take_while(|_| exe::zread(entry.as_mut_ptr() as u32, 0x70, 1, stream) == 1).for_each(|_| ());
}

/// The body of a continent nobody plays in, in its place among the game's own.
pub(crate) unsafe fn body_of_a_continent(file: u32) {
    if loading() && file != 0 && core::mem::take(&mut locked(&MORE_BODIES).0) {
        pass_over_a_body(file);
    }
}

/// The bodies after the game's own.
pub(crate) unsafe fn bodies_after(file: u32) {
    if loading() && file != 0 {
        (0..core::mem::take(&mut locked(&MORE_BODIES).1)).for_each(|_| pass_over_a_body(file));
    }
}

/// Whether a rule set of the save has no body in this career: one after the game's own, or one of theirs it does not make (a country or a continent
/// it does not play). The bodies are made by then, but the game has not yet kept where its `discipline` is.
pub(crate) unsafe fn of_another_body(discipline: u32, set: u8) -> bool {
    loading() && set != 0xff && (set as u32 >= (RULE_SETS.len() as u32) || ruling_body_of_rule(discipline, set) == 0)
}

/// The people (0x1d bytes each, `person`) or the bans (0x14) just read, without what they have of a body left out: a record has four rule sets, 5 bytes
/// from one to the next in a person's and 1 in a ban's.
pub(crate) unsafe fn without_other_bodies(discipline: u32, records: u32, count: u32, person: bool) {
    if !loading() || records == 0 {
        return;
    }
    let others = |at: u32| of_another_body(discipline, read_u8(at));
    for record in (0..count).map(|k| records + k * if person { 0x1d } else { 0x14 }) {
        for at in (0..4).map(|k| if person { record + 5 * k } else { record + ban_record::RULES + k }).filter(|at| others(*at)) {
            write_u8(at, 0xff);
            if person {
                write_u32(at + 1, u32::MAX);
            } else if read_u32(record + ban_record::RULES) == u32::MAX {
                write_u8(record, 0xff); // it holds nowhere: a free place
                write_u16(record + ban_record::DAYS, u16::MAX);
            }
        }
    }
}

/// Whether a save without rules of ours is of a version that gives the competitions other names, and the folder has the ones for it; its files are then in
/// force, fitted to that database, before it is loaded. (A database of today for the original's game has most of the names it looks for.)
/// None when the folder does not have them: nobody would play the save's competitions, and the game would fall, so it is not to be loaded; the player is told.
pub(crate) unsafe fn recognise(save: *const u8, temporary: *const u8) -> Option<bool> {
    LOADING.store(false, Relaxed);
    locked(&NOTICE).clear();
    if central_store::beside_the_original() || opt_packs::packs_on() != 0 || save_file(temporary, c"our_central.tmp").exists() {
        return Some(false);
    }
    let Some(db) = database(save, &folder_of(temporary)) else { return Some(false) };
    let general = item(save, c"general.dat", 0x1000);
    if !db.is_of_another_game() || general.len() < ((SUMMARY_END + 16) as usize) {
        return Some(false);
    }
    let missing = db.missing().iter().map(|m| m.1.len()).map(|x| x as u32).sum::<u32>();
    let date = |at: u32| [at, at + 2].map(|k| u16::from_le_bytes([general[k as usize], general[(k + 1) as usize]]) as i32);
    let ([day, year], [today, this_year]) = (date(SUMMARY_END), date(SUMMARY_END + 8));
    if !central_store::take_over(year - (day < 60) as i32) { // (one led from a country of the calendar year begins in the first days of the next)
        linha(&format!("central: the save is of another version of the game ({missing} names of its database are others), and the folder has no competitions for it: not loaded"));
        let lang = central_gate::language();
        let why = [pick(lang, "This career was saved by another version of the game, and the file of its competitions is not in the central folder, beside the game.",
                "Esta carreira foi salva por outra versão do jogo, e o arquivo das competições dela não está na pasta central, ao lado do jogo."),
            pick(lang, "Put it there and load the career again.", "Coloque-o lá e carregue a carreira de novo.")];
        central_gate::show(pick(lang, "A career of another version", "Carreira de outra versão"), &why.map(String::from));
        REFUSED.store(true, Relaxed);
        return None;
    }
    locked(&TODAY).copy_from_slice(&general[(SUMMARY_END + 8) as usize..(SUMMARY_END + 16) as usize]);
    (locked(&YEARS).clear(), locked(&AT_REST).clear(), locked(&ENTERED).clear(), locked(&TOLD).clear(), locked(&NOT_CLOSED).clear());
    BOXED.store(false, Relaxed);
    LOADING.store(true, Relaxed);
    linha(&format!("central: the save is of another version of the game ({missing} names of its database are others), on day {today} of {this_year}: its competitions go on by the files of the folder"));
    // (the row with the other name is the one it plays, whether or not the original's is there too)
    let there = OTHER_NAMES.iter().filter(|(_, theirs)| db.has("competitions", theirs) == Some(true)).map(|(ours, theirs)| (ours.to_string(), Json::from(*theirs)));
    let names = object([("competitions", Json::Obj(there.collect()))]);
    central_store::fit(&object([("format", "cm0102-central".into()), ("kind", "pack".into()), ("files", vec![
        object([("format", "cm0102-central".into()), ("kind", "world".into()), ("id", central_store::WORLD.into()), ("names", names)])].into())]));
    central_gate::fit_to(db, central_gate::language());
    Some(true)
}

/// Where the summary of general.dat and the two numbers after it end: the career's first day, then the one it is at.
const SUMMARY_END: u32 = 4 + 0xf74 + 5;

/// The matches of the save, from its files by year: how many of a season were played, and the ones that go out.
struct Calendar {
    files: Vec<(PathBuf, Vec<u8>, bool)>,
}

impl Calendar {
    fn read(folder: &Path) -> Calendar {
        let of_a_year = |p: &PathBuf| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("fixtures_") && n.ends_with(".tmp"));
        let paths = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).filter(of_a_year);
        Calendar { files: paths.filter_map(|p| std::fs::read(&p).ok().filter(|b| b.len() >= 4).map(|b| (p, b, false))).collect() }
    }

    /// The row of the competition, the season and the goals of the home side (-1: to be played) of a match.
    fn of(game: &[u8]) -> (u32, i32, i8) {
        (u32::from_le_bytes([game[0], game[1], game[2], game[3]]), i16::from_le_bytes([game[fixture::SEASON_YEAR as usize], game[(fixture::SEASON_YEAR + 1) as usize]]) as i32, game[fixture::HOME_GOALS as usize] as i8)
    }

    fn played(&self) -> BTreeMap<(u32, i32), u32> {
        let mut out = BTreeMap::new();
        for (row, season, goals) in self.files.iter().flat_map(|f| f.1[4..].chunks_exact(fixture::SIZE as usize)).map(Calendar::of) {
            *out.entry((row, season)).or_default() += (goals >= 0) as u32;
        }
        out
    }

    /// Takes out the matches of a competition still to be played, and all of a season that begins again.
    fn take_out(&mut self, of: u32, again: Option<i32>) {
        for (_, file, changed) in &mut self.files {
            let goes = |game: &[u8]| { let (row, season, goals) = Calendar::of(game); row == of && (goals < 0 || Some(season) == again) };
            let kept: Vec<&[u8]> = file[4..].chunks_exact(fixture::SIZE as usize).filter(|g| !goes(g)).collect();
            if kept.len() * (fixture::SIZE as usize) + 4 < file.len() {
                (*file, *changed) = ([&(kept.len() as u32).to_le_bytes()[..], &kept.concat()[..]].concat(), true);
            }
        }
    }

    fn write(&self) {
        for (path, file, _) in self.files.iter().filter(|f| f.2) {
            if std::fs::write(path, file).is_err() {
                linha(&format!("central: {} could not be written", path.display()));
            }
        }
    }
}

/// The files of the save's competitions, by row.
fn files(folder: &Path) -> BTreeMap<u32, PathBuf> {
    let row = |p: &PathBuf| {
        let (name, row) = p.file_name()?.to_str()?.strip_suffix(".tmp")?.rsplit_once('_')?;
        row.parse().ok().filter(|_| !matches!(name, "fixtures" | "transfers"))
    };
    std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).filter_map(|p| Some((row(&p)?, p))).collect()
}

/// The ties of each round of a knockout by the file.
fn ties(rounds: &[u8]) -> Vec<usize> {
    rounds.chunks_exact(CUP_RECORD).map(|r| u16::from_le_bytes([r[cup_round::TIES as usize], r[(cup_round::TIES + 1) as usize]]) as usize).collect()
}

/// The stages a season goes on with, each by its number in the file: the ones the save has made and the ones to come. `None` when the file gives the
/// season another shape. The stage the save is at is one of the file's of the same kind and size; of the ones before it, which are over, the nearest
/// of the same kind will do (the qualifying rounds of a continental cup are cut into stages in more than one way).
fn follows(play: &Play, saved: &Saved) -> Option<Vec<i32>> {
    let numbers: Vec<i32> = (0..play.stage_count() as i32).map(|k| play.season.number(k).unwrap_or(k)).collect();
    let kind = |part: &Part, k: u32| play.stage(k).is_some_and(|s| !s.is_ties() && s.knockout() != part.table);
    let same = |part: &Part, k: u32| kind(part, k) && play.stage(k).is_some_and(|s| if part.table { s.clubs_listed() == (part.clubs as u32) } else { s.rounds().is_ok_and(|r| ties(&r) == part.ties) });
    let cup = matches!(play.file.at("class.type").str(), Some("cup" | "super_cup"));
    if cup == saved.own.table || !cup && (saved.own.clubs != (play.season.clubs.max(0) as u32 as usize) || saved.own.legs != play.season.legs) {
        return None;
    }
    let Some((last, before)) = saved.stages.split_last() else {
        // (a cup that ends where it begins goes on as it is; a season whose groups the file makes with its table has them in the save too, or the later
        // stages would find nobody in them)
        let with_the_table = (0..numbers.len()).filter_map(|k| play.stage(k as u32)).any(|s| s.phase() == Some(0) && !s.is_ties());
        return (!with_the_table && (!cup || numbers.is_empty() || play.rounds(false).is_some_and(|r| ties(&r) == saved.own.ties))).then_some(numbers);
    };
    (before.len()..numbers.len()).filter(|j| same(last, *j as u32)).find_map(|j| {
        let (mut at, mut made) = (j, Vec::new());
        for part in before.iter().rev() {
            at = (0..at).rev().find(|k| same(part, *k as u32)).or_else(|| (0..at).rev().find(|k| kind(part, *k as u32)))?;
            made.push(numbers[at]);
        }
        made.reverse();
        Some([&made[..], &numbers[j..]].concat())
    })
}

/// Whether the season of a file is still ahead, or has just begun.
unsafe fn ahead(play: &Play) -> bool {
    days_of(&play.file, play.season.year).first().is_none_or(|first| *first >= central_cup::today().plus(-JUST_BEGUN))
}

/// What becomes of a competition of the save, the year of its season and, when it goes on, the numbers of its stages. `season`: the one the others of
/// its country, or of its continent, are in; `played`: how many matches a season of it has.
unsafe fn fate(record: u32, saved: &Saved, season: Option<i32>, played: impl Fn(i32) -> u32) -> (Fate, i32, Vec<i32>) {
    let Some(play) = Play::of(record, saved.year) else { return (Fate::Gone, saved.year, Vec::new()) };
    // (one held every so many years is in the edition its file has in force today, whatever the save calls it)
    let edition = central_cup::first_year(record, saved.year as u32) as i32;
    let now = if every(&play.file) > 1 { edition } else { season.filter(|_| !of_nations(&play.file)).unwrap_or(saved.year) };
    let (cycle, to_come) = (every(&play.file) > 1, Play::of(record, now).is_some_and(|play| ahead(&play)));
    if !saved.active || (saved.year < now || cycle) && to_come {
        // (the constructor of one held every so many years finds by itself whether its edition is behind)
        return (if to_come || cycle { Fate::Again } else { Fate::Rests }, now, Vec::new());
    }
    let cup = matches!(play.file.at("class.type").str(), Some("cup" | "super_cup"));
    // nothing played: of a cup that goes on after its knockout the ones that wait are listed otherwise, and the file has them; and it knows who comes
    // to the places that are still empty, which the other version fills by itself later
    let begins = ahead(&play) && played(saved.year) == 0 && cup && (play.stage_count() > 0 || saved.empty > 0);
    match follows(&play, saved).filter(|_| !begins && !saved.nobody()) {
        Some(stages) => (Fate::GoesOn, saved.year, stages),
        None if ahead(&play) => (Fate::Again, saved.year, Vec::new()),
        None if cup != saved.own.table && !saved.nobody() => {
            // (with all of its stages made there is nothing to come that it would lose)
            let fate = if saved.stages.len() < saved.stage_count { Fate::AsItStands } else { Fate::GoesOn };
            (fate, saved.year, (0..saved.stages.len() as i32).map(|k| NOT_IN_THE_FILE + k).collect())
        }
        None => (Fate::Rests, saved.year, Vec::new()),
    }
}

/// The clubs of the places of a cup that begins again (`own`: the club its file gives each to, the country and the round), with the ones the save has
/// in it (`theirs`: the club, the country and how late it comes in): the ones that come in later take the later places of their country, and the
/// file's own keep what is left.
fn seated(own: &[(u32, u32, u32)], theirs: &[(u32, u32, u32)]) -> Vec<u32> {
    let mut clubs: Vec<u32> = own.iter().map(|o| o.0).collect();
    let countries: BTreeSet<u32> = own.iter().map(|o| o.1).collect();
    for country in countries {
        let of = |list: &[(u32, u32, u32)]| {
            let mut of: Vec<(u32, u32)> = list.iter().enumerate().filter(|(_, c)| c.1 == country).map(|(k, c)| (k, c.2)).map(|x| (x.0 as u32, x.1)).collect();
            of.sort_by_key(|(_, late)| Reverse(*late));
            of.into_iter().map(|(k, _)| k).collect::<Vec<_>>()
        };
        let (places, first) = (of(own), of(theirs).into_iter().map(|k| theirs[k as usize].0).collect::<Vec<_>>());
        let rest: Vec<u32> = places.iter().map(|k| own[*k as usize].0).filter(|c| !first.contains(c)).collect();
        for (place, club) in places.into_iter().zip(first.into_iter().chain(rest)) {
            clubs[place as usize] = club;
        }
    }
    clubs
}

/// Who enters a cup that begins again before its first match: the clubs the save has in it, for the places its file gives.
pub(crate) unsafe fn who_enters(play: &Play, record: u32, all: &mut [Entrant]) {
    let Some(theirs) = locked(&ENTERED).remove(&read_u32(record)).filter(|_| loading() && !all.is_empty()) else { return };
    let country = |club: u32| club_at(club as i32).nation().addr();
    let own: Vec<(u32, u32, u32)> = all.iter().map(|e| (e.club, country(e.club as u32), e.round)).map(|x| (x.0 as u32, x.1, x.2 as u32)).collect();
    let theirs: Vec<(u32, u32, u32)> = theirs.into_iter().map(|(club, late)| (club, country(club), late)).collect();
    let clubs = seated(&own, &theirs);
    let kept = clubs.iter().filter(|c| theirs.iter().any(|t| t.0 == **c)).count();
    linha(&format!("central: another version's save: {}: {kept} of its {} places are for clubs the save has in it ({})", play.id, all.len(), theirs.len()));
    all.iter_mut().zip(clubs).for_each(|(e, club)| e.club = club as usize);
}

/// The name of the file the game looks for a competition in.
unsafe fn file_name(row: u32) -> String {
    format!("{}_{row}.tmp", central_names::text(club_comp_record(row as u32) + competition::NAME).replace(['/', '.'], "_"))
}

/// The rows of the friendlies that have a tournament in this save: their files are the game's.
fn tournaments(folder: &Path, first: u32) -> BTreeSet<u32> {
    let file = std::fs::read(folder.join("Friendly.tmp")).unwrap_or_default();
    let word = |at: u32| file.get(at as usize..(at + 4) as usize).map_or(-1, |b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let slots = 22 + if word(18) > 0 { 0x14 * word(14).max(0) as u32 } else { 0 };
    (0..LOAD_DB_RESERVE_COMPS as u32).filter(|k| word(slots + 0x69 * *k as u32) != -1).map(|k| first + k).collect()
}

/// A competition of the save that the hub plays, and what becomes of it.
struct One<'s> {
    row: u32,
    id: &'static str,
    saved: &'s Saved,
    file: &'s [u8],
    fate: Fate,
    year: i32,
    /// The numbers of its stages in the file, when it goes on.
    stages: Vec<i32>,
    /// How many matches its season has already.
    played: u32,
}

impl One<'_> {
    unsafe fn play(&self) -> Option<Play> {
        Play::of(club_comp_record(self.row as u32), self.year)
    }

    unsafe fn title(&self) -> String {
        central_mend::name_of(club_comp_record(self.row as u32))
    }

    /// What the log and the player hear of it.
    unsafe fn tell(&self) {
        let what = match self.fate {
            Fate::GoesOn => "goes on as it is",
            Fate::AsItStands => "goes on with the tables it has, and no stage after them",
            Fate::Again => "its season begins again",
            Fate::Rests => "rests until its next season",
            Fate::Gone => "is not played in this career",
        };
        let lost = if self.fate == Fate::Again && self.played > 0 { format!(", {} matches given up", self.played) } else { String::new() };
        linha(&format!("central: another version's save: {} \"{}\" (row {}) in {}: {what}{lost}", self.id, self.title(), self.row, self.year));
        if self.saved.active { // (one between two editions only waits for the next)
            locked(&TOLD).insert(self.row, (self.fate, self.fate == Fate::Again && self.played > 0));
        }
    }

    /// Who the save has in a cup that begins again before its first match, by their rows.
    fn who_entered(&self, clubs: u32) -> Option<Vec<(u32, u32)>> {
        let known = |(club, code): &(i32, u8)| u32::try_from(*club).ok().filter(|c| *c < clubs).map(|c| (c, lateness(*code) as u32));
        let all: Vec<(u32, u32)> = self.saved.entered.iter().filter_map(known).collect();
        (self.fate == Fate::Again && self.played == 0 && self.year == self.saved.year && self.saved.active && !all.is_empty()).then_some(all)
    }

    /// Its file as the hub's class of it reads one, under the name the game looks for; false when it could not be written.
    unsafe fn write(&self, folder: &Path) -> bool {
        // (a cup with groups has the list of who entered: everyone is in a group already)
        let groups = self.play().filter(|play| play.group_cup()).map(|_| self.saved.own.clubs + (self.saved.stages.iter().take_while(|s| s.table).map(|s| s.clubs).map(|x| x as u32).sum::<u32>() as usize));
        std::fs::write(folder.join(file_name(self.row)), self.saved.for_the_hub(self.file, groups, self.stages.len())).is_ok()
    }

    /// What the career keeps of a season that goes on: the numbers of its stages, and the clubs and the round robins of its own table.
    unsafe fn season(&self) -> Option<(String, Json)> {
        let play = self.play()?;
        let own: Vec<i32> = (0..play.stage_count() as i32).map(|k| play.season.number(k).unwrap_or(k)).collect();
        if own != self.stages {
            linha(&format!("central: {}: the stages of the save and the ones to come are the numbers {:?} of its file", self.id, self.stages));
        }
        let stages: Vec<Json> = self.stages.iter().map(|n| Json::from(*n as i64)).collect();
        let clubs = if self.saved.own.table { self.saved.own.clubs } else { 0 };
        Some((self.id.to_string(), object([("year", (self.year as i64).into()), ("clubs", (clubs as i64).into()), ("legs", self.saved.own.legs.into()), ("stages", stages.into())])))
    }
}

/// The season most of the competitions of a country, or of a continent (`place`), are in.
struct Seasons(BTreeMap<[u32; 2], BTreeMap<i32, u32>>);

impl Seasons {
    unsafe fn of(saved: &BTreeMap<u32, (Saved, Vec<u8>)>) -> Seasons {
        let mut all: BTreeMap<[u32; 2], BTreeMap<i32, u32>> = BTreeMap::new();
        for (row, (of, _)) in saved.iter().filter(|s| s.1.0.active) {
            let record = club_comp_record(*row as u32);
            if central::id_of(record).and_then(central::file).is_some_and(|f| every(&f) == 1 && !of_nations(&f)) {
                *all.entry(Seasons::place(record)).or_default().entry(of.year).or_default() += 1;
            }
        }
        Seasons(all)
    }

    unsafe fn place(record: u32) -> [u32; 2] {
        [read_usize(record + competition::NATION), read_usize(record + competition::CONTINENT)]
    }

    fn most(years: &BTreeMap<i32, u32>) -> Option<i32> {
        years.iter().max_by_key(|(year, n)| (**n, **year)).map(|(year, _)| *year)
    }

    unsafe fn year(&self, record: u32) -> Option<i32> {
        self.0.get(&Seasons::place(record)).and_then(Seasons::most)
    }

    unsafe fn of_nation(&self, row: u32) -> Option<i32> {
        self.0.iter().find(|(place, _)| place[0] != 0 && read_u32(place[0]) == row).and_then(|(_, years)| Seasons::most(years))
    }
}

/// The country whose clubs have a competition as their division, not the other one of a state's; `None` for a cup.
fn ladder_of(play: &Play) -> Option<&str> {
    let division = play.file.at("class.type").str() == Some("league") || play.is_division();
    play.value("identity.nation").str().filter(|_| division && !play.by_state())
}

/// The divisions of a country are of one season: when one of them begins again, and may take clubs of the ones below, the others that have not begun do too.
unsafe fn begin_together(all: &mut [One]) {
    let of = |one: &One| one.play().and_then(|play| ladder_of(&play).map(str::to_string));
    let again: BTreeSet<String> = all.iter().filter(|one| one.fate == Fate::Again).filter_map(of).collect();
    for one in all.iter_mut().filter(|one| one.fate == Fate::GoesOn && one.played == 0 && of(one).is_some_and(|nation| again.contains(&nation))) {
        if one.play().is_some_and(|play| ahead(&play)) {
            one.fate = Fate::Again;
        }
    }
}

/// After the save's `*.tmp` files are out and its database is loaded: what each competition takes of them, and the matches that go
/// out of the calendar with what it does not take.
pub(crate) unsafe fn prepare(temporary: *const u8) {
    if !loading() {
        return;
    }
    linha("central: another version's save: awards.dat is left: the individual awards of the year begin again, as in a new career");
    let folder = folder_of(temporary);
    let today = *locked(&TODAY);
    core::ptr::copy_nonoverlapping(today.as_ptr(), G_CURRENT_DATE as *mut u8, today.len()); // (the game reads it later, after the table of nations)
    let first = (read_i32(G_CLUB_COMP_COUNT) - LOAD_DB_RESERVE_COMPS).max(0) as u32;
    let (mut files, tournaments, mut calendar) = (files(&folder), tournaments(&folder, first), Calendar::read(&folder));
    files.retain(|row, _| !tournaments.contains(row));
    let played = calendar.played();
    let read = |path: &PathBuf| std::fs::read(path).ok().and_then(|bytes| Some((Saved::read(&bytes)?, bytes)));
    let saved: BTreeMap<u32, (Saved, Vec<u8>)> = files.iter().filter(|(row, _)| **row < first).filter_map(|(row, path)| Some((*row, read(path)?))).collect();
    let (seasons, mut all) = (Seasons::of(&saved), Vec::new());
    for (row, path) in &files {
        let record = club_comp_record(*row as u32);
        let id = central::id_of(record).filter(|_| *row < first && !central::off_comp(record));
        let count = |year: i32| played.get(&(*row, year)).copied().unwrap_or(0);
        match id.zip(saved.get(row)).filter(|_| central::class_of(record).is_some()) {
            Some((id, (saved, file))) => {
                let (fate, year, stages) = fate(record, saved, seasons.year(record), count);
                all.push(One { row: *row, id, saved, file, fate, year, stages, played: count(year) });
            }
            // (the game's own code reads a file of its own class alone)
            None if id.is_some() => linha(&format!("central: another version's save: {} (row {row}): the game's own code plays it, from its beginning", id.unwrap_or_default())),
            None => {
                linha(&format!("central: another version's save: \"{}\" (row {row}): no file has it: it is not played in this career", central_mend::name_of(record)));
                locked(&TOLD).insert(*row, (Fate::Gone, false));
            }
        }
        let _ = std::fs::remove_file(path);
    }
    begin_together(&mut all);
    let mut kept = Vec::new();
    for one in &all {
        one.tell();
        locked(&YEARS).insert(one.row, one.year);
        if matches!(one.fate, Fate::GoesOn | Fate::AsItStands) && one.write(&folder) {
            kept.push(one.row);
        }
        if one.fate == Fate::Rests {
            locked(&AT_REST).insert(one.row);
        }
        if let Some(clubs) = one.who_entered(read_i32(G_CLUB_COUNT).max(0) as u32) {
            locked(&ENTERED).insert(one.row, clubs);
        }
        // (the lower divisions that a country has in this career only when the player asks for them, and the save has)
        if one.fate != Fate::Gone && central::file(one.id).is_some_and(|file| central_data::left_out(one.id, &file)) {
            let nation = Nation(read_usize(club_comp_record(one.row as u32) + competition::NATION));
            nation.set_league_selected(nation.league_selected() | league_selected::LOWER_DIVISIONS_LOADED);
        }
    }
    for row in files.keys().filter(|row| !kept.contains(row)) {
        calendar.take_out(*row, all.iter().find(|one| one.row == *row && one.fate == Fate::Again).map(|one| one.year));
    }
    calendar.write();
    take_out_checks(&folder, |row| files.contains_key(&(row as u32)) && !kept.contains(&(row as u32)));
    central_store::set_state(SEASONS, Json::Obj(all.iter().filter(|one| kept.contains(&one.row)).filter_map(|one| one.season()).collect()));
    refresh();
    // the club cups of a continent go on here too when the career plays none of its countries
    let of_clubs = |one: &&One| one.saved.active && central::file(one.id).is_some_and(|file| !of_nations(&file));
    let continents: BTreeSet<u32> = all.iter().filter(of_clubs).map(|one| Seasons::place(club_comp_record(one.row as u32))).filter(|[nation, continent]| *nation == 0 && *continent != 0).map(|[_, continent]| read_u32(continent)).collect();
    central_store::set_state(CONTINENTS, continents.into_iter().map(|row| Json::from(row as i64)).collect::<Vec<_>>().into());
    // the ones the save does not have are in the season of the others, and rest when it is under way
    for id in central::comp_ids() {
        let Some(row) = central::row_of(id).filter(|row| !files.contains_key(row)) else { continue };
        let record = club_comp_record(row as u32);
        let Some(year) = seasons.year(record).filter(|_| central::class_of(record).is_some() && !central::off_comp(record)) else { continue };
        locked(&YEARS).insert(row, year);
        let begun = |play: &Play| every(&play.file) == 1 && !of_nations(&play.file) && !ahead(play);
        if Play::of(record, year).is_some_and(|play| !central_data::left_out(id, &play.file) && begun(&play)) {
            linha(&format!("central: another version's save: {id}: the save does not have it, and its season of {year} is under way: it rests until the next"));
            locked(&AT_REST).insert(row);
        }
    }
    central_nation::go_on(|nation| seasons.of_nation(nation));
    // a club whose division is one of the rows of the friendlies is in none, and so is one whose state's championship is a cup by the files
    let (comps, lower) = (club_comp_record(first as u32), club_comp_record(read_u32(KEY_CLUB_COMP_A_LOWER_DIVISION) as u32));
    let cups: Vec<u32> = files.keys().map(|row| club_comp_record(*row as u32)).filter(|record| {
        let class = |play: &Play| matches!(play.file.at("class.type").str(), Some("cup" | "super_cup" | "group_cup")) && !play.is_division();
        Play::of(*record, seasons.year(*record).unwrap_or_default()).is_some_and(|play| class(&play))
    }).collect();
    for club in (0..read_i32(G_CLUB_COUNT).max(0) as i32).map(|k| club_at(k)) {
        for (field, to) in [(club::DIVISION, lower), (club::LAST_DIVISION, lower), (club::RESERVE_DIVISION, 0)] {
            let of = read_usize(club.addr() + field);
            if of >= comps || to == 0 && cups.contains(&of) {
                write_usize(club.addr() + field, to);
            }
        }
    }
}

/// The matches of two legs still to be looked at (`check_fixture_legs.tmp`: a count and 15 bytes each, the row first), without the ones of the
/// competitions that go.
fn take_out_checks(folder: &Path, gone: impl Fn(i32) -> bool) {
    let path = folder.join("check_fixture_legs.tmp");
    let Some(file) = std::fs::read(&path).ok().filter(|f| f.len() > 2) else { return };
    let kept: Vec<&[u8]> = file[2..].chunks_exact(15).filter(|c| !gone(i32::from_le_bytes([c[0], c[1], c[2], c[3]]))).collect();
    let _ = std::fs::write(path, [&(kept.len() as u16).to_le_bytes()[..], &kept.concat()[..]].concat());
}

/// The season a competition of the save is made in; the game's own count for every other.
pub(crate) unsafe fn year_of(record: u32, year: u32) -> u32 {
    if loading() { locked(&YEARS).get(&read_u32(record)).map_or(year, |y| *y as u32) } else { year }
}

/// In the place of the row of a continent: all of them.
const EVERY_ONE: i64 = -1;

/// Whether the career plays the club cups of a continent although it plays none of its countries, as the version that began it does, or as
/// the option asked when it began (`play_every_cup`).
pub(crate) unsafe fn plays_the_cups_of(continent: u32) -> bool {
    continent != 0 && central_store::with_state(CONTINENTS, |rows| rows.arr().iter().filter_map(Json::int).any(|row| row == EVERY_ONE || row == read_u32(continent) as i64))
}

/// Option `continental_cups_always`: a new career has the club cups of every continent, whatever countries it plays. The career keeps it: the
/// option changed later is for the next one.
pub(crate) fn play_every_cup() {
    if option_on!("continental_cups_always") && !opt_legends::alone() {
        central_store::set_state(CONTINENTS, vec![Json::from(EVERY_ONE)].into());
        central::announce("central: the club cups of every continent are played (option continental_cups_always)".to_string());
    }
}

/// Whether a competition being made rests until its next season.
pub(crate) unsafe fn rests(record: u32) -> bool {
    loading() && locked(&AT_REST).contains(&read_u32(record))
}

/// A season that goes on in the shape the save had: the numbers of its stages in the file, and the clubs and the round robins of its own table.
#[derive(Clone)]
pub(crate) struct Before {
    pub(crate) stages: Vec<i32>,
    pub(crate) clubs: i64,
    pub(crate) legs: i64,
}

type Kept = Vec<(String, i32, Before)>;

/// The ones of the career in memory, read of its state once.
static KEPT: Mutex<(u32, Kept)> = Mutex::new((0, Vec::new()));

fn kept() -> std::sync::MutexGuard<'static, (u32, Kept)> {
    let mut kept = locked(&KEPT);
    if kept.0 != central_store::generation() {
        let int = |v: &Json| v.int().unwrap_or(0);
        let one = |(id, v): &(String, Json)| (id.clone(), int(v.get("year")) as i32, Before { stages: v.get("stages").arr().iter().map(|n| int(n) as i32).collect(), clubs: int(v.get("clubs")), legs: int(v.get("legs")) });
        *kept = (central_store::generation(), central_store::with_state(SEASONS, |all| all.members().iter().map(one).collect()));
    }
    kept
}

fn refresh() {
    locked(&KEPT).0 = 0;
}

/// That season of a competition; `None` for almost every one.
pub(crate) fn before(id: &str, year: i32) -> Option<Before> {
    kept().1.iter().find(|(of, y, _)| of == id && *y == year).map(|(_, _, before)| before.clone())
}

/// The career of the save `opened` is loaded: what is not in it goes out, what the game would trip over later is put right, it is saved by another
/// name from here on, and the player hears once of that and of what was given up.
pub(crate) unsafe fn loaded(opened: *const u8) {
    if !loading() {
        return;
    }
    LOADING.store(false, Relaxed);
    without_the_ones_not_held();
    end_loans_without_a_club();
    complete_statistics();
    let name = another_name(opened);
    write_the_notice(&name);
}

/// The notice of a career of another version, over the screens of the first turn in it. (The load is made from the setup screens: a box over them would
/// leave the player there, out of the career.)
pub(crate) unsafe fn tell() {
    let lines = core::mem::take(&mut *locked(&NOTICE));
    central_gate::show(pick(central_gate::language(), "A career of another version", "Carreira de outra versão"), &lines);
}

/// The name such a career is saved by from here on: the one of its file and the words that say it is ours, once, with a number when there is a file by it
/// already; at most `room` bytes.
fn name_of_ours(own: &[u8], lang: Lang, room: u32, taken: impl Fn(&[u8]) -> bool) -> Vec<u8> {
    let words = |lang: Lang| pick(lang, " - no DLL", " - sem DLL").as_bytes();
    let digits = own.iter().rev().take_while(|b| b.is_ascii_digit()).count();
    let numbered = own[..own.len() - digits].strip_suffix(b" ").filter(|_| digits > 0);
    let base = [Some(own), numbered].into_iter().flatten().find_map(|name| [Lang::En, Lang::Pt].into_iter().find_map(|l| name.strip_suffix(words(l)))).unwrap_or(own);
    let name = |k: u32| {
        let end = if k == 1 { words(lang).to_vec() } else { [words(lang), format!(" {k}").as_bytes()].concat() };
        [&base[..base.len().min(room.saturating_sub(end.len() as u32) as usize)], &end].concat()
    };
    (1..1000).map(name).find(|name| !taken(name)).unwrap_or_else(|| name(1000))
}

/// The game saves a career by the name in its configuration (by hand, by itself and in the copy before the turnover), which a load gives the one of the
/// file: here it gets another, that no file has. The version that made the save goes on with its own, and nothing is written over.
unsafe fn another_name(opened: *const u8) -> String {
    // what the configuration holds of the name, and the most a path may have: both without the zero
    const NAME: u32 = 0xff;
    const PATH: u32 = 0x103;
    let bytes = |at: u32| core::ffi::CStr::from_ptr(at as *const core::ffi::c_char).to_bytes().to_vec();
    let (opened, config) = (bytes(opened as u32), read_usize(G_CONFIG));
    let (its_folder, file) = opened.split_at(opened.iter().rposition(|b| matches!(b, b'\\' | b'/' | b':')).map_or(0, |at| at + 1));
    let own = &file[..file.iter().rposition(|b| *b == b'.').unwrap_or(file.len())];
    let mut folder = bytes(config + MENUBAR_CONFIG_SAVE_FOLDER);
    if folder.last().is_some_and(|b| !matches!(b, b'\\' | b'/' | b':')) {
        folder.push(b'\\');
    }
    let taken = |name: &[u8]| [&folder[..], its_folder].iter().any(|folder| exe::utils_file_exists([folder, name, b".sav\0"].concat().as_ptr() as u32) != 0);
    let name = name_of_ours(own, central_gate::language(), NAME.min(PATH.saturating_sub((folder.len() + 4) as u32)), taken);
    core::ptr::copy_nonoverlapping([&name[..], b"\0"].concat().as_ptr(), (config + config::SAVE_NAME) as *mut u8, name.len() + 1);
    name.iter().map(|b| *b as char).collect()
}

/// Whether the career holds the competition of a row; `u32::MAX`, a mark of none, is no fault.
unsafe fn held(row: u32) -> bool {
    row == u32::MAX || (row as i32) < read_i32(G_COMP_OBJECT_COUNT) && central_stages::comp_object(row) != 0
}

/// No match is left of a competition that is not here, and no club has the mark of such a cup, which the transfer market reads.
unsafe fn without_the_ones_not_held() {
    for club in (0..read_i32(G_CLUB_COUNT).max(0) as u32).map(|k| [club_at(k as i32).addr() + club::CONTINENTAL_COMP_ID, read_usize(G_CLUB_STATE_TABLE) + 6 * k]) {
        club.into_iter().filter(|at| !held(read_u32(*at))).for_each(|at| write_u32(at, u32::MAX));
    }
    let without = central_watch::take_out_of(|row| !held(row as u32));
    if without > 0 {
        linha(&format!("central: another version's save: {without} matches of competitions that are not here leave the calendar"));
    }
}

/// Whoever was at a club without a country lost it as the database loaded, and the loan he was there by goes with it: the game shows a box over it
/// (contract_manager.cpp 5929) the day he moves.
unsafe fn end_loans_without_a_club() {
    let contracts = read_usize(G_CONTRACT_MANAGER);
    let lent: Vec<Staff> = (0..read_i32(G_STAFF_COUNT).max(0) as i32).map(|k| staff_at(k)).filter(|p| p.club_job().is_null() && exe::contract_manager_get_loan_contract(contracts, *p) != 0).collect();
    if !lent.is_empty() {
        linha(&format!("central: another version's save: {} people on loan at a club without a country: the loans end", lent.len()));
        lent.iter().for_each(|p| remove_loan_contract(contracts, p.addr() as *const i32));
    }
}

/// The game reads a club's entry in the statistics of its division without asking for one, and that version keeps the first group's alone.
unsafe fn complete_statistics() {
    let mut entries = 0;
    for club in (0..read_i32(G_CLUB_COUNT).max(0) as i32).map(|k| club_at(k)) {
        for row in [club.division(), club.reserve_division()].into_iter().filter(|d| !d.is_null()).map(|d| read_u32(d.addr())).filter(|row| held(*row)) {
            let stats = League(central_stages::comp_object(row)).comp_stats();
            if stats != 0 && exe::comp_stats_find_club_entry(stats, club) == 0 {
                exe::comp_stats_add_club_entry(stats, club);
                entries += 1;
            }
        }
    }
    if entries > 0 {
        linha(&format!("central: another version's save: {entries} clubs had no place in the statistics of their division"));
    }
}

/// The name the career is saved by from here on, how many competitions go on and how many begin again, and by name what is lost, the ones of the
/// countries the career plays first.
unsafe fn write_the_notice(name: &str) {
    let (lang, mut told) = (central_gate::language(), core::mem::take(&mut *locked(&TOLD)));
    for (row, (fate, lost)) in told.iter_mut().filter(|(row, (fate, _))| *fate != Fate::Gone && !held(**row)) {
        linha(&format!("central: another version's save: \"{}\" (row {row}): this career does not hold it, as one begun here would not", central_mend::name_of(club_comp_record(*row as u32))));
        (*fate, *lost) = (Fate::Gone, false);
    }
    let count = |fate: Fate| told.values().filter(|t| t.0 == fate).count();
    linha(&format!("central: another version's save: {} competitions go on, {} with their tables alone, {} begin again, {} rest and {} are not played", count(Fate::GoesOn), count(Fate::AsItStands), count(Fate::Again), count(Fate::Rests), count(Fate::Gone)));
    let mut lines = vec![
        pick(lang, "This career is of another version of the game. Its people, clubs, contracts and money are as they were.", "Esta carreira é de outra versão do jogo. As pessoas, os clubes, os contratos e o dinheiro estão como estavam.").to_string(),
        match lang { // (the name last: a long one is cut)
            Lang::En => format!("The old file stays as it is. From here on the career is saved as: {name}"),
            Lang::Pt => format!("O arquivo antigo fica como está. A carreira passa a ser salva em: {name}"),
        },
        match lang {
            Lang::En => format!("The competitions go on by the files of this one: {} from where they were, and {} begin their season again. So do the awards of the year.", count(Fate::GoesOn), count(Fate::Again)),
            Lang::Pt => format!("As competições seguem pelos arquivos desta: {} de onde estavam, e {} recomeçam a temporada. Os prêmios do ano também recomeçam.", count(Fate::GoesOn), count(Fate::Again)),
        }];
    let lost = |fate: Fate| {
        let mut rows: Vec<u32> = told.iter().filter(|(_, (of, lost))| *of == fate && (*lost || fate != Fate::Again)).map(|(row, _)| *row).collect();
        rows.sort_by_key(|row| { let nation = Nation(read_usize(club_comp_record(*row as u32) + competition::NATION)); nation.is_null() || nation.league_selected() == 0 });
        rows.into_iter().map(|row| central_mend::name_of(club_comp_record(row as u32))).collect::<Vec<_>>().join(", ")
    };
    for (fate, en, pt) in [(Fate::Again, "The matches already played are given up in", "Perdem os jogos já disputados"), (Fate::AsItStands, "Go on with the table they have, without later stages", "Seguem com a tabela que têm, sem fases depois"),
        (Fate::Rests, "Rest until the next season", "Param até a próxima temporada"), (Fate::Gone, "Are not played here", "Não são jogadas aqui")] {
        let names = lost(fate);
        if !names.is_empty() {
            lines.push(format!("{}: {names}.", pick(lang, en, pt)));
        }
    }
    lines.iter().for_each(|line| linha(&format!("central: another version's save: the player hears: {line}")));
    *locked(&NOTICE) = lines;
}

#[cfg(test)]
mod tests {
    use super::*;
    use cm0102_central::season::Season;

    fn play(class: &str, clubs: i64, stages: &str) -> Play {
        let file = Json::parse(&format!(r#"{{"class": {{"type": "{class}"}}, "rules": {{"legs": 1}}, "stages": [{stages}]}}"#)).unwrap();
        Play { id: "x", file: std::sync::Arc::new(file), season: Season { year: 2026, clubs, legs: 1, ..Season::default() }, mended: false, list_drawn: Default::default(), pots_drawn: Default::default() }
    }

    fn saved(own: Part, stages: &[Part], count: u32) -> Saved {
        let mut of = Saved::default();
        (of.year, of.active, of.own, of.stages, of.stage_count) = (2026, true, own, stages.to_vec(), count as usize);
        of
    }

    /// The league stage of a continental cup is the seventh stage of the file and the second of the save: the play-off and the last rounds come after it.
    #[test]
    fn a_season_goes_on_from_the_stage_it_is_at() {
        let table = |clubs: u32| Part { table: true, clubs: clubs as usize, rounds: 8, legs: 1, ties: Vec::new() };
        let knockout = |ties: &[u32]| Part { table: false, clubs: ((2 * ties[0]) as usize), rounds: ties.len(), legs: 0, ties: ties.to_vec().into_iter().map(|x| x as usize).collect::<Vec<_>>() };
        let round = r#"{"draw": {"date": "01/05"}, "match": {"date": "08/05", "weekday": "sun", "slot": "evening"}, "home": 0, "name": 130, "bits": [0, 513, 0], "match_category": 8, "teams": [16, 8, 16, 0], "pairing": [0, 1, 0], "prizes": [0, 0, 0]}"#;
        let file = play("cup", 0, &format!(r#"{{"type": "knockout", "stage": -1}}, {{"type": "knockout", "stage": 0}}, {{"type": "knockout", "stage": 1}}, {{"type": "groups", "stage": 2, "size": 36}}, {{"type": "knockout", "stage": 3, "rounds": [{round}]}},
            {{"type": "knockout", "stage": 4}}"#));
        let own = knockout(&[14, 12]);
        assert_eq!(follows(&file, &saved(own.clone(), &[knockout(&[2, 4]), table(36)], 4)), Some(vec![1, 2, 3, 4]));
        assert_eq!(follows(&file, &saved(own.clone(), &[knockout(&[2, 4]), table(36), knockout(&[8])], 4)), Some(vec![1, 2, 3, 4]));
        assert_eq!(follows(&file, &saved(own.clone(), &[table(6), table(6)], 3)), None, "tables of another size");
        assert_eq!(follows(&file, &saved(own, &[], 4)), None, "the last round of its own may not give who goes on");
        // a league: its own table first, and then the stages as the file has them
        let league = play("league", 10, r#"{"type": "league", "stage": 0}, {"type": "league", "stage": 1, "size": 8, "decides": "places"}, {"type": "knockout", "stage": 2}"#);
        assert_eq!(follows(&league, &saved(table(10), &[table(10)], 4)), Some(vec![0, 1, 2]));
        assert_eq!(follows(&league, &saved(table(6), &[table(6)], 3)), None);
        // a later table that lists where its clubs come from, and not how many they are
        let listed = play("league", 10, r#"{"type": "league", "stage": [0, 1], "sides": [["table:1", "table:2", "table:3"], ["table:4", "table:5"]]}, {"type": "knockout", "stage": 2}"#);
        assert_eq!([follows(&listed, &saved(table(10), &[table(3), table(2)], 3)), follows(&listed, &saved(table(10), &[table(10)], 3))], [Some(vec![0, 1, 2]), None]);
        assert_eq!(follows(&league, &saved(knockout(&[2]), &[], 0)), None, "another kind of competition");
        // the groups that the file makes with the table: a save without them has another season
        let grouped = play("league", 10, r#"{"type": "groups", "stage": [0, 1], "phase": 0}, {"type": "knockout", "stage": 2, "phase": 1}"#);
        assert_eq!([follows(&grouped, &saved(table(10), &[], 3)), follows(&play("league", 10, r#"{"type": "knockout", "stage": 0, "phase": 1}"#), &saved(table(10), &[], 0))], [None, Some(vec![0])]);
    }

    /// The words come once whatever language they are in, a name with a file by it gets a number, and a long one is cut before them.
    #[test]
    fn the_name_a_career_is_saved_by() {
        let name = |own: &str, lang: Lang, room: u32, there: &[&str]| {
            String::from_utf8(name_of_ours(own.as_bytes(), lang, room, |n| there.iter().any(|t| t.as_bytes() == n))).unwrap()
        };
        assert_eq!([name("Lucas", Lang::Pt, 255, &["Lucas"]), name("Lucas", Lang::En, 255, &[])], ["Lucas - sem DLL", "Lucas - no DLL"]);
        assert_eq!(name("Lucas", Lang::Pt, 255, &["Lucas", "Lucas - sem DLL", "Lucas - sem DLL 2"]), "Lucas - sem DLL 3");
        // the file opened has the words already: they are not said twice, and it is not written over
        assert_eq!([name("Lucas - no DLL", Lang::Pt, 255, &["Lucas - no DLL"]), name("Lucas - sem DLL", Lang::Pt, 255, &["Lucas - sem DLL"])], ["Lucas - sem DLL", "Lucas - sem DLL 2"]);
        assert_eq!(name("Lucas - sem DLL 2", Lang::Pt, 255, &["Lucas - sem DLL", "Lucas - sem DLL 2"]), "Lucas - sem DLL 3");
        assert_eq!([name("Temporada 2027", Lang::Pt, 255, &[]), name("abcdefghij", Lang::Pt, 15, &[])], ["Temporada 2027 - sem DLL", "abcde - sem DLL"]);
    }

    /// The places of a country are for the clubs the save has in the cup, the later ones first; the file's own take what is left, and no club enters twice.
    #[test]
    fn who_enters_a_cup_that_begins_again() {
        // the clubs 1 to 4 of one country, the third in a later stage, and 9 of another that the save does not have
        let own = [(1, 7, 0), (2, 7, 0), (3, 7, 2), (9, 8, 0), (4, 7, 0)];
        assert_eq!(seated(&own, &[(2, 7, 0), (5, 7, 3)]), [2, 3, 5, 9, 1]);
        assert_eq!(seated(&own, &[(5, 7, 0), (6, 7, 0), (7, 7, 0), (1, 7, 3), (8, 7, 0)]), [5, 6, 1, 9, 7]);
        assert_eq!(seated(&own, &[]), [1, 2, 3, 9, 4]);
    }

    /// Two bodies, one with two players and a ban to come, and the lists that close the file.
    #[test]
    fn the_bodies_of_a_save() {
        let file = |last: u32| [&2u32.to_le_bytes()[..], &[1; 28], &1i16.to_le_bytes(), &[0; 0x70], &[0; 6], &1i16.to_le_bytes(), &[0; 20], &[0; 2], &2i16.to_le_bytes(), &vec![0; last as usize][..]].concat();
        assert_eq!([bodies_in(&file(20)), bodies_in(&file(19)), bodies_in(&[])], [Some(2), None, None]);
    }

    #[test]
    fn the_matches_that_go_out() {
        let game = |row: u32, season: i16, goals: i8| {
            let mut g = vec![0u8; fixture::SIZE as usize];
            g[..4].copy_from_slice(&row.to_le_bytes());
            g[fixture::SEASON_YEAR as usize..(fixture::SEASON_YEAR + 2) as usize].copy_from_slice(&season.to_le_bytes());
            g[fixture::HOME_GOALS as usize] = goals as u8;
            g
        };
        let file = [&4u32.to_le_bytes()[..], &game(7, 2026, 1), &game(7, 2027, 0), &game(7, 2027, -1), &game(8, 2027, -1)].concat();
        let calendar = |again| {
            let mut c = Calendar { files: vec![(PathBuf::new(), file.clone(), false)] };
            c.take_out(7, again);
            (c.files[0].1[0], c.files[0].1.len(), c.files[0].2, c.played().values().sum::<u32>())
        };
        assert_eq!((calendar(None), calendar(Some(2027))), ((3, (4 + 3 * fixture::SIZE) as usize, true, 2), (2, (4 + 2 * fixture::SIZE) as usize, true, 1)));
    }
}
