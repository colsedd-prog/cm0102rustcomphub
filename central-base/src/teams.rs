//! The youth teams of a competition (`"teams": "youth"`, docs/COMPETITION_FILES.md, 3.3): its file cites clubs, and
//! each plays it with its youth team. A database has that team as a club of its own, by the club's name with "U21" or the like
//! after it; one it does not have is made when a career begins (`central_youth` in the engine), with the name of `made`.

use crate::database::alike;
use crate::json::Json;

/// What a youth team has after the name of its club, together and in small letters, the best first; "(R)" is of its short name in
/// some databases.
const MARKS: [&str; 11] = ["u20", "sub20", "u21", "sub21", "u19", "sub19", "u23", "sub23", "b", "ii", "(r)"];

/// The first of them that says a second team, and not its age: a club may be called "Dom Pedro II".
const SECOND: usize = 8;

/// The mark of the teams made.
const MADE: &str = "U20";

/// Whether the clubs of a competition play it with their youth teams. A division of the clubs never does, whatever its file says: they
/// would leave it, and their youth teams have it in their place.
pub fn youth(file: &Json) -> bool {
    file.get("teams").str() == Some("youth") && !is_division(file)
}

/// Whether a competition is a division, a league or a cup that is a level of a ladder.
pub fn is_division(file: &Json) -> bool {
    file.at("class.type").str() == Some("league") || file.at("table.division").str().is_some_and(|d| file.get("id").str() == Some(d))
}

/// The name of the team made for a club, in so many letters: of a long name the club's part is cut.
pub fn made(club: &str, most: usize) -> String {
    let own: String = club.chars().take(most.saturating_sub(MADE.len() + 1)).collect();
    format!("{} {MADE}", own.trim_end())
}

/// What the name of a second team has after its club's, besides the ones of a youth team.
const OF_A_SECOND: [&str; 6] = ["2", "3", "iii", "c", "res", "reserves"];

/// The second teams among the clubs of a country, by their names: "Ipswich Town U21" where there is an "Ipswich Town".
pub fn second_teams(clubs: &[Named]) -> Vec<usize> {
    let marks = [&MARKS[..], &OF_A_SECOND[..]].concat();
    // "(R)" is the reserves of a club and also a place: beside an "Argentino (M)", "Argentino (R)" is the club of Rosario, whatever else
    // is called "Argentino"
    let a_place = |club: &str, own: usize| clubs.iter().any(|o| o.0 != own && [&o.1, &o.2].iter().any(|n| {
        let (n, club) = (n.trim().to_lowercase(), club.to_lowercase());
        n.strip_prefix(&club).map(str::trim).is_some_and(|rest| rest.len() > 2 && rest.starts_with('(') && rest.ends_with(')') && rest != "(r)")
    }));
    let second = |c: &&Named| [&c.1, &c.2].iter().filter_map(|n| marked(n, &marks)).any(|(club, k)| {
        !(marks[k] == "(r)" && a_place(club, c.0)) && clubs.iter().any(|o| o.0 != c.0 && [&o.1, &o.2].iter().any(|n| !n.trim().is_empty() && (same(n, club) || alike(n, club))))
    });
    clubs.iter().filter(second).map(|c| c.0).collect()
}

/// The name of the club whose youth team has this name, and how good a mark it has (0 the best); `None` for any other club.
pub fn club_of(name: &str) -> Option<(&str, usize)> {
    marked(name, &MARKS)
}

/// A name without the mark at its end, and which of `marks` it is.
fn marked<'a>(name: &'a str, marks: &[&str]) -> Option<(&'a str, usize)> {
    let name = name.trim_end();
    // "Santos U21", "Santos U-21", "Santos Sub 20"
    name.rmatch_indices(char::is_whitespace).take(2).find_map(|(at, _)| {
        let mark: String = name[at..].chars().filter(|c| !c.is_whitespace() && *c != '-').flat_map(char::to_lowercase).collect();
        let club = name[..at].trim_matches(|c: char| c.is_whitespace() || c == '-');
        marks.iter().position(|m| *m == mark).map(|k| (club, k)).filter(|_| !club.is_empty())
    })
}

/// Whether a name is a youth team's by an age in it, and not by the mark of any second team.
pub fn by_age(name: &str) -> bool {
    club_of(name).is_some_and(|o| o.1 < SECOND)
}

