//! A cup the hub plays from its file alone (`"engine": "data"`), as `central_league` does a league: the game's own `Cup`
//! draws, plays, pays and saves it; ours in its table of virtual routines are the destructor, the season's turnover and
//! its day, the rounds, the rules, the home side and the bench of the final. Who enters is the file's `entrants` over the
//! running career, and the rounds take the numbers of the clubs there are.
//!
//! A cup may go on after its own knockout: a table, groups, other knockouts, as the game's own Champions League
//! (`central_stages`). Its first stage is then a qualifying one, and the clubs that enter later wait in the book the game's
//! class keeps (`cup::ENTRANT_BOOK`), which the save has with the stages.

use super::central_play::{give_rounds, source_file, vtable_with, Play};
use super::central_stages as stages;
use super::central_world::entered;
use super::*;
use cm0102_central::entrants::{waiting, who_waits, Entrant};
use cm0102_central::json::{object, Json};
use cm0102_central::pairs;
use cm0102_central::rounds;
use cm0102_central::calendar::{days_of, edition, every, set_up_on};
use std::sync::OnceLock;

/// The most rounds clubs can wait for.
const ROUNDS: u32 = 16;

/// The object: a `Cup`, the eight bytes after it that the news read of the English FA Cup's, zero here, and how many
/// clubs wait for each round (the rounds are asked for after the clubs).
pub(crate) const DATA_CUP_SIZE: u32 = WAITING + 2 * ROUNDS;
const WAITING: u32 = CUP_OBJECT_SIZE + 8;

/// The size of the game's `Cup`.
pub(crate) const CUP_OBJECT_SIZE: u32 = 0xb2;

/// The routines of a `Cup`'s table.
const CUP_SLOTS: u32 = 40;

/// The size of a club's row in the table of teams.
const TEAM: u32 = 6;

/// The routine of a competition's table that lists its clubs.
pub(crate) const COLLECT_CLUB_LIST: u32 = 0x58;

/// The place of a club that comes later from another competition (`sides` of a round), in the list of who enters.
const NOBODY: u32 = u32::MAX;

/// The name of the round of the final.
const FINAL: i16 = 0x96;

unsafe fn vtable() -> u32 {
    static TABLE: OnceLock<u32> = OnceLock::new();
    *TABLE.get_or_init(|| {
        vtable_with(CUP_VTABLE as u32, CUP_SLOTS, &[
            (comp_vtable::SCALAR_DELETING_DESTRUCTOR, delete_data_cup as *const ()),
            (comp_vtable::ADD_RESULT, add_result as *const ()),
            (comp_vtable::START_NEW_SEASON, start_new_season as *const ()),
            (season_pass::VT_ALL_STAGES_COMPLETE, over as *const ()),
            (comp_vtable::UPDATE_FOR_DATE, update_for_date as *const ()),
            (comp_vtable::ADVANCE_STAGE, stages::advance_stage as *const ()),
            (season_pass::VT_SKIP_SEASON_RESET, turns_by_itself as *const ()),
            (comp_vtable::RECORD_SEASON_HONOURS, record_season_honours as *const ()),
            (comp_vtable::CREATE_SCHEDULE, create_schedule as *const ()),
            (comp_vtable::UPDATE_STAFF_RECORDS_FOR_STATUS, update_staff_records as *const ()),
            (stages::BUILD_FATE_NEWS_TEXT, build_fate_news_text as *const ()),
            (COLLECT_CLUB_LIST, central_continental::club_list as *const ()),
            (comp_vtable::COUNTS_FOR_FIXTURE_CLASH, central_continental::counts_for_clash as *const ()),
            (comp_vtable::SET_PREDICTED_POSITIONS, set_predicted_positions as *const ()),
            (comp_vtable::SET_CLUB_PROGRESS, set_club_progress as *const ()),
            (comp_vtable::PAY_STAGE_PRIZE_MONEY, central_points::pay_places as *const ()), // of the tables after its knockout
            (comp_vtable::SET_FIXTURE_SUBSTITUTES, set_fixture_substitutes as *const ()),
            (comp_vtable::SET_UP_RULES, set_up_rules as *const ()),
            (comp_vtable::HAS_HOST_COUNTRY, central_hosts::has_hosts as *const ()),
            (comp_vtable::GET_QUALIFICATION_STATUS, central_teams::expected as *const ()),
            (comp_vtable::GET_QUALIFICATION_STATUS_CHANGE, central_teams::judged as *const ()),
            (central_teams::PLAYS_FOR, central_teams::plays_for as *const ()),
            (cup_vtable::CLUB_IN_HIGHER_DIVISION, club_in_higher_division_of as *const ()),
            (comp_vtable::PAY_STAGE_PRIZE_MONEY, central_points::pay_places as *const ()), // of a table it goes on to
        ])
    })
}

/// The cup at career creation and on a load, as every nation's cup (`construct_nation_cup`).
pub(crate) unsafe extern "thiscall" fn construct_data_cup(this: u32, year: u32, record: u32) -> u32 {
    core::ptr::write_bytes(this as *mut u8, 0, DATA_CUP_SIZE as usize);
    let year = first_year(record, year);
    let discipline = Play::of(record, year as u16 as i16 as i32).map_or(discipline_rule::NONE, |p| p.discipline());
    let made = construct_nation_cup(Cup(this), year, record, &NationCup {
        vtable: vtable(),
        bench: None,
        discipline,
        entrants: collect_first as *const () as u32,
        prize_fund: None,
        late_bench: None,
        zero_fails: false,
        predicted: true,
        source_file: source_file(),
        box_lines: [31, 32, 33],
    });
    if let Some(play) = Play::at(this).filter(|_| Cup(this).stage_count() as i32 > 0) {
        stages::give_places(League(this), &play); // (of a loaded cup too: the save has the stages made)
        stages::start(League(this), &play);
    }
    made
}

