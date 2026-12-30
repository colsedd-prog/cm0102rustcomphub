//! Packs: the patches of the Saturn v1 to v4 folders that change the exe's data (texts and fixed key names), made in
//! memory at every database load (new game and saved game), before the fixed keys are matched; nothing in the files
//! changes. The patches that change code are written next to their routines (the `Packs:` comments).
//!
//! Packs: Saturn v3 "Competition changes" (every yearly pack) and Saturn v3 "_Competition changes_" are the union of the
//! folder's own patches (each written at its cup, with the mask of the folder and every yearly pack), so they are done
//! with them; the Italian Cup's bytes land in the middle of instructions of the 3.9.68 (written for another exe) and
//! are left out.
use super::opt_packs::*;
use super::*;

/// The data bytes: (packs, address, the bytes before the patch, the patch's bytes, patch). With the pack off the bytes
/// before it are written back (the Options box can turn a pack off between two loads). A row with `needs(..)` was
/// written over the bytes of earlier Saturn folders: it applies only with those on too (its "old" bytes are theirs),
/// otherwise it is skipped. The rows are layered in order: putting every row's old bytes back from the last row to the
/// first gives the 3.9.68's.
/// The packs a DATA row needs on (all of them), above the packs' bits of its mask.
pub(crate) const fn needs(packs: u32) -> u32 {
    packs << 16
}
pub(crate) const NEEDS_S2: u32 = needs(S2);

/// Whether the DATA row with mask `mask` is on: one of its packs on and every pack it needs on.
fn row_on(mask: u32) -> bool {
    let needed = mask >> 16;
    pack_on(mask & 0xffff) && packs_on() & needed == needed
}

