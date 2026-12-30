//! A league the hub plays: the game has no class for it, its file says all of it (docs/COMPETITION_FILES.md,
//! `"engine": "data"`). The object is the game's own `League`, which the game saves, shows and plays day by day as any
//! other; its table of virtual routines is a copy of the base's where only what a plain league of the original writes is
//! ours: the destructor, the season's turnover and whether it can be, the rounds and the rules; and, for the ones with
//! play-offs, groups or tables of a stretch of the season, what `central_stages` has.

use super::central_play::{give_rounds, source_file, vtable_with, Play};
use super::central_stages as stages;
use super::central_world::put_in_order_of;
use super::*;
use cm0102_central::json::Json;
use cm0102_central::rounds;
use cm0102_central::season::{value, Season};
use std::sync::OnceLock;

/// The object: a `League` and the eight bytes after it that two routines of the game read of the classes with more
/// (record_utils), zero here.
pub(crate) const DATA_LEAGUE_SIZE: u32 = LEAGUE_OBJECT_SIZE + 8;

/// The routines of a `League`'s table.
const LEAGUE_SLOTS: u32 = 45;

/// The table of virtual routines: a league's, or the one of a cup with groups, whose own (`central_groups::slots`) go
/// over it.
unsafe fn vtable(group_cup: bool) -> u32 {
    static TABLES: [OnceLock<u32>; 2] = [OnceLock::new(), OnceLock::new()];
    *TABLES[group_cup as u32 as usize].get_or_init(|| {
        let mut ours: Vec<(u32, *const ())> = vec![
            (comp_vtable::SCALAR_DELETING_DESTRUCTOR, delete_data_league as *const ()),
            (comp_vtable::ADD_RESULT, add_result as *const ()),
            (comp_vtable::START_NEW_SEASON, start_new_season as *const ()),
            (season_pass::VT_ALL_STAGES_COMPLETE, stages_complete as *const ()),
            (comp_vtable::UPDATE_FOR_DATE, central_ties::update_for_date as *const ()),
            (comp_vtable::CHECK_COMPLETE, check_complete as *const ()),
            (comp_vtable::ADVANCE_STAGE, stages::advance_stage as *const ()),
            (comp_vtable::RECORD_SEASON_HONOURS, stages::record_season_honours as *const ()),
            (comp_vtable::CREATE_SCHEDULE, create_schedule as *const ()),
            (comp_vtable::UPDATE_STAFF_RECORDS_FOR_STATUS, stages::update_staff_records_for_status as *const ()),
            (stages::BUILD_FATE_NEWS_TEXT, stages::build_fate_news_text as *const ()),
            (comp_vtable::SET_PREDICTED_POSITIONS, stages::set_predicted_positions as *const ()),
            (comp_vtable::SET_CLUB_PROGRESS, stages::set_club_progress as *const ()),
            (comp_vtable::SET_UP_RULES, set_up_rules as *const ()),
            (stages::GET_CLUB_ARRAY, stages::club_array as *const ()),
            (league_vtable::RECORD_FINAL_POSITIONS, stages::record_final_positions as *const ()),
            (league_vtable::UPDATE_POSITIONS_AND_STATUS, stages::update_positions_and_status as *const ()),
            (league_vtable::POINTS_FOR_RESULT, points_of as *const ()),
            (league_vtable::HAS_AUTOMATIC_PROMOTION, stages::goes_up as *const ()),
            (league_vtable::HAS_RELEGATION, stages::goes_down as *const ()),
            (central_points::UPDATE_AVERAGES, central_points::update_averages as *const ()),
            (comp_vtable::PAY_STAGE_PRIZE_MONEY, central_points::pay_places as *const ()),
            (comp_vtable::GET_TABLE_LAYOUT_TYPE, table_layout as *const ()),
        ];
        if group_cup {
            ours.extend(central_groups::slots()); // a later one goes over an earlier one
        }
        vtable_with(LEAGUE_VTABLE, LEAGUE_SLOTS, &ours)
    })
}

/// How many places the history of the competition shows: the first two, and the legends' the third too.
unsafe extern "thiscall" fn table_layout(this: u32) -> u8 {
    if opt_legends::alone() { 3 } else { comp_get_table_layout_type(this) }
}

