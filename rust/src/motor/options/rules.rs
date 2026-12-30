//! Options group: Rules and limits (NickPatcher list rows 24-49): foreigners, work permits, contracts, manager jobs, transfers, registration.
//! Every option is off by default; each NickPatcher patch is an option of its own (docs/OPTIONS.md,
//! docs/OPTIONS.md). The code of each one sits in the routine its patch changes, under a comment naming it.
use super::*;

pub(crate) static OPTIONS: &[GameOption] = &[
    GameOption { key: "rules_turkey", label: "Turkey: subs, foreigners", choices: OFF_ON },
    GameOption { key: "foreign_england", label: "No England non-EU limit", choices: OFF_ON },
    GameOption { key: "foreign_none_all", label: "No foreign limits", choices: OFF_ON },
    GameOption { key: "foreign_none_eu", label: "No non-EU match limits", choices: OFF_ON },
    GameOption { key: "foreign_mls", label: "No MLS foreign limits", choices: OFF_ON },
    GameOption { key: "foreign_portugal", label: "No Portugal limits", choices: OFF_ON },
    GameOption { key: "foreign_poland", label: "Poland: 17 foreigners", choices: OFF_ON },
    GameOption { key: "no_basque_rule", label: "No Basque-only clubs", choices: OFF_ON },
    GameOption { key: "basque_not_foreign", label: "Basques at home in Spain", choices: OFF_ON },
    GameOption { key: "no_work_permits", label: "No work permits", choices: OFF_ON },
    GameOption { key: "no_new_transfer_rules", label: "No unprotected contracts", choices: OFF_ON },
    GameOption { key: "hide_private_bids", label: "Hide non-public bids", choices: OFF_ON },
    GameOption { key: "manage_any_club", label: "Manage any team", choices: OFF_ON },
    GameOption { key: "jobs_abroad", label: "Jobs abroad easier", choices: OFF_ON },
    GameOption { key: "board_allows_offers", label: "Board allows any offer", choices: OFF_ON },
    GameOption { key: "youngsters_listen", label: "Under-18s hear offers", choices: OFF_ON },
    GameOption { key: "always_ask_wage", label: "Always ask for wage", choices: OFF_ON },
    GameOption { key: "halve_signing_fees", label: "Halve signing-on fees", choices: OFF_ON },
    GameOption { key: "far_future_transfers", label: "Future transfers > 2010", choices: OFF_ON },
    GameOption { key: "instant_status_reset", label: "Instant status re-offer", choices: OFF_ON },
    GameOption { key: "january_champions", label: "January signings in CL", choices: OFF_ON },
    GameOption { key: "euro_register_30", label: "Euro registration 30", choices: OFF_ON },
    GameOption { key: "national_squad_26", label: "National squads of 26", choices: OFF_ON },
    GameOption { key: "sell_on_50", label: "Next sale share to 50%", choices: OFF_ON },
];

/// Option sell_on_50: the steps of 5% the share of the next sale goes past the original's 25%, in the draws of the
/// computer's bids (0x8e6c0d to 0x8e72ce) and in the bid screen.
pub(crate) fn sell_on_steps() -> i32 {
    if option_on!("sell_on_50") { 5 } else { 0 }
}

/// The highest share of the next sale on the bid screen (0x8eabe1, 0x8edb66: 25%).
pub(crate) fn sell_on_cap() -> i8 {
    0x19 + 5 * sell_on_steps() as i8
}