/// The year of a competition when the career is made: the career's, or the one of the edition in force of a competition held
/// every so many years (`calendar.cycle`).
pub(crate) unsafe fn first_year(record: u32, year: u32) -> u32 {
    let file = central::id_of(record).and_then(central::file);
    file.filter(|file| every(file) > 1).and_then(|file| edition(&file, today())).map_or(year, |year| year as u32)
}

/// Whether the edition a career finds of a competition held every so many years had begun before it: nobody plays it, and the
/// next one is set up on its day.
pub(crate) unsafe fn under_way(this: u32, rounds: u32, league: bool) -> bool {
    Play::at(this).is_some_and(|play| every(&play.file) > 1) && began(this, rounds, league) != 0
}

/// A day of the game: the year and the day of the year (from 0).
fn as_day((year, day): (i32, i32)) -> rounds::Day {
    rounds::Day::new(1, 1, year).plus(day)
}

pub(crate) unsafe fn today() -> rounds::Day {
    as_day((read_i16(G_CURRENT_DATE_YEAR) as i32, read_i16(G_CURRENT_DATE) as i32))
}

/// Whether the edition a career begins with is not made with it: it is held every year, the day it is set up on (`dates.setup`) is
/// still to come, and until then its file does not find all of its clubs, as the losers of the quarter-finals of a championship of
/// the same year, or a cup whose winner enters ends before that day (the Libertadores of the year for the Intercontinental Cup).
pub(crate) unsafe fn waits_for_its_day(play: &Play) -> bool {
    if every(&play.file) > 1 || own_day(play).is_none() || set_up_on(&play.file, play.season.year).is_none_or(|day| day <= today()) {
        return false;
    }
    let own = |member: &str| play.file.get(member).clone();
    if winner_to_come(play) {
        return true;
    }
    let sources = object([("id", own("id")), ("identity", own("identity")), ("class", own("class")), ("entrants", play.value("entrants").clone())]);
    let no_second_teams = central_b_teams::stay_out(play);
    let out = central_world::second_teams_out(play, no_second_teams);
    let found = |file: &Json| central_world::found(play, file, &out).0.len();
    found(&sources) < found(&play.file) // (the best by reputation complete the cup's own number, which the sources alone do not say)
}

/// Whether the winner of another competition enters, and its edition ends between today and the day this one is set up on.
unsafe fn winner_to_come(play: &Play) -> bool {
    let Some(set_up) = set_up_on(&play.file, play.season.year) else { return false };
    let of_a_final = |s: &&Json| ["winner", "runner_up", "third"].iter().any(|k| s.get(k).bool() == Some(true));
    play.value("entrants").arr().iter().filter(of_a_final).filter_map(|s| central::row_of_ref(s.get("from"))).filter(|row| central::row_of(play.id) != Some(*row)).any(|row| {
        (play.season.year - 1..=play.season.year).filter_map(|year| Play::of(club_comp_record(row), year)).filter_map(|from| days_of(&from.file, from.season.year).last().copied()).any(|end| today() < end && end < set_up)
    })
}

/// The entrants of the edition a career begins with.
unsafe extern "thiscall" fn collect_first(this: u32) -> i32 {
    let waits = Play::at(this).is_some_and(|play| waits_for_its_day(&play));
    if waits {
        Cup(this).set_year(Cup(this).year() - 1); // until its day comes it has the season before, which nobody plays
    }
    central_play::keep_exempt(League(this).competition().addr(), Cup(this).year() as i32);
    let done = collect(this, waits || under_way(this, 0, false) || central_foreign::rests(League(this).competition().addr()));
    central_teams::enter(this);
    done
}

unsafe extern "thiscall" fn collect_entrants(this: u32) -> i32 {
    collect(this, false)
}

