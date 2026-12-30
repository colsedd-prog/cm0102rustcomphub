//! The order of clubs level on points where a file asks for more than the game's table has room for (`tiebreaks`,
//! docs/COMPETITION_FILES.md, 3.1): a fifth tie-break, the goals conceded, the cards, the lots, what a club did away
//! from home, its opponents, another list for three clubs or more. Without the game, for the engine and the validator to read the
//! list the same way.
use crate::json::Json;

/// A tie-break: a number of each club, the greater first (the cards and the goals conceded count down).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    GoalDifference,
    GoalsFor,
    Wins,
    HeadToHead,
    AwayGoals,
    Stored,
    GoalsAgainst,
    /// What each card weighs. A player sent off for two yellow cards has a red one alone.
    Cards { yellow: i32, red: i32 },
    /// The place in the ranking the competition goes by (`ranking`).
    Ranking,
    Lots,
    /// Of the matches at home alone, or away.
    At(Ground, Of),
    /// The goals away from home in the matches between the clubs still level.
    HeadToHeadAwayGoals,
    /// The same of all the opponents a club met, added up.
    Opponents(Of),
    /// The half point of the table before, where the points came halved: who got it comes after, who lost it before.
    Rounding,
    /// The place in the table before.
    PlaceBefore,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    Home,
    Away,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Of {
    Points,
    Wins,
    GoalDifference,
    GoalsFor,
    GoalsAgainst,
}

/// The words of a list, each with what it is.
fn word(t: &Json) -> Vec<By> {
    let weighs = |member: &str, own: i64| t.get(member).int().unwrap_or(own).clamp(0, 99) as i32;
    vec![match t.str().or(t.get("by").str()).unwrap_or("") {
        "goal_difference" => By::GoalDifference,
        "goals_for" => By::GoalsFor,
        "wins" => By::Wins,
        "head_to_head" => By::HeadToHead,
        "head_to_head_away_goals" => By::HeadToHeadAwayGoals,
        "away_goals" => By::AwayGoals,
        "away_wins" => By::At(Ground::Away, Of::Wins),
        "away_goal_difference" => By::At(Ground::Away, Of::GoalDifference),
        "away_goals_against" => By::At(Ground::Away, Of::GoalsAgainst),
        "home_goal_difference" => By::At(Ground::Home, Of::GoalDifference),
        "home_goals" => By::At(Ground::Home, Of::GoalsFor),
        "opponents_points" => By::Opponents(Of::Points),
        "opponents_goal_difference" => By::Opponents(Of::GoalDifference),
        "opponents_goals" => By::Opponents(Of::GoalsFor),
        "rounding" => By::Rounding,
        "place_before" => By::PlaceBefore,
        "ranking" => By::Ranking,
        "stored_order" => By::Stored,
        "goals_against" | "gols_contra" => By::GoalsAgainst,
        "fewest_cards" | "fair_play" => By::Cards { yellow: weighs("yellow", 1), red: weighs("red", 3) },
        "fewest_reds" => By::Cards { yellow: 0, red: 1 },
        "fewest_yellows" | "fair_play_amarelos" => By::Cards { yellow: 1, red: 0 },
        "fair_play_vermelhos_amarelos" => return vec![By::Cards { yellow: 0, red: 1 }, By::Cards { yellow: 1, red: 0 }],
        "lots" | "sorteio" => By::Lots,
        _ => return Vec::new(),
    }]
}

/// The tie-breaks of a list, in its order; a word nobody knows is passed over.
pub fn read(list: &Json) -> Vec<By> {
    list.arr().iter().flat_map(word).collect()
}

/// The ones of a list that have to be level too for a match to decide between two clubs (`level`): "all" of them, but for the lots,
/// which always tell two clubs apart; the ones up to the one it names; or none ("points").
pub fn up_to(list: &Json, level: &str) -> Vec<By> {
    let last = list.arr().iter().position(|t| t.str().or(t.get("by").str()) == Some(level));
    let taken = match (level, last) { ("points", _) => 0, (_, Some(k)) => k + 1, _ => list.arr().len() };
    list.arr().iter().take(taken).flat_map(word).filter(|by| !matches!(by, By::Lots | By::Stored)).collect()
}

