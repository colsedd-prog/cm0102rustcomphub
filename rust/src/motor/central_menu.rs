//! The menus of competitions as the player lays them out (`cm0102_central::menu`, docs/COMPETITION_FILES.md
//! §8.5): the list of a nation, or of a group of competitions between nations, in the Competitions menu of the bar and in
//! the button of the competition screens; and which nations the bar's menu has, in which order and submenus.

use super::*;
use cm0102_central::json::Json;
pub(crate) use cm0102_central::menu::MOST;
use cm0102_central::menu::{rows, Row, BETWEEN, MAIN, ROOM};
use std::sync::{Arc, Mutex};

/// What a row puts in a menu: one of the list, with the text it goes by when it is not its own; a submenu; a line.
pub(crate) enum Put<'a> {
    One(u32, Option<&'a [u8]>),
    Menu(&'a [u8]),
    Line,
}

/// Puts rows in the menu `at`; `add` puts one there and gives back the menu of a submenu.
pub(crate) fn put(rows: &[Row], at: u32, add: &mut dyn FnMut(u32, Put) -> u32) {
    level(rows, at, (MOST as u32, MOST as u32), add);
}

/// The rows of one menu: all of them when they are up to `whole`, else `cut` and the way to the next ones.
fn level(rows: &[Row], at: u32, (whole, cut): (u32, u32), add: &mut dyn FnMut(u32, Put) -> u32) {
    const INSIDE: (u32, u32) = (ROOM as u32, (ROOM - 1) as u32);
    let bytes = cm0102_central::database::bytes;
    let (here, rest) = rows.split_at(if rows.len() <= (whole as usize) { rows.len() } else { cut as usize });
    for row in here {
        match row {
            Row::One(k, name) => _ = add(at, Put::One(*k as u32, name.as_deref().map(bytes).as_deref())),
            Row::Menu(name, inside) => {
                let menu = add(at, Put::Menu(&bytes(name)));
                level(inside, menu, INSIDE, add);
            }
            Row::Line => _ = add(at, Put::Line),
        }
    }
    if !rest.is_empty() {
        let beside = add(at, Put::Menu(b"...\0"));
        level(rest, beside, INSIDE, add);
    }
}

/// The trees in force by row of the table of key nations, and the one of the whole menu (row −1).
unsafe fn trees() -> Arc<Vec<(i32, Json)>> {
    type Of = (u32, u32, u32);
    static TREES: Mutex<Option<(Of, Arc<Vec<(i32, Json)>>)>> = Mutex::new(None);
    let now = (central_store::generation(), central_names::generation(), key_table());
    let mut held = TREES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, trees)) = held.as_ref().filter(|(of, _)| *of == now) {
        return trees.clone();
    }
    let mut trees = Vec::new();
    for (key, tree) in central_store::menus() {
        let Some(nation) = key.strip_prefix("nation:") else {
            trees.extend(tree.members().iter().filter_map(|(name, rows)| Some((if name == MAIN { -1 } else { between(name)? }, rows.clone()))));
            continue;
        };
        let row = central::nation_row(nation);
        trees.extend((0..key_rows() as i32).find(|k| read_usize(key_row(*k)) != 0 && Some(read_u32(read_usize(key_row(*k)))) == row).map(|k| (k, tree)));
    }
    let trees = Arc::new(trees);
    *held = Some((now, trees.clone()));
    trees
}

/// The row of a menu between nations: the first three have their place, a continent's has its record.
unsafe fn between(name: &str) -> Option<i32> {
    let k = BETWEEN.iter().position(|b| *b == name)?;
    let continent = central_rows::continent(name);
    if k < 3 { Some(k as i32) } else { (0..key_rows() as i32).find(|k| continent != 0 && read_usize(key_row(*k) + key_nation_record::CONTINENT) == continent) }
}