/// The rules of the season and the clubs that enter, in the order of the rounds they enter in. With fewer than two there is
/// no edition: the cup is not set up (`cup::SEASON_SET_UP` 0, as the English cups until their day), with no clubs and no
/// rounds, and the next turnover asks again. So it is with one that began before the career (`late`).
unsafe fn collect(this: u32, late: bool) -> i32 {
    let cup = Cup(this);
    let Some(play) = Play::at(this) else { return -1 };
    play.write_rules(this, false);
    central_continental::before_entrants(this, &play);
    let (mut all, notes) = if late { Default::default() } else { entered(&play, central_b_teams::stay_out(&play)) };
    notes.iter().for_each(|why| play.log(why));
    central_foreign::who_enters(&play, League(this).competition().addr(), &mut all);
    let (mut clubs, waits) = who_waits(&play.file, &play.season, all.clone());
    // a place for each club that comes into a round from another competition
    for (round, sides) in play.value("stages.0.rounds").arr().iter().map(|r| r.get("sides").arr().len()).enumerate() {
        clubs.extend(vec![Entrant { club: (NOBODY as usize), class: 0, round }; sides]);
    }
    clubs.sort_by_key(|e| e.round);
    if !clubs.is_empty() {
        let table = play.rounds(false).filter(|t| !t.is_empty());
        // how many of them the rounds take
        let held = |clubs: &[Entrant]| {
            let mut t = table.clone().ok_or(0usize)?;
            rounds::fit(&mut t, clubs.len(), &waiting(clubs))?;
            Ok::<u32, usize>(t.chunks_exact(rounds::CUP_RECORD).map(|r| u16::from_le_bytes([r[cup_round::NEW_TEAMS as usize], r[(cup_round::NEW_TEAMS + 1) as usize]]) as u32).sum())
        };
        if let Ok(held) = held(&clubs) {
            clubs.drain(..clubs.len().saturating_sub(held as usize)); // one without a rival, in a knockout that several win
        } else {
            // too many wait for a round: everyone enters in the first there is, as many as the rounds hold
            clubs.retain(|e| e.club != (NOBODY as usize));
            clubs.iter_mut().for_each(|e| e.round = 0);
            let entered = clubs.len();
            clubs.truncate(held(&clubs).err().unwrap_or(entered as u32 as usize) as usize);
            central_mend::tell(&play, format!("{} had {} clubs, and its rounds do not take them so; {} play it", central_mend::title(&play), entered, clubs.len()),
                format!("{} tinha {} clubes, e as rodadas não os recebem assim; {} a disputam", central_mend::title(&play), entered, clubs.len()));
        }
    }
    let here = clubs.iter().filter(|e| e.club != (NOBODY as usize)).count();
    if here < 2 {
        play.log(&format!("no edition this season: {here} clubs enter"));
        clubs.clear();
    }
    if play.value("stages.0.seeds").str() == Some("ranking") { // (the ones of the lines, otherwise)
        let known = || |e: &&mut Entrant| e.club != (NOBODY as usize);
        let of: Vec<u32> = clubs.iter_mut().filter(known()).map(|e| club_at(e.club as i32).addr()).collect();
        let seeds = central_ranking::seeds(&play, &of);
        clubs.iter_mut().filter(known()).zip(seeds).for_each(|(e, seed)| e.class = seed);
    }
    // (in the order of the list, for `entrant:n`; the ones that wait for a later stage after the last round of this one)
    let last = clubs.iter().filter(|e| e.club != (NOBODY as usize)).map(|e| e.round).max().unwrap_or(0);
    let all: Vec<Entrant> = all.into_iter().filter_map(|e| {
        let waits = !clubs.is_empty() && waits.iter().any(|w| w.club == e.club);
        if waits { Some(Entrant { round: last + 1, ..e }) } else { clubs.iter().find(|c| c.club == e.club).copied() }
    }).collect();
    central_continental::entered(&play, &all.iter().map(|e| (club_at(e.club as i32).addr(), e.round as u8 + 1)).collect::<Vec<_>>());
    cup.set_season_set_up(!clubs.is_empty() as u32);
    let stages = if clubs.is_empty() { 0 } else { play.stage_count() };
    cup.set_stage_count(stages as u32 as u32);
    if stages > 0 || here < clubs.len() {
        write_book(cup, &all, last as u32, stages > 0);
    }
    let table = exe::crt_malloc((clubs.len() * (TEAM as usize)) as u32);
    cup.set_team_table(table);
    if table == 0 {
        show_error_at(source_file(), 34);
        return -1;
    }
    cup.set_team_count(clubs.len() as i16);
    for (k, e) in clubs.iter().enumerate() {
        write_usize(table + TEAM * (k as u32) + cup_team_entry::CLUB, if e.club == (NOBODY as usize) { 0 } else { club_at(e.club as i32).addr() });
        write_u8(table + TEAM * (k as u32) + cup_team_entry::SEED_LEVEL, e.class);
        write_u8(table + TEAM * (k as u32) + cup_team_entry::STATUS, 0);
    }
    let late = waiting(&clubs);
    for r in 0..ROUNDS {
        write_u16(this + WAITING + 2 * r, late.get(r as usize).copied().unwrap_or(0) as u16);
    }
    1
}

/// The book of a cup with later stages, or with clubs that come later: everyone who enters, in the order of the list, with
/// what the page of the seeds says of each (`comp_screens_draw_seedings_tab`): the first seeds wait for a later stage, the
/// second ones for the last round of the first (the seeds, in a cup without `stages`), and the first round's are not there.
unsafe fn write_book(cup: Cup, all: &[Entrant], last: u32, stages: bool) {
    let book = exe::crt_malloc((all.len() * (TEAM as usize)) as u32);
    cup.set_entrant_book(book);
    let held = if book == 0 { 0 } else { all.len() as i16 };
    write_i16(cup.addr() + cup::ENTRANT_COUNT, held);
    write_i16(cup.addr() + cup::ENTRANT_CAPACITY, held);
    for (k, e) in all.iter().enumerate().take(held as u32 as usize) {
        write_usize(book + TEAM * (k as u32), club_at(e.club as i32).addr());
        write_u8(book + TEAM * (k as u32) + 4, match e.round { 0 => 0, r if r > (last as usize) => 7, r if r == (last as usize) => if stages { 8 } else { 3 }, _ => 13 });
        write_u8(book + TEAM * (k as u32) + 5, 0);
    }
}

/// What the file says of a round of a knockout, by its number in the object: with fewer clubs than the file counts on, its first rounds
/// are not there.
pub(crate) unsafe fn said<T>(play: &Play, cup: Cup, round: i32, of: impl FnOnce(&Json) -> T) -> Option<T> {
    let own = |list: &Json| {
        let mut list: Vec<&Json> = list.arr().iter().collect();
        list.sort_by_key(|r| rounds::is_third_place(r));
        list.get(u32::try_from(list.len() as i32 - cup.round_count() as i32 + round).ok()? as usize).copied().map(of)
    };
    match cup.stage_index() {
        stage_index::MAIN => own(play.value("stages.0.rounds")),
        k => play.stage(k as u32).and_then(|stage| own(stage.value("rounds"))),
    }
}

/// The regions a round is drawn in (`regions`); none for a round the game draws.
unsafe fn regions_of(cup: Cup, round: i32) -> Vec<(bool, Vec<u32>)> {
    let play = Some(()).filter(|_| central::of_the_players_file(League(cup.addr()).competition().addr())).and_then(|_| Play::at(cup.addr()));
    play.and_then(|play| said(&play, cup, round, pairs::regions)).unwrap_or_default().into_iter().map(|x| (x.0, x.1.into_iter().map(|x| x as u32).collect::<Vec<_>>())).collect::<Vec<_>>()
}

