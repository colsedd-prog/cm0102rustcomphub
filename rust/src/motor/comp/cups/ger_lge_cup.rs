use super::*;

/// Rule: the German League Cup (Ligapokal) takes 6 clubs: the Bundesliga's top six of last season minus the German Cup
/// holder, who enters as the sixth; entries 4 and 5 (the best-placed one after the holder, and the holder) are class 1.
///
/// `team_count` = 6. A local list of 6 slots, zeroed; over the clubs (up to [`G_CLUB_COUNT`] read once) while fewer
/// than 6 are counted: a club whose `club::LAST_DIVISION` is the Bundesliga's record (`KEY_CLUB_COMP_GERMAN_FIRST_DIVISION`)
/// and whose `club::LAST_POSITION` (a signed byte) is 1..6 goes to slot position − 1 (the count goes up even when a
/// slot is overwritten). Short of 6: the box of ger_lge_cup.cpp at line 0x11d, then over the clubs (the count read
/// again) while short of 6: a German club (nation id `KEY_NATION_GERMANY`) of the same last division with a last
/// position above 6 goes to the first empty slot (the count goes up even when none is empty). The list
/// (`exe::crt_calloc`(team_count, 6) into `cup::TEAM_TABLE`; out of memory: the box at line 0x13d and −1). Entry 5 =
/// the latest winner of the German Cup (`exe::comp_util_get_latest_placed_club`(record of `KEY_CLUB_COMP_GERMAN_CUP`,
/// 0)); none: the box at line 0x146 and 0. Then entries 4, 3, 2, 1, 0 each take the first slot that is set and is not
/// the holder (the slot is cleared); none: the entry stays empty. Class and status 0 for all, class 1 for entries 4
/// and 5. Returns 1.
/// Original: `GerLgeCup::collect_entrants` (0x5dc700, ger_lge_cup.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn ger_lge_cup_collect_entrants(this: u32) -> i32 {
    // Packs: 2020 "FIFA World Club Cup" (every yearly pack) and Saturn v5 "FIFA World Club Cup": the class plays the
    // FIFA World Club Cup; Saturn v1 "World Club Championship" (written under them): its own World Club Championship.
    if opt_packs::pack_on(opt_packs::FIFA_WORLD_CLUB_CUP) {
        return fifa_world_club_cup_entrants(this);
    }
    if opt_packs::pack_on(opt_packs::S1) {
        return world_club_championship_entrants(this);
    }
    let this = Cup(this);
    let mut slots = [0u32; 6];
    this.set_team_count(6);
    let first = comp_record_of(KEY_CLUB_COMP_GERMAN_FIRST_DIVISION);
    let mut n: i16 = 0;
    let count = read_usize(G_CLUB_COUNT) as i32;
    let mut club = read_usize(G_CLUB_TABLE);
    let mut i = 0i32;
    while i < count && n < 6 {
        let pos = read_i8(club + club::LAST_POSITION);
        if read_usize(club + club::LAST_DIVISION) == first && pos < 7 && pos > 0 {
            slots[(pos - 1) as u32 as usize] = club;
            n += 1;
        }
        i += 1;
        club = club.wrapping_add(club::SIZE);
    }
    if n != 6 {
        show_error_at(0x9cd450, 0x11d);
        let mut club = read_usize(G_CLUB_TABLE);
        let mut i = 0i32;
        while i < read_usize(G_CLUB_COUNT) as i32 && n < 6 {
            let nation = read_usize(club + club::NATION);
            if nation != 0 && read_usize(nation) == read_usize(KEY_NATION_GERMANY) && read_usize(club + club::LAST_DIVISION) == first && read_i8(club + club::LAST_POSITION) > 6 {
                if let Some(s) = slots.iter_mut().find(|s| **s == 0) {
                    *s = club;
                }
                n += 1;
            }
            i += 1;
            club = club.wrapping_add(club::SIZE);
        }
    }
    let l = exe::crt_calloc(this.team_count() as i32 as u32, 6);
    this.set_team_table(l);
    if l == 0 {
        show_error_at(0x9cd450, 0x13d);
        return -1;
    }
    write_usize(l + cup_team_entry::CLUB + 0x1e, exe::comp_util_get_latest_placed_club(comp_record_of(KEY_CLUB_COMP_GERMAN_CUP), 0));
    if read_usize(this.team_table() + cup_team_entry::CLUB + 0x1e) == 0 {
        show_error_at(0x9cd450, 0x146);
        return 0;
    }
    covered!("mwc_23 german league cup entrants");
    let mut e = 4i32;
    while e >= 0 {
        if let Some(s) = slots.iter_mut().find(|s| **s != 0 && **s != read_usize(this.team_table() + cup_team_entry::CLUB + 0x1e)) {
            write_usize(this.team_table() + 6 * e as u32, *s);
            *s = 0;
        }
        e -= 1;
    }
    for k in 0..6u32 {
        write_u8(this.team_table() + 6 * k + 4, 0);
        write_u8(this.team_table() + 6 * k + 5, 0);
        if k >= 4 { // mwc23: the holder and the best placed after him seeded
            write_u8(this.team_table() + 6 * k + 4, 1);
        }
    }
    1
}

