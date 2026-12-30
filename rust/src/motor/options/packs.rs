//! Options group: Yearly and Saturn packs (rows 3 and 97-111): the "All Tested <year> + Saturn Patches" packs and the Saturn v1..v9 and 2020..2026 folders.
//! Every option is off by default; each NickPatcher patch is an option of its own (docs/OPTIONS.md).
//! One option per pack, as the patcher offers them. A patch of a pack is written in Rust at the point it changes,
//! asking `pack_on(MASK)` with the packs that carry it (the inventory: docs/improvements/packs_inventory.csv, made by
//! tools/packs_inventory.py). The patches that other groups do as options of their own are not written
//! twice: `PACK_IMPLIES` says which of their options each pack turns on.
use super::*;

pub(crate) static OPTIONS: &[GameOption] = &[
    GameOption { key: "pack_2020", label: "Pack: 2020 + Saturn", choices: OFF_ON },
    GameOption { key: "pack_2021", label: "Pack: 2021 + Saturn", choices: OFF_ON },
    GameOption { key: "pack_2022", label: "Pack: 2022 + Saturn", choices: OFF_ON },
    GameOption { key: "pack_2023", label: "Pack: 2023 + Saturn", choices: OFF_ON },
    GameOption { key: "pack_2024", label: "Pack: 2024 + Saturn", choices: OFF_ON },
    GameOption { key: "pack_2025", label: "Pack: 2025 + Saturn", choices: OFF_ON },
    GameOption { key: "pack_2026", label: "Pack: 2026 + Saturn", choices: OFF_ON },
    GameOption { key: "saturn_v1", label: "Saturn v1", choices: OFF_ON },
    GameOption { key: "saturn_v2", label: "Saturn v2", choices: OFF_ON },
    GameOption { key: "saturn_v3", label: "Saturn v3", choices: OFF_ON },
    GameOption { key: "saturn_v4", label: "Saturn v4", choices: OFF_ON },
    GameOption { key: "saturn_v5", label: "Saturn v5", choices: OFF_ON },
    GameOption { key: "saturn_v6", label: "Saturn v6", choices: OFF_ON },
    GameOption { key: "saturn_v7", label: "Saturn v7", choices: OFF_ON },
    GameOption { key: "saturn_v8", label: "Saturn v8", choices: OFF_ON },
    GameOption { key: "saturn_v9", label: "Saturn v9", choices: OFF_ON },
    GameOption { key: "pack_small_changes", label: "Packs: small changes", choices: OFF_ON },
];

// The packs as bits, for `pack_on`: the yearly packs, then the Saturn folders.
pub(crate) const Y2020: u32 = 1 << 0;
#[allow(dead_code)]
pub(crate) const Y2021: u32 = 1 << 1;
pub(crate) const Y2022: u32 = 1 << 2;
#[allow(dead_code)]
pub(crate) const Y2023: u32 = 1 << 3;
#[allow(dead_code)]
pub(crate) const Y2024: u32 = 1 << 4;
#[allow(dead_code)]
pub(crate) const Y2025: u32 = 1 << 5;
#[allow(dead_code)]
pub(crate) const Y2026: u32 = 1 << 6;
pub(crate) const S1: u32 = 1 << 7;
pub(crate) const S2: u32 = 1 << 8;
pub(crate) const S3: u32 = 1 << 9;
pub(crate) const S4: u32 = 1 << 10;
pub(crate) const S5: u32 = 1 << 11;
pub(crate) const S6: u32 = 1 << 12;
pub(crate) const S7: u32 = 1 << 13;
pub(crate) const S8: u32 = 1 << 14;
pub(crate) const S9: u32 = 1 << 15;
/// Every yearly pack (each carries the 2020 pack's patches or the 2021 Baseline's).
pub(crate) const YEARS: u32 = 0x7f;
/// The yearly packs from 2021 on (they start with the 2021 Baseline).
pub(crate) const YEARS_2021_ON: u32 = YEARS & !Y2020;
/// The yearly packs from 2023 on.
pub(crate) const YEARS_2023_ON: u32 = 0x78;
/// 2020 "FIFA World Club Cup" (every yearly pack) and Saturn v5 "FIFA World Club Cup": the same bytes but one
/// (`fifa_world_club_cup_semi_rule`).
pub(crate) const FIFA_WORLD_CLUB_CUP: u32 = YEARS | S5;
/// 2020 "German Super Cup" and "Recopa Sudamericana" (every yearly pack) and their Saturn v1 namesakes: the same bytes
/// (the yearly ones add the PATCHCLUBCOMP renames).
pub(crate) const SUPER_CUP_RECOPA: u32 = YEARS | S1;