pub(crate) static DATA: &[(u32, u32, &[u8], &[u8], &str)] = &[
    // Packs: Saturn v1 "Recopa Sudamericana rename"
    (S1, 0x9dba98, b"South American Recopa", b"Recopa Sudamericana\x00\x00", "Recopa Sudamericana rename"),
    // Packs: Saturn v1 "Rename 'National Leagues'"
    (S1, 0x9eb078, b"Conference Divi", b"National League", "Rename 'National Leagues'"),
    (S1, 0x9eb088, b"ion<", b"\x00\x00\x00\x00", "Rename 'National Leagues'"),
    // Packs: Saturn v2 "Currency"
    (S2, 0x98b325, b".", b"\x00", "Currency"),
    (S2, 0x98b328, b"IR \xa3", b"\xa3\x00\x00\x00", "Currency"),
    (S2, 0x98b438, b"IR\xa3", b"\xa3x2", "Currency"),
    // Packs: Saturn v2 "Round Name Changes" (every yearly pack): the 9th, 10th and 11th rounds' names become "Round of
    // 64", "Round of 32" and "Round of 16" (the cups' codes are moved to them at each cup: `round_name_changes`).
    (S2 | YEARS, 0x9a4f98, b"11th Rnd Leg 2\x00\x0011th Rnd Leg 1\x00\x0011th Rnd Replay 2\x00\x00\x0011th Rnd Replay\x0011th Rnd\x00\x00\x00\x0010th Rnd Leg 2\x00\x0010th Rnd Leg 1\x00\x0010th Rnd Replay 2\x00\x00\x0010th Rnd Replay\x0010th Rnd\x00\x00\x00\x009th Rnd Leg 2\x00\x00\x009th Rnd Leg 1\x00\x00\x009th Rnd Replay 2\x00\x00\x00\x009th Rnd Replay\x00\x009th Rnd", b"R of 16 Leg 2\x00\x00\x00R of 16 Leg 1\x00\x00\x00R of 16 Replay 2\x00\x00\x00\x00R of 16 Replay\x00\x00R of 16\x00\x00\x00\x00\x00R of 32 Leg 2\x00\x00\x00R of 32 Leg 1\x00\x00\x00R of 32 Replay 2\x00\x00\x00\x00R of 32 Replay\x00\x00R of 32\x00\x00\x00\x00\x00R of 64 Leg 2\x00\x00\x00R of 64 Leg 1\x00\x00\x00R of 64 Replay 2\x00\x00\x00\x00R of 64 Replay\x00\x00R of 64", "Round Name Changes"),
    (S2 | YEARS, 0x9a5d7c, b"Eleventh Round Second Legs\x00\x00Eleventh Round First Legs\x00\x00\x00Eleventh Round Second Replays\x00\x00\x00Eleventh Round Replays\x00\x00Eleventh Round", b"Round of 16 Second Legs\x00\x00\x00\x00\x00Round of 16 First Legs\x00\x00\x00\x00\x00\x00Round of 16 Second Replays\x00\x00\x00\x00\x00\x00Round of 16 Replays\x00\x00\x00\x00\x00Round of 16\x00\x00\x00", "Round Name Changes"),
    (S2 | YEARS, 0x9a5e18, b"Tenth Round Second Legs\x00Tenth Round First Legs\x00\x00Tenth Round Second Replays\x00\x00Tenth Round Replays\x00Tenth Round", b"Round of 32 Second Legs\x00Round of 32 First Legs\x00\x00Round of 32 Second Replays\x00\x00Round of 32 Replays\x00Round of 32", "Round Name Changes"),
    (S2 | YEARS, 0x9a5ea0, b"Ninth Round Second Legs\x00Ninth Round First Legs\x00\x00Ninth Round Second Replays\x00\x00Ninth Round Replays\x00Ninth Round", b"Round of 64 Second Legs\x00Round of 64 First Legs\x00\x00Round of 64 Second Replays\x00\x00Round of 64 Replays\x00Round of 64", "Round Name Changes"),
    (S2 | YEARS, 0x9a7728, b"Eleventh Round Second Leg\x00\x00\x00Eleventh Round First Leg\x00\x00\x00\x00Eleventh Round Second Replay\x00\x00\x00\x00Eleventh Round Replay\x00\x00\x00Eleventh Round\x00\x00Tenth Round Second Leg\x00\x00Tenth Round First Leg\x00\x00\x00Tenth Round Second Replay\x00\x00\x00Tenth Round Replay\x00\x00Tenth Round\x00Ninth Round Second Leg\x00\x00Ninth Round First Leg\x00\x00\x00Ninth Round Second Replay\x00\x00\x00Ninth Round Replay\x00\x00Ninth Round", b"Round of 16 Second Leg\x00\x00\x00\x00\x00\x00Round of 16 First Leg\x00\x00\x00\x00\x00\x00\x00Round of 16 Second Replay\x00\x00\x00\x00\x00\x00\x00Round of 16 Replay\x00\x00\x00\x00\x00\x00Round of 16\x00\x00\x00\x00\x00Round of 32 Second Leg\x00\x00Round of 32 First Leg\x00\x00\x00Round of 32 Second Replay\x00\x00\x00Round of 32 Replay\x00\x00Round of 32\x00Round of 64 Second Leg\x00\x00Round of 64 First Leg\x00\x00\x00Round of 64 Second Replay\x00\x00\x00Round of 64 Replay\x00\x00Round of 64", "Round Name Changes"),
    // Packs: Saturn v2 "Copa Argentina" (every yearly pack): the key "Argentine Metropolitan Zone" becomes "Copa Argentina"
    // (with the 3.9.68's database the old name is matched back: `restore_unmatched_renames`).
    (S2 | YEARS, 0x9db884, b"Argentine Metropolitan Zone", b"Copa Argentina\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00", "Copa Argentina"),
    // Packs: Saturn v4 "Tottenham Hotspur stadium move"
    (S4, 0x9c87bc, b"Kings Dock", b"New WHL\x00\x00\x00", "Tottenham Hotspur stadium move"),
    // Packs: Saturn v4 "English loan limit ASCII"
    (S4 | YEARS, 0x9c4515, b"two players at any one time.\x00", b"nine players at any one time.", "English loan limit ASCII"),
    // Packs: Saturn v4 "Spelling fixes"
    (S4 | YEARS, 0x9c977f, b"s training facilities has be", b"'s training facilities has b", "Spelling fixes"),
    (S4 | YEARS, 0x9c979c, b"n completed.\x00", b"en completed.", "Spelling fixes"),
    (S4 | YEARS, 0xa283ae, b"s'", b"'s", "Spelling fixes"),
    (S4 | YEARS, 0xa283b6, b"s", b"c", "Spelling fixes"),
    (S4 | YEARS, 0xa283da, b"believe that wholesale changes in both players and staff maybe n", b"worry that wholesale changes in both players and staff may be ne", "Spelling fixes"),
    (S4 | YEARS, 0xa2841b, b"eded if the club is to perform to its potential.", b"ded if the club is to perform to its potential.\x00", "Spelling fixes"),
    (S4 | YEARS, 0xa2b782, b"that", b"with", "Spelling fixes"),
    (S4 | YEARS, 0xa2cc7b, b"l>{} fans s", b">{} fans se", "Spelling fixes"),
    (S4 | YEARS, 0xa2cc87, b"em shocked by their manager", b"m shocked by their manager'", "Spelling fixes"),
    (S4 | YEARS, 0xa34a2a, b"s self-belief.\x00", b"'s self-belief.", "Spelling fixes"),
    (S4 | YEARS, 0xa3837d, b"eg. Carb", b")> confr", "Spelling fixes"),
    (S4 | YEARS, 0xa38387, b"e)>", b"ted", "Spelling fixes"),
    (S4 | YEARS, 0xa3838b, b"c", b"y", "Spelling fixes"),
    (S4 | YEARS, 0xa3838d, b"mmented", b"u about", "Spelling fixes"),
    (S4 | YEARS, 0xa38395, b"that", b"your", "Spelling fixes"),
    (S4 | YEARS, 0xa3839a, b"h", b"r", "Spelling fixes"),
    (S4 | YEARS, 0xa3839c, b" feels th", b"cent comm", "Spelling fixes"),
    (S4 | YEARS, 0xa383a6, b" club isn't be", b"nts to the med", "Spelling fixes"),
    (S4 | YEARS, 0xa383b5, b"ng", b"a.", "Spelling fixes"),
    (S4 | YEARS, 0xa383b8, b"v", b"H", "Spelling fixes"),
    (S4 | YEARS, 0xa383ba, b"ry supportive of him in ", b" feels that as manager i", "Spelling fixes"),
    (S4 | YEARS, 0xa383d3, b"he face of negative media attention he is receivi", b" is your duty to support your players in public.\x00", "Spelling fixes"),
    (S4 | YEARS, 0xa49e09, b"-achieve.", b"achieve.\x00", "Spelling fixes"),
    (S4 | YEARS, 0xa59a14, b"him", b"you", "Spelling fixes"),
    (S4 | YEARS, 0xa87682, b"s plans\x00", b"'s plans", "Spelling fixes"),
    (S4 | YEARS, 0xa876aa, b"s plans\x00", b"'s plans", "Spelling fixes"),
    (S4 | YEARS, 0xa87ca3, b"s", b"m", "Spelling fixes"),
    (S4 | YEARS, 0xa886ff, b"-a", b"as", "Spelling fixes"),
    (S4 | YEARS, 0xa88702, b"se", b"es", "Spelling fixes"),
    (S4 | YEARS, 0xa88705, b"s his value to the team", b" his value to the team\x00", "Spelling fixes"),
    (S4 | YEARS, 0xa895e5, b" his ambitions", b"l his ambition", "Spelling fixes"),
    (S4 | YEARS, 0xa89605, b"s valuation of him is unrealistic\x00", b"'s valuation of him is unrealistic", "Spelling fixes"),
    (S4 | YEARS, 0xa89645, b"s high valuation of him\x00", b"'s high valuation of him", "Spelling fixes"),
    (S4 | YEARS, 0xa8969a, b"Is disappointed", b"Disappointed by", "Spelling fixes"),
    (S4 | YEARS, 0xa896aa, b"by the clubs unrealistic valuation of him", b"the club's unrealistic valuation of him\x00\x00", "Spelling fixes"),
    (S4 | YEARS, 0xa89772, b"Is proud", b"Proud of", "Spelling fixes"),
    (S4 | YEARS, 0xa8977b, b"of the clubs league pos", b"the club's league posit", "Spelling fixes"),
    (S4 | YEARS, 0xa89793, b"tion", b"on\x00\x00", "Spelling fixes"),
    (S4 | YEARS, 0xa89925, b"'s league position", b"s league position\x00", "Spelling fixes"),
    (S4 | YEARS, 0xa90e57, b"s)>{} are l", b")>{} are lo", "Spelling fixes"),
    (S4 | YEARS, 0xa90e63, b"oking to smash the club", b"king to smash the club'", "Spelling fixes"),
    // Packs: Saturn v4 "B Teams"
    (S4, 0x98e29c, b"C.D. Badajoz", b"FC Augsburg\x00", "B Teams"),
    (S4, 0x9e06b8, b"Real Uni\xf3n de Ir\xfan B\x00\x00", b"TSG 1899 Hoffenheim II", "B Teams"),
    (S4, 0x9e06d0, b"Real Uni\xf3n de Ir\xfan\x00", b"TSG 1899 Hoffenheim", "B Teams"),
    (S4, 0x9e0ca8, b"C.D. Badajoz B", b"FC Augsburg II", "B Teams"),
    (S4, 0x9e1230, b"Tennis Borussia Berli", b"Vit\xf3ria Sport Club B\x00", "B Teams"),
    (S4, 0x9e127c, b"Tennis Borussia Ber", b"Vit\xf3ria Sport Club\x00", "B Teams"),
    // Packs: Saturn v2 "B teams"
    (S2, 0x98e08c, b"U.D. S", b"Granad", "B teams"),
    (S2, 0x98e093, b"lamanca", b" C.F.\x00\x00", "B teams"),
    (S2, 0x98e1f8, b"Extremadura C.F.", b"Villarreal C.F.\x00", "B teams"),
    (S2, 0x9d10bc, b"SG_HO", b"GETAF", "B teams"),
    (S2, 0x9d10c2, b"CHST", b"_C_F", "B teams"),
    (S2, 0x9d10c7, b"II", b"_B", "B teams"),
    (S2, 0x9d10cc, b"SG_HO", b"GETAF", "B teams"),
    (S2, 0x9d10d2, b"CHST\x00", b"_C_F_", "B teams"),
    (S2, 0x9d12dc, b"SSV", b"U_D", "B teams"),
    (S2, 0x9d12e0, b"ULM_1846", b"_ALMER\xcdA", "B teams"),
    (S2, 0x9d12e9, b"AMATEURE", b"B\x00\x00\x00\x00\x00\x00\x00", "B teams"),
    (S2, 0x9d12f4, b"SSV", b"U_D", "B teams"),
    (S2, 0x9d12f8, b"ULM_1846", b"_ALMER\xcdA", "B teams"),
    (S2, 0x9d1564, b"U_D__S", b"GRANAD", "B teams"),
    (S2, 0x9d156b, b"LAMANCA_B", b"_C_F__B\x00\x00", "B teams"),
    (S2, 0x9d1578, b"U_D__S", b"GRANAD", "B teams"),
    (S2, 0x9d157f, b"LAMANCA", b"_C_F_\x00\x00", "B teams"),
    (S2, 0x9d16bc, b"EXTREMADURA_C_F", b"VILLARREAL_C_F_", "B teams"),
    (S2, 0x9d16cc, b"_B", b"B\x00", "B teams"),
    (S2, 0x9d16d0, b"EXTREMADURA_C_F_", b"VILLARREAL_C_F_\x00", "B teams"),
    (S2, 0x9e0658, b"sg ho", b"Getaf", "B teams"),
    (S2, 0x9e065e, b"chst ii", b" C.F. B", "B teams"),
    (S2, 0x9e0668, b"sg ho", b"Getaf", "B teams"),
    (S2, 0x9e066e, b"chst\x00", b" C.F.", "B teams"),
    (S2, 0x9e0824, b"SSV Ulm 1846", b"U.D. Almer\xeda", "B teams"),
    (S2, 0x9e0831, b"II", b"B\x00", "B teams"),
    (S2, 0x9e084c, b"SSV Ulm 1846", b"U.D. Almer\xeda", "B teams"),
    (S2, 0x9e0b68, b"U.D. S", b"Granad", "B teams"),
    (S2, 0x9e0b6f, b"lamanca B", b" C.F. B\x00\x00", "B teams"),
    (S2, 0x9e0c2c, b"Extremadura C.F. B", b"Villarreal C.F. B\x00", "B teams"),
    // Packs: Saturn v5 "B Teams" (written over v2 "B teams" and v4 "B Teams"): the B pairs' key names without the dots
    // ("Villarreal CF", "Getafe CF B", "UD Almería") and Vitória Guimarães SC.
    (S5 | needs(S2), 0x98e095, b".F", b"F\x00", "B Teams"),
    (S5 | needs(S2), 0x98e204, b".F", b"F\x00", "B Teams"),
    (S5, 0x98e338, b".F", b"F\x00", "B Teams"),
    (S5 | needs(S2), 0x9e0660, b".F. ", b"F B\x00", "B Teams"),
    (S5 | needs(S2), 0x9e0670, b".F", b"F\x00", "B Teams"),
    (S5 | needs(S2), 0x9e0825, b".D. Almer\xeda ", b"D Almer\xeda B\x00", "B Teams"),
    (S5 | needs(S2), 0x9e084d, b".D. Almer\xed", b"D Almer\xeda\x00", "B Teams"),
    (S5 | needs(S2), 0x9e0b71, b".F. ", b"F B\x00", "B Teams"),
    (S5 | needs(S2), 0x9e0c38, b".F. ", b"F B\x00", "B Teams"),
    (S5 | needs(S4), 0x9e1238, b"Sport Club B\x00n ", b"Guimar\xe3es SC B\x00", "B Teams"),
    (S5 | needs(S4), 0x9e1284, b"Sport Club\x00li", b"Guimar\xe3es SC\x00", "B Teams"),
    // Packs: Saturn v2 "USA Clubs Renaming"
    (S2, 0x9e0ccd, b"olorado Rapids", b"hicago Fire\x00\x00\x00", "USA Clubs Renaming"),
    (S2, 0x9e0cdf, b"umbus", b"orado", "USA Clubs Renaming"),
    (S2, 0x9e0ce5, b"Crew\x00\x00", b"Rapids", "USA Clubs Renaming"),
    (S2, 0x9e0cec, b"Da", b"Co", "USA Clubs Renaming"),
    (S2, 0x9e0cef, b"las Burn\x00Kansas City Wizards", b"umbus Crew SC\x00\x00\x00\x00D.C. United", "USA Clubs Renaming"),
    (S2, 0x9e0d0c, b"Los Angeles Galaxy\x00\x00NYNJ Metrostars\x00NY-NJ Metrostars\x00\x00", b"FC Dallas\x00\x00\x00Los Angeles Galaxy\x00\x00New England Revolution", "USA Clubs Renaming"),
    (S2, 0x9e0d45, b"Y/NJ Metrostars\x00\x00", b"ew York Red Bulls", "USA Clubs Renaming"),
    (S2, 0x9e0d5c, b"England Revolution\x00\x00San Jose Clash\x00\x00San J", b"York City FC\x00\x00\x00\x00San Jose Earthquakes\x00\x00\x00\x00P", "USA Clubs Renaming"),
    (S2, 0x9e0d86, b"se Earthquake", b"rtland Timber", "USA Clubs Renaming"),
    (S2, 0x9e0d98, b"Tampa Bay Mutiny\x00\x00\x00\x00Washington DC United", b"Sporting Kansas City\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00", "USA Clubs Renaming"),
    (S2, 0x9e0dc4, b"Miami Fusion FC", b"\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00", "USA Clubs Renaming"),
    (S2, 0x9e0dd4, b"Chicago Fire", b"\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00", "USA Clubs Renaming"),
    // Packs: Saturn v3 "MLS clubs name changes"
    (S3 | NEEDS_S2, 0x9e0d58, b"New York ", b"Toronto F", "MLS clubs name changes"),
    (S3 | NEEDS_S2, 0x9e0d62, b"ity FC", b"\x00\x00\x00\x00\x00\x00", "MLS clubs name changes"),
    (S3 | NEEDS_S2, 0x9e0d84, b"Por", b"Sea", "MLS clubs name changes"),
    (S3 | NEEDS_S2, 0x9e0d88, b"land Timb", b"tle Sound", "MLS clubs name changes"),
    (S3 | NEEDS_S2, 0x9e0d94, b"\x00\x00\x00", b" FC", "MLS clubs name changes"),
    // Packs: Saturn v7 "MLS clubs update" (over v3): Toronto FC becomes Atlanta United and Seattle Sounders FC Portland
    // Timbers; Saturn v9 "MLS clubs update" puts v3's names back.
    (S7 | needs(S2) | needs(S3), 0x9e0d58, b"Toronto FC\x00\x00\x00\x00", b"Atlanta United", "MLS clubs update"),
    (S7 | needs(S2) | needs(S3), 0x9e0d84, b"Seattle Sounders FC", b"Portland Timbers\x00\x00\x00", "MLS clubs update"),
    (S9 | needs(S2) | needs(S3) | needs(S7), 0x9e0d58, b"Atlanta Uni", b"Toronto FC\x00", "MLS clubs update"),
    (S9 | needs(S2) | needs(S3) | needs(S7), 0x9e0d84, b"Portland Timbers\x00\x00\x00", b"Seattle Sounders FC", "MLS clubs update"),
    // Packs: Saturn v8 "B Teams update" (over v2, v5 and v6 "Girona FC B Team"): the Salamanca pair gets the 3.9.68's
    // names back (Granada goes to the Girona pair, as v6's Girona: in `match_club_key_id`), the Logroñés pair becomes
    // Cádiz CF (the key names and their report labels).
    (S8 | needs(S2) | needs(S4) | needs(S5), 0x98e08c, b"Granada CF\x00.\x00\x00", b"U.D. Salamanca", "B Teams update"),
    (S8, 0x9d1201, b"_D__LOGRON", b"\xc1DIZ_CF_B\x00", "B Teams update"),
    (S8, 0x9d1211, b"_D__LOGR", b"\xc1DIZ_CF\x00", "B Teams update"),
    (S8 | needs(S2), 0x9d1564, b"GRANADA_C_F__B\x00\x00", b"U_D__SALAMANCA_B", "B Teams update"),
    (S8 | needs(S2), 0x9d1578, b"GRANADA_C_F_\x00\x00", b"U_D__SALAMANCA", "B Teams update"),
    (S8, 0x9d2415, b"_D__LOGRO_", b"\xc1DIZ_CF_B\x00", "B Teams update"),
    (S8, 0x9d2425, b"_D__LOGR", b"\xc1DIZ_CF\x00", "B Teams update"),
    (S8 | needs(S2) | needs(S4) | needs(S5), 0x9e0b68, b"Granada CF B\x00B\x00\x00", b"U.D. Salamanca B", "B Teams update"),
    (S8, 0x9e1be9, b".D. Logro\xf1", b"\xe1diz CF B\x00", "B Teams update"),
    (S8, 0x9e1bf9, b".D. Logr", b"\xe1diz CF\x00", "B Teams update"),
    // Packs: Saturn v5 "CONCACAF Gold Cup": the key "Asian Games Football Tournament" becomes "CONCACAF Gold Cup" (with
    // the 3.9.68's database the old name is matched back and the patch stays off: `gold_cup_on`).
    (S5, 0x9db144, b"Asian Games Footba", b"CONCACAF Gold Cup\x00", "CONCACAF Gold Cup"),
    // Packs: Saturn v1 "Australia restructure"
    (S1, 0x99c790, b"Minor Premiers", b"Premiers\x00\x00\x00\x00\x00\x00", "Australia restructure"),
];

