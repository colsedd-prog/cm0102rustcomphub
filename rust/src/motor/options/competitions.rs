//! Options group: Competitions and calendar (NickPatcher list rows 85-93): relegations, confederations, qualifiers, Euro and World Cup fields.
//! Every option is off by default; each NickPatcher patch is an option of its own (docs/OPTIONS.md).
use super::*;

pub(crate) static OPTIONS: &[GameOption] = &[
    GameOption { key: "comp_tapani_relegation", label: "Relegation NIR JPN SCO", choices: OFF_ON },
    GameOption { key: "comp_wales", label: "Welsh league rules", choices: OFF_ON },
    GameOption { key: "comp_polish_cup_one_leg", label: "Polish Cup: one leg", choices: OFF_ON },
    GameOption { key: "comp_australia_asia", label: "Australia in Asia", choices: OFF_ON },
    GameOption { key: "comp_asian_cup_reputable", label: "Asian Cup: reputable", choices: OFF_ON },
    GameOption { key: "comp_world_cup_reputable", label: "World Cup 1st: reputable", choices: OFF_ON },
    GameOption { key: "comp_san_marino_euro", label: "San Marino in Euro quals", choices: OFF_ON },
];

/// Option "Australia in Asia" (`Australia to Asia V2`, Saturn's patch as the NickPatcher ships it): Australia's
/// national team and clubs in the Asian confederation. The patch's database change (`CHANGENATIONCONTINENT Australia
/// Asia`, written into nation.dat) is made in memory at every database load (`australia_to_asia_at_load`); its bytes
/// are the other sites, each next to its routine. A database that has Australia in Asia already is played as with the
/// option: the ten of the Oceania qualifying are not there without it.
pub(crate) fn australia_in_asia() -> bool {
    option_on!("comp_australia_asia") || unsafe {
        let (id, asia, nations) = (read_i32(KEY_NATION_AUSTRALIA), read_i32(KEY_CONTINENT_ASIA), read_usize(G_NATION_TABLE));
        nations != 0 && (0..read_i32(G_NATION_COUNT)).contains(&id) && asia >= 0
            && Nation(nations + id as u32 * nation::SIZE).continent() == read_usize(G_CONTINENT_TABLE) + asia as u32 * 0xc6
    }
}

/// The key the Oceania routines read for Australia: Papua New Guinea with "Australia in Asia" (the patch moves those
/// reads from [0x9cf224] to [0x9cf41c]).
pub(crate) fn oceania_australia_key() -> u32 {
    if !australia_in_asia() {
        return KEY_NATION_AUSTRALIA;
    }
    fixed!("option comp_australia_asia", "an Oceania routine reads Papua New Guinea for Australia");
    KEY_NATION_PAPUA_NEW_GUINEA
}

/// A key of the Asian cups' west zone: Australia in Kazakhstan's place with "Australia in Asia" (the patch's 0x40ba83
/// and 0x40d966: "Australian clubs in the Asian cups when the Australian league is not selected").
pub(crate) fn asian_west_zone_key(key: u32) -> u32 {
    if australia_in_asia() && key == KEY_NATION_KAZAKHSTAN {
        fixed!("option comp_australia_asia", "Asian cup west zone: Australia in Kazakhstan's place");
        return KEY_NATION_AUSTRALIA;
    }
    key
}

/// The continent key of the Oceania ruling body and of the Australian one: Asia with "Australia in Asia" (the patch's
/// 0x55de93 in discipline.cpp and 0x7db5da in rb_australia.cpp).
pub(crate) fn australian_continent_key(key: u32) -> u32 {
    if australia_in_asia() && key == KEY_CONTINENT_OCEANIA {
        fixed!("option comp_australia_asia", "ruling body: Asia for Oceania");
        return KEY_CONTINENT_ASIA;
    }
    key
}

