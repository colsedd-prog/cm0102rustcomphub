//! Rust Tweaks options: loans and the budget brake (the tweaks.cfg keys of the Emprestimos tab; their spec, range and default in the Tweaks' configurador/src/chaves.rs).
//! Value 0 is always the Tweaks DLL without the line, the original game; a number's list starts with that value.
//!
//! `loans` turns on the Tweaks' loan rules (docs/OPTIONS.md; the Tweaks' CM0102/docs/EMPRESTIMOS.md §3):
//! A the AI owner's decision on a loan (0x84af00), B the loan list after the squad assessment (the call at 0x83a763),
//! C the AI's requests (the 3.5 willingness at 0x8427f0, the draw at 0x84aaf9) and the player's willingness on a loan
//! (0x846920), D the demand for youngsters in a loan slot (the score draw at 0x840610), E the blocked starter's
//! unhappiness, and the end of a loan of a person with no club without the box contract_manager.cpp 5929 (0x4d07e0).
//! The `loan_*` keys are its parameters (value 0 = the Tweaks' default) and act only with it on. `budget_caps` (no
//! per-nation compression of the transfer budget, 0x599307) and `scout_reputation` (0x6e86d0) stand on their own.
use super::*;

pub(crate) static OPTIONS: &[GameOption] = &[
    GameOption { key: "loans", label: "Loans: our rules", choices: OFF_ON },
    GameOption { key: "loan_youth_age", label: "Loans: youngster up to", choices: &["21", "17", "18", "19", "20", "22", "23", "24", "25"] },
    GameOption { key: "loan_youth_top", label: "Loans: youngster top N", choices: &["2", "1", "3", "4", "5"] },
    GameOption { key: "loan_others_top", label: "Loans: others top N", choices: &["2", "1", "3", "4", "5"] },
    GameOption { key: "loan_training_margin", label: "Loans: Training margin", choices: &["3", "-5", "0", "1", "2", "5", "10", "15", "20"] },
    GameOption { key: "loan_cover_regular", label: "Loans: cover for a starter", choices: &["2", "0", "1", "3", "4", "5"] },
    GameOption { key: "loan_cover_backup", label: "Loans: cover for backups", choices: &["1", "0", "2", "3", "4", "5"] },
    GameOption { key: "loan_cover_ratio", label: "Loans: cover CA at least %", choices: &["90", "50", "60", "70", "80", "100", "110", "120"] },
    GameOption { key: "loan_squad_min", label: "Loans: owner keeps more than", choices: &["20", "0", "15", "18", "22", "25", "30"] },
    GameOption { key: "loan_request_willingness", label: "Loans: AI asks at willingness", choices: &["2.75", "1.00", "1.50", "2.00", "2.50", "3.00", "3.50", "4.00", "5.00"] },
    GameOption { key: "loan_requests", label: "Loans: AI requests", choices: &["x2", "x1", "x4", "x8", "x16", "x32", "x64"] },
    GameOption { key: "loan_home", label: "Loans: going home", choices: &["x2.0", "x1.0", "x1.5", "x2.5", "x3.0", "x4.0"] },
    GameOption { key: "loan_playing_time", label: "Loans: where he plays", choices: &["x1.3", "x1.0", "x1.5", "x2.0", "x2.5", "x3.0"] },
    GameOption { key: "loan_list", label: "Loans: loan list", choices: &["Any lendable", "Only spare players"] },
    GameOption { key: "loan_level", label: "Loans: club level x his rep", choices: &["Off", "0.25", "0.50", "0.75", "1.00", "1.25", "1.50"] },
    GameOption { key: "loan_listed_willing", label: "Loans: listed player accepts", choices: OFF_ON },
    GameOption { key: "loan_youth_demand", label: "Loans: demand for youngsters", choices: &["x3.0", "x1.0", "x1.5", "x2.0", "x4.0", "x5.0"] },
    GameOption { key: "loan_unhappiness", label: "Loans: blocked starter loses", choices: &["30", "0", "10", "20", "50", "100"] },
    GameOption { key: "loan_unhappiness_gap", label: "Loans: bigger club by", choices: &["1000", "0", "500", "1500", "2000", "3000"] },
    GameOption { key: "scout_reputation", label: "Scouts: fame weight %", choices: &["100", "0", "25", "50", "75"] },
    GameOption { key: "budget_caps", label: "No per-nation budget brake", choices: OFF_ON },
];

