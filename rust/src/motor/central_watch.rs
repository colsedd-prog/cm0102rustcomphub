//! The matches of the competitions the hub plays, watched day by day: what would keep one from ending is put right before
//! the season of its country closes (docs/COMPETITION_FILES.md, "The safeguard"). Where nothing is wrong
//! nothing is written.
//!
//! What the game does, which the repairs stand on:
//! - The matches are copies of 0x4f bytes in the lists of `FIXTURE_MANAGER`: a block for the year, chained with one of
//!   another year (the others wait in a file), and in it a list for each day, slice and active key nation. A match not
//!   played has 0xff goals; one put off by the weather stays as 0xfe, and its copy has another day. `add_fixture` puts one
//!   in and settles the clashes, ten at most in a row: the ones left stay two on a day. `find_new_fixture_date` gives a day.
//! - `set_up_the_day` takes the matches not played of a day and a slice, `play_the_day` plays them all, watched or not, and
//!   gives each result to its competition by `add_result`. It may be called again: a day has no memory of it.
//! - A league ends when every club played `games_per_club`; its day (`league_update_for_date`) then makes the next stage or
//!   closes the season. A cup draws a round from its day on, sets it up once drawn and goes to the next: a round left
//!   behind is never looked at again, and a tie without its match holds the cup for ever.
//! - The season turns over on the end day of the country's row (`dates.setup` for a cup with a day of its own), and only a
//!   competition that is over does: a league that is not holds its whole ladder for a year.

use super::central_gate::language;
use super::central_guard::{broken, mended};
use super::central_play::Play;
use super::*;
use cm0102_central::calendar::days_of;
use cm0102_central::json::{object, Json};
use cm0102_central::lang::Lang;
use cm0102_central::rounds::Day;
use cm0102_central::rules::of_nations;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::AtomicI32;
use std::sync::Mutex;

/// For how many days a stage waits for a competition that has nothing left to play, after the last match of its own.
const PATIENCE: i32 = 10;

/// How many days ahead two matches of a club on one day are looked for: a new day is two days ahead at the least.
const AHEAD: i32 = 7;

/// The last slice of a day.
const EVENING: u8 = 2;

/// The day a season was finished at once, when a club plays more than once (`central_invariants`).
static FINISHED_ON: AtomicI32 = AtomicI32::new(0);

/// Whether the season is closing: no stage waits.
static CLOSING: AtomicBool = AtomicBool::new(false);

/// A match still to be played: where it is, its day (`count`), the row of its competition, the stage and the clubs.
#[derive(Clone)]
struct Game {
    at: u32,
    day: i32,
    row: i32,
    stage: u8,
    sides: [(u32, u8); 2],
    category: u8,
    season: u16,
}

impl Game {
    fn between(&self, clubs: [u32; 2]) -> bool {
        clubs.iter().all(|c| self.sides.iter().any(|s| s.0 == *c))
    }
}

/// A day of the year (from 0) counted from the year 1.
fn count(year: i32, day: i32) -> i32 {
    let y = year - 1;
    365 * y + y / 4 - y / 100 + y / 400 + day
}

/// How many days until a day of the year comes, today included.
fn until(day: i32, (year, today): (i32, i32)) -> i32 {
    if day >= today { day - today } else { count(year + 1, day) - count(year, today) }
}

unsafe fn now() -> (i32, i32) {
    (read_u16(G_CURRENT_DATE_YEAR) as i32, read_i16(G_CURRENT_DATE) as i32)
}

unsafe fn today() -> i32 {
    let (year, day) = now();
    count(year, day)
}

/// The year and the day of the year of a day from today on.
unsafe fn date_of(day: i32) -> (i32, i32) {
    add_days_to_day_year(now(), day - today())
}

/// Whether a season was finished at once on that day.
pub(crate) fn finished_on(year: i32, day: i32) -> bool {
    FINISHED_ON.load(Relaxed) == count(year, day)
}

/// The blocks of the calendar in memory.
unsafe fn blocks() -> Vec<u32> {
    let main = read_usize(G_FIXTURE_MANAGER);
    let other = if main == 0 { 0 } else { read_usize(main + fixture_manager::OTHER_YEAR) };
    [main, other].into_iter().filter(|b| *b != 0).collect()
}

/// The block of a year, from its file when it is not in memory.
unsafe fn block_of(year: i32) -> Option<u32> {
    let main = read_usize(G_FIXTURE_MANAGER);
    if main == 0 || exe::fixture_manager_get_fixture_list(main, year as u32, 0, 0, 0) == 0 {
        return None;
    }
    blocks().into_iter().find(|b| read_u16(b + fixture_manager::YEAR) as i32 == year)
}

/// Every match of a block, by day.
unsafe fn each(block: u32, see: &mut dyn FnMut(Fixture)) {
    let groups = read_i8(G_KEY_NATION_ACTIVE_COUNT).max(0) as u32;
    for lists in (0..366 * 3).map(|slot| read_usize(block + 4 * slot)).filter(|l| *l != 0) {
        for list in (0..groups).map(|g| read_usize(lists + 4 * g)).filter(|l| *l != 0) {
            let mut node = Llist(list).head(); // the game's own cursor stays where it is
            while node != 0 {
                see(Fixture(read_usize(node)));
                node = read_usize(node + 6);
            }
        }
    }
}

/// Every match of the calendar in memory, the ones played too.
pub(crate) unsafe fn each_match(see: &mut dyn FnMut(Fixture)) {
    for block in blocks() {
        each(block, see);
    }
}

/// The matches still to be played, of every competition, by day.
unsafe fn left() -> Vec<Game> {
    let mut out = Vec::new();
    for block in blocks() {
        each(block, &mut |f| if f.home_goals() == -1 {
            let sides = [(f.home_club().addr(), f.home_side_mark()), (f.away_club().addr(), f.away_side_mark() as u8)];
            out.push(Game { at: f.addr(), day: count(f.year() as i32, f.day() as i16 as i32), row: f.comp_id(), stage: f.stage_index(), sides, category: f.category(), season: f.season_year() as u16 });
        });
    }
    out.sort_by_key(|g| g.day);
    out
}

/// Takes the matches still to be played of some competitions, by their rows, out of the calendar in memory; how many.
pub(crate) unsafe fn take_out_of(rows: impl Fn(i32) -> bool) -> u32 {
    left().iter().filter(|g| rows(g.row)).filter(|g| take_out(g).is_some()).count() as u32
}

/// The matches still to be played of a competition.
unsafe fn left_of(row: i32) -> Vec<Game> {
    left().into_iter().filter(|g| g.row == row).collect()
}

/// The tables and the knockouts of a competition that are made: its own, then its stages.
unsafe fn objects(comp: League) -> Vec<u32> {
    let made = if comp.stages() == 0 { 0 } else { (comp.current_stage() as i32 + 1).max(0) as u32 };
    core::iter::once(comp.addr()).chain((0..made).map(|k| read_usize(comp.stages() + 4 * k)).filter(|s| *s != 0)).collect()
}

/// The tables among them.
unsafe fn tables(comp: League) -> Vec<League> {
    objects(comp).into_iter().map(League).filter(|t| t.comp_type() == comp_type::LEAGUE).collect()
}

/// The knockouts among them that have their clubs and are not over.
unsafe fn cups(comp: League) -> Vec<Cup> {
    objects(comp).into_iter().filter(|o| League(*o).comp_type() != comp_type::LEAGUE).map(Cup).filter(|c| in_play(*c)).collect()
}

