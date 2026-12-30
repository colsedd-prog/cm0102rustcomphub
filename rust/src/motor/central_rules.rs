//! The rules of the world's file (docs/COMPETITION_FILES.md §8.8), which are of no nation: who becomes a citizen in the
//! ones whose file does not say it, which nations are out of the competitions between nations, how many players are registered for them,
//! exchange rates and prizes, the ranking of the national teams and the dates of their friendlies. The file is read once into a small
//! table, again only when the files in force or the database change. As everywhere in the hub, only what the player's file changes of the
//! original library's is in it, with a line in the log.

use super::central_people::nation_rows;
use super::central_store::{announce, any, file, generation, nations, original, WORLD};
use super::central_transfers::{citizenship, compact, known, told, whole, yes, Citizenship, Read};
use super::*;
use cm0102_central::json::Json;
use cm0102_central::schema::world::{CURRENCIES, MULTIPLIER, RATE};
use core::sync::atomic::AtomicPtr;
use core::sync::atomic::Ordering::{Acquire, Release};

/// What the player's world file says; `None`, or nothing in a list, where it says the same as the original's.
pub(crate) struct World {
    stamp: (u32, u32, u32, i32, i32),
    pub(crate) naturalisation: Option<Naturalisation>,
    suspended: Vec<Suspension>,
    /// Of the lists of players: how many the European clubs register, up to what age nobody has to be there, whether the Champions
    /// League goes without them, and how many a national team takes to the finals.
    limit: Option<u8>,
    free_up_to_age: Option<u8>,
    january_signings: Option<bool>,
    national_squad_finals: Option<u8>,
    /// The clubs of a nation in the leagues of another (`clubs_abroad` of the nations' files), by their rows: whose cups they play and
    /// whose places in the continental cups they take.
    abroad: Vec<(u32, [Option<u32>; 2])>,
    prize_multiplier: Option<f64>,
    ranking: Option<Ranking>,
}

/// The years at a club that make a citizen, for the whole world.
pub(crate) struct Naturalisation {
    /// The rule of each group of nations, the first that has the nation; then the one of the nations whose file has none.
    of: Vec<(Vec<u32>, Citizenship)>,
    others: Citizenship,
    /// The nations whose file has a rule of its own, which the last one leaves alone.
    with_their_own: Vec<u32>,
}

impl Naturalisation {
    pub(crate) fn rule(&self, nation: u32) -> Option<&Citizenship> {
        let named = self.of.iter().find(|(rows, _)| rows.contains(&nation)).map(|(_, rule)| rule);
        named.or_else(|| Some(&self.others).filter(|_| !self.with_their_own.contains(&nation)))
    }
}

/// A nation out of the competitions between nations, in the seasons that start in some years.
#[derive(Clone)]
struct Suspension {
    nation: u32,
    clubs: bool,
    national_team: bool,
    from: i32,
    until: i32,
}

/// Who of a nation is out.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Of {
    Clubs,
    NationalTeam,
}

impl World {
    fn out(&self, of: Of, year: i32) -> impl Iterator<Item = u32> + '_ {
        let of_them = move |s: &&Suspension| if of == Of::Clubs { s.clubs } else { s.national_team };
        self.suspended.iter().filter(of_them).filter(move |s| (s.from..=s.until).contains(&year)).map(|s| s.nation)
    }
}

/// The members where `null` is a rule, and not one left out.
const NULL_SAYS: [&str; 1] = ["naturalisation"];

/// A member of the world's file that the player's changes, as `read` gives it; one that cannot be used is left out, and the log says why.
fn changed<T>(name: &'static str, read: impl Fn(&Json) -> Read<T>) -> Option<T> {
    let (was, now) = (original(WORLD)?, file(WORLD)?);
    let (was, now) = (was.at(name), now.at(name));
    if was == now || now.is_null() && !was.is_null() && !NULL_SAYS.contains(&name) {
        return None;
    }
    match read(now) {
        Ok(value) => {
            announce(format!("central: world {}", told(name, Some(was), Some(now))));
            Some(value)
        }
        Err(why) => {
            announce(format!("central: world {} left out: {}: the original's holds", name, why));
            None
        }
    }
}

/// The rows of a list of nations.
fn rows(list: &Json) -> Read<Vec<u32>> {
    unsafe { nation_rows(list) }
}

