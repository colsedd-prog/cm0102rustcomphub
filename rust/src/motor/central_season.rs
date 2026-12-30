//! The seasons of the hub's competitions in the log, for a check that does not trust the engine (`CM_CENTRAL_CHECK=1`;
//! `tools/central/viradas.py` reads them): how each one ended, before anybody moves, who the next one is made of
//! and by which line of its file each club came, and every club whose division, last place or reputation changed in a day. Each
//! is a word and one JSON in a line, the clubs by their rows; nothing in the game changes.
use super::central_check::on;
use super::central_play::Play;
use super::central_stages::stage_object;
use super::*;
use cm0102_central::entrants::{Entrant, World};
use cm0102_central::json::Json;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

/// The row of a record; -1 for none.
unsafe fn row(record: u32) -> i32 {
    if record == 0 { -1 } else { read_i32(record) }
}

fn quoted(name: &str) -> String {
    Json::from(name).text().trim().to_string()
}

fn list<T: ToString>(of: impl IntoIterator<Item = T>) -> String {
    format!("[{}]", of.into_iter().map(|v| v.to_string()).collect::<Vec<_>>().join(","))
}

/// What the rules ask of a club: its division, its second one (a state's), the last season's division and place, its
/// reputation, the continental cup it is marked for and its country.
unsafe fn facts(k: u32) -> [i32; 7] {
    let c = club_at(k as i32);
    [row(c.division().addr()), row(c.reserve_division().addr()), row(read_usize(c.addr() + club::LAST_DIVISION)), read_i8(c.addr() + club::LAST_POSITION) as i32,
        c.reputation() as i32, c.continental_comp_id() as i32, row(c.nation().addr())]
}

/// What a table or a knockout holds. A table: its clubs in order, each with the matches played, won, drawn and lost, the goals,
/// the points and its mark. A knockout: its clubs, each with what became of it, and its rounds, each with its name, its numbers
/// (teams, ties, teams that enter there) and the ties: the two clubs and the goals, in extra time and on penalties, of the first
/// match, of the second and of the third.
unsafe fn held(object: u32) -> String {
    let league = League(object);
    if league.comp_type() == comp_type::LEAGUE {
        let rows = (0..if league.table() == 0 { 0 } else { league.club_count().max(0) as u32 }).map(|k| league.table() + k * league_table_row::SIZE).map(|r| {
            let byte = |at: u32| read_u8(r + at) as i32;
            let word = |at: u32| read_i16(r + at) as i32;
            list([row(read_usize(r)), byte(league_table_row::PLAYED), byte(league_table_row::WON), byte(league_table_row::DRAWN), byte(league_table_row::LOST), word(league_table_row::GOALS_FOR),
                word(league_table_row::GOALS_AGAINST), word(league_table_row::POINTS), byte(league_table_row::STATUS)])
        });
        let inside = central_pairs::groups(league).into_iter().map(|g| list(g.into_iter().map(|c| row(c))));
        return format!("\"games\":{},\"legs\":{},\"rows\":{},\"inside\":{}", league.games_per_club(), league.legs(), list(rows), list(inside));
    }
    let cup = Cup(object);
    let teams = if cup.team_table() == 0 { 0 } else { cup.team_count().max(0) as i32 };
    let club = |t: i16| if (0..teams).contains(&(t as i32)) { row(read_usize(team_entry(cup, t as i32) + cup_team_entry::CLUB)) } else { -1 };
    let clubs = (0..teams).map(|t| list([club(t as i16), read_u8(team_entry(cup, t) + cup_team_entry::STATUS) as i32]));
    let rounds = (0..if cup.round_table() == 0 || cup.tie_tables() == 0 { 0 } else { cup.round_count().max(0) as i32 }).map(|r| {
        let of = |at: u32| read_i16(round_record(cup, r) + at) as i32;
        let ties = (0..of(cup_round::TIES)).map(|k| round_tie(cup, r, k)).map(|tie| {
            let goals = (cup_tie::FIRST_MATCH_HOME_GOALS..cup_tie::REPLAYS_PLAYED).map(|at| read_i8(tie + at) as i32);
            list([club(read_i16(tie + cup_tie::HOME_TEAM)), club(read_i16(tie + cup_tie::AWAY_TEAM))].into_iter().chain(goals))
        });
        list([of(cup_round::ROUND_CODE).to_string(), of(cup_round::TEAMS).to_string(), of(cup_round::TIES).to_string(), of(cup_round::NEW_TEAMS).to_string(), list(ties)])
    });
    format!("\"clubs\":{},\"rounds\":{}", list(clubs), list(rounds))
}

