//! New files: a competition with the rules of another, and a playable nation with its divisions and a cup.

use super::project::{clubs, Project};
use super::tree::tier;
use super::years::in_year;
use crate::hub::calendar::{cup, days_of, generate, to_json, Request, WEEKDAYS};
use crate::hub::database::{Club, Comp, Database};
use crate::hub::entrants::{given_out, not_understood};
use crate::hub::json::{object, Json};
use crate::hub::lang::{pick, Lang};
use crate::hub::library::LIBRARY;
use crate::hub::pack::{id_from as slug, in_one_draw};
use crate::hub::rules::of_nations;
use crate::hub::schema::{self, Kind};
use crate::hub::season::overlay;
use crate::hub::sides::from_the_groups;
use crate::hub::validate::{has_source, DECIDES};
use std::collections::BTreeMap;

/// A value without what belongs to the original program: its addresses, notes, generators' members and a date that is none.
fn without_original(file_kind: &str, kind: Kind, v: &Json) -> Json {
    let inside = |key: &str, x: &Json| match schema::step(file_kind, kind, Some(v), key) {
        Some(p) if matches!(p.kind, Kind::Fixed) => None,
        Some(p) => Some(without_original(file_kind, p.kind, x)),
        None => Some(x.clone()),
    };
    match v {
        Json::Obj(m) => Json::Obj(m.iter().filter_map(|(k, x)| Some((k.clone(), inside(k, x)?))).collect()),
        Json::Arr(a) => Json::Arr(a.iter().enumerate().filter_map(|(i, x)| inside(&i.to_string(), x)).collect()),
        // the original has a "31/04", which the game reads as the 1st of May
        Json::Str(s) if matches!(kind, Kind::Date | Kind::RoundDate) && schema::date(s).is_none() => match s.strip_prefix("31/").and_then(|m| m.parse::<u8>().ok()) {
            Some(m) => format!("01/{:02}", m + 1).into(),
            None => v.clone(),
        },
        _ => v.clone(),
    }
}

/// The rules of a file, to start another from: without its identity, its years and its ready-made options.
fn rules_of(file: &Json) -> Json {
    let kind = file.get("kind").str().unwrap_or("competition");
    let mut out = without_original(kind, Kind::Group(schema::root(kind)), file);
    for k in ["about", "variants", "presets", "source", "label", "new_competition", "competitions", "competition_count", "playable", "like", "clubs", "optional", "needs"] {
        out.remove(k);
    }
    // an entrant only the original's code knows has nothing left
    if let Some(entrants) = out.find("entrants").is_some().then(|| out.at_mut("entrants")).flatten().and_then(Json::arr_mut) {
        entrants.retain(has_source);
    }
    out
}

/// The rules of a nation as another's own: without what is of that one alone, and its ruling bodies without the number
/// the original has for them and without the points a red card of the Scottish cup puts on the league's count, which no
/// other body may.
pub fn rules_for_another(nation: &Json) -> Json {
    let mut out = rules_of(nation);
    for k in ["identity", "roles", "menu", "awards", "b_teams", "lower_divisions_name", "squad.subs_source", "squad.not_foreign", "squad.clubs_sign_only", "calendar_roles.partner_calendar", "calendar_roles.all_stars_break"] {
        out.remove(k);
    }
    if out.has("discipline") {
        for body in out.at_mut("discipline").and_then(Json::arr_mut).into_iter().flatten() {
            ["rule_set", "rules", "params.red.league_points"].iter().for_each(|k| { body.remove(k); });
        }
    }
    out
}

fn header(kind: &str, id: &str, rest: Json) -> Json {
    let mut out = object([("format", "cm0102-central".into()), ("version", 2i64.into()), ("kind", kind.into()), ("id", id.into()), ("source", "editor".into())]);
    for (k, v) in rest.members() {
        if !out.has(k) {
            out.set(k, v.clone());
        }
    }
    out
}

/// What is wrong with the name of something new: nothing to read in it, or a letter the game does not have.
fn wrong_name(name: &str, lang: Lang) -> Option<String> {
    if let Some(c) = name.chars().find(|c| *c as u32 > 0xff) {
        return Some(match lang {
            Lang::En => format!("the game has no letter \"{c}\": write {name} without it"),
            Lang::Pt => format!("o jogo não tem a letra \"{c}\": escreva {name} sem ela"),
        });
    }
    (!name.chars().any(char::is_alphanumeric)).then(|| pick(lang, "the competition needs a name", "a competição precisa de um nome").to_string())
}

/// An id no file has.
fn free_id(p: &Project, id: &str) -> String {
    std::iter::once(id.to_string()).chain((2..).map(|n| format!("{id}_{n}"))).find(|i| p.file(i).is_none()).unwrap_or_default()
}

// ------------------------------------------------------------------------------------------------ a competition

pub struct NewCompetition {
    /// The file whose rules are copied.
    pub from: String,
    /// The nation's id; `None` for an international one.
    pub nation: Option<String>,
    pub confederation: Option<String>,
    /// The competition of the database; `None` for one it does not have.
    pub comp: Option<i32>,
    /// The names of one the database does not have.
    pub name: String,
    pub short: String,
    pub abbreviation: String,
    pub reputation: i64,
}

