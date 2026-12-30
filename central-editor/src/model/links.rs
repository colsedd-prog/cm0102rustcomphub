//! What the game makes of the open database: which row of it is each competition and each award the game knows, how it was
//! found and what the game does with it; and the choice of another row.

use super::bracket::counted;
use super::project::{is_comp, Given, Project, Status};
use super::tree::{fold, tree};
use crate::hub::database::{Comp, Database, MANY_MISSING};
use crate::hub::pack::tables;
use crate::hub::json::Json;
use crate::hub::key_names::KEY_NAMES;
use crate::hub::lang::{pick, Lang};
use crate::hub::pack::{names, original};
use std::collections::{BTreeMap, HashSet};

/// How the row of the database was found.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum How {
    /// It has the name the game looks for.
    Name,
    /// By its place in the country.
    Place,
    Chosen,
    /// The player says that there is none.
    None,
    NotFound,
    /// A league the game makes for this database, beside the ones it knows.
    Made,
}

#[derive(Clone, Debug)]
pub struct Link {
    /// The file; none for an award, and for a division the game only keeps clubs in.
    pub key: Option<String>,
    /// The nation of the database of a division without a file.
    pub nation: Option<i32>,
    /// The names the game looks for.
    pub names: Vec<String>,
    /// The name of the row.
    pub row: Option<String>,
    pub how: How,
    /// What the game does with it, for one that is not as in the original.
    pub does: Option<String>,
}

impl Link {
    pub fn name(&self) -> &str {
        self.names.first().map_or("", String::as_str)
    }

    /// The name as it is shown: the original has some all in small letters.
    pub fn title(&self) -> String {
        let (mut inside, small) = (false, !self.name().contains(char::is_uppercase));
        self.name().chars().flat_map(|c| {
            let first = small && !std::mem::replace(&mut inside, c.is_alphanumeric() || c == '\'');
            if first { c.to_uppercase().collect::<Vec<_>>() } else { vec![c] }
        }).collect()
    }

    /// Whether the game plays without it for want of a row; a division it only keeps clubs in is not missed.
    pub fn lost(&self) -> bool {
        self.how == How::NotFound && (self.key.is_some() || self.nation.is_none())
    }

    /// Whether the game found it by another name, or plays it otherwise than the original.
    pub fn fitted(&self) -> bool {
        self.does.is_some() && self.how != How::NotFound || matches!(self.how, How::Place | How::Chosen | How::None)
    }
}

/// The links of a country or of a confederation.
pub struct Country {
    pub title: String,
    /// The nation of the database; none for a confederation.
    pub nation: Option<i32>,
    /// A country the database does not have.
    pub absent: bool,
    pub links: Vec<Link>,
}

fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// How the row of `names` was found; `row` is its name.
fn how(p: &Project, kind: &str, names: &[String], row: Option<&str>) -> How {
    let given = p.names_given().get(kind).members().iter().find(|(k, _)| names.iter().any(|n| same(n, k))).map(|m| &m.1);
    let own = |n: &String| p.db.as_ref().is_some_and(|db| db.has(kind, n) == Some(true));
    match row {
        None if given.is_some_and(Json::is_null) => How::None,
        None => How::NotFound,
        Some(_) if names.iter().any(own) => How::Name,
        Some(row) if given.is_some_and(|g| g.str().into_iter().chain(g.arr().iter().filter_map(Json::str)).any(|g| same(g, row))) => How::Chosen,
        Some(_) if p.fit.as_ref().is_some_and(|f| f.proposed.iter().any(|x| names.iter().any(|n| same(n, &x.0)))) => How::Place,
        Some(_) => How::Name,
    }
}

