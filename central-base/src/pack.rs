//! Packs, the hub's files to be shared (docs/COMPETITION_FILES.md, sections 2 and 11), and the clubs the
//! files cite.
//!
//! A club's ID is its place in one database and changes in the next: a pack leaves with the ID and the name of the
//! database it was made on, and on the way in each club is looked for in the importer's.
use crate::country;
use crate::database::{folded, say, Database};
use crate::json::{object, Json};
use crate::lang::Lang;
use crate::library::LIBRARY;
use crate::season::{changes, overlay};
use crate::validate::{Finding, Level};
use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap};
use std::sync::OnceLock;

/// The original library's file of a key; what a competition has as its nation, by the word (`country`).
pub fn original(key: &str) -> Option<&'static Json> {
    static FILES: OnceLock<HashMap<&str, Json>> = OnceLock::new();
    let read = || {
        let mut files: HashMap<&str, Json> = LIBRARY.iter().filter_map(|f| Some((f.0, Json::parse(f.1).ok()?))).collect();
        let nations: HashMap<String, Json> = files.iter().filter(|f| f.0.starts_with("nation:")).map(|(k, f)| (k.to_string(), f.clone())).collect();
        for f in files.values_mut() {
            if let Some(nation) = country::nation_of(f).and_then(|n| nations.get(&n)) {
                country::worded(f, nation);
            }
        }
        files
    };
    FILES.get_or_init(read).get(key)
}

/// The competitions of the original's that one engine plays together: the finals and the qualifying ones, which give them their teams
/// and which the game's code of the finals starts again.
pub const FAMILIES: [&[&str]; 2] = [
    &["fifa_world_cup", "fifa_wcq_europe", "fifa_wcq_south_america", "fifa_wcq_africa", "fifa_wcq_asia", "fifa_wcq_concacaf", "fifa_wcq_oceania"],
    &["uefa_euro", "uefa_euro_qualifying"],
];

/// Whether the player may leave a competition out. Of the original's, only its own file says it: the rest of the game rests on
/// the others. A new competition says it itself.
pub fn optional(key: &str, doc: &Json) -> bool {
    original(key).unwrap_or(doc).get("optional").bool() == Some(true)
}

/// The competitions one is not held without (`needs`). The game's code of one of the original's counts on what its own file says; one
/// that the hub plays (`"engine": "data"`), and a new one, says it itself: with other entrants, the list of the library is not its own.
pub fn needs<'a>(key: &str, doc: &'a Json) -> &'a [Json] {
    let Some(was) = original(key) else { return doc.get("needs").arr() };
    let same = |member: &str| doc.get(member) == was.get(member);
    match doc.get("engine").str() == Some("data") {
        true if same("needs") && !same("entrants") => &[],
        true => doc.get("needs").arr(),
        false => was.get("needs").arr(),
    }
}

/// The first table of a league and the ones side by side with it from the first day.
pub fn tables(file: &Json) -> i64 {
    // the Polish one is of two groups that its code makes
    if file.get("id").str() == Some("pol_first") {
        return 2;
    }
    let beside = |s: &&Json| s.get("type").str() == Some("league") && s.get("phase").int() == Some(0) && s.get("rounds_from_main").is_null();
    1 + file.get("stages").arr().iter().filter(beside).count() as i64
}

/// Whether a league has other numbers of clubs than the original game's, or is not of it: the game's code of a cup takes so
/// many clubs of each division, and has none to spare (Denmark's stops without its 92, Croatia's writes past its 48).
pub fn of_another_size(key: &str, doc: &Json) -> bool {
    // by year too; a change by year of something else, or written in both files, is no other size
    let sizes = |f: &Json| -> BTreeSet<String> {
        std::iter::once(f).chain(f.get("variants").arr()).filter(|v| v.at("table.clubs").int().is_some())
            .map(|v| ["table.clubs", "from", "until", "when"].map(|k| v.at(k).text()).join(" ")).collect()
    };
    doc.at("class.type").str() == Some("league") && original(key).is_none_or(|was| sizes(was) != sizes(doc) || tables(was) != tables(doc))
}

/// What makes one draw of a cup in sections, which only the game's code plays: its last stage, for all who enter.
pub fn in_one_draw(cup: &Json) -> Option<Json> {
    let mut last = cup.get("stages").arr().last().filter(|_| !cup.at("class.modes.sections").is_null())?.clone();
    last.set("stage", -1i64);
    Some(object([("constructor", object([("stages", 0i64.into())])), ("table", object([("clubs", last.at("rounds.0.teams.0").clone())])),
        ("stages", vec![last].into()), ("class", object([("type", cup.at("class.type").clone()), ("modes", Json::Null)]))]))
}

/// Whether the hub plays a cup when a league of its country is of another size: not the ones whose clubs only the game's code
/// finds (and it finds them in leagues of other sizes too), nor the trophy of two sections, which the hub does not play.
pub fn goes_with_the_leagues(key: &str, doc: &Json) -> bool {
    const BY_CODE: [&str; 7] = ["eng_fa_cup", "eng_auto_cup", "ita_cup", "ita_c_cup", "bra_cup", "bra_champ_cup", "usa_mls_all_stars"];
    matches!(doc.at("class.type").str(), Some("cup" | "super_cup" | "group_cup")) && doc.at("identity.nation").str().is_some() && !BY_CODE.contains(&key) && !doc.get("entrants").arr().is_empty()
}