/// Whether two names are the same but for their capitals and the spaces between the words.
pub fn same(a: &str, b: &str) -> bool {
    a.split_whitespace().map(str::to_lowercase).eq(b.split_whitespace().map(str::to_lowercase))
}

/// A club of a country: its row, its name and its short one.
pub type Named = (usize, String, String);

/// The clubs of a country and the youth team of each.
#[derive(Default)]
pub struct Teams {
    clubs: Vec<Named>,
    /// A club and its youth team, by their rows; a team whose club the country does not have is alone.
    pairs: Vec<(Option<usize>, usize)>,
}

impl Teams {
    /// `known`: the pairs that the names may not tell (the teams made, the second teams a country's file says).
    pub fn new(clubs: Vec<Named>, known: &[(Option<usize>, usize)]) -> Teams {
        let mut pairs = known.to_vec();
        let mut found: Vec<(usize, Option<usize>, usize)> = Vec::new(); // the mark, the club, the team
        for (row, name, short) in clubs.iter().filter(|c| !known.iter().any(|k| k.1 == c.0)) {
            let own = [club_of(name), club_of(short)];
            let Some(mark) = own.iter().flatten().map(|o| o.1).min() else { continue };
            let club_is = |by: &dyn Fn(&Named, &str) -> bool| clubs.iter().find(|c| club_of(&c.1).is_none() && club_of(&c.2).is_none() && own.iter().flatten().any(|o| by(c, o.0))).map(|c| c.0);
            // several clubs may be alike: the whole name first
            let club = club_is(&|c, n| same(&c.1, n)).or_else(|| club_is(&|c, n| same(&c.2, n))).or_else(|| club_is(&|c, n| alike(&c.1, n) || alike(&c.2, n)));
            if club.is_some() || mark < SECOND {
                found.push((mark, club, *row));
            }
        }
        found.sort_by_key(|f| f.0); // of several teams of a club, the one with the best mark
        for (_, club, team) in found {
            if club.is_none() || !pairs.iter().any(|p| p.0 == club) {
                pairs.push((club, team));
            }
        }
        Teams { clubs, pairs }
    }

    /// Pairs a club that has no youth team by its names with this one.
    pub fn or(&mut self, club: usize, team: usize) {
        if self.stands_for(club).is_none() && self.stands_for(team).is_none() && self.youth(club).is_none() {
            self.pairs.push((Some(club), team));
        }
    }

    /// The club of the first of these names that one has, whole or short; not a youth team.
    pub fn club(&self, names: &[&str]) -> Option<usize> {
        let own = |c: &&Named| !self.pairs.iter().any(|p| p.1 == c.0);
        names.iter().find_map(|n| self.clubs.iter().filter(own).find(|c| same(&c.1, n)).or_else(|| self.clubs.iter().filter(own).find(|c| same(&c.2, n)))).map(|c| c.0)
    }

    /// The youth team that plays for a club, or for itself when its club is not in the country.
    pub fn youth(&self, club: usize) -> Option<usize> {
        self.pairs.iter().find(|p| p.0.unwrap_or(p.1) == club).map(|p| p.1)
    }

    /// Each club with its youth team, by their rows.
    pub fn pairs(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        self.pairs.iter().filter_map(|p| Some((p.0?, p.1)))
    }

    /// Who stands for a team in the lists: its club, or the team itself when its club is not in the country. `None` for a club
    /// that is no youth team.
    pub fn stands_for(&self, team: usize) -> Option<usize> {
        self.pairs.iter().find(|p| p.1 == team).map(|p| p.0.unwrap_or(p.1))
    }