/// "Australia in Asia" at the database load (new game and saved game, after the fixed keys): Australia's continent
/// becomes Asia, as the patch's nation.dat would have it. Nothing in the files changes.
pub(crate) unsafe fn australia_to_asia_at_load() {
    if !australia_in_asia() {
        return;
    }
    let (id, asia) = (read_u32(KEY_NATION_AUSTRALIA) as i32, read_u32(KEY_CONTINENT_ASIA) as i32);
    if id < 0 || id >= read_i32(G_NATION_COUNT) || asia < 0 {
        return;
    }
    let nation = Nation(read_usize(G_NATION_TABLE) + id as u32 * nation::SIZE);
    nation.set_continent(read_usize(G_CONTINENT_TABLE) + asia as u32 * 0xc6);
    fixed!("option comp_australia_asia", "Australia's continent set to Asia at the database load");
}

// ---------- Tapani's relegation (`Tapani_Relegation_Patch`) and the Welsh league (`WalesPatch`) ----------
// Both patches put the same new routine into the space of the old key setter (0x601ff0, after `tapanispacemaker`): the
// lowest played division of a nation relegates its bottom clubs into the divisions the game does not play, swapping
// them with that nation's best (or, two times in three, weighted-random) clubs from there. They differ in where the
// candidates come from (Tapani: a list per nation, 0x7ebe50; Wales: "Isthmian League" and "A Lower Division" for every
// nation, 0x601fc0) and in the sort of a group's players (insertion, qsort: the same values). With both on, the Welsh
// bytes are written last (the zip's order) and its list wins.

/// Whether either relegation patch is on (the routine and its hooks, 0x689c6e and the League of Wales turnover, are
/// in both).
pub(crate) fn relegation_exchange_on() -> bool {
    // the start group's welsh_nl_north and welsh_nl_south carry the same routine (englishleaguenorthpatchrelegation)
    option_on!("comp_tapani_relegation") || option_on!("comp_wales") || opt_start::welsh_league().is_some()
}

/// The weights of the 31 player attributes (index 1..31) for the six position groups: the patch reads them at
/// 0x601a83 + 32 × group, bytes it never writes, so they are what `tapanispacemaker` leaves there, the old key
/// setter's `mov [key], edi` instructions (copied from the 3.9.68 exe).
const RELEGATION_WEIGHTS: [[i8; 32]; 6] = [
    [-119, 61, -100, -15, -100, 0, -119, 61, -96, -15, -100, 0, -119, 61, -92, -15, -100, 0, -119, 61, -88, -15, -100, 0, -119, 61, -84, -15, -100, 0, -119, 61],
    [-80, -15, -100, 0, -119, 61, -76, -15, -100, 0, -119, 61, -72, -15, -100, 0, -119, 61, -68, -15, -100, 0, -119, 61, -64, -15, -100, 0, -119, 61, -60, -15],
    [-100, 0, -119, 61, -56, -15, -100, 0, -119, 61, -52, -15, -100, 0, -119, 61, -48, -15, -100, 0, -119, 61, -44, -15, -100, 0, -119, 61, -40, -15, -100, 0],
    [-119, 61, -36, -15, -100, 0, -119, 61, -32, -15, -100, 0, -119, 61, -28, -15, -100, 0, -119, 61, -24, -15, -100, 0, -119, 61, -20, -15, -100, 0, -119, 61],
    [-16, -15, -100, 0, -119, 61, -12, -15, -100, 0, -119, 61, -8, -15, -100, 0, -119, 61, -4, -15, -100, 0, -119, 61, 0, -14, -100, 0, -119, 61, 4, -14],
    [-100, 0, -119, 61, 8, -14, -100, 0, -119, 61, 12, -14, -100, 0, -119, 61, 16, -14, -100, 0, -119, 61, 20, -14, -100, 0, -119, 61, 24, -14, -100, 0],
];

