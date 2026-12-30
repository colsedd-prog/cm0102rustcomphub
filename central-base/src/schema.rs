//! The members of the hub's files as data: what a form needs to draw each one.
//!
//! A member has one line in `competition.rs`, `nation.rs`, `world.rs` or `pack.rs`: key, label and help in English and Portuguese, kind. The
//! forms of the editor, the names of the places in the findings and the range checks read these tables, so a new member
//! of the format needs one line and nothing else. A member without a line is kept as it is and shown read-only.

use crate::json::Json;
use crate::lang::{pick, Lang};

pub mod competition;
pub mod nation;
pub mod pack;
pub mod words;
pub mod world;

/// A text in English and in Portuguese.
pub type Text2 = (&'static str, &'static str);
/// A word of a closed set, with its name in both languages.
pub type Word = (&'static str, &'static str, &'static str);
/// A number with a name, or a flag to be added to others.
pub type Code = (i64, &'static str, &'static str);

#[derive(Clone, Copy)]
pub struct Field {
    pub key: &'static str,
    pub label: Text2,
    pub help: Text2,
    pub kind: Kind,
    /// What `null` means; `None` when the member is never null.
    pub null: Option<Text2>,
    /// Written in every new item of its list.
    pub always: bool,
    /// What a new one starts with, as JSON, where the first value of the kind would not do.
    pub first: Option<&'static str>,
}

/// The shape of a value and how it is edited.
#[derive(Clone, Copy)]
pub enum Kind {
    /// A whole number between two limits.
    Int(i64, i64),
    /// Which one of a list: counted from 0 in the file and from 1 for people.
    Nth(i64, i64),
    /// An amount in pounds; -1 in the prizes of a round is a share of the fund.
    Money,
    /// `true` or `false`
    Bool,
    /// Yes or no kept as a number: this one is yes, 0 is no.
    Switch(i64),
    Choice(&'static [Word]),
    /// A number that has a name; one without a name is kept.
    Code(&'static [Code]),
    /// Flags added together.
    Bits(&'static [Code]),
    /// "dd/mm"
    Date,
    /// The day of a round: "dd/mm", or the days from Easter Sunday: "easter", "easter-2", "easter+1".
    RoundDate,
    Text,
    /// The id of a competition's file.
    Comp,
    /// The name of a competition in the database.
    CompName,
    /// The id of a nation's file.
    Nation,
    /// The name of a nation in the database.
    NationName,
    /// {"id", "name", "aliases", "guest"}, the ID with the name as a check
    Club,
    /// "all", "6..", "..12", "13..20" or a list of places
    Positions,
    /// Who plays a side, or a list's place: "L:1", "g2:1", "3:v"
    Side,
    Group(&'static [Field]),
    List(&'static Kind),
    /// A list of fixed length, each place with its own line.
    Tuple(&'static [Field]),
    /// Free keys (a year, a number of clubs, a competition), with the name of the key.
    Map(Text2, &'static Kind),
    /// One of these shapes.
    OneOf(&'static [Kind]),
    /// Members of its own and then the members of the file again: a variant, a preset's patch.
    Patch(&'static [Field]),
    /// `null`, with its meaning: one of the shapes of an item that may have none.
    Null(Text2),
    /// Kept and shown read-only: the bridge to the original exe and the generators' notes.
    Fixed,
}

pub(crate) const fn f(key: &'static str, en: &'static str, pt: &'static str, help_en: &'static str, help_pt: &'static str, kind: Kind) -> Field {
    Field { key, label: (en, pt), help: (help_en, help_pt), kind, null: None, always: false, first: None }
}

impl Field {
    pub(crate) const fn null(self, en: &'static str, pt: &'static str) -> Field {
        Field { null: Some((en, pt)), ..self }
    }

    pub(crate) const fn always(self) -> Field {
        Field { always: true, ..self }
    }

    pub(crate) const fn first(self, json: &'static str) -> Field {
        Field { first: Some(json), ..self }
    }

    /// The value it starts with.
    pub fn blank(&self) -> Json {
        self.first.and_then(|t| Json::parse(t).ok()).unwrap_or_else(|| blank(self.kind))
    }

    pub fn label(&self, lang: Lang) -> &'static str {
        pick(lang, self.label.0, self.label.1)
    }

    pub fn help(&self, lang: Lang) -> &'static str {
        pick(lang, self.help.0, self.help.1)
    }
}

/// The members of a file of this kind: "competition", "nation", "pack" or "world", which has the disciplinary bodies of
/// the confederations, as a nation's, options for every file, the other names of the database's rows, the menus between nations and the
/// rules of the whole world (`world.rs`); its other members are tables of the original.
pub fn root(file_kind: &str) -> &'static [Field] {
    static WORLD: std::sync::LazyLock<Vec<Field>> = std::sync::LazyLock::new(|| {
        let own = ["format", "version", "kind", "id", "source", "status", "discipline", "presets"];
        nation::NATION.iter().filter(|f| own.contains(&f.key)).chain([&nation::OTHER_NAMES, &nation::MENUS, &nation::LEAGUE_GROUPS]).chain(world::WORLD).copied().collect()
    });
    match file_kind {
        "nation" => nation::NATION,
        "world" => &WORLD,
        "pack" => pack::PACK,
        _ => competition::COMPETITION,
    }
}

/// The members an option or a change by year of a file may give: the file's own, and of a pack those of the competitions
/// its options are for; an option of the world's is for the files of every kind.
pub fn patched(file_kind: &str) -> &'static [Field] {
    static ALL: std::sync::LazyLock<Vec<Field>> = std::sync::LazyLock::new(|| {
        let own = competition::COMPETITION;
        own.iter().chain(nation::NATION.iter().filter(|f| own.iter().all(|o| o.key != f.key))).copied().collect()
    });
    match file_kind {
        "nation" => nation::NATION,
        "world" => &ALL,
        _ => competition::COMPETITION,
    }
}

/// Whether the value has the shape of the kind: only as deep as it takes to choose among the shapes of a `OneOf`.
pub fn shape(kind: Kind, v: &Json) -> bool {
    let known = |fields: &[Field], v: &Json| v.members().first().map_or(matches!(v, Json::Obj(_)), |m| fields.iter().any(|f| f.key == m.0));
    match kind {
        Kind::Int(..) | Kind::Nth(..) | Kind::Money | Kind::Switch(_) | Kind::Code(_) | Kind::Bits(_) => v.int().is_some(),
        Kind::Bool => v.bool().is_some(),
        Kind::Choice(words) => v.str().is_some_and(|s| words.iter().any(|w| w.0 == s)),
        Kind::Date => v.str().is_some_and(|s| date(s).is_some()),
        Kind::RoundDate => v.str().is_some_and(|s| date(s).is_some() || crate::rounds::from_easter(s).is_some()),
        Kind::Text | Kind::Comp | Kind::CompName | Kind::Nation | Kind::NationName | Kind::Side => v.str().is_some(),
        Kind::Club => known(words::CLUB, v),
        Kind::Positions => positions(v).is_some(),
        Kind::Group(fields) => known(fields, v),
        Kind::Patch(_) | Kind::Map(..) => matches!(v, Json::Obj(_)),
        Kind::List(item) => matches!(v, Json::Arr(_)) && v.arr().first().is_none_or(|x| shape(*item, x)),
        Kind::Tuple(fields) => matches!(v, Json::Arr(_)) && v.arr().len() == fields.len(),
        Kind::OneOf(kinds) => kinds.iter().any(|k| shape(*k, v)),
        Kind::Null(_) => v.is_null(),
        Kind::Fixed => true,
    }
}

/// Which of the shapes of a `OneOf` the value has. A word of a list comes before a name or a text, which take any word;
/// of the others, the one that knows more of the value. A list or an object that begins with a slip has the shape that
/// knows the most of it.
pub fn form_of(kinds: &[Kind], v: &Json) -> Option<usize> {
    // the last one of the greatest: the first in the list
    let best = |test: &dyn Fn(Kind) -> bool| (0..kinds.len()).rev().filter(|i| test(kinds[*i])).max_by_key(|i| known(kinds[*i], v));
    let fixed = |k: Kind| matches!(k, Kind::Fixed);
    best(&|k| matches!(k, Kind::Choice(_)) && shape(k, v))
        .or_else(|| best(&|k| !fixed(k) && shape(k, v)))
        .or_else(|| best(&|k| known(k, v) > 1))
        .or_else(|| best(&fixed))
}

/// How much of a value a kind knows: one for the value itself, one for each member with a line; of a list, its first items.
fn known(kind: Kind, v: &Json) -> usize {
    match (kind, v) {
        (Kind::OneOf(kinds), _) => kinds.iter().map(|k| known(*k, v)).max().unwrap_or(0),
        (Kind::Group(fields), Json::Obj(m)) => 1 + m.iter().filter(|m| fields.iter().any(|f| f.key == m.0)).count(),
        (Kind::Club, Json::Obj(_)) => known(Kind::Group(words::CLUB), v),
        (Kind::List(item), Json::Arr(items)) => 1 + items.iter().take(16).map(|x| known(*item, x)).sum::<usize>(),
        _ => shape(kind, v).into(),
    }
}

/// The shape the value has among those of a `OneOf`; the first one for a value that has none.
pub fn chosen(kind: Kind, v: &Json) -> Kind {
    match kind {
        Kind::OneOf(kinds) => chosen(kinds[form_of(kinds, v).unwrap_or(0)], v),
        k => k,
    }
}

/// What the value has wrong for its line, as (path, message); empty when it fits. A member that is null or without a
/// line is not wrong: the first is one the file does not have.
pub fn misfits(file_kind: &str, field: &Field, v: &Json, lang: Lang) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if !v.is_null() {
        check(patched(file_kind), field.kind, v, "", lang, &mut out);
    }
    out
}

fn check(root: &'static [Field], kind: Kind, v: &Json, path: &str, lang: Lang, out: &mut Vec<(String, String)>) {
    let mut wrong = |m: String| out.push((path.to_string(), m));
    let members = |fields: &[&'static [Field]], out: &mut Vec<(String, String)>| {
        for (k, x) in v.members() {
            if let Some(f) = fields.iter().find_map(|t| t.iter().find(|f| f.key == k)) {
                if !x.is_null() {
                    check(root, f.kind, x, &join(path, k), lang, out);
                }
            }
        }
    };
    let between = |n: i64, a: i64, b: i64| match (a..=b).contains(&n) {
        true => None,
        false => Some(format!("{} {} {} {}", pick(lang, "must be between", "tem de ficar entre"), a, pick(lang, "and", "e"), b)),
    };
    match (kind, v) {
        (Kind::Int(a, b), _) if v.int().is_some() => {
            if let Some(m) = between(v.int().unwrap_or(0), a, b) {
                wrong(m)
            }
        }
        (Kind::Nth(a, b), _) if v.int().is_some() => {
            if let Some(m) = between(v.int().unwrap_or(0).saturating_add(1), a + 1, b + 1) {
                wrong(m)
            }
        }
        (Kind::Money, _) if v.int().is_some() => {
            if let Some(m) = between(v.int().unwrap_or(0), -1, MONEY_MAX) {
                wrong(m)
            }
        }
        (Kind::Switch(yes), _) if v.int().is_some() => {
            if let Some(m) = v.int().filter(|n| *n != 0 && *n != yes).map(|n| format!("{} {}", pick(lang, "is not yes or no:", "não é sim nem não:"), n)) {
                wrong(m)
            }
        }
        (Kind::Choice(_), Json::Str(s)) if !shape(kind, v) => wrong(format!("{} \"{}\"", pick(lang, "unknown word", "palavra desconhecida"), s)),
        (Kind::Date | Kind::RoundDate, Json::Str(s)) if !shape(kind, v) => wrong(format!("{} \"{}\"", pick(lang, "invalid date", "data inválida"), s)),
        (Kind::OneOf(kinds), _) if form_of(kinds, v).is_some() => check(root, chosen(kind, v), v, path, lang, out),
        // (a list of words whose first one is wrong is a list all the same: which one it is)
        (Kind::OneOf([list @ Kind::List(Kind::Choice(_)), ..]), Json::Arr(_)) => check(root, *list, v, path, lang, out),
        (Kind::Group(fields), Json::Obj(_)) => members(&[fields], out),
        (Kind::Club, Json::Obj(_)) => members(&[words::CLUB], out),
        (Kind::Patch(own), Json::Obj(_)) => members(&[own, root], out),
        (Kind::Map(_, item), Json::Obj(m)) => m.iter().for_each(|(k, x)| check(root, *item, x, &join(path, k), lang, out)),
        (Kind::List(item), Json::Arr(a)) => a.iter().enumerate().for_each(|(i, x)| check(root, *item, x, &join(path, &i.to_string()), lang, out)),
        (Kind::Tuple(fields), Json::Arr(a)) if a.len() == fields.len() => {
            for (i, (f, x)) in fields.iter().zip(a).enumerate() {
                if !(x.is_null() && f.null.is_some()) {
                    check(root, f.kind, x, &join(path, &i.to_string()), lang, out);
                }
            }
        }
        _ if shape(kind, v) => {}
        _ => wrong(pick(lang, "is not in the form this field takes", "não está na forma que este campo aceita").to_string()),
    }
}

/// The largest amount of money of a field: the game keeps it in four bytes, with a sign.
pub const MONEY_MAX: i64 = i32::MAX as i64;

fn join(path: &str, key: &str) -> String {
    if path.is_empty() { key.to_string() } else { format!("{path}.{key}") }
}

/// Day and month of "dd/mm" (29/02 included: the game moves it in a common year).
pub fn date(s: &str) -> Option<(u8, u8)> {
    let (d, m) = s.split_once('/')?;
    let (d, m): (u8, u8) = (d.parse().ok()?, m.parse().ok()?);
    let days = [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    ((1..=12).contains(&m) && (1..=days[m as usize - 1]).contains(&d)).then_some((d, m))
}

/// A set of places as (first, last), the last open for "6.."; `None` when it is not one.
pub fn positions(v: &Json) -> Option<Vec<(i64, Option<i64>)>> {
    match v {
        Json::Arr(a) => a.iter().map(|x| x.int().map(|n| (n, Some(n)))).collect(),
        Json::Num(_) => v.int().map(|n| vec![(n, Some(n))]),
        Json::Str(s) if s == "all" => Some(vec![(1, None)]),
        Json::Str(s) => {
            let (a, b) = s.split_once("..")?;
            let number = |t: &str| if t.is_empty() { Some(None) } else { t.parse::<i64>().ok().map(Some) };
            Some(vec![(number(a)?.unwrap_or(1), number(b)?)])
        }
        _ => None,
    }
}

/// Where a path leads: the line of the member (none for the item of a list) and its kind.
#[derive(Clone, Copy)]
pub struct Place {
    pub field: Option<&'static Field>,
    pub kind: Kind,
}

/// One step inside a value of the kind. The value picks among the shapes of a `OneOf`; without a value, the first
/// shape that has the key holds.
pub fn step(file_kind: &str, kind: Kind, value: Option<&Json>, key: &str) -> Option<Place> {
    let line = |fields: &'static [Field]| fields.iter().find(|f| f.key == key).map(|f| Place { field: Some(f), kind: f.kind });
    match kind {
        Kind::Group(fields) => line(fields),
        Kind::Club => line(words::CLUB),
        Kind::Patch(own) => line(own).or_else(|| line(patched(file_kind))),
        Kind::Map(_, item) => Some(Place { field: None, kind: *item }),
        Kind::List(item) => key.parse::<usize>().ok().map(|_| Place { field: None, kind: *item }),
        Kind::Tuple(fields) => fields.get(key.parse::<usize>().ok()?).map(|f| Place { field: Some(f), kind: f.kind }),
        Kind::OneOf(kinds) => match value.filter(|v| form_of(kinds, v).is_some()) {
            Some(v) => step(file_kind, chosen(kind, v), value, key),
            None => kinds.iter().find_map(|k| step(file_kind, *k, None, key)),
        },
        _ => None,
    }
}

/// The line and the kind of the member at a dotted path of a file; `None` for a member without a line.
pub fn find(file: &Json, path: &str) -> Option<Place> {
    let file_kind = file.get("kind").str().unwrap_or("competition");
    let mut place = Place { field: None, kind: Kind::Group(root(file_kind)) };
    let mut value = Some(file);
    for key in path.split('.') {
        place = step(file_kind, place.kind, value, key)?;
        value = value.map(|v| v.at(key)).filter(|v| !v.is_null());
    }
    Some(place)
}

/// The place of a member in words, for a finding: "Calendar > Rounds > 3 > Date".
pub fn place(file: &Json, path: &str, lang: Lang) -> String {
    let keys_of = |list: &str| match find(file, list).map(|p| chosen(p.kind, file.at(list))) {
        Some(Kind::Map(of, _)) => Some(of),
        _ => None,
    };
    let by_place = |list: &str| matches!(file.at(list), Json::Arr(_)) || keys_of(list).is_some_and(|of| of == competition::BY_STAGE || of == competition::BY_ROUND);
    let mut out: Vec<String> = Vec::new();
    let mut so_far = String::new();
    for key in path.split('.').filter(|k| !k.is_empty()) {
        let list = so_far.clone();
        so_far = join(&so_far, key);
        out.push(match (find(file, &so_far), key.parse::<usize>()) {
            (Some(Place { field: Some(f), .. }), _) => f.label(lang).to_string(),
            // the items of a list count from 1 for people; the keys of a map (a year, a number of clubs) stay, but for
            // the places of a list
            (_, Ok(n)) if by_place(&list) => (n + 1).to_string(),
            _ => key.to_string(),
        });
    }
    out.join(" > ")
}

/// A first value of the kind, for a member or an item being added.
pub fn blank(kind: Kind) -> Json {
    let object = |fields: &[Field]| Json::Obj(fields.iter().filter(|f| f.always).map(|f| (f.key.to_string(), f.blank())).collect());
    match kind {
        Kind::Int(a, b) | Kind::Nth(a, b) => Json::from(0.clamp(a, b)),
        Kind::Money | Kind::Bits(_) => Json::from(0),
        Kind::Bool => Json::from(true),
        Kind::Switch(yes) => Json::from(yes),
        Kind::Choice(words) => Json::from(words[0].0),
        Kind::Code(codes) => Json::from(codes[0].0),
        Kind::Date | Kind::RoundDate => Json::from("01/08"),
        Kind::Text | Kind::Comp | Kind::CompName | Kind::Nation | Kind::NationName => Json::from(""),
        Kind::Side => Json::from("table:1"),
        Kind::Club => object(words::CLUB),
        Kind::Positions => Json::Arr(vec![Json::from(1)]),
        Kind::Group(fields) => object(fields),
        Kind::List(_) => Json::Arr(Vec::new()),
        Kind::Tuple(fields) => Json::Arr(fields.iter().map(Field::blank).collect()),
        Kind::Map(..) | Kind::Patch(_) => Json::Obj(Vec::new()),
        Kind::OneOf(kinds) => blank(kinds[0]),
        Kind::Null(_) | Kind::Fixed => Json::Null,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::LIBRARY;

    fn walk<'a>(v: &'a Json, path: &str, out: &mut Vec<(String, &'a Json)>) {
        match v {
            Json::Obj(m) => m.iter().for_each(|(k, x)| {
                let p = join(path, k);
                out.push((p.clone(), x));
                walk(x, &p, out);
            }),
            Json::Arr(a) => a.iter().enumerate().for_each(|(i, x)| {
                let p = join(path, &i.to_string());
                out.push((p.clone(), x));
                walk(x, &p, out);
            }),
            _ => {}
        }
    }

    /// The file of the world is not one of the library's in every version of the game.
    const WORLD: (&str, &str) = ("world", include_str!("../../central/biblioteca/world.json"));

    /// The library's files and, with HUB_EXTRA_FILES, those of a folder outside the repository, and of the packs in it.
    fn files() -> Vec<(String, Json)> {
        let mut out: Vec<(String, Json)> = LIBRARY.iter().chain([&WORLD]).map(|(k, t)| (k.to_string(), Json::parse(t).unwrap())).collect();
        let mut folders: Vec<_> = std::env::var_os("HUB_EXTRA_FILES").filter(|v| !v.is_empty()).map(std::path::PathBuf::from).into_iter().collect();
        while let Some(folder) = folders.pop() {
            for e in std::fs::read_dir(folder).unwrap().flatten() {
                match e.path() {
                    p if p.is_dir() => folders.push(p),
                    p if p.extension().is_some_and(|x| x == "json") => {
                        let file = Json::parse(&std::fs::read_to_string(&p).unwrap()).unwrap();
                        out.extend(file.get("files").arr().iter().chain([&file]).map(|f| (p.display().to_string(), f.clone())));
                    }
                    _ => {}
                }
            }
        }
        out.retain(|(_, f)| matches!(f.get("kind").str(), Some("competition" | "nation" | "world")));
        out
    }

    /// Every member of the files has a line, and one that may be null says what null means (inside `exe`, `extra` and
    /// `notes`, kept as they are, nothing is asked). In a player's file null also takes out what the original's has.
    #[test]
    fn every_member_has_a_line() {
        let mut missing = std::collections::BTreeMap::new();
        for (key, file) in files() {
            let mut all = Vec::new();
            walk(&file, "", &mut all);
            let inside = |k: Kind| matches!(k, Kind::Group(_) | Kind::List(_) | Kind::Tuple(_) | Kind::Map(..) | Kind::Patch(_) | Kind::Club);
            // the other members of the world's file are tables of the original
            let world = file.get("kind").str() == Some("world");
            let library = LIBRARY.iter().chain([&WORLD]).any(|x| x.0 == key);
            for (path, v) in all.into_iter().filter(|(path, _)| !world || path.split('.').next() == Some("discipline")) {
                let line = find(&file, &path);
                let kept = path.match_indices('.').any(|(i, _)| find(&file, &path[..i]).is_none_or(|p| !inside(chosen(p.kind, file.at(&path[..i])))));
                let null_without_meaning = library && v.is_null() && line.is_some_and(|p| p.field.is_some_and(|f| f.null.is_none()) && !matches!(p.kind, Kind::Fixed));
                if !kept && (line.is_none() || null_without_meaning) {
                    let general: Vec<&str> = path.split('.').map(|k| if k.parse::<i64>().is_ok() { "#" } else { k }).collect();
                    missing.entry(general.join(".")).or_insert(format!("{key}: {}", &v.text().chars().take(80).collect::<String>()));
                }
            }
        }
        assert!(missing.is_empty(), "{} without a line: {missing:?}", missing.len());
    }

    /// Every value of the files fits its line. The second Japanese league has a round on 31 April in the original too
    /// (the game reads it as 1 May).
    #[test]
    fn every_value_fits() {
        let mut wrong = std::collections::BTreeMap::new();
        for (key, file) in files() {
            let kind = file.get("kind").str().unwrap();
            for (k, v) in file.members() {
                let Some(line) = root(kind).iter().find(|f| f.key == k) else { continue };
                for (path, message) in misfits(kind, line, v, Lang::En).into_iter().filter(|m| !m.1.contains("31/04")) {
                    let path = join(k, &path);
                    let general: Vec<&str> = path.split('.').map(|k| if k.parse::<i64>().is_ok() { "#" } else { k }).collect();
                    wrong.entry(general.join(".") + ": " + &message).or_insert(format!("{key} {path} {}", file.at(&path).text().chars().take(80).collect::<String>()));
                }
            }
        }
        assert!(wrong.is_empty(), "{} that do not fit: {wrong:?}", wrong.len());
    }

    /// Every line: once in its table, labels and help in both languages, a first value that fits, and the value written at
    /// its path and read back.
    #[test]
    fn every_line_is_written_and_read() {
        fn lines(root_kind: &str, fields: &'static [Field], path: &str, depth: usize, file: &mut Json, count: &mut usize) {
            for f in fields {
                *count += 1;
                let p = join(path, f.key);
                assert_eq!(fields.iter().filter(|other| other.key == f.key).count(), 1, "{p}: lines");
                assert!(!f.label.0.is_empty() && !f.label.1.is_empty(), "{p}: label");
                assert!(!f.help.0.is_empty() && !f.help.1.is_empty(), "{p}: help");
                let first = f.blank();
                if !matches!(f.kind, Kind::Fixed) {
                    let left = misfits(root_kind, f, &first, Lang::En);
                    assert!(left.is_empty(), "{p}: {left:?}");
                }
                assert!(file.set(&p, first.clone()), "{p}: not written");
                assert_eq!(file.at(&p), &first, "{p}: not read back");
                inside(root_kind, f.kind, &p, depth, file, count);
                file.set(&p, first);
            }
        }
        fn inside(root_kind: &str, kind: Kind, p: &str, depth: usize, file: &mut Json, count: &mut usize) {
            if depth == 0 {
                return;
            }
            match kind {
                Kind::Group(t) => {
                    file.set(p, Json::Obj(Vec::new()));
                    lines(root_kind, t, p, depth - 1, file, count)
                }
                Kind::List(item) => {
                    file.set(p, Json::Arr(vec![blank(*item)]));
                    inside(root_kind, *item, &join(p, "0"), depth - 1, file, count)
                }
                Kind::OneOf(kinds) => kinds.iter().for_each(|k| {
                    file.set(p, blank(*k));
                    inside(root_kind, *k, p, depth - 1, file, count)
                }),
                _ => {}
            }
        }
        for (kind, least) in [("competition", 150), ("nation", 150), ("world", 100), ("pack", 20)] {
            let mut file = Json::parse(&format!("{{\"kind\": \"{kind}\"}}")).unwrap();
            let mut count = 0;
            lines(kind, root(kind), "", 5, &mut file, &mut count);
            assert!(count > least, "{kind}: {count} lines");
        }
    }

    /// A form takes the numbers the game takes: the limits and the codes of a rule's line are all good for the engine.
    /// Not the clubs that go up and down: a format may send on more than the 20 that the engine's own leagues can.
    #[test]
    fn the_limits_are_the_games() {
        let file = Json::parse(r#"{"kind": "competition", "stages": [{"type": "groups"}]}"#).unwrap();
        let mut seen = 0;
        for r in crate::rules::RULES.iter().filter(|r| !r.path.contains("promotion.")) {
            for path in [r.path.to_string(), format!("stages.0.{}", r.path.rsplit('.').next().unwrap())] {
                let Some(place) = find(&file, &path) else { continue };
                let one = [place.kind];
                let kinds = if let Kind::OneOf(k) = place.kind { k } else { &one[..] };
                let values: Vec<Json> = kinds.iter().flat_map(|k| match *k {
                    Kind::Int(a, b) | Kind::Nth(a, b) => vec![Json::from(a), Json::from(b)],
                    Kind::Switch(yes) => vec![Json::from(0), Json::from(yes)],
                    Kind::Code(c) => c.iter().map(|c| Json::from(c.0)).collect(),
                    Kind::Money => vec![Json::from(0), Json::from(MONEY_MAX)],
                    _ => Vec::new(),
                }).collect();
                seen += !values.is_empty() as usize;
                for v in values {
                    assert!((r.raw)(&v).is_some(), "{path}: {}", v.text());
                }
            }
        }
        assert!(seen > 15, "{seen}");
    }

    /// What the library explains with a sentence where a number or a word goes has it in the two languages.
    #[test]
    fn every_sentence_in_two_languages() {
        let mut unused: Vec<&str> = words::SENTENCES.iter().map(|s| s.0).collect();
        for (key, text) in LIBRARY {
            let file = Json::parse(text).unwrap();
            let mut all = Vec::new();
            walk(&file, "", &mut all);
            for (path, v) in all {
                let Some(s) = v.str().filter(|s| s.contains(' ')) else { continue };
                unused.retain(|u| *u != s);
                if find(&file, &path).is_some_and(|p| matches!(p.kind, Kind::OneOf(_)) && matches!(chosen(p.kind, v), Kind::Fixed)) {
                    assert!(words::SENTENCES.iter().any(|w| w.0 == s), "{key} {path}: {s}");
                }
            }
        }
        assert!(unused.is_empty(), "{unused:?}");
    }

    /// Every option of the library with values has its title, and no two of a file have the same one.
    #[test]
    fn every_option_has_a_title() {
        let mut codes: std::collections::BTreeSet<&str> = words::OPTIONS.iter().flat_map(|o| o.0.iter().copied()).collect();
        for (key, text) in LIBRARY.iter().chain([&WORLD]) {
            let file = Json::parse(text).unwrap();
            let mut titles = Vec::new();
            for code in file.get("presets").arr().iter().filter(|o| !o.get("patch").members().is_empty()).filter_map(|o| o.get("name").str()) {
                let title = words::option(key, code).unwrap_or_else(|| panic!("{key} {code}: no title"));
                assert!(!titles.contains(&title), "{key} {code}: {title:?} twice");
                titles.push(title);
                codes.retain(|c| *c != code && *c != format!("{key}/{code}"));
            }
        }
        assert!(codes.is_empty(), "titles of no option: {codes:?}");
    }

    #[test]
    fn a_word_before_a_name() {
        let from = competition::ENTRANT.iter().find(|f| f.key == "from").unwrap().kind;
        let is = |s: &str| chosen(from, &Json::from(s));
        assert!(matches!(is("organiser"), Kind::Choice(_)) && matches!(is("eng_prm"), Kind::Comp));
        assert_eq!(blank(from), Json::from(""));
        // and a stage the library names has its name in the two languages
        let name = competition::STAGE.iter().find(|f| f.key == "name").unwrap().kind;
        for (key, text) in LIBRARY {
            for v in Json::parse(text).unwrap().get("stages").arr().iter().map(|s| s.get("name")).filter(|v| v.str().is_some()) {
                assert!(matches!(chosen(name, v), Kind::Choice(_)), "{key}: {}", v.text());
            }
        }
    }

    /// A slip in the first item hides neither the shape of the list nor the other items.
    #[test]
    fn a_list_with_a_slip_in_it() {
        let line = competition::COMPETITION.iter().find(|f| f.key == "entrants").unwrap();
        let wrong = |v: &str| misfits("competition", line, &Json::parse(v).unwrap(), Lang::En).into_iter().map(|m| m.0).collect::<Vec<_>>();
        assert_eq!(wrong(r#"[{"form": "eng_prm", "count": 4}, {"from": "eng_prm", "count": "x"}, {"from": 5}]"#), ["1.count", "2.from"]);
        assert_eq!((wrong(r#""eng_prm""#), wrong("[5]"), wrong(r#"{"clubs": ["x"]}"#)), (vec![String::new()], vec![String::new()], vec![String::new()]));
        assert!(wrong(r#"{"continetal": [], "extra": 1}"#).is_empty(), "an object of the other shape");
    }

    #[test]
    fn places_in_words() {
        let library = |key: &str| Json::parse(LIBRARY.iter().find(|x| x.0 == key).unwrap().1).unwrap();
        let file = library("eng_prm");
        assert_eq!(place(&file, "calendar.rounds.2.date", Lang::En), "Calendar > Rounds > 3 > Date");
        assert_eq!(place(&file, "rules.promotion.relegated", Lang::Pt), "Regras > Acesso e rebaixamento > Rebaixados");
        let nation = Json::parse(r#"{"kind": "nation", "discipline": [{"params": {"starts": 0, "booking_points": 3, "red": {"matches": {"by_offence": [{"from": 10, "value": 2}]}}}}]}"#).unwrap();
        assert_eq!(place(&nation, "discipline.0.params.red.matches.by_offence.0.from", Lang::En), "Discipline > 1 > Cards > Red card > Matches out at once > By the offence > 1 > From");
        let nor = library("nor_first");
        let option = nor.get("presets").arr().iter().position(|p| p.has("patch") && p.get("patch").has("stages")).unwrap();
        assert_eq!(place(&nor, &format!("presets.{option}.patch.stages.0.rounds.0.match"), Lang::En), format!("Ready-made options > {} > Values > Stages > 1 > Rounds > 1 > Match", option + 1));
        assert_eq!(positions(&Json::from("6..")), Some(vec![(6, None)]));
        assert_eq!(positions(&Json::from("..12")), Some(vec![(1, Some(12))]));
        assert_eq!(positions(&Json::from("six")), None);
        assert_eq!((date("31/12"), date("31/04"), date("1")), (Some((31, 12)), None, None));
        let line = competition::COMPETITION.iter().find(|f| f.key == "rules").unwrap();
        let left = misfits("competition", line, &Json::parse(r#"{"legs": 40, "tiebreaks": ["coin"]}"#).unwrap(), Lang::En);
        assert_eq!(left.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["legs", "tiebreaks.0"]);
    }
}
