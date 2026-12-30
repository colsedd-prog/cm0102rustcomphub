//! Between two seasons of a ladder of leagues that the hub leads: who goes up and down, what the divisions nobody plays
//! send up for the relegated, the professional status of the clubs and the parallel divisions made again by the map. All
//! of it is the `turnover` of the file of the league at the top (docs/COMPETITION_FILES.md, 3.5).

use super::central_play::Play;
use super::central_stages::{comp_object as object_of, final_places, is_over, settled, tables, winners_from_below};
use super::*;
use cm0102_central::entrants::weighted;
use cm0102_central::json::{object, Json};
use cm0102_central::mend::{still_to_go_down, still_to_move};
use cm0102_central::season::within_the_year;
use cm0102_central::validate::when_it_ends;

/// Where clubs play: a division and, in some, one section of it (which the game keeps as the club's reserve division). The
/// division of a `state` of Brazil is that other one of its clubs, whose own is the national one.
#[derive(Clone, Copy)]
struct Place {
    division: u32,
    section: Option<u32>,
    state: bool,
    /// The circle its clubs are from, in degrees and km (`turnover.areas`): the divisions beside it without one are of the
    /// clubs outside every circle.
    area: Option<(f64, f64, f64)>,
}

/// Where a club keeps its division in a ladder: its own, or the other one (a state's).
fn field(state: bool) -> u32 {
    if state { club::RESERVE_DIVISION } else { club::DIVISION }
}

/// One level of a ladder: its divisions, and the objects of the ones this career plays.
pub(crate) struct Level {
    places: Vec<Place>,
    pub(crate) held: Vec<u32>,
}

impl Level {
    /// Whether the division of a record is of this level.
    pub(crate) unsafe fn has(&self, division: u32) -> bool {
        self.places.iter().any(|p| club_comp_record(p.division as u32) == division)
    }

    /// The records of its divisions.
    pub(crate) unsafe fn records(&self) -> Vec<u32> {
        self.places.iter().map(|p| club_comp_record(p.division as u32)).collect()
    }
}

/// The level of a ladder a club plays at.
pub(crate) unsafe fn level_of(club: Club, levels: &[Level]) -> Option<u32> {
    levels.iter().position(|l| plays_at(club, &l.places)).map(|x| x as u32)
}

/// Puts a club in a level of a ladder, in the division there with the fewest clubs; past the last level, out of the leagues. `top` is null before a career, where nobody has a manager or a contract yet.
pub(crate) unsafe fn put(top: Option<League>, club: Club, levels: &[Level], k: u32) {
    let fewest = levels.get(k as usize).and_then(|l| l.places.iter().min_by_key(|p| clubs().filter(|c| plays_at(*c, core::slice::from_ref(*p))).count()));
    let state = levels.iter().flat_map(|l| &l.places).any(|p| p.state);
    let to = fewest.map_or_else(|| if state { 0 } else { outside(club.nation().addr()) }, |p| club_comp_record(p.division as u32));
    match top {
        Some(top) => send(top, club, to, false, 0, state),
        None => write_usize(club.addr() + field(state), to),
    }
}

/// Where the database keeps most of the clubs of a country that are in no league: "A Lower Division" or, as Brazil's, no
/// division at all.
pub(crate) unsafe fn outside(nation: u32) -> u32 {
    let lower = club_comp_record(read_u32(KEY_CLUB_COMP_A_LOWER_DIVISION) as u32);
    let count = |division: u32| clubs().filter(|c| c.nation().addr() == nation && c.division().addr() == division).count();
    if count(0) > count(lower) { 0 } else { lower }
}

/// The row of a record; `None` for no record.
unsafe fn row_at(record: u32) -> Option<u32> {
    (record != 0).then(|| read_u32(record))
}

/// The clubs, the national teams left out, in database order; not a youth team made for its competition, which no league
/// takes from outside.
pub(crate) unsafe fn clubs() -> impl Iterator<Item = Club> {
    let known = central_youth::known();
    // (nor the two teams the All-Star Game makes up: they are of the country, in no league, and have no players)
    (0..(read_i32(G_CLUB_COUNT) - 2 * read_i32(G_NATION_COUNT)).max(0) as i32).map(|k| club_at(k)).filter(move |c| (!known.made(read_u32(c.addr()) as u32) || !c.division().is_null()) && !is_all_star_team(*c))
}

unsafe fn plays_at(club: Club, places: &[Place]) -> bool {
    places.iter().any(|p| row_at(read_usize(club.addr() + field(p.state))) == Some(p.division) && (p.section.is_none() || row_at(club.reserve_division().addr()) == p.section))
}

/// The divisions a level of the file names: a competition, a list of parallel ones, `{"division", "section"}`, or
/// `{"others": true}`: every other division of the country's clubs, whatever the database calls them (of a `state` nobody
/// knows the others).
unsafe fn places(level: &Json, nation: u32, above: &[Level], state: bool) -> Vec<Place> {
    if level.get("others").bool() == Some(true) {
        if state {
            return Vec::new();
        }
        let lower = read_u32(KEY_CLUB_COMP_A_LOWER_DIVISION);
        let mut out: Vec<Place> = Vec::new();
        for division in clubs().filter(|c| c.nation().addr() == nation).filter_map(|c| row_at(c.division().addr())) {
            if division != lower && !above.iter().flat_map(|l| &l.places).chain(&out).any(|p| p.division == division) {
                out.push(Place { division, section: None, state, area: None });
            }
        }
        return out;
    }
    let one = core::slice::from_ref(level);
    (if level.arr().is_empty() { one } else { level.arr() }).iter().filter_map(|p| match p.get("division") {
        Json::Null => Some(Place { division: central::row_of_ref(p)?, section: None, state, area: None }),
        division => Some(Place { division: central::row_of_ref(division)?, section: central::row_of_ref(p.get("section")), state, area: None }),
    }).collect()
}

/// How far two places are, in km, by their latitudes and longitudes in degrees.
fn km(a: (f64, f64), b: (f64, f64)) -> f64 {
    let half = |d: f64| (d.to_radians() / 2.0).sin().powi(2);
    2.0 * 6371.0 * (half(a.0 - b.0) + a.0.to_radians().cos() * b.0.to_radians().cos() * half(a.1 - b.1)).sqrt().asin()
}

/// Where a club's ground is; `None` when the database does not say.
pub(crate) unsafe fn ground(club: Club) -> Option<(f64, f64)> {
    let city = if club.stadium().is_null() { 0 } else { club.stadium().city() };
    (city != 0).then(|| (read_f64(city + city::LATITUDE), read_f64(city + city::LONGITUDE)))
}

/// Gives the divisions of a ladder their areas (`turnover.areas`: `{"division", "city", "km"}`): the city is one with a club of
/// the country.
unsafe fn draw_areas(levels: &mut [Level], nation: u32, play: &Play) {
    for area in play.value("turnover.areas").arr() {
        let (row, city) = (central::row_of_ref(area.get("division")), area.get("city").str().unwrap_or(""));
        if city.is_empty() {
            continue;
        }
        let centre = clubs().filter(|c| c.nation().addr() == nation && !c.stadium().is_null() && c.stadium().city() != 0).find(|c| central_names::text(c.stadium().city() + city::NAME) == city).and_then(|c| ground(c));
        let Some((lat, long)) = centre else {
            play.log(&format!("turnover.areas: no club of the country has its ground in {}", city));
            continue;
        };
        let reach = match area.get("km") { Json::Num(n) => *n, _ => 0.0 };
        levels.iter_mut().flat_map(|l| &mut l.places).filter(|p| Some(p.division) == row).for_each(|p| p.area = Some((lat, long, reach)));
    }
}

/// Whether a club is of the area a division takes its clubs from: the first circle of the level its ground is in or, for one
/// in none, a division without a circle.
unsafe fn of_the_area(club: Club, division: u32, level: &[Place]) -> bool {
    if level.iter().all(|p| p.area.is_none()) {
        return true;
    }
    let at = ground(club);
    let inside = level.iter().find(|p| p.area.zip(at).is_some_and(|((lat, long, reach), at)| km((lat, long), at) <= reach));
    inside.map_or_else(|| level.iter().any(|p| p.division == division && p.area.is_none()), |p| p.division == division)
}

/// The clubs that come down from the level above go to the division of their area, beside the one whose place they took.
unsafe fn to_their_areas(above: &Level, below: &Level) {
    if below.places.iter().all(|p| p.area.is_none()) {
        return;
    }
    let rows = tables_of(above).into_iter().flat_map(|t| (0..t.club_count().max(0) as i32).map(move |k| exe::league_get_table_row(t, k)));
    for club in rows.map(|r| Club(read_usize(r))).filter(|c| plays_at(*c, &below.places)) {
        let Some(own) = below.places.iter().find(|p| of_the_area(club, p.division, &below.places)) else { continue };
        write_usize(club.addr() + field(own.state), club_comp_record(own.division as u32));
    }
}

/// The clubs of a division or of one of its sections, in database order.
pub(crate) unsafe fn clubs_of(place: &Json) -> Vec<Club> {
    let places = places(place, 0, &[], false);
    clubs().filter(|c| plays_at(*c, &places)).collect()
}

/// The tables of a level: each league's own, its groups and the later tables whose places are the season's.
pub(crate) unsafe fn tables_of(level: &Level) -> Vec<League> {
    level.held.iter().map(|league| League(*league)).flat_map(|league| tables(league).into_iter().chain(settled(league))).collect()
}

/// The ladder the league of the record `top` leads, itself first: the file's `turnover.ladder`, or the leagues linked
/// below it (the file's `rules.league_below` for one with no object: none has one before the career starts).
pub(crate) unsafe fn ladder(top: u32, play: &Play) -> Vec<Level> {
    let mut out: Vec<Level> = Vec::new();
    let (nation, state) = (read_usize(top + competition::NATION), play.by_state());
    for level in play.value("turnover.ladder").arr() {
        // (two names of the file may be one division in this database: it is one place, of the level above when both have it)
        let mut own: Vec<Place> = Vec::new();
        for place in places(level, nation, &out, state) {
            let same = |p: &Place| p.division == place.division && (p.section.is_none() || p.section == place.section);
            if !out.iter().flat_map(|l| &l.places).chain(&own).any(same) {
                own.push(place);
            }
        }
        if state && own.is_empty() {
            continue; // (a division of the state that this database does not have: the ones beside it follow each other)
        }
        out.push(Level { held: own.iter().map(|p| object_of(p.division)).filter(|o| *o != 0).collect(), places: own });
    }
    draw_areas(&mut out, nation, play);
    let mut row = if out.is_empty() { read_u32(top) } else { u32::MAX };
    while row as i32 >= 0 && !out.iter().any(|l| l.places[0].division == row) {
        let league = object_of(row);
        out.push(Level { places: vec![Place { division: row, section: None, state, area: None }], held: if league != 0 { vec![league] } else { Vec::new() } });
        row = if league != 0 { read_u32(league + league::LOWER_DIVISION_ID) } else { super::central_league::below(row, play.season.year) };
    }
    out
}