/// The file of a new competition, first, and the one of its nation when that has the list of its competitions (a nation
/// made in the hub). `year` is the season whose rules are copied.
pub fn competition(p: &Project, n: &NewCompetition, year: i32, lang: Lang) -> Result<Vec<(String, Json)>, String> {
    let source = p.file(&n.from).ok_or_else(|| pick(lang, "choose the competition whose rules are copied", "escolha a competição de onde vêm as regras").to_string())?;
    // in the shape the hub plays, where the original's code has another: sections that only the code draws are one draw
    let one = in_one_draw(source).filter(|one| one.at("stages.0.rounds").arr().len() > 1);
    let of_the_hub = one.or_else(|| source.has("by_data").then(|| object([("engine", "data".into())])));
    let source = &of_the_hub.map_or_else(|| source.clone(), |shape| overlay(source, &shape));
    let teams = of_nations(source);
    if teams && n.nation.is_some() {
        return Err(pick(lang, "a competition of national teams is between nations: choose the confederation", "uma competição de seleções é entre países: escolha a confederação").to_string());
    }
    let known = n.comp.and_then(|id| p.db.as_ref()?.comps.iter().find(|c| c.id == id)).map(|c| c.name.clone());
    let name = known.clone().unwrap_or_else(|| n.name.trim().to_string());
    let wrong = [&name, &n.short, &n.abbreviation].into_iter().enumerate().filter(|x| known.is_none() && (x.0 == 0 || !x.1.is_empty())).find_map(|x| wrong_name(x.1, lang));
    if let Some(wrong) = wrong {
        return Err(wrong);
    }
    let place = n.nation.clone().or(n.confederation.clone()).ok_or_else(|| pick(lang, "choose the nation or the confederation", "escolha o país ou a confederação").to_string())?;
    if n.nation.is_none() && source.at("class.type").str() == Some("league") {
        let one_group = p.name("ire_super_cup");
        return Err(match lang {
            Lang::En => format!("a league is of one nation: between nations choose the rules of a cup with groups ({one_group} has one group alone, of all against all)"),
            Lang::Pt => format!("uma liga é de um país só: entre países, escolha as regras de uma copa com grupos ({one_group} tem um grupo só, de todos contra todos)"),
        });
    }
    let mut f = rules_of(&in_year(source, year));
    let mut slugged = slug(&name);
    if let Some(short) = slugged.strip_prefix(&format!("{place}_")) {
        slugged = short.to_string();
    }
    let id = free_id(p, &format!("{place}_{slugged}"));
    let same_place = source.at("identity.nation").str() == n.nation.as_deref() && source.at("identity.confederation").str() == n.confederation.as_deref();
    let where_key = if n.nation.is_some() { "nation" } else { "confederation" };
    f.set("identity", object([("db", known.map_or(Json::Null, Json::from)), (where_key, place.as_str().into()), ("roles", Json::Arr(Vec::new()))]));
    // the hub plays a new one, and as one of the types it knows: a cup of clubs of a continent is a cup too
    let mut by_code = false; // the code of the original finds the clubs of a continent's cup
    if matches!(f.at("class.type").str(), Some("continental" | "friendly_cup")) || given_out(source, source.get("entrants").arr()) {
        by_code = true;
        let groups = f.get("stages").arr().iter().any(|s| matches!(s.get("type").str(), Some("groups" | "league")));
        f.set("class.type", if groups { "group_cup" } else { "cup" });
        // its stages and rounds take their clubs by the numbers they had, and from the cups beside it
        for stage in f.at_mut("stages").and_then(Json::arr_mut).into_iter().flatten() {
            stage.remove("sides");
            stage.at_mut("rounds").and_then(Json::arr_mut).into_iter().flatten().for_each(|round| { round.remove("sides"); });
        }
    }
    if n.nation.is_some() {
        // the mark and the coefficient are of the cups between nations
        ["mark", "coefficient"].iter().for_each(|k| { f.remove(k); });
        f.at_mut("stages").and_then(Json::arr_mut).into_iter().flatten().for_each(|stage| { stage.remove("coefficient"); });
    }
    if !same_place && f.has("ranking") {
        f.set("ranking", object([("clubs", Json::Arr(Vec::new()))])); // the list is of the other place's clubs: here it begins empty
    }
    // what ties the other one to its neighbours
    for k in ["rules.league_above", "rules.league_below"] {
        if f.at("rules").has(&k[6..]) {
            f.set(k, Json::Null);
        }
    }
    f.remove("turnover");
    // alone, nobody goes up or down, by the table or by a play-off, and the first is the champion
    let league = f.at("class.type").str() == Some("league");
    if league {
        f.set("rules.promotion", object(["direct", "playoff_up", "playoff_down", "relegated"].map(|k| (k, 0i64.into()))));
        // of a division in parts, each with a row of its own in the database, one table: the clubs of those rows are not of this one
        if !f.at("table.section").is_null() {
            f.remove("stages");
            f.set("constructor.stages", 0i64);
            ["section", "label", "clubs_per"].iter().for_each(|k| { f.remove(&format!("table.{k}")); });
        }
        if f.get("stages").arr().iter().all(|s| matches!(s.get("decides").str(), Some("promotion" | "relegation"))) {
            f.remove("stages");
            f.set("constructor.stages", 0i64);
        }
        if !f.at("stages").arr().iter().any(|s| s.get("decides").str() == Some("title")) {
            let marks = f.at("rules.bits").int().unwrap_or(0) | 1;
            f.set("rules.bits", marks);
        }
    }
    // what it says of itself
    f = other_comps(&f, &BTreeMap::from([(n.from.clone(), Some(id.clone()))])).unwrap_or(f);
    // an entrant that only the original's own code picks is left with nothing, or with a number
    if let Some(entrants) = f.at_mut("entrants").and_then(Json::arr_mut) {
        entrants.retain(|e| e.members().iter().any(|m| m.1.int().is_none()));
    }
    // its cards add up with nobody else's; the ones of national teams all add up together
    if teams { _ = f.remove("constructor.discipline") } else { _ = f.set("constructor.discipline", "own") }
    if !same_place && !teams {
        f.set("rules.club_type", if n.nation.is_some() { 1i64 } else { 2 }); // clubs of one nation, or of several: neutral referees
    }
    // the clubs it names may be of another database
    let strangers = |e: &Json| e.get("clubs").arr().iter().any(|c| p.club(c).is_none_or(|c| c.nation < 0));
    // and what only the original's code of the other one does to find its clubs, the hub passes over
    let of_the_code = matches!(f.at("class.type").str(), Some("cup" | "super_cup" | "group_cup")) && f.get("entrants").arr().iter().any(|e| !not_understood(e).is_empty());
    if !same_place || by_code || league || of_the_code || f.get("entrants").arr().is_empty() || p.db.is_some() && f.get("entrants").arr().iter().any(strangers) {
        for k in ["entrants_rules", "deal"] {
            f.remove(k);
        }
        // the clubs that begin in the groups are not the winners of a round before
        if by_code && f.at("stages.0.type").str() == Some("knockout") && f.at("stages.1.type").str() == Some("groups") {
            f.at_mut("stages").and_then(Json::arr_mut).map(|s| s.remove(0));
        }
        if by_code {
            one_after_the_other(&mut f);
        }
        let clubs = proposed(p, n, &f, lang)?;
        f.set("entrants", clubs);
        // each group gets one of the best, one of the next ones and so on
        if let (Some("group_cup"), Some(groups @ 2..)) = (f.at("class.type").str(), f.at("stages.0.count").int()) {
            f.set("deal", vec![object([("sort", "reputation".into())]), object([("shuffle_each", groups.into())]), object([("pots", groups.into())])]);
        }
    }
    // who plays each stage is in the file, or comes from the groups before it
    let said = |k: usize| ["sides", "rounds_from_main", "tie_matches", "pots", "display_only", "made"].iter().any(|m| !f.at(&format!("stages.{k}.{m}")).is_null());
    let known = match f.at("class.type").str() {
        Some("cup" | "group_cup") => (1..f.get("stages").arr().len()).all(|k| said(k) || from_the_groups(&f, k).is_some()),
        Some("league" | "super_cup") => true,
        _ => false,
    };
    if !known {
        return Err(pick(lang, "only the original's own code knows how this one is played: choose the rules of another one", "só o código do original sabe como esta é jogada: escolha as regras de outra").to_string());
    }
    // a tie the original's code settles by itself: penalties do it here
    for stage in f.at_mut("stages").and_then(Json::arr_mut).into_iter().flatten() {
        for round in stage.at_mut("rounds").and_then(Json::arr_mut).into_iter().flatten() {
            let Some(legs) = round.at("pairing.1").int() else { continue };
            let last = format!("bits.{}", legs.max(1) + round.at("pairing.0").int().unwrap_or(0));
            if let Some(rules) = round.at(&last).int().filter(|rules| rules & DECIDES == 0) {
                round.set(&last, rules | 1);
            }
        }
    }
    // what only the original's code of the other one does with its clubs
    for k in ["entrants", "exemptions", "regroup", "sections"] {
        f.remove(&format!("class.modes.{k}"));
    }
    // the code of the original's Australian league makes other dates than its list has: the copy has nobody to make them
    if league {
        let nation = n.nation.as_ref().and_then(|x| p.file(&format!("nation:{x}"))).map(|x| in_year(x, year)).unwrap_or(Json::Null);
        let request = Request::read(&[&f], &nation, year, lang).ok();
        if let Some(request) = request.filter(|r| (1..r.rounds).contains(&f.at("calendar.rounds").arr().len())) {
            f.set("calendar", object([("rounds", to_json(&generate(&request)?))]));
        }
    }
    if n.comp.is_none() {
        let mut new = object([("name", name.as_str().into())]);
        for (k, v) in [("short_name", &n.short), ("abbreviation", &n.abbreviation)] {
            if !v.trim().is_empty() {
                new.set(k, v.trim());
            }
        }
        new.set("reputation", n.reputation);
        f.set("new_competition", new);
    }
    let mut out = vec![(id.clone(), header("competition", &id, f))];
    if let Some((key, nation)) = n.nation.as_ref().map(|x| format!("nation:{x}")).and_then(|k| Some((k.clone(), p.file(&k)?))) {
        if !LIBRARY.iter().any(|l| l.0 == key) && !nation.get("competitions").arr().is_empty() {
            let mut nation = nation.clone();
            nation.at_mut("competitions").and_then(Json::arr_mut).map(|l| l.push(object([("id", id.into())])));
            out.push((key, nation));
        }
    }
    Ok(out)
}

/// The stages of a cup that only the original's code played, as the hub plays them: its own table is the first group (-1) and
/// each stage has as many numbers as groups; who goes on from the groups comes by itself (`sides::from_the_groups`), and
/// the rules of the groups that the code had are written for the person to see. A knockout played by zones is one bracket.
fn one_after_the_other(f: &mut Json) {
    let cup = f.at("class.type").str() == Some("cup");
    let Some(stages) = f.at_mut("stages").and_then(Json::arr_mut) else { return };
    if cup && stages.len() > 1 {
        let zones = stages[0].at("stage.1").int().unwrap_or(-1) + 2;
        let clubs = stages[0].at("rounds.0.teams.0").int().unwrap_or(0) * zones;
        let mut rounds: Vec<Json> = stages.iter().flat_map(|s| s.get("rounds").arr()).cloned().collect();
        for (k, round) in rounds.iter_mut().enumerate() {
            let teams = clubs >> k.min(30);
            round.set("teams", vec![teams.into(), (teams / 2).into(), if k == 0 { teams.into() } else { 0i64.into() }, 0i64.into()]);
        }
        stages.truncate(1);
        stages[0].set("rounds", rounds);
    }
    let mut next = -1;
    for stage in stages {
        let groups = if stage.get("type").str() == Some("groups") { stage.get("count").int().unwrap_or(1).max(1) } else { 0 };
        stage.set("stage", if groups > 1 { vec![next.into(), (next + groups - 1).into()].into() } else { Json::from(next) });
        if groups > 1 && stage.get("label_base").is_null() {
            stage.set("label_base", 1001i64); // Group A
        }
        next += groups.max(1);
    }
    if !cup {
        cm0102_central::sides::rules_of_the_groups(f);
    }
}

