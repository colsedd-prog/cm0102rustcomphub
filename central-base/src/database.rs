//! The names and IDs of a database, read from the game's `Data` folder (never written): the clubs, the nations, the
//! competitions, the continents and the English names of `eng.lng`, the ones the game's fixed keys are matched against.
//!
//! Records of fixed size, little endian, text in Windows-1252 ended by a zero:
//! - `club.dat`, `nat_club.dat` (581 bytes): ID +0, name +4 (51), short name +0x38 (26), nation +0x53, division +0x57,
//!   last division +0x5b, reserve division +0x60, reputation +0x80;
//! - `nation.dat` (290): ID, name and short name as the clubs', code +0x53 (4), continent +0x71, reputation +0x8e, FIFA's
//!   coefficient +0xa8 and UEFA's of five seasons from +0xe0 on (doubles);
//! - `club_comp.dat`, `nation_comp.dat` (107): ID, name and short name as the clubs', code +0x53 (4), continent +0x59,
//!   nation +0x5d, reputation +0x69;
//! - `staff_comp.dat` (101), the awards: ID and name, continent +0x53, nation +0x57;
//! - `continent.dat` (198): ID, name +4 (26);
//! - `eng.lng` (a database may come without it): 8 counts, then by ID the clubs (0x4f bytes), continents (0xba), nation
//!   competitions (0x53) and nations (0x6d), the stadiums and cities (0x34), the awards (0x4f) and the club competitions
//!   (0x53); in each, name +0 (51) and short name +0x34 (26). A row is the record of its place in the database, so a list
//!   with another number of rows than the database's names other records, and is not read;
//! - `por.lng`, laid out as `eng.lng`: the names a game in Portuguese shows (`shown_comp`, `shown_nation`).
//!
//! A database may give its rows other names than the ones the game and the library look for: the world's file says them
//! (`names`), and `other_names` reads it for the database (`learn`) and for the engine's own tables; a null for one says that
//! the database does not have it (`none`).
use crate::json::Json;
use crate::key_names::KEY_NAMES;
use crate::lang::Lang;
use std::collections::HashMap;
use std::path::Path;
use std::slice::ChunksExact;

/// A sentence with values in it: `say!(lang, "{n} clubs", "{n} clubes", n = 20)`. Both languages take every value.
macro_rules! say {
    ($lang:expr, $en:literal, $pt:literal $(, $k:ident = $v:expr)* $(,)?) => {
        match $lang {
            $crate::lang::Lang::En => format!($en $(, $k = $v)*),
            $crate::lang::Lang::Pt => format!($pt $(, $k = $v)*),
        }
    };
}
pub(crate) use say;

/// `-1` in a reference is "none".
#[derive(Clone, Debug, PartialEq)]
pub struct Club {
    pub id: i32,
    pub name: String,
    pub short: String,
    pub nation: i32,
    pub division: i32,
    pub last_division: i32,
    /// The section of its division; of a Brazilian club, its state league.
    pub reserve_division: i32,
    pub reputation: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Nation {
    pub id: i32,
    pub name: String,
    pub short: String,
    pub code: String,
    pub continent: i32,
    pub reputation: i32,
    /// What puts the countries in order when a career begins: UEFA's coefficient of the last five seasons in Europe, FIFA's
    /// elsewhere.
    pub uefa: f64,
    pub fifa: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Comp {
    pub id: i32,
    pub name: String,
    pub short: String,
    pub code: String,
    pub nation: i32,
    pub continent: i32,
    pub reputation: i32,
    pub national_teams: bool,
}

/// A name as it is compared: without case, and without the spaces a database may leave at its ends.
pub(crate) fn folded(name: &str) -> String {
    name.trim().to_lowercase()
}

/// Whether two names are one club's when they have the same ID: databases write "Burnley" and "Burnley FC", "Al Ain" and
/// "Al-Ain FC".
pub fn alike(a: &str, b: &str) -> bool {
    const KINDS: [&str; 22] = ["fc", "afc", "cfc", "cf", "sc", "ac", "as", "fk", "sk", "bk", "if", "ec", "cd", "ca", "ud", "sv", "club", "clube", "futebol", "football", "de", "do"];
    let own = |name: &str| folded(name).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty() && !KINDS.contains(w)).map(str::to_string).collect::<Vec<_>>();
    let words = own(a);
    !words.is_empty() && words == own(b)
}

/// The other names a world file gives to rows of the database, of one kind ("competitions", "awards", "nations", "clubs"):
/// each name the game or the library looks for, with the one of the database that answers to it, the first that is there.
/// The game's own name holds where the database has it. `has`: whether a row has the name.
pub fn other_names<'a>(world: &'a Json, kind: &str, has: &dyn Fn(&str) -> bool) -> Vec<(&'a str, &'a str)> {
    let first = |given: &'a Json| given.str().into_iter().chain(given.arr().iter().filter_map(Json::str)).find(|n| has(n));
    world.get("names").get(kind).members().iter().filter(|(wanted, _)| !has(wanted)).filter_map(|(wanted, given)| Some((wanted.as_str(), first(given)?))).collect()
}