/// The row of the league above or below; -1 for none and for one that is not in this career (`{"id", "if":
/// "lower_divisions_loaded"}`: the lowest division some nations play only when asked).
pub(crate) unsafe fn neighbour(play: &Play, path: &str, nation: Nation) -> u32 {
    let v = play.value(path);
    let id = v.str().or_else(|| v.get("id").str().filter(|_| nation.league_selected() & league_selected::LOWER_DIVISIONS_LOADED != 0));
    id.and_then(|id| central::row_of(id)).unwrap_or(u32::MAX)
}

/// The row of the league below the one in row `row`, by its file; -1 for none.
pub(crate) unsafe fn below(row: u32, year: i32) -> u32 {
    let record = club_comp_record(row as u32);
    Play::of(record, year).map_or(u32::MAX, |play| neighbour(&play, "rules.league_below", Nation(read_usize(record + competition::NATION))))
}

/// The league at career creation and on a load: as every nation's division (`construct_nation_division`), or as the
/// ones in groups (`construct_grouped_league`), whose tables are in order before their matches are drawn; of the ones
/// in groups, two are made as the plain ones (`Play::matches_first`) and the groups after them.
pub(crate) unsafe extern "thiscall" fn construct_data_league(this: u32, year: u32, record: u32) -> u32 {
    core::ptr::write_bytes(this as *mut u8, 0, DATA_LEAGUE_SIZE as usize); // the base leaves the bands, the points and the rounds as they were
    let play = Play::of(record, year as u16 as i16 as i32);
    let from_save = league_will_load_saved_state(record);
    // one that starts when the league beside it ends has, until then, the season before
    let year = if !from_save && play.as_ref().is_some_and(|p| central_turnover::is_later(record, p)) { year.wrapping_sub(1) } else { year };
    let discipline = play.as_ref().map_or(discipline_rule::NONE, |p| p.discipline());
    let table_of_ours = vtable(play.as_ref().is_some_and(Play::group_cup));
    if let Some(play) = play.as_ref().filter(|p| !p.group_cup() && !central_clubs::placed() && !from_save && !central_foreign::loading()) {
        central_turnover::file_clubs(record, play);
    }
    let (rules, table) = (set_up_rules as *const () as u32, create_table as *const () as u32);
    if play.is_some_and(|p| p.in_groups() && !p.matches_first()) {
        let division = LeagueDivision { vtabela: table_of_ours, discipline, rules, table, file: source_file(), rows: [1, 2, 3, 4, 5], low: false };
        construct_grouped_league(this, year, record, &GroupedLeagueCtor {
            shape: LeagueWithStages { division, stages: 0, finish: None },
            inline_rules: None,
            group_stage: stages::make_groups as *const () as u32,
            groups: 1,
            predicted: stages::set_predicted_positions as *const () as u32,
        }, "our league in groups");
    } else {
        construct_nation_division(League(this), year, record, &NationDivision {
            vtable: table_of_ours,
            bench: None,
            discipline,
            stages: 0,
            set_up_rules: rules,
            create_table: table,
            source_file: source_file(),
            box_lines: [1, 2, 3, 4, 5],
        }, || ());
    }
    if from_save {
        central_mend::loaded(League(this));
        central_ties::loaded(League(this));
    }
    // the season of a loaded league is its own
    if let Some(play) = Play::at(this) {
        if from_save && central_foreign::loading() && League(this).complete() == 0 {
            // another version's save has its rules in the table, which may crown a champion and send clubs down before the groups to come do
            stages::leave_to_last_tables(League(this), &play);
        }
        stages::give_places(League(this), &play);
        stages::start(League(this), &play);
    }
    this
}

/// The bands of a table (up, play-off to go up, play-off to stay, down) for the clubs it has: with fewer than its file says, nobody both goes
/// up and down, and the places below are of the clubs that are left.
pub(crate) fn that_fit(bands: [u8; 4], clubs: usize) -> [u8; 4] {
    let left = clubs.saturating_sub(bands[0] as usize + bands[1] as usize);
    let down = (bands[3] as usize).min(left);
    [bands[0], bands[1], (bands[2] as usize).min(left - down) as u8, down as u8]
}

