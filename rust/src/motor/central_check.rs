//! The hub's original library against the game's code (`CM_CENTRAL_CHECK=1`): each day, every rule the objects of the
//! competitions hold (and of their stages, as they appear) against the competition's file; on the first day, the round
//! table of every stage in seventeen seasons and the ruling bodies, whose card rules are compared at every verdict
//! (`central_discipline`). What differs is logged once; nothing in the game changes. The library is
//! what the player edits from, so a wrong value in it is a wrong answer to him and an edit that seems to do nothing.
use super::central::{announce, hub_id_of, original, season};
use super::*;
use cm0102_central::json::Json;
use cm0102_central::rounds::{rounds_of, write_stage, CUP_RECORD, LEAGUE_RECORD};
use cm0102_central::rules::{said, LEAGUE_ONLY, RULES, STRUCTURE};
use cm0102_central::season::{stage_at, stage_numbers, stage_value, value, Season};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::AtomicI32;
use std::sync::{Mutex, OnceLock};

pub(crate) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| crate::win::ambiente("CM_CENTRAL_CHECK"))
}

/// The day's check (`game_update_comps_for_date`).
pub(crate) unsafe fn daily() {
    static ROUNDS: AtomicBool = AtomicBool::new(false);
    static SEEN: Mutex<BTreeSet<(u32, u8, i16)>> = Mutex::new(BTreeSet::new());
    crate::timed!("day: hub invariants", central_invariants::daily(on()));
    if !on() {
        return;
    }
    central_season::clubs();
    central_discipline::check_lists();
    static TOLD: AtomicI32 = AtomicI32::new(-1);
    let today = read_i16(G_CURRENT_DATE) as i32;
    if [0, 90, 170, 181, 300].contains(&today) && TOLD.swap(today, Relaxed) != today {
        linha(&format!("central marks: day {} of {}: {}", read_i16(G_CURRENT_DATE), read_i16(G_CURRENT_DATE_YEAR), central_continental::told()));
    }
    let first = !ROUNDS.swap(true, Relaxed);
    let mut checked = 0;
    let mut seen = SEEN.lock().unwrap();
    for row in 0..read_i32(G_COMP_OBJECT_COUNT).max(0) as u32 {
        let comp = read_usize(read_usize(G_COMP_OBJECT_TABLE) + row * 4);
        let Some((id, file)) = hub_id_of(row as u32).filter(|_| comp != 0).and_then(|id| Some((id, original(id)?))) else { continue };
        // the array of stages is not cleared: only those up to the current one are there
        let (stages, current) = (League(comp).stages(), League(comp).current_stage() as i32);
        let begun = (0..if stages != 0 { current + 1 } else { 0 }).map(|k| read_usize(stages + 4 * k as u32));
        for object in std::iter::once(comp).chain(begun).filter(|o| *o != 0) {
            // once a season: the prize fund goes down as it is paid, the clubs that go through are counted again
            if seen.insert((row, League(object).stage_index(), League(object).year())) {
                values(id, &file, object);
            }
        }
        if first {
            if !file.get("class").has("name_only") {
                tables(id, &file, comp);
            }
            checked += 1;
        }
    }
    if first {
        central_discipline::check_bodies();
        linha(&format!("central check: {} competitions", checked));
    }
}

/// The stage of the file that is one of the object's: the same number or, of a class of the game with stages the hub leaves
/// out, its place in `exe.stages`.
unsafe fn in_file(file: &Json, comp: League, stage: i32) -> Option<i32> {
    match file.at("exe.stages").arr() {
        numbers if numbers.is_empty() || stage < 0 || central::class_of(comp.competition().addr()).is_some() => Some(stage),
        numbers => numbers.iter().position(|n| n.int() == Some(stage as i64)).map(|k| k as i32),
    }
}

