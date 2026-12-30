//! The continental places by data: how many clubs a nation sends to a continental cup, to which round and in what order,
//! from the nation's entry in the file of the cup that receives them (`by_nation`). What the player wrote as the original
//! library has it, and the nations he does not name, keep the code's.
use super::central_rules::{suspended, suspends, Of};
use super::central_world::Career;
use super::*;
use cm0102_central::entrants::{entrants, given_by_the_table, given_out, Given, World};
use cm0102_central::json::{object, Json};
use cm0102_central::lang::Lang;
use cm0102_central::schema::positions;
use cm0102_central::season::{value, Season};
use std::collections::BTreeSet;
use std::sync::Mutex;

const CHAMPIONS_LEAGUE: &str = "uefa_champions_league";
const INTERTOTO: &str = "uefa_intertoto_cup";
const LIBERTADORES: &str = "conmebol_libertadores";
/// The Intertoto Cup takes its clubs going round the nations until it has this many.
const INTERTOTO_CLUBS: i64 = 60;
/// The clubs its nations need for that round to end: its own and as many as the other two cups may take (71 and 118).
const INTERTOTO_NEEDS: i64 = INTERTOTO_CLUBS + 71 + 118;
/// The clubs of a nation the code of the Champions League looks at (`assign_champions_league_places`).
const MOST_IN_CHAMPIONS_LEAGUE: i64 = 7;

/// The members of an entry in the order the code counts the places.
fn members(cup: &str) -> &'static [&'static str] {
    match cup {
        CHAMPIONS_LEAGUE => &["unused", "groups", "qualifying_3", "qualifying_2", "qualifying_1"],
        "uefa_cup" => &["first_round", "qualifying"],
        _ => &["places"],
    }
}

/// The places by nation of a cup's file in a year: the list, and how many each nation it does not name has.
fn by_nation(file: &Json, year: i32) -> (&[Json], Option<i64>) {
    let sources = value(file, "entrants", &Season { year, ..Season::default() }).map_or(&[][..], Json::arr);
    let in_force = |s: &&Json| s.get("from_year").int().is_none_or(|y| year as i64 >= y) && s.get("until").int().is_none_or(|y| year as i64 <= y);
    let said = sources.iter().filter(in_force).map(|s| s.get("by_nation")).find(|b| !b.is_null());
    said.map_or((&[], None), |b| if b.arr().is_empty() { (b.get("nations").arr(), b.get("others").int()) } else { (b.arr(), None) })
}

/// The places of an entry; the code's when it only says who goes.
fn places<const N: usize>(entry: &Json, members: &[&str], code: [u8; N]) -> [u8; N] {
    if !members.iter().any(|m| entry.has(m)) {
        return code;
    }
    core::array::from_fn(|k| members.get(k).and_then(|m| entry.get(m).int()).unwrap_or(0).clamp(0, 64) as u8)
}

/// What the player changed: his entries that are not the library's own (written again they say nothing new), and the
/// places of the nations he does not name when he changed them (then every entry counts: it is not one of those).
fn changed(mine: &Json, library: &Json, year: i32) -> (Vec<Json>, Option<i64>) {
    let ((mine, others), (own, own_others)) = (by_nation(mine, year), by_nation(library, year));
    let others = others.filter(|n| Some(*n) != own_others);
    (mine.iter().filter(|e| others.is_some() || !own.contains(e)).cloned().collect(), others)
}

/// The places of the nation ranked `rank` (from 1) by the bands of the library's file (`by_nation_rank`), the code's own.
fn band<const N: usize>(library: &Json, members: &[&str], rank: i64) -> [u8; N] {
    let bands = library.get("entrants").arr().iter().flat_map(|s| s.get("by_nation_rank").arr());
    let of = |b: &&Json| b.at("ranks.0").int().is_some_and(|n| n <= rank) && b.at("ranks.1").int().is_none_or(|n| rank <= n);
    bands.filter(of).next().map_or([0; N], |b| places(b, members, [0; N]))
}

