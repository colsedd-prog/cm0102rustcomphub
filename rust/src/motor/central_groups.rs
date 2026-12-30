//! A cup with groups that the hub plays from its file: the season's own table is its first group, the others and the
//! knockout are stages (`central_stages`), and the book of who entered is the one the game's own cups of this kind have
//! (+0xee, +0xf2), saved with the cup. Its routines are the ones of those cups (`construct_gre_cup` and its sisters) with
//! the numbers of the file.

use super::central_play::{give_rounds, source_file, vtable_with, Play};
use super::central_stages as stages;
use super::central_world::{entered, Career};
use super::*;
use cm0102_central::entrants::{deal, dealt, keep_apart, pots, sizes_for, Entrant};
use cm0102_central::json::Json;
use cm0102_central::mend::legs_held;
use cm0102_central::order::Asked;
use cm0102_central::rounds::{CUP_RECORD, LEAGUE_RECORD};
use cm0102_central::rules::RULES;
use cm0102_central::season::{stage_at, stage_value};
use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock};

/// The routines of a `League`'s table.
const LEAGUE_SLOTS: u32 = 45;

unsafe fn vtable() -> u32 {
    static TABLE: OnceLock<u32> = OnceLock::new();
    *TABLE.get_or_init(|| vtable_with(LEAGUE_VTABLE, LEAGUE_SLOTS, &slots()))
}

/// The routines of a cup with groups that go over a league's: the ones the game's cups of this kind have of their own.
pub(crate) fn slots() -> Vec<(u32, *const ())> {
    vec![
        (comp_vtable::SCALAR_DELETING_DESTRUCTOR, delete_data_group_cup as *const ()),
        (comp_vtable::ADD_RESULT, add_result as *const ()),
        (comp_vtable::START_NEW_SEASON, start_new_season as *const ()),
        (season_pass::VT_ALL_STAGES_COMPLETE, over as *const ()),
        (comp_vtable::UPDATE_FOR_DATE, update_for_date as *const ()),
        (0x20, load_book as *const ()),
        (0x24, save_book as *const ()),
        (comp_vtable::HAS_HOST_COUNTRY, central_hosts::has_hosts as *const ()),
        (comp_vtable::GET_QUALIFICATION_STATUS, central_teams::expected as *const ()),
        (comp_vtable::GET_QUALIFICATION_STATUS_CHANGE, central_teams::judged as *const ()),
        (central_teams::PLAYS_FOR, central_teams::plays_for as *const ()),
        (comp_vtable::ADVANCE_STAGE, stages::advance_stage as *const ()),
        (season_pass::VT_SKIP_SEASON_RESET, central_cup::turns_by_itself as *const ()),
        (comp_vtable::RECORD_SEASON_HONOURS, record_season_honours as *const ()),
        (comp_vtable::CREATE_SCHEDULE, create_schedule as *const ()),
        (comp_vtable::UPDATE_STAFF_RECORDS_FOR_STATUS, update_staff_records as *const ()),
        (stages::BUILD_FATE_NEWS_TEXT, build_fate_news_text as *const ()),
        (comp_vtable::SET_PREDICTED_POSITIONS, set_predicted_positions as *const ()),
        (central_cup::COLLECT_CLUB_LIST, central_continental::club_list as *const ()),
        (comp_vtable::COUNTS_FOR_FIXTURE_CLASH, central_continental::counts_for_clash as *const ()),
        (comp_vtable::SET_CLUB_PROGRESS, set_club_progress as *const ()),
        (comp_vtable::SET_UP_RULES, set_up_rules as *const ()),
        (league_vtable::RECORD_FINAL_POSITIONS, record_final_positions as *const ()),
        (league_vtable::POINTS_FOR_RESULT, central_league::points_of as *const ()),
        (comp_vtable::PAY_STAGE_PRIZE_MONEY, central_points::pay_places as *const ()),
    ]
}

/// The groups of the file: a member of the item they are in (null without it), and how many clubs each one takes, the
/// season's own table first.
pub(crate) fn of_groups<'p>(play: &'p Play, member: &str) -> &'p Json {
    static NONE: Json = Json::Null;
    stage_at(&play.file, -1, true).and_then(|(item, _)| stage_value(&play.file, item, member, &play.season)).unwrap_or(&NONE)
}

/// The most clubs of a table: the game counts its rows in a signed byte.
const MOST: u32 = 127;

/// How many clubs each group takes in the file, the season's own table first.
pub(crate) fn sizes(play: &Play) -> Vec<u32> {
    let (own, size) = (stage_at(&play.file, -1, true).map(|(item, _)| item), of_groups(play, "size"));
    let others = (0..play.stage_count()).map_while(|k| stage_at(&play.file, k as i32, true).filter(|(item, _)| Some(*item) == own));
    let others = others.map(|(_, group)| size.arr().get(group).unwrap_or(size).int().unwrap_or(0).max(0) as u32);
    core::iter::once(play.season.clubs.max(0) as u32).chain(others).collect()
}