fn naturalisation(v: &Json) -> Read<Naturalisation> {
    let mut general = v.clone();
    general.remove("nations");
    let of = v.get("nations").arr().iter().map(|item| {
        if item.get("of").is_null() {
            return Err(format!("{} does not say of which nations", compact(item)));
        }
        let mut own = general.clone();
        own.remove("by_origin"); // the exceptions are of each rule
        item.members().iter().filter(|(name, _)| name != "of").for_each(|(name, x)| _ = own.set(name, x.clone()));
        Ok((rows(item.get("of"))?, citizenship(&own, &rows)?))
    }).collect::<Read<Vec<_>>>()?;
    known(&general, &["years", "eu_too", "country_of", "by_origin"])?;
    let with_their_own = nations().into_iter().filter(|(_, file)| file.get("squad").has("naturalisation")).filter_map(|(key, _)| central::nation_row(&key["nation:".len()..])).collect();
    Ok(Naturalisation { of, others: citizenship(&general, &rows)?, with_their_own })
}

fn suspended_nations(v: &Json) -> Read<Vec<Suspension>> {
    let one = |s: &Json| {
        known(s, &["nation", "from", "until", "clubs", "national_team"])?;
        let year = |member: &str, open: i32| if s.get(member).is_null() { Ok(open) } else { whole(s.get(member), 1900, 3000).map(|y| y as i32) };
        let out = |member: &str| if s.get(member).is_null() { Ok(true) } else { yes(s.get(member)) };
        let (from, until, clubs, national_team) = (year("from", i32::MIN)?, year("until", i32::MAX)?, out("clubs")?, out("national_team")?);
        Ok(rows(&Json::Arr(vec![s.get("nation").clone()]))?.first().map(|nation| Suspension { nation: *nation, clubs, national_team, from, until }))
    };
    v.arr().iter().filter_map(|s| one(s).transpose()).collect()
}

/// The clubs of a nation's `clubs_abroad`; the log says how many and what the database does not have.
fn abroad(key: &str, list: &Json) -> Vec<(u32, [Option<u32>; 2])> {
    list.arr().iter().flat_map(|e| {
        let nation = |member: &str| if e.get(member).is_null() { None } else { rows(&Json::Arr(vec![e.get(member).clone()])).ok().and_then(|rows| rows.first().copied()) };
        let (of, clubs) = ([nation("cups_of"), nation("continental_places_of")], e.get("clubs").arr());
        let there: Vec<u32> = clubs.iter().filter_map(|c| central_names::club(c, None)).map(|row| row as u32).collect();
        announce(format!("central: {}: clubs_abroad: {} of {} clubs are here, with the cups of {} and the continental places of {}", key, there.len(), clubs.len(),
            compact(e.get("cups_of")), compact(e.get("continental_places_of"))));
        there.into_iter().map(move |k| (k, of))
    }).collect()
}

/// Those of every nation's file in force (`cm0102_central::entrants::World::abroad`).
pub(crate) fn clubs_abroad() -> Vec<(u32, [Option<u32>; 2])> {
    world().abroad.clone()
}

/// The rules of the world's file in force, over the database in memory.
pub(crate) fn world() -> &'static World {
    static TABLE: AtomicPtr<World> = AtomicPtr::new(core::ptr::null_mut());
    static BUILD: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let stamp = unsafe { (generation(), central_names::generation(), read_usize(G_NATION_TABLE), read_i32(G_NATION_COUNT), read_i32(G_CLUB_COUNT)) };
    let current = || unsafe { TABLE.load(Acquire).as_ref() }.filter(|t| t.stamp == stamp);
    if let Some(t) = current() {
        return t;
    }
    let _one = BUILD.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(t) = current() {
        return t;
    }
    let on = any();
    let abroad = if on { nations().iter().filter(|(_, file)| file.has("clubs_abroad")).flat_map(|(key, file)| abroad(key, file.get("clubs_abroad"))).collect() } else { Vec::new() };
    let number = |name: &'static str, from: i64, to: i64| if on { changed(name, |v| whole(v, from, to)).map(|n| n as u8) } else { None };
    // ponytail: the table before stays in memory (some kilobytes per career or loaded save), a routine may be reading it
    let world: &'static World = Box::leak(Box::new(World {
        stamp,
        naturalisation: if on { changed("naturalisation", naturalisation) } else { None },
        suspended: if on { changed("suspended_nations", suspended_nations).unwrap_or_default() } else { Vec::new() },
        limit: number("registration.european.limit", 18, 40),
        free_up_to_age: number("registration.european.free_up_to_age", 15, 40),
        january_signings: if on { changed("registration.european.january_signings", yes) } else { None },
        national_squad_finals: number("registration.national_squad_finals", 22, 26),
        abroad,
        prize_multiplier: if on { changed("money.prize_multiplier", |v| v.num().filter(|n| MULTIPLIER.contains(n)).ok_or_else(|| "not a number from 0.01 to 100".into())) } else { None },
        ranking: if on { changed("national_ranking", ranking).flatten() } else { None },
    }));
    TABLE.store(world as *const World as *mut World, Release);
    world
}

