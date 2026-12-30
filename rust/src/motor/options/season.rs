//! Options group: Season rules (NickPatcher list rows 50-66 and 183): loans, transfer budgets, complaints, training,
//! fitness, injuries, attributes, promotion. Every option is off by default; each NickPatcher patch is an option of its
//! own (docs/OPTIONS.md, docs/OPTIONS.md). The code sits in the game's routines, next to the byte each
//! patch changes.
use super::*;
use std::sync::OnceLock;

pub(crate) static OPTIONS: &[GameOption] = &[
    GameOption { key: "loans_increase", label: "Loans: more (Saturn)", choices: OFF_ON },
    GameOption { key: "loans_update", label: "Loans: update", choices: OFF_ON },
    GameOption { key: "loans_no_4_month_limit", label: "Loans: no 4-month limit", choices: OFF_ON },
    GameOption { key: "loans_no_eu_only", label: "Loans: not EU-only", choices: OFF_ON },
    GameOption { key: "loans_non_eu", label: "Loans: approach non-EU", choices: OFF_ON },
    GameOption { key: "loans_in_europe", label: "Loans: play in Europe", choices: OFF_ON },
    GameOption { key: "loans_no_purchase", label: "Loans: can't be bought", choices: OFF_ON },
    GameOption { key: "loans_same_division", label: "Loans: same division", choices: OFF_ON },
    GameOption { key: "budget_no_nation_bias", label: "Budget: no nation bias", choices: OFF_ON },
    GameOption { key: "complaint_rep_cut_small", label: "Complaint: small rep cut", choices: OFF_ON },
    GameOption { key: "training_no_complaints", label: "Training: no complaints", choices: OFF_ON },
    GameOption { key: "fitness_fiestita", label: "Fitness: Fiestita", choices: OFF_ON },
    GameOption { key: "fitness_nick_v3", label: "Fitness: Nick V3", choices: OFF_ON },
    GameOption { key: "injury_pause_minor", label: "Pause on minor injury", choices: OFF_ON },
    GameOption { key: "attributes_uncapped", label: "Attributes above 20", choices: OFF_ON },
    GameOption { key: "conference_two_up", label: "Conference: 2 promoted", choices: OFF_ON },
    GameOption { key: "no_turnover_copy", label: "No copy at season's end", choices: OFF_ON }, // ours (central_copy)
];

/// Whether IncreaseLoans or LoansUpdate is on (the bytes they share: France's and Ireland's loans end at any time,
/// Scotland's long loans at any age, England's eight at once).
pub(crate) fn loans_more() -> bool {
    option_on!("loans_increase") || option_on!("loans_update")
}

/// The game text at `addr` with the first `from` replaced by `to`, read once and kept for the run (the patches write the
/// new letters over the exe's text; here the routine passes this copy instead).
unsafe fn replaced(cell: &'static OnceLock<Vec<u8>>, addr: u32, from: &str, to: &str) -> u32 {
    cell.get_or_init(|| {
        let text = c_string_bytes(addr);
        let text = text.strip_suffix(&[0]).unwrap_or(&text);
        let at = text.windows(from.len()).position(|w| w == from.as_bytes()).expect("loan text");
        let mut v = text[..at].to_vec();
        v.extend_from_slice(to.as_bytes());
        v.extend_from_slice(&text[at + from.len()..]);
        v.push(0);
        v
    })
    .as_ptr() as u32
}

/// The loan texts the two loan patches rewrite: "five players in a season" (0x9c4534, both patches, and the cancelled
/// move news 0xa9ca18, IncreaseLoans) and "two players at any one time" (0x9c44d4, LoansUpdate) say "nine".
pub(crate) unsafe fn loan_text(addr: u32) -> u32 {
    static FIVE: OnceLock<Vec<u8>> = OnceLock::new();
    static NEWS: OnceLock<Vec<u8>> = OnceLock::new();
    static TWO: OnceLock<Vec<u8>> = OnceLock::new();
    match addr {
        0x9c4534 if loans_more() => replaced(&FIVE, addr, "five", "nine"),
        0xa9ca18 if option_on!("loans_increase") => replaced(&NEWS, addr, "five", "nine"),
        0x9c44d4 if option_on!("loans_update") => replaced(&TWO, addr, "two", "nine"),
        _ => addr,
    }
}

