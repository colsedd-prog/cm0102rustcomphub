//! The menus of competitions (docs/COMPETITION_FILES.md §8.5) as a person lays them out: what the game lists
//! in each one, the tree made of it, what is done to its rows, and the menu that comes out, by the rules of the game
//! (`menu`, in `central-base`).
//!
//! A menu goes by its name: `main`, the one with all the others; one of the competitions between nations ("uefa"); or a
//! nation's, by the key of its file ("nation:bra"). A row goes by its place: the numbers that lead to it from the top of
//! the tree. A gap between two rows goes by the place of the row after it.

use super::project::{is_comp, Project, CONTINENTS, WORLD};
use super::tree::{cited, fold};
use crate::hub::database::short_of;
use crate::hub::json::{object, Json};
use crate::hub::lang::{pick, Lang};
use crate::hub::menu::{self, Row, BETWEEN, LINE, MAIN, MOST, ROOM};
use crate::hub::pack::original;
use crate::hub::schema::words::{CONFEDERATIONS, CONTINENTS as WORDS};
use crate::hub::schema::{self, Kind};
use std::cell::Cell;
use std::collections::BTreeSet;

pub type Place = Vec<usize>;

/// What the game writes for the menus between nations, in the order of `BETWEEN`.
const SHOWN: [(&str, &str); BETWEEN.len()] = [
    ("World Cup", "Mundial"), ("International", "Internacionais"), ("Worldwide Club", "Internacionais-Clubes"), ("European", "Europeias"), ("South American", "Sul Americanas"),
    ("North American", "Norte Americanas"), ("Asian", "Asiáticas"), ("African", "Africanas"), ("Oceanic", "Oceânicas"),
];

/// One of the things the game lists in a menu.
#[derive(Clone, Debug, PartialEq)]
pub struct Listed {
    /// As a row names it: a competition, a nation or a menu between nations.
    pub id: String,
    /// What the menu shows for it, when its row has no text of its own.
    pub name: String,
    /// Its name in the rest of the editor.
    pub whole: String,
}

/// A row of a menu as the game draws it.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub text: String,
    pub what: What,
    /// Its row in the tree; none for what comes after the tree and for what the game puts there.
    pub at: Option<Place>,
    /// The menu it opens.
    pub inside: Vec<Shown>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Line,
    /// One of the things listed.
    One(String),
    /// A submenu of the tree.
    Menu,
    /// The rest of a long menu, or half of the nations.
    More,
    /// The awards and the rankings.
    Own,
}

/// A step of a row, for who does not drag it: among the ones beside it, into a submenu beside it, out of its own.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Step {
    Up,
    Down,
    In,
    Out,
}

// -------------------------------------------------------------------------------------------------------- which menu

/// The file a menu is in, and its place there.
fn home(menu: &str) -> (&str, String) {
    if menu.starts_with("nation:") { (menu, "menu".to_string()) } else { (WORLD, format!("menus.{menu}")) }
}

/// The menu of a place of a file, and the row: "menu.2.items.0" of a nation's, "menus.main.3" of the world's.
pub fn of_path(key: &str, path: &str) -> Option<(String, Place)> {
    let mut parts = path.split('.');
    let menu = match parts.next()? {
        "menu" => key.to_string(),
        "menus" => parts.next().unwrap_or(MAIN).to_string(),
        _ => return None,
    };
    Some((menu, parts.filter_map(|k| k.parse().ok()).collect()))
}

/// The tree of a menu; without rows, the game's own order holds.
pub fn tree<'a>(p: &'a Project, menu: &str) -> &'a [Json] {
    let (key, path) = home(menu);
    p.file(key).map_or(&[], |f| f.at(&path).arr())
}

/// Puts a tree in its file, in one step of undo; one without rows gives the game's own order back. Changes with the same
/// `tag`, one right after the other, are one step.
pub fn set(p: &mut Project, menu: &str, tree: Vec<Json>, tag: &str) {
    let (key, path) = home(menu);
    let Some(mut file) = p.file(key).cloned() else { return };
    if tree.is_empty() {
        file.remove(&path);
        if file.get("menus").members().is_empty() {
            file.remove("menus");
        }
    } else {
        file.set(&path, tree);
    }
    p.change(vec![(key.to_string(), Some(file))], None, tag);
}

/// Every menu with a tree.
pub fn laid_out(p: &Project) -> Vec<(String, Json)> {
    let of = |(key, f): (&String, &Json)| match key.as_str() {
        WORLD => f.get("menus").members().to_vec(),
        _ => vec![(key.clone(), f.get("menu").clone())],
    };
    p.files().filter(|(k, _)| !is_comp(k)).flat_map(of).filter(|m| !m.1.arr().is_empty()).collect()
}

/// The menu that is not in one of the two as it is in the other.
pub fn changed(before: &[(String, Json)], after: &[(String, Json)]) -> Option<String> {
    let differs = |a: &[(String, Json)], b: &[(String, Json)]| a.iter().find(|m| !b.contains(m)).map(|m| m.0.clone());
    differs(before, after).or_else(|| differs(after, before))
}

/// The name of a menu between nations for a person: "Europe".
fn between_name(menu: &str, lang: Lang) -> &'static str {
    let Kind::Group(fields) = schema::nation::MENUS.kind else { return "" };
    fields.iter().find(|f| f.key == menu).map_or("", |f| f.label(lang))
}

/// The menus there are, each with its name: the whole one, the ones between nations, the nations'.
pub fn menus(p: &Project, lang: Lang) -> Vec<(String, String)> {
    let main = (MAIN.to_string(), pick(lang, "The whole Competitions menu", "O menu Competições inteiro").to_string());
    let name = |l: Listed| if BETWEEN.contains(&l.id.as_str()) { (between_name(&l.id, lang).to_string(), l.id) } else { (l.whole, format!("nation:{}", l.id)) };
    std::iter::once(main).chain(listed(p, MAIN, lang).into_iter().map(|l| { let (name, menu) = name(l); (menu, name) })).collect()
}

/// The menu that a row of the whole one opens.
pub fn opens(id: &str) -> String {
    if BETWEEN.contains(&id) { id.to_string() } else { format!("nation:{id}") }
}

// ------------------------------------------------------------------------------------------------- what the game lists