/// The stage of the last knockout, which gives the title; `None` for a cup of groups alone.
fn knockout(play: &Play) -> Option<u32> {
    (0..play.stage_count()).rev().find(|k| play.stage(*k).is_some_and(|s| s.knockout()))
}

/// A knockout before the last, by the number of the stage (the first of them for a table's): a play-off, whose winners go
/// on to the last one and whose losers are out.
fn play_off(play: &Play, stage: u32) -> Option<u32> {
    let (stage, last) = (stage as u8 as i8 as i32, knockout(play)?);
    let is = |k: &u32| *k != last && play.stage(*k).is_some_and(|s| s.knockout());
    if stage < 0 || play.stage(stage as u32).is_some_and(|s| !s.knockout()) { (0..last).find(is) } else { Some(stage as u32).filter(is) }
}

fn is_table(play: &Play, stage: u32) -> bool {
    let stage = stage as u8 as i8;
    stage < 0 || play.stage(stage as u32).is_some_and(|s| !s.knockout())
}

/// The rounds of the knockout: the name and the ties of each.
pub(crate) fn knockout_rounds(play: &Play, k: u32) -> Vec<(u32, u32)> {
    let table = play.stage(k).and_then(|s| s.rounds().ok()).unwrap_or_default();
    let word = |round: &[u8], at: u32| u16::from_le_bytes([round[at as usize], round[(at + 1) as usize]]);
    table.chunks_exact(CUP_RECORD).map(|round| (word(round, cup_round::ROUND_CODE) as u32, word(round, cup_round::TIES) as u32)).collect()
}

/// How many each one has in the season, by the book: with a club missing the last ones have one less (`sizes_for`).
pub(crate) unsafe fn sizes_in(cup: League, play: &Play) -> Vec<u32> {
    let entered = read_i32(cup.addr() + ita_cup_fields::ENTRANT_CLUB_COUNT).max(0) as u32;
    let sizes = sizes(play);
    sizes_for(&sizes.iter().map(|x| *x as usize).collect::<Vec<_>>(), entered as usize).unwrap_or(sizes.into_iter().map(|x| x as usize).collect::<Vec<_>>()).into_iter().map(|x| x as u32).collect::<Vec<_>>()
}

/// The cup at career creation and on a load.
pub(crate) unsafe extern "thiscall" fn construct(this: u32, year: u32, record: u32) -> u32 {
    core::ptr::write_bytes(this as *mut u8, 0, central_league::DATA_LEAGUE_SIZE as usize); // the base leaves the rounds and the book as they were
    let cup = League(this);
    exe::new_league(cup);
    write_usize(this + league::COMPETITION, record);
    write_usize(this, vtable());
    cup.set_year(central_cup::first_year(record, year) as i16);
    cup.set_discipline_rule(Play::at(this).map_or(discipline_rule::NONE, |p| p.discipline()));
    if exe::league_load_from_temp_file(cup, 1) != 0 {
        if let Some(play) = Play::at(this) {
            stages::give_places(cup, &play);
        }
        if cup.active() == 0 {
            rest(cup);
        }
        return this;
    }
    cup.set_stage_index(stage_index::MAIN);
    let waits = Play::at(this).is_some_and(|p| central_cup::waits_for_its_day(&p));
    if waits || Play::at(this).is_some_and(|p| central_turnover::is_later(record, &p)) {
        cup.set_year(cup.year() - 1); // until the league it waits for ends, or its own day comes, it has the season before
    }
    central_play::keep_exempt(record, cup.year() as i32);
    set_up_rules(this);
    let late = waits || central_cup::under_way(this, cup.round_dates(), true) || central_foreign::rests(record);
    let list = if late { Vec::new() } else { who_enters(this, cup.year() as i32) };
    begin(this, &list);
    this
}

/// The rules of the season, the places of its stages and the days of its own group.
unsafe extern "thiscall" fn set_up_rules(this: u32) -> u32 {
    let cup = League(this);
    let Some(play) = Play::at(this) else { return 1 };
    play.write_rules(this, true);
    let nation = Nation(read_usize(cup.competition().addr() + competition::NATION));
    let beside = |path: &str| if play.is_division() { central_league::neighbour(&play, path, nation) } else { u32::MAX };
    write_u32(this + league::UPPER_DIVISION_ID, beside("rules.league_above"));
    write_u32(this + league::LOWER_DIVISION_ID, beside("rules.league_below"));
    cup.set_stage_count(play.stage_count());
    stages::give_places(cup, &play);
    create_main_schedule(cup);
    1
}