/// Packs: 2020 "FIFA World Club Cup" (every yearly pack; GerLgeCup::collect_entrants 0x5dc700 rewritten): 6 clubs
/// (`team_count`; the team table `exe::crt_malloc`(0x24), out of memory the box of line 0xc2 and −1), the latest
/// winners of the CONCACAF Champions Cup, of the African Champions League (the record at index 0x70), of the Asian
/// Champions Cup, of the Oceania Club Championship, of the Champions League and of the Libertadores, in that order; when
/// the CONCACAF and the Libertadores winners are the same club, the first place is the Libertadores runner-up (none:
/// the box of line 0xe0 and 0). The status bytes of the first two entries zeroed (the patch leaves the others as the
/// allocation had them); returns 1. With no CONCACAF winner the patch jumps into the middle of its runner-up code with
/// an unbalanced stack: here the box of line 0xcb and 0.
pub(crate) unsafe fn fifa_world_club_cup_entrants(this: u32) -> i32 {
    let cup = Cup(this);
    cup.set_team_count(6);
    let t = exe::crt_malloc(0x24);
    cup.set_team_table(t);
    if t == 0 {
        show_error_at(0x9cd450, 0xc2);
        return -1;
    }
    let latest = |record: u32, place: u32| exe::comp_util_get_latest_placed_club(record, place);
    write_usize(t, latest(comp_record_of(KEY_CLUB_COMP_CONCACAF_CHAMPIONS_CUP), 0));
    if read_usize(t) == 0 {
        show_error_at(0x9cd450, 0xcb);
        return 0;
    }
    let african_cl = read_usize(G_CLUB_COMP_TABLE).wrapping_add(0x70 * 0x6b);
    write_usize(t + 6, latest(african_cl, 0));
    write_usize(t + 0xc, latest(comp_record_of(KEY_CLUB_COMP_ASIAN_CHAMPIONS_CUP), 0));
    write_usize(t + 0x12, latest(comp_record_of(KEY_CLUB_COMP_OCEANIA_CLUB_CHAMPIONSHIP), 0));
    write_usize(t + 0x18, latest(comp_record_of(KEY_CLUB_COMP_UEFA_EUROPEAN_CHAMPIONS_LEAGUE), 0));
    write_usize(t + 0x1e, latest(comp_record_of(KEY_CLUB_COMP_SOUTH_AMERICAN_COPA_LIBERTADORES), 0));
    if read_usize(t) == read_usize(t + 0x1e) {
        write_usize(t, latest(comp_record_of(KEY_CLUB_COMP_SOUTH_AMERICAN_COPA_LIBERTADORES), 1));
        if read_usize(t) == 0 {
            show_error_at(0x9cd450, 0xe0);
            return 0;
        }
    }
    for k in [4u32, 5, 0xa, 0xb] {
        write_u8(t + k, 0);
    }
    fixed!("option pack FIFA World Club Cup", "the clubs: {:x?}", (0..6).map(|k| read_usize(t + 6 * k)).collect::<Vec<_>>());
    1
}