/// The name of a competition in the menus: its short one in the database; of a new one, in its file.
fn comp_name(p: &Project, key: &str, lang: Lang) -> String {
    let Some(file) = p.file(key) else { return key.to_string() };
    let here = p.db.as_ref().and_then(|db| db.comp(Project::names(file)).map(|c| db.shown_comp(c, lang).to_string()));
    let new = |k: &str| file.get("new_competition").get(k).str().filter(|n| !n.is_empty());
    here.or_else(|| new("short_name").or(new("name")).map(short_of)).unwrap_or_else(|| p.name(key))
}

/// The name of a nation there: the one of the database, in the language of the game.
fn nation_name(p: &Project, key: &str, lang: Lang) -> String {
    let here = |file: &Json| p.db.as_ref().and_then(|db| Project::names(file).find_map(|n| db.nation(n)).map(|n| db.shown_nation(n, lang).to_string()));
    p.file(key).and_then(here).unwrap_or_else(|| p.name(key))
}

/// What a menu shows for something a row names, listed or not.
pub fn name_of(p: &Project, menu: &str, id: &str, lang: Lang) -> String {
    match BETWEEN.iter().position(|b| *b == id).filter(|_| menu == MAIN) {
        Some(k) => pick(lang, SHOWN[k].0, SHOWN[k].1).to_string(),
        None if menu == MAIN => nation_name(p, &format!("nation:{id}"), lang),
        None => comp_name(p, id, lang),
    }
}

/// The row of the original's table of the world for a menu between nations; null for Africa's, which the game does not have.
fn row_of_world(menu: &str) -> &'static Json {
    let rows = original(WORLD).map_or(&Json::Null, |w| w.get("key_rows"));
    let place = BETWEEN.iter().position(|b| *b == menu);
    let continent = CONFEDERATIONS.iter().position(|c| c.0 == menu).map(|i| CONTINENTS[i]);
    let is = |k: usize, r: &Json| if place < Some(3) { Some(k) == place } else { continent.is_some() && r.at("continent.db").str() == continent };
    rows.arr().iter().enumerate().find(|(k, r)| is(*k, r)).map_or(&Json::Null, |r| r.1)
}

/// What the game lists in a menu, in its order: a tree that does not name one of them has it at the end.
pub fn listed(p: &Project, menu: &str, lang: Lang) -> Vec<Listed> {
    if menu == MAIN {
        return whole_menu(p, lang);
    }
    let nation = menu.strip_prefix("nation:");
    let rows = match nation {
        Some(_) => original(menu).map_or(&Json::Null, |f| f.get("competitions")),
        None => row_of_world(menu).get("competitions"),
    };
    let mut ids: Vec<&str> = rows.arr().iter().filter_map(|c| c.get("id").str()).collect();
    // the new ones come after, the leagues first, from the top; a new nation has the ones its file lists
    let own = p.file(menu).filter(|_| original(menu).is_none()).map(|f| f.get("competitions").arr().iter().filter_map(cited).collect::<Vec<_>>());
    let new = |(key, f): &(&String, &Json)| is_comp(key) && original(key).is_none() && match nation {
        Some(n) => own.as_ref().map_or(f.at("identity.nation").str() == Some(n), |ids| ids.contains(&key.as_str())),
        // one of a continent whose menu the game does not have goes with the clubs of the world
        None => f.at("identity.nation").is_null() && f.at("class.type").str() != Some("league")
            && f.at("identity.confederation").str().filter(|c| !row_of_world(c).is_null()).unwrap_or("world_clubs") == menu,
    };
    let mut more: Vec<_> = p.files().filter(new).map(|(key, f)| {
        ((f.at("class.type").str() != Some("league"), !f.at("rules.league_above").is_null(), f.at("identity.tier").int().unwrap_or(i64::MAX)), key.as_str())
    }).collect();
    more.sort();
    ids.extend(more.into_iter().map(|m| m.1));
    ids.retain(|id| p.file(id).is_some() && !p.is_off(id) && !p.is_absent(id));
    ids.into_iter().map(|id| Listed { id: id.to_string(), name: comp_name(p, id, lang), whole: p.name(id) }).collect()
}

/// The menus of the whole one: the world's, the continents' and the nations', each part by name.
fn whole_menu(p: &Project, lang: Lang) -> Vec<Listed> {
    let one = |id: &str, whole: String| Listed { id: id.to_string(), name: name_of(p, MAIN, id, lang), whole };
    let mut between: Vec<(usize, &str)> = BETWEEN.iter().copied().enumerate().filter(|(_, b)| !listed(p, b, lang).is_empty()).collect();
    between.sort_by_key(|(k, b)| (*k > 2).then(|| fold(between_name(b, lang))));
    let here = |key: &&String| p.db.is_none() || p.nation_id(key).is_some();
    let nations = p.files().map(|x| x.0).filter(|k| k.starts_with("nation:")).filter(here).filter(|k| !listed(p, k, lang).is_empty());
    let mut nations: Vec<Listed> = nations.map(|k| one(&k["nation:".len()..], p.name(k))).collect();
    nations.sort_by_key(|n| fold(&n.name));
    between.into_iter().map(|(_, b)| one(b, between_name(b, lang).to_string())).chain(nations).collect()
}

/// Why the game does not show a row, one that names nothing it lists or a submenu with nothing to show.
pub fn why_not(p: &Project, menu: &str, row: &Json, lang: Lang) -> &'static str {
    let id = menu::named(row).str().unwrap_or("");
    let main = menu == MAIN;
    let key = if main { opens(id) } else { id.to_string() };
    let known = p.file(&key).is_some() || main && BETWEEN.contains(&id);
    match () {
        _ if is_menu(row) => pick(lang, "empty: the game does not show it", "vazio: o jogo não o mostra"),
        _ if id.is_empty() => pick(lang, "it does not say what it shows", "não diz o que mostra"),
        _ if !known => pick(lang, "there is no file of this name", "não há arquivo com este nome"),
        _ if main && (key == id || p.db.is_none() || p.nation_id(&key).is_some()) => pick(lang, "the game has nothing in this menu", "o jogo não tem nada neste menu"),
        _ if !main && p.is_off(&key) => pick(lang, "off", "desligada"),
        _ if main || p.is_absent(&key) => pick(lang, "this database does not have it", "esta base não tem"),
        _ => pick(lang, "of another place: it does not show here", "de outro lugar: não aparece aqui"),
    }
}

// -------------------------------------------------------------------------------------------------- the rows of a tree

pub fn is_menu(row: &Json) -> bool {
    row.has("items")
}

/// The rows of a submenu; without a place, the ones of the top.
fn rows_in<'a>(tree: &'a [Json], up: &[usize]) -> Option<&'a [Json]> {
    up.iter().try_fold(tree, |rows, k| Some(rows.get(*k)?.get("items").arr()))
}