/// The names the game takes for the same fixed key as this one: "China" is "China PR" in the original's database.
pub fn spellings(kind: &str, name: &str) -> Vec<&'static str> {
    let (name, keys) = (folded(name), KEY_NAMES.iter().filter(|k| k.0 == kind).flat_map(|k| k.1.iter()));
    keys.filter(|k| k.contains('|') && k.split('|').any(|n| folded(n) == name)).flat_map(|k| k.split('|')).collect()
}

/// The names of one kind a world file says no row of the database answers to, whatever its place says (`fit`).
pub fn none<'a>(world: &'a Json, kind: &str) -> impl Iterator<Item = &'a str> {
    world.get("names").get(kind).members().iter().filter(|m| m.1.is_null()).map(|m| m.0.as_str())
}

/// A database that lacks more than this many of the names the game looks for gave its rows other ones, and asks for a world
/// file with them (the original's lacks four).
pub const MANY_MISSING: usize = 20;

/// The ranks of a name, in the order it is tried: the database's own, the English one, the one the world's file gives,
/// the short ones.
const OWN: usize = 0;
const ENGLISH: usize = 1;
const GIVEN: usize = 2;
const SHORT: usize = 3;

/// Rows by name (`folded`), by rank.
#[derive(Clone, Default)]
struct Names([HashMap<String, Vec<usize>>; 4]);

impl Names {
    fn add(&mut self, rank: usize, name: &str, row: usize) {
        let name = folded(name);
        if !name.is_empty() {
            let rows = self.0[rank].entry(name).or_default();
            if rows.last() != Some(&row) {
                rows.push(row);
            }
        }
    }

    fn find(&self, name: &str) -> &[usize] {
        let name = folded(name);
        self.0.iter().find_map(|m| m.get(&name)).map_or(&[], |rows| rows)
    }

    /// The row of the first of some names: one the database has before one of the world's file, which may be a guess (`fit`).
    fn first<'a>(&self, names: impl IntoIterator<Item = &'a str>) -> Option<usize> {
        let names: Vec<&str> = names.into_iter().collect();
        names.iter().filter(|n| self.known(n)).chain(&names).find_map(|n| self.find(n).first()).copied()
    }

    /// Whether a row has it as its name, its own or the English one, as the game looks for it.
    fn known(&self, name: &str) -> bool {
        let name = folded(name);
        self.0[..GIVEN].iter().any(|m| m.contains_key(&name))
    }

    /// Whether the row carries the name, in any rank.
    fn has(&self, name: &str, row: usize) -> bool {
        let name = folded(name);
        self.0.iter().any(|m| m.get(&name).is_some_and(|rows| rows.contains(&row)))
    }
}

#[derive(Clone)]
pub struct Database {
    pub clubs: Vec<Club>,
    pub nations: Vec<Nation>,
    pub comps: Vec<Comp>,
    pub awards: Vec<Comp>,
    pub continents: Vec<(i32, String)>,
    club_names: Names,
    nation_names: Names,
    comp_names: Names,
    award_names: Names,
    /// What a game in Portuguese shows for the competitions and for the nations, by ID; empty without its file.
    portuguese: [HashMap<i32, String>; 2],
}

/// The club a reference stands for.
pub struct Found<'a> {
    pub club: &'a Club,
    /// The reference's ID is this club's and one of the names agrees with one of its own.
    pub by_id: bool,
    /// How many clubs carry the name that found it (the first is taken).
    pub same_name: usize,
}

/// Windows-1252 bytes 0x80 to 0x9f; the other ones are their own code point.
const CP1252: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—',
    '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
];

/// A text of the game, up to its zero.
pub fn text(b: &[u8]) -> String {
    b.iter().take_while(|&&c| c != 0).map(|&c| if (0x80..0xa0).contains(&c) { CP1252[c as usize - 0x80] } else { c as char }).collect()
}

/// A text as the game keeps it, with its zero; '?' in the place of what its alphabet does not have.
pub fn bytes(text: &str) -> Vec<u8> {
    let own = |c: char| u8::try_from(c as u32).ok().filter(|b| *b != 0 && !(0x80..0xa0).contains(b));
    let byte = |c: char| CP1252.iter().position(|x| *x == c).map(|k| 0x80 + k as u8).or(own(c)).unwrap_or(b'?');
    text.chars().map(byte).chain([0]).collect()
}

fn i32_at(r: &[u8], at: usize) -> i32 {
    i32::from_le_bytes([r[at], r[at + 1], r[at + 2], r[at + 3]])
}

fn f64_at(r: &[u8], at: usize) -> f64 {
    let n = f64::from_le_bytes(core::array::from_fn(|k| r[at + k]));
    if n.is_finite() { n } else { 0.0 }
}

fn u16_at(r: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([r[at], r[at + 1]])
}