/// Whether a round has a place whose club is still to be decided, by the replay of a tie before it.
unsafe fn has_an_empty_place(cup: Cup, round: i32) -> bool {
    let ties = read_i16(round_record(cup, round) + cup_round::TIES) as i32;
    (0..ties).any(|k| [cup_tie::HOME_TEAM, cup_tie::AWAY_TEAM].iter().any(|side| read_i16(round_tie(cup, round, k) + side) < 0))
}

/// Whether the draw of a round by region is put off to the next day: a club of it is still to be decided, and its matches are not near.
/// (The game would draw the clubs there are, and give the one that comes later any place left.)
pub(crate) unsafe fn region_waits(cup: Cup, round: u32) -> bool {
    let r = round as i16 as i32;
    !regions_of(cup, r).is_empty() && has_an_empty_place(cup, r) && central_watch::far(cup, r, 2)
}

/// Draws a round by region (`regions` of the round, `cm0102_central::pairs::regional`), by the classes of the clubs too when it is a
/// seeded one (0x400) and without two of a nation in a tie when the draw keeps them apart (4), and puts the teams in the ties with
/// what each brings from the round before. False for a round that the file says nothing of, or with a place still empty: the game
/// draws it.
pub(crate) unsafe fn draw_by_region(cup: Cup, round: u32) -> bool {
    let r = round as i16 as i32;
    let by = regions_of(cup, r);
    if by.is_empty() || has_an_empty_place(cup, r) {
        return false;
    }
    let ties = read_i16(round_record(cup, r) + cup_round::TIES) as i32;
    let mut teams = vec![0u8; (14 * ties.max(0) as u32) as usize]; // the game's entries of a draw: the team, its tie of the round before, its class
    let first = teams.as_mut_ptr() as u32;
    let entry = |k: u32| first + 7 * k;
    let count = take_round_teams(cup.addr(), r, first, |_| {}) as u32;
    let clubs: Vec<Club> = (0..count).map(|k| Club(read_usize(team_entry(cup, read_i16(entry(k)) as i32) + cup_team_entry::CLUB))).collect();
    let at: Vec<Option<(f64, f64)>> = clubs.iter().map(|c| central_turnover::ground(*c)).collect();
    let classes: Vec<u8> = (0..count).map(|k| read_u8(entry(k) + 6)).collect();
    let nations: Vec<u32> = clubs.iter().map(|c| if c.nation().is_null() { u32::MAX } else { read_u32(c.nation().addr()) }).collect();
    let asks = |member: u32, bit: i16| read_i16(round_record(cup, r) + member) & bit != 0;
    let drawn = pairs::regional(&at, &by.iter().map(|(b, l)| (*b, l.iter().map(|x| *x as usize).collect())).collect::<Vec<(bool, Vec<usize>)>>(), asks(cup_round::TIE_RULES, tie_rules::SEEDED_DRAW).then_some(&classes[..]), asks(cup_round::DRAW_RULES, draw_rules::SEPARATE_NATIONS).then_some(&nations[..]),
        &pairs::dice(exe::utils_random(pairs::FIRST as i32) as u32 as usize));
    for (tie, [home, away]) in drawn.into_iter().enumerate() {
        place_team_in_tie(cup.addr(), r, round, entry(home as u32), tie as i32, true);
        place_team_in_tie(cup.addr(), r, round, entry(away as u32), tie as i32, false);
    }
    if let Some(play) = Play::at(cup.addr()) {
        play.log(&format!("round {}: {} ties drawn by region", r + 1, ties));
    }
    true
}

/// The rules and the rounds of a new season, after its clubs.
unsafe extern "thiscall" fn set_up_rules(this: u32) -> i32 {
    let Some(play) = Play::at(this) else { return -1 };
    play.write_rules(this, false);
    Cup(this).set_round_table(cup_rounds(this));
    if Cup(this).round_table() == 0 { -1 } else { 1 }
}

/// The rounds of the cup's own knockout (stage −1): the ones the season was set up with, or the file's with the numbers of
/// the clubs that have just entered. The ones of a later stage are the file's.
unsafe extern "thiscall" fn create_schedule(this: u32, stage: u32, rounds: *mut i16, label: *mut i16, of_league: *mut i32) -> u32 {
    if stage as u8 != 0xff {
        return central_groups::create_schedule(this, stage, rounds, label, of_league);
    }
    let cup = Cup(this);
    let Some(play) = Play::at(this) else { return 0 };
    if !of_league.is_null() {
        *of_league = 0;
    }
    *label = play.value("table.label").int().unwrap_or(0) as i16;
    if cup.round_table() != 0 {
        let own = core::slice::from_raw_parts(cup.round_table() as *const u8, (cup.round_count().max(0) as u32 * (rounds::CUP_RECORD as u32)) as usize);
        return give_rounds(own, rounds::CUP_RECORD as u32, rounds);
    }
    if cup.season_set_up() == 0 {
        return give_rounds(&[], rounds::CUP_RECORD as u32, rounds);
    }
    let Some(mut table) = play.rounds(false) else { return 0 };
    let late: Vec<u32> = (0..ROUNDS).map(|r| read_u16(this + WAITING + 2 * r) as u32).collect();
    if let Err(most) = rounds::fit(&mut table, cup.team_count().max(0) as u32 as usize, &late.iter().map(|x| *x as usize).collect::<Vec<_>>()) {
        play.log(&format!("{} clubs, the rounds hold {}", cup.team_count(), most));
        return 0;
    }
    if play.value("stages.0.rounds").arr().first().is_some_and(|r| r.get("home").str() == Some("drawn")) {
        let venue = 0x200u32 << exe::utils_random(6);
        table[cup_round::VENUE_VALUE as usize..(cup_round::VENUE_VALUE + 4) as usize].copy_from_slice(&venue.to_le_bytes());
    }
    give_rounds(&table, rounds::CUP_RECORD as u32, rounds)
}