// ---------- money ----------

/// A prize with the world's multiplier: the one the club gets and the one its manager reads of.
pub(crate) fn prize(amount: i64) -> i64 {
    world().prize_multiplier.map_or(amount, |m| (amount as f64 * m).round().min(i32::MAX as f64) as i64)
}

/// How much of a currency (by its number in the game) a pound is worth, when the player's file changes it. The files alone are asked:
/// the game sets its currency before it has a database.
pub(crate) fn rate(currency: i32) -> Option<f64> {
    if !any() {
        return None;
    }
    let letters = CURRENCIES.get(u32::try_from(currency).ok()? as usize)?;
    let of = |file: Option<std::sync::Arc<Json>>| file?.at("money.rates_per_pound").get(letters).num();
    let (was, now) = (of(original(WORLD)), of(file(WORLD)));
    now.filter(|n| was != now && RATE.contains(n))
}

/// The currency shown, set once more when other files come into force: a career or a saved game brings its own rates, or goes back to
/// the game's.
pub(crate) unsafe fn currency_again() {
    static OF: AtomicU32 = AtomicU32::new(0);
    if OF.swap(generation(), Relaxed) == generation() {
        return;
    }
    let currency = read_u8(CURRENCY_ID);
    cash_set_currency(currency as u32);
    if rate(currency as i8 as i32).is_some() || option_value!("currency_inflation") != 0 {
        announce(format!("central: world money.rates_per_pound: a pound is {} {}", read_f64(CURRENCY_RATE), CURRENCIES.get(currency as u32 as usize).unwrap_or(&"")));
    }
}

// ---------- the ranking of the national teams ----------

/// How many points a match is worth, by what it is of; of two, the second is from the quarter-finals on.
struct Ranking {
    friendly: f64,
    others: [f64; 2],
    qualifiers: f64,
    continental: [f64; 2],
    world_cup: [f64; 2],
}

fn ranking(v: &Json) -> Read<Option<Ranking>> {
    known(v, &["mode", "importance"])?;
    match v.get("mode").str() {
        Some("elo_600") => {}
        None if !v.has("mode") => return Err("no \"mode\"".into()),
        Some("original") => return Ok(None),
        _ => return Err(format!("{} is no way to count it", compact(v.get("mode")))),
    }
    let of = v.get("importance");
    known(of, &["friendly", "nations_league", "qualifiers", "continental", "world_cup"])?;
    let one = |v: &Json, code: i64| if v.is_null() { Ok(code as f64) } else { whole(v, 0, 1000).map(|n| n as f64) };
    let two = |name: &str, code: [i64; 2]| match of.get(name) {
        Json::Null => Ok(code.map(|n| n as f64)),
        v if v.arr().len() == 2 => Ok([one(&v.arr()[0], code[0])?, one(&v.arr()[1], code[1])?]),
        v => Err(format!("{}: {} is not two numbers", name, compact(v))),
    };
    Ok(Some(Ranking { friendly: one(of.get("friendly"), 10)?, others: two("nations_league", [15, 25])?, qualifiers: one(of.get("qualifiers"), 25)?,
        continental: two("continental", [35, 40])?, world_cup: two("world_cup", [50, 60])? }))
}

/// The game keeps the thirty-fifth part of a nation's points.
const PART: f64 = 35.0;

/// The names of the rounds from the quarter-finals on: these, the semi-finals, the third place (two names) and the final.
const LATE_ROUNDS: [u16; 5] = [120, 130, 140, 310, 150];

/// The points of a side after a match: the old ones and, times the `weight`, the difference between its `result` and the one the points
/// of both make expect, as FIFA counts since 2018.
fn after(points: f64, rival: f64, result: f64, weight: f64) -> f64 {
    (points + weight * (result - 1.0 / (10f64.powf((rival - points) / 600.0) + 1.0))).max(0.0)
}

/// What the two sides of a match have done: 1 for a win, a half for a draw or a defeat on penalties, three quarters for the win on them.
fn results(goals: (i8, i8), on_penalties: [bool; 2]) -> [f64; 2] {
    match goals.0.cmp(&goals.1) {
        core::cmp::Ordering::Greater => [1.0, 0.0],
        core::cmp::Ordering::Less => [0.0, 1.0],
        core::cmp::Ordering::Equal => on_penalties.map(|won| if won { 0.75 } else { 0.5 }),
    }
}

/// Whether the ranking is not counted as the game does.
pub(crate) fn ranking_by_file() -> bool {
    world().ranking.is_some()
}

