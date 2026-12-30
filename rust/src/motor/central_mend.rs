//! What the hub builds is put right before the game has it (docs/COMPETITION_FILES.md, 3.6): the clubs of a
//! division, the rounds of a season, who takes an empty place, the league that has nobody to play it, and the same look at
//! what a save brings. Where nothing is wrong nothing is written, and every repair says so (`central_guard::mended`).
use super::central_gate::language;
use super::central_guard::{broken, mended};
use super::central_play::Play;
use super::central_world::Career;
use super::*;
use cm0102_central::calendar::{days_of, share_clubs};
use cm0102_central::entrants::{of_states, World};
use cm0102_central::json::Json;
use cm0102_central::lang::Lang;
use cm0102_central::mend;
use cm0102_central::rounds::LEAGUE_RECORD;
use std::cmp::Reverse;
use std::sync::{Arc, Mutex};

/// A repair told in the language of the game: `en` or `pt`.
pub(crate) unsafe fn tell(play: &Play, en: String, pt: String) {
    mended(play, if language() == Lang::Pt { pt } else { en });
}

/// The names of some clubs, one after the other.
pub(crate) unsafe fn names(clubs: &[u32]) -> String {
    clubs.iter().filter(|c| **c != 0).map(|c| central_names::text(c + club::NAME)).collect::<Vec<_>>().join(", ")
}

/// The name of a competition.
pub(crate) unsafe fn name_of(record: u32) -> String {
    central_names::text(record + competition::NAME)
}

/// The name of the competition of a file.
pub(crate) unsafe fn title(play: &Play) -> String {
    central::row_of(play.id).map_or(play.id.to_string(), |row| name_of(club_comp_record(row as u32)))
}

/// The clubs of the competition's country, of its state (`of_states`) or of its confederation, the best first: who takes a place
/// no table can fill. In one of youth teams, the teams of the best clubs.
pub(crate) unsafe fn best_of(play: &Play) -> Vec<u32> {
    let (known, youth) = (central_youth::known(), cm0102_central::teams::youth(&play.file));
    let nation = play.value("identity.nation").str().and_then(central::nation_row);
    let confederation = play.value("identity.confederation").str();
    let world = play.world();
    let states = of_states(&play.file, &play.season, &world);
    let here = |k: &u32| match nation {
        Some(nation) => world.club(*k as usize).nation == nation && (states.is_empty() || states.contains(&world.club(*k as usize).section)),
        None => confederation.is_some_and(|c| world.in_confederation(*k as usize, c)),
    };
    let goes = |k: &u32| if youth { known.youth(*k).is_some() } else { !world.b_team(*k as usize) && !known.made(*k) && !is_all_star_team(club_at(*k as i32)) };
    let mut out: Vec<u32> = world.rows().filter(|k| here(&(*k as u32)) && goes(&(*k as u32))).map(|x| x as u32).collect();
    out.sort_by_key(|k| Reverse(club_at(*k as i32).reputation()));
    out.into_iter().map(|k| if youth { known.youth(k).unwrap_or(k) } else { k }).map(|k| club_at(k as i32).addr()).collect()
}

