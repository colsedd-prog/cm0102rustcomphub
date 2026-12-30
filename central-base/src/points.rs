//! Points that do not come from the matches of a table: the ones a club begins with (`starting_points`) and the averages of
//! several seasons by which a league sends clubs down (`class.modes.relegation`: "average_3_seasons").

use crate::json::Json;

/// The points a club begins a table with (`starting_points`), by its `place` (from 1) among the clubs of the table and the
/// points it `won` before: a list by the place; or `{"places": [...], "by_points": [{"from", "points"}, ...]}`, where the band
/// of the points won before adds its own, and below the first band a club begins with nothing at all.
pub fn at_start(given: &Json, place: usize, won: i64) -> i64 {
    let list = if given.arr().is_empty() { given.get("places") } else { given };
    let own = place.checked_sub(1).and_then(|k| list.arr().get(k)).and_then(Json::int).unwrap_or(0);
    let bands = given.get("by_points").arr();
    let of = |b: &&Json| b.get("from").int().unwrap_or(0);
    match bands.iter().filter(|b| won >= of(b)).max_by_key(of) {
        Some(band) => own + band.get("points").int().unwrap_or(0),
        None if bands.is_empty() => own,
        None => 0,
    }
}

/// How a league sends clubs down by the points a match of several seasons.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Averages {
    /// The seasons that count, the one being played among them.
    pub seasons: usize,
    /// How many go down by them, of the ones the league sends down.
    pub down: usize,
    /// The table whose points and matches are the season's: of a stage, or the season's own.
    pub stage: Option<usize>,
}

/// The averages of a league, when its file relegates by them; `value` reads a member in the season.
pub fn averages<'a>(value: impl Fn(&str) -> &'a Json) -> Option<Averages> {
    value("class.modes.relegation").str().filter(|m| *m == "average_3_seasons")?;
    let of = value("modes_params.averages");
    let number = |member: &str| of.get(member).int().filter(|n| *n >= 0).map(|n| n as usize);
    // the table that adds up the whole season, when the league has one and the file says no other (stage by stage: a variant
    // gives the ones it changes alone)
    let sum = || (0..).map(|k| format!("stages.{k}")).take_while(|at| !value(at).is_null())
        .find(|at| value(&format!("{at}.carry")).str() == Some("sum")).and_then(|at| value(&format!("{at}.stage")).int()).map(|k| k as usize);
    let stage = of.get("table").str().map_or_else(sum, |t| t.strip_prefix("stage:").and_then(|k| k.parse().ok()));
    let down = number("relegated").unwrap_or_else(|| value("rules.promotion.relegated").int().unwrap_or(0).max(0) as usize);
    Some(Averages { seasons: number("seasons").unwrap_or(3).clamp(2, 3), down, stage })
}

/// The points and the matches of the seasons of a club that count, the one being played first: the count begins again when it
/// was out of the division (`None`).
pub fn counted(seasons: &[Option<(i64, i64)>]) -> (i64, i64) {
    seasons.iter().map_while(|s| *s).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1))
}

/// The clubs that go down by their averages, the last one first: the `count` with the fewest points a match. `clubs` has the
/// points and the matches of each, in the order of the season's table: of two level, the lower there goes. A club of `out`
/// (it goes down by the table already) and one that has not played are not judged.
pub fn worst(clubs: &[(i64, i64)], out: &[usize], count: usize) -> Vec<usize> {
    let mut list: Vec<usize> = (0..clubs.len()).filter(|k| clubs[*k].1 > 0 && !out.contains(k)).collect();
    list.sort_by(|a, b| (clubs[*a].0 * clubs[*b].1).cmp(&(clubs[*b].0 * clubs[*a].1)).then(b.cmp(a)));
    list.truncate(count);
    list
}

