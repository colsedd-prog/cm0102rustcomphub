//! Options group: Substitutes: NickPatcher's substitute patches, each on its own and combinable (comp.rs `substitutes_option`).
//! Every option is off by default; each NickPatcher patch is an option of its own (docs/OPTIONS.md).
use super::*;

pub(crate) static OPTIONS: &[GameOption] = &[
    GameOption { key: "subs_seven", label: "Subs: 7 named", choices: OFF_ON },
    GameOption { key: "subs_england_9_5", label: "Subs: 9+5 England", choices: OFF_ON },
    GameOption { key: "subs_italy_9_5", label: "Subs: 9+5 Italy", choices: OFF_ON },
    GameOption { key: "subs_brazil_9", label: "Subs: 9 Brazil", choices: OFF_ON },
    GameOption { key: "subs_libertadores_9_5", label: "Subs: 9+5 Libertadores", choices: OFF_ON },
    GameOption { key: "subs_french_finals_9_5", label: "Subs: 9+5 French finals", choices: OFF_ON },
    GameOption { key: "subs_all_9_5", label: "Subs: 9+5 everywhere", choices: OFF_ON },
    GameOption { key: "subs_all_but_england_9_5", label: "Subs: 9+5 not England", choices: OFF_ON },
];