/// Writes each data patch's bytes (the pack on) or the 3.9.68's (off), at the database load before `set_key_ids`.
pub(crate) unsafe fn pack_data_at_load() {
    USA_KEPT.store(false, core::sync::atomic::Ordering::Relaxed);
    // the 3.9.68's bytes (the old bytes from the last row back), then the rows that are on, in order
    for &(_, va, old, _, _) in DATA.iter().rev() {
        if core::slice::from_raw_parts(va as *const u8, old.len()) != old {
            write_data(va, old);
        }
    }
    // (a sentence is translated by its English words: with the spelling put right the other languages would lose it)
    let english = exe::langlib_get_language() <= 1;
    for &(mask, va, _, new, name) in DATA {
        if row_on(mask) && (english || name != "Spelling fixes") {
            write_data(va, new);
            linha(&format!("fix option pack {}: {} bytes at {:#x}", name, new.len(), va));
        }
    }
}

/// The DATA rows whose renamed key found no database record at the last `set_key_ids`.
static UNMATCHED: std::sync::Mutex<Vec<u32>> = std::sync::Mutex::new(Vec::new());

/// The DATA rows that are on and overlap the text at `name` (a fixed key's matching text).
pub(crate) unsafe fn rows_of_text(name: u32) -> Vec<u32> {
    let len = (0..256).position(|k| *((name + k) as *const u8) == 0).unwrap_or(256);
    (0..DATA.len()).filter(|&i| {
        let (mask, va, _, new, _) = DATA[i];
        name < va + (new.len() as u32) && va < name + (len.max(1) as u32) && row_on(mask)
    }).map(|x| x as u32).collect()
}

