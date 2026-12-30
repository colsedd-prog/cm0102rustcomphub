//! The competitions of the career's files that the database does not have (docs/COMPETITION_FILES.md,
//! `new_competition`): each gets a row in the club competition table, after the nation competitions and before the 127
//! rows of the friendlies. The rows count as nation competitions: the game keeps them in the save and brings them back in
//! the same place, so only a new career makes them. One the database has is shown with the names of its file (`show`).

use super::*;
use cm0102_central::json::Json;
use cm0102_central::lang::Lang;
use cm0102_central::menu;

/// The rows set aside in the database being loaded.
static ROOM: AtomicI32 = AtomicI32::new(0);

/// Whether the database in memory was read for a new career.
static FRESH: AtomicBool = AtomicBool::new(false);

pub(crate) fn fresh() -> bool {
    FRESH.load(Relaxed)
}

/// A character as the game keeps it. The name is also the name of the competition's file in the save: what Windows
/// refuses there and the game does not change itself, and what the game's alphabet does not have, becomes '_'.
fn byte(c: char) -> u8 {
    u8::try_from(c as u32).ok().filter(|b| !b.is_ascii_control() && !b"\\:*?\"<>|".contains(b)).unwrap_or(b'_')
}

/// A name as a row of ours has it: what its files call the competition by.
pub(crate) fn as_written(text: &str) -> String {
    text.chars().take((competition::GENDER_NAME - competition::NAME - 1) as usize).map(|c| byte(c) as char).collect()
}

/// The competitions of the career's files that the original game does not have.
pub(crate) fn new_ids() -> Vec<&'static str> {
    if !central::any() {
        return Vec::new();
    }
    let mut ids: Vec<_> = central::comp_ids().into_iter().filter(|id| central::original(id).is_none()).collect();
    ids.sort(); // the same rows in every career with the same files
    ids
}

/// A database is being loaded: a new career's has room for every one of them, until its names are known.
pub(crate) fn set_aside(from_save: bool) {
    FRESH.store(!from_save, Relaxed);
    ROOM.store(if from_save { 0 } else { new_ids().len() as i32 }, Relaxed);
}

pub(crate) fn room() -> i32 {
    ROOM.load(Relaxed)
}

/// The rows of ours after the first `known`, which are the ones a language file has. (A database of today has among its own
/// nation competitions some that the original game does not have, and its language file has them too.)
pub(crate) unsafe fn made_after(known: i32) -> i32 {
    new_ids().into_iter().filter_map(|id| central::row_of(id)).filter(|row| *row as i32 >= known).count() as i32
}

/// The names of the database are known (`set_fixed_key_ids`): the competitions it does not have take their rows, and the
/// rows left over go. The tables after this one are in place already, so only the count changes.
pub(crate) unsafe fn settle() {
    let room = ROOM.swap(0, Relaxed);
    let count = read_i32(G_CLUB_COMP_COUNT);
    let first = count - LOAD_DB_RESERVE_COMPS - room;
    let mut next = first;
    for id in new_ids() {
        let Some(file) = central::file(id).filter(|_| central::row_of(id).is_none()) else { continue };
        if next == first + room {
            central::announce(format!("central: {}: a competition that is not in the saved game's database", id));
            continue;
        }
        write_row(next as u32, &file);
        central_names::seen(central_names::COMPETITIONS, club_comp_record(next as u32) + competition::NAME, next as u32);
        central::announce(format!("central: {} is a new competition (row {})", id, next));
        next += 1;
    }
    write_i32(G_CLUB_COMP_COUNT, count - (first + room - next));
    write_i32(LOAD_DB_NATION_COMP_COUNT, read_i32(LOAD_DB_NATION_COMP_COUNT) + next - first);

}

/// The continent of each confederation; a competition of the whole world has none.
const CONTINENTS: [(&str, u32); 6] = [("uefa", KEY_CONTINENT_EUROPE), ("conmebol", KEY_CONTINENT_SOUTH_AMERICA), ("concacaf", KEY_CONTINENT_NORTH_AMERICA),
    ("afc", KEY_CONTINENT_ASIA), ("caf", KEY_CONTINENT_AFRICA), ("ofc", KEY_CONTINENT_OCEANIA)];