/// The divisions right below a league in the ladders of `leagues`; none below the last.
pub(crate) unsafe fn level_below(league: u32, leagues: &[(&super::central_data::DataComp, Play)]) -> Vec<u32> {
    let tops = leagues.iter().filter(|(_, play)| play.value("rules.league_above").is_null());
    tops.map(|(top, play)| ladder(top.record, play)).find_map(|levels| {
        let k = levels.iter().position(|l| l.has(league))?;
        Some(levels.get(k + 1)?.places.iter().map(|p| club_comp_record(p.division as u32)).collect())
    }).unwrap_or_default()
}

/// At the start of a career, before any table: the clubs the database files under a name that is no league's go to the
/// division they play in (`turnover.at_start`, one after the other). `from`, as a level of the ladder, or `{"outside":
/// [...]}`: the clubs of the country in any other division; `to`; `section`: "from" when the name they come from is their
/// section in it, null for none.
pub(crate) unsafe fn file_clubs(top: u32, play: &Play) {
    let (nation, state) = (read_usize(top + competition::NATION), play.by_state());
    for filing in play.value("turnover.at_start").arr() {
        let (from, to, section) = (filing.get("from"), central::row_of_ref(filing.get("to")), filing.get("section"));
        let Some(to) = to.map(|row| club_comp_record(row as u32)) else {
            play.log(&format!("turnover.at_start: the database has no {}", filing.get("to").text().trim()));
            continue;
        };
        let (named, outside) = (places(from, nation, &[], state), places(from.get("outside"), nation, &[], false));
        let moves = |c: &Club| if outside.is_empty() { plays_at(*c, &named) } else { c.nation().addr() == nation && !c.division().is_null() && !plays_at(*c, &outside) };
        for club in clubs().filter(moves) {
            if filing.has("section") && !state {
                write_usize(club.addr() + club::RESERVE_DIVISION, if section.str() == Some("from") { club.division().addr() } else { 0 });
            }
            write_usize(club.addr() + field(state), to);
        }
    }
}

/// The exchanges of a ladder that are made within the year (`turnover.same_year`), each from a level to one beside it.
unsafe fn same_year(play: &Play, levels: &[Level]) -> Vec<(u32, u32)> {
    within_the_year(play.value("turnover"), levels.len(), |league| {
        let row = central::row_of_ref(league)?;
        levels.iter().position(|l| l.places.iter().any(|p| p.division == row))
    }).into_iter().map(|x| (x.0 as u32, x.1 as u32)).collect::<Vec<_>>()
}

/// Whether every league of the ladder is over: the game follows the link below each league, which has one of the
/// parallel ones alone.
pub(crate) unsafe fn ready(top: League) -> bool {
    let Some(play) = Play::at(top.addr()) else { return true };
    ladder(top.competition().addr(), &play).iter().flat_map(|l| &l.held).all(|league| finished(*league))
}

/// Whether a league is over, with all of its stages.
unsafe fn finished(league: u32) -> bool {
    let complete: unsafe extern "thiscall" fn(u32, u32, u32) -> u8 = core::mem::transmute((read_usize(read_usize(league) + comp_vtable::CHECK_COMPLETE)) as usize);
    complete(league, 1, 1) != 0
}

/// The groups of a level: each parallel table of a league, or the last tables of one whose season ends in several.
unsafe fn groups_of(level: &Level) -> Vec<(League, Vec<League>)> {
    let mut out: Vec<(League, Vec<League>)> = Vec::new();
    for (_, league) in level.held.iter().enumerate().filter(|(k, l)| !level.held[..*k].contains(l)) {
        let league = League(*league);
        match settled(league) {
            last if last.is_empty() => out.extend(tables(league).into_iter().map(|t| (league, vec![t]))),
            last => out.push((league, last)),
        }
    }
    out
}

/// Each group of a league that keeps its size (`rules.keeps_size`), once its level and the one above are over: as many go down from it as
/// the file says, one more for each club that comes to it from above and one fewer for each that goes up from it. A club comes to the group
/// of the club nearest to its ground, of this league or of one beside it.
pub(crate) unsafe fn keep_sizes(league: League, play: &Play) {
    let record = league.competition().addr();
    let (_, levels) = ladder_of(record, play);
    let Some(k) = levels.iter().position(|l| l.has(record)).filter(|k| *k > 0) else { return };
    let (above, own) = (&levels[k - 1], &levels[k]);
    if above.held.is_empty() || !above.held.iter().chain(&own.held).all(|l| finished(*l)) {
        return;
    }
    let groups = groups_of(own);
    let status = |row: u32| read_u8(row + league_table_row::STATUS);
    let coming = tables_of(above).into_iter().flat_map(|t| central_stages::rows(t)).filter(|r| status(*r) == 3).map(|r| Club(read_usize(r))).filter(|c| plays_at(*c, &above.places));
    let mut come: Vec<Vec<u32>> = vec![Vec::new(); groups.len()];
    for club in coming {
        let far = |rows: Vec<u32>| rows.into_iter().filter_map(|r| Some(km(ground(club)?, ground(Club(read_usize(r)))?))).fold(f64::INFINITY, f64::min);
        let nearest = groups.iter().map(|(_, tables)| tables.iter().map(|t| far(central_stages::rows(*t))).fold(f64::INFINITY, f64::min)).enumerate().min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((group, _)) = nearest {
            come[group].push(club.addr());
        }
    }
    for ((_, tables), come) in groups.iter().zip(&come).filter(|((of, _), _)| of.addr() == league.addr()) {
        let rows: Vec<(League, u32)> = tables.iter().flat_map(|t| central_stages::rows(*t).into_iter().map(move |r| (*t, r))).collect();
        let count = |of: &[u8]| rows.iter().filter(|(_, r)| of.contains(&status(*r))).count();
        let said: i64 = tables.iter().map(|t| play.band_of(play.stage(t.stage_index() as u8 as i8 as u32).as_ref(), "relegated")).sum();
        let (up, out) = (count(&[0, 5]), count(&[3]));
        let more: Vec<(League, u32)> = rows.iter().rev().filter(|(_, r)| !matches!(status(*r), 0 | 3 | 5)).take(still_to_go_down(said.max(0) as u32 as usize, come.len(), up, out)).copied().collect();
        for (table, row) in &more {
            let announce: unsafe extern "thiscall" fn(u32, u32, u32, u32, u32, u32) -> u32 = core::mem::transmute((read_usize(read_usize(table.addr()) + comp_vtable::ANNOUNCE_TEAM_STATUS)) as usize);
            write_u8(row + league_table_row::STATUS, table_status::RELEGATED);
            announce(table.addr(), read_usize(*row), table_status::RELEGATED as u32, table.stage_index() as u32, 0, 0);
            table.set_relegated_count(table.relegated_count() + 1);
        }
        if !more.is_empty() {
            let clubs: Vec<u32> = more.iter().map(|(_, r)| read_usize(*r)).collect();
            play.log(&format!("{} go down from the group of {}, where {} went up and {} came from above ({}): {} too", out + more.len(), central_mend::names(&[rows.first().map_or(0, |(_, r)| read_usize(*r))]),
                up, come.len(), central_mend::names(come), central_mend::names(&clubs)));
        }
    }
}