/// The points of a match of national teams, when the world's file counts them (`national_ranking`): both sides' change at once, and in
/// the finals nobody loses points by going out. (The Olympic tournament, the under-21 and the B teams never come here:
/// `record_international_result`.) False: the game's way holds.
pub(crate) unsafe fn rank_match(rankings: u32, game: Fixture) -> bool {
    let Some(by) = &world().ranking else { return false };
    let sides = [game.home_club(), game.away_club()].map(|c| if c.is_null() { Nation(0) } else { c.nation() });
    let comp = game.competition();
    if comp.is_null() || sides.iter().any(|n| n.is_null() || n.continent() == 0) {
        return true;
    }
    let is = |keys: &[u32]| keys.iter().any(|k| read_u32(*k) == read_u32(comp.addr()));
    let round = exe::comp_util_get_base_round_id(game.round_name() as u16 as u32) as u16;
    let late = LATE_ROUNDS.contains(&round) as u32;
    let (weight, finals) = if is(&[KEY_CLUB_COMP_FIFA_WORLD_CUP]) {
        (by.world_cup[late as usize], true)
    } else if exe::national_teams_is_finals_comp(read_usize(G_NATIONAL_TEAMS), comp) != 0 {
        (by.continental[late as usize], true)
    } else if is(&[KEY_CLUB_COMP_WORLD_CUP_OCEANIA_QUALIFYING_SECTION, KEY_CLUB_COMP_WORLD_CUP_CONCACAF_QUALIFYING_SECTION, KEY_CLUB_COMP_WORLD_CUP_ASIAN_QUALIFYING_SECTION,
        KEY_CLUB_COMP_WORLD_CUP_SOUTH_AMERICAN_QUALIFYING_SECT, KEY_CLUB_COMP_WORLD_CUP_AFRICAN_QUALIFYING_SECTION, KEY_CLUB_COMP_WORLD_CUP_EUROPEAN_QUALIFYING_SECTION,
        KEY_CLUB_COMP_EUROPEAN_CHAMPIONSHIP_QUALIFYING, KEY_CLUB_COMP_ASIAN_CUP_QUALIFYING]) {
        (by.qualifiers, false)
    } else if exe::friendly_is_friendly_competition(read_usize(G_FRIENDLY), comp) != 0 {
        (by.friendly, false)
    } else {
        (by.others[late as usize], false)
    };
    let goals = if game.home_goals_extra_time() == -1 { (game.home_goals(), game.away_goals()) } else { (game.home_goals_extra_time(), game.away_goals_extra_time()) };
    let results = results(goals, [game.home_result_mark(), game.away_result_mark()].map(|m| m == result_mark::WON_ON_PENALTIES));
    let entry = sides.map(|n| ranking_entry(rankings, n.addr()) + fifa_ranking_entry::SCORE);
    let had = entry.map(|e| read_f32(e) as f64 * PART);
    let mut has = [after(had[0], had[1], results[0], weight), after(had[1], had[0], results[1], weight)];
    if finals && round != 0 {
        has = core::array::from_fn(|k| has[k].max(had[k])); // a knockout: the groups have no round
    }
    for k in 0..2 {
        write_f32(entry[k], (has[k] / PART) as f32);
        append_result(rankings, sides[k].addr(), 0, game.addr()); // the work permits count the matches
    }
    static MATCHES: AtomicU32 = AtomicU32::new(0);
    central_people::now_and_then(&MATCHES, |k| format!("central: ranking match {} by national_ranking: {} {} x {} {}, worth {}: {:.2} to {:.2} and {:.2} to {:.2}", k, name(sides[0].addr() + nation::SHORT_NAME), goals.0, goals.1,
        name(sides[1].addr() + nation::SHORT_NAME), weight, had[0], has[0], had[1], has[1]));
    true
}

// ---------- the dates of the friendlies ----------

/// A row of the game's table of dates: the weekday, the day, the month from 0, the year of the World Cup's cycle, the continent and the
/// qualifiers played on it (0: friendlies).
pub(crate) type DateRow = (u8, u8, u8, u8, u32, u32);

/// The confederations and their continents, by the members of `national_team_dates`.
static DATES: [(&str, u32); 6] = [("national_team_dates.uefa", KEY_CONTINENT_EUROPE), ("national_team_dates.conmebol", KEY_CONTINENT_SOUTH_AMERICA), ("national_team_dates.concacaf", KEY_CONTINENT_NORTH_AMERICA),
    ("national_team_dates.afc", KEY_CONTINENT_ASIA), ("national_team_dates.caf", KEY_CONTINENT_AFRICA), ("national_team_dates.ofc", KEY_CONTINENT_OCEANIA)];

/// The most rows the game's table has room for.
const MOST_DATES: u32 = 200;