/// The tie-breaks of a table that the four codes of the game's (`rules::TIEBREAKS`) do not say.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Asked {
    pub by: Vec<By>,
    /// The list for three level clubs or more (`tiebreaks_three`); empty when the file has none.
    pub three: Vec<By>,
}

impl Asked {
    /// `None` when the game's codes say it all.
    pub fn read(list: &Json, three: &Json) -> Option<Asked> {
        let asked = Asked { by: read(list), three: read(three) };
        let ours = |b: &By| !matches!(b, By::GoalDifference | By::GoalsFor | By::Wins | By::HeadToHead | By::AwayGoals | By::Stored);
        (asked.by.len() > 4 || asked.by.iter().any(ours) || !asked.three.is_empty()).then_some(asked)
    }

    pub fn all(&self) -> impl Iterator<Item = &By> {
        self.by.iter().chain(&self.three)
    }

    /// Whether what tells two clubs apart is more than a number of each one: which clubs are still level with them, and whom they met.
    /// The head-to-head is then of the clubs still level; without it, of all the ones with the same points, as the game works it out.
    pub fn among_the_level(&self) -> bool {
        !self.three.is_empty() || self.by.iter().any(|b| matches!(b, By::HeadToHeadAwayGoals | By::Opponents(_)))
    }

    /// The four codes the game's table has for such a list: the first ones it knows and, when it comes after them, the
    /// head-to-head in the last place, for the game keeps those results only for a table that has it.
    pub fn codes(&self) -> u32 {
        let known = [By::GoalDifference, By::GoalsFor, By::Wins, By::HeadToHead, By::AwayGoals, By::Stored];
        let mut codes: Vec<u32> = self.by.iter().filter_map(|b| known.iter().position(|k| k == b)).map(|k| k as u32 + 1).take(4).collect();
        if !codes.contains(&4) && self.all().any(|b| matches!(b, By::HeadToHead | By::HeadToHeadAwayGoals | By::Opponents(_))) {
            codes.truncate(3);
            codes.push(4);
        }
        codes.iter().rev().fold(0, |all, code| all << 8 | code)
    }
}

/// What a club did against another in a table.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Met {
    pub points: i32,
    pub wins: i32,
    pub scored: i32,
    pub taken: i32,
    pub away_goals: i32,
}

/// The places of some clubs level on points, from 0 on; the ones nothing tells apart have the same one. The list says it for two clubs and,
/// without a `three` of its own, for more. A tie-break that leaves two of three or more level gives them the list for two, from its
/// beginning; without a `three`, the next ones go on. The head-to-head is of the matches among the clubs still level: the points and
/// then what the file asks of all the matches too, of the wins and the goals.
pub fn places(clubs: usize, by: &[By], three: &[By], value: &dyn Fn(usize, &By) -> i32, met: &dyn Fn(usize, usize) -> Met) -> Vec<usize> {
    let among = |k: usize, level: &[usize], first: &By| {
        let sum = |of: &dyn Fn(Met) -> i32| level.iter().filter(|j| **j != k).map(|j| of(met(k, *j))).sum::<i32>();
        match first {
            By::HeadToHeadAwayGoals => vec![sum(&|m| m.away_goals)],
            By::HeadToHead => [sum(&|m| m.points)].into_iter().chain(by.iter().chain(three).filter_map(|b| match b {
                By::GoalDifference => Some(sum(&|m| m.scored - m.taken)),
                By::GoalsFor => Some(sum(&|m| m.scored)),
                By::Wins => Some(sum(&|m| m.wins)),
                _ => None,
            })).collect(),
            _ => vec![value(k, first)],
        }
    };
    let mut out = vec![0; clubs];
    // the clubs still level, their first place and the tie-breaks left
    let mut open = vec![((0..clubs).collect::<Vec<_>>(), 0, if clubs > 2 && !three.is_empty() { three } else { by })];
    while let Some((level, mut place, list)) = open.pop() {
        let Some((first, rest)) = list.split_first().filter(|_| level.len() > 1) else {
            level.iter().for_each(|k| out[*k] = place);
            continue;
        };
        let mut has: Vec<(Vec<i32>, usize)> = level.iter().map(|k| (among(*k, &level, first), *k)).collect();
        has.sort_by(|a, b| b.0.cmp(&a.0));
        for run in has.chunk_by(|a, b| a.0 == b.0) {
            let two_left = !three.is_empty() && level.len() > 2 && run.len() == 2;
            open.push((run.iter().map(|x| x.1).collect(), place, if two_left { by } else { rest }));
            place += run.len();
        }
    }
    out
}

