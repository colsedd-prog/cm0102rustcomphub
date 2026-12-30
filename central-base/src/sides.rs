//! The words by which a stage says who plays it (docs/COMPETITION_FILES.md, 3.2), read in one place by the
//! engine and by the validator, and who goes on from the groups of a cup that does not say it.
use crate::entrants::in_year;
use crate::json::Json;
use crate::pack::original;
use crate::rules::of_nations;
use crate::season::{stage_value, value, Season};

/// The bands of a table and the mark the game gives the clubs in each.
pub const BANDS: [(&str, u8); 5] = [("champion", 5), ("direct", 0), ("playoff_up", 1), ("playoff_down", 2), ("relegated", 3)];

/// A club by its place in a list of clubs: "table:3", "table:playoff_up:1", "stage:0:1", "stage:0:playoff_down:1",
/// "best:2:1" (the best of the second-placed of the groups), "best:1-2:1" (of the first two of each), "group:2:1" and
/// "stage:4:group:2:1" (the first of the second group inside one table), "entrant:5" (of the
/// book of a cup with groups), "thirds:1" (by the stage's table of the best thirds), and "nor_prm:12",
/// "nor_prm:playoff_down:1", "pol_first:stage:1:14" of another competition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Side<'a> {
    /// The other competition it comes from; `None` for the stage's own.
    pub of: Option<&'a str>,
    pub list: List,
    /// The place in the list, from 1.
    pub nth: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum List {
    /// The competition's table.
    Table,
    /// The clubs of its table with this mark.
    Band(u8),
    /// The order of a stage: a table's, or a knockout's winners and then the losers of its last round.
    Stage(usize),
    StageBand(usize, u8),
    /// The clubs in these places (from 1) of the groups, the best first.
    Best(usize, usize),
    /// The clubs of a group (from 1) inside the competition's table, or a stage's, in the order of the table.
    Group(usize),
    StageGroup(usize, usize),
    /// The clubs that entered a cup with groups, in the order of its book.
    Entrant,
    /// The best thirds of the groups in the places the stage's own table gives them (`by_the_table`).
    Thirds,
}

impl<'a> Side<'a> {
    pub fn read(name: &'a str) -> Option<Side<'a>> {
        let mut words: Vec<&str> = name.split(':').collect();
        let number = |word: &str| word.parse::<usize>().ok();
        let place = |word: &str| number(word).filter(|n| *n > 0);
        let band = |word: &str| BANDS.iter().find(|b| b.0 == word).map(|b| b.1);
        let nth = place(words.pop()?)?;
        let (of, words) = match *words.first()? {
            "" => return None,
            "table" => (None, &words[1..]),
            "stage" | "best" | "group" | "entrant" | "thirds" => (None, &words[..]),
            id => (Some(id), &words[1..]),
        };
        let list = match words {
            [] => List::Table,
            ["stage", k] => List::Stage(number(k)?),
            ["stage", k, mark] => List::StageBand(number(k)?, band(mark)?),
            ["group", g] => List::Group(place(g)?),
            ["stage", k, "group", g] => List::StageGroup(number(k)?, place(g)?),
            ["best", places] => {
                let (first, last) = places.split_once('-').unwrap_or((places, places));
                List::Best(place(first)?, place(last).filter(|n| Some(*n) >= place(first))?)
            }
            ["entrant"] => List::Entrant,
            ["thirds"] if of.is_none() => List::Thirds,
            [mark] => List::Band(band(mark)?),
            _ => return None,
        };
        Some(Side { of, list, nth })
    }
}

/// The places an item of `sides` names: its own, the ones of the list of a group, the ones a place is kept for (`first_of`, and
/// `without`), or the ones of a source (`{"from": ID, "places": [...]}`), which in a stage are of this season.
pub fn names(side: &Json) -> Vec<&str> {
    let lists = [std::slice::from_ref(side), side.arr(), side.get("first_of").arr(), side.get("without").arr(), side.get("places").arr()];
    lists.into_iter().flatten().filter_map(Json::str).collect()
}

/// The best thirds in the places of a table of the regulations: `rows` (`thirds` of a stage) has a word for each set of groups whose
/// thirds may go on, with a letter for each place, A for the first group. For thirds that come from these `groups` (from 0), who has
/// each place, as a place in `groups`; `None` when there is no row for them.
pub fn by_the_table(rows: &Json, groups: &[usize]) -> Option<Vec<usize>> {
    let read = |row: &str| row.bytes().map(|letter| groups.iter().position(|g| b'A' as usize + g == letter as usize)).collect::<Option<Vec<usize>>>();
    rows.arr().iter().filter_map(Json::str).filter(|row| row.len() == groups.len()).find_map(read)
}

/// The places of the competition `id` that this one takes clubs from in its season of `year`: in its entrants (`places`) and in
/// the sides of its stages.
pub fn taken<'a>(file: &'a Json, id: &str, year: i32) -> Vec<&'a str> {
    let season = Season { year, ..Season::default() };
    let sources = value(file, "entrants", &season).map_or(&[][..], Json::arr).iter().filter(|e| in_year(e, year as i64));
    let lists = sources.map(|e| e.get("places")).chain((0..file.get("stages").arr().len()).filter_map(|k| stage_value(file, k, "sides", &season)));
    lists.flat_map(|list| list.arr()).flat_map(names).filter(|side| Side::read(side).is_some_and(|s| s.of == Some(id))).collect()
}

