//! Who plays a competition (FORMATO §3.3): the file's `entrants`, source by source, over a database or a running career
//! (`World`), and the numbers of a knockout for the clubs there are (`bracket`).

use crate::json::Json;
use crate::pairs;
use crate::rounds::THIRD_PLACE;
use crate::season::{value, Season};
use crate::sides::Side;
use std::ops::{Range, RangeInclusive};

/// What a source asks of a club; the numbers are rows of the database, `u32::MAX` for none.
#[derive(Clone, Copy, Debug)]
pub struct Club {
    pub nation: u32,
    pub division: u32,
    /// The division of its reserves, where the game also keeps the group or the section the club plays in.
    pub section: u32,
    pub last_division: u32,
    pub last_position: i32,
    /// The European (continental) cup it is in this season, and the round the game's own distribution of the places gave it there.
    pub continental: u32,
    pub entry: i32,
}

/// The clubs and the competitions the sources speak of: the running game's, or a database's before it.
pub trait World {
    /// The clubs, without the national teams, in the database's order.
    fn clubs(&self) -> usize;
    /// The rows the sources look at: the clubs or, in a competition of national teams, the first team of each country.
    fn rows(&self) -> Range<usize> {
        0..self.clubs()
    }
    fn club(&self, k: usize) -> Club;
    /// Whether the club is another one's B team.
    fn b_team(&self, club: usize) -> bool;
    /// Whether the club has a 2 in its short name.
    fn second_team(&self, club: usize) -> bool;
    /// The city of the club's ground, empty for none.
    fn city(&self, club: usize) -> String;
    /// A club by its reference (`{"id", "name", "aliases"}` or a name).
    fn named(&self, club: &Json) -> Option<usize>;
    /// A competition by its reference (a hub id, `{"db": name}`).
    fn competition(&self, of: &Json) -> Option<u32>;
    fn nation(&self, id: &str) -> Option<u32>;
    /// The country in a place (from 1) of the ranking of a confederation: in Europe UEFA's coefficient, elsewhere the world's
    /// ranking among its countries.
    fn ranked(&self, of: &str, place: usize) -> Option<u32>;
    /// The clubs of a country in the order of their last season: the division, the place in it and the reputation; by the
    /// reputation alone where the career plays no league.
    fn in_order(&self, nation: u32) -> Vec<usize>;
    /// The competition with a role in a country (`nation.main_cup`).
    fn role(&self, nation: u32, role: &str) -> Option<u32>;
    /// The country of a competition.
    fn home(&self, competition: u32) -> Option<u32>;
    /// Whether the club may not enter a competition between nations this season (the world's `suspended_nations`).
    fn suspended(&self, _club: usize) -> bool {
        false
    }
    /// The clubs of one nation in the leagues of another (`clubs_abroad`), each with the nation whose cups it plays and the one whose
    /// places in the cups between nations it takes; `None` for those of its league.
    fn abroad(&self) -> Vec<(usize, [Option<u32>; 2])> {
        Vec::new()
    }
    /// Whether the club is of a country of the confederation (`fifa`: of any).
    fn in_confederation(&self, club: usize, confederation: &str) -> bool;
    /// Whether the career has the nation's lower divisions.
    fn lower_divisions(&self, nation: u32) -> bool;
    /// Whether the career plays the competition.
    fn plays(&self, competition: u32) -> bool;
    /// The club of a place (0 the winner, 1 the runner-up, 2 the third) in the last edition.
    fn placed(&self, competition: u32, place: u32) -> Option<usize>;
    /// The clubs of a competition in its last final table, for one whose places the clubs' own last ones, of their
    /// division, do not say: a state league, a cup, one that keeps it (`keep_final_table`).
    fn final_table(&self, _competition: u32) -> Option<Vec<usize>> {
        None
    }
    /// The same for a condition (`if`), which only looks: the game puts its history in order again each time it is asked.
    fn placed_before(&self, competition: u32, place: u32) -> Option<usize> {
        self.placed(competition, place)
    }
    /// The nations that host an edition: of the competition itself or of another one, so many years from its season
    /// (`{"of", "years"}`).
    fn hosts(&self, _of: &Json) -> Vec<u32> {
        Vec::new()
    }
    /// The club in a place of another competition, or of the last edition of this one ([`Side`]).
    fn place(&self, _side: &str) -> Option<usize> {
        None
    }
    /// A number drawn from 0 to `n` − 1.
    fn random(&self, n: usize) -> usize;
    /// Puts the clubs in an order (`reputation`, `ranking`, `strength`, `position`, `worst`, `last_season`, `latitude`, `longitude`,
    /// `drawn`), the best `picks` × 3 of them then shuffled.
    fn order(&self, clubs: &mut Vec<usize>, by: &str, picks: Option<usize>);
    /// Puts entrants in the order of their classes, the highest first.
    fn by_class(&self, list: &mut [Entrant]);
    /// The place (from 1) the club ended the last season of a state's division in (`by`: "reserve_division"); 0 for none.
    fn state_place(&self, _division: u32, _club: usize) -> i32 {
        0
    }
    /// The divisions of the state a league is of, of all its levels, by which its clubs go (`by`: "reserve_division"); empty for a
    /// league of the whole country, `None` for what is no league.
    fn state_of(&self, _competition: u32) -> Option<Vec<u32>> {
        None
    }
    fn reputation(&self, _club: usize) -> i32 {
        1
    }
    /// Whether no source may take the club, whatever it says: it plays in a division above, or its country's second teams stay out.
    fn out(&self, _club: usize) -> bool {
        false
    }
    /// A club came in by a line of `entrants` (from 0; -1: by reputation, for a place left): what the test of a career keeps.
    fn took(&self, _club: usize, _line: i32) {}
}

/// The first `count` clubs of a draw in which each has a chance as large as its reputation.
pub fn weighted(clubs: &[usize], count: usize, world: &dyn World) -> Vec<usize> {
    let mut left: Vec<(usize, usize)> = clubs.iter().map(|k| (*k, world.reputation(*k).max(1) as usize)).collect();
    let mut all: usize = left.iter().map(|c| c.1).sum();
    (0..count.min(left.len())).map(|_| {
        let mut at = world.random(all);
        let k = left.iter().position(|c| at < c.1 || { at -= c.1; false }).unwrap_or(0);
        let (club, own) = left.remove(k);
        all -= own;
        club
    }).collect()
}

/// The clubs as a cup looks at them: the ones that play the cups, or take the places, of another nation than their league's are in no
/// division, and the ones below them in it are a place higher.
struct Seen<'a> {
    world: &'a dyn World,
    out: Vec<(usize, Club)>,
}

impl<'a> Seen<'a> {
    /// `nation`: the one of the cup; `None` for a cup between nations.
    fn new(world: &'a dyn World, nation: Option<u32>, league: bool) -> Seen<'a> {
        let mut abroad = if league { Vec::new() } else { world.abroad() };
        abroad.retain(|(_, [cups, places])| if nation.is_some() { cups.is_some() && *cups != nation } else { places.is_some() });
        Seen { world, out: abroad.into_iter().map(|(k, _)| (k, world.club(k))).collect() }
    }
}

impl World for Seen<'_> {
    fn club(&self, k: usize) -> Club {
        let mut c = self.world.club(k);
        if self.out.iter().any(|o| o.0 == k) {
            (c.division, c.section, c.last_division) = (u32::MAX, u32::MAX, u32::MAX);
        } else {
            c.last_position -= self.out.iter().filter(|(_, o)| o.last_division == c.last_division && o.last_position < c.last_position).count() as i32;
        }
        c
    }
    fn clubs(&self) -> usize { self.world.clubs() }
    fn b_team(&self, club: usize) -> bool { self.world.b_team(club) }
    fn second_team(&self, club: usize) -> bool { self.world.second_team(club) }
    fn city(&self, club: usize) -> String { self.world.city(club) }
    fn named(&self, club: &Json) -> Option<usize> { self.world.named(club) }
    fn competition(&self, of: &Json) -> Option<u32> { self.world.competition(of) }
    fn nation(&self, id: &str) -> Option<u32> { self.world.nation(id) }
    fn ranked(&self, of: &str, place: usize) -> Option<u32> { self.world.ranked(of, place) }
    fn in_order(&self, nation: u32) -> Vec<usize> { self.world.in_order(nation) }
    fn role(&self, nation: u32, role: &str) -> Option<u32> { self.world.role(nation, role) }
    fn home(&self, competition: u32) -> Option<u32> { self.world.home(competition) }
    fn state_place(&self, division: u32, club: usize) -> i32 { self.world.state_place(division, club) }
    fn state_of(&self, competition: u32) -> Option<Vec<u32>> { self.world.state_of(competition) }
    fn reputation(&self, club: usize) -> i32 { self.world.reputation(club) }
    fn out(&self, club: usize) -> bool { self.world.out(club) }
    fn took(&self, club: usize, line: i32) { self.world.took(club, line) }
    fn final_table(&self, competition: u32) -> Option<Vec<usize>> { self.world.final_table(competition) }
    fn suspended(&self, club: usize) -> bool { self.world.suspended(club) }
    fn rows(&self) -> Range<usize> { self.world.rows() }
    fn hosts(&self, of: &Json) -> Vec<u32> { self.world.hosts(of) }
    fn place(&self, side: &str) -> Option<usize> { self.world.place(side) }
    fn in_confederation(&self, club: usize, confederation: &str) -> bool { self.world.in_confederation(club, confederation) }
    fn lower_divisions(&self, nation: u32) -> bool { self.world.lower_divisions(nation) }
    fn plays(&self, competition: u32) -> bool { self.world.plays(competition) }
    fn placed(&self, competition: u32, place: u32) -> Option<usize> { self.world.placed(competition, place) }
    fn placed_before(&self, competition: u32, place: u32) -> Option<usize> { self.world.placed_before(competition, place) }
    fn random(&self, n: usize) -> usize { self.world.random(n) }
    fn order(&self, clubs: &mut Vec<usize>, by: &str, picks: Option<usize>) { self.world.order(clubs, by, picks) }
    fn by_class(&self, list: &mut [Entrant]) { self.world.by_class(list) }
}

/// A club that enters, and how: its class (the seed of the draw) and the round it waits for (0 = the first there is).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entrant {
    pub club: usize,
    pub class: u8,
    pub round: usize,
}

/// How many clubs wait for each round (from 0; the first has everyone else).
pub fn waiting(list: &[Entrant]) -> Vec<usize> {
    let last = list.iter().map(|e| e.round).max().unwrap_or(0);
    (0..=last).map(|r| if r == 0 { 0 } else { list.iter().filter(|e| e.round == r).count() }).collect()
}

/// The places `"all"`, `"6.."`, `"..12"` or `"13..20"` says.
fn range(places: &str) -> Option<RangeInclusive<i64>> {
    if places == "all" {
        return Some(i64::MIN..=i64::MAX);
    }
    let end = |s: &str, open: i64| if s.is_empty() { Some(open) } else { s.parse().ok() };
    let (a, b) = places.split_once("..")?;
    Some(end(a, 1)?..=end(b, i64::MAX)?)
}

/// Whether a place is in `positions`: a range, or the list of places.
fn place_in(positions: &Json, place: i64) -> bool {
    match positions.str() {
        None => positions.is_null() || one_or_more(positions).iter().any(|p| p.int() == Some(place)),
        Some(places) => range(places).is_some_and(|r| r.contains(&place)),
    }
}

fn yes(v: &Json, member: &str) -> bool {
    v.get(member).bool() == Some(true)
}

/// The values of a list, or the one there is without it.
fn one_or_more(v: &Json) -> &[Json] {
    if v.arr().is_empty() { std::slice::from_ref(v) } else { v.arr() }
}

/// What a source may say, but for its texts (`note`, `source`).
const MEMBERS: [&str; 44] = ["by", "weighted", "from", "fallback", "clubs", "nations", "hosts", "places", "winner", "runner_up", "third", "repeat", "last_season", "positions", "promoted", "relegated",
    "came_from", "section", "continental", "entry", "city", "exclude", "read", "order", "shuffle_best", "count", "max", "fill_to", "count_each", "pots_of", "swaps", "in_front", "class", "seed",
    "class_if", "round", "one_drawn_to_round", "mix", "sort_by_class", "from_year", "until", "if", "if_same_club", "max_per_nation"];

/// What of a source is not understood: the original library tells some of what only the game's code of a cup does.
fn unknown(s: &Json) -> Vec<String> {
    let odd = |m: &str, v: &Json| match m {
        "note" | "source" | "written_by" => false,
        "winner" | "runner_up" | "third" | "last_season" | "promoted" | "relegated" | "in_front" | "mix" | "weighted" => v.bool().is_none(),
        "by" => !matches!(v.str(), Some("division" | "reserve_division")),
        "read" | "count" | "max" | "max_per_nation" | "fill_to" | "count_each" | "pots_of" | "swaps" | "seed" | "round" | "one_drawn_to_round" | "from_year" | "until" => v.int().is_none(),
        "class" => v.int().is_none() && !matches!(v.str(), Some("last_position" | "entry")) && v.get("drawn").int().is_none(),
        "positions" | "entry" => v.str().is_some_and(|places| range(places).is_none()),
        "sort_by_class" => v.str().and_then(range).is_none(),
        "city" => one_or_more(v).iter().any(|c| c.str().is_none()),
        "repeat" => one_or_more(v).iter().any(|how| !matches!(how.str(), Some("runner_up" | "next_in_table"))),
        "exclude" => one_or_more(v).iter().any(|e| !matches!(e.str(), Some("european" | "b_teams" | "second_teams")) && (e.members().is_empty() || !unknown(e).is_empty())),
        "nations" => v.arr().is_empty(),
        "hosts" => v.bool() != Some(true) && v.get("of").str().is_none(),
        "places" => v.arr().is_empty() || v.arr().iter().any(|side| side.str().and_then(Side::read).is_none()),
        "if" => v.str() != Some("lower_divisions_loaded") && v.members().is_empty(),
        _ => !MEMBERS.contains(&m),
    };
    s.members().iter().filter(|(m, v)| odd(m, v)).map(|(m, _)| m.clone()).collect()
}

/// The places in a source of what is not understood of it and of the sources inside it, each passed over.
pub fn not_understood(s: &Json) -> Vec<String> {
    let mut out = unknown(s);
    for inside in ["if", "if.not", "if_same_club", "class_if"] {
        let one = s.at(inside);
        // "if": {"not": ...} is only the source in it, and "plays" a competition
        if !(one.members().is_empty() || inside == "if" && one.has("not") || one.has("plays")) {
            out.extend(not_understood(one).into_iter().map(|m| format!("{inside}.{m}")));
        }
    }
    out
}

/// The modes of a cup about its clubs, which only the game's code of the cup does.
const MODES: [&str; 5] = ["entrants", "exemptions", "regroup", "sections", "squads"];

/// The clubs of a source and, when it has nobody (the competition is turned off, or was never played), of the one it
/// falls back on: the same asked of that one or, instead of its champion, the best placed club still out.
fn source_or_fallback(s: &Json, world: &dyn World, already: Option<&[Entrant]>) -> Result<(Vec<usize>, bool), String> {
    let first = source(s, world, already);
    if !s.has("fallback") || first.as_ref().is_ok_and(|(clubs, _)| !clubs.is_empty()) {
        return first;
    }
    let mut other = s.clone();
    other.set("from", s.get("fallback").clone());
    ["fallback", "nations", "hosts", "places"].iter().for_each(|m| { other.remove(m); });
    let places = ["winner", "runner_up", "third"];
    if !places.iter().any(|m| yes(s, m)) {
        return source(&other, world, already);
    }
    places.iter().for_each(|m| { other.remove(m); });
    if !other.at("from.nations").is_null() {
        // no champion to look for: the first one of the list still out
        if !other.has("count") {
            other.set("count", 1i64);
        }
        return source(&other, world, already);
    }
    for m in places {
        let mut placed = other.clone();
        placed.set(m, Json::from(true));
        let clubs = source(&placed, world, already)?;
        if !clubs.0.is_empty() {
            return Ok(clubs);
        }
    }
    Ok(Default::default())
}