/// A squad member's rating in a position group (0x601b7a and 0x601a58): 0 without a person, a player sheet or 15 in
/// the group's positions (0 goalkeeper +0xf; 1 centre +0x19 and sweeper +0x10 or defender +0x11; 2 right +0x17 or left
/// +0x18 and a defender; 3 centre and defensive midfielder +0x12, midfielder +0x13 or attacking midfielder +0x14; 4 a
/// side and a midfielder or attacker +0x15; 5 centre and attacker), else the sum of attribute × weight (attributes 31
/// down to 1, `staff_compute_player_attribute`, signed bytes) as a 16-bit word, halved.
unsafe fn relegation_rating(person: u32, group: u32) -> i16 {
    let player = if person == 0 { 0 } else { read_usize(person + 0x61) };
    if player == 0 {
        return 0;
    }
    let at = |o: u32| read_i8(player + o) >= 15;
    let (side, centre) = (at(0x17) || at(0x18), at(0x19));
    let defender = at(0x10) || at(0x11);
    let midfielder = at(0x12) || at(0x13) || at(0x14);
    let playing = match group {
        0 => at(0xf),
        1 => centre && defender,
        2 => side && defender,
        3 => centre && midfielder,
        4 => side && (midfielder || at(0x15)),
        _ => centre && at(0x15),
    };
    if !playing {
        return 0;
    }
    let mut sum = 0u16;
    for k in (1..=31u32).rev() {
        let a = exe::staff_compute_player_attribute(person, player, k) as i8 as i16;
        sum = sum.wrapping_add(a.wrapping_mul(RELEGATION_WEIGHTS[group as usize][k as u32 as usize] as i16) as u16);
    }
    (sum as i16) >> 1
}

/// A club's strength (0x601c2c): the best ratings of its 50-man squad per group (sorted, highest first), goalkeeper 1
/// + ½, centre defence 3, side defence 1 + ½, centre midfield 2 + ½, side 1 + ½, attack 2, summed in 16 bits, over 12
/// (the high word of the dividend the best goalkeeper's sign), plus 1.
unsafe fn relegation_strength(club: u32) -> i16 {
    let mut best = [[0i16; 3]; 6];
    for g in (0..6).rev() {
        let mut r: Vec<i16> = (0..50).map(|k| relegation_rating(read_usize(club + club::SQUAD + 4 * k), g)).collect();
        r.sort_by(|a, b| b.cmp(a));
        best[g as usize] = [r[0], r[1], r[2]];
    }
    let h = |v: i16| (v >> 1) as u16;
    let w = |v: i16| v as u16;
    let sum = [w(best[0][0]), h(best[0][1]), w(best[1][0]), w(best[1][1]), w(best[1][2]), w(best[2][0]), h(best[2][1]), w(best[3][0]), w(best[3][1]),
        h(best[3][2]), w(best[4][0]), h(best[4][1]), w(best[5][0]), w(best[5][1])].iter().fold(0u16, |s, &v| s.wrapping_add(v));
    let high = if best[0][0] < 0 { 0xffff_0000u32 } else { 0 };
    let dividend = (high | sum as u32) as i32;
    ((dividend / 12) as i16).wrapping_add(1)
}

/// The divisions (competition ids, scanned in this order) the candidates of a nation come from: Tapani's list
/// (0x7ebe50: the Russian second division zones, the four Irish senior leagues, the Northern Irish and Welsh lower
/// divisions, the Isthmian and Southern leagues, the Japanese administrative division; each then "A Lower Division",
/// id 0x165; Scotland and South Korea only that one; any other nation, none), or with the Welsh patch the Isthmian
/// League (0x166) and "A Lower Division" for every nation.
unsafe fn relegation_divisions(nation: u32) -> Option<Vec<u32>> {
    if option_on!("comp_wales") || opt_start::welsh_league().is_some() {
        return Some(vec![0x166, 0x165]);
    }
    let key = |k: u32| read_u32(k);
    let mut list: Vec<u32> = if nation == key(KEY_NATION_RUSSIA) {
        [KEY_CLUB_COMP_RUSSIAN_SECOND_DIVISION_EAST, KEY_CLUB_COMP_RUSSIAN_SECOND_DIVISION_URAL, KEY_CLUB_COMP_RUSSIAN_SECOND_DIVISION_VOLGA,
            KEY_CLUB_COMP_RUSSIAN_SECOND_DIVISION_SOUTH, KEY_CLUB_COMP_RUSSIAN_SECOND_DIVISION_CENTRAL, KEY_CLUB_COMP_RUSSIAN_SECOND_DIVISION_WEST].map(key).to_vec()
    } else if nation == key(KEY_NATION_REPUBLIC_OF_IRELAND) {
        [KEY_CLUB_COMP_IRISH_CONNACHT_SENIOR_LEAGUE, KEY_CLUB_COMP_IRISH_ULSTER_SENIOR_LEAGUE, KEY_CLUB_COMP_IRISH_LEINSTER_SENIOR_LEAGUE,
            KEY_CLUB_COMP_IRISH_MUNSTER_SENIOR_LEAGUE].map(key).to_vec()
    } else if nation == key(KEY_NATION_NORTHERN_IRELAND) {
        vec![key(KEY_CLUB_COMP_NORTHERN_IRELAND_LOWER_DIVISION)]
    } else if nation == key(KEY_NATION_WALES) {
        vec![key(KEY_CLUB_COMP_WELSH_LOWER_DIVISION)]
    } else if nation == key(KEY_NATION_ENGLAND) {
        vec![0x167, 0x166]
    } else if nation == key(KEY_NATION_JAPAN) {
        vec![key(KEY_CLUB_COMP_JAPANESE_ADMINISTRATIVE_DIVISION)]
    } else if nation == key(KEY_NATION_SCOTLAND) || nation == key(KEY_NATION_SOUTH_KOREA) {
        Vec::new()
    } else {
        return None;
    };
    list.push(0x165);
    Some(list)
}

