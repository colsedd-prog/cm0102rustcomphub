//! Points that are not of a table's own matches, in the leagues the hub plays (docs/COMPETITION_FILES.md, 3.4):
//! the ones the clubs begin with (`deductions`, `starting_points`), and the averages of several seasons by which a league
//! sends clubs down (`class.modes.relegation`: "average_3_seasons", as the game's two leagues of Argentina). What the past
//! seasons gave is kept in the career's save (`central_store::set_state`); the game's own rows of averages, which its screen
//! of the competition shows, are worked out from it. And the money of each place of a table (`place_prizes`).

use super::central_play::Play;
use super::central_stages::{beaten, is_over, place_of_stage, settled, stage_object, tables};
use super::*;
use cm0102_central::json::{object, Json};
use cm0102_central::points::{at_start, averages, counted, lacking, worst, Averages};
use cm0102_central::season::{stage_at, stage_value};
use std::collections::BTreeMap;

/// The place in the tables of virtual routines of the update of the averages (`update_relegation_averages`), which the
/// screen of the competition calls before it shows them.
pub(crate) const UPDATE_AVERAGES: u32 = UPDATE_RELEGATION_AVERAGES_SLOT;

unsafe fn rows(table: League) -> impl Iterator<Item = u32> {
    (0..table.club_count().max(0) as u32).map(move |k| table.table() + k * league_table_row::SIZE)
}

/// A new table's clubs begin with the points the file says: the ones `taken` from a club and the ones `given` by the `place`
/// it has among them (and the points it won before). Whether any did.
unsafe fn begin(table: League, play: &Play, taken: &Json, given: &Json, place: impl Fn(u32) -> (u32, i64)) -> bool {
    if taken.arr().is_empty() && given.is_null() || table.table() == 0 {
        return false;
    }
    let nation = play.value("identity.nation").str().and_then(central::nation_row);
    let taken: Vec<(Option<u32>, i64)> = taken.arr().iter().map(|d| (central_names::club(d.get("club"), nation), d.get("points").int().unwrap_or(0))).collect();
    let mut told = Vec::new();
    for row in rows(table).filter(|row| read_usize(*row) != 0) {
        let club = read_usize(row);
        let (at, won) = place(club);
        let points = at_start(given, at as usize, won) + taken.iter().filter(|t| t.0 == Some(read_u32(club))).map(|t| t.1).sum::<i64>();
        if points != 0 {
            for column in [league_table_row::POINTS, league_table_row::AWAY_POINTS] { // as the game's packs do it
                write_i16(row + column, read_i16(row + column).wrapping_add(points as i16));
            }
            told.push(format!("{} {:+}", central_mend::names(&[club]), points));
        }
    }
    if !told.is_empty() {
        play.log(&format!("clubs that begin with points of their own: {}", told.join(", ")));
    }
    !told.is_empty()
}

/// The points of the season's own tables: by the place of each club in the last season of this division.
pub(crate) unsafe fn begin_season(table: League, play: &Play) {
    let place = |club: u32| (central_turnover::last_place(Club(club), play.by_state()).unwrap_or(0).max(0) as u32, 0);
    if begin(table, play, play.value("deductions"), play.value("starting_points"), place) {
        exe::league_sort_table(table, 0u32);
    }
}

/// The points taken from the clubs of a league the game's own code plays, before its matches are drawn: they are drawn by the
/// order of the table, which stays until the first results.
pub(crate) unsafe fn begin_the_codes_own(league: League) {
    if !central::any() || league.stage_index() != stage_index::MAIN || central::class_of(league.competition().addr()).is_some() {
        return;
    }
    if let Some(play) = Play::at(league.addr()) {
        begin(league, &play, play.value("deductions"), &Json::Null, |_| (0, 0));
    }
}

/// The points of a later table: by the order its clubs come to it in, and what each won in the last table before.
pub(crate) unsafe fn begin_stage(table: League, play: &Play, taken: &Json, given: &Json, clubs: &[u32], before: &[League]) {
    let won = |club: u32| before.iter().rev().find_map(|t| table_row_of_club(t.table(), t.club_count(), club)).map_or(0, |row| read_i16(row + league_table_row::POINTS) as i64);
    if begin(table, play, taken, given, |club| (clubs.iter().position(|c| *c == club).map_or(0, |k| ((k + 1) as u32)), won(club))) {
        exe::league_sort_table(table, 0u32);
    }
}

/// The money of the places of the competition's own table (`table.place_prizes`), or of the first group of a cup's.
fn own_prizes(play: &Play) -> &Json {
    let of_the_cup = || stage_at(&play.file, -1, true).and_then(|(item, _)| stage_value(&play.file, item, "place_prizes", &play.season));
    if play.group_cup() { of_the_cup().unwrap_or(play.value("table.place_prizes")) } else { play.value("table.place_prizes") }
}