/// How many the averages still send down at the end of a season: the ones its rules ask for (`asked`) and the ones `beaten` in its matches
/// for staying, less the ones that are `down`. A club that is down by the averages and is beaten too is one alone.
pub fn lacking(asked: usize, beaten: usize, down: usize) -> usize {
    (asked + beaten).saturating_sub(down)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::season::{value, Season};

    #[test]
    fn a_table_that_does_not_begin_at_zero() {
        let list = Json::parse("[2, 1, 0, -1]").unwrap();
        assert_eq!([0, 1, 2, 3, 4, 5].map(|place| at_start(&list, place, 40)), [0, 2, 1, 0, -1, 0]);
        // Portugal: by the place, and more for each five points from ten on
        let bands = Json::parse(r#"{"places": [6, 5, 4, 3, 2, 1], "by_points": [{"from": 10, "points": 0}, {"from": 15, "points": 1}, {"from": 20, "points": 2}]}"#).unwrap();
        assert_eq!([(1, 27), (1, 14), (6, 15), (6, 9), (1, 0)].map(|(place, won)| at_start(&bands, place, won)), [8, 6, 2, 0, 0]);
        assert_eq!(at_start(&Json::Null, 1, 30), 0);
    }

    /// Argentina: the last of the year's table, by its match for staying, and the worst average of the others.
    #[test]
    fn one_club_is_not_two() {
        let clubs = [(60, 32), (40, 32), (28, 32), (25, 32), (20, 32)];
        let by_averages = worst(&clubs, &[], 1); // asked before the match
        assert_eq!((by_averages.clone(), lacking(1, 1, 2)), (vec![4], 0), "another one was beaten in it");
        assert_eq!((lacking(1, 1, 1), worst(&clubs, &by_averages, 1)), (1, vec![3]), "the same: the next of the averages goes too");
        assert_eq!(lacking(2, 0, 2), 0);
    }

    #[test]
    fn the_averages_of_a_league() {
        let file = |text: &str| Json::parse(text).unwrap();
        let of = |f: &Json| averages(|path| f.at(path));
        let league = file(r#"{"class": {"modes": {"relegation": "average_3_seasons"}}, "rules": {"promotion": {"relegated": 2}}}"#);
        assert_eq!(of(&league), Some(Averages { seasons: 3, down: 2, stage: None }));
        let two = file(r#"{"class": {"modes": {"relegation": "average_3_seasons"}}, "rules": {"promotion": {"relegated": 3}}, "modes_params": {"averages": {"seasons": 2, "relegated": 1, "table": "stage:1"}}}"#);
        assert_eq!(of(&two), Some(Averages { seasons: 2, down: 1, stage: Some(1) }));
        assert_eq!(of(&file(r#"{"rules": {"promotion": {"relegated": 3}}}"#)), None);
        let halves = |of_file: &str| of(&file(&format!(r#"{{"class": {{"modes": {{"relegation": "average_3_seasons"}}}}, "stages": [{{"stage": 0}}, {{"stage": 1, "carry": "sum"}}] {of_file}}}"#))).map(|a| a.stage);
        assert_eq!((halves(""), halves(r#", "modes_params": {"averages": {"table": "table"}}"#)), (Some(Some(1)), Some(None)));
        let year = file(r#"{"class": {"modes": {"relegation": "average_3_seasons"}}, "stages": [{"stage": 0}, {"stage": 1, "carry": "sum"}], "variants": [{"from": 2026, "stages": {"0": {"legs": 2}}}]}"#);
        let season = Season { year: 2026, ..Season::default() };
        assert_eq!(averages(|path| value(&year, path, &season).unwrap_or(&Json::Null)).map(|a| a.stage), Some(Some(1)));
        // a season out of the division begins the count again
        assert_eq!(counted(&[Some((30, 20)), Some((40, 38)), Some((50, 38))]), (120, 96));
        assert_eq!(counted(&[Some((30, 20)), None, Some((50, 38))]), (30, 20));
        assert_eq!(counted(&[None, Some((50, 38))]), (0, 0));
        // 1.5, 1.0, 0.5, 1.0 (the lower of the table goes first), 0.4, and one that has not played
        let clubs = [(57, 38), (38, 38), (19, 38), (76, 76), (8, 20), (0, 0)];
        assert_eq!((worst(&clubs, &[], 3), worst(&clubs, &[4], 2), worst(&clubs, &[], 9).len()), (vec![4, 2, 3], vec![2, 3], 5));
    }
}
