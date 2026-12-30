//! The pack that fits a database (docs/COMPETITION_FILES.md, section 10): a database that gave the competitions
//! other names and has other numbers of clubs in the leagues is played with the original's rules at its own sizes.
//!
//! A nation at a time. The ladder of the library's leagues is laid beside the database's divisions, in the order of their
//! reputation: from it come the names the library looks for and does not find (`names` of the `world` file) and how many
//! clubs each league has. A nation whose numbers are the original's gets nothing else; in another, the leagues of other sizes
//! are played by the hub, with as much of their format as still fits, and what the database no longer has goes out.
use crate::calendar::{days_of, fill};
use crate::database::{folded, none, other_names, say, Comp, Database, MANY_MISSING};
use crate::json::{object, Json};
use crate::key_names::KEY_NAMES;
use crate::lang::{pick, Lang};
use crate::library::LIBRARY;
use crate::mend::a_leg;
use crate::pack::{club_refs, export, goes_with_the_leagues, in_one_draw, key_of, names, original, tables, CONTINENT_OF};
use crate::places::by_place;
use crate::season::{in_season, overlay, Season};
use crate::validate::{moves, validate, Finding, Level};
use std::cmp::Reverse;
use std::collections::{BTreeSet, HashMap};

/// The season the calendars are made for, the first of the game.
const YEAR: i32 = 2001;
/// A table of more clubs than this is parted when the database has the division in parts, or no season holds it.
const ONE_TABLE: i64 = 24;
/// A season of more rounds than this has a round robin less (the English leagues have as many).
const MOST_ROUNDS: i64 = 46;
/// The numbers the game's own code takes beside the ones of the library's file.
const TAKEN_TOO: [(&str, i64); 3] = [("gre_prm", 16), ("gre_second", 16), ("usa_mls", 12)];

/// The competitions between nations, by the names the game looks for: the continent they are filed under in the database (none
/// for the world's), whether they are of national teams, and the words that tell one of another name, the surest first.
const BETWEEN_NATIONS: [(&str, &str, bool, &[&str]); 19] = [
    ("UEFA European Champions League|UEFA Champions League|European Champions Cup", "europe", false, &["champions league"]),
    ("UEFA Cup", "europe", false, &["europa league"]),
    ("Inter-toto Cup", "europe", false, &["toto"]),
    ("European Super Cup", "europe", false, &["super cup"]),
    ("European Cup Winners Cup", "europe", false, &["winners", "conference league"]),
    ("European Championship Qualifying", "europe", true, &["championship qual"]),
    ("European Football Championship", "europe", true, &["championship"]),
    ("South American Copa Libertadores", "south america", false, &["libertadores"]),
    ("South American Copa Mercosur", "south america", false, &["mercosur", "copa sudamericana"]),
    ("South American Super Cup", "south america", false, &["supercopa", "super cup"]),
    ("South American Recopa", "south america", false, &["recopa"]),
    ("South American CONMEBOL Cup", "south america", false, &["conmebol"]),
    ("Copa America", "", true, &["copa am"]),
    ("Asian Champions Cup|Asian Club Championship", "asia", false, &["champions"]),
    ("Asian Cup Winners Cup|Asian Cup Winners' Cup", "asia", false, &["winners", "champions"]),
    ("Oceania Club Championship|Oceania Champions Cup", "oceania", false, &["champions"]),
    ("oceania nations cup", "oceania", true, &["nations cup"]),
    ("FIFA Club World Championship", "", false, &["club world"]),
    ("inter-american cup", "", false, &["interamerican"]),
];

/// What was made for a database.
#[derive(Clone)]
pub struct Fitted {
    /// The pack; `Null` for a database that needs none.
    pub pack: Json,
    /// What was done and what could not be, a line for each.
    pub said: Vec<String>,
    /// The names found by the place of the competition: the library's, the database's.
    pub proposed: Vec<(String, String)>,
}

/// A division of the database, with the ones side by side with it, and how many clubs each has.
struct Tier<'d> {
    parts: Vec<(&'d Comp, i64)>,
}

impl Tier<'_> {
    fn clubs(&self) -> i64 {
        self.parts.iter().map(|p| p.1).sum()
    }
}

/// A level of the library's ladder.
struct Rung {
    ids: Vec<&'static str>,
    /// The divisions it names by their name in the database: its sections, or the ones nobody plays.
    refs: Vec<&'static Json>,
    raw: &'static Json,
}

/// A league to be played: its place in the ladder, the parts of the database it takes and how many clubs they have.
struct Plays<'d> {
    id: String,
    rung: usize,
    parts: Vec<(&'d Comp, i64)>,
    clubs: i64,
    tables: i64,
    /// The library's league it is a copy of, when the database has more parallel ones than the library.
    copy_of: Option<&'static str>,
}

/// The library's league that a file made by [`fit`] is a copy of ("ita_ser_c1b_3"), for a parallel division the library does not have.
pub fn copied(id: &str) -> Option<&str> {
    let (of, n) = id.rsplit_once('_')?;
    (n.bytes().all(|b| b.is_ascii_digit()) && original(of).is_some() && original(id).is_none()).then_some(of)
}

fn words(name: &str) -> Vec<String> {
    folded(name).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect()
}

/// How many words two names begin with in common.
fn alike(a: &str, b: &str) -> usize {
    words(a).iter().zip(&words(b)).take_while(|(a, b)| a == b).count()
}

/// Whether the name of a competition is of it alone: a file cites it by the name, and the first row of one holds.
fn told_apart(db: &Database, c: &Comp) -> bool {
    db.comp([c.name.as_str()]).is_some_and(|first| std::ptr::eq(first, c))
}

/// The divisions of a nation that have clubs, the best first; the ones of one reputation and almost one name are parallel.
fn tiers<'d>(db: &'d Database, nation: i32) -> Vec<Tier<'d>> {
    let mut of: HashMap<i32, (i64, i64)> = HashMap::new();
    for c in &db.clubs {
        let (n, reputation) = of.entry(c.division).or_default();
        (*n, *reputation) = (*n + 1, *reputation + c.reputation as i64);
    }
    let mut comps: Vec<(&Comp, i64, i64)> = db.comps.iter().filter(|c| c.nation == nation && !c.national_teams && told_apart(db, c))
        .filter_map(|c| of.get(&c.id).filter(|(n, _)| *n > 3).map(|(n, r)| (c, *n, r / n))).collect();
    comps.sort_by_key(|(c, _, mean)| (Reverse(c.reputation), Reverse(*mean), c.id));
    let mut out: Vec<Tier> = Vec::new();
    for (c, n, _) in comps {
        match out.iter_mut().find(|t| t.parts[0].0.reputation == c.reputation && alike(&t.parts[0].0.name, &c.name) > 1) {
            Some(t) => t.parts.push((c, n)),
            None => out.push(Tier { parts: vec![(c, n)] }),
        }
    }
    out.iter_mut().for_each(|t| t.parts.sort_by_key(|p| folded(&p.0.name)));
    out
}