/// The records of a file; an absent, empty or cut file is an error a person can act on.
fn records(data: &Path, name: &str, size: usize, lang: Lang) -> Result<Vec<Vec<u8>>, String> {
    let path = data.join(name);
    let shown = path.display();
    let bytes = std::fs::read(&path).map_err(|e| {
        say!(lang, "{shown} does not open ({e}): the database is read from the game's Data folder",
            "{shown} não abre ({e}): a base é lida da pasta Data do jogo", shown = shown, e = e)
    })?;
    if bytes.is_empty() || bytes.len() % size != 0 {
        return Err(say!(lang, "{shown} has {n} bytes, not a whole number of records of {size}: it is cut, or not the file of a CM 01/02 database",
            "{shown} tem {n} bytes, que não é um número inteiro de registros de {size}: está cortado, ou não é o arquivo de uma base do CM 01/02",
            shown = shown, n = bytes.len(), size = size));
    }
    Ok(bytes.chunks_exact(size).map(|r| r.to_vec()).collect())
}

impl Database {
    pub fn open(data: &Path) -> Result<Database, String> {
        Database::open_in(data, Lang::En)
    }

    /// `open`, with the error in the asked language.
    pub fn open_in(data: &Path, lang: Lang) -> Result<Database, String> {
        let names = |r: &[u8]| (i32_at(r, 0), text(&r[4..55]), text(&r[0x38..0x52]));
        let mut clubs = Vec::new();
        for file in ["club.dat", "nat_club.dat"] {
            clubs.extend(records(data, file, 581, lang)?.iter().map(|r| {
                let (id, name, short) = names(r);
                Club { id, name, short, nation: i32_at(r, 0x53), division: i32_at(r, 0x57), last_division: i32_at(r, 0x5b), reserve_division: i32_at(r, 0x60), reputation: u16_at(r, 0x80) as i32 }
            }));
        }
        let nations: Vec<Nation> = records(data, "nation.dat", 290, lang)?.iter().map(|r| {
            let (id, name, short) = names(r);
            Nation { id, name, short, code: text(&r[0x53..0x57]), continent: i32_at(r, 0x71), reputation: u16_at(r, 0x8e) as i16 as i32, uefa: (0..5).map(|k| f64_at(r, 0xe0 + 8 * k)).sum(), fifa: f64_at(r, 0xa8) }
        }).collect();
        let mut comps = Vec::new();
        for (file, national_teams) in [("club_comp.dat", false), ("nation_comp.dat", true)] {
            comps.extend(records(data, file, 107, lang)?.iter().map(|r| {
                let (id, name, short) = names(r);
                Comp { id, name, short, code: text(&r[0x53..0x57]), nation: i32_at(r, 0x5d), continent: i32_at(r, 0x59), reputation: u16_at(r, 0x69) as i16 as i32, national_teams }
            }));
        }
        let continents = records(data, "continent.dat", 198, lang)?.iter().map(|r| (i32_at(r, 0), text(&r[4..30]))).collect();
        // a folder without them does for all but their names
        let awards = if data.join("staff_comp.dat").exists() { records(data, "staff_comp.dat", 101, lang)? } else { Vec::new() };
        let awards = awards.iter().map(|r| {
            let (id, name, short) = names(r);
            Comp { id, name, short, code: String::new(), nation: i32_at(r, 0x57), continent: i32_at(r, 0x53), reputation: 0, national_teams: false }
        }).collect();
        let mut db = Database { clubs, nations, comps, awards, continents, club_names: Names::default(), nation_names: Names::default(), comp_names: Names::default(), award_names: Names::default(), portuguese: Default::default() };
        for (i, c) in db.clubs.iter().enumerate() {
            db.club_names.add(OWN, &c.name, i);
            db.club_names.add(SHORT, &c.short, i);
        }
        for (i, n) in db.nations.iter().enumerate() {
            db.nation_names.add(OWN, &n.name, i);
            db.nation_names.add(SHORT, &n.short, i);
        }
        for (i, c) in db.comps.iter().enumerate() {
            db.comp_names.add(OWN, &c.name, i);
            db.comp_names.add(SHORT, &c.short, i);
        }
        for (i, a) in db.awards.iter().enumerate() {
            db.award_names.add(OWN, &a.name, i);
        }
        if data.join("eng.lng").exists() {
            db.english_names(&data.join("eng.lng"), lang)?;
        }
        // only to be shown: a file that is not this database's changes nothing, as in the game
        if let Some(names) = std::fs::read(data.join("por.lng")).ok().and_then(|bytes| db.shown_names(&bytes)) {
            db.portuguese = names;
        }
        Ok(db)
    }

    /// The first competition of national teams among the rows of the competitions.
    fn first_of_nations(&self) -> usize {
        self.comps.iter().filter(|c| !c.national_teams).count()
    }