/// How a file has the competition played, in the words of the list; none for one that is as the original's.
fn does(p: &Project, key: &str, lang: Lang) -> Option<String> {
    let t = |en, pt| pick(lang, en, pt);
    if p.off_here(key) {
        return Some(t("off: its clubs are not there", "desligada: os clubes dela não estão lá").to_string());
    }
    if p.is_off(key) {
        return Some(t("turned off by you", "desligada por você").to_string());
    }
    let mine = p.entry(key).is_some_and(|e| e.status() != Status::Original);
    if !mine && !p.is_fitted(key) {
        return None;
    }
    let (now, was) = (p.file(key)?, original(key).unwrap_or(&Json::Null));
    let mut said = String::new();
    if now.at("class.type").str() == Some("league") {
        let clubs = |c: &Comp| p.db.as_ref().is_some_and(|db| db.clubs.iter().any(|x| x.division == c.id || x.reserve_division == c.id));
        let empty = p.is_fitted(key) && now.get("stages").arr().is_empty() && now.at("table.clubs") == was.at("table.clubs")
            && p.db.as_ref().and_then(|db| db.comp(names(now))).is_some_and(|c| !clubs(c));
        if empty {
            return Some(t("not played in this database", "não é jogada nesta base").to_string());
        }
        // the two groups the code makes of the original's Polish league are of its own number of clubs
        let mut other = now.clone();
        other.remove("id");
        let groups = tables(if now.at("table.clubs") == was.at("table.clubs") { now } else { &other });
        if let Some(n) = now.at("table.clubs").int() {
            said = format!("{} {}", t("plays with", "joga com"), counted(n * groups, t("club", "clube"), t("clubs", "clubes")));
        }
        if groups > 1 {
            said = format!("{said} {} {groups} {}", t("in", "em"), t("groups", "grupos"));
        }
        let more = |f: &Json, groups: i64| f.get("stages").arr().iter().filter(|s| s.get("made").bool() != Some(false)).count() as i64 >= groups;
        if more(was, tables(was)) && !more(now, groups) {
            let table = if groups > 1 { "" } else { t(" in one table", " em uma tabela") };
            said = format!("{said}{table}, {}", t("without play-offs", "sem mata-mata"));
        }
    } else if !mine {
        said = t("with the clubs of today's leagues", "com os clubes das ligas de hoje").to_string();
    }
    if mine {
        let with = if p.entry(key).is_some_and(|e| e.is_mine()) { t("with your changes", "com as suas mudanças") } else { t("as the pack has it", "como está no pacote") };
        said = if said.is_empty() { with.to_string() } else { format!("{said}, {with}") };
    }
    Some(said).filter(|s| !s.is_empty())
}

/// The divisions of the database a file cites, by their names.
fn divisions<'a>(v: &'a Json, out: &mut Vec<&'a str>) {
    out.extend(v.get("db").str().into_iter().chain(v.get("db_aliases").arr().iter().filter_map(Json::str)));
    v.members().iter().filter(|m| m.0 != "identity").for_each(|m| divisions(&m.1, out));
    v.arr().iter().for_each(|x| divisions(x, out));
}

fn keys_of(kind: &str) -> impl Iterator<Item = Vec<String>> {
    let keys = KEY_NAMES.iter().find(|k| k.0 == kind).map_or(&[][..], |k| k.1);
    keys.iter().map(|k| k.split('|').map(str::to_string).collect())
}

/// The competitions the game knows, by country in the order of the list at the left; the divisions its rules cite and it does
/// not play come after them.
pub fn countries(p: &Project, lang: Lang) -> Vec<Country> {
    let Some(db) = &p.db else { return Vec::new() };
    let mut known: HashSet<String> = HashSet::new();
    let mut cites: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
    let mut out: Vec<(Option<String>, Country)> = Vec::new();
    for b in tree(p, lang) {
        let mut links = Vec::new();
        for key in b.rows.iter().filter_map(|r| r.key.as_deref()).filter(|k| is_comp(k)) {
            // a file of the player's is found by the names of the original's
            let Some(file) = original(key).or(p.file(key)) else { continue };
            if file.has("new_competition") || Project::without_row(file) {
                continue;
            }
            let of: Vec<String> = names(file).map(str::to_string).collect();
            known.extend(of.iter().map(|n| n.to_lowercase()));
            let mut cited = Vec::new();
            divisions(file, &mut cited);
            cited.iter().for_each(|n| *cites.entry(n.to_lowercase()).or_default().entry(b.title.clone()).or_default() += 1);
            let row = db.comp(names(file)).map(|c| c.name.clone());
            let how = if original(key).is_none() && p.is_fitted(key) { How::Made } else { how(p, "competitions", &of, row.as_deref()) };
            links.push(Link { key: Some(key.to_string()), nation: b.nation_id, how, does: row.as_ref().and_then(|_| does(p, key, lang)), names: of, row });
        }
        if !links.is_empty() {
            out.push((b.key.clone(), Country { title: b.title, nation: b.nation_id, absent: b.key.is_some() && b.nation_id.is_none(), links }));
        }
    }
    for of in keys_of("competitions").filter(|k| !k.iter().any(|n| known.contains(&n.to_lowercase()))) {
        // of the country whose rules cite it; one that every country cites, as "A Lower Division", is the game's own
        let Some(by) = of.iter().find_map(|n| cites.get(&n.to_lowercase())).filter(|by| by.len() == 1) else { continue };
        let Some((_, c)) = out.iter_mut().find(|c| c.0.is_some() && by.contains_key(&c.1.title)) else { continue };
        let row = db.comp(of.iter().map(String::as_str)).map(|c| c.name.clone());
        c.links.push(Link { key: None, nation: c.nation, how: how(p, "competitions", &of, row.as_deref()), does: None, names: of, row });
    }
    out.into_iter().map(|c| c.1).collect()
}

