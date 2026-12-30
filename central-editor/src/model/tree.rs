//! The list by nation: every competition of the database and every file of the hub, each in its nation or confederation.

use super::project::{clubs, is_comp, Project, Status, CONTINENTS, WORLD};
use crate::hub::json::Json;
use crate::hub::lang::{pick, Lang};
use crate::hub::schema::words::{CONFEDERATIONS, TYPES};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Group {
    /// World and continental competitions, and the friendly ones.
    International,
    /// Nations with a file: the game sets their competitions up.
    Playable,
    /// The other nations of the database.
    Others,
}

#[derive(Clone, Debug)]
pub struct Row {
    /// The file; `None` for a competition of the database without one.
    pub key: Option<String>,
    /// The competition of the database.
    pub comp: Option<i32>,
    pub name: String,
    /// "League 1", "Cup": the type and the division.
    pub note: String,
    pub status: Option<Status>,
    pub may_turn_off: bool,
    pub on: bool,
    /// Off because this one, that it needs, is.
    pub without: Option<String>,
    pub changed: bool,
    /// A file whose competition the open database does not have.
    pub absent: bool,
    /// Lists the leagues first, from the top, then the cups.
    order: (u8, i64),
}

pub struct Branch {
    pub group: Group,
    pub title: String,
    /// What a search finds it by: a nation in the two languages.
    pub words: String,
    /// The nation's file.
    pub key: Option<String>,
    pub nation_id: Option<i32>,
    pub status: Option<Status>,
    pub changed: bool,
    pub rows: Vec<Row>,
}

/// A text without case and accents, for the searches.
pub fn fold(s: &str) -> String {
    s.to_lowercase().chars().map(|c| match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' | 'ą' => 'a',
        'é' | 'è' | 'ê' | 'ë' | 'ę' | 'ě' => 'e',
        'í' | 'ì' | 'î' | 'ï' | 'ı' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'ø' | 'ő' => 'o',
        'ú' | 'ù' | 'û' | 'ü' | 'ů' | 'ű' => 'u',
        'ç' | 'ć' | 'č' => 'c',
        'ñ' | 'ń' => 'n',
        'ş' | 'ś' | 'š' => 's',
        'ý' | 'ÿ' => 'y',
        'ž' | 'ź' | 'ż' => 'z',
        'ł' => 'l',
        'ğ' => 'g',
        c => c,
    }).collect()
}

/// The name of a word of a closed set; the word itself when it is not in it.
pub fn word<'a>(words: &[(&'a str, &'a str, &'a str)], w: &'a str, lang: Lang) -> &'a str {
    words.iter().find(|x| x.0 == w).map_or(w, |x| if lang == Lang::En { x.1 } else { x.2 })
}

/// The id of the competition a member names: alone, or as {"id", "if"}.
pub fn cited(v: &Json) -> Option<&str> {
    v.str().or(v.get("id").str())
}

/// The division of a league: the one its file says, or how many leagues are above it.
pub fn tier(p: &Project, file: &Json) -> Option<i64> {
    let above = |f: &Json| p.file(cited(f.at("rules.league_above"))?).filter(|up| up.at("identity.nation") == f.at("identity.nation"));
    let (mut n, mut up) = (1, above(file));
    while let Some(f) = up.filter(|_| n < 20) {
        (n, up) = (n + 1, above(f));
    }
    file.at("identity.tier").int().or_else(|| (n > 1 || !file.at("rules.league_below").is_null()).then_some(n))
}