// The numbers of the options above, in the order of their choices.
const YOUTH_AGE: &[i32] = &[21, 17, 18, 19, 20, 22, 23, 24, 25];
const TOP: &[i32] = &[2, 1, 3, 4, 5];
const TRAINING_MARGIN: &[i32] = &[3, -5, 0, 1, 2, 5, 10, 15, 20];
const COVER_REGULAR: &[i32] = &[2, 0, 1, 3, 4, 5];
const COVER_BACKUP: &[i32] = &[1, 0, 2, 3, 4, 5];
const COVER_RATIO: &[i32] = &[90, 50, 60, 70, 80, 100, 110, 120];
const SQUAD_MIN: &[i32] = &[20, 0, 15, 18, 22, 25, 30];
const REQUEST_WILLINGNESS: &[f64] = &[2.75, 1.0, 1.5, 2.0, 2.5, 3.0, 3.5, 4.0, 5.0];
const REQUESTS: &[u32] = &[2, 1, 4, 8, 16, 32, 64];
const HOME: &[f64] = &[2.0, 1.0, 1.5, 2.5, 3.0, 4.0];
const PLAYING_TIME: &[f64] = &[1.3, 1.0, 1.5, 2.0, 2.5, 3.0];
const LEVEL: &[f64] = &[0.0, 0.25, 0.5, 0.75, 1.0, 1.25, 1.5];
const YOUTH_DEMAND: &[f64] = &[3.0, 1.0, 1.5, 2.0, 4.0, 5.0];
const UNHAPPINESS: &[i32] = &[30, 0, 10, 20, 50, 100];
const UNHAPPINESS_GAP: &[i32] = &[1000, 0, 500, 1500, 2000, 3000];
const SCOUT_REPUTATION: &[i32] = &[100, 0, 25, 50, 75];

/// The willingness given to a listed player who passes (`loan_listed_willing`): the AI's request threshold in the
/// original (0x8427f0), above the target choice's gate (3.15) and the "no intention of going" refusal (< 1).
const LISTED_WILLINGNESS: f64 = 3.5;
/// The first players of a line the owner never lists with `loan_list` spare (goalkeeper, defence, midfield, attack):
/// the starters and one more.
const SPARE_LINE: [i32; 4] = [2, 5, 5, 3];
/// The first players of the whole squad, by CA, the owner never lists with `loan_list` spare: a match squad (11
/// starters and 9 on the bench).
const MATCH_SQUAD: i32 = 20;
/// The position ratings of each line: goalkeeper, defence (sweeper, defender, wing back), midfield (defensive, centre,
/// attacking), attack.
const LINES: [&[u32]; 4] = [
    &[player_sheet::GOALKEEPER],
    &[player_sheet::SWEEPER, player_sheet::DEFENDER, player_sheet::WING_BACK],
    &[player_sheet::DEFENSIVE_MIDFIELDER, player_sheet::MIDFIELDER, player_sheet::ATTACKING_MIDFIELDER],
    &[player_sheet::ATTACKER],
];

/// The loan rules in force (None: `loans` off, the original game).
struct Rules {
    youth_age: i32,
    youth_top: i32,
    others_top: i32,
    training_margin: i32,
    cover_regular: i32,
    cover_backup: i32,
    cover_ratio: f64,
    squad_min: i32,
    spare_only: bool,
    level: f64,
}

fn rules() -> Option<Rules> {
    if !option_on!("loans") {
        return None;
    }
    Some(Rules {
        youth_age: YOUTH_AGE[option_value!("loan_youth_age") as u32 as usize],
        youth_top: TOP[option_value!("loan_youth_top") as u32 as usize],
        others_top: TOP[option_value!("loan_others_top") as u32 as usize],
        training_margin: TRAINING_MARGIN[option_value!("loan_training_margin") as u32 as usize],
        cover_regular: COVER_REGULAR[option_value!("loan_cover_regular") as u32 as usize],
        cover_backup: COVER_BACKUP[option_value!("loan_cover_backup") as u32 as usize],
        cover_ratio: COVER_RATIO[option_value!("loan_cover_ratio") as u32 as usize] as f64 / 100.0,
        squad_min: SQUAD_MIN[option_value!("loan_squad_min") as u32 as usize],
        spare_only: option_value!("loan_list") != 0,
        level: LEVEL[option_value!("loan_level") as u32 as usize],
    })
}