/// The turnover of the season, as every national cup's; the later stages of the old one go before, and the ones of the new
/// one that begin with it come after.
unsafe extern "thiscall" fn start_new_season(this: u32) -> u32 {
    central_season::ended(League(this));
    let cup = Cup(this);
    central_play::keep_exempt(League(this).competition().addr(), cup.year() as i32 + years(this) as i32);
    stages::drop_stages(League(this));
    if cup.entrant_book() != 0 {
        exe::crt_free(cup.entrant_book());
        cup.set_entrant_book(0);
        write_i16(this + cup::ENTRANT_COUNT, 0);
        write_i16(this + cup::ENTRANT_CAPACITY, 0);
    }
    let done = start_new_cup_season(cup, collect_entrants as *const () as u32, source_file(), [41, 42, 43], years(this), "hub cup turnover");
    if let Some(play) = Play::at(this).filter(|_| cup.stage_count() as i32 > 0) {
        stages::give_places(League(this), &play);
        stages::start(League(this), &play);
    }
    central_teams::enter(this);
    done
}

/// How many years the next edition of a competition comes after this one.
pub(crate) unsafe fn years(this: u32) -> i16 {
    Play::at(this).map_or(1, |play| every(&play.file)) as i16
}

/// Whether the season is over: one without an edition, when its first match would have been.
unsafe extern "thiscall" fn over(this: u32) -> u8 {
    if Cup(this).season_set_up() == 0 { began(this, 0, false) } else { all_stages_complete(this) }
}

/// The year and the day of the year of the season's first match: of the game's `rounds` (0 for none) or else of the
/// file's. `None` when the file has none that can be read.
pub(crate) unsafe fn first_match(this: u32, rounds: u32, league: bool) -> Option<(i32, i32)> {
    let mut of_file = Vec::new();
    let at = if rounds == 0 {
        let play = Play::at(this)?;
        of_file.extend(rounds::table(&play.file, -1, &play.season, league).ok()??);
        if of_file.is_empty() {
            return None;
        }
        of_file.as_ptr() as u32
    } else {
        rounds
    };
    let (years, day) = if league {
        (read_i16(at + league_round_date::YEAR_OFFSET), read_i16(at + league_round_date::DAY))
    } else {
        (read_i8(at + cup_round::YEAR_OFFSET) as i16, read_i16(at + cup_round::DAY))
    };
    Some((Cup(this).year() as i32 + years as i32, day as i32))
}

/// Whether the day of the first match of a season without an edition is behind: until then it is the season that comes, and
/// a turnover would leave it out (a career runs from 1 January 2001: the nations' turnovers of that year find the cups of
/// the season it starts with). A file without rounds that can be read holds nothing back.
pub(crate) unsafe fn began(this: u32, rounds: u32, league: bool) -> u8 {
    first_match(this, rounds, league).is_none_or(|first| first < (read_i16(G_CURRENT_DATE_YEAR) as i32, read_i16(G_CURRENT_DATE) as i32)) as u8
}

/// The day and the month (from 1) the new edition is set up on, when it is not the nation's turnover: `dates.setup`, or the
/// day of its draw (`dates.draw`), which the screen of the competition tells from the other one on.
pub(crate) fn own_day(play: &Play) -> Option<(u32, u32)> {
    if of_the_nation(play) {
        return None; // the turnover of its ladder is its own
    }
    day_of(play.value("dates.draw")).or_else(|| set_up(play))
}

/// The day of `dates.setup`; none when it comes after the first match of the season it would make: the editor wrote so in the cup of a new
/// country made by the rules of some others (Argentina's), and the next edition began the evening of the final. The nation's turnover makes it.
fn set_up(play: &Play) -> Option<(u32, u32)> {
    let day = day_of(play.value("dates.setup"))?;
    let after_it = || {
        let first = days_of(&play.file, play.season.year).first().copied()?;
        let written = unsafe { make_date_dword(day.0, day.1 - 1, play.season.year as u32, 0xffff_ffff) as u16 as i32 };
        Some(((first - as_day((play.season.year, written))) as i64).rem_euclid(365)) // (a match goes to its weekday, up to three days before the written one)
    };
    // (asked twice a day of each cup: worked out once for each season)
    static SEASONS: std::sync::Mutex<(u32, Vec<(String, i32, bool)>)> = std::sync::Mutex::new((0, Vec::new()));
    let (id, year) = (play.file.get("id").str().unwrap_or(""), play.season.year);
    let mut seasons = SEASONS.lock().unwrap_or_else(|e| e.into_inner());
    if seasons.0 != central_store::generation() {
        *seasons = (central_store::generation(), Vec::new());
    }
    let known = seasons.1.iter().find(|x| x.0 == id && x.1 == year).map(|x| x.2);
    let holds = known.unwrap_or_else(|| {
        let holds = every(&play.file) != 1 || !after_it().is_some_and(|days| (340..=361).contains(&days));
        seasons.1.retain(|x| x.0 != id || x.1 + 1 >= year);
        seasons.1.push((id.to_string(), year, holds));
        holds
    });
    Some(day).filter(|_| holds)
}

/// Whether the season of a competition turns over with its nation, whatever its `dates.setup`: a league always, and what is a level of a
/// ladder. (The editor wrote in new leagues the first day of the nation's season, which in some nations comes after the first round.)
fn of_the_nation(play: &Play) -> bool {
    play.is_division() || play.file.at("class.type").str() == Some("league")
}