/// Who enters a competition copied to another place, or that took its clubs from the original's code. Of a nation: the best
/// of its clubs, in a super cup the champion and the winner of the cup; between nations, last season's first four of the
/// top leagues of the confederation and, when they are few, the best clubs of its other nations. None for a league, which the game fills with the best clubs in no other.
fn proposed(p: &Project, n: &NewCompetition, f: &Json, lang: Lang) -> Result<Json, String> {
    let none = Json::Arr(Vec::new());
    if f.at("class.type").str() == Some("league") {
        return Ok(none);
    }
    let first = f.at("stages.0");
    let wanted = match first.get("type").str() {
        Some("groups") => first.get("count").int().unwrap_or(1) * first.get("size").int().unwrap_or(0) + first.get("size").arr().iter().filter_map(Json::int).sum::<i64>(),
        _ => first.get("rounds").arr().iter().filter_map(|r| r.at("teams.2").int()).sum(),
    };
    let short = |have: i64| match lang {
        Lang::En => format!("it takes {wanted} clubs, and there are {have} to enter: choose the rules of a smaller competition"),
        Lang::Pt => format!("ela pede {wanted} clubes, e há {have} para entrar: escolha as regras de uma competição menor"),
    };
    let groups = first.get("type").str() == Some("groups");
    if let Some(nation) = &n.nation {
        let file = p.file(&format!("nation:{nation}"));
        let role = |k: &str| file.and_then(|x| x.at(&format!("roles.{k}")).str()).filter(|c| p.file(c).is_some()).map(Json::from);
        if let (Some("super_cup"), Some(league), Some(cup)) = (f.at("class.type").str(), role("top_league"), role("main_cup")) {
            let of = |from: &Json, what: &str| object([("from", from.clone()), (what, true.into())]);
            return Ok(vec![of(&league, "winner"), of(&cup, "winner"), object([("if_same_club", of(&league, "runner_up"))])].into());
        }
        let have = p.db.as_ref().zip(p.nation_id(&format!("nation:{nation}"))).map_or(i64::MAX, |(db, id)| clubs_of(db, id).len() as i64);
        if groups && have < wanted {
            return Err(short(have));
        }
        let mut best = object([("from", object([("nation", nation.as_str().into())])), ("order", "reputation".into())]);
        if wanted > 0 {
            best.set("count", wanted);
        }
        return Ok(vec![best].into());
    }
    let place = n.confederation.as_deref().unwrap_or("");
    // the two lists are in the same order, with the world before the continents
    let continent = schema::words::CONFEDERATIONS.iter().skip(1).zip(schema::words::CONTINENTS).find(|(c, _)| c.0 == place).map(|(_, c)| c.0);
    let of_place = |x: &Json| place == "fifa" || continent.is_some() && x.at("identity.continent").str() == continent;
    let tops: Vec<(&str, i64)> = p.files().filter(|(k, x)| k.starts_with("nation:") && of_place(x)).filter_map(|(_, x)| {
        let top = x.at("roles.top_league").str()?;
        Some((top, p.file(top)?.at("table.clubs").int().unwrap_or(10)))
    }).collect();
    let mut left = if wanted > 0 { wanted } else { 2 * tops.len() as i64 };
    let mut out = Vec::new();
    for place in 1..=4 {
        let from: Vec<Json> = tops.iter().filter(|t| t.1 >= place).map(|t| t.0.into()).collect();
        if left <= 0 || from.is_empty() {
            break;
        }
        left -= from.len() as i64;
        out.push(object([("from", from.into()), ("last_season", true.into()), ("positions", vec![Json::from(place)].into()), ("order", "reputation".into())]));
    }
    if let (Some(db), true) = (&p.db, left > 0) {
        let playable: Vec<i32> = p.files().filter(|(k, _)| k.starts_with("nation:")).filter_map(|(k, _)| p.nation_id(k)).collect();
        let there = |x: i32| place == "fifa" || db.continents.iter().any(|c| c.0 == db.continent_of(x) && Some(slug(&c.1).as_str()) == continent);
        let mut others: Vec<&Club> = clubs(db).filter(|c| c.nation >= 0 && !playable.contains(&c.nation) && there(c.nation)).collect();
        others.sort_by_key(|c| (-c.reputation, c.id));
        others.truncate(left as usize);
        left -= others.len() as i64;
        let named: Vec<Json> = others.iter().map(|c| object([("id", (c.id as i64).into()), ("name", c.name.as_str().into())])).collect();
        if !named.is_empty() {
            out.push(object([("clubs", named.into())]));
        }
    }
    if groups && left > 0 {
        return Err(short(wanted - left));
    }
    if let (Some(last), true) = (out.last_mut(), left < 0) {
        let many = last.get("from").arr().len() as i64 + left;
        last.set("count", many);
    }
    Ok(out.into())
}

// ------------------------------------------------------------------------------------------------ a nation

/// A division, or the cup, of a new nation.
#[derive(Clone, Default)]
pub struct Division {
    /// The competition of the database; `None` for one it does not have.
    pub comp: Option<i32>,
    pub name: String,
    pub clubs: Vec<i32>,
}

pub struct NewNation {
    /// The row of the database.
    pub nation: i32,
    /// The file whose rules are copied: "nation:por".
    pub rules: String,
    pub divisions: Vec<Division>,
    /// Clubs that go up and down between two divisions.
    pub exchanged: i64,
    pub cup: Option<Division>,
}

/// The clubs of a nation, the most reputed first.
pub fn clubs_of(db: &Database, nation: i32) -> Vec<&Club> {
    let mut out: Vec<&Club> = clubs(db).filter(|c| c.nation == nation).collect();
    out.sort_by_key(|c| (-c.reputation, c.id));
    out
}

/// The sizes of a league the database may have as a division; beyond them it is a list of all the other clubs.
const DIVISION: std::ops::RangeInclusive<usize> = 6..=24;
const ORDER: [(&str, &str); 6] = [("first", "First"), ("second", "Second"), ("third", "Third"), ("fourth", "Fourth"), ("fifth", "Fifth"), ("sixth", "Sixth")];
pub const MAX_DIVISIONS: usize = ORDER.len();

impl NewNation {
    /// A first proposal, to be taken as it is: the divisions the database has clubs in, or one or two made by reputation;
    /// the rules of the first nation whose season has room for them, those of the same continent before the others.
    pub fn propose(p: &Project, nation: i32, year: i32) -> NewNation {
        let mut out = NewNation { nation, rules: String::new(), divisions: Vec::new(), exchanged: 2, cup: Some(Division::default()) };
        let Some(db) = &p.db else { return out };
        let continent = |id: Option<i32>| db.nations.iter().find(|n| Some(n.id) == id).map(|n| n.continent);
        let mut comps: Vec<_> = db.comps.iter().filter(|c| c.nation == nation).collect();
        let all = clubs_of(db, nation);
        // a database may leave the reputation of its divisions at 0: the one of their clubs says the order
        comps.sort_by_key(|c| {
            let clubs: Vec<i32> = all.iter().filter(|k| k.division == c.id).map(|k| k.reputation).collect();
            (-c.reputation, -clubs.iter().sum::<i32>() / clubs.len().max(1) as i32)
        });
        let leagues: Vec<_> = comps.iter().filter(|c| DIVISION.contains(&all.iter().filter(|k| k.division == c.id).count())).collect();
        for level in leagues.chunk_by(|a, b| a.reputation == b.reputation && a.reputation > 0).take(MAX_DIVISIONS) {
            let clubs = all.iter().filter(|k| level.iter().any(|c| c.id == k.division)).map(|k| k.id);
            let (name, size) = match level {
                [one] => (one.name.as_str(), all.len()),
                // a level in sections is one division here, with the most reputed clubs of all of them and what their names
                // have in common ("Second Division North", "Second Division South")
                _ => (alike(level.iter().map(|c| c.name.as_str())), out.divisions.last().map_or(16, |d: &Division| d.clubs.len())),
            };
            let comp = comps.iter().find(|c| c.name == name).map(|c| c.id);
            let name = if name.is_empty() { format!("{} {} Division", nation_name(db, nation), ORDER[out.divisions.len()].1) } else { name.to_string() };
            out.divisions.push(Division { comp, name, clubs: clubs.take(size).collect() });
        }
        if out.divisions.is_empty() {
            let count = if all.len() < 16 { 1 } else { 2 };
            out.resize(p, count);
            out.by_reputation(p, (all.len() / count).min(12));
        }
        // the cup of every club: not one of a few, nor the continent's qualifiers a nation may have ("PreLibertadores Cup"),
        // whose name does not begin as the others of the nation
        let main_cup = |c: &&&Comp| {
            let name = c.name.to_lowercase();
            name.contains("cup") && !["super", "league", "charity"].iter().any(|w| name.contains(w)) && !name.contains(|x: char| x.is_ascii_digit())
                && comps.iter().filter(|o| o.id != c.id).map(|o| o.name.clone()).chain([nation_name(db, nation)]).any(|o| alike([o.as_str(), c.name.as_str()].into_iter()).len() > 3)
        };
        if let Some(c) = comps.iter().find(main_cup) {
            out.cup = Some(Division { comp: Some(c.id), name: c.name.clone(), clubs: Vec::new() });
        } else if let Some(cup) = &mut out.cup {
            cup.name = format!("{} Cup", nation_name(db, nation));
        }
        let mut nations: Vec<&String> = p.files().map(|x| x.0).filter(|k| k.starts_with("nation:")).collect();
        nations.sort_by_key(|k| continent(p.nation_id(k)) != continent(Some(nation)));
        for k in &nations {
            out.rules = k.to_string();
            if self::nation(p, &out, year, Lang::En).is_ok() {
                return out;
            }
        }
        out.rules = nations.first().map(|k| k.to_string()).unwrap_or_default();
        out
    }

    /// More or fewer divisions.
    pub fn resize(&mut self, p: &Project, count: usize) {
        let name = p.db.as_ref().map(|db| nation_name(db, self.nation)).unwrap_or_default();
        while self.divisions.len() < count.min(MAX_DIVISIONS) {
            self.divisions.push(Division { comp: None, name: format!("{name} {} Division", ORDER[self.divisions.len()].1), clubs: Vec::new() });
        }
        self.divisions.truncate(count.max(1));
    }

    /// The clubs of the nation in the divisions by reputation, so many in each.
    pub fn by_reputation(&mut self, p: &Project, each: usize) {
        let Some(db) = &p.db else { return };
        let clubs: Vec<i32> = clubs_of(db, self.nation).iter().map(|c| c.id).collect();
        for (i, d) in self.divisions.iter_mut().enumerate() {
            d.clubs = clubs.iter().skip(i * each).take(each).copied().collect();
        }
    }
}