/// The rules an object holds.
unsafe fn values(id: &str, file: &Json, object: u32) {
    let comp = League(object);
    let league = comp.comp_type() == comp_type::LEAGUE;
    let Some(stage) = in_file(file, comp, comp.stage_index() as i8 as i32) else { return };
    let season = season(comp, file);
    let tell = |what: &str, library: &Json, code: i64| {
        announce(format!("central check: {} stage {}: {} is {} in the library, {} in the game", id, stage, what, library.text().split_whitespace().collect::<String>(), code));
    };
    // the clubs of the whole competition: the object holds its first group's, and none before the draw
    let total = stage_at(file, stage, league).is_some() || comp.club_count() == 0;
    // the bench of a stage's matches is the parent's routine's, not its object's (`central_transfers::bench` compares it)
    let of_parent = |path: &str| stage != -1 && matches!(path, "rules.bench" | "rules.subs");
    for r in RULES.iter().chain(&STRUCTURE).filter(|r| (league || r.at < LEAGUE_ONLY) && !(total && r.path == "table.clubs") && !of_parent(r.path)) {
        let code = core::slice::from_raw_parts((object + (r.at as u32)) as *const u8, r.size);
        // null, a text ("parent"), -1: the code works it out
        for v in said(file, r, stage, league, &season).into_iter().flatten().filter(|v| !v.is_null() && v.str().is_none() && v.int() != Some(-1)) {
            // a fund by the prize of the last place, over the clubs of the competition's own table
            let fund = v.get("share").int().map(|share| {
                let places = value(file, "table.clubs", &season).and_then(Json::int).unwrap_or(0);
                Json::from(share * places * (places + 1) / 2)
            });
            let v = fund.as_ref().unwrap_or(v);
            if (r.raw)(v).is_none_or(|raw| raw.to_le_bytes()[..r.size] != *code) {
                tell(r.path, v, code.iter().rev().fold(0, |n, b| n << 8 | *b as i64));
            }
        }
    }
    if let (true, Some(share)) = (league && stage == -1, value(file, "table.prize_share", &season).filter(|v| v.int().is_some_and(|n| n != 0))) {
        let places = comp.club_count() as i64;
        if share.int().map(|n| n * places * (places + 1) / 2) != Some(comp.prize_fund() as i64) {
            tell("table.prize_share", share, comp.prize_fund() as i64);
        }
    }
}

/// The round tables of a competition's stages.
unsafe fn tables(id: &str, file: &Json, comp: u32) {
    let object = League(comp);
    let create: unsafe extern "thiscall" fn(u32, i32, *mut i16, *mut i16, *mut i32) -> u32 = core::mem::transmute((read_usize(read_usize(comp) + comp_vtable::CREATE_SCHEDULE)) as usize);
    let own_year = object.year();
    let last = (object.stage_count() as i32).max(stage_numbers(file).max().map_or(0, |n| n as i32 + 1));
    let mut found: BTreeMap<(i32, String), Vec<i32>> = BTreeMap::new();
    for year in 1999..2016 {
        object.set_year(year as i16);
        let season = season(object, file);
        for stage in if id == "usa_mls" { -3 } else { -1 }..last {
            let (mut n, mut label, mut league) = (0i16, 0i16, 0i32);
            let table = create(comp, stage, &mut n, &mut label, &mut league);
            let Some(stage) = in_file(file, object, stage) else {
                exe::crt_free(table);
                continue;
            };
            let wrong = if table != 0 {
                let code = core::slice::from_raw_parts(table as *const u8, (n.max(0) as u32 * ((if league != 0 { LEAGUE_RECORD } else { CUP_RECORD }) as u32)) as usize);
                let wrong = compare(file, stage, &season, league != 0, code);
                let of = |k: u32, member: &str| stage_value(file, k as usize, member, &season).and_then(Json::int);
                let named = match stage_at(file, stage, league != 0) {
                    // (of groups that count from `label_base` the `label` is what the news call the phase)
                    Some((k, _)) => of(k as u32, "label_base").map(|base| base + stage as i64).or_else(|| of(k as u32, "label")),
                    None => value(file, "table.label", &season).filter(|_| stage == -1).and_then(Json::int),
                };
                exe::crt_free(table);
                wrong.or_else(|| named.filter(|l| *l != label as i64).map(|l| format!("label {:#x} in the library, {:#x} in the game", l, label)))
            } else {
                // (a half whose rounds are the main table's has none of its own; one found by its kind may not be there)
                let has = |league: bool| matches!(rounds_of(file, stage, league, &season, u32::MAX as usize), Ok(Some(_)))
                    && stage_at(file, stage, league).is_none_or(|(k, _)| file.get("stages").arr()[k].has("stage") && stage_value(file, k, "rounds_from_main", &season).is_none());
                (has(true) || has(false)).then(|| "rounds in the library, none in the game".to_string())
            };
            if let Some(w) = wrong {
                found.entry((stage, w)).or_default().push(year);
            }
        }
    }
    object.set_year(own_year);
    for ((stage, wrong), years) in found {
        announce(format!("central check: {} stage {}: {} ({} seasons from {})", id, stage, wrong, years.len(), years[0]));
    }
}