/// The parts of a division the database files its clubs under: beside it in the ladder, or moved to it at the start.
fn sections(turnover: &'static Json, rung: &Rung) -> Vec<&'static Json> {
    let [id] = rung.ids[..] else { return Vec::new() };
    let to = |v: &&'static Json, member: &str| v.get(member).str() == Some(id);
    let filed = turnover.get("at_start").arr().iter().filter(|v| to(v, "to")).flat_map(|v| list(v.get("from")));
    let split = turnover.get("regroup").arr().iter().filter(|v| to(v, "of")).flat_map(|v| v.get("divisions").arr());
    let mut out: Vec<&'static Json> = Vec::new();
    for r in rung.refs.iter().copied().chain(filed).chain(split).filter(|r| r.get("db").str().is_some()) {
        if !out.iter().any(|o| o.get("db") == r.get("db")) {
            out.push(r);
        }
    }
    out
}

/// The levels of the ladder of a league, from the top.
fn rungs(turnover: &'static Json) -> Vec<Rung> {
    turnover.get("ladder").arr().iter().map(|raw| Rung {
        ids: list(raw).iter().filter_map(Json::str).collect(),
        refs: list(raw).iter().filter(|r| r.get("db").str().is_some()).collect(),
        raw,
    }).collect()
}

fn db_ref(name: &str) -> Json {
    object([("db", name.into())])
}

/// A list, or the only one there is.
fn list(v: &Json) -> &[Json] {
    if v.arr().is_empty() { std::slice::from_ref(v) } else { v.arr() }
}

/// The tables of a division no season holds in one.
fn tables_for(clubs: i64) -> i64 {
    if clubs > MOST_ROUNDS { (clubs + ONE_TABLE - 1) / ONE_TABLE } else { 1 }
}

/// The library's file in the first season, or in a later one.
fn library(id: &str, year: i32) -> Json {
    original(id).map_or(Json::Null, |f| in_season(f, &Season::of(f, year)))
}

/// The clubs a state league may have; with another number the database has no such league.
const DIVISION_SIZES: std::ops::RangeInclusive<i64> = 4..=24;

/// A state league of Brazil with another number of clubs, on its own days: as many round robins as they hold, two at most.
/// The two halves of the season are of its own number of rounds; one round robin has no halves, and the leader wins it.
/// ponytail: more clubs than its days hold leave the last days out of the file, and the validator refuses it.
fn state_league(id: &str, clubs: i64) -> Json {
    let was = original(id).unwrap_or(&Json::Null);
    let (days, one) = (was.at("calendar.rounds").arr().len() as i64, clubs - 1 + clubs % 2);
    let legs = (days / one).clamp(1, 2);
    let mut f = object([("format", "cm0102-central".into()), ("version", 2i64.into()), ("kind", "competition".into()), ("id", id.into()), ("engine", "data".into()),
        ("table", object([("clubs", clubs.into())])), ("rules", object([("legs", legs.into())]))]);
    let halves = |s: &Json| s.has("rounds_from_main");
    if was.get("stages").arr().iter().any(halves) {
        let mut stages = Vec::new();
        if legs == 2 {
            stages = was.get("stages").arr().to_vec();
            for (k, s) in stages.iter_mut().filter(|s| halves(s)).enumerate() {
                let first = 1 + k as i64 * one;
                s.set("rounds_from_main", vec![Json::from(first), (first + one - 1).into()]);
            }
        } else {
            f.set("constructor.stages", 0i64);
            f.set("rules.bits", was.at("rules.bits").int().unwrap_or(0) | 1);
        }
        f.set("stages", stages);
    }
    f
}

/// Whether a league of the library is the one for so many clubs, in the first season or in the ones after it.
fn takes(id: &str, clubs: i64, year: i32) -> bool {
    let file = library(id, year);
    let all = match file.at("table.clubs").int() {
        Some(n) => Some(n * tables(&file)),
        None => None,
    };
    all == Some(clubs) || TAKEN_TOO.contains(&(id, clubs)) || original(id).is_some_and(|f| f.get("by_club_count").has(&clubs.to_string()))
}

/// Whether the hub can make every stage of a league: one that does not say who plays it, or what for, is of the game's code.
fn understood(file: &Json) -> bool {
    file.get("stages").arr().iter().filter(|s| s.get("made").bool() != Some(false) && s.get("phase").int() != Some(0))
        .all(|s| ["decides", "sides", "winner", "tie_matches", "rounds_from_main"].iter().any(|m| !s.get(m).is_null()))
}

/// The rounds of `clubs` clubs on the days of the league's own season or, when they do not fit, of its nation's; with fewer
/// round robins only when none of the two has the days for all, or when they are more than anybody plays. `simple`: without
/// the stages of the league, whose days are the table's then.
fn rounds(id: &str, simple: bool, clubs: i64, nation: &Json) -> Result<(Json, i64), String> {
    let was = library(id, YEAR);
    let written: Vec<&Json> = ["calendar.rounds", "calendar.after_christmas"].iter().flat_map(|k| was.at(k).arr()).filter(|r| r.get("date").str().is_some()).collect();
    let text = |v: &Json| v.str().map(str::to_string);
    let mut days: Vec<(usize, String)> = Vec::new();
    for day in written.iter().filter_map(|r| text(r.get("weekday"))) {
        match days.iter_mut().find(|d| d.1 == day) {
            Some(d) => d.0 += 1,
            None => days.push((1, day)),
        }
    }
    days.sort_by_key(|d| Reverse(d.0));
    let main = days.first().map_or("sat".to_string(), |d| d.1.clone());
    let second = if main == "sun" { "sat" } else { "sun" };
    let tables = was.get("stages").arr().iter().filter(|s| simple && s.get("type").str() == Some("league")).filter_map(|s| s.get("rounds").arr().last());
    let last = tables.chain(written.last().copied()).max_by_key(|r| (r.get("year").int(), r.get("date").str().map(|d| d.chars().rev().take(2).chain(d.chars().take(2)).collect::<String>())));
    let own = written.first().copied().zip(last).filter(|_| written.len() > 9).map(|(a, b)| (a.get("date").clone(), b.get("date").clone()));
    let season = (nation.at("season.start").clone(), nation.at("season.end").clone());
    let most = was.at("rules.legs").int().unwrap_or(2).max(1);
    let stages = if simple { Json::Null } else { was.get("stages").clone() };
    let continent = nation.at("identity.continent").str().unwrap_or("").replace('_', " ");
    let of_the_clubs = |f: &Json| match f.at("class.type").str() {
        Some("cup" | "group_cup") if f.at("identity.nation").is_null() => CONTINENT_OF.iter().any(|c| c.1 == continent && Some(c.0) == f.at("identity.confederation").str()),
        Some("cup" | "group_cup" | "super_cup") => f.get("identity").has("nation") && f.at("identity.nation") == was.at("identity.nation"),
        Some("continental") => CONTINENT_OF.iter().any(|c| c.1 == continent && Some(c.0) == f.at("identity.confederation").str()),
        _ => false,
    };
    let days_taken: Vec<_> = LIBRARY.iter().filter_map(|f| original(f.0)).filter(|f| of_the_clubs(f)).flat_map(|f| days_of(f, YEAR)).collect();
    let a_leg = clubs - 1 + clubs % 2;
    let mut why = String::new();
    for legs in (1..=most).rev().filter(|legs| *legs == 1 || legs * a_leg <= MOST_ROUNDS) {
        for (start, end) in own.iter().chain([&season]) {
            let mut generator = object([("weekdays", vec![main.as_str().into(), second.into()].into()), ("midweek", vec!["wed".into(), "tue".into()].into())]);
            // the television of an ordinary round
            if let Some(tv) = written.get(1).map(|r| r.get("tv")).filter(|tv| !tv.arr().is_empty()) {
                generator.set("tv", tv.clone());
            }
            let file = object([("id", "fit".into()), ("identity", object([("nation", was.at("identity.nation").clone())])), ("class", object([("type", "league".into())])),
                ("table", object([("clubs", clubs.into())])), ("rules", object([("legs", legs.into())])), ("stages", stages.clone()),
                ("dates", object([("start", start.clone()), ("end", end.clone())])), ("generator", generator)]);
            // clear of the days of the clubs' other competitions, when there are enough others
            for taken in [&days_taken[..], &[]] {
                match fill(&file, nation, YEAR, taken, Lang::En) {
                    Ok(made) => return Ok((made.at("calendar.rounds").clone(), legs)),
                    Err(e) => why = e,
                }
            }
        }
    }
    Err(why)
}

/// One nation being fitted.
struct Fit<'d> {
    db: &'d Database,
    lang: Lang,
    /// Only the names, for the database to answer to them when the files are made.
    naming: bool,
    /// The database's competitions that answer to a name given by hand.
    taken: Vec<String>,
    /// The database gave its rows other names: the clubs the game's code counts on may not be there.
    renamed: bool,
    /// The names of the ones the player says the database does not have.
    none: Vec<String>,
    proposed: Vec<(String, String)>,
    said: Vec<String>,
    files: Vec<Json>,
    off: Vec<Json>,
    /// The leagues with no clubs in the database.
    gone: Vec<&'static str>,
    /// The competitions the player's own files play, with the clubs these say.
    his: Vec<String>,
}