fn rows_mut<'a>(tree: &'a mut Vec<Json>, up: &[usize]) -> Option<&'a mut Vec<Json>> {
    up.iter().try_fold(tree, |rows, k| rows.get_mut(*k)?.at_mut("items")?.arr_mut())
}

pub fn row<'a>(tree: &'a [Json], at: &[usize]) -> Option<&'a Json> {
    let (last, up) = at.split_last()?;
    rows_in(tree, up)?.get(*last)
}

/// The tree with a row put in a gap.
pub fn with(tree: &[Json], gap: &[usize], row: Json) -> Vec<Json> {
    let mut out = tree.to_vec();
    if let Some((rows, last)) = gap.split_last().and_then(|(last, up)| Some((rows_mut(&mut out, up)?, *last))) {
        rows.insert(last.min(rows.len()), row);
    }
    out
}

/// The tree with another row in the place of one.
pub fn replaced(tree: &[Json], at: &[usize], row: Json) -> Vec<Json> {
    let mut out = tree.to_vec();
    if let Some(old) = at.split_last().and_then(|(last, up)| rows_mut(&mut out, up)?.get_mut(*last)) {
        *old = row;
    }
    out
}

/// The tree without a row. The rows of a submenu take its place with `keep`; else they go with it.
pub fn without(tree: &[Json], at: &[usize], keep: bool) -> Vec<Json> {
    let mut out = tree.to_vec();
    if let Some((rows, last)) = at.split_last().and_then(|(last, up)| Some((rows_mut(&mut out, up)?, *last))).filter(|(rows, last)| *last < rows.len()) {
        let row = rows.remove(last);
        if keep {
            rows.splice(last..last, row.get("items").arr().to_vec());
        }
    }
    out
}

/// The tree with a row taken to a gap, and the place it has there; none for a submenu into itself.
pub fn moved(tree: &[Json], from: &[usize], gap: &[usize]) -> Option<(Vec<Json>, Place)> {
    let (last, up) = from.split_last()?;
    let row = row(tree, from).filter(|_| !(gap.len() > from.len() && gap.starts_with(from)))?;
    let mut to = gap.to_vec();
    // without the row, the ones after it are one up
    if to.starts_with(up) && to.len() > up.len() && to[up.len()] > *last {
        to[up.len()] -= 1;
    }
    Some((with(&without(tree, from, false), &to, row.clone()), to))
}

/// The gap a step takes a row to; none when there is nowhere to go.
pub fn gap(tree: &[Json], at: &[usize], step: Step) -> Option<Place> {
    let (last, up) = at.split_last()?;
    let rows = rows_in(tree, up)?;
    let beside = |more: &[usize]| Some([up, more].concat());
    let menu = |k: usize| rows.get(k).filter(|r| is_menu(r)).map(|r| r.get("items").arr().len());
    match step {
        Step::Up => beside(&[last.checked_sub(1)?]),
        Step::Down if last + 1 < rows.len() => beside(&[last + 2]),
        Step::Down => None,
        // the submenu above it, at the end; or the one below, at the start
        Step::In => match last.checked_sub(1).and_then(|k| Some((k, menu(k)?))) {
            Some((k, end)) => beside(&[k, end]),
            None => menu(last + 1).and_then(|_| beside(&[last + 1, 0])),
        },
        Step::Out => up.split_last().map(|(k, up)| [up, &[k + 1]].concat()),
    }
}

/// The texts of a row, in Portuguese and in English: the second one is empty when one is for both.
pub fn texts(row: &Json) -> [String; 2] {
    let v = row.get(if is_menu(row) { "menu" } else { "label" });
    match v.str() {
        Some(one) => [one.to_string(), String::new()],
        None => ["pt", "en"].map(|l| v.get(l).str().unwrap_or("").to_string()),
    }
}

/// The row of a menu with a member put in it, or taken out for a null; one with nothing but what it names is its id alone.
fn with_member(row: &Json, menu: &str, member: &str, v: Json) -> Json {
    let mut out = match row.str() {
        Some(id) => object([(if menu != MAIN { "comp" } else if BETWEEN.contains(&id) { "group" } else { "nation" }, id.into())]),
        None => row.clone(),
    };
    if v.is_null() { _ = out.remove(member) } else { _ = out.set(member, v) }
    match out.members() {
        [(_, id)] if id.str().is_some() => id.clone(),
        _ => out,
    }
}

/// The row with other texts; without any, a competition goes by its own name again.
pub fn renamed(row: &Json, menu: &str, [pt, en]: [&str; 2]) -> Json {
    let v = match (pt, en) {
        ("", "") => Json::Null,
        (one, "") => one.into(),
        ("", _) => object([("en", en.into())]),
        _ => object([("pt", pt.into()), ("en", en.into())]),
    };
    with_member(row, menu, if is_menu(row) { "menu" } else { "label" }, v)
}

pub fn is_hidden(row: &Json) -> bool {
    row.get("hidden").bool() == Some(true)
}

pub fn hidden(row: &Json, menu: &str, on: bool) -> Json {
    with_member(row, menu, "hidden", if on { true.into() } else { Json::Null })
}

/// A submenu with these rows: its name in one text, or in the two languages.
pub fn submenu(name: Json, rows: Vec<Json>) -> Json {
    object([("menu", name), ("items", rows.into())])
}

/// The tree without the rows of some competitions, and without the submenus that are left with none.
pub fn without_comps(tree: &[Json], gone: &dyn Fn(&str) -> bool) -> Vec<Json> {
    let mut out: Vec<Json> = tree.iter().filter_map(|row| match is_menu(row) {
        true => {
            let items = without_comps(row.get("items").arr(), gone);
            let mut row = row.clone();
            let some = items.iter().any(|r| r.str() != Some(LINE));
            row.set("items", items);
            some.then_some(row)
        }
        false => (!menu::named(row).str().is_some_and(gone)).then(|| row.clone()),
    }).collect();
    // a line at an end, or two of them, is of what is gone
    let line = |r: &Json| r.str() == Some(LINE);
    out.dedup_by(|a, b| line(a) && line(b));
    while out.last().is_some_and(line) {
        out.pop();
    }
    if out.first().is_some_and(line) {
        out.remove(0);
    }
    out
}

