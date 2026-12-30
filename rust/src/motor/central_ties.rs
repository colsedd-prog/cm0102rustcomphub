//! The matches between the clubs that end a league level on points (docs/COMPETITION_FILES.md, 3.2,
//! `tie_matches`), as in Italy, Russia and Croatia: two neighbours level on points at a boundary of the table play for the
//! upper place. All the pairs of a season are the ties of one knockout, stage 0 of the league, made when the table is over
//! and only in a season that has a pair; until then the league is not closed.
//!
//! With a `level` the two have to be level on the tie-breaks too, up to the one it names, and the league may have other stages. The
//! season is then as one without such matches, and only when its table ends with a pair does it have the stage (`Season::ties`): the
//! game leaves the clubs level on points without a mark, as in the original's (`league::TIEBREAK_MATCHES`), and gives them when the
//! last pair has played. The save has the pairs still to play (`central_store::state`).

use super::central_play::Play;
use super::central_stages::{self as stages, Stage};
use super::*;
use cm0102_central::json::{object, Json};
use cm0102_central::season::{level_ties, phases, stage_value};

/// What a result between level clubs gives the news to tell: nothing.
const NO_NEWS: u32 = u32::MAX;

/// The first tie-break code that keeps the rows in the order they are in.
pub(crate) const STORED_ORDER: u8 = 6;

unsafe fn row(league: League, k: u32) -> LeagueTableRow {
    LeagueTableRow(league.table() + k * league_table_row::SIZE)
}

/// The rows of the bands of `between`, from the top, in a table of so many `clubs`; `after`, the one `next:n` begins at, is
/// the end of the band before.
fn band(name: &str, after: u32, clubs: u32, champions_league: u32, uefa_cup: u32, promoted: u32, relegated: u32) -> core::ops::Range<u32> {
    let to = |start: u32, end: u32| start.min(clubs)..end.clamp(start.min(clubs), clubs);
    match name {
        "title" => to(0, 1),
        "champions_league" => to(1, champions_league),
        "uefa_cup" => to(after, after + uefa_cup),
        "promotion" => to(1, promoted),
        "relegation" => to(clubs.saturating_sub(relegated), clubs),
        next => to(after, after + next.strip_prefix("next:").and_then(|n| n.parse().ok()).unwrap_or(0)),
    }
}

/// The band each place of the table is in: neighbours level on points in different ones play each other.
unsafe fn bands(league: League, between: &[Json]) -> Vec<u32> {
    let clubs = league.club_count().max(0) as u32;
    let (mut champions_league, mut uefa_cup) = (0i8, 0i8);
    exe::uefaseeding_get_nation_places(read_usize(G_UEFA_SEEDING), league.competition().nation().addr(), &mut champions_league, &mut uefa_cup);
    let mut out = vec![0; clubs as usize];
    let mut end = 0;
    for (k, name) in between.iter().filter_map(Json::str).enumerate() {
        let rows = band(name, end, clubs, champions_league.max(0) as u32, uefa_cup.max(0) as u32, league.promoted_count() as u32, league.relegated_count() as u32);
        end = rows.end.max(rows.start);
        out[rows.start as usize..rows.end as usize].fill(k as u32 + 1);
    }
    out
}

// ---------- between clubs level on the tie-breaks too ----------

fn state(id: &str) -> String {
    format!("{id}:level")
}

/// Whether a season has such matches: its table ended with clubs level where its file has them play.
pub(crate) fn held(id: &str, year: i32) -> bool {
    central_store::with_state(&state(id), |kept| kept.get("year").int() == Some(year as i64))
}

/// Whether clubs its table left level still have to play for their places.
pub(crate) fn undecided(play: &Play) -> bool {
    play.season.ties && !waiting(play.id).is_empty()
}

/// The clubs still to play, two by two, by their rows in the club table.
fn waiting(id: &str) -> Vec<i64> {
    central_store::with_state(&state(id), |kept| kept.get("clubs").arr().iter().filter_map(Json::int).collect())
}

fn keep(play: &Play, clubs: &[i64]) {
    let clubs: Vec<Json> = clubs.iter().map(|c| (*c).into()).collect();
    central_store::set_state(&state(play.id), object([("year", (play.season.year as i64).into()), ("clubs", clubs.into())]));
}

