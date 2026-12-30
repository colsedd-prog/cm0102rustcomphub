//! Import and export: a competition, a nation or a pack, with the clubs this database does not have.

use super::changes::{add_option, place_of};
use super::project::{key_of, over_original, read_file, Area, Project};
use super::say::unreadable;
use crate::hub::json::{object, Json};
use crate::hub::lang::Lang;
use crate::hub::pack::{self, over_made, Unresolved};
use crate::hub::season::{changes, overlay};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// What to do with a club that was not found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Choice {
    /// Left as it came: the validation shows it.
    Keep,
    /// Another club of the database in its place.
    Club(i32),
    /// Taken out of the list.
    Leave,
}

/// A pack's name with the seasons it is for, when the name does not have them.
pub fn titled(label: &str, era: &str) -> String {
    if label.to_lowercase().contains(&era.to_lowercase()) { label.to_string() } else { format!("{label} {era}") }
}

/// A file read, before it is put in the project.
#[derive(Default)]
pub struct Import {
    pub label: String,
    pub era: String,
    pub files: Vec<(String, Json)>,
    /// The files that keep what the project's have besides.
    pub added: BTreeSet<String>,
    /// The files that are not wanted.
    pub without: BTreeSet<String>,
    pub missing: Vec<(Unresolved, Choice)>,
    /// The competitions the pack turns off.
    pub off: Vec<String>,
    /// Whether they are to be.
    pub turn_off: bool,
    /// The ready-made options of the pack itself: the key of the file each one was put in, and its name.
    pub options: Vec<(String, String)>,
    /// The names of the ones for no file there is.
    pub lost: Vec<String>,
    /// The files of the project that go out of it: the original's comes back, or nothing.
    pub gone: Vec<String>,
    /// The competitions of the files are on again, but for the ones the pack turns off.
    pub on: bool,
}

/// A file as it goes into the project, and whether it is added to the project's: one with only what it changes of the
/// original's is, and a whole one, as the ones that say what they are (`about`), takes the place. It goes over what the game
/// makes for the open database as it does when the folder is read.
pub(super) fn placed(p: &Project, key: &str, file: &Json) -> (Json, bool) {
    let e = p.entry(key);
    let original = pack::original(key);
    let made = p.fit.as_ref().and_then(|f| f.pack.get("files").arr().iter().find(|m| key_of(m).as_deref() == Some(key)));
    let fitted = made.and_then(|m| over_made(m, file));
    let file = fitted.as_ref().unwrap_or(file);
    let whole = over_original(original, file);
    match e.and_then(|e| e.now.as_ref()) {
        Some(now) if original.is_some() && !file.has("about") && !changes(&whole, file).is_empty() => (overlay(now, file), true),
        _ => (whole, false),
    }
}

/// Puts the options of a pack in the files they are for: where each one went, and the names of the ones without a place.
fn options_to_files(p: &Project, pack: &mut Json) -> (Vec<(String, String)>, Vec<String>) {
    let mut files = pack.get("files").arr().to_vec();
    let whole = |f: &Json| key_of(f).map(|k| (placed(p, &k, f).0, k));
    // the project's, with the pack's in place of them
    let mut all: BTreeMap<String, Json> = files.iter().filter_map(whole).map(|(f, k)| (k, f)).collect();
    let options = pack.get("presets").arr();
    if !options.is_empty() {
        p.files().for_each(|(k, f)| { all.entry(k.clone()).or_insert_with(|| f.clone()); });
    }
    let places: Vec<(String, &Json)> = all.iter().map(|(k, f)| (k.clone(), f)).collect();
    let name = |o: &Json| o.get("label").str().or(o.get("name").str()).unwrap_or("?").to_string();
    let lost = options.iter().filter(|o| place_of(o, &places).is_none()).map(name).collect();
    let options: Vec<(String, Json)> = options.iter().filter_map(|o| Some((place_of(o, &places)?, o.clone()))).collect();
    for (key, option) in &options {
        let file = all.get_mut(key).unwrap();
        add_option(file, option, true);
        match files.iter_mut().find(|f| key_of(f).as_ref() == Some(key)) {
            Some(f) => *f = file.clone(),
            None => files.push(file.clone()),
        }
    }
    if !options.is_empty() {
        pack.set("files", files);
    }
    (options.into_iter().map(|(k, o)| (k, name(&o))).collect(), lost)
}

pub fn read(p: &Project, path: &Path, lang: Lang) -> Result<Import, String> {
    of(p, read_file(path).map_err(|e| unreadable(&e, lang))?, lang)
}

