//! The host of a group as the ground of a round (`"host"`, docs/COMPETITION_FILES.md, 3.2): the matches of a table are
//! all at the ground of its first club, as the groups of a cup that are each held in one town, and a tie is played where its first
//! club had its group. Every table of the game has a place for the one ground its matches are at; the save has the one of a
//! competition's main table alone, and every match with its ground.

use super::central_play::Play;
use super::*;
use cm0102_central::json::Json;
use cm0102_central::rounds::HOST_GROUND;
use cm0102_central::teams::same;
use std::sync::{Arc, Mutex};

/// The rules of the ground of a match (`Stadium::set_fixture_venue`): the one of the competition, and a neutral one of the nation.
const OF_THE_COMPETITION: u32 = 0x10;
const NEUTRAL: u32 = 0x28;

/// Whether a ground or a town has a name: the one it shows or, when the game shows the names of another language, its English one
/// ("Vienna" for "Viena"), which is the files' (`rows`: where the game keeps the ones of its kind, from eng.lng).
unsafe fn called(record: u32, rows: u32, is: impl Fn(&str) -> bool) -> bool {
    const ROW: u32 = 52;
    let table = if matches!(read_u32(G_DATABASE_NAMES_LANGUAGE), 0 | 1) { 0 } else { english_name_tables() };
    let english = if table == 0 { 0 } else { read_usize(table + rows) };
    is(&central_names::text(record + stadium::NAME)) || english != 0 && is(&central_names::text(english + read_u32(record) as u32 * ROW))
}

/// Whether a town of the database is the one a file says: "Vitória" is "Vitória (ES)" too, where the country has two.
pub(crate) unsafe fn is_town(town: u32, name: &str) -> bool {
    called(town, english_name_tables::CITY_ROWS, |own| same(own, name) || own.split_once('(').is_some_and(|(own, _)| same(own, name)))
}

/// The stadium of the database a file cites (a name, or `{"stadium", "aliases", "town"}`), by the first of its names that one has:
/// in the town it says, or in `town`, and in the country of a row, when there is one.
pub(crate) unsafe fn find(of: &Json, town: Option<&str>, nation: Option<u32>) -> Option<u32> {
    let town = of.get("town").str().or(town);
    let here = |ground: u32| {
        let at = Stadium(ground).city();
        let country = if at == 0 { 0 } else { read_usize(at + city::NATION) };
        nation.is_none_or(|n| country != 0 && read_u32(country) == n) && town.is_none_or(|t| at != 0 && is_town(at, t))
    };
    let mut names = of.str().or(of.get("stadium").str()).into_iter().chain(of.get("aliases").arr().iter().filter_map(Json::str));
    let all = || (0..read_i32(G_STADIUM_COUNT).max(0) as u32).map(|k| read_usize(G_STADIUM_TABLE) + k * stadium::SIZE);
    names.find_map(|name| all().find(|g| called(*g, english_name_tables::STADIUM_ROWS, |own| same(own, name)) && here(*g)))
}

/// Whether a table has rounds at the ground of its host.
unsafe fn at_the_host(table: League) -> bool {
    let round = |k: u32| read_u32(table.round_dates() + k * league_round_date::SIZE + league_round_date::VENUE_VALUE);
    table.round_dates() != 0 && (0..table.round_count().max(0) as u32).any(|k| round(k) == HOST_GROUND)
}

/// Before the matches of a table are made (`create_fixtures`): their one ground, when its rounds are at the host's. The host is the
/// first club, in the order the table was given them, and its ground the one the file says in the lists, or its own. The main table of
/// a competition is the same one every season: the ground of its last edition goes first.
pub(crate) unsafe fn give(table: League) {
    if central::any() && central::id_of(table.competition().addr()).is_some() {
        table.set_fixed_stadium_id(u32::MAX as u32); // (a friendly tournament, which has one of its own, is of no file)
    }
    if table.table() == 0 || table.club_count() <= 0 || !at_the_host(table) {
        return;
    }
    let host = Club(read_usize(table.table()));
    let said = Play::at(table.addr()).and_then(|play| {
        let nation = play.file.at("identity.nation").str().and_then(central::nation_row);
        let is_it = |c: &Json| !c.get("ground").is_null() && central_clubs::cited_by(&play.file, c, nation) == Some(read_u32(host.addr()));
        let club = central_youth::cited(&play.file).into_iter().map(|(_, c)| c).find(|c| is_it(c))?;
        find(club.get("ground"), club.get("town").str(), nation)
    });
    if let Some(ground) = said.or(Some(host.stadium().addr())).filter(|g| *g != 0) {
        table.set_fixed_stadium_id(read_u32(ground) as u32);
    }
}