/// A file as the game takes it: over the original library's, of which it may hold only what it changes.
pub fn whole(doc: &Json) -> Cow<'_, Json> {
    match key_of(doc).and_then(|k| original(&k)) {
        Some(o) if o != doc => Cow::Owned(overlay(o, doc)),
        _ => Cow::Borrowed(doc),
    }
}

/// The player's file over the one made for the database (`fit::fit`), when it says nothing of what that one changes: it was made for
/// the original's numbers of clubs, or for another database, and alone it would have the league of the original in this one. One
/// that says some of it holds alone, but for the ladder (`turnover`), which is of the divisions the database has.
pub fn over_made(made: &Json, mine: &Json) -> Option<Json> {
    let was = original(&key_of(mine)?)?;
    let (whole, asked) = (overlay(was, mine), overlay(was, made));
    // the original's exceptions give way to what a file gives, and are not said by it
    let said = |p: &str| !["variants", "by_club_count"].contains(&p) || mine.has(p);
    let given: Vec<String> = changes(was, &whole).into_iter().filter(|p| said(p)).collect();
    if changes(was, &asked).iter().any(|p| said(p) && whole.at(p) != was.at(p)) {
        let mut out = mine.clone();
        for (member, v) in made.get("turnover").members().iter().filter(|m| mine.get("turnover").find(&m.0).is_none()) {
            out.set(&format!("turnover.{member}"), v.clone());
        }
        return (out != *mine).then_some(out);
    }
    let mut out = made.clone();
    given.iter().for_each(|p| _ = out.set(p, whole.at(p).clone()));
    Some(out)
}

/// What says which club a citation is of; its other members are of the citation.
pub(crate) const CLUB_NAMES: [&str; 4] = ["id", "name", "aliases", "db"];

/// A club cited by a file.
pub struct ClubRef<'a> {
    pub path: String,
    /// The name and the aliases, in the order they are looked for.
    pub names: Vec<&'a str>,
    pub id: Option<i64>,
    pub guest: bool,
}

/// Every club a file cites: those of the lists named "clubs", "tradition" and "derbies" (a name, {"id", "name"...},
/// {"club": ...} or {"db": name}; a derby is a pair of them), the pairs of a country's second teams, and the ones of a points
/// deduction, of those who join a league and of the seasons before the career.
pub fn club_refs(doc: &Json) -> Vec<ClubRef<'_>> {
    fn cited<'a>(path: String, v: &'a Json, guest: bool, out: &mut Vec<ClubRef<'a>>) {
        let names = [v, v.get("name"), v.get("db")].into_iter().chain(v.get("aliases").arr()).filter_map(|n| n.str()).filter(|n| !n.is_empty()).collect();
        out.push(ClubRef { path, names, id: v.get("id").int(), guest: guest || v.get("guest").bool() == Some(true) });
    }
    fn list<'a>(items: &'a [Json], path: &str, out: &mut Vec<ClubRef<'a>>) {
        for (i, item) in items.iter().enumerate() {
            let here = format!("{path}.{i}");
            match (item, item.get("club")) {
                (Json::Arr(pair), _) => list(pair, &here, out),
                (_, club @ (Json::Str(_) | Json::Obj(_))) => cited(here + ".club", club, item.get("guest").bool() == Some(true), out),
                _ if item.str().is_some() || ["name", "id", "db"].iter().any(|k| item.has(k)) => cited(here, item, false, out),
                _ => {}
            }
        }
    }
    fn walk<'a>(v: &'a Json, path: &str, out: &mut Vec<ClubRef<'a>>) {
        let at = |k: &str| if path.is_empty() { k.to_string() } else { format!("{path}.{k}") };
        match v {
            Json::Obj(m) => for (k, x) in m {
                match x {
                    Json::Arr(items) if matches!(k.as_str(), "clubs" | "tradition" | "derbies") || k == "pairs" && path == "b_teams" => list(items, &at(k), out),
                    Json::Arr(items) if matches!(k.as_str(), "deductions" | "joins") || k == "before" && path.ends_with("modes_params.averages") => for (i, item) in items.iter().enumerate() {
                        if item.has("club") {
                            cited(at(&format!("{k}.{i}.club")), item.get("club"), false, out);
                        }
                    },
                    _ => walk(x, &at(k), out),
                }
            },
            Json::Arr(items) => for (i, x) in items.iter().enumerate() {
                walk(x, &at(&i.to_string()), out);
            },
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(doc, "", &mut out);
    out
}

/// The continent of each confederation: by its name in English, else by a nation of it, whose name is much the same in the
/// languages a database comes in.
pub(crate) const CONTINENT_OF: [(&str, &str, &str); 6] = [("uefa", "europe", "portugal"), ("conmebol", "south america", "argentina"), ("concacaf", "north america", "jamaica"),
    ("afc", "asia", "nepal"), ("caf", "africa", "angola"), ("ofc", "oceania", "fiji")];

/// The names a database may have for the competition or the nation of a file, in the order they are looked for.
pub fn names(doc: &Json) -> impl Iterator<Item = &str> + '_ {
    [doc.at("identity.db")].into_iter().chain(doc.at("identity.db_aliases").arr()).filter_map(|n| n.str()).filter(|n| !n.is_empty())
}