/// Packs: Saturn v1 "World Club Championship" (GerLgeCup::collect_entrants 0x5dc700 rewritten after
/// WorldClubChamp::pick_entrants): 6 clubs (`team_count`; the team table `exe::crt_malloc`(0x24), out of memory the box
/// of line 0x3fb and 0). The host of the edition is looked up (`HostCountry::find_hosts` with the competition's id and
/// the year; none: a random nation drawn) and then not used. The patch shows the box of line 0x402 when there is no
/// host: with the hosts of Saturn v1 "World Club Cup hosting" that is every edition before 2015, so the box is left out. The six entries are
/// `WorldClubChamp::pick_entrant` of Africa, Asia, North America, Oceania and South America (no club competition named)
/// and of Europe with the Champions League, each with the entry number as the count of the list it checks (the list read
/// as dwords over the 6-byte entries, as the patch does). The status bytes are left as the allocation had them. Returns 1.
pub(crate) unsafe fn world_club_championship_entrants(this: u32) -> i32 {
    let cup = Cup(this);
    cup.set_team_count(6);
    let t = exe::crt_malloc(0x24);
    cup.set_team_table(t);
    if t == 0 {
        show_error_at(0x9cd450, 0x3fb);
        return 0;
    }
    let (mut host, mut second) = (0i32, 0i32);
    if exe::hostcountry_find_hosts(read_usize(G_HOST_COUNTRY), read_i32(read_usize(this + 4)) as u32, cup.year() as u16 as u32, &mut host, &mut second, 1) == 0 {
        // the patch's box of line 0x402 would show at every edition: no host entry has the FIFA Club World
        // Championship before 2015 (Saturn v1 "World Club Cup hosting"); left out, the draw kept
        fixed!("option pack World Club Championship", "no host for {} (the box of line 0x402 left out)", cup.year());
        exe::utils_random(read_i32(G_NATION_COUNT));
    }
    let pick: unsafe extern "thiscall" fn(u32, i32, i32, u32, u32, i32) -> u32 = core::mem::transmute(FN_WORLD_CLUB_CHAMP_PICK_ENTRANT as usize);
    let continents = [KEY_CONTINENT_AFRICA, KEY_CONTINENT_ASIA, KEY_CONTINENT_NORTH_AMERICA, KEY_CONTINENT_OCEANIA, KEY_CONTINENT_SOUTH_AMERICA, KEY_CONTINENT_EUROPE];
    for (k, &key) in continents.iter().enumerate() {
        let comp = if k == 5 { read_i32(KEY_CLUB_COMP_UEFA_EUROPEAN_CHAMPIONS_LEAGUE) } else { -1 };
        write_usize(t + ((6 * k) as u32), pick(this, read_i32(key), -1, t, k as u32, comp));
    }
    fixed!("option pack World Club Championship", "the clubs: {:x?}", (0..6).map(|k| read_usize(t + 6 * k)).collect::<Vec<_>>());
    1
}

/// Comparer for `ger_lge_cup_collect_entrants` (side by side, every entry compared).
///
/// The holder comes from `comp_util_get_latest_placed_club` (0x4afd80), which re-sorts the global competition history
/// table (`[0xae23d4]`, `[0xae237c]` records of 0x1a bytes) with the CRT's unstable qsort on every call: run twice, the
/// second call can see records of equal key in another order. So the copy runs on the history as the original saw it,
/// and the original's history is put back after it (310th batch's real game: `list false` on the six entries).
pub(crate) unsafe extern "thiscall" fn compare_ger_lge_cup_collect_entrants(this: u32) -> i32 {
    let o = original_fn::<unsafe extern "thiscall" fn(u32) -> i32>(IDX_GER_LGE_CUP_COLLECT_ENTRANTS as u32);
    let hist = || (read_usize(0xae23d4), read_usize(0xae237c) * 0x1a);
    let snap = |(p, n): (u32, u32)| if p == 0 { Vec::new() } else { core::slice::from_raw_parts(p as *const u8, n as usize).to_vec() };
    let put = |p: u32, v: &[u8]| if p != 0 && !v.is_empty() { core::ptr::copy_nonoverlapping(v.as_ptr(), p as *mut u8, v.len()) };
    let before = core::cell::RefCell::new(Vec::new());
    let after = core::cell::RefCell::new(Vec::new());
    let lists = core::cell::RefCell::new((Vec::new(), Vec::new()));
    let entries = |t: u32| (0..6).map(|k| if t == 0 { 0 } else { read_usize(t + 6 * k) }).collect::<Vec<_>>();
    let r = compare_entrants_with_seeds("ger_lge_cup_collect_entrants", Cup(this), || {
        *before.borrow_mut() = snap(hist());
        let r = o(this);
        *after.borrow_mut() = snap(hist());
        lists.borrow_mut().0 = entries(Cup(this).team_table());
        r
    }, || {
        put(hist().0, &before.borrow());
        let r = ger_lge_cup_collect_entrants(this);
        lists.borrow_mut().1 = entries(Cup(this).team_table());
        put(hist().0, &after.borrow());
        r
    }, |_| true);
    let l = lists.borrow();
    if l.0 != l.1 {
        linha(&format!("engine: ger_lge_cup_collect_entrants lists original {:x?} rust {:x?}", l.0, l.1));
    }
    r
}

