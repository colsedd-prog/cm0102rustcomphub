use super::*;

/// Rule: the Leinster Senior Cup is a 16-club knockout of single matches: the first round drawn on 1/8 and played on
/// 23/8, the quarter-finals drawn 25/8 and played 18/10, the semi-finals drawn 20/10 and played 17/1 of the next year
/// and the final drawn 19/1 and played on 14/3, each moved to its weekday; tie rule 3 [inference: extra time and
/// penalties]; category 4; the tie winner's prize is a share of the prize fund (−1).
///
/// The cup's virtual `comp_vtable::CREATE_SCHEDULE` (create_round_table(stage, &rounds, &extra, &out)): only for stage
/// −1; `out` (when given) = 0, `rounds` = 4, `extra` = 0; the table (`exe::crt_malloc` of 4 × 0x68; out of memory, the
/// error box at line 0x9d and 0) with `LEINSTER_SENIOR_CUP_ROUNDS` (`eng_cc_cup_create_single_stage_round_table`,
/// checked instruction by instruction). Returns the table.
/// Original: `IreLeinsterCup::create_round_table` (0x636760, ire_leinster_cup.cpp, thiscall, ret 0x10).
pub(crate) unsafe extern "thiscall" fn ire_leinster_cup_create_round_table(this: u32, stage: u32, rounds: *mut i16, extra: *mut i16, out: *mut i32) -> u32 {
    let t = ire_leinster_cup_create_round_table_before_round_names(this, stage, rounds, extra, out);
    // Packs: Saturn v2 "Round Name Changes" (every yearly pack): the round names of the cup (codes "Round of 16/32/64"
    // over the 9th, 10th and 11th rounds' texts).
    if opt_packs::pack_on(opt_packs::S2 | opt_packs::YEARS) {
        opt_packs::round_name_changes(t, stage, &[(-1, 7, 10, 40)], "Leinster Senior Cup");
    }
    t
}

/// The body of `ire_leinster_cup_create_round_table` as the 3.9.68 (and the other patches) build the table.
unsafe fn ire_leinster_cup_create_round_table_before_round_names(this: u32, stage: u32, rounds: *mut i16, extra: *mut i16, out: *mut i32) -> u32 {
    let mut t = LEINSTER_SENIOR_CUP_ROUNDS;
    // Packs: Saturn v6 "Ireland - Russia swap" and Saturn v6 "Irish Leinster Senior Cup fixtures" (the folder only): from
    // March to a final on 3 October.
    if ireland_russia_swap() {
        fixed!("option pack Ireland - Russia swap", "the Leinster Senior Cup from March to October");
        set_round_dates(&mut t, &[((25, 2, 0, 1), (2, 3, 0, 0, 2)), ((3, 3, 0, 1), (21, 4, 0, 0, 2)), ((22, 4, 0, 1), (3, 8, 0, 0, 2)), ((5, 8, 0, 2), (3, 9, 0, 1, 2))]);
        // Packs: Saturn v8 "Republic Of Ireland fixtures reschedule": the first draw on 27 March, the final on 2 October.
        if ireland_fixtures_v8("the Leinster Senior Cup final on 2 October") {
            t[0].draw.0 = 27;
            t[3].game.0 = 2;
        }
    }
    eng_cc_cup_create_single_stage_round_table(Cup(this), stage, rounds, extra, out, &t, 0x9e9f0c, 0x9d, "mwa_2 leinster cup rounds")
}

pub(crate) unsafe extern "thiscall" fn compare_ire_leinster_cup_create_round_table(this: u32, stage: u32, rounds: *mut i16, extra: *mut i16, out: *mut i32) -> u32 {
    let o = original_fn::<unsafe extern "thiscall" fn(u32, u32, *mut i16, *mut i16, *mut i32) -> u32>(IDX_IRE_LEINSTER_CUP_CREATE_ROUND_TABLE as u32);
    compare_cup_round_table("ire_leinster_cup_create_round_table", stage, rounds, extra, out, || o(this, stage, rounds, extra, out),
        |r, e, s| ire_leinster_cup_create_round_table(this, stage, r, e, s))
}