/// The dates of a confederation: weekday (0xff: the date as it is), day, month from 0 and year of the cycle, one row for each year.
fn dates(v: &Json) -> Read<Vec<(u8, u8, u8, u8)>> {
    if !matches!(v, Json::Arr(_)) {
        return Err("not a list".into());
    }
    let mut out = Vec::new();
    for d in v.arr() {
        known(d, &["date", "weekday", "year"])?;
        let (day, month) = central_transfers::day_month(d.get("date"))?;
        let weekday = if d.get("weekday").is_null() { 0xff } else { central_transfers::weekday(d.get("weekday"))? as u8 };
        let years = if d.get("year").is_null() { 0..=3 } else { let y = whole(d.get("year"), 0, 3)? as u8; y..=y };
        out.extend(years.map(|year| (weekday, day, month, year)));
    }
    Ok(out)
}

/// The dates the national teams play on: the code's, with the friendlies of a confederation the world's file changes in the place of its
/// own. The days of the qualifiers stay.
pub(crate) fn national_team_dates(code: &[DateRow]) -> Vec<DateRow> {
    let mut rows = code.to_vec();
    if any() {
        for (member, continent) in DATES {
            if let Some(own) = changed(member, dates) {
                rows.retain(|r| r.4 != continent || r.5 != 0);
                rows.extend(own.into_iter().map(|(weekday, day, month, year)| (weekday, day, month, year, continent, 0)));
            }
        }
        if rows.len() > (MOST_DATES as usize) {
            announce(format!("central: world national_team_dates: {} dates, the game has room for {}", rows.len(), MOST_DATES));
            rows.truncate(MOST_DATES as usize);
        }
    }
    rows
}

/// The friendlies of a date are arranged (`count` rows of the table from `first`): the log has the 1st, the 2nd, the 4th... of the
/// confederations the file changes.
pub(crate) unsafe fn friendlies_arranged(first: u32, count: u32) {
    static DAYS: AtomicU32 = AtomicU32::new(0);
    let row = |k: u32| first + 0x14 * k as u32;
    let of = |k: u32| DATES.iter().find(|d| read_i32(row(k) + intl_date_entry::COMP_ID) == -1 && read_u32(d.1) == read_u32(row(k) + intl_date_entry::CONTINENT_ID)); // not the day of the qualifiers
    let ours: Vec<&str> = if any() { (0..count).filter_map(of).filter(|d| changed_in_the_file(d.0)).map(|d| d.0).collect() } else { Vec::new() };
    if !ours.is_empty() {
        let (day, year) = (read_i16(first + intl_date_entry::DATE) as i32, read_u16(first + intl_date_entry::DATE + 2) as i32);
        central_people::now_and_then(&DAYS, |k| format!("central: friendlies {} by {}: arranged for {}", k, ours.join(" and "),
            cm0102_central::rounds::Day::new(1, 1, year).plus(day)));
    }
}

/// Whether the player's file says something else of a member than the original's.
fn changed_in_the_file(name: &str) -> bool {
    original(WORLD).zip(file(WORLD)).is_some_and(|(was, now)| was.at(name) != now.at(name))
}

// ---------- a stadium by its name ----------

/// The row of the stadium with one of the names of a round's `venue`; the log says the one the database does not have. Every round of
/// every season asks, and the judging of the files asks for a hundred of them: the table is read once for each ground.
pub(crate) fn stadium_by_name(venue: &Json) -> Option<u32> {
    type Stamp = (u32, u32, u32, i32);
    static KNOWN: std::sync::Mutex<Option<(Stamp, std::collections::BTreeMap<String, Option<u32>>)>> = std::sync::Mutex::new(None);
    let stamp = unsafe { (generation(), central_names::generation(), read_usize(G_STADIUM_TABLE), read_i32(G_STADIUM_COUNT)) };
    let mut known = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    let (_, known) = match &mut *known {
        Some(k) if k.0 == stamp => k,
        k => k.insert((stamp, Default::default())),
    };
    *known.entry(compact(venue)).or_insert_with(|| look_for_stadium(venue))
}

fn look_for_stadium(venue: &Json) -> Option<u32> {
    let row = unsafe { central_grounds::find(venue, None, None).map(|ground| read_u32(ground)) };
    if row.is_none() {
        // (the files are judged before the career that makes the ones with their town, `central_youth::make`)
        let until = if venue.get("town").is_null() { "" } else { " until a career makes it" };
        announce(format!("central: the database has no stadium {}: a neutral ground in its place{}", compact(venue), until));
    }
    row
}

/// The row of a stadium from the upper half of a round's mark (from 1); −1 for one the table does not have.
pub(crate) unsafe fn stadium_of(mark: u32) -> u32 {
    if mark as i32 <= read_i32(G_STADIUM_COUNT) { mark - 1 } else { u32::MAX }
}