/// The record of that continent; 0 for none.
pub(crate) unsafe fn continent(confederation: &str) -> u32 {
    CONTINENTS.iter().find(|c| c.0 == confederation).map_or(0, |c| keyed_record(G_CONTINENT_TABLE, c.1, 0xc6))
}

/// The names of a competition's record: the member of the file that gives each, what stands for one the file does not
/// give, its place and its size.
const NAMES: [(&str, &str, u32, u32); 3] = [("name", "name", competition::NAME, competition::GENDER_NAME - competition::NAME),
    ("short_name", "name", competition::SHORT_NAME, competition::SHORT_GENDER_NAME - competition::SHORT_NAME), ("abbreviation", "abbreviation", competition::THREE_LETTER_NAME, 4)];

/// A text as a record keeps it, with its end.
fn kept(text: &str, size: u32) -> Vec<u8> {
    text.chars().take((size - 1) as usize).map(byte).chain([0]).collect()
}

/// The competitions a file gives names to are shown with them, in the language of the game: one the database has too, whose
/// own ones stay in the save (`opt_start::write_name`; without the hub it loads as it always did). So they are given again
/// whenever the database's names are read, the saved game's or another language's.
pub(crate) unsafe fn show() {
    if !central::any() {
        return;
    }
    central_youth::show();
    let lang = central_gate::language();
    for id in central::comp_ids().into_iter().filter(|id| central::edited(id)) {
        let Some(file) = central::file(id).filter(|f| !f.get("new_competition").members().is_empty()) else { continue };
        let Some(row) = central::row_of(id) else { continue };
        let (record, new) = (club_comp_record(row as u32), file.get("new_competition"));
        for (member, or, at, size) in NAMES {
            if let Some(text) = menu::text(new.get(member), lang).or_else(|| menu::text(new.get(or), lang)) {
                opt_start::write_name(record + at, &kept(text, size), 0);
            }
        }
        if let Some(gender) = new.get("gender").str() {
            [competition::GENDER_NAME, competition::SHORT_GENDER_NAME].iter().for_each(|at| opt_start::write_name(record + at, &[(gender == "f") as u8], 0));
        }
        if let Some(reputation) = new.get("reputation").int() {
            write_u16(record + competition::REPUTATION, reputation.clamp(1, 20) as u16);
        }
        central::announce(format!("central: {} is \"{}\" on the screens (row {})", id, central_names::text(record + competition::NAME), row));
    }
}

/// A row by the file: the names (the same in every language: the save has them), the nation and its continent (or, between
/// nations, the one of the confederation), the colours of the nation's first kit and the reputation.
unsafe fn write_row(row: u32, file: &Json) {
    let (record, identity, new) = (club_comp_record(row), file.get("identity"), file.get("new_competition"));
    let name = [new.get("name"), identity.get("db"), file.get("id")].into_iter().find_map(|v| menu::text(v, Lang::En)).unwrap_or_default();
    for (member, or, at, size) in NAMES {
        let text = menu::text(new.get(member), Lang::En).unwrap_or(if or == "name" { name } else { "" });
        kept(text, size).into_iter().enumerate().for_each(|(k, b)| write_u8(record + at + (k as u32), b));
    }
    write_u16(record + competition::REPUTATION, new.get("reputation").int().unwrap_or(5).clamp(1, 20) as u16);
    if let Some(row) = identity.get("nation").str().and_then(central::nation_row) {
        let nation = read_usize(G_NATION_TABLE) + row as u32 * nation::SIZE;
        write_usize(record + competition::NATION, nation);
        for (at, of_nation) in [(competition::CONTINENT, nation::CONTINENT), (competition::FOREGROUND_COLOUR, nation::FOREGROUND_COLOUR1), (competition::BACKGROUND_COLOUR, nation::BACKGROUND_COLOUR1)] {
            write_usize(record + at, read_usize(nation + of_nation));
        }
    } else if let Some(of @ 1..) = identity.get("confederation").str().map(|c| continent(c)) {
        write_usize(record + competition::CONTINENT, of);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_also_a_file_name() {
        assert_eq!(as_written("Primera División A/B"), "Primera División A/B"); // the game changes '/' and '.' itself
        assert_eq!(as_written("Quem? \"Copa\": Łódź\t"), "Quem_ _Copa__ _ód__");
        assert_eq!(as_written(&"x".repeat(80)).len(), 50);
    }
}
