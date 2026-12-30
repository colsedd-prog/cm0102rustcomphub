//! What must hold every day in the competitions the hub plays from their files: each thing that does not, and that no
//! repair of the safeguard covered, is one line of the log, "central invariant: ...", once. Nothing in the game changes.
//!
//! In the tests (`CM_CENTRAL_CHECK=1`) every competition is looked at every day; in the player's career each one on its day
//! of the week and on the days around the end of its season, so that it costs next to nothing (`due`), and a career without a
//! competition of the hub's costs nothing at all.
use super::central_play::Play;
use super::central_stages::{settled, tables};
use super::*;
use cm0102_central::entrants::World;
use cm0102_central::rounds::{CUP_RECORD, THIRD_PLACE};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

/// A competition as it was the day before.
struct Past {
    year: i16,
    /// The clubs of its tables with the matches each played, and how many it plays in a season.
    played: Vec<(u32, i32, [i32; 2])>,
    /// The clubs of each level of the ladder it leads.
    levels: Vec<Vec<u32>>,
}

/// The clubs that are twice in a list, and whether it has a place without one.
fn repeated(clubs: &[u32]) -> (Vec<u32>, bool) {
    let mut seen = BTreeSet::new();
    (clubs.iter().copied().filter(|c| *c != 0 && !seen.insert(*c)).collect(), clubs.contains(&0))
}

/// What is wrong with a knockout: its rounds (name, teams, ties, teams that enter there), each with the winners of the one
/// before and the ones who enter, and, once every club has an outcome (1 the winner, 2 the runner-up), one of each a final.
fn knockout(rounds: &[[i32; 4]], outcomes: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    let main: Vec<&[i32; 4]> = rounds.iter().filter(|r| r[0] as i64 != THIRD_PLACE).collect();
    // (of an odd number, as in the Portuguese cup, the one without a rival goes on)
    let alone = |r: &[i32; 4]| r[1] % 2;
    for (k, r) in main.iter().enumerate() {
        let come = r[3] + if k == 0 { 0 } else { main[k - 1][2] + alone(main[k - 1]) };
        if r[1] != 2 * r[2] + alone(r) || r[1] != come {
            out.push(format!("round {} has {} teams for {} ties, {} come", k + 1, r[1], r[2], come));
        }
    }
    let of = |outcome: u8| outcomes.iter().filter(|o| **o == outcome).count() as i32;
    let finals = main.last().map_or(0, |r| r[2]);
    // (a single round may end drawn: both win)
    if !outcomes.is_empty() && !outcomes.contains(&0) && of(1) + of(2) != 2 * finals || of(1) > finals && rounds.len() > 1 {
        out.push(format!("{} winners and {} runners-up of {} finals", of(1), of(2), finals));
    }
    out
}

/// The levels that did not give as many clubs as they took, between two seasons: as many more go up as the levels above
/// have grown, and the other way round.
fn unequal(before: &[Vec<u32>], after: &[Vec<u32>]) -> Vec<String> {
    let moved = |from: &[u32], to: &[u32]| from.iter().filter(|c| to.contains(c)).count();
    let played = |k: usize| !before[k as usize].is_empty() && !after[k as usize].is_empty(); // a level nobody plays shows no clubs
    (1..before.len().min(after.len())).filter(|k| (0..=*k).all(played)).filter_map(|k| {
        let (up, down) = (moved(&before[k], &after[k - 1]), moved(&before[k - 1], &after[k]));
        let grown = (0..k).map(|j| after[j].len() as i32 - before[j].len() as i32).sum::<i32>();
        (up as i32 - down as i32 != grown).then(|| format!("{} clubs came up from level {} and {} went down to it", up, k + 1, down))
    }).collect()
}