/// At the season turn the German League Cup is rebuilt: last edition's tables freed, the history archived, the year +1,
/// the entrants (GerLgeCup::collect_entrants), the rounds, the tie tree and the predicted positions.
///
/// The knockout-cup turnover template (`usa_mls_all_stars_cup_start_new_season`), checked instruction by instruction
/// against `JapSuper::start_new_season`: only the entrants routine (`GerLgeCup::collect_entrants`, thiscall, ret 0),
/// the source file and the box lines (0x1ac, 0x1b3, 0x1ba) change.
/// Original: `GerLgeCup::start_new_season` (0x5dc9e0, ger_lge_cup.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn ger_lge_cup_start_new_season(this: u32) -> u32 {
    usa_mls_all_stars_cup_start_new_season(Cup(this), 0x5dc700, 0x9cd450, [0x1ac, 0x1b3, 0x1ba], 1, true, "mwc_15 ger lge cup turnover") // mwc15: the German League Cup
}

/// Comparer for `ger_lge_cup_start_new_season`: only the original runs; the year goes up by one
/// (`compare_cup_new_season`).
pub(crate) unsafe extern "thiscall" fn compare_ger_lge_cup_start_new_season(this: u32) -> u32 {
    let o = original_fn::<unsafe extern "thiscall" fn(u32) -> u32>(IDX_GER_LGE_CUP_START_NEW_SEASON as u32);
    compare_cup_new_season("ger_lge_cup_start_new_season", Cup(this), || o(this))
}

/// The German League Cup is born with discipline rule 13; with no saved state, the entrants
/// (GerLgeCup::collect_entrants), the round table, the tie tree (a failure is a negative return), the statistics and
/// the predicted positions (`construct_nation_cup`).
/// Original: `GerLgeCup::GerLgeCup` (0x5dc0e0, ger_lge_cup.cpp, thiscall, ret 8).
pub(crate) unsafe extern "thiscall" fn construct_ger_lge_cup(this: u32, year: u32, record: u32) -> u32 {
    // Packs: 2020 "German Subs Increase" (every yearly pack): the constructor's 6 and 3 become 9 and 5. 2020 "FIFA World
    // Club Cup" (every yearly pack) and Saturn v5 "FIFA World Club Cup": the class plays the FIFA World Club Cup: club
    // sides 2 and no discipline rule (0x5dc145, 0x5dc149), and the same 9 and 5 (0x5dc1aa). Saturn v1 "World Club
    // Championship": the same sides and rule, the bench as it was.
    if opt_packs::pack_on(opt_packs::FIFA_WORLD_CLUB_CUP) {
        fixed!("option pack FIFA World Club Cup", "the FIFA World Club Cup built (club sides 2, discipline rule 0)");
        return construct_nation_cup_sides(Cup(this), year, record, &NationCup { bench: Some((9, 5)), discipline: 0, ..GER_LGE_CUP_CUP_PARAMS }, 2);
    }
    if opt_packs::pack_on(opt_packs::S1) {
        fixed!("option pack World Club Championship", "the World Club Championship built (club sides 2, discipline rule 0)");
        return construct_nation_cup_sides(Cup(this), year, record, &NationCup { discipline: 0, ..GER_LGE_CUP_CUP_PARAMS }, 2);
    }
    construct_nation_cup(Cup(this), year, record, &GER_LGE_CUP_CUP_PARAMS)
}

