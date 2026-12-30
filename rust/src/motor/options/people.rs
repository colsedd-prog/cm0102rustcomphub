//! Options group: Regens, players and manager (rows 67-80 of the NickPatcher list; docs/OPTIONS.md).
//! Every option is off by default; each NickPatcher patch is an option of its own (docs/OPTIONS.md).
//! The Saturn ones (rows 79 and 80) are one option per patch of the Saturn folders, keyed `saturn_v<N>_...`.
use super::*;
use cm0102_central::json::Json;

pub(crate) static OPTIONS: &[GameOption] = &[
    GameOption { key: "regen_fixes", label: "Regen fixes", choices: OFF_ON },
    GameOption { key: "tapani_regens", label: "Tapani's regen code", choices: OFF_ON },
    GameOption { key: "manager_potential", label: "Your potential grows", choices: OFF_ON },
    GameOption { key: "manager_attributes", label: "Your own attributes", choices: OFF_ON },
    GameOption { key: "pregens", label: "Pregens multiplier", choices: &["Off", "1.30", "1.50", "1.90"] },
    GameOption { key: "regen_good_nation", label: "Regen to a good nation", choices: OFF_ON },
    GameOption { key: "brazil_common_names", label: "Brazil common names", choices: OFF_ON },
    GameOption { key: "retire_from_34", label: "No retiring before 34", choices: OFF_ON },
    GameOption { key: "employed_managers_retire_later", label: "Employed mgrs retire late", choices: OFF_ON },
    GameOption { key: "unemployed_managers_retire_later", label: "Jobless mgrs retire late", choices: OFF_ON },
    GameOption { key: "saturn_v1_younger_regens", label: "Saturn v1 younger regens", choices: OFF_ON },
    GameOption { key: "saturn_v6_regen_tweak_2", label: "Saturn v6 regen tweak 2", choices: OFF_ON },
    GameOption { key: "saturn_v6_regen_ca_reset", label: "Saturn v6 regen CA reset", choices: OFF_ON },
    GameOption { key: "saturn_v8_regens_mega_boost", label: "Saturn v8 regens boost", choices: OFF_ON },
    GameOption { key: "saturn_v7_goalkeeper_training", label: "Saturn v7 GK training", choices: OFF_ON },
    GameOption { key: "saturn_v4_loans_boost", label: "Saturn v4 loans boost", choices: OFF_ON },
    GameOption { key: "saturn_v3_job_nudge", label: "Saturn v3 job nudge", choices: OFF_ON },
    GameOption { key: "saturn_v4_job_nudge_edit", label: "Saturn v4 job nudge edit", choices: OFF_ON },
    GameOption { key: "shared_nicknames", label: "Nicknames for every manager", choices: OFF_ON },
    GameOption { key: "brazil_matching_nicknames", label: "Brazil nicknames that match", choices: OFF_ON },
    GameOption { key: "free_notice", label: "A notice that it is free", choices: OFF_ON },
];

// Option `free_notice`: each human manager is told once, when his career opens, that the game costs nothing.

/// The headline of the letter and its text, in English and in Portuguese: the CLZ's own, as its version with the DLLs gives it.
#[cfg(not(feature = "clz"))]
const IT_IS_FREE: [[&str; 2]; 2] = [[""; 2]; 2];
#[cfg(feature = "clz")]
const IT_IS_FREE: [[&str; 2]; 2] = [["CLZ Leagues Patch is free!", "CLZ Leagues Patch é gratuito!"],
    ["This patch is free and always will be! Our team keeps it up to date and makes no profit from it.\n\nNew features and improvements by LaMO - www.LaMO.com.br\n\n\
      Always download the latest version from the official site:\nhttps://www.coalizaocm.com.br/\nIf you paid for this patch, you were deceived! Our team does not authorise its sale.",
     "Este patch é gratuito e sempre será! Nossa equipe o atualiza sem fins lucrativos.\n\nNovidades e melhorias por LaMO - www.LaMO.com.br\n\n\
      Baixe sempre a versão mais recente no site oficial:\nhttps://www.coalizaocm.com.br/\nSe você pagou por este patch, foi enganado! Nossa equipe não autoriza sua venda."]];

/// Whether a manager was not told yet, by his number and his name (who comes later in his place has another); he is from now on.
fn to_be_told(told: &mut Json, manager: i32, name: &str) -> bool {
    let who = manager.to_string();
    told.get(&who).str() != Some(name) && told.set(&who, name)
}