// ---------- the lists of players ----------

/// How many players a European club registers, over the code's.
pub(crate) fn registered(code: i32) -> i32 {
    world().limit.map_or(code, |n| n as i32)
}

/// Up to what age a player plays in the European cups without being registered, over the code's.
pub(crate) fn free_up_to_age(code: i8) -> i8 {
    world().free_up_to_age.map_or(code, |n| n as i8)
}

/// Whether the Champions League has no list of players, over the code's.
pub(crate) fn january_signings(code: bool) -> bool {
    world().january_signings.unwrap_or(code)
}

/// How many players a national team takes to the finals of a tournament, over the code's.
pub(crate) fn national_squad_finals(code: u8) -> u8 {
    world().national_squad_finals.unwrap_or(code)
}

/// The log's line of the 1st, the 2nd, the 4th, the 8th... club whose list is not of the code's number.
pub(crate) unsafe fn club_registered(club: Club, players: i32) {
    static LISTS: AtomicU32 = AtomicU32::new(0);
    if world().limit.is_some() {
        central_people::now_and_then(&LISTS, |k| format!("central: list {} by registration.european.limit: {} registers {} players", k, name(club.addr() + club::SHORT_NAME), players));
    }
}

// ---------- the suspended nations ----------

/// Whether some nation is out of the season that starts in `year`: with none the game's own routines are as they were.
pub(crate) fn suspends(of: Of, year: i32) -> bool {
    world().out(of, year).next().is_some()
}

/// Whether the clubs or the national team of a nation (its row) are out of the competitions between nations in the season that
/// starts in `year`: every one of them asks here, the game's own and the hub's.
pub(crate) fn suspended(nation: u32, of: Of, year: i32) -> bool {
    world().out(of, year).any(|n| n == nation)
}

unsafe fn this_year() -> i32 {
    read_u16(G_CURRENT_DATE_YEAR) as i32
}

/// Whether a club may enter no competition between nations this season.
pub(crate) unsafe fn club_suspended(club: Club) -> bool {
    !club.is_null() && !club.nation().is_null() && suspended(read_u32(club.nation().addr()), Of::Clubs, this_year())
}

unsafe fn name(at: u32) -> String {
    central_names::text(at)
}

/// The game's table of the European nations once the season's coefficients put it in order (`roll_coefficients`): a suspended nation
/// goes after the others, which move up with the places of their new ranks.
pub(crate) unsafe fn suspended_last(seeding: u32, nations: u32) {
    const ENTRY: u32 = 0x12;
    let year = this_year();
    if !suspends(Of::Clubs, year) {
        return;
    }
    let all: Vec<[u8; ENTRY as usize]> = (0..nations).map(|k| ((seeding + k * ENTRY) as *const [u8; ENTRY as usize]).read_unaligned()).collect();
    let (out, inside): (Vec<_>, Vec<_>) = all.into_iter().partition(|e| suspended(u32::from_le_bytes([e[0], e[1], e[2], e[3]]), Of::Clubs, year));
    for (k, e) in inside.iter().chain(&out).enumerate() {
        ((seeding + ((k * (ENTRY as usize)) as u32)) as *mut [u8; ENTRY as usize]).write_unaligned(*e);
    }
}

/// The nations drawn for the places of fair play, by their ranks: a suspended one gives its place to the next that has none.
pub(crate) unsafe fn fair_play(seeding: u32, nations: i8, mut drawn: [i8; 3]) -> [i8; 3] {
    let year = this_year();
    if suspends(Of::Clubs, year) {
        let out = |k: i8| suspended(read_u32(seeding_nation_entry(seeding, k as i32)), Of::Clubs, year);
        for i in 0..3 {
            let mut others = (1..nations as i32).map(|n| ((drawn[i] as i32 + n) % nations as i32) as i8);
            if let Some(next) = others.find(|k| !out(*k) && !drawn.contains(k)).filter(|_| out(drawn[i])) {
                drawn[i] = next;
            }
        }
    }
    drawn
}

