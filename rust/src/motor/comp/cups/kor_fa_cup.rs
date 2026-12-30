use super::*;

/// Rule: the Korean FA Cup at career creation: discipline rule 42 and, with no saved state, the 32 entrants, a 200,000
/// prize fund, the five rounds, the fixture tree, the statistics and the predicted positions (`construct_british_cup`,
/// the WelCup template, checked instruction by instruction: it does not write the bench).
/// Original: `KorFaCup::KorFaCup` (0x66a460, kor_fa_cup.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn construct_kor_fa_cup(this: u32, year: u32, record: u32) -> u32 {
    construct_british_cup(Cup(this), year, record, &KOREAN_FA_CUP, "mwf_20 korean fa cup new")
}

/// Rule: the Korean FA Cup has five single-match rounds, tie rules 0x83: the first round (32 teams, all entering) drawn
/// 21/10 and played 30/10; the round of 16 drawn 31/10 and played 3/11; the quarter-finals (category 6) drawn 4/11 and
/// played 7/11; the semi-finals drawn 8/11 and played 17/11; the final drawn 18/11 and played 25/11 at venue 4; no
/// prize per round (a share of the fund). Outside stage −1 it writes nothing and returns 0; out of memory, the box at
/// line 0x9e and 0 (`fra_super_create_single_stage_round_table`).
/// Original: `KorFaCup::create_round_table` (0x66a720, kor_fa_cup.cpp, thiscall, ret 0x10).
pub(crate) unsafe extern "thiscall" fn kor_fa_cup_create_round_table(this: u32, stage: u32, rounds: *mut i16, extra: *mut i16, out: *mut i32) -> u32 {
    let t = kor_fa_cup_create_round_table_before_round_names(this, stage, rounds, extra, out);
    // Packs: Saturn v2 "Round Name Changes" (every yearly pack): the round names of the cup (codes "Round of 16/32/64"
    // over the 9th, 10th and 11th rounds' texts).
    if opt_packs::pack_on(opt_packs::S2 | opt_packs::YEARS) {
        opt_packs::round_name_changes(t, stage, &[(-1, 7, 30, 100), (-1, 111, 40, 110)], "Korean FA Cup");
    }
    t
}

/// The body of `kor_fa_cup_create_round_table` as the 3.9.68 (and the other patches) build the table.
unsafe fn kor_fa_cup_create_round_table_before_round_names(this: u32, stage: u32, rounds: *mut i16, extra: *mut i16, out: *mut i32) -> u32 {
    let t = kor_fa_cup_create_round_table_body(this, stage, rounds, extra, out);
    // Packs: 2020 "UpdateGoldenGoals" (every yearly pack): no golden goal in this competition's ties.
    opt_packs::golden_goals_update(t, stage, &GOLDEN_GOALS_KOR_FA_CUP_CREATE_ROUND_TABLE, "KorFaCup::create_round_table");
    t
}

/// The golden goal tie rules that 2020 "UpdateGoldenGoals" changes in this routine's table: (stage, byte offset, value): the bytes that differ in the yearly packs' table.
pub(crate) const GOLDEN_GOALS_KOR_FA_CUP_CREATE_ROUND_TABLE: [(i8, u16, u8); 5] = [(-1, 0xd, 0x3), (-1, 0x75, 0x3), (-1, 0xdd, 0x3), (-1, 0x145, 0x3), (-1, 0x1ad, 0x3)];

/// The table of `kor_fa_cup_create_round_table` as the 3.9.68 writes it.
unsafe fn kor_fa_cup_create_round_table_body(this: u32, stage: u32, rounds: *mut i16, extra: *mut i16, out: *mut i32) -> u32 {
    // option china_for_korea (chinapatch, 0x66a7e1..0x66aac1): the Chinese FA Cup's dates and rules
    let table: &[FraSuperCupRound] = if option_on!("china_for_korea") { &CHINESE_FA_CUP_ROUNDS } else { &KOREAN_FA_CUP_ROUNDS };
    fra_super_create_single_stage_round_table(Cup(this), stage, rounds, extra, out, table, KOR_FA_CUP_FILE, 0x9e, "mwf_20 korean fa cup rounds", |_| {})
}