/// How many clubs are above each cut of `between`, in a table of so many `clubs` that gives these places (up, play-off, play-off for
/// staying, down): the last of them and the next one play when they are level. `crowns`: its first is the champion, and its next ones have
/// the places in Europe.
fn cuts(between: &Json, clubs: u32, crowns: bool, [up, play_off, stay, down]: [u32; 4], [champions_league, uefa_cup]: [u32; 2]) -> Vec<u32> {
    if between.str() == Some("all") {
        return (1..clubs).collect();
    }
    let mut end = 0;
    let of = |name: &str| {
        end = match name {
            "title" => crowns as u32,
            "champions_league" if crowns => champions_league,
            "uefa_cup" if crowns => end.max(champions_league) + uefa_cup,
            "promotion" => up,
            "playoff_up" if play_off > 0 => up + play_off,
            "playoff_down" if stay > 0 => clubs.saturating_sub(down + stay),
            "relegation" if down > 0 => clubs.saturating_sub(down),
            next => next.strip_prefix("next:").and_then(|n| n.parse::<u32>().ok()).map_or(0, |n| end + n),
        };
        end
    };
    between.arr().iter().filter_map(Json::str).map(of).collect::<Vec<_>>().into_iter().filter(|n| (1..clubs).contains(n)).collect()
}

/// The pairs of level neighbours at the cuts of a table, from the top, by the place of the upper one: of three level clubs, the two on the
/// sides of the cut, and a club plays once.
fn pairs(level: &[(i16, u32)], cuts: &[u32]) -> Vec<u32> {
    let mut out: Vec<u32> = Vec::new();
    for k in (1..level.len()).filter(|k| cuts.contains(&(*k as u32)) && level[k - 1] == level[*k]) {
        if out.last().is_none_or(|last| last + 1 < ((k - 1) as u32)) {
            out.push((k - 1) as u32);
        }
    }
    out
}

/// A table is over and in order: the clubs level at the cuts of its file wait for a match, and the season has the stage from here on.
pub(crate) unsafe fn at_the_end(table: League) {
    let record = table.competition().addr();
    if !central::any() || record == 0 || central::class_of(record).is_none() {
        return;
    }
    let Some(play) = Play::at(table.addr()) else { return };
    let Some(item) = level_ties(&play.file).filter(|k| stage_value(&play.file, *k, "made", &play.season).and_then(Json::bool) != Some(false)) else { return };
    let league = League(stages::comp_object(read_u32(record)));
    let rows = stages::rows(table);
    let playing = rows.iter().any(|r| (read_u8(r + league_table_row::PLAYED) as i16) < table.games_per_club());
    // (the tables made last before these matches: the season's own and its groups, or the ones it split into)
    let phase = |k: i32| if k < 0 { Some(0) } else { play.stage(k as u32).filter(|s| !s.knockout() && !s.no_matches()).and_then(|s| s.phase()) };
    let last = phases(&play.file, &play.season)[..item].iter().flatten().max().copied().unwrap_or(0);
    // (a table of a stage is asked twice at its end)
    let waits = table.tiebreak_matches() != 0 || play.season.ties && stages::ties_made(league, &play);
    if playing || waits || league.is_null() || phase(table.stage_index() as i8 as i32) != Some(last) {
        return;
    }
    let rules = play.file.at(&format!("stages.{item}.tie_matches"));
    let (mut champions_league, mut uefa_cup, nation) = (0i8, 0i8, table.competition().nation());
    if !nation.is_null() {
        exe::uefaseeding_get_nation_places(read_usize(G_UEFA_SEEDING), nation.addr(), &mut champions_league, &mut uefa_cup);
    }
    let bands = [table.promoted_count(), table.promotion_playoff_count(), table.relegation_playoff_count(), table.relegated_count()].map(|n| n as u32);
    let cuts = cuts(rules.get("between"), rows.len() as u32, table.league_flags() & league_flags::CHAMPION_STATUS != 0, bands, [champions_league, uefa_cup].map(|n| n.max(0) as u32));
    let level = central_order::level(&play, table, rules.get("level").str().unwrap_or("all"));
    let pairs = pairs(&level.iter().map(|l| (l.1, l.2)).collect::<Vec<_>>(), &cuts);
    if pairs.is_empty() {
        return;
    }
    let clubs: Vec<u32> = pairs.iter().flat_map(|k| [level[*k as usize].0, level[(k + 1) as usize].0]).collect();
    play.log(&format!("level at the end of the table, they play for the place: {}", central_mend::names(&clubs)));
    keep(&play, &[if play.season.ties { waiting(play.id) } else { Vec::new() }, clubs.iter().map(|c| read_u32(*c) as i64).collect()].concat());
    table.set_tiebreak_matches(1);
    write_u32(table.addr() + league::TIEBREAKS, STORED_ORDER as u32); // the order holds until they have played
    if let Some(play) = Play::at(league.addr()).filter(|_| !play.season.ties) {
        stages::give_places(league, &play);
        league.set_stage_count(play.stage_count());
    }
}

