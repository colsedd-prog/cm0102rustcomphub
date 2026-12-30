//! What the competitions the hub plays from their files (`"engine": "data"`, docs/COMPETITION_FILES.md)
//! have in common: what the file in force says to an object of the game in its season and the table of virtual routines
//! made of the base class's.

use super::central_world::Career;
use super::*;
use cm0102_central::entrants::{exempt, EXEMPT};
use cm0102_central::json::Json;
use cm0102_central::rounds;
use cm0102_central::rules::{said, LEAGUE_ONLY, RULES, STRUCTURE};
use cm0102_central::season::{level_ties, numbered, stage_at, stage_value, value, Season};
use std::sync::Arc;

/// The file the error boxes name; the log says which competition and why.
pub(crate) const SOURCE: &core::ffi::CStr = c"central\\central.json";

pub(crate) fn source_file() -> u32 {
    SOURCE.as_ptr() as u32
}

/// A copy of a table of virtual routines of the exe with ours in their places, kept for the whole process.
pub(crate) unsafe fn vtable_with(base: u32, slots: u32, ours: &[(u32, *const ())]) -> u32 {
    let mut table: Vec<u32> = (0..slots).map(|k| read_usize(base + 4 * k)).collect();
    for &(at, routine) in ours {
        table[(at / 4) as usize] = routine as u32;
    }
    Box::leak(table.into_boxed_slice()).as_ptr() as u32
}

