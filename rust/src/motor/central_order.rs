//! Tables whose file asks for tie-breaks the game has no code for (`tiebreaks`, docs/COMPETITION_FILES.md, 3.1;
//! `cm0102_central::order` reads the list). The game sorts them (`League::sort_table`) and asks here which of two rows level on
//! points goes first. The cards of each club are counted in each table, match by match, from the game's own record of it, and
//! are in the save (`central_store::state`), with the goals of each match away from home: the game's statistics have the cards by
//! competition, with the ones of its knockouts, and its head-to-head has no goals away.

use super::central_pairs::said;
use super::central_play::Play;
use super::central_ties::STORED_ORDER;
use super::*;
use cm0102_central::json::{object, Json};
use cm0102_central::order::{self, Asked, By, Ground, Met, Of};
use cm0102_central::rules::TIEBREAKS;
use std::sync::Mutex;

/// The table being sorted, when its order is ours: what it goes by, the yellow and the red cards of each club and the goals it scored
/// away against each other one.
struct Order {
    asked: Asked,
    cards: Vec<(u32, [i32; 2])>,
    away: Vec<((u32, u32), i32)>,
    /// What the table before says of each club: the half point it lost (1) or got (-1) when its points came halved, and its place there.
    before: Vec<(u32, [i32; 2])>,
    /// The ranking of the clubs, when it is one of the tie-breaks.
    ranking: Option<central_ranking::Places>,
    id: &'static str,
    year: i32,
    /// The place of each club among the ones with its points, when two rows alone do not say it (`Asked::among_the_level`).
    places: Vec<(u32, u32)>,
}

unsafe fn club_of(row: LeagueTableRow) -> u32 {
    read_u32(read_usize(row.addr()))
}

/// What a row has in one of its three parts: of all the matches, of the ones at home or of the ones away.
unsafe fn has(row: LeagueTableRow, part: u32, of: Of) -> i32 {
    let at = |field: u32| read_i16(row.addr() + part + field) as i32;
    match of {
        Of::Points => at(league_table_row::POINTS),
        Of::Wins => read_u8(row.addr() + part + league_table_row::WON) as i32,
        Of::GoalDifference => at(league_table_row::GOALS_FOR) - at(league_table_row::GOALS_AGAINST),
        Of::GoalsFor => at(league_table_row::GOALS_FOR),
        Of::GoalsAgainst => -at(league_table_row::GOALS_AGAINST),
    }
}

/// What a row has against each other club of its table (`h2h_entry`), for a table that keeps it.
unsafe fn entries(row: LeagueTableRow, clubs: u32) -> impl Iterator<Item = u32> {
    let first = row.h2h_entries();
    (0..if first == 0 { 0 } else { clubs.saturating_sub(1) }).map(move |k| first + 14 * k)
}

impl Order {
    unsafe fn of(play: &Play, table: League, asked: Asked) -> Order {
        let stage = table.stage_index() as i8 as i32;
        let before = if asked.all().any(|b| matches!(b, By::Rounding | By::PlaceBefore)) { central_stages::of_the_table_before(play, table) } else { Vec::new() };
        let cards = if has_cards(asked.all()) { cards(play, stage) } else { Vec::new() };
        let away = if asked.all().any(|b| *b == By::HeadToHeadAwayGoals) { away_goals(play, stage) } else { Vec::new() };
        Order { ranking: ranking(play, &asked), asked, cards, away, before, id: play.id, year: play.season.year, places: Vec::new() }
    }

    /// The place of each row of a table among the ones with its points.
    unsafe fn places(&self, rows: &[u32]) -> Vec<u32> {
        let row = |k: u32| LeagueTableRow(rows[k as usize]);
        let mut out = vec![0; rows.len()];
        for points in (0..rows.len()).map(|k| row(k as u32).points()).collect::<std::collections::BTreeSet<_>>() {
            let level: Vec<u32> = (0..rows.len()).filter(|k| row(*k as u32).points() == points).map(|x| x as u32).collect();
            let value = |k: usize, by: &By| match *by {
                By::Opponents(of) => {
                    let met: Vec<u32> = entries(row(level[k as usize]), rows.len() as u32).filter(|e| read_u8(e + h2h_entry::PLAYED) != 0).map(|e| read_usize(e)).collect();
                    rows.iter().filter(|r| met.contains(&read_usize(**r))).map(|r| has(LeagueTableRow(*r), 0, of)).sum()
                }
                _ => self.value(row(level[k as usize]), by),
            };
            let met = |a: usize, b: usize| self.met(row(level[a as usize]), row(level[b as usize]), rows.len() as u32);
            for (k, place) in level.iter().zip(order::places(level.len(), &self.asked.by, &self.asked.three, &value, &met)) {
                out[*k as usize] = place;
            }
        }
        out.into_iter().map(|x| x as u32).collect::<Vec<_>>()
    }