/// Comparer for `construct_ger_lge_cup`: only the original runs (`compare_nation_cup_ctor`).
pub(crate) unsafe extern "thiscall" fn compare_construct_ger_lge_cup(this: u32, year: u32, record: u32) -> u32 {
    let o = original_fn::<unsafe extern "thiscall" fn(u32, u32, u32) -> u32>(IDX_CONSTRUCT_GER_LGE_CUP as u32);
    compare_nation_cup_ctor("construct_ger_lge_cup", Cup(this), year, record, &GER_LGE_CUP_CUP_PARAMS, || o(this, year, record))
}

pub(crate) const GER_LGE_CUP_CUP_PARAMS: NationCup = NationCup {
    vtable: 0x96b1b0,
    bench: None,
    discipline: discipline_rule::GERMANY_LEAGUE, // mwc17: the German League Cup discipline rule
    entrants: 0x5dc700,
    prize_fund: Some(500_000),  // the original writes it after the entrants (bench 0x5dc1aa, 0x5dc1b2)
    late_bench: Some((6, 3, false)),
    zero_fails: false,
    predicted: true,
    source_file: 0x9cd450,
    box_lines: [0x3f, 0x4d, 0x54],
};

/// Rule: the German League Cup (Ligapokal) has three single-match rounds in July: the quarter-finals with four clubs,
/// the semi-finals where two clubs enter and meet the two winners, and the final at a neutral ground
/// [inference]; in an even year (the World Cup summer [inference]) the matches go about two weeks later, the final on 1
/// August; category 6, no prize per round.
///
/// `build_german_league_cup_round_table` (checked by emulation of the original for every stage −128..127 in an odd and
/// an even year: the outputs, the table size and every byte written).
/// Original: `GerLgeCup::create_round_table` (0x5dc3a0, ger_lge_cup.cpp, thiscall, ret 0x10).
pub(crate) unsafe extern "thiscall" fn ger_lge_cup_create_round_table(this: u32, stage: u32, rounds: *mut i16, extra: *mut i16, out: *mut i32) -> u32 {
    build_german_league_cup_round_table(Cup(this), stage, rounds, extra, out)
}

/// Side by side like `compare_cup_round_table`, also comparing the match-day slots 0 and 1 of rounds 0 and 1 (14
/// bytes each from `cup_round::SLOT_VENUE`).
pub(crate) unsafe extern "thiscall" fn compare_ger_lge_cup_create_round_table(this: u32, stage: u32, rounds: *mut i16, extra: *mut i16, out: *mut i32) -> u32 {
    let o = original_fn::<unsafe extern "thiscall" fn(u32, u32, *mut i16, *mut i16, *mut i32) -> u32>(IDX_GER_LGE_CUP_CREATE_ROUND_TABLE as u32);
    if stage as u8 != 0xff {
        let a = o(this, stage, rounds, extra, out);
        SCOREBOARD.record(a == 0, || format!("ger_lge_cup_create_round_table(stage {}) returned {:#x}", stage as u8 as i8, a));
        return a;
    }
    let (mut r2, mut e2) = (*rounds, *extra);
    let mut s2 = if out.is_null() { 0 } else { *out };
    let reg = [(0xb67a34u32, 4u32)];
    let (a, b, equal, _, _) = crate::comparison::side_by_side(&reg, || o(this, stage, rounds, extra, out),
        || build_german_league_cup_round_table(Cup(this), stage, &mut r2, &mut e2, if out.is_null() { core::ptr::null_mut() } else { &mut s2 }));
    let outs = *rounds == r2 && *extra == e2 && (out.is_null() || *out == s2);
    let slots = |t: u32| (0..2u32).flat_map(|r| core::slice::from_raw_parts((t + r * cup_round::SIZE + cup_round::SLOT_VENUE) as *const u8, 14).to_vec()).collect::<Vec<u8>>();
    let table = if a != 0 && b != 0 { eng_cc_cup_written_round_bytes(a, *rounds) == eng_cc_cup_written_round_bytes(b, r2) && slots(a) == slots(b) } else { a == 0 && b == 0 };
    if b != 0 {
        exe::crt_free(b);
    }
    SCOREBOARD.record(equal && outs && table, || format!("ger_lge_cup_create_round_table(stage {}): outs {} ({} x {}) table {}", stage as u8 as i8, outs, *rounds, r2, table));
    a
}

