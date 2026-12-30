//! The names the hub's files cite (docs/COMPETITION_FILES.md §2), found as the exe finds its fixed keys: by
//! the English name of each row, from eng.lng when the database is in another language, before any option renames it. A row
//! also has the other name the world's file gives it (`names`), and with it the fixed key the database left without a row.

use super::*;
use cm0102_central::database::{other_names, spellings, MANY_MISSING};
use cm0102_central::json::Json;
use cm0102_central::lang::pick;
use std::collections::BTreeMap;
use std::sync::Mutex;

pub(crate) const CLUBS: u32 = 0;
pub(crate) const COMPETITIONS: u32 = 1;
pub(crate) const NATIONS: u32 = 2;
pub(crate) const AWARDS: u32 = 3;
/// The kinds of the four tables, as the base calls them.
const KINDS: [&str; 4] = ["clubs", "competitions", "nations", "awards"];

/// The English name of each row of the four tables, in lower case; a club's by its place in club.dat, which stays when
/// the game leaves clubs out of a new career.
static NAMES: Mutex<[Vec<String>; 4]> = Mutex::new([Vec::new(), Vec::new(), Vec::new(), Vec::new()]);
/// The other names of the world's file, in lower case, each with the places of `NAMES` that answer to it.
static GIVEN: Mutex<[Vec<(String, Vec<u32>)>; 4]> = Mutex::new([Vec::new(), Vec::new(), Vec::new(), Vec::new()]);
static GENERATION: AtomicU32 = AtomicU32::new(0);

/// Changes with the database and with each of its names.
pub(crate) fn generation() -> u32 {
    GENERATION.load(Relaxed)
}

/// A new database: its names come one by one (`seen`).
pub(crate) fn clear() {
    *NAMES.lock().unwrap_or_else(|e| e.into_inner()) = Default::default();
    *GIVEN.lock().unwrap_or_else(|e| e.into_inner()) = Default::default();
    GENERATION.fetch_add(1, Relaxed);
}

/// A text of the game.
pub(crate) unsafe fn text(at: u32) -> String {
    cm0102_central::database::text(core::ffi::CStr::from_ptr(at as *const core::ffi::c_char).to_bytes())
}

/// The place in club.dat of the club of a row (`club_row`).
pub(crate) unsafe fn club_place(row: u32) -> u32 {
    let places = read_usize(G_CLUB_ENGLISH_NAME_INDEX_TABLE);
    if places == 0 { row } else { read_u32(places + 4 * row as u32) }
}

/// A row and its English name, as the game looks for its fixed keys.
pub(crate) unsafe fn seen(table: u32, name: u32, row: u32) {
    let text = text(name);
    let at = if table == CLUBS { club_place(row) } else { row } as u32;
    let names = &mut NAMES.lock().unwrap_or_else(|e| e.into_inner())[table as usize];
    if names.len() <= (at as usize) {
        names.resize((at + 1) as usize, String::new());
    }
    names[at as usize] = text.to_lowercase();
    GENERATION.fetch_add(1, Relaxed);
}

/// The English name of a row, in lower case (a club's by its place in club.dat): the text a screen shows may be of another language.
pub(crate) fn english(table: u32, at: u32) -> String {
    NAMES.lock().unwrap_or_else(|e| e.into_inner())[table as usize].get(at as usize).cloned().unwrap_or_default()
}

/// The row of the club of a place in club.dat; `None` when this career left it out.
pub(crate) unsafe fn club_row(place: u32) -> Option<u32> {
    let (places, count) = (read_usize(G_CLUB_ENGLISH_NAME_INDEX_TABLE), read_i32(G_CLUB_COUNT).max(0) as u32);
    if places == 0 { Some(place).filter(|k| *k < count) } else { (0..count).find(|k| read_u32(places + 4 * *k as u32) == place) }
}

/// The rows with one of the names: the first name that is a row's own, and only without one the first the world's file gives, which may be a
/// guess by the place of the row (`fit`).
pub(crate) fn rows(table: u32, names: &[&str]) -> Vec<u32> {
    let all = &NAMES.lock().unwrap_or_else(|e| e.into_inner())[table as usize];
    let given = &GIVEN.lock().unwrap_or_else(|e| e.into_inner())[table as usize];
    let names: Vec<String> = names.iter().map(|n| n.to_lowercase()).filter(|n| !n.is_empty()).collect();
    let own = |n: &String| Some(all.iter().enumerate().filter(|(_, x)| *x == n).map(|(k, _)| k as u32).collect::<Vec<u32>>()).filter(|found| !found.is_empty());
    let guess = |n: &String| given.iter().find(|(wanted, _)| wanted == n).map(|(_, places)| places.clone());
    names.iter().find_map(own).or_else(|| names.iter().find_map(guess)).unwrap_or_default()
}

/// The fixed keys of a table, each with a text it is found by; 0 for one written with the key before it.
fn all_keys(table: u32) -> impl Iterator<Item = (u32, u32)> {
    [CLUB_KEYS, CLUB_COMPETITION_KEYS, NATION_KEYS, PERSON_COMPETITION_KEYS][table as usize].iter().flat_map(|chain| chain.iter()).map(|k| (k.0 as u32, k.1 as u32))
}