/// The awards the game knows, by name.
pub fn awards(p: &Project) -> Vec<Link> {
    let Some(db) = p.db.as_ref().filter(|db| !db.awards.is_empty()) else { return Vec::new() };
    let mut out: Vec<Link> = keys_of("awards").map(|of| {
        let row = db.award(of.iter().map(String::as_str)).map(str::to_string);
        Link { key: None, nation: None, how: how(p, "awards", &of, row.as_deref()), does: None, names: of, row }
    }).collect();
    out.sort_by_key(|l| fold(l.name()));
    out
}

/// How many of the links were found by their place, how many leagues are played with other numbers and how many links have no row.
pub fn count<'a>(links: impl IntoIterator<Item = &'a Link>, p: &Project) -> (usize, usize, usize) {
    links.into_iter().fold((0, 0, 0), |(place, leagues, lost), l| {
        let league = l.row.is_some() && l.key.as_deref().is_some_and(|k| p.is_fitted(k) && p.entry(k).and_then(|e| e.original.as_ref()).is_some_and(|o| o.at("class.type").str() == Some("league") && o.at("table.clubs") != original(k).unwrap_or(&Json::Null).at("table.clubs")));
        (place + (l.how == How::Place) as usize, leagues + league as usize, lost + l.lost() as usize)
    })
}

/// Whether the database is another than the original's: the game had to look for its competitions, or to play them otherwise.
pub fn needed(p: &Project) -> bool {
    let missing = |db: &Database| db.missing().iter().filter(|m| m.0 == "competitions").map(|m| m.1.len()).sum::<usize>();
    p.fit.as_ref().is_some_and(|f| !f.pack.is_null()) || !p.names_given().members().is_empty() || p.db.as_ref().is_some_and(|db| missing(db) > MANY_MISSING)
}

/// The sentence of what the game did with the database.
pub fn summary(p: &Project, countries: &[Country], lang: Lang) -> String {
    let t = |en, pt| pick(lang, en, pt);
    let (place, leagues, lost) = count(countries.iter().flat_map(|c| &c.links), p);
    let comps = |n: usize| counted(n as i64, t("competition", "competição"), t("competitions", "competições"));
    let mut did = Vec::new();
    if place > 0 {
        did.push(format!("{} {} {}", t("recognised", "reconheceu"), comps(place), if place == 1 { t("of this database by its place", "desta base pelo lugar dela") } else { t("of this database by their place", "desta base pelo lugar delas") }));
    }
    if leagues > 0 {
        did.push(format!("{} {}", t("adjusted", "ajustou"), counted(leagues as i64, t("league", "liga"), t("leagues", "ligas"))));
    }
    if did.is_empty() {
        did.push(t("had nothing to guess in this database", "não precisou adivinhar nada nesta base").to_string());
    }
    let said = format!("{} {}.", t("The game", "O jogo"), did.join(t(" and ", " e ")));
    if lost > 0 { format!("{said} {lost} {}.", if lost == 1 { t("is not in this database", "não existe nesta base") } else { t("are not in this database", "não existem nesta base") }) } else { said }
}

/// The row a link may have: its name, how many clubs it has and which other competition of the game's it is now.
pub struct Row {
    pub name: String,
    pub clubs: usize,
    pub of: Option<String>,
}

/// The competitions of a country, or the ones of no country for a confederation's; the awards when it is none of them. Of two of
/// one name the game finds the first, and only that one is in the list.
pub fn rows(p: &Project, of: Option<&Country>, links: &[&Link], now: &Link) -> Vec<Row> {
    let Some(db) = &p.db else { return Vec::new() };
    let taken = |name: &str| links.iter().find(|l| l.name() != now.name() && l.row.as_deref() == Some(name)).map(|l| l.title());
    let mut clubs: BTreeMap<i32, usize> = BTreeMap::new();
    db.clubs.iter().for_each(|c| *clubs.entry(c.division).or_default() += 1);
    let all: Vec<(&str, usize)> = match of {
        Some(c) => db.comps.iter().filter(|x| !c.absent && db.comp([x.name.as_str()]).is_some_and(|f| f.id == x.id)).filter(|x| match c.nation {
            Some(n) => x.nation == n,
            None => !db.nations.iter().any(|n| n.id == x.nation),
        }).map(|x| (x.name.as_str(), clubs.get(&x.id).copied().unwrap_or(0))).collect(),
        None => db.awards.iter().map(|a| (a.name.as_str(), 0)).collect(),
    };
    let mut out: Vec<Row> = all.into_iter().filter(|x| !x.0.is_empty()).map(|(name, clubs)| Row { name: name.to_string(), clubs, of: taken(name) }).collect();
    out.sort_by_key(|r| fold(&r.name));
    out.dedup_by(|a, b| a.name == b.name);
    out
}

