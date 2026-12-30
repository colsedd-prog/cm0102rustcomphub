//! What a competition is put right with (docs/COMPETITION_FILES.md, 3.6), without the game: who takes an
//! empty place, how many still go up, and the rounds of a season whose calendar is short of them.
use crate::calendar::fill;
use crate::json::{object, Json};
use crate::lang::Lang;
use crate::rounds::{self, Day, WEEKDAYS};
use crate::season::{in_season, Season};
use std::cmp::Reverse;

/// Puts a club in each place of a list that has none (0) or one that an earlier place has: the first of its `candidates`
/// that is in no place. Each place put right, who was in it and who came (0 when nobody can: the place then has none).
pub fn places(list: &mut [usize], candidates: impl Fn(usize) -> Vec<usize>) -> Vec<(usize, usize, usize)> {
    let wrong: Vec<usize> = (0..list.len()).filter(|k| list[*k] == 0 || list[..*k].contains(&list[*k])).collect();
    wrong.into_iter().map(|k| {
        let came = candidates(k).into_iter().find(|c| *c != 0 && !list.contains(c)).unwrap_or(0);
        (k, std::mem::replace(&mut list[k], came), came)
    }).collect()
}

/// How many clubs still change places between two levels: as many as the tables above send down (`marked`) or as their
/// rules say (`relegated`), up to the ones the level below may send up (`room`), without the ones that did (`up`) and the
/// ones refused.
pub fn still_to_move(marked: usize, relegated: usize, room: usize, up: usize, refused: usize) -> usize {
    marked.max(relegated).min(room).saturating_sub(up + refused)
}

/// How many more go down from a group that keeps its number of clubs (`rules.keeps_size`): as many as its file says, and one for each
/// that has `come` to it from above, less the ones that go `up` from it and the ones that are `out` already.
pub fn still_to_go_down(said: usize, come: usize, up: usize, out: usize) -> usize {
    (said + come).saturating_sub(up + out)
}

/// The rounds one round robin takes.
pub fn a_leg(clubs: i64) -> i64 {
    clubs - 1 + clubs % 2
}

/// How many of the round robins asked for the rounds there are hold; one where a club plays only so many `games`
/// (`opponents`), a round each.
pub fn legs_held(rounds: i64, asked: i64, clubs: i64, games: Option<i64>) -> i64 {
    asked.min(games.map_or(rounds / a_leg(clubs).max(1), |n| (rounds >= n) as i64))
}