/// The day and the month (from 1) of a date of a file.
pub(crate) fn day_of(date: &Json) -> Option<(u32, u32)> {
    let (day, month) = date.str()?.split_once('/')?;
    Some((day.parse().ok()?, month.parse().ok()?)).filter(|(day, month)| (1..=31).contains(day) && (1..=12).contains(month))
}

/// Whether the edition of a cup is the last one's and the next only waits for its draw: the day it is set up on came.
pub(crate) unsafe fn waits_for_draw(this: u32, play: &Play) -> bool {
    if central::class_of(League(this).competition().addr()).is_none() || bra_nat_first_call_virtual_no_args(this, season_pass::VT_ALL_STAGES_COMPLETE) as u8 == 0 {
        return false;
    }
    let league = League(this).comp_type() == comp_type::LEAGUE;
    let rounds = if league { League(this).round_dates() } else if Cup(this).season_set_up() != 0 { Cup(this).round_table() } else { 0 };
    let since = set_up(play).filter(|_| !of_the_nation(play)).map_or_else(|| last_turnover(League(this).competition(), G_CURRENT_DATE), |day| last_own_day(day, G_CURRENT_DATE));
    first_match(this, rounds, league).is_some_and(|first| first < since)
}

/// The day of the year and the year a day and a month (from 1) come next, today not included.
pub(crate) unsafe fn next_time((day, month): (u32, u32)) -> (u16, u16) {
    let (now, year) = (read_i16(G_CURRENT_DATE), read_u16(G_CURRENT_DATE_YEAR));
    let at = |year: u16| make_date_dword(day, month - 1, year as u32, 0xffff_ffff) as u16;
    if at(year) as i16 > now { (at(year), year) } else { (at(year + 1), year + 1) }
}

/// Whether the season's pass of the nation leaves the cup alone. The pass asks only a cup that is over, and does the rest
/// of a turnover itself: the cards of the disciplinary rule start again here, for a cup may have a rule of its own (Spain's).
pub(crate) unsafe extern "thiscall" fn turns_by_itself(this: u32) -> u32 {
    if Play::at(this).is_none_or(|play| own_day(&play).is_none()) {
        return 0;
    }
    let cards: unsafe extern "thiscall" fn(u32, u32) = core::mem::transmute(season_pass::FN_DISCIPLINE_NEW_SEASON as usize);
    cards(read_usize(G_DISCIPLINE), League(this).competition().addr());
    1
}

/// Starts the new season of a cup that is over, when it is not the nation's turnover that does: on the cup's own day
/// (`dates.setup`) or, when that day or the nation's came with the cup still being played, which left it behind, as soon
/// as it ends. One held every so many years waits for the day of its next edition. `rounds`: the season's in the game's
/// memory, a league's or a cup's (0 for none).
pub(crate) unsafe fn turn(this: u32, today: u32, stage: u32, rounds: u32, league: bool, start: unsafe extern "thiscall" fn(u32) -> u32) {
    if stage as u8 == 0 || bra_nat_first_call_virtual_no_args(this, season_pass::VT_ALL_STAGES_COMPLETE) as u8 == 0 {
        return;
    }
    let Some(play) = Play::at(this) else { return };
    let last = own_day(&play).map_or_else(|| last_turnover(League(this).competition(), today), |day| last_own_day(day, today));
    let now = (read_i16(today + 2) as i32, read_i16(today) as i32);
    let on_the_day = last == now;
    if due(this, &play, today, rounds, league) {
        if own_day(&play).is_some() && has_time(this, &play) && (as_day(now) - as_day(last) < 4 && waits_for_a_place(this, &play) || after_a_greater_one(this, &play, today)) {
            return;
        }
        if !on_the_day {
            play.log("a new season: its day came with this one, or one its clubs come from, still being played");
        }
        central_discipline::own_season(this); // the cards that count in it alone; a rule it shares is in the season of the leagues that do
        start(this);
    }
}

/// Whether the season of a cup that is over is to begin again today.
unsafe fn due(this: u32, play: &Play, today: u32, rounds: u32, league: bool) -> bool {
    let last = own_day(play).map_or_else(|| last_turnover(League(this).competition(), today), |day| last_own_day(day, today));
    let now = (read_i16(today + 2) as i32, read_i16(today) as i32);
    let on_the_day = last == now;
    match every(&play.file) {
        // the turnover the season was made at is before its first match
        // (on a day of its own up to three days before it: the match goes to its weekday)
        1 if own_day(&play).is_some() => first_match(this, rounds, league).map_or(on_the_day, |first| as_day(last) - as_day(first) > 3),
        1 => first_match(this, rounds, league).map_or(on_the_day, |first| first < last),
        // (no edition is set up two years before its own)
        years => play.season.year + years < now.0 + 2 && set_up_on(&play.file, play.season.year + years).is_some_and(|day| day <= as_day(now)),
    }
}

/// Whether the next edition of a cup may still wait: until the day before its first match.
unsafe fn has_time(this: u32, play: &Play) -> bool {
    Play::of(League(this).competition().addr(), play.season.year + every(&play.file)).is_some_and(|next| days_of(&next.file, next.season.year).first().is_some_and(|first| *first > today().plus(1)))
}