unsafe fn in_play(cup: Cup) -> bool {
    cup.season_set_up() != 0 && cup.run_by_stages() == 0 && cup.round_table() != 0 && cup.tie_tables() != 0 && cup.team_table() != 0
}

/// The matches each club of a table played.
unsafe fn played(table: League) -> Vec<(u32, i32)> {
    let rows = if table.table() == 0 { 0 } else { table.club_count().max(0) as u32 };
    (0..rows).map(|k| table.table() + k * league_table_row::SIZE).map(|r| (read_usize(r), read_i8(r + league_table_row::PLAYED) as i32)).collect()
}

/// Whether the season is over. The game's own question pays the prizes of a table just played and, with stages to come, does
/// not remember it: it is asked once the day of the league has marked the table.
unsafe fn over(comp: League) -> bool {
    if comp.comp_type() == comp_type::LEAGUE && comp.complete() == 0 {
        return false;
    }
    let complete: unsafe extern "thiscall" fn(u32, u32, u32) -> u8 = core::mem::transmute((read_usize(read_usize(comp.addr()) + comp_vtable::CHECK_COMPLETE)) as usize);
    complete(comp.addr(), 1, 1) != 0
}

unsafe fn name(club: u32) -> String {
    if club == 0 { "?".to_string() } else { central_names::text(club + club::SHORT_NAME) }
}

/// A repair of a competition, in the language of the game.
unsafe fn tell(comp: League, say: impl Fn(Lang, String) -> String) {
    if let Some(play) = Play::at(comp.addr()) {
        mended(&play, say(language(), central_names::text(comp.competition().addr() + competition::NAME)));
    }
}

/// A copy of a match, taken out of the calendar; `None` when it is no longer there: one that moves may move others, and a
/// calendar of another year leaves the memory, so a list of matches grows old at the first change.
unsafe fn take_out(game: &Game) -> Option<[u8; 0x60]> {
    if !left().iter().any(|g| (g.at, g.day, g.row, g.sides) == (game.at, game.day, game.row, game.sides)) {
        return None;
    }
    let mut copy = [0u8; 0x60];
    core::ptr::copy_nonoverlapping(game.at as *const u8, copy.as_mut_ptr(), fixture::SIZE as usize);
    (exe::fixture_manager_remove_fixture(read_usize(G_FIXTURE_MANAGER), copy.as_ptr() as u32) != 0).then_some(copy)
}

/// The first day from one on that is none of those.
fn first_free(from: i32, busy: &BTreeSet<i32>) -> i32 {
    (from..).find(|day| !busy.contains(day)).unwrap_or(from)
}

/// Gives a match the next free day of its clubs, as the game does with one a call-up empties. False when it is no longer
/// where it was.
unsafe fn move_on(game: &Game) -> bool {
    let Some(mut copy) = take_out(game) else { return false };
    let (manager, f) = (read_usize(G_FIXTURE_MANAGER), Fixture(copy.as_mut_ptr() as u32));
    let old = make_date(f.day() as u32, f.year() as u32);
    exe::fixture_manager_find_new_fixture_date(manager, f);
    exe::fixture_manager_add_fixture(manager, f, 1);
    // the game puts up with some matches on the same day, and gives up when the clubs have no day left: the match would move
    // again every day. Then it is for the first day none of the two plays on; and the second match of a tie stays after the first
    let (round, all) = (f.round_number(), left());
    let same = |g: &&Game| (g.row, g.stage) == (game.row, game.stage) && Fixture(g.at).round_number() == round; // (it may have put it on another day than `f` says)
    if let Some(it) = all.iter().filter(same).find(|g| g.sides == game.sides) {
        let theirs = || all.iter().filter(|g| g.at != it.at && g.sides.iter().any(|s| s.0 != 0 && it.sides.contains(s)));
        if theirs().any(|g| g.day == it.day && g.category != match_category::FRIENDLY) {
            let first_leg = theirs().filter(same).filter(|g| g.sides == [game.sides[1], game.sides[0]] && g.day < game.day).map(|g| g.day + 1).max();
            let day = first_free(first_leg.unwrap_or(0).max(today() + 2), &theirs().map(|g| g.day).collect());
            if let Some(mut again) = take_out(it) {
                let slice = Fixture(again.as_ptr() as u32).time_slice();
                put(&mut again, date_of(day), slice);
                core::ptr::copy_nonoverlapping(again.as_ptr(), f.addr() as *mut u8, fixture::SIZE as usize);
            }
        } else {
            core::ptr::copy_nonoverlapping(it.at as *const u8, f.addr() as *mut u8, fixture::SIZE as usize); // the news says the day it is on
        }
    }
    exe::fixture_manager_queue_fixture_moved_news(manager, f, 0u32, old.as_ptr() as u32);
    true
}

/// Puts a match in the list of a day without asking about others.
unsafe fn put(copy: &mut [u8; 0x60], (year, day): (i32, i32), slice: u8) {
    let f = Fixture(copy.as_mut_ptr() as u32);
    f.set_year(year as u16);
    f.set_day(day as u16);
    f.set_time_slice(slice);
    exe::fixture_manager_insert_fixture(read_usize(G_FIXTURE_MANAGER), f);
}

/// The matches of one day to move, by their places in the list: of two of a club, one of them of the hub's, the one of the
/// less important competition, or the second.
fn to_move(day: &[([(u32, u8); 2], bool, i32)]) -> Vec<u32> {
    let mut out: Vec<u32> = Vec::new();
    for (j, b) in day.iter().enumerate() {
        for (i, a) in day[..j].iter().enumerate() {
            if (a.1 || b.1) && a.0.iter().any(|s| s.0 != 0 && b.0.contains(s)) && !out.contains(&(i as u32)) && !out.contains(&(j as u32)) {
                out.push(if a.2 < b.2 { i as u32 } else { j as u32 });
            }
        }
    }
    out
}

/// The pairs of clubs whose matches are missing: `short`, how many each club lacks; `met`, the matches (home, away) the
/// calendar has. The ones who met the least first, at the ground of the one who hosted the other less.
fn missing(short: &[(u32, i32)], met: &[(u32, u32)]) -> Vec<(u32, u32)> {
    let (mut short, mut met, mut out) = (short.to_vec(), met.to_vec(), Vec::new());
    let times = |met: &[(u32, u32)], a: u32, b: u32| met.iter().filter(|m| **m == (a, b)).count();
    loop {
        let lack: Vec<u32> = (0..short.len()).filter(|k| short[*k].1 > 0).map(|x| x as u32).collect();
        let pairs = lack.iter().flat_map(|i| lack.iter().filter(move |j| *j > i).map(move |j| (*i, *j)));
        let Some((i, j)) = pairs.min_by_key(|(i, j)| {
            let (a, b) = (short[*i as usize], short[*j as usize]);
            (times(&met, a.0, b.0) + times(&met, b.0, a.0), -(a.1 + b.1))
        }) else { return out };
        let (a, b) = (short[i as usize].0, short[j as usize].0);
        let pair = if times(&met, a, b) <= times(&met, b, a) { (a, b) } else { (b, a) };
        (short[i as usize].1, short[j as usize].1) = (short[i as usize].1 - 1, short[j as usize].1 - 1);
        met.push(pair);
        out.push(pair);
    }
}