/// Every row that names something, with its place, in the order the game reads them.
fn named_in<'a>(tree: &'a [Json], up: &mut Place, out: &mut Vec<(Place, &'a str)>) {
    for (k, row) in tree.iter().enumerate().filter(|(_, r)| r.str() != Some(LINE)) {
        up.push(k);
        if is_menu(row) { named_in(row.get("items").arr(), up, out) } else { out.push((up.clone(), menu::named(row).str().unwrap_or(""))) }
        up.pop();
    }
}


/// What comes after the tree: the things listed that it does not name, not even to hide them.
pub fn outside<'l>(tree: &[Json], all: &'l [Listed]) -> Vec<&'l Listed> {
    let mut named = Vec::new();
    named_in(tree, &mut Vec::new(), &mut named);
    let named: BTreeSet<&str> = named.into_iter().map(|n| n.1).collect();
    all.iter().filter(|l| !named.contains(l.id.as_str())).collect()
}

// -------------------------------------------------------------------------------------------------- a tree to start from

/// The game's list as a tree, to be arranged; the whole menu and a nation's in groups too, by what the files say of each one.
pub fn filled(p: &Project, menu: &str, groups: bool, lang: Lang) -> Vec<Json> {
    let all = listed(p, menu, lang);
    let ids = |of: Vec<&Listed>| of.into_iter().map(|l| Json::from(l.id.as_str())).collect::<Vec<_>>();
    if !groups || menu != MAIN && !menu.starts_with("nation:") {
        return ids(all.iter().collect());
    }
    let mut out = Vec::new();
    // a line below what stays in sight; then a submenu for each kind, but for a single one
    let mut put = |rows: Vec<Json>, name: Option<(&str, &str)>| match (name, rows.len()) {
        (_, 0) => {}
        (None, _) => out.extend(rows.into_iter().chain([LINE.into()])),
        (Some(_), 1) => out.extend(rows),
        (Some((en, pt)), _) => out.push(submenu(object([("pt", pt.into()), ("en", en.into())]), rows)),
    };
    if menu == MAIN {
        let continent = |l: &Listed| {
            let own = p.file(&opens(&l.id)).map(|f| f.at("identity.continent"));
            let of_db = || p.db.as_ref().and_then(|db| db.continents.iter().find(|c| Some(c.0) == p.nation_id(&opens(&l.id)).map(|n| db.continent_of(n))));
            match CONFEDERATIONS.iter().position(|c| c.0 == l.id) {
                Some(i) => Some(i),
                None => WORDS.iter().position(|w| own.and_then(Json::str) == Some(w.0)).map(|i| i + 1).or_else(|| of_db().and_then(|c| CONTINENTS.iter().position(|x| *x == c.1))),
            }
        };
        put(ids(all.iter().filter(|l| continent(l).is_none()).collect()), None);
        for (i, w) in WORDS.iter().enumerate() {
            put(ids(all.iter().filter(|l| continent(l) == Some(i + 1)).collect()), Some((w.1, w.2)));
        }
    } else {
        let is = |l: &Listed, kind: Group| p.file(&l.id).map_or(Group::Cup, group_of) == kind;
        let of = |kind: Group| all.iter().filter(|l| is(l, kind)).collect::<Vec<_>>();
        put(ids(of(Group::League)), None);
        put(ids(of(Group::Cup)), Some(("Cups", "Copas")));
        put(by_ladder(p, of(Group::State)), Some(("State championships", "Estaduais")));
        put(ids(of(Group::Youth)), Some(("Youth", "Base")));
    }
    if out.last().and_then(Json::str) == Some(LINE) {
        out.pop();
    }
    out
}

#[derive(Clone, Copy, PartialEq)]
pub enum Group {
    League,
    Cup,
    State,
    Youth,
}

/// What a competition is by its file. Only its names say that one is of young players.
pub fn group_of(file: &Json) -> Group {
    let new = file.get("new_competition");
    let names = Project::names(file).chain(["name", "short_name"].iter().filter_map(|k| new.get(k).str())).map(fold).collect::<Vec<_>>().join(" ");
    let words: Vec<&str> = names.split(|c: char| !c.is_alphanumeric()).collect();
    let age = |w: &str| w.parse::<u8>().is_ok_and(|n| (13..=23).contains(&n));
    let young = words.windows(2).any(|w| ["sub", "u", "under"].contains(&w[0]) && age(w[1])) || words.iter().any(|w| w.strip_prefix('u').or(w.strip_prefix("sub")).is_some_and(age) || ["youth", "junior", "juniors", "juniores"].contains(w));
    match () {
        _ if young => Group::Youth,
        _ if file.at("identity.roles").arr().iter().any(|r| r.str() == Some("nation.state_league")) => Group::State,
        _ if file.at("class.type").str() == Some("league") => Group::League,
        _ => Group::Cup,
    }
}

/// The leagues of the states: the divisions of one state go together, in a submenu with the name of the first.
fn by_ladder(p: &Project, states: Vec<&Listed>) -> Vec<Json> {
    let above = |id: &str| p.file(id).and_then(|f| cited(f.at("rules.league_above"))).and_then(|up| states.iter().find(|l| l.id == up));
    let top = |l: &Listed| (0..states.len()).try_fold(l.id.as_str(), |id, _| above(id).map(|up| up.id.as_str()).ok_or(id)).unwrap_or_else(|id| id).to_string();
    let depth = |l: &Listed| std::iter::successors(Some(l.id.as_str()), |id| above(id).map(|up| up.id.as_str())).take(states.len()).count();
    let firsts = states.iter().filter(|l| top(l) == l.id);
    firsts.map(|first| {
        let mut all: Vec<&&Listed> = states.iter().filter(|l| top(l) == first.id).collect();
        all.sort_by_key(|l| depth(l));
        match all[..] {
            [one] => one.id.as_str().into(),
            _ => submenu(first.name.as_str().into(), all.iter().map(|l| l.id.as_str().into()).collect()),
        }
    }).collect()
}

// ----------------------------------------------------------------------------------------------------- what comes out

/// The menu as the game draws it: the tree, what it does not name, and what the game puts at the end. The rows of the whole
/// menu open the others.
pub fn shown(p: &Project, menu: &str, lang: Lang) -> Vec<Shown> {
    let (tree, all) = (tree(p, menu), listed(p, menu, lang));
    let mut rows = rows_shown(tree, &all, lang);
    if menu == MAIN {
        open_menus(p, &mut rows, lang);
        if tree.is_empty() {
            rows = in_two(rows, lang);
        }
    }
    let mut out = in_pages(rows, (MOST, MOST));
    out.extend(own_rows(p, menu, lang));
    out
}