/// The last ones on record of each competition: the year, the champion, the second and the third. The database may have a row of its own
/// for a year the career plays, and both are told.
unsafe fn on_record() -> BTreeMap<i32, Vec<[i32; 4]>> {
    let mut last: BTreeMap<i32, Vec<[i32; 4]>> = BTreeMap::new();
    for r in (0..read_i32(G_CLUB_COMP_HISTORY_COUNT).max(0) as u32).map(|k| read_usize(G_CLUB_COMP_HISTORY_TABLE) + k * 0x1a) {
        let club = |at: u32| row(read_usize(r + at));
        let of = [read_u16(r + 8) as i32, club(comp_history_row::CHAMPION), club(comp_history_row::RUNNER_UP), club(comp_history_row::THIRD_PLACE)];
        let rows = last.entry(row(read_usize(r + 4))).or_default();
        match rows.first().map_or(1, |first| of[0] - first[0]) {
            0 => rows.push(of),
            1.. => *rows = vec![of],
            _ => {}
        }
    }
    last.values_mut().for_each(|rows| rows.sort_unstable()); // (a question of the game's sorts the table)
    last
}

/// A season as it is: the competition's own table or knockout (-1) and its stages, by their numbers in the file (`n`), and the
/// last ones on record.
unsafe fn season(league: League, word: &str) {
    let Some(play) = Play::at(league.addr()) else { return };
    let record = league.competition().addr();
    let stages = (0..(league.current_stage() as i32 + 1).max(0)).filter_map(|k| Some((k, stage_object(league, k as u32)?)));
    let parts = core::iter::once((-1, league.addr())).chain(stages).map(|(k, object)| format!("{{\"k\":{},\"n\":{},{}}}", k, play.season.number(k).unwrap_or(k), held(object)));
    let crowned = list(on_record().remove(&row(record)).unwrap_or_default().into_iter().map(list));
    linha(&format!("central {}: {{\"id\":\"{}\",\"row\":{},\"year\":{},\"day\":[{},{}],\"active\":{},\"record\":{},\"parts\":{}}}", word, play.id, row(record), league.year(), read_i16(G_CURRENT_DATE_YEAR),
        read_i16(G_CURRENT_DATE), (league.active() != 0) as u8, crowned, list(parts)));
}

/// How a season ended, before anything of it changes: with the league that leads a ladder, all of its leagues, whose clubs move next.
pub(crate) unsafe fn ended(league: League) {
    static TOLD: Mutex<BTreeSet<(u32, i16)>> = Mutex::new(BTreeSet::new());
    if !on() {
        return;
    }
    let mut all = vec![league.addr()];
    if let Some(play) = Play::at(league.addr()).filter(|play| play.file.at("class.type").str() == Some("league") && play.value("rules.league_above").is_null()) {
        all.extend(central_turnover::ladder(league.competition().addr(), &play).iter().flat_map(|l| l.held.iter().copied()));
    }
    let mut told = TOLD.lock().unwrap_or_else(|e| e.into_inner());
    for one in all.into_iter().map(League).filter(|one| told.insert((one.addr(), one.year()))) {
        season(one, "ended");
    }
}

/// Who a season is made of, on the first day it is seen.
pub(crate) unsafe fn begins(league: League) {
    season(league, "begins");
}

