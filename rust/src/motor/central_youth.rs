//! The youth teams of the competitions their clubs play with them (`"teams": "youth"`, docs/COMPETITION_FILES.md,
//! 3.3): the one each club has in the database and, for a club of the file's lists without one, a team made when the career
//! begins. It takes the row of a club that closed long ago and that nothing of the database speaks of, which the game throws
//! away in every new career, and a ground or a town the database lacks takes one of theirs in the same way: no table grows,
//! the team lives in the save as any other club, and the database's files are never written. A stadium that a round of any
//! competition cites with its town (`venue`, 3.2) is made in that way too, in the competition's country or in the one the file says.

use super::central_data::{played_between, played_in, selected_nations, DataComp};
use super::*;
use cm0102_central::database::bytes;
use cm0102_central::json::{object, Json};
use cm0102_central::pack::club_refs;
use cm0102_central::teams::{self, Named, Teams};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

/// What was made for the career, in its save: the "clubs", each by its place in club.dat with the name of the club it is of and
/// the place of that one, and the "grounds" and the "towns" by their rows.
const MADE: &str = "made_teams";

/// The letters a name has room for: a club's or a ground's, its short one, a town's.
const NAME: u32 = competition::GENDER_NAME - competition::NAME - 1;
const SHORT_NAME: u32 = 25;
const TOWN_NAME: u32 = city::GENDER_NAME - city::NAME - 1;

/// The size of a town's record.
const TOWN: u32 = 0x38;

/// The grey players of a youth team, when the file does not say (`squad.grey_players`): the ability of the ones of a club nobody
/// knows, and the reputation of a club that makes them one better.
const GREY: [i32; 2] = [30, 90];

/// How far from his own ability is the one of the player a grey one of a youth team has his attributes from.
const AS_GOOD: i32 = 15;

/// The youth teams of the countries that have a competition of them.
#[derive(Default)]
pub(crate) struct Known {
    of: u64,
    /// The rows of those competitions, and how good the grey players of each country's are.
    comps: Vec<u32>,
    grey: HashMap<u32, [i32; 2]>,
    nations: HashMap<u32, Teams>,
    made: HashSet<u32>,
}

impl Known {
    unsafe fn country_of(&self, club: Club) -> Option<&Teams> {
        if club.nation().is_null() { None } else { self.nations.get(&read_u32(club.nation().addr())) }
    }

    /// The youth team that plays for the club of a row, or for itself when the country does not have its club.
    pub(crate) unsafe fn youth(&self, row: u32) -> Option<u32> {
        self.country_of(club_at(row as i32))?.youth(row as usize).map(|x| x as u32)
    }

    /// The clubs of these countries that have a youth team, each with it, by their rows; and whether a country is one of them.
    pub(crate) fn pairs(&self) -> impl Iterator<Item = (u32, u32)> + '_ {
        self.nations.values().flat_map(Teams::pairs).map(|(club, team)| (club as u32, team as u32))
    }

    pub(crate) fn plays(&self, nation: u32) -> bool {
        self.nations.contains_key(&nation)
    }

    /// Who a club cited by a file of a country stands for in the lists of its youth teams: the club or, when the country does not
    /// have it, the team.
    pub(crate) fn stand_in(&self, club: &Json, nation: u32) -> Option<u32> {
        let teams = self.nations.get(&nation)?;
        teams.stands_for(teams.named(&central_names::names_of(club))?).map(|x| x as u32)
    }

    /// Whether the club of a row was made for a competition of youth teams: no other one takes it.
    pub(crate) fn made(&self, row: u32) -> bool {
        self.made.contains(&row)
    }
}

/// The clubs in the lists of a file, the ones of every year: the names of each, and what the file says of it.
pub(crate) fn cited(file: &Json) -> Vec<(Vec<&str>, &Json)> {
    let refs = club_refs(file).into_iter().filter(|r| !r.names.is_empty() && r.path.contains("entrants.") && r.path.contains(".clubs."));
    refs.map(|r| (r.names, file.at(&r.path))).collect()
}

/// The stadiums the rounds of a file cite by their names (`venue`), wherever they are in it.
fn venues(of: &Json) -> Vec<&Json> {
    let own = Some(of.get("venue")).filter(|v| v.has("stadium"));
    own.into_iter().chain(of.members().iter().map(|m| &m.1).chain(of.arr()).flat_map(venues)).collect()
}

/// The country of a stadium a file cites: the one it says, the competition's or, between countries, the only one with a town of the
/// name it says.
unsafe fn country_of(ground: &Json, nation: Option<u32>) -> Option<u32> {
    let said = ground.get("nation").str().and_then(central::nation_row);
    said.or(nation).or_else(|| {
        let town = ground.get("town").str()?;
        let of = |town: u32| if read_usize(town + city::NATION) == 0 { None } else { Some(read_u32(read_usize(town + city::NATION))) };
        let mut countries = towns().filter(|t| central_grounds::is_town(*t, town)).filter_map(of);
        let first = countries.next()?;
        countries.all(|other| other == first).then_some(first)
    })
}

