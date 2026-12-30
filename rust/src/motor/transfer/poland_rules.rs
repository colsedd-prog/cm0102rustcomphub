use super::*;

/// Constructs the Poland transfer rules (rule 18): one window, from 1 July to 20 February;
/// `transfer_rules::FOREIGN_PLAYER_LIMIT` = 5 (base default 50) [inference: the foreign player limit];
/// `transfer_rules::NON_EU_PLAYER_LIMIT` = 5 (default 30). Ret 0x14, `POLAND_RULES::POLAND_RULES`; SEH frame only for
/// the `new`, no destructor on the normal path: the base (`exe::new_transfer_rules`), vtable 0x96e61c, 1 window from
/// `POLAND_TRANSFER_WINDOWS`; `transfer_rules::FOREIGN_PLAYER_LIMIT` = 5 (the base default is 50) [inference: the
/// foreign player limit]; `transfer_rules::NON_EU_PLAYER_LIMIT` = 5 (the default is 30). Returns the object.
/// Original: `POLAND_RULES::POLAND_RULES` (0x7cd830, poland_rules.cpp, thiscall, ret 0x14).
pub(crate) unsafe extern "thiscall" fn construct_poland_rules(this: u32, a1: u32, a2: u32, a3: u32, a4: u32, a5: u32) -> u32 {
    covered!("cqm_3 poland");
    construct_nation_rules(this, [a1, a2, a3, a4, a5], 0x96e61c, 1, &POLAND_TRANSFER_WINDOWS, 0xa786b8, 0x51);
    // option foreign_poland (Xeno Polish Foreign Restrictions Change): no foreign limit in the squad (50)
    write_u8(this + transfer_rules::FOREIGN_PLAYER_LIMIT, if option_on!("foreign_poland") { 50 } else { 5 });
    write_u8(this + transfer_rules::NON_EU_PLAYER_LIMIT, 5);
    this
}

/// Poland's squad limits of a match: five foreign players (byte +2) in every competition.
///
/// `POLAND_RULES::fill_squad_restrictions(fixture, out)`: the 42-byte record at 0xff and byte +2 [inference: the
/// foreign limit in the match squad] 5. The fixture is not read.
/// Original: `POLAND_RULES::fill_squad_restrictions` (0x7cd960, poland_rules.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn poland_rules_fill_squad_restrictions(_this: u32, _fixture: u32, out: u32) {
    covered!("sx21_10 poland squad limits");
    if option_on!("foreign_poland") {
        // option foreign_poland (Xeno Polish Foreign Restrictions Change): 17 foreign players in a match; it wins over
        // the packs' 2 (the option the player ticked on its own)
        fixed!("option foreign_poland", "Polish match: 17 foreigners");
        fill_squad_restrictions_with(out, &[(2, 0x11)]);
        return;
    }
    // Packs: Saturn v5 "Polish match restrictions" (every yearly pack): two. The patch was written for an exe with 3
    // here (its text: 3 -> 2); over the 3.9.68's 5 its byte gives 2 all the same.
    let foreign = if opt_packs::pack_on(opt_packs::S5 | opt_packs::YEARS) { 2 } else { 5 };
    fill_squad_restrictions_with(out, &[(2, foreign)]); // sx21_10: five foreign players in Poland
}

/// Comparer for `poland_rules_fill_squad_restrictions`.
pub(crate) unsafe extern "thiscall" fn compare_poland_rules_fill_squad_restrictions(this: u32, fixture: u32, out: u32) {
    let o = original_fn::<unsafe extern "thiscall" fn(u32, u32, u32)>(IDX_POLAND_RULES_FILL_SQUAD_RESTRICTIONS as u32);
    compare_squad_restrictions("poland_rules_fill_squad_restrictions", o, poland_rules_fill_squad_restrictions, this, fixture, out);
}
