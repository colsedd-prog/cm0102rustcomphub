//! Second teams by the file of their country (`b_teams`, docs/COMPETITION_FILES.md, 8.6): whose each one is, and
//! what follows from it in the leagues and the cups the hub plays. One never plays beside its first team nor above it, goes
//! down when its first team comes down to its division, and stays out of the cups; and a first team the database left out of
//! the leagues begins the career in the place of its second one. Without such a file the game's own pairs and rules hold.

use super::central_play::Play;
use super::central_turnover::{clubs, ladder_of, level_of, put, tables_of, Level};
use super::*;
use std::collections::HashMap;
use core::sync::atomic::Ordering::{Acquire, Release};
use std::sync::Mutex;

/// What the file of a country asks for: each of them is on unless the file turns it off.
#[derive(Clone, Copy)]
struct Rule {
    never_above: bool,
    falls: bool,
    out_of_cups: bool,
    takes_the_place: bool,
}

/// The pairs and the rules of the files in force: at the row of a club, the row of the other one of its pair and whether this is
/// the first team (as many as the pairs need); of a country, by its row, the rule.
#[derive(Default)]
struct Known {
    of: u64,
    partners: Vec<Option<(u32, bool)>>,
    rules: HashMap<u32, Rule>,
}

/// What the pairs are worked out from: the files, the names of the database, and how many clubs it has (when a new career
/// leaves some out, the others get other rows).
pub(crate) unsafe fn now() -> u64 {
    (central_store::generation() as u64) << 44 | (central_names::generation() as u64 & 0x3ff_ffff) << 18 | read_i32(G_CLUB_COUNT) as u64 & 0x3_ffff
}

// ponytail: the pairs of before stay in memory (some kilobytes for each career or save), a thread may be reading them
unsafe fn known() -> &'static Known {
    static KNOWN: core::sync::atomic::AtomicPtr<Known> = core::sync::atomic::AtomicPtr::new(core::ptr::null_mut());
    static BUILD: Mutex<()> = Mutex::new(());
    let now = now();
    let current = || KNOWN.load(Acquire).as_ref().filter(|k| k.of == now);
    if let Some(known) = current() {
        return known;
    }
    let _one = BUILD.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(known) = current() {
        return known;
    }
    let mut new = Known { of: now, ..Known::default() };
    for (key, file) in if central::any() { central_store::nations() } else { Vec::new() } {
        let said = file.get("b_teams");
        let Some(nation) = central::nation_row(&key["nation:".len()..]).filter(|_| !said.members().is_empty()) else { continue };
        let on = |member: &str| !said.has(member) || !said.get(member).is_null() && said.get(member).bool() != Some(false);
        new.rules.insert(nation, Rule { never_above: on("never_above"), falls: on("falls_with_first_team"), out_of_cups: said.get("in_cups").bool() != Some(true),
            takes_the_place: on("first_team_without_league_takes_the_place") });
        for pair in said.get("pairs").arr() {
            let rows: Vec<Option<u32>> = pair.arr().iter().map(|c| central_names::club(c, Some(nation))).collect();
            match rows[..] {
                [Some(first), Some(second)] if first != second && ![first, second].iter().any(|c| new.partners.get(*c as u32 as usize).is_some_and(Option::is_some)) => {
                    let most = first.max(second) as u32 + 1;
                    new.partners.resize(new.partners.len().max(most as usize), None);
                    new.partners[first as u32 as usize] = Some((second, true));
                    new.partners[second as u32 as usize] = Some((first, false));
                }
                _ => central::announce(format!("central: {}: b_teams: {} is no pair of clubs of this database", key, pair.text().split_whitespace().collect::<Vec<_>>().join(" "))),
            }
        }
    }
    let new: &'static Known = Box::leak(Box::new(new));
    KNOWN.store(new as *const Known as *mut Known, Release);
    new
}

/// The other club of a pair of the country's file, and whether `club` is the first team (`partner_club` asks before its own
/// pairs, which are of Spain, Germany and Portugal).
pub(crate) unsafe fn partner(club: Club) -> Option<(u32, bool)> {
    static ANY: AtomicBool = AtomicBool::new(false);
    static OF: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);
    // every question of the game about a club with a pair comes here: the files are looked at again only when they change
    let now = now();
    if OF.load(Relaxed) != now {
        ANY.store(!known().partners.is_empty(), Relaxed);
        OF.store(now, Relaxed);
    }
    if !ANY.load(Relaxed) {
        return None;
    }
    (*known().partners.get(read_u32(club.addr()) as u32 as usize)?).map(|(other, first)| (club_at(other as i32).addr(), first))
}

/// The first team of a second one; null for any other club. In the leagues and the cups a second team is one even where it is its club's
/// youth team too, with a squad of its own (option `youth_team_own_squad`: "PSV Eindhoven U21" plays in the second division).
pub(crate) unsafe fn first_team(club: Club) -> Club {
    let mut is_first = 0u32;
    let other = Club(opt_club_youth::own_pairs(|| exe::club_get_linked_b_team(club, &mut is_first, 1)));
    if is_first != 0 { Club(0) } else { other }
}