/// Every link, of the competitions or of the awards.
fn all(p: &Project, kind: &str, lang: Lang) -> Vec<Link> {
    if kind == "awards" { awards(p) } else { countries(p, lang).into_iter().flat_map(|c| c.links).collect() }
}

/// Gives a link another row, and what is of the others that changed with it, in a sentence. One that has the very name the game looks
/// for stays with it, a division with clubs is a league's, and the game stops without the first division of a country, or without any
/// of the French ones, whose code counts on one another.
pub fn choose(p: &mut Project, kind: &str, link: &Link, row: &Given, lang: Lang) -> Result<Option<String>, String> {
    let t = |en, pt| pick(lang, en, pt);
    let before = all(p, kind, lang);
    if let Given::Row(new) = row {
        let own = |l: &&Link| l.how == How::Name && l.name() != link.name() && l.row.as_deref().is_some_and(|x| same(x, new));
        if let Some(l) = before.iter().find(own) {
            return Err(format!("{} {}: {}", t("This one has the very name the game looks for", "Esta tem o próprio nome que o jogo procura para"), l.title(), t("it cannot be another", "não pode ser outra")));
        }
        let division = |db: &Database| db.comp([new.as_str()]).is_some_and(|c| db.clubs.iter().filter(|x| x.division == c.id).count() > 3);
        let cup = link.key.as_deref().and_then(original).is_some_and(|f| f.at("class.type").str() != Some("league"));
        if cup && p.db.as_ref().is_some_and(division) {
            return Err(format!("{new} {}", t("is a division with clubs: it cannot be a cup", "é uma divisão com clubes: não pode ser uma copa")));
        }
    }
    let needs = |f: &Json| f.at("class.type").str() == Some("league") && (f.at("identity.nation").str() == Some("fra") || f.at("identity.roles").arr().iter().any(|r| r.str() == Some("nation.top_league")));
    if *row == Given::Nothing && link.key.as_deref().and_then(original).is_some_and(needs) {
        return Err(format!("{}: {}", link.title(), t("the game may stop without this division; choose another one", "o jogo pode parar sem esta divisão; escolha outra")));
    }
    p.choose(kind, &link.names.iter().map(String::as_str).collect::<Vec<_>>(), row);
    let after = all(p, kind, lang);
    let changed: Vec<String> = before.iter().filter(|l| l.how != How::Made && l.name() != link.name()).filter_map(|l| {
        let now = &after.iter().find(|x| x.name() == l.name())?.row;
        let is = || now.as_ref().map_or(t("now with none", if kind == "awards" { "agora sem nenhum" } else { "agora sem nenhuma" }).to_string(), |r| format!("{} {r}", t("now", "agora")));
        (*now != l.row).then(|| format!("{} ({})", l.title(), is()))
    }).collect();
    const MOST: usize = 4;
    let more = if changed.len() > MOST { format!(" + {}", changed.len() - MOST) } else { String::new() };
    Ok((!changed.is_empty()).then(|| format!("{} {}{more}", t("This changed too:", "Isto mudou também:"), changed.iter().take(MOST).cloned().collect::<Vec<_>>().join(", "))))
}

#[cfg(test)]
pub mod tests {
    use super::super::dates::table_dates;
    use super::super::project::tests::{set, Folder};
    use super::super::wizard::{competition, NewCompetition};
    use super::*;

    /// A game folder with an invented England of today: other names, a second division of 22 clubs and a fifth of 24.
    pub fn isle(f: &Folder) -> Project {
        let comps = [("Isle Super League", 20, 20), ("Isle Second League", 19, 22), ("Isle Third League", 18, 24), ("Isle Fourth League", 17, 24), ("Isle Fifth League", 16, 24), ("Isle Sixth League", 15, 18),
            ("Isle Cup", 14, 0), ("Isle League Cup", 13, 0), ("English Charity Shield", 12, 0), ("Old Trophy", 1, 0)];
        game(f, &comps.map(|c| (c.0, 0, c.1, c.2)))
    }