/// Whether the clubs of the competition's own table are paid by their places: the game then asks `pay_places` when it is over.
pub(crate) fn pays_places(play: &Play) -> bool {
    !own_prizes(play).arr().is_empty()
}

/// Pays the clubs of a table that is over by its places (`place_prizes`: what the first is paid, the second...); the game calls
/// it for the ones whose money is the competition's to give (`prize_mode` 3).
pub(crate) unsafe extern "thiscall" fn pay_places(this: u32, table: u32) {
    let (league, table) = (League(this), League(table));
    let Some(play) = Play::at(this) else { return };
    let of_stage = (0..play.stage_count()).find(|k| stage_object(league, *k) == Some(table.addr())).and_then(|k| play.stage(k));
    let prizes = of_stage.as_ref().map_or_else(|| own_prizes(&play), |s| s.value("place_prizes"));
    let mut told = Vec::new();
    for (k, (row, amount)) in central_stages::rows(table).into_iter().zip(prizes.arr()).enumerate() {
        let (club, amount) = (read_usize(row), amount.int().unwrap_or(0).clamp(0, i32::MAX as i64) as i32);
        if club == 0 || amount == 0 {
            continue;
        }
        exe::finance_add_prize_money(european_cup_club_finance(club), amount);
        told.push(format!("{} {}", central_mend::names(&[club]), amount));
        if amount > 1000 { // as a league's prizes (`pay_prize_money`)
            let news: unsafe extern "thiscall" fn(u32, u32, u32, u32, u32, u32, u32, i32) = core::mem::transmute(FN_COMP_SEND_PRIZE_MONEY_NEWS as usize);
            news(table.addr(), club, amount as u32, 0, k as u32 + 1, 0, 0, -2);
        }
    }
    if !told.is_empty() {
        play.log(&format!("paid by their places: {}", told.join(", ")));
    }
}

impl Play {
    /// How the league relegates by the averages of several seasons, when it does.
    pub(crate) fn averages(&self) -> Option<Averages> {
        averages(|path| self.value(path)).filter(|_| !self.group_cup())
    }

    /// How many go down by the table: all of them but the ones the averages send.
    pub(crate) fn relegated_by_table(&self) -> i64 {
        let all = self.value("rules.promotion.relegated").int().unwrap_or(0);
        self.averages().map_or(all, |a| (all - a.down as i64).max(0))
    }

    /// How many play for staying by their place in the table: where the averages send every one that goes down, the ones who play for it are the
    /// next of the averages.
    pub(crate) fn play_offs_by_table(&self) -> i64 {
        let all = self.value("rules.promotion.playoff_down").int().unwrap_or(0);
        if self.averages().is_some_and(|a| a.down > 0) && self.relegated_by_table() == 0 { 0 } else { all }
    }
}

/// Whether the league still has to say who goes down by the averages in this season.
pub(crate) fn undecided(play: &Play) -> bool {
    let kept = || central_store::state(&name_of_state(play)).get("seasons").arr().iter().any(|s| s.get("year").int() == Some(play.season.year as i64));
    play.averages().is_some_and(|a| a.down > 0) && !kept()
}

/// The averages are asked as soon as the table they count is over: a play-off then takes its clubs among the ones that stay.
pub(crate) unsafe fn relegate_early(league: League, play: &Play) {
    let Some(of) = play.averages().filter(|_| undecided(play)) else { return };
    let table = of.stage.map_or(Some(league.addr()), |number| stage_object(league, place_of_stage(league, number as u32)?));
    if table.is_some_and(|t| is_over(League(t))) {
        relegate(league);
    }
}

fn name_of_state(play: &Play) -> String {
    format!("{}:averages", play.id)
}

/// What each club of the league has won in the season, in the order of its table: the club, the points and the matches.
unsafe fn season(league: League, play: &Play, of: &Averages) -> Vec<(u32, i64, i64)> {
    let said = of.stage.and_then(|number| stage_object(league, place_of_stage(league, number as u32)?)).map(League).filter(|s| s.comp_type() == comp_type::LEAGUE);
    said.map_or_else(|| tables(league), |s| vec![s]).into_iter().flat_map(|t| central_stages::rows(t).into_iter().map(move |row| (t, row))).filter(|(_, row)| read_usize(*row) != 0)
        .map(|(t, row)| (read_usize(row), read_i16(row + league_table_row::POINTS) as i64, central_stages::matches_of(league, play, t, read_usize(row)))).collect()
}