fn open_menus(p: &Project, rows: &mut [Shown], lang: Lang) {
    for r in rows {
        match &r.what {
            What::One(id) => r.inside = without_places(shown(p, &opens(id), lang)),
            _ => open_menus(p, &mut r.inside, lang),
        }
    }
}

/// The rows of another menu: they are not in this tree.
fn without_places(rows: Vec<Shown>) -> Vec<Shown> {
    rows.into_iter().map(|r| Shown { at: None, inside: without_places(r.inside), ..r }).collect()
}

/// The rows by the game's own rules (`menu::rows`), each with its place in the tree, and then what the tree does not name.
fn rows_shown(tree: &[Json], all: &[Listed], lang: Lang) -> Vec<Shown> {
    let mut named = Vec::new();
    named_in(tree, &mut Vec::new(), &mut named);
    let named: Vec<(Place, Option<&Listed>)> = named.into_iter().map(|(at, id)| (at, all.iter().find(|l| l.id == id))).collect();
    // each row stands for itself in the list the rules go by, so that what comes out says which one it was
    let next = Cell::new(0);
    let find = |_: &Json| {
        let k = next.replace(next.get() + 1);
        named.get(k).filter(|n| n.1.is_some()).map(|_| k)
    };
    let mut rows = menu::rows(tree, named.len(), lang, &find);
    // the ones that name nothing listed were put at the end
    rows.truncate(rows.len() - named.iter().filter(|n| n.1.is_none()).count());
    let one = |l: &Listed, text: Option<String>, at: Option<Place>| Shown { text: text.unwrap_or_else(|| l.name.clone()), what: What::One(l.id.clone()), at, inside: Vec::new() };
    fn placed(rows: Vec<Row>, depth: usize, of: &dyn Fn(usize, Option<String>) -> Shown) -> Vec<Shown> {
        rows.into_iter().map(|r| match r {
            Row::One(k, text) => of(k, text),
            Row::Line => Shown { text: String::new(), what: What::Line, at: None, inside: Vec::new() },
            Row::Menu(text, inside) => {
                // a submenu that shows has a row that does
                let inside = placed(inside, depth + 1, of);
                let at = inside.iter().find_map(|r| r.at.as_ref()).map(|at| at[..=depth].to_vec());
                Shown { text, what: What::Menu, at, inside }
            }
        }).collect()
    }
    let mut out = placed(rows, 0, &|k, text| {
        let (at, l) = &named[k];
        l.map_or_else(|| unreachable!("a row that names nothing"), |l| one(l, text, Some(at.clone())))
    });
    out.extend(outside(tree, all).into_iter().map(|l| one(l, None, None)));
    out
}

fn more(text: String, inside: Vec<Shown>) -> Shown {
    Shown { text, what: What::More, at: None, inside }
}

/// A menu with more rows than there is room for goes on in one more, to its side, as in the game (`central_menu::level`):
/// `whole` rows are left as they are, more than that are cut at `cut`.
fn in_pages(mut rows: Vec<Shown>, (whole, cut): (usize, usize)) -> Vec<Shown> {
    const INSIDE: (usize, usize) = (ROOM, ROOM - 1);
    let rest = if rows.len() > whole { rows.split_off(cut) } else { Vec::new() };
    // (the menus of the nations are in pages already)
    let paged = |r: Shown| if r.what == What::Menu { Shown { inside: in_pages(r.inside, INSIDE), ..r } } else { r };
    let mut out: Vec<Shown> = rows.into_iter().map(paged).collect();
    if !rest.is_empty() {
        out.push(more("...".to_string(), in_pages(rest, INSIDE)));
    }
    out
}

/// The game's own whole menu: more than 16 nations go in two halves, by the first letter.
fn in_two(rows: Vec<Shown>, lang: Lang) -> Vec<Shown> {
    let (mut out, nations): (Vec<Shown>, Vec<Shown>) = rows.into_iter().partition(|r| matches!(&r.what, What::One(id) if BETWEEN.contains(&id.as_str())));
    if nations.len() <= 16 {
        out.extend(nations);
        return out;
    }
    let first = |r: &Shown| fold(&r.text).to_uppercase().chars().next().unwrap_or('A');
    let letter = first(&nations[nations.len().div_ceil(2) - 1]);
    let (one, other): (Vec<Shown>, Vec<Shown>) = nations.into_iter().partition(|r| first(r) <= letter);
    let word = pick(lang, "Nations", "Países");
    let next = char::from_u32(letter as u32 + 1).unwrap_or('Z');
    out.extend([(format!("{word} A-{letter}"), one), (format!("{word} {next}-Z"), other)].into_iter().filter(|h| !h.1.is_empty()).map(|(text, inside)| more(text, inside)));
    out
}

/// What the game puts after everything: the awards, and the rankings of the world and of Europe.
fn own_rows(p: &Project, menu: &str, lang: Lang) -> Vec<Shown> {
    let ranking = match menu {
        "world_cup" | "international" => pick(lang, "FIFA Rankings", "Ranking FIFA"),
        "uefa" => pick(lang, "UEFA Coefficients", "Coeficientes UEFA"),
        _ => "",
    };
    let of_nation = menu.starts_with("nation:") && p.db.as_ref().is_none_or(|db| p.nation_id(menu).is_some_and(|n| db.awards.iter().any(|a| a.nation == n)));
    if ranking.is_empty() && !of_nation {
        return Vec::new();
    }
    let row = |text: &str, what: What| Shown { text: text.to_string(), what, at: None, inside: Vec::new() };
    let texts = [pick(lang, "Awards", "Prêmios"), ranking];
    std::iter::once(row("", What::Line)).chain(texts.into_iter().filter(|t| !t.is_empty()).map(|t| row(t, What::Own))).collect()
}

#[cfg(test)]
mod tests {
    use super::super::project::tests::Folder;
    use super::super::project::Status;
    use super::*;
    use crate::hub::validate::Level;

    fn parse(text: &str) -> Vec<Json> {
        Json::parse(text).unwrap().arr().to_vec()
    }

    /// A tree in a line: "a", "-", "Name[...]", "(a)" for one that is hidden, "a=Text" for one with a text.
    fn line(tree: &[Json]) -> String {
        tree.iter().map(|r| match r.str() {
            Some(id) => id.to_string(),
            None if is_menu(r) => format!("{}[{}]", texts(r).join("/").trim_end_matches('/'), line(r.get("items").arr())),
            None => {
                let text = format!("{}={}", menu::named(r).str().unwrap_or("?"), texts(r).join("/").trim_end_matches('/'));
                let text = text.trim_end_matches('=').to_string();
                if is_hidden(r) { format!("({text})") } else { text }
            }
        }).collect::<Vec<_>>().join(" ")
    }