/// The candidates (0x601d94): every club of the nation (all `G_CLUB_COUNT`) whose division's id is in `divisions`
/// (a 0 ends the list, as the patch's terminator), with its strength; sorted by strength, highest first, by the
/// game's qsort (0x945333, the order of equal strengths as the original's). 6-byte records: club, strength. A
/// negative nation (0x601dbb, `jl`) takes the clubs of every nation (the FA Cup of the Welsh replacement, opt_start).
pub(crate) unsafe fn relegation_candidates(nation: u32, divisions: &[u32]) -> Vec<u8> {
    let mut out = Vec::new();
    for i in 0..read_usize(G_CLUB_COUNT) {
        let c = read_usize(G_CLUB_TABLE) + i * club::SIZE;
        let n = read_usize(c + club::NATION);
        if (nation as i32) >= 0 && (n == 0 || read_u32(n) != nation) {
            continue;
        }
        let d = read_usize(c + club::DIVISION);
        if d == 0 || !divisions.iter().take_while(|&&k| k != 0).any(|&k| read_u32(d) == k) {
            continue;
        }
        out.extend_from_slice(&(c as u32).to_le_bytes());
        out.extend_from_slice(&relegation_strength(c).to_le_bytes());
    }
    exe::crt_qsort(out.as_mut_ptr() as u32, (out.len() / 6) as u32, 6, relegation_compare as *const () as u32);
    out
}

/// qsort comparer of the candidates (0x601c1a): the second's strength minus the first's, in 16 bits.
unsafe extern "C" fn relegation_compare(a: u32, b: u32) -> i32 {
    read_i16(b + 4).wrapping_sub(read_i16(a + 4)) as i32
}