/// Whether another cup of the same confederation, whose day comes before this one's, has still to be made: the cups that take their clubs out of one
/// another's (`mark`) are always made in the order of their days, and the Sudamericana never chooses before the Libertadores, however long that one waits.
unsafe fn after_a_greater_one(this: u32, play: &Play, today: u32) -> bool {
    let marks = |p: &Play| !matches!(p.value("mark"), Json::Null | Json::Bool(false));
    let (confederation, Some(day)) = (play.value("identity.confederation"), own_day(play)) else { return false };
    if !marks(play) || confederation.is_null() {
        return false;
    }
    let own = as_day(last_own_day(day, today));
    central_store::comp_ids().into_iter().filter_map(|id| central::row_of(id)).map(|row| stages::comp_object(row)).filter(|other| *other != 0 && *other != this && League(*other).active() != 0).any(|other| {
        let Some(greater) = Play::at(other).filter(|p| marks(p) && p.value("identity.confederation") == confederation) else { return false };
        let Some(before) = own_day(&greater).map(|day| own - as_day(last_own_day(day, today))) else { return false };
        let league = League(other).comp_type() == comp_type::LEAGUE;
        let rounds = if league { League(other).round_dates() } else if Cup(other).season_set_up() != 0 { Cup(other).round_table() } else { 0 };
        (1..=30).contains(&before) && bra_nat_first_call_virtual_no_args(other, season_pass::VT_ALL_STAGES_COMPLETE) as u8 != 0 && due(other, &greater, today, rounds, league)
    })
}

/// Whether the next edition waits for a place its clubs come from (`places`, or the winner of a cup), of a competition still being played: the days of a file are
/// the ones of one year, and in another a match goes to its weekday, up to three days later. Not past the day before its own first match, nor for
/// a cup that has only begun: the Libertadores of January would wait for the Brazilian Cup of November, and the Sudamericana would choose first.
unsafe fn waits_for_a_place(this: u32, play: &Play) -> bool {
    let Some(next) = Play::of(League(this).competition().addr(), play.season.year + every(&play.file)) else { return false };
    let sources = next.value("entrants").arr();
    let playing = |s: &Json| {
        let of_a_final = ["winner", "runner_up"].iter().any(|k| s.get(k).bool() == Some(true));
        let cup = s.get("from").str().filter(|_| of_a_final).and_then(|id| central::row_of(id)).map_or(0, |row| stages::comp_object(row));
        let ends_soon = || Play::at(cup).is_some_and(|p| days_of(&p.file, p.season.year).last().is_some_and(|last| *last <= today().plus(3)));
        cup != 0 && ends_soon() && League(cup).comp_type() != comp_type::LEAGUE && League(cup).active() != 0 && bra_nat_first_call_virtual_no_args(cup, season_pass::VT_ALL_STAGES_COMPLETE) as u8 == 0
    };
    sources.iter().flat_map(|s| s.get("places").arr()).filter_map(Json::str).any(|name| stages::known(name).is_some_and(|(_, known)| !known)) || sources.iter().any(playing)
}

/// The year and the day of the year of the last time a day and a month (from 1) came, today included.
unsafe fn last_own_day((day, month): (u32, u32), today: u32) -> (i32, i32) {
    let (now, year) = (read_i16(today) as i32, read_i16(today + 2) as i32);
    let at = |year: i32| {
        let date = make_date_dword(day, month - 1, year as u16 as u32, 0xffff_ffff);
        ((date >> 16) as i32, (date & 0xffff) as i32)
    };
    if at(year) <= (year, now) { at(year) } else { at(year - 1) }
}

/// The year and the day of the year of the last turnover of a competition's nation (or continent) before today.
unsafe fn last_turnover(record: Competition, today: u32) -> (i32, i32) {
    let day = read_u16(key_row(exe::key_nation_index_of_comp(record) as i32) + key_nation_record::SEASON_END_DAY) as i32;
    let (now, year) = (read_i16(today) as i32, read_i16(today + 2) as i32);
    (if day < now { year } else { year - 1 }, day)
}

/// The day of the cup, after its turnover when it is not the nation's and with the clubs that come today from other cups.
unsafe extern "thiscall" fn update_for_date(this: u32, today: u32, stage: u32) -> u32 {
    let rounds = if Cup(this).season_set_up() != 0 { Cup(this).round_table() } else { 0 };
    turn(this, today, stage, rounds, false, start_new_season);
    if let Some(play) = Play::at(this).filter(|play| Cup(this).season_set_up() != 0 && play.value("stages.0.rounds").arr().iter().any(|r| r.has("sides"))) {
        stages::take_late(Cup(this), &play);
    }
    if let Some(play) = Play::at(this).filter(|play| Cup(this).season_set_up() != 0 && play.stage_count() > 0) {
        stages::make_early(League(this), &play);
    }
    stages::back_in_order(League(this));
    exe::cup_update_for_date(this, today, stage)
}

/// A result: what it gives the nations and the clubs, then the tie or the stage it is of.
unsafe extern "thiscall" fn add_result(this: u32, fixture: u32, a2: u32) -> i32 {
    central_continental::result(this, fixture);
    if fixture != 0 && Fixture(fixture).stage_index() != stage_index::MAIN {
        central_order::count(League(this), Fixture(fixture).stage_index() as i8 as i32, Fixture(fixture), a2 as u32); // (of a later stage)
    }
    cup_process_fixture(this, fixture, a2)
}

/// The records of the people of a club that goes through or out.
unsafe extern "thiscall" fn update_staff_records(this: u32, club: u32, outcome: u32, stage: u32, left: u32, game: u32, last: u32) -> u32 {
    if central_teams::decided(this, club, outcome, stage, game, last) {
        return 0;
    }
    let play = Play::at(this);
    if let Some(play) = &play {
        central_continental::decided(this, play, club, outcome, stage);
    }
    match play.filter(|play| play.stage_count() > 0) {
        Some(play) => central_continental::stage_records(this, &play, club, outcome, stage, game, last),
        None => cup_update_staff_records_for_status(this, club, outcome, stage, left, game, last),
    }
}