/// The German League Cup round table: `eng_cc_cup_create_single_stage_round_table` (only stage −1; `out` = 0 when
/// given, 3 rounds, extra 0; out of memory, the box at line 0x98 of ger_lge_cup.cpp and 0) with the rounds of the
/// year's parity, then the match-day slots of rounds 0 and 1 (`exe::cup_set_round_match_day`: slot 0 the day, slot 1
/// empty, home side 0). The original writes each round's slots between its dates and its fields; they do not overlap
/// (+0x23 on).
pub(crate) unsafe fn build_german_league_cup_round_table(this: Cup, stage: u32, rounds: *mut i16, extra: *mut i16, out: *mut i32) -> u32 {
    // Packs: 2020 "FIFA World Club Cup" (every yearly pack) and Saturn v5 "FIFA World Club Cup" (0x5dc45d..0x5dc63d
    // rewritten): the FIFA World Club Cup's three rounds in December; Saturn v1 "World Club Championship" (written under
    // them): its own three rounds. The match-day slot 0 of rounds 0 and 1 left empty (slot 1 is not written).
    let fifa = opt_packs::pack_on(opt_packs::FIFA_WORLD_CLUB_CUP);
    if fifa || opt_packs::pack_on(opt_packs::S1) {
        let mut table = if fifa { FIFA_WORLD_CLUB_CUP_ROUNDS } else { WORLD_CLUB_CHAMPIONSHIP_ROUNDS };
        table[1].bits.1 = fifa_world_club_cup_semi_rule();
        let t = eng_cc_cup_create_single_stage_round_table(this, stage, rounds, extra, out, &table, 0x9cd450, 0x98, "sbF_1 german league cup rounds");
        if t != 0 {
            if fifa {
                fixed!("option pack FIFA World Club Cup", "the FIFA World Club Cup's rounds: 10, 13 and 17 December (semi-finals' rule {:#x})", table[1].bits.1);
            } else {
                fixed!("option pack World Club Championship", "the World Club Championship's rounds: 10, 14 and 19 December (semi-finals' rule {:#x})", table[1].bits.1);
            }
            for round in 0..2 {
                exe::cup_set_round_match_day(t, round, 0, -1, -1, -1, 0);
            }
        }
        return t;
    }
    let odd = (this.year() as i32) % 2 != 0; // the original's signed remainder of the movsx year
    let table = if odd { &GERMAN_LEAGUE_CUP_ODD_YEAR_ROUNDS } else { &GERMAN_LEAGUE_CUP_EVEN_YEAR_ROUNDS };
    let t = eng_cc_cup_create_single_stage_round_table(this, stage, rounds, extra, out, table, 0x9cd450, 0x98, "sbF_1 german league cup rounds");
    if t != 0 {
        for &(round, week, hour, code) in &GERMAN_LEAGUE_CUP_SLOTS[if odd { 0 } else { 1 }] {
            exe::cup_set_round_match_day(t, round, 0, week, hour, code, 0);
            exe::cup_set_round_match_day(t, round, 1, -1, -1, -1, 0);
        }
    }
    t
}

/// The German League Cup rounds in an odd year: the quarter-finals drawn on 1 July and played on 9 July (4 clubs, 2
/// ties, tie rules 0x101), the semi-finals drawn on 11 July and played on 12 July (4 clubs, 2 ties, two of them new:
/// entries 4 and 5, tie rules 0x501), the final drawn on 14 July and played on 16 July at a neutral ground
/// [inference: venue 0x40]; all single matches, category 6, no prize per round (−1).
pub(crate) const GERMAN_LEAGUE_CUP_ODD_YEAR_ROUNDS: [EngCcCupCupRound; 3] = [
    cql10r((1, 6, 0, 5), (9, 6, 0, 4, 2, 8), 0x78, (0, 0x101, 0), 6, (4, 2, 4, 0), (0, 0, 0), (0, 0xffff_ffff, 0)), // sbF1: the odd-year quarter-finals
    cql10r((0xb, 6, 0, 6), (0xc, 6, 0, 0, 2, 8), 0x82, (0, 0x501, 0), 6, (4, 2, 2, 4), (0, 0, 0), (0, 0xffff_ffff, 0)),
    cql10r((0xe, 6, 0, 2), (0x10, 6, 0, 4, 2, 0x40), 0x96, (0, 1, 0), 6, (2, 1, 0, 0), (0, 0, 0), (0, 0xffff_ffff, 0)),
];

