use super::*;

/// Rule: the Polish League Cup takes 36 clubs in 2001 and 34 afterwards, all class 0: the Second Division clubs that
/// came up from below (or have no last division), then the other Second Division clubs, then the First Division clubs
/// placed below 7th last season, then those placed up to 7th, each in database order until the list is full; returns
/// 1 when it is full.
///
/// `team_count` = 36 when the cup's year (+0x40) is 2001, else 34; the list (`exe::crt_malloc` of 6 × team_count; out
/// of memory: the box of pol_lge_cup.cpp at line 0x168 and −1). Four passes over the clubs (a 16-bit index up to
/// [`G_CLUB_COUNT`]), each adding at the next entry while the count is below `team_count`: division id of
/// `KEY_CLUB_COMP_POLISH_SECOND_DIVISION` with no `club::LAST_DIVISION` or one whose id is neither the First nor the
/// Second Division's; the same division with a last division that is one of them; division id of
/// `KEY_CLUB_COMP_POLISH_FIRST_DIVISION` with `club::LAST_POSITION` (a signed byte) above 7; and at most 7. Class and
/// status 0. Returns count == `team_count`.
/// Original: `PolLgeCup::collect_entrants` (0x7cad30, pol_lge_cup.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn pol_lge_cup_collect_entrants(this: u32) -> i32 {
    let this = Cup(this);
    if copa_argentina("the entrants") {
        return copa_argentina_collect_entrants(this);
    }
    let mut k = 0i32;
    this.set_team_count(if read_i16(this.addr() + cup::YEAR) == 0x7d1 { 0x24 } else { 0x22 });
    let l = exe::crt_malloc((this.team_count() as i32 * 6) as u32);
    this.set_team_table(l);
    if l == 0 {
        show_error_at(0xa785d4, 0x168);
        return -1;
    }
    covered!("mwd_30 polish league cup entrants");
    for pass in 0..4 {
        let mut club = read_usize(G_CLUB_TABLE);
        let mut i = 0i16;
        while (i as i32) < read_usize(G_CLUB_COUNT) as i32 {
            let d = read_usize(club + club::DIVISION);
            let fits = if pass < 2 {
                d != 0 && read_usize(d) == read_usize(KEY_CLUB_COMP_POLISH_SECOND_DIVISION) && k < this.team_count() as i32 && {
                    let last = read_usize(club + club::LAST_DIVISION);
                    let upper = last != 0 && (read_usize(last) == read_usize(KEY_CLUB_COMP_POLISH_FIRST_DIVISION) || read_usize(last) == read_usize(KEY_CLUB_COMP_POLISH_SECOND_DIVISION));
                    if pass == 0 { !upper } else { upper }
                }
            } else {
                d != 0 && read_usize(d) == read_usize(KEY_CLUB_COMP_POLISH_FIRST_DIVISION) && k < this.team_count() as i32 && {
                    let pos = read_i8(club + club::LAST_POSITION);
                    if pass == 2 { pos > 7 } else { pos < 8 } // mwd30: the First Division, the lower half first
                }
            };
            if fits {
                set_cup_entry(this, k as u32, club, 0);
                k += 1;
            }
            i = i.wrapping_add(1);
            club = club.wrapping_add(club::SIZE);
        }
    }
    (k == this.team_count() as i32) as i32
}

/// Packs: Saturn v2 "Copa Argentina" (every yearly pack): the Polish League Cup's class becomes the Copa Argentina
/// (its code rewritten in place; the Polish League Cup is no longer created and Argentina gets a third competition,
/// built with this class on the key of the Argentine Metropolitan Zone, renamed "Copa Argentina").
pub(crate) fn copa_argentina(what: &str) -> bool {
    let on = opt_packs::pack_on(opt_packs::S2 | opt_packs::YEARS);
    if on {
        fixed!("option pack Copa Argentina", "{}", what);
    }
    on
}

/// The divisions of the Copa Argentina's passes (`copa_argentina_collect_entrants`), and whether a pass takes only
/// Argentine clubs (`club::NATION`) and its limit of entries (0 = the team count).
const COPA_ARGENTINA_PASSES: [(u32, bool, i32); 4] = [(KEY_CLUB_COMP_ARGENTINE_PREMIER_DIVISION, true, 0x30), (KEY_CLUB_COMP_ARGENTINE_SECOND_DIVISION, true, 0),
    (KEY_CLUB_COMP_ARGENTINE_THIRD_DIVISION, false, 0), (KEY_CLUB_COMP_BRAZILIAN_NATIONAL_FIRST_DIVISION, false, 0)];