    /// A game folder with these competitions of England (0) and France (1): the name, the nation, the reputation and the clubs.
    fn game(f: &Folder, comps: &[(&str, i32, i32, usize)]) -> Project {
        let data = f.0.join("Data");
        std::fs::create_dir_all(&data).unwrap();
        let record = |size: usize, id: usize, name: &str, numbers: &[(usize, i32)]| {
            let mut r = vec![0u8; size];
            r[..4].copy_from_slice(&(id as i32).to_le_bytes());
            r[4..4 + name.len()].copy_from_slice(name.as_bytes());
            numbers.iter().for_each(|(at, v)| r[*at..*at + 2].copy_from_slice(&v.to_le_bytes()[..2]));
            numbers.iter().filter(|(at, v)| *v < 0 && at + 4 <= size).for_each(|(at, _)| r[*at..*at + 4].fill(0xff));
            r
        };
        let write = |name: &str, records: Vec<Vec<u8>>| std::fs::write(data.join(name), records.concat()).unwrap();
        let clubs: Vec<usize> = comps.iter().enumerate().flat_map(|(i, c)| vec![i; c.3]).collect();
        write("club.dat", clubs.iter().enumerate().map(|(id, d)| record(581, id, &format!("Club {id}"), &[(0x53, comps[*d].1), (0x57, *d as i32), (0x5b, -1), (0x60, -1), (0x80, 9000 - 10 * id as i32)])).collect());
        write("nat_club.dat", vec![record(581, clubs.len(), "England", &[(0x53, 0), (0x57, -1)])]);
        write("nation.dat", vec![record(290, 0, "England", &[(0x71, 0)]), record(290, 1, "France", &[(0x71, 0)])]);
        write("continent.dat", vec![record(198, 0, "Europe", &[])]);
        let own = comps.iter().enumerate().map(|(i, c)| record(107, i, c.0, &[(0x59, 0), (0x5d, c.1), (0x69, c.2)]));
        write("club_comp.dat", own.chain([record(107, comps.len(), "Continental Cup", &[(0x59, 0), (0x5d, -1), (0x69, 20)])]).collect());
        write("nation_comp.dat", vec![record(107, comps.len() + 1, "World Cup", &[(0x59, -1), (0x5d, -1)])]);
        write("staff_comp.dat", vec![record(101, 0, "World Footballer of the Year", &[]), record(101, 1, "Golden Boot", &[])]);
        let p = Project::open(&f.0);
        assert!(p.db.is_some(), "{:?}", p.db_error);
        p
    }

    fn of(p: &Project, kind: &str, name: &str) -> Link {
        all(p, kind, Lang::Pt).into_iter().find(|l| l.name() == name).unwrap_or_else(|| panic!("{name}"))
    }

    fn found(p: &Project, name: &str) -> (How, Option<String>) {
        let l = of(p, "competitions", name);
        (l.how, l.row)
    }

    fn row(name: &str) -> Option<String> {
        Some(name.to_string())
    }

    fn give(p: &mut Project, kind: &str, name: &str, to: &str) -> Result<Option<String>, String> {
        let l = of(p, kind, name);
        choose(p, kind, &l, &Given::Row(to.to_string()), Lang::Pt)
    }

    /// The original's files, and the ones of a database with none of it, are as they were.
    #[test]
    fn a_database_that_needs_nothing() {
        let p = Project::new();
        assert!(!needed(&p) && countries(&p, Lang::En).is_empty() && p.files().all(|(k, _)| !p.is_fitted(k)));
    }

    #[test]
    fn what_the_game_makes_is_what_is_shown() {
        let f = Folder::new("fitted");
        let mut p = isle(&f);
        assert!(needed(&p) && p.is_saved() && p.findings(Lang::En).is_empty(), "{:#?}", p.findings(Lang::En));
        assert_eq!((found(&p, "English Premier Division"), found(&p, "English FA Cup"), found(&p, "English Charity Shield")),
            ((How::Place, row("Isle Super League")), (How::Place, row("Isle Cup")), (How::Name, row("English Charity Shield"))));
        assert_eq!(of(&p, "competitions", "English First Division").does.as_deref(), Some("joga com 22 clubes"));
        assert_eq!(found(&p, "Italian Serie A"), (How::NotFound, None));
        let clubs = |p: &Project, key: &str| p.file(key).unwrap().at("table.clubs").int();
        assert_eq!((clubs(&p, "eng_first"), p.entry("eng_first").unwrap().status(), p.name("eng_first").as_str()), (Some(22), Status::Original, "Isle Second League"));
        // a copy of it has its clubs, and the new dates are for them
        let copy = NewCompetition { from: "eng_first".to_string(), nation: Some("eng".to_string()), confederation: None, comp: None, name: "Another League".to_string(), short: String::new(), abbreviation: String::new(), reputation: 1 };
        let made = competition(&p, &copy, 2001, Lang::En).unwrap();
        assert_eq!(made[0].1.at("table.clubs").int(), Some(22));
        let dates = table_dates(p.file("eng_first").unwrap(), p.file("nation:eng").unwrap(), 2001, Lang::En).unwrap();
        assert_eq!(dates.1.len(), 42);
        // what is changed is saved with what the game made, for the file takes its place
        p.edit("eng_first", &[set("rules.bench", 7i64)]);
        assert!(p.findings(Lang::En).is_empty(), "{:?}", p.findings(Lang::En));
        assert_eq!(p.save(Lang::En).unwrap(), ["eng_first.json"]);
        let saved = Json::parse(&f.read("eng_first.json")).unwrap();
        assert_eq!((saved.at("table.clubs").int(), saved.at("rules.bench").int(), saved.get("engine").str(), saved.at("calendar.rounds").arr().len()), (Some(22), Some(7), Some("data"), 42));
        let mut p = Project::open(&f.0);
        assert_eq!((p.is_saved(), p.entry("eng_first").unwrap().status(), clubs(&p, "eng_first")), (true, Status::Edited, Some(22)));
        // and back to it, with no file
        p.restore("eng_first");
        p.save(Lang::En).unwrap();
        assert!(clubs(&p, "eng_first") == Some(22) && !f.0.join("central/eng_first.json").exists());
        p.edit("eng_first", &[set("table.clubs", 20i64)]);
        p.reset("eng_first", "table.clubs");
        assert_eq!(p.entry("eng_first").unwrap().status(), Status::Original);
    }