    /// What a club did against another.
    unsafe fn met(&self, a: LeagueTableRow, b: LeagueTableRow, clubs: u32) -> Met {
        let Some(e) = entries(a, clubs).find(|e| read_usize(*e) == read_usize(b.addr())) else { return Met::default() };
        let pair = (club_of(a), club_of(b));
        Met {
            points: read_i16(e + h2h_entry::POINTS) as i32,
            wins: read_u8(e + h2h_entry::WON) as i32,
            scored: read_i16(e + h2h_entry::GOALS_FOR) as i32,
            taken: read_i16(e + h2h_entry::GOALS_AGAINST) as i32,
            away_goals: self.away.iter().find(|g| g.0 == pair).map_or(0, |g| g.1),
        }
    }

    /// What a club has of a tie-break: the greater goes first.
    unsafe fn value(&self, row: LeagueTableRow, by: &By) -> i32 {
        let club = club_of(row);
        match *by {
            By::GoalDifference => row.goals_for() as i32 - row.goals_against() as i32,
            By::GoalsFor => row.goals_for() as i32,
            By::Wins => row.won() as i32,
            By::HeadToHead => row.position() as i32, // where the game's `rank_by_head_to_head` leaves it
            By::AwayGoals => row.away_goals_for() as i32,
            By::Stored => -(row.position() as i32),
            By::GoalsAgainst => -(row.goals_against() as i32),
            By::Cards { yellow, red } => self.cards.iter().find(|c| c.0 == club).map_or(0, |c| -(yellow * c.1[0] + red * c.1[1])),
            By::Ranking => -self.ranking.as_ref().map_or(0, |places| places.place(club)),
            By::Lots => order::lot(club, self.id, self.year),
            By::At(ground, of) => has(row, if ground == Ground::Home { league_table_row::HOME_PLAYED } else { league_table_row::AWAY_PLAYED } - league_table_row::PLAYED, of),
            By::Rounding => self.before.iter().find(|b| b.0 == club).map_or(0, |b| b.1[0]),
            By::PlaceBefore => self.before.iter().find(|b| b.0 == club).map_or(0, |b| -b.1[1]),
            By::HeadToHeadAwayGoals | By::Opponents(_) => 0, // of the clubs around it: `places`
        }
    }
}

static ORDER: Mutex<Option<Order>> = Mutex::new(None);
/// Its address, 0 for none: every comparison of two rows of the game asks.
static SORTED: AtomicU32 = AtomicU32::new(0);

/// The tie-breaks of a table (−1 the competition's own) and the ones for three clubs or more: the ones it has, or the main ones.
fn lists(play: &Play, stage: i32) -> [Json; 2] {
    let of = |own: bool| ["tiebreaks", "tiebreaks_three"].map(|member| if own { said(play, stage, member) } else { play.value(&format!("rules.{member}")).clone() });
    match of(true) {
        [own, three] if own.arr().is_empty() && !three.arr().is_empty() => { let [main, _] = of(false); [main, three] }
        [own, _] if own.arr().is_empty() => of(false),
        own => own,
    }
}

/// The ranking of the clubs, when it is one of the tie-breaks.
unsafe fn ranking(play: &Play, asked: &Asked) -> Option<central_ranking::Places> {
    asked.all().any(|b| *b == By::Ranking).then(|| central_ranking::Places::of(play.id, &play.file, play.season.year))
}

/// What the file asks of a table that the game's codes do not say.
fn asked(play: &Play, stage: i32) -> Option<Asked> {
    let [list, three] = lists(play, stage);
    Asked::read(&list, &three)
}

/// The four codes of the game's table for a list it does not hold whole; `None` for one it does.
pub(crate) fn codes(play: &Play, stage: i32) -> Option<u32> {
    asked(play, stage).map(|asked| asked.codes())
}

fn has_cards<'a>(mut by: impl Iterator<Item = &'a By>) -> bool {
    by.any(|b| matches!(b, By::Cards { .. }))
}

fn state(id: &str, stage: i32) -> String {
    format!("{id}:cards:{stage}")
}