/// How many clubs the Copa Argentina's passes would take (at most 64).
pub(crate) unsafe fn copa_argentina_fill() -> i32 {
    let argentina = read_usize(G_NATION_TABLE) + read_usize(KEY_NATION_ARGENTINA) * 0x122;
    let mut n = 0i32;
    for &(key, own, limit) in &COPA_ARGENTINA_PASSES {
        for i in 0..read_usize(G_CLUB_COUNT) as i32 {
            let c = read_usize(G_CLUB_TABLE) + i as u32 * club::SIZE;
            if comp_id_at(c, club::DIVISION) == Some(read_usize(key)) && (!own || read_usize(c + club::NATION) == argentina) && n < if limit != 0 { limit } else { 0x40 } {
                n += 1;
            }
        }
    }
    n
}

/// Packs: Saturn v2 "Copa Argentina": `collect_entrants` as the patch writes it (at 0x7cac11): 64 entrants (0x180
/// bytes; out of memory the box of line 0x15a and −1), class and status 0, by their current division: the Argentine
/// clubs of the Premier Division up to 48, then those of the Second, then the clubs of the Argentine Third Division and of
/// the key 0x9cf9ec (the Brazilian National First Division in the 3.9.68's keys: the bytes say so) until the list is
/// full; returns whether it is.
unsafe fn copa_argentina_collect_entrants(this: Cup) -> i32 {
    this.set_team_count(0x40);
    let l = exe::crt_malloc(0x180);
    this.set_team_table(l);
    if l == 0 {
        show_error_at(0xa785d4, 0x15a);
        return -1;
    }
    let argentina = read_usize(G_NATION_TABLE) + read_usize(KEY_NATION_ARGENTINA) * 0x122;
    let mut n = 0i32;
    for &(key, own, limit) in &COPA_ARGENTINA_PASSES {
        enter_clubs_pass(this, &mut n, || read_usize(G_CLUB_COUNT) as i32, limit == 0 && !own, |c, n| {
            comp_id_at(c, club::DIVISION) == Some(read_usize(key)) && (!own || read_usize(c + club::NATION) == argentina) && n < if limit != 0 { limit } else { this.team_count() as i32 }
        });
    }
    (n == this.team_count() as i32) as i32
}

/// Packs: Saturn v2 "Copa Argentina": the round table the patch writes (read by running it): 64 clubs from 5 January
/// (drawn 1 November), single legs on weekday 6 with venue 0x2a, the final on 10 May (venue 0x400, 727,000 to the
/// winner); the second round counts 16 ties of 32 teams with no new ones (its "first new" 0x14).
pub(crate) const COPA_ARGENTINA_ROUNDS: [FraSuperCupRound; 6] = [
    cql12r((1, 0xa, 0, 0), (5, 0, 1, 6, 1, 0x2a), 0xa, (0, 3, 0), 4, (0x40, 0x20, 0x40, 0), (0, 1, 0), (0, 0, 0)),
    cql12r((6, 0, 1, 0), (0xc, 0, 1, 6, 1, 0x2a), 0x14, (0, 1, 0), 4, (0x20, 0x10, 0, 0x14), (0, 1, 0), (0, 0, 0)),
    cql12r((0xd, 0, 1, 0), (0xe, 4, 1, 6, 1, 0x2a), 0x1e, (0, 1, 0), 4, (0x10, 8, 0, 0), (0, 1, 0), (0, 0, 0)),
    cql12r((0xf, 4, 1, 0), (0x15, 4, 1, 6, 1, 0x2a), 0x78, (0, 1, 0), 4, (8, 4, 0, 0), (0, 1, 0), (0, 0, 0)),
    cql12r((0x16, 4, 1, 0), (3, 5, 1, 6, 1, 0x2a), 0x82, (0, 1, 0), 4, (4, 2, 0, 0), (0, 1, 0), (0, 0, 0)),
    cql12r((3, 5, 1, 0), (0xa, 5, 1, 6, 1, 0x400), 0x96, (0, 3, 0), 6, (2, 1, 0, 0), (0, 1, 0), (0, 0xb17d8, 0)),
];