    /// The page of a real database, as text, and the time it takes: `HUB_GAME=<a folder with Data>`.
    #[test]
    #[ignore = "HUB_GAME"]
    fn of_a_real_database() {
        let start = std::time::Instant::now();
        let p = Project::open(&std::path::PathBuf::from(std::env::var("HUB_GAME").unwrap()));
        println!("open: {:?}, needed: {}, off: {:?}", start.elapsed(), needed(&p), p.fit.as_ref().map(|f| f.pack.get("inactive").text()));
        let start = std::time::Instant::now();
        let all = countries(&p, Lang::Pt);
        println!("the lists: {:?}\n{}", start.elapsed(), summary(&p, &all, Lang::Pt));
        for c in &all {
            println!("== {}", c.title);
            c.links.iter().for_each(|l| println!("   {:?} | {} | {} | {}", l.how, l.name(), l.row.as_deref().unwrap_or("-"), l.does.as_deref().unwrap_or("-")));
        }
        let awards = awards(&p);
        println!("== awards: {}, {} not found", awards.len(), awards.iter().filter(|l| l.how == How::NotFound).count());
        let start = std::time::Instant::now();
        let found = p.findings(Lang::Pt);
        println!("the check: {:?}", start.elapsed());
        found.iter().for_each(|f| println!("{:?} {} {}: {}", f.level, f.file, f.path, f.message));
    }

    #[test]
    fn a_link_is_corrected() {
        let f = Folder::new("links");
        let mut p = isle(&f);
        // another cup for the league cup: the one it had goes by its place again, and the other cup has none
        let said = give(&mut p, "competitions", "English League Cup", "Isle Cup").unwrap().unwrap();
        assert_eq!(said, "Isto mudou também: English FA Cup (agora Old Trophy)");
        assert_eq!(found(&p, "English League Cup"), (How::Chosen, row("Isle Cup")));
        assert_eq!(p.unsaved(), ["world"]);
        assert!(give(&mut p, "competitions", "English League Cup", "English Charity Shield").unwrap_err().contains("English Charity Shield"));
        p.undo();
        assert_eq!((found(&p, "English League Cup"), found(&p, "English FA Cup"), p.is_saved()), ((How::Place, row("Isle League Cup")), (How::Place, row("Isle Cup")), true));
        // a league with other clubs, over what was changed in its file
        p.edit("eng_prm", &[set("rules.bench", 9i64)]);
        give(&mut p, "competitions", "English Premier Division", "Isle Sixth League").unwrap();
        let of_the_league = |p: &Project| ["table.clubs", "rules.bench"].map(|k| p.file("eng_prm").unwrap().at(k).int());
        assert_eq!(of_the_league(&p), [Some(18), Some(9)]);
        p.undo();
        assert_eq!(of_the_league(&p), [Some(20), Some(9)]);
        p.redo();
        assert_eq!(of_the_league(&p), [Some(18), Some(9)]);
        p.undo();
        p.undo();
        assert!(p.is_saved());
        // none, an award, and a name with a dot: all in the folder, and the same when it is opened again
        let cup = of(&p, "competitions", "English FA Cup");
        choose(&mut p, "competitions", &cup, &Given::Nothing, Lang::Pt).unwrap();
        give(&mut p, "awards", "European Footballer of the Year", "Golden Boot").unwrap();
        p.choose("competitions", &["Turkish 2. Division Category A"], &Given::Row("Old Trophy".to_string()));
        assert_eq!(p.save(Lang::En).unwrap(), ["world.json"]);
        let mut p = Project::open(&f.0);
        let award = of(&p, "awards", "European Footballer of the Year");
        assert_eq!((found(&p, "English FA Cup"), award.how, award.row), ((How::None, None), How::Chosen, row("Golden Boot")));
        assert_eq!(p.db.as_ref().unwrap().comp(["Turkish 2. Division Category A"]).unwrap().name, "Old Trophy");
        assert!(p.is_saved() && !f.read("world.json").contains("Isle"), "the names the game finds are not the player's: {}", f.read("world.json"));
        // each one taken back, the file goes
        for (kind, name) in [("competitions", "English FA Cup"), ("awards", "European Footballer of the Year")] {
            let l = of(&p, kind, name);
            choose(&mut p, kind, &l, &Given::Found, Lang::Pt).unwrap();
        }
        p.choose("competitions", &["Turkish 2. Division Category A"], &Given::Found);
        p.save(Lang::En).unwrap();
        assert!(!f.0.join("central/world.json").exists() && found(&p, "English FA Cup") == (How::Place, row("Isle Cup")));
    }