fn keys(table: u32) -> impl Iterator<Item = (u32, u32)> {
    all_keys(table).filter(|k| k.0 != 0)
}

/// Whether the row of a table is the one of a fixed key, which the game's own code looks for.
pub(crate) fn is_key(table: u32, row: u32) -> bool {
    keys(table).any(|k| unsafe { read_u32(k.1) } == row)
}

/// Whether a key is of the four tables, which `told_missing` tells of; a continent or a colour is not.
pub(crate) fn tells_of(key: u32) -> bool {
    (0..4).flat_map(all_keys).any(|k| k.1 == key as u32)
}

/// Whether the career's world file gives the rows other names (`names`): the names it has none for keep the key −1, whose
/// row, before the first, is an empty one then, with no competition object.
pub(crate) fn renamed() -> bool {
    central::any() && central::file(central_store::WORLD).is_some_and(|w| !w.get("names").members().is_empty())
}

/// The other names of the world's file, once the database's are known: the row answers to both, and it takes the fixed key of
/// the game's name when no row has it.
pub(crate) unsafe fn give() {
    let Some(world) = central::file(central_store::WORLD).filter(|_| renamed()) else { return };
    for (table, kind) in KINDS.into_iter().enumerate() {
        let mut given = Vec::new();
        for (wanted, own) in other_names(&world, kind, &|n| !rows(table as u32, &[n]).is_empty()) {
            let places = rows(table as u32, &[own]);
            let row = places.first().and_then(|place| if table == (CLUBS as usize) { club_row(*place) } else { Some(*place) });
            // the game's alphabet: a name with another letter is none of its keys
            let name: Vec<u8> = wanted.chars().map(|c| u8::try_from(c as u32).unwrap_or(b'?')).filter(|b| *b != 0).chain([0]).collect();
            let name = name.as_ptr() as u32;
            if let Some(row) = row.filter(|_| keys(table as u32).any(|(text, key)| read_u32(key) == u32::MAX && exe::crt_stricmp(name, text) == 0)) {
                // (the first part of a division has a name that is one of the division's key too, which stays with the row the clubs are in)
                let of_clubs = |row: u32| row != u32::MAX && (0..read_i32(G_CLUB_COUNT).max(0) as i32).any(|k| club_at(k).division().addr() == club_comp_record(row as u32));
                let held: Vec<(u32, u32)> = keys(table as u32).filter(|(text, key)| table == (COMPETITIONS as usize) && exe::crt_stricmp(name, *text) == 0 && of_clubs(read_u32(*key))).map(|(_, key)| (key, read_u32(key))).collect();
                match table as u32 {
                    CLUBS => match_club_key_id(name, row),
                    COMPETITIONS => match_club_comp_key_id(name, row),
                    NATIONS => match_nation_key_id(name, row),
                    _ => match_staff_comp_key_id(name, row),
                };
                held.iter().for_each(|(key, row)| write_u32(*key, *row));
            }
            given.push((wanted.to_lowercase(), places));
        }
        GIVEN.lock().unwrap_or_else(|e| e.into_inner())[table] = given;
    }
    if opt_legends::alone() {
        opt_legends::keep_for_the_missing(keys(COMPETITIONS).map(|k| k.1));
    }
    GENERATION.fetch_add(1, Relaxed);
}

/// The names the game looks for and no row has, told once: in the log alone when the world's file gives the others their
/// names, as it does in a new career (`central_gate::fit`); in one box when the database lacks many of them and nothing
/// does. `false`: each one is for its own box.
/// `an_options`: whether the key's name is one an option pack writes, which is looked for again by the game's own.
pub(crate) unsafe fn told_missing(an_options: impl Fn(u32) -> bool) -> bool {
    let mut lacks: Vec<(u32, u32)> = (0..4).flat_map(keys).filter(|(_, key)| read_u32(*key) == u32::MAX && !an_options(*key as u32)).collect();
    lacks.dedup_by_key(|k| k.1); // the names of one key come together
    let given = renamed();
    if !given && lacks.len() <= MANY_MISSING {
        return false;
    }
    if !lacks.is_empty() {
        linha(&format!("central: {} names the game looks for are not in this database: {}", lacks.len(), lacks.iter().map(|k| text(k.0)).collect::<Vec<_>>().join(", ")));
    }
    if !given {
        let lang = central_gate::language();
        let say = |text: String| text.chars().map(|c| c as u32 as u8).chain([0]).collect::<Vec<u8>>(); // Latin-1
        let title = say(pick(lang, "This database", "Esta base").to_string());
        let body = say(format!("{} {}", lacks.len(), pick(lang,
            "of the competitions, awards, countries and clubs the game knows are not in this database, or have other names in it, and with a pack of the options on the game does not look for them by itself. Without them it may stop.",
            "das competições, prêmios, países e clubes que o jogo conhece não estão nesta base, ou têm outros nomes nela, e com um pacote das opções ligado o jogo não os procura sozinho. Sem eles ele pode parar.")));
        exe::gui_show_message_box(title.as_ptr() as u32, body.as_ptr() as u32, 0);
        write_u32(G_MOUSE_LEFT_BUTTON_DOWN, 0);
    }
    true
}