/// The first matches that can be played together: a club once, and its own in their order.
fn first_of_each(games: &[[u32; 2]]) -> Vec<u32> {
    let mut seen = BTreeSet::new();
    (0..games.len()).filter(|k| {
        let free = games[*k].iter().all(|c| !seen.contains(c));
        seen.extend(games[*k]);
        free
    }).map(|x| x as u32).collect()
}

/// How many matches each club of a table lacks in the calendar: the ones of the season, less the played and the ones to
/// come.
unsafe fn short(table: League, row: i32, left: &[Game]) -> Vec<(u32, i32)> {
    if table.complete() != 0 || table.active() == 0 || table.stopped() != 0 || table.round_dates() == 0 || table.round_count() <= 0 || table.games_per_club() < 0 {
        return Vec::new();
    }
    played(table).into_iter().map(|(club, played)| {
        let to_come = left.iter().filter(|g| g.row == row && g.stage == table.stage_index() && g.sides.iter().any(|s| s.0 == club)).count() as i32;
        (club, table.games_per_club() as i32 - played - to_come)
    }).filter(|s| s.1 > 0).collect()
}

/// The matches a table lacks go into the calendar again: on the day of a round none of the two clubs plays in, or the next
/// free one.
unsafe fn mend_table(comp: League, table: League, row: i32, now_left: &[Game]) {
    if short(table, row, now_left).is_empty() {
        return;
    }
    // the table of a stretch of the season, or of a group inside it, counts the matches of the season's own: the game gives
    // it one round, for show
    let play = Play::at(comp.addr());
    let stage = table.stage_index();
    if stage != stage_index::MAIN && play.as_ref().and_then(|p| p.stage(stage as u32)).is_none_or(|s| s.window().is_some() || s.shown_only()) {
        return;
    }
    if stage == stage_index::MAIN && play.as_ref().is_some_and(|p| !p.sum_of().is_empty()) {
        return; // its matches are of the competitions it sums
    }
    let year = now().0;
    // the game has two years of the calendar in memory: of a season with rounds in a third one nothing is missing yet
    let round_year = |r: i16| read_i16(table.round_dates() + r as u32 * league_round_date::SIZE + league_round_date::YEAR_OFFSET) as i32;
    if table.year() as i32 + (0..table.round_count()).map(round_year).max().unwrap_or(0) > year + 1 {
        return;
    }
    block_of(year + 1); // the calendar of the next year may be in its file
    let short = short(table, row, &left());
    if short.is_empty() {
        return;
    }
    let mut season: Vec<[u8; 0x60]> = Vec::new();
    for y in (table.year() as i32).max(year - 1)..=year + 1 {
        let Some(block) = block_of(y) else { continue };
        each(block, &mut |f| if f.comp_id() == row && f.stage_index() == table.stage_index() && f.season_year() as i16 == table.year() && f.home_goals() >= -1 {
            let mut copy = [0u8; 0x60];
            core::ptr::copy_nonoverlapping(f.addr() as *const u8, copy.as_mut_ptr(), fixture::SIZE as usize);
            season.push(copy);
        });
    }
    let Some(mut copy) = season.first().copied() else {
        exe::league_create_fixtures(table); // not one is left
        return tell(comp, |lang, name| match lang {
            Lang::En => format!("{name} had no matches in the calendar: they were made again"),
            Lang::Pt => format!("{name} estava sem partidas no calendário: foram feitas de novo"),
        });
    };
    let (mut met, mut rounds): (Vec<(u32, u32)>, BTreeMap<u32, BTreeSet<i16>>) = Default::default();
    for f in season.iter().map(|c| Fixture(c.as_ptr() as u32)) {
        met.push((f.home_club().addr(), f.away_club().addr()));
        for club in [f.home_club().addr(), f.away_club().addr()] {
            rounds.entry(club).or_default().insert(f.round_number());
        }
    }
    let f = Fixture(copy.as_mut_ptr() as u32);
    let mut found = Vec::new();
    for (home, away) in missing(&short, &met) {
        let row_of = |club: u32| table_row_of_club(table.table(), table.club_count(), club);
        let (Some(a), Some(b)) = (row_of(home), row_of(away)) else { continue };
        let free = |round: &i16| [home, away].iter().all(|c| rounds.get(c).is_none_or(|r| !r.contains(round)));
        let round = (0..table.round_count()).find(free).unwrap_or(table.round_count() - 1);
        for club in [home, away] {
            rounds.entry(club).or_default().insert(round);
        }
        core::ptr::write_bytes((f.addr() + fixture::HOME_GOALS) as *mut u8, 0xff, 10);
        f.set_match_stats_slot(u32::MAX);
        f.set_home_result_mark(result_mark::NONE);
        f.set_away_result_mark(result_mark::NONE);
        f.set_stage(0xff);
        f.set_flags(f.flags() & 0xf0);
        f.set_round_number(round);
        add_league_fixture(table, f, a, b, round as u32 * 0x41, false);
        found.push([home, away]);
    }
    tell_found(comp, &found);
}

/// One notice for all the matches found missing: a calendar may lose a hundred at once.
unsafe fn tell_found(comp: League, found: &[[u32; 2]]) {
    let Some([a, b]) = found.first().map(|clubs| clubs.map(|c| name(c))) else { return };
    tell(comp, |lang, comp| match (lang, found.len()) {
        (Lang::En, 1) => format!("{comp} had lost {a} v {b}: the match is in the calendar again"),
        (Lang::Pt, 1) => format!("{comp} tinha perdido {a} x {b}: a partida voltou ao calendário"),
        (Lang::En, n) => format!("{comp} had lost {n} matches, {a} v {b} the first: they are in the calendar again"),
        (Lang::Pt, n) => format!("{comp} tinha perdido {n} partidas, a primeira {a} x {b}: voltaram ao calendário"),
    });
}

unsafe fn ties(cup: Cup, round: i32) -> i32 {
    read_i16(round_record(cup, round) + cup_round::TIES) as i32
}

/// Whether a round is still to be drawn, with its clubs there.
unsafe fn waits_for_its_draw(cup: Cup, round: i32) -> bool {
    ties(cup, round) > 0 && read_u8(round_tie(cup, round, 0) + cup_tie::FIXTURE_STATE) == 0 && !round_has_open_team(cup, round as u32)
}

/// The day a round is drawn and set up from.
unsafe fn round_day(cup: Cup, round: i32) -> i32 {
    let r = round_record(cup, round);
    count(cup.year() as i32 + read_i8(r + 2) as i32, read_i16(r) as i32)
}

/// Whether the matches of a round are more than so many days from today.
pub(crate) unsafe fn far(cup: Cup, round: i32, days: i32) -> bool {
    let day = round_record(cup, round) + cup_round::DAY;
    count(cup.year() as i32 + read_i8(day + 2) as i32, read_i16(day) as i32) - today() > days
}

/// Moves the day a round is drawn on, or the one of its matches (`at`: `cup_round::DAY`): the day and, after it, the year.
unsafe fn set_round_day(cup: Cup, round: i32, at: u32, day: i32) {
    let ((year, day), r) = (date_of(day), round_record(cup, round) + at);
    write_i16(r, day as i16);
    write_u8(r + 2, (year - cup.year() as i32) as i8 as u8);
}