/// The first of the numbers a stage has in the game: -1 for the competition's own table.
fn first_number(stage: &Json) -> Option<i64> {
    let number = stage.get("stage");
    number.arr().first().unwrap_or(number).int()
}

/// Who plays a stage of a cup that comes after groups and names nobody: the ones that go through (`qualify`, `best_runners_up`,
/// `best_thirds`), and then the clubs of the entry list that wait for it. In a knockout the first ones meet the last ones,
/// none of its own group, and the two of a group are in opposite halves; in groups the winners are dealt one by one, and
/// the seconds so that none meets its winner. A list for each group, or one alone; `None` when the numbers do not close.
pub fn from_the_groups(file: &Json, k: usize) -> Option<Vec<Vec<String>>> {
    let stages = file.get("stages").arr();
    let (stage, before) = (stages.get(k)?, stages.get(k.checked_sub(1)?)?);
    let number = |v: &Json| v.int().and_then(|n| usize::try_from(n).ok()).filter(|n| *n <= 256);
    if before.get("type").str() != Some("groups") {
        return None;
    }
    let (groups, first) = (number(before.get("count"))?, first_number(before)?);
    let name = |g: usize| if first + g as i64 == -1 { "table".to_string() } else { format!("stage:{}", first + g as i64) };
    // (the club, its group)
    let mut through: Vec<(String, Option<usize>)> = (1..=number(before.get("qualify")).unwrap_or(1)).flat_map(|place| (0..groups).map(move |g| (place, g))).map(|(place, g)| (format!("{}:{place}", name(g)), Some(g))).collect();
    for (best, place) in [("best_runners_up", 2), ("best_thirds", 3)] {
        through.extend((1..=number(before.get(best)).unwrap_or(0)).map(|n| (format!("best:{place}:{n}"), None)));
    }
    let size = before.get("size");
    // how many the groups take of the entry list, when the file says
    let in_groups = if size.arr().is_empty() { number(size).map(|n| n * groups) } else { Some(size.arr().iter().filter_map(number).sum()) };
    let mut waits = |want: usize| {
        let own = through.len();
        through.extend((own..want).filter_map(|n| Some((format!("entrant:{}", in_groups? + n - own + 1), None))));
        through.len() == want
    };
    if stage.get("type").str() == Some("groups") {
        let (count, size) = (number(stage.get("count"))?, number(stage.get("size"))?);
        if count == 0 || !waits(count * size) {
            return None;
        }
        let mut out = vec![Vec::new(); count];
        for (n, (club, _)) in through.into_iter().enumerate() {
            let (place, g) = (n / groups.max(1), n % groups.max(1));
            out[(g + place * (g / count + 1)) % count].push(club);
        }
        return out.iter().all(|g| g.len() == size).then_some(out);
    }
    let teams = stage.at("rounds.0.teams").arr();
    let want = teams.get(2).and_then(number).filter(|n| *n > 0).or(teams.first().and_then(number))?;
    if want < 2 || want % 2 != 0 || !waits(want) {
        return None;
    }
    let ties = want / 2;
    for tie in 0..ties {
        let last = want - 1 - tie;
        if through[tie].1.is_some() && through[tie].1 == through[last].1 && ties > 1 {
            through.swap(last, if tie + 1 < ties { last - 1 } else { last + 1 });
        }
    }
    let order = (0..ties).step_by(2).chain((1..ties).step_by(2));
    Some(vec![order.flat_map(|tie| [through[tie].0.clone(), through[want - 1 - tie].0.clone()]).collect()])
}