    /// What the game draws, in a line: a submenu with what it opens.
    fn drawn(rows: &[Shown]) -> String {
        rows.iter().map(|r| match r.what {
            What::Line => "-".to_string(),
            _ if r.inside.is_empty() => r.text.clone(),
            _ => format!("{}[{}]", r.text, drawn(&r.inside)),
        }).collect::<Vec<_>>().join(", ")
    }

    const TREE: &str = r#"["a", {"menu": "M", "items": ["b", {"menu": "N", "items": ["c"]}]}, "-", "d"]"#;

    #[test]
    fn a_row_goes_to_a_gap() {
        let tree = parse(TREE);
        let to = |from: &[usize], gap: &[usize]| moved(&tree, from, gap).map(|(t, at)| (line(&t), at));
        let is = |from: &[usize], gap: &[usize], text: &str, at: &[usize]| assert_eq!(to(from, gap), Some((text.to_string(), at.to_vec())), "{from:?} to {gap:?}");
        is(&[0], &[4], "M[b N[c]] - d a", &[3]);
        is(&[3], &[0], "d a M[b N[c]] -", &[0]);
        is(&[0], &[1, 1], "M[b a N[c]] - d", &[0, 1]);
        is(&[1, 1, 0], &[1], "a c M[b N[]] - d", &[1]);
        is(&[1, 0], &[1, 2], "a M[N[c] b] - d", &[1, 1]);
        is(&[1, 1], &[2], "a M[b] N[c] - d", &[2]);
        // to where it is, and past the end
        is(&[0], &[1], "a M[b N[c]] - d", &[0]);
        is(&[0], &[9], "M[b N[c]] - d a", &[8]);
        // a submenu does not go into itself, and what is not there does not go
        assert_eq!([to(&[1], &[1, 0]), to(&[1], &[1, 1, 0]), to(&[7], &[0]), to(&[], &[0])], [None, None, None, None]);
    }

    #[test]
    fn a_row_without_the_mouse() {
        let tree = parse(TREE);
        let step = |at: &[usize], step| gap(&tree, at, step).and_then(|g| moved(&tree, at, &g)).map(|m| line(&m.0));
        let is = |at: &[usize], s, text: &str| assert_eq!(step(at, s).as_deref(), Some(text), "{at:?} {s:?}");
        is(&[1], Step::Up, "M[b N[c]] a - d");
        is(&[1], Step::Down, "a - M[b N[c]] d");
        is(&[0], Step::In, "M[a b N[c]] - d");
        is(&[2], Step::In, "a M[b N[c] -] d");
        is(&[1, 1, 0], Step::Out, "a M[b N[] c] - d");
        is(&[1, 0], Step::Out, "a M[N[c]] b - d");
        assert_eq!([step(&[0], Step::Up), step(&[3], Step::Down), step(&[3], Step::In), step(&[0], Step::Out), step(&[1, 1, 0], Step::In)], [None, None, None, None, None]);
        assert_eq!((line(&without(&tree, &[1], true)), line(&without(&tree, &[1], false)), line(&without(&tree, &[1, 1, 0], false))), ("a b N[c] - d".into(), "a - d".into(), "a M[b N[]] - d".into()));
        assert_eq!(line(&with(&tree, &[1, 0], LINE.into())), "a M[- b N[c]] - d");
    }