/// The lot of a club in a competition's season: the greater goes first. It is drawn from nothing the game draws from, and is
/// the same each time it is asked; another season, or another competition, has others.
pub fn lot(club: u32, competition: &str, year: i32) -> i32 {
    let bytes = competition.bytes().chain(year.to_le_bytes()).chain(club.to_le_bytes());
    let mut h = bytes.fold(0x811c_9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193));
    // (the numbers of two clubs may differ in a bit: stirred, every bit of the lot does)
    for (shift, by) in [(16, 0x85eb_ca6bu32), (13, 0xc2b2_ae35), (16, 1)] {
        h = (h ^ h >> shift).wrapping_mul(by);
    }
    (h >> 2) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_list_asks_for() {
        let list = |text: &str| Json::parse(text).unwrap();
        let of = |text: &str| Asked::read(&list(text), &Json::Null);
        let cards = |yellow, red| By::Cards { yellow, red };
        // the game's own four: nothing of ours
        assert_eq!((of(r#"["wins", "goal_difference", "goals_for", "head_to_head"]"#), of(r#"["wins"]"#)), (None, None));
        // Brazil: the fourth is the head-to-head, and then the red cards, the yellow ones and the lots
        let cbf = of(r#"["wins", "goal_difference", "goals_for", "head_to_head", "fewest_reds", "fewest_yellows", "lots"]"#).unwrap();
        assert_eq!(cbf.by, [By::Wins, By::GoalDifference, By::GoalsFor, By::HeadToHead, cards(0, 1), cards(1, 0), By::Lots]);
        assert_eq!((cbf.codes(), cbf.among_the_level()), (0x0402_0103, false));
        assert_eq!(of(r#"["wins", "fair_play_vermelhos_amarelos", "sorteio"]"#).unwrap().by, [By::Wins, cards(0, 1), cards(1, 0), By::Lots]);
        // the weights, and the head-to-head late in the list
        let uefa = of(r#"["goal_difference", "goals_for", "away_goals", "wins", {"by": "fewest_cards", "red": 4}, "head_to_head", "fair_play"]"#).unwrap();
        assert_eq!((&uefa.by[4..], uefa.codes()), (&[cards(1, 4), By::HeadToHead, cards(1, 3)][..], 0x0405_0201));
        assert_eq!(of(r#"["lots", "coin"]"#).map(|a| (a.by.clone(), a.codes())), Some((vec![By::Lots], 0)));
        // what is of the matches away and of the opponents is ours, and the game keeps who met whom for the last
        let league_phase = of(r#"["goal_difference", "goals_for", "away_goals", "wins", "away_wins", "opponents_points"]"#).unwrap();
        assert_eq!((&league_phase.by[4..], league_phase.codes(), league_phase.among_the_level()), (&[By::At(Ground::Away, Of::Wins), By::Opponents(Of::Points)][..], 0x0405_0201, true));
        // another list for three: the head-to-head of that one alone
        let three = Asked::read(&list(r#"["goal_difference", "goals_for"]"#), &list(r#"["head_to_head", "goal_difference"]"#)).unwrap();
        assert_eq!((three.codes(), three.among_the_level()), (0x0004_0201, true));
        // the club coefficient of UEFA, the last of its list
        assert_eq!(of(r#"["wins", "ranking"]"#).map(|a| (a.by.clone(), a.codes())), Some((vec![By::Wins, By::Ranking], 3)));
        // the table before, whose points came halved
        assert_eq!(of(r#"["rounding", "place_before"]"#).map(|a| (a.by.clone(), a.codes(), a.among_the_level())), Some((vec![By::Rounding, By::PlaceBefore], 0, false)));
    }

    #[test]
    fn what_has_to_be_level() {
        let list = Json::parse(r#"["goal_difference", "head_to_head", {"by": "fewest_cards", "red": 4}, "lots"]"#).unwrap();
        let cards = By::Cards { yellow: 1, red: 4 };
        assert_eq!(["all", "points", "head_to_head", "lots"].map(|level| up_to(&list, level)), [vec![By::GoalDifference, By::HeadToHead, cards], vec![], vec![By::GoalDifference, By::HeadToHead], vec![By::GoalDifference, By::HeadToHead, cards]]);
    }

    /// Four clubs level on points: who beat whom, and what each one has in all.
    #[test]
    fn the_places_of_level_clubs() {
        let by = |text: &str| read(&Json::parse(text).unwrap());
        // 0 beat 1, 1 beat 2, 2 beat 0 by more; 3 drew with all of them
        let score = |a: usize, b: usize| match (a, b) { (0, 1) | (1, 2) => (1, 0), (2, 0) => (3, 0), (1, 0) | (2, 1) => (0, 1), (0, 2) => (0, 3), _ => (1, 1) };
        let met = |a: usize, b: usize| { let (scored, taken): (i32, i32) = score(a, b); Met { points: if scored == taken { 1 } else { 3 * (scored > taken) as i32 }, wins: (scored > taken) as i32, scored, taken, away_goals: scored } };
        let of = |clubs: usize, two: &str, three: &str, difference: [i32; 4]| places(clubs, &by(two), &by(three), &|k, by| if *by == By::GoalDifference { difference[k] } else { 0 }, &met);
        // of the head-to-head among the ones still level: 2 has the best goals of the three, and of 0 and 1 alone 0 won
        assert_eq!(of(3, r#"["head_to_head", "goal_difference"]"#, "[]", [0; 4]), [2, 1, 0]);
        assert_eq!(of(3, r#"["goal_difference", "head_to_head"]"#, "[]", [5, 5, 9, 0]), [1, 2, 0]);
        // only between two (Brazil): three level in everything stay level, and with one of them apart the other two are two
        let (two, three) = (r#"["goal_difference", "head_to_head"]"#, r#"["goal_difference"]"#);
        assert_eq!((of(3, two, three, [0; 4]), of(3, two, three, [5, 5, 9, 0]), of(2, two, three, [0; 4])), (vec![0, 0, 0], vec![1, 2, 0], vec![0, 1]));
        // first the matches among them when they are more than two (Venezuela)
        let (two, three) = (r#"["goal_difference", "head_to_head"]"#, r#"["head_to_head", "goal_difference"]"#);
        assert_eq!((of(2, two, three, [0, 7, 0, 0]), of(4, two, three, [0, 7, 0, 0])), (vec![1, 0], vec![2, 1, 0, 3]));
        // the two it leaves level go by the list for two, from its beginning: 2 beat both, who drew
        let beaten = |a: usize, b: usize| if a == 2 { Met { points: 3, wins: 1, scored: 1, ..Met::default() } } else if b == 2 { Met { taken: 1, ..Met::default() } } else { Met { points: 1, ..Met::default() } };
        assert_eq!(places(3, &by(two), &by(r#"["head_to_head"]"#), &|k, by| (*by == By::GoalDifference && k == 1) as i32, &beaten), [2, 1, 0]);
        assert_eq!(of(0, two, three, [0; 4]), [0; 0]);
    }

    /// The lots: the same when asked again, every place as likely for each club, and other ones in another season.
    #[test]
    fn the_lots() {
        let order = |year: i32, of: &str| { let mut clubs: Vec<u32> = (700..704).collect(); clubs.sort_by_key(|c| -lot(*c, of, year)); clubs };
        assert_eq!(order(2001, "bra_nat_first"), order(2001, "bra_nat_first"));
        let mut first = [0; 4];
        let mut changed = 0;
        for year in 2001..3001 {
            first[(order(year, "bra_nat_first")[0] - 700) as usize] += 1;
            changed += (order(year, "bra_nat_first") != order(year + 1, "bra_nat_first")) as i32 + (order(year, "bra_nat_first") != order(year, "bra_nat_second")) as i32;
        }
        assert!(first.iter().all(|n| (200..300).contains(n)), "{first:?}");
        assert!(changed > 1850, "{changed} of 2000"); // (one in 24 is the same order by chance)
        let lots: std::collections::BTreeSet<i32> = (0..4000).map(|club| lot(club, "x", 2001)).collect();
        assert!(lots.len() == 4000 && lots.iter().all(|n| *n >= 0));
    }
}
