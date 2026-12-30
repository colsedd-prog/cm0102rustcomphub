//! The matches of a table whose clubs do not all meet (`opponents`, docs/COMPETITION_FILES.md, 3.2). The
//! rounds, between seats, are the ones of `cm0102_central::pairs`; here the clubs are drawn into the seats, and the matches
//! go to the game as the list it has for the Serie A of 2001/02 (`league::FIXED_FIXTURES`), each round on the day the
//! table's calendar gives it. The groups inside a table are in the save (`central_store::state`).

use super::central_play::{source_file, Play};
use super::central_world::{put_in_order_of, Career};
use super::*;
use cm0102_central::entrants::World;
use cm0102_central::json::{object, Json};
use cm0102_central::pairs::{self, Rounds, Table};
use cm0102_central::schema::Text2;

/// A member of what the file says of a table: of a stage, or (−1) of the competition's own, which is the first group of a cup
/// with groups and `table` of a league.
pub(crate) fn said(play: &Play, stage: i32, member: &str) -> Json {
    match member {
        _ if stage >= 0 => play.stage(stage as u32).map_or(Json::Null, |s| s.value(member).clone()),
        _ if play.group_cup() => central_groups::of_groups(play, member).clone(),
        "opponents" => play.value("table.opponents").clone(),
        _ => play.value(&format!("rules.{member}")).clone(),
    }
}

/// Who meets whom in a table of so many clubs, round by round; `None` when they all meet, and why it cannot be.
fn design(play: &Play, stage: i32, clubs: u32) -> Result<Option<(Table, Rounds)>, Text2> {
    let games = said(play, stage, "games_per_club").int().and_then(|n| u32::try_from(n).ok());
    Some(said(play, stage, "opponents")).filter(|o| !o.is_null()).map(|o| Table::with_rounds(&o, clubs as usize, games.map(|x| x as usize))).transpose()
}

/// How many matches each club plays in a table where they do not all meet.
pub(crate) fn games(play: &Play, stage: i32, clubs: u32) -> Result<Option<i64>, String> {
    design(play, stage, clubs).map(|d| d.map(|(table, _)| table.games() as i64)).map_err(|why| format!("{} clubs: {}", clubs, why.0))
}

/// The clubs of a table whose matches are to be made, as they came to it: the season's own may be in order already, by the points
/// its clubs begin with or, of a league in parallel tables, by itself.
unsafe fn as_they_came(table: League) -> Vec<u32> {
    let mut clubs = central_stages::ranked(table);
    let drawn = central_league::DRAWN.lock().unwrap_or_else(|e| e.into_inner());
    if table.stage_index() == stage_index::MAIN && clubs.iter().all(|c| drawn.contains(c)) {
        clubs.sort_by_key(|c| drawn.iter().position(|d| d == c));
    }
    clubs
}

fn state(id: &str, stage: i32) -> String {
    format!("{id}:groups:{stage}")
}

/// The groups inside a table as they were drawn this season, each club by its row in the club table.
unsafe fn kept(table: League) -> Vec<Vec<i64>> {
    let Some(id) = central::id_of(table.competition().addr()) else { return Vec::new() };
    let kept = central_store::state(&state(id, table.stage_index() as i8 as i32));
    let groups = if kept.get("year").int() == Some(table.year() as i64) { kept.get("groups").arr() } else { &[] };
    groups.iter().map(|g| g.arr().iter().filter_map(Json::int).collect()).collect()
}

/// The clubs of the groups inside a table, each group in the order of the table; none when it has no groups, nor for a cup,
/// which has no table (its groups are stages of its own).
pub(crate) unsafe fn groups(table: League) -> Vec<Vec<u32>> {
    let clubs = central_stages::ranked(table);
    let kept = if clubs.is_empty() { Vec::new() } else { kept(table) };
    kept.iter().map(|g| clubs.iter().copied().filter(|c| g.contains(&(read_u32(*c) as i64))).collect()).collect()
}

/// The club of each seat, drawn: the pots, or the groups, by the order the file asks for, with the clubs it keeps apart.
unsafe fn draw(mut clubs: Vec<u32>, stage: i32, play: &Play, design: &Table, rounds: &Rounds, random: &dyn Fn(usize) -> usize) -> Vec<u32> {
    let asked = said(play, stage, "opponents");
    if let Some(by) = asked.get("sort").str() {
        put_in_order_of(play, &mut clubs, by, None);
    }
    let pots = design.pots();
    if !design.groups || asked.has("sort") {
        pots.iter().fold(0, |from, pot| {
            pairs::shuffle(&mut clubs[from..from + pot.len()], random);
            from + pot.len()
        });
    }
    let of: Vec<u32> = clubs.iter().map(|c| (c - read_usize(G_CLUB_TABLE)) / club::SIZE).collect();
    let nations: Vec<u32> = of.iter().map(|k| Career.club(*k as usize).nation).collect();
    let before = |k: usize| if stage < 0 { u32::MAX } else { central_stages::last_group(play, club_at(k as i32).addr()) };
    let most = asked.get("of_a_nation").int().map(|n| (&nations[..], n.max(1) as u32));
    let (seats, left) = pairs::seat(&pots, &pairs::rivals(rounds), &pairs::apart(&asked, &of.iter().map(|x| *x as usize).collect::<Vec<_>>(), &Career, &before), most.map(|x| (x.0, x.1 as usize)), random);
    if left > 0 {
        play.log(&format!("table {}: the clubs could not all be kept apart ({})", stage, left));
    }
    seats.iter().map(|k| clubs[*k]).collect()
}