/// The matches of the pairs, before the stages that wait for the places. One that cannot be made leaves the table as it is.
pub(crate) unsafe fn make(league: League, play: &Play, ties: &Stage) {
    let clubs: Vec<u32> = waiting(play.id).into_iter().map(|row| club_at(row as i32).addr()).collect();
    if let Err(why) = ties.make(league, &clubs) {
        ties.decide_by_table(league, &clubs, &why, true);
        keep(play, &[]);
        waiting_tables(league).into_iter().for_each(|table| settle(table));
    }
}

/// The tables that wait for such a match.
unsafe fn waiting_tables(league: League) -> Vec<League> {
    stages::tables(league).into_iter().chain(stages::settled(league)).filter(|t| t.tiebreak_matches() != 0).collect()
}

/// A save loaded in a season with such matches: it has their stage, and a table whose clubs still have to play waits again (the save has
/// neither the number of the stages nor that a table waits).
pub(crate) unsafe fn loaded(league: League) {
    let Some(play) = Play::at(league.addr()).filter(|play| play.season.ties) else { return };
    league.set_stage_count(play.stage_count());
    let clubs = waiting(play.id);
    for table in stages::tables(league).into_iter().chain(stages::settled(league)) {
        if stages::rows(table).iter().any(|r| clubs.contains(&(read_u32(read_usize(*r)) as i64))) {
            table.set_tiebreak_matches(1);
            play.log("the save has clubs that still have to play for their places: the table waits for them");
        }
    }
}

/// A pair has played: the winner has the upper place. The table of the last pair to play is then as any that ended: the marks by its
/// order, the prizes and the records.
pub(crate) unsafe fn won(league: League, play: &Play, club: u32, status: u8) -> u32 {
    let mut left = waiting(play.id);
    let Some(k) = left.iter().position(|c| *c == read_u32(club) as i64).filter(|_| status == 1).map(|k| k & !1) else { return NO_NEWS };
    let pair: Vec<u32> = left.drain(k..k + 2).map(|row| club_at(row as i32).addr()).collect();
    keep(play, &left);
    for table in waiting_tables(league) {
        let rows = stages::rows(table);
        let place = |club: u32| rows.iter().position(|r| read_usize(*r) == club);
        if let [Some(a), Some(b)] = [place(pair[0]), place(pair[1])] {
            let (upper, lower) = (a.min(b), a.max(b));
            if place(club) == Some(lower) {
                swap_table_rows(rows[lower], rows[upper]);
            }
            [upper, lower].iter().for_each(|k| write_u8(rows[*k] + league_table_row::POSITION, *k as u8));
        }
        if !rows.iter().any(|r| left.contains(&(read_u32(read_usize(*r)) as i64))) {
            settle(table);
        }
    }
    NO_NEWS
}

/// The end of a table that waited.
unsafe fn settle(table: League) {
    table.set_tiebreak_matches(0);
    table.set_complete(0);
    bra_nat_first_call_virtual_no_args(table.addr(), league_vtable::UPDATE_POSITIONS_AND_STATUS);
    let finish: unsafe extern "thiscall" fn(u32, u32, u32) -> u8 = core::mem::transmute((read_usize(read_usize(table.addr()) + comp_vtable::CHECK_COMPLETE)) as usize);
    finish(table.addr(), 0, 0);
    table.set_complete(1);
}