impl<'d> Fit<'d> {
    /// The database's competition of a file of the library.
    fn row_of(&self, id: &str) -> Option<&'d Comp> {
        original(id).and_then(|f| self.db.comp(names(f)))
    }

    /// The competition of `{"db": name, "db_aliases": [...]}`.
    fn row_ref(&self, r: &Json) -> Option<&'d Comp> {
        self.db.comp(r.get("db").str().into_iter().chain(r.get("db_aliases").arr().iter().filter_map(Json::str)))
    }

    /// Whether the player says the database does not have a competition of these names.
    fn is_none<'a>(&self, names: impl IntoIterator<Item = &'a str>) -> bool {
        names.into_iter().any(|n| self.none.contains(&folded(n)))
    }

    /// Gives a competition of the library the name of its row, when no name has one yet. Of two rows of one name the game finds the
    /// first: the other one cannot be given.
    fn name<'a>(&mut self, names: impl IntoIterator<Item = &'a str>, row: &Comp) {
        let names: Vec<&str> = names.into_iter().collect();
        if self.is_none(names.iter().copied()) || self.db.comp([row.name.as_str()]).is_none_or(|c| c.id != row.id) {
            return;
        }
        let first = names.first().filter(|_| self.naming && self.db.comp(names.iter().copied()).is_none());
        if let Some(first) = first.filter(|_| !self.taken.contains(&folded(&row.name)) && !self.proposed.iter().any(|p| names.contains(&p.0.as_str()))) {
            self.proposed.push((first.to_string(), row.name.clone()));
        }
    }

    fn say(&mut self, nation: &str, what: String) {
        self.said.push(format!("{nation}: {what}"));
    }

    fn clubs_in(&self, row: &Comp) -> i64 {
        self.db.clubs.iter().filter(|c| c.division == row.id).count() as i64
    }

    /// The names of the competitions between nations (`BETWEEN_NATIONS`), the best known first.
    fn names_between_nations(&mut self) {
        let answers = |c: &Comp| KEY_NAMES.iter().filter(|k| k.0 == "competitions").flat_map(|k| k.1).flat_map(|k| k.split('|')).any(|n| folded(n) == folded(&c.name));
        let continent = |c: &Comp| self.db.continents.iter().find(|x| x.0 == c.continent).map_or(String::new(), |x| folded(&x.1));
        let mut free: Vec<(&Comp, String)> = self.db.comps.iter().filter(|c| c.nation < 0 && !answers(c)).map(|c| (c, continent(c))).collect();
        free.sort_by_key(|(c, _)| (Reverse(c.reputation), c.id));
        for (names, of, teams, words) in BETWEEN_NATIONS {
            if self.db.comp(names.split('|')).is_some() {
                continue;
            }
            let found = words.iter().find_map(|w| free.iter().position(|(c, continent)| c.national_teams == teams && (of.is_empty() || of == continent) && folded(&c.name).contains(w)));
            if let Some(k) = found {
                let row = free.remove(k).0;
                self.name(names.split('|'), row);
            }
        }
    }

    fn nation(&mut self, file: &'static Json) {
        let (db, lang) = (self.db, self.lang);
        let id = file.get("id").str().unwrap_or("");
        let Some(nation) = names(file).find_map(|n| db.nation(n)) else {
            return self.say(id, pick(lang, "the database does not have this nation", "a base não tem este país").to_string());
        };
        let own: Vec<(&'static str, &'static Json)> = LIBRARY.iter().filter_map(|f| Some((f.0, original(f.0)?))).filter(|f| f.1.at("identity.nation").str() == Some(id)).collect();
        let is = |f: &Json, kind: &str| f.at("class.type").str() == Some(kind);
        let state = |f: &Json| f.at("table.club_field").str() == Some("reserve_division");
        let Some(&(top, top_file)) = own.iter().find(|f| is(f.1, "league") && f.1.at("identity.roles").arr().iter().any(|r| r.str() == Some("nation.top_league"))) else { return };
        let turnover = top_file.get("turnover");
        let mut ladder = rungs(turnover);
        if ladder.is_empty() {
            ladder.push(Rung { ids: vec![top], refs: Vec::new(), raw: &Json::Null });
        }
        let played = ladder.len();
        // the leagues that are only a name, below the ones that are played
        for (key, _) in own.iter().filter(|(k, f)| is(f, "league") && !state(f) && !ladder.iter().any(|l| l.ids.contains(k))).collect::<Vec<_>>() {
            ladder.push(Rung { ids: vec![*key], refs: Vec::new(), raw: &Json::Null });
        }

        // which tier each level is
        let tiers = tiers(db, nation.id);
        let mut rows: Vec<Vec<&Comp>> = Vec::new();
        for rung in &ladder {
            let mut of: Vec<&Comp> = rung.ids.iter().filter_map(|i| self.row_of(i)).chain(rung.refs.iter().chain(&sections(turnover, rung)).filter_map(|r| self.row_ref(r))).filter(|c| c.nation == nation.id).collect();
            of.sort_by_key(|c| c.id);
            of.dedup_by_key(|c| c.id);
            rows.push(of);
        }
        let right: Vec<bool> = ladder.iter().zip(&rows).map(|(rung, rows)| match rung.ids[..] {
            [] => false,
            [id] => takes(id, rows.iter().map(|r| self.clubs_in(r)).sum(), YEAR),
            _ => rung.ids.iter().all(|id| self.row_of(id).is_some_and(|r| takes(id, self.clubs_in(r), YEAR))),
        }).collect();
        // a division of the game's own, as "A Lower Division", or every other one: it stays as it is
        let open: Vec<bool> = ladder.iter().map(|r| r.ids.is_empty() && (r.refs.is_empty() || r.refs.iter().all(|r| self.row_ref(r).is_some_and(|c| c.nation != nation.id)))).collect();
        let held = |rows: &[&Comp]| tiers.iter().position(|t| t.parts.iter().any(|p| rows.iter().any(|r| r.id == p.0.id)));
        let pinned: Vec<Option<usize>> = rows.iter().map(|r| held(r)).collect();
        let (mut at, mut last): (Vec<Option<usize>>, Option<usize>) = (Vec::new(), None);
        for k in 0..ladder.len() {
            let next = last.map_or(0, |l| l + 1);
            let out = !ladder[k].ids.is_empty() && ladder[k].ids.iter().all(|i| self.row_of(i).is_none() && original(i).is_some_and(|f| self.is_none(names(f))));
            let here = if open[k] || out { None } else { pinned[k].or_else(|| (next..tiers.len()).find(|t| !pinned.contains(&Some(*t)))) };
            last = here.or(last);
            at.push(here);
        }

        // the names, and what each league plays with
        let mut plays: Vec<Plays> = Vec::new();
        for (k, rung) in ladder.iter().enumerate() {
            let Some(tier) = at[k].map(|t| &tiers[t]) else { continue };
            if right[k] {
                for id in rung.ids.iter().filter(|_| k < played) {
                    let clubs = if rung.ids.len() == 1 { rows[k].iter().map(|r| self.clubs_in(r)).sum() } else { self.row_of(id).map_or(0, |r| self.clubs_in(r)) };
                    plays.push(Plays { id: id.to_string(), rung: k, parts: Vec::new(), clubs, tables: tables(&library(id, YEAR)), copy_of: None });
                }
                continue;
            }
            let parts = &tier.parts;
            let named = |r: &&'static Json| -> Vec<&'static str> { r.get("db").str().into_iter().chain(r.get("db_aliases").arr().iter().filter_map(Json::str)).collect() };
            match rung.ids[..] {
                [id] => {
                    // the name of the parts together, a competition with no clubs
                    let whole = db.comps.iter().find(|c| parts.len() > 1 && c.nation == nation.id && !words(&c.name).is_empty() && self.clubs_in(c) == 0 && parts.iter().all(|p| alike(&c.name, &p.0.name) == words(&c.name).len()));
                    let file = original(id).unwrap_or(&Json::Null);
                    self.name(names(file), whole.unwrap_or(parts[0].0));
                    for (r, part) in sections(turnover, rung).iter().zip(parts).filter(|_| parts.len() > 1) {
                        self.name(named(r), part.0);
                    }
                    let clubs = tier.clubs();
                    let tables = tables_for(clubs).max(if parts.len() > 1 && clubs > ONE_TABLE { parts.len() as i64 } else { 1 });
                    if k < played {
                        plays.push(Plays { id: id.to_string(), rung: k, parts: parts.clone(), clubs, tables, copy_of: None });
                    }
                }
                [] => rung.refs.iter().filter(|r| self.row_ref(r).is_none()).collect::<Vec<_>>().iter().zip(parts.iter().filter(|p| !rows[k].iter().any(|r| r.id == p.0.id))).for_each(|(r, part)| self.name(named(r), part.0)),
                [.., bottom] => {
                    // each league the part of its own name, when it has one
                    let mut parts = parts.clone();
                    for (n, id) in rung.ids.iter().enumerate().filter(|(n, _)| *n < parts.len()).collect::<Vec<_>>() {
                        if let Some(own) = self.row_of(id).and_then(|r| parts.iter().position(|p| p.0.id == r.id)) {
                            parts.swap(n, own);
                        }
                    }
                    for (n, part) in parts.iter().enumerate() {
                        let id = rung.ids.get(n).copied();
                        if let Some(file) = id.and_then(original) {
                            self.name(names(file), part.0);
                        }
                        let copy = format!("{bottom}_{}", n + 1);
                        plays.push(Plays { id: id.map_or(copy, str::to_string), rung: k, parts: vec![*part], clubs: part.1, tables: tables_for(part.1), copy_of: id.is_none().then_some(bottom) });
                    }
                }
            }
        }
        self.cup_names(nation.id, id, &own);
        if self.naming {
            return;
        }

        // the state leagues, whose clubs are of a division too
        let states: Vec<&'static str> = own.iter().filter(|f| state(f.1)).map(|f| f.0).collect();
        let held_by: Vec<(&'static str, i64)> = states.iter().map(|s| (*s, self.row_of(s).map_or(0, |r| db.clubs.iter().filter(|c| c.reserve_division == r.id).count() as i64))).collect();
        let lost_states = held_by.iter().any(|s| !DIVISION_SIZES.contains(&s.1));
        let of_today: Vec<Json> = held_by.iter().filter(|s| !lost_states && !takes(s.0, s.1, YEAR)).map(|s| state_league(s.0, s.1)).collect();
        let gone: Vec<&'static str> = ladder[..played].iter().flat_map(|l| &l.ids).copied().filter(|i| !plays.iter().any(|p| p.id == *i)).collect();
        let as_it_was = right[..played].iter().zip(&ladder).all(|(r, l)| *r || l.ids.is_empty()) && !lost_states && of_today.is_empty();
        if as_it_was {
            // the leagues are as the game's code has them, and a cup may still ask for more clubs of below than there are
            let short: Vec<_> = own.iter().filter(|(k, f)| self.renamed && goes_with_the_leagues(k, f) && self.short_of_clubs(f, nation.id)).copied().collect();
            let mut files = Vec::new();
            self.cups(&mut files, &short, &[], &plays, nation.id);
            self.files.extend(files);
            return;
        }
        if plays.is_empty() {
            return self.say(id, pick(lang, "no division of the database has the clubs of its leagues: it stays as it is", "nenhuma divisão da base tem os clubes das ligas dele: fica como está").to_string());
        }
        for p in &plays {
            let row = p.parts.first().map(|p| p.0.name.clone()).unwrap_or_default();
            if !takes(&p.id, p.clubs, YEAR) {
                let line = say!(lang, "{id} is played with the {n} clubs of {row}", "{id} é jogada com os {n} clubes de {row}", id = p.id, n = p.clubs,
                    row = p.parts.iter().map(|p| p.0.name.as_str()).collect::<Vec<_>>().join(", "));
                self.say(id, line);
            } else if p.copy_of.is_some() {
                self.say(id, say!(lang, "{id} is a new league, {row}", "{id} é uma liga nova, {row}", id = p.id, row = row));
            }
        }

        for f in &of_today {
            self.say(id, say!(lang, "{id} is played with the {n} clubs of today", "{id} é jogada com os {n} clubes de hoje", id = f.get("id").str().unwrap_or(""), n = f.at("table.clubs").int().unwrap_or(0)));
        }

        // the ladder of today
        let mut below: Vec<Json> = Vec::new();
        for (k, rung) in ladder[..played].iter().enumerate() {
            let ids: Vec<Json> = plays.iter().filter(|p| p.rung == k).map(|p| p.id.as_str().into()).collect();
            let level = match at[k].map(|t| &tiers[t]) {
                _ if open[k] => rung.raw.clone(),
                _ if ids.len() == 1 => ids[0].clone(),
                _ if !ids.is_empty() => ids.into(),
                Some(t) if rung.ids.is_empty() => t.parts.iter().map(|p| db_ref(&p.0.name)).chain(rung.refs.iter().filter(|r| self.row_ref(r).is_some_and(|c| c.nation != nation.id)).map(|r| (*r).clone())).collect::<Vec<_>>().into(),
                _ => continue,
            };
            below.push(level);
        }
        // the relegated of the last league go somewhere
        let ends_in_a_league = plays.last().is_some_and(|p| below.last().is_some_and(|l| list(l).iter().any(|x| x.str() == Some(&p.id))));
        if ends_in_a_league && (!gone.is_empty() || lost_states || ladder[played - 1].ids.is_empty()) {
            let next = plays.last().and_then(|p| at[p.rung]).and_then(|t| tiers.get(t + 1));
            below.push(next.map_or(db_ref("A Lower Division"), |t| t.parts.iter().map(|p| db_ref(&p.0.name)).collect::<Vec<_>>().into()));
        }

        // the leagues, with as much of their format as the validator takes
        let mut plain: BTreeSet<usize> = plays.iter().filter(|p| p.copy_of.is_some() || p.tables != tables(&library(&p.id, YEAR)) || ((p.tables > 1 || !library(&p.id, YEAR).at("table.clubs_per").is_null()) && !takes(&p.id, p.clubs, YEAR))).map(|p| p.rung).collect();
        // a level that lost one of its parallel leagues, or gained one, has the promotions of today's number of them
        plain.extend(ladder[..played].iter().enumerate().filter(|(k, l)| plays.iter().filter(|p| p.rung == *k).count() != l.ids.len()).map(|(k, _)| k));
        let nation_file = file;
        let mut files;
        let mut tried = 0;
        loop {
            let (made, more) = self.leagues(&plays, &plain, nation_file, id);
            files = made;
            files.extend(gone.iter().filter_map(|g| self.gone(g)));
            files.extend(of_today.iter().cloned());
            self.turnover(&mut files, top, turnover, &below, &plays, lost_states);
            self.cups(&mut files, &own, &gone, &plays, nation.id);
            let mut wrong = errors(&files, db, lang);
            let mut next = more;
            next.extend(plays.iter().filter(|p| wrong.iter().any(|w| w.file == p.id)).map(|p| p.rung));
            let before = plain.len();
            plain.extend(next);
            tried += 1;
            if plain.len() == before || tried > 12 {
                // a file with an error does not go in, and the leagues of a nation go in together
                while !wrong.is_empty() {
                    for w in &wrong {
                        self.say(id, format!("{} {}: {}", w.file, w.path, w.message));
                    }
                    if wrong.iter().any(|w| plays.iter().any(|p| p.id == w.file) || gone.contains(&w.file.as_str())) {
                        return self.say(id, pick(lang, "its leagues do not fit what the hub plays: the nation stays with the game's own code, which may stop at them",
                            "as ligas dele não cabem no que a central joga: o país fica com o código do próprio jogo, que pode parar nelas").to_string());
                    }
                    files.retain(|f| !wrong.iter().any(|w| Some(&w.file) == key_of(f).as_ref()));
                    wrong = errors(&files, db, lang);
                }
                break;
            }
        }
        for g in &gone {
            self.say(id, say!(lang, "the database does not have the clubs of {g}: it is left out of the ladder", "a base não tem os clubes de {g}: fica fora da escada", g = g));
        }
        for p in plays.iter().filter(|p| plain.contains(&p.rung)) {
            let how = if p.tables == 1 { pick(lang, "one table", "uma tabela só").to_string() } else { say!(lang, "{t} tables", "{t} tabelas", t = p.tables) };
            self.say(id, say!(lang, "{id} is played as {how}, without the play-offs and the stages of the original, which do not fit", "{id} é jogada como {how}, sem os mata-matas e as fases do original, que não cabem", id = p.id, how = how));
        }
        self.turn_off(id, &gone, &states, lost_states, &plays);
        self.gone.extend(gone);
        self.files.extend(files);
    }

    /// The names of a nation's cups, by what each one is: the super cup, the league cup and the main one.
    fn cup_names(&mut self, nation: i32, of: &str, own: &[(&'static str, &'static Json)]) {
        const CUP: [&str; 18] = ["cup", "cupen", "coupe", "copa", "coppa", "taça", "beker", "pokal", "pokalen", "puchar", "kup", "kupasi", "kypello", "trophy", "shield", "cruijff", "trophée", "supercup"];
        let has = |name: &str, some: &[&str]| some.iter().any(|w| folded(name).contains(w));
        let kind = |name: &str| {
            let cup = words(name).iter().any(|w| CUP.iter().any(|c| w.contains(c)));
            if has(name, &["super", "shield", "champions", "campeones", "cruijff", "charity"]) { "super" }
            else if cup && has(name, &["league", "ligue", "liga", "ekstraklasa"]) { "league" }
            else if cup { "main" } else { "" }
        };
        let taken: Vec<i32> = own.iter().filter_map(|f| self.row_of(f.0)).map(|c| c.id).collect();
        let mut free: Vec<&Comp> = self.db.comps.iter().filter(|c| c.nation == nation && !c.national_teams && !taken.contains(&c.id) && !self.taken.contains(&folded(&c.name)) && self.clubs_in(c) == 0).collect();
        free.sort_by_key(|c| (Reverse(c.reputation), c.id));
        for (key, file) in own.iter().filter(|(k, f)| f.at("class.type").str() != Some("league") && f.at("identity.db").str().is_some() && self.row_of(k).is_none() && !self.is_none(names(f))).collect::<Vec<_>>() {
            let role = |r: &str| file.at("identity.roles").arr().iter().any(|x| x.str() == Some(r));
            let wanted = if role("nation.main_cup") || *key == "usa_open_cup" { "main" } else if role("nation.super_cup") { "super" } else if role("nation.league_cup") || key.ends_with("_lge_cup") || *key == "jap_j_cup" { "league" } else { "" };
            match free.iter().position(|c| !wanted.is_empty() && kind(&c.name) == wanted) {
                Some(k) => {
                    let row = free.remove(k);
                    self.name(names(file), row);
                }
                None => {
                    let name = file.at("identity.db").str().unwrap_or("");
                    self.say(of, say!(self.lang, "no competition of the database was found for {key} (\"{name}\"): give its name with --names", "nenhuma competição da base foi achada para {key} (\"{name}\"): dê o nome dela com --names", key = key, name = name));
                }
            }
        }
    }

    /// The files of the leagues that are not as the library's, and the levels whose format cannot stay beside a changed one.
    fn leagues(&mut self, plays: &[Plays], plain: &BTreeSet<usize>, nation: &Json, of: &str) -> (Vec<Json>, Vec<usize>) {
        // the rules of every season: a league of another size has no variants, and its neighbours go up and down as it does
        let steady: Vec<Json> = plays.iter().map(|p| {
            let mut file = original(p.copy_of.unwrap_or(&p.id)).cloned().unwrap_or(Json::Null);
            file.remove("variants");
            file
        }).collect();
        let was = |p: &Plays| plays.iter().position(|x| x.id == p.id).map_or(&Json::Null, |k| &steady[k]);
        let rungs: Vec<usize> = plays.iter().map(|p| p.rung).collect::<BTreeSet<_>>().into_iter().collect();
        let at = |k: usize| plays.iter().filter(move |p| p.rung == k);
        let tables_at = |k: usize| at(k).map(|p| p.tables).sum::<i64>();
        let old = |k: usize, up: bool| at(k).filter(|p| p.copy_of.is_none()).filter_map(|p| { let m = moves(was(p)); if up { m.1 } else { m.0 } }).sum::<i64>();
        let mut more = Vec::new();
        // how many go up over each boundary, by the level below it
        let mut over: HashMap<usize, i64> = HashMap::new();
        for w in rungs.windows(2) {
            let (upper, lower) = (w[0], w[1]);
            let (was_up, was_down) = (old(lower, true), old(upper, false));
            let asked = if was_up > 0 { was_up } else { was_down.max(1) };
            if !plain.contains(&upper) && !plain.contains(&lower) {
                over.insert(lower, asked);
                continue;
            }
            let (t, u) = (tables_at(lower).max(1), tables_at(upper).max(1));
            let least = at(upper).chain(at(lower)).map(|p| p.clubs / p.tables).min().unwrap_or(2);
            let fits = |n: &i64| n % t == 0 && n % u == 0 && n / t <= least / 2 && n / u <= least / 2;
            let n = (1..=60).filter(fits).min_by_key(|n| ((n - asked).abs(), *n)).unwrap_or(t.max(u));
            over.insert(lower, n);
            // a play-off between the two is of both or of none, and the one that goes up by a play-off keeps its number
            let from = |of: &Plays, by: &Plays| was(by).get("stages").text().contains(&format!("\"{}:", of.id));
            let between = at(upper).any(|u| was(u).at("rules.promotion.playoff_down").int().unwrap_or(0) > 0 || at(lower).any(|l| from(u, l) || from(l, u)));
            if between || (n != asked && !plain.contains(&lower)) {
                more.extend([upper, lower]);
            }
        }
        let mut files = Vec::new();
        for (k, p) in plays.iter().enumerate() {
            let (file, simple) = (was(p), plain.contains(&p.rung));
            // the whole league that plays again in a stage (Argentina's second tournament): with fewer days than a round robin
            // takes, it would not be held
            let again = |s: &Json| s.at("sides.division").str() == Some(&p.id) && s.get("sides").get("section").is_null() && (1..a_leg(p.clubs)).contains(&(s.get("rounds").arr().len() as i64));
            if !simple && file.get("stages").arr().iter().any(again) {
                more.push(p.rung);
            }
            let above = rungs.iter().rev().find(|r| **r < p.rung);
            let up = above.and(over.get(&p.rung)).copied().unwrap_or(0) / tables_at(p.rung).max(1);
            let next = rungs.iter().find(|r| **r > p.rung);
            let each = p.clubs / p.tables;
            let down = match next {
                Some(next) => over.get(next).copied().unwrap_or(0) / tables_at(p.rung).max(1),
                None => (moves(file).0.unwrap_or(0) / tables(&library(file.get("id").str().unwrap_or(""), YEAR))).min(each / 4),
            };
            let mut f = object([("format", "cm0102-central".into()), ("version", 2i64.into()), ("kind", "competition".into()), ("id", p.id.as_str().into()), ("engine", "data".into())]);
            // the numbers of `TAKEN_TOO` are of the game's code, and the hub plays with the file's
            let whole_season = |y: i32| takes(&p.id, p.clubs, y) && (library(&p.id, y).at("table.clubs").is_null() || !TAKEN_TOO.contains(&(p.id.as_str(), p.clubs)));
            let resized = simple || !whole_season(YEAR) || !whole_season(YEAR + 2);
            let mut changed = resized;
            if !simple {
                let own = file.at("rules.promotion.relegated").int().unwrap_or(0);
                if next.is_some_and(|n| plain.contains(n)) && own != down {
                    f.set("rules.promotion.relegated", down);
                    changed = true;
                }
                if resized && !understood(file) {
                    more.push(p.rung);
                }
            }
            if simple {
                let mut stages: Vec<Json> = Vec::new();
                for t in 1..p.tables {
                    let section = p.parts.get(t as usize).filter(|_| in_sections(p)).map_or(Json::Null, |s| object([("division", p.id.as_str().into()), ("section", db_ref(&s.0.name))]));
                    stages.push(object([("type", "league".into()), ("stage", (t - 1).into()), ("phase", 0i64.into()), ("label", file.at(&format!("stages.{}.label", t - 1)).clone()),
                        ("size", ((p.clubs + p.tables - 1 - t) / p.tables).into()), ("sides", section)]));
                }
                f.set("class", object([("type", "league".into()), ("modes", Json::Null)]));
                f.set("constructor.stages", p.tables - 1);
                f.set("rules", object([("promotion", object([("direct", up.into()), ("playoff_up", 0i64.into()), ("playoff_down", 0i64.into()), ("relegated", down.into())])),
                    ("bits", ((file.at("rules.bits").int().unwrap_or(3) & !8) | 3).into()), ("tiebreak_matches", 0i64.into())]));
                f.set("table.clubs_per", if p.tables > 1 { "group".into() } else { Json::Null });
                f.set("table.section", p.parts.first().filter(|_| p.tables > 1 && in_sections(p)).map_or(Json::Null, |s| db_ref(&s.0.name)));
                f.set("stages", stages);
                ["groups", "playoff", "modes_params", "records", "by_club_count"].iter().filter(|k| file.has(k)).for_each(|k| {
                    f.set(k, Json::Null);
                });
            }
            if !resized && library(&p.id, YEAR).at("rules.promotion") != file.at("rules.promotion") {
                f.set("variants", Vec::new());
                changed = true;
            }
            if resized {
                let mut changed_stages = false;
                let size = (p.clubs + p.tables - 1) / p.tables;
                f.set("table.clubs", size);
                f.set("variants", Vec::new());
                if !simple && file.has("by_club_count") {
                    f.set("by_club_count", Json::Null);
                }
                match rounds(file.get("id").str().unwrap_or(""), simple, size, nation) {
                    Ok((rounds, legs)) => {
                        f.set("rules.legs", legs);
                        for t in 0..f.get("stages").arr().len() {
                            f.set(&format!("stages.{t}.rounds"), rounds.clone());
                        }
                        // the stretches of the season are as long, one beside the other
                        let (now, was) = (rounds.arr().len() as i64, file.at("calendar.rounds").arr().len().max(1) as i64);
                        let mut stages = if simple { Vec::new() } else { file.get("stages").arr().to_vec() };
                        // the places of a play-out are counted from the foot of the table
                        let taller = size - library(&p.id, YEAR).at("table.clubs").int().unwrap_or(size);
                        for s in stages.iter_mut().filter(|s| taller != 0 && s.get("decides").str() == Some("relegation")) {
                            let sides = s.get("sides").arr().iter().map(|x| match x.str().and_then(|x| x.strip_prefix("table:")?.parse::<i64>().ok()) {
                                Some(place) => format!("table:{}", place + taller).into(),
                                None => x.clone(),
                            }).collect::<Vec<Json>>();
                            let seeds: Vec<Json> = s.get("seeds").arr().iter().map(|x| x.int().map_or(x.clone(), |n| (n + taller).into())).collect();
                            s.set("sides", sides);
                            if !seeds.is_empty() {
                                s.set("seeds", seeds);
                            }
                            changed_stages = true;
                        }
                        for s in stages.iter_mut().filter(|_| now != was) {
                            if let [Json::Num(a), Json::Num(b)] = s.get("rounds_from_main").arr() {
                                let (a, b) = (*a as i64, *b as i64);
                                s.set("rounds_from_main", vec![((a - 1) * now / was + 1).into(), (b * now / was).into()]);
                                changed_stages = true;
                            }
                        }
                        if changed_stages {
                            f.set("stages", stages);
                        }
                        f.set("calendar", object([("rounds", rounds)]));
                    }
                    Err(_) if !simple => more.push(p.rung),
                    Err(e) => self.say(of, format!("{}: {e}", p.id)),
                }
            }
            // the links down go from one league to the next, the parallel ones one after the other
            for (member, to) in [("league_above", k.checked_sub(1)), ("league_below", Some(k + 1))] {
                let own = file.at(&format!("rules.{member}"));
                let to = to.and_then(|k| plays.get(k)).map(|p| p.id.as_str());
                if own.str().or(own.get("id").str()) != to {
                    f.set(&format!("rules.{member}"), to.map_or(Json::Null, Json::from));
                    changed = true;
                }
            }
            if let (Some(from), Some(part)) = (p.copy_of, p.parts.first()) {
                let mut new = original(from).cloned().unwrap_or(Json::Null);
                ["exe", "presets", "source", "notes", "extra", "status", "turnover"].iter().for_each(|k| {
                    new.remove(k);
                });
                new.set("identity", object([("db", part.0.name.as_str().into()), ("nation", file.at("identity.nation").clone()), ("tier", file.at("identity.tier").clone()), ("roles", Vec::new().into())]));
                f = overlay(&new, &f);
                f.set("table.division", p.id.as_str());
            }
            if changed {
                files.push(f);
            }
        }
        (files, more)
    }

    /// A league of the ladder with no clubs: the hub has it and does not hold it, for the game's code would stop. None for one
    /// with no competition in the database.
    fn gone(&self, id: &str) -> Option<Json> {
        let row = self.row_of(id)?;
        let (name, clubs) = (row.name.as_str(), self.clubs_in(row));
        let mut f = object([("format", "cm0102-central".into()), ("version", 2i64.into()), ("kind", "competition".into()), ("id", id.into()), ("engine", "data".into())]);
        // of no ladder, and not at the top of one
        f.set("rules", object([("promotion", object([("direct", 0i64.into()), ("playoff_up", 0i64.into()), ("playoff_down", 0i64.into()), ("relegated", 0i64.into())])),
            ("league_above", db_ref(name)), ("league_below", Json::Null)]));
        f.set("stages", Vec::new());
        if clubs > 1 {
            f.set("table.clubs", clubs); // two or three clubs play among themselves
        }
        Some(f)
    }

    /// The turnover of the ladder, in the file of its first league.
    fn turnover(&self, files: &mut Vec<Json>, top: &str, was: &Json, ladder: &[Json], plays: &[Plays], no_states: bool) {
        let mut own = object([("ladder", ladder.to_vec().into())]);
        let there = |id: &Json| id.str().is_some_and(|id| plays.iter().any(|p| p.id == id));
        // the clubs filed under the parts go to the league that has them all
        let parted: Vec<&Plays> = plays.iter().filter(|p| p.copy_of.is_none() && p.parts.iter().any(|x| self.row_of(&p.id).is_none_or(|r| r.id != x.0.id))).collect();
        let mut start: Vec<Json> = parted.iter().map(|p| {
            let from: Vec<Json> = p.parts.iter().map(|x| db_ref(&x.0.name)).collect();
            object([("from", from.into()), ("to", p.id.as_str().into()), ("section", if in_sections(p) { "from".into() } else { Json::Null })])
        }).collect();
        let changed = |id: &Json| plays.iter().any(|p| Some(p.id.as_str()) == id.str() && !p.parts.is_empty());
        // (`outside`: the clubs of every other division in one, which today's has in its own)
        let found = |v: &Json| list(v).iter().any(|r| r.str().is_some() || self.row_ref(r).is_some());
        start.extend(was.get("at_start").arr().iter().filter(|v| !changed(v.get("to")) && found(v.get("to")) && found(v.get("from"))).cloned());
        let mut regroup: Vec<Json> = Vec::new();
        for v in was.get("regroup").arr() {
            let mut new = v.clone();
            let of = plays.iter().find(|p| Some(p.id.as_str()) == v.get("of").str());
            if let Some(p) = of.filter(|p| !p.parts.is_empty()) {
                if !in_sections(p) {
                    continue;
                }
                new.set("divisions", p.parts.iter().map(|x| db_ref(&x.0.name)).collect::<Vec<_>>());
            } else if v.has("of") && of.is_none() {
                continue;
            } else if let Some(p) = v.get("divisions").arr().iter().find_map(|d| plays.iter().find(|p| Some(p.id.as_str()) == d.str())) {
                let all: Vec<Json> = plays.iter().filter(|x| x.rung == p.rung).map(|x| x.id.as_str().into()).collect();
                if all.len() < 2 {
                    continue;
                }
                new.set("divisions", all);
            } else if !v.has("of") {
                // of the divisions nobody plays, the ones the database has
                let level = ladder.iter().find(|l| v.get("divisions").arr().iter().filter_map(|d| self.row_ref(d)).any(|c| list(l).iter().any(|x| x.get("db").str() == Some(&c.name))));
                let Some(level) = level.filter(|l| l.arr().len() > 1) else { continue };
                new.set("divisions", level.clone());
                new.remove("size");
            }
            regroup.push(new);
        }
        let caps: Vec<Json> = was.get("caps").arr().iter().filter(|c| there(c.get("league"))).cloned().collect();
        let mut feeder = was.get("feeder").clone();
        ["to", "to_each"].iter().for_each(|k| {
            feeder.remove(k); // each club that goes down takes the place of the one that came up
        });
        if !feeder.get("one_each").arr().is_empty() {
            feeder.set("one_each", true);
        }
        for (k, v) in [("at_start", Json::from(start)), ("regroup", regroup.into()), ("caps", caps.into()), ("feeder", feeder)] {
            if was.has(k) || !v.arr().is_empty() {
                own.set(k, if v.members().is_empty() && v.arr().is_empty() { Json::Null } else { v });
            }
        }
        // what goes with the number of the original's clubs
        let gone = ["swaps", "chain", "serie_c_entry", "steps"].into_iter().chain(no_states.then_some("state_exchange"));
        for k in gone.filter(|k| was.has(k)) {
            own.set(k, Json::Null);
        }
        if !files.iter().any(|f| f.get("id").str() == Some(top)) {
            files.push(object([("format", "cm0102-central".into()), ("version", 2i64.into()), ("kind", "competition".into()), ("id", top.into()), ("engine", "data".into())]));
        }
        if let Some(f) = files.iter_mut().find(|f| f.get("id").str() == Some(top)) {
            f.set("turnover", own);
        }
    }

    /// Whether a source of a cup has fewer clubs here than it asks for: the game's code stops there, and the hub completes it.
    fn short_of_clubs(&self, cup: &Json, nation: i32) -> bool {
        cup.get("entrants").arr().iter().any(|e| {
            let of = if e.at("from.nation").is_null() { e.get("from") } else { e.at("from.divisions") };
            let rows: Vec<i32> = list(of).iter().filter_map(|r| r.str().map_or_else(|| self.row_ref(r), |id| self.row_of(id))).map(|r| r.id).collect();
            let held = self.db.clubs.iter().filter(|c| c.nation == nation && (of.is_null() || rows.contains(&c.division))).count() as i64;
            !e.has("section") && e.get("count").int().is_some_and(|n| held < n)
        })
    }

    /// The cups the hub plays with the leagues, without what is gone from them.
    fn cups(&self, files: &mut Vec<Json>, own: &[(&'static str, &'static Json)], gone: &[&str], plays: &[Plays], nation: i32) {
        // the game's code of the FA Cup has room for the 92 clubs of these, no more and no less
        let english = |id: &str| ["eng_prm", "eng_first", "eng_second", "eng_third"].contains(&id);
        let other_fa_cup = plays.iter().filter(|p| english(&p.id)).map(|p| p.clubs).sum::<i64>() != 92 || gone.iter().any(|g| g.starts_with("eng_"));
        let lost = |v: &Json| v.str().is_some_and(|id| gone.contains(&id)) || (v.has("db") && self.row_ref(v).is_none());
        let leagues: Vec<Json> = own.iter().filter(|(k, f)| f.at("class.type").str() == Some("league") && f.at("table.club_field").is_null()
            && !gone.contains(k) && self.row_of(k).is_some_and(|r| self.clubs_in(r) > 3)).map(|(k, _)| Json::from(*k)).collect();
        for (key, file) in own.iter().filter(|(k, _)| self.row_of(k).is_some()) {
            let simple = *key == "bra_cup" || (*key == "eng_fa_cup" && other_fa_cup);
            if !simple && !goes_with_the_leagues(key, file) {
                continue;
            }
            let mut entrants: Vec<Json> = Vec::new();
            for e in file.get("entrants").arr() {
                let mut e = e.clone();
                // a list keeps the ones that are left; a source with none goes
                let mut whole = true;
                for path in ["from", "from.divisions", "from.not", "came_from", "came_from.not", "section", "if_same_club.from", "if.not.from.divisions.not", "class_if.from"] {
                    let v = e.at(path).clone();
                    if lost(&v) {
                        whole = false;
                    } else if v.arr().iter().any(lost) {
                        let left: Vec<Json> = v.arr().iter().filter(|x| !lost(x)).cloned().collect();
                        whole &= !left.is_empty() || path.ends_with("not");
                        e.set(path, left);
                    }
                }
                let missing: Vec<String> = club_refs(&e).into_iter().filter(|r| r.path.starts_with("clubs.") && self.db.find_club(r.id, &r.names, Some(nation), None).is_none()).map(|r| r.path).collect();
                for path in missing.iter().rev() {
                    let item = path.split('.').take(2).collect::<Vec<_>>().join(".");
                    e.remove(&item);
                }
                whole &= missing.is_empty() || !e.get("clubs").arr().is_empty();
                if whole {
                    entrants.push(e);
                }
            }
            if simple || (entrants.is_empty() && !file.get("entrants").arr().is_empty()) {
                entrants = vec![object([("from", leagues.clone().into())])];
            }
            // its code counts the clubs of leagues that are not played by theirs
            let mut f = object([("format", "cm0102-central".into()), ("version", 2i64.into()), ("kind", "competition".into()), ("id", (*key).into()), ("engine", "data".into())]);
            let one_draw = in_one_draw(file);
            let sections = one_draw.is_some();
            for (member, v) in one_draw.iter().flat_map(Json::members) {
                f.set(member, v.clone());
            }
            if simple {
                f.set("class", object([("type", file.at("class.type").clone()), ("modes", Json::Null)]));
            }
            // a draw that leaves a club without a rival (the Portuguese cup's fifteen) has its rounds counted by the hub
            let mut stages = file.get("stages").clone();
            let mut odd = false;
            for round in stages.arr_mut().into_iter().flatten().filter_map(|s| s.at_mut("rounds")?.arr_mut()).flatten() {
                odd |= round.at("teams.0").int().is_some_and(|n| n % 2 == 1);
                round.set("teams", Json::Null);
            }
            if odd && !sections {
                f.set("stages", stages);
            }
            if entrants != file.get("entrants").arr() {
                f.set("entrants", entrants);
            }
            files.push(f);
        }
    }

    /// The competitions the player may leave out that count on what is not there.
    fn turn_off(&mut self, nation: &str, gone: &[&str], states: &[&'static str], no_states: bool, plays: &[Plays]) {
        let mut off: Vec<&'static str> = Vec::new();
        // ponytail: said, not solved; the cup by the hub, with its groups, when a database like this turns up
        if nation == "ita" && gone.contains(&"ita_ser_c1a") {
            self.say(nation, pick(self.lang, "the game's code of the Italian cup fills it with clubs of the third level, which the database does not have: the game may stop there",
                "o código do jogo completa a copa da Itália com clubes do terceiro nível, que a base não tem: o jogo pode parar aí").to_string());
        }
        if no_states {
            off.extend(states.iter().copied().chain(["bra_champ_cup"]));
        }
        if nation == "ita" && (gone.iter().any(|g| g.starts_with("ita_ser_c")) || plays.iter().any(|p| p.id.starts_with("ita_ser_c") && !takes(&p.id, p.clubs, YEAR))) {
            off.push("ita_c_cup"); // the game's code counts the ninety clubs of the C1 and the C2
        }
        if nation == "eng" && plays.iter().any(|p| matches!(p.id.as_str(), "eng_second" | "eng_third") && p.clubs != 24) {
            off.push("eng_auto_cup");
        }
        if nation == "usa" {
            off.push("usa_mls_all_stars"); // the squads of the two conferences
        }
        let lang = self.lang;
        off.retain(|id| !self.his.iter().any(|his| his == id));
        for id in off {
            self.say(nation, say!(lang, "{id} is turned off: its clubs are not there", "{id} fica desligada: os clubes dela não estão lá", id = id));
            self.off.push(id.into());
        }
    }
}

/// Whether the parts of a league are its tables: as many clubs in each, as the turnover makes them again.
fn in_sections(p: &Plays) -> bool {
    p.tables > 1 && p.parts.len() as i64 == p.tables && p.parts.iter().all(|x| x.1 == p.parts[0].1)
}

/// What the validator refuses in these files, over the library's.
fn errors(files: &[Json], db: &Database, lang: Lang) -> Vec<Finding> {
    let ours = |k: &str| files.iter().any(|f| key_of(f).as_deref() == Some(k));
    let over: Vec<(String, &Json)> = files.iter().filter_map(|f| Some((key_of(f)?, f))).chain(LIBRARY.iter().filter(|l| !ours(l.0)).filter_map(|l| Some((l.0.to_string(), original(l.0)?)))).collect();
    validate(&over, &ours, Some(db), lang).into_iter().filter(|f| f.level == Level::Error).collect()
}

fn names_of_file(file: &Json) -> Vec<String> {
    names(file).map(folded).collect()
}

/// A file of the world with these names.
fn world(names: Json) -> Json {
    object([("format", "cm0102-central".into()), ("version", 2i64.into()), ("kind", "world".into()), ("id", "world".into()), ("names", names)])
}

/// What files say of the rows of the database by the names they give (`identity.db`): of the library's competitions, the ones
/// that are under another name there (a league, in a row with clubs); of the new ones, the rows they take. A row that two of
/// the library's name, as the parts of a level, is found by its place.
fn rows_of_files(db: &Database, files: &[Json]) -> (Vec<(String, String)>, Vec<String>) {
    let (mut renamed, mut new): (Vec<(String, String)>, Vec<String>) = Default::default();
    for f in files.iter().filter(|f| f.get("kind").str() == Some("competition")) {
        let Some(row) = db.comp(names(f)) else { continue };
        let Some(was) = key_of(f).and_then(|k| original(&k)) else {
            new.push(row.name.clone());
            continue;
        };
        let empty = was.at("class.type").str() == Some("league") && !db.clubs.iter().any(|c| c.division == row.id || c.reserve_division == row.id);
        let own = was.at("identity.db").str().filter(|_| !empty && !names(was).any(|n| folded(n) == folded(&row.name)));
        renamed.extend(own.map(|wanted| (wanted.to_string(), row.name.clone())));
    }
    let once = |row: &str| renamed.iter().filter(|r| r.1 == row).count() == 1;
    (renamed.iter().filter(|r| once(&r.1)).cloned().collect(), new)
}

/// The pack that makes the game play a database, which from here on answers to the names in it. `names` has the ones known: a
/// `world` file, a pack with one, or only its `names` (`{"competitions": {the game's: the database's}, "awards": {...}}`); the
/// competitions of a pack say their rows too. The ones that are not there are found by the place of each competition.
pub fn fit(db: &mut Database, names: &Json, lang: Lang) -> Fitted {
    const KINDS: [&str; 4] = ["competitions", "awards", "nations", "clubs"];
    let (renamed_there, theirs) = rows_of_files(db, names.get("files").arr());
    let theirs: Vec<String> = theirs.iter().map(|row| folded(row)).collect();
    let his: Vec<String> = names.get("files").arr().iter().filter(|f| f.get("engine").str() == Some("data")).filter_map(key_of).collect();
    // the world's file of a pack, as the one this command writes
    let names = names.get("files").arr().iter().find(|f| f.get("kind").str() == Some("world")).unwrap_or(names);
    let given = world(if names.has("names") { names.get("names").clone() } else { names.clone() });
    // the ones that serve in this database
    let mut kept: Vec<(String, Json)> = KINDS.iter().map(|kind| {
        let of = other_names(&given, kind, &|n| db.has(kind, n).unwrap_or(false));
        let without = none(&given, kind).filter(|n| !db.has(kind, n).unwrap_or(false)).map(|n| (n.to_string(), Json::Null));
        (kind.to_string(), Json::Obj(of.into_iter().map(|(wanted, own)| (wanted.to_string(), own.into())).chain(without).collect()))
    }).collect();
    if let Json::Obj(comps) = &mut kept[0].1 {
        let given: Vec<String> = comps.iter().map(|m| folded(&m.0)).collect();
        comps.extend(renamed_there.into_iter().filter(|(wanted, _)| !given.contains(&folded(wanted))).map(|(wanted, row)| (wanted, row.into())));
    }
    let taken: Vec<String> = kept[0].1.members().iter().filter_map(|m| m.1.str()).map(folded).chain(theirs.iter().cloned()).collect();
    db.learn([&world(Json::Obj(kept.clone()))]);
    let renamed = db.missing().iter().filter(|m| ["competitions", "awards"].contains(&m.0)).map(|m| m.1.len()).sum::<usize>() > MANY_MISSING;
    let all = |db: &Database, naming: bool| {
        let mut fit = Fit { db, lang, naming, taken: taken.clone(), renamed, none: none(&given, KINDS[0]).map(folded).collect(), proposed: Vec::new(), said: Vec::new(), files: Vec::new(), off: Vec::new(), gone: Vec::new(), his: his.clone() };
        for file in LIBRARY.iter().filter(|f| f.0.starts_with("nation:")).filter_map(|f| original(f.0)) {
            fit.nation(file);
        }
        if naming {
            fit.names_between_nations();
        }
        (fit.proposed, fit.said, fit.files, fit.off, fit.gone)
    };
    // the cups, the competitions between countries and the awards of a renamed database are in their places still
    // (`by_place`); a league is looked for among the divisions first
    let of_the_library: BTreeSet<String> = LIBRARY.iter().filter_map(|f| original(f.0)).filter(|f| f.get("kind").str() == Some("competition")).flat_map(names_of_file).collect();
    let place = |db: &Database, kept: &mut [(String, Json)], which: &dyn Fn(&str, &Comp) -> bool| {
        let mut placed = Vec::new();
        for (kind, given) in kept.iter_mut().take(if renamed { 2 } else { 0 }) {
            // the rows a name has already, and the names the player says no row answers to
            let taken: Vec<String> = given.members().iter().filter_map(|m| m.1.str()).map(folded).collect();
            let none: Vec<String> = given.members().iter().filter(|m| m.1.is_null()).map(|m| folded(&m.0)).collect();
            // a row one of the player's new competitions takes is no other competition's
            let is_theirs = |was: &str, row: &Comp| theirs.contains(&folded(&row.name)) && of_the_library.contains(&folded(was));
            let free = |was: &str, row: &Comp| !none.contains(&folded(was)) && !taken.contains(&folded(&row.name)) && (kind == "awards" || !is_theirs(was, row) && which(was, row));
            let found = by_place(db, kind).into_iter().filter(|(was, row)| free(was, row)).map(|(was, row)| (was.to_string(), row.name.clone())).collect::<Vec<_>>();
            if let Json::Obj(names) = given {
                names.extend(found.iter().map(|(was, now)| (was.clone(), now.as_str().into())));
            }
            placed.extend(found.into_iter().filter(|_| kind == "competitions"));
        }
        placed
    };
    let leagues: Vec<String> = LIBRARY.iter().filter_map(|f| original(f.0)).filter(|f| f.at("class.type").str() == Some("league")).filter_map(|f| f.at("identity.db").str()).map(folded).collect();
    let mut proposed = place(db, &mut kept, &|was, _| !leagues.contains(&folded(was)));
    db.learn([&world(Json::Obj(kept.clone()))]);
    let of_ladders = all(db, true).0;
    if let Json::Obj(comps) = &mut kept[0].1 {
        comps.extend(of_ladders.iter().map(|(was, now)| (was.clone(), now.as_str().into())));
    }
    proposed.extend(of_ladders);
    db.learn([&world(Json::Obj(kept.clone()))]);
    proposed.extend(place(db, &mut kept, &|_, row| db.clubs.iter().any(|c| c.division == row.id || c.reserve_division == row.id)));
    db.learn([&world(Json::Obj(kept.clone()))]);
    // a league with no clubs whose name the database does not have is one the game does not set up: its row under another
    // name would have it
    let gone: Vec<String> = all(db, false).4.iter().filter_map(|id| original(id)).flat_map(names_of_file).collect();
    if let Json::Obj(comps) = &mut kept[0].1 {
        comps.retain(|(wanted, _)| !gone.contains(&folded(wanted)));
    }
    kept.retain(|k| !k.1.members().is_empty());
    let names = world(Json::Obj(kept));
    db.learn([&names]);
    let (_, mut said, mut files, off, _) = all(db, false);
    said.extend(proposed.iter().map(|(was, now)| format!("{was} = {now}")));
    let lacks: Vec<&str> = db.missing().into_iter().filter(|m| m.0 == "competitions").flat_map(|m| m.1).collect();
    if lacks.len() > MANY_MISSING {
        said.push(say!(lang, "no name of the database for {n} competitions the game looks for; --names may give them: {all}", "nenhum nome da base para {n} competições que o jogo procura; --names pode dá-los: {all}",
            n = lacks.len(), all = lacks.join(", ")));
    }
    if !names.get("names").members().is_empty() {
        files.insert(0, names);
    }
    for c in db.comps.iter().filter(|c| !told_apart(db, c)) {
        let clubs = db.clubs.iter().filter(|x| x.division == c.id).count();
        if clubs > 3 {
            said.push(say!(lang, "the {n} clubs of the competition {id} are left out: \"{name}\" is the name of another one before it, or none", "os {n} clubes da competição {id} ficam de fora: \"{name}\" é o nome de outra antes dela, ou nenhum",
                n = clubs, id = c.id, name = c.name));
        }
    }
    // what a nation says at each try
    let mut told = BTreeSet::new();
    said.retain(|line| told.insert(line.clone()));
    let mut pack = Json::Null;
    if !files.is_empty() || !off.is_empty() {
        pack = export(pick(lang, "Database fit", "Ajuste à base"), pick(lang, "This database", "Esta base"), &files.iter().collect::<Vec<_>>(), None);
        pack.set("inactive", off);
    }
    Fitted { pack, said, proposed }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::tests::{record, Folder};

    /// The rows the files of a player name are theirs: of one of the library's under another name, when it has the clubs, and
    /// of the new ones, which no place gives to another.
    #[test]
    fn what_the_files_say_of_the_rows() {
        let (nations, mut divisions) = of_the_library();
        let finland = nations.iter().position(|n| n.get("id").str() == Some("fin")).unwrap() as i32;
        divisions.extend([("Copa Sudamericana", -1, 0), ("Ykkosliiga", finland, 10), ("Empty Liga", finland, 0)].map(|(name, nation, clubs)| (name.to_string(), nation, 5, clubs)));
        let db = database("rows_of_files", &nations, &divisions);
        let file = |(id, name): (&str, &str)| Json::parse(&format!(r#"{{"format": "cm0102-central", "version": 2, "kind": "competition", "id": "{id}", "identity": {{"db": "{name}"}}}}"#)).unwrap();
        let files = [("fin_first", "Ykkosliiga"), ("fin_prm", "Empty Liga"), ("conmebol_sudamericana", "Copa Sudamericana"), ("eng_fa_cup", "English FA Cup"), ("nowhere", "Nowhere")].map(file);
        assert_eq!(rows_of_files(&db, &files), (vec![("Finnish First Division".to_string(), "Ykkosliiga".to_string())], vec!["Copa Sudamericana".to_string()]));
        let two = [("fin_first", "Ykkosliiga"), ("fin_prm", "Ykkosliiga")].map(file);
        assert_eq!(rows_of_files(&db, &two).0, [], "two of the library's in one row");
    }

    /// A division of an invented database: its name, its nation (the place in the library), its reputation and its clubs.
    type Division = (String, i32, i32, i64);

    /// The nations of the library, the divisions of its leagues with as many clubs as each one takes, and every other
    /// competition the game looks for.
    fn of_the_library() -> (Vec<&'static Json>, Vec<Division>) {
        let nations: Vec<&Json> = LIBRARY.iter().filter(|f| f.0.starts_with("nation:")).filter_map(|f| original(f.0)).collect();
        let mut out: Vec<Division> = Vec::new();
        let mut put = |name: &str, nation: i32, reputation: i32, clubs: i64| if !out.iter().any(|d| folded(&d.0) == folded(name)) { out.push((name.to_string(), nation, reputation, clubs)) };
        put("A Lower Division", -1, 1, 30);
        for (n, nation) in nations.iter().enumerate() {
            let own = || LIBRARY.iter().filter_map(|f| original(f.0)).filter(|f| f.at("identity.nation") == nation.get("id"));
            for top in own().filter(|f| !f.at("turnover.ladder").arr().is_empty()) {
                for (k, rung) in rungs(top.get("turnover")).iter().enumerate() {
                    let parts = sections(top.get("turnover"), rung);
                    for id in &rung.ids {
                        let file = library(id, YEAR);
                        let clubs = file.at("table.clubs").int().unwrap_or(10) * tables(&file);
                        put(file.at("identity.db").str().unwrap(), n as i32, 20 - k as i32, if parts.is_empty() { clubs } else { 0 });
                        parts.iter().for_each(|p| put(p.get("db").str().unwrap(), n as i32, 20 - k as i32, clubs / parts.len() as i64));
                    }
                    rung.refs.iter().filter(|r| r.get("db").str() != Some("A Lower Division")).for_each(|r| put(r.get("db").str().unwrap(), n as i32, 20 - k as i32, 14));
                }
            }
            own().filter_map(|f| Some((f.at("identity.db").str()?, takes_clubs(f)))).for_each(|(name, clubs)| put(name, n as i32, 5, clubs));
        }
        KEY_NAMES.iter().filter(|k| k.0 == "competitions").flat_map(|k| k.1).filter_map(|k| k.split('|').next()).for_each(|k| put(k, -1, 1, 0));
        (nations, out)
    }

    /// The clubs of a league of no ladder; none for a cup, and for a state league, whose clubs are of another division.
    fn takes_clubs(file: &Json) -> i64 {
        match file.at("identity.id").str().or(file.get("id").str()) {
            Some("usa_mls") => 12,
            _ if file.at("class.type").str() != Some("league") || file.at("table.club_field").str().is_some() => 0,
            _ => file.at("table.clubs").int().unwrap_or(0),
        }
    }

    fn database(tag: &str, nations: &[&Json], divisions: &[Division]) -> Database {
        let latin = |name: &str| name.chars().map(|c| u8::try_from(c as u32).unwrap_or(b'?')).collect::<Vec<u8>>();
        let dir = Folder(std::env::temp_dir().join(format!("hub_fit_{}_{}", tag, std::process::id())));
        std::fs::create_dir_all(&dir.0).unwrap();
        let write = |name: &str, records: Vec<Vec<u8>>| std::fs::write(dir.0.join(name), records.concat()).unwrap();
        let mut clubs = Vec::new();
        for (row, (name, nation, reputation, count)) in divisions.iter().enumerate() {
            let states = LIBRARY.iter().filter_map(|f| original(f.0)).find(|f| f.at("table.club_field").str().is_some() && f.at("identity.db").str() == Some(name));
            let (count, division, state) = states.map_or((*count, row as i32, -1), |s| (s.at("table.clubs").int().unwrap(), -1, row as i32));
            for k in 0..count {
                let id = clubs.len() as i32;
                clubs.push(record(581, id, format!("Club {id}").as_bytes(), b"", &[(0x53, *nation), (0x57, division), (0x5b, -1), (0x60, state), (0x80, reputation * 100 + k as i32)]));
            }
        }
        write("club.dat", clubs);
        write("nat_club.dat", vec![record(581, 99999, b"None", b"", &[(0x53, -1), (0x57, -1)])]);
        write("nation.dat", nations.iter().enumerate().map(|(i, n)| record(290, i as i32, &latin(n.at("identity.db").str().unwrap()), b"", &[(0x71, 0)])).collect());
        write("club_comp.dat", divisions.iter().enumerate().map(|(i, d)| record(107, i as i32, &latin(&d.0), b"", &[(0x59, 0), (0x5d, d.1), (0x69, d.2)])).collect());
        write("nation_comp.dat", vec![record(107, 9999, b"World Cup", b"WC", &[(0x59, -1), (0x5d, -1)])]);
        write("continent.dat", vec![record(198, 0, b"Europe", b"", &[])]);
        Database::open(&dir.0).unwrap()
    }

    #[test]
    fn the_originals_numbers_need_no_pack() {
        let (nations, divisions) = of_the_library();
        let mut db = database("same", &nations, &divisions);
        let made = fit(&mut db, &Json::Null, Lang::En);
        assert!(made.pack.is_null() && made.said.is_empty() && made.proposed.is_empty(), "{:#?}", made.said);
    }

    /// A state league with other clubs than the original's: the round robins its days hold, and its halves.
    #[test]
    fn the_state_leagues_of_today() {
        let of = |id: &str, clubs: i64| {
            let f = state_league(id, clubs);
            let halves: Vec<String> = f.get("stages").arr().iter().map(|s| s.get("rounds_from_main").text().split_whitespace().collect()).collect();
            (f.at("table.clubs").int().unwrap(), f.at("rules.legs").int().unwrap(), halves.join(" "), f.at("rules.bits").int().is_some_and(|b| b & 1 == 1))
        };
        assert_eq!(of("bra_reg_gaucho", 12), (12, 1, String::new(), false));
        assert_eq!(of("bra_reg_pern", 8), (8, 2, String::new(), false));
        assert_eq!(of("bra_reg_rio", 10), (10, 2, "[1,9] [10,18] null".to_string(), false));
        assert_eq!(of("bra_reg_rio", 16), (16, 1, String::new(), true));
    }

    /// The French leagues have other promotions in 2001 than after it: one of another size takes the others with it.
    #[test]
    fn a_league_whose_neighbours_change_after_a_season() {
        let (nations, mut divisions) = of_the_library();
        divisions.iter_mut().find(|d| d.0 == "French National").unwrap().3 = 18;
        let mut db = database("neighbours", &nations, &divisions);
        let made = fit(&mut db, &Json::Null, Lang::En);
        let ids: Vec<_> = made.pack.get("files").arr().iter().filter_map(|f| f.get("id").str()).collect();
        assert!(["fra_first", "fra_second", "fra_third"].iter().all(|l| ids.contains(l)) && !made.said.iter().any(|s| s.contains("may stop")), "{:#?}", made.said);
    }

    /// Argentina's second tournament has the days of 20 clubs: with 30, one tournament is the season.
    #[test]
    fn a_stage_without_the_days() {
        let (nations, mut divisions) = of_the_library();
        divisions.iter_mut().find(|d| d.0 == "Argentine Premier Division").unwrap().3 = 30;
        let mut db = database("again", &nations, &divisions);
        let made = fit(&mut db, &Json::Null, Lang::En);
        let league = made.pack.get("files").arr().iter().find(|f| f.get("id").str() == Some("arg_prm")).unwrap_or_else(|| panic!("{:#?}", made.said));
        assert_eq!((league.at("calendar.rounds").arr().len(), league.has("stages"), league.get("stages").arr().len()), (29, true, 0), "{:#?}", made.said);
    }

    /// The game's code of the FA Cup writes past its table with more clubs than 92 in the four leagues, and stops with fewer.
    #[test]
    fn the_fa_cup_of_other_sizes() {
        let (nations, mut divisions) = of_the_library();
        divisions.iter_mut().find(|d| d.0 == "English Third Division").unwrap().3 = 22;
        let mut db = database("fa_cup", &nations, &divisions);
        let made = fit(&mut db, &Json::Null, Lang::En);
        let cup = made.pack.get("files").arr().iter().find(|f| f.get("id").str() == Some("eng_fa_cup")).unwrap();
        assert_eq!((cup.get("engine").str(), cup.at("entrants.0.from").arr().len()), (Some("data"), 5));
    }

    /// A division of three clubs is of no ladder, and its file says how many it has.
    #[test]
    fn a_division_of_three_clubs() {
        let (nations, mut divisions) = of_the_library();
        divisions.iter_mut().find(|d| d.0 == "Scottish Third Division").unwrap().3 = 3;
        let mut db = database("three", &nations, &divisions);
        let made = fit(&mut db, &Json::Null, Lang::En);
        let file = |id: &str| made.pack.get("files").arr().iter().find(|f| f.get("id").str() == Some(id)).unwrap_or(&Json::Null);
        assert_eq!((file("sco_third").at("table.clubs").int(), file("sco_prm").at("turnover.ladder").arr().contains(&"sco_third".into())), (Some(3), false));
        assert!(errors(made.pack.get("files").arr(), &db, Lang::En).is_empty(), "{:#?}", made.said);
    }

    /// Two divisions of one name, the clubs of the second under a name that is the first's: only the first is cited.
    #[test]
    fn a_name_of_two_divisions() {
        let (nations, mut divisions) = of_the_library();
        let twin = divisions.iter().position(|d| d.0 == "Italian Serie C1/B").unwrap();
        divisions.push(divisions[twin].clone());
        let mut db = database("twins", &nations, &divisions);
        let made = fit(&mut db, &Json::Null, Lang::En);
        assert!(made.pack.is_null() && made.said.iter().any(|s| s.contains("left out: \"Italian Serie C1/B\"")), "{:#?}", made.said);
    }

    /// Databases nobody made: names twice, empty, of fifty letters or of another alphabet, divisions of any size or none.
    /// Whatever comes in, the validator takes the pack, and nothing panics.
    #[test]
    fn any_database() {
        let (nations, whole) = of_the_library();
        let seeds = std::env::var("FIT_SEEDS").ok().and_then(|s| { let (a, b) = s.split_once('-')?; Some(a.parse().ok()?..b.parse().ok()?) }).unwrap_or(0..4u64);
        let mut wrong: Vec<String> = Vec::new();
        for seed in seeds {
            let mut state = seed.wrapping_mul(0x9e3779b97f4a7c15) + 1;
            let mut draw = |n: usize| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                (state % n as u64) as usize
            };
            let mut divisions = whole.clone();
            let often = 2 + draw(12);
            for k in 0..divisions.len() {
                if draw(often) == 0 {
                    match draw(4) {
                        0 => divisions[k].0 = divisions[draw(whole.len())].0.clone(),
                        1 => divisions[k].0 = ["", "Лига", "X", ".", "Wwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwww"][draw(5)].to_string(),
                        _ => divisions[k].0 = format!("League \"{}\" of {}", draw(9), divisions[k].1),
                    }
                }
                if draw(often) == 0 {
                    divisions[k].3 = [0, 0, 1, 2, 3, 4, 5, 9, 15, 21, 24, 33, 48, 64, 100, 200][draw(16)];
                }
                if draw(often) == 0 {
                    divisions[k].2 = draw(22) as i32 - 1;
                }
            }
            for _ in 0..draw(20) {
                let mut more = divisions[draw(whole.len())].clone();
                more.3 = draw(40) as i64;
                divisions.push(more);
            }
            let lost = draw(27) as i32;
            divisions.retain(|d| d.1 != lost);
            let mut db = database("any", &nations, &divisions);
            let made = fit(&mut db, &Json::Null, Lang::Pt);
            wrong.extend(errors(made.pack.get("files").arr(), &db, Lang::En).iter().map(|e| format!("{seed}: {} {}: {}", e.file, e.path, e.message)));
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// Other names and other numbers: what is written, and that the validator takes all of it.
    #[test]
    fn a_database_of_today() {
        let (nations, mut divisions) = of_the_library();
        let mut change = |was: &str, name: &str, clubs: i64| {
            let d = divisions.iter_mut().find(|d| d.0 == was).unwrap();
            (d.0, d.3) = (name.to_string(), clubs);
            d.1
        };
        change("English Premier Division", "Isle Super League", 20);
        change("English Conference", "Isle Fifth League", 24);
        change("English FA Cup", "Isle Cup", 0);
        // a third parallel division, and none below them; its league is a copy, which goes when a player's file has the one it is of
        assert_eq!((copied("ita_ser_c1b_3"), copied("ita_ser_c1b"), copied("jap_j3_100")), (Some("ita_ser_c1b"), None, None));
        let ita = change("Italian Serie C1/A", "Boot Third League North", 20);
        change("Italian Serie C1/B", "Boot Third League Middle", 20);
        for lost in ["Italian Serie C2/A", "Italian Serie C2/B", "Italian Serie C2/C"] {
            change(lost, lost, 0);
        }
        // two sections in the place of six
        change("Swedish Second Division North", "Fjell Third League North", 16);
        change("Swedish Second Division East Svealand", "Fjell Third League South", 16);
        for lost in ["West Svealand", "East Gotaland", "West Gotaland", "South Gotaland"] {
            change(&format!("Swedish Second Division {lost}"), lost, 0);
        }
        // its sections in one
        change("German Regional Division South", "Rhein Third League", 20);
        for lost in ["German Regional Division North", "German Regional Division East", "German Regional Division West/Southwest"] {
            change(lost, lost, 0);
        }
        // the cups between nations by their words, on their own continent: the invented database is all of one
        for (was, name) in [("UEFA Cup", "UEFA Europa League"), ("European Super Cup", "UEFA Super Cup"), ("Asian Champions Cup", "Asian Champions League")] {
            change(was, name, 0);
        }
        divisions.push(("Boot Third League South".to_string(), ita, 18, 20));
        let mut db = database("today", &nations, &divisions);
        let known = Json::parse(r#"{"names": {"competitions": {"English FA Cup": ["No Such Cup", "Isle Cup"], "Nobody's": "Nothing"}}}"#).unwrap();
        let made = fit(&mut db, &known, Lang::En);
        let file = |id: &str| made.pack.get("files").arr().iter().find(|f| f.get("id").str() == Some(id)).unwrap_or(&Json::Null);
        let names = file("world").at("names.competitions");
        for (was, now) in [("English FA Cup", "Isle Cup"), ("English Premier Division", "Isle Super League"), ("English Conference", "Isle Fifth League"), ("Italian Serie C1/A", "Boot Third League Middle"),
            ("Swedish Second Division North", "Fjell Third League North"), ("UEFA Cup", "UEFA Europa League"), ("European Super Cup", "UEFA Super Cup")] {
            assert_eq!(names.get(was).str(), Some(now), "{was}: {:#?}", made.proposed);
        }
        assert!(!names.has("Nobody's") && !names.has("Asian Champions Cup"));
        assert!(!made.pack.get("files").arr().iter().any(|f| f.get("id").str() == Some("eng_fa_cup")), "its code takes the 92 clubs");
        assert_eq!((file("eng_conf").at("table.clubs").int(), file("eng_conf").at("calendar.rounds").arr().len(), file("eng_conf").has("stages")), (Some(24), 46, false));
        let third = file("ita_ser_c1b_3");
        assert_eq!((third.at("identity.db").str(), third.at("table.clubs").int(), third.at("rules.promotion.direct").int()), (Some("Boot Third League South"), Some(20), Some(1)));
        assert_eq!((file("ita_ser_b").at("rules.promotion.relegated").int(), file("ita_ser_a").at("turnover.ladder.2").arr().len(), file("ita_ser_a").at("turnover.ladder").arr().len()), (Some(3), 3, 4));
        assert!(file("ita_ser_c2a").at("rules.league_above.db").str().is_some() && made.pack.get("inactive").arr().contains(&"ita_c_cup".into()));
        let swe = file("swe_second");
        assert_eq!((swe.at("table.clubs").int(), swe.get("stages").arr().len(), swe.at("table.section.db").str()), (Some(16), 1, Some("Fjell Third League North")));
        assert_eq!((file("ger_regional").at("table.clubs").int(), file("ger_regional").get("stages").arr().len(), file("ger_regional").at("table.section")), (Some(20), 0, &Json::Null));
        let given = made.pack.get("files").arr();
        let errors = errors(given, &db, Lang::En);
        assert!(errors.is_empty(), "{errors:#?}");
        assert_eq!(given.iter().filter(|f| ["fra", "spa", "bra", "tur", "por"].iter().any(|n| f.get("id").str().is_some_and(|i| i.starts_with(n)))).count(), 0, "the others stay");
        // what the player's own file plays is not turned off for the clubs the game's code would want
        let mut db = database("today_played", &nations, &divisions);
        let made = fit(&mut db, &Json::parse(r#"{"files": [{"kind": "competition", "id": "ita_c_cup", "engine": "data"}]}"#).unwrap(), Lang::En);
        assert!(!made.pack.get("inactive").arr().contains(&"ita_c_cup".into()) && !made.said.iter().any(|s| s.contains("ita_c_cup is turned off")));
    }

    /// What the player says the database does not have stays without a row, and the rest is found as before.
    #[test]
    fn the_ones_the_player_says_are_not_there() {
        let (nations, mut divisions) = of_the_library();
        for (was, name) in [("English FA Cup", "Isle Cup"), ("English Premier Division", "Isle Super League"), ("English Conference", "Isle Fifth League"), ("French Cup", "Coupe Hexagone")] {
            divisions.iter_mut().find(|d| d.0 == was).unwrap().0 = name.to_string();
        }
        let mut db = database("none", &nations, &divisions);
        let said = Json::parse(r#"{"competitions": {"English FA Cup": null, "English Conference": null, "French First Division": null}}"#).unwrap();
        let made = fit(&mut db, &said, Lang::En);
        assert_eq!(made.proposed, [("English Premier Division".to_string(), "Isle Super League".to_string()), ("French Cup".to_string(), "Coupe Hexagone".to_string())]);
        let names = made.pack.at("files.0.names.competitions");
        assert!(names.find("English FA Cup").is_some_and(Json::is_null) && !names.has("French First Division"), "the database has this one by its own name");
        assert!(db.comp(["English FA Cup"]).is_none() && db.comp(["English Conference"]).is_none() && db.comp(["French First Division"]).is_some());
    }
}
