//! Rust Tweaks options: the clubs' contest for a regen (the tweaks.cfg keys of the Disputa tab; their spec, range and default in the Tweaks' configurador/src/chaves.rs).
//! Value 0 is always the Tweaks DLL without the line, the original game; a number's list starts with that value.
//! `rule` on: `pick_best_club_for_player` (0x7ad0e0) draws the club in proportion to a weight instead of keeping the
//! best random score (the Tweaks' src/regens/disputa.rs, `escolher_clube`; the rule in CM0102/docs/DISTRIBUICAO_DOS_REGENS.md).
use super::*;

pub(crate) static OPTIONS: &[GameOption] = &[
    GameOption { key: "rule", label: "Contest: proportional draw", choices: OFF_ON },
    GameOption { key: "target_k", label: "Target: rep. per PA point", choices: &["50", "20", "30", "40", "60", "70", "80", "100"] },
    GameOption { key: "target_ca", label: "Target: PA (0) or CA (1)", choices: &["0", "0.25", "0.5", "0.75", "1"] },
    GameOption { key: "sigma", label: "Width above the target", choices: &["2500", "500", "1000", "1500", "2000", "3000", "4000", "5000", "7500", "10000"] },
    GameOption { key: "sigma_below", label: "Width below the target", choices: &["1200", "0", "300", "600", "900", "1500", "2000", "2500", "5000"] },
    GameOption { key: "level_floor", label: "Level floor", choices: &["0.002", "0", "0.001", "0.005", "0.01", "0.02", "0.05"] },
    GameOption { key: "facilities_base", label: "Facilities: base", choices: &["0.4", "0", "0.2", "0.6", "0.8", "1", "1.5", "2"] },
    GameOption { key: "facilities_k", label: "Facilities: per Training", choices: &["0.06", "0", "0.02", "0.04", "0.08", "0.1", "0.15", "0.2"] },
    GameOption { key: "staff_min", label: "Staff: the worst", choices: &["0.8", "0", "0.4", "0.6", "1", "1.2"] },
    GameOption { key: "staff_max", label: "Staff: the best", choices: &["1.2", "0.8", "1", "1.4", "1.6", "2"] },
    GameOption { key: "squad_limit", label: "Squad limit", choices: &["48", "20", "25", "30", "35", "40", "42", "44", "46", "50"] },
    GameOption { key: "squad_exp", label: "How much squad room counts", choices: &["0.5", "0", "0.25", "1", "1.5", "2", "3"] },
    GameOption { key: "season_cap", label: "Most youngsters per year", choices: &["2", "0", "1", "3", "4", "5", "10"] },
    GameOption { key: "surprise", label: "Surprise (%)", choices: &["15", "0", "5", "10", "20", "30", "50"] },
    GameOption { key: "outside_competitions", label: "Clubs outside competitions", choices: &["1", "0", "0.25", "0.5", "0.75"] },
    GameOption { key: "temperature", label: "Temperature", choices: &["1", "0.25", "0.5", "0.75", "1.5", "2", "3"] },
];

/// The number chosen for parameter `key` (its choice's text; the first one is the Tweaks' default).
fn param(key: &str) -> f64 {
    let k = option_index(key);
    options()[k as usize].choices[option_value(k) as u32 as usize].parse().unwrap_or(0.0)
}

/// The contest's parameters (the Tweaks' `Regras`), with the Tweaks' clamps.
pub(crate) struct ContestRules {
    pub(crate) target_k: f64,
    pub(crate) target_ca: f64,
    pub(crate) sigma: f64,
    pub(crate) sigma_below: f64,
    pub(crate) level_floor: f64,
    pub(crate) facilities_base: f64,
    pub(crate) facilities_k: f64,
    pub(crate) staff_min: f64,
    pub(crate) staff_max: f64,
    pub(crate) squad_limit: f64,
    pub(crate) squad_exp: f64,
    pub(crate) season_cap: f64,
    pub(crate) surprise: f64,
    pub(crate) outside_competitions: f64,
    pub(crate) temperature: f64,
}

pub(crate) fn contest_rules() -> ContestRules {
    ContestRules {
        target_k: param("target_k"),
        target_ca: param("target_ca"),
        sigma: param("sigma").max(1.0),
        sigma_below: param("sigma_below").max(0.0),
        level_floor: param("level_floor"),
        facilities_base: param("facilities_base"),
        facilities_k: param("facilities_k"),
        staff_min: param("staff_min"),
        staff_max: param("staff_max"),
        squad_limit: param("squad_limit").clamp(1.0, 50.0),
        squad_exp: param("squad_exp"),
        season_cap: param("season_cap"),
        surprise: param("surprise").clamp(0.0, 100.0),
        outside_competitions: param("outside_competitions").clamp(0.0, 1.0),
        temperature: param("temperature"),
    }
}