/// Whether a club is another's second team: by the pairs of the game and of the country's file, or by its name ("Ipswich Town U21", "Chicago Fire
/// FC II"), of which a database has more than the files say.
pub(crate) unsafe fn is_second(club: Club) -> bool {
    by_name().get(read_u32(club.addr()) as usize).copied() == Some(true) || !first_team(club).is_null()
}

/// The second teams by their names, at their rows.
unsafe fn by_name() -> std::sync::Arc<Vec<bool>> {
    static NAMED: Mutex<Option<(u64, std::sync::Arc<Vec<bool>>)>> = Mutex::new(None);
    let now = now();
    let mut named = NAMED.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, known)) = named.as_ref().filter(|n| n.0 == now) {
        return known.clone();
    }
    let count = (read_i32(G_CLUB_COUNT) - 2 * read_i32(G_NATION_COUNT)).max(0) as usize;
    let mut nations: HashMap<u32, Vec<cm0102_central::teams::Named>> = HashMap::new();
    for k in 0..count {
        let club = club_at(k as i32);
        nations.entry(club.nation().addr()).or_default().push((k, central_names::text(club.addr() + club::NAME), central_names::text(club.addr() + club::SHORT_NAME)));
    }
    let mut known = vec![false; count];
    nations.values().flat_map(|clubs| cm0102_central::teams::second_teams(clubs)).for_each(|k| known[k] = true);
    if central_check::on() {
        let alone: Vec<String> = (0..count).filter(|k| known[*k] && first_team(club_at(*k as i32)).is_null()).map(|k| central_names::text(club_at(k as i32).addr() + club::NAME)).collect();
        central::announce(format!("central second teams by their names alone ({}): {}", alone.len(), alone.join("; ")));
    }
    let known = std::sync::Arc::new(known);
    *named = Some((now, known.clone()));
    known
}

unsafe fn rule_of(club: Club) -> Option<Rule> {
    if club.nation().is_null() { None } else { known().rules.get(&read_u32(club.nation().addr())).copied() }
}

/// Whether the file of a country keeps its second teams below their first ones.
pub(crate) unsafe fn ruled(nation: u32) -> bool {
    nation != 0 && known().rules.get(&read_u32(nation)).is_some_and(|r| r.never_above)
}

/// Whether the cup of a country leaves its second teams out: by its file, and where the file of a country of the hub does not speak of them.
pub(crate) unsafe fn stay_out(play: &Play) -> bool {
    let nation = play.value("identity.nation").str().and_then(central::nation_row);
    let silent = || play.value("identity.nation").str().is_some_and(|n| central::edited(&format!("nation:{n}")));
    nation.is_some_and(|n| known().rules.get(&n).map_or_else(silent, |r| r.out_of_cups))
}

/// The countries, by the ids of their files, whose cups leave the second teams out: the hub plays those cups.
pub(crate) fn countries_out() -> Vec<&'static str> {
    central_store::nations().into_iter().filter(|(key, f)| central::edited(key) && !f.get("b_teams").members().is_empty() && f.at("b_teams.in_cups").bool() != Some(true)).map(|(key, _)| &key["nation:".len()..]).collect()
}

/// Whether a second team may not go up from the division of a league, its first one being less than two levels above.
pub(crate) unsafe fn held_back(club: Club, record: u32, play: &Play) -> bool {
    let first = first_team(club);
    if first.is_null() || !rule_of(club).is_some_and(|r| r.never_above) {
        return false;
    }
    let (_, levels) = ladder_of(record, play);
    levels.iter().position(|l| l.has(record)).is_some_and(|k| k > 0 && level_of(first, &levels).is_none_or(|first| first + 1 >= (k as u32)))
}

/// Whether a second team may not come into a division, its first one not being above it.
pub(crate) unsafe fn kept_out(club: Club, record: u32, play: &Play) -> bool {
    let first = first_team(club);
    if first.is_null() || !rule_of(club).is_some_and(|r| r.never_above) {
        return false;
    }
    let (_, levels) = ladder_of(record, play);
    levels.iter().position(|l| l.has(record)).is_some_and(|k| level_of(first, &levels).is_none_or(|first| first >= (k as u32)))
}

/// The rows of the tables of a level, each with its table.
unsafe fn rows(level: &Level) -> Vec<(League, u32)> {
    tables_of(level).into_iter().flat_map(|t| (0..t.club_count().max(0) as u32).map(move |k| (t, t.table() + k * league_table_row::SIZE))).collect()
}