/// Moves the clubs of the ladder, before any of its tables is built again for the season `next`.
pub(crate) unsafe fn move_clubs(top: League, play: &Play, levels: &[Level], next: i32) {
    let turnover = play.value("turnover");
    let (state, early) = (play.by_state(), same_year(play, levels));
    let had: Vec<(u32, Vec<Club>)> = levels.iter().flat_map(|l| &l.places).map(|p| (club_comp_record(p.division as u32), core::slice::from_ref(p)))
        .filter(|(record, _)| status_of(*record, "relegated", next).is_some()).map(|(record, place)| (record, clubs().filter(|c| plays_at(*c, place)).collect())).collect();
    // one answer for the whole ladder, or one for each exchange from the top
    let pairs = |k: u32| {
        let said = turnover.get("pairs");
        said.arr().get((k - 1) as usize).or(said.arr().last()).unwrap_or(said).bool() != Some(false)
    };
    levels.iter().flat_map(|l| &l.held).for_each(|league| central_mend::last_table(League(*league)));
    for (league, play) in levels.iter().flat_map(|l| &l.held).filter_map(|l| Some((League(*l), Play::at(*l).filter(Play::keeps_size)?))) {
        keep_sizes(league, &play); // (of a season played to its end at the last moment)
    }
    finalize_league_table(top);
    for (k, below) in levels.iter().enumerate().skip(1) {
        for league in &below.held {
            write_final_positions(League(*league));
        }
        mark_cups(below, &tables_of(&levels[k - 1]));
    }
    // the first tables of a season whose places are given by the tables after them have no word: the winner of a tournament may still lose the final
    for (league, play) in levels.iter().skip(1).flat_map(|l| &l.held).filter_map(|l| Some((League(*l), Play::at(*l)?))) {
        let goes_up = (0..play.stage_count()).filter_map(|k| play.stage(k)).any(|s| s.value("decides").str() == Some("title") && s.goes_up() > 0);
        if !goes_up && !settled(league).is_empty() {
            for row in tables(league).into_iter().flat_map(|t| (0..t.club_count().max(0) as u32).map(move |k| t.table() + k * league_table_row::SIZE)).filter(|r| matches!(read_u8(r + league_table_row::STATUS), 0 | 5)) {
                write_u8(row + league_table_row::STATUS, table_status::UNDECIDED);
            }
        }
    }
    if !state {
        central_b_teams::mend_marks(levels);
    }
    for (k, below) in levels.iter().enumerate().skip(1) {
        let above = &levels[k - 1];
        let (upper, lower) = (tables_of(above), tables_of(below));
        // the clubs that went when their league ended (`begin_after_another`) are followed by the ones a play-off sent after it, and
        // then the others go the other way: a club that came back the same year has the last word of its two tables
        let early = [((k - 1, k), false), ((k, k - 1), true)].into_iter().find(|(pair, _)| early.contains(&(pair.0 as u32, pair.1 as u32)) && !below.held.is_empty());
        if let Some((_, up)) = early {
            for up in [up, !up] {
                let (from, to) = if up { (below, above) } else { (above, below) };
                move_one_way(top, from, to, up, state);
            }
            continue;
        }
        for table in lower.iter().filter(|t| central_guard::broken("stuck", central::id_of(t.competition().addr()).unwrap_or_default()).is_some()) {
            for row in (0..table.club_count() as i32).map(|k| exe::league_get_table_row(*table, k)).filter(|r| matches!(read_u8(r + league_table_row::STATUS), 0 | 5)) {
                write_u8(row + league_table_row::STATUS, table_status::UNDECIDED);
            }
        }
        // (the ones spared are still owed: with a club that comes up by the final tables, the last of them goes for it, as before)
        let mut spared: Vec<u32> = Vec::new();
        if !state && !below.held.is_empty() && pairs(k as u32) {
            spared = spare_the_best(&upper, &lower);
            if !spared.is_empty() {
                play.log(&format!("fewer clubs come up than go down: {} stay", central_mend::names(&spared)));
            }
        }
        let mut refused = 0;
        for lower in lower.iter().filter(|_| !state) { // (the game's exchange is of the national divisions)
            for (n, upper) in upper.iter().enumerate() {
                let (stay, none_left) = refused_for_ground(&turnover, *upper, *lower);
                refused += stay;
                if none_left {
                    continue;
                }
                // the clubs of the lower league that stay have their clauses once
                exe::league_promote_and_relegate(top, *upper, *lower, (n == 0) as u32, pairs(k as u32) as u32, -1, -1);
            }
        }
        if below.held.is_empty() && !above.held.is_empty() {
            feed(top, play, levels, k as u32, next);
        } else if state || pairs(k as u32) {
            exchange_again(top, play, above, below, refused, &spared);
        }
        to_their_areas(above, below);
    }
    enter_last(top, play, levels);
    exchange_states(top, play);
    // from here on, by what the file says of the season that begins: another number of groups, another ladder
    let coming = Play::of(top.competition().addr(), next);
    let coming = coming.as_ref().unwrap_or(play);
    let (turnover, after) = (coming.value("turnover"), ladder(top.competition().addr(), coming));
    let early = same_year(coming, &after);
    central_clubs::move_to_lists(top, &after, next);
    join(Some(top), &after, next);
    // the ones this career plays and, with the player's files, the ones it does not: a cup of the game's own code still
    // takes all of their clubs (the Serie C Cup, 90); a level some clubs come to later in the year waits for them
    let waits = |row: u32| after.iter().position(|l| l.has(club_comp_record(row as u32))).is_some_and(|k| early.iter().any(|(_, to)| *to == (k as u32)));
    let asks = |row: u32| ((object_of(row) != 0 || central::any()) && !waits(row)).then_some(next);
    settle(Some(top), &after, asks, |_| 0);
    keep_second_teams_below(Some(top), &after, asks); // (in a state too: Betim B came up to where Betim had just gone down to)
    choose(Some(top), &after, next);
    for group in turnover.get("regroup").arr() {
        // {"if": "held"}: only divisions this career plays (the game splits the Serie C2 again only when it is loaded)
        if group.get("if").str() != Some("held") || places(group.get("divisions"), 0, &[], state).iter().any(|p| object_of(p.division) != 0) {
            regroup(coming, group, true);
        }
    }
    let lowest = levels.iter().rev().find(|l| !l.held.is_empty());
    for cap in turnover.get("caps").arr() {
        let league = central::row_of_ref(cap.get("league")).map_or(0, |row| object_of(row));
        let args: Vec<i64> = cap.get("args").arr().iter().filter_map(Json::int).collect();
        // {"if": "lowest"}: only the leagues of the last level this career plays
        if league != 0 && args.len() == 4 && (cap.get("if").is_null() || lowest.is_some_and(|l| l.held.contains(&league))) {
            exe::league_limit_club_division_tier(league, args[0] as u32, args[1] as u32, args[2] as i32, args[3] as u32);
        }
    }
    give_status(coming, &after, &had, next);
}

/// The status a league's file gives (`club_status`, `stays` or `relegated`) in the season `year`.
unsafe fn status_of(record: u32, member: &str, year: i32) -> Option<u8> {
    let said = Play::of(record, year)?;
    match said.value("club_status").get(member).str()? {
        "professional" => Some(professional_status::PROFESSIONAL),
        "semi_professional" => Some(professional_status::SEMI_PROFESSIONAL),
        "amateur" => Some(professional_status::AMATEUR),
        _ => None,
    }
}

/// What the clubs are in the season that comes, by the division they are in now (`club_status.stays`), or by the one they went down
/// from (`relegated`; `had`: the clubs each of these had), when the one they went to does not say it.
unsafe fn give_status(play: &Play, levels: &[Level], had: &[(u32, Vec<Club>)], next: i32) {
    let level = |record: u32| levels.iter().position(|l| l.has(record));
    let field = field(play.by_state());
    let division = |c: &Club| read_usize(c.addr() + field);
    let mut changed: Vec<(Club, u8)> = Vec::new();
    for (record, were) in had {
        let Some(status) = status_of(*record, "relegated", next) else { continue };
        for club in were.iter().filter(|c| division(c) != *record && level(division(c)).is_none_or(|to| Some(to) > level(*record))) {
            changed.push((*club, status));
        }
    }
    for record in levels.iter().flat_map(|l| &l.places).map(|p| club_comp_record(p.division as u32)) {
        if let Some(status) = status_of(record, "stays", next) {
            changed.extend(clubs().filter(|c| division(c) == record).map(|c| (c, status))); // after the ones above, so it is what holds
        }
    }
    // a first division of professionals that says nothing of it makes the ones that come up professional too (a cap of the file, or
    // another word of it, holds instead)
    let caps = play.value("turnover.caps").arr();
    for record in levels.first().filter(|_| !play.by_state()).into_iter().flat_map(|l| &l.places).filter(|p| played(p) && !caps.iter().any(|cap| central::row_of_ref(cap.get("league")) == Some(p.division))).map(|p| club_comp_record(p.division as u32)) {
        let of: Vec<Club> = clubs().filter(|c| division(c) == record).collect();
        let paid = of.iter().filter(|c| c.professional_status() == professional_status::PROFESSIONAL).count();
        if status_of(record, "stays", next).is_none() && 4 * paid >= 3 * of.len() {
            changed.extend(of.into_iter().filter(|c| c.professional_status() != professional_status::PROFESSIONAL).map(|c| (c, professional_status::PROFESSIONAL)));
        }
    }
    let now: Vec<(Club, u8)> = changed.iter().filter(|(c, _)| !c.is_null()).map(|(c, _)| (*c, c.professional_status())).collect();
    changed.iter().for_each(|(club, status)| club.set_professional_status(*status));
    let turned = |status: u8| {
        let mut to: Vec<u32> = now.iter().filter(|(c, was)| *was != status && c.professional_status() == status).map(|(c, _)| c.addr()).collect();
        to.sort_unstable();
        to.dedup();
        to
    };
    for (status, what) in [(professional_status::PROFESSIONAL, "professional"), (professional_status::SEMI_PROFESSIONAL, "semi-professional"), (professional_status::AMATEUR, "amateur")] {
        let to = turned(status);
        if !to.is_empty() {
            play.log(&format!("club_status: {} clubs are now {}: {}", to.len(), what, central_mend::names(&to[..to.len().min(6)])));
        }
    }
}

/// The last season's division and place of the clubs of a league. A class with a routine of its own for it (the hub's
/// too) counts its groups; the others are asked table by table.
unsafe fn write_final_positions(league: League) {
    let own = read_usize(read_usize(league.addr()) + league_vtable::RECORD_FINAL_POSITIONS) != read_usize(LEAGUE_VTABLE as u32 + league_vtable::RECORD_FINAL_POSITIONS);
    finalize_league_table(league);
    if !own {
        for table in tables(league).into_iter().skip(1).chain(settled(league)) {
            finalize_league_table(table);
        }
    }
}

/// When fewer clubs come up than go down, the best placed of the ones that would go stay, and not the last of the table, whom the game's exchange,
/// from the top of it, would leave for the end.
unsafe fn spare_the_best(upper: &[League], lower: &[League]) -> Vec<u32> {
    let marked = |tables: &[League], of: &[u8]| {
        let mut rows: Vec<(i32, u32)> = tables.iter().flat_map(|t| (0..t.club_count() as i32).map(move |k| (k, exe::league_get_table_row(*t, k)))).filter(|(_, r)| of.contains(&read_u8(r + league_table_row::STATUS))).collect();
        rows.sort_by_key(|r| r.0);
        rows
    };
    // (a club has a row in each table of its season: it is one club, by the best of its places)
    let clubs = |rows: &[(i32, u32)]| {
        let mut clubs: Vec<u32> = Vec::new();
        rows.iter().map(|r| read_usize(r.1)).for_each(|c| if !clubs.contains(&c) { clubs.push(c) });
        clubs
    };
    let (down, up) = (marked(upper, &[3]), clubs(&marked(lower, &[0, 5])).len());
    let going = clubs(&down);
    let spared: Vec<u32> = going.iter().take(going.len().saturating_sub(up)).copied().collect();
    for (_, row) in down.iter().filter(|r| spared.contains(&read_usize(r.1))) {
        write_u8(row + league_table_row::STATUS, 0xfe);
    }
    spared
}

/// Whether a club may not go up to `league` for its ground: `turnover.ground` names the leagues that ask for one
/// (`constructor.ground_capacity`, `ground_seated`), and the club did not have its own made to their measure.
unsafe fn no_ground(turnover: &Json, league: League, club: u32) -> bool {
    let row = read_u32(league.competition().addr());
    let list = turnover.get("ground");
    if !core::iter::once(list).chain(list.arr()).any(|l| central::row_of_ref(l) == Some(row)) {
        return false;
    }
    let finance = exe::financetable_get_club_finance(read_usize(G_FINANCE_TABLE), club);
    exe::finance_upgrade_stadium_for_league(finance, league.required_seats() as i16 as i32, league.required_capacity() as i16 as i32, row as u32, 1) == 0
}

/// The club that would come up from `from` has no ground for `league`: the best placed of the relegated ones stays, and
/// the managers of both hear of it.
unsafe fn reprieve(league: League, best: i32, from: u32, club: u32) {
    write_u8(exe::league_get_table_row(league, best) + league_table_row::STATUS, 0xfe);
    exe::comp_send_promotion_relegation_override_news(league, from, club, 0u32, 2);
}