/// Whether a tie has its outcome: one of its clubs out or placed, or in the round the winner goes to.
unsafe fn decided(cup: Cup, tie: u32) -> bool {
    let of = |tie: u32| [read_i16(tie + cup_tie::HOME_TEAM), read_i16(tie + cup_tie::AWAY_TEAM)];
    let (teams, next) = (of(tie), read_i16(tie + cup_tie::FEEDER_ROUND) as i32);
    teams.iter().any(|t| read_u8(team_entry(cup, *t as i32) + cup_team_entry::STATUS) != 0)
        || read_i16(tie + cup_tie::FEEDER_TIE) != -1 && (0..cup.round_count() as i32).contains(&next)
            && (0..ties(cup, next)).any(|k| of(round_tie(cup, next, k)).iter().any(|t| teams.contains(t)))
}

/// The ties of a knockout that wait for a match the calendar does not have: the round, the tie and its two clubs.
unsafe fn without_match(cup: Cup, row: i32, left: &[Game]) -> Vec<(i32, i32, [u32; 2])> {
    let mut out = Vec::new();
    for round in 0..(cup.current_round() as i8 as i32 + 1).min(cup.round_count() as i32) {
        for k in 0..ties(cup, round) {
            let tie = round_tie(cup, round, k);
            let teams = [read_i16(tie + cup_tie::HOME_TEAM), read_i16(tie + cup_tie::AWAY_TEAM)];
            if read_u8(tie + cup_tie::FIXTURE_STATE) != 3 || teams.contains(&-1) {
                continue;
            }
            let clubs = teams.map(|t| read_usize(team_entry(cup, t as i32)));
            if clubs.contains(&0) || decided(cup, tie) {
                continue;
            }
            let two_legs = read_u8(round_record(cup, round) + cup_round::LEGS) == 2 && read_u8(tie + cup_tie::REPLAYS_PLAYED) == 0;
            let needs = if two_legs && read_u8(tie + cup_tie::NEXT_MATCH) == 0 { 2 } else { 1 };
            if left.iter().filter(|g| g.row == row && g.stage == cup.stage_index() && g.between(clubs)).count() < needs {
                out.push((round, k, clubs));
            }
        }
    }
    out
}

/// A knockout goes on: a round left behind without its draw has it (today, when its day has passed), and a tie without its
/// match has one again.
unsafe fn mend_cup(comp: League, cup: Cup, row: i32, now_left: &[Game]) {
    let (current, rounds, next_draw) = (cup.current_round() as i8 as i32, cup.round_count() as i32, cup.next_draw_round() as i8 as i32);
    // the game draws from `next_draw_round` on and sets up from `current_round` on
    let late = |r: &i32| (*r < current || *r < next_draw && round_day(cup, *r) < today()) && waits_for_its_draw(cup, *r);
    if let Some(round) = (0..(current + 1).min(rounds)).find(late) {
        cup.set_current_round(round as u8);
        cup.set_next_draw_round(cup.next_draw_round().min(round as u8));
        if round_day(cup, round) < today() {
            set_round_day(cup, round, 0, today());
        }
        return tell(comp, |lang, name| match lang {
            Lang::En => format!("{name} went past round {} without its draw: the round is drawn", round + 1),
            Lang::Pt => format!("{name} passou da rodada {} sem sorteio: a rodada é sorteada", round + 1),
        });
    }
    if without_match(cup, row, now_left).is_empty() {
        return;
    }
    block_of(now().0 + 1); // the calendar of the next year may be in its file
    let found = without_match(cup, row, &left());
    for (round, k, clubs) in &found {
        make_match(cup, row, *round, *k, *clubs);
    }
    tell_found(comp, &found.iter().map(|f| f.2).collect::<Vec<_>>());
}

/// The matches a tie still lacks, by the game's own routine, which makes them all: what was played already goes out.
unsafe fn make_match(cup: Cup, row: i32, round: i32, k: i32, clubs: [u32; 2]) {
    let of_tie = || left_of(row).into_iter().filter(|g| g.stage == cup.stage_index() && g.between(clubs)).collect::<Vec<_>>();
    for game in of_tie() {
        take_out(&game);
    }
    exe::cup_create_tie_fixtures(cup, round as u32, k as u32, 0);
    let (tie, record) = (round_tie(cup, round, k), round_record(cup, round));
    let (replays, second) = (read_u8(tie + cup_tie::REPLAYS_PLAYED), read_u8(tie + cup_tie::NEXT_MATCH) != 0);
    if replays == 0 && !second {
        return;
    }
    let two_legs = read_u8(record + cup_round::LEGS) == 2;
    for game in of_tie() {
        let (f, first_leg) = (Fixture(game.at), game.sides[0].0 == clubs[0]);
        if two_legs && first_leg == (replays == 0) {
            take_out(&game);
        } else if replays > 0 {
            // a replay, or the match that decides
            f.set_tie_rules(read_u16(record + if replays > 1 || two_legs { cup_round::LATER_TIE_RULES } else { cup_round::TWO_LEG_TIE_RULES }));
        } else if f.tie_rules() & 0x2010 == 0 {
            f.set_home_aggregate(read_i8(tie + cup_tie::FIRST_MATCH_AWAY_GOALS));
            f.set_away_aggregate(read_i8(tie + cup_tie::FIRST_MATCH_HOME_GOALS));
            apply_round_rules_to_match(cup.addr(), game.at, k);
        }
    }
}

/// The other match of a tie of two legs whose first one was just played, when it is not ahead in the calendar: one that was
/// put off goes past it. It goes to a free day after this one, or is made again when the calendar has none; the log says
/// where it was. Null in a career without the hub, where the game shows its box.
pub(crate) unsafe fn other_leg(cup: Cup, played: Fixture, slot: i32) -> Fixture {
    let (clubs, row, round) = ([played.home_club().addr(), played.away_club().addr()], played.comp_id(), played.round_number());
    let of_tie = || left_of(row).into_iter().filter(|g| g.stage == played.stage_index() && g.sides[0].0 == clubs[1] && g.sides[1].0 == clubs[0] && Fixture(g.at).round_number() == round).collect::<Vec<_>>();
    let (day, there) = (count(played.year() as i32, played.day() as i16 as i32), of_tie());
    let mut of_the_two = Vec::new(); // every match between them, the played too (-1 goals: to be played)
    for block in blocks() {
        each(block, &mut |f| if f.comp_id() == row && clubs.contains(&f.home_club().addr()) && clubs.contains(&f.away_club().addr()) {
            of_the_two.push((f.year(), f.day(), f.time_slice(), f.stage_index() as i8, f.round_number(), name(f.home_club().addr()), f.home_goals()));
        });
    }
    linha(&format!("cup: competition {} stage {} round {}: {} v {} played on day {} of {} and no other match after it; in the calendar: {:?}", row, played.stage_index() as i8, round,
        name(clubs[0]), name(clubs[1]), played.day(), played.year(), of_the_two));
    if !central::any() {
        return Fixture(0);
    }
    match there.first() {
        Some(game) => if let Some(mut copy) = take_out(game) {
            let (manager, f, (year, day)) = (read_usize(G_FIXTURE_MANAGER), Fixture(copy.as_mut_ptr() as u32), date_of(day + 3));
            f.set_year(year as u16);
            f.set_day(day as u16);
            exe::fixture_manager_find_new_fixture_date(manager, f);
            exe::fixture_manager_add_fixture(manager, f, 1);
        },
        None if left_of(row).iter().any(|g| g.stage == played.stage_index() && g.between(clubs)) => {} // (the one just played still counts as to be played)
        None => make_match(cup, row, round as i32, slot, clubs),
    }
    Fixture(of_tie().first().map_or(0, |g| g.at))
}