/// A continental cup whose clubs the game picks into a list (`count` records of `step` bytes, the club first): the best club of the
/// continent out of it, of a nation with the fewest in it, takes the place of a suspended one.
pub(crate) unsafe fn clubs_left(cup: u32, list: u32, count: u32, step: u32) {
    let year = this_year();
    if !suspends(Of::Clubs, year) {
        return;
    }
    let club = |k: u32| Club(read_usize(list + k * step));
    for k in (0..count).filter(|k| club_suspended(club(*k))) {
        let gone = club(k);
        let inside: Vec<Club> = (0..count).map(club).filter(|c| !c.is_null() && !c.nation().is_null()).collect();
        let free = |c: &Club| !c.nation().is_null() && c.nation().continent() == gone.nation().continent() && inside.iter().all(|i| i.addr() != c.addr()) && !club_suspended(*c);
        let of_his_nation = |c: &Club| inside.iter().filter(|i| i.nation().addr() == c.nation().addr()).count();
        let rows = (read_i32(G_CLUB_COUNT) - 2 * read_i32(G_NATION_COUNT)).max(0) as i32; // without the national teams
        let best = (0..rows).map(|k| club_at(k)).filter(free).min_by_key(|c| (of_his_nation(c), core::cmp::Reverse(c.reputation())));
        if let Some(best) = best {
            write_usize(list + k * step, best.addr());
        }
        announce(format!("central: {}: {} of {} may not enter in {}: {}", name(cup + competition::SHORT_NAME), name(gone.addr() + club::SHORT_NAME), name(gone.nation().addr() + nation::SHORT_NAME), year,
            best.map_or("nobody else could".to_string(), |b| format!("{} does", name(b.addr() + club::SHORT_NAME)))));
    }
}

/// The national teams a tournament begins with (a list of `count`), without the suspended ones: the others move up when the list has
/// more than the `needed`; when it does not, the best team of the continent out of it takes the place, but for the nations in `but`
/// (the hosts and the holder, who enter otherwise); without one the tournament has fewer, down to `least`; with no fewer possible the
/// team stays in, which the log says. How many are left.
pub(crate) unsafe fn teams_left(of: League, list: u32, mut count: u32, needed: u32, least: u32, but: &[i32]) -> u32 {
    let year = of.year() as i32;
    if !suspends(Of::NationalTeam, year) {
        return count;
    }
    let is_out = |nation: Nation| suspended(read_u32(nation.addr()), Of::NationalTeam, year);
    let title = name(of.competition().addr() + competition::SHORT_NAME);
    let mut k = 0;
    while k < count {
        let team = Club(read_usize(list + 4 * k)); // some lists have empty places
        let nation = if team.is_null() { Nation(0) } else { team.nation() };
        if nation.is_null() || !is_out(nation) {
            k += 1;
            continue;
        }
        let inside: Vec<u32> = (0..count).map(|k| read_usize(list + 4 * k)).collect();
        let other = if count > needed { None } else { substitute(nation, &inside, but, &is_out) };
        let says = if let Some((other, team)) = other {
            write_usize(list + 4 * k, team);
            format!("{} enters in its place", name(other.addr() + nation::SHORT_NAME))
        } else if count > needed || count > least {
            (k..count - 1).for_each(|k| write_usize(list + 4 * k, inside[(k + 1) as usize]));
            count -= 1;
            format!("{} national teams are left", count)
        } else {
            k += 1;
            format!("but it stays in: the tournament needs its {} national teams", count)
        };
        announce(format!("central: {}: {} may not enter the edition of {}: {}", title, name(nation.addr() + nation::SHORT_NAME), year, says));
    }
    count
}

/// The nation (its row) left out of the qualifiers that every nation of a continent plays, when the calendar has room for one fewer
/// (`may`); the log says who is out and who has to stay.
pub(crate) unsafe fn left_out(of: League, continent: u32, may: bool) -> Option<u32> {
    let year = of.year() as i32;
    let nation = |row: u32| Nation(read_usize(G_NATION_TABLE) + row as u32 * nation::SIZE);
    let there: Vec<u32> = world().out(Of::NationalTeam, year).filter(|row| nation(*row).continent() != 0 && read_u32(nation(*row).continent()) == read_u32(continent)).collect();
    for (k, row) in there.iter().enumerate() {
        announce(format!("central: {}: {} may not enter the edition of {}{}", name(of.competition().addr() + competition::SHORT_NAME), name(nation(*row).addr() + nation::SHORT_NAME), year,
            if may && k == 0 { "" } else { ": but it stays in: the calendar is made for the others" }));
    }
    there.first().copied().filter(|_| may)
}

/// The national team with the best reputation of a nation's continent that is not among the `inside`. For one of South America it may
/// be of North America, when its own has none left: the Copa América needs more than the ten. The other way round it would play the
/// qualifiers of both.
unsafe fn substitute(nation: Nation, inside: &[u32], but: &[i32], is_out: &dyn Fn(Nation) -> bool) -> Option<(Nation, u32)> {
    let (south, north) = (central_rows::continent("conmebol"), central_rows::continent("concacaf"));
    let own = nation.continent();
    let other = if own == south { north } else { own };
    let of = |continent: u32| {
        let nations = (0..read_i32(G_NATION_COUNT).max(0)).filter(|row| !but.contains(row)).map(|row| Nation(read_usize(G_NATION_TABLE) + row as u32 * nation::SIZE));
        nations.filter(|n| continent != 0 && n.continent() == continent && !is_out(*n)).map(|n| (n, exe::database_get_national_team(n)))
            .filter(|(_, team)| *team != 0 && !inside.contains(team)).max_by_key(|(_, team)| Club(*team).reputation())
    };
    of(own).or_else(|| of(other))
}