/// The packs that are on, as bits.
pub(crate) fn packs_on() -> u32 {
    let values = [
        option_value!("pack_2020"),
        option_value!("pack_2021"),
        option_value!("pack_2022"),
        option_value!("pack_2023"),
        option_value!("pack_2024"),
        option_value!("pack_2025"),
        option_value!("pack_2026"),
        option_value!("saturn_v1"),
        option_value!("saturn_v2"),
        option_value!("saturn_v3"),
        option_value!("saturn_v4"),
        option_value!("saturn_v5"),
        option_value!("saturn_v6"),
        option_value!("saturn_v7"),
        option_value!("saturn_v8"),
        option_value!("saturn_v9"),
    ];
    values.iter().enumerate().fold(0, |m, (i, &v)| if v != 0 { m | 1 << i } else { m })
}

/// Whether a patch carried by the packs `mask` is on (any of them on).
pub(crate) fn pack_on(mask: u32) -> bool {
    packs_on() & mask != 0
}

/// Whether a small change of the packs `mask` is on: with one of them, or with `pack_small_changes`, which has what the yearly
/// packs change in the game itself and nothing of the competitions. For a database whose competitions come from the hub's files,
/// where a whole pack would change them too.
pub(crate) fn small_on(mask: u32) -> bool {
    pack_on(mask) || option_on!("pack_small_changes")
}

/// The nation whose players without a club cannot move abroad (the shortlists and the bids): Saudi Arabia; with
/// Saturn v7 "Saudi Arabia restriction removal" (every yearly pack) West Germany, a nation with no players.
pub(crate) fn saudi_restriction_key() -> u32 {
    if small_on(S7 | YEARS) { KEY_NATION_WEST_GERMANY } else { KEY_NATION_SAUDI_ARABIA }
}