/// A pack, or a file alone, as it goes into the project.
pub(super) fn of(p: &Project, mut pack: Json, lang: Lang) -> Result<Import, String> {
    let raw = pack.find("files").map_or(std::slice::from_ref(&pack), Json::arr);
    let added = raw.iter().filter_map(|f| key_of(f).filter(|k| placed(p, k, f).1)).collect();
    let (options, lost) = options_to_files(p, &mut pack);
    let off: Vec<String> = pack.get("inactive").arr().iter().filter_map(|i| i.str().map(str::to_string)).collect();
    let only_off = pack.get("format").str() == Some("cm0102-central") && !off.is_empty() && pack.get("files").arr().is_empty();
    let (mut files, missing) = if only_off { Default::default() } else { pack::import_in(&pack, p.db.as_ref(), lang)? };
    files.retain(|f| key_of(&f.1).is_some());
    for (key, f) in &mut files {
        *f = placed(p, key, f).0;
    }
    let text = |k: &str| pack.get(k).str().unwrap_or("").to_string();
    Ok(Import {
        label: text("label"),
        era: text("era"),
        files,
        added,
        without: BTreeSet::new(),
        missing: missing.into_iter().map(|m| (m, Choice::Keep)).collect(),
        off,
        turn_off: true,
        options,
        lost,
        gone: Vec::new(),
        on: false,
    })
}

/// Where a club for the place of one not found comes from: the nation of its file, which may come along with it, or the
/// continent; a guest, with the mark in the club or beside it, from anywhere.
pub fn area(p: &Project, files: &[(String, Json)], club: &Unresolved) -> Area {
    let of = |key: &str| files.iter().find(|f| f.0 == key).map(|f| &f.1);
    let guest = |f: &Json| [&club.path[..], club.path.trim_end_matches(".club")].iter().any(|at| f.at(at).get("guest").bool() == Some(true));
    let Some(file) = of(&club.file).filter(|f| !guest(f)) else { return Area::World };
    let nation = file.at("identity.nation").str().and_then(|n| of(&format!("nation:{n}")));
    p.area(nation.unwrap_or(file))
}

impl Import {
    /// Puts the files in the project, as one step of undo; their keys.
    pub fn put(mut self, p: &mut Project) -> Vec<String> {
        let mut gone = BTreeSet::new();
        // from the last to the first: taking a club out of a list moves the ones after it
        for (club, choice) in self.missing.iter().rev() {
            let Some((_, file)) = self.files.iter_mut().find(|f| f.0 == club.file) else { continue };
            let item = club.path.strip_suffix(".club").unwrap_or(&club.path);
            // a derby goes whole
            let item = item.rsplit_once('.').filter(|_| item.contains("derbies.")).map_or(item, |x| x.0);
            if gone.contains(&(&club.file, item)) {
                continue;
            }
            match choice {
                Choice::Keep => {}
                Choice::Leave => {
                    file.remove(item);
                    gone.insert((&club.file, item));
                }
                Choice::Club(id) => {
                    let Some(new) = p.db.as_ref().and_then(|db| db.club(*id)) else { continue };
                    let old = file.at(&club.path).clone();
                    let names: Vec<Json> = std::iter::once(club.name.as_str().into()).chain(old.get("aliases").arr().iter().cloned()).collect();
                    let mut c = object([("id", (new.id as i64).into()), ("name", new.name.as_str().into()), ("aliases", names.into())]);
                    old.members().iter().filter(|(k, _)| k != "db" && !c.has(k)).cloned().collect::<Vec<_>>().into_iter().for_each(|(k, v)| {
                        c.set(&k, v);
                    });
                    file.set(&club.path, c);
                }
            }
        }
        let mut files: Vec<(String, Option<Json>)> = self.files.into_iter().filter(|f| !self.without.contains(&f.0)).map(|(k, f)| (k, Some(f))).collect();
        let keys: Vec<String> = files.iter().map(|f| f.0.clone()).collect();
        let off = p.off().iter().filter(|k| !self.on || !keys.contains(k)).cloned().chain(self.off.into_iter().filter(|_| self.turn_off)).collect();
        files.extend(self.gone.into_iter().map(|k| (p.entry(&k).and_then(|e| e.original.as_ref().or(e.base()).cloned()), k)).map(|(f, k)| (k, f)));
        p.change(files, Some(off), "");
        keys
    }
}

/// A file as it goes to another person: the clubs with their IDs in this database.
pub fn export(p: &Project, key: &str) -> Option<Json> {
    let pack = pack::export("", "", &[p.file(key)?], p.db.as_ref());
    pack.get("files").arr().first().cloned()
}