// ---------- between clubs level on points, in a league without other stages ----------

/// The day of a league with such matches: the base's, and at the end of the table the pairs, before the season is closed.
pub(crate) unsafe extern "thiscall" fn update_for_date(this: u32, today: u32, full: u32) -> u32 {
    let league = League(this);
    if full != 0 && (league.upper_division_id() as i32) >= 0 {
        central_turnover::begin_after_another(league);
    }
    let play = Play::at(this);
    if let Some(play) = play.as_ref().filter(|p| p.stage_count() > 0) {
        central_stages::make_early(league, play);
    }
    central_stages::back_in_order(league);
    let day = exe::league_update_for_date(league, today, full) as u32;
    if full != 0 {
        play.into_iter().filter(Play::keeps_size).for_each(|play| central_turnover::keep_sizes(league, &play));
    }
    if full == 0 || league.complete() == 0 || league.stage_count() != 0 || league.tiebreak_matches() == 0 {
        return day;
    }
    league.set_season_closed(0); // the base closes it once this is settled
    let play = Play::at(this);
    if !play.as_ref().is_some_and(|play| play.ties().is_some_and(|ties| hold(league, play, &ties))) {
        league.set_complete(0);
        league.set_tiebreak_matches(0);
        bra_nat_first_call_virtual_no_args(this, league_vtable::UPDATE_POSITIONS_AND_STATUS);
    }
    day
}

/// Puts the pairs of the table in a knockout; false when no one is level where it matters.
unsafe fn hold(league: League, play: &Play, ties: &Stage) -> bool {
    let rules = ties.value("tie_matches");
    let clubs = league.club_count().max(0) as u32;
    let all = rules.get("between").str() == Some("all");
    let bands = bands(league, rules.get("between").arr());
    let level = |k: u32| k + 1 < clubs && row(league, k).points() == row(league, k + 1).points();
    let pair = |k: u32| level(k) && if all { row(league, k).status() != 3 && row(league, k + 1).status() != 3 } else { bands[k as usize] != bands[(k + 1) as usize] };
    let pairs: Vec<u32> = (0..clubs).filter(|k| pair(*k)).collect();
    if pairs.is_empty() {
        return false;
    }
    let by_head_to_head = match rules.get("order_first").str() {
        Some("first_pair") => 1,
        Some("every_pair") => pairs.len(),
        _ => 0,
    };
    for k in pairs.iter().take(by_head_to_head) {
        exe::ita_league_sort_clubs_level_on_points(league, row(league, *k).points() as u16 as u32);
    }
    let mut playing = Vec::new();
    let mut k = 0;
    while k < clubs {
        if pair(k) {
            for at in [k, k + 1] {
                playing.push(row(league, at).club().addr());
                row(league, at).set_status(1); // waits for its match
            }
            row(league, k).set_worst_possible_position(k as u8 + 2);
            row(league, k + 1).set_best_possible_position(k as u8 + 1);
            k += 1; // of three level clubs the last keeps its place
        } else if k > 0 && level(k - 1) {
            row(league, k).set_worst_possible_position(k as u8 + 1);
            row(league, k).set_best_possible_position(k as u8 + 1);
        }
        k += 1;
    }
    league.set_stage_count(1);
    if let Err(why) = ties.make(league, &playing) {
        play.log(&format!("the matches between clubs level on points are not held: {}", why));
        league.set_stage_count(0);
        return false;
    }
    write_u32(league.addr() + league::TIEBREAKS, STORED_ORDER as u32); // alone: a screen that sorts by the matches at home would have the head-to-head write over the places
    true
}