/// A Basque youngster (first or second nationality; the original looks only at the second).
unsafe fn basque(player: u32) -> bool {
    let is = |n: u32| n != 0 && read_usize(n) == read_usize(KEY_NATION_PAYS_BASQUE);
    is(read_usize(player + staff::NATION)) || is(read_usize(player + staff::SECOND_NATION))
}

/// The Basque youngster goes only to the original's five clubs and to those the game marks as Basque only
/// (`database_is_basque_club`: Eibar, Barakaldo, Sestao...).
unsafe fn vetoed(player: u32, club: u32) -> bool {
    if !basque(player) {
        return false;
    }
    let id = read_usize(club);
    ![0x9d0120u32, 0x9d0134, G_KEY_CLUB_REAL_SOCIEDAD_C_F, G_KEY_CLUB_REAL_SOCIEDAD_C_F_B, 0x9d0124].iter().any(|&g| read_usize(g) == id)
        && exe::database_is_basque_club(club) == 0
}

/// The original's filters (not a foreigner, a Basque not counting as one in Spain; not a B team; not vetoed; may
/// approach him): the club's squad (`database_count_club_squad`) when eligible.
unsafe fn eligible(player: u32, club: u32) -> Option<i32> {
    let nation = read_usize(club + club::NATION);
    let basque_in_spain = nation != 0 && read_usize(nation) == read_usize(KEY_NATION_SPAIN) && basque(player);
    let mut is_a = 0u32;
    let b_team = exe::club_get_linked_b_team(club, &mut is_a, 1) != 0 && is_a == 0;
    if (exe::database_is_staff_foreign(player, nation, 1) != 0 && !basque_in_spain) || b_team || vetoed(player, club) || !can_club_bid(player, club) {
        return None;
    }
    Some(exe::database_count_club_squad(club, 0, 0) as i8 as i32)
}

/// The best Working with Youngsters among the manager and the five coaches; nobody: 1.
unsafe fn best_with_youngsters(club: u32) -> i32 {
    let people = core::iter::once(read_usize(club + club::MANAGER)).chain((0..5).map(|k| read_usize(club + club::COACHES + 4 * k)));
    people.filter(|&p| p != 0 && read_usize(p + staff::NON_PLAYER) != 0)
        .map(|p| read_i8(read_usize(p + staff::NON_PLAYER) + non_player::YOUNGSTERS) as i32)
        .fold(1, i32::max)
}

/// The youngsters the draw gave: (club id, day = year × 365 + day of the year), the last 365 days.
/// ponytail: not in the save; after a load the squad count below stands in until the list fills again.
static GIVEN: std::sync::Mutex<Vec<(u32, i32)>> = std::sync::Mutex::new(Vec::new());

/// Another career, or an earlier day of this one.
pub(crate) fn forget() {
    GIVEN.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

unsafe fn today() -> i32 {
    read_i16(G_CURRENT_DATE_YEAR) as i32 * 365 + read_i16(G_CURRENT_DATE) as i32
}

/// The regen flag (bit 0x40 of +0xb of the person's 79-byte state record). A grey player has no such record.
unsafe fn regen_flag(person: u32) -> bool {
    read_u32(person) < read_u32(G_STAFF_COUNT) && read_u8(read_usize(G_STAFF_STATE_TABLE) + 79 * read_usize(person) + 0xb) & 0x40 != 0
}

/// A career made with the `ARSE` line of player_setup.cfg: every person has the regen flag, the human managers (the
/// last slots, classification 0, never regens) too.
unsafe fn arse() -> bool {
    let (people, n) = (read_usize(G_STAFF_TABLE), read_usize(G_STAFF_COUNT));
    if people == 0 || read_usize(G_STAFF_STATE_TABLE) == 0 || n > 2_000_000 {
        return false;
    }
    // ponytail: only the last 64 slots, where the new game puts the 16 human managers
    (n.saturating_sub(64)..n).rev().map(|s| people + staff::SIZE * s).find(|&p| read_u8(p + staff::CLASSIFICATION) == 0).is_some_and(|p| regen_flag(p))
}

/// The youngsters the club got in the last 365 days: those the draw gave, or, when more, the regens of its squad that
/// joined it in the period (what counts right after loading a save). With ARSE, only the list.
unsafe fn received_this_year(club: u32) -> i32 {
    let (id, now) = (read_usize(club), today());
    let listed = GIVEN.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|&&(c, t)| c == id && now - t < 365).count() as i32;
    if arse() {
        return listed;
    }
    let in_squad = (0..50u32)
        .map(|k| read_usize(club + club::SQUAD + 4 * k))
        .filter(|&p| p != 0 && regen_flag(p))
        .filter(|&p| now - (read_i16(p + staff::DATE_JOINED_CLUB_YEAR) as i32 * 365 + read_i16(p + staff::DATE_JOINED_CLUB) as i32) < 365)
        .count() as i32;
    listed.max(in_squad)
}