/// Packs: Saturn v2 "Copa Argentina": the Polish League Cup's constructor with the discipline rule 3 (was 0x1f).
pub(crate) const COPA_ARGENTINA: EastNationCup = EastNationCup { discipline: 3, ..POLISH_LEAGUE_CUP };

/// Comparer for `pol_lge_cup_collect_entrants` (side by side, every entry compared).
pub(crate) unsafe extern "thiscall" fn compare_pol_lge_cup_collect_entrants(this: u32) -> i32 {
    let o = original_fn::<unsafe extern "thiscall" fn(u32) -> i32>(IDX_POL_LGE_CUP_COLLECT_ENTRANTS as u32);
    compare_entrants_with_seeds("pol_lge_cup_collect_entrants", Cup(this), || o(this), || pol_lge_cup_collect_entrants(this), |_| true)
}

/// Rule: the Polish League Cup at career creation: discipline rule 0x1f and, with no saved state, its entrants, a
/// 400,000 prize fund, the rounds (7 substitutes and 3 substitutions set after them), the fixture tree, the statistics
/// and the predicted positions (`construct_east_nation_cup`).
/// Original: `PolLgeCup::PolLgeCup` (0x7ca4e0, pol_lge_cup.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn construct_pol_lge_cup(this: u32, year: u32, record: u32) -> u32 {
    let spec = if copa_argentina("the cup built with discipline rule 3") { &COPA_ARGENTINA } else { &POLISH_LEAGUE_CUP };
    construct_east_nation_cup(Cup(this), year, record, spec, "mwd_18 polish league cup new")
}

/// Comparer for `construct_pol_lge_cup`.
pub(crate) unsafe extern "thiscall" fn compare_construct_pol_lge_cup(this: u32, year: u32, record: u32) -> u32 {
    let o = original_fn::<unsafe extern "thiscall" fn(u32, u32, u32) -> u32>(IDX_CONSTRUCT_POL_LGE_CUP as u32);
    compare_east_nation_cup_ctor("construct_pol_lge_cup", Cup(this), year, record, &POLISH_LEAGUE_CUP, || o(this, year, record))
}

/// Rule: the Polish League Cup season turnover, as the Croatian Cup's, with its entrants (`PolLgeCup::collect_entrants`
/// 0x7cad30; lines 0x1f3, 0x1fa, 0x201 of pol_lge_cup.cpp).
/// Original: `PolLgeCup::start_new_season` (0x7cafe0, pol_lge_cup.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn pol_lge_cup_start_new_season(this: u32) -> u32 {
    start_new_cup_season(Cup(this), 0x7cad30, 0xa785d4, [0x1f3, 0x1fa, 0x201], 1, "mwd_9 polish league cup turnover")
}

/// Comparer for `pol_lge_cup_start_new_season`.
pub(crate) unsafe extern "thiscall" fn compare_pol_lge_cup_start_new_season(this: u32) -> u32 {
    let o = original_fn::<unsafe extern "thiscall" fn(u32) -> u32>(IDX_POL_LGE_CUP_START_NEW_SEASON as u32);
    compare_cup_new_season("pol_lge_cup_start_new_season", Cup(this), || o(this))
}

/// The Polish League Cup: discipline rule 0x1f, 400,000 prize fund, the substitutes written after the round table.
pub(crate) const POLISH_LEAGUE_CUP: EastNationCup = EastNationCup {
    vtable: 0x96e414,
    discipline: 0x1f,
    entrants: 0x7cad30,
    prize: Some(0x61a80),
    late_substitutes: true,
    stage_vector: false,
    rank: true,
    file: 0xa785d4,
    rows: [0x3b, 0x4a, 0x51],
};

/// Destroys the Polish League Cup (`drop_national_cup`).
/// Original: `PolLgeCup::~PolLgeCup` (0x7ca6d0, pol_lge_cup.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn drop_pol_lge_cup(this: u32) {
    drop_national_cup(this, 0x96e414);
}

pub(crate) unsafe extern "thiscall" fn compare_drop_pol_lge_cup(this: u32) {
    original_fn::<unsafe extern "thiscall" fn(u32)>(IDX_DROP_POL_LGE_CUP as u32)(this)
}