/// Whether the clubs of a competition are the ones of its nation.
pub fn national(doc: &Json) -> bool {
    matches!(doc.at("class.type").str(), Some("league" | "cup" | "group_cup" | "super_cup")) && (doc.at("identity.nation").str().is_some() || doc.at("identity.confederation").str().is_none_or(str::is_empty))
}

/// Where the clubs of a file have to be from, as IDs of a database: the nation of a national competition (or of a nation's
/// file) and the continent of a continental one. `nation` is the file of the competition's nation, `Null` for none.
pub fn home(doc: &Json, nation: &Json, db: &Database) -> (Option<i32>, Option<i32>) {
    let of = if doc.get("kind").str() == Some("nation") { doc } else if national(doc) { nation } else { &Json::Null };
    let by_name = |c: &str| db.continents.iter().find(|x| x.1.eq_ignore_ascii_case(c)).map(|x| x.0);
    let continent = CONTINENT_OF.iter().find(|c| Some(c.0) == doc.at("identity.confederation").str());
    (
        names(of).find_map(|n| db.nation(n)).map(|n| n.id),
        continent.and_then(|c| by_name(c.1).or_else(|| db.nation(c.2).map(|n| n.continent).filter(|c| *c >= 0))),
    )
}

/// The key of a file the game takes: its id, `nation:<id>` for a nation; `world` only when its library has that file.
pub fn key_of(doc: &Json) -> Option<String> {
    let id = doc.get("id").str().filter(|i| !i.is_empty())?;
    match doc.get("kind").str()? {
        "competition" if id != "world" => Some(id.to_string()),
        "nation" => Some(format!("nation:{id}")),
        "world" => original("world").map(|_| "world".to_string()),
        _ => None,
    }
}

/// The club an error is about, when all that is wrong is that the database does not have it for the file: the game takes the
/// file and goes without the club, so a file is good for any database. Every other error leaves its file out of the career.
pub fn absent(f: &Finding, files: &[(String, &Json)], db: Option<&Database>) -> Option<String> {
    let db = db.filter(|_| f.level == Level::Error)?;
    let doc = whole(files.iter().find(|x| x.0 == f.file)?.1);
    let club = club_refs(&doc).into_iter().find(|r| r.path == f.path && !r.names.is_empty())?;
    let own = home(&doc, &nation_of(&doc, &files.iter().map(|x| x.1).collect::<Vec<_>>()), db).0;
    // a club of some country, and one that only the name finds is of the file's own
    let held = db.find_club(club.id, &club.names, own, None).is_some_and(|f| f.club.nation >= 0 && (f.by_id || own.is_none_or(|n| n == f.club.nation)));
    (!held).then(|| club.names[0].to_string())
}

/// Why the game takes nothing of a file of the folder, or of one in a pack; `None` for one it reads, right or wrong.
pub fn refused(doc: &Json, lang: Lang) -> Option<String> {
    if doc.get("kind").str() != Some("pack") {
        return one(doc, lang).err();
    }
    // of a pack of an older version, each of its files says its own
    let old = doc.get("version").int().is_none_or(|v| v <= 2);
    if old { header(&object([("format", doc.get("format").clone())]), lang) } else { header(doc, lang) }.err()
}

/// The key of a competition's or a nation's file the hub reads, or why it does not.
fn one(doc: &Json, lang: Lang) -> Result<String, String> {
    header(doc, lang)?;
    let key = key_of(doc).ok_or_else(|| say!(lang, "This is not a competition or a nation with an id.", "Isto não é uma competição nem um país com um id."))?;
    if !valid_id(doc.get("id").str().unwrap_or("")) {
        return Err(say!(lang, "\"{key}\" is not an id: only small letters, digits and \"_\".", "\"{key}\" não é um id: só letras minúsculas, números e \"_\".", key = key));
    }
    Ok(key)
}

/// A club to be chosen by the person: the database does not have it, or has several of its name.
#[derive(Clone, Debug, PartialEq)]
pub struct Unresolved {
    pub file: String,
    pub path: String,
    pub name: String,
    pub id: Option<i32>,
}