/// Which places do not add up to the code's: the member, how many the file gives and how many there are. Where the code
/// has more than the round takes (`room`), as many as it takes will do.
fn wrong_sum<const N: usize>(members: &[&'static str], code: &[[u8; N]], mine: &[[u8; N]], room: &dyn Fn(&str) -> Option<i64>) -> Option<(&'static str, i64, i64)> {
    let sum = |of: &[[u8; N]], k: u32| of.iter().map(|n| n[k as usize] as i64).sum::<i64>();
    members.iter().enumerate().take(N).map(|(k, m)| (*m, sum(mine, k as u32), sum(code, k as u32)))
        .find(|(m, mine, code)| mine != code && !room(m).is_some_and(|room| *code > room && *mine >= room))
}

/// Whether a nation has more places than the code's and cannot fill them: more than `most`, or than its clubs in the
/// database without two (the holder has a place already, and the UEFA Cup draws one more).
fn too_many(code: i64, mine: i64, most: i64, clubs: impl Fn() -> i64) -> bool {
    mine > code && (mine > most || clubs() < mine + 2)
}

/// The places once some nations have none (`out`): the ones they had, of each member no more than its round takes (`room`), and `more`
/// of the first member go one by one to the nation with the fewest places in the cup, the first of equal ones, that can fill one more
/// (`can`). How many nobody could take.
fn passed_on<const N: usize>(all: &mut [[u8; N]], out: &[bool], more: i64, room: &dyn Fn(u32) -> Option<i64>, can: &dyn Fn(u32, i64) -> bool) -> i64 {
    let total = |n: &[u8; N]| n.iter().map(|k| *k as i64).sum::<i64>();
    let mut left = 0;
    for k in 0..N {
        let sum = |all: &[[u8; N]]| all.iter().map(|n| n[k] as i64).sum::<i64>();
        let had = sum(all);
        all.iter_mut().zip(out).filter(|(_, out)| **out).for_each(|(n, _)| n[k] = 0);
        let asked = room(k as u32).map_or(had, |room| had.min(room)) + if k == 0 { more } else { 0 };
        for _ in sum(all)..asked {
            match (0..all.len()).filter(|i| !out[*i] && can(*i as u32, total(&all[*i]) + 1)).min_by_key(|i| total(&all[*i])) {
                Some(to) => all[to][k] += 1,
                None => left += 1,
            }
        }
    }
    left
}

/// The clubs of a nation in the order they go: the ones named first, then the others as the game's table has them.
fn in_order(named: &[u32], table: &[u32]) -> Vec<u32> {
    let mut out: Vec<u32> = Vec::new();
    for club in named.iter().filter(|c| table.contains(c)).chain(table) {
        if !out.contains(club) {
            out.push(*club);
        }
    }
    out
}

/// A source of `from`: a league with no word on the order gives its clubs by last season's division and place.
fn as_last_season(source: &Json) -> Json {
    let mut source = source.clone();
    let asked = ["winner", "runner_up", "third", "clubs", "order"].iter().any(|m| source.has(m));
    if source.has("from") && !asked {
        source.set("order", "last_season");
        if !source.has("last_season") {
            source.set("last_season", true);
        }
    }
    source
}

unsafe fn year() -> i32 {
    read_u16(G_CURRENT_DATE_YEAR) as i32
}

/// Tells the player what is wrong with the places his file gives in a cup, in English and in Portuguese.
unsafe fn refuse(cup: &str, en: String, pt: String) {
    central_data::refuse(format!("{}: {}", cup, if central_gate::language() == Lang::Pt { pt } else { en }));
}

/// What the player changed in the places of a cup, with the rows of the nations; `None` when nothing is.
unsafe fn of_the_player(cup: &str) -> Option<(Vec<(u32, Json)>, Option<i64>)> {
    if !central::any() || !central::edited(cup) {
        return None;
    }
    let (mine, others) = changed(&*central::file(cup)?, &*central::original(cup)?, year());
    let row = |e: &Json| {
        let row = e.get("nation").str().and_then(central::nation_row);
        if row.is_none() {
            let nation = e.get("nation").text().trim().to_string();
            refuse(cup, format!("by_nation: the database has no nation {nation}"), format!("by_nation: a base não tem o país {nation}"));
        }
        row
    };
    let list: Vec<(u32, Json)> = mine.into_iter().filter_map(|e| Some((row(&e)?, e))).collect();
    (!list.is_empty() || others.is_some()).then_some((list, others))
}

/// The clubs a nation has in the database, without its national teams.
unsafe fn clubs_in(nation: u32) -> i64 {
    let of = |c: &Club| !c.nation().is_null() && read_u32(c.nation().addr()) == nation && exe::database_is_national_team(c.addr()) == 0;
    (0..read_i32(G_CLUB_COUNT) as i32).map(|k| club_at(k)).filter(of).count() as i64
}

/// The nations that send clubs to a cup, in the game's order, with the code's places; the Intertoto Cup's are only known
/// as the game counts them.
unsafe fn code_of<const N: usize>(cup: &str) -> Vec<(u32, [u8; N])> {
    if cup == LIBERTADORES {
        let seeding = read_usize(G_CONMEBOL_SEEDING);
        return (0..11).map(|k| (read_u32(seeding + 10 * k), [read_u8(seeding + 10 * k + 8); N])).collect();
    }
    let (seeding, library) = (read_usize(G_UEFA_SEEDING), central::original(cup));
    let of = |k: i32| library.as_ref().map_or([0; N], |f| band(f, members(cup), k as i64 + 1));
    (0..read_i8(seeding + uefa_seeding::NATION_COUNT) as i32).map(|k| (read_u32(seeding_nation_entry(seeding, k)), of(k))).collect()
}

/// The places of a nation as the game counts them: the code's, or the ones of its entry. The Champions League:
/// [unused, groups, third, second, first qualifying round]; the UEFA Cup: [first round, qualifying]; one number in the
/// Intertoto Cup and in the Libertadores. A suspended nation has none, and the others share the ones it had.
pub(crate) unsafe fn numbers<const N: usize>(cup: &str, nation: u32, code: [u8; N]) -> [u8; N] {
    let said = by_the_files(cup, nation, code);
    let out = |nation: u32| suspended(nation, Of::Clubs, year());
    if !suspends(Of::Clubs, year()) || cup == INTERTOTO && !out(nation) {
        return said;
    }
    if out(nation) {
        let name = central_names::text(read_usize(G_NATION_TABLE) + nation as u32 * nation::SIZE + nation::SHORT_NAME);
        central::announce(format!("central: {}: {} sends no clubs in {}: it is suspended", cup, name, year()));
        return [0; N];
    }
    let (all, library) = (code_of::<N>(cup), central::original(cup));
    let mut ours: Vec<[u8; N]> = all.iter().map(|(n, code)| by_the_files(cup, *n, *code)).collect();
    let room = |k: u32| library.as_ref()?.get("entrants").arr().iter().find_map(|s| s.at(&format!("capacity.{}", members(cup)[k as usize])).int());
    let most = if cup == CHAMPIONS_LEAGUE { MOST_IN_CHAMPIONS_LEAGUE } else { i64::MAX };
    let can = |i: u32, mine: i64| !too_many(all[i as usize].1.iter().map(|n| *n as i64).sum(), mine, most, || clubs_in(all[i as usize].0));
    // the Libertadores has a place more for its holder
    let holder = cup == LIBERTADORES && central_rules::club_suspended(Club(exe::comp_util_get_latest_placed_club(club_comp_record(read_usize(KEY_CLUB_COMP_SOUTH_AMERICAN_COPA_LIBERTADORES)), 0)));
    let left = passed_on(&mut ours, &all.iter().map(|(n, _)| out(*n)).collect::<Vec<_>>(), holder as i64, &room, &can);
    if left > 0 {
        central::announce(format!("central: {}: {} places of the suspended nations in {} have no club to take them", cup, left, year()));
    }
    all.iter().position(|(n, _)| *n == nation).map_or(said, |k| ours[k])
}

/// The game's own counts of the places of each nation, which its screens show: a suspended one has none.
pub(crate) unsafe fn none_for_the_suspended(seeding: u32) {
    for k in 0..read_i8(seeding + uefa_seeding::NATION_COUNT) as i32 {
        let entry = seeding_nation_entry(seeding, k);
        if suspended(read_u32(entry), Of::Clubs, year()) {
            write_u8(entry + uefa_seeding_nation::CHAMPIONS_LEAGUE_PLACES, 0);
            write_u8(entry + uefa_seeding_nation::UEFA_CUP_PLACES, 0);
        }
    }
}

/// The places by the player's file. A file whose places do not add up to the code's, or that gives a nation more than it can
/// fill, keeps the code's for everyone: a cup short of clubs does not start.
unsafe fn by_the_files<const N: usize>(cup: &str, nation: u32, code: [u8; N]) -> [u8; N] {
    let Some((list, others)) = of_the_player(cup) else { return code };
    let mine = |nation: u32, code: [u8; N]| match (list.iter().find(|(n, _)| *n == nation), others) {
        (Some((_, entry)), _) => places(entry, members(cup), code),
        (None, Some(n)) => [n.clamp(0, 64) as u8; N],
        (None, None) => code,
    };
    if cup == INTERTOTO {
        return intertoto(nation, code, mine(nation, code));
    }
    let all = code_of::<N>(cup);
    for (_, e) in list.iter().filter(|(n, _)| !all.iter().any(|(a, _)| a == n)) {
        let nation = e.get("nation").text().trim().to_string();
        refuse(cup, format!("by_nation: {nation} sends no clubs to it"), format!("by_nation: {nation} não manda clubes a ela"));
    }
    let library = central::original(cup);
    let room = |m: &str| library.as_ref()?.get("entrants").arr().iter().find_map(|s| s.at(&format!("capacity.{}", m)).int());
    let (theirs, ours): (Vec<[u8; N]>, Vec<[u8; N]>) = all.iter().map(|(n, code)| (*code, mine(*n, *code))).unzip();
    if let Some((member, sum, own)) = wrong_sum(members(cup), &theirs, &ours, &room) {
        refuse(cup, format!("by_nation gives {sum} of \"{member}\" and there are {own}: every nation keeps the original's"), format!("by_nation dá {sum} de \"{member}\" e há {own}: cada país fica com o do original"));
        return code;
    }
    let total = |n: &[u8; N]| n.iter().map(|k| *k as i64).sum::<i64>();
    let most = if cup == CHAMPIONS_LEAGUE { MOST_IN_CHAMPIONS_LEAGUE } else { i64::MAX };
    if let Some(k) = (0..all.len()).find(|k| too_many(total(&theirs[*k]), total(&ours[*k]), most, || clubs_in(all[*k].0))) {
        let whose = list.iter().find(|(n, _)| *n == all[k].0).map_or("others", |(_, e)| e.get("nation").str().unwrap_or(""));
        let given = total(&ours[k]);
        refuse(cup, format!("by_nation gives {given} places to {whose}, more than it can fill: every nation keeps the original's"), format!("by_nation dá {given} vagas a {whose}, mais do que pode preencher: cada país fica com o do original"));
        return code;
    }
    mine(nation, code)
}

/// The places in the Intertoto Cup, which the game asks for nation by nation and reads later: at the last one, too few for
/// the cup to fill, or too few clubs in the nations that have them (it would go round them for ever), put the code's back
/// in the game's table.
unsafe fn intertoto<const N: usize>(nation: u32, code: [u8; N], mine: [u8; N]) -> [u8; N] {
    static CODE: Mutex<Vec<(u32, [u8; 2])>> = Mutex::new(Vec::new());
    let mut all = CODE.lock().unwrap_or_else(|e| e.into_inner());
    let seeding = read_usize(G_UEFA_SEEDING);
    let entry = |k: i32| seeding_nation_entry(seeding, k);
    if nation == read_u32(entry(0)) {
        all.clear();
    }
    let count = read_i8(seeding + uefa_seeding::NATION_COUNT) as i32;
    let Some(at) = (0..count).map(entry).find(|e| read_u32(*e) == nation) else { return code };
    all.push((at, [code[0], mine[0]]));
    let sum = |k: u32| all.iter().map(|(_, n)| n[k as usize] as i64).sum::<i64>();
    if nation != read_u32(entry(count - 1)) {
        return mine;
    }
    let clubs: i64 = all.iter().filter(|(_, n)| n[1] > 0).map(|(at, _)| clubs_in(read_u32(*at))).sum();
    if sum(1) >= sum(0).min(INTERTOTO_CLUBS) && clubs >= INTERTOTO_NEEDS {
        return mine;
    }
    let (given, takes) = (sum(1), sum(0).min(INTERTOTO_CLUBS));
    refuse(INTERTOTO, format!("by_nation gives {given} places to nations with {clubs} clubs, and it takes {takes} of {INTERTOTO_NEEDS}: every nation keeps the original's"),
        format!("by_nation dá {given} vagas a países com {clubs} clubes, e ela leva {takes} de {INTERTOTO_NEEDS}: cada país fica com o do original"));
    for (at, n) in all.iter() {
        write_u8(at + uefa_seeding_nation::INTERTOTO_PLACES, n[0]);
    }
    code
}

/// Whether the nation's own order holds, in place of the winners the code sends first: its entry says who goes, or, in the
/// Libertadores, has fewer places than the code gives them (Brazil's four enter before its places are counted), as a suspended one.
pub(crate) unsafe fn ordered(cup: &str, nation: u32) -> bool {
    let fewer = || code_of::<1>(cup).into_iter().any(|(n, code)| n == nation && numbers(cup, n, code) < code);
    named(cup, nation) || cup == LIBERTADORES && (of_the_player(cup).is_some() || suspended(nation, Of::Clubs, year())) && fewer()
}

/// Whether the entry says who goes (`from`).
unsafe fn named(cup: &str, nation: u32) -> bool {
    of_the_player(cup).is_some_and(|(list, _)| list.iter().any(|(n, e)| *n == nation && !e.get("from").arr().is_empty()))
}

/// The `n`th club (1 = the first) of the entry's `from` and then of the rest of the game's table (`clubs`: `count` records
/// of 12 bytes, the club at +0, its nation at +4, in the order of the last season), without the ones that have a place, or
/// a human manager, when asked. `None`: the code's search.
pub(crate) unsafe fn nth(cup: &str, clubs: u32, count: u32, nation: u32, n: u32, without_slot: bool, without_human: bool) -> Option<u32> {
    // the order is worked out once for each table of clubs (a season's): what a source draws, it draws once
    #[allow(clippy::type_complexity)]
    static ORDERS: Mutex<Option<([u32; 4], Vec<(String, u32, Vec<u32>)>)>> = Mutex::new(None);
    if !named(cup, nation) {
        return None;
    }
    let mut orders = ORDERS.lock().unwrap_or_else(|e| e.into_inner());
    let now = [central_store::generation(), central_names::generation(), clubs as u32, year() as u32];
    let (of, orders) = orders.get_or_insert_with(|| (now, Vec::new()));
    if *of != now {
        (*of, *orders) = (now, Vec::new());
    }
    if !orders.iter().any(|(c, n, _)| c == cup && *n == nation) {
        let entry = of_the_player(cup)?.0.into_iter().find(|(n, _)| *n == nation)?.1;
        let sources: Vec<Json> = entry.get("from").arr().iter().map(as_last_season).collect();
        let file = object([("identity", object([("nation", entry.get("nation").clone())])), ("entrants", Json::Arr(sources))]);
        let (named, notes) = entrants(&file, &Season { year: year(), ..Season::default() }, &Career);
        notes.iter().for_each(|why| central::announce(format!("central: {}: by_nation of {}: {}", cup, entry.get("nation").text().trim(), why)));
        let named: Vec<u32> = named.iter().map(|e| club_at(e.club as i32).addr()).collect();
        let table: Vec<u32> = (0..(count as u16 as i16).max(0) as u32).map(|k| clubs + 12 * k).filter(|r| read_u32(r + 4) == nation).map(|r| read_usize(r)).collect();
        orders.push((cup.to_string(), nation, in_order(&named, &table)));
    }
    let list = &orders.iter().find(|(c, n, _)| c == cup && *n == nation)?.2;
    let goes = |c: &&u32| (!without_slot || Club(**c).continental_comp_id() == u32::MAX) && (!without_human || exe::human_manager_is_human_club(Club(**c), 0, 1, 0, 0) == 0);
    list.iter().filter(goes).nth((n as u32).checked_sub(1)? as usize).copied()
}

/// How many places of the table of a country the sources of a cup ask for in a year: by the place of the country in the
/// ranking as a source counts it (`rank`; `{"from": {"rank": ...}}`) or by the league itself (`of_the_country`); one asked for
/// in two lines counts once. `None` for a cup whose clubs are the ones of the game's distribution.
fn places_asked(file: &Json, year: i32, rank: &dyn Fn(&Json) -> Option<i64>, of_the_country: &dyn Fn(&Json) -> bool) -> Option<i64> {
    let sources = value(file, "entrants", &Season { year, ..Season::default() }).map_or(&[][..], Json::arr);
    if given_out(file, sources) {
        return None;
    }
    let in_force = |s: &&Json| s.get("from_year").int().is_none_or(|y| year as i64 >= y) && s.get("until").int().is_none_or(|y| year as i64 <= y);
    let asks = |s: &&Json| {
        let from = s.get("from");
        let end = |k: &str| from.at(k).int();
        if !from.has("rank") {
            return s.has("positions") && of_the_country(from);
        }
        !from.has("role") && rank(from).is_some_and(|rank| end("rank.0").is_some_and(|n| n <= rank) && end("rank.1").is_some_and(|n| rank <= n))
    };
    let of = |s: &Json| if s.has("positions") { positions(s.get("positions")).unwrap_or_default() } else { vec![(1, Some(1))] };
    let asked = sources.iter().filter(in_force).filter(asks).flat_map(of).flat_map(|(first, last)| first..=last.unwrap_or(first));
    Some(asked.collect::<BTreeSet<i64>>().len() as i64)
}

/// Which of some cups each place of the table of a league gives, from the first one down, in the season after this one: by their
/// files, and by the game's distribution of the ones whose places its code gives out (its UEFA Cup has one more, of the winner
/// of the country's cup). A cup this career does not have gives none.
pub(crate) unsafe fn of_the_table(league: League, cups: &[&str]) -> Vec<Given> {
    let own = read_u32(league.competition().addr());
    let Some(nation) = Career.home(own) else { return Vec::new() };
    let files: Vec<std::sync::Arc<Json>> = cups.iter().map(|id| {
        let held = central::row_of(id).is_some_and(|row| central_stages::comp_object(row) != 0);
        central::file(id).filter(|_| held).unwrap_or_else(|| std::sync::Arc::new(Json::Null))
    }).collect();
    let top = Career.role(nation, "nation.top_league") == Some(own);
    let rank = |of: &str, without: &[u32]| (1..=1024).map_while(|place| Career.ranked(of, place)).filter(|n| !without.contains(n)).position(|n| n == nation).map(|k| k as i64 + 1);
    let asks = |from: &Json| {
        if !from.has("rank") {
            return central::row_of_ref(from) == Some(own);
        }
        let without: Vec<u32> = from.get("without").arr().iter().filter_map(Json::str).filter_map(central::nation_row).collect();
        let of_the_league = top && from.get("role").str().is_none_or(|role| role == "nation.top_league") && !without.contains(&nation);
        of_the_league && rank(from.get("of").str().unwrap_or("uefa"), &without).is_some_and(|rank| from.at("rank.0").int().is_some_and(|n| n <= rank) && from.at("rank.1").int().is_some_and(|n| rank <= n))
    };
    let seeding = read_usize(G_UEFA_SEEDING);
    let told = |at: u32| (0..read_i8(seeding + uefa_seeding::NATION_COUNT) as i32).map(|k| seeding_nation_entry(seeding, k)).find(|e| read_u32(*e) == nation).map_or(0, |e| read_u8(e + at) as u32);
    let by_the_code = |k: usize| match cups[k as usize] {
        CHAMPIONS_LEAGUE => told(uefa_seeding_nation::CHAMPIONS_LEAGUE_PLACES) as usize,
        "uefa_cup" => told(uefa_seeding_nation::UEFA_CUP_PLACES).saturating_sub(1) as usize,
        LIBERTADORES => code_of::<1>(LIBERTADORES).into_iter().find(|(n, _)| *n == nation).map_or(0, |(n, code)| numbers(LIBERTADORES, n, code)[0] as usize),
        _ => 0usize,
    };
    let files: Vec<&Json> = files.iter().map(|f| &**f).collect();
    given_by_the_table(&files, &Season { year: league.year() as i32 + 1, ..Season::default() }, &asks, &by_the_code)
}

/// The places of a country in the Champions League and in the UEFA Cup, with how many of its table each of the two asks for: the
/// UEFA Cup's come after the Champions League's (one that is taken goes to the next), and one more is of the winner of the
/// country's cup.
fn announced(code: [u8; 2], league: Option<i64>, cup: Option<i64>) -> [u8; 2] {
    [league.unwrap_or(code[0] as i64), cup.map_or(code[1] as i64, |n| n + 1)].map(|n| n.clamp(0, 64) as u8)
}

/// What the boards, the leagues and the table of the coefficients tell of the places of each country in Europe
/// (`uefa_seeding::set_place_counts`), when the file of the Champions League or of the UEFA Cup says who enters it.
/// ponytail: the game tells of these two cups only; a third one goes untold.
pub(crate) unsafe fn announce(seeding: u32) {
    let of = |key: u32, id: &str| central::plays(key).and_then(|_| central::file(id));
    let files = [of(KEY_CLUB_COMP_UEFA_EUROPEAN_CHAMPIONS_LEAGUE, CHAMPIONS_LEAGUE), of(KEY_CLUB_COMP_UEFA_CUP, "uefa_cup")];
    for k in 0..if files.iter().all(Option::is_none) { 0 } else { read_i8(seeding + uefa_seeding::NATION_COUNT) as i32 } {
        let entry = seeding_nation_entry(seeding, k);
        let nation = read_u32(entry);
        let of_the_country = |league: &Json| central::row_of_ref(league).and_then(|row| Career.home(row)) == Some(nation);
        let rank = |from: &Json| {
            let without: Vec<u32> = from.get("without").arr().iter().filter_map(Json::str).filter_map(central::nation_row).collect();
            let before = (0..k).filter(|k| without.contains(&read_u32(seeding_nation_entry(seeding, *k)))).count() as i64;
            (!without.contains(&nation)).then_some(k as i64 + 1 - before)
        };
        let at = [entry + uefa_seeding_nation::CHAMPIONS_LEAGUE_PLACES, entry + uefa_seeding_nation::UEFA_CUP_PLACES];
        let [league, cup] = [0, 1].map(|c: u32| files[c as usize].as_ref().and_then(|f| places_asked(f, year(), &rank, &of_the_country)));
        for (at, n) in at.into_iter().zip(announced(at.map(|a| read_u8(a)), league, cup)) {
            write_u8(at, n);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cm0102_central::library::LIBRARY;

    fn library(id: &str) -> Json {
        Json::parse(LIBRARY.iter().find(|(k, _)| *k == id).unwrap().1).unwrap()
    }

    fn json(text: &str) -> Json {
        Json::parse(text).unwrap()
    }

    /// The bands of the library are the code's (`assign_champions_league_places`, `assign_uefa_cup_places`).
    #[test]
    fn the_bands_of_the_library() {
        let of = |cup: &str| -> Vec<[u8; 5]> { (1..=51).map(|r| band(&library(cup), members(cup), r)).collect() };
        let (league, cup) = (of(CHAMPIONS_LEAGUE), of("uefa_cup"));
        let sums = |of: &[[u8; 5]]| -> Vec<i32> { (0..5).map(|k| of.iter().map(|n| n[k] as i32).sum()).collect() };
        assert_eq!((league[0], league[9], league[15], league[29]), ([0, 2, 2, 0, 0], [0, 1, 0, 1, 0], [0, 0, 1, 0, 0], [0, 0, 0, 0, 1]));
        assert_eq!((sums(&league), sums(&cup)), (vec![0, 16, 18, 19, 22], vec![35, 80, 0, 0, 0]));
    }

    #[test]
    fn the_places_that_are_told() {
        // 1st to 3rd country four clubs, 4th to 6th three; England besides by its league, and the winners of the cups; a place that
        // two lines ask for is one
        let league = json(r#"{"id": "uefa_champions_league", "entrants": [{"from": {"rank": [1, 3], "of": "uefa"}, "positions": [1, 2, 3, 4]}, {"from": {"rank": [4, 6], "of": "uefa"}, "positions": "1..3"},
            {"from": {"rank": [7, 9], "of": "uefa"}}, {"from": {"rank": [9, 12], "of": "uefa"}, "positions": [1], "count": 2}, {"from": "eng_prm", "positions": [5], "from_year": 2004}, {"from": {"rank": [1, 9], "of": "uefa", "role": "nation.main_cup"}, "winner": true}]}"#);
        let of = |rank: i64, year: i32| places_asked(&league, year, &|_| Some(rank), &|c| c.str() == Some("eng_prm") && rank == 2);
        assert_eq!([of(1, 2003), of(2, 2003), of(2, 2004), of(6, 2003), of(9, 2003), of(13, 2003)], [Some(4), Some(4), Some(5), Some(3), Some(1), Some(0)]);
        assert_eq!(places_asked(&library(CHAMPIONS_LEAGUE), 2003, &|_| Some(1), &|_| true), None); // the game gives them out
        // two of the table and the winner of the cup; no league place; the code's numbers
        assert_eq!([announced([4, 3], Some(4), Some(2)), announced([4, 3], Some(1), Some(0)), announced([4, 3], None, Some(1)), announced([4, 3], Some(2), None)], [[4, 3], [1, 1], [4, 2], [2, 3]]);
    }

    #[test]
    fn only_what_the_player_changed() {
        let own = library(LIBERTADORES);
        assert_eq!(changed(&own, &own, 2003), (vec![], None));
        let mut mine = own.clone();
        mine.set("entrants.2.by_nation.nations.0.places", 5);
        let (list, others) = changed(&mine, &own, 2003);
        assert_eq!((list.len(), places(&list[0], members(LIBERTADORES), [4]), others), (1, [5], None));
        mine.set("entrants.2.by_nation.others", 2);
        assert_eq!((changed(&mine, &own, 2003).0.len(), changed(&mine, &own, 2003).1), (4, Some(2))); // Argentina is not one of the others
        // a list of its own, and a source of one season
        let file = json(r#"{"entrants": [{"by_nation": [{"nation": "aut", "groups": 1}], "until": 2002}, {"by_nation": [{"nation": "sui", "from": ["sui_first"]}], "from_year": 2003}]}"#);
        assert_eq!(by_nation(&file, 2002).0[0].get("nation").str(), Some("aut"));
        let sui = &by_nation(&file, 2003).0[0];
        assert_eq!(places(sui, members(CHAMPIONS_LEAGUE), [0, 0, 1, 1, 0]), [0, 0, 1, 1, 0]); // says only who goes
        assert_eq!(places(&json(r#"{"groups": 1}"#), members(CHAMPIONS_LEAGUE), [0, 0, 1, 1, 0]), [0, 1, 0, 0, 0]);
    }

    #[test]
    fn the_places_add_up() {
        let room = |m: &str| Some(if m == "groups" { 3 } else { 1 });
        let code = [[2u8, 0], [1, 1], [0, 2]];
        let of = |mine: [[u8; 2]; 3]| wrong_sum(&["groups", "qualifying_1"], &code, &mine, &room);
        assert_eq!(of(code), None);
        assert_eq!(of([[1, 1], [1, 1], [1, 1]]), None);
        assert_eq!(of([[2, 0], [1, 1], [1, 2]]), Some(("groups", 4, 3)));
        assert_eq!(of([[2, 0], [1, 1], [0, 0]]), None); // 3 for a round of 1
        assert_eq!(of([[2, 0], [1, 0], [0, 0]]), Some(("qualifying_1", 0, 3)));
    }

    #[test]
    fn no_more_than_a_nation_can_fill() {
        assert!(!too_many(4, 4, 7, || 0)); // the code's own are not judged
        assert!(!too_many(2, 7, 7, || 9));
        assert!(too_many(2, 7, 7, || 8));
        assert!(too_many(4, 8, 7, || 90));
    }

    #[test]
    fn the_places_of_the_suspended_are_passed_on() {
        // the UEFA Cup's last bands, the suspended nation at the end: the first of the ones with one place has two
        let mut all = [[3u8, 0], [0, 2], [0, 1], [0, 1], [0, 1]];
        let everyone = |_: u32, _: i64| true;
        assert_eq!((passed_on(&mut all, &[false, false, false, false, true], 0, &|_| None, &everyone), all), (0, [[3, 0], [0, 2], [0, 2], [0, 1], [0, 0]]));
        // the Champions League's last round takes three, and the others give them
        let mut all = [[2u8, 0], [0, 1], [0, 1], [0, 1], [0, 1]];
        passed_on(&mut all, &[false, false, false, false, true], 0, &|k| Some([2, 3][k as usize]), &everyone);
        assert_eq!(all, [[2, 0], [0, 1], [0, 1], [0, 1], [0, 0]]);
        // the Libertadores without Brazil, which holds it too: five places, and the last nation has no more clubs
        let mut all = [[4u8], [4], [2], [2], [3]];
        assert_eq!((passed_on(&mut all, &[false, true, false, false, false], 1, &|_| None, &|i, _| i != 3), all), (0, [[5], [0], [5], [2], [4]]));
        assert_eq!(passed_on(&mut [[1u8], [2]], &[true, false], 0, &|_| None, &|_, _| false), 1);
    }

    #[test]
    fn the_list_goes_first() {
        assert_eq!(in_order(&[7, 3, 7, 99], &[1, 3, 5, 7]), [7, 3, 1, 5]);
        assert_eq!(in_order(&[], &[1, 3]), [1, 3]);
        let source = as_last_season(&json(r#"{"from": "bra_first", "positions": "1..4"}"#));
        assert_eq!((source.get("order").str(), source.get("last_season").bool()), (Some("last_season"), Some(true)));
        assert!(!as_last_season(&json(r#"{"from": "bra_cup", "winner": true}"#)).has("order"));
    }
}