/// What the news say of a club: in a cup of several stages, what the one it is in decided.
#[allow(clippy::too_many_arguments)]
unsafe extern "thiscall" fn build_fate_news_text(this: u32, club_id: u32, outcome: u32, stage: u32, a4: u32, a5: u32, a6: u32, _division: u32, a8: u32, news: u32, text: u32) {
    if central_teams::said(this, club_id, outcome, stage, a4, news, text) {
        return;
    }
    match Play::at(this).filter(|play| play.stage_count() > 0) {
        Some(play) => central_continental::stage_news(this, &play, club_id, outcome, stage, [a4, a5, a6, a8], news, text),
        None => exe::comp_build_fate_news_text(this, club_id, outcome, stage as i32, a4, a5 as u32, a6, 0, a8, news, text),
    }
}

/// The places the press expects: by the rounds of the knockout, or, in a cup of several stages, everyone who entered by
/// strength, each its own place.
unsafe extern "thiscall" fn set_predicted_positions(this: u32) {
    let cup = League(this);
    let mut clubs = if cup.stage_count() as i32 > 0 { central_groups::book(cup) } else { Vec::new() };
    if clubs.is_empty() || cup.comp_stats() == 0 {
        exe::cup_rank_teams(this);
        return;
    }
    let legends = opt_legends::alone();
    if legends {
        clubs.sort_by_key(|c| core::cmp::Reverse(Club(*c).reputation()));
    } else {
        exe::comp_util_sort_clubs_by_strength(clubs.as_mut_ptr() as u32, clubs.len() as i32);
    }
    let groups = cup.stage_count() as u32 - 1;
    for (k, club) in clubs.into_iter().enumerate() {
        let place = if legends { opt_legends::expected(k as u32, groups) } else { (k + 1).min(255) as u32 };
        exe::comp_stats_set_club_final_position(cup.comp_stats(), club, place);
    }
}

/// How far a club is and may still go: in a cup of several stages, counted in the whole of it.
unsafe extern "thiscall" fn set_club_progress(this: u32, club: u32, stage: u32, current: u32, best: u32, worst: u32) {
    let play = Play::at(this).filter(|play| play.stage_count() > 0);
    if stage as u8 as i8 >= 0 && play.as_ref().is_some_and(|play| play.stage(stage as u8 as u32).is_some_and(|s| s.shown_only())) {
        return; // the table it is inside says it
    }
    if play.is_some() && opt_legends::alone() {
        if let Some([current, best, worst]) = opt_legends::progress(League(this).stage_count() as u32 - 1, stage as u8 as i8 as i32, [current, best, worst]) {
            comp_set_club_progress(this, club, stage, current, best, worst);
        }
        return;
    }
    let [current, best, worst] = play.map_or([current, best, worst], |play| central_continental::progress(&play, stage, [current, best, worst]));
    comp_set_club_progress(this, club, stage, current, best, worst)
}

/// The honours of the season; then an edition of national teams is closed. Nobody wins one that only gives places in another.
unsafe extern "thiscall" fn record_season_honours(this: u32) -> u32 {
    let done = if Play::at(this).is_some_and(|play| central_teams::for_places(this, &play)) { 0 } else { honours(this) };
    central_continental::closed(this);
    central_teams::close(this);
    done
}

/// The last stage's honours, or its own knockout's.
unsafe fn honours(this: u32) -> u32 {
    let (cup, own) = (League(this), read_usize(CUP_VTABLE as u32 + comp_vtable::RECORD_SEASON_HONOURS));
    let last = cup.stage_count() as i32 - 1;
    if last < 0 || cup.current_stage() as i32 != last {
        let own: unsafe extern "thiscall" fn(u32) -> u32 = core::mem::transmute(own as usize);
        return own(this);
    }
    let stage = read_usize(cup.stages() + 4 * last as u32);
    if stage != 0 && League(stage).comp_type() != comp_type::LEAGUE {
        return bra_nat_first_call_virtual_no_args(stage, comp_vtable::RECORD_SEASON_HONOURS) as u32;
    }
    let clubs = stages::best(cup);
    exe::comp_util_add_history_record(cup, clubs.first().copied().unwrap_or(0), clubs.get(1).copied().unwrap_or(0), 0u32, 0u32)
}

/// Who plays at home when the round asks for the divisions: the club of the lower one. With `"home": "lower_division_at_home"`
/// as the nation's own cup: in France only two divisions down, in Germany only the ones from outside the two Bundesligas.
unsafe extern "thiscall" fn club_in_higher_division_of(this: u32, a: u32, b: u32) -> u32 {
    let own = Play::at(this).filter(|p| p.value("class.modes.home").str() == Some("lower_division_at_home"));
    match own.as_ref().and_then(|p| p.value("identity.nation").str()) {
        Some("fra") => fra_cup_club_in_higher_division(this, a, b),
        Some("ger") => ger_cup_club_in_higher_division(this, a, b),
        _ => club_in_higher_division(this, a, b),
    }
}

/// The bench of a match: the competition's, or the file's own for the final (`rules.final_bench`, `rules.final_subs`).
unsafe extern "thiscall" fn set_fixture_substitutes(this: u32, fixture: u32) {
    comp_set_fixture_substitutes(this, fixture);
    let fixture = Fixture(fixture);
    let Some(play) = Play::at(this).filter(|_| fixture.round_name() == FINAL) else { return };
    let mut rules = fixture.squad_rules();
    for (member, shift) in [("rules.final_bench", 0), ("rules.final_subs", 4)] {
        if let Some(n) = play.value(member).int() {
            rules = rules & !(0xf << shift) | (n as u16 & 0xf) << shift;
        }
    }
    fixture.set_squad_rules(rules);
}

unsafe extern "thiscall" fn drop_data_cup(this: u32) {
    stages::drop_stages(League(this));
    if Cup(this).stages() != 0 {
        exe::crt_free(Cup(this).stages());
        Cup(this).set_stages(0);
    }
    drop_national_cup(this, vtable());
}

unsafe extern "thiscall" fn delete_data_cup(this: u32, flags: u32) -> u32 {
    delete_through(this, flags, drop_data_cup as *const () as u32)
}