/// Rule: the Korean FA Cup takes 32 clubs: 22 clubs of the competition's nation (the record's `competition::NATION`)
/// outside the K League (`KEY_CLUB_COMP_KOREAN_LEAGUE`), up to 100 found among the first [`G_CLUB_COUNT`] − 2 ×
/// [`G_NATION_COUNT`] clubs, sorted by reputation and shuffled (`exe::comp_util_sort_and_shuffle_top_clubs`(list, n,
/// 22), cdecl), then the K League clubs while the list has room. Seed (+4) and status (+5) 0.
///
/// `team_count` = 32; the list (`exe::crt_malloc` of 32 × 6 into `cup::TEAM_TABLE`; out of memory: the box at line
/// 0x11c and −1). Returns 1 when the list is full, otherwise 0. Defect of the original: the 22 are copied even when
/// fewer were found (the rest is stack garbage; here, null clubs).
/// Original: `KorFaCup::collect_entrants` (0x66aaf0, kor_fa_cup.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn kor_fa_cup_collect_entrants(this: u32) -> i32 {
    let this = Cup(this);
    this.set_team_count(0x20);
    let l = exe::crt_malloc(0xc0);
    this.set_team_table(l);
    if l == 0 {
        show_error_at(KOR_FA_CUP_FILE, 0x11c);
        return -1;
    }
    let nation = read_usize(read_usize(this.addr() + 4) + competition::NATION);
    // option china_for_korea (chinapatch, 0x66abb2, 0x66abee, 0x66abfe, 0x66ac4c, 0x66ac5a): the Chinese league row,
    // 17 clubs from outside it (the league has 15)
    let league = opt_start::korea(KEY_CLUB_COMP_KOREAN_LEAGUE);
    let outside: u32 = if option_on!("china_for_korea") { 0x11 } else { 0x16 };
    let mut pool = [0u32; 100];
    let mut n: i8 = 0;
    let limit = (read_usize(G_CLUB_COUNT) as i32).wrapping_sub((read_usize(G_NATION_COUNT) as i32).wrapping_mul(2));
    let mut club = read_usize(G_CLUB_TABLE);
    let mut i: i16 = 0;
    while (i as i32) < limit {
        let cn = read_usize(club + club::NATION);
        let d = read_usize(club + club::DIVISION);
        if cn != 0 && !(d != 0 && read_usize(d) == read_usize(league)) && cn == nation && n < 0x64 {
            pool[n as u32 as usize] = club;
            n += 1;
        }
        i = i.wrapping_add(1);
        club = club.wrapping_add(club::SIZE);
    }
    exe::comp_util_sort_and_shuffle_top_clubs(pool.as_mut_ptr() as u32, n as i16 as u16 as u32, outside as u32); // mwf20: the 22 non-league clubs drawn
    for k in 0..outside {
        write_usize(this.team_table() + 6 * k, pool[k as usize]);
        write_u8(this.team_table() + 6 * k + 4, 0);
        write_u8(this.team_table() + 6 * k + 5, 0);
    }
    covered!("mwf_20 korean fa cup entrants");
    let mut k: i32 = outside as i32;
    let mut club = read_usize(G_CLUB_TABLE);
    let mut i: i16 = 0;
    while (i as i32) < read_usize(G_CLUB_COUNT) as i32 {
        let d = read_usize(club + club::DIVISION);
        if d != 0 && read_usize(d) == read_usize(league) && k < this.team_count() as i32 {
            write_usize(this.team_table() + 6 * k as u32, club);
            write_u8(this.team_table() + 6 * k as u32 + 4, 0); // mwf20: the K League seed
            write_u8(this.team_table() + 6 * k as u32 + 5, 0);
            k += 1;
        }
        i = i.wrapping_add(1);
        club = club.wrapping_add(club::SIZE);
    }
    (k == this.team_count() as i32) as i32
}