/// A match between level clubs is decided for one of them: the winner takes the upper place. After the last one the table
/// says champion, promotion, relegation and the places in Europe by the new order.
pub(crate) unsafe fn decided(league: League, ties: &Stage, club: u32, status: u8, fixture: Fixture) -> u32 {
    if status != 1 {
        return NO_NEWS;
    }
    league.set_table_column(0); // a screen may have it in another order
    exe::league_sort_table(league, 0u32);
    let clubs = league.club_count().max(0) as u32;
    let of_match = |k: u32| [fixture.home_club().addr(), fixture.away_club().addr()].contains(&row(league, k).club().addr());
    if let Some(k) = (0..clubs).find(|k| row(league, *k).club().addr() == club) {
        let upper = if k > 0 && of_match(k - 1) {
            swap_table_rows(row(league, k).addr(), row(league, k - 1).addr());
            Some(k - 1)
        } else {
            (k + 1 < clubs && of_match(k + 1)).then_some(k)
        };
        for k in upper.into_iter().flat_map(|k| [k, k + 1]) {
            write_u8(row(league, k).addr() + league_table_row::POSITION, k as u8);
            row(league, k).set_status(table_status::UNDECIDED);
        }
    }
    if (0..clubs).any(|k| row(league, k).status() == 1) {
        return NO_NEWS;
    }
    league.set_tiebreak_matches(0);
    league.set_complete(0);
    bra_nat_first_call_virtual_no_args(league.addr(), league_vtable::UPDATE_POSITIONS_AND_STATUS);
    if ties.value("tie_matches").get("prizes").bool() != Some(false) {
        let finish: unsafe extern "thiscall" fn(u32, u32, u32) -> u8 = core::mem::transmute((read_usize(read_usize(league.addr()) + comp_vtable::CHECK_COMPLETE)) as usize);
        finish(league.addr(), 0, 0);
    }
    league.set_complete(1);
    NO_NEWS
}

#[cfg(test)]
mod tests {
    use super::{band, cuts, pairs};
    use cm0102_central::json::Json;

    /// The two clubs of each cut, when they are level: the last that goes up and the first that does not, the last that stays and the first that
    /// goes down.
    #[test]
    fn the_pairs_at_the_cuts() {
        let of = |between: &str, crowns: bool, bands: [u32; 4]| cuts(&Json::parse(between).unwrap(), 20, crowns, bands, [4, 3]);
        assert_eq!(of(r#"["title", "champions_league", "uefa_cup", "next:1", "relegation"]"#, true, [0, 0, 0, 3]), [1, 4, 7, 8, 17]);
        assert_eq!((of(r#"["promotion", "playoff_up", "playoff_down", "relegation"]"#, true, [2, 4, 1, 3]), of(r#"["promotion", "relegation"]"#, true, [0; 4])), (vec![2, 6, 16, 17], vec![]));
        assert_eq!((of(r#"["title", "champions_league", "uefa_cup", "relegation"]"#, false, [0, 0, 0, 1]), of(r#""all""#, false, [0; 4]).len()), (vec![19], 19), "the second half of a table that split has no champion");
        // points and place among the level ones, from the top: two level at the top, three on the last place that is safe
        let level = [(80, 0), (80, 0), (75, 0), (40, 0), (40, 0), (40, 0), (40, 1)];
        assert_eq!((pairs(&level, &[1, 4]), pairs(&level, &[2, 6]), pairs(&level, &[4, 5])), (vec![0, 3], vec![], vec![3]));
    }

    #[test]
    fn the_boundaries_of_a_table() {
        // the Serie A of 18: the title, 4 in the Champions League, 3 in the UEFA Cup, the two after them, 4 down
        let mut end = 0;
        let rows: Vec<_> = ["title", "champions_league", "uefa_cup", "next:2", "relegation"].into_iter().map(|name| {
            let rows = band(name, end, 18, 4, 3, 0, 4);
            end = rows.end;
            rows
        }).collect();
        assert_eq!(rows, [0..1, 1..4, 4..7, 7..9, 14..18]);
        // no place in the Champions League but the champion's, and a table shorter than its bands
        assert_eq!((band("champions_league", 1, 18, 1, 0, 0, 0), band("uefa_cup", 1, 18, 1, 0, 0, 0)), (1..1, 1..1));
        assert_eq!((band("promotion", 1, 20, 0, 0, 4, 0), band("relegation", 9, 3, 0, 0, 0, 4), band("next:9", 1, 3, 0, 0, 0, 0)), (1..4, 0..3, 1..3));
    }
}