/// The seasons kept, by year: what each club won, by its row. The file has the ones from before the career
/// (`modes_params.averages.before`: of each club, from the oldest to the last one).
unsafe fn past(play: &Play) -> BTreeMap<i32, BTreeMap<u32, (i64, i64)>> {
    let kept = central_store::state(&name_of_state(play));
    let number = |v: Option<&Json>| v.and_then(Json::int).unwrap_or(0);
    let mut seasons: BTreeMap<i32, BTreeMap<u32, (i64, i64)>> = BTreeMap::new();
    for season in kept.get("seasons").arr() {
        let clubs = season.get("clubs").arr().iter().map(|c| (number(c.arr().first()) as u32, (number(c.arr().get(1)), number(c.arr().get(2))))).collect();
        seasons.insert(season.get("year").int().unwrap_or(0) as i32, clubs);
    }
    let first = kept.get("first").int().map_or(play.season.year, |y| y as i32);
    let nation = play.value("identity.nation").str().and_then(central::nation_row);
    for of in play.value("modes_params.averages.before").arr() {
        let Some(club) = central_names::club(of.get("club"), nation) else { continue };
        for (k, (points, games)) in of.get("points").arr().iter().rev().zip(of.get("games").arr().iter().rev()).enumerate() {
            if games.int().unwrap_or(0) > 0 {
                seasons.entry(first - 1 - k as i32).or_default().insert(club, (number(Some(points)), number(Some(games))));
            }
        }
    }
    seasons
}

/// The points and the matches of every club of the league in the seasons that count, the one being played first.
unsafe fn by_season(league: League, play: &Play, of: &Averages) -> Vec<(u32, Vec<Option<(i64, i64)>>)> {
    let (past, year) = (past(play), league.year() as i32);
    season(league, play, of).into_iter().map(|(club, points, games)| {
        let before = (1..of.seasons as i32).map(|k| past.get(&(year - k)).and_then(|s| s.get(&read_u32(club))).copied());
        (club, core::iter::once(Some((points, games))).chain(before).collect())
    }).collect()
}

/// The game's rows of averages of the league (slot 0x34; the screen calls it with 0): of each club, the three last seasons,
/// the oldest first, or two of them, with the best average at the top.
pub(crate) unsafe extern "thiscall" fn update_averages(this: u32, _roll: u32) {
    let league = League(this);
    let Some((play, of)) = Play::at(this).and_then(|p| p.averages().map(|a| (p, a))) else { return };
    let mut clubs: Vec<(u32, Vec<Option<(i64, i64)>>)> = by_season(league, &play, &of);
    let average = |s: &[Option<(i64, i64)>]| { let (points, games) = counted(s); if games > 0 { points as f64 / games as f64 } else { 0.0 } };
    clubs.sort_by(|a, b| average(&b.1).total_cmp(&average(&a.1)));
    if read_usize(this + ARG_AVERAGES) == 0 || read_i16(this + ARG_AVERAGE_COUNT) as u32 != (clubs.len() as u32) {
        if read_usize(this + ARG_AVERAGES) != 0 {
            exe::crt_free(read_usize(this + ARG_AVERAGES));
        }
        write_usize(this + ARG_AVERAGES, if clubs.is_empty() { 0 } else { exe::crt_calloc(clubs.len() as u32, ARG_AVERAGE_ROW_SIZE as u32) });
        write_i16(this + ARG_AVERAGE_COUNT, if read_usize(this + ARG_AVERAGES) == 0 { 0 } else { clubs.len() as i16 });
    }
    for (k, (club, seasons)) in clubs.iter().enumerate().take(read_i16(this + ARG_AVERAGE_COUNT).max(0) as u32 as usize) {
        let row = read_usize(this + ARG_AVERAGES) + ((k * (ARG_AVERAGE_ROW_SIZE as usize)) as u32);
        write_u32(row, read_u32(*club));
        write_f32(row + AVERAGE_ROW_AVERAGE, average(seasons) as f32);
        write_i16(row + AVERAGE_ROW_YEAR, league.year());
        // the last column is of the season being played; with two seasons the third is marked as none
        let in_the_division: Vec<(i64, i64)> = seasons.iter().map_while(|s| *s).collect();
        for column in 0..3 {
            let (points, games) = (of.seasons - 1).checked_sub(column).and_then(|back| in_the_division.get(back)).copied().unwrap_or((0, 0));
            write_i16(row + AVERAGE_ROW_SEASONS + ((3 * column) as u32), points as i16);
            write_u8(row + AVERAGE_ROW_SEASONS + ((3 * column) as u32) + 2, if column >= of.seasons { 0xff } else { games as u8 });
        }
    }
}