    /// Two rows of one name: the game finds the first, and the other one is neither given nor offered (a ladder goes on with the
    /// division after it).
    #[test]
    fn two_rows_of_one_name() {
        let f = Folder::new("one_name");
        let p = game(&f, &[("National Cup", 1, 20, 0), ("National Cup", 0, 20, 0), ("Premier League", 1, 20, 18), ("Premier League", 0, 20, 20), ("Second", 0, 19, 24), ("Other Cup", 0, 1, 0)]);
        assert_eq!((found(&p, "French Cup"), found(&p, "English FA Cup"), found(&p, "English Premier Division")), ((How::Place, row("National Cup")), (How::NotFound, None), (How::Place, row("Second"))));
        let all = countries(&p, Lang::Pt);
        let offered = |name: &str| {
            let c = all.iter().find(|c| c.links.iter().any(|l| l.name() == name)).unwrap();
            rows(&p, Some(c), &c.links.iter().collect::<Vec<_>>(), &of(&p, "competitions", name)).into_iter().map(|r| r.name).collect::<Vec<_>>()
        };
        assert_eq!((offered("English FA Cup"), offered("French Cup")), (vec!["Other Cup".to_string(), "Second".to_string()], vec!["National Cup".to_string(), "Premier League".to_string()]));
        assert_eq!((offered("Italian Serie A"), offered("UEFA Cup")), (vec![], vec!["Continental Cup".to_string(), "World Cup".to_string()]), "a country that is not there has none");
    }