/// The clubs that played twice, of the matches of a day: `(club, side, whether the competition is the hub's)`.
fn twice(day: &[(u32, u8, bool)]) -> Vec<u32> {
    let mut of: BTreeMap<(u32, u8), (u32, bool)> = BTreeMap::new();
    for (club, side, ours) in day {
        let e = of.entry((*club, *side)).or_default();
        *e = (e.0 + 1, e.1 || *ours);
    }
    of.into_iter().filter(|(_, (n, ours))| *n > 1 && *ours).map(|((club, _), _)| club).collect()
}

unsafe fn name(club: u32) -> String {
    if club == 0 {
        return "a place without a club".to_string();
    }
    core::ffi::CStr::from_ptr((club + club::NAME) as *const core::ffi::c_char).to_bytes().iter().map(|b| *b as char).collect()
}

unsafe fn names(clubs: &[u32]) -> String {
    clubs.iter().take(4).map(|c| name(*c)).collect::<Vec<_>>().join(", ")
}

/// The clubs of a table and the matches each has played.
unsafe fn rows(table: League) -> Vec<(u32, i32)> {
    let row = |k: u32| table.table() + k * league_table_row::SIZE;
    (0..if table.table() == 0 { 0 } else { table.club_count().max(0) as u32 }).map(|k| (read_usize(row(k)), read_u8(row(k) + league_table_row::PLAYED) as i32)).collect()
}

/// The object of a cup or of a knockout stage.
unsafe fn cup_faults(cup: Cup, waits: bool, tell: &dyn Fn(String)) {
    let teams = if cup.team_table() == 0 { 0 } else { cup.team_count().max(0) as u32 };
    let entry = |k: u32| cup.team_table() + k * 6;
    // (the places of clubs that come later from another competition are empty until then: `central_stages::take_late`)
    club_faults(&(0..teams).map(|k| read_usize(entry(k) + cup_team_entry::CLUB)).filter(|c| *c != 0 || !waits).collect::<Vec<_>>(), tell);
    let rounds: Vec<[i32; 4]> = (0..if cup.round_table() == 0 { 0 } else { cup.round_count().max(0) as u32 }).map(|r| {
        let word = |at: u32| read_i16(cup.round_table() + r * (CUP_RECORD as u32) + at) as i32;
        [word(cup_round::ROUND_CODE), word(cup_round::TEAMS), word(cup_round::TIES), word(cup_round::NEW_TEAMS)]
    }).collect();
    let outcomes: Vec<u8> = (0..teams).map(|k| read_u8(entry(k) + cup_team_entry::STATUS)).collect();
    knockout(&rounds, &outcomes).into_iter().for_each(tell);
}

unsafe fn club_faults(clubs: &[u32], tell: &dyn Fn(String)) {
    let (more, empty) = repeated(clubs);
    if empty {
        tell("a place without a club".to_string());
    }
    if !more.is_empty() {
        tell(format!("more than once: {}", names(&more)));
    }
}

/// The rows of the competitions of this career that the hub plays; worked out again when the files or the names change.
unsafe fn ours() -> std::sync::Arc<BTreeSet<u32>> {
    type Known = ((u32, u32, i32), std::sync::Arc<BTreeSet<u32>>);
    static OURS: Mutex<Option<Known>> = Mutex::new(None);
    let now = (central_store::generation(), central_names::generation(), read_i32(G_COMP_OBJECT_COUNT));
    let mut known = OURS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, rows)) = known.as_ref().filter(|(of, _)| *of == now) {
        return rows.clone();
    }
    let rows = (0..now.2.max(0) as u32).filter(|row| central::class_of(club_comp_record(*row as u32)).is_some());
    let rows = std::sync::Arc::new(rows.collect::<BTreeSet<_>>());
    *known = Some((now, rows.clone()));
    rows
}