/// The rules of groups that do not say them (the original's continental cups have them in their code): as many round
/// robins as the calendar has days for, three points for a win and one for a draw, goal difference and then goals, and the
/// first places going on, as many as the next stages take of each group.
pub fn rules_of_the_groups(file: &mut Json) {
    let sides: Vec<String> = file.get("stages").arr().iter().flat_map(|s| s.get("sides").arr()).flat_map(names).map(str::to_string).collect();
    for k in 0..file.get("stages").arr().len() {
        let stage = file.at(&format!("stages.{k}")).clone();
        let Some(first) = first_number(&stage).filter(|_| stage.get("type").str() == Some("groups")) else { continue };
        let size = stage.get("size");
        let size = size.arr().iter().chain([size]).filter_map(Json::int).max().unwrap_or(4).max(2);
        let days = ["rounds", "rounds_by_group.0", "rounds_by_group_half.0"].iter().map(|m| stage.at(m).arr().len() as i64).max().unwrap_or(0);
        let these = first..first + stage.get("count").int().unwrap_or(1).max(1);
        let goes = sides.iter().filter_map(|s| Side::read(s)).filter(|s| s.of.is_none()).filter_map(|s| match s.list {
            List::Table if these.contains(&-1) => Some(s.nth as i64),
            List::Stage(n) if these.contains(&(n as i64)) => Some(s.nth as i64),
            _ => None,
        }).max().unwrap_or(0);
        let own: [(&str, Json); 6] = [("legs", (days / (size + size % 2 - 1)).max(1).into()), ("points_win", 3i64.into()), ("points_draw", 1i64.into()),
            ("tiebreaks", vec![Json::from("goal_difference"), "goals_for".into()].into()), ("bits", 40i64.into()), ("qualify", goes.into())];
        for (member, value) in own {
            let main = if member == "qualify" { "rules.promotion.direct".to_string() } else { format!("rules.{member}") };
            if stage.get(member).is_null() && file.at(&main).is_null() {
                file.set(&format!("stages.{k}.{member}"), value);
            }
        }
    }
}