/// Plays matches today: the game's own match day, one more time.
unsafe fn play(games: &[&Game]) {
    let day = exe::crt_operator_new(0x38);
    if day == 0 {
        return;
    }
    for game in games {
        if let Some(mut copy) = take_out(game) {
            put(&mut copy, now(), EVENING);
        }
    }
    let before = read_usize(G_MATCH_DAY);
    let set_up: unsafe extern "thiscall" fn(u32, u32, u32) -> u32 = core::mem::transmute(start_date_fns::SET_UP_THE_DAY as usize);
    write_usize(G_MATCH_DAY, set_up(day, G_CURRENT_DATE, EVENING as u32));
    start_date_call0(start_date_fns::PLAY_THE_DAY, day);
    start_date_call0(start_date_fns::END_DAY, day);
    exe::crt_operator_delete(day);
    write_usize(G_MATCH_DAY, before);
    FINISHED_ON.store(today(), Relaxed);
}

/// The day of a competition once more, for what the matches just played decide: the next stage, the end of the season. With
/// `next`, the round to come is drawn and set up today.
unsafe fn step(comp: League, next: bool) {
    for cup in if next { cups(comp) } else { Vec::new() } {
        let round = cup.current_round() as i8 as i32;
        if (0..cup.round_count() as i32).contains(&round) {
            set_round_day(cup, round, 0, today());
        }
    }
    let update: unsafe extern "thiscall" fn(u32, u32, u32) -> u32 = core::mem::transmute((read_usize(read_usize(comp.addr()) + comp_vtable::UPDATE_FOR_DATE)) as usize);
    update(comp.addr(), G_CURRENT_DATE, 1);
    if comp.comp_type() == comp_type::LEAGUE {
        write_u32(comp.addr() + league::LAST_UPDATE_DATE, 0); // a league looks at its end once a day
    }
}

/// What changes while a season is being finished.
unsafe fn progress(comp: League, left: u32) -> Vec<i32> {
    let mut out = vec![left as i32, comp.current_stage() as i32, comp.stage_count() as i32, comp.season_closed() as i32];
    out.extend(tables(comp).into_iter().map(|t| played(t).iter().map(|r| r.1).sum::<i32>()));
    for cup in cups(comp) {
        let done = (0..cup.team_count() as i32).filter(|t| read_u8(team_entry(cup, *t) + cup_team_entry::STATUS) != 0).count();
        out.extend([cup.current_round() as i32, done as i32]);
    }
    out
}

/// Ends a season as it is: a table with the matches its clubs have, a knockout where it stands, no stage more. The matches
/// left go out of the calendar: the next season would count them.
unsafe fn cut(comp: League, row: i32) {
    left_of(row).iter().for_each(|g| { take_out(g); });
    for table in tables(comp).into_iter().filter(|t| t.complete() == 0) {
        let fewest = played(table).iter().map(|r| r.1).min().unwrap_or(0);
        table.set_games_per_club(table.games_per_club().min(fewest as i16));
    }
    cups(comp).into_iter().for_each(|cup| cup.set_run_by_stages(1));
    comp.set_stage_count((comp.current_stage() as i32 + 1).max(0) as u32);
}

/// Plays all that is left of a season at once, round by round and stage by stage, until it is over. The first time it may
/// stop before a stage that waits for another competition; the `last` one it ends whatever is left.
unsafe fn finish(comp: League, row: i32, last: bool) {
    let (year, closed) = (comp.year(), comp.season_closed());
    let (mut matches, mut still, mut as_it_was) = (0, 0, false);
    let mut was = Vec::new();
    block_of(now().0 + 1); // the calendar of the next year may be in its file
    // (a cup with a day of its own starts the next season by itself as soon as it is over)
    while still < (if last { 12 } else { 4 }) && !over(comp) && comp.year() == year {
        let mut games = left_of(row);
        if Play::at(comp.addr()).is_some_and(|play| broken("stuck", play.id).is_some()) {
            games.clear(); // a test: nothing left is played
        }
        let is = progress(comp, games.len() as u32);
        still = if is == was { still + 1 } else { 0 }; // (the weather may put matches off)
        was = is;
        if still == 9 {
            as_it_was = true;
            cut(comp, row);
            games.clear();
            if comp.comp_type() != comp_type::LEAGUE {
                crown(comp); // nothing closes a knockout cut short: its next season starts as soon as it is over
            }
        }
        let batch: Vec<&Game> = first_of_each(&games.iter().map(|g| g.sides.map(|s| s.0)).collect::<Vec<_>>()).into_iter().map(|k| &games[k as usize]).collect();
        if !batch.is_empty() {
            matches += batch.len();
            if let Some(play) = Play::at(comp.addr()) {
                for game in &batch {
                    let (year, day) = date_of(game.day);
                    play.log(&format!("{} v {}, of day {day} of {year}, is played at once", name(game.sides[0].0), name(game.sides[1].0)));
                }
            }
            play(&batch);
        }
        step(comp, games.is_empty());
        mend(comp, row, &left());
    }
    let ended = comp.year() != year || over(comp);
    if !ended && !last {
        return;
    }
    tell(comp, |lang, name| match lang {
        Lang::En => format!("{name}: the season would not end in time, and {matches} {} played at once{}", if matches == 1 { "match was" } else { "matches were" }, if !ended { ", and it is not over" } else if as_it_was { ", and it ended as it was" } else { "" }),
        Lang::Pt => format!("{name}: a temporada não acabaria a tempo, e {matches} {} de uma vez{}", if matches == 1 { "jogo foi feito" } else { "jogos foram feitos" }, if !ended { ", e ela não acabou" } else if as_it_was { ", e ela terminou como estava" } else { "" }),
    });
    // (a league with matches between level clubs is closed from its start until they are settled)
    if comp.year() == year && closed == 0 && comp.season_closed() != 0 {
        crown(comp);
    }
}

/// How many days until the season of a competition turns over; `None` for one that is not held or did not begin. A cup whose
/// own days go past the turnover is still being played on it and starts again by itself as soon as it ends (`central_cup::turn`):
/// its time is up some days after the last of them.
unsafe fn days_left(comp: League, play: &Play) -> Option<i32> {
    let league = comp.comp_type() == comp_type::LEAGUE;
    if comp.active() == 0 {
        return None; // (the same field says a cup is set up)
    }
    let day = match central_cup::own_day(play) {
        Some((day, month)) => make_date_dword(day, month - 1, now().0 as u16 as u32, u32::MAX) & 0xffff,
        None => read_u16(key_row(exe::key_nation_index_of_comp(comp.competition()) as i32) + key_nation_record::SEASON_END_DAY) as u32,
    };
    let days = until(day as i32, now());
    let first = central_cup::first_match(comp.addr(), if league { comp.round_dates() } else { Cup(comp.addr()).round_table() }, league)?;
    let first = count(first.0, first.1);
    let left_behind = first < today() + days - 365;
    if (!league || play.group_cup() && !play.is_division()) && (left_behind || days <= 1) {
        let end = days_of(&play.file, play.season.year).last().map(|d| count(d.year(), *d - Day::new(1, 1, d.year())));
        if let Some(end) = end.filter(|end| left_behind || *end > today() + days) {
            return Some(if today() > end + PATIENCE { 0 } else { 366 });
        }
    }
    (first < today() + days).then_some(days)
}