/// A key left unset by `set_key_ids` whose matching text a pack renamed (`rows`; `label` its report text): a name of
/// Saturn's database that this database does not have. The patched exe would show "Unable to find the ... index" at
/// every load and go on with the key unset; ours notes the rows (no box) and `restore_unmatched_renames` puts the
/// 3.9.68's names back for a second matching.
pub(crate) unsafe fn note_unmatched(rows: &[u32], label: u32) {
    let len = (0..256).position(|k| *((label + k) as *const u8) == 0).unwrap_or(256);
    let text = core::slice::from_raw_parts(label as *const u8, len);
    linha(&format!("fix option pack: no database record for the renamed key \"{}\"", String::from_utf8_lossy(text)));
    UNMATCHED.lock().unwrap().extend_from_slice(rows);
}

/// After `set_key_ids`: the rows of the renamed keys the database does not have get the 3.9.68's bytes back (until the
/// next load), so the keys match their old names; returns whether any did (then `set_key_ids` runs again).
pub(crate) unsafe fn restore_unmatched_renames() -> bool {
    let mut rows = core::mem::take(&mut *UNMATCHED.lock().unwrap());
    // The MLS renames (Saturn v2 "USA Clubs Renaming" and v3 "MLS clubs name changes") move the keys' text pointers over
    // one shared block of texts (`USA_CLUB_TEXTS`): one row put back alone gives a key another key's old name (two keys
    // on one club, one MLS club out of the 12 division keys: the box of usa_mls.cpp line 1819). They go back together,
    // the pointers too.
    if rows.iter().any(|&i| is_usa_row(i)) {
        rows.extend((0..DATA.len()).filter(|&i| is_usa_row(i as u32) && row_on(DATA[i].0)).map(|i| i as u32));
        USA_KEPT.store(true, core::sync::atomic::Ordering::Relaxed);
    }
    rows.sort_unstable();
    rows.dedup();
    // from the last row back: a layered row's old bytes are the earlier folders', put back before their own rows
    for &i in rows.iter().rev() {
        let (_, va, old, _, name) = DATA[i as usize];
        write_data(va, old);
        linha(&format!("fix option pack {}: the database has no record of the new name; the 3.9.68's kept at {:#x}", name, va));
    }
    !rows.is_empty()
}

