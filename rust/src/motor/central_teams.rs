//! What a competition of national teams is to their coaches, and what is said of the teams of a qualifying one (groups alone, or
//! play-offs that several win), who play for a place in another competition. The game keeps the competition each nation plays:
//! the federation says at its start what it expects in it, and judges the coach when it is over. The game's own competitions do
//! it one by one; here the groups and the rounds of the file say it. The ones of clubs have nothing of this.

use super::central_play::Play;
use super::*;
use cm0102_central::calendar::{edition, every, set_up_on};
use cm0102_central::json::Json;
use cm0102_central::rounds::{THIRD_PLACE, THIRD_PLACE_ALONE};
use cm0102_central::rules::of_nations;
use cm0102_central::season::{value, Season};
use cm0102_central::sides::{taken, List, Side};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

/// The statistic of a team in a competition with the place the press gave it.
const PREDICTED: u32 = 0x12;

/// The game's sentence "X qualify for (a competition)".
const QUALIFY_FOR: u32 = 0x9c470c;

/// The name of the second round, among the ones of rounds.
const SECOND_ROUND: u32 = 20;

/// The routine of a competition's table that gives the one its teams play for a place in; `vtables.rs` has no name for it.
pub(crate) const PLAYS_FOR: u32 = 0x78;

/// What the file says of a competition of national teams; `None` for one of clubs.
unsafe fn play_of(this: u32) -> Option<Play> {
    Play::at(this).filter(|play| of_nations(&play.file))
}

/// The rounds of the knockout that decides who wins the competition (the last of its stages, or a cup's own), the name and the
/// ties of each, without the match for the third place. Nothing for groups alone, nor for a knockout that several win or whose
/// winner only gets a place (`"decides": "promotion"`).
unsafe fn to_the_final(this: u32, play: &Play) -> Vec<(u32, u32)> {
    let mut rounds = match (0..play.stage_count()).rev().find(|k| play.stage(*k).is_some_and(|s| s.knockout())) {
        Some(k) if play.stage(k).is_some_and(|s| s.value("decides").str() == Some("promotion")) => Vec::new(),
        Some(k) => central_groups::knockout_rounds(play, k),
        None if play.group_cup() || Cup(this).round_table() == 0 => Vec::new(),
        None => {
            let round = |r: u32| Cup(this).round_table() + r * cup_round::SIZE;
            (0..Cup(this).round_count().max(0) as u32).map(|r| (read_u16(round(r) + cup_round::ROUND_CODE) as u32, read_u16(round(r) + cup_round::TIES) as u32)).collect()
        }
    };
    rounds.retain(|(name, _)| ![THIRD_PLACE, THIRD_PLACE_ALONE].contains(&(*name as i64)));
    if rounds.last().is_some_and(|(_, ties)| *ties == 1) { rounds } else { Vec::new() }
}

/// A competition that takes teams from the places of another one, with the words of those places in the edition that does.
struct Taker {
    id: &'static str,
    file: Arc<Json>,
    places: Vec<String>,
    /// Every team has one of them, or gets in all the same, as in the next Nations League or in the qualifiers of a continent: it is
    /// nobody's prize.
    of_all: bool,
}

/// Whether an edition has a place for every nation of its continent.
unsafe fn has_room_for_all(file: &Json, year: i32) -> bool {
    let clubs = value(file, "table.clubs", &Season { year, ..Season::default() }).and_then(Json::int).unwrap_or(0);
    let continent = file.at("identity.confederation").str().map_or(0, |c| central_rows::continent(c));
    let there = (0..read_i32(G_NATION_COUNT).max(0) as u32).filter(|k| Nation(read_usize(G_NATION_TABLE) + k * nation::SIZE).continent() == continent).count();
    continent != 0 && clubs >= there as i64
}