/// Who takes a place whose club is in already, or that nobody has (`repeat`, one way or several in order): the second of
/// the same cup (`cup`), or the next of the country's order that is not in, nor `asked` for by the same source.
fn next_one(s: &Json, world: &dyn World, cup: Option<u32>, order: &[usize], asked: &[usize], is_in: &dyn Fn(usize) -> bool) -> Option<usize> {
    one_or_more(s.get("repeat")).iter().find_map(|how| match how.str() {
        Some("runner_up") => world.placed(cup?, 1).filter(|c| !is_in(*c)),
        Some("next_in_table") => order.iter().copied().find(|c| !is_in(*c) && !asked.contains(c)),
        _ => None,
    })
}

/// The clubs of the countries in some places of a ranking (`"from": {"rank": [first, last], "of": "uefa"}`, the count without
/// the countries of `without`), country by country: the ones in the `positions` of its order, the first when it says none, or
/// the winner of its competition with a `role`. And whether it found one that is in already.
fn by_rank(s: &Json, world: &dyn World, already: &[Entrant]) -> Result<(Vec<usize>, bool), String> {
    let from = s.get("from");
    let ranks: Vec<usize> = from.get("rank").arr().iter().filter_map(|n| usize::try_from(n.int()?).ok()).collect();
    let Some((first, last)) = ranks.first().copied().zip(ranks.last().copied()).filter(|(first, _)| ranks.len() == 2 && *first > 0) else {
        return Err("\"rank\" is not the first and the last place of a ranking".to_string());
    };
    let (of, role) = (from.get("of").str().unwrap_or("uefa"), from.get("role").str());
    let placed = ["winner", "runner_up", "third"].iter().position(|m| yes(s, m));
    if placed.is_some() != role.is_some() {
        return Err("the winner of a cup by the ranking goes with the \"role\" of the cup".to_string());
    }
    let without: Vec<u32> = from.get("without").arr().iter().filter_map(Json::str).filter_map(|nation| world.nation(nation)).collect();
    let nations = (1..=1024).map_while(|place| world.ranked(of, place)).filter(|nation| !without.contains(nation));
    let mut out: Vec<usize> = Vec::new();
    let mut again = false;
    for nation in nations.skip(first - 1).take((last + 1).saturating_sub(first)) {
        let (order, cup) = (world.in_order(nation), role.and_then(|role| world.role(nation, role)));
        let asked: Vec<Option<usize>> = match placed {
            Some(place) => vec![cup.and_then(|c| world.placed(c, place as u32))],
            None => (1..=order.len()).filter(|n| if s.has("positions") { place_in(s.get("positions"), *n as i64) } else { *n == 1 }).map(|n| Some(order[n - 1])).collect(),
        };
        let named: Vec<usize> = asked.iter().flatten().copied().collect();
        for club in asked {
            let is_in = |c: usize| world.out(c) || out.contains(&c) || already.iter().any(|e| e.club == c);
            let found = club.filter(|c| !is_in(*c));
            again |= club.is_some() && found.is_none();
            let found = found.or_else(|| next_one(s, world, cup, &order, &named, &is_in));
            out.extend(found);
        }
    }
    Ok((out, again))
}

/// The clubs of one source, the ones that are `already` in left out, and whether it found any of these; `None` for a
/// condition, which only looks.
fn source(s: &Json, world: &dyn World, already: Option<&[Entrant]>) -> Result<(Vec<usize>, bool), String> {
    let ranked = s.get("from").has("rank");
    let (condition, already) = (already.is_none(), already.unwrap_or_default());
    let from = s.get("from");
    let competition = |c: &Json| world.competition(c).ok_or_else(|| format!("no competition {} in the database", in_a_line(c)));
    // a club can also be in no division, section or cup: "none"
    let rows = |of: &Json| one_or_more(of).iter().map(|c| if c.str() == Some("none") { Ok(u32::MAX) } else { competition(c) }).collect::<Result<Vec<u32>, String>>();
    let among = |of: &Json| {
        let not = of.has("not");
        let list = if of.is_null() { None } else { Some(rows(if not { of.get("not") } else { of })?) };
        Ok::<_, String>(move |row: u32| list.as_ref().is_none_or(|l| l.contains(&row) != not))
    };
    let placed = ["winner", "runner_up", "third"].iter().position(|m| yes(s, m));
    // the nations of a list that the database has, in its order
    let nations = |list: &Json| {
        let found: Vec<u32> = one_or_more(list).iter().filter_map(|n| world.nation(n.str()?)).collect();
        if found.is_empty() && !list.is_null() { Err(format!("no nation {} in the database", in_a_line(list))) } else { Ok(found) }
    };
    let nation = nations(from.get("nation"))?;
    let hosts = if s.has("hosts") { Some(world.hosts(s.get("hosts"))) } else { None };
    let in_order = match &hosts {
        Some(hosts) => hosts.clone(),
        None => nations(if s.has("nations") { s.get("nations") } else { from.get("nations") })?,
    };
    let confederation: Vec<&str> = one_or_more(from.get("confederation")).iter().filter_map(Json::str).collect();
    let of_a_place = ["nation", "nations", "confederation"].iter().any(|m| from.has(m));
    let divisions = if placed.is_some() || ranked { &Json::Null } else if of_a_place { from.get("divisions") } else { from };
    // a state's division is the other one of its clubs, and the hub keeps their places in it
    let states = if s.get("by").str() == Some("reserve_division") { Some(rows(divisions)?) } else { None };
    let state_place = |k: usize| states.iter().flatten().map(|d| world.state_place(*d, k)).find(|place| *place > 0).unwrap_or(0);
    let division = |c: &Club| if states.is_some() { c.section } else if yes(s, "last_season") { c.last_division } else { c.division };
    let place = |k: usize| if states.is_some() { state_place(k) } else { world.club(k).last_position };
    let (divided, came_from, section, continental) = (among(divisions)?, among(s.get("came_from"))?, among(s.get("section"))?, among(s.get("continental"))?);
    let without = |what: &str| one_or_more(s.get("exclude")).iter().any(|e| e.str() == Some(what));
    let in_city = |k: usize| {
        let city = if s.has("city") { world.city(k) } else { return true };
        one_or_more(s.get("city")).iter().filter_map(Json::str).any(|c| c.strip_suffix('*').map_or(city == c, |start| city.starts_with(start)))
    };
    // the places of a competition that keeps its final table; without one they are each club's own of last season
    let table = match one_or_more(from) {
        [one] if placed.is_none() && !ranked && !s.get("positions").is_null() && !s.has("clubs") && !of_a_place => world.final_table(competition(one)?),
        _ => None,
    };
    let place_of = |k: usize| table.as_ref().map_or_else(|| place(k) as i64, |t| t.iter().position(|x| *x == k).map_or(0, |at| at as i64 + 1));
    let mut again = false;
    let mut clubs: Vec<usize> = match placed {
        _ if ranked => {
            let (clubs, is_in) = by_rank(s, world, already)?;
            again = is_in;
            clubs
        }
        Some(place) => {
            let of = one_or_more(from).iter().map(competition).collect::<Result<Vec<u32>, String>>()?;
            of.iter().filter_map(|c| if condition { world.placed_before(*c, place as u32) } else { world.placed(*c, place as u32) }).collect()
        }
        None if s.has("clubs") => s.get("clubs").arr().iter().filter_map(|c| world.named(c)).collect(),
        None if s.has("places") => s.get("places").arr().iter().filter_map(|side| world.place(side.str()?)).collect(),
        None if !in_order.is_empty() || hosts.is_some() => {
            let place = |k: &usize| in_order.iter().position(|n| *n == world.club(*k).nation);
            let mut clubs: Vec<usize> = world.rows().filter(|k| place(k).is_some()).collect();
            clubs.sort_by_key(place);
            clubs
        }
        // (the clubs that are in a cup by the year's distribution need no other word: some are of no division)
        None if from.is_null() && s.get("continental").is_null() => return Err("a source of clubs without \"from\"".to_string()),
        None => table.clone().unwrap_or_else(|| world.rows().collect()),
    };
    let out = left_out(s, world);
    if placed.is_none() && !from.is_null() && table.is_none() && !ranked && in_order.is_empty() {
        clubs.sort(); // the database's order; by themselves the named clubs keep the file's
    }
    clubs.retain(|k| ranked && !out.contains(k) || !ranked && {
        let c = world.club(*k);
        let of = division(&c);
        let moved = |up: bool| c.last_division != c.division && c.last_division != u32::MAX && up == (c.last_position < 4);
        // (a club the database closed has no country and no players, and its last division still: only by its name does it enter)
        !world.out(*k) && world.rows().contains(k) && !out.contains(k) && (c.nation != u32::MAX || s.has("clubs"))
            && (nation.is_empty() || nation.contains(&c.nation)) && (confederation.is_empty() || confederation.iter().any(|of| world.in_confederation(*k, of)))
            && (table.is_some() || divided(of) || states.is_some() && yes(s, "last_season") && state_place(*k) > 0)
            && (!yes(from, "outside_divisions") || of == u32::MAX || !world.plays(of))
            && place_in(s.get("positions"), place_of(*k)) && place_in(s.get("entry"), c.entry as i64)
            && (!yes(s, "promoted") || moved(true)) && (!yes(s, "relegated") || moved(false))
            && came_from(c.last_division) && section(c.section) && continental(c.continental)
            && (!without("european") || c.continental == u32::MAX) && (!without("b_teams") || !world.b_team(*k))
            && (!without("second_teams") || !world.second_team(*k)) && in_city(*k)
    });
    let found = clubs.len();
    clubs.retain(|k| already.iter().all(|e| e.club != *k));
    again |= clubs.len() < found;
    let number = |m: &str| s.get(m).int().map(|n| n.max(0) as usize);
    let room = number("fill_to").map(|n| n.saturating_sub(already.len()));
    clubs.truncate(if room == Some(0) { 0 } else { number("read").unwrap_or(usize::MAX) }); // with no room nobody is drawn either
    let count = number("count").or(number("max")).or(room);
    let picks = match s.get("shuffle_best") {
        Json::Null | Json::Bool(false) => None,
        n => n.int().map(|n| n.max(0) as usize).or(count),
    };
    let (by, each) = (s.get("order").str().unwrap_or("database"), number("count_each"));
    let by = match by { "position" if table.is_some() => "database", "worst" if table.is_some() => "reverse", by => by };
    match by {
        "database" if picks.is_none() => {}
        "drawn" if yes(s, "weighted") => clubs = weighted(&clubs, if each.is_some() { clubs.len() } else { count.unwrap_or(clubs.len()) }, world),
        "drawn" if each.is_some() => {} // one by one, below
        "reverse" => clubs.reverse(),
        "drawn" | "database" => world.order(&mut clubs, by, picks),
        "position" if states.is_some() => {
            world.order(&mut clubs, "reputation", None);
            clubs.sort_by_key(|k| (state_place(*k) - 1).rem_euclid(i32::MAX)); // the ones without a place are the last
        }
        by if ORDERS.contains(&by) => world.order(&mut clubs, by, picks),
        _ => return Err(format!("\"order\": \"{}\"", by)),
    }
    if !ranked && !s.get("positions").arr().is_empty() {
        clubs.sort_by_key(|k| s.get("positions").arr().iter().position(|p| p.int() == Some(place_of(*k))));
    }
    if s.has("repeat") && !condition && !ranked {
        // a place for each competition won, or for each one of the table that is asked for
        let of = one_or_more(from).iter().map(competition).collect::<Result<Vec<u32>, String>>()?;
        let asked = crate::schema::positions(s.get("positions")).unwrap_or_default();
        let places = if placed.is_some() { of.len() } else { asked.iter().map(|(first, last)| last.map_or(0, |last| (last + 1 - first).max(0) as usize)).sum() };
        // (the winner of a cup between nations gives its place to the next of its own country)
        let nation = of.first().and_then(|c| world.home(*c).or_else(|| Some(world.club(world.placed(*c, placed? as u32)?).nation)));
        let order = nation.map_or(Vec::new(), |nation| world.in_order(nation));
        while clubs.len() < places {
            let is_in = |c: usize| world.out(c) || clubs.contains(&c) || already.iter().any(|e| e.club == c);
            let Some(next) = next_one(s, world, of.first().copied().filter(|_| placed == Some(0)), &order, &[], &is_in) else { break };
            clubs.push(next);
        }
    }
    if let Some(most) = number("max_per_nation") {
        let mut of: Vec<u32> = already.iter().map(|e| world.club(e.club).nation).collect();
        clubs.retain(|k| {
            let nation = world.club(*k).nation;
            of.push(nation);
            of.iter().filter(|n| **n == nation).count() <= most
        });
    }
    clubs.truncate(count.unwrap_or(usize::MAX));
    if let Some(each) = each {
        // so many of each division; a drawn one is any club of the source, again until it is of the division and still there
        let (n, mut pool) = (clubs.len(), std::mem::take(&mut clubs).into_iter().map(Some).collect::<Vec<_>>());
        for d in rows(divisions)? {
            let there = |k: &Option<usize>| k.is_some_and(|k| division(&world.club(k)) == d);
            for _ in 0..each {
                let Some(first) = pool.iter().position(there) else { break };
                let at = if by == "drawn" && !yes(s, "weighted") { std::iter::repeat_with(|| world.random(n)).find(|r| there(&pool[*r])) } else { None };
                clubs.extend(pool[at.unwrap_or(first)].take());
            }
        }
    }
    if let Some(n) = number("pots_of").filter(|n| *n > 0) {
        for pot in clubs.chunks_mut(n) {
            let mut drawn = pot.to_vec();
            world.order(&mut drawn, "drawn", None);
            pot.copy_from_slice(&drawn);
        }
    }
    let n = clubs.len();
    for _ in 0..number("swaps").filter(|_| n > 0).unwrap_or(0) {
        let (a, b) = (n - 1 - world.random(n), n - 1 - world.random(n));
        clubs.swap(a, b);
    }
    Ok((clubs, again))
}