unsafe fn contract(p: Staff, club: u32) -> Contract {
    Contract(exe::contract_manager_get_contract_for_club(read_usize(G_CONTRACT_MANAGER), p, club))
}

unsafe fn human(club: u32) -> bool {
    exe::human_manager_is_human_club(club, 0, 1, 0, 0) != 0
}

/// A person of the game's table (the squad slots may hold leftovers).
unsafe fn valid_person(p: u32) -> bool {
    let (base, n) = (read_usize(G_STAFF_TABLE), read_usize(G_STAFF_COUNT));
    base != 0 && n < 2_000_000 && p >= base && p < base + staff::SIZE * n && (p - base) % staff::SIZE == 0
}

/// The players at `club` now (squad slots, the person's club is it, with a player sheet).
unsafe fn squad(club: u32) -> impl Iterator<Item = Staff> {
    (0..50).map(move |j| Club(club).squad(j))
        .filter(move |&q| valid_person(q) && Staff(q).club_job().0 == club && !Staff(q).player().is_null())
        .map(Staff)
}

unsafe fn ca(p: Staff) -> i32 {
    p.player().current_ability() as u16 as i32
}

unsafe fn age(p: Staff) -> i32 {
    p.age() as u8 as i32
}

unsafe fn status(k: Contract) -> i32 {
    (k.squad_status() >> 4) as i32
}

/// The best rating of the sheet in line `l`.
unsafe fn line_rating(sheet: u32, l: u32) -> i32 {
    LINES[l as usize].iter().map(|&o| read_u8(sheet + o) as i32).max().unwrap_or(0)
}

/// The player's line: the one of the highest rating (the last on a tie).
unsafe fn line(p: Staff) -> u32 {
    let sheet = p.player().addr();
    (0..4).max_by_key(|&l| (line_rating(sheet, l), l)).unwrap_or(2)
}

/// The CAs of the players at `club` who play in line `l` (rating 15 or more), but `p`.
unsafe fn line_cas(club: u32, l: u32, p: Staff) -> Vec<i32> {
    squad(club).filter(|&q| q != p && line_rating(q.player().addr(), l) >= 15).map(|q| ca(q)).collect()
}

/// How many at the owner cover the player: same line, CA of at least `cover_ratio` × his.
unsafe fn cover(r: &Rules, owner: u32, p: Staff) -> i32 {
    let mine = ca(p) as f64;
    line_cas(owner, line(p), p).iter().filter(|&&c| c as f64 >= r.cover_ratio * mine).count() as i32
}

/// The rank the player would have in his line at `club` (1 = the best).
unsafe fn rank(club: u32, p: Staff) -> i32 {
    let mine = ca(p);
    1 + line_cas(club, line(p), p).iter().filter(|&&c| c > mine).count() as i32
}

/// The nation's id (the field may point to the record, whose +0 is the id).
unsafe fn nation_id(x: u32) -> u32 {
    if x < 0x10000 { x } else { read_usize(x) }
}

/// Going home: the destination is of the player's nation and the owner is not.
unsafe fn going_home(p: Staff, owner: u32, dest: u32) -> bool {
    let n = nation_id(p.nation().0);
    n != 0 && nation_id(Club(dest).nation().0) == n && nation_id(Club(owner).nation().0) != n
}

unsafe fn training(club: u32) -> i32 {
    Club(club).training() as u8 as i32
}

unsafe fn reputation(club: u32) -> i32 {
    Club(club).reputation() as u16 as i32
}

/// `loan_list` spare: the player is spare at his club: rotation or below (status 3 to 7), outside the first
/// `SPARE_LINE` of his line and outside the `MATCH_SQUAD` best of the whole squad.
unsafe fn spare(owner: u32, p: Staff, k: Contract) -> bool {
    if status(k) < 3 || rank(owner, p) <= SPARE_LINE[line(p) as usize] {
        return false;
    }
    let mine = ca(p);
    squad(owner).filter(|&q| q != p && ca(q) > mine).count() as i32 >= MATCH_SQUAD
}