/// Option loans_no_eu_only (NickPatcher RemoveEUOnlyLoanRestriction): the four places of the human's screens that stop a
/// player needing a work permit (match availability, the squad status, the team selection, the loan approach) let
/// him through.
pub(crate) unsafe fn permit_ignored(person: u32, place: &str) -> bool {
    if !option_on!("loans_no_eu_only") {
        return false;
    }
    fixed!("option loans_no_eu_only", "{}: player {:#x} without a work permit let through", place, person);
    true
}

/// Option loans_non_eu (NickPatcher AllowNonEULoans): the human may approach a player who needs a work permit.
pub(crate) unsafe fn non_eu_loan_approach(person: u32) -> bool {
    if !option_on!("loans_non_eu") {
        return false;
    }
    fixed!("option loans_non_eu", "loan approach: player {:#x} without a work permit let through", person);
    true
}

/// Option loans_no_purchase (Saturn v5 Loan_players_purchase_protection): a player on loan
/// (`CONTRACT_MANAGER::get_loan_contract`) cannot be approached to buy or sign, by the AI or the human.
pub(crate) unsafe fn on_loan_protected(person: u32, place: &str) -> bool {
    if !option_on!("loans_no_purchase") || exe::contract_manager_get_loan_contract(read_usize(G_CONTRACT_MANAGER), person) == 0 {
        return false;
    }
    fixed!("option loans_no_purchase", "{}: player {:#x} on loan left out", place, person);
    true
}

/// Option fitness_fiestita (NickPatcher FitnessPatch, by Fiestita): the season bounds (day, month from 0) that the patch
/// writes in the create_*_comps routines of 18 nations, by the Setup.cpp row of the routine's null-entry box (the key of
/// each `KeyNationComps`); the years and weekdays stay. Read from the patched bytes (its cave code included) with a
/// small emulator, against the 3.9.68. The comments give the original bounds.
pub(crate) fn fitness_season(row: u32) -> Option<((u16, u8), (u16, u8))> {
    if !option_on!("fitness_fiestita") {
        return None;
    }
    let bounds = match row {
        0x311f => ((1, 7), (1, 6)),    // Argentina: 23 Aug - 19 Jul
        0x31a1 => ((24, 5), (1, 5)),   // Belgium: 3 Aug - 1 Jun
        0x3239 => ((25, 5), (1, 5)),   // Croatia: 24 Jul - 14 May
        0x327e => ((24, 5), (1, 5)),   // Denmark: 27 Jul - 14 Jun
        0x32c1 => ((24, 5), (1, 5)),   // England: 10 Aug - 24 May
        0x3311 => ((25, 0), (24, 11)), // Finland: 29 Apr - 12 Nov
        0x3397 => ((24, 5), (6, 5)),   // Germany: 10 Aug - 14 Jun
        0x33e1 => ((24, 5), (31, 4)),  // Greece: 15 Aug - 21 May
        0x3423 => ((24, 5), (7, 5)),   // Holland: 16 Aug - 7 Jun
        0x3466 => ((24, 5), (1, 5)),   // Ireland: 1 Aug - 23 Apr
        0x34af => ((24, 5), (8, 5)),   // Italy: 6 Sep - 8 Jun
        0x3546 => ((24, 5), (5, 5)),   // Northern Ireland: 12 Aug - 5 May
        0x358c => ((25, 0), (24, 11)), // Norway: 12 Apr - 31 Oct
        0x3612 => ((24, 5), (8, 5)),   // Portugal: 25 Aug - 8 Jun
        0x36a1 => ((24, 5), (1, 5)),   // Scotland: 2 Aug - 24 May
        0x372e => ((24, 5), (8, 5)),   // Spain: 1 Sep - 14 Jun
        0x377d => ((25, 0), (24, 11)), // Sweden: 6 Apr - 26 Oct
        0x37c9 => ((24, 5), (31, 4)),  // Turkey: 8 Aug - 21 May
        _ => return None,
    };
    fixed!("option fitness_fiestita", "season bounds of the nation of Setup.cpp row {:#x}: {:?}", row, bounds);
    Some(bounds)
}