/// The competitions whose files name places of this one of national teams, in any year.
fn named_by(id: &str) -> Vec<&'static str> {
    static KNOWN: Mutex<Option<(u32, BTreeMap<&'static str, Vec<&'static str>>)>> = Mutex::new(None);
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    let now = central_store::generation();
    if known.as_ref().is_none_or(|k| k.0 != now) {
        let files: Vec<(&'static str, bool, String)> = central::comp_ids().into_iter().filter_map(|id| central::file(id).map(|f| (id, of_nations(&f), f.text()))).collect();
        let by = |id: &str| files.iter().filter(|(other, _, text)| *other != id && text.contains(&format!("\"{id}:"))).map(|f| f.0).collect();
        *known = Some((now, files.iter().filter(|f| f.1).map(|f| (f.0, by(f.0))).collect()));
    }
    known.as_ref().and_then(|k| k.1.get(id)).cloned().unwrap_or_default()
}

/// The ones that take teams from this season of a competition: in their first edition set up after it began, when that is before
/// the next season of this one.
unsafe fn takers(this: u32, play: &Play) -> Vec<Taker> {
    let teams = central_groups::book(League(this)).len().max(if play.group_cup() { 0 } else { Cup(this).team_count().max(0) as u32 as usize });
    let own = |after: i32| set_up_on(&play.file, play.season.year + after);
    let (begins, ends) = (own(0).unwrap_or_else(|| central_cup::today()), own(every(&play.file)));
    named_by(play.id).into_iter().filter_map(|id| {
        let file = central::file(id)?;
        let next = edition(&file, begins).map(|year| year + every(&file));
        if next.and_then(|year| set_up_on(&file, year)).zip(ends).is_some_and(|(its, ends)| its > ends) {
            return None;
        }
        let year = next.unwrap_or(play.season.year);
        let places: BTreeSet<String> = taken(&file, play.id, year).into_iter().map(str::to_string).collect();
        (!places.is_empty()).then(|| Taker { id, of_all: places.len() >= teams || has_room_for_all(&file, year), places: places.into_iter().collect(), file })
    }).collect()
}

/// The one of them the teams play for before all: the finals of its own family, then any finals, the one that takes its first
/// place, and the one that takes the most.
fn main_of<'t>(file: &Json, takers: &'t [Taker]) -> Option<&'t Taker> {
    let has = |f: &Json, role: &Json| f.at("identity.roles").arr().contains(role);
    takers.iter().filter(|t| !t.of_all).max_by_key(|t| {
        let finals = has(&t.file, &"international_finals".into());
        let family = finals && file.at("identity.roles").arr().iter().any(|role| has(&t.file, role));
        let first = |place: &String| Side::read(place).is_some_and(|s| s.nth == 1 && matches!(s.list, List::Table | List::Band(0) | List::Best(1, _)));
        (family, finals, t.places.iter().any(first), t.places.len())
    })
}

unsafe fn record_of(taker: Option<&Taker>) -> u32 {
    taker.and_then(|t| central::row_of(t.id)).map_or(0, |row| club_comp_record(row as u32))
}

/// The record of the competition a team goes to from its place, 0 for none: of several, the one that takes the fewest.
unsafe fn goes_to(takers: &[Taker], team: u32) -> u32 {
    let takes = |t: &&Taker| !t.of_all && t.places.iter().any(|name| central_stages::club_at_place(0, name) == Some(team));
    record_of(takers.iter().filter(takes).min_by_key(|t| t.places.len()))
}

/// Whether a team has a place in another competition from this one.
pub(crate) unsafe fn has_a_place(this: u32, play: &Play, team: u32) -> bool {
    goes_to(&takers(this, play), team) != 0
}

/// Whether its teams are national ones that play for a place in another competition, and not to win it.
pub(crate) unsafe fn for_places(this: u32, play: &Play) -> bool {
    of_nations(&play.file) && to_the_final(this, play).is_empty() && !takers(this, play).is_empty()
}