    /// What a choice cannot be, what else it changes, and one that was in a list of names by hand.
    #[test]
    fn what_a_choice_changes() {
        let f = Folder::new("choice");
        std::fs::create_dir_all(f.0.join("central")).unwrap();
        std::fs::write(f.0.join("central/world.json"), r#"{"format": "cm0102-central", "version": 2, "kind": "world", "id": "world", "names": {"competitions": {"English FA Cup": ["Gone", "Isle Cup"], "English League Cup": "Gone"}}}"#).unwrap();
        let mut p = isle(&f);
        let told = summary(&p, &countries(&p, Lang::Pt), Lang::Pt);
        assert!(told.starts_with("O jogo reconheceu 6 competições desta base pelo lugar delas e ajustou 2 ligas. ") && told.ends_with(" não existem nesta base."), "{told}");
        assert_eq!(summary(&p, &[], Lang::Pt), "O jogo não precisou adivinhar nada nesta base.");
        assert_eq!((found(&p, "English FA Cup"), found(&p, "English League Cup"), p.is_saved()), ((How::Chosen, row("Isle Cup")), (How::Place, row("Isle League Cup")), true));
        assert!(give(&mut p, "competitions", "English FA Cup", "Isle Super League").unwrap_err().contains("divisão") && p.is_saved());
        let top = of(&p, "competitions", "English Premier Division");
        assert!(choose(&mut p, "competitions", &top, &Given::Nothing, Lang::Pt).is_err() && p.is_saved());
        give(&mut p, "competitions", "English League Cup", "Isle Cup").unwrap();
        assert_eq!((found(&p, "English FA Cup"), found(&p, "English League Cup")), ((How::Place, row("Old Trophy")), (How::Chosen, row("Isle Cup"))), "a row is of one alone");
        p.undo();
        assert!(p.is_saved());
        // the leagues below one that goes to the foot have no division left, and that is said
        let said = give(&mut p, "competitions", "English First Division", "Isle Sixth League").unwrap().unwrap();
        assert_eq!(said, "Isto mudou também: English Second Division (agora sem nenhuma), English Third Division (agora sem nenhuma), English Conference (agora sem nenhuma)");
    }

    /// A file made for the original's number of clubs, in a database with another.
    #[test]
    fn a_file_of_another_database() {
        let f = Folder::new("of_another");
        std::fs::create_dir_all(f.0.join("central")).unwrap();
        std::fs::write(f.0.join("central/eng_first.json"), r#"{"format": "cm0102-central", "version": 2, "kind": "competition", "id": "eng_first", "rules": {"bench": 7}}"#).unwrap();
        let mut p = isle(&f);
        let of_the_league = |p: &Project| ["table.clubs", "rules.bench"].map(|k| p.file("eng_first").unwrap().at(k).int());
        assert_eq!((of_the_league(&p), p.is_saved(), p.findings(Lang::Pt).len()), ([Some(22), Some(7)], true, 0), "over what the game makes for this one");
        give(&mut p, "competitions", "English First Division", "Isle Sixth League").unwrap();
        assert_eq!((of_the_league(&p), p.unsaved().len()), ([Some(18), Some(7)], 1));
        p.undo();
        assert_eq!((of_the_league(&p), p.is_saved()), ([Some(22), Some(7)], true));
        // the same from a pack, which has an option for it too
        std::fs::rename(f.0.join("central/eng_first.json"), f.0.join("central/aside.txt")).unwrap();
        let pack = r#"{"format": "cm0102-central", "version": 2, "kind": "pack", "id": "bench", "presets": [{"name": "short", "targets": ["eng_first"], "patch": {"rules": {"bench": 5}}}],
            "files": [{"format": "cm0102-central", "version": 2, "kind": "competition", "id": "eng_first", "rules": {"bench": 7}}]}"#;
        std::fs::write(f.0.join("central/bench.json"), pack).unwrap();
        let mut p = Project::open(&f.0);
        let options = |p: &Project| p.file("eng_first").unwrap().get("presets").arr().iter().filter(|o| o.get("name").str() == Some("short")).count();
        assert_eq!((of_the_league(&p), p.is_saved(), options(&p)), ([Some(22), Some(7)], true, 1), "{:?}", p.unread);
        give(&mut p, "competitions", "English First Division", "Isle Sixth League").unwrap();
        assert_eq!((of_the_league(&p), p.unsaved().len(), options(&p)), ([Some(18), Some(7)], 1, 1));
        p.undo();
        // the original's number, by hand
        p.edit("eng_first", &[set("table.clubs", 24i64)]);
        let told = p.findings(Lang::Pt);
        assert!(told.iter().any(|x| x.path == "table.clubs" && x.message.starts_with("Esta base tem 22 clubes nesta liga, e o arquivo a joga com 24")), "{told:?}");
        p.undo();
        p.edit("eng_first", &[set("rules.bench", 9i64)]);
        assert!(p.findings(Lang::Pt).iter().all(|x| x.path.starts_with("presets.")), "the clubs of the original's own options alone: {:?}", p.findings(Lang::Pt));
        assert_eq!(p.save(Lang::Pt).unwrap(), ["eng_first.json"]);
        assert_eq!(Project::open(&f.0).file("eng_first").unwrap().at("table.clubs").int(), Some(22));
    }

    /// What another program writes in the folder meanwhile is not taken for a change of a file that only follows the names chosen here.
    #[test]
    fn the_folder_changes_after_a_choice() {
        let f = Folder::new("meanwhile");
        let mut p = isle(&f);
        give(&mut p, "competitions", "English First Division", "Isle Sixth League").unwrap();
        p.edit("eng_first", &[set("rules.bench", 9i64)]);
        std::fs::create_dir_all(f.0.join("central")).unwrap();
        std::fs::write(f.0.join("central/kor_league.json"), r#"{"format": "cm0102-central", "version": 2, "kind": "competition", "id": "kor_league", "rules": {"bench": 7}}"#).unwrap();
        let told = p.save(Lang::Pt).unwrap_err();
        assert!(told.contains("lida de novo") && !told.contains("mudado lá e aqui"), "{told}");
        assert_eq!(p.save(Lang::Pt).unwrap(), ["eng_first.json", "world.json"]);
        assert_eq!(["table.clubs", "rules.bench"].map(|k| Project::open(&f.0).file("eng_first").unwrap().at(k).int()), [Some(18), Some(9)]);
    }
}