/// What the library says of a round table of the game's, with the condition that fits it best among those only the code
/// knows.
fn compare(file: &Json, stage: i32, season: &Season, league: bool, code: &[u8]) -> Option<String> {
    let size = if league { LEAGUE_RECORD } else { CUP_RECORD };
    let written = |stage: i32, facts: &[&str]| {
        let mut table = code.to_vec();
        write_stage(file, stage, &Season { facts: facts.to_vec(), ..season.clone() }, league, &mut table).map(|has| has.then_some(table))
    };
    let apart = |t: &[u8]| t.iter().zip(code).filter(|(a, b)| a != b).count();
    if !league {
        // the table above starts as the game's: days of single matches the library lacks would not show in it
        let rounds = rounds_of(file, stage, league, season, code.len() / size).ok().flatten().unwrap_or_default();
        if let Some(r) = rounds.iter().zip(code.chunks_exact(size)).position(|(r, c)| c[0xe] & 1 != 0 && c[0x29] != 0xff && r.json.get("match_days").is_null()) {
            return Some(format!("round {}: its matches have days of their own in the game, none in the library", r + 1));
        }
    }
    let conditions = season.open_conditions(file);
    let cases = std::iter::once(&[][..]).chain(conditions.chunks(1));
    let mut best: Option<(u32, Vec<u8>)> = None;
    let mut why = String::new();
    for facts in cases {
        match written(stage, facts) {
            Ok(Some(t)) if best.as_ref().is_none_or(|b| apart(&t) < (b.0 as usize)) => best = Some((apart(&t) as u32, t)),
            Ok(Some(_)) => {}
            Ok(None) => why = format!("{} rounds in the game, none in the library", code.len() / size),
            Err(e) => why = e,
        }
    }
    let said = match best {
        Some((0, _)) => return None,
        Some((_, t)) => {
            let at = (0..code.len()).find(|&i| t[i] != code[i])?;
            let rounds = (0..code.len() / size).filter(|r| t[r * size..(r + 1) * size] != code[r * size..(r + 1) * size]).count();
            let teams = |t: &[u8]| t.chunks_exact(size).map(|r| r[0x18..0x20].chunks_exact(2).map(|w| u16::from_le_bytes([w[0], w[1]]).to_string()).collect::<Vec<_>>().join("/")).collect::<Vec<_>>().join(" ");
            if !league && (0x18..0x20).contains(&(at % size)) {
                return Some(format!("teams {} in the library, {} in the game", teams(&t), teams(code)));
            }
            format!("round {} +{:#x} is {:#04x} in the library, {:#04x} in the game ({} of {} rounds differ)", at / size + 1, at % size, t[at], code[at], rounds, code.len() / size)
        }
        None => why,
    };
    let twin = (-3..40).find(|&s| s != stage && matches!(written(s, &[]), Ok(Some(t)) if t == code));
    Some(said + &twin.map_or(String::new(), |s| format!("; the library's stage {} is this one", s)))
}

/// An amount the code pays, against the library's (`central::money`).
pub(crate) fn amount(id: &str, path: &str, library: Option<i64>, code: i32) {
    if on() && library != Some(code as i64) {
        announce(format!("central check: {}: {} is {:?} in the library, {} in the game", id, path, library, code));
    }
}
