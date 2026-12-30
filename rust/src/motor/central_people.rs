//! Who is a foreigner in a nation and whom its clubs may sign, by the nation's file (docs/COMPETITION_FILES.md §8.3).
//! The game's own routines answer first, whatever its options made of them; only where the player's file says something else than
//! the original library's does its answer hold (`central_transfers::Member`).

use super::central_transfers::{foreigners_by_file, rules_of_nation, squad_of_club, squad_of_nation, Citizenship};
use super::*;
use cm0102_central::json::Json;
use cm0102_central::nations::{said, Said};
use cm0102_central::pack::valid_id;

/// The record of a nation.
pub(crate) unsafe fn nation_at(row: u32) -> Nation {
    Nation(read_usize(G_NATION_TABLE) + row as u32 * nation::SIZE)
}

/// The name of a nation, for the log.
unsafe fn name_of(nation: Nation) -> String {
    central_names::text(nation.addr() + nation::SHORT_NAME)
}

/// The row of a record (its first dword); `u32::MAX` for none.
unsafe fn row_of(record: u32) -> u32 {
    if record == 0 { u32::MAX } else { read_u32(record) }
}

/// The two nationalities of a person, as rows.
unsafe fn nationalities(person: Staff) -> [u32; 2] {
    [row_of(person.nation().addr()), row_of(person.second_nation().addr())]
}

/// The rows of the nations of a list, in its order and each once: by the file of the nation, by its name in the database or by a
/// group (`cm0102_central::nations`). A nation the database does not have is left out; a word that is neither a file nor a group
/// is a slip.
pub(crate) unsafe fn nation_rows(list: &Json) -> Result<Vec<u32>, String> {
    let world = central::file(central_store::WORLD);
    let mut rows: Vec<u32> = Vec::new();
    for one in said(list, world.as_deref().unwrap_or(&Json::Null)) {
        let found: Vec<u32> = match one {
            Said::Made(group) => {
                let continent = central_rows::continent(group);
                let of = |row: &u32| match group {
                    "everyone" => true,
                    "eu" => nation_at(*row).group_membership() == nation_group::EEC,
                    _ => continent != 0 && nation_at(*row).continent() == continent,
                };
                (0..read_i32(G_NATION_COUNT).max(0) as u32).filter(of).collect()
            }
            Said::Nation(v) => {
                let row = v.str().map_or_else(|| central_names::row(central_names::NATIONS, &central_names::names_of(v)), central::nation_row);
                if let Some(word) = v.str().filter(|word| row.is_none() && valid_id(word)) {
                    return Err(format!("\"{}\" is neither a nation nor a group of them", word));
                }
                row.into_iter().collect()
            }
        };
        found.into_iter().for_each(|row| if !rows.contains(&row) { rows.push(row) });
    }
    Ok(rows)
}

/// Whether a person, neither of whose nationalities is that one, is a foreigner in a nation: the code's answer, or its file's
/// (`squad.not_foreign`). Every question of the game about foreigners comes here (`database_is_staff_foreign`).
pub(crate) unsafe fn foreign(person: Staff, nation: Nation, code: bool) -> bool {
    if !foreigners_by_file() {
        return code;
    }
    let Some(n) = rules_of_nation(nation.addr()) else { return code };
    let of = nationalities(person);
    squad_of_nation(n, nation).not_foreign.instead(|list| Some(of.iter().any(|row| list.binary_search(row).is_ok()))).map_or(code, |at_home| !at_home)
}

/// Whether a player does not count against the limits of players from outside the European Union in a nation's clubs: the code's answer,
/// or, where its file changes it (`squad.not_counted`), whether he is of the Union or of one of the nations of the file.
pub(crate) unsafe fn as_of_the_union(person: Staff, nation: Nation, code: bool) -> bool {
    let Some(n) = rules_of_nation(nation.addr()) else { return code };
    let Some(free) = squad_of_nation(n, nation).not_counted.over() else { return code };
    let of_the_union = exe::database_is_staff_eu_national(person, 0u32) != 0;
    let answer = of_the_union || nationalities(person).iter().any(|row| free.binary_search(row).is_ok());
    if answer && !of_the_union && !code {
        static FREE: AtomicU32 = AtomicU32::new(0);
        now_and_then(&FREE, |k| format!("central: not counted {} by squad.not_counted: {} is not of the limits of {}", k, described(person), name_of(nation)));
    }
    answer
}