/// Whether a competition is looked at today: the first time, when another season began, once a week, and on the last two
/// days before its country's turnover, for what the season it ends is judged by.
unsafe fn due(row: u32, league: League, past: Option<&Past>) -> bool {
    let today = read_i16(G_CURRENT_DATE) as i32;
    let left = |end: u16| (end as i32 - today).rem_euclid(366);
    past.is_none_or(|p| p.year != league.year()) || (row as i32 + today) % 7 == 0
        || left(read_u16(key_row(exe::key_nation_index_of_comp(league.competition()) as i8 as i32) + key_nation_record::SEASON_END_DAY)) < 2
}

/// Whether the calendar holds this year in memory. The question for a day of another one would swap a block of the calendar
/// for it, and free the fixtures of the block that goes: on 1 January the matches of the day before are not looked at.
unsafe fn year_held(year: u16) -> bool {
    let main = read_usize(G_FIXTURE_MANAGER);
    let other = if main == 0 { 0 } else { read_usize(main + fixture_manager::OTHER_YEAR) }; // whose own is the main one
    [main, other].into_iter().any(|block| block != 0 && read_u16(block + fixture_manager::YEAR) == year)
}

/// The day's check (`central_check::daily`), of `every` competition or of the ones that are `due`.
pub(crate) unsafe fn daily(every: bool) {
    static LAST: Mutex<(u32, BTreeMap<u32, Past>)> = Mutex::new((0, BTreeMap::new()));
    let ours = ours();
    if ours.is_empty() {
        return;
    }
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if last.0 != central_store::generation() {
        *last = (central_store::generation(), BTreeMap::new()); // another career
    }
    for &row in ours.iter() {
        let comp = central_stages::comp_object(row);
        if comp == 0 || !every && !due(row, League(comp), last.1.get(&row)) {
            continue;
        }
        let (league, record) = (League(comp), League(comp).competition().addr());
        let Some(play) = Play::at(comp) else { continue };
        if every && last.1.get(&row).is_none_or(|p| p.year != league.year()) {
            central_season::begins(league);
        }
        let tell = |what: String| central::announce(format!("central invariant: {} in {}: {}", play.id, play.season.year, what));
        if league.comp_type() != comp_type::LEAGUE {
            cup_faults(Cup(comp), play.value("stages.0.rounds").arr().iter().any(|r| r.has("sides")), &tell);
        }
        let held = (0..if league.stages() == 0 { 0 } else { (league.current_stage() as i32 + 1).max(0) as u32 }).map(|k| (k, read_usize(league.stages() + 4 * k)));
        for (k, stage) in held.filter(|(_, s)| *s != 0) {
            let tell = |what: String| tell(format!("stage {}: {}", k, what));
            if League(stage).comp_type() == comp_type::LEAGUE {
                club_faults(&rows(League(stage)).iter().map(|r| r.0).collect::<Vec<_>>(), &tell);
            } else {
                cup_faults(Cup(stage), false, &tell);
            }
        }
        let mut now = Past { year: league.year(), played: Vec::new(), levels: Vec::new() };
        if league.comp_type() != comp_type::LEAGUE {
            last.1.insert(row, now);
            continue;
        }
        for table in tables(league) {
            let list = rows(table);
            let alone = (list.len() == 1) as i32; // a team alone in its group has no match, and its table says one (`decide_by_table`)
            let games = [table.legs() as i32 * (list.len() as i32 - 1) + alone, table.games_per_club() as i32];
            now.played.extend(list.into_iter().map(|(club, played)| (club, played, games)));
        }
        let clubs: Vec<u32> = now.played.iter().map(|r| r.0).collect();
        club_faults(&clubs, &tell);
        // (one that starts when the league beside it ends keeps the table of the season before until that day)
        let old = central_turnover::is_later(record, &play) && central_stages::is_over(league);
        if !play.group_cup() && league.active() != 0 && !old { // (one that rests has no clubs)
            // (a season that another version of the game began has its number of clubs and its groups)
            let others = central_foreign::before(play.id, play.season.year).is_some();
            if !others && clubs.len() != (play.clubs() as usize) && !(play.by_state() && clubs.len() < (play.clubs() as usize)) { // (the clubs of a state may end)
                tell(format!("{} clubs, not {}", clubs.len(), play.clubs()));
            }
            let left: Vec<u32> = central_league::clubs_of(&play.file, &play.season, record).iter().map(|c| c.addr()).filter(|c| !clubs.contains(c)).collect();
            if !others && !left.is_empty() {
                tell(format!("{} clubs of the division are not in the table: {}", left.len(), names(&left)));
            }
            if play.value("rules.league_above").is_null() {
                // (a division in two sections of one level is one object; one whose clubs are chosen every season exchanges none, and
                // one that starts when another ends has its clubs then)
                let counts = |o: u32| !Play::at(o).is_some_and(|p| central_turnover::chosen(&p) || central_turnover::is_later(League(o).competition().addr(), &p));
                let of = |l: &central_turnover::Level| l.held.iter().copied().filter(|o| counts(*o)).collect::<BTreeSet<_>>().into_iter().flat_map(|o| tables(League(o))).flat_map(|t| rows(t)).map(|r| r.0).collect::<Vec<_>>();
                let ladder = central_turnover::ladder(record, &play);
                for (second, first) in central_b_teams::beside(&ladder, read_usize(record + competition::NATION)) {
                    tell(format!("{} is not below its first team, {}", name(second), name(first)));
                }
                now.levels = ladder.iter().map(of).collect();
                let (more, _) = repeated(&now.levels.concat());
                if !more.is_empty() {
                    tell(format!("in two divisions of the ladder: {}", names(&more)));
                }
            }
            let decided = (0..play.stage_count()).any(|k| play.stage(k).is_some_and(|s| s.value("decides").str() == Some("title")));
            let first = || core::iter::once(league).chain(settled(league)).flat_map(|t| (0..rows(t).len()).map(move |k| read_u8(t.table() + ((k * (league_table_row::SIZE as usize)) as u32) + league_table_row::STATUS)));
            let champions = first().filter(|s| *s == table_status::CHAMPIONS).count();
            if champions > 1 && !decided {
                tell(format!("{} champions", champions));
            }
        }
        if let Some(past) = last.1.insert(row, now).filter(|p| p.year != league.year()) {
            let season = |what: String| tell(format!("the season of {}: {}", past.year, what));
            if every {
                let matches = past.played.iter().map(|r| r.1).sum::<i32>() / 2;
                central::announce(format!("central season: {} {}: {} clubs, {} matches in the table; champion {}", play.id, past.year, past.played.len(), matches, name(central_watch::last_champion(record))));
            }
            for (club, played, _) in past.played.iter().filter(|(_, played, games)| !games.contains(played)) {
                season(format!("{} played {} matches, not {}", name(*club), played, past.played[0].2[0]));
            }
            // (a cup without clubs had no edition, and nobody wins one that only gave places in another, by the file of that season)
            let gave = || Play::of(record, past.year as i32).is_some_and(|was| central_teams::for_places(league.addr(), &was));
            if !past.played.is_empty() && play.world().placed_before(row, 0).is_none() && !central_watch::has_champion(record) && !gave() {
                season("no champion".to_string());
            }
            unequal(&past.levels, &last.1[&row].levels).into_iter().for_each(season);
        }
    }
    // the matches of yesterday, played
    let mut day = [0u8; 8];
    let yesterday = exe::date_sub_days(G_CURRENT_DATE, day.as_mut_ptr() as u32, 1);
    if !year_held(read_u16(yesterday + 2)) {
        return;
    }
    let list_of: unsafe extern "stdcall" fn(u32, u32, u32) -> u32 = core::mem::transmute(FN_FIX_MAN_GET_FIXTURE_LIST_FOR_DATE as usize);
    let mut matches: Vec<(u32, u8, bool)> = Vec::new();
    let mut comps: Vec<(u32, u32)> = Vec::new();
    for (slice, group) in (0..3).flat_map(|s| (0..read_u8(G_KEY_NATION_ACTIVE_COUNT) as u32).map(move |g| (s, g))) {
        let list = list_of(yesterday, slice, group);
        let mut node = if list == 0 { 0 } else { Llist(list).head() }; // the game's own cursor stays where it is
        while node != 0 {
            let f = Fixture(read_usize(node));
            if f.home_goals() as u8 as i8 >= 0 && f.category() != 1 { // a friendly gives way
                let hub = ours.contains(&(f.comp_id() as u32));
                matches.extend([(f.home_club().addr(), f.home_side_mark(), hub), (f.away_club().addr(), f.away_side_mark() as u8, hub)]);
                comps.extend([f.home_club().addr(), f.away_club().addr()].map(|c| (c, f.comp_id() as u32)));
            }
            node = read_usize(node + 6);
        }
    }
    // (a season that would not end in time is played in one day)
    let at_once = central_watch::finished_on(read_u16(yesterday + 2) as i32, read_i16(yesterday) as i32);
    let two = if at_once { Vec::new() } else { twice(&matches) };
    if !two.is_empty() {
        let of = |club: u32| comps.iter().filter(|c| c.0 == club).map(|c| central::hub_id_of(c.1).map_or(c.1.to_string(), str::to_string)).collect::<Vec<_>>().join(" and ");
        central::announce(format!("central invariant: two matches on day {} of {}: {} ({})", read_i16(yesterday), read_i16(yesterday + 2), names(&two), of(two[0])));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clubs_of_a_table() {
        assert_eq!(repeated(&[1, 2, 3]), (vec![], false));
        assert_eq!(repeated(&[1, 2, 0, 1, 0]), (vec![1], true));
    }

    #[test]
    fn a_knockout_halves_and_has_one_winner() {
        // 6 clubs: 4 play, 2 wait; the third place between the semi-finals and the final
        let rounds = [[1, 4, 2, 4], [2, 4, 2, 2], [THIRD_PLACE as i32, 2, 1, 0], [3, 2, 1, 0]];
        assert!(knockout(&rounds, &[0; 6]).is_empty());
        assert!(knockout(&rounds, &[0xff, 0xff, 3, 4, 2, 1]).is_empty());
        assert_eq!(knockout(&rounds, &[0xff, 0xff, 3, 4, 1, 1]).len(), 1);
        assert_eq!(knockout(&[[1, 4, 2, 4], [2, 4, 2, 1]], &[0; 5]).len(), 1);
        assert!(knockout(&[[1, 2, 1, 2]], &[1, 1]).is_empty()); // drawn
        assert!(knockout(&[[1, 4, 2, 4]], &[1, 2, 2, 1]).is_empty()); // two play-offs
    }

    #[test]
    fn as_many_up_as_down() {
        let before = [vec![1, 2, 3], vec![4, 5, 6], vec![7, 8]];
        assert!(unequal(&before, &[vec![1, 2, 4], vec![3, 5, 7], vec![6, 9]]).is_empty());
        assert_eq!(unequal(&before, &[vec![1, 2, 9], vec![3, 5, 6], vec![7, 8]]).len(), 1);
        // other sizes: the first level grows by one, and so many more come up from each level below
        assert!(unequal(&before, &[vec![1, 2, 3, 4], vec![5, 6, 7], vec![8, 9]]).is_empty());
        assert_eq!(unequal(&before, &[vec![1, 2, 3, 4], vec![5, 6, 9], vec![7, 8]]).len(), 1);
        assert!(unequal(&before, &[vec![1, 2, 4], vec![3, 5, 7], vec![]]).is_empty()); // nobody plays the last one now
    }

    #[test]
    fn a_club_plays_once_a_day() {
        assert_eq!(twice(&[(1, 1, true), (2, 1, true), (3, 1, false), (1, 1, false)]), [1]);
        assert!(twice(&[(1, 1, true), (1, 0, false), (3, 1, false), (3, 1, false)]).is_empty());
    }
}