/// Counts the cards of a match in its table (`game`: the game's record of it) and the goals of the side away, when the order of the
/// table asks for them.
pub(crate) unsafe fn count(league: League, stage: i32, fixture: Fixture, game: u32) {
    if game == 0 || fixture.is_null() || !central::any() {
        return;
    }
    let Some(play) = Play::at(league.addr()).filter(|p| stage < 0 || p.stage(stage as u32).is_some_and(|s| !s.knockout())) else { return };
    let Some(asked) = asked(&play, stage).filter(|asked| has_cards(asked.all()) || asked.all().any(|b| *b == By::HeadToHeadAwayGoals)) else { return };
    let (name, year) = (state(play.id, stage), league.year() as i64);
    let mut kept = central_store::state(&name);
    if kept.get("year").int() != Some(year) {
        kept = object([("year", year.into()), ("clubs", Json::Obj(Vec::new()))]);
    }
    for (side, club) in [fixture.home_club(), fixture.away_club()].into_iter().enumerate() {
        let mut cards = [0i64; 2];
        for k in 0..20 {
            let row = MatchRecordRow(game + ((side * (match_record::SIDE_SIZE as usize)) as u32) + match_record::ROW_STAFF_ID + k * match_record_row::SIZE);
            if row.staff_id() >= 0 {
                let (yellow, red) = (row.yellow_cards() as i64, (row.red_card() != 0) as i64);
                cards = if yellow > 1 { [cards[0], cards[1] + 1] } else { [cards[0] + yellow, cards[1] + red] };
            }
        }
        if cards != [0, 0] {
            let of = format!("clubs.{}", read_u32(club.addr()));
            let sum: Vec<Json> = cards.iter().enumerate().map(|(k, n)| (n + kept.at(&of).arr().get(k).and_then(Json::int).unwrap_or(0)).into()).collect();
            kept.set(&of, sum);
        }
    }
    if asked.all().any(|b| *b == By::HeadToHeadAwayGoals) {
        let of = format!("away.{}-{}", read_u32(fixture.away_club().addr()), read_u32(fixture.home_club().addr()));
        let before = kept.at(&of).int().unwrap_or(0);
        kept.set(&of, before + fixture.away_goals().max(0) as i64);
    }
    central_store::set_state(&name, kept);
}

/// The cards of each club in a table, and in the ones whose points it brings along (`carry`). A group only shown has the ones
/// of the table it is inside.
fn cards(play: &Play, stage: i32) -> Vec<(u32, [i32; 2])> {
    let of = |k: i32| play.stage(k as u32).filter(|_| k >= 0);
    let stage = of(stage).filter(|s| s.shown_only()).map_or(stage, |s| s.inside());
    let brings = of(stage).is_some_and(|s| !s.value("carry").is_null());
    let mut out: Vec<(u32, [i32; 2])> = Vec::new();
    // (the stretches of a season count matches the season's own table has already)
    for k in (if brings { -1..=stage } else { stage..=stage }).filter(|k| *k == stage || of(*k).is_none_or(|s| s.window().is_none())) {
        central_store::with_state(&state(play.id, k), |kept| {
            let clubs = if kept.get("year").int() == Some(play.season.year as i64) { kept.get("clubs").members() } else { &[] };
            for (club, had) in clubs {
                let (club, had) = (club.parse().unwrap_or(u32::MAX), [0, 1].map(|k| had.arr().get(k).and_then(Json::int).unwrap_or(0) as i32));
                match out.iter_mut().find(|c| c.0 == club) {
                    Some((_, all)) => *all = [all[0] + had[0], all[1] + had[1]],
                    None => out.push((club, had)),
                }
            }
        });
    }
    out
}

/// The goals of each club at the ground of each other one, by the club and then its host.
fn away_goals(play: &Play, stage: i32) -> Vec<((u32, u32), i32)> {
    central_store::with_state(&state(play.id, stage), |kept| {
        let goals = if kept.get("year").int() == Some(play.season.year as i64) { kept.get("away").members() } else { &[] };
        goals.iter().filter_map(|(pair, n)| Some((pair.split_once('-').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))?, n.int()? as i32))).collect()
    })
}