/// The start of a season, its rules written: who enters (`list`), the statistics, the press's favourites, the groups and
/// their matches. With too few clubs for the groups there is no edition: the cup is not active until the next turnover asks
/// again. So it is with one that began before the career, which nobody enters.
unsafe fn begin(this: u32, list: &[Entrant]) {
    let cup = League(this);
    let Some(play) = Play::at(this) else { return };
    let waits = central_turnover::waits_for_another(cup.competition().addr(), &play);
    cup.set_active(1);
    let entered = if waits { 0 } else { write_book(this, list) };
    if cup.comp_stats() == 0 && !ita_cups_create_comp_stats(cup) {
        return show_error_at(source_file(), 51);
    }
    if waits {
        cup.set_active(0);
        return rest(cup);
    }
    if entered == 0 || !make_groups(cup, &play) {
        play.log("no edition this season");
        central_continental::entered(&play, &[]);
        cup.set_active(0);
        rest(cup);
    }
}

/// A cup without an edition: closed, with no clubs. Its table is an empty row, for one without a table is not kept
/// (`central_play::whole`).
pub(crate) unsafe fn rest(cup: League) {
    cup.set_season_closed(1);
    cup.set_club_count(0);
    if cup.table() == 0 {
        cup.set_table(exe::crt_calloc(1, league_table_row::SIZE as u32));
    }
}

/// Who enters the season of `year`, in the order the groups are dealt from; nobody when they are too few for the groups.
pub(crate) unsafe fn who_enters(this: u32, year: i32) -> Vec<Entrant> {
    let Some(play) = Play::of(League(this).competition().addr(), year) else { return Vec::new() };
    central_continental::before_entrants(this, &play);
    // (the clubs of a division were chosen, or came up and down, at the turnover of its ladder)
    if play.is_division() && central_foreign::loading() {
        central_turnover::complete(League(this).competition().addr(), &play);
    }
    let (mut list, mut notes) = if play.is_division() {
        let own = central_league::clubs_of(&play.file, &play.season, League(this).competition().addr());
        (own.into_iter().map(|c| Entrant { club: (read_u32(c.addr()) as u32 as usize), class: 0, round: 0 }).collect(), Vec::new())
    } else {
        entered(&play, central_b_teams::stay_out(&play))
    };
    let world: Career = play.world();
    notes.extend(deal(&play.file, &play.season, &world, &mut list));
    notes.iter().for_each(|why| play.log(why));
    let sizes = sizes(&play);
    let needed = sizes.iter().sum::<u32>();
    if let Some(odd) = sizes.iter().find(|n| !(2..=MOST).contains(*n)) {
        play.log(&format!("a group of {} clubs: from 2 to {}", odd, MOST));
        list.clear();
    } else if list.len() < (needed as usize) {
        play.log(&format!("{} clubs enter, the groups take {}", list.len(), needed));
        if sizes_for(&sizes.iter().map(|x| *x as usize).collect::<Vec<_>>(), list.len()).is_none() {
            list.clear();
        }
    }
    let left = keep_apart(&play.file, &play.season, &world, &mut list, &sizes.iter().map(|x| *x as usize).collect::<Vec<_>>());
    if left > 0 {
        play.log(&format!("the groups could not keep all the clubs apart ({})", left));
    }
    list
}

/// Makes the season's book of who entered (the turnover freed the old). How many they are.
pub(crate) unsafe fn write_book(this: u32, list: &[Entrant]) -> i32 {
    let Some(play) = Play::at(this) else { return 0 };
    let book = if list.is_empty() { 0 } else { exe::crt_malloc(4 * list.len() as u32) };
    let list = if book == 0 { &[][..] } else { list };
    let sizes = sizes(&play);
    let sizes = sizes_for(&sizes.iter().map(|x| *x as usize).collect::<Vec<_>>(), list.len()).unwrap_or(sizes.into_iter().map(|x| x as usize).collect::<Vec<_>>());
    let mut clubs: Vec<u32> = list.iter().map(|entrant| club_at(entrant.club as i32).addr()).collect();
    // the ones a list puts in a group take their places in the book from the others: the groups are dealt from it
    let places = dealt(clubs.len(), &sizes, pots(&play.file, &play.season));
    let grouped = central_clubs::in_their_groups(&play, places.iter().map(|k| clubs[*k]).collect(), &sizes.iter().map(|x| *x as u32).collect::<Vec<_>>());
    places.iter().zip(grouped).for_each(|(k, club)| clubs[*k] = club);
    for (k, club) in clubs.iter().enumerate() {
        write_usize(book + ((4 * k) as u32), *club);
    }
    central_continental::entered(&play, &list.iter().map(|e| (club_at(e.club as i32).addr(), e.round as u8 + 1)).collect::<Vec<_>>());
    ItaCupFields(this).set_entrant_clubs(book);
    write_u32(this + ita_cup_fields::ENTRANT_CLUB_COUNT, list.len() as u32);
    list.len() as i32
}