/// Writes the database's ID and name into the clubs a file cites, the name it had kept among the aliases; the clubs of a
/// pack are those of its files and of its options, and its list of them is made again. The ones the database does not have,
/// or has several of by that name, stay as they are and are returned. `files` are the ones that go with it (its nation may
/// be there).
pub fn write_ids(doc: &mut Json, files: &[&Json], db: &Database) -> Vec<Unresolved> {
    let place = |of: &Json, files: &[&Json]| {
        let of = whole(of);
        home(&of, &nation_of(&of, files), db)
    };
    if doc.get("kind").str() != Some("pack") {
        let (from, file) = (place(doc, files), key_of(doc).unwrap_or_default());
        return write_clubs(doc, from, db, &file, "");
    }
    let own = doc.get("files").arr().to_vec();
    let all: Vec<&Json> = own.iter().chain(files.iter().copied()).collect();
    let mut missing = Vec::new();
    for i in 0..own.len() {
        missing.extend(doc.at_mut(&format!("files.{i}")).map_or(Vec::new(), |f| write_ids(f, &all, db)));
    }
    let id = doc.get("id").str().unwrap_or_default().to_string();
    for i in 0..doc.get("presets").arr().len() {
        let at = format!("presets.{i}");
        // its clubs are the ones of the first competition it is for
        let target = doc.at(&at).at("targets.0").str().unwrap_or_default().to_string();
        let of = all.iter().copied().find(|f| key_of(f).as_ref() == Some(&target)).or_else(|| original(&target)).unwrap_or(&Json::Null);
        missing.extend(doc.at_mut(&at).map_or(Vec::new(), |p| write_clubs(p, place(of, &all), db, &id, &format!("{at}."))));
    }
    let cited = club_refs(doc).into_iter().filter(|r| !r.path.starts_with("clubs."));
    let mut ids: Vec<i32> = cited.filter_map(|r| db.find_club(r.id, &r.names, None, None)).filter(|f| f.by_id).map(|f| f.club.id).collect();
    ids.sort_unstable();
    ids.dedup();
    let clubs: Vec<Json> = ids.iter().filter_map(|i| db.club(*i)).map(|c| object([("id", Json::from(c.id as i64)), ("name", c.name.as_str().into())])).collect();
    if !clubs.is_empty() || doc.has("clubs") {
        doc.set("clubs", clubs);
    }
    missing
}

/// `write_ids` of the clubs from one place; `at` goes before the path of the ones that stay.
fn write_clubs(doc: &mut Json, (nation, continent): (Option<i32>, Option<i32>), db: &Database, file: &str, at: &str) -> Vec<Unresolved> {
    let (mut written, mut missing) = (Vec::new(), Vec::new());
    // (of a competition of youth teams, the club each name is of is looked for in every database, and one there is not is made)
    for r in if crate::teams::youth(doc) { Vec::new() } else { club_refs(doc) } {
        let Some(found) = db.find_club(r.id, &r.names, nation, continent).filter(|f| f.by_id || f.same_name == 1) else {
            let name = r.names.iter().find(|n| !db.clubs_named(n).is_empty()).or(r.names.first()).map_or(String::new(), |n| n.to_string());
            missing.push(Unresolved { file: file.to_string(), path: format!("{at}{}", r.path), name, id: r.id.and_then(|i| i32::try_from(i).ok()) });
            continue;
        };
        let own = &found.club.name;
        if found.by_id && r.names[0] == own {
            continue;
        }
        let others: Vec<Json> = r.names.iter().filter(|n| folded(n) != folded(own)).map(|n| Json::from(*n)).collect();
        let mut new = vec![("id".to_string(), Json::from(found.club.id as i64)), ("name".to_string(), own.as_str().into())];
        if !others.is_empty() {
            new.push(("aliases".to_string(), others.into()));
        }
        new.extend(doc.at(&r.path).members().iter().filter(|m| !CLUB_NAMES.contains(&m.0.as_str())).cloned());
        written.push((r.path, Json::Obj(new)));
    }
    for (path, club) in written {
        doc.set(&path, club);
    }
    missing
}

/// The file of a competition's nation: the one among `files`, else the original library's.
fn nation_of(doc: &Json, files: &[&Json]) -> Json {
    let Some(id) = doc.at("identity.nation").str() else { return Json::Null };
    let key = format!("nation:{id}");
    match files.iter().find(|f| key_of(f).as_ref() == Some(&key)) {
        Some(f) => whole(f).into_owned(),
        None => original(&key).cloned().unwrap_or(Json::Null),
    }
}

/// Files as a pack, named by the era it shows ("Modern England"); with a database, the clubs leave with its IDs and names.
pub fn export(label: &str, era: &str, files: &[&Json], db: Option<&Database>) -> Json {
    let mut pack = object([
        ("format", "cm0102-central".into()),
        ("version", 2i64.into()),
        ("kind", "pack".into()),
        ("id", id_from(label).into()),
        ("label", label.into()),
        ("era", era.into()),
        ("files", files.iter().map(|f| (*f).clone()).collect::<Vec<_>>().into()),
        ("inactive", Vec::new().into()),
        ("presets", Vec::new().into()),
        ("clubs", Vec::new().into()),
    ]);
    if let Some(db) = db {
        write_ids(&mut pack, &[], db);
    }
    pack
}

/// The id a name gives: small letters without their accents, digits and "_"; "pack" for one without any of them.
pub fn id_from(label: &str) -> String {
    const PLAIN: [(&str, &str); 19] = [("áàâãäåāăą", "a"), ("æ", "ae"), ("çćč", "c"), ("ďđð", "d"), ("éèêëēėęě", "e"), ("ğ", "g"), ("íìîïīįı", "i"), ("ľĺł", "l"),
        ("ñńň", "n"), ("óòôõöøōő", "o"), ("œ", "oe"), ("řŕ", "r"), ("śşšș", "s"), ("ß", "ss"), ("ťţț", "t"), ("þ", "th"), ("úùûüūůűų", "u"), ("ýÿ", "y"), ("źżž", "z")];
    let mut id = String::new();
    // a letter in lower case may come in two pieces: the accent alone goes
    for c in label.to_lowercase().chars().filter(|c| !('\u{300}'..='\u{36f}').contains(c)) {
        match PLAIN.iter().find(|p| p.0.contains(c)) {
            _ if c.is_ascii_alphanumeric() => id.push(c),
            Some((_, plain)) => id.push_str(plain),
            None if id.ends_with('_') => {}
            None => id.push('_'),
        }
    }
    let id = id.trim_matches('_');
    if id.is_empty() { "pack".to_string() } else { id.to_string() }
}