/// The scalar deleting destructor of the Polish League Cup: `PolLgeCup::~PolLgeCup` and, with bit 0 of `flags`, the object (`delete_through`).
/// Original: `PolLgeCup::scalar_deleting_destructor` (0x7ca6b0, pol_lge_cup.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn delete_pol_lge_cup(this: u32, flags: u32) -> u32 {
    delete_through(this, flags, 0x7ca6d0)
}

pub(crate) unsafe extern "thiscall" fn compare_delete_pol_lge_cup(this: u32, flags: u32) -> u32 {
    original_fn::<unsafe extern "thiscall" fn(u32, u32) -> u32>(IDX_DELETE_POL_LGE_CUP as u32)(this, flags)
}

/// The rounds of the Polish League Cup: a prize fund of 400,000 and the round table (`set_up_prize_rounds`), then 7
/// substitutes named and 3 substitutions allowed. Returns 1.
/// Original: `PolLgeCup::set_up_rounds` (0x7cb190, pol_lge_cup.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn pol_lge_cup_set_up_rounds(this: u32) -> i32 {
    let cup = Cup(this);
    let r = set_up_prize_rounds(cup, 400_000);
    covered!("cx03_6 polish league cup rounds");
    cup.set_substitutes_named(7);
    cup.set_substitutions_allowed(3);
    r
}

/// rule: the Polish League Cup has six two-legged rounds, all played on weekday 2: two rounds of 18 clubs in July (19/7
/// with all 18, 26/7 with 9 new ones), the round of 16 on 30/8 (7 new ones), the quarter-finals on 21/2, the
/// semi-finals on 21/3 and the final on 9/5 of the next year; in 2001 an opening round of 4 clubs on 12/7 comes first
/// and the first round has 16 new clubs; prizes from 4,000/2,000 per tie in the opening round to 120,000/60,000 in the
/// final; category 4 up to the round of 16, 6 after.
///
/// Outside stage −1 (the byte), 0; at −1 (`fra_super_create_single_stage_round_table`): `out` (if requested) = 0, the
/// rounds = 6, or 7 when the cup year (`cup::YEAR`) is 2001, the extra = 0, the table (`exe::crt_malloc` of 0x68 per
/// round; out of memory, the box of line 0x9c of pol_lge_cup.cpp and 0) with the rounds of
/// `POLISH_LEAGUE_CUP_2001_ROUNDS` or `POLISH_LEAGUE_CUP_ROUNDS`; then the first match day of the 26/7 round (index
/// rounds − 5: `exe::cup_set_round_match_day`(table, round, slot 0, any weekday, time and code, venue 0), cdecl). The
/// original writes each round's fields after its dates and patches the code and the new-club counts of the earlier
/// round while building the next one: the same bytes in the end.
/// Original: `PolLgeCup::create_round_table` (0x7ca7a0, pol_lge_cup.cpp, thiscall, ret 0x10).
pub(crate) unsafe extern "thiscall" fn pol_lge_cup_create_round_table(this: u32, stage: u32, rounds: *mut i16, extra: *mut i16, out: *mut i32) -> u32 {
    let cup = Cup(this);
    if copa_argentina("the round table") {
        return fra_super_create_single_stage_round_table(cup, stage, rounds, extra, out, &COPA_ARGENTINA_ROUNDS, 0xa785d4, 0x9c, "cx03_6 polish league cup round table", |_| {});
    }
    let table: &[FraSuperCupRound] = if cup.year() == 2001 { &POLISH_LEAGUE_CUP_2001_ROUNDS } else { &POLISH_LEAGUE_CUP_ROUNDS };
    let t = fra_super_create_single_stage_round_table(cup, stage, rounds, extra, out, table, 0xa785d4, 0x9c, "cx03_6 polish league cup round table", |_| {});
    if t != 0 {
        exe::cup_set_round_match_day(t, table.len() as i32 - 5, 0, -1, -1, -1, 0); // cx03_6: the round of 16's match day
    }
    t
}

pub(crate) unsafe extern "thiscall" fn compare_pol_lge_cup_set_up_rounds(this: u32) -> i32 {
    let o = original_fn::<unsafe extern "thiscall" fn(u32) -> i32>(IDX_POL_LGE_CUP_SET_UP_ROUNDS as u32);
    compare_set_up_prize_rounds("pol_lge_cup_set_up_rounds", Cup(this), || o(this), || pol_lge_cup_set_up_rounds(this))
}