/// The clubs of the book as they were dealt: the own group, the other groups, the ones that wait for the knockout; of a cup
/// that begins with a knockout, as they entered (`central_cup`).
pub(crate) unsafe fn book(cup: League) -> Vec<u32> {
    if cup.comp_type() != comp_type::LEAGUE {
        let (book, n) = (cup.entrant_book(), cup.entrant_count().max(0) as u32);
        return (0..if book == 0 { 0 } else { n }).map(|k| read_usize(book + 6 * k)).collect();
    }
    let list = ItaCupFields(cup.addr()).entrant_clubs();
    let Some(play) = Play::at(cup.addr()).filter(|_| list != 0) else { return Vec::new() };
    let entered = read_i32(cup.addr() + ita_cup_fields::ENTRANT_CLUB_COUNT).max(0) as u32;
    dealt(entered as usize, &sizes_in(cup, &play).iter().map(|x| *x as usize).collect::<Vec<_>>(), pots(&play.file, &play.season)).into_iter().map(|k| read_usize(list + ((4 * k) as u32))).collect()
}

/// Whether another group, the stage `k`, can be made: what `Stage::make` asks for.
fn fits(play: &Play, k: u32, stage: &stages::Stage, size: u32) -> Result<(), String> {
    let dates = (stage.rounds()?.len() / LEAGUE_RECORD) as i64;
    let games = central_pairs::games(play, k as i32, size)?;
    if size < 2 || legs_held(dates, stage.value("legs").int().unwrap_or(play.season.legs), size as i64, games) < 1 {
        return Err(format!("{} rounds in its calendar for {} clubs", dates, size));
    }
    let tiebreaks = stage.value("tiebreaks");
    let read = |v: &Json| Asked::read(v, &Json::Null).is_some() || RULES.iter().find(|r| r.path == "rules.tiebreaks").and_then(|r| (r.raw)(v)).is_some();
    if tiebreaks.is_null() || read(tiebreaks) { Ok(()) } else { Err("its \"tiebreaks\"".to_string()) }
}

/// The favourites, the tables of all the groups and their matches. False when the cup cannot start (the log says why).
unsafe fn make_groups(cup: League, play: &Play) -> bool {
    let (this, sizes) = (cup.addr(), sizes_in(cup, play));
    // before any match is in the calendar, where the ones of a cup that then does not start would stay
    for (k, size) in sizes[1..].iter().enumerate() {
        if let Err(why) = play.stage(k as u32).ok_or_else(|| "not in the file".to_string()).and_then(|stage| fits(play, k as u32, &stage, *size)) {
            play.log(&format!("group {}: {}", k + 2, why));
            return false;
        }
    }
    let by_the_rounds = knockout(play).is_some() && !central_teams::for_places(this, play);
    if by_the_rounds {
        set_predicted_positions(this);
    }
    if cup.round_dates() == 0 || central_league::create_table(this) == 0 {
        return false;
    }
    central_continental::arrived(cup, play, &central_stages::ranked(cup), ["coefficient", "prize_on_entry", "label"].map(|member| of_groups(play, member)));
    exe::league_send_group_draw_news(cup);
    if exe::league_create_fixtures(cup) == 0 || exe::league_sort_table(cup, 0u32) == 0 {
        return false;
    }
    for (k, size) in sizes[1..].iter().enumerate() {
        let made = play.stage(k as u32).ok_or_else(|| "not in the file".to_string()).and_then(|stage| stage.make(cup, &central_league::next_clubs(*size)));
        if let Err(why) = made {
            play.log(&format!("group {}: {}", k + 2, why));
            stages::drop_stages(cup);
            return false;
        }
        exe::league_send_group_draw_news(read_usize(cup.stages() + ((4 * k) as u32)));
    }
    stages::make_phase(cup, play, ((sizes.len() - 1) as u32)..play.stage_count(), Some(0)); // the groups inside one of them, for the screens
    // the ones in a group leave the book, as in the game's cups; the others wait there for the knockout
    let list = ItaCupFields(this).entrant_clubs();
    let entered = read_i32(this + ita_cup_fields::ENTRANT_CLUB_COUNT).max(0) as u32;
    for k in dealt(entered as usize, &sizes.iter().map(|x| *x as usize).collect::<Vec<_>>(), pots(&play.file, &play.season)).into_iter().take(sizes.iter().map(|x| *x as usize).sum()) {
        write_usize(list + ((4 * k) as u32), 0);
    }
    if !by_the_rounds {
        set_predicted_positions(this);
    }
    central_teams::enter(this);
    true
}

