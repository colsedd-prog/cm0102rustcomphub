//! Which row of a renamed database is each competition and each award the game knows, by the place it has in the
//! original's files. Every database of the game was made over the original's, and the people, the clubs and the histories
//! count the rows by their number: they get other names and stay where they are.
use crate::database::{folded, Comp, Database};
use crate::key_names::KEY_NAMES;
use crate::key_places::KEY_PLACES;

/// The words that part the kinds of an award: a row that has gained or lost one of them is another award.
const OF_AN_AWARD: [&[&str]; 8] = [&["manager", "coach"], &["young", "youth"], &["goalkeeper"], &["month"], &["week"], &["foreign", "overseas"], &["goal", "scorer", "boot"], &["team", "select", "eleven"]];

/// What a cup is called, and what a league is.
const CUP: [&str; 12] = ["cup", "copa", "coupe", "coppa", "taça", "pokal", "beker", "trophy", "shield", "puchar", "kupa", "cupen"];
const LEAGUE: [&str; 9] = ["league", "liga", "ligue", "division", "divisie", "divisão", "serie", "série", "championship"];

/// Whether the two names are of one kind of thing: of an award, by its words; of a country's competition, a cup and a
/// league are two (between countries, the champions' cups are leagues now).
fn one_kind(kind: &str, was: &str, now: &str, of_a_nation: bool) -> bool {
    let (was, now) = (folded(was), folded(now));
    let any = |name: &str, words: &[&str]| words.iter().any(|w| name.contains(w));
    if kind == "awards" {
        return OF_AN_AWARD.iter().all(|words| any(&was, words) == any(&now, words));
    }
    let cup_alone = |name: &str| any(name, &CUP) && !any(name, &LEAGUE);
    let league_alone = |name: &str| any(name, &LEAGUE) && !any(name, &CUP);
    any(&was, &["super"]) == any(&now, &["super"]) && !(of_a_nation && (cup_alone(&was) && league_alone(&now) || league_alone(&was) && cup_alone(&now)))
}

/// Of the names of `kind` that the game looks for and no row answers to, the ones whose row is in its place still: of the
/// same nation (or continent, or of none), of the same kind, and not the one of another name the game knows. The name the
/// game looks for, with the row's. None of a database whose rows are not where the original's are: one in four, or more, of
/// another nation.
pub fn by_place<'a>(db: &'a Database, kind: &str) -> Vec<(&'static str, &'a Comp)> {
    let missing: Vec<&str> = db.missing().into_iter().filter(|m| m.0 == kind).flat_map(|m| m.1).collect();
    let of = |all: &'static [(&'static str, &'static [&'static str])]| all.iter().find(|k| k.0 == kind).map_or(&[][..], |k| k.1);
    let places = KEY_PLACES.iter().find(|k| k.0 == kind).map_or(&[][..], |k| k.1);
    let teams = db.comps.iter().take_while(|c| !c.national_teams).count();
    let row = |at: i32| match (kind, at) {
        (_, ..0) => None,
        ("awards", _) => db.awards.get(at as usize),
        (_, 10000..) => db.comps.get(teams + at as usize - 10000),
        _ => db.comps.get(at as usize).filter(|c| !c.national_teams),
    };
    let nations = KEY_NAMES.iter().find(|k| k.0 == "nations").map_or(&[][..], |k| k.1);
    let known: Vec<String> = of(KEY_NAMES).iter().flat_map(|k| k.split('|')).map(folded).collect();
    let nation = |row: &Comp| db.nations.iter().find(|n| n.id == row.nation).map(|n| n.name.as_str());
    let same_place = |row: &Comp, of: &str| {
        let place = nation(row).or(db.continents.iter().find(|c| c.0 == row.continent).map(|c| c.1.as_str())).unwrap_or("");
        // a nation may go by another of the names the game takes for it
        folded(of) == folded(place) || nations.iter().any(|k| [of, place].iter().all(|n| k.split('|').any(|x| folded(x) == folded(n))))
    };
    let there: Vec<_> = of(KEY_NAMES).iter().zip(places).map(|(names, (at, of))| (names, row(*at).filter(|r| same_place(r, of)))).collect();
    if there.iter().filter(|t| t.1.is_some()).count() * 4 <= there.len() * 3 {
        return Vec::new();
    }
    there.into_iter().filter_map(|(names, row)| {
        let wanted = names.split('|').next().filter(|n| missing.contains(n))?;
        let row = row.filter(|r| !r.name.is_empty() && !known.contains(&folded(&r.name)))?;
        one_kind(kind, wanted, &row.name, nation(row).is_some()).then_some((wanted, row))
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_name_of_the_same_thing() {
        for (kind, was, now, of_a_nation, same) in [
            ("competitions", "European Champions Cup", "Continental Champions League", false, true),
            ("competitions", "European Super Cup", "Continental Super Cup", false, true),
            ("competitions", "European Super Cup", "Continental Cup", false, false),
            ("competitions", "Isle Super Cup", "Isle National League", true, false),
            ("competitions", "Isle Third Division", "Isle Cup", true, false),
            ("competitions", "Isle League Cup", "Isle Cup", true, true),
            ("competitions", "Isle Interior Zone", "Isle Federal Tournament", true, true),
            ("awards", "Isle First Division Player of the Month", "Isle Premiership Player of the Month", true, true),
            ("awards", "Isle Golden Boot", "Isle Manager of the Year", true, false),
            ("awards", "Isle Golden Boot", "Isle Top Goalscorer", true, true),
            ("awards", "Isle First Division Select", "Isle Team of the Year", true, true),
            ("awards", "Isle Player of the Year", "Isle Young Player of the Year", true, false),
        ] {
            assert_eq!(one_kind(kind, was, now, of_a_nation), same, "{was} / {now}");
        }
        for (kind, places) in KEY_PLACES {
            assert_eq!(KEY_NAMES.iter().find(|k| k.0 == *kind).unwrap().1.len(), places.len(), "{kind}: made together");
        }
    }
}
