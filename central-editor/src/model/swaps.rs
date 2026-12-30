//! Clubs that change divisions: two clubs, each in the place of the other when a career begins (`club_swaps` of the nation's file). It
//! holds over what the database and the lists of the leagues say, so neither has to be made again for it.

use super::project::{club_name, Project};
use crate::hub::json::{object, Json};
use crate::hub::lang::Lang;
use crate::hub::teams::is_division;
use std::collections::HashMap;

/// The file of the nation of a league, and whether the league is a state one: `None` for what clubs do not play in by a division.
pub fn of_league(p: &Project, file: &Json) -> Option<(String, bool)> {
    let nation = format!("nation:{}", file.at("identity.nation").str()?);
    let league = is_division(file) && p.file(&nation).is_some();
    league.then(|| (nation, by_state(file)))
}

fn by_state(file: &Json) -> bool {
    file.at("table.club_field").str() == Some("reserve_division")
}

/// Where each club plays when a career begins, by its ID: by the database, the lists of the leagues and the swaps already made.
pub fn places(p: &Project, nation: &str, state: bool, lang: Lang) -> HashMap<i32, String> {
    let (Some(db), Some(file)) = (&p.db, p.file(nation)) else { return HashMap::new() };
    let row = p.nation_id(nation);
    let comps: HashMap<i32, (i32, &str)> = db.comps.iter().map(|c| (c.id, (c.nation, db.shown_comp(c, lang)))).collect();
    let mut out: HashMap<i32, String> = db.clubs.iter().filter_map(|c| {
        let (of, name) = comps.get(if state { &c.reserve_division } else { &c.division })?;
        (Some(c.nation) == row || Some(*of) == row).then(|| (c.id, name.to_string()))
    }).collect();
    if state {
        // the other division of a club of no state league is the section it plays in
        let leagues: Vec<String> = p.files().filter(|(_, f)| of_league(p, f).is_some_and(|(n, state)| state && n == nation)).filter_map(|(_, f)| Some(db.shown_comp(db.comp(Project::names(f))?, lang).to_string())).collect();
        out.retain(|_, name| leagues.contains(name));
    }
    for (key, f) in p.files().filter(|(_, f)| of_league(p, f).is_some_and(|(n, s)| s == state && n == nation)) {
        // (of the lists by season, the last one is of the season a career begins in)
        if let Some(line) = f.get("entrants").arr().iter().filter(|e| e.has("clubs") && !e.has("if")).last() {
            line.get("clubs").arr().iter().filter_map(|c| p.club(c)).for_each(|c| _ = out.insert(c.id, p.name_of(key, f)));
        }
    }
    for swap in made(file, state) {
        if let [Some(a), Some(b)] = clubs(p, swap.1) {
            let (at_a, at_b) = (out.remove(&a), out.remove(&b));
            at_b.map(|at| out.insert(a, at));
            at_a.map(|at| out.insert(b, at));
        }
    }
    out
}

/// The IDs of the two clubs of a swap.
fn clubs(p: &Project, swap: &Json) -> [Option<i32>; 2] {
    [0, 1].map(|i| swap.get("clubs").arr().get(i).and_then(|c| p.club(c)).map(|c| c.id))
}

/// The swaps of a nation's file, of the state leagues or of the divisions, each with its place in the list.
pub fn made(file: &Json, state: bool) -> impl Iterator<Item = (usize, &Json)> {
    file.get("club_swaps").arr().iter().enumerate().filter(move |(_, s)| (s.get("state").bool() == Some(true)) == state)
}

/// What a swap says: the names of its two clubs.
pub fn names(swap: &Json) -> [&str; 2] {
    [0, 1].map(|i| swap.get("clubs").arr().get(i).and_then(club_name).unwrap_or("?"))
}

