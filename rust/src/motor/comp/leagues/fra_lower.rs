use super::*;

/// the French lower division (background): up to 40 clubs, those of the National and up to 20 French clubs of the
/// generic division with no reserve competition, drawn into 2 groups of 20
/// Original: `FraLower::FraLower` (0x5bd600, fra_lower.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn construct_fra_lower(this: u32, year: u32) -> u32 {
    construct_group_league(League(this), year, &FRENCH_LOWER_DIVISION)
}

/// the same for the lower division
/// Original: `FraLower::~FraLower` (0x5bd870, fra_lower.cpp, thiscall, ret 0).
pub(crate) unsafe extern "thiscall" fn destroy_fra_lower(this: u32) {
    covered!("cqn_4 lower division destructor");
    destroy_group_league(League(this), 0x96ab78)
}

/// the French lower division has 20 clubs (chosen by the constructor); those in the National get the mark
/// Original: `FraLower::create_table` (0x5be230, fra_lower.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn fra_lower_create_table(this: u32, clubs: u32) -> u32 {
    // Packs: 2020 "France Restructure" (and 2021, 2022) or Saturn v4 "French Championnat National fix": 18 clubs (were 20).
    // Saturn v1 "French Leagues Restructure" leaves the 20 here and, with National at 18, the game falls at the
    // creation (the table runs past the clubs it finds): v4's fix is that byte, so with v1's restructure it is 18 too.
    let n = if france_restructure() {
        fixed!("option pack France Restructure / French Leagues Restructure", "the French lower division: 18 clubs");
        0x12
    } else if opt_packs::pack_on(opt_packs::S4) {
        fixed!("option pack French Championnat National fix", "the French lower division table of 18 clubs");
        0x12
    } else {
        0x14
    };
    create_french_table(League(this), clubs, n, 0x9ccbd0, 0x175, &[KEY_CLUB_COMP_FRENCH_NATIONAL])
}

/// the lower division (background) schedule: the same 38 dates as the second division, with the TV slot also in the
/// last two rounds
/// Original: `FraLower::create_schedule` (0x5bd920, fra_lower.cpp, thiscall, ret 0x10).
pub(crate) unsafe extern "thiscall" fn fra_lower_create_schedule(this: u32, stage: u32, rounds: *mut i16, extra: *mut i16, league: *mut i32) -> u32 {
    create_league_schedule(League(this), stage, rounds, extra, league, &LOWER_DIVISION_LEAGUE)
}

/// The scalar deleting destructor of the French lower leagues (FraLower::~FraLower, already ported, and
/// `delete_through`).
/// Original: `FraLower::scalar_deleting_destructor` (0x5bd850, fra_lower.cpp, thiscall, ret 4).
pub(crate) unsafe extern "thiscall" fn delete_fra_lower(this: u32, flags: u32) -> u32 {
    delete_through(this, flags, 0x5bd870)
}

pub(crate) unsafe extern "thiscall" fn compare_delete_fra_lower(this: u32, flags: u32) -> u32 {
    original_fn::<unsafe extern "thiscall" fn(u32, u32) -> u32>(IDX_DELETE_FRA_LOWER as u32)(this, flags)
}