    /// The youth team of the club of a reference, by the names a file gives it; a team may be cited by its own name too.
    pub fn named(&self, names: &[&str]) -> Option<usize> {
        let teams = || self.clubs.iter().filter(|c| self.pairs.iter().any(|p| p.1 == c.0));
        let of = |c: &Named, n: &str| [&c.1, &c.2].iter().any(|own| same(own, n) || club_of(own).is_some_and(|o| same(o.0, n)));
        match self.club(names) {
            Some(club) => self.youth(club),
            None => names.iter().find_map(|n| teams().find(|c| of(c, n))).map(|c| c.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn club(row: usize, name: &str, short: &str) -> Named {
        (row, name.to_string(), short.to_string())
    }

    /// A second team is told by its name where its club is there too, and a club with a number of its own is not one.
    #[test]
    fn second_teams_by_their_names() {
        let club = |(k, n): (usize, &&str)| (k, n.to_string(), String::new());
        let clubs: Vec<Named> = ["Ipswich Town", "Ipswich Town U21", "Chicago Fire FC", "Chicago Fire FC II", "Dom Pedro", "Dom Pedro II (DF)", "Rosenborg BK", "Rosenborg BK 2", "Schalke 04", "Santos FC", "Santos FC B",
            "Argentino", "Argentino (M)", "Argentino (R)", "Norwich City", "Norwich City (R)"].iter().enumerate().map(club).collect();
        // (a name with a place after the number is a club of its own, and so is an "(R)" beside another place of the same name)
        assert_eq!(second_teams(&clubs), [1, 3, 7, 10, 15]);
    }

    #[test]
    fn the_name_of_a_youth_team() {
        for (name, own) in [("Santos Futebol Clube U21", Some(("Santos Futebol Clube", 2))), ("Botafogo  U21", Some(("Botafogo", 2))), ("Bahia Sub-20", Some(("Bahia", 1))), ("Bahia Sub 20", Some(("Bahia", 1))),
            ("Real Betis Balompié B", Some(("Real Betis Balompié", 8))), ("FC Aktobe II", Some(("FC Aktobe", 9))), ("Flamengo (R)", Some(("Flamengo", 10))), ("Fluminense (PI)", None), ("Santos", None), ("U21", None), ("Grupo 20", None), ("Clube B Norte", None)] {
            assert_eq!(club_of(name), own, "{name}");
        }
        assert_eq!((made("América (RJ)", 50), made("Associação Desportiva de Votuporanga", 25)), ("América (RJ) U20".to_string(), "Associação Desportiva U20".to_string()));
        assert_eq!(club_of(&made("América (RJ)", 50)), Some(("América (RJ)", 0)));
        assert_eq!(["Santos Futebol Clube U21", "Benfica Sub-23", "Real Betis Balompié B", "Flamengo (R)", "Santos"].map(by_age), [true, true, false, false, false]);
    }

    #[test]
    fn whose_each_team_is() {
        let clubs = vec![club(1, "Fluminense EC", "Fluminense (PI)"), club(2, "Fluminense Football Club", "Fluminense"), club(3, "Fluminense Football Club U21", "Fluminense U21"), club(4, "Bangu Atlético Clube", "Bangu"),
            club(5, "Mirassol FC", "Mirassol"), club(6, "Mirassol Futebol Clube U21", "Mirassol  U21"), club(7, "Mirassol FC B", "Mirassol B"), club(8, "Meia-Noite U20", "Meia-Noite U20"), club(9, "Red Bull Bragantino", "Bragantino"),
            club(10, "Bragança U20", "Bragança U20"), club(11, "Dom Pedro II", "Dom Pedro II")];
        let teams = Teams::new(clubs, &[(Some(9), 10)]);
        // by the whole name before the likeness, and the best mark of two; one made says whose it is
        assert_eq!([1, 2, 4, 5, 8, 9, 3].map(|k| teams.youth(k)), [None, Some(3), None, Some(6), Some(8), Some(10), None]);
        assert_eq!([3, 8, 7, 1].map(|k| teams.stands_for(k)), [Some(2), Some(8), None, None]);
        assert_eq!([&["Fluminense"][..], &["Fluminense (PI)"], &["No One", "mirassol"], &["Meia-Noite"], &["Red Bull Bragantino"], &["Fluminense U21"], &["Bangu"], &["Olímpico"]].map(|n| teams.named(n)),
            [Some(3), None, Some(6), Some(8), Some(10), Some(3), None, None]);
        assert_eq!((teams.club(&["Bangu"]), teams.club(&["Meia-Noite"]), teams.club(&["Fluminense U21"]), teams.club(&["Dom Pedro II"])), (Some(4), None, None, Some(11)));
        assert_eq!(teams.pairs().collect::<Vec<_>>(), [(9, 10), (2, 3), (5, 6)], "a team without its club is no pair");
        // a pair of second teams is only for the club without one
        let mut teams = teams;
        teams.or(4, 12);
        teams.or(2, 13);
        assert_eq!((teams.youth(4), teams.youth(2), teams.named(&["bangu"])), (Some(12), Some(3), Some(12)));
    }
}