/// Packs: 2020 "FIFA World Club Cup": the rounds all drawn on 1 December: the quarter-finals of four clubs on 10
/// December and the semi-finals, where two more enter, on 13 December (both at venue 0x40), the final on 17 December at
/// venue 4; category 8; prizes 800,000 to the losers of the quarter-finals and 1,000,000 of the semi-finals, 2,500,000
/// to the winner and 2,000,000 to the runner-up.
pub(crate) const FIFA_WORLD_CLUB_CUP_ROUNDS: [EngCcCupCupRound; 3] = [
    cql10r((1, 0xb, 0, 0xffff_ffff), (0xa, 0xb, 0, 6, 2, 0x40), 0x78, (0, 3, 0), 8, (4, 2, 4, 0), (0, 0, 0), (0, 0, 0xc4240)),
    cql10r((1, 0xb, 0, 0xffff_ffff), (0xd, 0xb, 0, 2, 2, 0x40), 0x82, (0, 3, 0), 8, (4, 2, 2, 4), (0, 0, 0), (0, 0, 0xf4240)),
    cql10r((1, 0xb, 0, 0xffff_ffff), (0x11, 0xb, 0, 6, 2, 4), 0x96, (0, 3, 0), 8, (2, 1, 0, 0), (0, 0, 0), (0, 0x2625a0, 0x1e8480)),
];

/// Packs: Saturn v1 "World Club Championship": the quarter-finals of four clubs drawn on 1 October and played on 10
/// December, the semi-finals, where two more enter, drawn on 1 October and played on 14 December (both at venue 0x40),
/// the final drawn on 15 December and played on 19 December at venue 4; category 8; the prizes of the FIFA World Club
/// Cup. The semi-finals' rule is the patch's 0x403, replaced (`fifa_world_club_cup_semi_rule`). Read by emulating the
/// routine with the patch.
pub(crate) const WORLD_CLUB_CHAMPIONSHIP_ROUNDS: [EngCcCupCupRound; 3] = [
    cql10r((1, 9, 0, 5), (0xa, 0xb, 0, 6, 1, 0x40), 0x78, (0, 3, 0), 8, (4, 2, 4, 0), (0, 0, 0), (0, 0, 0xc4240)),
    cql10r((1, 9, 0, 0), (0xe, 0xb, 0, 2, 1, 0x40), 0x82, (0, 3, 0), 8, (4, 2, 2, 4), (0, 0, 0), (0, 0, 0xf4240)),
    cql10r((0xf, 0xb, 0, 3), (0x13, 0xb, 0, 6, 1, 4), 0x96, (0, 3, 0), 8, (2, 1, 0, 0), (0, 0, 0), (0, 0x2625a0, 0x1e8480)),
];

/// The semi-finals' rule word (+0xd of round 1) of the World Club Cup rounds: Saturn v1 "World Club Championship" and
/// Saturn v5 "FIFA World Club Cup" write 0x403 (0x5dc532 = 4); Saturn v8 "FIFA Club World Cup fix" puts it back to 3
/// (4 -> 0), and the yearly packs' 2020 "FIFA World Club Cup" has 3. With 0x403 the game falls at the draw of the
/// quarter-finals (the pending ties' news of the semi-finals, `post_draw_news`, reads a team entry that is not
/// there): a defect of the bytes that v8 fixes, so here it is always 3. Saturn v8's byte alone (over the 3.9.68's
/// code) is not applied.
pub(crate) fn fifa_world_club_cup_semi_rule() -> u16 {
    if !opt_packs::pack_on(opt_packs::YEARS | opt_packs::S8) {
        fixed!("option pack FIFA Club World Cup fix", "the semi-finals' rule 3, not the 0x403 of the patch (it falls at the draw)");
    }
    3
}