/// Rule A without the destination: would the AI owner lend this player (contract `k`)? `home` lowers the cover.
unsafe fn lendable(r: &Rules, owner: u32, p: Staff, k: Contract, home: bool) -> bool {
    let st = status(k);
    if st <= 1 {
        return false;
    }
    if r.squad_min > 0 && squad(owner).count() as i32 <= r.squad_min {
        return false;
    }
    let youth = age(p) <= r.youth_age;
    let mut need = if st == 2 { r.cover_regular } else if youth { 0 } else { r.cover_backup };
    if home {
        need = (need - 1).max(0);
    }
    need == 0 || cover(r, owner, p) >= need
}

/// Rule A, for the loan of `p` from `owner` (AI) to `dest`: Some(0) lends, Some(2) refuses, None = not its case.
unsafe fn rule_a(r: &Rules, owner: u32, p: Staff, dest: u32) -> Option<u8> {
    let k = contract(p, owner);
    if k.is_null() || p.player().is_null() || p.club_job().0 != owner || k.contract_type() & 0x3f != 2 || k.leaving_on_bosman() != 0
        || !contract(p, dest).is_null() {
        return None;
    }
    let home = going_home(p, owner, dest);
    let youth = age(p) <= r.youth_age;
    if !lendable(r, owner, p, k, home) {
        return Some(2);
    }
    // playing time: nobody goes on loan to the bench
    if rank(dest, p) > if youth { r.youth_top } else { r.others_top } {
        return Some(2);
    }
    if youth && !home && training(dest) < training(owner) - r.training_margin {
        return Some(2);
    }
    // loan_level: an adult does not go down to a much smaller club (its reputation against his home reputation, +0x9;
    // Lucas, 20/12/2026: the Tweaks read the current one, +0xb)
    if !youth && r.level > 0.0 && (reputation(dest) as f64) < r.level * p.player().home_reputation() as u16 as f64 {
        return Some(2);
    }
    Some(0)
}

/// Set while the target choice (0x83f3a0) predicts a loan for its candidates: not a real decision (rule E).
static PREDICTING: AtomicBool = AtomicBool::new(false);

/// Runs the target choice's loan prediction `f` marked as a prediction.
pub(crate) fn predicting<R>(f: impl FnOnce() -> R) -> R {
    let before = PREDICTING.swap(true, Relaxed);
    let r = f();
    PREDICTING.store(before, Relaxed);
    r
}

/// Option loans, rules A and E: the owner's answer `r` (0 lends, 1 negotiates, 2 refuses) to a loan request, from
/// `shortlist_manager_predict_selling_club_response` (0x84af00).
pub(crate) unsafe fn owner_decision(seller: u32, player: u32, buyer: u32, loan: u32, r: u8) -> u8 {
    let Some(rules) = rules() else { return r };
    if loan as u8 == 0 || seller < 0x10000 || buyer < 0x10000 || seller == buyer || Club(seller).manager().0 == player || human(seller) {
        return r;
    }
    let p = Staff(player);
    let new = rule_a(&rules, seller, p, buyer).unwrap_or(r);
    if PREDICTING.load(Relaxed) {
        return new;
    }
    fixed!("option loans", "owner {:#x} {} person {} on loan to {:#x} (original {})", seller, if new == 0 { "lends" } else { "refuses" }, read_i32(player), buyer, r);
    // E: the starter who wanted to go to a bigger club and the owner did not let him
    let unhappiness = UNHAPPINESS[option_value!("loan_unhappiness") as u32 as usize];
    if new == 2 && unhappiness > 0 && reputation(buyer) >= reputation(seller) + UNHAPPINESS_GAP[option_value!("loan_unhappiness_gap") as u32 as usize] {
        let k = contract(p, seller);
        if !k.is_null() && (1..=2).contains(&status(k)) {
            let h = (k.happiness() as i32 - unhappiness).max(-100);
            fixed!("option loan_unhappiness", "person {} blocked from {:#x}: happiness {} -> {}", read_i32(player), buyer, k.happiness(), h);
            k.set_happiness(h as i8);
        }
    }
    new
}