/// The competitions of the files in force with rounds at the ground of a host.
fn at_hosts() -> Arc<Vec<&'static str>> {
    static IDS: Mutex<Option<(u32, Arc<Vec<&'static str>>)>> = Mutex::new(None);
    fn says(of: &Json) -> bool {
        ["value", "home"].iter().any(|m| of.get(m).str() == Some("host")) || of.members().iter().map(|m| &m.1).chain(of.arr()).any(says)
    }
    let now = central_store::generation();
    let mut ids = IDS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, ids)) = ids.as_ref().filter(|(of, _)| *of == now) {
        return ids.clone();
    }
    let found: Arc<Vec<_>> = Arc::new(central_store::edited_keys().into_iter().filter(|id| central::file(id).is_some_and(|f| says(&f))).collect());
    *ids = Some((now, found.clone()));
    found
}

/// Whether two matches may be at one ground on one day, one after the other: when one is of a competition whose groups are each at
/// the ground of a host, the other being of it too or of the first team of the ground, or when both are of one whose file gives its
/// hosts, for a small country has one ground. The game has it so for its own one held in one place, and keeps any other ground to one
/// match a day (`collect_day_clashes`).
pub(crate) unsafe fn together(a: Fixture, b: Fixture) -> bool {
    central::any()
        && ([a, b].iter().any(|f| central::hub_id_of(f.comp_id() as u32).is_some_and(|id| at_hosts().contains(&id))) || a.comp_id() == b.comp_id() && central_hosts::by_file(a.comp_id() as u32))
}

/// A match put off before its round took its days, for a clash with another of its teams, found none of them and has no ground, when
/// the days say the grounds: in a competition with hosts it has the largest one free there.
pub(crate) unsafe fn put_off(cup: Cup) {
    let row = read_u32(League(cup.addr()).competition().addr());
    if !central_hosts::by_file(row) {
        return;
    }
    let mut left = Vec::new();
    central_watch::each_match(&mut |f| {
        let of_it = f.comp_id() as u32 == row && f.season_year() as u16 == cup.year() as u16 && f.stage_index() == cup.stage_index();
        if of_it && f.home_goals() == -1 && f.stadium() == 0 {
            left.push(f);
        }
    });
    left.into_iter().for_each(|f| { exe::stadium_set_fixture_venue(read_usize(G_STADIUM), 0x40u32, f, u32::MAX); });
}

/// The rule of the ground of a match and the ground of its competition: at the host's, the one of the table it is of or, for a tie,
/// of the group its first club had; a neutral one when there is none. Any other as it is.
pub(crate) unsafe fn of_match(rule: u32, fixture: u32, ground: u32) -> (u32, u32) {
    if rule != HOST_GROUND {
        return (rule, ground);
    }
    let ground = Some(ground).filter(|g| *g != u32::MAX).or_else(|| of_its_group(Fixture(fixture)));
    ground.map_or((NEUTRAL, u32::MAX), |ground| (OF_THE_COMPETITION, ground))
}

/// The ground where the first club of a match had its group, by a match of the group in the calendar.
unsafe fn of_its_group(game: Fixture) -> Option<u32> {
    let (club, league) = (game.home_club(), League(central_stages::comp_object(game.comp_id() as u32)));
    let groups = if league.is_null() || club.is_null() { Vec::new() } else { central_stages::tables(league) };
    let group = groups.into_iter().find(|t| at_the_host(*t) && table_row_of_club(t.table(), t.club_count(), club.addr()).is_some())?;
    let mut ground = None;
    central_watch::each_match(&mut |f| {
        let of_it = f.comp_id() == game.comp_id() && f.season_year() == game.season_year() && f.stage_index() == group.stage_index();
        if of_it && [f.home_club(), f.away_club()].contains(&club) && f.stadium_id() as u32 != u32::MAX {
            ground = Some(f.stadium_id() as u32);
        }
    });
    ground
}