/// Works out the order of a table that is about to be sorted (`rows`), when its file asks for one of ours; whether every place of it is
/// known then. The home and the away tables of the screens have the game's, and so does one in the order it was given (`central_ties`,
/// `decide_by_table`).
pub(crate) unsafe fn prepare(table: League, rows: u32) -> bool {
    SORTED.store(0, Relaxed);
    let record = table.competition().addr();
    if !central::any() || record == 0 || table.table_column() != 0 || read_u8(table.addr() + league::TIEBREAKS) == STORED_ORDER || central::class_of(record).is_none() {
        return false;
    }
    let (Some(play), stage) = (Play::at(table.addr()), table.stage_index() as i8 as i32) else { return false };
    let Some(asked) = asked(&play, stage) else { return false };
    let mut order = Order::of(&play, table, asked);
    let rows: Vec<u32> = (0..table.club_count().max(0) as u32).map(|k| rows + k * league_table_row::SIZE).collect();
    let known = order.asked.among_the_level() && rows.iter().all(|r| read_usize(*r) != 0);
    if known {
        order.places = rows.iter().map(|r| club_of(LeagueTableRow(*r))).zip(order.places(&rows)).collect();
    }
    *ORDER.lock().unwrap_or_else(|e| e.into_inner()) = Some(order);
    SORTED.store(table.addr(), Relaxed);
    known
}

/// The points of each club of a table, in its order, and its place among the ones that have them too, by the tie-breaks that have to be
/// level for a match to decide between two (`level`: `order::up_to`): two clubs with the same points and place are level.
pub(crate) unsafe fn level(play: &Play, table: League, level: &str) -> Vec<(u32, i16, u32)> {
    let (stage, rows) = (table.stage_index() as i8 as i32, central_stages::rows(table));
    let [mut list, three] = lists(play, stage);
    if list.arr().is_empty() {
        let codes = (0..4).map(|k| read_u8(table.addr() + league::TIEBREAKS + k) as u32).take_while(|code| *code != 0);
        list = codes.filter_map(|code| TIEBREAKS.get((code - 1) as usize)).map(|word| Json::from(*word)).collect::<Vec<_>>().into();
    }
    let order = Order::of(play, table, Asked { by: order::up_to(&list, level), three: order::up_to(&three, level) });
    rows.iter().zip(order.places(&rows)).map(|(r, place)| (read_usize(*r), LeagueTableRow(*r).points(), place)).collect()
}

/// Which of two rows level on points goes first (negative: `a`; 0: neither), by the tie-breaks of the file; `None` when the
/// order of the table is the game's.
pub(crate) unsafe fn compare(table: League, a: LeagueTableRow, b: LeagueTableRow) -> Option<i32> {
    if SORTED.load(Relaxed) != table.addr() || table.table_column() != 0 {
        return None;
    }
    let held = ORDER.lock().unwrap_or_else(|e| e.into_inner());
    let order = held.as_ref()?;
    if !order.places.is_empty() {
        let place = |row: LeagueTableRow| order.places.iter().find(|p| p.0 == club_of(row)).map_or(0, |p| p.1 as i32);
        return Some(place(a) - place(b));
    }
    Some(order.asked.by.iter().map(|by| order.value(b, by) - order.value(a, by)).find(|d| *d != 0).unwrap_or(0))
}