/// What names have in common at their beginning, without what joined it to the rest: "League - North" and "League - South".
fn alike<'a>(mut names: impl Iterator<Item = &'a str>) -> &'a str {
    let first = names.next().unwrap_or("");
    names.fold(first, |a, b| &a[..a.char_indices().zip(b.chars()).find(|((_, x), y)| x != y).map_or(a.len().min(b.len()), |((i, _), _)| i)]).trim_end_matches(|c: char| !c.is_alphanumeric() && c != ')')
}

fn nation_name(db: &Database, id: i32) -> String {
    db.nations.iter().find(|n| n.id == id).map(|n| n.name.clone()).unwrap_or_default()
}

/// What says how a competition is played: a new one has its own.
const STRUCTURE: [&str; 10] = ["stages", "calendar", "turnover", "groups", "playoff", "end", "deal", "entrants_rules", "modes_params", "by_club_count"];

/// Changes the ids of the competitions of a nation inside a copied value; the ones without a counterpart go away.
pub(super) fn other_comps(v: &Json, map: &BTreeMap<String, Option<String>>) -> Option<Json> {
    Some(match v {
        // a place has the competition it is of before the ":" ("nor_prm:12")
        Json::Str(s) => match map.get(s.split(':').next().unwrap_or(s)) {
            Some(new) => format!("{}{}", new.as_deref()?, s.find(':').map_or("", |at| &s[at..])).into(),
            None => v.clone(),
        },
        Json::Arr(a) => {
            let kept: Vec<Json> = a.iter().filter_map(|x| other_comps(x, map)).collect();
            if kept.is_empty() && !a.is_empty() {
                return None;
            }
            kept.into()
        }
        Json::Obj(m) => {
            let kept: Vec<(String, Json)> = m.iter().filter_map(|(k, x)| {
                let k = match map.get(k) {
                    Some(new) => new.clone()?,
                    None => k.clone(),
                };
                Some((k, other_comps(x, map)?))
            }).collect();
            if kept.is_empty() && !m.is_empty() {
                return None;
            }
            Json::Obj(kept)
        }
        _ => v.clone(),
    })
}

/// The knockout rounds for so many teams: the ones beyond a power of two play a round before. Every round has the
/// prizes and the rules of the first of `like`.
fn cup_rounds(teams: i64, like: &Json) -> Vec<Json> {
    let mut full = 1;
    while full * 2 <= teams {
        full *= 2;
    }
    let mut sizes = Vec::new();
    if teams > full {
        sizes.push((2 * (teams - full), 2 * (teams - full), 0));
        sizes.push((full, full - (teams - full), 2 * (teams - full)));
    } else {
        sizes.push((full, full, 0));
    }
    while let Some(&(n, _, _)) = sizes.last().filter(|s| s.0 > 2) {
        sizes.push((n / 2, 0, 0));
    }
    let last = sizes.len();
    sizes.iter().enumerate().map(|(i, &(n, new, first))| {
        let mut r = like.clone();
        ["match_days", "regions"].iter().for_each(|k| { r.remove(k); });
        let name = match last - i {
            1 => 150,
            2 => 130,
            3 => 120,
            _ => 10 * (i as i64 + 1),
        };
        r.set("name", name as i64);
        r.set("teams", [n, n / 2, new, first].iter().map(|&x| Json::from(x)).collect::<Vec<_>>());
        r
    }).collect()
}

/// Whether the calendar of a league has a round for each it plays.
pub(super) fn has_its_rounds(f: &Json, nation: &Json, year: i32) -> bool {
    let rounds = f.at("calendar.rounds").arr().len() + f.at("calendar.after_christmas").arr().len();
    Request::read(&[f], nation, year, Lang::En).is_ok_and(|r| rounds >= r.rounds)
}

/// The rounds of a league without stages in the season of the one above it, where the ones it was copied with are too few or take less than half of
/// that season. As they were when there is no room for them.
pub(super) fn whole_season(f: &mut Json, above: &Json, nation: &Json, year: i32) {
    if !f.get("stages").arr().is_empty() {
        return;
    }
    // (one of the original game says no dates: its rounds do)
    let rounds = above.at("calendar.rounds").arr();
    let day = |said: &str, round: Option<&Json>, season: &str| [above.at(said).clone(), round.map_or(Json::Null, |r| r.get("date").clone()), nation.at(season).clone()].into_iter().find(|d| !d.is_null()).unwrap_or(Json::Null);
    let last = above.at("calendar.after_christmas").arr().last().or(rounds.last());
    let (start, end) = (day("dates.start", rounds.first(), "season.start"), day("dates.end", last, "season.end"));
    let mut long = f.clone();
    let close = above.at("dates.close").clone();
    long.set("dates", object([("start", start), ("end", end)]));
    if !close.is_null() {
        long.set("dates.close", close);
    }
    let Ok(asked) = Request::read(&[&long], nation, year, Lang::En) else { return };
    let days = days_of(f, year);
    let played = days.iter().max().zip(days.iter().min()).map_or(0, |(a, b)| *a - *b);
    if has_its_rounds(f, nation, year) && 2 * played >= asked.end - asked.start {
        return;
    }
    if let Ok(rounds) = generate(&asked) {
        long.set("calendar", object([("rounds", to_json(&rounds))]));
        *f = long;
    }
}

/// The one stage of the cup of a country made here, for so many teams: its rounds as `like`, on days away from the ones of the leagues.
pub(super) fn knockout(f: &mut Json, teams: i64, like: &Json, nation: &Json, leagues: &[&Json], year: i32, lang: Lang) -> Result<(), String> {
    f.set("table.clubs", teams);
    let rounds = cup_rounds(teams, like);
    let mut request = Request::read(&[&*f], nation, year, lang)?;
    // at least on other days
    request.taken = leagues.iter().flat_map(|league| days_of(league, year)).collect();
    let near = Request { rest: 0, ..request.clone() };
    let rounds = cup(&request, &rounds).or_else(|_| cup(&near, &rounds))?;
    f.set("stages", vec![object([("type", "knockout".into()), ("stage", (-1i64).into()), ("rounds", rounds)])]);
    Ok(())
}

/// The day of the week most of the rounds of a calendar are on.
fn usual_weekday(calendar: &Json) -> Option<&str> {
    let days: Vec<&str> = calendar.get("rounds").arr().iter().filter_map(|r| r.get("weekday").str()).collect();
    WEEKDAYS.iter().max_by_key(|w| days.iter().filter(|d| d == w).count()).copied().filter(|_| !days.is_empty())
}

/// The cup whose rules the one of a new nation takes: the main cup of the nation its rules come from, else of one of the
/// same continent, else of any.
pub fn cup_of<'a>(p: &'a Project, rules: &str) -> Option<&'a str> {
    let continent = |k: &str| p.file(k).map(|f| f.at("identity.continent"));
    let cups = p.files().filter_map(|(k, f)| Some((k, f.at("roles.main_cup").str().filter(|c| p.file(c).is_some())?)));
    cups.min_by_key(|(k, _)| (*k != rules, continent(k) != continent(rules))).map(|x| x.1)
}