/// The players in the extra places of a club's nation (`squad.extra_slots`), who do not count among its foreigners: of each line of the
/// file the first so many foreigners of its nations, in the order given.
pub(crate) unsafe fn in_extra_slots(club: Club, players: impl Iterator<Item = u32>) -> Vec<u32> {
    let nation = club.nation();
    let Some(lines) = rules_of_nation(nation.addr()).and_then(|n| squad_of_nation(n, nation).extra_slots.over()) else { return Vec::new() };
    let mut left: Vec<u8> = lines.iter().map(|l| l.1).collect();
    let mut out = Vec::new();
    for player in players.filter(|p| *p != 0 && exe::database_is_staff_foreign(*p, nation.addr(), 1) != 0) {
        let of = nationalities(Staff(player));
        let line = (0..lines.len()).find(|k| left[*k] > 0 && of.iter().any(|row| lines[*k].0.binary_search(row).is_ok()));
        if let Some(k) = line.filter(|_| !out.contains(&player)) {
            left[k] -= 1;
            out.push(player);
        }
    }
    if !out.is_empty() {
        static PLACES: AtomicU32 = AtomicU32::new(0);
        now_and_then(&PLACES, |k| format!("central: extra place {} by squad.extra_slots: {} for {}", k, described(Staff(out[0])), central_names::text(club.addr() + club::SHORT_NAME)));
    }
    out
}

/// Whom a club may sign, when its nation's file says something else of it than the original's (`squad.clubs_sign_only`): the nations
/// and whether only the players of its own nation have to be of them, or `None` inside for anybody. `None`: the code's rule holds.
#[allow(clippy::type_complexity)]
pub(crate) unsafe fn signs_only(club: Club) -> Option<Option<(&'static [u32], bool)>> {
    let (n, row) = (rules_of_nation(club.nation().addr())?, read_u32(club.addr()));
    squad_of_club(n, club).signs_only.instead(|list| Some(list.iter().find(|e| e.clubs.contains(&row)).map(|e| (e.nations.as_slice(), e.nationals))))
}

/// Why a club with such a rule may not sign a player, by the game's own reasons: 0x19, only the ones of some nations; 0x1a, none of
/// its own nation but the ones of them.
pub(crate) unsafe fn refusal((nations, nationals): (&[u32], bool), player: Staff, club: Club) -> Option<u16> {
    let of = nationalities(player);
    let reason = if of.iter().any(|row| nations.contains(row)) {
        return None;
    } else if !nationals {
        0x19
    } else if of[0] == u32::MAX || of[0] == row_of(club.nation().addr()) {
        0x1a
    } else {
        return None;
    };
    static REFUSED: AtomicU32 = AtomicU32::new(0);
    now_and_then(&REFUSED, |k| format!("central: refusal {} by squad.clubs_sign_only: {} may not sign {}", k, central_names::text(club.addr() + club::SHORT_NAME), described(player)));
    Some(reason)
}

/// The nation the text of such a refusal names: the one the club signs from, or the one whose players it does not take.
pub(crate) unsafe fn named_in_refusal(club: Club, reason: u16) -> u32 {
    let key = |key: u32| read_usize(G_NATION_TABLE).wrapping_add(read_usize(key).wrapping_mul(nation::SIZE));
    match (reason, signs_only(club).flatten()) {
        (0x19, Some((nations, _))) => nation_at(nations[0]).addr(),
        (0x19, None) => key(KEY_NATION_PAYS_BASQUE),
        (_, Some(_)) => club.nation().addr(),
        _ => key(KEY_NATION_SPAIN),
    }
}

/// The rule of citizenship of a nation where the player's files change it: its own file's, or the world's.
unsafe fn citizenship_of(nation: Nation) -> Option<&'static Citizenship> {
    let own = rules_of_nation(nation.addr()).and_then(|n| squad_of_nation(n, nation).citizenship.over());
    own.or_else(|| central_rules::world().naturalisation.as_ref()?.rule(row_of(nation.addr())))
}