/// The options of the other groups that each pack turns on (the patches they do as options of their own, so not
/// written again here). The keys are the other groups' (or the patch's name, to be settled when the branches join).
/// Made by `tools/packs_inventory.py --implies`.
pub(crate) static PACK_IMPLIES: &[(&str, &[&str])] = &[
    ("pack_2020", &["january_champions", "loans_in_europe", "loans_non_eu", "allow_young_and_old", "masking_off", "b_teams_50", "board_allows_offers", "offer_values_175m", "halve_signing_fees", "loans_increase", "conference_two_up", "fitness_nick_v3", "budget_no_nation_bias", "loans_no_4_month_limit", "foreign_england", "saturn_v4_loans_boost", "saturn_v6_regen_ca_reset", "saturn_v7_goalkeeper_training", "saturn_v8_regens_mega_boost", "instant_status_reset"]),
    ("pack_2021", &["loans_same_division", "loans_increase", "comp_world_cup_reputable", "january_champions", "loans_in_europe", "loans_non_eu", "allow_young_and_old", "comp_asian_cup_reputable", "masking_off", "b_teams_50", "subs_brazil_9", "subs_libertadores_9_5", "board_allows_offers", "offer_values_175m", "halve_signing_fees", "conference_two_up", "fitness_nick_v3", "budget_no_nation_bias", "loans_no_4_month_limit", "foreign_england", "rules_turkey", "saturn_v4_loans_boost", "saturn_v6_regen_ca_reset", "saturn_v7_goalkeeper_training", "saturn_v8_regens_mega_boost", "instant_status_reset"]),
    ("pack_2022", &["loans_same_division", "loans_increase", "comp_world_cup_reputable", "january_champions", "loans_in_europe", "loans_non_eu", "allow_young_and_old", "comp_asian_cup_reputable", "masking_off", "comp_australia_asia", "b_teams_50", "subs_brazil_9", "subs_libertadores_9_5", "board_allows_offers", "subs_england_9_5", "offer_values_175m", "halve_signing_fees", "comp_san_marino_euro", "conference_two_up", "subs_italy_9_5", "fitness_nick_v3", "budget_no_nation_bias", "loans_no_4_month_limit", "foreign_england", "comp_tapani_relegation", "rules_turkey", "national_squad_26", "euro_register_30", "saturn_v4_loans_boost", "saturn_v6_regen_ca_reset", "saturn_v7_goalkeeper_training", "saturn_v8_regens_mega_boost", "instant_status_reset"]),
    ("pack_2023", &["loans_same_division", "loans_increase", "comp_world_cup_reputable", "january_champions", "loans_in_europe", "loans_non_eu", "allow_young_and_old", "comp_asian_cup_reputable", "masking_off", "comp_australia_asia", "b_teams_50", "subs_brazil_9", "subs_libertadores_9_5", "subs_french_finals_9_5", "compare_no_confirm", "board_allows_offers", "subs_england_9_5", "offer_values_175m", "halve_signing_fees", "comp_san_marino_euro", "conference_two_up", "subs_italy_9_5", "fitness_nick_v3", "budget_no_nation_bias", "loans_no_4_month_limit", "foreign_england", "first_name_only", "comp_tapani_relegation", "rules_turkey", "national_squad_26", "euro_register_30", "yugoslavia_to_serbia", "saturn_v4_loans_boost", "saturn_v6_regen_ca_reset", "saturn_v7_goalkeeper_training", "saturn_v8_regens_mega_boost", "instant_status_reset"]),
    ("pack_2024", &["loans_same_division", "loans_increase", "comp_world_cup_reputable", "january_champions", "loans_in_europe", "loans_non_eu", "allow_young_and_old", "comp_asian_cup_reputable", "masking_off", "comp_australia_asia", "b_teams_50", "subs_brazil_9", "subs_libertadores_9_5", "subs_french_finals_9_5", "compare_no_confirm", "board_allows_offers", "subs_england_9_5", "offer_values_175m", "halve_signing_fees", "comp_san_marino_euro", "conference_two_up", "subs_italy_9_5", "fitness_nick_v3", "budget_no_nation_bias", "loans_no_4_month_limit", "foreign_england", "first_name_only", "comp_tapani_relegation", "rules_turkey", "national_squad_26", "euro_register_30", "yugoslavia_to_serbia", "saturn_v4_loans_boost", "saturn_v6_regen_ca_reset", "saturn_v7_goalkeeper_training", "saturn_v8_regens_mega_boost", "instant_status_reset"]),
    ("pack_2025", &["loans_same_division", "loans_increase", "comp_world_cup_reputable", "january_champions", "loans_in_europe", "loans_non_eu", "allow_young_and_old", "comp_asian_cup_reputable", "masking_off", "comp_australia_asia", "b_teams_50", "subs_brazil_9", "subs_libertadores_9_5", "subs_french_finals_9_5", "compare_no_confirm", "board_allows_offers", "subs_england_9_5", "offer_values_175m", "halve_signing_fees", "comp_san_marino_euro", "conference_two_up", "subs_italy_9_5", "fitness_nick_v3", "budget_no_nation_bias", "loans_no_4_month_limit", "foreign_england", "first_name_only", "comp_tapani_relegation", "rules_turkey", "national_squad_26", "euro_register_30", "yugoslavia_to_serbia", "saturn_v4_loans_boost", "saturn_v6_regen_ca_reset", "saturn_v7_goalkeeper_training", "saturn_v8_regens_mega_boost", "instant_status_reset"]),
    ("pack_2026", &["loans_same_division", "loans_increase", "comp_world_cup_reputable", "january_champions", "loans_in_europe", "loans_non_eu", "allow_young_and_old", "comp_asian_cup_reputable", "masking_off", "comp_australia_asia", "b_teams_50", "subs_brazil_9", "subs_libertadores_9_5", "subs_french_finals_9_5", "compare_no_confirm", "board_allows_offers", "subs_england_9_5", "offer_values_175m", "halve_signing_fees", "comp_san_marino_euro", "conference_two_up", "subs_italy_9_5", "fitness_nick_v3", "budget_no_nation_bias", "loans_no_4_month_limit", "foreign_england", "first_name_only", "comp_tapani_relegation", "rules_turkey", "national_squad_26", "euro_register_30", "yugoslavia_to_serbia", "saturn_v4_loans_boost", "saturn_v6_regen_ca_reset", "saturn_v7_goalkeeper_training", "saturn_v8_regens_mega_boost", "instant_status_reset"]),
    ("saturn_v1", &["star_players", "manage_any_club", "saturn_v1_younger_regens"]),
    ("saturn_v2", &[]),
    ("saturn_v3", &["saturn_v3_job_nudge"]),
    ("saturn_v4", &["saturn_v4_job_nudge_edit", "jobs_abroad", "saturn_v4_loans_boost"]),
    // Saturn v4 "Australia to Asia": the bytes of comp_australia_asia ("Australia to Asia V2") but five (0x7982ea) and the
    // continent change (Saturn's database has it), done as that option.
    ("saturn_v4", &["comp_australia_asia"]),
    ("saturn_v5", &["loans_no_purchase"]),
    ("saturn_v6", &["saturn_v6_regen_ca_reset", "saturn_v6_regen_tweak_2"]),
    ("saturn_v7", &["saturn_v7_goalkeeper_training"]),
    ("saturn_v8", &["saturn_v8_regens_mega_boost", "china_for_korea"]),
    ("saturn_v9", &[]),
    // The yearly folders (docs/OPTIONS.md): 2020 "PlayerRestrictions" (every yearly pack) carries the
    // Portuguese and Polish limits that are options of the rules group (its English byte is foreign_england's); 2021
    // "Allow Italian loans + January loans until the end of the season" (from 2021) is loans_no_4_month_limit's bytes.
    ("pack_2020", &["foreign_portugal", "foreign_poland"]),
    ("pack_2021", &["foreign_portugal", "foreign_poland", "loans_no_4_month_limit"]),
    ("pack_2022", &["foreign_portugal", "foreign_poland", "loans_no_4_month_limit"]),
    ("pack_2023", &["foreign_portugal", "foreign_poland", "loans_no_4_month_limit"]),
    ("pack_2024", &["foreign_portugal", "foreign_poland", "loans_no_4_month_limit"]),
    ("pack_2025", &["foreign_portugal", "foreign_poland", "loans_no_4_month_limit"]),
    ("pack_2026", &["foreign_portugal", "foreign_poland", "loans_no_4_month_limit"]),
];