/// The matches of a table, before the game makes them (`create_fixtures`), when its clubs do not all meet. (Whether they can
/// be made was asked by who made the table: `games`.)
pub(crate) unsafe fn give(table: League) {
    let record = table.competition().addr();
    if !central::any() || record == 0 || central::class_of(record).is_none() {
        return;
    }
    let (stage, clubs) = (table.stage_index() as i8 as i32, as_they_came(table));
    let Some(play) = Play::of(record, table.year() as i32) else { return };
    let Ok(Some((design, rounds))) = design(&play, stage, clubs.len() as u32) else { return };
    let random = pairs::dice(exe::utils_random(pairs::FIRST as i32) as u32 as usize);
    // the groups of a season are drawn once: matches made again are of the same ones
    let (kept, k) = (kept(table), design.classes);
    let again = (0..clubs.len()).map(|v| kept.get(v % k)?.get(v / k).and_then(|id| clubs.iter().copied().find(|c| read_u32(*c) as i64 == *id)));
    let seats = again.collect::<Option<Vec<u32>>>().unwrap_or_else(|| draw(clubs.clone(), stage, &play, &design, &rounds, &random));
    if design.groups {
        let groups: Vec<Vec<u32>> = (0..k).map(|g| seats.iter().copied().skip(g).step_by(k).collect()).collect();
        for (g, clubs) in groups.iter().enumerate() {
            play.log(&format!("table {}: group {}: {}", stage, g + 1, central_mend::names(clubs)));
        }
        let ids = groups.iter().map(|g| Json::Arr(g.iter().map(|c| (read_u32(*c) as i64).into()).collect())).collect::<Vec<_>>();
        central_store::set_state(&state(play.id, stage), object([("year", (table.year() as i64).into()), ("groups", ids.into())]));
    }
    let matches = pairs::in_drawn_order(rounds, &random).concat();
    let list = exe::crt_operator_new((matches.len() * 0x10 + 4) as u32);
    if list == 0 {
        return show_error_at(source_file(), 57);
    }
    write_usize(list, matches.len() as u32);
    exe::crt_vector_constructor_iterator(list + 4, 0x10, matches.len() as u32, 0x645800, 0x5a53c0);
    // the last ones of the list are at home against each other alone (`guests`)
    let guests = &clubs[clubs.len() - ((said(&play, stage, "opponents").get("guests").int().unwrap_or(0).max(0) as u32).min(clubs.len() as u32) as usize)..];
    for (k, (home, away)) in matches.iter().enumerate() {
        let (of, mut sides) = (list + 4 + ((k * 0x10) as u32), [seats[*home], seats[*away]]);
        if guests.contains(&sides[0]) && !guests.contains(&sides[1]) {
            sides.swap(0, 1);
        }
        write_i16(of + 2, table.year()); // whose list it is; the day comes from the calendar
        write_usize(of + 8, read_usize(sides[0]));
        write_usize(of + fixed_fixture::AWAY_CLUB_ID, read_usize(sides[1]));
    }
    table.set_fixed_fixtures(list + 4);
    table.set_round_count(design.games() as i16);
    play.log(&format!("table {}: {} matches, {} a club", stage, matches.len(), design.games()));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "best:2:1" of the Sudamericana asks its own cup, whose fields are others where a league has its table.
    #[test]
    fn a_cup_has_no_groups_inside_a_table() {
        let cup = vec![comp_type::CUP; LEAGUE_OBJECT_SIZE as u32 as usize];
        unsafe { assert!(groups(League(cup.as_ptr() as u32)).is_empty()) };
    }

    /// The clubs of the season's own table are taken as they came to it, though it is in order when its matches are made.
    #[test]
    fn the_order_they_came_in() {
        let mut object = vec![0u8; LEAGUE_OBJECT_SIZE as u32 as usize];
        let mut rows = vec![0u8; (3 * league_table_row::SIZE) as usize];
        unsafe {
            let (table, at) = (League(object.as_mut_ptr() as u32), rows.as_mut_ptr() as u32);
            write_u8(table.addr() + league::COMP_TYPE, comp_type::LEAGUE);
            write_u8(table.addr() + league::STAGE_INDEX, stage_index::MAIN);
            table.set_table(at);
            table.set_club_count(3);
            (0..3).for_each(|k| write_usize(at + k * league_table_row::SIZE, 100 + k));
            let drawn = |clubs: &[u32]| *central_league::DRAWN.lock().unwrap() = clubs.to_vec();
            drawn(&[102, 103, 100, 101]); // 103 is in a parallel table
            assert_eq!(as_they_came(table), [102, 100, 101]);
            drawn(&[102, 100]); // of another competition
            assert_eq!(as_they_came(table), [100, 101, 102]);
            drawn(&[]);
        }
    }
}