/// The nation's file with one more swap.
pub fn with(p: &Project, nation: &str, ids: [i32; 2], state: bool) -> Option<Json> {
    let db = p.db.as_ref()?;
    let mut file = p.file(nation)?.clone();
    let mut two = Vec::new();
    for id in ids {
        let club = db.club(id)?;
        let mut v = object([("id", (id as i64).into()), ("name", club.name.as_str().into())]);
        if Some(club.nation) != p.nation_id(nation) {
            v.set("guest", true); // a club of Wales in the leagues of England
        }
        two.push(v);
    }
    let mut swap = object([("clubs", two.into())]);
    if state {
        swap.set("state", true);
    }
    let mut all = file.get("club_swaps").arr().to_vec();
    all.push(swap);
    file.set("club_swaps", all);
    Some(file)
}

/// The nation's file without the swap at a place of the list.
pub fn without(p: &Project, nation: &str, at: usize) -> Option<Json> {
    let mut file = p.file(nation)?.clone();
    let mut all = file.get("club_swaps").arr().to_vec();
    all.remove(at);
    if all.is_empty() { file.remove("club_swaps"); } else { file.set("club_swaps", all); }
    Some(file)
}

/// A line of picked clubs that has fewer than the league plays with: the others of the league leave it. How many it has and how many are asked.
pub fn short_lists(file: &Json) -> Vec<(i64, i64)> {
    let asked = file.at("table.clubs").int().filter(|_| is_division(file)).unwrap_or(0);
    file.get("entrants").arr().iter().filter(|e| e.has("clubs")).map(|e| (e.get("clubs").arr().len() as i64, asked)).filter(|(n, asked)| n < asked).collect()
}

#[cfg(test)]
mod tests {
    use super::super::project::tests::{set, Folder};
    use super::super::wizard::tests::with_database;
    use super::*;
    use crate::hub::validate::Level;

    /// Two clubs change places, and two more after them; the last goes back when its swap is taken out. What is saved is read again.
    #[test]
    fn two_clubs_change_places() {
        let f = Folder::new("swaps");
        let mut p = with_database(&f);
        let list = |ids: [i64; 2]| vec![object([("clubs", ids.map(|id| object([("id", id.into())])).to_vec().into())])];
        p.edit("eng_prm", &[set("entrants", list([0, 2]))]);
        p.edit("eng_first", &[set("entrants", list([3, 4]))]);
        let at = |p: &Project| {
            let all = places(p, "nation:eng", false, Lang::En);
            [0, 2, 3, 4].map(|id| all.get(&id).cloned().unwrap_or_default())
        };
        let (above, below) = (p.name("eng_prm"), p.name("eng_first"));
        let is = |of: [bool; 4]| of.map(|up| if up { above.clone() } else { below.clone() });
        assert_eq!(at(&p), is([true, true, false, false]));
        assert_eq!(of_league(&p, p.file("eng_first").unwrap()), Some(("nation:eng".to_string(), false)));
        assert_eq!(of_league(&p, p.file("eng_fa_cup").unwrap()), None);
        for (ids, now) in [([0, 3], [false, true, true, false]), ([3, 4], [false, true, false, true])] {
            let file = with(&p, "nation:eng", ids, false).unwrap();
            p.change(vec![("nation:eng".to_string(), Some(file))], None, "");
            assert_eq!(at(&p), is(now));
        }
        assert!(!p.findings(Lang::En).iter().any(|f| f.level == Level::Error && f.path.starts_with("club_swaps")), "{:?}", p.findings(Lang::En));
        assert!(places(&p, "nation:eng", true, Lang::En).is_empty(), "no state leagues in England");
        let file = without(&p, "nation:eng", 1).unwrap();
        p.change(vec![("nation:eng".to_string(), Some(file))], None, "");
        assert_eq!((at(&p), made(p.file("nation:eng").unwrap(), false).map(|s| names(s.1)).collect::<Vec<_>>()), (is([false, true, true, false]), vec![["Alpha", "Wien 1"]]));
        assert_eq!(short_lists(p.file("eng_prm").unwrap()), [(2, 20)]);
        let file = without(&p, "nation:eng", 0).unwrap();
        assert!(!file.has("club_swaps"));
    }
}