/// A value in one line, for a note.
fn in_a_line(v: &Json) -> String {
    v.text().split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The same, with what of the source is not understood or not there among the notes.
fn found(s: &Json, world: &dyn World, already: Option<&[Entrant]>, notes: &mut Vec<String>) -> (Vec<usize>, bool) {
    if s.is_null() {
        return Default::default();
    }
    notes.extend(unknown(s).iter().map(|m| format!("\"{}\": {} of a source of clubs is not understood", m, in_a_line(s.get(m)))));
    source_or_fallback(s, world, already).unwrap_or_else(|why| { notes.push(why); Default::default() })
}

/// The clubs a source leaves out by naming another one (`"exclude": [{"from": ..., "winner": true}]`).
fn left_out(s: &Json, world: &dyn World) -> Vec<usize> {
    one_or_more(s.get("exclude")).iter().filter(|e| !e.members().is_empty()).flat_map(|e| source_or_fallback(e, world, None).unwrap_or_default().0).collect()
}

/// The conditions of a variant that count them: one, and two or more.
pub const EXEMPT: [&str; 2] = ["one_exempt", "two_or_more_exempt"];

/// How many of its own confederation the sources of a competition leave out for a reason that changes with the edition (the hosts,
/// the holder): of a qualifying competition, the nations that have a place in the finals without playing it.
pub fn exempt(file: &Json, season: &Season, world: &dyn World) -> usize {
    let own = value(file, "identity.confederation", season).and_then(Json::str).unwrap_or("");
    let mut out: Vec<usize> = Vec::new();
    for s in value(file, "entrants", season).unwrap_or(&Json::Null).arr() {
        let of_the_edition = one_or_more(s.get("exclude")).iter().filter(|e| e.has("hosts") || e.has("winner")).cloned().collect::<Vec<_>>();
        out.extend(left_out(&crate::json::object([("exclude", Json::Arr(of_the_edition))]), world).into_iter().filter(|k| !out.contains(k) && world.in_confederation(*k, own)).collect::<Vec<_>>());
    }
    out.sort_unstable();
    out.dedup();
    out.len()
}

/// The sizes of the groups for the clubs there are: with fewer than they hold, one less in each of the last of the biggest ones,
/// as many times as needed. `None` when it would leave a group with one club.
pub fn sizes_for(sizes: &[usize], clubs: usize) -> Option<Vec<usize>> {
    let mut out = sizes.to_vec();
    while out.iter().sum::<usize>() > clubs {
        let most = *out.iter().max().filter(|n| **n > 2)?;
        let last = out.iter().rposition(|n| *n == most)?;
        out[last] -= 1;
    }
    Some(out)
}

/// The sizes of the parallel tables of a league for the clubs there are: with fewer than they hold, the shortage is shared by all of them while
/// each has five clubs or more; with fewer still only the first ones are held, as many as the clubs fill, and the others have nobody (0).
pub fn shared(sizes: &[usize], clubs: usize) -> Vec<usize> {
    let held = if clubs / sizes.len().max(1) >= 5 { sizes.len() } else { (1..=sizes.len()).find(|k| sizes[..*k].iter().sum::<usize>() >= clubs).unwrap_or(sizes.len()) };
    let mut out = sizes_for(&sizes[..held], clubs).unwrap_or_else(|| sizes[..held].to_vec());
    out.resize(sizes.len(), 0);
    out
}

/// Whether the condition of a source holds (`if`), in a competition of `nation`: the lower divisions of the nation are in the career,
/// another source finds a club, or the career plays a competition; with `not`, that it is not so.
pub fn holds(s: &Json, world: &dyn World, nation: Option<u32>, notes: &mut Vec<String>) -> bool {
    match s.get("if") {
        which @ Json::Obj(_) => {
            let not = which.has("not");
            let what = if not { which.get("not") } else { which };
            let is = match what.get("plays") {
                Json::Null => !found(what, world, None, notes).0.is_empty(),
                of => world.competition(of).is_some_and(|c| world.plays(c)),
            };
            is != not
        }
        which => which.str() != Some("lower_divisions_loaded") || nation.is_some_and(|n| world.lower_divisions(n)),
    }
}

/// Whether a source holds in the year.
pub(crate) fn in_year(source: &Json, year: i64) -> bool {
    !source.get("from_year").int().is_some_and(|y| year < y) && !source.get("until").int().is_some_and(|y| year > y)
}

/// The orders the world puts clubs in, besides a draw.
const ORDERS: [&str; 8] = ["reputation", "ranking", "strength", "position", "worst", "last_season", "latitude", "longitude"];

/// Puts the entrants in the order the groups take them from: the file's `deal`, a list of steps over all of them or over a
/// part (`entries`: the first and the last, from 1), `sort`ed, `shuffle`d or shuffled so many at a time (`shuffle_each`).
/// What was not understood; `pots` is for [`dealt`].
pub fn deal(file: &Json, season: &Season, world: &dyn World, list: &mut [Entrant]) -> Vec<String> {
    let mut notes = Vec::new();
    let order = |part: &mut [Entrant], by: &str| {
        let mut clubs: Vec<usize> = part.iter().map(|e| e.club).collect();
        world.order(&mut clubs, by, None);
        part.sort_by_key(|e| clubs.iter().position(|k| *k == e.club));
    };
    for step in value(file, "deal", season).unwrap_or(&Json::Null).arr() {
        let end = |k: usize, open: usize| step.get("entries").arr().get(k).and_then(Json::int).map_or(open, |n| n.clamp(0, list.len() as i64) as usize);
        let (first, last) = (end(0, 1).max(1) - 1, end(1, list.len()));
        let part = if first < last { &mut list[first..last] } else { &mut [][..] };
        for (member, v) in step.members() {
            match (member.as_str(), v.str(), v.int().filter(|n| *n > 0)) {
                ("entries" | "note" | "apart" | "most", ..) | ("pots", _, Some(_)) => {}
                ("sort", Some("class"), _) => world.by_class(part),
                ("sort", Some(by), _) if ORDERS.contains(&by) => order(part, by),
                ("shuffle", ..) if v.bool() == Some(true) => order(part, "drawn"),
                ("shuffle_each", _, Some(n)) => part.chunks_mut(n.min(i32::MAX as i64) as usize).for_each(|some| order(some, "drawn")),
                _ => notes.push(format!("\"deal\": \"{}\": {} is not understood", member, in_a_line(v))),
            }
        }
    }
    notes
}

/// How many groups the file's `deal` fills together (`pots`); one without it.
pub fn pots(file: &Json, season: &Season) -> usize {
    let steps = value(file, "deal", season).unwrap_or(&Json::Null).arr();
    steps.iter().filter_map(|step| step.get("pots").int()).last().unwrap_or(1).max(1) as usize
}

/// The places in the list of entrants (from 0) as the groups of these sizes take them, one group after the other, then the
/// ones in no group: so many groups at a time ([`pots`]) get a club each in turn, a full one none.
pub fn dealt(clubs: usize, sizes: &[usize], pots: usize) -> Vec<usize> {
    let mut groups: Vec<Vec<usize>> = vec![Vec::new(); sizes.len()];
    let mut next = 0..clubs;
    for (some, sizes) in groups.chunks_mut(pots.max(1)).zip(sizes.chunks(pots.max(1))) {
        for place in 0..sizes.iter().copied().max().unwrap_or(0) {
            for (group, _) in some.iter_mut().zip(sizes).filter(|(_, size)| place < **size) {
                group.extend(next.next());
            }
        }
    }
    groups.into_iter().flatten().chain(next).collect()
}

/// The clubs that the step of the `deal` with `apart` keeps out of one group (of the same nation, or more than so `most` of a
/// confederation) change places with others of their pot: the ones in the same place of the groups filled together. How
/// much is left against the rule (0: it holds, or there is none).
pub fn keep_apart(file: &Json, season: &Season, world: &dyn World, list: &mut [Entrant], sizes: &[usize]) -> u32 {
    let steps = value(file, "deal", season).unwrap_or(&Json::Null).arr();
    // (with a club or two missing the last groups have one less, and the ones there are still keep apart)
    let Some((step, sizes)) = steps.iter().rfind(|step| step.has("apart")).zip(sizes_for(sizes, list.len())) else { return 0 };
    let (needed, together) = (sizes.iter().sum::<usize>(), pots(file, season));
    let (places, mut groups) = (dealt(needed, &sizes, together), Vec::new());
    sizes.iter().fold(&places[..], |rest, size| {
        groups.push(&rest[..*size]);
        &rest[*size..]
    });
    let mut meets = vec![Vec::new(); needed];
    groups.iter().for_each(|g| g.iter().for_each(|v| meets[*v] = g.iter().copied().filter(|w| w != v).collect()));
    let place = |some: &[&[usize]], k: usize| some.iter().filter_map(|g| g.get(k).copied()).collect::<Vec<_>>();
    let pots: Vec<Vec<usize>> = groups.chunks(together).flat_map(|some| (0..some.iter().map(|g| g.len()).max().unwrap_or(0)).map(move |k| place(some, k))).collect();
    let rules = pairs::apart(step, &list[..needed].iter().map(|e| e.club).collect::<Vec<_>>(), world, &|_| u32::MAX);
    let (seats, left) = pairs::seat(&pots, &meets, &rules, None, &pairs::dice(world.random(pairs::FIRST)));
    let was = list[..needed].to_vec();
    seats.iter().enumerate().for_each(|(v, club)| list[v] = was[*club]);
    left
}

/// The divisions of the states a competition is of: a state league's own, or those of the leagues every source of a cup names (its
/// `section`, a state league and the places in it). Who takes a place left is a club of one of them. Empty for a competition of
/// the whole country, as one with a single source of all of it.
/// ponytail: a cup whose winner comes in says no state of its own; when there are only such sources the whole country is asked.
pub fn of_states(file: &Json, season: &Season, world: &dyn World) -> Vec<u32> {
    let by_state = |path: &str| value(file, path, season).and_then(Json::str) == Some("reserve_division");
    if by_state("table.club_field") || by_state("turnover.by") {
        return world.competition(file.get("id")).and_then(|own| world.state_of(own)).unwrap_or_default();
    }
    let named = |of: &Json| !of.is_null() && one_or_more(of).iter().all(|c| c.has("db") || c.str().is_some_and(|c| c != "none"));
    let mut out = Vec::new();
    for s in value(file, "entrants", season).unwrap_or(&Json::Null).arr().iter().filter(|s| in_year(s, season.year as i64)) {
        let s = if s.has("if_same_club") { s.get("if_same_club") } else { s };
        let (from, places) = (s.get("from"), s.get("places").arr().iter().filter_map(|side| Side::read(side.str()?)?.of).map(Json::from).collect::<Vec<_>>());
        let of = match [s.get("section"), from.get("divisions"), from].into_iter().find(|of| named(of)) {
            Some(of) => one_or_more(of),
            None if s.has("places") || from.is_null() && s.has("clubs") => &places[..],
            None => return Vec::new(),
        };
        for divisions in of.iter().filter_map(|c| world.state_of(world.competition(c)?)) {
            if divisions.is_empty() {
                return divisions;
            }
            out.extend(divisions);
        }
    }
    out
}

/// Everyone the file lets in, in the order they enter, and what was not as the file says. The clubs the competition asks
/// for (`table.clubs`, or its groups) and does not find come from the best ones of its nation still out, or of its state
/// ([`of_states`]), who enter first: a database with other clubs or another history still has the competition full. Between nations they are of its
/// confederation, first the ones of the countries with fewer than `OF_A_NATION` in it, and the clubs of a suspended nation stay out. The
/// ones a knockout has no room for stay out, the least known of its first round. With every source for other years there is no
/// edition in this one.
pub fn entrants(file: &Json, season: &Season, world: &dyn World) -> (Vec<Entrant>, Vec<String>) {
    let (mut list, mut notes): (Vec<Entrant>, Vec<String>) = (Vec::new(), Vec::new());
    let wanted = wanted(file, season);
    let rounds = knockout_rounds(file, season);
    let later = value(file, "stages.1", season).is_some(); // (a variant gives the stages it changes alone, by their place)
    // without `table.clubs` the count is of the first knockout, where the ones that wait for a later stage are not
    let of_rounds = later && rounds > 0 && value(file, "table.clubs", season).and_then(Json::int).is_none();
    let counted = |list: &[Entrant]| if of_rounds { list.iter().filter(|e| e.round < rounds).count() } else { list.len() };
    let nation = value(file, "identity.nation", season).and_then(Json::str).and_then(|n| world.nation(n));
    let year = season.year as i64;
    let mut refused: Vec<usize> = Vec::new(); // the ones a source leaves out by name do not come in for the places left either
    let of_years = value(file, "entrants", season).unwrap_or(&Json::Null).arr();
    if wanted.or_else(|| in_groups(file, season)).is_some() && !of_years.is_empty() && !of_years.iter().any(|s| in_year(s, year)) {
        return (list, vec![format!("no edition in {}: every source is for other years", year)]);
    }
    for mode in MODES {
        let how = value(file, &format!("class.modes.{}", mode), season).and_then(Json::str);
        if let Some(how) = how.filter(|how| *how != "champions_of") { // which the sources say
            notes.push(format!("the mode \"{}\": \"{}\" is not played from the file", mode, how));
        }
    }
    let seen = Seen::new(world, nation, value(file, "class.type", season).and_then(Json::str) == Some("league"));
    let world: &dyn World = &seen;
    let banned = |club: usize| nation.is_none() && world.suspended(club);
    let mut out_of_it = 0;
    // in a cup that marks its clubs the ones of another such cup are as good as in: a club is in one of them at a time
    let marks = |k: usize| {
        let mark = world.club(k).continental;
        mark != u32::MAX && Some(mark) != world.competition(file.get("id"))
    };
    let marked = !matches!(value(file, "mark", season), None | Some(Json::Null | Json::Bool(false)));
    let taken: Vec<Entrant> = (0..if marked { world.clubs() } else { 0 }).filter(|k| marks(*k)).map(|club| Entrant { club, class: 0, round: 0 }).collect();
    let mut same = false; // the last source found a club that was already in
    let sources = value(file, "entrants", season).unwrap_or(&Json::Null).arr();
    for (k, s) in sources.iter().enumerate() {
        if of_the_game(file, sources, k) {
            continue;
        }
        if s.get("from_year").int().is_some_and(|y| year < y) || s.get("until").int().is_some_and(|y| year > y) {
            continue;
        }
        let holds = holds(s, world, nation, &mut notes);
        // the place left by a club that already had one
        let (s, spare) = match s.get("if_same_club") {
            _ if !holds => continue,
            Json::Null => (s, false),
            _ if !same => continue,
            other => (other, true),
        };
        refused.extend(left_out(s, world));
        let other = s.get("class_if");
        let mut asked = s.clone();
        if let Some(n) = s.get("fill_to").int().filter(|_| !taken.is_empty()) {
            asked.set("fill_to", n + taken.len() as i64);
        }
        let (clubs, again) = found(&asked, world, Some(&[&list[..], &taken[..]].concat()), &mut notes);
        let (others, _) = found(other, world, Some(&[]), &mut notes);
        same = if spare { same && clubs.is_empty() } else { again };
        let class = |club: usize| {
            let s = if others.contains(&club) { other } else { s };
            let said = s.get("class");
            match said.get("drawn").int() {
                Some(n) => world.random(n.max(1) as usize) as u8,
                None if said.str() == Some("last_position") => world.club(club).last_position as u8,
                None if said.str() == Some("entry") => world.club(club).entry as u8, // the round the game's distribution gave it
                None => said.int().or(s.get("seed").int()).unwrap_or(0) as u8,
            }
        };
        let [round, drawn_to] = ["round", "one_drawn_to_round"].map(|m| {
            let round = s.get(m).int().unwrap_or(0).max(1) as usize - 1;
            if rounds > 0 && round >= rounds && later {
                return rounds; // it waits for a later stage
            }
            if round > 0 && round >= rounds {
                notes.push(format!("clubs for the round {} of {}", round + 1, rounds));
            }
            round.min(rounds.max(1) - 1)
        });
        let (front, before) = (yes(s, "in_front"), list.len());
        for club in clubs {
            if banned(club) {
                out_of_it += 1;
            } else if list.iter().all(|e| e.club != club) && wanted.is_none_or(|n| counted(&list) < n || of_rounds && round == rounds) {
                let entrant = Entrant { club, class: class(club), round };
                list.insert(if front { 0 } else { list.len() }, entrant);
                world.took(club, k as i32);
            }
        }
        let entered = list.len() - before;
        if s.has("one_drawn_to_round") && entered > 0 {
            // the drawn club changes places with the last one, and the last place waits
            let last = if front { entered } else { list.len() } - 1;
            list.swap(last, last - world.random(entered));
            list[last].round = drawn_to;
        }
        if yes(s, "mix") {
            let mut clubs: Vec<usize> = list.iter().map(|e| e.club).collect();
            world.order(&mut clubs, "drawn", None);
            list.sort_by_key(|e| clubs.iter().position(|k| *k == e.club));
        }
        if let Some(places) = s.get("sort_by_class").str().and_then(range) {
            let end = (*places.end()).clamp(0, list.len() as i64) as usize;
            let start = places.start().saturating_sub(1).clamp(0, end as i64) as usize;
            world.by_class(&mut list[start..end]);
        }
    }
    if out_of_it > 0 {
        notes.push(format!("{out_of_it} clubs of suspended nations stay out"));
    }
    if let Some(short) = wanted.or_else(|| in_groups(file, season)).and_then(|n| n.checked_sub(counted(&list))).filter(|n| *n > 0) {
        let confederation = value(file, "identity.confederation", season).and_then(Json::str).filter(|_| nation.is_none());
        let states = of_states(file, season, world);
        // a cup whose sources leave the second teams out does not fill its places with them
        let no_second = sources.iter().any(|s| one_or_more(s.get("exclude")).iter().any(|e| e.str() == Some("b_teams")));
        let here = |k: usize| !world.out(k) && (states.is_empty() || states.contains(&world.club(k).section)) && confederation.map_or(Some(world.club(k).nation) == nation && !(no_second && world.b_team(k)), |c| world.in_confederation(k, c) && !world.b_team(k));
        let mut out: Vec<usize> = world.rows().filter(|k| here(*k) && !banned(*k) && !refused.contains(k) && list.iter().chain(&taken).all(|e| e.club != *k)).collect();
        world.order(&mut out, "reputation", None);
        if confederation.is_some() {
            let mut of: Vec<u32> = list.iter().map(|e| world.club(e.club).nation).collect();
            let (some, more): (Vec<usize>, Vec<usize>) = out.into_iter().partition(|k| {
                let nation = world.club(*k).nation;
                of.push(nation);
                of.iter().filter(|n| **n == nation).count() <= OF_A_NATION
            });
            out = [some, more].concat();
        }
        out.truncate(short);
        notes.push(format!("{} of {} clubs by the file's sources, {} more by reputation", list.len(), list.len() + short, out.len()));
        // before the others, as the game's own cups have them; after them where some wait for a later stage, whose sides count
        // the clubs in the order of the file (`entrant:1`)
        let at = if rounds > 0 && list.iter().any(|e| e.round >= rounds) { list.len() } else { 0 };
        out.iter().for_each(|club| world.took(*club, -1));
        list.splice(at..at, out.into_iter().map(|club| Entrant { club, class: 0, round: 0 }));
    }
    // (with stages to come, the clubs that wait for them take no place of the first knockout)
    let playing = who_waits(file, season, list.clone()).0;
    if let Some(most) = Some(rounds).filter(|n| *n > 0).and_then(|n| bracket_to(knockout_winners(file, season), playing.len(), &waiting(&playing), n).err()) {
        let mut first: Vec<usize> = playing.iter().filter(|e| e.round == 0).map(|e| e.club).collect();
        world.order(&mut first, "reputation", None);
        let out = if most == 0 { Vec::new() } else { first.split_off(first.len().saturating_sub(playing.len() - most)) }; // (0: too few, `rounds::fit`)
        if !out.is_empty() {
            notes.push(format!("{} clubs and {} rounds, which hold {}: {} stay out", playing.len(), rounds, most, out.len()));
        }
        list.retain(|e| !out.contains(&e.club));
    }
    (list, notes)
}

/// Whether a source only says how the game gives the places of a cup: it comes after the clubs its yearly distribution put there
/// (`{"continental": <the cup itself>}`) and has what the hub does not know. It is for the game's code (`by_nation`).
pub fn of_the_game(file: &Json, sources: &[Json], k: usize) -> bool {
    given_out(file, &sources[..k]) && !not_understood(&sources[k]).is_empty()
}

/// Whether the clubs of a cup are the ones the game's yearly distribution put there (`{"continental": <the cup itself>}`), and
/// not the file's choice.
pub fn given_out(file: &Json, sources: &[Json]) -> bool {
    sources.iter().any(|s| s.get("from").is_null() && s.get("continental").str().is_some_and(|cup| file.get("id").str() == Some(cup)))
}

/// A place of the table of a country: the cup it gives (which of a list), and the round the club comes into, from 1.
pub type Given = Option<(usize, i64)>;

/// Gives some places, from 1, to a cup; one that is given goes to the first one that is not, but for the ones asked for with it.
fn give(given: &mut Vec<Given>, to: (usize, i64), places: &[usize], next: bool) {
    for place in places {
        let free = |k: &usize| given.get(*k).is_none_or(Option::is_none);
        let after = || (0..).find(|k| free(k) && !places.contains(&(k + 1)));
        if let Some(k) = Some(place - 1).filter(free).or_else(|| if next { after() } else { None }) {
            given.resize(given.len().max(k + 1), None);
            given[k] = Some(to);
        }
    }
}

/// Which cup each place of the table of a country gives, from the first one down: of `cups`, in the order they take their clubs.
/// `asks`: whether a source (`from`) is of this table. What goes to the winners of the country's cups is not here: who they are
/// the table does not know. Of a cup whose places the game's code gives out there is only how many (`own`).
pub fn given_by_the_table(cups: &[&Json], season: &Season, asks: &dyn Fn(&Json) -> bool, own: &dyn Fn(usize) -> usize) -> Vec<Given> {
    let mut given = Vec::new();
    for (cup, file) in cups.iter().enumerate() {
        let sources = value(file, "entrants", season).map_or(&[][..], Json::arr);
        if given_out(file, sources) {
            give(&mut given, (cup, 1), &vec![1; own(cup)], true);
            continue;
        }
        for s in sources.iter().filter(|s| in_year(s, season.year as i64) && !s.has("fill_to") && asks(s.get("from"))) {
            let placed = ["winner", "runner_up", "third"].iter().position(|m| yes(s, m)).map(|k| vec![k + 1]);
            let places = placed.unwrap_or_else(|| if s.has("positions") { (1..=64usize).filter(|n| place_in(s.get("positions"), *n as i64)).collect() } else { vec![1] });
            let next = one_or_more(s.get("repeat")).iter().any(|how| how.str() == Some("next_in_table"));
            give(&mut given, (cup, s.get("round").int().unwrap_or(1)), &places, next);
        }
    }
    given
}

/// How many clubs of a country fill a competition between nations before the others have as many.
const OF_A_NATION: usize = 4;

/// The rounds of the knockout a competition begins with (0 for another beginning), without the match for the third place.
fn knockout_rounds(file: &Json, season: &Season) -> usize {
    let said = |path: &str| value(file, path, season).unwrap_or(&Json::Null);
    let rounds = if said("stages.0.type").str() == Some("knockout") { said("stages.0.rounds").arr() } else { &[] };
    rounds.iter().filter(|r| r.get("name").int() != Some(THIRD_PLACE)).count()
}

/// How many win it: one of each tie of its last round.
fn knockout_winners(file: &Json, season: &Season) -> usize {
    let rounds = value(file, "stages.0.rounds", season).unwrap_or(&Json::Null).arr();
    rounds.iter().rfind(|r| r.get("name").int() != Some(THIRD_PLACE)).and_then(|r| r.at("teams.1").int()).filter(|n| *n > 0).map_or(1, |n| n as usize)
}

/// How many clubs play the knockout a competition begins with, when it asks for more (`table.clubs`) than its rounds take:
/// the first of the list of who enters. The others wait for a later stage.
fn first_stage(file: &Json, season: &Season) -> Option<usize> {
    let rounds = value(file, "stages.0.rounds", season).filter(|_| knockout_rounds(file, season) > 0)?.arr();
    let new = rounds.iter().try_fold(0i64, |all, r| all.checked_add(r.at("teams.2").int()?))?;
    let asked = value(file, "table.clubs", season).and_then(Json::int)?;
    (new > 0 && asked > new).then_some((new - come_later(file, season)).max(0) as usize)
}

/// How many clubs come into the rounds of that knockout from other competitions (`sides` of a round), which know them later.
fn come_later(file: &Json, season: &Season) -> i64 {
    value(file, "stages.0.rounds", season).unwrap_or(&Json::Null).arr().iter().map(|r| r.get("sides").arr().len() as i64).sum()
}

/// Who plays the knockout a competition begins with, and who waits for a later stage (`entrant:n`): the ones of a source
/// whose `round` comes after the last of it or, when no source says so, the ones it asks for (`table.clubs`) and its rounds
/// do not take, the last of the list.
pub fn who_waits(file: &Json, season: &Season, mut list: Vec<Entrant>) -> (Vec<Entrant>, Vec<Entrant>) {
    let rounds = knockout_rounds(file, season);
    if rounds > 0 && list.iter().any(|e| e.round >= rounds) {
        return list.into_iter().partition(|e| e.round < rounds);
    }
    let waits = list.split_off(first_stage(file, season).unwrap_or(list.len()).min(list.len()));
    (list, waits)
}

/// The clubs a competition asks for: its table's, or everyone who enters in a round of its knockout, but the ones that come
/// later from other competitions.
pub fn wanted(file: &Json, season: &Season) -> Option<usize> {
    let rounds = || value(file, "stages.0.rounds", season)?.arr().iter().try_fold(0i64, |all, r| all.checked_add(r.at("teams.2").int()?));
    value(file, "table.clubs", season).and_then(Json::int).or_else(rounds).map(|n| n - come_later(file, season)).filter(|n| *n > 0).map(|n| n as usize)
}

/// The clubs the groups a competition begins with take; more may enter, who wait for the knockout.
fn in_groups(file: &Json, season: &Season) -> Option<usize> {
    let of = |member: &str| value(file, &format!("stages.0.{member}"), season).unwrap_or(&Json::Null);
    let all = if of("size").arr().is_empty() { of("size").int()?.checked_mul(of("count").int()?) } else { of("size").arr().iter().map(Json::int).sum() };
    all.filter(|n| *n > 0 && of("type").str() == Some("groups")).map(|n| n as usize)
}

/// The numbers of each round of a knockout with `clubs` in `rounds` rounds (teams, ties, clubs that enter there, the
/// place of the first of them), `late[r]` of the clubs waiting for the round `r` (from 0). The rounds the clubs are too
/// few for go out: how many, from the first. `Err` with the most clubs the rounds hold.
pub fn bracket(clubs: usize, late: &[usize], rounds: usize) -> Result<(usize, Vec<[usize; 4]>), usize> {
    bracket_to(1, clubs, late, rounds)
}

/// The same for a knockout that so many clubs win, one of each tie of its last round (the play-offs of a qualifying competition).
pub fn bracket_to(winners: usize, clubs: usize, late: &[usize], rounds: usize) -> Result<(usize, Vec<[usize; 4]>), usize> {
    let late = |r: usize| late.get(r).copied().unwrap_or(0);
    // from the final back: a round has the winners of the one before and the ones who wait for it
    let mut teams = vec![2 * winners.max(1); rounds.max(1)];
    for r in (0..rounds.max(1) - 1).rev() {
        teams[r] = 2 * teams[r + 1].saturating_sub(late(r + 1));
    }
    for first in 0..rounds {
        let waiting: usize = (first + 1..rounds).map(late).sum();
        let free = clubs.saturating_sub(waiting); // everyone else enters in the first round or, for want of a rival, in the next
        if free > teams[first] {
            return Err(teams[first] + waiting);
        }
        if winners > 1 && first + 1 == rounds && free < teams[first] {
            return Err(0); // as many winners as that need a rival each
        }
        let next = teams[first] / 2; // the ties of the first round if it were full
        if first + 1 == rounds || free > next {
            let bye = if first + 1 == rounds { 0 } else { teams[first] - free };
            let mut out = Vec::new();
            let mut entered = 0;
            for r in first..rounds {
                let new = match r - first { 0 => free - bye, 1 => bye + late(r), _ => late(r) };
                out.push([teams[r] - if r == first { 2 * bye } else { 0 }, teams[r] / 2 - if r == first { bye } else { 0 }, new, if new > 0 { entered } else { 0 }]);
                entered += new;
            }
            return Ok((first, out));
        }
    }
    Err(0)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_shortage_is_shared_by_the_parallel_tables() {
        use super::shared;
        assert_eq!(shared(&[16, 16], 16), [8, 8]); // Morocco's third division
        assert_eq!(shared(&[14, 14, 14], 18), [6, 6, 6]); // Haiti's first
        assert_eq!(shared(&[12; 8], 32), [11, 11, 10, 0, 0, 0, 0, 0]); // Romania's third
        assert_eq!(shared(&[15, 15, 15], 31), [11, 10, 10]); // and no table of one club, as Slovakia's third had
        assert_eq!(shared(&[10, 10], 20), [10, 10]);
        assert_eq!(shared(&[10, 10], 3), [3, 0]);
    }

    use super::*;
    use crate::library::LIBRARY;
    use std::cell::RefCell;

    /// Clubs of two nations: `(nation, division, last division, last position)`; the reputation falls with the index. One
    /// of each ten is in the section of the second division, the second club plays in the Korean cup, the third is a B team,
    /// the fourth a second team; they are of three cities in turn. The numbers drawn are 0, 1, 2.. of so many as asked
    /// (`drawn`).
    struct Toy {
        clubs: Vec<(u32, u32, u32, i32)>,
        placed: Vec<(u32, u32, usize)>,
        kept: Vec<(u32, Vec<usize>)>,
        drawn: RefCell<Vec<usize>>,
        /// The suspended nation.
        out: Option<u32>,
        abroad: Vec<(usize, [Option<u32>; 2])>,
        /// The first row of the national teams, in a competition of them.
        teams: Option<usize>,
    }

    impl World for Toy {
        fn clubs(&self) -> usize {
            self.clubs.len()
        }
        fn rows(&self) -> Range<usize> {
            self.teams.unwrap_or(0)..self.clubs.len()
        }
        fn club(&self, k: usize) -> Club {
            let (nation, division, last_division, last_position) = self.clubs[k];
            let row = |of: u32, is: bool| if is { of } else { u32::MAX };
            Club { nation, division, section: row(2, k % 10 == 9), last_division, last_position, continental: row(1, k == 1), entry: if k == 1 { 4 } else { 0 } }
        }
        fn b_team(&self, club: usize) -> bool {
            club == 2
        }
        fn second_team(&self, club: usize) -> bool {
            club == 3
        }
        fn city(&self, club: usize) -> String {
            ["Seoul", "Seongnam", "Busan"][club % 3].to_string()
        }
        fn named(&self, club: &Json) -> Option<usize> {
            club.get("id").int().map(|n| n as usize).filter(|k| *k < self.clubs.len())
        }
        /// Four of its own, then the ones of the library and the names of a database, where nobody plays.
        fn competition(&self, of: &Json) -> Option<u32> {
            let own = ["kor_league", "kor_fa_cup", "second", "third"].iter().position(|n| Some(*n) == of.str().or(of.get("db").str())).map(|k| k as u32);
            own.or((of.get("db").str().is_some() || LIBRARY.iter().any(|(k, _)| Some(*k) == of.str())).then_some(99))
        }
        fn nation(&self, id: &str) -> Option<u32> {
            let own = ["kor", "jpn"].iter().position(|n| *n == id).map(|k| k as u32);
            let of_a_database = id.starts_with(|c: char| c.is_uppercase()); // by its name, where nobody plays
            own.or((of_a_database || LIBRARY.iter().any(|(k, _)| k.strip_prefix("nation:") == Some(id))).then_some(99))
        }
        /// Korea and then Japan in Asia; Korea's cup is the FA Cup, and Japan has none.
        fn ranked(&self, of: &str, place: usize) -> Option<u32> {
            (of == "afc" && (1..=2).contains(&place)).then_some(place as u32 - 1)
        }
        fn in_order(&self, nation: u32) -> Vec<usize> {
            let mut clubs: Vec<usize> = (0..self.clubs.len()).filter(|k| self.clubs[*k].0 == nation).collect();
            clubs.sort_by_key(|k| (self.clubs[*k].2, self.clubs[*k].3));
            clubs
        }
        fn role(&self, nation: u32, role: &str) -> Option<u32> {
            (nation == 0 && role == "nation.main_cup").then_some(1)
        }
        fn home(&self, competition: u32) -> Option<u32> {
            (competition < 4).then_some(0)
        }
        fn suspended(&self, club: usize) -> bool {
            self.out == Some(self.clubs[club].0)
        }
        fn abroad(&self) -> Vec<(usize, [Option<u32>; 2])> {
            self.abroad.clone()
        }
        /// Japan in the season, Korea two years later.
        fn hosts(&self, of: &Json) -> Vec<u32> {
            match (of.get("of").str(), of.get("years").int()) { (None, _) => vec![1], (Some("kor_fa_cup"), Some(2)) => vec![0], _ => Vec::new() }
        }
        /// The places of the Korean league alone.
        fn place(&self, side: &str) -> Option<usize> {
            Side::read(side).filter(|s| s.of == Some("kor_league")).map(|s| s.nth - 1)
        }
        fn in_confederation(&self, _club: usize, confederation: &str) -> bool {
            ["afc", "fifa"].contains(&confederation)
        }
        fn lower_divisions(&self, nation: u32) -> bool {
            nation == 1
        }
        fn plays(&self, competition: u32) -> bool {
            competition < 2
        }
        fn placed(&self, competition: u32, place: u32) -> Option<usize> {
            self.placed.iter().find(|p| (p.0, p.1) == (competition, place)).map(|p| p.2)
        }
        fn final_table(&self, competition: u32) -> Option<Vec<usize>> {
            self.kept.iter().find(|k| k.0 == competition).map(|k| k.1.clone())
        }
        fn random(&self, n: usize) -> usize {
            self.drawn.borrow_mut().push(n);
            (self.drawn.borrow().len() - 1) % n
        }
        fn order(&self, clubs: &mut Vec<usize>, by: &str, picks: Option<usize>) {
            match by {
                "position" => clubs.sort_by_key(|k| self.clubs[*k].3),
                "worst" => clubs.sort_by_key(|k| -self.clubs[*k].3),
                "last_season" => clubs.sort_by_key(|k| (self.clubs[*k].2, self.clubs[*k].3)),
                _ => clubs.sort(),
            }
            if (by == "drawn" || picks.is_some()) && !clubs.is_empty() {
                clubs.reverse();
                self.drawn.borrow_mut().push(clubs.len());
            }
        }
        fn by_class(&self, list: &mut [Entrant]) {
            list.sort_by_key(|e| std::cmp::Reverse(e.class));
        }
        /// The second division is a state's; the Korean cup is no league.
        fn state_of(&self, competition: u32) -> Option<Vec<u32>> {
            (competition != 1).then(|| if competition == 2 { vec![2] } else { Vec::new() })
        }
        /// The last season of the second division as a state's: the ones of its section from the last to the first, then the sixth club.
        fn state_place(&self, division: u32, club: usize) -> i32 {
            [39, 29, 19, 9, 5].iter().position(|k| division == 2 && *k == club).map_or(0, |k| k as i32 + 1)
        }
    }

    fn korea() -> Toy {
        // ten in the league, thirty in divisions nobody plays, five of Japan
        let mut clubs: Vec<_> = (0..10).map(|k| (0, 0, 0, k + 1)).collect();
        clubs.extend((0..30).map(|k| (0, if k % 2 == 0 { 2 } else { u32::MAX }, 2, k + 1)));
        clubs.extend((0..5).map(|_| (1, 9, 9, 1)));
        Toy { clubs, placed: vec![(0, 0, 3), (0, 1, 4), (1, 0, 3), (1, 1, 7)], kept: Vec::new(), drawn: RefCell::default(), out: None, abroad: vec![], teams: None }
    }

    fn file(text: &str) -> Json {
        Json::parse(text).unwrap()
    }

    fn library(id: &str) -> Json {
        file(LIBRARY.iter().find(|(k, _)| *k == id).unwrap().1)
    }

    fn who(file: &Json, year: i32, world: &Toy) -> (Vec<usize>, Vec<String>) {
        let (list, notes) = entrants(file, &Season { year, ..Season::default() }, world);
        (list.iter().map(|e| e.club).collect(), notes)
    }

    /// The places of a competition that is no club's division are the ones of the final table it kept.
    #[test]
    fn the_places_of_a_final_table() {
        let cup = |of: &str| file(&format!(r#"{{"entrants": [{{"from": "kor_fa_cup", {of}}}]}}"#));
        let world = Toy { kept: vec![(1, vec![12, 40, 5, 9])], ..korea() };
        let enter = |of: &str, world: &Toy| who(&cup(of), 2001, world).0;
        assert_eq!(enter(r#""positions": [3, 1]"#, &world), [5, 12]);
        assert_eq!(enter(r#""positions": "2..", "order": "worst""#, &world), [9, 5, 40]);
        assert_eq!(enter(r#""positions": "1..3", "count": 2"#, &world), [12, 40]);
        assert_eq!(enter(r#""winner": true"#, &world), [3], "who won it is in the history");
        assert_eq!(enter(r#""positions": [1]"#, &korea()), [], "nobody has the cup as the division");
    }

    #[test]
    fn the_korean_cups_of_the_library() {
        let world = korea();
        let (cup, notes) = who(&library("kor_fa_cup"), 2001, &world);
        assert_eq!((cup.len(), &cup[22..], notes.len()), (32, &(0..10).collect::<Vec<_>>()[..], 0));
        assert!(cup[..22].iter().all(|k| (10..40).contains(k)));
        assert_eq!(who(&library("kor_super_cup"), 2001, &world).0, [3, 7]); // the league winner won the cup too: its runner-up
        let world = Toy { placed: vec![(0, 0, 3), (1, 1, 7)], ..world };
        assert_eq!(who(&library("kor_super_cup"), 2001, &world).0, [3, 0]); // no cup winner on record: the first other club
    }

    #[test]
    fn the_sources() {
        let world = korea();
        let one = |s: &str| who(&file(&format!(r#"{{"identity": {{"nation": "kor"}}, "entrants": [{}]}}"#, s)), 2002, &world);
        assert_eq!(one(r#"{"from": "kor_league", "positions": "8.."}"#).0, [7, 8, 9]);
        assert_eq!(one(r#"{"from": "kor_league", "positions": "..2"}"#).0, [0, 1]);
        assert_eq!(one(r#"{"from": "kor_league", "positions": "3..4"}"#).0, [2, 3]);
        assert_eq!(one(r#"{"from": "kor_league", "positions": [3, 1], "last_season": true}"#).0, [2, 0]);
        assert_eq!(one(r#"{"from": "kor_league", "positions": "all", "exclude": "european", "max": 3}"#).0, [0, 2, 3]);
        assert_eq!(one(r#"{"from": {"nation": "jpn"}, "order": "drawn", "count": 2}"#).0, [44, 43]);
        assert_eq!(one(r#"{"from": {"nation": "kor", "divisions": ["second"]}, "order": "reverse", "count": 1}"#).0, [38]);
        assert_eq!(one(r#"{"clubs": [{"id": 5}, {"id": 99}]}, {"from": "kor_league", "fill_to": 3}"#).0, [5, 0, 1]);
        assert_eq!(one(r#"{"clubs": [{"id": 5}], "until": 2001}, {"clubs": [{"id": 6}], "from_year": 2002}"#).0, [6]);
        // only in a career that plays a competition, or in one that does not
        assert_eq!(one(r#"{"clubs": [{"id": 5}], "if": {"plays": "kor_fa_cup"}}, {"clubs": [{"id": 6}], "if": {"plays": "second"}}, {"clubs": [{"id": 7}], "if": {"not": {"plays": "second"}}}"#), (vec![5, 7], vec![]));
        // the clubs the game's own distribution put in the cup, and nobody by how it does that; a source of the file's own holds
        let own = file(r#"{"id": "kor_fa_cup", "identity": {"nation": "kor"}, "entrants": [{"continental": "kor_fa_cup"}, {"from": "kor_league", "slot": 6}, {"clubs": [{"id": 9}]}]}"#);
        assert_eq!(who(&own, 2002, &world), (vec![1, 9], vec![]));
        let (none, notes) = one(r#"{"from": "nothing"}, {"from": "kor_league", "order": "by name"}, {"from": {"nation": "kor", "divisions": "lowest"}}, {"count": 5}"#);
        assert_eq!((none.len(), notes.len()), (0, 4));
        // the class and the round go with the club
        let f = file(r#"{"stages": [{"type": "knockout", "rounds": [{}, {}, {}, {"name": 140}]}], "entrants": [{"from": "kor_league", "count": 1, "class": 2, "round": 3}, {"clubs": [{"id": 7}], "round": 4}]}"#);
        let (list, notes) = entrants(&f, &Season::default(), &world);
        assert_eq!((&list[..], waiting(&list), notes.len()), (&[Entrant { club: 0, class: 2, round: 2 }, Entrant { club: 7, class: 0, round: 2 }][..], vec![0, 0, 2], 1));
        // the ones the rounds have no room for: the least known of the first round
        let f = file(r#"{"stages": [{"type": "knockout", "rounds": [{}, {}, {}]}], "entrants": [{"from": "kor_league", "order": "reverse", "count": 9}, {"clubs": [{"id": 0}], "round": 2}]}"#);
        assert_eq!(who(&f, 2002, &world), ((1..7).rev().chain([0]).collect::<Vec<_>>(), vec!["10 clubs and 3 rounds, which hold 7: 3 stay out".to_string()]));
        // more clubs than the first knockout takes: they wait for a later stage, in the order of the list
        let f = file(r#"{"table": {"clubs": 6}, "stages": [{"type": "knockout", "rounds": [{"teams": [4, 2, 4, 0]}]}], "entrants": [{"from": "kor_league", "count": 6}]}"#);
        let (list, notes) = entrants(&f, &Season { year: 2002, ..Season::default() }, &world);
        let (play, wait) = who_waits(&f, &Season::default(), list);
        assert_eq!((play.iter().map(|e| e.club).collect::<Vec<_>>(), wait.iter().map(|e| e.club).collect::<Vec<_>>(), notes), (vec![0, 1, 2, 3], vec![4, 5], vec![]));
        // or the ones of a round after its last: they take no place of it, wherever they are in the list
        let f = file(r#"{"stages": [{"type": "knockout", "rounds": [{"teams": [4, 2, 4, 0]}]}, {"type": "groups"}], "entrants": [{"from": "kor_league", "count": 2, "round": 2}, {"from": "kor_league", "count": 5}]}"#);
        let (list, notes) = entrants(&f, &Season { year: 2002, ..Season::default() }, &world);
        let (play, wait) = who_waits(&f, &Season::default(), list);
        assert_eq!((play.iter().map(|e| e.club).collect::<Vec<_>>(), wait.iter().map(|e| e.club).collect::<Vec<_>>(), notes.len()), (vec![2, 3, 4, 5], vec![0, 1], 0));
        // in a year that changes one of the stages too
        let f = file(r#"{"stages": [{"type": "knockout", "rounds": [{"teams": [4, 2, 4, 0]}]}, {"type": "groups"}], "variants": [{"from": 2002, "stages": {"1": {"legs": 2}}}], "entrants": [{"from": "kor_league", "count": 2, "round": 2}, {"from": "kor_league", "count": 5}]}"#);
        let (again, notes) = entrants(&f, &Season { year: 2002, ..Season::default() }, &world);
        assert_eq!((again.iter().map(|e| (e.club, e.round)).collect::<Vec<_>>(), notes.len()), (vec![(0, 1), (1, 1), (2, 0), (3, 0), (4, 0), (5, 0)], 0));
        // and a place nobody has goes to one after them all, for the sides of the later stages count them (`entrant:1`)
        let f = file(r#"{"identity": {"nation": "kor"}, "table": {"clubs": 6}, "stages": [{"type": "knockout", "rounds": [{"teams": [4, 2, 4, 0]}]}, {"type": "groups"}], "entrants": [{"from": "kor_league", "count": 2, "round": 2}, {"from": "kor_league", "positions": "3..5"}]}"#);
        let (list, notes) = entrants(&f, &Season { year: 2002, ..Season::default() }, &world);
        assert_eq!((list.iter().map(|e| (e.club, e.round)).collect::<Vec<_>>(), notes.len()), (vec![(0, 1), (1, 1), (2, 0), (3, 0), (4, 0), (5, 0)], 1));
        // the ones the year's distribution put in a cup, whatever their division, and in which round of it
        assert_eq!((one(r#"{"continental": "kor_fa_cup"}"#).0, one(r#"{"continental": "kor_fa_cup", "entry": 4}"#).0, one(r#"{"continental": "kor_fa_cup", "entry": "..3"}"#).0), (vec![1], vec![1], vec![]));
        // the ones that come later from other cups are not asked for, nor made up
        let late = |teams: &str| {
            let cup = file(&format!(r#"{{"identity": {{"nation": "kor"}}, "stages": [{{"type": "knockout", "stage": -1, "rounds": [{{"teams": {teams}}}, {{"teams": [4, 2, 2, 4], "sides": ["uefa_cup:1"]}}, {{"teams": [2, 1, 0, 0]}}]}}], "entrants": [{{"from": "kor_league", "positions": [1, 2]}}]}}"#));
            (wanted(&cup, &Season::default()), entrants(&cup, &Season::default(), &world).0.len())
        };
        assert_eq!((late("[4, 2, 4, 0]"), late("null")), ((Some(5), 5), (None, 2)));
        // with that round for its class
        let (list, _) = entrants(&file(r#"{"entrants": [{"continental": "kor_fa_cup", "class": "entry"}]}"#), &Season::default(), &world);
        assert_eq!(list, [Entrant { club: 1, class: 4, round: 0 }]);
        // what is not understood is said
        assert_eq!(one(r#"{"from": "kor_league", "count": {"2001": 16, "other": 2}, "exclude": "cup_winner", "slot": 6}"#).1.len(), 3);
        // nobody twice, and the best of the nation for the places left, who enter first
        let f = file(r#"{"identity": {"nation": "kor"}, "table": {"clubs": 13}, "entrants": [{"from": "kor_league"}, {"from": "kor_league", "winner": true}]}"#);
        let (full, notes) = who(&f, 2002, &world);
        assert_eq!((&full[..4], full.len(), notes.len()), (&[10, 11, 12, 0][..], 13, 1));
        // no edition in a year no source is for
        let f = file(r#"{"identity": {"nation": "kor"}, "table": {"clubs": 13}, "entrants": [{"from": "kor_league", "from_year": 2003}]}"#);
        assert_eq!([2002, 2003].map(|year| { let (clubs, notes) = who(&f, year, &world); (clubs.len(), notes.len()) }), [(0, 1), (13, 1)]);
        // between nations, of the confederation: four of a country, the others when there is no more
        let of = |confederation: &str, clubs: i64| who(&file(&format!(r#"{{"identity": {{"confederation": "{confederation}"}}, "stages": [{{"type": "groups", "count": 2, "size": {clubs}}}], "entrants": [{{"from": "kor_league", "count": 1}}]}}"#)), 2002, &world).0;
        assert_eq!(of("afc", 4), [1, 3, 4, 40, 41, 42, 43, 0]);
        assert_eq!(of("fifa", 5), [1, 3, 4, 40, 41, 42, 43, 5, 6, 0]);
        // the clubs of a suspended nation play at home alone
        let world = Toy { out: Some(0), ..korea() };
        let sources = r#""entrants": [{"from": "kor_league", "count": 3}, {"from": {"nation": "jpn"}, "count": 2}]"#;
        let (cup, notes) = who(&file(&format!(r#"{{"identity": {{"confederation": "afc"}}, "stages": [{{"type": "groups", "count": 2, "size": 2}}], {sources}}}"#)), 2002, &world);
        assert_eq!((cup, notes[0].as_str()), (vec![42, 43, 40, 41], "3 clubs of suspended nations stay out"));
        assert_eq!(who(&file(&format!(r#"{{"identity": {{"nation": "kor"}}, {sources}}}"#)), 2002, &world), (vec![0, 1, 2, 40, 41], vec![]));
        // the third of the league is a club of Japan's in the rest: the fourth has its place in the cup and in the one between nations
        let world = Toy { abroad: vec![(2, [Some(1), Some(1)])], ..korea() };
        let enter = |head: &str| who(&file(&format!(r#"{{{head} "entrants": [{{"from": "kor_league", "positions": "2..3"}}]}}"#)), 2002, &world).0;
        assert_eq!((enter(r#""identity": {"nation": "kor"},"#), enter(r#""identity": {"confederation": "afc"},"#)), (vec![1, 3], vec![1, 3]));
        assert_eq!(enter(r#""identity": {"nation": "kor"}, "class": {"type": "league"},"#), [1, 2]);
        let of_japan = r#"{"identity": {"nation": "jpn"}, "entrants": [{"from": "kor_league", "positions": "3..3"}]}"#;
        assert_eq!(who(&file(of_japan), 2002, &world).0, [2]);
        assert_eq!(of("uefa", 4), [0]);
    }

    /// The places left in a competition of a state go to clubs of the state, or stay empty: every source names it; with one of the
    /// whole country they go to the country's.
    #[test]
    fn the_places_left_in_a_state() {
        let world = korea();
        let cup = |sources: &str| file(&format!(r#"{{"id": "cup", "identity": {{"nation": "kor"}}, "table": {{"clubs": 6}}, "entrants": [{sources}]}}"#));
        let two = r#"{"from": {"nation": "kor", "divisions": {"not": ["kor_league"]}}, "section": "second", "count": 2}"#;
        assert_eq!(who(&cup(two), 2002, &world), (vec![9, 39, 19, 29], vec!["2 of 6 clubs by the file's sources, 2 more by reputation".to_string()]));
        assert_eq!(who(&cup(&format!(r#"{two}, {{"from": "kor_league", "count": 1}}"#)), 2002, &world).0, [1, 2, 3, 19, 29, 0]);
        let states = |sources: &str| of_states(&cup(sources), &Season { year: 2002, ..Season::default() }, &world);
        for source in [r#""from": "second", "by": "reserve_division""#, r#""from": ["second"], "positions": [1]"#, r#""from": {"nation": "kor", "divisions": ["second"]}, "by": "reserve_division""#, r#""places": ["second:1"]"#,
            r#""if_same_club": {"from": "second", "positions": [2]}"#] {
            assert_eq!(states(&format!("{{{source}}}")), [2], "{source}");
            assert_eq!(states(&format!(r#"{{{source}}}, {{"clubs": [{{"id": 1}}]}}, {{"from": "kor_fa_cup", "winner": true}}, {{"from": {{"nation": "kor"}}, "until": 2001}}"#)), [2], "{source}");
            assert_eq!(states(&format!(r#"{{{source}}}, {{"from": {{"nation": "kor"}}, "count": 1}}"#)), [], "{source}");
        }
        for source in [r#""from": "kor_league""#, r#""from": {"nation": "kor"}, "section": {"not": "second"}"#, r#""from": "kor_fa_cup", "winner": true"#, r#""clubs": []"#, r#""places": ["kor_league:1"]"#, r#""continental": "kor_fa_cup""#] {
            assert_eq!(states(&format!("{{{source}}}")), [], "{source}");
        }
        // a league of the state itself
        let league = file(r#"{"id": "second", "identity": {"nation": "kor"}, "table": {"clubs": 5, "club_field": "reserve_division"}, "entrants": [{"clubs": [{"id": 5}]}]}"#);
        assert_eq!(who(&league, 2002, &world).0, [9, 19, 29, 39, 5]);
    }

    /// The condition of a line by itself, as the lists of clubs of a league ask it: the clubs of Korea with the second division as the
    /// section, or nobody in the third.
    #[test]
    fn the_condition_of_a_line() {
        let world = korea();
        let says = |what: &str, nation: u32| {
            let mut notes = Vec::new();
            (holds(&file(&format!(r#"{{"if": {what}, "clubs": ["x"]}}"#)), &world, Some(nation), &mut notes), notes.len())
        };
        let of = |section: &str| format!(r#"{{"from": {{"nation": "kor"}}, "section": {section}}}"#);
        assert_eq!((says(&of(r#""second""#), 0), says(&of(r#"["third"]"#), 0), says(&of(r#"["third", "second"]"#), 0)), ((true, 0), (false, 0), (true, 0)));
        let not = |what: String| format!(r#"{{"not": {what}}}"#);
        assert_eq!((says(&not(of(r#""second""#)), 0), says(&not(of(r#"["third"]"#)), 0)), ((false, 0), (true, 0)));
        assert_eq!((says(r#""lower_divisions_loaded""#, 0), says(r#""lower_divisions_loaded""#, 1), says("null", 0)), ((false, 0), (true, 0), (true, 0)));
        assert_eq!((says(r#"{"plays": "kor_fa_cup"}"#, 0), says(r#"{"not": {"plays": "kor_fa_cup"}}"#, 0), says(r#"{"from": "nothing"}"#, 0)), ((true, 0), (false, 0), (false, 1)));
    }

    /// By the country and the continent: a list of nations, all of a confederation, the ones a source of its own leaves out, so many of
    /// each country; and the national teams, which are rows of their own.
    #[test]
    fn nations_and_confederations() {
        let world = korea();
        let one = |s: &str| {
            let (clubs, notes) = who(&file(&format!(r#"{{"identity": {{"confederation": "afc"}}, "entrants": [{}]}}"#, s)), 2002, &world);
            assert_eq!(notes, Vec::<String>::new(), "{}", s);
            clubs
        };
        assert_eq!(one(r#"{"from": {"nation": ["jpn", "nowhere"]}, "count": 2}"#), [40, 41]);
        assert_eq!(one(r#"{"nations": ["jpn", "kor"], "count": 6}"#), [40, 41, 42, 43, 44, 0]);
        assert_eq!(one(r#"{"from": {"confederation": "afc"}, "order": "reverse", "count": 2}"#), [44, 43]);
        assert_eq!(one(r#"{"from": {"confederation": ["uefa"]}}"#), []);
        assert_eq!(one(r#"{"from": {"confederation": ["uefa", "afc"], "divisions": ["second"]}, "count": 1}"#), [10]);
        // so many of each country, with the ones already in
        assert_eq!(one(r#"{"from": {"confederation": "afc"}, "max_per_nation": 1}"#), [0, 40]);
        assert_eq!(one(r#"{"from": "kor_league", "winner": true}, {"from": {"confederation": "afc"}, "max_per_nation": 2, "count": 3}"#), [3, 0, 40, 41]);
        // who another source gives stays out, of the places left too
        assert_eq!(one(r#"{"from": "kor_league", "max": 3, "exclude": [{"clubs": [{"id": 0}]}, "b_teams", {"from": "kor_league", "winner": true}]}"#), [1, 4, 5]);
        let f = file(r#"{"identity": {"nation": "kor"}, "table": {"clubs": 3}, "entrants": [{"from": "kor_league", "max": 1, "exclude": {"clubs": [{"id": 0}, {"id": 2}]}}]}"#);
        assert_eq!(who(&f, 2002, &world).0, [3, 4, 1]);
        // a list in the place of a champion there is not: its first one still out
        assert_eq!(one(r#"{"nations": ["jpn"], "count": 1}, {"from": "second", "winner": true, "fallback": {"nations": ["jpn", "kor"]}}"#), [40, 41]);
        // the hosts of the edition, of another competition's so many years later, or somebody else when there is none
        assert_eq!(one(r#"{"hosts": true, "count": 2}"#), [40, 41]);
        assert_eq!(one(r#"{"hosts": {"of": "kor_fa_cup", "years": 2}, "count": 1}"#), [0]);
        assert_eq!(one(r#"{"from": {"confederation": "afc"}, "exclude": {"hosts": true}, "order": "reverse", "count": 1}"#), [39]);
        assert_eq!(one(r#"{"hosts": {"of": "third"}, "fallback": {"nations": ["jpn"]}, "count": 1}"#), [40]);
        assert_eq!(one(r#"{"hosts": {"of": "third"}}"#), []);
        // the places of other competitions, in the order of the file, and somebody else for the ones nobody has
        assert_eq!(one(r#"{"places": ["kor_league:3", "kor_league:1", "kor_league:3", "third:1"]}"#), [2, 0]);
        assert_eq!(one(r#"{"places": ["third:1"], "fallback": {"nations": ["jpn"]}, "count": 1}, {"places": ["stage:0:1"]}"#), [40]);
        assert_eq!(not_understood(&file(r#"{"places": ["table"]}"#)), ["places"]);
        // the ones the edition leaves out (the five of the host country), and not the ones of a list
        let left = |x: &str, of: &str| exempt(&file(&format!(r#"{{"identity": {{"confederation": "{of}"}}, "entrants": [{{"from": {{"confederation": "{of}"}}, "exclude": {x}}}]}}"#)), &Season::default(), &world);
        assert_eq!((left(r#"[{"hosts": true}, {"nations": ["kor"]}]"#, "afc"), left(r#"{"hosts": true}"#, "uefa"), left(r#"{"nations": ["kor"]}"#, "afc"), left("null", "afc")), (5, 0, 0, 0));
        // what is not understood of the one left out is said
        assert_eq!(not_understood(&file(r#"{"from": "kor_league", "exclude": [{"from": "second", "slot": 1}], "nations": 3, "max_per_nation": "one"}"#)).len(), 3);
        // the national teams, one of each country after the clubs
        let teams = Toy { teams: Some(40), ..korea() };
        assert_eq!(who(&file(r#"{"identity": {"confederation": "afc"}, "table": {"clubs": 5}, "entrants": [{"clubs": [{"id": 3}]}, {"from": "kor_league", "winner": true}, {"from": {"confederation": "afc"}, "order": "reverse", "count": 2}]}"#), 2002, &teams).0, [40, 41, 42, 44, 43]);
    }

    /// Who a source finds.
    #[test]
    fn the_clubs_of_a_source() {
        let world = korea();
        let one = |s: &str| {
            let (clubs, notes) = who(&file(&format!(r#"{{"identity": {{"nation": "kor"}}, "entrants": [{}]}}"#, s)), 2002, &world);
            assert_eq!(notes, Vec::<String>::new(), "{}", s);
            clubs
        };
        // came_from: the last division; "none", a list and the opposite
        assert_eq!(one(r#"{"from": {"nation": "kor"}, "came_from": "second", "count": 2}"#), [10, 11]);
        assert_eq!(one(r#"{"from": {"nation": "kor"}, "came_from": {"not": ["kor_league", "none"]}, "count": 2}"#), [10, 11]);
        assert_eq!(one(r#"{"from": "kor_league", "came_from": ["none", "second"]}"#), []);
        // section
        assert_eq!(one(r#"{"from": {"nation": "kor"}, "section": "second"}"#), [9, 19, 29, 39]);
        assert_eq!(one(r#"{"from": "kor_league", "section": "none", "positions": "9.."}"#), [8]);
        // continental
        assert_eq!(one(r#"{"from": "kor_league", "continental": ["kor_fa_cup"]}"#), [1]);
        // the city of the ground, by its name or its first letters
        assert_eq!(one(r#"{"from": "kor_league", "city": "Busan"}"#), [2, 5, 8]);
        assert_eq!(one(r#"{"from": "kor_league", "city": ["Seo*", "Bus"], "max": 5}"#), [0, 1, 3, 4, 6]);
        // exclude: the B teams, and more than one kind
        assert_eq!(one(r#"{"from": "kor_league", "exclude": "b_teams", "max": 3}"#), [0, 1, 3]);
        assert_eq!(one(r#"{"from": "kor_league", "exclude": ["b_teams", "european"], "max": 3}"#), [0, 3, 4]);
        // a competition with nobody: who the source falls back on, the best placed club still out for a champion
        assert_eq!(one(r#"{"from": "kor_league", "winner": true}, {"from": "second", "winner": true, "fallback": "kor_league"}"#), [3, 4]);
        assert_eq!(one(r#"{"from": "third", "positions": "all", "fallback": "kor_league", "count": 2}"#), [0, 1]);
        assert_eq!(one(r#"{"from": "kor_fa_cup", "winner": true, "fallback": "kor_league"}"#), [3]);
        assert_eq!(one(r#"{"from": "kor_league", "exclude": "second_teams", "positions": "3.."}"#), [2, 4, 5, 6, 7, 8, 9]);
        // "none" among the divisions, and all but some
        assert_eq!(one(r#"{"from": {"nation": "kor", "divisions": ["none"]}, "count": 2}"#), [11, 13]);
        assert_eq!(one(r#"{"from": {"nation": "kor", "divisions": {"not": ["kor_league", "none"]}}, "count": 2}"#), [10, 12]);
        // the named clubs in the file's order, or the ones of them the source finds, in the database's
        assert_eq!(one(r#"{"clubs": [{"id": 12}, {"id": 5}, {"id": 3}], "count": 2}"#), [12, 5]);
        assert_eq!(one(r#"{"clubs": [{"id": 12}, {"id": 5}, {"id": 3}], "from": "kor_league"}"#), [3, 5]);
        // read: the first ones the source finds, whatever the order after
        assert_eq!(one(r#"{"from": "kor_league", "read": 4, "order": "reverse", "count": 3}"#), [3, 2, 1]);
        assert_eq!(one(r#"{"from": {"nation": "kor"}, "order": "position", "count": 3}"#), [0, 10, 1]);
        assert_eq!(one(r#"{"from": {"nation": "kor"}, "order": "worst", "count": 3}"#), [39, 38, 37]);
        assert_eq!(one(r#"{"from": {"nation": "kor"}, "read": 12, "order": "last_season", "shuffle_best": 1, "count": 3}"#), [11, 10, 9]);
        // if: the nation has its lower divisions
        assert_eq!(one(r#"{"from": "kor_league", "if": "lower_divisions_loaded"}, {"clubs": [{"id": 7}]}"#), [7]);
        assert_eq!(who(&file(r#"{"identity": {"nation": "jpn"}, "entrants": [{"clubs": [{"id": 41}], "if": "lower_divisions_loaded"}]}"#), 2002, &world).0, [41]);
        // if: another source finds a club, or finds none; here the winner of the league, who was the fourth in the last one
        let winner = |positions: &str| format!(r#"{{"from": "kor_league", "winner": true, "positions": "{}"}}"#, positions);
        assert_eq!((one(&winner("..3")), one(&winner("..4"))), (vec![], vec![3]));
        let either = |of: &str| one(&format!(r#"{{"from": "kor_league", "max": 1, "if": {{"not": {}}}}}, {{"clubs": [{{"id": 7}}], "if": {}}}"#, of, of));
        assert_eq!((either(&winner("..3")), either(&winner("..4"))), (vec![0], vec![7]));
        // if_same_club: only for a club that was already in
        let both = r#"{"from": "kor_league", "winner": true}, {"from": "kor_fa_cup", "winner": true}, {"if_same_club": {"from": "kor_fa_cup", "runner_up": true}}"#;
        assert_eq!((one(both), one(&both.replacen("winner", "runner_up", 1))), (vec![3, 7], vec![4, 3]));
        // what is not understood is said, in the sources of the other class and of the condition too
        let (_, notes) = who(&file(r#"{"entrants": [{"from": "kor_league", "read": "all", "exclude": ["b_teams", "cup_winner"], "if": "new", "class": {"drawn": "0..19"},
            "sort_by_class": true, "mix": 1, "class_if": {"from": "kor_fa_cup", "winner": true, "class": "first", "by": 2}}, {"from": "kor_league", "came_from": "nowhere"},
            {"from": "kor_league", "city": 2, "if": {"from": "kor_league", "by": 2}}]}"#), 2002, &world);
        assert_eq!(notes.len(), 11, "{:?}", notes);
        // and the modes only the game's code of a cup does
        let (_, notes) = who(&file(r#"{"class": {"modes": {"sections": "north_south", "entrants": "champions_of", "home": "lower_division_at_home"}}}"#), 2002, &world);
        assert_eq!(notes.len(), 1, "{:?}", notes);
        // a club the database closed keeps the division it had, and has no country: it enters by its name alone
        let mut world = korea();
        world.clubs[1].0 = u32::MAX;
        let closed = |s: &str| who(&file(&format!(r#"{{"entrants": [{s}]}}"#)), 2002, &world).0;
        assert_eq!((closed(r#"{"from": "kor_league", "count": 2}"#), closed(r#"{"clubs": [{"id": 1}]}"#)), (vec![0, 2], vec![1]));
    }

    /// Sixteen clubs drawn into eight ties: the two of each group in opposite halves of the bracket, each club of its pot; no two of a
    /// state in a tie as well; and three of a state, as far apart as they can be.
    #[test]
    fn opposite_halves() {
        let world = korea(); // (the clubs 9, 19, 29 and 39 are of one state)
        let draw = |pots: &[&[usize]], said: &str| {
            let (mut pots, two): (Vec<Vec<usize>>, _) = (pots.iter().map(|p| p.to_vec()).collect(), pots.len() == 2);
            let left = pairs::separate(&mut pots, &file(said), &|place| if two { place } else { place / 2 }, &world, &|club| club as u32 / 2);
            (if two { pots[0].iter().zip(&pots[1]).map(|(a, b)| [*a, *b]).collect() } else { pots[0].chunks(2).map(|tie| [tie[0], tie[1]]).collect::<Vec<_>>() }, left)
        };
        let half = |ties: &[[usize; 2]], club: usize| ties.iter().position(|tie| tie.contains(&club)).unwrap() / (ties.len() / 2);
        let (first, second) = ([0, 2, 4, 6, 8, 18, 28, 38], [1, 3, 5, 7, 9, 19, 29, 39]);
        let all = [9, 19, 29, 39, 8, 18, 28, 38, 0, 1, 2, 3, 4, 5, 6, 7];
        for _ in 0..40 {
            let (ties, left) = draw(&[&first, &second], r#"{"halves": ["group"]}"#);
            assert!(left == 0 && ties.iter().all(|[a, b]| a % 2 == 0 && b % 2 == 1) && first.iter().all(|c| half(&ties, *c) != half(&ties, c + 1)), "{ties:?}");
            let (ties, left) = draw(&[&all], r#"{"halves": ["group"], "apart": ["state"]}"#);
            assert!(left == 0 && ties.iter().all(|[a, b]| a % 10 != 9 || b % 10 != 9) && first.iter().all(|c| half(&ties, *c) != half(&ties, c + 1)), "{ties:?}");
            let (ties, left) = draw(&[&[9, 19, 29, 11, 13, 15, 17, 21]], r#"{"halves": ["state"]}"#);
            assert!(left > 0 && [1, 2].contains(&[9, 19, 29].iter().filter(|c| half(&ties, **c) == 0).count()), "{ties:?}");
        }
        assert_eq!(draw(&[&all], r#"{"most": {"default": 1}}"#).0.concat(), all, "nothing asked: as they came");
    }

    /// The clubs of a state's division, by their places in its last season; and a draw by reputation.
    #[test]
    fn a_state_and_a_weighted_draw() {
        let one = |s: &str| {
            let (clubs, notes) = who(&file(&format!(r#"{{"identity": {{"nation": "kor"}}, "entrants": [{}]}}"#, s)), 2002, &korea());
            assert_eq!(notes, Vec::<String>::new(), "{}", s);
            clubs
        };
        let state = |rest: &str| one(&format!(r#"{{"from": "second", "by": "reserve_division"{rest}}}"#));
        assert_eq!((state(""), state(r#", "order": "position", "count": 2"#)), (vec![9, 19, 29, 39], vec![39, 29]));
        assert_eq!((state(r#", "positions": [3, 4]"#), state(r#", "positions": "2..3""#)), (vec![19, 9], vec![19, 29]));
        assert_eq!(state(r#", "last_season": true, "positions": "4..""#), [5, 9], "the one that has left it too");
        assert_eq!(one(r#"{"from": "second", "by": "division", "count": 1}"#), [10]);
        // each club as good as the next: the first number is 0, then 1, 2
        assert_eq!(one(r#"{"from": "kor_league", "order": "drawn", "weighted": true, "count": 3}"#), [0, 2, 4]);
        assert_eq!(one(r#"{"from": ["kor_league", "second"], "order": "drawn", "weighted": true, "read": 12, "count_each": 1}"#).len(), 2);
    }

    /// The places by the ranking of the countries, and who takes the ones of the clubs that are in already.
    #[test]
    fn the_places_by_the_ranking() {
        let world = korea();
        let one = |s: &str| who(&file(&format!(r#"{{"entrants": [{}]}}"#, s)), 2002, &world);
        assert_eq!(one(r#"{"from": {"rank": [1, 2], "of": "afc"}, "positions": [1, 2]}"#), (vec![0, 1, 40, 41], vec![]));
        assert_eq!(one(r#"{"from": {"rank": [2, 9], "of": "afc"}}"#), (vec![40], vec![])); // the first of each, and no more countries than there are
        assert_eq!(one(r#"{"from": {"rank": [1, 2], "of": "afc"}, "positions": "2..3", "count": 3}"#).0, [1, 2, 41]);
        assert_eq!(one(r#"{"from": {"rank": [1, 2], "of": "uefa"}}"#), (vec![], vec![]));
        // the winner of the cup of each country; one that is in gives its place to the runner-up or to the next of the table, as one of a country without a cup
        assert_eq!(one(r#"{"from": {"rank": [1, 2], "of": "afc", "role": "nation.main_cup"}, "winner": true}"#).0, [3]);
        assert_eq!(one(r#"{"clubs": [{"id": 3}]}, {"from": {"rank": [1, 2], "of": "afc", "role": "nation.main_cup"}, "winner": true, "repeat": "next_in_table"}"#).0, [3, 0, 40]);
        assert_eq!(one(r#"{"clubs": [{"id": 3}]}, {"from": {"rank": [1, 1], "of": "afc", "role": "nation.main_cup"}, "winner": true, "repeat": ["runner_up", "next_in_table"]}"#).0, [3, 7]);
        assert_eq!(one(r#"{"clubs": [{"id": 3}, {"id": 7}]}, {"from": {"rank": [1, 1], "of": "afc", "role": "nation.main_cup"}, "winner": true, "repeat": ["runner_up", "next_in_table"]}"#).0, [3, 7, 0]);
        // the holder has the second place of its country: the next one comes in, and a place asked for by itself is not the next
        assert_eq!(one(r#"{"clubs": [{"id": 1}]}, {"from": {"rank": [1, 1], "of": "afc"}, "positions": [1, 2, 3], "repeat": "next_in_table"}"#).0, [1, 0, 3, 2]);
        // a country out of the count; in another order, and so many of them
        assert_eq!(one(r#"{"from": {"rank": [1, 1], "of": "afc", "without": ["kor", "nobody"]}, "positions": "1..2"}"#).0, [40, 41]);
        assert_eq!(one(r#"{"from": {"rank": [1, 2], "of": "afc"}, "positions": [2, 1], "order": "worst", "count": 3}"#).0, [1, 0, 40]);
        // the same of one competition; the winner of a cup of no country (`third`) gives its place to the next of its own
        assert_eq!(one(r#"{"clubs": [{"id": 3}]}, {"from": "kor_fa_cup", "winner": true, "repeat": "runner_up"}"#), (vec![3, 7], vec![]));
        assert_eq!(one(r#"{"clubs": [{"id": 1}]}, {"from": "kor_league", "positions": [1, 2], "repeat": "next_in_table"}"#), (vec![1, 0, 2], vec![]));
        assert_eq!(one(r#"{"clubs": [{"id": 1}]}, {"from": "kor_league", "positions": "1..2", "repeat": "next_in_table"}"#), (vec![1, 0, 2], vec![]));
        let abroad = Toy { placed: vec![(99, 0, 41)], ..korea() };
        assert_eq!(who(&file(r#"{"entrants": [{"clubs": [{"id": 41}]}, {"from": "uefa_cup", "winner": true, "repeat": "next_in_table"}]}"#), 2002, &abroad).0, [41, 40]);
        assert_eq!(one(r#"{"clubs": [{"id": 3}]}, {"from": "kor_fa_cup", "winner": true, "repeat": "place_lost"}"#).1.len(), 1);
        // what does not say a ranking, or the winner of nothing
        for wrong in [r#"{"from": {"rank": [4], "of": "afc"}}"#, r#"{"from": {"rank": [0, 4], "of": "afc"}}"#, r#"{"from": {"rank": [1, 2], "of": "afc"}, "winner": true}"#, r#"{"from": {"rank": [1, 2], "of": "afc", "role": "nation.main_cup"}}"#] {
            assert_eq!((one(wrong).0.len(), one(wrong).1.len()), (0, 1), "{wrong}");
        }
    }

    /// A cup that marks its clubs takes none of another one's, for a place of its own or for the ones left: the second club is
    /// in the Korean cup.
    #[test]
    fn one_continental_cup_at_a_time() {
        let world = korea();
        let of = |mark: &str, s: &str| who(&file(&format!(r#"{{"id": "kor_league", {mark} "identity": {{"nation": "kor"}}, "table": {{"clubs": 4}}, "entrants": [{s}]}}"#)), 2002, &world).0;
        let first = r#"{"from": "kor_league", "positions": [1, 2]}"#;
        assert_eq!((of("", first), of(r#""mark": true,"#, first)), (vec![2, 3, 0, 1], vec![2, 3, 4, 0]));
        assert_eq!(of(r#""mark": "season","#, r#"{"from": "kor_league", "positions": [1, 2], "repeat": "next_in_table"}, {"from": "kor_league", "fill_to": 4}"#), [0, 2, 3, 4]);
    }

    /// Every source of the library's cups is understood, but in the cups whose clubs only the game's code can find; and the
    /// clubs that enter from the third round on are said, when any are, or the rounds would be counted again (`rounds::fit`).
    /// The places of a country's table in the cups of the catalogue of 2026: Brazil's (second of the ranking or first), England's,
    /// and the ones of a cup that the game's code gives out.
    #[test]
    fn the_places_the_table_gives() {
        let cup = |path: &str| Json::parse(&std::fs::read_to_string(format!("{}/../central/catalogo/{path}.json", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap();
        let of = |cups: &[&Json], rank: i64, country: &str, year: i32| {
            let asks = |from: &Json| {
                let without = from.get("without").arr().iter().any(|n| n.str() == Some(country));
                let role = from.get("role").str().is_none_or(|r| r == "nation.top_league");
                from.has("rank") && role && !without && from.at("rank.0").int() <= Some(rank) && Some(rank) <= from.at("rank.1").int()
            };
            given_by_the_table(cups, &Season { year, ..Season::default() }, &asks, &|_| 3)
        };
        let (libertadores, sudamericana) = (cup("conmebol/2026/conmebol_libertadores"), cup("conmebol/2026/conmebol_sudamericana"));
        let brazil = of(&[&libertadores, &sudamericana], 1, "Brazil", 2027);
        assert_eq!(brazil, [vec![Some((0, 4)); 4], vec![Some((0, 2))], vec![Some((1, 2)); 6]].concat(), "four in the groups, one before them, six in the other cup");
        let (champions, europa, conference) = (cup("uefa/2026/uefa_champions_league"), cup("uefa/2026/uefa_cup"), cup("uefa/2026/uefa_conference_league"));
        let count = |given: Vec<Given>| [0, 1, 2].map(|k| given.iter().flatten().filter(|g| g.0 == k).count());
        assert_eq!(count(of(&[&champions, &europa, &conference], 1, "England", 2027)), [5, 1, 0], "the first two countries have one more");
        assert_eq!(count(of(&[&champions, &europa, &conference], 7, "Portugal", 2027)), [2, 1, 1]);
        // a hole stays a hole, and a cup the game gives out takes the next ones
        let holes = file(r#"{"entrants": [{"from": {"rank": [1, 9]}, "positions": [2]}, {"from": {"rank": [1, 9]}, "positions": [2]}]}"#);
        assert_eq!(of(&[&holes, &library("uefa_cup")], 1, "x", 2003), [Some((1, 1)), Some((0, 1)), Some((1, 1)), Some((1, 1))]);
    }

    #[test]
    fn the_library_is_understood() {
        let world = korea();
        let counts = |note: &String| note.contains("more by reputation") || note.contains("stay out");
        let mut odd = Vec::new();
        for (id, text) in LIBRARY {
            let f = file(text);
            let class = f.at("class.type").str().unwrap_or("");
            if !["cup", "super_cup", "group_cup", "all_star"].contains(&class) { continue }
            if ![2001, 2002].iter().all(|year| who(&f, *year, &world).1.iter().all(counts)) {
                odd.push(*id);
            } else if ["cup", "super_cup"].contains(&class) {
                let said: Vec<i64> = f.get("entrants").arr().iter().flat_map(|s| [s.get("round").int(), s.get("one_drawn_to_round").int()]).flatten().collect();
                for (r, round) in f.at("stages.0.rounds").arr().iter().enumerate().skip(2) {
                    assert!(round.at("teams.2").int() == Some(0) || said.is_empty() || said.contains(&(r as i64 + 1)) || round.has("sides"), "{}: nobody waits for the round {}", id, r + 1);
                }
            }
        }
        assert_eq!(odd, ["bra_champ_cup", "bra_cup", "eng_auto_cup", "eng_cc_cup", "eng_fa_cup", "hol_cup", "ita_c_cup", "ita_cup", "sco_lge_cup", "swe_cup", "usa_mls_all_stars"]);
    }

    /// The order the groups take the entrants from, and who falls in each group.
    #[test]
    fn the_deal() {
        let world = korea();
        let entered = |n: usize| (0..n).map(|k| Entrant { club: k, class: (k % 3) as u8, round: 0 }).collect::<Vec<_>>();
        let order = |n: usize, steps: &str| {
            let mut list = entered(n);
            let f = file(&format!(r#"{{"deal": [{}]}}"#, steps));
            let notes = deal(&f, &Season::default(), &world, &mut list);
            (list.iter().map(|e| e.club).collect::<Vec<_>>(), pots(&f, &Season::default()), notes)
        };
        // ten clubs in two groups filled together: the odd places and the even ones, as the Korean League Cup's
        assert_eq!(order(10, r#"{"pots": 2}"#), ((0..10).collect(), 2, vec![]));
        assert_eq!(dealt(10, &[5, 5], 2), [0, 2, 4, 6, 8, 1, 3, 5, 7, 9]);
        assert_eq!(dealt(10, &[5, 5], 1), (0..10).collect::<Vec<_>>());
        // twelve, four of them in no group; and too few for the groups
        assert_eq!(dealt(12, &[4, 4], 2), [0, 2, 4, 6, 1, 3, 5, 7, 8, 9, 10, 11]);
        assert_eq!(dealt(5, &[3, 3, 3], 3), [0, 3, 1, 4, 2]);
        // groups of two sizes: a full one is passed over
        assert_eq!(dealt(9, &[2, 3, 4], 3), [0, 3, 1, 4, 6, 2, 5, 7, 8]);
        // a club or more too few: the last of the biggest groups go without one
        assert_eq!(sizes_for(&[4, 4, 4], 12), Some(vec![4, 4, 4]));
        assert_eq!(sizes_for(&[4, 4, 4], 10), Some(vec![4, 3, 3]));
        assert_eq!(sizes_for(&[6, 6, 6, 5, 5], 26), Some(vec![6, 5, 5, 5, 5]));
        assert_eq!(sizes_for(&[3, 3, 4, 4, 3], 16), Some(vec![3, 3, 4, 3, 3]));
        assert_eq!((sizes_for(&[3, 3], 4), sizes_for(&[3, 3], 3), sizes_for(&[], 5)), (Some(vec![2, 2]), None, Some(vec![])));
        // 48 clubs: the best two of each group of twelve from the seeds, the rest drawn eight by eight
        let (list, pots, notes) = order(48, r#"{"sort": "latitude"}, {"entries": [9, 48], "shuffle_each": 8}, {"entries": [1, 8], "shuffle": true}, {"pots": 8}"#);
        assert_eq!((&list[..9], &list[40..42], pots, notes.len()), (&[7, 6, 5, 4, 3, 2, 1, 0, 15][..], &[47, 46][..], 8, 0));
        let groups: Vec<usize> = dealt(48, &[6; 8], pots).iter().map(|k| list[*k]).collect();
        assert_eq!((&groups[..6], &groups[42..]), (&[7, 15, 23, 31, 39, 47][..], &[0, 8, 16, 24, 32, 40][..]));
        assert_eq!(order(6, r#"{"sort": "class"}"#).0, [2, 5, 1, 4, 0, 3]);
        // places there are not, and what no step is
        assert_eq!(order(4, r#"{"entries": [9, 2], "shuffle": true}, {"entries": [3, 99], "shuffle": true}"#).0, [0, 1, 3, 2]);
        assert_eq!(order(4, r#"{"sort": "name"}, {"pots": 0}, {"by": 3}"#).2.len(), 3);
    }

    /// Clubs of one country in different groups, and so many of a confederation in each.
    #[test]
    fn the_deal_that_keeps_apart() {
        // four of Korea among twelve, in the order of the pots: 0, 3, 6 and 9 are together in four groups filled one by one
        let mut world = korea();
        world.clubs = (0..12).map(|k| (if k % 3 == 0 { 0 } else { 1 + k }, 9, 9, 1)).collect();
        let entered = || (0..12).map(|k| Entrant { club: k, class: k as u8, round: 0 }).collect::<Vec<_>>();
        let groups = |steps: &str, sizes: &[usize]| {
            let (f, mut list) = (file(&format!(r#"{{"deal": [{steps}]}}"#)), entered());
            assert_eq!(deal(&f, &Season::default(), &world, &mut list), Vec::<String>::new());
            let left = keep_apart(&f, &Season::default(), &world, &mut list, sizes);
            assert!(list.iter().all(|e| e.club == e.class as usize), "the class goes with the club");
            let places = dealt(list.len(), sizes, pots(&f, &Season::default()));
            (places.iter().map(|k| list[*k].club).collect::<Vec<_>>(), left)
        };
        let of_korea = |g: &[usize]| g.iter().filter(|k| **k % 3 == 0).count();
        let (four, left) = groups(r#"{"pots": 4, "apart": ["nation"]}"#, &[3, 3, 3, 3]);
        assert!(left == 0 && four.chunks(3).all(|g| of_korea(g) == 1) && four.chunks(3).all(|g| g.iter().enumerate().all(|(pot, k)| k / 4 == pot)), "{four:?}");
        assert_eq!(groups(r#"{"pots": 4}"#, &[3, 3, 3, 3]), (vec![0, 4, 8, 1, 5, 9, 2, 6, 10, 3, 7, 11], 0));
        // three groups cannot hold the four of Korea apart, and two of them wait: the first two are apart
        assert!(groups(r#"{"pots": 3, "apart": ["nation"]}"#, &[4, 4, 4]).1 > 0);
        let (two, left) = groups(r#"{"pots": 2, "apart": ["nation"]}"#, &[3, 3]);
        assert!(left == 0 && of_korea(&two[..3]) == 1 && of_korea(&two[3..6]) == 1 && two[6..] == [6, 7, 8, 9, 10, 11], "{two:?}");
        // all of one confederation: as many in a group as `most` says
        assert_eq!((groups(r#"{"pots": 4, "apart": ["confederation"], "most": {"afc": 3, "default": 1}}"#, &[3, 3, 3, 3]).1, groups(r#"{"pots": 4, "apart": ["confederation"]}"#, &[3, 3, 3, 3]).1 > 0), (0, true));
        // four groups of four with twelve clubs: three in each, apart as well; and too few for the groups
        let (three, left) = groups(r#"{"pots": 4, "apart": ["nation"]}"#, &[4, 4, 4, 4]);
        assert!(left == 0 && three.chunks(3).all(|g| of_korea(g) == 1), "{three:?}");
        assert_eq!(groups(r#"{"pots": 4, "apart": ["nation"]}"#, &[2; 7]).1, 0, "nobody moves");
    }

    /// The order, the class and the round a source gives its clubs, and what it draws.
    #[test]
    fn the_places_of_a_source() {
        let rounds = r#""stages": [{"type": "knockout", "rounds": [{}, {}, {}, {}]}]"#;
        let one = |s: &str| {
            let world = korea();
            let (list, notes) = entrants(&file(&format!(r#"{{{}, "entrants": [{}]}}"#, rounds, s)), &Season::default(), &world);
            assert_eq!(notes, Vec::<String>::new(), "{}", s);
            (list.iter().map(|e| (e.club, e.class as i32, e.round)).collect::<Vec<_>>(), world.drawn.take())
        };
        let clubs = |s: &str| one(s).0.iter().map(|e| e.0).collect::<Vec<_>>();
        // count_each: so many of each division, the first ones or drawn: among the 12, until it is one of the division
        assert_eq!(clubs(r#"{"from": ["second", "kor_league"], "read": 12, "count_each": 1}"#), [10, 0]);
        assert_eq!(one(r#"{"from": ["second", "kor_league"], "read": 12, "count_each": 3, "order": "drawn"}"#), (vec![(10, 0, 0), (12, 0, 0), (0, 0, 0), (1, 0, 0), (2, 0, 0)], vec![12; 15]));
        // pots_of: each three in a row (the fake draw turns them round)
        assert_eq!(clubs(r#"{"from": "kor_league", "max": 7, "pots_of": 3}"#), [2, 1, 0, 5, 4, 3, 6]);
        // swaps: counted from the last
        assert_eq!(one(r#"{"clubs": [{"id": 9}]}, {"from": "kor_league", "max": 4, "swaps": 1}"#), (vec![(9, 0, 0), (0, 0, 0), (1, 0, 0), (3, 0, 0), (2, 0, 0)], vec![4, 4]));
        // shuffle_best: with none to enter the clubs are drawn all the same, but not when there is no room
        assert_eq!(one(r#"{"from": "kor_league", "max": 2}, {"from": "second", "shuffle_best": 1, "count": 0}"#), (vec![(0, 0, 0), (1, 0, 0)], vec![15]));
        assert_eq!(one(r#"{"from": "kor_league", "max": 2}, {"from": "second", "shuffle_best": 1, "fill_to": 2}"#), (vec![(0, 0, 0), (1, 0, 0)], vec![]));
        // in_front: one by one
        assert_eq!(clubs(r#"{"from": "kor_league", "max": 2}, {"from": "second", "max": 2, "in_front": true}"#), [12, 10, 0, 1]);
        // class: last season's place, a drawn one, and another one for the clubs of another source
        assert_eq!(one(r#"{"from": "kor_league", "max": 2, "class": "last_position"}"#), (vec![(0, 1, 0), (1, 2, 0)], vec![]));
        assert_eq!(one(r#"{"from": "kor_league", "max": 3, "class": {"drawn": 20}}"#), (vec![(0, 0, 0), (1, 1, 0), (2, 2, 0)], vec![20; 3]));
        assert_eq!(one(r#"{"from": "kor_league", "positions": "3..5", "class": 2, "class_if": {"from": "kor_fa_cup", "winner": true, "class": 1}}"#).0, [(2, 2, 0), (3, 1, 0), (4, 2, 0)]);
        // one_drawn_to_round: the last place waits, after the change with a drawn one
        assert_eq!(one(r#"{"clubs": [{"id": 8}], "class": {"drawn": 9}}, {"from": "kor_league", "max": 3, "round": 2, "one_drawn_to_round": 3}"#), (vec![(8, 0, 0), (0, 0, 1), (2, 0, 1), (1, 0, 2)], vec![9, 3]));
        assert_eq!(one(r#"{"clubs": [{"id": 8}]}, {"from": "kor_league", "max": 3, "one_drawn_to_round": 3, "in_front": true}"#), (vec![(2, 0, 0), (1, 0, 0), (0, 0, 2), (8, 0, 0)], vec![3]));
        // mix: everyone in so far, each with its class and its round
        assert_eq!(one(r#"{"from": "kor_league", "max": 2, "class": 1, "round": 2}, {"from": "second", "max": 1, "mix": true}, {"clubs": [{"id": 20}]}"#).0, [(10, 0, 0), (1, 1, 1), (0, 1, 1), (20, 0, 0)]);
        // sort_by_class: these places of everyone so far, the highest class first
        assert_eq!(one(r#"{"clubs": [{"id": 20}]}, {"from": "kor_league", "max": 4, "class": "last_position", "sort_by_class": "2..4"}"#).0, [(20, 0, 0), (2, 3, 0), (1, 2, 0), (0, 1, 0), (3, 4, 0)]);
        assert_eq!(clubs(r#"{"from": "kor_league", "max": 3, "class": "last_position", "sort_by_class": "all"}, {"from": "second", "max": 1, "class": 9, "sort_by_class": "8..12"}"#), [2, 1, 0, 10]);
    }

    /// Four win it: the ones too few wait for the last round, which has to be whole.
    #[test]
    fn a_bracket_that_several_win() {
        assert_eq!(bracket_to(4, 8, &[], 1), Ok((0, vec![[8, 4, 8, 0]])));
        assert_eq!(bracket_to(4, 14, &[], 2), Ok((0, vec![[12, 6, 12, 0], [8, 4, 2, 12]])));
        assert_eq!(bracket_to(4, 8, &[], 2), Ok((1, vec![[8, 4, 8, 0]])));
        assert_eq!((bracket_to(4, 7, &[], 1), bracket_to(4, 17, &[], 2)), (Err(0), Err(16)));
    }

    #[test]
    fn a_bracket_for_any_number_of_clubs() {
        assert_eq!(bracket(32, &[], 5), Ok((0, vec![[32, 16, 32, 0], [16, 8, 0, 0], [8, 4, 0, 0], [4, 2, 0, 0], [2, 1, 0, 0]])));
        assert_eq!(bracket(48, &[], 6).unwrap().1[..3], [[32, 16, 32, 0], [32, 16, 16, 32], [16, 8, 0, 0]]);
        assert_eq!(bracket(3, &[], 5), Ok((3, vec![[2, 1, 2, 0], [2, 1, 1, 2]])));
        assert_eq!(bracket(2, &[], 5), Ok((4, vec![[2, 1, 2, 0]])));
        assert_eq!(bracket(33, &[], 5), Err(32));
        // the English League Cup: 92 clubs in seven rounds, eight of them from the third on
        assert_eq!(bracket(92, &[0, 0, 8], 7).unwrap().1[..4], [[72, 36, 72, 0], [48, 24, 12, 72], [32, 16, 8, 84], [16, 8, 0, 0]]);
        // the Intertoto Cup: 60 clubs in five rounds, the last one of three finals
        assert_eq!(bracket_to(3, 60, &[0, 12, 8], 5), Ok((0, vec![[40, 20, 40, 0], [32, 16, 12, 40], [24, 12, 8, 52], [12, 6, 0, 0], [6, 3, 0, 0]])));
        assert_eq!((bracket_to(14, 28, &[], 1), bracket_to(14, 30, &[], 1), bracket_to(14, 26, &[], 1)), (Ok((0, vec![[28, 14, 28, 0]])), Err(28), Err(0)));
        // the UEFA Cup: 41 go through, and a pair of clubs plays one round before for each club over 82
        assert_eq!((bracket_to(41, 84, &[], 2), bracket_to(41, 82, &[], 2)), (Ok((0, vec![[4, 2, 4, 0], [82, 41, 80, 4]])), Ok((1, vec![[82, 41, 82, 0]]))));
        for rounds in 1..9 {
            for clubs in 2..=1usize << rounds {
                for late in [vec![], vec![0, 1], vec![0, 0, 3], vec![0, 2, 0, 5]] {
                    let waiting: usize = late.iter().take(rounds).sum();
                    let Ok((skip, numbers)) = bracket(clubs, &late, rounds) else { continue };
                    if clubs < waiting + 2 { continue }
                    assert_eq!(skip + numbers.len(), rounds);
                    assert_eq!(numbers.iter().map(|r| r[2]).sum::<usize>(), clubs, "{} clubs, {:?}, {} rounds: {:?}", clubs, late, rounds, numbers);
                    assert_eq!(numbers.last().unwrap()[..2], [2, 1]);
                    let mut winners = 0;
                    for r in &numbers {
                        assert_eq!((r[0], r[1]), (winners + r[2], r[0] / 2));
                        assert!(r[0] % 2 == 0 && r[0] > 0);
                        winners = r[1];
                    }
                }
            }
        }
    }

    /// The numbers of every knockout of the library are the ones a bracket gives for its clubs.
    #[test]
    fn the_library_enters_as_a_bracket() {
        let mut seen = 0;
        for (id, text) in LIBRARY.iter().filter(|(k, _)| !k.starts_with("nation")) {
            let f = file(text);
            if !matches!(f.at("class.type").str(), Some("cup" | "super_cup")) { continue }
            let rounds = f.at("stages.0.rounds").arr();
            let numbers: Option<Vec<[usize; 4]>> = rounds.iter().map(|r| {
                let n: Vec<usize> = r.get("teams").arr().iter().filter_map(|n| n.int()).map(|n| n as usize).collect();
                <[usize; 4]>::try_from(n).ok()
            }).collect();
            let Some(numbers) = numbers.filter(|n| !n.is_empty() && n.last().unwrap()[..2] == [2, 1]) else { continue };
            let late: Vec<usize> = numbers.iter().enumerate().map(|(r, n)| if r < 2 { 0 } else { n[2] }).collect();
            let clubs = numbers.iter().map(|n| n[2]).sum();
            let ours = bracket(clubs, &late, numbers.len());
            let strip = |v: &[[usize; 4]]| v.iter().map(|n| [n[0], n[1], n[2], if n[2] == 0 { 0 } else { n[3] }]).collect::<Vec<_>>();
            if ours.as_ref().map(|o| strip(&o.1)) != Ok(strip(&numbers)) {
                println!("{}: {:?} is not {:?}", id, numbers, ours);
            } else {
                seen += 1;
            }
        }
        assert!(seen > 25, "{}", seen);
    }
}
