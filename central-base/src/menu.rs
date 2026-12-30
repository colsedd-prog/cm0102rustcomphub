//! The menus of competitions as a person lays them out (docs/COMPETITION_FILES.md §8.5): `menu` of a
//! nation's file, `menus` of the world's. A tree of rows: a competition by its id, a submenu with a name and rows of its
//! own, a line. What a tree does not name comes after it, so a competition is never lost from the screens. The game draws
//! them (`central_menu`), and the editor edits and shows them, with what is here.

use crate::json::Json;
use crate::lang::Lang;

/// A line between two rows.
pub const LINE: &str = "-";

/// How many rows go into a menu: the game has room for 30 (the box "Area.cpp 507") and puts its own after them. The next
/// ones go into one more, "...", to its side.
pub const MOST: usize = 25;
/// How many a submenu takes, where the game puts nothing of its own: a row is 21 lines high and the screen 600, and a menu
/// that does not fit in it does not open.
pub const ROOM: usize = 28;

/// The menus of the world's file, by name: the one with all the others, then the ones of the competitions between
/// nations, in the order of the rows of the game's table (`key_table`).
pub const MAIN: &str = "main";
pub const BETWEEN: [&str; 9] = ["world_cup", "international", "world_clubs", "uefa", "conmebol", "concacaf", "afc", "caf", "ofc"];

/// A row of a menu: one of the things listed, by its place in the list, with the text it goes by when it is not its own;
/// a submenu; a line.
#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    One(usize, Option<String>),
    Menu(String, Vec<Row>),
    Line,
}

/// A text of a file: one for every language, or `{"pt", "en"}`, where one that is missing is the other.
pub fn text(v: &Json, lang: Lang) -> Option<&str> {
    let (own, other) = match lang {
        Lang::Pt => ("pt", "en"),
        Lang::En => ("en", "pt"),
    };
    v.str().or(v.get(own).str()).or(v.get(other).str()).filter(|t| !t.trim().is_empty())
}

/// Every such text of a value, whatever the language.
pub fn texts(v: &Json) -> impl Iterator<Item = &str> {
    v.str().into_iter().chain(["en", "pt"].iter().filter_map(|lang| v.get(lang).str())).filter(|t| !t.trim().is_empty())
}

/// What a row of a tree names: the competition, the nation or the menu between nations.
pub fn named(row: &Json) -> &Json {
    ["comp", "nation", "group"].iter().map(|m| row.get(m)).find(|v| !v.is_null()).unwrap_or(row)
}

/// The rows of a tree over a list of `count` things; `find` says which of them a reference names. What is not among them
/// (a competition this career does not have), and a submenu left without rows, are not shown.
pub fn rows(tree: &[Json], count: usize, lang: Lang, find: &dyn Fn(&Json) -> Option<usize>) -> Vec<Row> {
    let mut seen = vec![false; count];
    let mut out = level(tree, lang, find, &mut seen);
    out.extend((0..count).filter(|k| !seen[*k]).map(|k| Row::One(k, None)));
    out
}

fn level(tree: &[Json], lang: Lang, find: &dyn Fn(&Json) -> Option<usize>, seen: &mut [bool]) -> Vec<Row> {
    let mut out = Vec::new();
    for row in tree {
        if row.str() == Some(LINE) {
            if !matches!(out.last(), None | Some(Row::Line)) {
                out.push(Row::Line);
            }
        } else if row.has("items") {
            let inside = level(row.get("items").arr(), lang, find, seen);
            if !inside.is_empty() {
                out.push(Row::Menu(text(row.get("menu"), lang).unwrap_or("...").to_string(), inside));
            }
        } else if let Some(k) = find(named(row)).filter(|k| *k < seen.len()) {
            seen[k] = true;
            if row.get("hidden").bool() != Some(true) {
                out.push(Row::One(k, text(row.get("label"), lang).map(str::to_string)));
            }
        }
    }
    if out.last() == Some(&Row::Line) {
        out.pop();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(tree: &str, list: &[&str], lang: Lang) -> Vec<Row> {
        rows(Json::parse(tree).unwrap().arr(), list.len(), lang, &|v| list.iter().position(|x| v.str() == Some(x)))
    }

    #[test]
    fn a_tree_of_a_nation() {
        let list = ["a", "cup", "rio", "rio2", "sp", "new"];
        let tree = r#"["-", {"comp": "a", "label": "Série A"}, "cup", "-", "-", {"menu": {"pt": "Estaduais", "en": "States"}, "items": [
            {"menu": "Rio", "items": ["rio", {"comp": "rio2", "label": {"pt": "2ª divisão"}}]}, "none", {"menu": "Empty", "items": ["none"]}]},
            {"comp": "sp", "hidden": true}, "-"]"#;
        let one = |k: usize, name: Option<&str>| Row::One(k, name.map(str::to_string));
        let states = |name: &str| Row::Menu(name.to_string(), vec![Row::Menu("Rio".to_string(), vec![one(2, None), one(3, Some("2ª divisão"))])]);
        assert_eq!(of(tree, &list, Lang::Pt), [one(0, Some("Série A")), one(1, None), Row::Line, states("Estaduais"), one(5, None)]);
        assert_eq!(of(tree, &list, Lang::En)[3], states("States"));
        assert_eq!(of("[]", &list[..2], Lang::En), [one(0, None), one(1, None)]);
    }
}