    /// The texts of a row, and the row alone again without them.
    #[test]
    fn texts_and_hidden_rows() {
        let named = |row: &str, menu: &str, texts: [&str; 2]| renamed(&Json::parse(row).unwrap(), menu, texts).text().split_whitespace().collect::<String>();
        assert_eq!(named(r#""bra_cup""#, "nation:bra", ["Copa", ""]), r#"{"comp":"bra_cup","label":"Copa"}"#);
        assert_eq!(named(r#"{"comp": "bra_cup", "label": "Copa"}"#, "nation:bra", ["Copa", "Cup"]), r#"{"comp":"bra_cup","label":{"pt":"Copa","en":"Cup"}}"#);
        assert_eq!(named(r#"{"comp": "bra_cup", "label": {"pt": "Copa", "en": "Cup"}}"#, "nation:bra", ["", "Cup"]), r#"{"comp":"bra_cup","label":{"en":"Cup"}}"#);
        assert_eq!(named(r#"{"comp": "bra_cup", "label": "Copa"}"#, "nation:bra", ["", ""]), r#""bra_cup""#);
        assert_eq!((named(r#""uefa""#, MAIN, ["E", ""]), named(r#""bra""#, MAIN, ["B", ""])), (r#"{"group":"uefa","label":"E"}"#.into(), r#"{"nation":"bra","label":"B"}"#.into()));
        assert_eq!(named(r#"{"menu": "M", "items": ["a"]}"#, "nation:bra", ["Outro", "Other"]), r#"{"menu":{"pt":"Outro","en":"Other"},"items":["a"]}"#);
        assert_eq!(named(r#"{"menu": "M", "items": ["a"]}"#, "nation:bra", ["", ""]), r#"{"items":["a"]}"#);
        let row = hidden(&"bra_cup".into(), "nation:bra", true);
        assert!(is_hidden(&row) && row.get("comp").str() == Some("bra_cup"));
        assert_eq!(hidden(&row, "nation:bra", false), "bra_cup".into());
        assert_eq!(texts(&Json::parse(r#"{"comp": "a", "label": {"pt": "P"}}"#).unwrap()), ["P", ""]);
    }

    /// The menu of a nation without a tree, and with one of three levels: each row knows its place.
    #[test]
    fn as_the_game_draws_it() {
        let mut p = Project::new();
        let bra = "nation:bra";
        let all = listed(&p, bra, Lang::En);
        assert_eq!((all.len(), all[0].id.as_str(), all[16].id.as_str(), all[16].name.as_str()), (17, "bra_nat_first", "bra_champ_cup", "Brazilian Champions Cup"));
        assert_eq!((shown(&p, bra, Lang::Pt).len(), shown(&p, bra, Lang::Pt)[18].text.as_str()), (19, "Prêmios"));
        let tree_ = r#"[{"comp": "bra_nat_first", "label": "Série A"}, "nope", "-", {"menu": {"pt": "Estaduais", "en": "States"}, "items": ["eng_prm", {"menu": "Sudeste", "items": ["bra_reg_rio", "bra_reg_sp"]}, "bra_reg_goias"]},
            {"menu": "Empty", "items": ["nope"]}, {"comp": "bra_cup", "hidden": true}]"#;
        set(&mut p, bra, parse(tree_), "");
        let rows = shown(&p, bra, Lang::Pt);
        assert!(drawn(&rows).starts_with("Série A, -, Estaduais[Sudeste[Brazilian Rio de Janeiro State Championship, Brazilian São Paulo State Championship], Brazilian Goiás State Championship], Brazilian National Second Division, "), "{}", drawn(&rows));
        assert_eq!((rows[0].at.as_deref(), rows[2].at.as_deref(), rows[2].inside[0].at.as_deref(), rows[2].inside[0].inside[1].at.as_deref(), rows[3].at.as_deref()),
            (Some(&[0][..]), Some(&[3][..]), Some(&[3, 1][..]), Some(&[3, 1, 1][..]), None));
        assert!(!drawn(&rows).contains("Brazilian Cup") && !outside(tree(&p, bra), &listed(&p, bra, Lang::Pt)).iter().any(|l| l.id == "bra_cup"), "a hidden one is not at the end either");
        // what is drawn is what the game's own rules give
        let (tree, all) = (tree(&p, bra), listed(&p, bra, Lang::Pt));
        fn plain(rows: &[Row], all: &[Listed]) -> Vec<Shown> {
            rows.iter().map(|r| match r {
                Row::One(k, text) => Shown { text: text.clone().unwrap_or(all[*k].name.clone()), what: What::One(all[*k].id.clone()), at: None, inside: Vec::new() },
                Row::Menu(text, inside) => Shown { text: text.clone(), what: What::Menu, at: None, inside: plain(inside, all) },
                Row::Line => Shown { text: String::new(), what: What::Line, at: None, inside: Vec::new() },
            }).collect()
        }
        let game = menu::rows(tree, all.len(), Lang::Pt, &|v| all.iter().position(|l| v.str() == Some(&l.id)));
        assert_eq!(without_places(rows_shown(tree, &all, Lang::Pt)), plain(&game, &all));
        assert_eq!([r#""nope""#, r#""eng_prm""#, r#"{"label": "x"}"#, r#"{"menu": "x", "items": []}"#].map(|r| why_not(&p, bra, &Json::parse(r).unwrap(), Lang::En)),
            ["there is no file of this name", "of another place: it does not show here", "it does not say what it shows", "empty: the game does not show it"]);
        assert_eq!((why_not(&p, "uefa", &"eng_prm".into(), Lang::En), why_not(&p, MAIN, &"caf".into(), Lang::En)), ("of another place: it does not show here", "the game has nothing in this menu"));
    }

    /// The whole menu: the world, the continents and the nations by name, in two halves; each row opens its menu.
    #[test]
    fn the_whole_menu() {
        let mut p = Project::new();
        let all = listed(&p, MAIN, Lang::En);
        assert_eq!(all.iter().map(|l| l.id.as_str()).take(10).collect::<Vec<_>>(), ["world_cup", "international", "world_clubs", "afc", "uefa", "concacaf", "ofc", "conmebol", "arg", "aus"]);
        assert_eq!(all.len(), 8 + 27);
        let rows = shown(&p, MAIN, Lang::En);
        assert_eq!(rows.iter().map(|r| r.text.as_str()).collect::<Vec<_>>(), ["World Cup", "International", "Worldwide Club", "Asian", "European", "North American", "Oceanic", "South American", "Nations A-J", "Nations K-Z"]);
        assert!(drawn(&rows[4].inside).ends_with("European Super Cup, -, Awards, UEFA Coefficients") && rows[9].inside.last().unwrap().text == "Wales");
        // laid out, it goes on in one more after 25 rows
        let tree_ = filled(&p, MAIN, false, Lang::En);
        set(&mut p, MAIN, tree_, "");
        let rows = shown(&p, MAIN, Lang::En);
        assert_eq!((rows.len(), rows[25].text.as_str(), rows[25].inside.len(), rows[25].inside[0].at.as_deref()), (26, "...", 10, Some(&[25][..])));
        assert_eq!(rows[8].inside.first().unwrap().at, None, "the rows of another menu are not of this tree");
        let groups = line(&filled(&p, MAIN, true, Lang::En));
        assert!(groups.starts_with("world_cup international world_clubs - Europa/Europe[uefa bel ") && groups.ends_with("Ásia/Asia[afc jap kor] Oceania/Oceania[ofc aus]"), "{groups}");
        assert_eq!(menus(&p, Lang::Pt).iter().take(3).map(|m| (m.0.as_str(), m.1.as_str())).collect::<Vec<_>>(), [("main", "O menu Competições inteiro"), ("world_cup", "Copa do Mundo"), ("international", "Internacional")]);
    }

    /// Every competition of the original is in one menu alone, but for the friendly ones, the ones that are only a name and
    /// the lower division of Spain, which the first one makes.
    #[test]
    fn every_competition_has_its_menu() {
        let p = Project::new();
        let mut all: Vec<String> = menus(&p, Lang::En).into_iter().skip(1).flat_map(|m| listed(&p, &m.0, Lang::En)).map(|l| l.id).collect();
        let in_none = |k: &str, f: &Json| k == "spa_lower" || f.at("identity.nation").str() == Some("friendly") || f.at("class.name_only").bool() == Some(true);
        let mut files: Vec<String> = p.files().filter(|(k, f)| is_comp(k) && !in_none(k, f)).map(|x| x.0.clone()).collect();
        (all.sort(), files.sort());
        assert_eq!(all, files);
    }

    /// The new ones of the player's: after the game's, the leagues first; of Africa, with the clubs of the world.
    #[test]
    fn new_competitions_and_groups() {
        let mut p = Project::new();
        let new = |id: &str, more: &str| {
            let text = format!(r#"{{"format": "cm0102-central", "version": 2, "kind": "competition", "id": "{id}", {more}}}"#);
            (id.to_string(), Some(Json::parse(&text).unwrap()))
        };
        p.change(vec![
            new("bra_youth", r#""identity": {"nation": "bra"}, "class": {"type": "cup"}, "new_competition": {"name": "Copa do Brasil Sub-20"}"#),
            new("bra_rio_b", r#""identity": {"nation": "bra", "roles": ["nation.state_league"]}, "class": {"type": "league"}, "rules": {"league_above": "bra_reg_rio"}, "new_competition": {"name": "Rio B", "short_name": "Rio 2"}"#),
            new("caf_cup", r#""identity": {"nation": null, "confederation": "caf"}, "class": {"type": "continental"}, "new_competition": {"name": "African Cup"}"#),
            new("uefa_new", r#""identity": {"nation": null, "confederation": "uefa"}, "class": {"type": "continental"}, "new_competition": {"name": "A League With a Very Long Name"}"#),
        ], None, "");
        let last = |menu: &str, n: usize| listed(&p, menu, Lang::En).into_iter().rev().take(n).map(|l| (l.id, l.name)).collect::<Vec<_>>();
        assert_eq!(last("nation:bra", 2), [("bra_youth".into(), "Copa do Brasil Sub-20".into()), ("bra_rio_b".into(), "Rio 2".into())]);
        assert_eq!((last("world_clubs", 1)[0].0.as_str(), &last("uefa", 1)[0]), ("caf_cup", &("uefa_new".to_string(), "A League With a Very Long".to_string())));
        let groups = line(&filled(&p, "nation:bra", true, Lang::En));
        assert_eq!(groups, "bra_nat_first bra_nat_second bra_nat_third - Copas/Cups[bra_cup bra_champ_cup] Estaduais/State championships[bra_reg_bahia bra_reg_central bra_reg_gaucho bra_reg_goias \
            bra_reg_minas_gerais bra_reg_north bra_reg_northeast bra_reg_parana bra_reg_pern Brazilian Rio de Janeiro State Championship[bra_reg_rio bra_rio_b] bra_reg_santa bra_reg_sp] bra_youth");
        assert_eq!(line(&filled(&p, "nation:sco", true, Lang::En)), "sco_prm sco_first sco_second sco_third - Copas/Cups[sco_fa_cup sco_lge_cup sco_chal_cup]");
        // a new nation has the ones its file lists, whatever their own files say
        p.change(vec![new("aut_first", r#""identity": {"nation": "aut"}, "class": {"type": "league"}"#), new("aut_old", r#""identity": {"nation": "aut"}, "class": {"type": "league"}"#),
            ("nation:aut".to_string(), Some(Json::parse(r#"{"format": "cm0102-central", "version": 2, "kind": "nation", "id": "aut", "playable": true, "identity": {"db": "Austria", "continent": "europe"}, "competitions": [{"id": "aut_first"}]}"#).unwrap()))], None, "");
        assert_eq!(listed(&p, "nation:aut", Lang::En).iter().map(|l| l.id.as_str()).collect::<Vec<_>>(), ["aut_first"]);
        assert!(listed(&p, MAIN, Lang::En).iter().any(|l| l.id == "aut" && l.name == "Austria"));
        // one turned off is not in the game's menu
        p.turn("bra_champ_cup", false);
        assert!(!listed(&p, "nation:bra", Lang::En).iter().any(|l| l.id == "bra_champ_cup") && why_not(&p, "nation:bra", &"bra_champ_cup".into(), Lang::Pt) == "desligada");
    }

    /// What is written: the tree alone, over what the file had; undone; and gone from the folder with the last row.
    #[test]
    fn what_goes_to_the_file() {
        let f = Folder::new("menus");
        let central = f.0.join("central");
        std::fs::create_dir_all(&central).unwrap();
        std::fs::write(central.join("nation_bra.json"), r#"{"format": "cm0102-central", "version": 2, "kind": "nation", "id": "bra", "squad": {"foreigners_squad": 5}, "menu": ["bra_cup", {"menu": "States", "items": ["bra_reg_rio"]}]}"#).unwrap();
        let mut p = Project::open(&f.0);
        let bra = "nation:bra";
        assert_eq!((line(tree(&p, bra)), laid_out(&p).len(), p.is_saved()), ("bra_cup States[bra_reg_rio]".into(), 1, true));
        let before = laid_out(&p);
        let (new, at) = moved(tree(&p, bra), &[0], &[1, 1]).unwrap();
        set(&mut p, bra, new, "");
        assert_eq!((line(tree(&p, bra)), at), ("States[bra_reg_rio bra_cup]".into(), vec![0, 1]));
        // what is typed for a name is one step
        for text in ["C", "Co", "Cop"] {
            let row_ = renamed(row(tree(&p, bra), &[0, 1]).unwrap(), bra, [text, ""]);
            let new = replaced(tree(&p, bra), &[0, 1], row_);
            set(&mut p, bra, new, "the name of a row");
        }
        assert_eq!(line(tree(&p, bra)), "States[bra_reg_rio bra_cup=Cop]");
        assert_eq!(p.undo().as_deref(), Some(bra));
        assert_eq!(line(tree(&p, bra)), "States[bra_reg_rio bra_cup]");
        p.redo();
        set(&mut p, "conmebol", vec!["conmebol_libertadores".into()], "");
        set(&mut p, MAIN, vec!["bra".into(), LINE.into()], "");
        assert_eq!(changed(&before, &laid_out(&p)).as_deref(), Some(bra));
        assert!(p.findings(Lang::En).iter().all(|f| f.level != Level::Error), "{:?}", p.findings(Lang::En));
        assert_eq!(p.save(Lang::En).unwrap(), ["nation_bra.json", "world.json"]);
        let read = |name: &str| Json::parse(&f.read(name)).unwrap();
        assert_eq!(read("nation_bra.json").members().iter().map(|m| m.0.as_str()).collect::<Vec<_>>(), ["format", "version", "kind", "id", "squad", "menu"]);
        assert_eq!(read("world.json").members().iter().map(|m| m.0.as_str()).collect::<Vec<_>>(), ["format", "version", "kind", "id", "menus"]);
        // the game's order again: the tree goes, and the file with nothing else of the player's too
        for menu in [bra, "conmebol", MAIN] {
            set(&mut p, menu, Vec::new(), "");
        }
        assert_eq!((laid_out(&p).len(), p.entry(WORLD).unwrap().status(), p.entry(bra).unwrap().status()), (0, Status::Original, Status::Edited));
        p.save(Lang::En).unwrap();
        assert!(!central.join("world.json").exists() && !read("nation_bra.json").has("menu"));
        assert_eq!((of_path(bra, "menu.2.items.0.label.pt"), of_path(WORLD, "menus.main.3"), of_path(bra, "squad")), (Some((bra.to_string(), vec![2, 0])), Some((MAIN.to_string(), vec![3])), None));
    }
}