    /// The English names of `eng.lng`.
    fn english_names(&mut self, path: &Path, lang: Lang) -> Result<(), String> {
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {}", path.display(), e))?;
        let [clubs, _, of_nations, nations, _, _, awards, comps] = name_tables(&bytes)
            .ok_or_else(|| say!(lang, "{p} is cut: it has fewer names than it announces", "{p} está cortado: tem menos nomes do que anuncia", p = path.display()))?;
        let first = self.first_of_nations();
        // the names of a table are for the rows in its place when they are as many
        let add = |names: &mut Names, rows: std::ops::Range<usize>, table: ChunksExact<u8>| for (row, r) in rows.clone().zip(table.clone()).filter(|_| rows.len() == table.len()) {
            names.add(ENGLISH, &text(&r[..51]), row);
            names.add(SHORT, &text(&r[0x34..0x4e]), row); // the game looks for none by it
        };
        add(&mut self.club_names, 0..self.clubs.len(), clubs);
        add(&mut self.comp_names, first..self.comps.len(), of_nations);
        add(&mut self.nation_names, 0..self.nations.len(), nations);
        add(&mut self.award_names, 0..self.awards.len(), awards);
        add(&mut self.comp_names, 0..first, comps);
        Ok(())
    }

    /// The names a game shows with a language's file, by ID: the short one of each competition and the name of each nation. A name
    /// the file does not have stays the database's, and a short one follows the whole.
    fn shown_names(&self, bytes: &[u8]) -> Option<[HashMap<i32, String>; 2]> {
        let [_, _, of_nations, nations, _, _, _, comps] = name_tables(bytes)?;
        let (own, others) = self.comps.split_at(self.first_of_nations());
        let name = |r: &[u8], own: &str| Some(text(&r[..51])).filter(|n| !n.is_empty()).unwrap_or(own.to_string());
        let short = |r: &[u8], own: &str| Some(text(&r[0x34..0x4e])).filter(|n| !n.is_empty()).unwrap_or_else(|| short_of(&name(r, own)));
        if (own.len(), others.len(), self.nations.len()) != (comps.len(), of_nations.len(), nations.len()) {
            return None;
        }
        let of_comps = own.iter().zip(comps).chain(others.iter().zip(of_nations)).map(|(c, r)| (c.id, short(r, &c.name))).collect();
        Some([of_comps, self.nations.iter().zip(nations).map(|(n, r)| (n.id, name(r, &n.name))).collect()])
    }

    /// The name the game's menus have for a competition, in the language of the game: its short one.
    pub fn shown_comp<'a>(&'a self, comp: &'a Comp, lang: Lang) -> &'a str {
        let own = if comp.short.is_empty() { &comp.name } else { &comp.short };
        self.portuguese[0].get(&comp.id).filter(|_| lang == Lang::Pt).unwrap_or(own)
    }

    /// The name the game has for a nation, in the language of the game.
    pub fn shown_nation<'a>(&'a self, nation: &'a Nation, lang: Lang) -> &'a str {
        self.portuguese[1].get(&nation.id).filter(|_| lang == Lang::Pt).unwrap_or(&nation.name)
    }

    fn names(&self, kind: &str) -> Option<&Names> {
        match kind {
            "competitions" => Some(&self.comp_names),
            "awards" => Some(&self.award_names).filter(|n| !n.0[OWN].is_empty()),
            "nations" => Some(&self.nation_names),
            "clubs" => Some(&self.club_names),
            _ => None,
        }
    }

    /// Whether a row of the kind has the name; `None` for a kind the database does not have.
    pub fn has(&self, kind: &str, name: &str) -> Option<bool> {
        self.names(kind).map(|n| n.known(name))
    }