/// Before the screens of a turn of the players open: the letter is among the first news of a career.
pub(crate) unsafe fn turn() {
    const TOLD: &str = "free_notice";
    if !option_on!("free_notice") {
        return;
    }
    for manager in (0..16).filter_map(|k| active_human_manager(k)).map(Staff) {
        let mut name = [0u8; 200];
        exe::database_format_staff_name(manager, name.as_mut_ptr() as u32, 200, 1);
        let mut told = opt_club::recall(TOLD, Json::clone);
        if to_be_told(&mut told, read_i32(manager.addr()), &central_names::text(name.as_ptr() as u32)) {
            opt_club::keep(TOLD, told);
            let [title, text] = IT_IS_FREE.map(|said| opt_club::tr(said[0], said[1]));
            opt_club_tasks::write_to(manager, title, text, &[]);
        }
    }
}

// Option `brazil_matching_nicknames`: a Brazilian the game makes up gets a nickname of the database that goes with his name.

/// The words of a name, without the small ones (da, dos).
fn words(name: &str) -> impl Iterator<Item = &str> {
    name.split(' ').filter(|word| word.chars().any(char::is_uppercase))
}

/// Whether a nickname is made of words of a name, in their order, and the name is long enough to need one: three words or more.
/// (In the original's database 98 in 100 of those names have one.)
fn goes_with(nickname: &str, name: &str) -> bool {
    let mut left = words(name);
    words(name).count() > 2 && words(nickname).count() > 0 && words(nickname).all(|word| left.any(|w| w == word))
}

/// The game has just named somebody (a new youngster, a coach, a club's chairman): with the option on, one of the nicknames of
/// Brazil that go with his name takes the place of what he has (none or, with `brazil_common_names`, any of them).
pub(crate) unsafe fn matching_nickname(person: Staff) {
    let (nation, first, second) = (person.nation().addr(), person.first_name() as u32, person.second_name() as u32);
    if !option_on!("brazil_matching_nicknames") || nation == 0 || read_u32(nation) != read_u32(KEY_NATION_BRAZIL) || first == 0 || second == 0 {
        return;
    }
    let name = format!("{} {}", central_names::text(first), central_names::text(second));
    let brazilian = (0..read_i32(G_COMMON_NAME_COUNT).max(0) as u32).map(|k| read_usize(G_COMMON_NAME_TABLE) + k * 60).filter(|at| read_u32(at + 0x37) == read_u32(KEY_NATION_BRAZIL));
    let good: Vec<u32> = brazilian.filter(|at| goes_with(&central_names::text(*at), &name)).collect();
    if !good.is_empty() {
        let nickname = good[exe::utils_random(good.len() as i32) as u32 as usize];
        person.set_common_name(nickname);
        fixed!("option brazil_matching_nicknames", "{} is {} (one of {})", name, central_names::text(nickname), good.len());
    }
}

// Option `shared_nicknames`: a nickname one human manager gives is read by all of them. Each goes on being kept by who gave
// it, so with the option off every manager has his own again.

/// The text of a person's nickname with the option on: that of the first human manager, in the order of the save, who gave
/// one (0: nobody did). `None` with the option off.
pub(crate) unsafe fn shared_nickname(managers: u32, person: u32) -> Option<u32> {
    if !option_on!("shared_nicknames") || person == 0 {
        return None;
    }
    let given = |k: u32| {
        let record = human_manager_record_at(managers, k);
        if read_usize(record + human_manager_record::NICKNAMES) == 0 { 0 } else { find_nickname(record, person) }
    };
    Some((0..read_i32(managers + 4).max(0) as u32).map(given).find(|entry| *entry != 0).map_or(0, |entry| entry + 4))
}

/// In the nickname box, with the option on: the nickname goes (`text` 0) or changes for everybody who gave one. False: the
/// manager who asks is the only one it is for.
pub(crate) unsafe fn change_shared_nickname(managers: u32, person: u32, text: u32) -> bool {
    if shared_nickname(managers, person).is_none_or(|given| given == 0) {
        return false;
    }
    let humans = read_i32(G_STAFF_COUNT) - 0x10; // their records are the last of the people
    for manager in (0..read_i32(managers + 4)).map(|k| staff_at((humans + k) as i32).addr()) {
        if text == 0 { remove_nickname(managers, person, manager) } else { set_nickname(managers, person, text, manager) }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_manager_is_told_once() {
        let mut told = Json::Null;
        assert_eq!([("Ana Lima", 9), ("Ana Lima", 9), ("Rui Sá", 8), ("Ana Lima", 9), ("Eva Paz", 9)].map(|(name, who)| to_be_told(&mut told, who, name)), [true, false, true, false, true]);
    }

    #[test]
    fn a_nickname_goes_with_the_name() {
        let of = |nickname| goes_with(nickname, "Carlos Alberto da Silva");
        assert_eq!(["Silva", "Carlos Alberto", "Alberto Silva"].map(of), [true; 3]);
        assert_eq!(["Silvano", "Alberto Carlos", "Paulo Silva", "Bebeto", "da"].map(of), [false; 5]);
        assert!(!goes_with("Silva", "João da Silva"), "two words are a name short enough");
    }
}