/// Comparer for `construct_kor_fa_cup` (only the original runs; then the plan).
pub(crate) unsafe extern "thiscall" fn compare_construct_kor_fa_cup(this: u32, year: u32, record: u32) -> u32 {
    let o = original_fn::<unsafe extern "thiscall" fn(u32, u32, u32) -> u32>(IDX_CONSTRUCT_KOR_FA_CUP as u32);
    compare_british_cup_ctor("construct_kor_fa_cup", Cup(this), year, record, &KOREAN_FA_CUP, || o(this, year, record))
}

/// Comparer for `kor_fa_cup_create_round_table` (side by side, the written rounds compared).
pub(crate) unsafe extern "thiscall" fn compare_kor_fa_cup_create_round_table(this: u32, stage: u32, rounds: *mut i16, extra: *mut i16, out: *mut i32) -> u32 {
    let o = original_fn::<unsafe extern "thiscall" fn(u32, u32, *mut i16, *mut i16, *mut i32) -> u32>(IDX_KOR_FA_CUP_CREATE_ROUND_TABLE as u32);
    compare_cup_round_table("kor_fa_cup_create_round_table", stage, rounds, extra, out, || o(this, stage, rounds, extra, out), |r, e, s| kor_fa_cup_create_round_table(this, stage, r, e, s))
}

/// Comparer for `kor_fa_cup_collect_entrants` (side by side with the random generator restored: the club, seed and
/// status of every entry).
pub(crate) unsafe extern "thiscall" fn compare_kor_fa_cup_collect_entrants(this: u32) -> i32 {
    let o = original_fn::<unsafe extern "thiscall" fn(u32) -> i32>(IDX_KOR_FA_CUP_COLLECT_ENTRANTS as u32);
    compare_entrants_with_seeds("kor_fa_cup_collect_entrants", Cup(this), || o(this), || kor_fa_cup_collect_entrants(this), |_| true)
}

/// The season turnover of the Korean FA Cup: last season's entrant, round and tie tables freed, the season archived in the
/// statistics, the year moved on by one and the entrants, the round table and the tie tree rebuilt; finally the predicted positions (virtual `comp_vtable::SET_PREDICTED_POSITIONS`), whose eax it returns.
///
/// The cup turnover template (`start_new_cup_season`, checked instruction by instruction against the sisters): `cup::SEASON_CLOSED` = 0;
/// the team table (`cup::TEAM_TABLE`) and the round table (`cup::ROUND_TABLE`) freed (`exe::crt_free`) and zeroed; the
/// ties of each round (`cup::TIE_TABLES`, `cup::ROUND_COUNT` rounds) freed and zeroed, then the array; with statistics,
/// Comp_Stats::archive_season_and_reset (`exe::comp_stats_archive_season_and_reset`, thiscall(stats, 1), ret 4); the
/// year (`cup::YEAR`) up by one; `cup::CURRENT_ROUND` = 0 and `cup::RUN_BY_STAGES` = 0. Then, each with its own box
/// (kor_fa_cup.cpp, lines 0x185, 0x18c and 0x193) when it returns a negative value: the entrants (KorFaCup::collect_entrants at 0x66aaf0, thiscall, ret 0), the round
/// table (virtual `comp_vtable::SET_UP_RULES`) and the tie tree (virtual `cup_vtable::MAP_FIXTURE_TREE`).
/// After a box the copy returns 0 (the original returns the box's eax; the turnover's caller does not read it).
/// Original: `KorFaCup::start_new_season` (0x66acc0, kor_fa_cup.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn kor_fa_cup_start_new_season(this: u32) -> u32 {
    start_new_cup_season(Cup(this), 0x66aaf0, 0x9eb0e8, [0x185, 0x18c, 0x193], 1, "mwf_2 Korean FA Cup rollover") // mwf2: the turnover of the Korean FA Cup
}