/// The files of a new playable nation: its own, its divisions from the top and the cup. `year` is the season the
/// calendars are made for and the rules are copied from.
pub fn nation(p: &Project, n: &NewNation, year: i32, lang: Lang) -> Result<Vec<(String, Json)>, String> {
    let say = |en: &'static str, pt: &'static str| pick(lang, en, pt).to_string();
    let db = p.db.as_ref().ok_or_else(|| say("a new nation needs the game's database", "um país novo precisa da base do jogo"))?;
    let row = db.nations.iter().find(|x| x.id == n.nation).ok_or_else(|| say("choose the nation", "escolha o país"))?;
    if p.files().any(|(k, _)| k.starts_with("nation:") && p.nation_id(k) == Some(row.id)) {
        return Err(say("this nation already has a file", "este país já tem um arquivo"));
    }
    let (known, name) = (clubs_of(db, row.id).len(), &row.name);
    if known < 4 {
        return Err(match lang {
            Lang::En => format!("{name} has {known} clubs in this database, and a league needs 4 or more"),
            Lang::Pt => format!("{name} tem {known} clubes nesta base, e uma liga precisa de 4 ou mais"),
        });
    }
    let source = &in_year(p.file(&n.rules).ok_or_else(|| say("choose the nation whose rules are copied", "escolha o país de onde vêm as regras"))?, year);
    for (i, d) in n.divisions.iter().enumerate() {
        if d.clubs.len() < 4 {
            return Err(format!("{}: {}", d.name, say("a division needs 4 clubs or more", "uma divisão precisa de 4 clubes ou mais")));
        }
        if d.clubs.iter().any(|c| n.divisions[..i].iter().any(|o| o.clubs.contains(c))) {
            return Err(format!("{}: {}", d.name, say("a club is in two divisions", "um clube está em duas divisões")));
        }
        if n.divisions.len() > 1 && 2 * n.exchanged >= d.clubs.len() as i64 {
            return Err(format!("{}: {}", d.name, say("too many clubs go up and down", "clubes demais sobem e caem")));
        }
    }
    if let Some(wrong) = n.divisions.iter().chain(&n.cup).filter(|d| d.comp.is_none()).find_map(|d| wrong_name(&d.name, lang)) {
        return Err(wrong);
    }
    let code = slug(if row.code.is_empty() { &row.name } else { &row.code });
    let code = std::iter::once(code.clone()).chain((2..).map(|i| format!("{code}{i}"))).find(|c| p.file(&format!("nation:{c}")).is_none()).unwrap_or_default();
    let ids: Vec<String> = ORDER.iter().take(n.divisions.len()).map(|o| free_id(p, &format!("{code}_{}", o.0))).collect();
    let cup_id = n.cup.as_ref().map(|_| free_id(p, &format!("{code}_cup")));

    // the leagues of the other nation, from the top, and the counterpart of each of its competitions
    let source_code = source.get("id").str().unwrap_or("").to_string();
    let of_source: Vec<(&String, Json)> = p.files().filter(|(_, f)| f.at("identity.nation").str() == Some(&source_code)).map(|(k, f)| (k, in_year(f, year))).collect();
    let top = source.at("roles.top_league").str();
    let level = |k: &str, f: &Json| tier(p, f).filter(|_| f.at("class.type").str() == Some("league")).or((Some(k) == top).then_some(1));
    let mut leagues: Vec<(i64, &String, &Json)> = of_source.iter().filter_map(|(k, f)| Some((level(k, f)?, *k, f))).collect();
    leagues.sort_by_key(|l| l.0);
    let mut map: BTreeMap<String, Option<String>> = of_source.iter().map(|(k, _)| (k.to_string(), None)).collect();
    leagues.iter().zip(&ids).for_each(|(l, id)| {
        map.insert(l.1.clone(), Some(id.clone()));
    });
    if let Some(k) = source.at("roles.main_cup").str() {
        map.insert(k.to_string(), cup_id.clone());
    }

    let mut nation = other_comps(&rules_for_another(source), &map).unwrap_or(Json::Null);
    let continent = db.continents.iter().find(|c| c.0 == row.continent).map(|c| slug(&c.1)).unwrap_or_default();
    let continent = schema::words::CONTINENTS.iter().find(|c| c.0 == continent).map_or(source.at("identity.continent").clone(), |c| c.0.into());
    nation.set("playable", true);
    // what it does not say is the other's; a nation made here is like the one of the original's its rules came from
    let like = if LIBRARY.iter().any(|l| l.0 == n.rules) { source_code.as_str().into() } else { source.get("like").clone() };
    if !like.is_null() {
        nation.set("like", like);
    }
    nation.set("identity", object([("db", row.name.as_str().into()), ("continent", continent)]));
    let role = |id: Option<&String>| id.map_or(Json::Null, |i| i.as_str().into());
    nation.set("roles", object([("top_league", role(ids.first())), ("main_cup", role(cup_id.as_ref())), ("league_cup", Json::Null), ("super_cup", Json::Null)]));
    nation.set("competitions", ids.iter().chain(&cup_id).map(|i| object([("id", i.as_str().into())])).collect::<Vec<_>>());
    let nation = header("nation", &code, nation);

    let identity = |d: &Division| -> Json {
        let known = d.comp.and_then(|id| db.comps.iter().find(|c| c.id == id));
        object([("db", known.map_or(Json::Null, |c| c.name.as_str().into())), ("nation", code.as_str().into())])
    };
    let named = |f: &mut Json, d: &Division, reputation: i64| {
        if d.comp.is_none() {
            f.set("new_competition", object([("name", d.name.trim().into()), ("reputation", reputation.into())]));
        }
    };
    // a competition cites the ruling bodies of its nation by name; one that cites none goes by the nation's
    let judged = |f: &mut Json| {
        let of = f.at("constructor.discipline").clone();
        match source.get("discipline").arr().iter().find(|b| !of.is_null() && [b.get("rule_set"), b.get("id")].contains(&&of)) {
            Some(body) => _ = f.set("constructor.discipline", body.get("id").clone()),
            None => _ = f.remove("constructor.discipline"),
        }
    };
    let season = nation.get("season").clone();
    let mut out = vec![(format!("nation:{code}"), nation.clone())];
    for (i, d) in n.divisions.iter().enumerate() {
        let like = leagues.get(i).or(leagues.last()).map(|l| l.2).ok_or_else(|| say("the nation chosen for the rules has no league", "o país escolhido para as regras não tem liga"))?;
        let mut f = other_comps(&rules_of(like), &map).unwrap_or(Json::Null);
        for k in STRUCTURE {
            f.remove(k);
        }
        f.set("identity", identity(d));
        f.set("identity.tier", i as i64 + 1);
        f.set("identity.roles", if i == 0 { vec![Json::from("nation.top_league")] } else { Vec::new() });
        f.set("class", object([("type", "league".into())]));
        f.set("constructor.stages", 0i64);
        judged(&mut f);
        let (up, down) = (i.checked_sub(1).and_then(|k| ids.get(k)), ids.get(i + 1));
        let bands = [("direct", up.map_or(0, |_| n.exchanged)), ("playoff_up", 0), ("playoff_down", 0), ("relegated", down.map_or(0, |_| n.exchanged))];
        f.set("rules.promotion", object(bands.map(|(k, v)| (k, Json::from(v)))));
        f.set("rules.league_above", role(up));
        f.set("rules.league_below", role(down));
        // the table alone gives the title and the places above: the other's may have left them to its stages; what stays of its
        // marks is the order of the home matches
        let marks = f.at("rules.bits").int().unwrap_or(0) & 0xc0 | 3;
        f.set("rules.bits", marks);
        // a season of its own size: the other's league may play once and go on in its stages
        f.set("rules.legs", if d.clubs.len() > 10 { 2i64 } else { 4 });
        for k in ["rules.round_count", "rules.games_per_club", "rules.league_below_if", "table.opponents", "table.clubs_per", "table.section", "table.b_teams", "table.zones", "table.lines", "table.show", "table.surplus_to", "table.fill_from", "table.clubs_allowed"] {
            f.remove(k);
        }
        f.set("table.clubs", d.clubs.len() as i64);
        f.set("table.division", ids[i].as_str());
        // the season of the copied league, spread again for the number of clubs of this one
        let rounds = like.at("calendar.rounds").arr();
        let first = rounds.first().map_or(season.get("start").clone(), |r| r.get("date").clone());
        let last = like.at("calendar.after_christmas").arr().last().or(rounds.last()).map_or(season.get("end").clone(), |r| r.get("date").clone());
        f.set("dates", object([("start", first), ("end", last), ("close", season.get("end").clone())]));
        let weekday = usual_weekday(like.get("calendar")).unwrap_or("sat");
        let slot = rounds.first().map_or("afternoon".into(), |r| r.get("slot").clone());
        f.set("generator", object([("weekdays", vec![Json::from(weekday)].into()), ("midweek", vec![Json::from("wed")].into()), ("slot", slot), ("legs", f.at("rules.legs").clone()), ("min_rest_days", 2i64.into())]));
        let mut request = Request::read(&[&f], &nation, year, lang)?;
        // the other's league may be one half of the season: this one goes to the end of it
        let mut long = f.clone();
        long.set("dates.end", season.get("end").clone());
        let to_the_end = Request::read(&[&long], &nation, year, lang)?;
        if 2 * (request.end - request.start) < to_the_end.end - to_the_end.start {
            (f, request) = (long, to_the_end);
        }
        f.set("calendar", object([("rounds", to_json(&generate(&request)?))]));
        let clubs: Vec<Json> = d.clubs.iter().filter_map(|id| db.club(*id)).map(|c| object([("id", (c.id as i64).into()), ("name", c.name.as_str().into())])).collect();
        f.set("entrants", vec![object([("clubs", clubs.into())])]);
        if i == 0 && ids.len() > 1 {
            f.set("turnover", object([("ladder", ids.iter().map(|i| i.as_str().into()).collect::<Vec<Json>>().into())]));
        }
        named(&mut f, d, 14 - 2 * i as i64);
        out.push((ids[i].clone(), header("competition", &ids[i], f)));
    }
    if let (Some(d), Some(id)) = (&n.cup, cup_id) {
        let like = cup_of(p, &n.rules).and_then(|k| p.file(k)).ok_or_else(|| say("there is no cup to take the rules from", "não há copa de onde tirar as regras"))?;
        let like = &in_year(like, year);
        let mut f = other_comps(&rules_of(like), &map).unwrap_or(Json::Null);
        for k in STRUCTURE.into_iter().chain(["table.fill_from", "table.clubs_allowed"]) {
            f.remove(k);
        }
        f.set("class", object([("type", "cup".into())]));
        judged(&mut f);
        f.set("identity", identity(d));
        f.set("identity.roles", vec![Json::from("nation.main_cup")]);
        let teams: usize = n.divisions.iter().map(|d| d.clubs.len()).sum();
        let old = like.get("stages").arr().iter().rev().find_map(|s| s.get("rounds").arr().first());
        let old = old.ok_or_else(|| say("the cup chosen for the rules has no rounds", "a copa escolhida para as regras não tem rodadas"))?;
        let league = &out[1].1;
        f.set("dates", league.get("dates").clone()); // (no day of its own: the turnover of the nation makes it)
        f.set("generator", object([("weekdays", vec![Json::from("wed")].into()), ("midweek", vec![Json::from("tue")].into()), ("slot", "evening".into()), ("min_rest_days", 2i64.into())]));
        knockout(&mut f, teams as i64, old, &nation, &out.iter().map(|x| &x.1).collect::<Vec<_>>(), year, lang)?;
        // the lowest division first: the first ones on the list play the round before
        f.set("entrants", ids.iter().rev().map(|i| object([("from", i.as_str().into()), ("positions", "all".into())])).collect::<Vec<_>>());
        f.set("constructor.stages", 0i64);
        named(&mut f, d, 12);
        out.push((id.clone(), header("competition", &id, f)));
    }
    Ok(out)
}