/// How many clubs two levels still have to exchange, when the marks of their tables sent fewer up than go down: a
/// play-off nobody decided, a table without its marks. The ones the final tables put first go up and the last ones down. In
/// a state, whose divisions the game does not exchange, it is the whole of the exchange, the ones with a mark first.
unsafe fn exchange_again(top: League, play: &Play, above: &Level, below: &Level, refused: u32, spared: &[u32]) {
    let state = play.by_state();
    // the tables whose places are the season's and a row for each club of the level: parallel tables place by place, the
    // ones a season ends in one after the other (a club of theirs has a row in the first table too)
    let rows_of = |level: &Level| {
        let lists: Vec<Vec<League>> = groups_of(level).into_iter().map(|(_, tables)| tables).collect();
        let rows: Vec<Vec<(League, u32)>> = lists.iter().map(|l| l.iter().flat_map(|t| (0..t.club_count() as i32).map(move |k| (*t, exe::league_get_table_row(*t, k)))).collect()).collect();
        let most = rows.iter().map(Vec::len).max().unwrap_or(0);
        (lists.concat(), (0..most).flat_map(|k| rows.iter().filter_map(move |r| r.get(k).copied())).collect::<Vec<_>>())
    };
    let ((upper, down), (lower, up)) = (rows_of(above), rows_of(below));
    if down.is_empty() || up.is_empty() {
        return; // one of them has no clubs: `settle` gives them
    }
    let (club, status) = (|r: &(League, u32)| Club(read_usize(r.1)), |r: &(League, u32)| read_u8(r.1 + league_table_row::STATUS));
    let gone_up = up.iter().filter(|r| plays_at(club(r), &above.places)).count();
    let marked = down.iter().filter(|r| plays_at(club(r), &below.places) || status(r) == 3).count();
    let relegated: u32 = upper.iter().map(|t| t.relegated_count() as u32).sum();
    let of_held = |count: unsafe fn(League) -> u32| below.held.iter().map(|l| count(League(*l))).sum::<u32>();
    let by_tables = lower.iter().map(|t| t.promoted_count() as u32).sum::<u32>();
    let room = by_tables.max(of_held(central_stages::promised)) + of_held(central_stages::won_promotions);
    let promoted = up.iter().filter(|r| state && matches!(status(r), 0 | 5)).count();
    // (the ones `spare_the_best` kept count as marked: where the level below sends one more by its final tables, the exchange is whole)
    let owed = marked + spared.len();
    let more = still_to_move(owed, relegated as usize, room.max(promoted as u32) as usize, gone_up, refused as usize);
    if more == 0 {
        return;
    }
    let turnover = play.value("turnover");
    // Who goes down for each one that still comes up, a club once: the ones with the mark that have not gone, the last first; then the
    // ones `spare_the_best` kept, themselves and nobody else, the worst placed first (the last rows of parallel tables are not them:
    // in Romania's second division two clubs of the middle of a group went down for two of the relegated); then, of a table
    // without its marks, its last ones. Nobody goes for a place more than the ones the tables send down.
    let kept = |r: &&(League, u32)| spared.contains(&club(r).addr());
    let lacking = (relegated as usize).saturating_sub(marked + spared.len());
    let with_the_mark = down.iter().rev().filter(|r| status(r) == 3);
    let of_the_kept = spared.iter().rev().filter_map(|c| down.iter().find(|r| club(r).addr() == *c));
    let last_ones = down.iter().rev().filter(|r| status(r) != 3 && !kept(r)).filter(|r| plays_at(club(r), &above.places)).take(lacking);
    let mut out: Vec<(League, u32)> = Vec::new();
    for row in with_the_mark.chain(of_the_kept).chain(last_ones).filter(|r| plays_at(club(r), &above.places)) {
        if !out.iter().any(|o| read_usize(o.1) == read_usize(row.1)) {
            out.push(*row);
        }
    }
    let first = up.iter().filter(|r| matches!(status(r), 0 | 5)).chain(up.iter().filter(|r| !matches!(status(r), 0 | 3 | 5 | 0xfc)));
    let (mut came, mut went) = (Vec::new(), Vec::new());
    for row in first {
        let c = club(row);
        let Some((league, relegated)) = out.first().copied().filter(|_| came.len() < more) else { break };
        let record = league.competition().addr();
        if !plays_at(c, &below.places) || !state && kept_down(c, record, play.season.year) || no_ground(turnover, league, c.addr()) {
            continue;
        }
        let relegated = Club(read_usize(relegated));
        send(top, c, record, true, 0, state);
        send(top, relegated, row.0.competition().addr(), false, 0, state);
        came.push(c.addr());
        went.push(relegated.addr());
        out.remove(0);
    }
    if came.is_empty() {
        return play.log(&format!("{} clubs go down and {} came up: nobody else may", marked.max(relegated as usize), gone_up));
    }
    let title = central_mend::title(above.held.first().and_then(|l| Play::at(*l)).as_ref().unwrap_or(play));
    if state {
        return play.log(&format!("{} up, {} down", central_mend::names(&came), central_mend::names(&went)));
    }
    central_mend::tell(play, format!("{}: the turnover sent {} clubs up and {} go down; by the final tables {} went up and {} down", title, gone_up, marked.max(relegated as usize), central_mend::names(&came), central_mend::names(&went)),
        format!("{}: a virada subiu {} clubes e {} caem; pelas tabelas finais subiram {} e caíram {}", title, gone_up, marked.max(relegated as usize), central_mend::names(&came), central_mend::names(&went)));
}

/// Before two leagues exchange clubs: the ones that go up without the ground stay, and as many of the relegated: how many,
/// and whether none is left to go up for that.
unsafe fn refused_for_ground(turnover: &Json, upper: League, lower: League) -> (u32, bool) {
    let rows = |league: League| (0..league.club_count() as i32).map(move |k| exe::league_get_table_row(league, k));
    let up: Vec<u32> = rows(lower).filter(|row| matches!(read_u8(*row + league_table_row::STATUS), 0 | 5)).collect();
    let (mut left, mut stay) = (up.len(), Vec::new());
    for row in up {
        if no_ground(turnover, upper, read_usize(row)) {
            left -= 1;
            stay.push(row);
        }
    }
    for row in &stay {
        if let Some(best) = (0..upper.club_count() as i32).find(|k| read_u8(exe::league_get_table_row(upper, *k) + league_table_row::STATUS) == 3) {
            reprieve(upper, best, lower.competition().addr(), read_usize(*row));
        }
        write_u8(*row + league_table_row::STATUS, 0xff);
    }
    (stay.len() as u32, !stay.is_empty() && left == 0)
}

/// The divisions nobody plays (level `k`) send up their best clubs for the relegated ones of the level above: as many
/// (`turnover.feeder.count`: so many), drawn among the three times as many best by reputation (`feeder.picks`: of so
/// many). Each relegated club takes the place that a promoted one left (`feeder.to`: that one, or the one of this level
/// in a list; `feeder.to_each`: one after the other, from the last of the table), so no division changes size. With areas
/// (`turnover.areas`) each division takes from its own as many as it lacks for the season `next`.
unsafe fn feed(top: League, play: &Play, levels: &[Level], k: u32, next: i32) {
    let (feeder, above, state) = (play.value("turnover.feeder"), &levels[(k - 1) as usize], play.by_state());
    let nation = read_usize(top.competition().addr() + competition::NATION);
    // (a country whose file says what second teams may do has the same rule for the ones nobody plays with)
    let b_teams = feeder.get("b_teams").str().or_else(|| if !state && central_b_teams::ruled(nation) { Some("below_first_team") } else { None });
    let bars = |p: &Place| Play::of(club_comp_record(p.division as u32), play.season.year).is_some_and(|p| p.value("table.b_teams").str() == Some("barred"));
    let never = b_teams == Some("never") || levels[k as usize].places.iter().any(bars);
    let may_come = |c: &Club| {
        let first = central_b_teams::first_team(*c);
        if first.is_null() {
            return !(never && central_b_teams::is_second(*c)); // (one known by its name alone has no first team to look for)
        }
        // a second team: never up ("never", and out of a division that bars them), or never to where its first team is or
        // above ("below_first_team")
        !never && (b_teams.is_none() || levels[..(k - 1) as usize].iter().any(|l| plays_at(first, &l.places)))
    };
    let of_the_country = || clubs().filter(|c| c.nation().addr() == nation).filter(|c| may_come(c));
    let mut pool: Vec<u32> = of_the_country().filter(|c| plays_at(*c, &levels[k as usize].places)).map(|c| c.addr()).collect();
    // a level the database keeps no club in (Scotland's): the clubs of the country in no division the hub knows, and the ones
    // that go down join them
    let (empty, lower) = (pool.is_empty() && !state, club_comp_record(read_u32(KEY_CLUB_COMP_A_LOWER_DIVISION) as u32));
    let away = if empty { outside(nation) } else { 0 };
    if empty {
        let loose = |division: u32| division == 0 || division == lower || central::id_of(division).is_none();
        pool = of_the_country().filter(|c| loose(c.division().addr()) && !levels.iter().any(|l| plays_at(*c, &l.places))).map(|c| c.addr()).collect();
    }
    let tables = tables_of(above);
    let rows = tables.iter().map(|t| t.club_count() as i32).max().unwrap_or(0);
    let mut down: Vec<(League, i32, Club)> = Vec::new(); // each relegated club, its league and its row there
    for i in 0..rows {
        for table in tables.iter().filter(|t| i < t.club_count() as i32) {
            let row = exe::league_get_table_row(*table, i);
            if read_u8(row + league_table_row::STATUS) == 3 {
                down.push((*table, i, Club(read_usize(row))));
            }
        }
    }
    let areas = above.places.iter().any(|p| p.area.is_some());
    // a division with fewer places in the season that comes: that many of its relegated go with nobody for them, or `settle` would send
    // away the last ones of those that had stayed up
    let over: u32 = above.places.iter().filter(|p| !areas && played(p)).filter_map(|p| {
        let coming = Play::of(club_comp_record(p.division as u32), next).filter(|c| sized(p, levels, c))?;
        Some((clubs().filter(|c| plays_at(*c, core::slice::from_ref(p))).count() as u32).saturating_sub(coming.wants()))
    }).sum();
    if over > 0 {
        play.log(&format!("{} clubs go down, {} fewer places in {}", down.len(), over, next));
    }
    let said = feeder.get("count").int().map_or(u32::MAX, |n| n.max(0) as u32);
    let (spared, count) = fed(down.len() as u32, over, said.min(pool.len() as u32));
    let count = count as usize;
    if spared > 0 {
        play.log(&format!("{} clubs go down, {} come up from the divisions below", down.len(), count));
        down.drain(..spared as usize);
    }
    if count == 0 && over == 0 && !areas {
        return;
    }
    let picks = feeder.get("picks").int().map_or(count, |n| (n.max(1) as u32 as usize)).min(pool.len());
    if pool.is_empty() {
        // (with areas the relegated go down all the same: `settle` finds who comes)
    } else if feeder.get("weighted").bool() == Some(true) {
        let rows: Vec<u32> = pool.iter().map(|c| read_u32(*c) as u32).collect();
        pool = weighted(&rows.iter().map(|x| *x as usize).collect::<Vec<_>>(), rows.len(), &super::central_world::Career).into_iter().map(|row| club_at(row as i32).addr()).collect();
    } else {
        exe::comp_util_sort_and_shuffle_top_clubs(pool.as_mut_ptr() as u32, pool.len() as u32, picks as u32);
    }
    let one_each = feeder.get("one_each");
    if one_each.bool() == Some(true) || !one_each.arr().is_empty() {
        // one of each division, or of each group of divisions that count as one, in their order, then the others
        let groups: Vec<Vec<Place>> = one_each.arr().iter().map(|g| places(g, 0, &[], state)).collect();
        let mut seen: Vec<u32> = Vec::new();
        let (mut first, others): (Vec<u32>, Vec<u32>) = pool.iter().partition(|c| {
            let club = Club(**c);
            let of = groups.iter().position(|g| plays_at(club, g)).unwrap_or(read_usize(club.addr() + field(state)) as usize);
            !seen.contains(&(of as u32)) && { seen.push(of as u32); true }
        });
        first.extend(others);
        pool = first;
    }
    // the ones that won their place in a play-off first, whatever division they come from
    let mut first: Vec<u32> = above.held.iter().flat_map(|league| winners_from_below(League(*league))).filter(|c| Club(*c).nation().addr() == nation && may_come(&Club(*c))).collect();
    first.extend(pool.iter().copied().filter(|c| !first.contains(c)).collect::<Vec<u32>>());
    pool = first;
    if areas {
        for (league, _, club) in &down {
            send(top, *club, levels[k as usize].places.first().filter(|_| !empty).map_or(away, |p| club_comp_record(p.division as u32)), false, 0, state);
            play.log(&format!("{} goes down from {}", central_mend::names(&[club.addr()]), central_mend::name_of(league.competition().addr())));
        }
        for place in &above.places {
            let record = club_comp_record(place.division as u32);
            let lacks = Play::of(record, next).map_or(0, |p| p.wants().saturating_sub(clubs().filter(|c| plays_at(*c, core::slice::from_ref(place))).count() as u32));
            let up: Vec<u32> = pool.iter().copied().filter(|c| of_the_area(Club(*c), place.division, &above.places)).take(lacks as usize).collect();
            up.iter().for_each(|c| send(top, Club(*c), record, true, 1, state));
            pool.retain(|c| !up.contains(c));
        }
        return;
    }
    pool.truncate(count);
    let mut n = 0;
    while n < pool.len() {
        let league = down[n].0;
        if no_ground(&play.value("turnover"), league, pool[n]) {
            let best = down.iter().position(|d| d.0.addr() == league.addr()).unwrap_or(n);
            down.swap(best, n);
            reprieve(league, down.remove(n).1, read_usize(pool[n] + field(state)), pool.remove(n));
        } else {
            n += 1;
        }
    }
    let to = places(feeder.get("to"), 0, &[], state).into_iter().find(|to| levels[k as usize].places.iter().any(|p| p.division == to.division));
    let to_each = places(feeder.get("to_each"), 0, &[], state);
    if !to_each.is_empty() {
        down.reverse(); // the last of the table first
    }
    let left: Vec<Option<Place>> = (0..down.len()).map(|i| {
        let own = || pool.get(i).and_then(|c| levels[k as usize].places.iter().find(|p| plays_at(Club(*c), core::slice::from_ref(p)))).copied();
        to_each.get(i).copied().or(to).or_else(own).or(levels[k as usize].places.first().copied())
    }).collect();
    for (club, (league, _, _)) in pool.iter().zip(&down) {
        send(top, Club(*club), league.competition().addr(), true, 1, state);
    }
    for ((league, _, club), place) in down.iter().zip(&left) {
        let place = place.filter(|_| !empty); // (a level nobody is in may have no division either)
        send(top, *club, place.map_or(away, |p| club_comp_record(p.division as u32)), false, 0, state);
        let in_sections = play.value("turnover.regroup").arr().iter().any(|g| central::row_of_ref(g.get("of")) == row_at(league.competition().addr()));
        if let Some(place) = place.filter(|p| !state && (p.section.is_some() || in_sections)) {
            write_usize(club.addr() + club::RESERVE_DIVISION, place.section.map_or(0, |row| club_comp_record(row as u32)));
        }
    }
}