/// The rules of the season: every one the file gives, the leagues above and below and the round table.
unsafe extern "thiscall" fn set_up_rules(this: u32) -> u32 {
    let league = League(this);
    let Some(play) = Play::at(this) else { return 0 };
    play.write_rules(this, true);
    stages::leave_to_last_tables(league, &play);
    if league.relegated_count() > 0 && play.keeps_size() {
        league.set_relegated_count(play.sure_to_go_down(None) as u8);
    }
    if play.averages().is_some() {
        league.set_relegated_count((league.relegated_count() as i64).min(play.relegated_by_table()) as u8); // the others go by the averages
        league.set_relegation_playoff_count((league.relegation_playoff_count() as i64).min(play.play_offs_by_table()) as u8);
    }
    let nation = Nation(read_usize(league.competition().addr() + competition::NATION));
    write_u32(this + league::UPPER_DIVISION_ID, neighbour(&play, "rules.league_above", nation));
    write_u32(this + league::LOWER_DIVISION_ID, neighbour(&play, "rules.league_below", nation));
    if (league.upper_division_id() as i32) >= 0 && play.value("rules.promotion.direct").int() == Some(0) && stages::won_promotions(league) > 0 {
        // nobody goes straight up from it, and the leader marked as the champion would, beside the winner of the play-off
        league.set_league_flags(league.league_flags() & !league_flags::CHAMPION_STATUS);
    }
    league.set_stage_count(play.stage_count());
    stages::give_places(league, &play);
    let ties = play.ties().is_some();
    league.set_tiebreak_matches(ties as u32);
    league.set_season_closed(ties as u32); // the clubs level on points play before the season is closed
    create_main_schedule(league);
    1
}

/// The rounds of the league (stage -1) or of one of its stages; none for a table with no matches of its own.
unsafe extern "thiscall" fn create_schedule(this: u32, stage: u32, rounds: *mut i16, label: *mut i16, of_league: *mut i32) -> u32 {
    let Some(play) = Play::at(this) else { return 0 };
    let (table, name, league) = match stage as u8 as i8 {
        k @ 0.. => match play.stage(k as u32).filter(|s| s.window().is_none() && !s.shown_only()) {
            Some(stage) => (stage.rounds_of(League(this)).map_err(|why| play.log(&format!("stage {}: {}", k, why))).ok(), stage.label(), !stage.knockout()),
            None => return 0,
        },
        _ => (play.own_rounds(), play.table_label(), true),
    };
    let Some(table) = table else { return 0 };
    *label = name as i16;
    if !of_league.is_null() {
        *of_league = league as i32;
    }
    give_rounds(&table, if league { rounds::LEAGUE_RECORD as u32 } else { rounds::CUP_RECORD as u32 }, rounds)
}

/// The record of the division whose clubs play a league in a season: its own unless the file says another.
pub(crate) unsafe fn division(file: &Json, season: &Season, record: u32) -> u32 {
    value(file, "table.division", season).and_then(Json::str).and_then(|id| central::row_of(id)).map_or(record, |row| club_comp_record(row as u32))
}

/// The clubs of a league's own table in a season: its division's, in database order, or the ones of the section that is its
/// first group (`table.section`, which a format with other groups changes); of a state league, the ones that have it as their
/// second division (`table.club_field`: "reserve_division").
pub(crate) unsafe fn clubs_of(file: &Json, season: &Season, record: u32) -> Vec<Club> {
    let (division, section) = (division(file, season, record), value(file, "table.section", season).and_then(|s| central::row_of_ref(s)));
    let second = value(file, "table.club_field", season).and_then(Json::str) == Some("reserve_division");
    (0..read_i32(G_CLUB_COUNT) as i32).map(|k| club_at(k)).filter(|c| {
        let reserve = c.reserve_division();
        if second { reserve.addr() == division } else { c.division().addr() == division && section.is_none_or(|s| !reserve.is_null() && read_u32(reserve.addr()) == s) }
    }).collect()
}

/// The clubs of the division still to be given to the parallel tables of the season being made.
static LEFT: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(Vec::new());

/// The clubs of the last table made, with the ones of its parallel tables, in the order they were put in.
pub(crate) static DRAWN: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(Vec::new());

/// The sizes of the parallel tables still to be made of a league with fewer clubs than its file asks for.
static SHARED: std::sync::Mutex<std::collections::VecDeque<u32>> = std::sync::Mutex::new(std::collections::VecDeque::new());

/// The clubs of the next parallel table, `n` when the division has all of its clubs.
pub(crate) fn next_table(n: u32) -> Vec<u32> {
    let shared = SHARED.lock().unwrap_or_else(|e| e.into_inner()).pop_front();
    next_clubs(shared.unwrap_or(n))
}