/// The German League Cup rounds in an even year (the World Cup summer [inference]): the same rounds about two weeks
/// later: the quarter-finals drawn on 1 July and played on 24 July, the semi-finals drawn on 28 July and played on
/// 29 July, the final drawn on 31 July and played on 1 August.
pub(crate) const GERMAN_LEAGUE_CUP_EVEN_YEAR_ROUNDS: [EngCcCupCupRound; 3] = [
    cql10r((1, 6, 0, 5), (0x18, 6, 0, 0, 2, 8), 0x78, (0, 0x101, 0), 6, (4, 2, 4, 0), (0, 0, 0), (0, 0xffff_ffff, 0)),
    cql10r((0x1c, 6, 0, 4), (0x1d, 6, 0, 5, 2, 8), 0x82, (0, 0x501, 0), 6, (4, 2, 2, 4), (0, 0, 0), (0, 0xffff_ffff, 0)),
    cql10r((0x1f, 6, 0, 0), (1, 7, 0, 1, 2, 0x40), 0x96, (0, 1, 0), 6, (2, 1, 0, 0), (0, 0, 0), (0, 0xffff_ffff, 0)),
];

/// The match-day slots of the German League Cup quarter- and semi-finals (round, weekday, time, code; slot 0 holds the
/// day, slot 1 is left empty): (odd year, even year).
pub(crate) const GERMAN_LEAGUE_CUP_SLOTS: [[(i32, i32, i32, i32); 2]; 2] = [[(0, 5, 2, 3), (1, 1, 2, 3)], [(0, 3, 2, 3), (1, 6, 1, 3)]];

/// Destroys the German League Cup (`drop_national_cup`).
/// Original: `GerLgeCup::~GerLgeCup` (0x5dc2d0, ger_lge_cup.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn drop_ger_lge_cup(this: u32) {
    drop_national_cup(this, 0x96b1b0);
}

pub(crate) unsafe extern "thiscall" fn compare_drop_ger_lge_cup(this: u32) {
    original_fn::<unsafe extern "thiscall" fn(u32)>(IDX_DROP_GER_LGE_CUP as u32)(this)
}

/// The scalar deleting destructor of the German League Cup: `GerLgeCup::~GerLgeCup` (0x5dc2d0),
/// called through its detour, and, with bit 0 of `flags`, the object (`delete_through`). Returns the object.
/// Original: `GerLgeCup::scalar_deleting_destructor` (0x5dc2b0, ger_lge_cup.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn delete_ger_lge_cup(this: u32, flags: u32) -> u32 {
    delete_through(this, flags, 0x5dc2d0)
}

/// Comparers of the scalar deleting destructors: they free memory (they cannot run twice); only the original runs.
pub(crate) unsafe extern "thiscall" fn compare_delete_ger_lge_cup(this: u32, flags: u32) -> u32 {
    original_fn::<unsafe extern "thiscall" fn(u32, u32) -> u32>(IDX_DELETE_GER_LGE_CUP as u32)(this, flags)
}

/// The German League Cup rounds: 6 substitutes named and 3 substitutions allowed, then a prize fund of 500,000 and the
/// round table (`set_up_prize_rounds`). Returns 1.
/// Original: `GerLgeCup::set_up_rounds` (0x5dcb90, ger_lge_cup.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn ger_lge_cup_set_up_rounds(this: u32) -> i32 {
    let cup = Cup(this);
    covered!("cx02_8 german league cup rounds");
    cup.set_substitutes_named(6);
    cup.set_substitutions_allowed(3);
    // Packs: 2020 "German Subs Increase" (every yearly pack): 9 named and 5 used.
    if opt_packs::pack_on(opt_packs::YEARS) {
        fixed!("option pack German Subs Increase", "the German League Cup: 9 named, 5 used");
        cup.set_substitutes_named(9);
        cup.set_substitutions_allowed(5);
    }
    set_up_prize_rounds(cup, 500_000)
}

pub(crate) unsafe extern "thiscall" fn compare_ger_lge_cup_set_up_rounds(this: u32) -> i32 {
    let o = original_fn::<unsafe extern "thiscall" fn(u32) -> i32>(IDX_GER_LGE_CUP_SET_UP_ROUNDS as u32);
    compare_set_up_prize_rounds("ger_lge_cup_set_up_rounds", Cup(this), || o(this), || ger_lge_cup_set_up_rounds(this))
}