/// Comparer for `kor_fa_cup_start_new_season`: only the original runs (it frees and rebuilds the cup); the year must go up by one.
pub(crate) unsafe extern "thiscall" fn compare_kor_fa_cup_start_new_season(this: u32) -> u32 {
    let o = original_fn::<unsafe extern "thiscall" fn(u32) -> u32>(IDX_KOR_FA_CUP_START_NEW_SEASON as u32);
    compare_cup_new_season("kor_fa_cup_start_new_season", Cup(this), || o(this))
}

/// The constructor shared by the Scottish Challenge Cup, the Scottish Cup and the Welsh Cup (the same template,
/// checked instruction by instruction: only the vtable, the bench, the discipline rule, the prize fund, the entrants
/// routine, the source file and the lines change).
///
/// Cup::Cup (`exe::new_cup`, mov ecx -> thiscall, ret 0); the record (+4), the vtable, the year (`cup::YEAR`, word) =
/// `year`; `cup::CURRENT_ROUND` = 0, `cup::STAGE_INDEX` = 0xff, `cup::CURRENT_STAGE` = −1, `cup::STAGE_COUNT` = 0,
/// `cup::CLUB_SIDES` = 1, the bench (`cup::SUBSTITUTES_NAMED`, `cup::SUBSTITUTIONS_ALLOWED`; the Welsh Cup leaves them),
/// the discipline rule (`cup::DISCIPLINE_INDEX`) and `cup::RUN_BY_STAGES` = 0. If the saved state loads
/// (Cup::load_from_disk 0x51fc00, push 1; mov ecx -> thiscall, ret 4; nonzero), returns this.
///
/// Otherwise (a new career): the entrants (0 = the error box of the first line and this; the original tests `test eax,
/// eax`, so the −1 of an allocation failure goes on); the prize fund (`cup::PRIZE_FUND`); the round table of stage −1
/// (virtual +0x3c: push 0; push &STAGE_LABEL; push &ROUND_COUNT; push −1; thiscall, ret 0x10) into `cup::ROUND_TABLE`;
/// the fixture tree (Cup::map_fixture_tree 0x518790, thiscall, ret 0; 0 = the box of the second line); the statistics
/// (operator new `exe::crt_operator_new(0x5ce)` and Comp_Stats::Comp_Stats `exe::new_comp_stats(new, this)`, under the
/// original's SEH frame) into +8 (null: the box of the third line); finally the predicted positions (Cup::rank_teams
/// 0x5223a0, thiscall, ret 0). Returns this.
pub(crate) unsafe fn construct_british_cup(this: Cup, year: u32, record: u32, e: &BritishCupSpec, ramo: &'static str) -> u32 {
    let t = League(this.addr());
    exe::new_cup(this);
    write_usize(t.addr() + league::COMPETITION, record);
    write_usize(t.addr(), e.vtable);
    write_u16(t.addr() + cup::YEAR, year as u16);
    write_u8(t.addr() + cup::CURRENT_ROUND, 0);
    write_u8(t.addr() + cup::STAGE_INDEX, 0xff);
    write_u32(t.addr() + cup::CURRENT_STAGE, 0xffff_ffff);
    write_u32(t.addr() + cup::STAGE_COUNT, 0);
    write_u8(t.addr() + cup::CLUB_SIDES, 1);
    if let Some((named, allowed)) = e.bench {
        write_u8(t.addr() + cup::SUBSTITUTES_NAMED, named);
        write_u8(t.addr() + cup::SUBSTITUTIONS_ALLOWED, allowed);
    }
    // option china_for_korea (chinapatch, 0x66a4bb -> 0x5bf154): the Korean FA Cup names 7 substitutes
    if e.vtable == 0x96cd30 && option_on!("china_for_korea") {
        write_u8(t.addr() + cup::SUBSTITUTES_NAMED, 7);
    }
    write_u8(t.addr() + cup::DISCIPLINE_INDEX, e.discipline);
    write_u8(t.addr() + cup::RUN_BY_STAGES, 0);
    if exe::cup_load_from_disk(t, 1) != 0 {
        return t.addr();
    }
    covered!(ramo);
    let entrants: unsafe extern "thiscall" fn(u32) -> i32 = core::mem::transmute(e.entrants as usize);
    if entrants(t.addr()) == 0 {
        show_error_at(e.file, e.rows[0]);
        return t.addr();
    }
    write_u32(t.addr() + cup::PRIZE_FUND, e.prize_fund);
    let table = cup_rounds(t.addr());
    write_usize(t.addr() + cup::ROUND_TABLE, table);
    let tree: unsafe extern "thiscall" fn(u32) -> i32 = core::mem::transmute(FN_CUP_MAP_FIXTURE_TREE as usize);
    if tree(t.addr()) == 0 {
        show_error_at(e.file, e.rows[1]);
        return t.addr();
    }
    let n = exe::crt_operator_new(0x5ce);
    let s = if n != 0 { exe::new_comp_stats(n, this) } else { 0 };
    t.set_comp_stats(s);
    if s == 0 {
        show_error_at(e.file, e.rows[2]);
        return t.addr();
    }
    exe::cup_rank_teams(t);
    t.addr()
}