/// Rule: the Leinster Senior Cup takes 16 clubs: four of the Leinster Senior League (the best, shuffled among the top
/// twelve) and the Premier and First Division clubs based in Leinster.
/// Original: `IreLeinsterCup::select_clubs` (0x636a80, ire_leinster_cup.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn ire_leinster_cup_select_clubs(this: u32) -> i32 {
    select_leinster_cup_clubs(Cup(this)).0
}

pub(crate) unsafe extern "thiscall" fn compare_ire_leinster_cup_select_clubs(this: u32) -> i32 {
    let o = original_fn::<unsafe extern "thiscall" fn(u32) -> i32>(IDX_IRE_LEINSTER_CUP_SELECT_CLUBS as u32);
    compare_irish_cup_entrants("ire_leinster_cup_select_clubs", Cup(this), false, || o(this), || select_leinster_cup_clubs(Cup(this)))
}

/// Rule: at the season turn the Leinster Senior Cup is rebuilt: last edition's tables are freed, the statistics
/// archived, the year goes up by one and the clubs, the rules, the tie tree and the predicted positions are made again.
///
/// The knockout cups' turnover (`start_new_cup_season`, checked instruction by instruction against BraCup's: only the
/// entrant routine, IreLeinsterCup::select_clubs 0x636a80, the file and the error box lines 0x167, 0x16e and 0x175
/// change).
/// Original: `IreLeinsterCup::start_new_season` (0x636c20, ire_leinster_cup.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn ire_leinster_cup_start_new_season(this: u32) -> u32 {
    start_new_cup_season(Cup(this), 0x636a80, 0x9e9f0c, [0x167, 0x16e, 0x175], 1, "mwa_2 leinster cup turnover")
}

pub(crate) unsafe extern "thiscall" fn compare_ire_leinster_cup_start_new_season(this: u32) -> u32 {
    let o = original_fn::<unsafe extern "thiscall" fn(u32) -> u32>(IDX_IRE_LEINSTER_CUP_START_NEW_SEASON as u32);
    compare_cup_new_season("ire_leinster_cup_start_new_season", Cup(this), || o(this))
}

/// Rule: the Leinster Senior Cup is a cup of one nation's clubs of the game's year, with a 100,000 prize fund, 5
/// substitutes on the bench and 3 substitutions, under the Irish discipline rules; with nothing saved, its 16 clubs, the
/// rounds, the tie tree, the statistics and the final ranking are made.
///
/// `construct_irish_cup` with `LEINSTER_SENIOR_CUP_CONSTRUCTOR` (checked instruction by instruction against
/// JapEmpCup::JapEmpCup).
/// Original: `IreLeinsterCup::IreLeinsterCup` (0x6364a0, ire_leinster_cup.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn construct_ire_leinster_cup(this: u32, year: u32, record: u32) -> u32 {
    construct_irish_cup(Cup(this), year, record, &LEINSTER_SENIOR_CUP_CONSTRUCTOR, "mwa_7 leinster cup new") // mwa7: the Leinster cup
}

pub(crate) unsafe extern "thiscall" fn compare_construct_ire_leinster_cup(this: u32, year: u32, record: u32) -> u32 {
    let o = original_fn::<unsafe extern "thiscall" fn(u32, u32, u32) -> u32>(IDX_CONSTRUCT_IRE_LEINSTER_CUP as u32);
    compare_irish_cup_constructor("construct_ire_leinster_cup", this, year, record, &LEINSTER_SENIOR_CUP_CONSTRUCTOR, || o(this, year, record))
}