/// The same for clubs of several tables, which did not meet (the best of the seconds): what each row has of the other
/// tie-breaks, in their order, the greater first. `None` when the file asks for none of ours.
pub(crate) unsafe fn between(play: &Play, tables: &[League]) -> Option<impl Fn(u32) -> Vec<i32>> {
    let stage = |t: &League| t.stage_index() as i8 as i32;
    let mut asked = asked(play, stage(tables.first()?))?;
    asked.by.retain(|b| !matches!(b, By::HeadToHead | By::HeadToHeadAwayGoals | By::Opponents(_) | By::Stored));
    let cards = if has_cards(asked.by.iter()) { tables.iter().flat_map(|t| cards(play, stage(t))).collect() } else { Vec::new() };
    let order = Order { ranking: ranking(play, &asked), asked, cards, away: Vec::new(), before: Vec::new(), id: play.id, year: play.season.year, places: Vec::new() };
    Some(move |row: u32| order.asked.by.iter().map(|by| order.value(LeagueTableRow(row), by)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use cm0102_central::season::Season;

    /// Three clubs level in everything the game compares: the red cards, then the yellow ones, then the lots.
    #[test]
    fn the_cards_and_the_lots() {
        let clubs: Vec<[u8; 8]> = (0..4u32).map(|k| { let mut c = [0; 8]; c[..4].copy_from_slice(&(500 + k).to_le_bytes()); c }).collect();
        let mut rows = [[0u8; league_table_row::SIZE as usize]; 4];
        let mut table = vec![0u8; LEAGUE_OBJECT_SIZE as u32 as usize];
        unsafe {
            for (row, club) in rows.iter_mut().zip(&clubs) {
                write_usize(row.as_mut_ptr() as u32, club.as_ptr() as u32);
            }
            let table = League(table.as_mut_ptr() as u32);
            let row = |k: u32| LeagueTableRow(rows[k as usize].as_ptr() as u32);
            assert_eq!(compare(table, row(0), row(1)), None);
            let asked = Asked::read(&Json::parse(r#"["wins", "goal_difference", "goals_for", "head_to_head", "fewest_reds", "fewest_yellows", "lots"]"#).unwrap(), &Json::Null).unwrap();
            *ORDER.lock().unwrap() = Some(Order { asked, cards: vec![(500, [2, 1]), (501, [9, 0]), (502, [3, 0])], away: Vec::new(), before: Vec::new(), ranking: None, id: "x", year: 2001, places: Vec::new() });
            SORTED.store(table.addr(), Relaxed);
            let first = |a: u32, b: u32| compare(table, row(a), row(b)).unwrap().signum();
            assert_eq!((first(0, 1), first(1, 0), first(2, 1), first(3, 2)), (1, -1, -1, -1), "a red card, then the yellow ones; none at all goes first");
            ORDER.lock().unwrap().as_mut().unwrap().cards.clear();
            let lots = (order::lot(501, "x", 2001) - order::lot(500, "x", 2001)).signum();
            assert_eq!((first(0, 1), first(1, 0)), (lots, -lots));
            SORTED.store(0, Relaxed);
            // the best of several groups: the head-to-head says nothing of clubs that did not meet
            let play = |list: &str| Play { id: "x", file: std::sync::Arc::new(Json::parse(&format!(r#"{{"rules": {{"tiebreaks": [{list}]}}}}"#)).unwrap()),
                season: Season { year: 2001, ..Season::default() }, mended: false, list_drawn: Default::default(), pots_drawn: Default::default() };
            write_i16(row(1).addr() + league_table_row::GOALS_FOR, 3);
            let of = between(&play(r#""goals_for", "head_to_head", "lots""#), &[table]).unwrap();
            assert_eq!([0, 1].map(|k| of(row(k).addr())), [vec![0, order::lot(500, "x", 2001)], vec![3, order::lot(501, "x", 2001)]]);
            assert!(between(&play(r#""goals_for", "head_to_head""#), &[table]).is_none(), "the game's own");
        }
    }

    /// Four clubs level on points: by what each did away, by the opponents it met, by the matches among the ones still level and by the goals
    /// away in them; and which of them are level on everything.
    #[test]
    fn what_the_clubs_around_say() {
        let clubs: Vec<[u8; 8]> = (0..4u32).map(|k| { let mut c = [0; 8]; c[..4].copy_from_slice(&(600 + k).to_le_bytes()); c }).collect();
        let (mut rows, mut met) = (vec![0u8; (4 * league_table_row::SIZE) as usize], vec![0u8; 4 * 3 * 14]);
        let mut table = vec![0u8; LEAGUE_OBJECT_SIZE as u32 as usize];
        unsafe {
            let table = League(table.as_mut_ptr() as u32);
            table.set_comp_type(comp_type::LEAGUE);
            table.set_stage_index(stage_index::MAIN);
            table.set_table(rows.as_mut_ptr() as u32);
            table.set_club_count(4);
            let row = |k: u32| table.table() + k * league_table_row::SIZE;
            // the home club, the away club and the score
            for (home, away, goals) in [(0, 1, [1, 0]), (1, 0, [2, 1]), (2, 3, [0, 0]), (0, 2, [0, 1]), (3, 0, [0, 4])] {
                for (own, rival, scored, taken, at) in [(home, away, goals[0], goals[1], league_table_row::HOME_PLAYED), (away, home, goals[1], goals[0], league_table_row::AWAY_PLAYED)] {
                    write_usize(row(own), clubs[own as usize].as_ptr() as u32);
                    write_usize(row(own) + league_table_row::H2H_ENTRIES, met.as_mut_ptr() as u32 + 42 * own);
                    let e = met.as_mut_ptr() as u32 + 42 * own + 14 * (rival - (rival > own) as u32);
                    write_usize(e, clubs[rival as usize].as_ptr() as u32);
                    let part = at - league_table_row::PLAYED;
                    for of in [0, part] {
                        increment_u8(row(own) + of + league_table_row::PLAYED);
                        league_add_i16(row(own) + of + league_table_row::GOALS_FOR, scored);
                        league_add_i16(row(own) + of + league_table_row::GOALS_AGAINST, taken);
                    }
                    increment_u8(e + h2h_entry::PLAYED);
                    league_add_i16(e + h2h_entry::GOALS_FOR, scored);
                    league_add_i16(e + h2h_entry::GOALS_AGAINST, taken);
                    if scored > taken {
                        [row(own) + league_table_row::WON, row(own) + part + league_table_row::WON, e + h2h_entry::WON].iter().for_each(|a| increment_u8(*a));
                    }
                    league_add_i16(e + h2h_entry::POINTS, if scored == taken { 1 } else { 3 * (scored > taken) as i16 });
                }
            }
            let rows: Vec<u32> = (0..4).map(row).collect();
            let order = |list: &str, away: &[((u32, u32), i32)]| Order { asked: Asked { by: order::read(&Json::parse(list).unwrap()), three: Vec::new() }, cards: Vec::new(), away: away.to_vec(), before: vec![(600, [-1, 0]), (601, [0, 2]), (602, [1, 1])], ranking: None, id: "x", year: 2001, places: Vec::new() };
            let places = |list: &str| order(list, &[]).places(&rows);
            // away: 0 won 4-0 and lost 1-2, 1 lost, 2 won, 3 drew
            assert_eq!((places(r#"["away_wins"]"#), places(r#"["away_goal_difference"]"#), places(r#"["away_goals_against"]"#)), (vec![0, 2, 0, 2], vec![0, 3, 1, 2], vec![3, 2, 0, 0]));
            assert_eq!((places(r#"["home_goals"]"#), places(r#"["home_goal_difference"]"#)), (vec![1, 0, 2, 2], vec![1, 0, 1, 3]));
            // 0 met 1, 2 and 3; 1 met 0 alone; 2 met 0 and 3; 3 met 0 and 2: their goals in all (6, 2, 1, 0)
            assert_eq!(places(r#"["opponents_goals"]"#), [3, 1, 1, 0]); // 3, 6, 6 and 7 goals
            // the half point each had in the table before, and its place there
            assert_eq!((places(r#"["rounding"]"#), places(r#"["place_before"]"#)), (vec![3, 1, 0, 1], vec![0, 3, 2, 0]));
            // of the matches among the four, and of 0 and 1 alone, a win each: the goals away
            assert_eq!(places(r#"["head_to_head"]"#), [0, 2, 1, 3]);
            write_i16(row(2) + league_table_row::POINTS, 9);
            write_i16(row(3) + league_table_row::POINTS, 1);
            assert_eq!(places(r#"["head_to_head"]"#), [0, 0, 0, 0]);
            assert_eq!(order(r#"["head_to_head", "head_to_head_away_goals"]"#, &[((600, 601), 1), ((601, 600), 0)]).places(&rows), [0, 1, 0, 0]);
            assert_eq!(order(r#"["head_to_head", "head_to_head_away_goals"]"#, &[((600, 601), 1), ((601, 600), 1)]).places(&rows), [0, 0, 0, 0]);
            // level on everything the file asks of them, or up to one
            let play = |rules: &str| Play { id: "x", file: std::sync::Arc::new(Json::parse(&format!(r#"{{"rules": {{{rules}}}}}"#)).unwrap()),
                season: Season { year: 2001, ..Season::default() }, mended: false, list_drawn: Default::default(), pots_drawn: Default::default() };
            let same = |rules: &str, up_to: &str| { let of = level(&play(rules), table, up_to); (of[0].1, of[0].2) == (of[1].1, of[1].2) };
            assert_eq!((same(r#""tiebreaks": ["head_to_head", "lots"]"#, "all"), same(r#""tiebreaks": ["head_to_head", "wins"]"#, "head_to_head"), same(r#""tiebreaks": ["head_to_head", "wins"]"#, "all")), (true, true, false));
            // a stage with a list for three alone has the main one for two
            let of = |stage: &str| lists(&play(&format!(r#""tiebreaks": ["wins"]}}, "stages": [{{"type": "league", "stage": 0{stage}}}], "about": {{"#)), 0).map(|list| list.arr().len());
            assert_eq!((of(""), of(r#", "tiebreaks_three": ["wins", "lots"]"#), of(r#", "tiebreaks": ["wins", "goals_for", "lots"]"#)), ([1, 0], [1, 2], [3, 0]));
            // without a list, the codes of the table
            write_u32(table.addr() + league::TIEBREAKS, 0x0304);
            assert_eq!((same("", "all"), same("", "points")), (false, true));
        }
    }
}