/// Packs: 2020 "UpdateGoldenGoals" (every yearly pack): a competition's round table without the golden goal (the tie
/// rule 0x80 taken out of the words the routine writes, the patch's bytes read in each routine by emulating the packs'
/// code with and without them). `changes` = (stage, byte offset in the table, value) for the table `t` built at `stage`.
pub(crate) unsafe fn golden_goals_update(t: u32, stage: u32, changes: &[(i8, u16, u8)], routine: &'static str) {
    if t == 0 || !pack_on(YEARS) {
        return;
    }
    let mut done = false;
    for &(_, off, v) in changes.iter().filter(|c| c.0 == stage as u8 as i8) {
        crate::motor::mem::write_u8(t + off as u32, v);
        done = true;
    }
    if done {
        fixed!("option pack UpdateGoldenGoals", "{}: no golden goal", routine);
    }
}

/// Packs: 2020 "UpdateGoldenGoals" (every yearly pack): the league rule word +0xab that the J-League and the Korean
/// League Cup copy to each match, without its golden goal (0x82 and 0x83 become 0).
pub(crate) unsafe fn golden_goals_rule_word(this: u32, routine: &'static str) {
    if pack_on(YEARS) {
        fixed!("option pack UpdateGoldenGoals", "{}: no golden goal", routine);
        crate::motor::mem::write_u16(this + 0xab, 0);
    }
}