/// The next clubs of the division, for a parallel table that does not say its own.
pub(crate) fn next_clubs(n: u32) -> Vec<u32> {
    let mut left = LEFT.lock().unwrap_or_else(|e| e.into_inner());
    let n = n.min(left.len() as u32);
    left.drain(..n as usize).collect()
}

/// Second teams that may not go up (`table.b_teams`: "barred", or by the rule of the country's file): the places are given out
/// as if they were not there.
pub(crate) unsafe fn bar_b_teams(table: League, play: &Play) {
    let all = play.value("table.b_teams").str() == Some("barred");
    if !all && !central::any() {
        return;
    }
    for row in (0..table.club_count().max(0) as u32).map(|k| table.table() + k * league_table_row::SIZE) {
        let club = Club(read_usize(row));
        if all && central_b_teams::is_second(club) || central_b_teams::held_back(club, table.competition().addr(), play) {
            write_u8(row + league_table_row::STATUS, 0xfc);
        }
    }
}

/// The table: the clubs of the division in database order, as almost every league of the original, or drawn
/// (`table.order`, `table.shuffle_best`: as a cup's entrants); then the prize fund and the TV money. With fewer clubs than
/// the file asks for the league is played by the ones there are.
pub(crate) unsafe extern "thiscall" fn create_table(this: u32) -> u32 {
    let league = League(this);
    let Some(play) = Play::at(this) else { return 0 };
    if !play.group_cup() && (central_foreign::rests(league.competition().addr()) || central_turnover::waits_for_another(league.competition().addr(), &play)) {
        central_mend::idle(league);
        return 1;
    }
    let mut first = play.season.clubs.max(0) as u32; // the clubs of this table; the others are of its parallel ones
    let mut clubs: Vec<u32> = if play.group_cup() {
        if ItaCupFields(this).entrant_clubs() == 0 {
            central_groups::write_book(this, &central_groups::who_enters(this, play.season.year));
        }
        first = central_groups::sizes_in(league, &play)[0];
        central_groups::book(league)
    } else {
        central_mend::division(league, &play)
    };
    clubs.truncate(play.clubs() as usize);
    if let Some(by) = play.value("table.order").str() {
        put_in_order_of(&play, &mut clubs, by, play.value("table.shuffle_best").int().map(|n| n.max(0) as u32));
    }
    let mut shared = std::collections::VecDeque::new();
    if !play.group_cup() && play.in_groups() {
        let mut sizes = play.group_sizes();
        // (a table with a section of its own in the database has the clubs of that one alone, and its parallel ones have theirs)
        let section = play.value("table.section");
        let own = !section.is_null() && central::row_of_ref(section).is_some();
        if !own && (clubs.len() as u32) < sizes.iter().sum() {
            sizes = cm0102_central::entrants::shared(&sizes.iter().map(|n| *n as usize).collect::<Vec<_>>(), clubs.len()).into_iter().map(|n| n as u32).collect();
            shared.extend(&sizes);
            first = shared.pop_front().unwrap_or(first);
        }
        clubs = central_clubs::in_their_groups(&play, clubs, &sizes);
    }
    *SHARED.lock().unwrap_or_else(|e| e.into_inner()) = shared;
    *DRAWN.lock().unwrap_or_else(|e| e.into_inner()) = clubs.clone();
    *LEFT.lock().unwrap_or_else(|e| e.into_inner()) = clubs.split_off(first.min(clubs.len() as u32) as usize);
    let summed = !play.sum_of().is_empty(); // no matches of its own
    let Some(legs) = (if clubs.len() < 2 { None } else if summed { Some(0) } else { central_mend::rounds(league, &play, clubs.len() as u32) }) else {
        play.log(&format!("{} clubs in the database", clubs.len()));
        if play.group_cup() {
            return 0;
        }
        central_mend::rest(league, &play);
        return 1;
    };
    if clubs.len() != (first as usize) {
        play.log(&format!("{} clubs in the database, not {}", clubs.len(), first));
    }
    league.set_club_count(clubs.len() as i16);
    let bands = that_fit([league.promoted_count(), league.promotion_playoff_count(), league.relegation_playoff_count(), league.relegated_count()], clubs.len());
    league.set_relegation_playoff_count(bands[2]);
    league.set_relegated_count(bands[3]);
    // the game counts the matches of a club on the first day and keeps the number for good: a season with other clubs or
    // round robins needs its own, and one that waited for more matches than there are would never end
    let ours = central_pairs::games(&play, -1, clubs.len() as u32).ok().flatten(); // of clubs that do not all meet: the game would count them all
    let plays = ours.unwrap_or((clubs.len() as i64 - 1) * legs);
    if summed {
        league.set_legs(0);
        league.set_games_per_club(play.matches_summed().clamp(0, 127) as i16);
    } else if ours.is_some() || league.games_per_club() != -1 && play.value("rules.games_per_club").int().is_none_or(|n| n > plays) {
        league.set_games_per_club(plays as i16);
    }
    let t = exe::crt_malloc((clubs.len() * (league_table_row::SIZE as usize)) as u32);
    league.set_table(t);
    league.set_table_column(0); // (a screen may have left the last season's in the order of the matches at home)
    if t == 0 {
        show_error_at(source_file(), 22);
        return 0;
    }
    for (row, club) in clubs.iter().enumerate() {
        exe::league_init_table_row(league, row as u32, Club(*club), 0, 0);
    }
    bar_b_teams(league, &play);
    central_points::begin_season(league, &play);
    central_points::update_averages(this, 0); // the screen has their page from the first day
    if let Some(share) = play.value("table.prize_share").int() {
        league.set_prize_fund(exe::league_calc_prize_fund(league, share as i32));
        league.set_prize_mode(1);
    }
    if central_points::pays_places(&play) {
        league.set_prize_mode(3); // the competition's own to give
    }
    match play.value("table.tv") {
        Json::Obj(by_division) => for (id, amount) in by_division {
            if let (Some(row), Some(amount)) = (central::row_of(id), amount.int()) {
                exe::league_pay_tv_rights(league, amount as i32, club_comp_record(row as u32));
            }
        },
        tv => if let Some(amount) = tv.int().filter(|n| *n != 0) {
            exe::league_pay_tv_rights(league, amount as i32, 0u32);
        },
    }
    1
}

