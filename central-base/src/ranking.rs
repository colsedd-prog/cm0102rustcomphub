//! A ranking of clubs by points (`ranking`, docs/COMPETITION_FILES.md, 3.3), without the game: what the list of a file
//! says at the start of a career, and how each season played takes the place of one of the list's.
use std::collections::BTreeMap;

/// How many seasons the points of a list are of when its file does not say.
pub const SEASONS: i32 = 5;

/// What each club won in the seasons of the career, by the year of the season.
pub type Won = BTreeMap<i32, BTreeMap<u32, f64>>;

/// The points of the clubs as the season of `year` begins, of the last so many `seasons`: the ones of the `list`, less a part for each
/// season since the `first` of the career, and what each of those gave. A season gives out as many points as one of the list's did, each
/// club its share of what they all won, so that the scale of the list does not matter.
pub fn points(list: &[(u32, f64)], seasons: i32, first: i32, won: &Won, year: i32) -> BTreeMap<u32, f64> {
    let (seasons, gone) = (seasons.max(1), year.saturating_sub(first).max(0));
    let left = seasons.saturating_sub(gone).max(0) as f64 / seasons as f64;
    let mut out: BTreeMap<u32, f64> = list.iter().map(|(club, points)| (*club, points * left)).collect();
    let each = list.iter().map(|c| c.1).sum::<f64>() / seasons as f64;
    for (_, season) in won.iter().filter(|(y, _)| **y >= first && **y < year && **y >= year.saturating_sub(seasons)) {
        let all: f64 = season.values().sum();
        for (club, n) in season.iter().filter(|_| all > 0.0) {
            *out.entry(*club).or_default() += if each > 0.0 { n * each / all } else { *n };
        }
    }
    out
}

/// The place of each club with points, from 0, the most points first; the ones with as many share it.
pub fn places(points: &BTreeMap<u32, f64>) -> BTreeMap<u32, i32> {
    let mut order: Vec<(u32, f64)> = points.iter().map(|(club, n)| (*club, *n)).filter(|c| c.1 > 0.0).collect();
    order.sort_by(|a, b| b.1.total_cmp(&a.1));
    let first = |n: f64| order.partition_point(|c| c.1 > n) as i32;
    order.iter().map(|(club, n)| (*club, first(*n))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_season_takes_the_place_of_one_of_the_list() {
        let list = [(1, 100.0), (2, 50.0)];
        let of = |won: &Won, year: i32| points(&list, 5, 2001, won, year).into_iter().collect::<Vec<_>>();
        let mut won = Won::new();
        assert_eq!(of(&won, 2001), [(1, 100.0), (2, 50.0)]);
        assert_eq!(of(&won, 1999), [(1, 100.0), (2, 50.0)], "a season before the career's");
        // a season nobody played gives nothing; the list gave 30 points a season
        assert_eq!(of(&won, 2002), [(1, 80.0), (2, 40.0)]);
        // the second club and one that is not in the list won it all, three points to one
        won.insert(2001, [(2, 6.0), (3, 2.0)].into());
        assert_eq!(of(&won, 2001), [(1, 100.0), (2, 50.0)], "the season being played does not count yet");
        assert_eq!(of(&won, 2002), [(1, 80.0), (2, 62.5), (3, 7.5)]);
        // five seasons later nothing is left of the list, and in the sixth the first season is out too
        won.insert(2006, [(1, 1.0)].into());
        assert_eq!(of(&won, 2006), [(1, 0.0), (2, 22.5), (3, 7.5)]);
        assert_eq!(of(&won, 2007), [(1, 30.0), (2, 0.0)]);
        assert_eq!(points(&[], 5, 2001, &won, 2002).into_iter().collect::<Vec<_>>(), [(2, 6.0), (3, 2.0)], "without a list, the points as they were won");
    }

    #[test]
    fn who_is_before_whom() {
        let places = places(&[(1, 0.0), (2, 22.5), (3, 7.5), (4, 22.5)].into());
        assert_eq!(places.into_iter().collect::<Vec<_>>(), [(2, 0), (3, 2), (4, 0)], "without points a club has no place");
    }
}