/// Finishes the season of a competition that will not be over when it turns over: on the last day before, unless what is
/// left is for the day itself, and on the day.
unsafe fn close(comp: League, row: i32, last: bool) {
    let Some(days) = Play::at(comp.addr()).and_then(|play| days_left(comp, &play)) else { return };
    if days > 1 || over(comp) {
        return;
    }
    let games = left_of(row);
    let whole = |t: &League| t.complete() != 0 || played(*t).iter().all(|r| r.1 >= t.games_per_club() as i32);
    if games.is_empty() && comp.current_stage() as i32 + 1 >= comp.stage_count() as i32 && cups(comp).is_empty() && tables(comp).iter().all(whole) {
        return; // its own day, after this, closes it
    }
    if days == 1 && !games.is_empty() && games.iter().all(|g| g.day <= today() + 1) {
        return;
    }
    CLOSING.store(last, Relaxed);
    finish(comp, row, last);
    CLOSING.store(false, Relaxed);
}

/// Whether the next stage of a competition still waits for another one: while that one has something to play, and some days
/// more (`None`: for one that never ends), for it closes its table on its own day, after the last match.
pub(crate) unsafe fn waits(comp: League, other: Option<League>) -> bool {
    if CLOSING.load(Relaxed) {
        return false;
    }
    let last_of = |comp: League| tables(comp).iter().map(|t| count(read_u16(t.addr() + league::LAST_RESULT_DATE + 2) as i32, t.last_result_date() as i32)).max().unwrap_or(0);
    let last = last_of(comp).max(other.filter(|other| other.active() != 0).map_or(0, |other| last_of(other)));
    // (between the end of a stage of the other and the next one there is nothing in the calendar)
    let to_come = || other.is_some_and(|other| other.active() != 0
        && (other.current_stage() as i32 + 1 < other.stage_count() as i32 || !left_of(read_i32(other.competition().addr())).is_empty()
            || cups(other).iter().any(|c| (0..c.round_count() as i32).contains(&(c.current_round() as i32)) && round_day(*c, c.current_round() as i32) >= today())));
    if to_come() || (0..PATIENCE).contains(&(today() - last)) {
        return true;
    }
    block_of(now().0 + 1); // what is to come may be in the calendar of the next year, in its file
    if to_come() {
        return true;
    }
    tell(comp, |lang, name| match lang {
        Lang::En => format!("{name} waited for a competition that does not end: it goes on with the table as it is"),
        Lang::Pt => format!("{name} esperava uma competição que não acaba: segue com a tabela como está"),
    });
    false
}

/// What a competition lacks in the calendar.
unsafe fn mend(comp: League, row: i32, left: &[Game]) {
    for table in tables(comp) {
        mend_table(comp, table, row, left);
    }
    for cup in cups(comp) {
        mend_cup(comp, cup, row, left);
    }
}

/// The matches whose day has passed, and the ones of a club on one day soon.
unsafe fn mend_days(ours: &[(i32, League)]) {
    let of = |row: i32| ours.iter().find(|o| o.0 == row).map(|o| o.1);
    let today = today();
    for game in left().iter().filter(|g| g.day < today) {
        let Some(comp) = of(game.row) else { continue };
        if game.season as i16 != comp.year() {
            if let (Some(_), Some(play)) = (take_out(game), Play::at(comp.addr())) {
                play.log(&format!("{} v {}, of a season that is over, leaves the calendar", name(game.sides[0].0), name(game.sides[1].0)));
            }
            continue;
        }
        if !move_on(game) {
            continue;
        }
        tell(comp, |lang, comp| match (lang, name(game.sides[0].0), name(game.sides[1].0)) {
            (Lang::En, a, b) => format!("{comp}: the day of {a} v {b} passed without the match: it has another day"),
            (Lang::Pt, a, b) => format!("{comp}: o dia de {a} x {b} passou sem o jogo: a partida tem outro dia"),
        });
    }
    let mut soon: BTreeMap<i32, Vec<Game>> = BTreeMap::new();
    for game in left().into_iter().filter(|g| (today + 1..=today + AHEAD).contains(&g.day) && g.category != match_category::FRIENDLY) {
        soon.entry(game.day).or_default().push(game);
    }
    // (all is asked before the first one moves)
    let moves: Vec<(Vec<Game>, Vec<u32>)> = soon.into_values().map(|games| {
        let importance = |g: &Game| {
            let f = Fixture(g.at);
            let reputation = if f.competition().is_null() { 0 } else { f.competition().reputation() as i32 };
            reputation + if exe::database_is_national_team(f.home_club()) != 0 { 0x15 } else { 0 }
        };
        let day: Vec<_> = games.iter().map(|g| (g.sides, of(g.row).is_some(), importance(g))).collect();
        let moves = to_move(&day);
        (games, moves)
    }).collect();
    for (games, moves) in &moves {
        for game in moves.iter().map(|k| &games[*k as usize]) {
            // (one that is not the hub's gives way to one that is: the notice is of that one)
            let clash = || games.iter().filter(|g| g.sides.iter().any(|s| game.sides.contains(s))).find_map(|g| of(g.row));
            let Some(comp) = of(game.row).or_else(clash) else { continue };
            if !move_on(game) {
                continue;
            }
            tell(comp, |lang, comp| match (lang, name(game.sides[0].0), name(game.sides[1].0)) {
                (Lang::En, a, b) => format!("{comp}: a club had two matches on the same day. {a} v {b} has a new date"),
                (Lang::Pt, a, b) => format!("{comp}: um clube tinha dois jogos no mesmo dia. {a} x {b} mudou de data"),
            });
        }
    }
}

/// The rows of a competition in the history of the winners: the year and where each is.
unsafe fn history(record: u32) -> Vec<(i32, u32)> {
    let rows = (0..read_i32(G_CLUB_COMP_HISTORY_COUNT).max(0) as u32).map(|k| read_usize(G_CLUB_COMP_HISTORY_TABLE) + k * 0x1a);
    rows.filter(|r| read_usize(r + 4) == record).map(|r| (read_u16(r + 8) as i32, r)).collect()
}

unsafe fn champion_of(row: u32) -> u32 {
    read_usize(row + comp_history_row::CHAMPION)
}

/// The year a season goes on record with. One the hub plays that ended later than its file says (a final put off into January, a
/// season closed on the day of the turnover) has the year of its last day in the file: the next one would be of the same year.
pub(crate) unsafe fn year_on_record(comp: League) -> i32 {
    let ours = central::class_of(comp.competition().addr()).and_then(|_| Play::at(comp.addr()));
    ours.and_then(|play| days_of(&play.file, play.season.year).last().map(|d| d.year())).map_or(now().0, |last| last.min(now().0))
}

/// The row of the season's champion, when the hub plays the competition and it is on record already.
pub(crate) unsafe fn crowned(comp: League) -> Option<u32> {
    central::class_of(comp.competition().addr())?;
    let year = year_on_record(comp);
    history(comp.competition().addr()).into_iter().find(|(of, row)| *of == year && champion_of(*row) != 0).map(|r| r.1)
}

/// Whether the newest year of a competition's history has a champion. The game asks for the first row of that year, and the
/// original's database may have one of its own without any beside the career's: France's third division in 2002.
pub(crate) unsafe fn has_champion(record: u32) -> bool {
    let rows = history(record);
    let newest = rows.iter().map(|r| r.0).max();
    rows.iter().any(|r| Some(r.0) == newest && champion_of(r.1) != 0)
}