/// The entry of the last league (`turnover.serie_c_entry`, the Brazilian Série C's): so many of the country's clubs of no
/// league, drawn among the best by reputation, come in, and the ones its tables send away leave; with fewer than so many
/// outside, nobody moves. ponytail: as the original's own list, the first 160 clubs of the database.
/// Original: `bra_nat_first_refresh_third_division_clubs` (0x42b520), for the third division and sixteen clubs.
unsafe fn enter_last(top: League, play: &Play, levels: &[Level]) {
    let entry = play.value("turnover.serie_c_entry");
    let Some(count) = entry.get("clubs").int().filter(|n| *n > 0).map(|n| n as u32) else { return };
    let Some(league) = levels.last().and_then(|l| l.held.first()).map(|l| League(*l)) else { return };
    let (nation, record) = (read_usize(top.competition().addr() + competition::NATION), league.competition().addr());
    let (away, lower) = (outside(nation), club_comp_record(read_u32(KEY_CLUB_COMP_A_LOWER_DIVISION) as u32));
    let mut pool: Vec<u32> = clubs().filter(|c| c.nation().addr() == nation && (c.division().is_null() || c.division().addr() == lower)).map(|c| c.addr()).take(160).collect();
    if pool.len() < (count as usize) {
        return play.log(&format!("{} clubs outside the leagues, {} come in each season: nobody moves", pool.len(), count));
    }
    let best = entry.get("shuffle_best").int().map_or(count, |n| (n.max(0) as u32 / 3).max(1)); // the draw is among three times as many; with 0 the game sorts nothing
    exe::comp_util_sort_and_shuffle_top_clubs(pool.as_mut_ptr() as u32, pool.len() as u32, best.min(pool.len() as u32) as u32);
    for club in &pool[..count as usize] {
        write_usize(club + club::DIVISION, record);
        if read_usize(club + club::RESERVE_DIVISION) != 0 && read_usize(club + club::MANAGER) == 0 {
            exe::manager_manager_add_job_vacancy(read_usize(G_MANAGER_MANAGER), *club, 0u32);
        }
    }
    for table in tables(league) {
        for row in (0..table.club_count() as i32).map(|k| exe::league_get_table_row(table, k)) {
            if read_u8(row + league_table_row::STATUS) == 3 {
                let club = read_usize(row);
                write_usize(club + club::DIVISION, away);
                bra_nat_first_club_left_division(club, table.competition().addr());
            }
        }
    }
}

/// The clubs that go up to the Brazilian state leagues and down from them (`turnover.state_exchange`), by the game's own
/// routine, whoever plays the national leagues. ponytail: its numbers are its own; a file with others is told.
unsafe fn exchange_states(top: League, play: &Play) {
    let exchange = play.value("turnover.state_exchange");
    if exchange.is_null() {
        return;
    }
    if read_u32(read_usize(top.competition().addr() + competition::NATION)) != read_u32(KEY_NATION_BRAZIL) {
        return play.log("turnover.state_exchange: only Brazil has state leagues");
    }
    let number = |m: &str, game: i64| exchange.get(m).int().is_none_or(|n| n == game);
    if !number("candidates", 200) || !number("shuffle_best", 75) || exchange.get("order").str().is_some_and(|by| by != "reputation") {
        play.log("turnover.state_exchange: the game looks at 200 clubs and draws among the 75 best by reputation");
    }
    // the game's cup has its clubs from this turnover too (the hub's asks its file): the book has room for 59 of the Série A's
    let series = comp_by_global(KEY_CLUB_COMP_BRAZILIAN_NATIONAL_FIRST_DIVISION);
    if series != 0 && League(series).club_count() <= 60 {
        bra_nat_first_fill_brazilian_cup_entrants(top.addr());
    }
    bra_nat_first_exchange_state_league_clubs();
}

/// Brazil's state leagues turn over inside the turnover of the national league (`turnover.state_exchange`), after the
/// divisions below it, whoever plays them; one still being played waits for its own day.
pub(crate) unsafe fn restart_states(play: &Play) {
    if play.value("turnover.state_exchange").is_null() {
        return;
    }
    // (one that leads a ladder of its own turns the others over with it)
    for key in &BRAZIL_TURNOVER_COMPS[2..] {
        let comp = comp_by_global(*key);
        if comp == 0 {
            continue;
        }
        let over: unsafe extern "thiscall" fn(u32) -> u8 = core::mem::transmute((read_usize(read_usize(comp) + season_pass::VT_ALL_STAGES_COMPLETE)) as usize);
        if over(comp) != 0 {
            bra_nat_first_call_virtual_no_args(comp, comp_vtable::START_NEW_SEASON);
        }
    }
}

/// Parallel divisions made again: their clubs in the order of the map (`by`: "latitude", the southernmost first, or
/// "longitude", the westernmost first) and as many in each, or `size` in each until the clubs end (the last one takes what
/// is left over). When the clubs are fewer than the divisions ask for, each keeps the number it has: what is lacking stays in the
/// division that lacks it. With `of`, the sections of that division, which are not competitions of their own. A human manager whose
/// club changes division is told (`news`: not before a career starts).
unsafe fn regroup(play: &Play, group: &Json, news: bool) {
    if group.get("as_the_game").bool() == Some(true) && regroup_as_the_game(group.get("of").str()) {
        return;
    }
    let compare = match group.get("by").str() {
        Some("latitude") => CLUB_LATITUDE_COMPARE,
        Some("longitude") => CLUB_LONGITUDE_COMPARE,
        other => return play.log(&format!("clubs are not grouped by {:?}", other)),
    };
    let state = play.by_state();
    let divisions: Vec<Place> = places(group.get("divisions"), 0, &[], state).into_iter().filter(|p| on(p)).collect();
    let of = places(group.get("of"), 0, &[], false);
    if of.is_empty() && divisions.len() < 2 {
        return; // (the one beside it is off)
    }
    let mut list: Vec<u32> = clubs().filter(|c| plays_at(*c, if of.is_empty() { &divisions } else { &of })).map(|c| c.addr()).collect();
    if divisions.is_empty() || list.is_empty() {
        return;
    }
    exe::crt_qsort(list.as_mut_ptr() as u32, list.len() as u32, 4, compare);
    let each = group.get("size").int().map_or(list.len().div_ceil(divisions.len()), |n| (n.max(1) as u32 as usize));
    let asked = divisions.iter().filter_map(|p| Play::of(club_comp_record(p.division as u32), play.season.year)).map(|p| p.wants()).sum::<u32>();
    let sizes: Vec<u32> = if of.is_empty() && list.len() < (asked as usize) {
        divisions.iter().map(|p| list.iter().filter(|c| plays_at(Club(**c), core::slice::from_ref(p))).count()).map(|x| x as u32).collect()
    } else {
        vec![each as u32; divisions.len()]
    };
    let ends: Vec<u32> = sizes.iter().scan(0, |end, n| { *end += n; Some(*end) }).collect();
    for (k, club) in list.iter().enumerate() {
        let at = ends.iter().position(|end| k < (*end as usize)).unwrap_or(divisions.len() - 1);
        let (club, division) = (Club(*club), club_comp_record(divisions[at].division as u32));
        if !of.is_empty() {
            write_usize(club.addr() + club::RESERVE_DIVISION, division);
            continue;
        }
        if news && !state && club.division().addr() != division && exe::news_club_has_human_manager(read_usize(G_NEWS), club) != 0 {
            let mut item = [0u32; 0x38];
            let item = item.as_mut_ptr() as u32;
            exe::new_newsitem(item, 0x13, 0);
            exe::newsitem_set_slot(item, 0, read_u32(club.addr()));
            exe::newsitem_set_slot(item, 1, read_u32(division));
            exe::news_send_to_club_manager(read_usize(G_NEWS), item, club);
        }
        write_usize(club.addr() + field(state), division);
    }
}