/// Option loans, rule B: after the squad assessment of `update_club_shortlist` (the call at 0x83a763), the AI owner
/// puts on the loan list whoever rule A would lend (without the destination); `loan_list` spare, only spare players.
pub(crate) unsafe fn after_squad_assessment(club: u32) {
    let Some(rules) = rules() else { return };
    if club < 0x10000 || human(club) {
        return;
    }
    for j in 0..50 {
        let p = Club(club).squad(j);
        if !valid_person(p) {
            continue;
        }
        let p = Staff(p);
        let k = contract(p, club);
        if k.is_null() || k.transfer_status() & transfer_status::LOAN_LISTED != 0 {
            continue;
        }
        if !p.player().is_null() && p.club_job().0 == club && k.contract_type() & 0x3f == 2 && k.leaving_on_bosman() == 0
            && lendable(&rules, club, p, k, false) && (!rules.spare_only || spare(club, p, k)) {
            fixed!("option loans list", "club {:#x} lists person {} for loan", club, read_i32(p.addr()));
            k.set_transfer_status(k.transfer_status() | transfer_status::LOAN_LISTED);
        }
    }
}

/// `loan_listed_willing`: the player his club listed for loan, to another club of reputation at least `loan_level` ×
/// his (the youngster too) and, the youngster not going home, within the Training margin.
unsafe fn listed_accepts(r: &Rules, p: Staff, owner: u32, club: u32) -> bool {
    if owner < 0x10000 || owner == club {
        return false;
    }
    let listed: unsafe extern "C" fn(u32, u32) -> u32 = core::mem::transmute(FN_STAFF_IS_LOAN_LISTED as usize);
    if listed(p.addr(), 0) == 0 || (reputation(club) as f64) < r.level * p.player().home_reputation() as u16 as f64 {
        return false;
    }
    age(p) > r.youth_age || going_home(p, owner, club) || training(club) >= training(owner) - r.training_margin
}

/// Option loans, rule C: the willingness `v` of `person` to go on loan to `club` (`staff_interest_in_joining_club`,
/// 0x846920): × `loan_home` to a club of his nation from abroad, × `loan_playing_time` where he would be first or
/// second of his line, and `loan_listed_willing`. The original's zero stays.
pub(crate) unsafe fn loan_willingness(v: f64, person: Staff, club: Club, loan: u32) -> f64 {
    let Some(rules) = rules() else { return v };
    if loan as u8 == 0 || v <= 0.0 || person.is_null() || club.0 < 0x10000 || person.player().is_null() {
        return v;
    }
    let mut w = v;
    let owner = person.club_job().0;
    let home = HOME[option_value!("loan_home") as u32 as usize];
    if home != 1.0 && owner >= 0x10000 && going_home(person, owner, club.0) {
        w *= home;
    }
    let playing_time = PLAYING_TIME[option_value!("loan_playing_time") as u32 as usize];
    if playing_time != 1.0 && rank(club.0, person) <= 2 {
        w *= playing_time;
    }
    if option_on!("loan_listed_willing") && w < LISTED_WILLINGNESS && listed_accepts(&rules, person, owner, club.0) {
        w = LISTED_WILLINGNESS;
    }
    if w != v {
        fixed!("option loans willingness", "person {} to {:#x}: willingness {:.2} -> {:.2}", read_i32(person.addr()), club.0, v, w);
    }
    w
}

/// Option loans, rule C: the willingness the AI needs to ask for a loan (`try_loan_offer_for_player`, 0x8427f0; the
/// original 3.5).
pub(crate) unsafe fn request_willingness() -> f64 {
    if !option_on!("loans") {
        return read_f64(rdata::F64_3_5);
    }
    REQUEST_WILLINGNESS[option_value!("loan_request_willingness") as u32 as usize]
}

/// Option loans, rule C: the bound of the loan request draw of `make_club_bids` (0x84aaf9): the club's reputation / 10
/// in the original, / 10 × `loan_requests` (the `sar edx, 2` of the original's division by 10 shifted further).
pub(crate) fn loan_request_draw(reputation: i32) -> i32 {
    if !option_on!("loans") {
        return reputation / 10;
    }
    let shift = 2 + REQUESTS[option_value!("loan_requests") as u32 as usize].trailing_zeros();
    reputation * 2 / (5 << shift)
}