/// The towns of the database.
unsafe fn towns() -> impl Iterator<Item = u32> {
    (0..read_i32(G_CITY_COUNT).max(0) as u32).map(|k| read_usize(G_CITY_TABLE) + k * TOWN)
}

/// The town of a name in the country of a row.
unsafe fn town_of(name: &str, nation: u32) -> Option<u32> {
    let is_it = |town: &u32| {
        let country = read_usize(town + city::NATION);
        country != 0 && read_u32(country) == nation && central_grounds::is_town(*town, name)
    };
    towns().find(is_it)
}

/// The clubs that are not national teams.
unsafe fn club_rows() -> u32 {
    (read_i32(G_CLUB_COUNT) - 2 * read_i32(G_NATION_COUNT)).max(0) as u32
}

/// What this career knows, worked out again when the files, the names of the database or its clubs change.
pub(crate) unsafe fn known() -> Arc<Known> {
    static KNOWN: Mutex<Option<Arc<Known>>> = Mutex::new(None);
    let of = (central_store::generation() as u64) << 44 | (central_names::generation() as u64 & 0x3ff_ffff) << 18 | read_i32(G_CLUB_COUNT) as u64 & 0x3_ffff;
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(known) = known.as_ref().filter(|k| k.of == of) {
        return known.clone();
    }
    let mut new = Known { of, ..Known::default() };
    let ids = if central::any() { central_store::edited_keys() } else { Vec::new() };
    let files: Vec<_> = ids.into_iter().filter(|id| central::active(id)).filter_map(|id| central::file(id).map(|f| (id, f))).filter(|(_, f)| teams::youth(f)).collect();
    let nations: HashSet<u32> = files.iter().filter_map(|(_, f)| f.at("identity.nation").str().and_then(central::nation_row)).collect();
    if !nations.is_empty() {
        new.comps = files.iter().filter_map(|(id, _)| central::row_of(id)).collect();
        for (_, file) in &files {
            let said = ["ability", "reputation_per_point"].map(|m| file.at("squad.grey_players").get(m).int().filter(|n| (1..=10_000).contains(n)));
            if let Some(nation) = file.at("identity.nation").str().and_then(central::nation_row) {
                new.grey.entry(nation).or_insert([0, 1].map(|k| said[k].map_or(GREY[k], |n| n as i32)));
            }
        }
        let row = |place: &Json| place.int().and_then(|p| central_names::club_row(p as u32)).map(|row| row as u32);
        let state = central_store::state(MADE);
        let made: Vec<(Option<u32>, u32)> = state.get("clubs").arr().iter().filter_map(|m| Some((row(m.get("of")), row(m.get("place"))?))).collect();
        // (the names of the ones made come from the career's list: a save just loaded still has others in their rows)
        let names: HashMap<u32, &str> = state.get("clubs").arr().iter().filter_map(|m| Some((row(m.get("place"))?, m.get("club").str()?))).collect();
        let mut clubs: HashMap<u32, Vec<Named>> = HashMap::new();
        for k in 0..club_rows() {
            let club = club_at(k as i32);
            if let Some(nation) = Some(club.nation()).filter(|n| !n.is_null()).map(|n| read_u32(n.addr())).filter(|n| nations.contains(n)) {
                let name = |at: u32, most: u32| names.get(&k).map_or_else(|| central_names::text(club.addr() + at), |club| teams::made(club, most as usize));
                clubs.entry(nation).or_default().push((k as usize, name(club::NAME, NAME), name(club::SHORT_NAME, SHORT_NAME)));
            }
        }
        for (nation, clubs) in clubs {
            let rows: Vec<u32> = clubs.iter().map(|c| c.0).map(|x| x as u32).collect();
            let mut teams = Teams::new(clubs, &made.iter().map(|(c, t)| (c.map(|c| c as usize), *t as usize)).collect::<Vec<_>>());
            for k in rows {
                // the second team the game, or the country's file, pairs it with
                let mut is_first = 0u32;
                let second = opt_club_youth::own_pairs(|| exe::club_get_linked_b_team(club_at(k as i32), &mut is_first, 1));
                if second != 0 && is_first != 0 {
                    teams.or(k as usize, read_u32(second) as u32 as usize);
                }
            }
            new.nations.insert(nation, teams);
        }
        new.made = made.into_iter().map(|m| m.1).collect();
    }
    let new = Arc::new(new);
    *known = Some(new.clone());
    new
}

/// The youth team of the club a file of a country cites.
pub(crate) unsafe fn named(club: &Json, nation: u32) -> Option<u32> {
    known().nations.get(&nation)?.named(&central_names::names_of(club)).map(|row| row as u32)
}