/// A league's file with a calendar for so many `clubs` in the season, made by the generator, and its round robins: on the
/// days of its own calendar, or of its nation's season; clear of the days `taken` by its clubs' other competitions, when
/// there are enough others. A season that cannot hold them has a round robin less; the last one is played on any day of the
/// week before the league goes without it. `None` when even that does not fit. `games`: as in `legs_held`.
pub fn calendar(file: &Json, nation: &Json, season: &Season, clubs: i64, games: Option<i64>, taken: &[Day]) -> Option<(Json, i64)> {
    let now = in_season(file, season);
    let written: Vec<Json> = rounds::calendar(now.get("calendar"), season).ok().flatten().unwrap_or_default().iter().map(|r| r.json.clone()).collect();
    let mut days: Vec<(usize, &str)> = Vec::new();
    for day in written.iter().filter_map(|r| r.get("weekday").str()) {
        match days.iter_mut().find(|d| d.1 == day) {
            Some(d) => d.0 += 1,
            None => days.push((1, day)),
        }
    }
    days.sort_by_key(|d| Reverse(d.0));
    let main = days.first().map_or("sat", |d| d.1);
    let mut usual = object([("weekdays", vec![main.into(), if main == "sun" { "sat" } else { "sun" }.into()].into()), ("midweek", vec!["wed".into(), "tue".into()].into())]);
    let mut any_day = object([("weekdays", WEEKDAYS.map(Json::from).to_vec().into()), ("midweek", Json::Arr(Vec::new())), ("min_rest_days", 1i64.into())]);
    if let Some(n) = games {
        usual.set("rounds", n);
        any_day.set("rounds", n);
    }
    let needed = |legs: i64| games.unwrap_or(legs * a_leg(clubs));
    let own = written.first().zip(written.last()).filter(|_| written.len() > 9).map(|(a, b)| (a.get("date").clone(), b.get("date").clone()));
    let of_nation = (nation.at("season.start").clone(), nation.at("season.end").clone());
    for legs in (1..=season.legs.clamp(1, 8)).rev() {
        for generator in [&usual, &any_day].into_iter().take(1 + (legs == 1) as usize) {
            for (start, end) in own.iter().chain([&of_nation]) {
                // (the stages have their days after the table's; without them when nothing fits before)
                for (stages, taken) in [(now.get("stages"), taken), (now.get("stages"), &[][..]), (&Json::Null, &[][..])] {
                    let asked = object([("id", "mend".into()), ("identity", object([("nation", now.at("identity.nation").clone())])), ("class", object([("type", "league".into())])),
                        ("table", object([("clubs", clubs.into())])), ("rules", object([("legs", legs.into())])), ("stages", stages.clone()),
                        ("dates", object([("start", start.clone()), ("end", end.clone())])), ("generator", generator.clone())]);
                    let Ok(made) = fill(&asked, nation, season.year, taken, Lang::En) else { continue };
                    if (made.at("calendar.rounds").arr().len() as i64) < needed(legs) {
                        continue;
                    }
                    let rounds = made.at("calendar.rounds").clone();
                    let mut out = now.clone();
                    out.set("calendar", object([("rounds", rounds)]));
                    out.set("rules.legs", legs);
                    out.remove("generator");
                    return Some((out, legs));
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::LIBRARY;

    fn library(id: &str) -> Json {
        Json::parse(LIBRARY.iter().find(|(k, _)| *k == id).unwrap().1).unwrap()
    }

    #[test]
    fn who_takes_a_place() {
        let mut list = [7, 0, 9, 7, 0];
        let done = places(&mut list, |k| if k == 4 { vec![7, 9] } else { vec![9, 5, 3] });
        assert_eq!(list, [7, 5, 9, 3, 0]);
        assert_eq!(done, [(1, 0, 5), (3, 7, 3), (4, 0, 0)]);
        assert!(places(&mut [1, 2, 3], |_| vec![4]).is_empty());
    }

    #[test]
    fn who_still_moves() {
        assert_eq!(still_to_move(3, 3, 3, 3, 0), 0);
        assert_eq!(still_to_move(3, 3, 3, 0, 0), 3);
        assert_eq!(still_to_move(0, 3, 3, 0, 0), 3); // nobody has a mark
        assert_eq!(still_to_move(3, 3, 3, 2, 1), 0); // one had no ground
        assert_eq!(still_to_move(4, 4, 2, 2, 0), 0); // two come up, by the rules
    }

    /// The German fourth division: three by the file, two for sure while its first may still go up.
    #[test]
    fn who_still_goes_down() {
        assert_eq!(still_to_go_down(3, 0, 1, 2), 0); // one up, nobody from above
        assert_eq!(still_to_go_down(3, 0, 0, 2), 1); // its first lost the play-off
        assert_eq!(still_to_go_down(3, 2, 0, 2), 3);
        assert_eq!(still_to_go_down(3, 0, 4, 0), 0);
    }

    #[test]
    fn the_round_robins_the_rounds_hold() {
        let held = |rounds, asked, clubs| legs_held(rounds, asked, clubs, None);
        assert_eq!((held(38, 2, 20), held(37, 2, 20), held(18, 2, 20), held(38, 2, 19)), (2, 1, 0, 2));
        assert_eq!(held(9, 2, 0), 2);
        assert_eq!((legs_held(8, 1, 36, Some(8)), legs_held(7, 1, 36, Some(8)), legs_held(20, 1, 36, Some(8))), (1, 0, 1));
    }

    #[test]
    fn a_calendar_short_of_rounds_is_made_again() {
        for (id, nation) in [("eng_prm", "eng"), ("ita_ser_b", "ita"), ("kor_league", "kor"), ("bra_nat_first", "bra")] {
            let (file, nation) = (library(id), library(&format!("nation:{nation}")));
            for year in [2001, 2004] {
                let season = Season::of(&file, year);
                let (made, legs) = calendar(&file, &nation, &season, season.clubs, None, &[]).unwrap_or_else(|| panic!("{id} in {year}"));
                let rounds = crate::calendar::league_rounds(&made, year);
                assert!(rounds.len() as i64 >= legs * a_leg(season.clubs), "{id} in {year}: {} rounds", rounds.len());
                assert_eq!((made.at("rules.legs").int(), legs), (Some(legs), season.legs), "{id} in {year}");
                assert!(rounds.windows(2).all(|r| r[0].day < r[1].day), "{id} in {year}");
            }
        }
        // sixty clubs meet once
        let (file, nation) = (library("eng_prm"), library("nation:eng"));
        assert_eq!(calendar(&file, &nation, &Season::of(&file, 2001), 60, None, &[]).map(|m| m.1), Some(1));
        assert!(calendar(&file, &nation, &Season::of(&file, 2001), 400, None, &[]).is_none());
        // eight matches each, whatever the number of clubs
        let (made, legs) = calendar(&file, &nation, &Season { legs: 1, ..Season::of(&file, 2001) }, 36, Some(8), &[]).unwrap();
        assert_eq!((made.at("calendar.rounds").arr().len(), legs), (8, 1));
        // what no file should have: few clubs or none, no nation, no dates that can be read
        for clubs in [-1, 0, 1, 2, 3, i64::MAX / 4] {
            for legs in [-1, 0, 2, 9] {
                let season = Season { legs, ..Season::of(&file, 2001) };
                let made = calendar(&file, &nation, &season, clubs, None, &[]);
                assert_eq!(made.map(|m| m.1), if (2..4).contains(&clubs) { Some(legs.clamp(1, 8)) } else { None }, "{clubs} clubs, {legs} round robins");
            }
        }
        let mut odd = file.clone();
        odd.set("calendar", Json::from("x"));
        odd.set("stages", Json::from(3i64));
        calendar(&odd, &Json::Null, &Season::of(&file, 2001), 4, None, &[]);
        calendar(&Json::Null, &Json::parse(r#"{"season": {"start": "31/02", "end": 5}}"#).unwrap(), &Season::of(&file, 2001), 4, None, &[]);
    }
}