#[cfg(test)]
pub mod tests {
    use super::super::project::tests::Folder;
    use super::super::project::{is_comp, Status};
    use super::*;
    use crate::hub::validate::Level;

    /// A game folder with a small database: England, Portugal and Austria, 40 Austrian clubs and a few others.
    pub fn with_database(f: &Folder) -> Project {
        let data = f.0.join("Data");
        std::fs::create_dir_all(&data).unwrap();
        let put = |r: &mut [u8], at: usize, b: &[u8]| r[at..at + b.len()].copy_from_slice(b);
        let named = |size: usize, id: i32, name: &str, short: &str| {
            let mut r = vec![0u8; size];
            put(&mut r, 0, &id.to_le_bytes());
            put(&mut r, 4, name.as_bytes());
            put(&mut r, 0x38, short.as_bytes());
            r
        };
        let mut clubs = Vec::new();
        let names: Vec<(String, i32, i32, u16)> = [("Alpha".to_string(), 0, 0, 900), ("Beta".to_string(), 1, 1, 800)].into_iter()
            .chain((0..40).map(|i| (format!("Wien {i}"), 2, -1, 700 - 10 * i as u16))).collect();
        for (id, (name, nation, division, reputation)) in names.iter().enumerate() {
            let mut r = named(581, id as i32, name, name);
            put(&mut r, 0x53, &nation.to_le_bytes());
            put(&mut r, 0x57, &division.to_le_bytes());
            put(&mut r, 0x5b, &division.to_le_bytes());
            put(&mut r, 0x80, &reputation.to_le_bytes());
            clubs.extend(r);
        }
        std::fs::write(data.join("club.dat"), clubs).unwrap();
        // the national team, more reputed than any club
        let mut team = named(581, 42, "Austria", "Austria");
        put(&mut team, 0x53, &2i32.to_le_bytes());
        put(&mut team, 0x80, &5000u16.to_le_bytes());
        std::fs::write(data.join("nat_club.dat"), team).unwrap();
        let nations: Vec<u8> = [("England", "ENG"), ("Portugal", "POR"), ("Austria", "AUT")].iter().enumerate().flat_map(|(i, (n, code))| {
            let mut r = named(290, i as i32, n, n);
            put(&mut r, 0x53, code.as_bytes());
            put(&mut r, 0x71, &0i32.to_le_bytes());
            r
        }).collect();
        std::fs::write(data.join("nation.dat"), nations).unwrap();
        std::fs::write(data.join("continent.dat"), named(198, 0, "Europe", "")).unwrap();
        let comps: Vec<u8> = [("English Premier Division", 0, 0), ("Portuguese Premier Division", 1, 0), ("Austrian Cup", 2, 0)].iter().enumerate().flat_map(|(i, (n, nation, continent))| {
            let mut r = named(107, i as i32, n, n);
            put(&mut r, 0x59, &i32::to_le_bytes(*continent));
            put(&mut r, 0x5d, &i32::to_le_bytes(*nation));
            r
        }).collect();
        std::fs::write(data.join("club_comp.dat"), comps).unwrap();
        std::fs::write(data.join("nation_comp.dat"), named(107, 3, "World Cup", "World Cup")).unwrap();
        let p = Project::open(&f.0);
        assert!(p.db.is_some(), "{:?}", p.db_error);
        p
    }

    /// The files of a new nation: no error, saved, read again as new, and every member with its line.
    #[test]
    fn a_new_nation() {
        let f = Folder::new("wizard");
        let mut p = with_database(&f);
        let mut n = NewNation::propose(&p, 2, 2001);
        assert!(n.rules.starts_with("nation:"));
        assert_eq!((n.divisions.len(), n.divisions[0].clubs.len(), n.divisions[0].clubs[0]), (2, 12, 2));
        assert_eq!(n.cup.as_ref().unwrap().comp, Some(2));
        n.rules = "nation:por".to_string();
        n.by_reputation(&p, 14);
        let files = nation(&p, &n, 2026, Lang::En).unwrap();
        assert_eq!(files.iter().map(|f| f.0.as_str()).collect::<Vec<_>>(), ["nation:aut", "aut_first", "aut_second", "aut_cup"]);
        let get = |k: &str| &files.iter().find(|f| f.0 == k).unwrap().1;
        assert_eq!(get("aut_first").at("calendar.rounds").arr().len(), 26);
        assert_eq!((get("aut_second").at("rules.promotion.direct").int(), get("aut_second").at("rules.league_above").str()), (Some(2), Some("aut_first")));
        assert_eq!(get("aut_first").at("new_competition.name").str(), Some("Austria First Division"));
        // the top league has the ladder, and the nation's own ruling body, with no number, judges them all
        assert_eq!(get("aut_first").at("turnover.ladder").arr().len(), 2);
        assert!(!get("aut_second").has("turnover"));
        let body = get("nation:aut").at("discipline.0");
        assert!(!body.get("params").members().is_empty() && !body.has("rule_set"));
        assert!(["aut_first", "aut_second", "aut_cup"].iter().all(|k| get(k).at("constructor.discipline") == body.get("id")));
        // 28 clubs: 24 play the first round, 4 wait
        let teams: Vec<Vec<i64>> = get("aut_cup").at("stages.0.rounds").arr().iter().map(|r| r.get("teams").arr().iter().filter_map(Json::int).collect()).collect();
        assert_eq!(teams, [[24, 12, 24, 0], [16, 8, 4, 24], [8, 4, 0, 0], [4, 2, 0, 0], [2, 1, 0, 0]]);
        // nothing of the nation the rules came from
        for (k, file) in &files {
            assert!(!file.text().contains("por_") && !file.text().contains("0x"), "{k}");
        }
        p.change(files.into_iter().map(|(k, f)| (k, Some(f))).collect(), None, "");
        let errors: Vec<_> = p.findings(Lang::En).into_iter().filter(|f| f.level == Level::Error).collect();
        assert!(errors.is_empty(), "{errors:?}");
        assert!(p.findings(Lang::En).is_empty(), "{:?}", p.findings(Lang::En));
        let full = p.file("nation:aut").unwrap().clone();
        assert_eq!(p.save(Lang::En).unwrap().len(), 4);
        // it is kept as what is not like Portugal's, and read again whole
        let kept = Json::parse(&f.read("nation_aut.json")).unwrap();
        assert!(kept.get("like").str() == Some("por") && full.has("season") && !kept.has("season") && !kept.has("transfers"), "{}", kept.text());
        assert_eq!(Project::open(&f.0).file("nation:aut"), Some(&full));
        let mut p = Project::open(&f.0);
        assert_eq!(p.entry("nation:aut").unwrap().status(), Status::New);
        assert!(nation(&p, &n, 2026, Lang::En).is_err(), "it has a file now");
        // taken out again
        assert!(p.can_delete("aut_cup") && !p.can_delete("eng_prm"));
        p.change(vec![("aut_cup".into(), None)], None, "");
        p.save(Lang::Pt).unwrap_err();
        p.edit("nation:aut", &[super::super::project::Edit { path: "competitions.2".into(), value: None }, super::super::project::tests::set("roles.main_cup", Json::Null)]);
        p.save(Lang::Pt).unwrap();
        assert!(!f.0.join("central/aut_cup.json").exists());
    }

    fn errors(p: &Project) -> Vec<String> {
        p.findings(Lang::En).into_iter().filter(|f| f.level == Level::Error).map(|f| format!("{} {}: {}", f.file, f.path, f.message)).collect()
    }