/// How well known the club of a youth team is, or the team itself when its club is not in the country; `None` for a club that
/// is no youth team, and in a career without a competition of them.
unsafe fn reputation_of(team: Club) -> Option<i32> {
    let (known, row) = (known(), read_u32(team.addr()) as u32);
    let club = known.country_of(team)?.stands_for(row as usize)?;
    known.comps.iter().any(|comp| central_stages::comp_object(*comp) != 0).then(|| club_at(club as i32).reputation() as i32)
}

pub(crate) unsafe fn is_youth(club: Club) -> bool {
    reputation_of(club).is_some()
}

/// Whether a club is a youth team made for the career: a club of its country without a division, which the cups of the game's
/// own code that take such clubs leave out.
pub(crate) unsafe fn is_made(club: Club) -> bool {
    known().made(read_u32(club.addr()) as u32)
}

/// The ability of a grey player of a youth team (`create_virtual_player`), `None` for any other club: the game makes the ones of
/// the clubs of the leagues, and a team as little known as these would have players below nothing. It goes by the club
/// (`squad.grey_players`), ten more or less.
pub(crate) unsafe fn grey_ability(team: Club) -> Option<i32> {
    let reputation = reputation_of(team)?;
    let [ability, step] = known().grey.get(&read_u32(team.nation().addr())).copied().unwrap_or(GREY);
    Some((ability + reputation / step + scaled_crt_rand(21) - 10).max(1))
}

/// Whether the attributes of a player go with such an ability: the game gives a grey one the ones of any professional, and a match
/// asks more of them than of his ability.
pub(crate) unsafe fn like(sheet: PlayerSheet, ability: i32) -> bool {
    (sheet.current_ability() as i32 - ability).abs() <= AS_GOOD
}

// ---------------------------------------------------------------------------------------------- when a career begins