/// Writes `bytes` at the exe address `va`: the start options' `write_exe_data` (one helper for the exe's data).
unsafe fn write_data(va: u32, bytes: &[u8]) {
    opt_start::write_exe_data(va, bytes);
}

/// The club key name texts Saturn v2 "USA Clubs Renaming" points the MLS keys at (its pushes in match_club_key_id,
/// 0x61612a to 0x61629d): (the 3.9.68's text, the patch's text).
const USA_CLUB_TEXTS: [(u32, u32); 11] = [(0x9e0dd4, 0x9e0ccc), (0x9e0dc4, 0x9e0d58), (0x9e0dac, 0x9e0d00), (0x9e0d98, 0x9e0d84),
    (0x9e0d80, 0x9e0d6c), (0x9e0d58, 0x9e0d2c), (0x9e0d0c, 0x9e0d18), (0x9e0cf8, 0x9e0d98), (0x9e0cec, 0x9e0d0c), (0x9e0cdc, 0x9e0cec),
    (0x9e0ccc, 0x9e0cdc)];

/// Whether the database lacks a renamed MLS key and the 3.9.68's MLS texts and pointers are kept (until the next load).
static USA_KEPT: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

/// Whether the DATA row `i` is one of the MLS renames.
fn is_usa_row(i: u32) -> bool {
    matches!(DATA[i as usize].4, "USA Clubs Renaming" | "MLS clubs name changes" | "MLS clubs update")
}