/// The turnover of the season. The league with none above leads its ladder, as in the original: the clubs go up and
/// down (`central_turnover`), its own season is rebuilt and then each league below turns over. A league below rebuilds
/// its own when the one that leads calls it.
unsafe extern "thiscall" fn start_new_season(this: u32) -> u32 {
    let league = League(this);
    central_season::ended(league);
    central_mend::wake(league);
    let (table, source) = (create_table as *const () as u32, source_file());
    let play = Play::at(this).filter(|_| (league.upper_division_id() as i32) < 0);
    let start_stages = || if let Some(play) = Play::at(this) { stages::start(league, &play) };
    let Some(play) = play else {
        let next = Play::of(league.competition().addr(), league.year() as i32 + 1);
        // the boards of the clubs of a state look at their national division, whose place is the one they expect
        let state = next.as_ref().is_some_and(Play::by_state);
        let boards = |league: League| if state { renew_officials(league) } else { set_expectations_and_renew_officials(league) };
        let next = next.filter(|p| p.in_groups());
        if next.as_ref().is_some_and(|p| !p.matches_first()) {
            return grouped_league_new_season(league, table, stages::make_groups as *const () as u32, 1, source, [11, 12, 13, 14], "our league in groups, a new season");
        }
        league.set_season_closed(0);
        stages::drop_stages(league);
        if !rebuild_season(league, table, source, [11, 12, 13, 14], 1) {
            return 0;
        }
        if next.is_some() {
            // the boards and the officials, then the groups and the places the press expects
            let done = boards(league);
            start_stages();
            return done;
        }
        start_stages();
        return boards(league);
    };
    let levels = central_turnover::ladder(league.competition().addr(), &play);
    let lower = || {
        start_stages();
        // (one that starts when the league beside it ends waits for that day)
        let later = |division: u32| Play::at(division).is_some_and(|p| central_turnover::is_later(League(division).competition().addr(), &p));
        // (and one that had not begun the season that has just closed asks for the next one: that day will not come again)
        let closed = league.year() - 1;
        for division in levels.iter().skip(1).flat_map(|l| &l.held).map(|d| League(*d)).filter(|d| later(d.addr()) && d.year() < closed) {
            division.set_year(closed);
        }
        for division in levels.iter().skip(1).flat_map(|l| &l.held).filter(|d| !later(**d)) {
            bra_nat_first_call_virtual_no_args(*division, comp_vtable::START_NEW_SEASON);
        }
        central_turnover::restart_states(&play);
    };
    let move_clubs = || {
        central_turnover::move_clubs(league, &play, &levels, league.year() as i32 + 1);
        stages::drop_stages(league);
    };
    // a state league: the boards of its clubs look at their national division, whose place is the one they expect
    let state = play.by_state();
    if !state && play.value("turnover.state_exchange").is_null() {
        return top_division_turnover(league, move_clubs, table, source, [11, 12, 13, 14], lower);
    }
    // Brazil: the clubs of the other leagues move before what the boards of this one expect
    league.set_season_closed(0);
    move_clubs();
    if !rebuild_season(league, table, source, [11, 12, 13, 14], 1) {
        return 0;
    }
    lower();
    if state {
        return renew_officials(league);
    }
    set_expectations_and_renew_officials(league)
}