fn row(p: &Project, key: &str, file: &Json, lang: Lang) -> Row {
    let entry = p.entry(key);
    // (a cup of clubs of several nations is one of the continental ones, whoever plays it)
    let kind = match file.at("class.type").str().unwrap_or("") {
        _ if file.at("rules.club_type").int() == Some(4) => "international",
        "cup" | "group_cup" if file.at("identity.nation").is_null() => "continental",
        kind => kind,
    };
    let state = file.at("identity.roles").arr().iter().any(|r| r.str() == Some("nation.state_league"));
    let tier = tier(p, file).filter(|_| kind == "league");
    let place = match kind {
        _ if state => 4,
        "league" => 0,
        "cup" | "group_cup" => 1,
        "super_cup" => 2,
        _ => 3,
    };
    let mut note = match kind {
        "group_cup" | "friendly_cup" => word(TYPES, "cup", lang),
        "friendly_league" => word(TYPES, "league", lang),
        "continental" => pick(lang, "Clubs", "Clubes"),
        "international" => pick(lang, "Nations", "Seleções"),
        _ => word(TYPES, kind, lang),
    }.to_string();
    if let (0, Some(t)) = (place, tier) {
        note = format!("{} {}", pick(lang, "Division", "Divisão"), t);
    } else if state {
        note = pick(lang, "State", "Estadual").to_string();
    }
    Row {
        key: Some(key.to_string()),
        comp: p.comp_id(key),
        name: p.name(key),
        note,
        status: entry.map(|e| e.status()),
        may_turn_off: p.may_turn_off(key),
        on: !p.is_off(key),
        without: p.without(key).map(|k| p.name(k)),
        changed: entry.is_some_and(|e| e.changed()),
        absent: p.is_absent(key),
        order: (place, tier.unwrap_or(99)),
    }
}

