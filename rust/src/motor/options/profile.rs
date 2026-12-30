//! The profile of a player: his current and potential ability, beside the statistics (option `profile_ca_pa`).
use super::*;
use cm0102_central::database::bytes;

pub(crate) static OPTIONS: &[GameOption] = &[GameOption { key: "profile_ca_pa", label: "Abilities on the profile", choices: &["Off", "Known", "Everybody"] }];

/// The current and the potential ability, from 0 to 200, each `None` for a player the manager does not know. (The game turns a potential
/// below zero of the database into a number when the career begins.) `None`: the option is off, or the profile shows no attributes.
pub(crate) unsafe fn abilities(p: Staff) -> Option<[Option<i32>; 2]> {
    let whose = option_value!("profile_ca_pa");
    if whose == 0 || option_on!("blind_mode") {
        return None;
    }
    let known = whose == 2 || opt_search::well_known(tel26_slot_manager(), p);
    let sheet = p.player();
    Some([sheet.current_ability() as i16, sheet.potential_ability() as i16].map(|v| Some(v as i32).filter(|_| known)))
}

/// In the first place of the table of the statistics, which has nothing there on the page of the attributes.
pub(crate) unsafe fn beside_the_statistics(table: u32, p: Staff) {
    if opt_profile_bars::beside_the_statistics(table, p) {
        return;
    }
    let Some(numbers) = abilities(p) else { return };
    let numbers = numbers.map(|v| v.map_or("-".to_string(), |v| v.to_string())).join(" / ");
    let cell = |align: u32, colour: u32, words: &str| profile_cell(table, 0, 0, 1, 0, align, 2, colour_word(colour), bytes(words).as_ptr() as u32);
    cell(1, G_GUI_COLOUR_PALE_GREY, "  CA / PA");
    cell(0x40, G_GUI_COLOUR_YELLOW, &format!("{numbers}  "));
}