/// The row of a competition or a nation with one of the names, or with another one the game takes for the same key.
pub(crate) fn row(table: u32, names: &[&str]) -> Option<u32> {
    let others = || names.iter().flat_map(|name| spellings(KINDS[table as usize], name)).collect::<Vec<_>>();
    rows(table, names).first().copied().or_else(|| rows(table, &others()).first().copied())
}

/// The names of a reference: the text itself, or its `name` (`db`) and then its `aliases` (`db_aliases`).
pub(crate) fn names_of(reference: &Json) -> Vec<&str> {
    let one = reference.str().or(reference.get("name").str()).or(reference.get("db").str());
    one.into_iter().chain(["aliases", "db_aliases"].iter().flat_map(|m| reference.get(m).arr()).filter_map(Json::str)).collect()
}

/// The row of a club of the file: the one of its `id` (its place in club.dat) when the club there has the name
/// (`alike`: another database may write "Burnley FC" for "Burnley"); else by
/// the name, the one of `nation` when several have it. An `id` that is another club's comes from another database: there
/// a namesake of another country is not the club, unless it is a guest. A club of no country is a closed one.
pub(crate) fn club(reference: &Json, nation: Option<u32>) -> Option<u32> {
    let names = names_of(reference);
    let named = rows(CLUBS, &names);
    let alike = |id: &u32| NAMES.lock().unwrap_or_else(|e| e.into_inner())[CLUBS as usize].get(*id as u32 as usize).is_some_and(|own| names.iter().any(|n| cm0102_central::database::alike(n, own)));
    let id = reference.get("id").int().and_then(|id| u32::try_from(id).ok()).filter(|id| names.is_empty() || named.contains(id) || alike(id));
    let open = |k: &u32| unsafe { !club_at(*k as i32).nation().is_null() };
    if let Some(row) = id.and_then(|id| unsafe { club_row(id) }) {
        return Some(row).filter(open);
    }
    let places = |named: Vec<u32>| named.into_iter().filter_map(|place| unsafe { club_row(place) }).filter(open).collect::<Vec<u32>>();
    // (every name in the country before a namesake of another one: "Alianza FC" of El Salvador is not the one of Colombia, by its old name there)
    let at_home = |k: &u32| unsafe { Some(read_u32(club_at(*k as i32).nation().addr())) == nation };
    let anywhere = nation.is_none() || reference.get("id").is_null() || reference.get("guest").bool() == Some(true);
    names.iter().filter(|_| nation.is_some()).find_map(|n| places(rows(CLUBS, &[n])).into_iter().find(at_home)).or_else(|| places(named).first().filter(|_| anywhere).copied())
        .or_else(|| unsafe { by_short_name(&names, nation) })
}

/// The row of the club with one of the names as its short one, as the hub finds it (`Database::clubs_named`), when no club has it whole:
/// "Jong PSV" is "PSV Eindhoven U21". The one of `nation`; without a nation, the only one there is.
unsafe fn by_short_name(names: &[&str], nation: Option<u32>) -> Option<u32> {
    type Rows = Vec<(Option<u32>, u32)>;
    static SHORT: Mutex<(u64, BTreeMap<String, Rows>)> = Mutex::new((u64::MAX, BTreeMap::new()));
    let count = read_i32(G_CLUB_COUNT).max(0) as u32;
    let now = (generation() as u64) << 32 | count as u64;
    let mut short = SHORT.lock().unwrap_or_else(|e| e.into_inner());
    if short.0 != now {
        let mut all: BTreeMap<String, Rows> = BTreeMap::new();
        for row in 0..count {
            let club = club_at(row as i32);
            if !club.nation().is_null() {
                all.entry(text(club.addr() + club::SHORT_NAME).to_lowercase()).or_default().push((Some(read_u32(club.nation().addr())), row));
            }
        }
        *short = (now, all);
    }
    names.iter().filter(|n| !n.is_empty()).find_map(|n| the_one(short.1.get(&n.to_lowercase())?, nation))
}

/// Of the clubs of a short name, the first of the nation; without a nation, the only one.
fn the_one(clubs: &[(Option<u32>, u32)], nation: Option<u32>) -> Option<u32> {
    match (nation, clubs) {
        (None, [one]) => Some(one.1),
        (None, _) => None,
        _ => clubs.iter().find(|c| c.0 == nation).map(|c| c.1),
    }
}

#[cfg(test)]
mod short_names {
    #[test]
    fn of_the_nation_or_the_only_one() {
        let two = [(Some(1), 10), (Some(2), 20)];
        assert_eq!([super::the_one(&two, Some(2)), super::the_one(&two, Some(3)), super::the_one(&two, None), super::the_one(&two[..1], None)], [Some(20), None, None, Some(10)]);
    }
}