/// The clubs that enter a competition by its file, each with the place of its line in `entrants` (from 0; -1: by reputation, for a
/// place left), the one that plays for it and what it was at that moment; and the countries of each ranking its lines ask, in order.
pub(crate) unsafe fn entered(play: &Play, took: &[(u32, i32)], entrants: &[Entrant]) {
    let of = entrants.iter().zip(took).map(|(e, (club, line))| list([*club as i32, *line, e.club as i32, e.round as i32].into_iter().chain(facts(*club))));
    let asked = play.value("entrants").text();
    let ranks = ["uefa", "conmebol", "concacaf", "afc", "caf", "ofc"].into_iter().filter(|of| asked.contains("\"rank\"") && asked.contains(&format!("\"{of}\""))).map(|of| {
        format!("\"{}\":{}", of, list((1..300).map_while(|place| play.world().ranked(of, place))))
    });
    linha(&format!("central entered: {{\"id\":\"{}\",\"year\":{},\"day\":[{},{}],\"of\":{},\"ranks\":{{{}}}}}", play.id, play.season.year, read_i16(G_CURRENT_DATE_YEAR), read_i16(G_CURRENT_DATE), list(of),
        ranks.collect::<Vec<_>>().join(",")));
}

/// The ones on record of each competition, when they changed since the day before.
unsafe fn crowned() {
    static WERE: Mutex<BTreeMap<i32, Vec<[i32; 4]>>> = Mutex::new(BTreeMap::new());
    let now = on_record();
    let mut were = WERE.lock().unwrap_or_else(|e| e.into_inner());
    let new: Vec<String> = now.iter().filter(|(comp, of)| were.get(*comp) != Some(*of)).map(|(comp, of)| format!("[{},{}]", comp, list(of.iter().map(|r| list(*r))))).collect();
    if !new.is_empty() {
        linha(&format!("central crowned: {{\"day\":[{},{}],\"of\":{}}}", read_i16(G_CURRENT_DATE_YEAR), read_i16(G_CURRENT_DATE), list(new)));
    }
    *were = now;
}

/// Every club that is not what it was the day before; on the first day all of them, with their names and grounds and the first team
/// of a second one, and the competitions and the countries by their rows, with their English names too.
pub(crate) unsafe fn clubs() {
    crowned();
    static WERE: Mutex<Vec<[i32; 7]>> = Mutex::new(Vec::new());
    let mut were = WERE.lock().unwrap_or_else(|e| e.into_inner());
    let now: Vec<[i32; 7]> = (0..read_i32(G_CLUB_COUNT).max(0) as u32).map(|k| facts(k)).collect();
    let name = |at: u32| quoted(&central_names::text(at));
    if were.len() != now.len() {
        let english = |table: u32, k: u32| quoted(&central_names::english(table, k));
        let nations = (0..read_i32(G_NATION_COUNT).max(0) as u32).map(|k| format!("[{},{}]", name(read_usize(G_NATION_TABLE) + k * nation::SIZE + competition::NAME), english(central_names::NATIONS, k)));
        linha(&format!("central nations: {}", list(nations)));
        let comps = (0..read_i32(G_COMP_OBJECT_COUNT).max(0) as u32).map(|k| (k, club_comp_record(k))).map(|(k, c)| {
            let of = [name(c + competition::NAME), quoted(central::id_of(c).unwrap_or(""))].join(",");
            format!("[{},{},{},{},{}]", k, of, row(read_usize(c + competition::NATION)), Competition(c).reputation(), english(central_names::COMPETITIONS, k))
        });
        linha(&format!("central comps: {}", list(comps)));
        for (part, some) in now.chunks(500).enumerate() {
            let of = some.iter().enumerate().map(|(k, facts)| {
                let c = club_at((500 * part + k) as i32);
                let city = if c.stadium().is_null() { 0 } else { c.stadium().city() };
                let at = central_turnover::ground(c).unwrap_or((0.0, 0.0));
                let first = row(central_b_teams::first_team(c).addr());
                format!("[{},{},{},{:.3},{:.3},{},{}]", 500 * part + k, name(c.addr() + club::NAME), if city == 0 { "\"\"".to_string() } else { name(city + city::NAME) }, at.0, at.1, first, list(*facts))
            });
            linha(&format!("central clubs: {}", list(of)));
        }
    } else {
        let changed: Vec<String> = now.iter().zip(were.iter()).enumerate().filter(|(_, (now, was))| now != was).map(|(k, (now, _))| list([k as i32].into_iter().chain(*now))).collect();
        if !changed.is_empty() {
            linha(&format!("central changed: {{\"day\":[{},{}],\"of\":{}}}", read_i16(G_CURRENT_DATE_YEAR), read_i16(G_CURRENT_DATE), list(changed)));
        }
    }
    *were = now;
}