/// The branches, the international ones first, then the nations with a file and the others, by name.
pub fn tree(p: &Project, lang: Lang) -> Vec<Branch> {
    let mut nations: BTreeMap<String, Branch> = BTreeMap::new();
    let mut world: BTreeMap<usize, Branch> = BTreeMap::new();
    let mut others: BTreeMap<i32, Branch> = BTreeMap::new();
    let mut alone: BTreeMap<String, Branch> = BTreeMap::new();
    for (key, _) in p.files().filter(|(k, _)| k.starts_with("nation:")) {
        let e = p.entry(key);
        let title = p.name(key);
        let branch = Branch { group: Group::Playable, words: fold(&p.nation_words(&title)), title, key: Some(key.clone()), nation_id: p.nation_id(key), status: e.map(|e| e.status()), changed: e.is_some_and(|e| e.changed()), rows: Vec::new() };
        nations.insert(key.clone(), branch);
    }
    let of_world = |i: usize| Branch {
        group: Group::International,
        words: CONFEDERATIONS.get(i).map_or(String::new(), |c| fold(&format!("{} {}", c.1, c.2))),
        title: CONFEDERATIONS.get(i).map_or_else(|| p.name("nation:friendly"), |c| pick(lang, c.1, c.2).to_string()),
        key: None,
        nation_id: None,
        status: None,
        changed: false,
        rows: Vec::new(),
    };
    let other = |name: &str, id: Option<i32>| Branch {
        group: Group::Others,
        title: p.nation_name(name).to_string(),
        words: fold(&p.nation_words(name)),
        key: None,
        nation_id: id,
        status: None,
        changed: false,
        rows: Vec::new(),
    };
    let mut seen = BTreeSet::new();
    for (key, file) in p.files().filter(|(k, _)| is_comp(k)) {
        seen.extend(p.comp_id(key));
        let r = row(p, key, file, lang);
        let of_nation = file.at("identity.nation").str().and_then(|n| nations.get_mut(&format!("nation:{n}")));
        // of a nation without a file, as an imported one may be
        let nation = file.at("identity.nation").str().filter(|n| *n != "friendly");
        let row = p.db.as_ref().and_then(|db| db.comps.iter().find(|c| Some(c.id) == r.comp).and_then(|c| db.nations.iter().find(|n| n.id == c.nation)));
        match (of_nation, nation) {
            (Some(b), _) => b.rows.push(r),
            (None, Some(id)) => {
                let new = || other(row.map_or(id, |n| &n.name), row.map(|n| n.id));
                match row {
                    Some(n) => others.entry(n.id).or_insert_with(new).rows.push(r),
                    None => alone.entry(id.to_string()).or_insert_with(new).rows.push(r),
                }
            }
            _ => {
                let i = file.at("identity.confederation").str().and_then(|c| CONFEDERATIONS.iter().position(|x| x.0 == c)).unwrap_or(CONFEDERATIONS.len());
                world.entry(i).or_insert_with(|| of_world(i)).rows.push(r);
            }
        }
    }
    if let Some(db) = &p.db {
        let playable: BTreeMap<i32, String> = nations.iter().filter_map(|(k, b)| Some((b.nation_id?, k.clone()))).collect();
        for c in db.comps.iter().filter(|c| !seen.contains(&c.id) && !c.name.is_empty()) {
            let r = Row { key: None, comp: Some(c.id), name: c.name.clone(), note: pick(lang, "no file", "sem arquivo").to_string(), status: None, may_turn_off: false, on: true, without: None, changed: false, absent: false, order: (9, -c.reputation as i64) };
            if let Some(b) = playable.get(&c.nation).and_then(|k| nations.get_mut(k)) {
                b.rows.push(r);
            } else if let Some(n) = db.nations.iter().find(|n| n.id == c.nation) {
                others.entry(n.id).or_insert_with(|| other(&n.name, Some(n.id))).rows.push(r);
            } else {
                let place = |name: &str| CONTINENTS.iter().position(|x| *x == name);
                let i = db.continents.iter().find(|x| x.0 == c.continent).and_then(|x| place(&x.1)).unwrap_or(0);
                world.entry(i).or_insert_with(|| of_world(i)).rows.push(r);
            }
        }
        // and the ones it has only clubs of: any may be made playable
        let with_clubs: BTreeSet<i32> = clubs(db).map(|c| c.nation).collect();
        for n in db.nations.iter().filter(|n| with_clubs.contains(&n.id) && !n.name.is_empty() && !playable.contains_key(&n.id)) {
            others.entry(n.id).or_insert_with(|| other(&n.name, Some(n.id)));
        }
    }
    let general = p.entry(WORLD).filter(|e| e.now.is_some()).map(|e| Branch {
        title: p.name(WORLD),
        words: fold(&p.name(WORLD)),
        key: Some(WORLD.to_string()),
        status: Some(e.status()),
        changed: e.changed(),
        ..of_world(0)
    });
    let mut out: Vec<Branch> = world.into_values().chain(general).chain(nations.into_values()).chain(others.into_values()).chain(alone.into_values()).collect();
    for b in &mut out {
        b.rows.sort_by(|x, y| x.order.cmp(&y.order).then_with(|| fold(&x.name).cmp(&fold(&y.name))));
    }
    out[..].sort_by(|a, b| a.group.cmp(&b.group).then_with(|| if a.group == Group::International { std::cmp::Ordering::Equal } else { fold(&a.title).cmp(&fold(&b.title)) }));
    out
}

#[cfg(test)]
mod tests {
    use super::super::project::tests::Folder;
    use super::super::wizard::tests::with_database;
    use super::*;

    /// The two the game makes without a row of the database are not missing in one, and have a name.
    #[test]
    fn the_friendly_ones() {
        let mut p = with_database(&Folder::new("friendly"));
        for (lang, title, names) in [(Lang::En, "Friendly competitions", ["Friendly cup", "Friendly league"]), (Lang::Pt, "Competições amistosas", ["Copa amistosa", "Liga amistosa"])] {
            p.lang = lang;
            let t = tree(&p, lang);
            let rows = &t.iter().find(|b| b.title == title).unwrap().rows;
            assert_eq!(rows.iter().map(|r| (r.name.as_str(), r.absent)).collect::<Vec<_>>(), names.map(|n| (n, false)));
        }
    }