/// Before the clubs of a ladder move, by the marks of its tables: a second team does not go up to where its first one will be,
/// and the next club does; when its first one comes down to its division it goes down too, and the best placed of the
/// relegated there stays. Both divisions hear of it.
pub(crate) unsafe fn mend_marks(levels: &[Level]) {
    let mark = |row: u32| read_u8(row + league_table_row::STATUS);
    let goes = |k: u32, row: u32| match mark(row) {
        3 => k + 1,
        0 | 5 if k > 0 => k - 1,
        _ => k,
    };
    // (a club of a season that ends in groups has a row in the first table too, which may say nothing of it)
    let mut to: HashMap<u32, u32> = HashMap::new();
    for (k, level) in levels.iter().enumerate() {
        for (_, row) in rows(level) {
            let place = to.entry(read_usize(row)).or_insert(k as u32);
            if *place == (k as u32) {
                *place = goes(k as u32, row);
            }
        }
    }
    let will_be = |club: Club| to.get(&club.addr()).copied().or_else(|| level_of(club, levels));
    for (k, level) in levels.iter().enumerate() {
        let all = rows(level);
        let mut forced: Vec<u32> = Vec::new();
        for (at, (table, row)) in all.iter().copied().enumerate() {
            let club = Club(read_usize(row));
            let first = first_team(club);
            let Some((rule, a)) = rule_of(club).filter(|_| !first.is_null()).and_then(|rule| Some((rule, will_be(first)?))) else { continue };
            let of_table = || all.iter().filter(|r| r.0.addr() == table.addr()).map(|r| r.1);
            if goes(k as u32, row) <= a && goes(k as u32, row) < (k as u32) && rule.never_above {
                write_u8(row + league_table_row::STATUS, 0xfc);
                if let Some(next) = of_table().find(|r| !matches!(mark(*r), 0 | 3 | 5 | 0xfc) && first_team(Club(read_usize(*r))).is_null()) {
                    write_u8(next + league_table_row::STATUS, 0);
                }
            }
            let last = !all[at + 1..].iter().any(|r| read_usize(r.1) == club.addr());
            // (one that won its place from below during the season is still of that level: it only does not come up, `feed`)
            if k <= (a as usize) && last && level_of(club, levels) == Some(k as u32) && to.get(&club.addr()).is_none_or(|own| *own <= a) && rule.falls {
                if let Some(best) = of_table().find(|r| mark(*r) == 3 && !forced.contains(r)) {
                    write_u8(best + league_table_row::STATUS, 0xfe);
                }
                write_u8(row + league_table_row::STATUS, 3);
                forced.push(row);
                exe::comp_send_promotion_relegation_override_news(table, first.division(), club, first, 1);
                linha(&format!("central: {} goes down from {} with its first team", central_mend::names(&[club.addr()]), central_mend::name_of(table.competition().addr())));
            }
        }
    }
}

/// The second teams that play beside their first one or above it, where the file of the country forbids it (`central_invariants`
/// looks): each with its first. (In the level nobody plays they are all together.)
pub(crate) unsafe fn beside(levels: &[Level], nation: u32) -> Vec<(u32, u32)> {
    if known().rules.is_empty() {
        return Vec::new();
    }
    clubs().filter(|c| c.nation().addr() == nation).filter_map(|club| {
        let first = first_team(club);
        let ruled = !first.is_null() && rule_of(club).is_some_and(|r| r.never_above);
        let (second, own) = (level_of(club, levels).filter(|_| ruled)?, level_of(first, levels)?);
        (second <= own && played(Some(second), levels)).then(|| (club.addr(), first.addr()))
    }).collect()
}

/// Whether a level is one of the leagues this career plays from their files.
unsafe fn played(level: Option<u32>, levels: &[Level]) -> bool {
    level.is_some_and(|k| levels[k as usize].records().into_iter().any(|r| central::class_of(r).is_some()))
}

/// Before a career starts: a first team that is in no league while its second one is takes its place, and the second one goes
/// where it was.
pub(crate) unsafe fn first_day(levels: &[Level], of_nation: &[Club]) {
    for club in of_nation {
        let first = first_team(*club);
        if first.is_null() || !rule_of(*club).is_some_and(|r| r.takes_the_place) || !played(level_of(*club, levels), levels) || played(level_of(first, levels), levels) {
            continue;
        }
        for field in [club::DIVISION, club::RESERVE_DIVISION] {
            let (a, b) = (first.addr() + field, club.addr() + field);
            let was = read_usize(a);
            write_usize(a, read_usize(b));
            write_usize(b, was);
        }
        linha(&format!("central: {} begins the career in the place of its second team in {}", central_mend::names(&[first.addr()]), central_mend::name_of(first.division().addr())));
    }
}

/// The second teams that are beside their first one or above it go to the level below that one, or out of the leagues; true
/// when any did: the numbers of clubs are to be made right again (`central_turnover::settle`).
pub(crate) unsafe fn put_below(top: Option<League>, levels: &[Level], of_nation: &[Club]) -> bool {
    let mut any = false;
    for club in of_nation {
        let first = first_team(*club);
        if first.is_null() || !rule_of(*club).is_some_and(|r| r.never_above) {
            continue;
        }
        let (Some(b), Some(a)) = (level_of(*club, levels), level_of(first, levels)) else { continue };
        if b > a || !played(Some(b), levels) {
            continue;
        }
        put(top, *club, levels, a + 1);
        any = true;
        let now = level_of(*club, levels).map_or_else(|| "no league of the ladder".to_string(), |k| levels[k as usize].records().into_iter().map(|r| central_mend::name_of(r)).collect::<Vec<_>>().join(" / "));
        linha(&format!("central: {} plays below its first team, in {}", central_mend::names(&[club.addr()]), now));
    }
    any
}