/// The conditions of a variant that the career answers: how many nations have a place in the finals without playing this qualifying
/// competition for it, as it was when its season was set up (`keep_exempt`), for the hosts and the holder change after it.
fn facts(id: &str, year: i32, file: &Json) -> Vec<&'static str> {
    if Season::default().open_conditions(file).is_empty() {
        return Vec::new();
    }
    let kept = central_store::state(KEPT);
    match kept.get(id).arr() {
        [of, n] if of.int() == Some(year as i64) => match n.int() {
            Some(n @ 1..) => vec![EXEMPT[(n > 1) as u32 as usize]],
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

/// The name of what the save keeps for `facts`: by competition, the year and how many.
const KEPT: &str = "exempt";

/// Keeps how many nations a season leaves out, when the file of the competition asks: before anything of that season is made.
pub(crate) unsafe fn keep_exempt(record: u32, year: i32) {
    if let Some(play) = Play::of(record, year).filter(|play| !play.season.open_conditions(&play.file).is_empty()) {
        let mut kept = central_store::state(KEPT);
        kept.set(play.id, vec![Json::from(play.season.year as i64), (exempt(&play.file, &play.season, &play.world()) as i64).into()]);
        central_store::set_state(KEPT, kept);
    }
}

/// What the file in force says of the competition of an object, in the season the object is in.
pub(crate) struct Play {
    pub(crate) id: &'static str,
    pub(crate) file: Arc<Json>,
    pub(crate) season: Season<'static>,
    /// Whether its calendar of this season was made again (`central_mend`).
    pub(crate) mended: bool,
    /// What is drawn once for all the stages one call makes: which of several lists of clubs (`one_of`), and the clubs of
    /// the groups in their pots (`drawn`).
    pub(crate) list_drawn: std::cell::OnceCell<u32>,
    pub(crate) pots_drawn: std::cell::RefCell<Vec<Vec<u32>>>,
}

impl Play {
    pub(crate) unsafe fn of(record: u32, year: i32) -> Option<Play> {
        let id = central::id_of(record)?;
        let made = central_mend::with_calendar(id, year);
        let mended = made.is_some();
        let file = made.map_or_else(|| central::file(id), Some)?;
        let mut season = Season { year, facts: facts(id, year, &file), ties: level_ties(&file).is_some() && central_ties::held(id, year), ..Season::default() };
        if file.at("class.type").str() == Some("league") {
            let number = |path: &str, season: &Season| value(&file, path, season).and_then(Json::int);
            // the clubs first, which the rest may go by; a file with no number plays with all the ones of the division
            season.clubs = number("table.clubs", &season).unwrap_or_else(|| central_league::clubs_of(&file, &season, record).len() as i64);
            season.legs = number("rules.legs", &season).unwrap_or(0);
        }
        if file.at("class.type").str() == Some("group_cup") {
            // the season's own table is the first group of the item that holds stage -1; the size may be one for each group
            if let Some((item, group)) = stage_at(&file, -1, true) {
                let said = |member: &str| stage_value(&file, item, member, &season).cloned().unwrap_or(Json::Null);
                let (size, legs) = (said("size"), said("legs"));
                season.clubs = size.arr().get(group).unwrap_or(&size).int().unwrap_or(0);
                season.legs = legs.int().unwrap_or(1);
            }
        }
        let stages = numbered(&file, &season);
        if !stages.is_empty() && central::class_of(record).is_some() { // (the object of one the game's own code plays has the original's)
            season.stages = stages;
        }
        if let Some(before) = central_foreign::before(id, year) { // (a season that goes on in the shape another version of the game gave it)
            season.stages = before.stages;
            if before.clubs > 0 {
                (season.clubs, season.legs) = (before.clubs, before.legs);
            }
        }
        Some(Play { id, file, season, mended, list_drawn: Default::default(), pots_drawn: Default::default() })
    }

    pub(crate) unsafe fn at(comp: u32) -> Option<Play> {
        Play::of(League(comp).competition().addr(), League(comp).year() as i32)
    }

    /// Whether the file's competition is a cup with groups.
    pub(crate) fn group_cup(&self) -> bool {
        self.file.at("class.type").str() == Some("group_cup")
    }

    /// Whether it is a cup with groups that is a division of its country, the level of a ladder: its clubs are the ones that
    /// have it as their division (`table.division`: its own id).
    pub(crate) fn is_division(&self) -> bool {
        self.group_cup() && self.value("table.division").str() == Some(self.id)
    }

    /// Whether the clubs of its ladder are in their other division (`turnover.by`, `table.club_field`: "reserve_division"), as
    /// the ones of a state of Brazil: the first one is the national one.
    pub(crate) fn by_state(&self) -> bool {
        ["turnover.by", "table.club_field"].iter().any(|m| self.value(m).str() == Some("reserve_division"))
    }

    /// The career as the sources of its clubs see it.
    pub(crate) fn world(&self) -> Career {
        Career::of(self.id, self.season.year, &self.file)
    }

    pub(crate) fn value(&self, path: &str) -> &Json {
        static NONE: Json = Json::Null;
        value(&self.file, path, &self.season).unwrap_or(&NONE)
    }

    pub(crate) fn log(&self, what: &str) {
        linha(&format!("central: {} in {}: {}", self.id, self.season.year, what));
    }

    /// The discipline rule, which the save does not have: the constructor gives it on a load too. A ruling body this
    /// career does not have is none.
    pub(crate) unsafe fn discipline(&self) -> u8 {
        let rule = (RULES[0].raw)(self.value(RULES[0].path)).map_or(discipline_rule::NONE, |d| d as u8);
        if rule != discipline_rule::NONE && !central_discipline::held(rule) {
            central::announce(format!("central: {}: this career does not have ruling body {}: the matches give no bans", self.id, rule));
            return discipline_rule::NONE;
        }
        rule
    }

    /// Every rule the file gives, into the object.
    pub(crate) unsafe fn write_rules(&self, comp: u32, league: bool) {
        // a cup keeps the rounds where a league keeps the round robins, and its teams are counted when they enter
        write_u8(comp + (RULES[0].at as u32), self.discipline());
        for rule in RULES[1..].iter().chain(&STRUCTURE).filter(|r| league || r.at < LEAGUE_ONLY && !matches!(r.path, "rules.legs" | "table.clubs")) {
            for v in said(&self.file, rule, -1, league, &self.season).into_iter().flatten() {
                // (a list of tie-breaks longer than the game's table: what it can hold of it, `central_order` does the rest)
                let ours = if league && rule.path == "rules.tiebreaks" { central_order::codes(self, -1) } else { None };
                match ours.or_else(|| (rule.raw)(v)) {
                    Some(raw) => core::slice::from_raw_parts_mut((comp + (rule.at as u32)) as *mut u8, rule.size).copy_from_slice(&raw.to_le_bytes()[..rule.size]),
                    None if v.is_null() => {} // the code works it out
                    None => self.log(&format!("{} {} has no place in the game", rule.path, v.text().trim())),
                }
            }
        }
    }

    /// The round table of the competition's own stage, a league's or a cup's.
    pub(crate) fn rounds(&self, league: bool) -> Option<Vec<u8>> {
        match rounds::table(&self.file, -1, &self.season, league) {
            Ok(Some(mut table)) => {
                if let Some(lost) = central_guard::broken("rounds", self.id).filter(|_| league && !self.mended) {
                    table.truncate(table.len().saturating_sub((lost.max(0) as u32 * (rounds::LEAGUE_RECORD as u32)) as usize));
                }
                return Some(table);
            }
            Ok(None) => self.log("no rounds"),
            Err(why) => self.log(&why),
        }
        None
    }
}

/// The competition as its constructor left it, or 0 for one that could not be set up (too few clubs, no rounds; the log
/// says it): it goes, and its place stays empty as for one the game does not build.
pub(crate) unsafe fn whole(comp: u32) -> u32 {
    let object = League(comp);
    let set_up = object.comp_stats() != 0 && if object.comp_type() == comp_type::LEAGUE {
        object.table() != 0 && object.round_dates() != 0
    } else {
        Cup(comp).round_table() != 0 && Cup(comp).tie_tables() != 0
    };
    if set_up {
        return comp;
    }
    linha(&format!("central: {} is not held in this career", central::id_of(object.competition().addr()).unwrap_or("a competition")));
    if let Some(play) = Play::at(comp) {
        central_continental::entered(&play, &[]);
    }
    let delete: unsafe extern "thiscall" fn(u32, u32) -> u32 = core::mem::transmute((read_usize(read_usize(comp) + comp_vtable::SCALAR_DELETING_DESTRUCTOR)) as usize);
    delete(comp, 1);
    0
}

/// A round table in the game's own memory (the game frees it), and how many rounds it has; 0 when there is none.
pub(crate) unsafe fn give_rounds(table: &[u8], record: u32, rounds: *mut i16) -> u32 {
    let t = exe::crt_malloc(table.len() as u32);
    if t == 0 {
        show_error_at(source_file(), 21);
        return 0;
    }
    core::ptr::copy_nonoverlapping(table.as_ptr(), t as *mut u8, table.len());
    *rounds = (table.len() / (record as usize)) as i16;
    t
}