/// Packs: Saturn v3 "Transfer windows edit": the window dates it leaves over Saturn v1 "Transfer Windows" (read by
/// running each rules routine on the 3.9.68 with v1 and with v1 + v3): (rules id, row, the 6 bytes). Most windows
/// close on 31 August and 31 January; Argentina, Brazil, Finland, Japan, South Korea, Poland, Russia and the USA move
/// other dates too.
pub(crate) static SATURN_V3_WINDOW_EDIT: [(u8, u32, [u8; 6]); 51] = [
    (0x01, 0, [0x01, 0x00, 0xff, 0x04, 0x06, 0x01]),
    (0x01, 1, [0x01, 0x00, 0xff, 0x19, 0x08, 0x00]),
    (0x01, 2, [0x01, 0x01, 0xff, 0x17, 0x00, 0x01]),
    (0x01, 3, [0x01, 0x01, 0xff, 0x15, 0x01, 0x00]),
    (0x03, 1, [0x03, 0x00, 0xff, 0x1f, 0x07, 0x00]),
    (0x03, 3, [0x03, 0x01, 0xff, 0x1f, 0x00, 0x00]),
    (0x04, 0, [0x04, 0x00, 0xff, 0x0c, 0x00, 0x01]),
    (0x04, 1, [0x04, 0x00, 0xff, 0x04, 0x03, 0x00]),
    (0x05, 1, [0x05, 0x00, 0xff, 0x1f, 0x07, 0x00]),
    (0x07, 1, [0x07, 0x00, 0xff, 0x1f, 0x07, 0x00]),
    (0x07, 3, [0x07, 0x01, 0xff, 0x1f, 0x00, 0x00]),
    (0x08, 0, [0x08, 0x00, 0xff, 0x11, 0x01, 0x01]),
    (0x08, 1, [0x08, 0x00, 0xff, 0x0a, 0x03, 0x00]),
    (0x08, 2, [0x08, 0x01, 0xff, 0x0a, 0x06, 0x01]),
    (0x08, 3, [0x08, 0x01, 0xff, 0x09, 0x07, 0x00]),
    (0x09, 1, [0x09, 0x00, 0xff, 0x1f, 0x07, 0x00]),
    (0x09, 5, [0x09, 0x02, 0xff, 0x1f, 0x00, 0x00]),
    (0x0a, 1, [0x0a, 0x00, 0xff, 0x1f, 0x07, 0x00]),
    (0x0a, 3, [0x0a, 0x01, 0xff, 0x1f, 0x00, 0x00]),
    (0x0b, 1, [0x0b, 0x00, 0xff, 0x1f, 0x07, 0x00]),
    (0x0b, 3, [0x0b, 0x01, 0xff, 0x1f, 0x00, 0x00]),
    (0x0c, 1, [0x0c, 0x00, 0xff, 0x1f, 0x07, 0x00]),
    (0x0c, 3, [0x0c, 0x01, 0xff, 0x1f, 0x00, 0x00]),
    (0x0e, 1, [0x0e, 0x00, 0xff, 0x1f, 0x07, 0x00]),
    (0x0e, 3, [0x0e, 0x01, 0xff, 0x1f, 0x00, 0x00]),
    (0x0f, 0, [0x0f, 0x00, 0xff, 0x07, 0x00, 0x01]),
    (0x0f, 1, [0x0f, 0x00, 0xff, 0x1f, 0x02, 0x00]),
    (0x0f, 2, [0x0f, 0x01, 0xff, 0x11, 0x06, 0x01]),
    (0x0f, 3, [0x0f, 0x01, 0xff, 0x10, 0x07, 0x00]),
    (0x1b, 0, [0x1b, 0x00, 0xff, 0x06, 0x00, 0x01]),
    (0x1b, 3, [0x1b, 0x01, 0xff, 0x1c, 0x06, 0x00]),
    (0x10, 1, [0x10, 0x00, 0xff, 0x1f, 0x07, 0x00]),
    (0x10, 3, [0x10, 0x01, 0xff, 0x1f, 0x00, 0x00]),
    (0x12, 1, [0x12, 0x00, 0xff, 0x1f, 0x07, 0x00]),
    (0x12, 3, [0x12, 0x01, 0xff, 0x1c, 0x01, 0x00]),
    (0x13, 1, [0x13, 0x00, 0xff, 0x1f, 0x07, 0x00]),
    (0x13, 3, [0x13, 0x01, 0xff, 0x1f, 0x00, 0x00]),
    (0x14, 0, [0x14, 0x00, 0xff, 0x01, 0x06, 0x01]),
    (0x14, 1, [0x14, 0x00, 0xff, 0x1f, 0x07, 0x00]),
    (0x15, 1, [0x15, 0x00, 0xff, 0x1f, 0x07, 0x00]),
    (0x15, 3, [0x15, 0x01, 0xff, 0x1f, 0x00, 0x00]),
    (0x16, 1, [0x16, 0x00, 0xff, 0x1f, 0x07, 0x00]),
    (0x16, 3, [0x16, 0x01, 0xff, 0x1f, 0x00, 0x00]),
    (0x18, 1, [0x18, 0x00, 0xff, 0x1f, 0x07, 0x00]),
    (0x18, 3, [0x18, 0x01, 0xff, 0x1f, 0x00, 0x00]),
    (0x19, 0, [0x19, 0x00, 0xff, 0x0e, 0x01, 0x01]),
    (0x19, 1, [0x19, 0x00, 0xff, 0x08, 0x04, 0x00]),
    (0x19, 2, [0x19, 0x01, 0xff, 0x0a, 0x06, 0x01]),
    (0x19, 3, [0x19, 0x01, 0xff, 0x09, 0x07, 0x00]),
    (0x1a, 1, [0x1a, 0x00, 0xff, 0x1f, 0x07, 0x00]),
    (0x1a, 3, [0x1a, 0x01, 0xff, 0x1f, 0x00, 0x00]),
];