    /// The rows answer to the other names the world's file gives them too, from here on: the one among `files`; the ones of
    /// another file go.
    pub fn learn<'a>(&mut self, files: impl IntoIterator<Item = &'a Json>) {
        let world = files.into_iter().find(|f| f.get("kind").str() == Some("world")).unwrap_or(&Json::Null);
        for (kind, names) in [("competitions", &mut self.comp_names), ("awards", &mut self.award_names), ("nations", &mut self.nation_names), ("clubs", &mut self.club_names)] {
            // from the last: of a name written twice, in capitals too, the first holds
            let given = other_names(world, kind, &|n| names.known(n)).into_iter().rev().map(|(wanted, own)| (folded(wanted), names.find(own).to_vec())).collect();
            names.0[GIVEN] = given;
        }
    }

    /// Whether most of the competitions the game has code for are not here by their names: that code played no career on this database.
    pub fn is_of_another_game(&self) -> bool {
        let of = |all: &[(&str, usize)]| all.iter().filter(|(kind, _)| *kind == "competitions").map(|(_, n)| n).sum::<usize>();
        let missing: Vec<(&str, usize)> = self.missing().iter().map(|(kind, names)| (*kind, names.len())).collect();
        2 * of(&missing) > of(&KEY_NAMES.iter().map(|(kind, keys)| (*kind, keys.len())).collect::<Vec<_>>())
    }

    /// The names the game looks for that no row answers to, by kind: one for each of its keys.
    pub fn missing(&self) -> Vec<(&'static str, Vec<&'static str>)> {
        KEY_NAMES.iter().filter_map(|(kind, keys)| {
            let names = self.names(kind)?;
            let answers = |name: &str| names.known(name) || names.0[GIVEN].contains_key(&folded(name));
            let missing: Vec<_> = keys.iter().filter(|k| !k.split('|').any(answers)).filter_map(|k| k.split('|').next()).collect();
            (!missing.is_empty()).then_some((*kind, missing))
        }).collect()
    }

    /// The competition of the first of the names the database has.
    pub fn comp<'a>(&self, names: impl IntoIterator<Item = &'a str>) -> Option<&Comp> {
        self.comp_names.first(names).map(|i| &self.comps[i])
    }

    /// The award of the first of the names the database has.
    pub fn award<'a>(&self, names: impl IntoIterator<Item = &'a str>) -> Option<&str> {
        self.award_names.first(names).and_then(|i| self.awards.get(i)).map(|a| a.name.as_str())
    }

    pub fn nation(&self, name: &str) -> Option<&Nation> {
        let find = |name: &str| self.nation_names.find(name).first().map(|&i| &self.nations[i]);
        find(name).or_else(|| spellings("nations", name).into_iter().find_map(find))
    }

    /// Every club of a name: by the database's own name, else by the English one, else by the short one.
    pub fn clubs_named(&self, name: &str) -> Vec<&Club> {
        self.club_names.find(name).iter().map(|&i| &self.clubs[i]).collect()
    }

    pub fn club(&self, id: i32) -> Option<&Club> {
        self.club_row(id).map(|row| &self.clubs[row])
    }

    /// The ID is the club's position; a database that breaks that is searched.
    fn club_row(&self, id: i32) -> Option<usize> {
        let row = id as usize;
        if self.clubs.get(row).is_some_and(|c| c.id == id) { Some(row) } else { self.clubs.iter().position(|c| c.id == id) }
    }

    /// The continent of a nation, -1 for none.
    pub fn continent_of(&self, nation: i32) -> i32 {
        self.nations.get(nation as usize).filter(|n| n.id == nation).or_else(|| self.nations.iter().find(|n| n.id == nation)).map_or(-1, |n| n.continent)
    }

    /// The club of a reference (FORMATO section 2): the ID holds when that club has one of the names; otherwise the
    /// first of the names that is a club here, and of several clubs with it one of `nation`, then of `continent`.
    pub fn find_club(&self, id: Option<i64>, names: &[&str], nation: Option<i32>, continent: Option<i32>) -> Option<Found<'_>> {
        if let Some(row) = id.and_then(|i| i32::try_from(i).ok()).and_then(|i| self.club_row(i)) {
            if names.iter().any(|n| self.club_names.has(n, row) || alike(n, &self.clubs[row].name)) {
                return Some(Found { club: &self.clubs[row], by_id: true, same_name: 1 });
            }
        }
        let mut hits = names.iter().map(|n| self.clubs_named(n)).find(|h| !h.is_empty())?;
        let mut keep = |of: &dyn Fn(&Club) -> bool| {
            if hits.iter().any(|c| of(c)) {
                hits.retain(|c| of(c));
            }
        };
        if let Some(n) = nation {
            keep(&|c| c.nation == n);
        }
        if let Some(k) = continent {
            keep(&|c| self.continent_of(c.nation) == k);
        }
        Some(Found { club: hits[0], by_id: false, same_name: hits.len() })
    }
}

/// A name as the game keeps a short one: 25 letters at most.
pub fn short_of(name: &str) -> String {
    name.chars().take(25).collect()
}

/// The names of a language's file over the ones of a table of a database (`file`: "club.dat" and the others with names), as the game looks for its
/// keys in a saved game whose names are in another language. `row`: which of the file's rows each of the table has (a career leaves clubs out).
pub fn put_names(file: &str, table: &mut [u8], names: &[u8], row: impl Fn(usize) -> usize) {
    let Some([clubs, _, of_nations, nations, _, _, awards, comps]) = name_tables(names) else { return };
    let (size, rows) = match file {
        "club.dat" => (581, clubs),
        "nation.dat" => (290, nations),
        "club_comp.dat" => (107, comps),
        "nation_comp.dat" => (107, of_nations),
        "staff_comp.dat" => (101, awards),
        _ => return,
    };
    for (k, record) in table.chunks_exact_mut(size).enumerate() {
        if let Some(name) = rows.clone().nth(row(k)) {
            record[4..4 + 51].copy_from_slice(&name[..51]);
            record[0x38..0x38 + 26].copy_from_slice(&name[0x34..0x34 + 26]);
        }
    }
}