    /// The rules of every nation and of every competition of the library make a new one without an error and without
    /// naming the ones they came from.
    #[test]
    fn the_rules_of_any() {
        let f = Folder::new("wizard_any");
        let mut p = with_database(&f);
        let keys: Vec<String> = p.files().map(|x| x.0.clone()).collect();
        let mut n = NewNation::propose(&p, 2, 2001);
        let mut wrong = Vec::new();
        for rules in keys.iter().filter(|k| k.starts_with("nation:")) {
            n.rules = rules.clone();
            let files = match nation(&p, &n, 2001, Lang::En) {
                Ok(files) => files,
                Err(e) => {
                    wrong.push(format!("{rules}: {e}"));
                    continue;
                }
            };
            for (k, file) in &files {
                // the game's code plays leagues and cups from their files, a cup by the rounds of its only stage
                let of = (file.at("class.type").str(), file.get("stages").arr().len(), file.has("calendar"));
                if is_comp(k) && of != (if k == "aut_cup" { (Some("cup"), 1, false) } else { (Some("league"), 0, true) }) {
                    wrong.push(format!("{rules}: {k}: {of:?}"));
                }
                if of.0 == Some("league") && file.at("rules.bits").int().is_none_or(|b| b & 3 != 3 || b & !0xc3 != 0) {
                    wrong.push(format!("{rules}: {k}: the table gives no title or no place above"));
                }
                let of_cup = days_of(file, 2001);
                if k == "aut_cup" && files.iter().any(|(k, f)| k != "aut_cup" && is_comp(k) && days_of(f, 2001).iter().any(|d| of_cup.contains(d))) {
                    wrong.push(format!("{rules}: the cup plays on a day of the leagues"));
                }
                if file.text().contains("league_points") {
                    wrong.push(format!("{rules}: {k} has the points of the Scottish cup's red card"));
                }
                wrong.extend(keys.iter().filter(|id| ["\"", ":"].iter().any(|end| file.text().contains(&format!("\"{id}{end}")))).map(|id| format!("{rules}: {k} names {id}")));
            }
            p.change(files.into_iter().map(|(k, f)| (k, Some(f))).collect(), None, "");
            wrong.extend(errors(&p).into_iter().map(|e| format!("{rules}: {e}")));
            p.undo();
        }
        // the test's database has no clubs of the smaller continents
        let copies = keys.iter().filter(|k| is_comp(k) && !["afc_", "caf_", "concacaf_", "ofc_", "conmebol_"].iter().any(|c| k.starts_with(c))).filter_map(|k| {
            let place = |x: &str| p.file(k)?.at(x).str().map(str::to_string);
            // the friendly ones are of no nation
            let nation = place("identity.nation").map(|n| if p.file(&format!("nation:{n}")).is_some() { n } else { "eng".to_string() });
            let confederation = nation.is_none().then(|| place("identity.confederation").unwrap_or("fifa".into()));
            let n = NewCompetition { from: k.clone(), nation, confederation, comp: None, name: format!("Copy of {k}"), short: String::new(), abbreviation: String::new(), reputation: 10 };
            // (groups without their number of clubs, two sections and a final, the national teams of under 21, the friendly ones)
            let by_code = ["ita_c_cup", "eng_auto_cup", "fifa_olympics", "mini_league", "usa_mls_all_stars"].contains(&k.as_str());
            competition(&p, &n, 2001, Lang::En).map_err(|e| if !by_code || !e.contains("own code") { wrong.push(format!("{k}: {e}")) }).ok()?.into_iter().next()
        });
        let copies: Vec<_> = copies.map(|(k, f)| (k, Some(f))).collect();
        p.change(copies, None, "");
        wrong.extend(errors(&p)); // the test's database has none of the clubs a file names
        wrong.extend(p.findings(Lang::En).iter().filter(|f| ["nobody goes through", "own code knows"].iter().any(|t| f.message.contains(t))).map(|f| format!("{} {}", f.file, f.message)));
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// Who enters a competition copied to another place.
    #[test]
    fn who_enters_a_copy() {
        let f = Folder::new("wizard_copy");
        let mut p = with_database(&f);
        let mut n = NewNation::propose(&p, 2, 2001);
        n.rules = "nation:por".to_string();
        n.by_reputation(&p, 14);
        p.change(nation(&p, &n, 2001, Lang::En).unwrap().into_iter().map(|(k, f)| (k, Some(f))).collect(), None, "");
        let copy = |p: &Project, from: &str, nation: Option<&str>, confederation: Option<&str>| {
            let (nation, confederation) = (nation.map(str::to_string), confederation.map(str::to_string));
            let n = NewCompetition { from: from.into(), nation, confederation, comp: None, name: format!("Copy of {from}"), short: String::new(), abbreviation: String::new(), reputation: 10 };
            competition(p, &n, 2001, Lang::En).map(|f| {
                assert_eq!(f.get(1).map(|n| (n.0.as_str(), n.1.at("competitions.3.id").str())), (n.nation.as_deref() == Some("aut")).then(|| ("nation:aut", Some(f[0].0.as_str()))), "the new nation lists it");
                f.into_iter().next().unwrap()
            })
        };
        let enters = |c: &(String, Json)| c.1.get("entrants").text().split_whitespace().collect::<String>();
        let all = [
            (copy(&p, "eng_charity", Some("aut"), None).unwrap(), r#"[{"from":"aut_first","winner":true},{"from":"aut_cup","winner":true},{"if_same_club":{"from":"aut_first","runner_up":true}}]"#),
            (copy(&p, "kor_league_cup", Some("aut"), None).unwrap(), r#"[{"from":{"nation":"aut"},"order":"reputation","count":10}]"#),
            (copy(&p, "eng_third", Some("aut"), None).unwrap(), "[]"),
            (copy(&p, "uefa_super_cup", None, Some("conmebol")).unwrap(), r#"[{"from":["arg_prm","bra_nat_first"],"last_season":true,"positions":[1],"order":"reputation"}]"#),
        ];
        for (c, want) in &all {
            assert_eq!(enters(c), *want, "{}", c.0);
        }
        let same = copy(&p, "aut_second", Some("aut"), None).unwrap();
        assert_eq!((enters(&same).as_str(), same.1.at("rules.promotion.direct").int()), ("[]", Some(0)), "not the clubs of the other");
        let ours = copy(&p, "uefa_cup", Some("aut"), None).unwrap().1;
        assert!(!ours.has("mark") && !ours.has("coefficient") && !ours.text().contains("\"sides\""), "the mark is of the cups between nations, and nobody comes from the others");
        let league = copy(&p, "uefa_champions_league", None, Some("uefa")).unwrap().1;
        assert_eq!((league.get("mark").bool(), league.text().contains("\"entrant:")), (Some(true), false));
        assert_eq!((league.at("stages.0.type").str(), league.at("entrants.0.positions.0").int()), (Some("groups"), Some(1)));
        let numbers: Vec<_> = league.get("stages").arr().iter().map(|s| (s.at("stage.0").int().or(s.get("stage").int()), s.at("stage.1").int())).collect();
        assert_eq!(numbers, [(Some(-1), Some(6)), (Some(7), Some(10)), (Some(11), None)], "the first group is its own table");
        let mut zones = Json::parse(r#"{"class": {"type": "cup"}, "stages": [{"type": "knockout", "stage": [-1, 0], "rounds": [{"teams": [4, 2, 4, 0]}, {"teams": [2, 1, 0, 0]}]},
            {"type": "knockout", "stage": 1, "rounds": [{"teams": [2, 1, 2, 0]}]}]}"#).unwrap();
        one_after_the_other(&mut zones);
        let teams: Vec<_> = zones.at("stages.0.rounds").arr().iter().map(|r| r.get("teams").arr().iter().filter_map(Json::int).collect::<Vec<_>>()).collect();
        assert_eq!((zones.get("stages").arr().len(), teams), (1, vec![vec![8, 4, 8, 0], vec![4, 2, 0, 0], vec![2, 1, 0, 0]]));
        assert!(league.at("entrants.0.from").arr().iter().any(|l| l.str() == Some("aut_first")), "the new nation goes too");
        let of_clubs = |from: &str, nation, confederation| copy(&p, from, nation, confederation).unwrap().1.at("rules.club_type").int();
        assert_eq!([of_clubs("uefa_super_cup", Some("aut"), None), of_clubs("eng_charity", None, Some("uefa"))], [Some(1), Some(2)]);
        assert!(copy(&p, "eng_prm", None, Some("uefa")).unwrap_err().contains("one group alone"));
        assert!(copy(&p, "hol_cup", Some("aut"), None).unwrap_err().contains("79 clubs"), "the groups have to be full");
        p.change(all.into_iter().map(|(c, _)| (c.0, Some(c.1))).collect(), None, "");
        assert!(errors(&p).is_empty(), "{:?}", errors(&p));
    }

    /// The divisions and the cup a database has, as the proposal takes them.
    #[test]
    fn a_proposal() {
        let f = Folder::new("wizard_proposal");
        let mut p = with_database(&f);
        let db = p.db.as_mut().unwrap();
        for (id, name, reputation) in [(10, "Austrian Super Cup", 14), (11, "PreLibertadores Cup", 13), (12, "Austrian Top 8 Cup", 12), (13, "Austrian First Division", 0), (14, "Austrian Second Division", 0)] {
            db.comps.push(Comp { id, name: name.into(), short: String::new(), code: String::new(), nation: 2, continent: 0, reputation, national_teams: false });
        }
        let place = |db: &mut Database, first: i32, count: i32, division: i32| db.clubs.iter_mut().filter(|c| (first..first + count).contains(&c.id)).for_each(|c| c.division = division);
        place(db, 2, 8, 14);
        place(db, 10, 8, 13);
        let of = |p: &Project| {
            let n = NewNation::propose(p, 2, 2001);
            let cup = n.cup.unwrap();
            (n.divisions.into_iter().map(|d| (d.comp, d.name, d.clubs)).collect::<Vec<_>>(), cup.comp, cup.name)
        };
        // without a reputation the one with the better clubs is above
        let (divisions, cup, _) = of(&p);
        assert_eq!((divisions.iter().map(|d| d.0).collect::<Vec<_>>(), cup), (vec![Some(14), Some(13)], Some(2)));
        // the second level in two sections: one division, of the best clubs of both and as many as above
        let db = p.db.as_mut().unwrap();
        db.comps.retain(|c| c.id != 2);
        for (id, name, reputation) in [(13, "Austrian Second Division East", 5), (14, "Austrian First Division", 9), (15, "Austrian Second Division West", 5)] {
            db.comps.retain(|c| c.id != id);
            db.comps.push(Comp { id, name: name.into(), reputation, ..db.comps[0].clone() });
            db.comps.last_mut().unwrap().nation = 2;
        }
        place(db, 18, 8, 15);
        let (divisions, cup, name) = of(&p);
        assert_eq!(divisions[1], (None, "Austrian Second Division".to_string(), (10..18).collect::<Vec<_>>()));
        assert_eq!((divisions.len(), cup, name.as_str()), (2, None, "Austria Cup"), "neither the super cup, nor the continent's, nor the one of eight");
        p.db.as_mut().unwrap().clubs.retain(|c| c.nation != 2 || c.id < 5);
        assert!(nation(&p, &NewNation::propose(&p, 2, 2001), 2001, Lang::En).unwrap_err().contains("Austria has 3 clubs"));
    }

    #[test]
    fn what_a_nation_needs() {
        let f = Folder::new("wizard_errors");
        let p = with_database(&f);
        let mut n = NewNation::propose(&p, 2, 2001);
        n.divisions[1].clubs[0] = n.divisions[0].clubs[0];
        assert!(nation(&p, &n, 2026, Lang::En).unwrap_err().contains("two divisions"));
        n.divisions[1].clubs.truncate(3);
        assert!(nation(&p, &n, 2026, Lang::En).unwrap_err().contains("4 clubs or more"));
        n.by_reputation(&p, 13);
        assert_eq!(nation(&p, &n, 2026, Lang::En).unwrap()[1].1.at("calendar.rounds").arr().len(), 26, "one of the 13 waits in each round");
        n.exchanged = 7;
        assert!(nation(&p, &n, 2026, Lang::En).unwrap_err().contains("too many"));
        n.resize(&p, 1);
        assert!(nation(&p, &n, 2026, Lang::En).is_ok(), "nobody goes up or down");
        assert!(nation(&p, &NewNation::propose(&p, 0, 2001), 2026, Lang::En).unwrap_err().contains("already"));
        n.by_reputation(&p, 10);
        let f = &nation(&p, &n, 2026, Lang::En).unwrap()[1].1;
        assert_eq!((f.at("calendar.rounds").arr().len(), f.at("rules.legs").int()), (36, Some(4)), "few clubs meet more times");
        assert_eq!(cup_rounds(8, &Json::Obj(Vec::new())).len(), 3);
        assert_eq!(slug("Copa São Paulo (sub-20)"), "copa_sao_paulo_sub_20");
        assert!(wrong_name("Лига", Lang::En).unwrap().contains('Л') && wrong_name("!!", Lang::En).is_some() && wrong_name("Copa São Paulo", Lang::En).is_none());
        assert_eq!(alike(["Serbian League - Belgrade", "Serbian League - East"].into_iter()), "Serbian League");
    }

    /// The files the wizards write for a real database, to be played: `HUB_GAME` is the game's folder (only read), and each
    /// line of `HUB_MAKE` a folder of `HUB_OUT` with its files: "NAME nation CODE" as proposed, "NAME comp NATION FROM name"
    /// ("-" for a competition between nations), with the files another line of the list made in force ("NAME+OTHER ...").
    #[test]
    #[ignore = "needs a game's folder"]
    fn files_for_the_game() {
        let var = |k: &str| std::env::var(k).unwrap_or_else(|_| panic!("{k} is not set"));
        let (out, data) = (std::path::PathBuf::from(var("HUB_OUT")), std::path::PathBuf::from(var("HUB_GAME")).join("Data"));
        let mut log = String::new();
        for line in var("HUB_MAKE").lines().map(str::trim).filter(|l| !l.is_empty()) {
            let words: Vec<&str> = line.split_whitespace().collect();
            let (name, with) = words[0].split_once('+').unwrap_or((words[0], ""));
            let mut p = Project::open(&data);
            p.folder = Some(out.join(name));
            if !with.is_empty() {
                for e in std::fs::read_dir(out.join(with).join("central")).unwrap().flatten() {
                    let file = super::super::project::over_original(None, &Json::read(&std::fs::read(e.path()).unwrap()).unwrap());
                    p.change(vec![(super::super::project::key_of(&file).unwrap(), Some(file))], None, "");
                }
            }
            let made = if words[1] == "nation" {
                let row = p.db.as_ref().unwrap().nations.iter().find(|n| n.code == words[2]).map(|n| n.id).unwrap_or_else(|| panic!("{} is not a nation here", words[2]));
                let n = NewNation::propose(&p, row, 2001);
                let sizes: Vec<_> = n.divisions.iter().map(|d| format!("{} {}{}", d.clubs.len(), d.name, if d.comp.is_some() { "" } else { " (new)" })).collect();
                log += &format!("== {line}: rules {}, {} clubs, {:?}, cup {:?}\n", n.rules, clubs_of(p.db.as_ref().unwrap(), row).len(), sizes, n.cup.as_ref().map(|c| (&c.name, c.comp)));
                nation(&p, &n, 2001, Lang::Pt)
            } else if words[1] == "country" {
                // "NAME country CODE set|bare|RULES", as the page of a country does it, with the catalogue of the repository
                use super::super::{catalogue::Catalogue, country};
                let row = p.db.as_ref().unwrap().nations.iter().find(|n| n.code == words[2]).unwrap().id;
                let mut c = Catalogue::read(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../central/catalogo")));
                let start = match words[3] {
                    "set" => country::Start::Set(country::sets_of(&c, &p, row)[0]),
                    "bare" => country::Start::Bare,
                    id => country::Start::Rules(id.to_string(), country::rules(Some(&c), &p, Lang::Pt).into_iter().find(|x| x.0 == id).unwrap().2[0].0),
                };
                let year = country::first_season(&p);
                log += &format!("== {line}: {start:?}, {year}\n");
                country::draft(&p, Some(&mut c), row, &start, year, Lang::Pt).map(|d| {
                    let keys: Vec<String> = d.files().map(|x| x.0.clone()).filter(|k| d.file(k) != p.file(k)).collect();
                    keys.into_iter().map(|k| (k.clone(), d.file(&k).unwrap().clone())).collect()
                })
            } else if words[1] == "under" {
                // "NAME under NATION FROM N name": a new division under the last one
                use super::super::country;
                log += &format!("== {line}\n");
                let n = NewCompetition { from: words[3].into(), nation: Some(words[2].into()), confederation: None, comp: None, name: words[5..].join(" "), short: String::new(), abbreviation: String::new(), reputation: 5 };
                competition(&p, &n, 2001, Lang::Pt).map(|mut files| {
                    country::connect(&p, &mut files, &country::bottoms(&p, &format!("nation:{}", words[2]))[0], words[4].parse().unwrap());
                    files
                })
            } else {
                log += &format!("== {line}\n");
                let of = (words[2] != "-").then(|| words[2].to_string());
                let confederation = of.is_none().then(|| p.file(words[3]).unwrap().at("identity.confederation").str().unwrap_or("fifa").to_string());
                let n = NewCompetition { from: words[3].into(), nation: of, confederation, comp: None, name: words[4..].join(" "), short: String::new(), abbreviation: String::new(), reputation: 10 };
                competition(&p, &n, 2001, Lang::Pt)
            };
            match made {
                Ok(files) => p.change(files.into_iter().map(|(k, f)| (k, Some(f))).collect(), None, ""),
                Err(e) => log += &format!("   REFUSED {e}\n"),
            }
            p.findings(Lang::Pt).iter().for_each(|f| log += &format!("   {:?} {} {}: {}\n", f.level, f.file, f.path, f.message));
            match p.save(Lang::Pt) {
                Ok(done) => log += &format!("   saved {}\n", done.join(", ")),
                Err(e) => log += &format!("   NOT SAVED {e}\n"),
            }
        }
        std::fs::write(out.join("log.txt"), log).unwrap();
    }

    /// A competition with the rules of another, of the database or new.
    #[test]
    fn a_new_competition() {
        let f = Folder::new("wizard_comp");
        let mut p = with_database(&f);
        let mut n = NewCompetition { from: "por_cup".into(), nation: Some("por".into()), confederation: None, comp: None, name: "Taça da Liga".into(), short: "Taça".into(), abbreviation: "TDL".into(), reputation: 12 };
        let (id, file) = competition(&p, &n, 2001, Lang::En).unwrap().remove(0);
        assert_eq!(id, "por_taca_da_liga");
        assert_eq!((file.at("new_competition.abbreviation").str(), file.at("identity.db").is_null()), (Some("TDL"), true));
        assert_eq!(file.get("entrants").arr().len(), p.file("por_cup").unwrap().get("entrants").arr().len(), "the same nation: who enters stays");
        assert!(!file.has("exe") && !file.has("presets") && file.get("source").str() == Some("editor"));
        n.nation = Some("eng".into());
        n.comp = Some(0);
        let (id, file) = competition(&p, &n, 2001, Lang::En).unwrap().remove(0);
        assert_eq!((id.as_str(), file.at("identity.db").str(), file.get("entrants").arr().len()), ("eng_english_premier_division", Some("English Premier Division"), 1));
        assert_eq!(file.at("constructor.discipline").str(), Some("own"), "neither the other nation's body nor its own");
        let n = NewCompetition { from: "concacaf_interamerican_cup".into(), nation: None, confederation: Some("concacaf".into()), ..n };
        let entrants = |f: &Json| f.get("entrants").arr().len();
        let own = p.file(&n.from).unwrap().get("entrants").arr().to_vec();
        let more = [&own[..], &[object([("count", 1i64.into()), ("source", "a file of the program".into())])]].concat();
        p.edit(&n.from, &[super::super::project::tests::set("entrants", more)]);
        assert_eq!((entrants(p.file(&n.from).unwrap()), entrants(&competition(&p, &n, 2001, Lang::En).unwrap()[0].1)), (own.len() + 1, own.len()), "not the one the original's code picks");
        // a division of parts with rows of their own is one table, with clubs of its own
        let n = NewCompetition { from: "ger_regional".into(), nation: Some("ger".into()), confederation: None, comp: None, name: "Oberliga".into(), ..n };
        let file = competition(&p, &n, 2001, Lang::En).unwrap().remove(0).1;
        assert!(file.at("table.section").is_null() && file.get("stages").arr().is_empty() && file.at("table.clubs").int().is_some());
        assert!(competition(&p, &NewCompetition { from: String::new(), ..n }, 2001, Lang::En).is_err());
    }
}