/// The nation of the city of a club's ground.
unsafe fn nation_of_ground(club: Club) -> Option<Nation> {
    let ground = club.stadium();
    let city = if ground.is_null() { 0 } else { ground.city() };
    Some(Nation(if city == 0 { 0 } else { read_usize(city + city::NATION) })).filter(|n| !n.is_null())
}

/// Whose citizen the years at his club make a person today, by the files (`squad.naturalisation`): `Some(None)`, nobody's; `None`,
/// the code's rule holds (`meets_residency_naturalisation`). Only of someone with one nationality, of a club, that is not that one.
pub(crate) unsafe fn naturalised(person: Staff, today: u32) -> Option<Option<Nation>> {
    let club = person.club_job();
    if club.is_null() || club.nation().is_null() {
        return None;
    }
    let mut nation = club.nation();
    let mut rule = citizenship_of(nation)?;
    if let Some(there) = nation_of_ground(club).filter(|there| rule.by_ground && *there != nation) {
        (nation, rule) = (there, citizenship_of(there).unwrap_or(rule));
    }
    if person.nation().is_null() || person.nation() == nation || !person.second_nation().is_null() {
        return Some(None);
    }
    let in_europe = nation.continent() != 0 && nation.continent() == central_rows::continent("uefa");
    if !rule.eu_too && in_europe && exe::database_is_staff_eu_national(person, nation) != 0 {
        return Some(None);
    }
    let (day, year) = (person.date_joined_club() as i16 as i32, person.date_joined_club_year() as i32);
    if year == 1996 && day <= 1 {
        return Some(None); // the date the database leaves blank
    }
    let Some(years) = rule.years_for(row_of(person.nation().addr())) else { return Some(None) };
    let (now, this_year) = (read_i16(today) as i32, read_u16(today + cm_date::YEAR) as i32);
    if this_year - year < years as i32 || this_year - year == years as i32 && now <= day {
        return Some(None);
    }
    static CITIZENS: AtomicU32 = AtomicU32::new(0);
    now_and_then(&CITIZENS, |k| format!("central: citizen {} by naturalisation: {} of {} since {} becomes one of {}, in {}", k, described(person),
        central_names::text(club.addr() + club::SHORT_NAME), year, name_of(nation), this_year));
    Some(Some(nation))
}

/// A move is made: the log has the 1st, the 2nd, the 4th... of the players the buying club's nation takes for its own by its file.
pub(crate) unsafe fn signed(offer: Offer) {
    if !foreigners_by_file() {
        return;
    }
    let (player, club) = (staff_at(offer.target_staff_id() as i32), club_at(offer.buyer_club_id() as i32));
    let nation = club.nation();
    let own = |person: Staff| nationalities(person).contains(&row_of(nation.addr()));
    if nation.is_null() || own(player) || !foreign_by_the_code(player, nation) || exe::database_is_staff_foreign(player, nation, 1) != 0 {
        return;
    }
    static AT_HOME: AtomicU32 = AtomicU32::new(0);
    let day = || (exe::date_get_day_of_month(G_CURRENT_DATE) as u8, exe::date_get_month(G_CURRENT_DATE) + 1, read_u16(G_CURRENT_DATE_YEAR));
    now_and_then(&AT_HOME, |k| format!("central: signing {} by squad.not_foreign: {} is no foreigner in {}, for {}, on {:?}", k, described(player),
        name_of(nation), central_names::text(club.addr() + club::SHORT_NAME), day()));
}

/// A person for the log: the row, the name and the nationalities.
pub(crate) unsafe fn described(person: Staff) -> String {
    let mut name = [0u8; 0x69];
    exe::database_format_staff_name(person, name.as_mut_ptr() as u32, 0x69, 1);
    let nations: Vec<String> = nationalities(person).iter().filter(|row| **row != u32::MAX).map(|row| name_of(nation_at(*row))).collect();
    format!("{} ({}, {})", central_names::text(name.as_ptr() as u32), read_u32(person.addr()), nations.join(" and "))
}

/// Writes the line of the 1st, the 2nd, the 4th, the 8th... time.
pub(crate) fn now_and_then(times: &AtomicU32, line: impl FnOnce(u32) -> String) {
    let k = times.fetch_add(1, Relaxed) + 1;
    if k.is_power_of_two() {
        linha(&line(k));
    }
}