/// The clubs of a league as its table takes them, with as many as its season asks for while there are any: the best of the
/// division below come in, then the best of the country in no league (`central_turnover::fill`; of a state's league, the best of
/// the state), and the ones too many go down: a repair that is told, unless the file has the league change its number this year. A division
/// only a part of which is the league's table, or that is another competition's, is left as it is.
pub(crate) unsafe fn division(league: League, play: &Play) -> Vec<u32> {
    let record = league.competition().addr();
    let clubs = || central_league::clubs_of(&play.file, &play.season, record).iter().map(|c| c.addr()).collect::<Vec<u32>>();
    let second = play.value("table.club_field").str() == Some("reserve_division");
    let field = if second { club::RESERVE_DIVISION } else { club::DIVISION };
    // what a test breaks: one club alone in one season, or so many clubs less
    if broken("alone", play.id) == Some(play.season.year as i64) {
        return clubs().into_iter().take(1).collect();
    }
    for club in clubs().iter().rev().take(broken("empty", play.id).map_or(0, |n| (n.max(0) as u32 as usize))) {
        write_usize(club + field, if second { 0 } else { central_turnover::outside(read_usize(record + competition::NATION)) });
    }
    let own = clubs();
    let want = play.clubs();
    let of_another = !play.value("table.section").is_null() || central_league::division(&play.file, &play.season, record) != record;
    let alone = second && !central_turnover::in_a_ladder(record, play);
    // (a state's league in no ladder has the clubs it has, but the season its file asks for fewer than the one before the last ones leave it)
    let fewer = alone && own.len() > (want as usize) && Play::of(record, play.season.year - 1).is_some_and(|before| before.clubs() > want);
    if want < 2 || own.len() == (want as usize) || alone && own.len() > (want as usize) && !fewer || of_another {
        return own;
    }
    if fewer {
        central_turnover::send_away(record, play);
    } else if alone {
        best_of(play).into_iter().filter(|c| !own.contains(c)).take((want - (own.len() as u32)) as usize).for_each(|c| write_usize(c + field, record));
    } else {
        central_turnover::settle_one(record, play);
    }
    let now = clubs();
    let came: Vec<u32> = now.iter().copied().filter(|c| !own.contains(c)).collect();
    let went: Vec<u32> = own.iter().copied().filter(|c| !now.contains(c)).collect();
    // (a league that had all its clubs and whose file has another number of them this year grows, or shrinks: it is the rule, not a repair)
    if Play::of(record, play.season.year - 1).is_some_and(|before| before.clubs() == (own.len() as u32)) {
        play.log(&format!("{} clubs from {}: in {}; out {}", want, own.len(), names(&came), names(&went)));
        return now;
    }
    if !came.is_empty() {
        let (who, title) = (names(&came), title(play));
        match want.saturating_sub(own.len() as u32) {
            1 => tell(play, format!("{title} had an empty place; {who} came in"), format!("{title} tinha um lugar vazio; entrou {who}")),
            n => tell(play, format!("{title} had {n} empty places; {who} came in"), format!("{title} tinha {n} lugares vazios; entraram: {who}")),
        }
    }
    if !went.is_empty() {
        let (who, title) = (names(&went), title(play));
        match went.len() {
            1 => tell(play, format!("{title} had one club too many; {who} went out"), format!("{title} tinha um clube a mais; saiu {who}")),
            n => tell(play, format!("{title} had {n} clubs too many; {who} went out"), format!("{title} tinha {n} clubes a mais; saíram: {who}")),
        }
    }
    now
}