pub(crate) unsafe fn renew_officials(league: League) -> u32 {
    exe::officialsmanager_renew_officials(read_usize(G_OFFICIALS_MANAGER), league.competition().addr()) as u32
}

/// The points of a club in a match: as in every league, but a match won in extra time may be worth less
/// (`rules.points_extra_time`; the Japanese leagues), and one won on penalties more than a draw, which who loses there keeps
/// (`rules.points_shootout`; in the game the winner has the points of a draw and the loser none).
pub(crate) unsafe extern "thiscall" fn points_of(this: u32, club: u32, fixture: u32) -> u32 {
    let (league, p) = (League(this), Fixture(fixture));
    let said = |member: &str| Play::at(this).and_then(|play| play.value(member).int());
    let (extra, shoot_out) = ((p.home_goals_extra_time(), p.away_goals_extra_time()), (p.home_penalties(), p.away_penalties()));
    let ours = match () {
        _ if p.home_goals() != p.away_goals() => None,
        _ if league.match_rules() & 2 != 0 && extra.0 != extra.1 => said("rules.points_extra_time").map(|won| (extra, won, 0)),
        _ if p.tie_rules() & 0x21 != 0 && shoot_out.0 != shoot_out.1 => {
            let draw = league.draw_points() as i64;
            Some(said("rules.points_shootout").map_or((shoot_out, draw, 0), |won| (shoot_out, won, draw)))
        }
        _ => None,
    };
    ours.map_or_else(|| points_for_result(this, club, fixture), |((home, away), won, lost)| {
        let winner = if home > away { p.home_club() } else { p.away_club() };
        (if club == winner.addr() { won } else { lost }) as u8 as u32
    })
}

/// A result: what it gives the clubs in a ranking and what it pays, then the table or the stage it is of.
unsafe extern "thiscall" fn add_result(this: u32, fixture: u32, stats: u32) -> u32 {
    central_continental::ranking_result(this, fixture);
    if let Some(play) = Play::at(this).filter(|_| fixture != 0) {
        central_continental::match_money(this, &play, Fixture(fixture));
    }
    stages::add_result(this, fixture, stats)
}

/// Whether the season can turn over: at the top of a ladder, all of it over; one that rests, when its first match would
/// have been.
unsafe extern "thiscall" fn stages_complete(this: u32) -> u8 {
    let league = League(this);
    if (league.upper_division_id() as i32) >= 0 && Play::at(this).is_some_and(|p| central_turnover::is_later(league.competition().addr(), &p)) {
        return 0; // its own day starts it
    }
    let begun = league.active() != 0 || central_cup::began(this, league.round_dates(), true) != 0;
    (begun && all_stages_complete(this) != 0 && central_turnover::ready(league)) as u8
}

/// Whether the league is over: one that rests is, for the ladder and the stages that wait for it.
unsafe extern "thiscall" fn check_complete(this: u32, stages: u32, warn: u32) -> u8 {
    if League(this).active() == 0 { 1 } else { league_check_complete(this, stages, warn) }
}

unsafe extern "thiscall" fn drop_data_league(this: u32) {
    let (league, table, book) = (League(this), read_usize(this), ItaCupFields(this));
    stages::drop_stages(league);
    if league.stages() != 0 {
        exe::crt_free(league.stages());
        league.set_stages(0);
    }
    if book.entrant_clubs() != 0 { // a cup with groups; zero in a league
        exe::crt_free(book.entrant_clubs());
        book.set_entrant_clubs(0);
    }
    drop_plain_league(this, table);
}

unsafe extern "thiscall" fn delete_data_league(this: u32, flags: u32) -> u32 {
    delete_through(this, flags, drop_data_league as *const () as u32)
}