/// Whether a pack has something besides its files: what it turns off, the options of the game it needs, the ready-made ones.
pub fn has_more(pack: &Json) -> bool {
    ["inactive", "options", "presets"].iter().any(|k| !pack.get(k).arr().is_empty() || !pack.get(k).members().is_empty())
}

/// The files of a pack (or a single competition or nation) by key, with the clubs' IDs in the importer's database, and
/// the clubs to be chosen by the person.
pub fn import(pack: &Json, db: Option<&Database>) -> Result<(Vec<(String, Json)>, Vec<Unresolved>), String> {
    import_in(pack, db, Lang::En)
}

/// `import`, with the error in the asked language.
pub fn import_in(pack: &Json, db: Option<&Database>, lang: Lang) -> Result<(Vec<(String, Json)>, Vec<Unresolved>), String> {
    header(pack, lang)?;
    let is_pack = pack.get("kind").str() == Some("pack");
    let files: Vec<&Json> = if is_pack { pack.get("files").arr().iter().collect() } else { vec![pack] };
    if files.is_empty() && !has_more(pack) {
        return Err(say!(lang, "The pack is empty: it has no files, turns nothing off and brings no options.", "O pacote está vazio: não tem arquivos, não desliga nada e não traz opções."));
    }
    let (mut out, mut missing): (Vec<(String, Json)>, Vec<Unresolved>) = (Vec::new(), Vec::new());
    for (i, f) in files.iter().enumerate() {
        let key = one(f, lang).map_err(|why| if is_pack { format!("files.{i}: {why}") } else { why })?;
        if out.iter().any(|x| x.0 == key) {
            return Err(say!(lang, "The pack has \"{key}\" twice.", "O pacote tem \"{key}\" duas vezes.", key = key));
        }
        let mut doc = (*f).clone();
        if let Some(db) = db {
            missing.extend(write_ids(&mut doc, &files, db));
        }
        out.push((key, doc));
    }
    Ok((out, missing))
}