pub fn export_pack(p: &Project, keys: &BTreeSet<String>, label: &str, era: &str) -> Json {
    let files: Vec<&Json> = keys.iter().filter_map(|k| p.file(k)).collect();
    let mut out = pack::export(label, era, &files, p.db.as_ref());
    let off: Vec<Json> = keys.iter().filter(|k| p.off().contains(*k)).map(|k| k.as_str().into()).collect();
    if !off.is_empty() {
        out.set("inactive", off);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::project::tests::{set, Folder};
    use super::super::wizard::tests::with_database;
    use super::*;

    #[test]
    fn a_pack_is_named_once() {
        for (label, era, said) in [("Modern England", "2026/27", "Modern England 2026/27"), ("Brasil Moderno", "moderno", "Brasil Moderno"), ("Modern Chile", "", "Modern Chile")] {
            assert_eq!(titled(label, era), said);
        }
    }

    #[test]
    fn out_and_in_again() {
        let f = Folder::new("exchange");
        let mut p = with_database(&f);
        p.edit("eng_prm", &[set("rules.bench", 9i64), set("entrants", vec![object([("clubs", vec![object([("name", "Alpha".into())]), object([("name", "Nowhere FC".into())]), object([("name", "Lost".into())]), object([("name", "Gone".into())])].into())])])]);
        p.turn("bra_reg_rio", false);
        let keys: BTreeSet<String> = ["eng_prm", "nation:eng", "bra_reg_rio"].iter().map(|k| k.to_string()).collect();
        let pack = export_pack(&p, &keys, "Modern England", "2026/27");
        assert_eq!((pack.get("label").str(), pack.get("era").str(), pack.get("files").arr().len()), (Some("Modern England"), Some("2026/27"), 3));
        assert_eq!(pack.at("inactive.0").str(), Some("bra_reg_rio"));
        let path = f.0.join("out.json");
        std::fs::write(&path, pack.text()).unwrap();

        let mut q = Project::open(&f.0);
        let mut i = read(&q, &path, Lang::En).unwrap();
        assert_eq!((i.label.as_str(), i.files.len(), i.missing.len()), ("Modern England", 3, 3));
        let alpha = q.db.as_ref().unwrap().clubs_named("Alpha")[0].id;
        assert_eq!(i.files.iter().find(|f| f.0 == "eng_prm").unwrap().1.at("entrants.0.clubs.0.id").int(), Some(alpha as i64));
        i.missing[0].1 = Choice::Club(alpha);
        i.missing[1].1 = Choice::Leave;
        i.without.insert("nation:eng".to_string());
        assert_eq!(i.put(&mut q), ["eng_prm", "bra_reg_rio"].iter().rev().map(|k| k.to_string()).collect::<Vec<_>>());
        let clubs = q.file("eng_prm").unwrap().at("entrants.0.clubs").clone();
        assert_eq!((clubs.arr().len(), clubs.at("1.aliases.0").str(), clubs.at("2.name").str()), (3, Some("Nowhere FC"), Some("Gone")));
        assert!(q.is_off("bra_reg_rio") && q.entry("nation:eng").unwrap().changed().eq(&false));
        q.undo();
        assert!(q.is_saved());

        // one file alone, whole: in the place of what was changed
        q.edit("eng_prm", &[set("rules.subs", 4i64)]);
        let put_in = |q: &Project| {
            let mut i = read(q, &path, Lang::En).unwrap();
            let file = i.files.remove(0).1;
            (["rules.bench", "rules.subs", "table.clubs"].map(|k| file.at(k).int()), i.added.len())
        };
        std::fs::write(&path, export(&p, "eng_prm").unwrap().text()).unwrap();
        assert_eq!(put_in(&q), ([Some(9), None, Some(20)], 0)); // (the substitutions are the nation's)
        // with only what it changes: added to it
        std::fs::write(&path, r#"{"format": "cm0102-central", "version": 2, "kind": "competition", "id": "eng_prm", "rules": {"bench": 8}}"#).unwrap();
        assert_eq!(put_in(&q), ([Some(8), Some(4), Some(20)], 1));
        q.undo();
        assert_eq!(put_in(&q).0, [Some(8), None, Some(20)]);
        std::fs::write(&path, "{}").unwrap();
        assert!(read(&q, &path, Lang::En).is_err());
        // a pack that only turns competitions off
        std::fs::write(&path, r#"{"format": "cm0102-central", "version": 2, "kind": "pack", "id": "x", "inactive": ["bra_reg_sp"]}"#).unwrap();
        let mut i = read(&q, &path, Lang::En).unwrap();
        i.turn_off = false;
        assert!(i.put(&mut q).is_empty() && !q.is_off("bra_reg_sp"), "the person may leave them on");
        assert!(read(&q, &path, Lang::En).unwrap().put(&mut q).is_empty() && q.is_off("bra_reg_sp"));
        // a pack with options: in a file of its own, and in one that only the game has
        let bench = |name: &str, target: &str, n: i64| format!(r#"{{"name": "{name}", "targets": ["{target}"], "patch": {{"rules": {{"bench": {n}}}}}}}"#);
        let text = format!(r#"{{"format": "cm0102-central", "version": 2, "kind": "pack", "id": "x", "files": [{{"format": "cm0102-central", "version": 2, "kind": "competition", "id": "eng_first", "rules": {{"subs": 5}}}}],
            "presets": [{}, {}, {}, {}]}}"#, bench("eight", "eng_fir*", 8), bench("six", "ita_ser_a", 6), bench("none", "nowhere", 1), bench("nine", "eng_*", 9));
        std::fs::write(&path, text).unwrap();
        let i = read(&q, &path, Lang::En).unwrap();
        let said: Vec<String> = i.options.iter().map(|(k, name)| format!("{k} {name}")).collect();
        assert_eq!((said.join(", ").as_str(), i.files.len(), &i.lost[..]), ("eng_first eight, ita_ser_a six, nation:eng nine", 3, &["none".to_string()][..]));
        i.put(&mut q);
        let options = |key: &str| q.file(key).unwrap().get("presets").arr().iter().filter_map(|o| o.get("name").str().map(str::to_string)).collect::<Vec<_>>();
        assert_eq!((q.file("eng_first").unwrap().at("rules.subs").int(), q.file("eng_first").unwrap().at("rules.legs").int()), (Some(5), Some(2)));
        assert!(options("eng_first").len() > 1 && options("eng_first").contains(&"eight".to_string()) && options("ita_ser_a").contains(&"six".to_string()) && options("nation:eng").contains(&"nine".to_string()));
    }

    #[test]
    fn where_another_club_comes_from() {
        let p = with_database(&Folder::new("areas"));
        let files = [
            ("nation:new", r#"{"kind": "nation", "id": "new", "identity": {"db": "Austria"}}"#),
            ("new_prm", r#"{"kind": "competition", "id": "new_prm", "identity": {"nation": "new"}, "entrants": [{"clubs": [{"name": "A"}, {"club": {"name": "B"}, "guest": true}]}]}"#),
        ].map(|f| (f.0.to_string(), Json::parse(f.1).unwrap()));
        let from = |path: &str| area(&p, &files, &Unresolved { file: "new_prm".to_string(), path: path.to_string(), name: String::new(), id: None });
        let austria = p.db.as_ref().unwrap().nation("Austria").unwrap().id;
        assert_eq!((from("entrants.0.clubs.0"), from("entrants.0.clubs.1.club")), (Area::Nation(austria), Area::World));
    }

    #[test]
    fn a_club_in_the_place_of_another() {
        let mut p = with_database(&Folder::new("another"));
        let alpha = p.db.as_ref().unwrap().clubs_named("Alpha")[0].id;
        let file = r#"{"id": "new_prm", "kind": "competition", "groups": {"derbies": [["A", "B"], ["C", "D"], ["E", "F"]], "tradition": [{"db": "G"}]},
            "entrants": [{"clubs": [{"club": {"name": "H"}, "slot": 2}, {"club": "I"}]}], "variants": [{"deductions": [{"club": "J", "points": -3}, {"club": "K", "points": -6}]}]}"#;
        let missing = [
            ("groups.derbies.0.0", Choice::Leave), ("groups.derbies.0.1", Choice::Leave), ("groups.derbies.1.0", Choice::Club(alpha)), ("groups.derbies.1.1", Choice::Leave),
            ("groups.derbies.2.1", Choice::Club(alpha)), ("groups.tradition.0", Choice::Club(alpha)), ("entrants.0.clubs.0.club", Choice::Club(alpha)), ("entrants.0.clubs.1.club", Choice::Leave),
            ("variants.0.deductions.0.club", Choice::Leave), ("variants.0.deductions.1.club", Choice::Club(alpha)),
        ];
        let missing = missing.iter().map(|m| (Unresolved { file: "new_prm".to_string(), path: m.0.to_string(), name: "Old".to_string(), id: None }, m.1)).collect();
        let files = vec![("new_prm".to_string(), Json::parse(file).unwrap())];
        Import { label: String::new(), era: String::new(), files, added: BTreeSet::new(), without: BTreeSet::new(), missing, off: Vec::new(), turn_off: true, options: Vec::new(), lost: Vec::new(), gone: Vec::new(), on: false }.put(&mut p);
        let (file, new) = (p.file("new_prm").unwrap(), format!(r#"{{"id": {alpha}, "name": "Alpha", "aliases": ["Old"]}}"#));
        for (path, now) in [
            ("groups.derbies", format!(r#"[["E", {new}]]"#)), ("groups.tradition", format!("[{new}]")), ("entrants.0.clubs", format!(r#"[{{"club": {new}, "slot": 2}}]"#)),
            ("variants.0.deductions", format!(r#"[{{"club": {new}, "points": -6}}]"#)),
        ] {
            assert_eq!(file.at(path), &Json::parse(&now).unwrap(), "{path}");
        }
    }
}