/// The rows of each table of a language's file (`eng.lng`), in its order: the clubs, the continents, the competitions of
/// national teams, the nations, the stadiums, the cities, the awards and the competitions of clubs; `None` when the file ends
/// before.
fn name_tables(bytes: &[u8]) -> Option<[ChunksExact<'_, u8>; 8]> {
    let mut at = 0x20;
    // which of the counts at the start is the table's, and the size of its rows
    let tables = [(0, 0x4f), (1, 0xba), (2, 0x53), (3, 0x6d), (6, 0x34), (4, 0x34), (7, 0x4f), (5, 0x53)].map(|(which, size)| {
        let count = u32::from_le_bytes(bytes.get(which * 4..which * 4 + 4)?.try_into().ok()?) as usize;
        let from = at;
        at = count.checked_mul(size)?.checked_add(from)?;
        Some(bytes.get(from..at)?.chunks_exact(size))
    });
    tables.into_iter().collect::<Option<Vec<_>>>()?.try_into().ok()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn put(r: &mut [u8], at: usize, text: &[u8]) {
        r[at..at + text.len()].copy_from_slice(text);
    }

    /// A record: its ID, its name, its short name and the numbers at their places.
    pub(crate) fn record(size: usize, id: i32, name: &[u8], short: &[u8], numbers: &[(usize, i32)]) -> Vec<u8> {
        let mut r = vec![0u8; size];
        put(&mut r, 0, &id.to_le_bytes());
        put(&mut r, 4, name);
        put(&mut r, 0x38, short);
        for (at, v) in numbers {
            put(&mut r, *at, &v.to_le_bytes()[..4.min(size - at)]); // a competition's reputation is its last 2 bytes
        }
        r
    }

    /// The Data folder of a small database, removed when dropped.
    pub(crate) struct Folder(pub(crate) std::path::PathBuf);

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Two nations of two continents, six clubs (two of one name), a competition of each kind; `clubs` renames them.
    pub(crate) fn folder(tag: &str, clubs: [&[u8]; 6]) -> Folder {
        let dir = std::env::temp_dir().join(format!("hub_{}_{}", tag, std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let write = |name: &str, records: Vec<Vec<u8>>| std::fs::write(dir.join(name), records.concat()).unwrap();
        write("club.dat", clubs.iter().enumerate().map(|(i, name)| {
            let short = &name[..name.len().min(8)];
            record(581, i as i32, name, short, &[(0x53, if i < 4 { 0 } else { 1 }), (0x57, 0), (0x5b, -1), (0x80, 5000 + i as i32)])
        }).collect());
        write("nat_club.dat", vec![record(581, 6, b"Brazil", b"Brazil", &[(0x53, 0)])]);
        write("nation.dat", vec![record(290, 0, b"Brazil", b"Brazil", &[(0x71, 0)]), record(290, 1, b"England", b"England", &[(0x71, 1)])]);
        write("club_comp.dat", vec![record(107, 0, b"S\xe9rie A", b"A", &[(0x59, 0), (0x5d, 0), (0x69, 20)]), record(107, 1, b"English Cup", b"Cup", &[(0x59, 1), (0x5d, 1)])]);
        write("nation_comp.dat", vec![record(107, 2, b"World Cup", b"WC", &[(0x59, -1), (0x5d, -1)])]);
        write("staff_comp.dat", vec![record(101, 0, b"Golden Shoe", b"", &[])]);
        write("continent.dat", vec![record(198, 0, b"South America", b"", &[]), record(198, 1, b"Europe", b"", &[])]);
        Folder(dir)
    }

    pub(crate) const CLUBS: [&[u8]; 6] = [b"Gr\xeamio FC", b"Santos FC", b"Nacional", b"O\x92Higgins", b"Nacional", b"Leeds United"];

    #[test]
    fn reads_a_database() {
        let f = folder("reads", CLUBS);
        let db = Database::open(&f.0).unwrap();
        assert_eq!((db.clubs.len(), db.nations.len(), db.comps.len()), (7, 2, 3));
        let c = db.club(0).unwrap();
        assert_eq!((c.name.as_str(), c.nation, c.division, c.last_division, c.reputation), ("Grêmio FC", 0, 0, -1, 5000));
        assert_eq!(db.club(3).unwrap().name, "O’Higgins");
        // without case, accents included; a full name before a short one
        assert_eq!(db.clubs_named("GRÊMIO fc")[0].id, 0);
        assert_eq!(db.clubs_named("nacional").len(), 2);
        assert_eq!(db.comp(["no such", "SÉRIE A"]).unwrap().reputation, 20);
        assert!(db.comp(["world cup"]).unwrap().national_teams);
        assert_eq!(db.nation("england").unwrap().continent, 1);
        assert!(db.club(-1).is_none() && db.club(99).is_none() && db.nation("x").is_none());
        assert_eq!(db.continents[1], (1, "Europe".to_string()));
    }

    #[test]
    fn finds_the_club_of_a_reference() {
        let f = folder("finds", CLUBS);
        let db = Database::open(&f.0).unwrap();
        let find = |id, names: &[&str], nation, continent| db.find_club(id, names, nation, continent).map(|x| (x.club.id, x.by_id, x.same_name));
        assert_eq!(find(Some(1), &["santos fc"], None, None), Some((1, true, 1)));
        assert_eq!(find(Some(5), &["Santos FC"], None, None), Some((1, false, 1))); // the ID is another club's
        assert_eq!(find(None, &["Unknown", "Santos FC"], None, None), Some((1, false, 1)));
        assert_eq!(find(None, &["Nacional"], None, None), Some((2, false, 2)));
        assert_eq!(find(None, &["Nacional"], Some(1), None), Some((4, false, 1)));
        assert_eq!(find(None, &["Nacional"], None, Some(1)), Some((4, false, 1)));
        assert_eq!(find(Some(1), &["Unknown"], None, None), None);
        assert_eq!(find(Some(1), &["Santos"], None, None), Some((1, true, 1))); // as another database writes it
        assert_eq!(find(Some(1), &["Santos FC B"], None, None), None);
        assert!(alike("Al-Ain FC", "Al Ain") && !alike("FC", "AC") && !alike("Santos FC B", "Santos"));
    }

    /// A name with a space at its end is the same name, and stays as the database has it (the game compares it whole).
    #[test]
    fn a_name_with_spaces_at_its_ends() {
        let f = folder("spaces", [b"Santos FC ", b"Other", b"Nacional", b"Club", b"Nacional", b"Leeds United"]);
        let db = Database::open(&f.0).unwrap();
        for (id, name) in [(Some(0), "Santos FC"), (Some(0), "santos fc "), (None, " Santos FC")] {
            let found = db.find_club(id, &[name], None, None).unwrap();
            assert_eq!((found.club.id, found.by_id, found.club.name.as_str()), (0, id.is_some(), "Santos FC "));
        }
    }

    #[test]
    fn the_english_names() {
        let f = folder("english", CLUBS);
        let row = |size: usize, name: &[u8]| {
            let mut r = vec![0u8; size];
            put(&mut r, 0, name);
            r
        };
        let with = |clubs: &[&[u8]]| {
            let mut lng: Vec<u8> = [clubs.len() as u32, 0, 1, 2, 0, 2, 0, 0].iter().flat_map(|n| n.to_le_bytes()).collect();
            clubs.iter().for_each(|name| lng.extend(row(0x4f, name)));
            let mut cup = row(0x53, b"The World Cup");
            put(&mut cup, 0x34, b"The Cup");
            lng.extend(cup);
            lng.extend([row(0x6d, b"Brasil"), row(0x6d, b"Inglaterra")].concat());
            lng.extend([row(0x53, b"First Division"), row(0x53, b"FA Cup")].concat());
            lng
        };
        let clubs = [&b"Gremio"[..], b"Santos", b"Nacional (BRA)", b"OHiggins", b"Nacional (ENG)", b"Leeds", b"Brazil"];
        let lng = with(&clubs);
        std::fs::write(f.0.join("eng.lng"), &lng).unwrap();
        let mut db = Database::open(&f.0).unwrap();
        assert_eq!(db.clubs_named("nacional (eng)")[0].id, 4);
        // a short name finds a competition, but the game looks for none by it: another row may have the name it stands for
        assert_eq!((db.comp(["the cup"]).unwrap().id, db.has("competitions", "The Cup")), (2, Some(false)));
        db.learn([&Json::parse(r#"{"kind": "world", "names": {"competitions": {"The Cup": "FA Cup", "THE CUP": "The World Cup"}}}"#).unwrap()]);
        assert_eq!(db.comp(["the cup"]).unwrap().id, 1, "of a name given twice, the first");
        assert!(db.find_club(Some(4), &["Nacional (ENG)"], None, None).unwrap().by_id, "the ID is confirmed by the names a club is found by");
        assert_eq!((db.comp(["the world cup"]).unwrap().id, db.comp(["fa cup"]).unwrap().id), (2, 1));
        assert_eq!(db.nation("inglaterra").unwrap().id, 1);
        // without one of the clubs, the rows after it name other clubs; the lists of the right length are used
        std::fs::write(f.0.join("eng.lng"), with(&clubs[1..])).unwrap();
        let db = Database::open(&f.0).unwrap();
        assert!(db.clubs_named("Leeds").is_empty() && db.clubs_named("Santos").is_empty());
        assert_eq!((db.nation("inglaterra").unwrap().id, db.comp(["fa cup"]).unwrap().id), (1, 1));
        std::fs::write(f.0.join("eng.lng"), &lng[..lng.len() - 1]).unwrap();
        assert!(Database::open_in(&f.0, Lang::Pt).err().unwrap().contains("cortado"));
        std::fs::write(f.0.join("eng.lng"), [0xffu8; 0x20]).unwrap();
        assert!(Database::open(&f.0).is_err());
    }

    /// What a game in Portuguese shows: a name the file does not have stays, a short one follows the whole, and the file of
    /// another database changes nothing. Nothing is found by these names.
    #[test]
    fn the_names_a_game_in_portuguese_shows() {
        let f = folder("portuguese", CLUBS);
        let row = |size: usize, name: &[u8], short: &[u8]| {
            let mut r = vec![0u8; size];
            put(&mut r, 0, name);
            put(&mut r, 0x34, short);
            r
        };
        let with = |nations: &[&[u8]]| {
            let counts = [0, 0, 1, nations.len() as u32, 0, 2, 0, 0].iter().flat_map(|n| n.to_le_bytes()).collect();
            let nations = nations.iter().flat_map(|n| row(0x6d, n, b"")).collect();
            [counts, row(0x53, b"Copa do Mundo", b"Mundial"), nations, row(0x53, b"", b"S\xe9rie A do Brasil"), row(0x53, b"Copa da Inglaterra de Futebol", b"")].concat()
        };
        let shown = |lang: Lang| {
            let db = Database::open(&f.0).unwrap();
            assert!(db.comp(["Mundial"]).is_none() && db.nation("Inglaterra").is_none());
            [db.comps.iter().map(|c| db.shown_comp(c, lang).to_string()).collect::<Vec<_>>(), db.nations.iter().map(|n| db.shown_nation(n, lang).to_string()).collect()]
        };
        let own = [vec!["A", "Cup", "WC"], vec!["Brazil", "England"]];
        assert_eq!(shown(Lang::Pt), own);
        std::fs::write(f.0.join("por.lng"), with(&[b"", b"Inglaterra"])).unwrap();
        assert_eq!(shown(Lang::Pt), [vec!["Série A do Brasil", "Copa da Inglaterra de Fut", "Mundial"], vec!["Brazil", "Inglaterra"]]);
        assert_eq!(shown(Lang::En), own);
        std::fs::write(f.0.join("por.lng"), with(&[b"Inglaterra"])).unwrap();
        assert_eq!(shown(Lang::Pt), own);
    }

    #[test]
    fn the_other_names_of_a_world_file() {
        assert_eq!((spellings("nations", "china pr"), spellings("nations", "Brazil"), spellings("clubs", "China")), (vec!["China", "China PR"], vec![], vec![]));
        let f = folder("other", CLUBS);
        let mut db = Database::open(&f.0).unwrap();
        let world = |names: &str| Json::parse(&format!(r#"{{"kind": "world", "names": {names}}}"#)).unwrap();
        let file = world(r#"{"competitions": {"First League": ["No such", "SÉRIE A"], "World Cup": "Série A", "Second League": "Nothing", "Cup": "Série A"},
            "awards": {"Top Scorer": "Golden Shoe"}, "nations": {"Albion": "England"}, "clubs": {"The Saints": "santos fc", "The Nationals": "Nacional"}}"#);
        let missing = |db: &Database, kind: &str| db.missing().into_iter().find(|m| m.0 == kind).map_or(0, |m| m.1.len());
        let before = missing(&db, "nations");
        db.learn([&Json::Null, &file]);
        assert_eq!(db.comp(["first league"]).unwrap().name, "Série A");
        assert_eq!(db.comp(["First League", "World Cup"]).unwrap().id, 2, "a name of the database goes before a guess, whatever its place");
        assert_eq!(db.comp(["World Cup"]).unwrap().id, 2, "the database has the game's own name");
        assert_eq!(db.comp(["Cup"]).unwrap().id, 0, "a short name is not one the game looks for");
        assert!(db.comp(["Second League"]).is_none());
        assert_eq!((db.nation("ALBION").unwrap().id, db.clubs_named("the nationals").len()), (1, 2));
        assert!(db.find_club(Some(1), &["The Saints"], None, None).unwrap().by_id);
        assert_eq!((db.has("awards", "golden shoe"), db.has("awards", "Top Scorer"), db.has("continents", "x")), (Some(true), Some(false), None));
        assert_eq!(missing(&db, "nations"), before);
        db.learn([&world(r#"{"nations": {"France": "England", "Holland": 5}}"#)]); // of another file: the ones before go
        assert!(db.comp(["first league"]).is_none() && db.nation("Albion").is_none());
        assert_eq!((missing(&db, "nations"), db.nation("Holland")), (before - 1, None));
        db.learn([]);
        assert!(db.nation("France").is_none());
    }

    /// A database with the game's names in most of its competitions is the game's, whatever else it lacks; with others in most of them, another's.
    #[test]
    fn whose_game_a_database_is_of() {
        let f = folder("whose", CLUBS);
        let keys: Vec<&str> = KEY_NAMES.iter().filter(|k| k.0 == "competitions").flat_map(|k| k.1.iter()).filter_map(|k| k.split('|').next()).collect();
        let with = |n: usize| {
            let name = |k: &str| k.chars().map(|c| c as u32 as u8).collect::<Vec<u8>>();
            let rows: Vec<Vec<u8>> = keys.iter().take(n).enumerate().map(|(i, k)| record(107, i as i32, &name(k), b"", &[(0x59, 0), (0x5d, 0)])).collect();
            std::fs::write(f.0.join("club_comp.dat"), rows.concat()).unwrap();
            Database::open(&f.0).unwrap().is_of_another_game()
        };
        assert_eq!([with(keys.len()), with(keys.len() * 2 / 3), with(keys.len() / 3)], [false, false, true]);
    }

    #[test]
    fn a_missing_or_cut_file_is_an_error() {
        let f = folder("cut", CLUBS);
        let club = std::fs::read(f.0.join("club.dat")).unwrap();
        std::fs::write(f.0.join("club.dat"), &club[..club.len() - 3]).unwrap();
        assert!(Database::open(&f.0).err().unwrap().contains("not a whole number of records"));
        std::fs::write(f.0.join("club.dat"), b"").unwrap();
        assert!(Database::open(&f.0).is_err());
        std::fs::remove_file(f.0.join("club.dat")).unwrap();
        assert!(Database::open(&f.0).err().unwrap().contains("Data folder"));
    }
}