/// Whether a stage is a table, by its number in the game (-1: the competition's own).
fn is_table(play: &Play, stage: u32) -> bool {
    match stage as u8 as i8 {
        k @ 0.. => play.stage(k as u32).is_some_and(|s| !s.knockout()),
        _ => play.group_cup(),
    }
}

/// The record of the competition its teams play for (slot 0x78), 0 for none.
pub(crate) unsafe extern "thiscall" fn plays_for(this: u32) -> u32 {
    play_of(this).map_or(0, |play| record_of(main_of(&play.file, &takers(this, &play))))
}

/// What a federation expects, in the codes of its news, of the team the press puts in the place `at` (0: nobody asked it): the cup,
/// the round of the knockout the team would go out in or, when teams go on from the groups, the phase after them. Without a final
/// (`rounds` empty), one of the `places` the competition gives in another, or the hope of one; without any, the first place.
fn hope(at: i32, rounds: &[(u32, u32)], go_on: bool, places: i32) -> i32 {
    match at {
        ..1 => 0,
        _ if rounds.is_empty() && places > 0 => if at <= places { -2 } else { -3 },
        1 => -1,
        _ => rounds.iter().rev().find(|(_, ties)| at <= 2 * *ties as i32).map_or(if !rounds.is_empty() && go_on { -4 } else { 0 }, |(name, _)| *name as i32),
    }
}

/// The same for a team of a competition (slot 0x70).
pub(crate) unsafe extern "thiscall" fn expected(this: u32, team: u32) -> i32 {
    let Some(play) = play_of(this) else { return 0 };
    let places = main_of(&play.file, &takers(this, &play)).map_or(0, |t| t.places.len() as i32);
    hope(qualifying_stat_byte(this, team, PREDICTED) as i32, &to_the_final(this, &play), play.group_cup() && League(this).promoted_count() > 0, places)
}

/// How the coach did (slot 0x74), from -3 to 3: by the game's own table for the World Cup, or by whether the team got one of the
/// places in another competition and was expected to.
pub(crate) unsafe extern "thiscall" fn judged(this: u32, team: u32) -> i32 {
    let Some(play) = play_of(this) else { return 0 };
    if !for_places(this, &play) {
        return world_cup_get_qualification_status_change(this, team) as i32;
    }
    (goes_to(&takers(this, &play), team) != 0) as i32 - (expected(this, team) == -2) as i32
}

/// The competition is the one these teams of it play from now on (with a final phase on, the game keeps it for after that one).
pub(crate) unsafe fn begin(this: u32, clubs: &[u32]) {
    let teams = read_usize(G_NATIONAL_TEAMS);
    if teams == 0 || play_of(this).is_none() {
        return;
    }
    let record = League(this).competition().addr();
    for nation in clubs.iter().filter(|c| **c != 0).map(|c| Club(*c).nation()).filter(|n| !n.is_null()) {
        if exe::nationalteams_get_current_competition(teams, nation) != record { // (the federation says it once)
            exe::nationalteams_set_current_competition(teams, nation, record);
        }
    }
}

/// The same for all who enter, the ones that wait for a later stage too.
pub(crate) unsafe fn enter(this: u32) {
    let mut clubs = Vec::new();
    for_each_comp_club(this, 0, |club| clubs.push(club));
    clubs.extend(central_groups::book(League(this)));
    begin(this, &clubs);
}

/// Whether a match is the first of a team in a final phase the hub plays and the squad it has is of another match, a friendly some days
/// before: the finals have a squad of their own, whose players leave their clubs until the team is out.
pub(crate) unsafe fn not_called(teams: u32, game: Fixture, team: Club) -> bool {
    let comp = game.competition();
    if !central::any() || comp.is_null() || !is_major_finals(read_u32(comp.addr())) || central::class_of(comp.addr()).is_none() {
        return false;
    }
    let tables = central_stages::tables(League(central_stages::comp_object(read_u32(comp.addr()))));
    let played = tables.iter().find_map(|t| table_row_of_club(t.table(), t.club_count(), team.addr())).map_or(0, |row| read_u8(row + league_table_row::PLAYED));
    let list = read_usize(teams);
    played == 0 && (list == 0 || !list_items_capped(list).iter().any(|e| read_u32(*e) == read_u32(team.addr()) && read_u32(e + 4) == read_u32(comp.addr())))
}