/// The turnover of the season: the old one goes (`start_irish_super_cup_season`, which writes the new rules), then as at
/// the creation.
unsafe extern "thiscall" fn start_new_season(this: u32) -> u32 {
    central_season::ended(League(this));
    let (fields, years) = (ItaCupFields(this), central_cup::years(this));
    let (record, year) = (League(this).competition().addr(), League(this).year() as i32 + years as i32);
    if League(this).active() != 0 { // (an edition nobody played leaves its hosts to the next one)
        central_hosts::turn(record);
    }
    central_play::keep_exempt(record, year);
    // before the tables of the last edition go: they may say who is in this one, and where (`places`)
    let list = who_enters(this, year);
    if fields.entrant_clubs() != 0 {
        exe::crt_free(fields.entrant_clubs());
    }
    fields.set_entrant_clubs(0);
    write_u32(this + ita_cup_fields::ENTRANT_CLUB_COUNT, 0);
    let cup = League(this);
    if cup.active() == 0 && cup.table() != 0 {
        exe::crt_free(cup.table()); // the empty row of `rest`: the game's own frees no table without clubs
        cup.set_table(0);
    }
    start_irish_super_cup_season(cup, years);
    begin(this, &list);
    if (cup.upper_division_id() as i32) >= 0 {
        central_league::renew_officials(cup); // as the leagues in groups
    }
    1
}

/// The last season's division and place of each club, when the cup is a division of its country.
unsafe extern "thiscall" fn record_final_positions(this: u32) {
    let division = League(this).competition().addr();
    for (k, club) in stages::final_places(League(this)).into_iter().map(Club).enumerate().filter(|(_, c)| c.division().addr() == division) {
        write_usize(club.addr() + club::LAST_DIVISION, division);
        club.set_last_position((k + 1).min(MOST as usize) as u8);
    }
}

/// Whether the season is over: one without an edition, when its first match would have been.
unsafe extern "thiscall" fn over(this: u32) -> u8 {
    if (League(this).upper_division_id() as i32) >= 0 && Play::at(this).is_some_and(|p| central_turnover::is_later(League(this).competition().addr(), &p)) {
        return 0; // its own day starts it
    }
    if League(this).active() == 0 { central_cup::began(this, League(this).round_dates(), true) } else { all_stages_complete(this) }
}

/// The day of the cup, after its turnover when it is not the nation's.
unsafe extern "thiscall" fn update_for_date(this: u32, today: u32, full: u32) -> u32 {
    if (League(this).upper_division_id() as i32) < 0 {
        central_cup::turn(this, today, full, League(this).round_dates(), true, start_new_season);
    } else if full != 0 {
        central_turnover::begin_after_another(League(this)); // a level of a ladder turns over with it
    }
    if let Some(play) = Play::at(this).filter(|p| p.stage_count() > 0 && League(this).active() != 0) {
        stages::make_early(League(this), &play);
    }
    stages::back_in_order(League(this));
    exe::league_update_for_date(this, today, full) as u32
}

/// A result: what it gives the nations and the clubs, then the table or the knockout it is of.
unsafe extern "thiscall" fn add_result(this: u32, fixture: u32, stats: u32) -> u32 {
    central_continental::result(this, fixture);
    stages::add_result(this, fixture, stats)
}

unsafe extern "thiscall" fn load_book(this: u32, file: u32) -> u32 {
    load_group_cup_entrants(this, file, source_file(), (52, 53, 54), true)
}

unsafe extern "thiscall" fn save_book(this: u32, file: u32) -> u32 {
    save_group_cup_entrants(this, file, true)
}

/// The rounds of the own group (stage −1), of another or of the knockout. The own group has the name before the first of
/// the others (`label_base`).
pub(crate) unsafe extern "thiscall" fn create_schedule(this: u32, stage: u32, rounds: *mut i16, label: *mut i16, of_league: *mut i32) -> u32 {
    let Some(play) = Play::at(this) else { return 0 };
    let (table, name, league) = match stage as u8 as i8 {
        k @ 0.. => match play.stage(k as u32).filter(|s| !s.no_matches()) {
            Some(stage) => (stage.rounds().map_err(|why| play.log(&format!("stage {}: {}", k, why))).ok(), stage.label(), !stage.knockout()),
            None => return 0,
        },
        _ => {
            let own = central_labels::of(of_groups(&play, "labels"), of_groups(&play, "label"), 0);
            (play.rounds(true), own.unwrap_or_else(|| of_groups(&play, "label_base").int().map_or(0, |first| first - 1) as u32), true)
        }
    };
    let Some(table) = table else { return 0 };
    *label = name as i16;
    if !of_league.is_null() {
        *of_league = league as i32;
    }
    give_rounds(&table, if league { LEAGUE_RECORD as u32 } else { CUP_RECORD as u32 }, rounds)
}