/// Comparer for `pol_lge_cup_create_round_table` (side by side, the written rounds compared).
pub(crate) unsafe extern "thiscall" fn compare_pol_lge_cup_create_round_table(this: u32, stage: u32, rounds: *mut i16, extra: *mut i16, out: *mut i32) -> u32 {
    let o = original_fn::<unsafe extern "thiscall" fn(u32, u32, *mut i16, *mut i16, *mut i32) -> u32>(IDX_POL_LGE_CUP_CREATE_ROUND_TABLE as u32);
    compare_cup_round_table("pol_lge_cup_create_round_table", stage, rounds, extra, out, || o(this, stage, rounds, extra, out), |r, e, s| pol_lge_cup_create_round_table(this, stage, r, e, s))
}

/// The Polish League Cup of 2001: an opening round of 4 clubs, then the six rounds of the other years shifted by one.
pub(crate) const POLISH_LEAGUE_CUP_2001_ROUNDS: [FraSuperCupRound; 7] = [
    cql12r((5, 6, 0, 2), (0xc, 6, 0, 2, 2, 0), 0xa, (0, 0, 1), 4, (4, 2, 4, 0), (0, 2, 3), (0, 0xfa0, 0x7d0)),
    cql12r((0x10, 6, 0, 6), (0x13, 6, 0, 2, 2, 0), 0x14, (0, 0, 1), 4, (0x12, 9, 0x10, 4), (0, 2, 3), (0, 0x1770, 0xbb8)),
    cql12r((0x17, 6, 0, 6), (0x1a, 6, 0, 2, 2, 0), 0x1e, (0, 0, 1), 4, (0x12, 9, 9, 0x14), (0, 2, 7), (0, 0x2710, 0x1388)),
    cql12r((6, 7, 0, 6), (0x1e, 7, 0, 2, 2, 0), 0x28, (0, 0, 1), 4, (0x10, 8, 7, 0x1d), (0, 2, 7), (0, 0xafc8, 0x61a8)),
    cql12r((0xa, 8, 0, 6), (0x15, 1, 1, 2, 2, 0), 0x78, (0, 0, 1), 6, (8, 4, 0, 0), (0, 2, 7), (0, 0xd6d8, 0x7530)),
    cql12r((4, 2, 1, 6), (0x15, 2, 1, 2, 2, 0), 0x82, (0, 0, 1), 6, (4, 2, 0, 0), (0, 2, 0xe), (0, 0xfde8, 0x88b8)),
    cql12r((5, 3, 1, 3), (9, 4, 1, 2, 2, 0), 0x96, (0, 0, 1), 6, (2, 1, 0, 0), (0, 2, 8), (0, 0x1d4c0, 0xea60)),
];

/// The Polish League Cup of the other years: six two-legged rounds from June to April.
pub(crate) const POLISH_LEAGUE_CUP_ROUNDS: [FraSuperCupRound; 6] = [
    cql12r((0x10, 6, 0, 6), (0x13, 6, 0, 2, 2, 0), 0xa, (0, 0, 1), 4, (0x12, 9, 0x12, 0), (0, 2, 3), (0, 0x1770, 0xbb8)),
    cql12r((0x17, 6, 0, 6), (0x1a, 6, 0, 2, 2, 0), 0x14, (0, 0, 1), 4, (0x12, 9, 9, 0x12), (0, 2, 7), (0, 0x2710, 0x1388)),
    cql12r((6, 7, 0, 6), (0x1e, 7, 0, 2, 2, 0), 0x1e, (0, 0, 1), 4, (0x10, 8, 7, 0x1b), (0, 2, 7), (0, 0xafc8, 0x61a8)),
    cql12r((0xa, 8, 0, 6), (0x15, 1, 1, 2, 2, 0), 0x78, (0, 0, 1), 6, (8, 4, 0, 0), (0, 2, 7), (0, 0xd6d8, 0x7530)),
    cql12r((4, 2, 1, 6), (0x15, 2, 1, 2, 2, 0), 0x82, (0, 0, 1), 6, (4, 2, 0, 0), (0, 2, 0xe), (0, 0xfde8, 0x88b8)),
    cql12r((5, 3, 1, 3), (9, 4, 1, 2, 2, 0), 0x96, (0, 0, 1), 6, (2, 1, 0, 0), (0, 2, 8), (0, 0x1d4c0, 0xea60)),
];