/// The nation is out of the competition, or it is over: it plays the one that waited for this.
unsafe fn leave(this: u32, team: u32) {
    let (teams, nation) = (read_usize(G_NATIONAL_TEAMS), Club(team).nation());
    if teams == 0 || nation.is_null() {
        return;
    }
    let own = read_i32(League(this).competition().addr());
    let next = read_usize(teams + national_teams_fields::NEXT_COMPETITIONS) + 4 * read_u32(nation.addr()) as u32;
    if read_i32(next) == own {
        write_i32(next, -1);
    }
    let current = exe::nationalteams_get_current_competition(teams, nation);
    if current != 0 && read_i32(current) == own {
        exe::nationalteams_clear_current_competition(teams, nation);
    }
}

/// The competition is over: every nation leaves it and its federation judges the coach.
pub(crate) unsafe fn close(this: u32) {
    if play_of(this).is_none() {
        return;
    }
    let (record, managers) = (League(this).competition().addr(), read_usize(G_MANAGER_MANAGER));
    for_each_comp_club(this, 0, |team| {
        leave(this, team);
        if managers != 0 {
            review_national_team_performance(managers, record, team);
        }
    });
}

/// What a result decides for a national team: it leaves the competition when it is out, or among the first four. True when the
/// records of its people are given here, as in a competition that gives places in another; the others have the game's own.
pub(crate) unsafe fn decided(this: u32, team: u32, outcome: u32, stage: u32, game: u32, last: u32) -> bool {
    let Some(play) = play_of(this) else { return false };
    let (in_groups, status, places) = (is_table(&play, stage), outcome as u8, for_places(this, &play));
    if status == 3 && !in_groups && play.group_cup() {
        cup_record_final_result(0x86b710, team, Fixture(game), last); // Staff_Records: the third place, which the game's cups with groups leave out
    }
    // (the winner of a play-off is still in)
    if in_groups && status == table_status::OUT_OF_CONTENTION || !in_groups && (matches!(status, 2..=4 | 0xff) || status == 1 && !places) {
        leave(this, team);
    }
    if !places {
        return false;
    }
    let comp = League(this).competition().addr();
    // what comes after this stage and the ones beside it: the first round of a knockout, or groups, which are a second round
    let next = central_continental::next_stages(&play, stage as u8 as i8 as i32).first().map(|s| {
        s.rounds().ok().filter(|_| s.knockout()).map_or(SECOND_ROUND, |t| u16::from_le_bytes([t[cup_round::ROUND_CODE as usize], t[(cup_round::ROUND_CODE + 1) as usize]]) as u32)
    });
    match (in_groups, status, next) {
        (true, table_status::QUALIFIED, _) => european_cup_add_qualified_record(team, comp, 0, next.unwrap_or(SECOND_ROUND), 0x28),
        (false, 1, Some(round)) => european_cup_add_qualified_record(team, comp, 0, round, 0x28),
        (true, table_status::QUALIFIED_7, _) | (false, 1, None) => match goes_to(&takers(this, &play), team) {
            0 => {} // (its place is the one every team has)
            to => european_cup_add_qualified_record(team, to, 0, 0, 0x64),
        },
        (true, table_status::OUT_OF_CONTENTION, _) => european_cup_add_failed_to_qualify_record(team, comp, 0x41c, 0x64),
        (false, 2, _) => european_cup_add_knocked_out_record(team, comp, Fixture(game).round_prefix() as u16 as u32, Fixture(game).round_name() as u16 as u32, 0x28),
        _ => return in_groups, // (of the ones a table leaves for a play-off nothing is said before it, for not all of them may play it)
    }
    true
}