/// The text a club key is matched by: with Saturn v2 "USA Clubs Renaming" the MLS keys' new texts (`USA_CLUB_TEXTS`),
/// unless the database lacks one of the new names (`USA_KEPT`).
pub(crate) fn club_key_text(text: u32) -> u32 {
    match USA_CLUB_TEXTS.iter().find(|t| t.0 == text) {
        Some(t) if pack_on(S2) && !USA_KEPT.load(core::sync::atomic::Ordering::Relaxed) => t.1,
        _ => text,
    }
}

/// A round setting of Saturn v4 "Fixture fixes": the round (from the patched call site; `-1` where the site's round is
/// a running counter: the first round holding the original's values), and its date (day, month, years after, weekday,
/// code) or one of its match slots (slot, weekday, time, code, flag): the original's values and the patch's.
#[derive(Clone, Copy)]
pub(crate) enum RoundFix {
    Date(i32, [i32; 5], [i32; 5]),
    Slot(i32, i32, [i32; 4], [i32; 4]),
}

/// Saturn v4 "Fixture fixes" (every yearly pack) on a league round table `t` of `n` rounds (0x41 bytes each, the
/// season `year`): each setting is written again with the patch's values on its round when that round holds the
/// original's values (checked by writing them on a copy of the round: unchanged = it held them); all are checked
/// before any is written.
pub(crate) unsafe fn fixture_fixes(t: u32, n: i16, year: u32, fixes: &[RoundFix], name: &str) {
    if t == 0 || !pack_on(S4 | YEARS) {
        return;
    }
    let set = |base: u32, fix: RoundFix, r: i32, new: bool| match fix {
        RoundFix::Date(_, o, p) => {
            let v = if new { p } else { o };
            exe::league_round_set_date(base, r, v[0], v[1], v[2], v[3], v[4], year, 0);
        }
        RoundFix::Slot(_, j, o, p) => {
            let v = if new { p } else { o };
            exe::league_round_set_match_slot(base, r, j, v[0], v[1], v[2], v[3] as u32);
        }
    };
    let holds = |fix: RoundFix, r: i32| {
        let at = t + r as u32 * 0x41;
        let mut copy = [0u8; 0x41];
        copy.copy_from_slice(core::slice::from_raw_parts(at as *const u8, 0x41));
        let before = copy;
        set((copy.as_mut_ptr() as u32).wrapping_sub(r as u32 * 0x41), fix, r, false);
        copy == before
    };
    let mut found = Vec::new();
    for &fix in fixes {
        let (RoundFix::Date(r, ..) | RoundFix::Slot(r, ..)) = fix;
        let r = if r >= 0 { (r < n as i32 && holds(fix, r)).then_some(r) } else { (0..n.max(0) as i32).find(|&r| holds(fix, r)) };
        match r {
            Some(r) => found.push((r, fix)),
            None => linha(&format!("fix option pack Fixture fixes: {}: a round does not hold the original's values, left as it is", name)),
        }
    }
    for (r, fix) in found {
        set(t, fix, r, true);
        linha(&format!("fix option pack Fixture fixes: {} round {} rescheduled", name, r + 1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every row's old bytes are what the 3.9.68 (the old bytes put back from the last row) and the rows before it leave
    /// there, with every pack on: the layers of `pack_data_at_load`.
    #[test]
    fn data_rows_are_layered() {
        let mut mem = std::collections::HashMap::new();
        for &(_, va, old, _, _) in DATA.iter().rev() {
            for (k, &b) in old.iter().enumerate() {
                mem.insert(va + (k as u32), b);
            }
        }
        for &(_, va, old, new, name) in DATA {
            let here: Vec<u8> = (0..old.len()).map(|k| mem[&(va + (k as u32))]).collect();
            assert_eq!(here, old, "{} at {:#x}", name, va);
            for (k, &b) in new.iter().enumerate() {
                mem.insert(va + (k as u32), b);
            }
        }
    }

    /// The MLS rows written in order and put back from the last one give the 3.9.68's block again (the order of
    /// `restore_unmatched_renames`).
    #[test]
    fn mls_rows_restore_to_the_original() {
        let rows: Vec<u32> = (0..DATA.len()).filter(|&i| is_usa_row(i as u32)).map(|x| x as u32).collect();
        let lo = rows.iter().map(|&i| DATA[i as usize].1).min().unwrap();
        let hi = rows.iter().map(|&i| DATA[i as usize].1 + (DATA[i as usize].3.len() as u32)).max().unwrap();
        let mut block = vec![0u8; (hi - lo) as usize];
        // the 3.9.68's block: the old bytes from the last row back
        for &i in rows.iter().rev() {
            block[(DATA[i as usize].1 - lo) as usize..][..DATA[i as usize].2.len()].copy_from_slice(DATA[i as usize].2);
        }
        let original = block.clone();
        for &i in &rows {
            let (_, va, old, new, _) = DATA[i as usize];
            assert_eq!(&block[(va - lo) as usize..][..old.len()], old, "row at {:#x}", va);
            block[(va - lo) as usize..][..new.len()].copy_from_slice(new);
        }
        for &i in rows.iter().rev() {
            block[(DATA[i as usize].1 - lo) as usize..][..DATA[i as usize].2.len()].copy_from_slice(DATA[i as usize].2);
        }
        assert_eq!(block, original);
    }
}