/// The countries' own ways to split a division into its sections, each written for so many clubs; false for another number
/// and another division.
unsafe fn regroup_as_the_game(division: Option<&str>) -> bool {
    let count = |key: u32| clubs().filter(|c| row_at(c.division().addr()) == Some(read_u32(key))).count();
    match division {
        Some("ger_regional") if count(KEY_CLUB_COMP_GERMAN_REGIONAL) == 36 => ger_first_split_regional_north_south(0),
        Some("spa_second_b") if count(KEY_CLUB_COMP_SPANISH_SECOND_DIVISION_B) == 80 => spa_first_assign_second_division_b_groups(0),
        Some("swe_second") if swedish_second_division_clubs().0.len() >= 71 => swe_prm_assign_second_division_sections(0),
        _ => return false,
    }
    true
}

/// How many clubs come to a level later in the year (`turnover.same_year`), when the seasons beside it end: a career begins with so many
/// fewer there, as every turnover leaves it, or the ones with no room would go out in the middle of the seasons below.
pub(crate) unsafe fn still_to_come(play: &Play, levels: &[Level], k: u32) -> u32 {
    let sent = |from: u32| levels[from as usize].places.iter().filter(|p| played(p)).filter_map(|p| central::file(central::id_of(club_comp_record(p.division as u32))?)).map(|file| {
        let (down, up) = when_it_ends(&file, play.season.year);
        if from < k { down } else { up }
    }).sum::<i64>();
    same_year(play, levels).into_iter().filter(|(_, to)| *to == k).map(|(from, _)| sent(from)).sum::<i64>().max(0) as u32
}

/// Whether `settle` brings a division to the number of clubs of its season: a state's league in no ladder has the clubs it has, and
/// `choose` gives a division whose clubs are chosen its own.
unsafe fn sized(place: &Place, levels: &[Level], play: &Play) -> bool {
    (if place.state { levels.len() > 1 } else { play.value("table.club_field").is_null() }) && !chosen(play)
}

/// Brings the leagues of the hub to the number of clubs of the season `year` gives each: a format with other numbers,
/// or a database with too few or too many. From the top down, the best of the level below come in and the worst go out
/// to it. The divisions that were not at their number come back, with other clubs now. `fewer`: how many a level goes without. With `top`,
/// at a turnover, the clubs go by the game's own routines (`send`).
pub(crate) unsafe fn settle(top: Option<League>, levels: &[Level], year: impl Fn(u32) -> Option<i32>, fewer: impl Fn(u32) -> u32) -> Vec<u32> {
    let mut moved = Vec::new();
    for (k, level) in levels.iter().enumerate() {
        let below = levels.get(k + 1).map_or(&[][..], |l| &l.places[..]);
        let deeper: Vec<Place> = levels.iter().skip(k + 2).flat_map(|l| l.places.iter().copied()).collect();
        for place in &level.places {
            let record = club_comp_record(place.division as u32);
            let Some(play) = year(place.division).filter(|_| played(place)).and_then(|y| Play::of(record, y)) else { continue };
            // the other divisions of its level that no file has are its own under the names of the database (Spain's Second B)
            let same: Vec<Place> = level.places.iter().filter(|p| central::id_of(club_comp_record(p.division as u32)).is_none()).copied().collect();
            let want = play.wants().saturating_sub(fewer(k as u32));
            if sized(place, levels, &play) && fill(top, record, place.state, &same, want, below, &deeper, &play, &level.places) {
                moved.push(record);
            }
        }
    }
    moved
}

/// The same for one division, whose table is about to be made, and for the ones below it, which it takes its clubs from.
pub(crate) unsafe fn settle_one(record: u32, play: &Play) {
    let (leader, levels) = ladder_of(record, play);
    if let Some(k) = levels.iter().position(|l| l.has(record)) {
        // the divisions below too, whoever plays them: a cup of the game's own code takes all of their clubs; not the ones that
        // wait for clubs of a league beside them, nor any when this one did, in the middle of the others' seasons
        let early = same_year(leader.as_ref().unwrap_or(play), &levels);
        let waits = |k: u32| early.iter().any(|(_, to)| *to == k);
        let asks = |row: u32| club_comp_record(row as u32) == record || !waits(k as u32) && levels.iter().enumerate().skip(k + 1).any(|(j, l)| !waits(j as u32) && l.has(club_comp_record(row as u32)));
        settle(None, &levels, |row| asks(row).then_some(play.season.year), |_| 0);
    } else {
        fill(None, record, play.by_state(), &[], play.wants(), &[], &[], play, &[]);
    }
}

/// A division whose clubs are chosen every season keeps the ones it has, in a career that comes to its file between two choices, and the best of the
/// country's in no league take the places it lacks.
pub(crate) unsafe fn complete(record: u32, play: &Play) {
    fill(None, record, play.by_state(), &[], play.wants(), &[], &[], play, &[]);
}

/// The last ones of a state's league that has no division below leave it, down to the number of its season.
pub(crate) unsafe fn send_away(record: u32, play: &Play) {
    fill(None, record, true, &[], play.wants(), &[], &[], play, &[]);
}

/// The ladder a division is in, by the leagues above it: the file of the one that leads it, unless it is the division itself,
/// and the levels.
pub(crate) unsafe fn ladder_of(record: u32, play: &Play) -> (Option<Play>, Vec<Level>) {
    let (top, leader) = leader_of(record, play);
    let levels = ladder(top, leader.as_ref().unwrap_or(play));
    (leader, levels)
}

/// The league at the top of a division's ladder, and its file unless it is the division itself.
unsafe fn leader_of(record: u32, play: &Play) -> (u32, Option<Play>) {
    let (mut top, mut leader) = (record, None);
    for _ in 0..16 {
        let Some(above) = leader.as_ref().unwrap_or(play).value("rules.league_above").str().and_then(|id| central::row_of(id)) else { break };
        top = club_comp_record(above as u32);
        leader = Play::of(top, play.season.year);
        if leader.is_none() {
            break;
        }
    }
    (top, leader)
}

/// The divisions of the state of a league (`cm0102_central::entrants::World::state_of`): the ones of its ladder and, of a league
/// of the original's, the one the game has below it.
pub(crate) unsafe fn state_of(division: u32) -> Option<Vec<u32>> {
    let record = club_comp_record(division as u32);
    let play = Play::of(record, read_i16(G_CURRENT_DATE_YEAR) as i32).filter(|p| p.is_division() || p.file.at("class.type").str() == Some("league"))?;
    if !play.by_state() {
        return Some(Vec::new());
    }
    let levels = ladder_of(record, &play).1;
    let own = levels.iter().flat_map(|l| &l.places).filter(|p| p.state).map(|p| p.division);
    Some(core::iter::once(division).chain(own).chain(row_at(central_clubs::state_lower_division(record))).collect())
}

/// The parallel divisions, and the sections of one, made by their rules (`turnover.regroup`) before a career starts, where no
/// turnover does it: the ones `settle` moved clubs into or out of, and the ones the database does not have placed (a part
/// without clubs, or a club in none of them). The rules of one division go together, each over what the one before left.
/// `held`: whether this career plays a division.
pub(crate) unsafe fn split_at_start(play: &Play, moved: &[u32], held: impl Fn(u32) -> bool) {
    let (rules, state) = (play.value("turnover.regroup").arr(), play.by_state());
    let of = |rule: &Json| places(rule.get("of"), 0, &[], false).first().map(|p| p.division);
    for whole in rules.iter().map(of).collect::<std::collections::BTreeSet<_>>() {
        let own: Vec<&Json> = rules.iter().filter(|rule| of(rule) == whole).collect();
        let parts: Vec<Place> = own.iter().flat_map(|rule| places(rule.get("divisions"), 0, &[], state)).filter(|p| on(p)).collect();
        if parts.is_empty() || own.iter().all(|rule| rule.get("if").str() == Some("held")) && !parts.iter().any(|p| held(p.division)) {
            continue;
        }
        let list: Vec<Club> = clubs().filter(|c| whole.map_or_else(|| plays_at(*c, &parts), |division| row_at(c.division().addr()) == Some(division))).collect();
        let part_of = |c: &Club, p: &Place| if whole.is_some() { row_at(c.reserve_division().addr()) == Some(p.division) } else { plays_at(*c, core::slice::from_ref(p)) };
        let placed = parts.iter().all(|p| list.iter().any(|c| part_of(c, p))) && list.iter().all(|c| parts.iter().any(|p| part_of(c, p)));
        let changed = whole.into_iter().chain(parts.iter().filter(|_| whole.is_none()).map(|p| p.division)).any(|row| moved.contains(&club_comp_record(row as u32)));
        if !list.is_empty() && (changed || !placed) {
            own.iter().for_each(|rule| regroup(play, rule, false));
            play.log(&format!("{} clubs split by the map at the start: {}", list.len(), parts.iter().map(|p| p.division).collect::<std::collections::BTreeSet<_>>().into_iter().map(|row| central_mend::name_of(club_comp_record(row as u32))).collect::<Vec<_>>().join(", ")));
        }
    }
}