/// Comparer for the cup constructors: only the original runs (it allocates the entrants, the rounds and the
/// statistics); then the plan: the returned this, the vtable, the year, the record and the discipline rule and, in a
/// new career with statistics, the prize fund, the bench and the round table.
pub(crate) unsafe fn compare_british_cup_ctor(name: &str, this: Cup, year: u32, record: u32, e: &BritishCupSpec, original: impl FnOnce() -> u32) -> u32 {
    let t = League(this.addr());
    let loaded = league_will_load_saved_state(record);
    let r = original();
    let mut ok = r == t.addr() && read_usize(t.addr()) == e.vtable && built_year_ok(read_u16(t.addr() + cup::YEAR), year as u16) && t.competition().addr() == record
        && read_u8(t.addr() + cup::DISCIPLINE_INDEX) == e.discipline;
    if !loaded && t.comp_stats() != 0 {
        ok = ok && read_u32(t.addr() + cup::PRIZE_FUND) == e.prize_fund && read_usize(t.addr() + cup::ROUND_TABLE) != 0;
        if let Some((named, allowed)) = e.bench {
            ok = ok && read_u8(t.addr() + cup::SUBSTITUTES_NAMED) == named && read_u8(t.addr() + cup::SUBSTITUTIONS_ALLOWED) == allowed;
        }
    }
    SCOREBOARD.record(ok, || format!("{}({:#x}) [year arg {}, record arg {:#x}, loaded {}]: returned {:#x}, vtable {:#x}, year {}, record {:#x}, discipline {}, prize fund {}, bench {}/{}, rounds {:#x}",
        name, t.addr(), year as u16, record, loaded, r, read_usize(t.addr()), read_u16(t.addr() + cup::YEAR), t.competition().addr(), read_u8(t.addr() + cup::DISCIPLINE_INDEX),
        read_u32(t.addr() + cup::PRIZE_FUND), read_u8(t.addr() + cup::SUBSTITUTES_NAMED), read_u8(t.addr() + cup::SUBSTITUTIONS_ALLOWED), read_usize(t.addr() + cup::ROUND_TABLE)));
    r
}

/// The Korean FA Cup: the Cup bench defaults (not written), discipline rule 42 (Korea), a prize fund of 200,000.
pub(crate) const KOREAN_FA_CUP: BritishCupSpec = BritishCupSpec {
    vtable: 0x96cd30,
    bench: None,
    discipline: discipline_rule::KOREA,
    prize_fund: 0x30d40,
    entrants: 0x66aaf0,
    file: KOR_FA_CUP_FILE,
    rows: [0x45, 0x53, 0x5a],
};