/// How many clubs the places of a division are counted in, which the board, the press and a club's reputation read: the ones of its table
/// or, of a division of a player's file in groups or in parallel tables, everyone in it (`set_club_progress` counts the places of all of
/// them together). With the clubs of its first group alone a club of Brazil's Série D won a tenth of its reputation a week.
pub(crate) unsafe fn clubs_in_places(comp: u32) -> i16 {
    static OF_THE_DAY: Mutex<(u32, BTreeMap<u32, i16>)> = Mutex::new((0, BTreeMap::new()));
    let own = read_i16(comp + league::CLUB_COUNT);
    let predicts = read_usize(read_usize(comp) + comp_vtable::SET_PREDICTED_POSITIONS);
    let (cup, parallel) = (predicts == set_predicted_positions as *const () as u32, predicts == stages::set_predicted_positions as *const () as u32);
    if !cup && !parallel {
        return own;
    }
    let day = read_u32(G_CURRENT_DATE); // (the day and the year)
    let mut kept = OF_THE_DAY.lock().unwrap_or_else(|e| e.into_inner());
    if kept.0 != day {
        *kept = (day, BTreeMap::new());
    }
    *kept.1.entry(comp).or_insert_with(|| {
        let together = if cup { Play::at(comp).is_some_and(|play| knockout(&play).is_some() && !central_teams::for_places(comp, &play)) } else { central::of_the_players_file(League(comp).competition().addr()) };
        let tables = if together && parallel { central_stages::tables(League(comp)) } else { Vec::new() };
        match tables.len() {
            _ if together && cup => read_i32(comp + ita_cup_fields::ENTRANT_CLUB_COUNT).clamp(0, 127) as i16,
            2.. => tables.iter().map(|t| t.club_count() as i32).sum::<i32>().clamp(0, 127) as i16,
            _ => own,
        }
    })
}

/// The counts lent for a weekly pass, each with its competition's own.
static LENT: Mutex<Vec<(u32, i16)>> = Mutex::new(Vec::new());

/// The day of the original's own code, which the DLL leaves as it is (`game_main_day_loop`), has the weekly passes over the reputation of
/// the clubs and the mood of the boards between the notes and the weather, and both divide by the count of the division's own table: they find
/// there the count of everyone in it. Nothing else of the day runs between the two.
pub(crate) unsafe fn lend_counts() {
    if !central::any() || exe::date_get_weekday(G_CURRENT_DATE) as i16 != 1 && read_i16(G_CURRENT_DATE) % 7 != 0 {
        return;
    }
    let mut lent = LENT.lock().unwrap_or_else(|e| e.into_inner());
    for comp in (0..read_i32(G_CLUB_COMP_COUNT).max(0) as u32).map(|row| comp_object_of_record(club_comp_record(row))).filter(|comp| *comp != 0) {
        let (own, all) = (read_i16(comp + league::CLUB_COUNT), clubs_in_places(comp));
        if all != own {
            lent.push((comp, own));
            write_i16(comp + league::CLUB_COUNT, all);
        }
    }
}

pub(crate) unsafe fn take_counts_back() {
    LENT.lock().unwrap_or_else(|e| e.into_inner()).drain(..).for_each(|(comp, own)| write_i16(comp + league::CLUB_COUNT, own));
}

/// The places the press expects: by the rounds of the knockout, then the ones out in the groups, so many of them level as
/// there are groups; a cup without a knockout, or that plays for places in another, group by group.
unsafe extern "thiscall" fn set_predicted_positions(this: u32) {
    let Some(play) = Play::at(this) else { return };
    let Some(k) = knockout(&play).filter(|_| !central_teams::for_places(this, &play)) else { return stages::set_predicted_positions(this) };
    let rounds = knockout_rounds(&play, k);
    // the losers of every round and the winners of the last
    let places = rounds.iter().chain(rounds.last()).map(|(_, ties)| ties).sum::<u32>();
    let entered = read_i32(this + ita_cup_fields::ENTRANT_CLUB_COUNT).max(0) as u32;
    // the game's routine reads the book without asking how long it is
    if League(this).comp_stats() != 0 && places <= entered {
        italian_cup_predicted_positions(this, source_file(), (55, 56), k as u32, sizes(&play).len() as u32, "hub group cup predicted");
    }
}

/// The records of the people of a club that goes through or out in the groups, or in a round of the knockout. A place in a
/// play-off, and the play-off won, are through to the next knockout; the play-off lost is out in its last round.
unsafe extern "thiscall" fn update_staff_records(this: u32, club: u32, outcome: u32, stage: u32, _left: u32, game: u32, last: u32) -> u32 {
    if central_teams::decided(this, club, outcome, stage, game, last) {
        return 0;
    }
    let Some(play) = Play::at(this) else { return 0 };
    central_continental::decided(this, &play, club, outcome, stage);
    let Some(k) = knockout(&play) else { return 0 };
    let (outcome, limit, next) = match (play_off(&play, stage), is_table(&play, stage), outcome as u8) {
        (Some(j), true, 1) => (6, k, j),
        (Some(_), false, 1) => (6, k, k),
        (Some(j), false, 2) => (0xff, j, k),
        (Some(j), false, _) => (outcome, j, k),
        _ => (outcome, k, k),
    };
    let first = knockout_rounds(&play, next).first().map_or(0, |r| r.0);
    group_cup_staff_records(this, club, outcome, stage, game, last, limit as i8, first, knockout_rounds(&play, limit).len() as u32, "hub group cup qualified")
}