/// The exchange (0x601ff0) for the league `league`, the lowest a nation plays: with relegated clubs (`+0xc1`), a table
/// and a nation, the candidates of its nation's lower divisions; with any, a draw of 3: not 0, a weighted shuffle of
/// the first `club_count` candidates (0x602060, each picked with a chance of its strength); then they get positions
/// 1.. in `club::LAST_POSITION` (+0x5f, 0x6020a0); and the bottom clubs of the table go down to the candidates'
/// divisions while the candidates take their places (0x602148: `relegate_club_to_division` and
/// `move_club_to_division`, the last row with the first candidate). The patch reads past the list when it has fewer
/// candidates than it needs; here the missing ones are skipped (ponytail: the original's leftovers have no meaning).
pub(crate) unsafe fn relegation_exchange(league: u32) {
    let l = League(league);
    let relegated = read_u8(league + 0xc1) as u32;
    let last = read_u16(league + 0x3e) as i32 - 1;
    if relegated == 0 || last < 0 || l.competition().is_null() {
        return;
    }
    let nation = read_usize(l.competition().addr() + 0x5d);
    if nation == 0 {
        return;
    }
    let Some(divisions) = relegation_divisions(read_u32(nation)) else { return };
    let mut list = relegation_candidates(read_u32(nation), &divisions);
    let n = list.len() / 6;
    if n == 0 {
        return; // ponytail: the patch would go on with an empty list's leftovers
    }
    let count = (read_u8(league + 0x3e) as u32).min(n as u32);
    let strength = |list: &Vec<u8>, k: u32| i16::from_le_bytes([list[(6 * k + 4) as usize], list[(6 * k + 5) as usize]]) as i32;
    if exe::utils_random(3) != 0 {
        let mut total: i32 = (0..count).map(|k| strength(&list, k)).sum();
        let mut first = 0u32;
        loop {
            let mut r = exe::utils_random(total);
            let mut pick = None;
            for k in first..(n as u32) {
                r -= strength(&list, k);
                if r <= 0 {
                    pick = Some(k);
                    break;
                }
            }
            // ponytail: the patch's scan runs past the list when the strengths do not add up (they can be negative)
            let Some(k) = pick else { break };
            let s = strength(&list, k);
            for b in 0..6 {
                list.swap((6 * first + b) as usize, (6 * k + b) as usize);
            }
            first += 1;
            total -= s;
            if total <= 0 || first >= (n as u32) {
                break;
            }
        }
    }
    for k in 0..count {
        write_u8(read_usize(list.as_ptr() as u32 + 6 * k) + 0x5f, (k + 1) as u8);
    }
    let table = l.table();
    for k in 0..relegated.min(n as u32) {
        if last - (k as i32) < 0 {
            break;
        }
        let down = read_usize(table + (last as u32 - k) * 0x3b);
        let up = read_usize(list.as_ptr() as u32 + 6 * k);
        if down == 0 || up == 0 {
            continue;
        }
        let (down_division, up_division) = (read_usize(down + club::DIVISION), read_usize(up + club::DIVISION));
        exe::league_relegate_club_to_division(league, down, up_division, 0);
        exe::league_move_club_to_division(league, up, down_division, 0);
        // a few lines a season, one per club that changes places
        linha(&format!("option relegation exchange: {} {}: {} down, {} up (strength {} of {} candidates)", String::from_utf8_lossy(&c_string_bytes(l.competition().name_addr())), l.year(),
            String::from_utf8_lossy(&c_string_bytes(down + 4)), String::from_utf8_lossy(&c_string_bytes(up + 4)), strength(&list, k), n));
    }
}

// ---------- San Marino in the Euro qualifiers (`Include SanMarino in Euro Qualifiers (Tapani)`) ----------

/// The nations of the database whose continent is Europe (0x602320, the patch's count in place of the fixed 51).
pub(crate) unsafe fn european_nation_count() -> i32 {
    let europe = read_u32(KEY_CONTINENT_EUROPE);
    let n = (0..read_i32(G_NATION_COUNT).max(0) as u32).filter(|&k| {
        let c = Nation(read_usize(G_NATION_TABLE) + k * nation::SIZE).continent();
        c != 0 && read_u32(c) == europe
    }).count() as i32;
    fixed!("option comp_san_marino_euro", "{} European nations in the qualifiers' count", n);
    n
}

/// The size of qualifying group `g` (the patch's `get_group_team_count`, 0x57d9d0): k = European nations − 46 − the
/// European hosts (a byte); below 0 for the nations or above 9 for k, the error box of line 0x245 and 5; otherwise
/// 6 when bit g + 1 (bit 0 for g = −1) of the patch's word k is set, else 5.
pub(crate) unsafe fn san_marino_group_team_count(this: u32, g: u32) -> i16 {
    const SIX: [u16; 10] = [0, 0x10, 0x44, 0x92, 0xaa, 0x155, 0xee, 0x1bb, 0x1ef, 0x1ff];
    let over = european_nation_count() - 0x2e;
    let k = (over as u8).wrapping_sub(read_u8(this + euro_champ_qual::GROUP_FORMAT)) as i8;
    // ponytail: a negative k reads past the patch's table; it gets the error box too
    if over < 0 || !(0..=9).contains(&k) {
        show_error_at(0x9c4674, 0x245);
        return 5;
    }
    let bit = 1u32 << ((g as u8 as u32 + 1) & 31);
    if SIX[k as u32 as usize] as u32 & bit != 0 { 6 } else { 5 }
}