    /// A competition of a nation without a file is in its nation, not among the friendly ones.
    #[test]
    fn of_a_nation_without_a_file() {
        let mut p = with_database(&Folder::new("alone"));
        for (id, nation, name) in [("aut_cup", "aut", "Austrian Cup"), ("uru_cup", "uru", "Uruguayan Cup")] {
            let file = format!(r#"{{"kind": "competition", "id": "{id}", "identity": {{"db": "{name}", "nation": "{nation}"}}}}"#);
            p.change(vec![(id.to_string(), Json::parse(&file).ok())], None, "");
        }
        let t = tree(&p, Lang::En);
        let of = |key: &str| t.iter().find(|b| b.rows.iter().any(|r| r.key.as_deref() == Some(key))).map(|b| (b.title.as_str(), b.group));
        assert_eq!((of("aut_cup"), of("uru_cup")), (Some(("Austria", Group::Others)), Some(("uru", Group::Others))));
    }

    /// A nation the database has only clubs of is in the list, named in the language of the screen and found by its two names.
    #[test]
    fn every_nation_with_clubs() {
        let mut p = with_database(&Folder::new("nations"));
        p.db.as_mut().unwrap().comps.retain(|c| c.name != "Austrian Cup");
        p.nations = BTreeMap::from(["austria", "aut"].map(|k| (k.to_string(), ["Austria", "Áustria"].map(str::to_string))));
        for (lang, title) in [(Lang::En, "Austria"), (Lang::Pt, "Áustria")] {
            p.lang = lang;
            let t = tree(&p, lang);
            let b = t.iter().find(|b| b.group == Group::Others).unwrap();
            assert_eq!((b.title.as_str(), b.rows.len(), b.nation_id), (title, 0, Some(2)));
            assert!(b.words.contains("austria") && p.name("nation:aut") == title);
        }
    }

    #[test]
    fn the_library_by_nation() {
        let p = Project::new();
        let t = tree(&p, Lang::En);
        assert_eq!(t.iter().filter(|b| b.group == Group::Playable).count(), 27);
        assert_eq!(t[0].title, "FIFA (world)");
        let eng = t.iter().find(|b| b.key.as_deref() == Some("nation:eng")).unwrap();
        assert_eq!(eng.title, "England");
        assert_eq!(eng.rows.iter().take(3).map(|r| r.note.as_str()).collect::<Vec<_>>(), ["Division 1", "Division 2", "Division 3"]);
        let of_files = p.files().filter(|(k, _)| is_comp(k)).count();
        assert_eq!(t.iter().map(|b| b.rows.len()).sum::<usize>(), of_files);
        assert_eq!(fold("Peñarol São Łódź"), "penarol sao lodz");
        let fra = t.iter().find(|b| b.key.as_deref() == Some("nation:fra")).unwrap();
        assert_eq!(fra.rows.iter().take(4).map(|r| (r.key.as_deref().unwrap(), r.note.as_str())).collect::<Vec<_>>(),
            [("fra_first", "Division 1"), ("fra_second", "Division 2"), ("fra_third", "Division 3"), ("fra_cfa", "League")]);
        let state = t.iter().flat_map(|b| &b.rows).find(|r| r.key.as_deref() == Some("bra_reg_rio")).unwrap();
        assert!(state.may_turn_off && state.on && state.note == "State");
        let of = |key: &str| t.iter().flat_map(|b| &b.rows).find(|r| r.key.as_deref() == Some(key)).map(|r| r.note.clone());
        assert_eq!((of("uefa_cup").as_deref(), of("conmebol_libertadores").as_deref(), of("eng_fa_cup").as_deref()), (Some("Clubs"), Some("Clubs"), Some("Cup")));
        assert_eq!((of("fifa_world_cup").as_deref(), of("uefa_euro").as_deref()), (Some("Nations"), Some("Nations")));
    }
}