/// The last champion a competition's history has, or 0.
pub(crate) unsafe fn last_champion(record: u32) -> u32 {
    history(record).into_iter().filter(|(_, row)| champion_of(*row) != 0).max_by_key(|(year, row)| (*year, read_i32(*row))).map_or(0, |r| champion_of(r.1))
}

/// The newest year of a competition's history (`i32::MIN` for none).
pub(crate) unsafe fn last_year(record: u32) -> i32 {
    history(record).into_iter().map(|r| r.0).max().unwrap_or(i32::MIN)
}

/// The champion of a season just closed goes on record when the closing left none: the leader, or the best of the last stage.
/// ponytail: a row of the database for the same year with a champion hides that the career's is missing.
unsafe fn crown(comp: League) {
    if Play::at(comp.addr()).is_some_and(|play| central_teams::for_places(comp.addr(), &play)) {
        return; // nobody wins it: its places are in another competition
    }
    let (record, year, day) = (comp.competition().addr(), year_on_record(comp), now().1);
    let rows: Vec<u32> = history(record).into_iter().filter(|(y, _)| *y == year || day == 0 && *y == year - 1).map(|r| r.1).collect();
    if central::id_of(record).is_some_and(|id| broken("crown", id).is_some()) {
        rows.iter().for_each(|r| write_usize(r + comp_history_row::CHAMPION, 0)); // a test
    }
    if rows.iter().any(|r| champion_of(*r) != 0) {
        return;
    }
    let mut best = central_stages::best(comp);
    if best.is_empty() && comp.comp_type() != comp_type::LEAGUE {
        // a knockout that ended where it stood: the best of the ones still in
        let cup = Cup(comp.addr());
        best = (0..cup.team_count() as i32).map(|t| team_entry(cup, t)).filter(|e| read_u8(e + cup_team_entry::STATUS) == 0).map(|e| read_usize(e)).filter(|c| *c != 0).collect();
        best.sort_by_key(|c| Reverse(Club(*c).reputation()));
    }
    let mut best = best.into_iter().filter(|c| *c != 0);
    let Some(champion) = best.next() else { return };
    let runner_up = best.find(|c| *c != champion).unwrap_or(0);
    match rows.last().copied() {
        Some(row) => {
            write_usize(row + comp_history_row::CHAMPION, champion);
            write_usize(row + comp_history_row::RUNNER_UP, runner_up);
        }
        None => { exe::comp_util_add_history_record(comp, champion, runner_up, 0u32, 0u32); }
    }
    tell(comp, |lang, comp| match (lang, name(champion)) {
        (Lang::En, club) => format!("{comp} ended without a champion on record: it is {club}"),
        (Lang::Pt, club) => format!("{comp} acabou sem campeão registrado: é {club}"),
    });
}