/// No second team is beside its first one or above it, whatever moved them (`central_b_teams::put_below`), and every division
/// has its number of clubs.
pub(crate) unsafe fn keep_second_teams_below(top: Option<League>, levels: &[Level], year: impl Fn(u32) -> Option<i32>) {
    let nation = levels.first().and_then(|l| l.places.first()).map_or(0, |p| read_usize(club_comp_record(p.division as u32) + competition::NATION));
    let of_nation: Vec<Club> = clubs().filter(|c| c.nation().addr() == nation).collect();
    for _ in 0..8 {
        if !central_b_teams::put_below(top, levels, &of_nation) {
            break;
        }
        settle(top, levels, &year, |_| 0);
    }
}

/// Gives a division so many clubs. The ones out are the worst placed of last season, and the clubs that have just come to
/// it stay; they are shared among the parallel divisions below. The ones in are the best placed of all of these, then the
/// best by reputation; when they are too few, the best of the country's clubs in no league the hub knows. `same`: other
/// divisions whose clubs are this one's. Those of a `state` come from the levels further down of its own (`deeper`) and from
/// nowhere else: with none there it has fewer. A division with an area (`beside`: the ones of its level) takes the clubs of its own while
/// there are any. False when it has as many already.
#[allow(clippy::too_many_arguments)]
unsafe fn fill(top: Option<League>, record: u32, state: bool, same: &[Place], want: u32, below: &[Place], deeper: &[Place], play: &Play, beside: &[Place]) -> bool {
    let [premier, lower] = [KEY_CLUB_COMP_A_PREMIER_DIVISION, KEY_CLUB_COMP_A_LOWER_DIVISION].map(|key| club_comp_record(read_u32(key)));
    let nation = read_usize(record + competition::NATION);
    let division = |c: &Club| read_usize(c.addr() + field(state));
    // a place counts in a league the hub knows: in the names the database has for the countries nobody plays it says nothing, and it is
    // 0 for a club that has not played yet; of those clubs, the ones of the country's best division come first
    let placed = |c: &Club| last_place(*c, state).filter(|place| *place > 0 && (state || central::id_of(division(c)).is_some()));
    let best_first = |list: &mut Vec<Club>, newcomers: i32| list.sort_by_cached_key(|c| (placed(c).unwrap_or(newcomers), !state && division(c) != premier, -(c.reputation() as i32)));
    let mut own: Vec<Club> = clubs().filter(|c| division(c) == record || plays_at(*c, same)).collect();
    if own.len() == (want as usize) {
        return false;
    }
    play.log(&format!("{} clubs, the season asks for {}", own.len(), want));
    if own.len() > (want as usize) {
        best_first(&mut own, i32::MIN);
        let sizes = below.iter().map(|p| clubs().filter(|c| plays_at(*c, core::slice::from_ref(p))).count()).map(|x| x as u32).collect();
        let (to, away) = (shares(sizes, (own.len() - (want as usize)) as u32), if state { 0 } else { outside(nation) });
        for (k, club) in own[want as usize..].iter().enumerate() {
            let place = to.get(k).map(|k| below[*k as usize]);
            go(top, *club, place.map_or(away, |p| club_comp_record(p.division as u32)), false, state);
            if let Some(section) = place.and_then(|p| p.section) {
                write_usize(club.addr() + club::RESERVE_DIVISION, club_comp_record(section as u32));
            }
        }
        return true;
    }
    // in a state a second team does not come to where its first one is, nor over it
    let under_its_first = |c: &Club| {
        let first = central_b_teams::first_team(*c);
        central_b_teams::ruled(nation) && !first.is_null() && [beside, below, deeper].iter().any(|level| plays_at(first, level))
    };
    let of_nation = |c: &Club| c.nation().addr() == nation && division(c) != record && !plays_at(*c, same) && if state { !under_its_first(c) } else { !kept_down(*c, record, play.season.year) };
    // a league the database has nobody in: its clubs are in one the database calls something else, and not in the level below
    let unknown = |c: &Club| !state && own.is_empty() && !matches!(division(c), 0) && division(c) != lower && central::id_of(division(c)).is_none();
    let mut pool: Vec<Club> = clubs().filter(|c| unknown(c) && of_nation(c)).collect();
    best_first(&mut pool, i32::MAX);
    for from in 0..2 {
        if pool.len() + own.len() >= (want as usize) {
            break;
        }
        let comes = |c: &Club| match from {
            0 => plays_at(*c, below),
            _ if state => plays_at(*c, deeper),
            _ => division(c) == 0 || division(c) == lower || central::id_of(division(c)).is_none(),
        };
        let mut some: Vec<Club> = clubs().filter(|c| of_nation(c) && comes(c) && !pool.contains(c)).collect();
        best_first(&mut some, i32::MAX);
        some.sort_by_key(|c| !of_the_area(*c, read_u32(record), beside));
        pool.extend(some);
    }
    pool.iter().take((want - (own.len() as u32)) as usize).for_each(|c| go(top, *c, record, true, state));
    true
}

/// A club of a division that is not at its number goes `up` or down to another: in a career by the game's own routines, for the clauses
/// of the contracts, the ground and the manager. The division it played last season in stays the one it was: it may be the second time it
/// goes this summer.
unsafe fn go(top: Option<League>, club: Club, to: u32, up: bool, state: bool) {
    let Some(top) = top else { return write_usize(club.addr() + field(state), to) };
    let last = read_usize(club.addr() + club::LAST_DIVISION);
    send(top, club, to, up, up as u32, state);
    if !state {
        write_usize(club.addr() + club::LAST_DIVISION, last);
    }
}

/// The place a club had last season in the division it is in; `None` for one that has just come to it.
pub(crate) unsafe fn last_place(club: Club, state: bool) -> Option<i32> {
    let division = read_usize(club.addr() + field(state));
    if state {
        return central::id_of(division).map(|id| state_place(id, read_u32(club.addr()))).filter(|place| *place > 0);
    }
    (division != 0 && read_usize(club.addr() + club::LAST_DIVISION) == division).then(|| read_i8(club.addr() + club::LAST_POSITION) as i32)
}

/// A club goes `up` or down to a division (0: to none), by the game's own routines; with `vacancy`, one without a manager
/// looks for one. A state's division is not the one a club is managed and paid by: it alone changes, with what the game does in
/// its own exchange of the states (`bra_nat_first_exchange_state_league_clubs`).
unsafe fn send(top: League, club: Club, to: u32, up: bool, vacancy: u32, state: bool) {
    if !state {
        return if up { exe::league_move_club_to_division(top, club, to, vacancy) } else { exe::league_relegate_club_to_division(top, club, to, 1) };
    }
    let from = read_usize(club.addr() + club::RESERVE_DIVISION);
    write_usize(club.addr() + club::RESERVE_DIVISION, to);
    if !up && from != 0 {
        bra_nat_first_club_left_division(club.addr(), from);
    } else if up && !club.division().is_null() && club.manager().is_null() {
        exe::manager_manager_add_job_vacancy(read_usize(G_MANAGER_MANAGER), club, 0u32);
    }
}

/// The place (from 1) a club, by its row, ended the last season of a state's division in, by the id of its file; 0 when it was
/// not there. The game keeps a club's place in its own division alone: these are in the career's save (`keep_states`).
pub(crate) fn state_place(id: &str, club: u32) -> i32 {
    central_store::state(&format!("{id}:places")).get("clubs").arr().iter().position(|c| c.int() == Some(club as i64)).map_or(0, |k| k as i32 + 1)
}

/// Keeps the final places of the state leagues of a country whose season is over, before any of them is made again: the
/// Brazilian cups and the national divisions take clubs by them. (The day of the country's turnover asks it first.)
pub(crate) unsafe fn keep_states(nation: u32) {
    for id in central::comp_ids() {
        let Some(row) = central::file(id).filter(|f| f.at("table.club_field").str() == Some("reserve_division")).and_then(|_| central::row_of(id)) else { continue };
        let league = League(object_of(row));
        if league.is_null() || read_usize(club_comp_record(row as u32) + competition::NATION) != nation || league.active() == 0 || !is_over(league) {
            continue;
        }
        let clubs: Vec<Json> = final_places(league).into_iter().map(|c| (read_u32(c) as i64).into()).collect();
        central_store::set_state(&format!("{id}:places"), object([("year", (league.year() as i64).into()), ("clubs", clubs.into())]));
    }
}

/// The clubs that come into a league in the season `year`, whatever it was they played (`turnover.joins`, of the league's own
/// file): a closed league that grows, one whose club was away. `settle` keeps its number.
pub(crate) unsafe fn join(top: Option<League>, levels: &[Level], year: i32) {
    for place in levels.iter().flat_map(|l| &l.places) {
        let record = club_comp_record(place.division as u32);
        let Some(play) = central::class_of(record).and_then(|_| Play::of(record, year)) else { continue };
        for entry in play.value("turnover.joins").arr().iter().filter(|j| j.get("in").int() == Some(year as i64)) {
            let Some(club) = central_names::club(entry.get("club"), None).map(|row| club_at(row as i32)) else {
                play.log(&format!("turnover.joins: {} is not in this database", entry.get("club").text().trim()));
                continue;
            };
            if plays_at(club, core::slice::from_ref(place)) {
                continue;
            }
            match top {
                Some(top) => send(top, club, record, true, 1, place.state),
                None => write_usize(club.addr() + field(place.state), record),
            }
            play.log(&format!("{} joins the league", central_mend::names(&[club.addr()])));
        }
    }
}

/// Whether the clubs of a division are chosen anew every season: its file takes them from somewhere (`entrants[].from`).
pub(crate) fn chosen(play: &Play) -> bool {
    play.value("entrants").arr().iter().any(|e| e.has("from"))
}

/// The clubs of the divisions that have theirs chosen (the Brazilian Série D), for the season `year`: the ones the file's
/// `entrants` find, but for the clubs that play in a level above; whoever is not among them leaves. At the start of a career
/// (without `top`) nobody has a manager or a contract yet, and a division with all of its clubs keeps them.
pub(crate) unsafe fn choose(top: Option<League>, levels: &[Level], year: i32) {
    for (k, place) in levels.iter().enumerate().flat_map(|(k, l)| l.places.iter().map(move |p| (k, p))) {
        let record = club_comp_record(place.division as u32);
        let Some(play) = central::class_of(record).and_then(|_| Play::of(record, year)).filter(chosen) else { continue };
        let above: Vec<Place> = levels[..k].iter().flat_map(|l| l.places.iter().copied()).collect();
        let own: Vec<u32> = clubs().filter(|c| plays_at(*c, core::slice::from_ref(place))).map(|c| c.addr()).collect();
        if top.is_none() && own.len() == (play.wants() as usize) {
            continue;
        }
        let (list, notes) = central_clubs::chosen_with_swaps(read_u32(read_usize(record + competition::NATION)), place.state, year, || {
            let (list, notes) = super::central_world::entered_but(&play, |c| plays_at(c, &above) || !place.state && central_b_teams::kept_out(c, record, &play));
            (list.iter().map(|e| club_at(e.club as i32).addr()).collect(), notes)
        });
        notes.iter().for_each(|why| play.log(why));
        if list.is_empty() {
            play.log("nobody is chosen: it keeps its clubs");
            continue;
        }
        let away = if place.state { 0 } else { outside(read_usize(record + competition::NATION)) };
        let (new, gone): (Vec<u32>, Vec<u32>) = (list.iter().copied().filter(|c| !own.contains(c)).collect(), own.iter().copied().filter(|c| !list.contains(c)).collect());
        for (club, to) in gone.iter().map(|c| (*c, away)).chain(new.iter().map(|c| (*c, record))) {
            match top {
                Some(top) => send(top, Club(club), to, to == record, 1, place.state),
                None => write_usize(club + field(place.state), to),
            }
        }
        play.log(&format!("{} clubs chosen, {} of them new; {} leave", list.len(), new.len(), gone.len()));
    }
}