/// The Korean FA Cup: five single-match rounds in October and November; no prize per round won (−1 = a share of the
/// fund).
/// The FA Cup with the option china_for_korea (chinapatch, read from its bytes): from 22 March to 1 October, the final
/// over two legs 28 days apart.
pub(crate) const CHINESE_FA_CUP_ROUNDS: [FraSuperCupRound; 5] = [
    cql12r((22, 3, 0, 0), (1, 4, 0, 2, 2, 0), 0x28, (0, 0x83, 0), 4, (0x20, 0x10, 0x20, 0), (0, 1, 3), (0, 0xffffffff, 0)),
    cql12r((2, 4, 0, 3), (29, 4, 0, 2, 2, 0), 0x32, (0, 0x83, 0), 4, (0x10, 8, 0, 0), (0, 1, 8), (0, 0xffffffff, 0)),
    cql12r((30, 4, 0, 3), (24, 6, 0, 2, 2, 0), 0x78, (0, 0x83, 3), 6, (8, 4, 0, 0), (0, 1, 0), (0, 0xffffffff, 0)),
    cql12r((25, 6, 0, 3), (21, 7, 0, 2, 2, 0), 0x82, (0, 0x83, 3), 6, (4, 2, 0, 0), (0, 1, 0), (0, 0xffffffff, 0)),
    cql12r((22, 7, 0, 3), (1, 10, 0, 4, 2, 0), 0x96, (0, 0, 0x83), 6, (2, 1, 0, 0), (0, 2, 28), (0, 0xffffffff, 0)),
];

pub(crate) const KOREAN_FA_CUP_ROUNDS: [FraSuperCupRound; 5] = [
    cql12r((0x15, 9, 0, 0), (0x1e, 9, 0, 2, 2, 0), 0x1e, (0, 0x83, 0), 4, (0x20, 0x10, 0x20, 0), (0, 1, 3), (0, 0xffffffff, 0)), // mwf20: the first round
    cql12r((0x1f, 9, 0, 3), (3, 0xa, 0, 5, 1, 0), 0x28, (0, 0x83, 0), 4, (0x10, 8, 0, 0), (0, 1, 8), (0, 0xffffffff, 0)),
    cql12r((4, 0xa, 0, 6), (7, 0xa, 0, 2, 2, 0), 0x78, (0, 0x83, 3), 6, (8, 4, 0, 0), (0, 1, 0), (0, 0xffffffff, 0)),
    cql12r((8, 0xa, 0, 3), (0x11, 0xa, 0, 5, 1, 0), 0x82, (0, 0x83, 3), 6, (4, 2, 0, 0), (0, 1, 0), (0, 0xffffffff, 0)),
    cql12r((0x12, 0xa, 0, 6), (0x19, 0xa, 0, 6, 1, 4), 0x96, (0, 0x83, 0), 6, (2, 1, 0, 0), (0, 1, 7), (0, 0xffffffff, 0)),
];

/// The source file of the Korean FA Cup's error boxes.
pub(crate) const KOR_FA_CUP_FILE: u32 = 0x9eb0e8;

/// Destroys the Korean FA Cup (`drop_national_cup`).
/// Original: `KorFaCup::~KorFaCup` (0x66a650, kor_fa_cup.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn drop_kor_fa_cup(this: u32) {
    drop_national_cup(this, 0x96cd30);
}

pub(crate) unsafe extern "thiscall" fn compare_drop_kor_fa_cup(this: u32) {
    original_fn::<unsafe extern "thiscall" fn(u32)>(IDX_DROP_KOR_FA_CUP as u32)(this)
}

/// The scalar deleting destructor of the Korean FA Cup: `KorFaCup::~KorFaCup` (0x66a650),
/// called through its detour, and, with bit 0 of `flags`, the object (`delete_through`). Returns the object.
/// Original: `KorFaCup::scalar_deleting_destructor` (0x66a630, kor_fa_cup.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn delete_kor_fa_cup(this: u32, flags: u32) -> u32 {
    delete_through(this, flags, 0x66a650)
}

pub(crate) unsafe extern "thiscall" fn compare_delete_kor_fa_cup(this: u32, flags: u32) -> u32 {
    original_fn::<unsafe extern "thiscall" fn(u32, u32) -> u32>(IDX_DELETE_KOR_FA_CUP as u32)(this, flags)
}