/// Whether a text can be the id of a file (it is written with that name).
pub fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// What makes a file unreadable: not of the hub, or of another version (without one it is of version 2, as in the game).
pub(crate) fn header(doc: &Json, lang: Lang) -> Result<(), String> {
    if doc.get("format").str() != Some("cm0102-central") {
        return Err(say!(lang, "This is not a file of the competition hub: it does not say \"format\": \"cm0102-central\".",
            "Este não é um arquivo da central de competições: ele não diz \"format\": \"cm0102-central\"."));
    }
    match doc.get("version") {
        Json::Null => Ok(()),
        v if v.int() == Some(2) => Ok(()),
        v if v.int() == Some(1) => Err(say!(lang, "The file is of version 1 of the format, with other member names: it has to be converted to version 2.",
            "O arquivo é da versão 1 do formato, com outros nomes de campos: ele precisa ser convertido para a versão 2.")),
        _ => Err(say!(lang, "The file is of another version of the format: this program reads version 2.",
            "O arquivo é de outra versão do formato: este programa lê a versão 2.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::tests::{folder, record, CLUBS};

    fn cup() -> Json {
        Json::parse(r#"{"format": "cm0102-central", "version": 2, "kind": "competition", "id": "bra_cup", "identity": {"db": "Série A", "nation": "bra"},
            "class": {"type": "cup"}, "table": {"clubs": 4},
            "entrants": [{"clubs": ["santos fc", {"name": "Tricolor", "aliases": ["Grêmio FC"], "slot": 3}, {"id": 2, "name": "Nacional"},
                {"club": "Nacional"}, {"club": {"name": "Leeds United"}, "guest": true}, {"name": "Nobody"}]}],
            "groups": {"derbies": [["Santos FC", "Nacional"]], "tradition": [{"db": "Grêmio FC"}]},
            "variants": [{"from": 2002, "deductions": [{"club": "Santos FC", "points": -3}]}]}"#).unwrap()
    }

    /// The clubs of the turnover, of the points and of the second teams.
    #[test]
    fn the_clubs_of_the_other_lists() {
        let refs = |text: &str| club_refs(&Json::parse(text).unwrap()).into_iter().map(|r| format!("{} {}", r.path, r.names[0])).collect::<Vec<_>>();
        assert_eq!(refs(r#"{"b_teams": {"pairs": [["A", {"name": "A II", "aliases": ["A 2"]}]]}}"#), ["b_teams.pairs.0.0 A", "b_teams.pairs.0.1 A II"]);
        assert_eq!(refs(r#"{"turnover": {"joins": [{"club": "B", "in": 2003}]}, "modes_params": {"averages": {"before": [{"club": {"name": "C"}, "points": [1], "games": [1]}]}},
            "stages": [{"deductions": [{"club": "D", "points": -3}]}]}"#), ["turnover.joins.0.club B", "modes_params.averages.before.0.club C", "stages.0.deductions.0.club D"]);
    }

    #[test]
    fn the_clubs_of_a_file() {
        let doc = cup();
        let refs: Vec<_> = club_refs(&doc).into_iter().map(|r| (r.path, r.names.join("|"), r.id, r.guest)).collect();
        let r = |p: &str, n: &str, id, guest| (p.to_string(), n.to_string(), id, guest);
        assert_eq!(refs, [r("entrants.0.clubs.0", "santos fc", None, false), r("entrants.0.clubs.1", "Tricolor|Grêmio FC", None, false),
            r("entrants.0.clubs.2", "Nacional", Some(2), false), r("entrants.0.clubs.3.club", "Nacional", None, false),
            r("entrants.0.clubs.4.club", "Leeds United", None, true), r("entrants.0.clubs.5", "Nobody", None, false),
            r("groups.derbies.0.0", "Santos FC", None, false), r("groups.derbies.0.1", "Nacional", None, false), r("groups.tradition.0", "Grêmio FC", None, false),
            r("variants.0.deductions.0.club", "Santos FC", None, false)]);
    }

    /// Out of one database and into the same one, then into another where the clubs have other IDs and one is missing.
    #[test]
    fn out_and_in() {
        let here = folder("pack_here", CLUBS);
        let db = Database::open(&here.0).unwrap();
        let mut file = cup();
        file.remove("entrants.0.clubs.5");
        let pack = export("Modern Brazil", "2026", &[&file], Some(&db));
        assert_eq!((pack.get("id").str(), pack.get("era").str(), pack.at("files.0.entrants.0.clubs").arr().len()), (Some("modern_brazil"), Some("2026"), 5));
        assert_eq!(pack.at("files.0.entrants.0.clubs.1"), &Json::parse(r#"{"id": 0, "name": "Grêmio FC", "aliases": ["Tricolor"], "slot": 3}"#).unwrap());
        assert_eq!(pack.at("files.0.variants.0.deductions.0.club"), &Json::parse(r#"{"id": 1, "name": "Santos FC"}"#).unwrap());
        assert_eq!(pack.at("files.0.groups"), &Json::parse(r#"{"derbies": [[{"id": 1, "name": "Santos FC"}, {"id": 2, "name": "Nacional"}]], "tradition": [{"id": 0, "name": "Grêmio FC"}]}"#).unwrap());
        assert_eq!(pack.get("clubs").arr().iter().map(|c| c.get("id").int().unwrap()).collect::<Vec<_>>(), [0, 1, 2, 5]);
        let (files, missing) = import(&Json::parse(&pack.text()).unwrap(), Some(&db)).unwrap();
        assert_eq!((files.len(), files[0].0.as_str(), missing.len()), (1, "bra_cup", 0));
        assert_eq!(&files[0].1, pack.at("files.0"), "the file as it left");
        assert_eq!(export("Modern Brazil", "2026", &[&files[0].1], Some(&db)), pack, "and out again");

        let there = folder("pack_there", [b"Leeds United", b"Gr\xeamio FC", b"Santos FC", b"Other", b"Nacional", b"Club"]);
        let db = Database::open(&there.0).unwrap();
        let (files, missing) = import(&pack, Some(&db)).unwrap();
        let ids: Vec<_> = club_refs(&files[0].1).iter().map(|r| r.id).collect();
        assert_eq!(ids, [Some(2), Some(1), Some(4), Some(4), Some(0), Some(2), Some(4), Some(1), Some(2)]);
        assert!(missing.is_empty());
        let mut lost = pack.clone();
        lost.set("files.0.entrants.0.clubs.0", object([("id", 1i64.into()), ("name", "Nowhere FC".into())]));
        let (files, missing) = import(&lost, Some(&db)).unwrap();
        assert_eq!(missing, [Unresolved { file: "bra_cup".into(), path: "entrants.0.clubs.0".into(), name: "Nowhere FC".into(), id: Some(1) }]);
        assert_eq!(files[0].1.at("entrants.0.clubs.0"), lost.at("files.0.entrants.0.clubs.0"), "left for the person");
    }

    /// A name of two clubs of the nation is for the person to choose, and stays; the ID says which of them it is.
    #[test]
    fn a_name_of_several_clubs() {
        let here = folder("pack_several", [b"Nacional", b"Santos FC", b"Nacional", b"Club", b"Nacional", b"Leeds United"]);
        let db = Database::open(&here.0).unwrap();
        let file = |club: &str| {
            Json::parse(&format!(r#"{{"format": "cm0102-central", "version": 2, "kind": "competition", "id": "bra_x", "identity": {{"nation": "bra"}}, "class": {{"type": "cup"}},
                "entrants": [{{"clubs": [{club}, {{"id": 1, "name": "Peixe", "aliases": ["santos fc"]}}]}}]}}"#)).unwrap()
        };
        let mut doc = file(r#""Nacional""#);
        assert_eq!(write_ids(&mut doc, &[], &db), [Unresolved { file: "bra_x".into(), path: "entrants.0.clubs.0".into(), name: "Nacional".into(), id: None }]);
        assert_eq!(doc.at("entrants.0.clubs"), &Json::parse(r#"["Nacional", {"id": 1, "name": "Santos FC", "aliases": ["Peixe"]}]"#).unwrap());
        let mut doc = file(r#"{"id": 2, "name": "Nacional"}"#);
        assert!(write_ids(&mut doc, &[], &db).is_empty() && doc.at("entrants.0.clubs.0.id").int() == Some(2));
    }

    /// The options a pack brings have clubs too, and the list of a pack's clubs is of the database the IDs are of.
    #[test]
    fn the_options_and_the_list_of_a_pack() {
        let here = folder("pack_options", CLUBS);
        let db = Database::open(&here.0).unwrap();
        let mut pack = export("p", "2026", &[], Some(&db));
        pack.set("presets", Json::parse(r#"[{"label": "x", "name": "x", "targets": ["eng_charity"], "patch": {"entrants": [{"clubs": ["Nacional", "Nobody"]}]}}]"#).unwrap());
        pack.set("clubs", Json::parse(r#"[{"id": 1, "name": "Of another database"}]"#).unwrap());
        assert_eq!(write_ids(&mut pack, &[], &db), [Unresolved { file: "p".into(), path: "presets.0.patch.entrants.0.clubs.1".into(), name: "Nobody".into(), id: None }]);
        assert_eq!(pack.at("presets.0.patch.entrants.0.clubs.0"), &Json::parse(r#"{"id": 4, "name": "Nacional"}"#).unwrap(), "the one of the option's nation");
        assert_eq!(pack.get("clubs"), &Json::parse(r#"[{"id": 4, "name": "Nacional"}]"#).unwrap());
    }

    /// What the game takes of the folder: a club the database lacks is the only error a file goes in with.
    #[test]
    fn what_the_game_takes() {
        let here = folder("pack_taken", CLUBS);
        let db = Database::open(&here.0).unwrap();
        let doc = cup();
        let files = [("bra_cup".to_string(), &doc)];
        let of = |level, path: &str| absent(&Finding { level, file: "bra_cup".into(), path: path.into(), message: String::new() }, &files, Some(&db));
        assert_eq!(of(Level::Error, "entrants.0.clubs.5").as_deref(), Some("Nobody"));
        assert_eq!((of(Level::Warning, "entrants.0.clubs.5"), of(Level::Error, "entrants.0.clubs.0"), of(Level::Error, "identity.db")), (None, None, None));
        let taken = |text: &str| refused(&Json::parse(text).unwrap(), Lang::En).is_none();
        assert!(taken(r#"{"format": "cm0102-central", "kind": "pack", "version": 1}"#) && !taken(r#"{"format": "cm0102-central", "kind": "pack", "version": 3}"#) && !taken(r#"{"kind": "pack"}"#));
        assert!(taken(r#"{"format": "cm0102-central", "kind": "nation", "id": "eng"}"#) && !taken(r#"{"kind": "nation", "id": "eng"}"#));
        for id in ["../../x", "Eng", "", "world"] {
            assert!(!taken(&format!(r#"{{"format": "cm0102-central", "kind": "competition", "id": "{id}"}}"#)), "{id}");
        }
    }

    /// A database in another language: the nation by an alias of its file, the continent by a nation of it.
    #[test]
    fn the_place_in_another_language() {
        let here = folder("pack_place", CLUBS);
        let write = |name: &str, records: [Vec<u8>; 2]| std::fs::write(here.0.join(name), records.concat()).unwrap();
        write("nation.dat", [record(290, 0, b"Argentina", b"", &[(0x71, 0)]), record(290, 1, b"Netherlands", b"", &[(0x71, 1)])]);
        write("continent.dat", [record(198, 0, b"Am\xe9rica do Sul", b"", &[]), record(198, 1, b"Europa", b"", &[])]);
        let db = Database::open(&here.0).unwrap();
        let hol = Json::parse(r#"{"kind": "nation", "id": "hol", "identity": {"db": "Holland", "db_aliases": ["Netherlands"]}}"#).unwrap();
        let cup = |class: &str, of: &str| Json::parse(&format!(r#"{{"class": {{"type": "{class}"}}, "identity": {{"confederation": "{of}"}}}}"#)).unwrap();
        assert_eq!((home(&hol, &Json::Null, &db), home(&cup("cup", ""), &hol, &db)), ((Some(1), None), (Some(1), None)));
        assert_eq!((home(&cup("continental", "conmebol"), &hol, &db), home(&cup("continental", "afc"), &hol, &db)), ((None, Some(0)), (None, None)));
    }

    #[test]
    fn the_id_of_a_pack() {
        for (label, id) in [("Modern England", "modern_england"), ("Itália Moderna", "italia_moderna"), ("España '82", "espana_82"), ("Türkiye & İzmir", "turkiye_izmir"), (" -- ", "pack")] {
            assert_eq!(id_from(label), id);
            assert!(valid_id(id));
        }
    }

    /// A file with only what it changes of the original's: its clubs are of the original's nation, and it stays as small.
    #[test]
    fn a_part_of_a_file() {
        let here = folder("pack_part", CLUBS);
        let db = Database::open(&here.0).unwrap();
        let text = |clubs: &str| Json::parse(&format!(r#"{{"format": "cm0102-central", "kind": "competition", "id": "eng_charity", "entrants": [{{"clubs": [{clubs}]}}]}}"#)).unwrap();
        let (files, missing) = import(&text(r#""Nacional""#), Some(&db)).unwrap();
        assert_eq!((&files[0].1, missing.len()), (&text(r#"{"id": 4, "name": "Nacional"}"#), 0));
        let doc = whole(&files[0].1).into_owned();
        assert_eq!((doc.at("identity.nation").str(), doc.at("entrants.0.clubs").arr().len()), (Some("eng"), 1));
        assert!(matches!(whole(original("eng_charity").unwrap()), Cow::Borrowed(_)) && original("nothing").is_none());
    }

    /// The original library goes out and comes back as it was, and a single file is a pack of one.
    #[test]
    fn the_library_out_and_in() {
        let files: Vec<Json> = LIBRARY.iter().map(|x| Json::parse(x.1).unwrap()).collect();
        let pack = export("England 2001/02", "2001/02", &files.iter().collect::<Vec<_>>(), None);
        let (back, missing) = import(&Json::parse(&pack.text()).unwrap(), None).unwrap();
        assert!(missing.is_empty() && back.iter().map(|x| x.0.as_str()).eq(LIBRARY.iter().map(|x| x.0)));
        assert!(back.iter().map(|x| &x.1).eq(files.iter()));
        assert_eq!(import(&files[0], None).unwrap().0, [(LIBRARY[0].0.to_string(), files[0].clone())]);
    }

    #[test]
    fn what_is_refused() {
        let refused = |text: &str| import_in(&Json::parse(text).unwrap(), None, Lang::Pt).unwrap_err();
        assert!(refused("{}").contains("central de competições"));
        assert!(refused(r#"{"format": "cm0102-central", "version": 1, "kind": "pack"}"#).contains("versão 1"));
        assert!(refused(r#"{"format": "cm0102-central", "version": 3, "kind": "pack"}"#).contains("lê a versão 2"));
        assert!(refused(r#"{"format": "cm0102-central", "version": 2, "kind": "pack", "files": []}"#).contains("não tem arquivos"));
        let only_off = Json::parse(r#"{"format": "cm0102-central", "version": 2, "kind": "pack", "files": [], "inactive": ["eng_charity"]}"#).unwrap();
        assert_eq!(import(&only_off, None), Ok((vec![], vec![])));
        let one = |id: &str| format!(r#"{{"format": "cm0102-central", "version": 2, "kind": "competition", "id": "{id}"}}"#);
        assert!(refused(&one("../../eng_prm")).contains("não é um id"));
        let pack = |files: &str| format!(r#"{{"format": "cm0102-central", "version": 2, "kind": "pack", "files": [{files}]}}"#);
        assert!(refused(&pack(&[one("a_b"), one("a_b")].join(", "))).contains("duas vezes"));
        // of a pack, which file it is
        let other = one("a").replace("competition", "other");
        for (file, why) in [(other.as_str(), "Isto não é uma competição nem um país com um id."), (&one("A b"), "\"A b\" não é um id"), ("{}", "Este não é um arquivo da central")] {
            assert!(refused(file).starts_with(why) && refused(&pack(&format!("{}, {file}", one("a_b")))).starts_with(&format!("files.1: {why}")), "{file}");
        }
    }

    /// A file made for the original's numbers of clubs takes the ones of the database, and one that has them stays as it is.
    #[test]
    fn a_file_over_the_one_made_for_the_database() {
        let file = |rest: &str| Json::parse(&format!(r#"{{"format": "cm0102-central", "version": 2, "kind": "competition", "id": "ita_ser_a", {rest}}}"#)).unwrap();
        let made = file(r#""engine": "data", "table": {"clubs": 20}, "variants": [], "rules": {"legs": 2, "promotion": {"relegated": 3}}"#);
        let of = |f: &Json| ["table.clubs", "rules.bench", "rules.promotion.relegated"].map(|p| overlay(original("ita_ser_a").unwrap(), f).at(p).int());
        let mine = over_made(&made, &file(r#""rules": {"bench": 9}"#)).unwrap();
        assert_eq!((of(&mine), mine.get("engine").str()), ([Some(20), Some(9), Some(3)], Some("data")));
        let mut copy = original("ita_ser_a").unwrap().clone();
        copy.remove("variants");
        copy.set("rules.bench", 9i64);
        assert_eq!(of(&over_made(&made, &copy).unwrap()), [Some(20), Some(9), Some(3)], "the original's numbers in a copy of it are not the player's");
        assert!(over_made(&made, &mine).is_none() && over_made(&made, &file(r#""table": {"clubs": 16}"#)).is_none());
        let mut new = file(r#""rules": {"bench": 9}"#);
        new.set("id", "xxx_new");
        assert!(over_made(&made, &new).is_none());
        // the ladder is of the database's divisions, whatever the league is
        let made = file(r#""engine": "data", "table": {"clubs": 20}, "turnover": {"ladder": ["ita_ser_a"], "caps": [], "feeder": null}"#);
        let mine = over_made(&made, &file(r#""table": {"clubs": 16}, "turnover": {"caps": [1]}"#)).unwrap();
        assert_eq!((mine.at("table.clubs").int(), mine.get("turnover")), (Some(16), &Json::parse(r#"{"caps": [1], "ladder": ["ita_ser_a"], "feeder": null}"#).unwrap()));
        assert!(over_made(&made, &mine).is_none());
    }
}