/// Writes in the file of a cup with groups what it leaves to the hub, the rules of the groups and who goes on from them:
/// what the engine plays and what the validator looks at.
pub fn complete(file: &mut Json) {
    // (the groups a cup goes on to after its own knockout have rules too, and the file says who is in them)
    if matches!(file.at("class.type").str(), Some("cup" | "super_cup")) && file.get("stages").arr().len() > 1 {
        rules_of_the_groups(file);
    }
    if file.at("class.type").str() != Some("group_cup") {
        return;
    }
    rules_of_the_groups(file);
    for k in 1..file.get("stages").arr().len() {
        if file.at(&format!("stages.{k}.sides")).is_null() {
            if let Some(mut lists) = from_the_groups(file, k) {
                let sides: Json = if lists.len() == 1 && file.at(&format!("stages.{k}.type")).str() != Some("groups") {
                    lists.remove(0).into_iter().map(Json::from).collect::<Vec<_>>().into()
                } else {
                    lists.into_iter().map(|l| Json::from(l.into_iter().map(Json::from).collect::<Vec<_>>())).collect::<Vec<_>>().into()
                };
                file.set(&format!("stages.{k}.sides"), sides);
            }
        }
    }
    // a place where only the best of the groups go on is a play-off's until all of them are over: a national team that is out sends
    // its players back
    let stages = file.get("stages").arr();
    let own = stages.iter().find(|s| s.get("type").str() == Some("groups") && first_number(s) == Some(-1)).map_or(&Json::Null, |s| s.get("qualify"));
    let direct = own.int().or(file.at("rules.promotion.direct").int()).unwrap_or(0);
    let best = |side: Side| match (side.of, side.list) {
        (None, List::Best(_, last)) => Some(last as i64),
        (None, List::Thirds) => Some(3),
        _ => None,
    };
    let last = stages.iter().flat_map(|s| s.get("sides").arr().iter().chain(s.get("pots").arr())).flat_map(names).filter_map(|s| best(Side::read(s)?)).max().unwrap_or(0);
    let ours = file.get("engine").str() == Some("data") || file.get("id").str().is_none_or(|id| original(id).is_none());
    if ours && of_nations(file) && last - direct > file.at("rules.promotion.playoff_up").int().unwrap_or(0) {
        file.set("rules.promotion.playoff_up", last - direct);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_places_taken_from_another_competition() {
        let file = Json::parse(r#"{"entrants": [{"hosts": true}, {"places": ["q:1", "stage:0:1", "q:stage:9:2", "r:1"]}, {"until": 2003, "places": ["q:7"]}],
            "stages": [{"sides": [["q:best:3:1", "table:1"], ["r:5"]]},
                {"sides": ["q:2", {"nation": "bra"}, {"first_of": ["table:2", "r:6"], "without": ["s:1"]}, {"from": "s", "places": ["s:2", "table:1"]}], "variants": [{"from": 2010, "sides": ["q:3"]}]}]}"#).unwrap();
        assert_eq!((taken(&file, "q", 2004), taken(&file, "r", 2004), taken(&file, "s", 2004)), (vec!["q:1", "q:stage:9:2", "q:best:3:1", "q:2"], vec!["r:1", "r:5", "r:6"], vec!["s:1", "s:2"]));
        assert_eq!(names(file.at("stages.1.sides.3")), ["s:2", "table:1"]);
        assert_eq!((taken(&file, "q", 2002)[2], taken(&file, "q", 2010)[3]), ("q:7", "q:3"), "the ones of its year");
    }

    /// The thirds of the European finals of 24 teams: 1B, 1C, 1E and 1F meet them by the row of their groups.
    #[test]
    fn the_thirds_by_a_table() {
        let rows = Json::parse(r#"["ADBC", "AEBC", "FEDC"]"#).unwrap();
        // the thirds as they were placed: of D, of A, of C and of B; 1B meets the one of A, the second of them
        assert_eq!(by_the_table(&rows, &[3, 0, 2, 1]), Some(vec![1, 0, 3, 2]));
        assert_eq!(by_the_table(&rows, &[5, 4, 3, 2]), Some(vec![0, 1, 2, 3]));
        assert_eq!((by_the_table(&rows, &[0, 1, 2, 5]), by_the_table(&rows, &[0, 3, 1]), by_the_table(&Json::Null, &[0])), (None, None, None));
    }

    /// The cups of the library with groups, and the shape of the ties: nobody twice, nobody against its own group's.
    #[test]
    fn who_goes_on_from_the_groups() {
        let cup = |groups: &str, next: &str| Json::parse(&format!(r#"{{"class": {{"type": "group_cup"}}, "stages": [{groups}, {next}]}}"#)).unwrap();
        let sides = |groups: &str, next: &str| from_the_groups(&cup(groups, next), 1).map(|l| l.iter().map(|g| g.join(" ")).collect::<Vec<_>>());
        let two = r#"{"type": "groups", "stage": [-1, 0], "count": 2, "size": 4, "qualify": 2}"#;
        assert_eq!(sides(two, r#"{"type": "knockout", "stage": 1, "rounds": [{"teams": [4, 2, 4, 0]}]}"#).unwrap(), ["table:1 stage:0:2 stage:0:1 table:2"]);
        assert_eq!(sides(two, r#"{"type": "knockout", "stage": 1, "rounds": [{"teams": [8, 4, 8, 0]}]}"#).unwrap(), ["table:1 entrant:12 table:2 entrant:10 stage:0:1 entrant:11 stage:0:2 entrant:9"]);
        assert_eq!(sides(two, r#"{"type": "knockout", "stage": 1, "rounds": [{"teams": [2, 1, 2, 0]}]}"#), None, "four go through");
        let eight = r#"{"type": "groups", "stage": [-1, 6], "count": 8, "size": 4, "qualify": 2}"#;
        let ties = sides(eight, r#"{"type": "knockout", "stage": 7, "rounds": [{"teams": [16, 8, 16, 0]}]}"#).unwrap();
        let clubs: Vec<&str> = ties[0].split(' ').collect();
        let group = |c: &str| c.rsplit_once(':').unwrap().0.to_string();
        assert!(clubs.chunks(2).all(|t| group(t[0]) != group(t[1])), "{ties:?}");
        for g in 0..8 {
            let of = if g == 0 { "table".to_string() } else { format!("stage:{}", g - 1) };
            let at: Vec<usize> = clubs.iter().enumerate().filter(|(_, c)| group(c) == of).map(|(k, _)| k / 8).collect();
            assert_eq!(at.len() + at.iter().sum::<usize>(), 3, "{of} is in the two halves: {ties:?}");
        }
        let four = sides(eight, r#"{"type": "groups", "stage": [7, 10], "count": 4, "size": 4, "qualify": 2}"#).unwrap();
        for g in &four {
            let of: std::collections::BTreeSet<String> = g.split(' ').map(group).collect();
            assert_eq!(of.len(), 4, "{four:?}");
        }
        assert_eq!(four[0], "table:1 stage:3:1 stage:2:2 stage:5:2");
        // an odd number of groups, the one in the middle against another's
        let three = r#"{"type": "groups", "stage": [-1, 1], "count": 3, "size": 4, "qualify": 2}"#;
        let six = sides(three, r#"{"type": "knockout", "stage": 2, "rounds": [{"teams": [6, 3, 6, 0]}]}"#).unwrap();
        assert!(six[0].split(' ').collect::<Vec<_>>().chunks(2).all(|t| group(t[0]) != group(t[1])), "{six:?}");
        let mut doc = cup(two, r#"{"type": "knockout", "stage": 1, "rounds": [{"teams": [4, 2, 4, 0]}]}"#);
        complete(&mut doc);
        assert_eq!(doc.at("stages.1.sides.1").str(), Some("stage:0:2"));
        // the thirds of which some go on are in a play-off, and not out, between national teams; without them nobody is
        let of = |more: &str, next: &str, club_type: i64| {
            let groups = format!(r#"{{"type": "groups", "stage": [-1, 1], "count": 3, "size": 4, "qualify": 2{more}}}"#);
            let mut doc = cup(&groups, &format!(r#"{{"type": "knockout", "stage": 2, {next}}}"#));
            doc.set("rules.club_type", club_type);
            complete(&mut doc);
            doc.at("rules.promotion.playoff_up").int()
        };
        let (best, eight, six) = (r#", "best_thirds": 2"#, r#""rounds": [{"teams": [8, 4, 8, 0]}]"#, r#""rounds": [{"teams": [6, 3, 6, 0]}]"#);
        let drawn = r#""pots": [["table:1"], ["best:3:1"]], "rounds": [{"teams": [2, 1, 2, 0]}]"#;
        let by_table = r#""sides": ["table:1", "thirds:1"], "thirds": ["A", "B", "C"], "rounds": [{"teams": [2, 1, 2, 0]}]"#;
        assert_eq!((of(best, eight, 4), of("", drawn, 4), of("", by_table, 4), of("", six, 4), of(best, eight, 2)), (Some(1), Some(1), Some(1), None, None));
        // the rules a file leaves out: three days for three clubs are one round robin, and two go on from each
        let bare = r#"{"type": "groups", "stage": [-1, 0], "count": 2, "size": 3, "rounds": [{}, {}, {}]}"#;
        let mut doc = cup(bare, r#"{"type": "knockout", "stage": 1, "sides": ["table:1", "stage:0:2", "stage:0:1", "table:2"], "rounds": [{"teams": [4, 2, 4, 0]}]}"#);
        complete(&mut doc);
        let own = |m: &str| doc.at(&format!("stages.0.{m}")).int();
        assert_eq!((own("legs"), own("points_win"), own("bits"), own("qualify")), (Some(1), Some(3), Some(40), Some(2)));
        for (id, text) in crate::library::LIBRARY {
            let mut file = Json::parse(text).unwrap();
            let rules = file.at("stages.0.bits").clone();
            complete(&mut file);
            assert_eq!(*file.at("stages.0.bits"), rules, "{id}: the library says its own");
            let of_groups = file.at("class.type").str() == Some("group_cup");
            for (k, s) in file.get("stages").arr().iter().enumerate().skip(1).filter(|_| of_groups) {
                assert!(!s.get("sides").is_null() || ["hol_cup", "ita_c_cup"].contains(id), "{id} {k}"); // groups the file does not count
            }
        }
    }

    #[test]
    fn the_words_of_the_sides() {
        let side = |of, list, nth| Some(Side { of, list, nth });
        for (name, read) in [
            ("table:3", side(None, List::Table, 3)),
            ("table:playoff_up:1", side(None, List::Band(1), 1)),
            ("stage:0:2", side(None, List::Stage(0), 2)),
            ("stage:12:relegated:1", side(None, List::StageBand(12, 3), 1)),
            ("best:2:1", side(None, List::Best(2, 2), 1)),
            ("best:1-2:3", side(None, List::Best(1, 2), 3)),
            ("entrant:5", side(None, List::Entrant, 5)),
            ("thirds:4", side(None, List::Thirds, 4)),
            ("group:2:1", side(None, List::Group(2), 1)),
            ("stage:4:group:1:3", side(None, List::StageGroup(4, 1), 3)),
            ("bra_reg_rio:group:2:6", side(Some("bra_reg_rio"), List::Group(2), 6)),
            ("bra_reg_rio:stage:0:group:2:6", side(Some("bra_reg_rio"), List::StageGroup(0, 2), 6)),
            ("nor_prm:12", side(Some("nor_prm"), List::Table, 12)),
            ("nor_prm:playoff_down:1", side(Some("nor_prm"), List::Band(2), 1)),
            ("pol_first:stage:1:14", side(Some("pol_first"), List::Stage(1), 14)),
            ("pol_first:stage:1:champion:1", side(Some("pol_first"), List::StageBand(1, 5), 1)),
        ] {
            assert_eq!(Side::read(name), read, "{name}");
        }
        for name in ["", ":", "3", "uefa_euro:thirds:1", "thirds:0", "table", "table:", "table:0", "table:x", "table:-1", "table:up:1", "stage:1", "stage:x:1", "best:1", "best:2-1:1", "best:0:1", "table:1:2:3", ":3", "group:1", "group:0:1", "group:1:0", "stage:0:group:1", "stage:0:group:0:1"] {
            assert_eq!(Side::read(name), None, "{name}");
        }
    }
}