/// Option loans, rule D: the target choice's score draw (`r` = 92 + random(17), 0x840610) of candidate `p` for loan slot
/// `slot` of `club`: × `loan_youth_demand` for a youngster who would be among `loan_youth_top` of his line there and goes
/// home or to a Training within the margin.
pub(crate) unsafe fn youth_demand(r: i32, slot: u32, club: Club, p: Staff) -> i32 {
    let Some(rules) = rules() else { return r };
    let f = YOUTH_DEMAND[option_value!("loan_youth_demand") as u32 as usize];
    if f == 1.0 || p.0 < 0x10000 || slot < 0x10000 || club.0 < 0x10000 || p.player().is_null() || read_u8(slot + shortlist_slot::FLAGS) & 1 == 0 {
        return r;
    }
    let owner = p.club_job().0;
    if age(p) > rules.youth_age || owner < 0x10000 || owner == club.0 || rank(club.0, p) > rules.youth_top
        || !(going_home(p, owner, club.0) || training(club.0) >= training(owner) - rules.training_margin) {
        return r;
    }
    fixed!("option loan_youth_demand", "club {:#x} weighs youngster {} x{}", club.0, read_i32(p.addr()), f);
    (r as f64 * f) as i32
}

/// Option loans: `end_loan` (0x4d07e0) of a person with no club does what the game's daily pass does (0x4c80ed): it
/// only removes the loan contract, without the box contract_manager.cpp 5929. True when it did.
pub(crate) unsafe fn end_loan_without_club(manager: u32, person: Staff) -> bool {
    if !option_on!("loans") || person.is_null() {
        return false;
    }
    fixed!("option loans end", "person {} has no club: loan contract removed", read_i32(person.addr()));
    let remove: unsafe extern "thiscall" fn(u32, u32) = core::mem::transmute(FN_CONTRACT_MANAGER_REMOVE_LOAN_CONTRACT as usize);
    remove(manager, person.addr());
    true
}

/// Option scout_reputation: the reputation `viewed` that a human club's scout (club `c`) mixes into his estimate of
/// player `p` (`perceived_ability`, 0x6e86d0, kind 2 current, otherwise potential) becomes k × it + (1 − k) × the true
/// ability × 50. The AI judges as the original.
pub(crate) unsafe fn scout_reputation(viewed: i16, p: Staff, c: Club, kind: i8) -> i16 {
    let k = SCOUT_REPUTATION[option_value!("scout_reputation") as u32 as usize];
    if k >= 100 || c.is_null() || p.player().is_null() || !human(c.0) {
        return viewed;
    }
    let ability = if kind == 2 { p.player().current_ability() as u16 as i32 } else { p.player().potential_ability() as u16 as i32 };
    let mix = ((k * viewed as i32 + (100 - k) * ability * 50) / 100).clamp(0, 10000) as i16;
    fixed!("option scout_reputation", "person {}: reputation {} judged as {}", read_i32(p.addr()), viewed, mix);
    mix
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loan_number_tables_follow_their_choices() {
        let tables: &[(&str, u32)] = &[
            ("loan_youth_age", YOUTH_AGE.len() as u32), ("loan_youth_top", TOP.len() as u32), ("loan_others_top", TOP.len() as u32),
            ("loan_training_margin", TRAINING_MARGIN.len() as u32), ("loan_cover_regular", COVER_REGULAR.len() as u32),
            ("loan_cover_backup", COVER_BACKUP.len() as u32), ("loan_cover_ratio", COVER_RATIO.len() as u32), ("loan_squad_min", SQUAD_MIN.len() as u32),
            ("loan_request_willingness", REQUEST_WILLINGNESS.len() as u32), ("loan_requests", REQUESTS.len() as u32), ("loan_home", HOME.len() as u32),
            ("loan_playing_time", PLAYING_TIME.len() as u32), ("loan_level", LEVEL.len() as u32), ("loan_youth_demand", YOUTH_DEMAND.len() as u32),
            ("loan_unhappiness", UNHAPPINESS.len() as u32), ("loan_unhappiness_gap", UNHAPPINESS_GAP.len() as u32), ("scout_reputation", SCOUT_REPUTATION.len() as u32),
        ];
        for &(key, n) in tables {
            let o = OPTIONS.iter().find(|o| o.key == key).unwrap();
            assert_eq!(o.choices.len(), n as usize, "{}", key);
        }
    }

    #[test]
    fn options_loan_request_draw_with_x1_is_the_originals() {
        for rep in [0, 1, 9, 10, 19, 1234, 9999, -15] {
            assert_eq!(rep * 2 / (5 << (2 + REQUESTS[1].trailing_zeros())), rep / 10);
        }
    }
}
