//! The individual awards of a nation as its file lists them (`awards`, docs/COMPETITION_FILES.md, 8.9): what
//! each kind goes by, and the seasons they are of.

use crate::json::Json;
use crate::schema::Text2;

/// The members an award of a kind goes by, besides its name, its kind and its reputations.
pub fn goes_by(kind: &str) -> &'static [&'static str] {
    match kind {
        "team_of_week" => &["competition", "national", "formation"],
        "team_of_year" => &["competition", "national", "formation", "day"],
        "player_of_year" => &["competition", "national", "day", "by", "position", "age", "players", "matches"],
        "manager_of_year" => &["competition", "national", "day"],
        "player_of_month" => &["competition", "national", "months", "age"],
        "manager_of_month" => &["competition", "national", "months"],
        _ => &[],
    }
}

/// The first member the award cannot go without: its day or its months, and the competition of all but the players', who may
/// be the best of the whole nation.
pub fn lacks(award: &Json) -> Option<&'static str> {
    let kind = award.get("kind").str().unwrap_or("");
    let needs = ["day", "months", "competition"].into_iter().filter(|m| goes_by(kind).contains(m) && !(*m == "competition" && kind.starts_with("player")));
    needs.into_iter().find(|m| award.get(m).is_null())
}

/// A member that does not go with another one of the award, and why: the game has no way to give it by the two.
pub fn at_odds(award: &Json) -> Option<(&'static str, Text2)> {
    if award.get("kind").str() != Some("player_of_year") {
        return None;
    }
    let is = |member: &str, words: &[&str]| award.get(member).str().is_some_and(|w| words.contains(&w));
    if !award.get("competition").is_null() {
        return if !award.get("matches").is_null() {
            Some(("matches", ("the matches are the ones of the competition", "os jogos são os da competição")))
        } else if is("players", &["at_home", "nationals_at_home", "nationals_or_at_home"]) {
            Some(("players", ("in a competition it is \"nationals\" or \"foreigners\"", "numa competição é \"nationals\" ou \"foreigners\"")))
        } else if is("by", &["personality"]) {
            Some(("by", ("it is for the whole nation and the calendar year", "é do país inteiro e do ano do calendário")))
        } else {
            None
        };
    }
    match is("matches", &["calendar_year"]) {
        true if is("by", &["goals", "assists", "man_of_match"]) => Some(("by", ("the calendar year counts \"rating\" and \"personality\" alone", "o ano do calendário só conta \"rating\" e \"personality\""))),
        true if is("players", &["nationals_or_at_home"]) => Some(("players", ("the calendar year does not have it", "o ano do calendário não o tem"))),
        true if !award.get("position").is_null() => Some(("position", ("the calendar year does not have it", "o ano do calendário não a tem"))),
        false if is("by", &["personality"]) => Some(("by", ("it goes with \"matches\": \"calendar_year\"", "vai com \"matches\": \"calendar_year\""))),
        false if is("by", &["man_of_match"]) => Some(("by", ("it is of a competition", "é de uma competição"))),
        _ => None,
    }
}

/// A day of the year: the month and the day.
type Day = (u8, u8);

/// Whether an award given on a day is of a season of two years, "2026/27": one that crosses the new year and has ended by
/// then. In the middle of it, it is the award of the year.
pub fn of_two_years(start: Day, end: Day, given: Day) -> bool {
    end < start && given < start
}

/// The year in which the months an award has now begin, of the ones from `first` to `last` (1 to 12) on a day of a year and a
/// month: the season that is on or, between two of them, the next one.
pub fn begins(first: u8, last: u8, (year, month): (i32, u8)) -> i32 {
    let after = |m: u8| (m + 12 - first) % 12;
    year - (month < first) as i32 + (after(month) > after(last)) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_an_award_goes_by() {
        let of = |text: &str| Json::parse(&format!("{{{text}}}")).unwrap();
        let lacks = |text: &str| super::lacks(&of(text));
        assert_eq!(lacks(r#""kind": "team_of_week""#), Some("competition"));
        assert_eq!(lacks(r#""kind": "player_of_year", "months": [8, 5]"#), Some("day"));
        assert_eq!(lacks(r#""kind": "player_of_year", "day": "16/12""#), None, "the best of the whole nation");
        assert_eq!(lacks(r#""kind": "manager_of_year", "day": "16/12""#), Some("competition"));
        assert_eq!((lacks(r#""kind": "player_of_month""#), lacks(r#""kind": "player_of_month", "months": [8, 5]"#)), (Some("months"), None));
        let odd = |text: &str| at_odds(&of(&format!(r#""kind": "player_of_year", {text}"#))).map(|x| x.0);
        assert_eq!((odd(r#""competition": "x", "by": "goals", "players": "foreigners""#), odd(r#""by": "goals", "players": "nationals_or_at_home", "position": "defender""#)), (None, None));
        assert_eq!((odd(r#""competition": "x", "matches": "season""#), odd(r#""competition": "x", "players": "at_home""#), odd(r#""by": "man_of_match""#)), (Some("matches"), Some("players"), Some("by")));
        let year = |text: &str| odd(&format!(r#""matches": "calendar_year", {text}"#));
        assert_eq!((year(r#""by": "personality", "age": 23"#), year(r#""by": "goals""#), year(r#""position": "goalkeeper""#), odd(r#""by": "personality""#)), (None, Some("by"), Some("position"), Some("by")));
        assert_eq!(at_odds(&of(r#""kind": "team_of_year", "competition": "x", "matches": "season""#)), None, "it does not go by it at all");
    }

    #[test]
    fn the_seasons_of_an_award() {
        // England, in April and in May; Belgium's of 30 December; Brazil, in one year
        let (august, may, december) = ((8, 14), (5, 18), (12, 30));
        assert_eq!([of_two_years(august, may, (4, 5)), of_two_years(august, may, december), of_two_years((1, 18), (12, 14), (12, 16))], [true, false, false]);
        // August to May: the season that starts, the one that is on, the next one
        assert_eq!([(2026, 7), (2026, 8), (2027, 1), (2027, 5), (2027, 6)].map(|now| begins(8, 5, now)), [2026, 2026, 2026, 2026, 2027]);
        // February to November
        assert_eq!([(2026, 1), (2026, 2), (2026, 11), (2026, 12)].map(|now| begins(2, 11, now)), [2026, 2026, 2026, 2027]);
        // every month of the year
        assert_eq!([(2026, 6), (2026, 7), (2027, 6)].map(|now| begins(7, 6, now)), [2025, 2026, 2026]);
    }
}