/// The body of `ire_leinster_cup_select_clubs`; returns (the routine's return, the entries it writes).
///
/// `cup::TEAM_COUNT` = 16; the entrant table (`exe::crt_malloc` of 0x60 into `cup::TEAM_TABLE`; out of memory, the
/// error box at line 0x108 and −1). One pass over the clubs (`irish_cup_club_count`): a club of the Leinster Senior
/// League (`KEY_CLUB_COMP_IRISH_LEINSTER_SENIOR_LEAGUE`) goes into a local pool while it holds fewer than 40;
/// otherwise a Premier or First Division club based in Leinster (`ire_club_is_in_leinster`) takes the next entry from
/// entry 4 on (club and status 0), up to the 16. The database of 2001 has the 12 that fill it; with fewer, as in those of
/// today, the original leaves what the heap had in the last entries and may close the game: here they go to the next clubs
/// of the pool. (With 13 it writes past the table.) Then the pool is sorted and its best shuffled (`exe::comp_util_sort_and_shuffle_top_clubs`(pool, size, 4))
/// and its first four take entries 0 to 3 (status 0). The class byte (+4) is not written. Returns 1.
pub(crate) unsafe fn select_leinster_cup_clubs(this: Cup) -> (i32, i32) {
    this.set_team_count(0x10);
    // (Packs: 2021 "Irish Leinster Senior Cup fix V2" gives the table room for a 13th Leinster club, which nobody reads:
    // here the table stops at its 16.)
    // Packs: 2022 "Leinster Cup Add Aditional Leinster League Team" (the yearly packs from 2022 on): five clubs of the
    // Leinster Senior League (entries 0 to 4), the League of Ireland clubs from entry 5.
    let five = opt_packs::pack_on(opt_packs::Y2022 | opt_packs::YEARS_2023_ON);
    if five {
        fixed!("option pack Leinster Senior Cup", "5 Leinster Senior League clubs");
    }
    let (league_clubs, first_slot) = if five { (5u32, 0x18) } else { (4, 0x12) };
    let t = exe::crt_calloc(0x10, 6);
    this.set_team_table(t);
    if t == 0 {
        show_error_at(0x9e9f0c, 0x108);
        return (-1, 0);
    }
    // simplification: the original's pool is the uninitialised stack; with fewer than four Leinster Senior League clubs
    // the copy would take nulls where the original took leftovers (the career's league has more)
    let mut pool = [0u32; 40];
    let mut n = 0i16;
    let mut slot = 0u32;
    let mut i = 0i32;
    while i < irish_cup_club_count() {
        let c = club_at(i as i32);
        if let Some(id) = irish_club_division_id(c) {
            if n < 0x28 && id == read_usize(KEY_CLUB_COMP_IRISH_LEINSTER_SENIOR_LEAGUE) {
                pool[n as u32 as usize] = c.addr();
                n += 1;
            } else if (id == read_usize(KEY_CLUB_COMP_IRISH_PREMIER_DIVISION) || id == read_usize(KEY_CLUB_COMP_IRISH_FIRST_DIVISION)) && ire_club_is_in_leinster(c) && slot < 6 * (16 - league_clubs) {
                slot += 6;
                write_usize(this.team_table() + slot + cup_team_entry::CLUB + first_slot, c.addr()); // mwa2: the League of Ireland clubs from Leinster
                write_u8(this.team_table() + slot + cup_team_entry::STATUS + first_slot, 0);
            }
        }
        i += 1;
    }
    covered!("mwa_2 leinster cup clubs");
    exe::comp_util_sort_and_shuffle_top_clubs(pool.as_mut_ptr() as u32, n as i32 as u32, league_clubs as u32);
    for k in 0..league_clubs { // mwa2: the four best of the Leinster Senior League
        write_usize(this.team_table() + k * 6, pool[k as usize]);
        write_u8(this.team_table() + k * 6 + 5, 0);
    }
    for k in league_clubs + slot / 6..16 {
        write_usize(this.team_table() + k * 6, pool[(k - slot / 6) as usize]);
    }
    (1, 16)
}