/// The texts "through to the ..." of the news, by the name of the first round of the knockout; another one's is the
/// second round.
const THROUGH_TO: [(u32, u32); 2] = [(120, 0x9a7e9c), (130, 0x9a7dac)]; // the quarter-finals, the semi-finals
const THROUGH_TO_SECOND_ROUND: u32 = 0x9a7e24;

/// What the news say of a group: through to the first round of the knockout that comes next (`to`), or out.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn group_news(this: u32, club_id: u32, outcome: u32, stage: u32, [a4, a5, a6, a8]: [u32; 4], news: u32, text: u32, to: Option<&stages::Stage>) {
    let first = to.and_then(|s| s.rounds().ok()).map_or(0, |t| u16::from_le_bytes([t[cup_round::ROUND_CODE as usize], t[(cup_round::ROUND_CODE + 1) as usize]]) as u32);
    let template = THROUGH_TO.iter().find(|t| t.0 == first).map_or(THROUGH_TO_SECOND_ROUND, |t| t.1);
    group_cup_fate_news_text(this, club_id, outcome, stage, a4, a5, a6, a8, news, text, i8::MAX, template)
}

/// What the news say of a club in the groups or in the knockout.
#[allow(clippy::too_many_arguments)]
unsafe extern "thiscall" fn build_fate_news_text(this: u32, club_id: u32, outcome: u32, stage: u32, a4: u32, a5: u32, a6: u32, _division: u32, a8: u32, news: u32, text: u32) {
    if central_teams::said(this, club_id, outcome, stage, a4, news, text) {
        return;
    }
    let play = Play::at(this);
    let play = play.as_ref().and_then(|p| Some((p, knockout(p)?))).filter(|(p, _)| !(is_table(p, stage) && matches!(outcome as u8, 1 | 2)));
    let Some((play, k)) = play else { // (a table's place in a play-off has the words of a league's)
        return exe::comp_build_fate_news_text(this, club_id, outcome, stage as i32, a4, a5 as u32, a6, 0, a8, news, text);
    };
    let first = knockout_rounds(play, k).first().map_or(0, |r| r.0);
    let template = THROUGH_TO.iter().find(|t| t.0 == first).map_or(THROUGH_TO_SECOND_ROUND, |t| t.1);
    let j = play_off(play, stage).filter(|_| !is_table(play, stage));
    let next = if j.is_some() && outcome as u8 == 1 { first } else { a6 }; // the play-off won: through to the first round of the last knockout
    group_cup_fate_news_text(this, club_id, outcome, stage, a4, a5, next, a8, news, text, j.unwrap_or(k) as i8, template)
}

/// How far a club is and may still go, which the board and the screens read. A place in a group counts with the same place
/// of the others (the second ones come after all the first); one that goes through may win the cup, and goes out in the
/// first round at the worst, or in the play-off before it. The file's `progress_codes` of the groups change them, place by
/// place.
unsafe extern "thiscall" fn set_club_progress(this: u32, club: u32, stage: u32, current: u32, best: u32, worst: u32) {
    let cup = League(this);
    let entry = CompStatsClub(exe::comp_stats_find_club_entry(cup.comp_stats(), club));
    let Some(play) = Play::at(this).filter(|_| entry.0 != 0) else { return };
    if stage as u8 as i8 >= 0 && play.stage(stage as u8 as u32).is_some_and(|s| s.shown_only()) {
        return; // the table it is inside says it
    }
    let (mut now, mut best, mut worst) = (current as u8, best as u8, worst as u8);
    if let Some(k) = knockout(&play).filter(|k| (stage as u8 as i8 as i32) < *k as i32) {
        let rounds = knockout_rounds(&play, k);
        let out_at_once = rounds.get(1).map_or(2, |(_, ties)| 2 * *ties as u8 + 1);
        let before = play_off(&play, stage);
        // the first place out of the last knockout: the losers of the play-off
        let left_out = rounds.iter().chain(rounds.last()).map(|(_, ties)| *ties as u8).fold(1, u8::wrapping_add);
        if !is_table(&play, stage) {
            let won = before.and_then(|j| knockout_rounds(&play, j).last().map(|(_, ties)| *ties as u8)).unwrap_or(1);
            let place = |code: u8, through: u8| if code <= won { through } else { (code - won - 1).wrapping_add(left_out) };
            (now, best, worst) = (place(now, out_at_once), place(best, 1), place(worst, out_at_once));
        } else {
            let (groups, through) = (sizes(&play).len() as u8, cup.promoted_count());
            let play_off = if before.is_some() { through.wrapping_add(cup.promotion_playoff_count()) } else { through };
            let codes = of_groups(&play, "progress_codes");
            let code = |which: &str, place: u8, going_through: Option<[u8; 2]>| {
                let counted = match going_through {
                    Some([code, _]) if place <= through => code,
                    Some([_, code]) if place <= play_off => code,
                    _ => place.saturating_sub(1).wrapping_mul(groups).wrapping_add(1),
                };
                if place == 0 { 0 } else { codes.get(which).get(&place.to_string()).int().map_or(counted, |n| n as u8) }
            };
            (now, best, worst) = (code("current", now, None), code("best", best, Some([1, 1])), code("worst", worst, Some([out_at_once, left_out])));
        }
    }
    entry.set_best_position(best);
    entry.set_current_position(now);
    entry.set_worst_position(worst);
}