/// When the season is over: the clubs with the fewest points a match over the seasons that count go down, the next ones play for
/// staying (`Play::play_offs_by_table`), and what the season gave is kept for the next ones. Asked again at the end of a season whose matches
/// for staying came after them: one beaten there that was down by them counts once, and the next of the averages goes (`lacking`).
pub(crate) unsafe fn relegate(league: League) {
    let Some((play, of)) = Play::at(league.addr()).and_then(|p| p.averages().map(|a| (p, a))) else { return };
    let again = relegates(league.addr()) && !undecided(&play);
    update_averages(league.addr(), 0);
    let clubs = by_season(league, &play, &of);
    let marked = |club: u32| tables(league).into_iter().chain(settled(league)).flat_map(|t| rows(t)).filter(|row| read_usize(*row) == club).collect::<Vec<_>>();
    let out: Vec<u32> = (0..clubs.len()).filter(|k| marked(clubs[*k].0).iter().any(|row| read_u8(row + league_table_row::STATUS) == 3)).map(|x| x as u32).collect();
    let sums: Vec<(i64, i64)> = clubs.iter().map(|c| counted(&c.1)).collect();
    let play_offs = (play.value("rules.promotion.playoff_down").int().unwrap_or(0) - play.play_offs_by_table()).max(0) as u32;
    let more = lacking(of.down + (play.relegated_by_table() as u32 as usize), beaten(league).len(), out.len());
    if again && more == 0 {
        return;
    }
    let down = worst(&sums, &out.iter().map(|x| *x as usize).collect::<Vec<_>>(), if again { more } else { of.down + (play_offs as usize) });
    let count = clubs.len();
    for (k, at) in down.iter().enumerate() {
        let (club, place, status) = (clubs[*at].0, (count - out.len() - k) as u32, if k < of.down { table_status::RELEGATED } else { table_status::RELEGATION_PLAYOFF });
        let announce: unsafe extern "thiscall" fn(u32, u32, u32, u32, u32, u32) -> u32 = core::mem::transmute((read_usize(read_usize(league.addr()) + comp_vtable::ANNOUNCE_TEAM_STATUS)) as usize);
        announce(league.addr(), club, status as u32, u32::MAX, 0, 0);
        if status == table_status::RELEGATED {
            let progress: unsafe extern "thiscall" fn(u32, u32, u32, u32, u32, u32) = core::mem::transmute((read_usize(read_usize(league.addr()) + comp_vtable::SET_CLUB_PROGRESS)) as usize);
            progress(league.addr(), club, -2i32 as u32, place, place, place);
        }
        if let Some(row) = marked(club).last() {
            write_u8(row + league_table_row::STATUS, status); // in the last table it played in, as the places mark it: the turnover counts each mark
        }
    }
    let told = |of: &[u32]| of.iter().map(|k| format!("{} ({} points in {} matches)", central_mend::names(&[clubs[*k as usize].0]), sums[*k as usize].0, sums[*k as usize].1)).collect::<Vec<_>>().join(", ");
    let (gone, to_play) = down.split_at(of.down.min(down.len()));
    play.log(&format!("down by the averages of {} seasons: {}{}", of.seasons, told(&gone.iter().map(|x| *x as u32).collect::<Vec<_>>()), if to_play.is_empty() { String::new() } else { format!("; the next play for staying: {}", told(&to_play.iter().map(|x| *x as u32).collect::<Vec<_>>())) }));
    keep(league, &play, &of);
}

/// Keeps what the season gave, in place of the oldest one that no longer counts.
unsafe fn keep(league: League, play: &Play, of: &Averages) {
    let (name, year) = (name_of_state(play), league.year() as i64);
    let kept = central_store::state(&name);
    let mut seasons: Vec<Json> = kept.get("seasons").arr().iter().filter(|s| s.get("year").int().is_some_and(|y| y != year && y > year - of.seasons as i64)).cloned().collect();
    let clubs: Vec<Json> = season(league, play, of).into_iter().map(|(club, points, games)| vec![Json::from(read_u32(club) as i64), points.into(), games.into()].into()).collect();
    seasons.push(object([("year", year.into()), ("clubs", clubs.into())]));
    let first = kept.get("first").int().unwrap_or(year);
    central_store::set_state(&name, object([("first", first.into()), ("seasons", seasons.into())]));
}

/// Whether the league sends clubs down by the averages (its table then says nothing of it until the season is over).
pub(crate) unsafe fn relegates(this: u32) -> bool {
    Play::at(this).is_some_and(|p| p.averages().is_some_and(|a| a.down > 0))
}