/// The rows of the groups of the cups that are a level of a ladder get the marks a league's have, by which the clubs move: 0
/// up, 3 down. Up go the ones their stages say (`central_stages::moves`) or, when they say nobody, the first of the final
/// places, as many as come down from the tables above (`upper`).
unsafe fn mark_cups(level: &Level, upper: &[League]) {
    let cups: Vec<League> = level.held.iter().map(|o| League(*o)).filter(|o| Play::at(o.addr()).is_some_and(|p| p.group_cup())).collect();
    let rows = |t: &League| { let t = *t; (0..t.club_count().max(0) as u32).map(move |k| t.table() + k * league_table_row::SIZE) };
    let marked = upper.iter().flat_map(|t| rows(t)).filter(|r| read_u8(r + league_table_row::STATUS) == 3).count();
    let coming = marked.max(upper.iter().map(|t| t.relegated_count() as u32).map(|x| x as usize).sum()).div_ceil(cups.len().max(1));
    for cup in cups {
        let (mut up, down) = super::central_stages::moves(cup);
        if up.is_empty() {
            up = final_places(cup).into_iter().filter(|c| !down.contains(c)).take(coming).collect();
        }
        for row in tables(cup).iter().flat_map(|t| rows(t)) {
            let club = read_usize(row);
            write_u8(row + league_table_row::STATUS, if up.contains(&club) { 0 } else if down.contains(&club) { 3 } else { 0xfe });
        }
    }
}

/// The clubs a level sends to the one beside it, `up` or down, move, each to the league there with the fewest clubs: where they
/// change division within the year (`turnover.same_year`), one way goes when the season of its league ends and the other at the
/// turnover. The clubs that moved.
unsafe fn move_one_way(top: League, from: &Level, to: &Level, up: bool, state: bool) -> Vec<u32> {
    let leaves = |status: u8| if up { matches!(status, 0 | 5) } else { status == 3 };
    let rows = tables_of(from).into_iter().flat_map(|t| (0..t.club_count().max(0) as i32).map(move |k| exe::league_get_table_row(t, k)));
    let moved: Vec<u32> = rows.filter(|r| leaves(read_u8(r + league_table_row::STATUS))).map(|r| read_usize(r)).filter(|c| plays_at(Club(*c), &from.places)).collect();
    for club in &moved {
        let held = to.places.iter().filter(|p| to.held.contains(&object_of(p.division)));
        if let Some(place) = held.min_by_key(|p| clubs().filter(|c| plays_at(*c, core::slice::from_ref(*p))).count()) {
            send(top, Club(*club), club_comp_record(place.division as u32), up, up as u32, state);
        }
    }
    moved
}

/// Whether the hub plays a division in this career.
unsafe fn played(place: &Place) -> bool {
    central::class_of(club_comp_record(place.division as u32)).is_some() && on(place)
}

/// Not a division the player or the pack turned off: its clubs stay where the database has them.
unsafe fn on(place: &Place) -> bool {
    !central::off_comp(club_comp_record(place.division as u32))
}

/// The ladder and the level of a division that starts its season when one beside it ends (`turnover.same_year`: a league of the
/// first months of the year whose relegated, or promoted, play the one that follows it), and the levels it waits for; `None` for every
/// other division, and for one whose levels to wait for this career does not have.
unsafe fn starts_later(record: u32, play: &Play) -> Option<(Vec<Level>, u32, Vec<u32>)> {
    if play.value("rules.league_above").is_null() {
        return None; // (asked every day of every division: the ladder is looked at in the ones that have it alone)
    }
    let (top, leader) = leader_of(record, play);
    let leader = leader.filter(|top| !matches!(top.value("turnover.same_year"), Json::Null | Json::Bool(false)))?;
    let levels = ladder(top, &leader);
    let k = levels.iter().position(|l| l.has(record))?;
    let from: Vec<u32> = same_year(&leader, &levels).into_iter().filter(|(from, to)| *to == (k as u32) && levels[*from as usize].places.iter().any(|p| played(p))).map(|(from, _)| from).collect();
    (!from.is_empty()).then_some((levels, k as u32, from))
}

/// Whether the season `play` of a division waits for the end of a level beside it, and whether it ever does.
pub(crate) unsafe fn waits_for_another(record: u32, play: &Play) -> bool {
    let ended = |league: League| league.year() as i32 == play.season.year && (league.active() == 0 || league.season_closed() != 0 && is_over(league));
    starts_later(record, play).is_some_and(|(levels, _, from)| from.iter().any(|k| levels[*k as usize].held.is_empty() || !levels[*k as usize].held.iter().all(|l| ended(League(*l)))))
}

/// Whether a league exchanges clubs with others: the state leagues of the original are in no ladder of their own.
pub(crate) unsafe fn in_a_ladder(record: u32, play: &Play) -> bool {
    let (_, levels) = ladder_of(record, play);
    levels.len() > 1 && levels.iter().any(|l| l.has(record))
}

/// The same for the object of a state league: the game's exchange of the states then leaves it alone.
pub(crate) unsafe fn has_a_ladder(league: u32) -> bool {
    central::any() && league != 0 && central::class_of(League(league).competition().addr()).is_some()
        && Play::at(league).is_some_and(|play| play.by_state() && in_a_ladder(League(league).competition().addr(), &play))
}

pub(crate) unsafe fn is_later(record: u32, play: &Play) -> bool {
    starts_later(record, play).is_some()
}

/// The day of a division that starts when the level beside it ends: the relegated, or the promoted, of that one come to it, it has
/// its number of clubs again and its season begins.
pub(crate) unsafe fn begin_after_another(league: League) {
    let (record, year) = (league.competition().addr(), league.year() as i32 + 1);
    let Some(next) = Play::of(record, year).filter(|next| league.active() == 0 || is_over(league) && !next.value("rules.league_above").is_null()) else { return };
    let Some((levels, k, from)) = starts_later(record, &next).filter(|_| !waits_for_another(record, &next)) else { return };
    let mut came = Vec::new();
    for j in from {
        let upper = if j > k { tables_of(&levels[k as usize]) } else { Vec::new() };
        mark_cups(&levels[j as usize], &upper);
        came.extend(move_one_way(league, &levels[j as usize], &levels[k as usize], j > k, next.by_state()));
    }
    settle_one(record, &next);
    next.log(&format!("its season begins; from the league that ended: {}", central_mend::names(&came)));
    central_discipline::own_season(league.addr());
    bra_nat_first_call_virtual_no_args(league.addr(), comp_vtable::START_NEW_SEASON);
}

/// Whether a club may not come into a division for being a second team: its first one plays there, or its own division bars
/// second teams from going up (`table.b_teams`).
unsafe fn kept_down(club: Club, record: u32, year: i32) -> bool {
    let first = central_b_teams::first_team(club);
    let barred = || Play::of(club.division().addr(), year).is_some_and(|p| p.value("table.b_teams").str() == Some("barred"));
    if first.is_null() {
        return central_b_teams::is_second(club) && barred(); // (one known by its name alone)
    }
    first.division().addr() == record || Play::of(record, year).is_some_and(|p| central_b_teams::kept_out(club, record, &p)) || barred()
}

/// How many of the relegated keep their place when fewer clubs come up for them: the first ones of the table, as the ones reprieved for a ground.
fn stay(down: u32, come: u32) -> u32 {
    down.saturating_sub(come)
}

/// How many of the relegated keep their place and how many clubs come up, with so many that may and so many fewer places in the season
/// that comes.
fn fed(down: u32, over: u32, may: u32) -> (u32, u32) {
    let places = down.saturating_sub(over);
    let come = places.min(may);
    (stay(places, come), come)
}

/// Which of the parallel divisions each of so many clubs goes to, the best club first: the one with the fewest clubs by
/// then, and of equal ones the first.
fn shares(mut sizes: Vec<u32>, clubs: u32) -> Vec<u32> {
    (0..clubs).map_while(|_| {
        let to = (0..sizes.len()).min_by_key(|k| sizes[*k])?;
        sizes[to] += 1;
        Some(to)
    }).map(|x| x as u32).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_division_that_shrinks_sends_nobody_else_down() {
        assert_eq!(super::fed(2, 0, 9), (0, 2));
        assert_eq!(super::fed(2, 1, 9), (0, 1)); // Santa Catarina's Série B, from eleven clubs to ten
        assert_eq!(super::fed(4, 1, 3), (0, 3)); // Egypt's first division, with three clubs below
        assert_eq!(super::fed(4, 0, 3), (1, 3));
        assert_eq!(super::fed(2, 3, 9), (0, 0));
    }

    use super::{km, shares, stay};

    #[test]
    fn the_distance_of_two_cities() {
        let (gent, brugge, buenos_aires) = ((51.063, 3.717), (51.212, 3.226), (-34.6, -58.38));
        assert!((37.0..39.0).contains(&km(gent, brugge)) && (11_200.0..11_400.0).contains(&km(gent, buenos_aires)) && km(gent, gent) == 0.0);
    }

    /// A small database has one club below for two relegated: the last of the table goes, not the one before it.
    #[test]
    fn the_best_placed_of_the_relegated_stays() {
        let mut down = vec!["11th", "12th"];
        down.drain(..stay(down.len() as u32, 1) as usize);
        assert_eq!(down, ["12th"]);
        assert_eq!((stay(3, 3), stay(2, 5)), (0, 0));
    }

    #[test]
    fn surplus_is_shared_below() {
        assert_eq!(shares(vec![18, 18, 18], 5), [0, 1, 2, 0, 1]);
        assert_eq!(shares(vec![20, 18], 3), [1, 1, 0]);
        assert_eq!(shares(Vec::new(), 3), []);
    }
}