/// Packs: Saturn v2 "Round Name Changes" (every yearly pack): a cup's round names, (stage, byte offset in the table,
/// the 3.9.68's code, the patch's code) for the table `t` built at `stage` (read by running each routine on the 3.9.68
/// with and without the patch). A byte that a later patch already changed (its value is no longer the 3.9.68's) is
/// left as it is: the later patch wins.
pub(crate) unsafe fn round_name_changes(t: u32, stage: u32, changes: &[(i8, u16, u8, u8)], cup: &'static str) {
    if t == 0 {
        return;
    }
    let mut done = false;
    for &(_, off, old, new) in changes.iter().filter(|c| c.0 == stage as u8 as i8) {
        if crate::motor::mem::read_u8(t + off as u32) == old {
            crate::motor::mem::write_u8(t + off as u32, new);
            done = true;
        }
    }
    if done {
        fixed!("option pack Round Name Changes", "{}: the round names", cup);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Saturn v5 "CONCACAF Gold Cup" over the 3.9.68 (by emulation): the semi-finals and the final move to July, the
    /// third-place match stays in August and the final pays nothing.
    #[test]
    fn gold_cup_knockout_moves_the_semis_and_the_final_only() {
        use GoldcupScheduleOp::{J, S, X};
        let months: Vec<(u32, u32)> = GOLD_CUP_KNOCKOUT.iter().filter_map(|o| match *o {
            S(r, _, m, _, _) | J(r, _, m, _, _, _, _) => Some((r, m)),
            _ => None,
        }).collect();
        assert_eq!(months, [(0, 6), (0, 6), (1, 6), (1, 6), (2, 7), (2, 7)]);
        let prizes: Vec<(u32, u32)> = GOLD_CUP_KNOCKOUT.iter().filter_map(|o| match *o {
            X(off, v) if (0xc4..=0xcc).contains(&off) => Some((off, v)),
            _ => None,
        }).collect();
        assert_eq!(prizes, [(0xc4, 0), (0xc8, 0), (0xcc, 0)]);
    }
}