/// The rounds of a knockout that begin without bookings (`wipe_bookings` of a round): once all of its clubs are known they have theirs
/// wiped, the day after the last match of the round before, whose cards the game judged after its result. The career keeps which
/// ones were done.
unsafe fn wipe_bookings(comp: League) {
    static ASK: Mutex<(u32, Vec<&'static str>)> = Mutex::new((0, Vec::new()));
    let mut ask = ASK.lock().unwrap_or_else(|e| e.into_inner());
    if ask.0 != central_store::generation() {
        let asks = |id: &&'static str| central::file(id).is_some_and(|f| f.text().contains("\"wipe_bookings\""));
        *ask = (central_store::generation(), central_store::edited_keys().into_iter().filter(asks).collect());
    }
    if !central::id_of(comp.competition().addr()).is_some_and(|id| ask.1.contains(&id)) {
        return;
    }
    let Some(play) = Play::at(comp.addr()) else { return };
    let (name, year) = (format!("{}:wiped", play.id), Json::from(play.season.year as i64));
    for cup in cups(comp) {
        for r in 1..cup.round_count() as i32 {
            if central_cup::said(&play, cup, r, |round| round.get("wipe_bookings").bool()).flatten() != Some(true) {
                continue;
            }
            let club = |team: i16| if team < 0 { 0 } else { read_usize(team_entry(cup, team as i32) + cup_team_entry::CLUB) };
            let clubs: Vec<u32> = (0..ties(cup, r)).flat_map(|k| [cup_tie::HOME_TEAM, cup_tie::AWAY_TEAM].map(|side| club(read_i16(round_tie(cup, r, k) + side)))).collect();
            if clubs.is_empty() || clubs.contains(&0) {
                continue;
            }
            let (kept, this) = (central_store::state(&name), Json::from(format!("{}:{r}", cup.stage_index() as i8)));
            let done: Vec<Json> = if kept.get("year") == &year { kept.get("rounds").arr().to_vec() } else { Vec::new() };
            if done.contains(&this) {
                continue;
            }
            central_discipline::wipe(comp, (!of_nations(&play.file)).then_some(&clubs[..]));
            play.log(&format!("stage {}, round {}: the bookings start again for {} clubs", cup.stage_index() as i8, r + 1, clubs.len()));
            central_store::set_state(&name, object([("year", year.clone()), ("rounds", done.into_iter().chain([this]).collect::<Vec<_>>().into())]));
        }
    }
}

/// The day of the watch (`game_update_comps_for_date`), before the one of the competitions.
pub(crate) unsafe fn daily() {
    central_continental::tell_qualifiers();
    static CLOSED: Mutex<(u32, BTreeMap<i32, bool>)> = Mutex::new((0, BTreeMap::new()));
    let ours: Vec<(i32, League)> = (0..read_i32(G_COMP_OBJECT_COUNT).max(0)).map(|row| (row, League(central_stages::comp_object(row as u32))))
        .filter(|(_, comp)| comp.addr() != 0 && central::class_of(comp.competition().addr()).is_some()).collect();
    if ours.is_empty() {
        return;
    }
    mend_days(&ours);
    let mut left_of_each: BTreeMap<i32, Vec<Game>> = BTreeMap::new();
    for game in left() {
        left_of_each.entry(game.row).or_default().push(game);
    }
    for (row, comp) in &ours {
        mend(*comp, *row, left_of_each.get(row).map_or(&[], Vec::as_slice));
    }
    // a stage of one may wait for the end of another: the second time nobody waits
    for last in [false, true] {
        for (row, comp) in &ours {
            close(*comp, *row, last);
        }
    }
    ours.iter().for_each(|(_, comp)| wipe_bookings(*comp));
    let mut closed = CLOSED.lock().unwrap_or_else(|e| e.into_inner());
    if closed.0 != central_store::generation() {
        *closed = (central_store::generation(), BTreeMap::new()); // another career
    }
    for (row, comp) in &ours {
        let now = comp.season_closed() != 0;
        if closed.1.insert(*row, now) == Some(false) && now && comp.club_count() > 0 {
            crown(*comp);
        }
        damage(*comp, *row);
    }
}

/// What a test breaks on purpose (`central_guard::broken`), once for each table and for each round of a knockout: `lost`,
/// one match in so many leaves the calendar; `clash`, so many matches go to a day one of the clubs plays on; `full`, so many matches of
/// one club go to days in a row, the first of them two on the same; `late`, the last so many rounds go to after the end of the season; `nodraw`, a round is left behind. (`stuck`, in `finish`: nothing
/// left at the end is played; `wait`, in `central_stages`; `crown`, below.)
unsafe fn damage(comp: League, row: i32) {
    static DONE: Mutex<BTreeSet<(i32, i16, u8, u8, &str)>> = Mutex::new(BTreeSet::new());
    let Some(id) = central::id_of(comp.competition().addr()) else { return };
    let asked = ["lost", "clash", "late", "nodraw", "full"].map(|what| broken(what, id).map(|n| n.max(1) as u32));
    if asked.iter().all(Option::is_none) {
        return;
    }
    let [lost, clash, late, nodraw, full] = asked;
    let Some(days) = Play::at(comp.addr()).and_then(|play| days_left(comp, &play)) else { return };
    let (today, after) = (today(), today() + days + 10);
    let mut done = DONE.lock().unwrap_or_else(|e| e.into_inner());
    let say = |what: String| linha(&format!("central: {} broken on purpose: {}", id, what));
    for object in objects(comp) {
        let (league, cup) = (League(object), Cup(object));
        let is_cup = league.comp_type() != comp_type::LEAGUE;
        if is_cup && !in_play(cup) {
            continue;
        }
        let round = if is_cup { cup.current_round() } else { 0 };
        let games: Vec<Game> = left_of(row).into_iter().filter(|g| g.stage == league.stage_index()).collect();
        let mut first = |what: &'static str| done.insert((row, comp.year(), league.stage_index(), round, what));
        if let Some(n) = nodraw.filter(|n| is_cup && round as u32 + 1 == *n && waits_for_its_draw(cup, round as i32)) {
            if first("nodraw") {
                cup.set_current_round(round + 1);
                cup.set_next_draw_round(cup.next_draw_round().max(round + 1));
                say(format!("no draw of round {}", n));
            }
        }
        if let Some(n) = late.filter(|_| round == 0 && (is_cup || !games.is_empty())) {
            if first("late") {
                let rounds = if is_cup { cup.round_count() } else { league.round_count() };
                let from = (rounds - n as i16).max(0);
                if is_cup {
                    for r in from..rounds {
                        [0, cup_round::DAY].iter().for_each(|at| set_round_day(cup, r as i32, *at, after + 7 * (r - from) as i32));
                    }
                }
                let moved: Vec<&Game> = games.iter().filter(|g| !is_cup && Fixture(g.at).round_number() >= from).collect();
                for mut copy in moved.into_iter().filter_map(|g| take_out(g)) {
                    let round = Fixture(copy.as_ptr() as u32).round_number() - from;
                    put(&mut copy, date_of(after + 3 * round as i32), 1);
                }
                say(format!("its last {} rounds are late", n));
            }
        } else if let Some(n) = lost.filter(|_| !games.is_empty()) {
            if first("lost") {
                say(format!("{} matches lost", games.iter().step_by(n as usize).filter(|g| take_out(g).is_some()).count()));
            }
        } else if let Some((n, game)) = full.zip(games.iter().find(|g| g.day > today + AHEAD + 1)) {
            if first("full") {
                let (from, club) = (game.day, game.sides[0]);
                let his: Vec<Game> = left().into_iter().filter(|g| g.at != game.at && g.day > from && g.category != match_category::FRIENDLY && g.sides.contains(&club)).take(n as usize).collect();
                for (k, game) in his.iter().enumerate() {
                    if let Some(mut copy) = take_out(game) {
                        put(&mut copy, date_of(from + k as i32), 1);
                    }
                }
                say(format!("{} matches of {} on days in a row", his.len(), name(club.0)));
            }
        } else if let Some(n) = clash.filter(|_| !games.is_empty()) {
            if first("clash") {
                let (all, mut taken) = (left(), Vec::new());
                for game in games.iter().filter(|g| g.day > today + AHEAD + 1).take(n as usize) {
                    let same = |o: &&Game| o.at != game.at && o.day > game.day && !taken.contains(&o.at) && o.category != match_category::FRIENDLY && o.sides.iter().any(|s| game.sides.contains(s));
                    let Some(other) = all.iter().find(same) else { continue };
                    taken.extend([game.at, other.at]);
                    let Some(mut copy) = take_out(other) else { continue };
                    put(&mut copy, date_of(game.day), 1);
                    say(format!("{} v {} on the day of {} v {}", name(other.sides[0].0), name(other.sides[1].0), name(game.sides[0].0), name(game.sides[1].0)));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_days_until_the_turnover() {
        assert_eq!(count(2002, 0) - count(2001, 0), 365);
        assert_eq!(count(2005, 0) - count(2004, 0), 366);
        assert_eq!(until(170, (2002, 169)), 1);
        assert_eq!(until(170, (2002, 170)), 0);
        assert_eq!(until(11, (2001, 364)), 12);
        assert_eq!(until(0, (2004, 365)), 1);
    }

    #[test]
    fn the_less_important_match_moves() {
        let game = |a: u32, b: u32, ours: bool, weight: i32| ([(a, 1), (b, 1)], ours, weight);
        assert_eq!(to_move(&[game(1, 2, true, 10), game(3, 4, true, 10)]), []);
        assert_eq!(to_move(&[game(1, 2, true, 10), game(3, 1, false, 8)]), [1]);
        assert_eq!(to_move(&[game(1, 2, true, 10), game(3, 1, false, 12)]), [0]);
        assert_eq!(to_move(&[game(1, 2, true, 10), game(2, 1, true, 10)]), [1]); // the second
        assert_eq!(to_move(&[game(1, 2, false, 10), game(3, 1, false, 8)]), []); // none is the hub's
        assert_eq!(to_move(&[game(1, 2, true, 1), game(3, 1, true, 8), game(4, 2, true, 8)]), [0]); // one move settles both
        assert_eq!(to_move(&[([(1, 1), (2, 1)], true, 5), ([(1, 0), (3, 0)], true, 5)]), []); // the reserves of the club
        assert_eq!(to_move(&[game(0, 2, true, 1), game(0, 3, true, 8)]), []); // a side without its club is no club
    }

    #[test]
    fn a_match_goes_to_the_first_day_its_clubs_have() {
        assert_eq!(first_free(12, &BTreeSet::new()), 12);
        assert_eq!(first_free(12, &[10, 12, 13, 15].into()), 14);
    }

    #[test]
    fn the_matches_a_table_lacks() {
        // a table of four in one round robin: 1-2 and 3-4 are left out
        let met = [(1, 3), (4, 2), (1, 4), (2, 3)];
        assert_eq!(missing(&[(1, 1), (2, 1), (3, 1), (4, 1)], &met), [(1, 2), (3, 4)]);
        // twice: the ground of the one who hosted the other less
        assert_eq!(missing(&[(1, 1), (2, 1)], &[(1, 2)]), [(2, 1)]);
        assert_eq!(missing(&[(1, 2), (2, 2)], &[]), [(1, 2), (2, 1)]);
        assert_eq!(missing(&[(1, 1)], &met), []); // nobody to play with
    }

    #[test]
    fn a_club_plays_its_matches_in_order() {
        assert_eq!(first_of_each(&[[1, 2], [3, 4], [2, 3], [5, 6], [1, 5]]), [0, 1, 3]);
        assert_eq!(first_of_each(&[[1, 2], [2, 3], [3, 4]]), [0]); // 3 waits for 2
        assert!(first_of_each(&[]).is_empty());
    }
}