/// The club plays a competition that runs in the game (its division with an object in `G_COMP_OBJECT_TABLE`).
unsafe fn in_competition(club: u32) -> bool {
    let comp = read_usize(club + club::DIVISION);
    comp != 0 && read_usize(read_usize(G_COMP_OBJECT_TABLE) + 4 * read_usize(comp)) != 0
}

/// The club's weight for a youngster of potential `pa` and ability `ca` (the Tweaks' `peso`): level (a curve around
/// the target reputation, narrower below) × facilities × staff × squad room, to the temperature; 0 over the squad
/// limit or the season cap. In a surprise the level does not count and only clubs in running competitions enter.
pub(crate) unsafe fn contest_weight(r: &ContestRules, pa: f64, ca: f64, club: u32, squad: i32, surprise: bool) -> f64 {
    if squad as f64 >= r.squad_limit || (r.season_cap > 0.0 && received_this_year(club) as f64 >= r.season_cap) {
        return 0.0;
    }
    if surprise && !in_competition(club) {
        return 0.0;
    }
    let target = r.target_k * ((1.0 - r.target_ca) * pa + r.target_ca * ca);
    let rep = read_i16(club + club::REPUTATION) as f64;
    let width = if rep < target && r.sigma_below > 0.0 { r.sigma_below } else { r.sigma };
    let z = (rep - target) / width;
    let level = if surprise { 1.0 } else { r.level_floor + (1.0 - r.level_floor) * (-0.5 * z * z).exp() };
    let facilities = r.facilities_base + r.facilities_k * read_i8(club + club::TRAINING) as f64;
    let staff = r.staff_min + (r.staff_max - r.staff_min) * (best_with_youngsters(club) - 1) as f64 / 19.0;
    let room = ((r.squad_limit - squad as f64) / r.squad_limit).powf(r.squad_exp);
    let p = (level * facilities * staff * room).max(0.0).powf(r.temperature);
    if r.outside_competitions < 1.0 && !surprise && !in_competition(club) { p * r.outside_competitions } else { p }
}

/// `rule` on, in `pick_best_club_for_player` (0x7ad0e0): among the same clubs, the club drawn in proportion to its
/// weight (two game draws for a uniform number; a surprise draw first when `surprise` > 0). No positive weight: 0.
pub(crate) unsafe fn pick_club_by_draw(player: u32) -> u32 {
    let r = contest_rules();
    let sheet = read_usize(player + staff::PLAYER);
    let (pa, ca) = (read_i16(sheet + player_sheet::POTENTIAL_ABILITY) as f64, read_i16(sheet + player_sheet::CURRENT_ABILITY) as f64);
    let total = (read_usize(G_CLUB_COUNT) as i32).wrapping_sub((read_usize(G_NATION_COUNT) as i32).wrapping_mul(2));
    let mut surprise = r.surprise > 0.0 && (exe::utils_random(10000) as f64) < r.surprise * 100.0;
    let mut weights: Vec<(u32, f64)> = Vec::new();
    // a surprise with no club in a running competition goes back to the normal draw
    for _ in 0..2 {
        weights.clear();
        for i in 0..total.max(0) as u32 {
            let club = read_usize(G_CLUB_TABLE) + club::SIZE * i;
            if let Some(squad) = eligible(player, club) {
                let p = contest_weight(&r, pa, ca, club, squad, surprise);
                if p > 0.0 {
                    weights.push((club, p));
                }
            }
        }
        if !weights.is_empty() || !surprise {
            break;
        }
        surprise = false;
    }
    let sum: f64 = weights.iter().map(|x| x.1).sum();
    if sum <= 0.0 {
        fixed!("option rule (contest)", "youngster {:#x}: no club with a positive weight", player);
        return 0;
    }
    let uniform = ((exe::utils_random(0x8000) as u32) << 15 | exe::utils_random(0x8000) as u32) as f64 / (1u32 << 30) as f64;
    let mut x = uniform * sum;
    let mut chosen = weights[weights.len() - 1];
    for &(c, p) in &weights {
        x -= p;
        if x < 0.0 {
            chosen = (c, p);
            break;
        }
    }
    fixed!("option rule (contest)", "youngster PA {} CA {} to club {:#x} (rep {}), {:.1}% of {} clubs{}", pa, ca, chosen.0, read_i16(chosen.0 + club::REPUTATION), 100.0 * chosen.1 / sum, weights.len(), if surprise { ", surprise" } else { "" });
    let now = today();
    let mut given = GIVEN.lock().unwrap_or_else(|e| e.into_inner());
    given.retain(|&(_, t)| now - t < 365);
    given.push((read_usize(chosen.0), now));
    chosen.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contest_choices_are_numbers() {
        for o in OPTIONS.iter().skip(1) {
            for c in o.choices {
                assert!(c.parse::<f64>().is_ok(), "{} {}", o.key, c);
            }
        }
        // value 0 is the Tweaks' default
        assert_eq!(contest_rules().sigma, 2500.0);
        assert_eq!(contest_rules().squad_limit, 48.0);
    }
}