/// The records of the competitions a row of the table of key nations has in this career, and how the player lays them
/// out; `None` for the game's own list.
pub(crate) unsafe fn of_row(row: i32) -> Option<(Vec<Row>, Vec<u32>)> {
    let (trees, mut records, out) = (trees(), records_of(row), central_screens::in_anothers_menu());
    let (tree, all) = (trees.iter().find(|(k, _)| *k == row), records.len());
    records.retain(|record| !out.contains(record));
    (tree.is_some() || records.len() < all).then(|| laid_out(tree.map_or(&[][..], |(_, tree)| tree.arr()), records))
}

/// The same for the ones `wanted` takes, in the game's own order when the player does not lay them out.
pub(crate) unsafe fn of_those(row: i32, wanted: &dyn Fn(u32) -> bool) -> (Vec<Row>, Vec<u32>) {
    let records = records_of(row).into_iter().filter(|r| wanted(*r)).collect();
    laid_out(trees().iter().find(|(k, _)| *k == row).map_or(&[][..], |(_, tree)| tree.arr()), records)
}

unsafe fn records_of(row: i32) -> Vec<u32> {
    let list = read_usize(key_row(row) + key_nation_record::COMP_LIST);
    let count = if list == 0 { 0 } else { read_i32(key_row(row) + key_nation_record::COMP_COUNT).max(0) as u32 };
    let objects = (0..count).map(|k| read_usize(list + 4 * k)).filter(|o| *o != 0);
    objects.map(|o| League(o).competition().addr()).collect()
}

unsafe fn laid_out(tree: &[Json], records: Vec<u32>) -> (Vec<Row>, Vec<u32>) {
    let find = |of: &Json| central::row_of_ref(of).and_then(|row| records.iter().position(|r| read_u32(*r) == row));
    (rows(tree, records.len(), central_gate::language(), &find), records)
}

/// How the player lays out the whole menu, `shown` being the rows it has; `None` for the game's own.
pub(crate) unsafe fn main(shown: &[i32]) -> Option<Vec<Row>> {
    let trees = trees();
    let tree = &trees.iter().find(|(k, _)| *k == -1)?.1;
    let find = |of: &Json| {
        let name = of.str()?;
        let row = match between(name) {
            Some(row) => row,
            None => {
                let nation = central::nation_row(name)?;
                *shown.iter().find(|k| read_usize(key_row(**k)) != 0 && read_u32(read_usize(key_row(**k))) == nation)?
            }
        };
        shown.iter().position(|k| *k == row)
    };
    Some(rows(tree.arr(), shown.len(), central_gate::language(), &find))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_menu_goes_on_beside() {
        let one = |k: usize| Row::One(k as usize, None);
        let put_in = |rows: &[Row]| {
            let (mut done, mut menus) = (Vec::new(), 1);
            put(rows, 1, &mut |at, what| {
                let (text, opens) = match what {
                    Put::One(k, name) => (format!("{k} {name:?}"), false),
                    Put::Menu(name) => (format!("{name:?}"), true),
                    Put::Line => ("-".to_string(), false),
                };
                done.push((at, text));
                menus += opens as u32;
                menus
            });
            done
        };
        let done = put_in(&(0..MOST).map(one).chain([Row::Line, Row::Menu("São Paulo".to_string(), vec![one(90)]), one(91)]).collect::<Vec<_>>());
        assert_eq!(done[MOST..].iter().map(|d| d.0).collect::<Vec<_>>(), [1, 2, 2, 3, 2]);
        assert_eq!((done[MOST].1.as_str(), done[MOST + 2].1.as_bytes().len() > 20, done[MOST + 4].1.as_str()), ("[46, 46, 46, 0]", true, "91 None"));
        // a submenu has no awards after it: thirty rows are whole, and of more the last is the way to the others
        let inside = |n: usize| put_in(&[Row::Menu("States".to_string(), (0..n).map(one).collect())]).into_iter().skip(1).map(|d| d.0).collect::<Vec<_>>();
        assert_eq!(inside(ROOM), [2; ROOM]);
        assert_eq!(inside(ROOM + 1), [vec![2; ROOM], vec![3; 2]].concat());
    }
}