/// The files with a calendar made again, each for one season of one career.
#[allow(clippy::type_complexity)]
static CALENDARS: Mutex<Vec<(u32, &'static str, i32, Arc<Json>)>> = Mutex::new(Vec::new());

/// The file of a season whose calendar was made again.
pub(crate) fn with_calendar(id: &str, year: i32) -> Option<Arc<Json>> {
    let list = CALENDARS.lock().unwrap_or_else(|e| e.into_inner());
    list.iter().find(|c| c.1 == id && c.2 == year && c.0 == central_store::generation()).map(|c| c.3.clone())
}

/// Makes the calendar of a season again for so many clubs, clear of the days of the other competitions its clubs may play;
/// `None` when the season cannot hold one round robin.
unsafe fn make_calendar(play: &Play, clubs: u32, games: Option<i64>) -> Option<i64> {
    let nation = play.value("identity.nation").str().map(str::to_string);
    let file = nation.as_ref().and_then(|n| central::file(&format!("nation:{}", n)));
    let others = central::comp_ids().into_iter().filter(|id| *id != play.id && central::active(id)).filter_map(central::file);
    let taken: Vec<_> = others.filter(|f| share_clubs(&play.file, f)).flat_map(|f| days_of(&f, play.season.year)).collect();
    let (made, legs) = mend::calendar(&play.file, file.as_deref().unwrap_or(&Json::Null), &play.season, clubs as i64, games, &taken)?;
    let mut list = CALENDARS.lock().unwrap_or_else(|e| e.into_inner());
    list.retain(|c| c.0 == central_store::generation() && (c.1 != play.id || c.2 != play.season.year));
    list.push((central_store::generation(), play.id, play.season.year, Arc::new(made)));
    Some(legs)
}

/// Sees that a league has the rounds its clubs play, which the game reads without asking how many there are: a calendar
/// short of them is made again (`make_calendar`), with a round robin less when the season cannot hold them. The round robins
/// of the season; `None` when it cannot have even one.
pub(crate) unsafe fn rounds(league: League, play: &Play, clubs: u32) -> Option<i64> {
    let games = central_pairs::games(play, -1, clubs).map_err(|why| play.log(&why)).ok()?;
    let needed = games.unwrap_or(play.season.legs * mend::a_leg(clubs as i64));
    let had = league.round_count() as i64;
    if had >= needed {
        return Some(play.season.legs);
    }
    if !play.group_cup() {
        if let Some(legs) = make_calendar(play, clubs, games) {
            if league.round_dates() != 0 {
                exe::crt_free(league.round_dates());
                league.set_round_dates(0);
            }
            league.set_legs(legs as i16);
            create_main_schedule(league);
        }
    }
    let legs = mend::legs_held(league.round_count() as i64, league.legs() as i64, clubs as i64, games);
    if legs < 1 {
        play.log(&format!("{} rounds in the calendar, {} clubs play {}", had, clubs, needed));
        return None;
    }
    league.set_legs(legs as i16);
    tell(play, format!("the calendar of {} had {} rounds and {} clubs play {}; now it has {}, for {} round robins", title(play), had, clubs, needed, league.round_count(), legs),
        format!("o calendário de {} tinha {} rodadas e {} clubes jogam {}; agora tem {}, para {} turnos", title(play), had, clubs, needed, league.round_count(), legs));
    Some(legs)
}

/// The most rows a table has.
const MOST_ROWS: u32 = 128;

/// A league without a season is closed and has no clubs, as a cup with groups (`central_groups::rest`), over as many empty
/// rows as a table may have: the game reads the first places of a league that is over without asking how many it has.
unsafe fn empty(league: League) {
    if league.table() == 0 {
        league.set_table(exe::crt_calloc(MOST_ROWS, league_table_row::SIZE as u32));
    }
    central_groups::rest(league);
}

/// A league nobody can play this season: it rests; its turnover exchanges clubs by the last final table (`last_table`) and
/// asks again. One whose file asks for no clubs (a division that is no more) rests in silence: nothing was put right.
pub(crate) unsafe fn rest(league: League, play: &Play) {
    idle(league);
    if play.clubs() == 0 {
        return;
    }
    tell(play, format!("{} is not held this season: there are no clubs, or no days, to play it", title(play)),
        format!("{} não será disputada nesta temporada: faltam clubes, ou datas, para ela", title(play)));
}

/// A league without a season for now: at rest, or waiting for the one beside it to end (`central_turnover::waits_for_another`).
pub(crate) unsafe fn idle(league: League) {
    league.set_active(0);
    empty(league);
    if league.round_dates() == 0 {
        league.set_round_dates(exe::crt_calloc(1, LEAGUE_RECORD as u32)); // the game reads the last round of any league
        league.set_round_count(1);
        if league.round_dates() != 0 {
            write_i16(league.round_dates() + league_round_date::YEAR_OFFSET, 1); // its turnover is not before (`central_cup::began`)
        }
    }
}

/// The table a league that rested turns over with: the clubs of its division by the last final table, where the ones that
/// have come down from the league above since are the first and the ones that have come up the last, with the marks of its
/// bands. The clubs go up and down by it, and it is the place of last season the cups of the game's own code ask each club
/// for (the Coppa Italia takes the first three of the Serie B).
/// ponytail: one table for a league in groups too; the winners of its play-offs are the next ones (`exchange_again`).
pub(crate) unsafe fn last_table(league: League) {
    let Some(play) = Play::at(league.addr()).filter(|p| !p.group_cup() && league.club_count() == 0) else { return };
    let record = league.competition().addr();
    if play.value("table.club_field").str() == Some("reserve_division") || central_league::division(&play.file, &play.season, record) != record {
        return;
    }
    let above = league.upper_division_id() as i32;
    let mut clubs: Vec<Club> = (0..Career.clubs()).map(|k| club_at(k as i32)).filter(|c| c.division().addr() == record).collect();
    clubs.sort_by_key(|c| (match read_usize(c.addr() + club::LAST_DIVISION) {
        last if last == record => read_i8(c.addr() + club::LAST_POSITION) as i32,
        last if above >= 0 && last == club_comp_record(above as u32) => -1,
        _ => i32::MAX,
    }, Reverse(c.reputation())));
    clubs.truncate((MOST_ROWS as u32 - 1) as usize);
    if clubs.len() < 2 {
        return;
    }
    let table = exe::crt_calloc(clubs.len() as u32, league_table_row::SIZE as u32);
    if table == 0 {
        return;
    }
    if league.table() != 0 {
        exe::crt_free(league.table());
    }
    league.set_table(table);
    league.set_club_count(clubs.len() as i16);
    let band = |name: &str| play.value(&format!("rules.promotion.{}", name)).int().unwrap_or(0).max(0) as u32;
    let (up, down) = (if above >= 0 { band("direct") } else { 0 }, band("relegated"));
    for (k, club) in clubs.iter().enumerate() {
        let row = table + ((k * (league_table_row::SIZE as usize)) as u32);
        write_usize(row, club.addr());
        write_u8(row + league_table_row::POSITION, k as u8);
        write_u8(row + league_table_row::STATUS, if k < (up as usize) { 0 } else if k + (down as usize) >= clubs.len() { 3 } else { table_status::UNDECIDED });
    }
}

/// A league about to have a new season: one that rested has nothing left of it.
pub(crate) unsafe fn wake(league: League) {
    if league.active() == 0 && league.table() != 0 {
        exe::crt_free(league.table()); // the rows of `rest` or of `last_table`, which have nothing of their own
        league.set_table(0);
        league.set_club_count(0);
    }
    league.set_active(1);
}

/// What a save brings of a league, looked at: one that rests has its empty rows again, a calendar that was made again is
/// made as it was, and the clubs of its tables have it as their division.
pub(crate) unsafe fn loaded(league: League) {
    if league.active() == 0 {
        return empty(league);
    }
    let Some(play) = Play::at(league.addr()) else { return };
    let clubs = league.club_count().max(0) as u32;
    let rounds = play.rounds(true).map_or(0, |t| t.len() / LEAGUE_RECORD) as i64;
    let games = central_pairs::games(&play, -1, clubs).ok().flatten();
    if clubs > 1 && rounds < games.unwrap_or(league.legs() as i64 * mend::a_leg(clubs as i64)) && make_calendar(&play, clubs, games).is_none() {
        play.log("the calendar of the save stays as it is");
    }
    let record = league.competition().addr();
    if play.value("table.club_field").str() == Some("reserve_division") || central_league::division(&play.file, &play.season, record) != record {
        return;
    }
    for table in central_stages::tables(league) {
        for club in (0..table.club_count().max(0) as u32).map(|k| Club(read_usize(table.table() + k * league_table_row::SIZE))) {
            if !club.is_null() && club.division().addr() != record {
                write_usize(club.addr() + club::DIVISION, record);
                tell(&play, format!("{} plays in {} and was in another division", names(&[club.addr()]), title(&play)),
                    format!("{} joga em {} e estava em outra divisão", names(&[club.addr()]), title(&play)));
            }
        }
    }
}