/// What the news say of a team in the groups of a competition that gives places in another (`group`: the name of its group); false
/// for any other, which has the words of its class.
pub(crate) unsafe fn said(this: u32, club_id: u32, outcome: u32, stage: u32, group: u32, news: u32, text: u32) -> bool {
    let Some(play) = play_of(this).filter(|play| is_table(play, stage) && for_places(this, play)) else { return false };
    let to = if outcome as u8 == table_status::QUALIFIED_7 && news == 0 { goes_to(&takers(this, &play), club_at(club_id as i32).addr()) } else { 0 };
    match outcome as u8 {
        table_status::QUALIFIED_7 if to != 0 => european_cup_fate_text(text, club_id, QUALIFY_FOR, read_u8(to + competition::SHORT_GENDER_NAME), to + competition::SHORT_NAME, to),
        table_status::QUALIFIED_7 | table_status::QUALIFIED | table_status::OUT_OF_CONTENTION =>
            exe::comp_util_write_group_qualify_news(club_id, group, League(this).competition().addr(), outcome as u8 as i8 as i32, if group as u16 == 0 { 0 } else { news }, text),
        _ => exe::comp_build_fate_news_text(this, club_id, outcome, -1, group, 0u32, 0, 0, 0, news, text),
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Europe's section of the original plays for the World Cup, though the best second goes to Asia's; a Nations League, for the
    /// finals that take its first, and not for the next one, which has a place for everybody.
    #[test]
    fn what_the_teams_play_for() {
        let taker = |id: &'static str, roles: &str, places: &[&str], of_all: bool| {
            let file = Json::parse(&format!(r#"{{"identity": {{"roles": [{roles}]}}}}"#)).unwrap();
            Taker { id, file: Arc::new(file), places: places.iter().map(|p| p.to_string()).collect(), of_all }
        };
        let main = |roles: &str, takers: &[Taker]| main_of(&Json::parse(&format!(r#"{{"identity": {{"roles": [{roles}]}}}}"#)).unwrap(), takers).map(|t| t.id);
        let (family, finals) = (r#""world_cup_family""#, r#""international_finals", "world_cup_family""#);
        assert_eq!(main(family, &[taker("asia", family, &["e:best:2:1"], false), taker("cup", finals, &["e:1", "e:stage:0:1"], false)]), Some("cup"));
        assert_eq!(main(family, &[taker("asian_cup", r#""international_finals""#, &["a:stage:0:1", "a:stage:1:1", "a:stage:2:1"], false), taker("cup", finals, &["a:stage:9:1"], false)]), Some("cup"));
        let league = [taker("play_offs", "", &["l:3", "l:stage:0:3", "l:stage:1:3"], false), taker("four", "", &["l:1", "l:stage:0:1"], false), taker("next", "", &["l:1", "l:2", "l:3", "l:4"], true)];
        assert_eq!((main("", &league), main("", &league[2..])), (Some("four"), None));
    }

    #[test]
    fn what_a_federation_expects() {
        let cup = [(20, 8), (120, 4), (130, 2), (150, 1)];
        assert_eq!([0, 1, 2, 3, 4, 5, 8, 9, 16, 17, 25].map(|at| hope(at, &cup, true, 0)), [0, -1, 150, 130, 130, 120, 120, 20, 20, -4, -4]);
        assert_eq!((hope(17, &cup, false, 0), hope(3, &cup, true, 5)), (0, 130), "nobody goes on by the place in the group; a cup is a cup");
        assert_eq!([1, 5, 6].map(|at| hope(at, &[], true, 5)), [-2, -2, -3]);
        assert_eq!([1, 2].map(|at| hope(at, &[], false, 0)), [-1, 0]);
    }
}