/// How many teams the group `at` has when fewer enter than the groups hold (`sizes`, in order): the last ones of the biggest have one
/// fewer each.
pub(crate) fn group_size(sizes: &[i16], at: u32, teams: i32) -> i16 {
    let short = (sizes.iter().map(|n| *n as i32).sum::<i32>() - teams).max(0) as u32;
    let biggest = sizes.iter().max();
    sizes[at as usize] - (0..sizes.len()).rev().filter(|k| Some(&sizes[*k]) == biggest).take(short as usize).any(|k| k == (at as usize)) as i16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_years_of_a_suspension() {
        let one = Suspension { nation: 7, clubs: true, national_team: false, from: 2022, until: 2025 };
        let always = Suspension { nation: 9, clubs: false, from: i32::MIN, until: i32::MAX, national_team: true };
        let world = World { stamp: (0, 0, 0, 0, 0), abroad: vec![], prize_multiplier: None, ranking: None, naturalisation: None, suspended: vec![one, always], limit: None, free_up_to_age: None, january_signings: None, national_squad_finals: None };
        let out = |of: Of, year: i32| world.out(of, year).collect::<Vec<_>>();
        assert_eq!((out(Of::Clubs, 2021), out(Of::Clubs, 2022), out(Of::Clubs, 2025), out(Of::Clubs, 2026)), (vec![], vec![7], vec![7], vec![]));
        assert_eq!((out(Of::NationalTeam, 1999), out(Of::NationalTeam, 2023)), (vec![9], vec![9]));
    }

    /// FIFA's count: at level points a win gives half the weight; the favourite wins little, and loses much.
    #[test]
    fn the_points_of_a_match() {
        assert_eq!((after(1500.0, 1500.0, 1.0, 25.0), after(1500.0, 1500.0, 0.5, 25.0), after(1.0, 1.0, 0.0, 60.0)), (1512.5, 1500.0, 0.0));
        let (won, lost) = (after(1800.0, 1200.0, 1.0, 40.0) - 1800.0, 1800.0 - after(1800.0, 1200.0, 0.0, 40.0));
        assert!((won - 40.0 / 11.0).abs() < 1e-9 && (lost - 400.0 / 11.0).abs() < 1e-9);
        assert_eq!((results((2, 1), [false; 2]), results((0, 0), [false; 2]), results((1, 1), [false, true])), ([1.0, 0.0], [0.5, 0.5], [0.5, 0.75]));
        let read = |text: &str| ranking(&Json::parse(text).unwrap());
        let of = read(r#"{"mode": "elo_600", "importance": {"friendly": 5, "world_cup": [45, 55]}}"#).unwrap().unwrap();
        assert_eq!((of.friendly, of.others, of.qualifiers, of.continental, of.world_cup), (5.0, [15.0, 25.0], 25.0, [35.0, 40.0], [45.0, 55.0]));
        assert!(read(r#"{"mode": "original"}"#).unwrap().is_none() && read(r#"{"mode": "elo"}"#).is_err() && read(r#"{"mode": "elo_600", "importance": {"continental": 30}}"#).is_err());
    }

    #[test]
    fn the_dates_of_a_confederation() {
        let read = |text: &str| dates(&Json::parse(text).unwrap());
        assert_eq!(read(r#"[{"date": "28/03", "weekday": "fri", "year": 2}]"#).unwrap(), [(4, 28, 2, 2)]);
        assert_eq!(read(r#"[{"date": "06/09"}]"#).unwrap(), [(0xff, 6, 8, 0), (0xff, 6, 8, 1), (0xff, 6, 8, 2), (0xff, 6, 8, 3)]);
        assert!(read(r#"[{"date": "31/02"}]"#).is_err() && read(r#"[{"date": "01/02", "year": 4}]"#).is_err() && read("null").is_err());
    }

    #[test]
    fn the_groups_of_a_smaller_field() {
        let sizes = [5, 6, 5, 6, 5, 5, 6, 5, 5]; // the European ones with one host
        let of = |teams: i32| (0..9).map(|k| group_size(&sizes, k, teams)).collect::<Vec<_>>();
        assert_eq!((of(50), of(48)), (sizes.to_vec(), sizes.to_vec()));
        assert_eq!(of(47), [5, 6, 5, 6, 5, 5, 5, 5, 5]);
        assert_eq!(of(45), [5; 9]);
    }
}
