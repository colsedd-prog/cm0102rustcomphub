//! The options of the box as packs (central/opcoes, written by tools/central/opcoes.py): every one is a file the game
//! takes without a word, without a database and with the one of a test copy of the game when there is one, and changes the values of
//! the table (central/opcoes.json) and nothing else.
use cm0102_central::database::Database;
use cm0102_central::json::Json;
use cm0102_central::lang::Lang;
use cm0102_central::library::LIBRARY;
use cm0102_central::pack::{key_of, original, whole};
use cm0102_central::validate::{validate, Level};
use cm0102_central::{rules, season};
use std::collections::HashSet;
use std::path::Path;

/// What a pack does not change: an exception of the original's gives way to a value of the player's (season.rs, `overlay`).
const GIVES_WAY: [&str; 2] = ["variants", "by_club_count"];

fn read(path: &Path) -> Json {
    Json::read(&std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))).unwrap()
}

#[test]
fn every_option_is_a_pack_the_game_takes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    // `CM_GATE_DATA`: a Data folder; else the one of the tree's own test copy
    let data = std::env::var_os("CM_GATE_DATA").map_or(root.join("jogo_testes").join("Data"), Into::into);
    let db = if data.is_dir() { Some(Database::open_in(&data, Lang::En).unwrap()) } else { None };
    println!("database: {}", if db.is_some() { "yes" } else { "none" });
    let table = read(&root.join("central").join("opcoes.json"));
    assert_eq!(std::fs::read_dir(root.join("central").join("opcoes")).unwrap().count(), table.arr().len(), "opcoes.py was not run");
    let mut wrong = Vec::new();
    // what is said of the library itself is not the pack's
    let library: Vec<(String, &Json)> = LIBRARY.iter().map(|(k, _)| (k.to_string(), original(k).unwrap())).collect();
    let of_the_library: Vec<(Option<&Database>, HashSet<(String, String, String)>)> = std::iter::once(None).chain(db.as_ref().map(Some))
        .map(|with| (with, validate(&library, &|_| true, with, Lang::En).into_iter().map(|f| (f.file, f.path, f.message)).collect())).collect();
    for option in table.arr() {
        let key = option.get("key").str().unwrap();
        let pack = read(&root.join("central").join("opcoes").join(format!("{key}.json")));
        assert_eq!((pack.get("id").str(), pack.get("inactive").arr()), (Some(key), option.get("inactive").arr()), "opcoes.py was not run");
        let given: Vec<(String, Json)> = pack.get("files").arr().iter().map(|f| (key_of(f).unwrap(), whole(f).into_owned())).collect();
        // the values: the original with those of the table, and what gives way to them
        let mut named = 0;
        for row in option.get("patch").arr() {
            for id in row.get("files").str().unwrap().split(' ') {
                named += 1;
                let library = original(id).unwrap_or_else(|| panic!("{key}: no file {id}"));
                let now = given.iter().find(|g| g.0 == id).map(|g| &g.1).unwrap_or_else(|| panic!("{key}: the pack has no {id}"));
                let mut said = library.clone();
                for (path, value) in row.get("set").members() {
                    assert!(said.set(path, value.clone()) && library.at(path) != value, "{key}: {id} {path} says nothing new");
                }
                let other: Vec<String> = season::changes(&said, now).into_iter().filter(|p| !GIVES_WAY.iter().any(|g| p == g || p.starts_with(&format!("{g}.")))).collect();
                if !other.is_empty() {
                    wrong.push(format!("{key}: {id} also changes {}", other.join(", ")));
                }
                let unread = if id.starts_with("nation:") || id == "world" { Vec::new() } else { rules::unread(library, now) }; // of a competition
                if !unread.is_empty() {
                    wrong.push(format!("{key}: {id}: the game does not read {}", unread.join(", ")));
                }
            }
        }
        assert_eq!(named, given.len(), "{key}: a file twice in the table, or one of the pack that it does not name");
        // the pack among the library's files, as the game looks at it before a career
        let mut all: Vec<(String, &Json)> = library.iter().map(|(k, doc)| (k.clone(), given.iter().find(|g| g.0 == *k).map_or(*doc, |g| &g.1))).collect();
        all.push((key.to_string(), &pack));
        for (with, before) in &of_the_library {
            for f in validate(&all, &|k| k == key || given.iter().any(|g| g.0 == k), *with, Lang::En) {
                if !before.contains(&(f.file.clone(), f.path.clone(), f.message.clone())) {
                    wrong.push(format!("{key}: {:?} {} {}: {}", f.level, f.file, f.path, f.message));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The examples and the packs of today (central/exemplos): the game takes every file of each, alone over the library.
#[test]
fn every_example_is_a_pack_the_game_takes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let data = std::env::var_os("CM_GATE_DATA").map_or(root.join("jogo_testes").join("Data"), Into::into);
    let db = if data.is_dir() { Some(Database::open_in(&data, Lang::En).unwrap()) } else { None };
    let mut wrong = Vec::new();
    for path in std::fs::read_dir(root.join("central").join("exemplos")).unwrap().map(|f| f.unwrap().path()) {
        let pack = read(&path);
        let given: Vec<(String, Json)> = pack.get("files").arr().iter().map(|f| (key_of(f).unwrap(), whole(f).into_owned())).collect();
        let below = LIBRARY.iter().filter(|(k, _)| given.iter().all(|g| g.0 != *k)).map(|(k, _)| (k.to_string(), original(k).unwrap()));
        let mut all: Vec<(String, &Json)> = given.iter().map(|g| (g.0.clone(), &g.1)).chain(below).collect();
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        all.push((name.clone(), &pack));
        for with in std::iter::once(None).chain(db.as_ref().map(Some)) {
            let found = validate(&all, &|k| k == name || given.iter().any(|g| g.0 == k), with, Lang::En);
            wrong.extend(found.into_iter().filter(|f| f.level == Level::Error).map(|f| format!("{name}: {} {}: {}", f.file, f.path, f.message)));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