/// A table whose records speak of the ones of another: its count, the table, the size of a record and the places of the pointers.
type Speaks = (u32, u32, u32, &'static [u32]);

const OF_GROUNDS: [Speaks; 3] = [(G_CLUB_COUNT, G_CLUB_TABLE, club::SIZE, &[club::STADIUM, club::RESERVE_STADIUM]), (G_NATION_COUNT, G_NATION_TABLE, nation::SIZE, &[nation::NATIONAL_STADIUM]),
    (G_STADIUM_COUNT, G_STADIUM_TABLE, stadium::SIZE, &[stadium::NEARBY_STADIUM])];
const OF_TOWNS: [Speaks; 3] = [(G_STADIUM_COUNT, G_STADIUM_TABLE, stadium::SIZE, &[stadium::CITY]), (G_NATION_COUNT, G_NATION_TABLE, nation::SIZE, &[nation::CAPITAL_CITY]),
    (G_OFFICIAL_COUNT, G_OFFICIAL_TABLE, 0x2b, &[official::CITY])];

/// The records of a table that no other speaks of.
unsafe fn unspoken_of(count: u32, table: u32, size: u32, by: &[Speaks]) -> Vec<u32> {
    let (base, n) = (read_usize(table), read_i32(count).max(0) as u32);
    let mut free = vec![true; n as usize];
    for &(rows, of, step, places) in by {
        for row in (0..read_i32(rows).max(0) as u32).map(|k| read_usize(of) + k * step) {
            for to in places.iter().map(|at| read_usize(row + at)) {
                if let Some(k) = to.checked_sub(base).map(|d| d / size).filter(|k| *k < n) {
                    free[k as usize] = false;
                }
            }
        }
    }
    (0..n).filter(|k| free[*k as usize]).map(|k| base + k * size).collect()
}

/// The grounds and the towns of the database that the files in force cite: in the rounds, by the names alone and in any country,
/// and in the lists of clubs.
unsafe fn cited_places() -> HashSet<u32> {
    let mut places = HashSet::new();
    for file in central_store::edited_keys().into_iter().filter(|id| central::active(id)).filter_map(central::file) {
        let nation = file.at("identity.nation").str().and_then(central::nation_row);
        let rounds = venues(&file).into_iter().map(|v| (v, v.get("town").str(), None, country_of(v, nation)));
        let lists = cited(&file).into_iter().map(|(_, club)| (club.get("ground"), club.get("town").str(), nation, nation));
        for (said, town, of, nation) in rounds.chain(lists) {
            if let Some(ground) = central_grounds::find(said, town, of) {
                places.extend([ground, Stadium(ground).city()]);
            }
            places.extend(town.zip(nation).and_then(|(town, nation)| town_of(town, nation)));
        }
    }
    places
}

/// What a career's teams are made in: the records nobody speaks of, and what was made so far.
struct Making {
    clubs: Vec<u32>,
    grounds: Vec<u32>,
    towns: Vec<u32>,
    made: [Vec<Json>; 3],
}

unsafe fn write_text(at: u32, text: &str, most: u32) {
    let text: String = text.chars().take(most as usize).collect();
    bytes(&text).into_iter().enumerate().for_each(|(k, b)| write_u8(at + (k as u32), b));
}

/// The names of a team made for a club.
unsafe fn name_team(team: u32, club: &str) {
    write_text(team + club::NAME, &teams::made(club, NAME as usize), NAME);
    write_text(team + club::SHORT_NAME, &teams::made(club, SHORT_NAME as usize), SHORT_NAME);
}

impl Making {
    unsafe fn new() -> Making {
        let key = |club: &u32| central_names::is_key(central_names::CLUBS, read_u32(*club));
        let closed = |club: &u32| Club(*club).nation().is_null() && (read_u32(*club) as u32) < club_rows();
        let mut clubs = unspoken_of(G_CLUB_COUNT, G_CLUB_TABLE, club::SIZE, &CLUB_POINTERS);
        clubs.retain(|c| closed(c) && !key(c));
        let mut grounds = unspoken_of(G_STADIUM_COUNT, G_STADIUM_TABLE, stadium::SIZE, &OF_GROUNDS);
        let mut towns = unspoken_of(G_CITY_COUNT, G_CITY_TABLE, TOWN, &OF_TOWNS);
        // nothing a file cites is free; and the rows of the countries this career does not play, at the end, are the first taken
        let cited = cited_places();
        let played = selected_nations();
        let far = |town: u32| {
            let nation = if town == 0 { 0 } else { read_usize(town + city::NATION) };
            nation == 0 || !played.contains(&read_u32(nation))
        };
        grounds.retain(|g| !cited.contains(g));
        towns.retain(|t| !cited.contains(t));
        grounds.sort_by_key(|g| far(Stadium(*g).city()));
        towns.sort_by_key(|t| far(*t));
        Making { clubs, grounds, towns, made: Default::default() }
    }

    /// The town of a name in the country, a new one when the database has none: without a place of its own in the file, it has the
    /// latitude, the longitude and the weather of the capital.
    unsafe fn town(&mut self, name: &str, nation: u32) -> u32 {
        if let Some(town) = town_of(name, read_u32(nation)) {
            return town;
        }
        let Some(town) = self.towns.pop() else { return 0 };
        write_text(town + city::NAME, name, TOWN_NAME);
        write_usize(town + city::NATION, nation);
        let capital = read_usize(nation + nation::CAPITAL_CITY);
        if capital != 0 {
            core::ptr::copy_nonoverlapping((capital + city::LATITUDE) as *const u8, (town + city::LATITUDE) as *mut u8, (TOWN - city::LATITUDE) as usize);
        }
        write_u8(town + city::ATTRACTION, 0);
        self.made[2].push(object([("row", (read_u32(town) as i64).into()), ("name", name.into())]));
        town
    }

    /// The stadium a file cites, a new one when the database has none of its names there and the file says the town.
    unsafe fn ground(&mut self, of: &Json, town: Option<&str>, nation: u32) -> u32 {
        if let Some(ground) = central_grounds::find(of, town, Some(read_u32(nation))) {
            return ground;
        }
        let (Some(name), Some(town)) = (of.str().or(of.get("stadium").str()), of.get("town").str().or(town)) else { return 0 };
        let town = self.town(town, nation);
        let Some(ground) = self.grounds.pop().filter(|_| town != 0) else { return 0 };
        core::ptr::write_bytes((ground + stadium::CITY) as *mut u8, 0, (stadium::SIZE - stadium::CITY) as usize);
        write_text(ground + stadium::NAME, name, NAME);
        write_usize(ground + stadium::CITY, town);
        write_i32(ground + stadium::CAPACITY, of.get("capacity").int().unwrap_or(5000) as i32);
        self.made[1].push(object([("row", (read_u32(ground) as i64).into()), ("name", name.into())]));
        ground
    }

    /// The youth team of `club` (0 for one the country does not have), with the name a file calls the club by: a club of the
    /// country with the ground and the colours of its own, without a league, players or staff, and as little known as the ones the
    /// databases have.
    unsafe fn team(&mut self, name: &str, club: u32, nation: u32, ground: u32) -> bool {
        let Some(team) = self.clubs.pop() else { return false };
        let genders = [club::GENDER_NAME, club::SHORT_GENDER_NAME].map(|at| read_u8(if club == 0 { team } else { club } + at));
        core::ptr::write_bytes((team + club::NAME) as *mut u8, 0, (club::SIZE - club::NAME) as usize);
        name_team(team, name);
        write_u8(team + club::GENDER_NAME, genders[0]);
        write_u8(team + club::SHORT_GENDER_NAME, genders[1]);
        write_usize(team + club::NATION, nation);
        write_usize(team + club::STADIUM, ground);
        write_u8(team + club::PROFESSIONAL_STATUS, 2);
        write_i32(team + club::CASH, -25_000); // without it the game gives an unknown club a debt of 450,000; the crowds it completes well
        write_u8(team + club::TRAINING, 1);
        write_i32(team + club::CONTINENTAL_COMP_ID, -1);
        let known = if club == 0 { 0 } else { Club(club).reputation() as i32 };
        write_i16(team + club::REPUTATION, (known / 5).clamp(300, 1000) as i16);
        // three kits of two colours each, in the same order in a club and in a nation
        let kits = if club == 0 { nation + nation::FOREGROUND_COLOUR1 } else { club + club::FORE_COLOUR1 };
        core::ptr::copy_nonoverlapping(kits as *const u8, (team + club::FORE_COLOUR1) as *mut u8, 24);
        let of = if club == 0 { Json::Null } else { (central_names::club_place(read_u32(club)) as i64).into() };
        self.made[0].push(object([("place", (central_names::club_place(read_u32(team)) as i64).into()), ("club", name.into()), ("of", of)]));
        true
    }

    /// The stadiums a competition cites with their towns and the database does not have: in the country the file says, or in its own.
    unsafe fn cited_grounds(&mut self, file: &Json, nation: Option<u32>) {
        for said in venues(file) {
            // (looked for as the rounds do: a cup may have its final abroad)
            if let Some(nation) = country_of(said, nation).filter(|_| central_grounds::find(said, None, None).is_none()) {
                self.ground(said, None, read_usize(G_NATION_TABLE) + nation as u32 * nation::SIZE);
            }
        }
    }

    /// The youth teams a competition of a country lacks.
    unsafe fn cited_teams(&mut self, comp: &DataComp, nation: u32) {
        let (known, record) = (known(), read_usize(G_NATION_TABLE) + nation as u32 * nation::SIZE);
        let Some(teams) = known.nations.get(&nation).filter(|_| teams::youth(&comp.file)) else { return };
        let mut left = 0;
        for (names, club) in cited(&comp.file) {
            let of = teams.club(&names).map_or(0, |k| club_at(k as i32).addr());
            let same = |m: &Json| if of == 0 { m.get("club").str() == Some(names[0]) } else { m.get("of").int() == Some(central_names::club_place(read_u32(of)) as i64) };
            if teams.named(&names).is_some() || self.made[0].iter().any(same) {
                continue;
            }
            let (said, town) = (club.get("ground"), club.get("town").str());
            let own = if of == 0 { 0 } else { Club(of).stadium().addr() };
            let ground = match central_grounds::find(said, town, Some(nation)) {
                Some(ground) => ground,
                None if own != 0 || said.is_null() => own, // a new one is only for a team without any
                None => self.ground(said, town, record),
            };
            left += !self.team(names[0], of, record, ground) as u32;
        }
        if left > 0 {
            central::announce(format!("central: {}: the database has no room for {} of its youth teams", comp.id, left));
        }
    }
}

/// Before the game throws the closed clubs away: the teams the competitions of this career are played by and the database
/// does not have, with their grounds and towns.
pub(crate) unsafe fn make() {
    central_store::set_state(MADE, Json::Null);
    let asks = |file: &Json| teams::youth(file) || venues(file).iter().any(|v| !v.get("town").is_null());
    let of_countries = selected_nations().into_iter().flat_map(|n| played_in(n).into_iter().map(move |c| (Some(n), c)));
    let between = (0..key_rows()).filter(|k| read_usize(key_row(*k as i32)) == 0).flat_map(|k| played_between(k)).map(|c| (None, c));
    let comps: Vec<(Option<u32>, DataComp)> = of_countries.chain(between).filter(|(_, c)| asks(&c.file)).collect();
    if comps.is_empty() {
        return;
    }
    let mut making = Making::new();
    for (nation, comp) in &comps {
        making.cited_grounds(&comp.file, *nation);
        if let Some(nation) = nation {
            making.cited_teams(comp, *nation);
        }
    }
    let [clubs, grounds, towns] = making.made;
    let names = |of: &[Json], member: &str| of.iter().filter_map(|m| m.get(member).str()).collect::<Vec<_>>().join(", ");
    let (lacking, known): (Vec<Json>, Vec<Json>) = clubs.iter().cloned().partition(|m| m.get("of").is_null());
    central::announce(format!("central: {} youth teams made for this career; of clubs of the database {}: {}; of clubs it does not have {}: {}", clubs.len(), known.len(), names(&known, "club"), lacking.len(), names(&lacking, "club")));
    central::announce(format!("central: made with them, grounds {}: {}; towns {}: {}", grounds.len(), names(&grounds, "name"), towns.len(), names(&towns, "name")));
    let rows: Vec<u32> = clubs.iter().filter_map(|m| m.get("place").int()).filter_map(|place| central_names::club_row(place as u32)).collect();
    central_store::set_state(MADE, object([("clubs", clubs.into()), ("grounds", grounds.into()), ("towns", towns.into())]));
    rows.into_iter().for_each(|row| central_names::seen(central_names::CLUBS, club_at(row as i32).addr() + club::NAME, row));
}

/// The names of what was made, written again whenever a language's file was read: its lines are of the rows they took.
pub(crate) unsafe fn show() {
    let made = central_store::state(MADE);
    for team in made.get("clubs").arr() {
        if let (Some(row), Some(club)) = (team.get("place").int().and_then(|place| central_names::club_row(place as u32)), team.get("club").str()) {
            let team = club_at(row as i32).addr();
            name_team(team, club);
            central_names::seen(central_names::CLUBS, team + club::NAME, row); // the load of another language has the closed club's name here
        }
    }
    for (kind, count, table, size, at, most) in [("grounds", G_STADIUM_COUNT, G_STADIUM_TABLE, stadium::SIZE, stadium::NAME, NAME), ("towns", G_CITY_COUNT, G_CITY_TABLE, TOWN, city::NAME, TOWN_NAME)] {
        for one in made.get(kind).arr() {
            if let (Some(row), Some(name)) = (one.get("row").int().filter(|row| (0..read_i32(count) as i64).contains(row)), one.get("name").str()) {
                write_text(read_usize(table) + row as u32 * size + at, name, most);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::central_discipline::tests::{in_force, jump, run_at};
    use super::*;
    use cm0102_central::rounds::HOST_GROUND;

    /// A country of two clubs, with the rows of clubs, grounds and towns that nobody speaks of, in the game's own tables.
    #[test]
    fn a_team_is_made_where_nothing_was() {
        run_at("motor::central_youth::tests::in_the_games_memory", &[0x9d0000, 0xb60000], "a country");
    }

    #[test]
    #[ignore = "runs in the process that `run_at` prepares"]
    fn in_the_games_memory() {
        let Ok(part) = std::env::var("HUB_PART") else { return };
        unsafe { a_country() };
        println!("{}: done", part);
    }

    fn block(size: u32) -> u32 {
        Vec::leak(vec![0u8; size as usize]).as_mut_ptr() as u32
    }

    /// A table of the game with a record for each name.
    unsafe fn put(count: u32, table: u32, size: u32, names: &[&str]) {
        write_usize(table, block(size * (names.len() as u32)));
        write_i32(count, names.len() as i32);
        for (k, name) in names.iter().enumerate() {
            let record = read_usize(table) + ((k * (size as usize)) as u32);
            write_u32(record, k as u32);
            write_text(record + 4, name, TOWN_NAME); // every table has the name there
        }
    }

    unsafe extern "C" fn no_second_team(_club: u32, _is_first: *mut u32, _any: u32) -> u32 {
        0
    }

    unsafe fn a_country() {
        jump(FN_CLUB_GET_LINKED_B_TEAM, no_second_team as *const ());
        put(G_NATION_COUNT, G_NATION_TABLE, nation::SIZE, &["Brazil", "Chile"]);
        put(G_CITY_COUNT, G_CITY_TABLE, TOWN, &["São Paulo", "Perto", "Libre", "Assis", "Velha"]);
        put(G_STADIUM_COUNT, G_STADIUM_TABLE, stadium::SIZE, &["Morumbi", "Lejos", "Tonicão", "Binezão"]);
        put(G_CLUB_COUNT, G_CLUB_TABLE, club::SIZE, &["São Paulo FC", "Rival", "Closed One", "Closed Two", "Closed Three", "Closed Four", "Brazil", "Brazil B", "Chile", "Chile B"]);
        put(G_CLUB_COMP_COUNT, G_CLUB_COMP_TABLE, 0x6b, &["Another Cup", "Test Cup", "Hosted Cup"]);
        let at = |table: u32, size: u32, k: u32| read_usize(table) + k * size;
        let (country, town) = (|k| at(G_NATION_TABLE, nation::SIZE, k), |k| at(G_CITY_TABLE, TOWN, k));
        let (ground, club) = (|k| at(G_STADIUM_TABLE, stadium::SIZE, k), |k| at(G_CLUB_TABLE, club::SIZE, k));
        [0, 1, 1, 0, 0].iter().enumerate().for_each(|(k, n)| write_usize(town(k as u32) + city::NATION, country(*n)));
        [0, 1, 3, 0].iter().enumerate().for_each(|(k, t)| write_usize(ground(k as u32) + stadium::CITY, town(*t)));
        [0, 1].iter().for_each(|k| write_usize(club(*k) + club::NATION, country(0)));
        write_usize(club(0) + club::STADIUM, ground(0));
        write_usize(club(0) + 0xb3, club(2)); // a rival that closed: spoken of
        write_i16(club(0) + club::REPUTATION, 7000);
        write_usize(key_table(), country(0)); // the career plays Brazil
        write_u8(country(0) + nation::LEAGUE_SELECTED, 2);
        in_force(vec![Json::parse(r#"{"format": "cm0102-central", "version": 2, "kind": "competition", "id": "test_cup", "engine": "data", "teams": "youth", "identity": {"db": "Test Cup", "nation": "bra"},
            "new_competition": {"name": "Test Cup"}, "class": {"type": "group_cup"}, "squad": {"grey_players": {"ability": 20}}, "stages": [{"type": "groups", "rounds": [{"value": "host"}]}], "entrants": [{"clubs": [{"name": "VOCEM", "town": "Assis", "ground": "Tonicão"}, "São Paulo FC",
            {"name": "Novo", "town": "Cidade Nova", "ground": {"stadium": "Estádio Novo", "capacity": 1234}}]}]}"#).unwrap(),
            Json::parse(r#"{"format": "cm0102-central", "version": 2, "kind": "competition", "id": "hosted_cup", "engine": "data", "identity": {"db": "Hosted Cup", "confederation": "conmebol"},
            "new_competition": {"name": "Hosted Cup"}, "class": {"type": "cup"}, "hosts": {"editions": [{"year": 2003, "bids": [["Chile"]], "status": "fixed"}]}}"#).unwrap()]);
        (0..6).for_each(|k| central_names::seen(central_names::CLUBS, club(k) + 4, k as u32));
        [1, 2].iter().for_each(|k| central_names::seen(central_names::COMPETITIONS, at(G_CLUB_COMP_TABLE, 0x6b, *k) + 4, *k as u32));

        // (a row the database has among its own, and its language file too, is none of ours)
        assert_eq!([0, 2, 3].map(|known| central_rows::made_after(known)), [2, 1, 0]);

        // what is free: not the club a rival's record speaks of, nor the ground the file cites; the rows abroad are the first taken
        let mut making = Making::new();
        let rows = |of: &[u32], table: u32, size: u32| of.iter().map(|r| (r - read_usize(table)) / size).collect::<Vec<_>>();
        assert_eq!(rows(&making.clubs, G_CLUB_TABLE, club::SIZE), [3, 4, 5]);
        assert_eq!((rows(&making.grounds, G_STADIUM_TABLE, stadium::SIZE), rows(&making.towns, G_CITY_TABLE, TOWN)), (vec![3, 1], vec![4, 2]));

        let comp = DataComp { id: "test_cup", row: 1, record: at(G_CLUB_COMP_TABLE, 0x6b, 1), file: central::file("test_cup").unwrap() };
        making.cited_grounds(&comp.file, Some(0));
        making.cited_teams(&comp, 0);
        let team = |k: u32| (central_names::text(club(k) + club::NAME), (Club(club(k)).stadium().addr() - ground(0)) / stadium::SIZE, Club(club(k)).reputation());
        assert_eq!([5, 4, 3].map(team), [("VOCEM U20".to_string(), 2, 300), ("São Paulo FC U20".to_string(), 0, 1000), ("Novo U20".to_string(), 1, 300)]);
        assert_eq!([0, 1, 2, 3].map(|k| (central_names::text(ground(k) + 4), (Stadium(ground(k)).city() - town(0)) / TOWN)),
            [("Morumbi", 0), ("Estádio Novo", 2), ("Tonicão", 3), ("Binezão", 0)].map(|(name, town)| (name.to_string(), town)));
        assert_eq!((read_i32(ground(1) + stadium::CAPACITY), central_names::text(town(2) + 4), central_names::text(town(4) + 4)), (1234, "Cidade Nova".to_string(), "Velha".to_string()));

        // a load in another language brings the names of the rows as they were
        let [clubs, grounds, towns] = making.made;
        central_store::set_state(MADE, object([("clubs", clubs.into()), ("grounds", grounds.into()), ("towns", towns.into())]));
        write_text(club(5) + club::NAME, "Closed Four", NAME);
        central_names::seen(central_names::CLUBS, club(5) + club::NAME, 5);
        show();
        assert_eq!((central_names::text(club(5) + club::NAME), central_names::club(&"Closed Four".into(), None), named(&"VOCEM".into(), 0)), ("VOCEM U20".to_string(), None, Some(5)));
        assert_eq!([0, 2, 3, 5].map(|k| is_made(Club(club(k)))), [false, false, true, true]);
        // a namesake of another country does not hide the club that an alias names in this one
        let twin = |name: &str, of: u32| {
            write_text(club(4) + club::NAME, name, NAME);
            central_names::seen(central_names::CLUBS, club(4) + club::NAME, 4);
            write_usize(club(4) + club::NATION, country(of));
        };
        twin("Twin", 1);
        let both = Json::parse(r#"{"name": "Twin", "aliases": ["São Paulo FC"]}"#).unwrap();
        assert_eq!([Some(0), Some(1), None].map(|nation| central_names::club(&both, nation)), [Some(0), Some(4), Some(4)]);
        twin("São Paulo FC U20", 0);
        // the competition is not in this career (it has no object): the game makes its grey players as it does
        assert_eq!((known().youth(0), known().grey.get(&0), is_youth(Club(club(4))), grey_ability(Club(club(4)))), (Some(4), Some(&[20, GREY[1]]), false, None));

        // the table of the competition loses the ground of its last edition; with its rounds at the host's, it has the one the file says
        let (table, round, row) = (League(block(0x200)), block(league_round_date::SIZE), block(league_table_row::SIZE));
        write_usize(table.addr() + league::COMPETITION, at(G_CLUB_COMP_TABLE, 0x6b, 1));
        table.set_fixed_stadium_id(3);
        central_grounds::give(table);
        assert_eq!(table.fixed_stadium_id() as u32, u32::MAX);
        write_u32(round + league_round_date::VENUE_VALUE, HOST_GROUND);
        write_usize(row, club(5));
        [(league::ROUND_DATES, round), (league::TABLE, row)].iter().for_each(|(at, of)| write_usize(table.addr() + at, *of));
        [league::ROUND_COUNT, league::CLUB_COUNT].iter().for_each(|at| write_i16(table.addr() + at, 1));
        central_grounds::give(table);
        assert_eq!(table.fixed_stadium_id(), 2);
        // and a match of it may be there on one day with another, of it or not, and so may two of one with hosts; two of others may not
        let games = [1, 1, 0, 2].map(|comp| {
            let game = block(fixture::SIZE);
            write_u32(game + fixture::COMP_ID, comp);
            Fixture(game)
        });
        assert_eq!([(0, 1), (0, 2), (2, 2), (3, 3), (3, 2)].map(|(a, b)| central_grounds::together(games[a], games[b])), [true, true, false, true, false]);

        // between countries, a ground is in the country of its town, when no other has a town of that name
        let of = |town: &str, nation| country_of(&object([("stadium", "New Ground".into()), ("town", town.into())]), nation);
        assert_eq!((of("Perto", None), of("Perto", Some(0)), of("Nowhere", None)), (Some(1), Some(0), None));
        write_text(town(0) + city::NAME, "Perto", TOWN_NAME);
        assert_eq!(of("Perto", None), None);
        write_text(town(0) + city::NAME, "São Paulo", TOWN_NAME);

        // a game that shows the names of another language: the files' English ones find the ground and the town all the same
        let (english, grounds, towns) = (block(0x40), block(52 * 4), block(52 * 5));
        [(english_name_tables::STADIUM_ROWS, grounds), (english_name_tables::CITY_ROWS, towns)].iter().for_each(|(at, rows)| write_usize(english + at, *rows));
        [(grounds, "Morumbi Stadium"), (towns, "Saint Paul")].iter().for_each(|(at, name)| write_text(*at, name, TOWN_NAME));
        let there = |stadium: &str, town: &str| central_grounds::find(&object([("stadium", stadium.into()), ("town", town.into())]), None, None).map(|g| (g - ground(0)) / stadium::SIZE);
        assert_eq!(there("Morumbi Stadium", "Saint Paul"), None);
        write_usize(G_ENGLISH_NAME_TABLES, english);
        write_u32(G_DATABASE_NAMES_LANGUAGE, 10);
        assert_eq!([("Morumbi Stadium", "Saint Paul"), ("Morumbi", "São Paulo"), ("Morumbi", "Assis")].map(|(stadium, town)| there(stadium, town)), [Some(0), Some(0), None]);
    }

    #[test]
    fn what_a_file_asks_for() {
        let file = Json::parse(r#"{"entrants": [{"clubs": ["Santos FC", {"name": "Meia-Noite", "town": "Patrocínio Paulista", "ground": "Galileu"}]}, {"from": {"nation": "bra"}}], "groups": {"derbies": [["A", "B"]]},
            "variants": [{"from": 2028, "entrants": [{"clubs": [{"club": {"name": "Bangu"}}]}]}],
            "stages": [{"rounds": [{"home": 0, "venue": {"stadium": "Pacaembu", "town": "São Paulo"}}, {"venue": {"stadium": "Wembley"}}]}, {"rounds_by_group": [[{"venue": {"stadium": "Barradão", "town": "Salvador"}}]]}]}"#).unwrap();
        assert_eq!(cited(&file).iter().map(|(names, club)| (names[0], club.get("town").str())).collect::<Vec<_>>(), [("Santos FC", None), ("Meia-Noite", Some("Patrocínio Paulista")), ("Bangu", None)]);
        assert_eq!(venues(&file).iter().filter_map(|v| v.get("stadium").str()).collect::<Vec<_>>(), ["Pacaembu", "Wembley", "Barradão"]);
    }
}