/// The Leinster Senior Cup: four knockout rounds of single matches (no replay) for 16 clubs, from August to a final in
/// March of the next year; tie rule 3 [inference]; category 4.
pub(crate) const LEINSTER_SENIOR_CUP_ROUNDS: [EngCcCupCupRound; 4] = [
    cql10r((1, 7, 0, 1), (0x17, 7, 0, 2, 2, 0), 0xa, (0, 3, 0), 4, (0x10, 8, 0x10, 0), (0, 1, 0), (0, 0xffffffff, 0)), // mwa2: the first round of the Leinster cup
    cql10r((0x19, 7, 0, 4), (0x12, 9, 0, 2, 2, 0), 0x78, (0, 3, 0), 4, (8, 4, 0, 0), (0, 1, 0), (0, 0xffffffff, 0)),
    cql10r((0x14, 9, 0, 4), (0x11, 0, 1, 2, 2, 0), 0x82, (0, 3, 0), 4, (4, 2, 0, 0), (0, 1, 0), (0, 0xffffffff, 0)),
    cql10r((0x13, 0, 1, 2), (0xe, 2, 1, 2, 2, 0), 0x96, (0, 3, 0), 4, (2, 1, 0, 0), (0, 1, 0), (0, 0xffffffff, 0)),
];

/// The Leinster Senior Cup's constructor: the vtable 0x96bd80, the same as the Challenge Cup's otherwise (5 and 3,
/// Irish rules, 100,000, the final ranking), with IreLeinsterCup::select_clubs (0x636a80) and the lines 0x44, 0x52 and
/// 0x59 of ire_leinster_cup.cpp.
pub(crate) const LEINSTER_SENIOR_CUP_CONSTRUCTOR: IrishCupConstructor = IrishCupConstructor { vtable: 0x96bd80, bench: Some((5, 3)), discipline: discipline_rule::IRELAND,
    entrants: 0x636a80, fails_when_negative: false, prize: Some(0x186a0), rank: true, file: 0x9e9f0c, rows: [0x44, 0x52, 0x59] };

/// Whether the club's stadium town is in Leinster (the exe's ire_club_is_in_leinster 0x6399c0, push club; add esp, 4 ->
/// cdecl, a gap function of ire_pres_cup.cpp not yet ported: Dublin, Bray, Longford, Dundalk, Drogheda, Athlone or
/// Kilkenny).
pub(crate) unsafe fn ire_club_is_in_leinster(club: Club) -> bool {
    exe::ire_club_is_in_leinster(club) != 0
}

/// Destroys the Leinster Cup (`drop_national_cup`).
/// Original: `IreLeinsterCup::~IreLeinsterCup` (0x636690, ire_leinster_cup.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn drop_ire_leinster_cup(this: u32) {
    drop_national_cup(this, 0x96bd80);
}

pub(crate) unsafe extern "thiscall" fn compare_drop_ire_leinster_cup(this: u32) {
    original_fn::<unsafe extern "thiscall" fn(u32)>(IDX_DROP_IRE_LEINSTER_CUP as u32)(this)
}

/// The scalar deleting destructor of the Leinster Cup: `IreLeinsterCup::~IreLeinsterCup` (0x636690),
/// called through its detour, and, with bit 0 of `flags`, the object (`delete_through`). Returns the object.
/// Original: `IreLeinsterCup::scalar_deleting_destructor` (0x636670, ire_leinster_cup.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn delete_ire_leinster_cup(this: u32, flags: u32) -> u32 {
    delete_through(this, flags, 0x636690)
}

pub(crate) unsafe extern "thiscall" fn compare_delete_ire_leinster_cup(this: u32, flags: u32) -> u32 {
    original_fn::<unsafe extern "thiscall" fn(u32, u32) -> u32>(IDX_DELETE_IRE_LEINSTER_CUP as u32)(this, flags)
}