/// The honours of the season: the knockout's, or the tables' of a cup without one. Nobody wins one that only gives places in
/// another.
unsafe extern "thiscall" fn record_season_honours(this: u32) -> u32 {
    let (cup, play) = (League(this), Play::at(this));
    if play.as_ref().is_some_and(|play| central_teams::for_places(this, play)) {
        central_teams::close(this);
        return 0;
    }
    let last = play.and_then(|play| knockout(&play)).filter(|k| cup.current_stage() as i32 == *k as i32);
    let done = match last.map(|k| read_usize(cup.stages() + 4 * k)).filter(|stage| *stage != 0) {
        Some(stage) => {
            let done = bra_nat_first_call_virtual_no_args(stage, comp_vtable::RECORD_SEASON_HONOURS) as u32;
            stages::fill_champions_cup(cup);
            done
        }
        None => stages::record_season_honours(this),
    };
    central_continental::closed(this);
    central_teams::close(this);
    done
}

unsafe extern "thiscall" fn drop_data_group_cup(this: u32) {
    drop_group_cup(this, vtable(), true);
}

unsafe extern "thiscall" fn delete_data_group_cup(this: u32, flags: u32) -> u32 {
    delete_through(this, flags, drop_data_group_cup as *const () as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cm0102_central::season::Season;

    /// The last knockout has the title; the one before it is the play-off of the table's places, and of its own.
    #[test]
    fn a_play_off_before_the_knockout() {
        let play = |stages: &str| {
            let file = Json::parse(&format!(r#"{{"id": "x", "class": {{"type": "group_cup"}}, "stages": [{{"type": "groups", "stage": -1, "opponents": {{"groups": 2}}}}, {stages}]}}"#)).unwrap();
            Play { id: "x", file: std::sync::Arc::new(file), season: Season { year: 2001, clubs: 36, legs: 1, ..Season::default() }, mended: false, list_drawn: Default::default(), pots_drawn: Default::default() }
        };
        let two = play(r#"{"type": "groups", "stage": [0, 1], "display_only": 1}, {"type": "knockout", "stage": 2}, {"type": "knockout", "stage": 3}"#);
        assert_eq!((knockout(&two), sizes(&two)), (Some(3), vec![36]));
        assert_eq!([-1i32, 0, 2, 3].map(|k| (play_off(&two, k as u32), is_table(&two, k as u32))), [(Some(2), true), (Some(2), true), (Some(2), false), (None, false)]);
        let one = play(r#"{"type": "knockout", "stage": 0}"#);
        assert_eq!((knockout(&one), play_off(&one, u32::MAX), play_off(&one, 0)), (Some(0), None, None));
    }

    /// A tie level after two matches, the home side of the second with the advantage: who wins in extra time goes through in a
    /// competition of the player's, and goes out in the original.
    #[test]
    fn extra_time_before_the_advantage() {
        let (mut tie, mut game) = ([0xffu8; 0x35], [0u8; 0x4f]);
        for (at, n) in [(cup_tie::FIRST_MATCH_HOME_GOALS, 1), (cup_tie::FIRST_MATCH_AWAY_GOALS, 0), (cup_tie::SECOND_MATCH_HOME_GOALS, 1), (cup_tie::SECOND_MATCH_AWAY_GOALS, 0), (cup_tie::NEXT_MATCH, 1)] {
            tie[at as usize] = n;
        }
        game[fixture::TIE_RULES as usize..(fixture::TIE_RULES + 2) as usize].copy_from_slice(&0x806u16.to_le_bytes());
        let mut winner = |home: u8, away: u8, ours: bool| {
            tie[cup_tie::SECOND_MATCH_HOME_EXTRA_TIME_GOALS as usize] = home; // the ones of the 90 minutes too
            tie[cup_tie::SECOND_MATCH_AWAY_EXTRA_TIME_GOALS as usize] = away;
            unsafe { tie_winner_side(tie.as_ptr() as u32, Fixture(game.as_mut_ptr() as u32), ours) }
        };
        assert_eq!([winner(1, 1, false), winner(1, 1, true), winner(2, 1, true), winner(0xff, 0xff, true)], [Some(1), Some(2), Some(1), Some(1)]);
    }
}
