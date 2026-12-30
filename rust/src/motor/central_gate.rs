//! A new career's database, looked at before it gets its rows: one with other names or other numbers of clubs than the
//! original's gets the files it needs (`fit`), the player's files are judged (`check`), and what the game does without is
//! told in one box when the career starts.
use super::*;
use cm0102_central::database::{Database, MANY_MISSING};
use cm0102_central::fit::fit as files_for;
use cm0102_central::json::{object, Json};
use cm0102_central::lang::{pick, Lang};
use cm0102_central::library::LIBRARY;
use cm0102_central::pack::{club_refs, home, whole};
use cm0102_central::validate::{validate, Finding, Level};
use std::sync::Mutex;

/// The new career's database as it is on the disk, from `fit` to `check`.
static OPENED: Mutex<Option<Database>> = Mutex::new(None);
/// What the player is told of a database that is not as the original's.
static FITTED: Mutex<Option<String>> = Mutex::new(None);
/// And of the options of the game the packs ask for.
static ASKED: Mutex<Option<String>> = Mutex::new(None);

/// The language of what is told: Portuguese in a game in Portuguese, otherwise English.
pub(crate) unsafe fn language() -> Lang {
    if matches!(exe::langlib_get_language(), 9 | 17) { Lang::Pt } else { Lang::En } // POR and POR_BRA of the exe's table (0x9eb244)
}

/// The club a finding is about, when what is wrong is only that the database does not have it: the career goes without it
/// (`central_clubs::place`), so a file is good for any database. `has`: whether a club is in it for a file, by its ID and
/// names.
fn absent(f: &Finding, files: &[(String, Json)], has: &dyn Fn(&Json, Option<i64>, &[&str]) -> bool) -> Option<String> {
    let (_, file) = files.iter().find(|(k, _)| *k == f.file)?;
    let file = whole(file);
    let club = club_refs(&file).into_iter().find(|r| r.path == f.path && !r.names.is_empty())?;
    (!has(&file, club.id, &club.names)).then(|| club.names[0].to_string())
}

/// Whether the database has the club a file cites: a club of some country, and one that only the name finds is of the
/// file's own.
fn held(db: &Database, files: &[(String, Json)], file: &Json, id: Option<i64>, names: &[&str]) -> bool {
    let nation = file.at("identity.nation").str().and_then(|n| files.iter().find(|(k, _)| k.strip_prefix("nation:") == Some(n))).map_or(&Json::Null, |(_, f)| f);
    let own = home(file, nation, db).0;
    db.find_club(id, names, own, None).is_some_and(|f| f.club.nation >= 0 && (f.by_id || own.is_none_or(|n| n == f.club.nation)))
}

/// What the validator says of the player's files.
struct Judged {
    /// The files it refuses, each with the first thing wrong.
    out: Vec<(String, String)>,
    /// The clubs the database lacks, by the file that has them.
    absent: Vec<(String, Vec<String>)>,
    /// The warnings on the ones that stay.
    warnings: Vec<String>,
}

/// Whose the files are, for `judge`.
struct Owners<'a> {
    /// Not the original's: the player's, or made for the database.
    edited: &'a dyn Fn(&str) -> bool,
    /// The player's.
    players: &'a dyn Fn(&str) -> bool,
    /// What takes the place of one that goes out.
    instead: &'a dyn Fn(&str) -> Option<Json>,
}

/// Judges the files that are not the original's. A file out has another in its place, or nothing, and the others are judged
/// again: one of them may count on it. The ones made for the database agree with each other: with one of the player's wrong,
/// what is wrong in them comes of it, and his goes first.
fn judge(mut files: Vec<(String, Json)>, whose: &Owners, db: Option<&Database>, lang: Lang) -> Judged {
    let mine = whose.edited;
    let mut out: Vec<(String, String)> = Vec::new();
    loop {
        let given: Vec<(String, &Json)> = files.iter().map(|(k, f)| (k.clone(), f)).collect();
        let found = validate(&given, &|k| mine(k) && !out.iter().any(|(o, _)| o == k), db, lang);
        let line = |f: &Finding| [f.path.as_str(), f.message.as_str()].iter().filter(|t| !t.is_empty()).copied().collect::<Vec<_>>().join(": ");
        let mut refused: Vec<(String, String)> = Vec::new();
        let mut lacks: Vec<(String, Vec<String>)> = Vec::new();
        for f in found.iter().filter(|f| f.level == Level::Error && mine(&f.file)) {
            if out.iter().chain(&refused).any(|(k, _)| *k == f.file) {
                continue;
            }
            match absent(f, &files, &|file, id, names| db.is_none_or(|db| held(db, &files, file, id, names))) {
                None => refused.push((f.file.clone(), line(f))),
                Some(club) => match lacks.iter_mut().find(|(k, _)| *k == f.file) {
                    Some((_, clubs)) if clubs.contains(&club) => {} // (a club that two lists of the file name is one club)
                    Some((_, clubs)) => clubs.push(club),
                    None => lacks.push((f.file.clone(), vec![club])),
                },
            }
        }
        if refused.is_empty() {
            let warnings = found.iter().filter(|f| f.level != Level::Error).map(|f| format!("{}: {}", f.file, line(f))).collect();
            return Judged { out, absent: lacks, warnings };
        }
        if refused.iter().any(|(k, _)| (whose.players)(k)) {
            refused.retain(|(k, _)| (whose.players)(k));
        } else {
            let nation = |k: &str| files.iter().find(|f| f.0 == k).and_then(|f| whole(&f.1).at("identity.nation").str().map(str::to_string));
            let of: Vec<Option<String>> = refused.iter().map(|(k, _)| nation(k)).filter(Option::is_some).collect();
            let his = |k: &str| (whose.players)(k) && !out.iter().any(|o| o.0 == k) && (whose.instead)(k).is_some() && of.contains(&nation(k));
            let his: Vec<(String, String)> = files.iter().filter(|f| his(&f.0)).map(|f| (f.0.clone(), format!("{}: {}", refused[0].0, refused[0].1))).collect();
            if !his.is_empty() {
                refused = his;
            }
        }
        for (key, _) in &refused {
            files.retain(|(k, _)| k != key);
            files.extend((whose.instead)(key).map(|f| (key.clone(), f)));
        }
        out.extend(refused);
    }
}

/// The database of the game's Data folder.
unsafe fn database(lang: Lang) -> Result<Database, String> {
    let folder = exe::utils_get_folder_for_key(0x9b5348); // "CM3_DATA"
    let folder = if folder == 0 { String::new() } else { core::ffi::CStr::from_ptr(folder as *const core::ffi::c_char).to_string_lossy().into_owned() };
    Database::open_in(&opt_legends::folder().unwrap_or_else(|| folder.into()), lang)
}

/// Before a new career loads its database: when it gave the competitions the game knows other names, or its leagues have
/// other numbers of clubs, the files that play it so (`cm0102_central::fit`) go in under the player's own. The original's
/// needs none, nor do the ones whose numbers an option's pack plays by its own code.
pub(crate) unsafe fn fit() {
    *FITTED.lock().unwrap_or_else(|e| e.into_inner()) = None;
    if central_store::beside_the_original() || opt_packs::packs_on() != 0 || opt_legends::folder().is_some() {
        return;
    }
    let lang = language();
    let Ok(db) = database(lang) else { return };
    let told = fit_to(db, lang);
    *FITTED.lock().unwrap_or_else(|e| e.into_inner()) = told;
}

/// The same for a database already read, which `check` takes from here; what the player is told of it.
pub(crate) unsafe fn fit_to(mut db: Database, lang: Lang) -> Option<String> {
    let start = std::time::Instant::now();
    let mut told = None;
    let given = object([("files", central_store::given().into_iter().map(|f| f.1).collect::<Vec<Json>>().into())]);
    let made = files_for(&mut db, &given, lang);
    if !made.pack.is_null() {
        made.said.iter().for_each(|line| central::announce(format!("central: {}", line)));
        central_store::fit(&made.pack);
        // (the numbers are the editor's to say: its page has every link)
        let what = match (lang, made.proposed.is_empty()) {
            (Lang::En, false) => "The competitions of this database were recognised, and its leagues are played with the clubs it has. There is nothing you need to do.",
            (Lang::Pt, false) => "As competições desta base foram reconhecidas, e as ligas são jogadas com os clubes que ela tem. Você não precisa fazer nada.",
            (Lang::En, true) => "The leagues of this database are played with the clubs it has. There is nothing you need to do.",
            (Lang::Pt, true) => "As ligas desta base são jogadas com os clubes que ela tem. Você não precisa fazer nada.",
        }.to_string();
        central::announce(format!("central: {} ({} found by their place, {} ms)", what, made.proposed.len(), start.elapsed().as_millis()));
        told = Some(what);
    }
    if !central_names::renamed() && db.missing().iter().map(|m| m.1.len()).map(|x| x as u32).sum::<u32>() > (MANY_MISSING as u32) {
        // none of them was recognised: the career goes without (`central_names::renamed`)
        let nothing = object([("competitions", object([]))]);
        central_store::fit(&object([("format", "cm0102-central".into()), ("kind", "pack".into()), ("files", vec![
            object([("format", "cm0102-central".into()), ("kind", "world".into()), ("id", central_store::WORLD.into()), ("names", nothing)])].into())]));
    }
    *OPENED.lock().unwrap_or_else(|e| e.into_inner()) = Some(db);
    told
}

/// Takes the files the validator refuses out of the career, before anything of them is in the database (a new career's
/// alone, `central_rows::fresh`, or one that another version saved and that takes its files now).
pub(crate) unsafe fn check() {
    let opened = OPENED.lock().unwrap_or_else(|e| e.into_inner()).take();
    if !central_rows::fresh() && !central_foreign::loading() {
        return;
    }
    let (lang, start) = (language(), std::time::Instant::now());
    let (changed, unknown) = told_of_asked(&central_store::asks(), lang); // (a pack may have options alone)
    *ASKED.lock().unwrap_or_else(|e| e.into_inner()) = Some(format!("{}: {}.", pick(lang, "These competitions ask for", "As competições deste jogo pedem"), changed.join(", "))).filter(|_| !changed.is_empty() && !opt_legends::alone());
    for one in unknown {
        central_data::refuse(format!("{}: {}", pick(lang, "an option this version of the game does not have", "uma opção que esta versão do jogo não tem"), one));
    }
    if !central::any() {
        return;
    }
    let mut db = opened.or_else(|| database(lang).map_err(|e| central::announce(format!("central: the files are judged without the database: {}", e))).ok());
    let files = central_store::given();
    if let Some(db) = &mut db {
        db.learn(files.iter().map(|f| &f.1));
    }
    let shown: Vec<(String, String)> = files.iter().map(|(k, f)| (k.clone(), shown_name(k, f, db.as_ref()))).collect();
    let name = |key: &str| shown.iter().find(|(k, _)| k == key).map_or(key, |(_, n)| n.as_str()).to_string();
    let whose = Owners { edited: &central::edited, players: &central_store::of_the_player, instead: &central_store::instead };
    let Judged { out, absent, warnings } = judge(files, &whose, db.as_ref(), lang);
    warnings.into_iter().for_each(|w| central::announce(format!("central: warning: {}", w)));
    if !out.is_empty() {
        central_store::leave_out(&out.iter().map(|(k, _)| k.clone()).collect::<Vec<_>>());
    }
    // (the log has the file and what is wrong in it; the box, the name the player knows and what he can do)
    for (key, why) in &out {
        central::announce(format!("central: {} {}: {}", key, pick(lang, "left out", "ficou de fora"), why));
        central_data::tell(told_of(&Told::Out(name(key)), lang));
    }
    for (key, clubs) in &absent {
        let what = pick(lang, "clubs that are not in this database", "clubes que não estão nesta base");
        central::announce(format!("central: {}: {} {}: {}", key, clubs.len(), what, clubs.join(", ")));
        if absent.len() <= FEW {
            central_data::tell(told_of(&Told::Lacks(name(key), clubs.len()), lang));
        }
    }
    if absent.len() > FEW {
        central_data::tell(told_of(&Told::Many(absent.len()), lang));
    }
    central_store::with_the_hub();
    if central_rows::fresh() {
        central_foreign::play_every_cup();
    }
    central::announce(format!("central: the files judged in {} ms", start.elapsed().as_millis()));
}

/// The most competitions whose missing clubs the box tells one by one: more of them are one line, and the list is the log's.
const FEW: usize = 3;

/// What the box says of the player's files.
enum Told {
    /// The file of this competition was left out.
    Out(String),
    /// This competition names so many clubs the database does not have.
    Lacks(String, usize),
    /// So many competitions do.
    Many(usize),
}

/// In the words of who plays: no key of a file, no member of the format.
fn told_of(what: &Told, lang: Lang) -> String {
    match (what, lang) {
        (Told::Out(name), Lang::En) => format!("{name}: its file has an error and was left out. Open cm0102-hub-editor.exe to see what it is."),
        (Told::Out(name), Lang::Pt) => format!("{name}: o arquivo tem um erro e ficou de fora. Abra o cm0102-hub-editor.exe para ver o que é."),
        (Told::Lacks(name, 1), Lang::En) => format!("{name}: 1 club is not in your database. The competition is played without it."),
        (Told::Lacks(name, 1), Lang::Pt) => format!("{name}: 1 clube não está na sua base. A competição é jogada sem ele."),
        (Told::Lacks(name, n), Lang::En) => format!("{name}: {n} clubs are not in your database. The competition is played without them."),
        (Told::Lacks(name, n), Lang::Pt) => format!("{name}: {n} clubes não estão na sua base. A competição é jogada sem eles."),
        (Told::Many(n), Lang::En) => format!("In {n} competitions your database lacks clubs, and they are played without them. The list is in ddraw.log. A newer database lacks fewer."),
        (Told::Many(n), Lang::Pt) => format!("Em {n} competições faltam clubes na sua base, e elas são jogadas sem eles. A lista está no ddraw.log. Numa base mais nova faltam menos."),
    }
}

/// The name the player knows a file by: its own label, the database's name for it, the first one the file gives, its key.
fn shown_name(key: &str, file: &Json, db: Option<&Database>) -> String {
    let file = whole(file);
    if let Some(label) = file.get("label").str().or(file.at("new_competition.name").str()).filter(|l| !l.is_empty()) {
        return label.to_string();
    }
    let names = central_names::names_of(file.get("identity"));
    let known = db.and_then(|db| db.comp(names.iter().copied())).map(|c| c.name.clone());
    known.or_else(|| names.first().map(|n| n.to_string())).unwrap_or_else(|| key.to_string())
}

/// The lines of the box: the first ones, each cut where it would take the place of the others, and how many more.
fn box_text(lines: &[String], lang: Lang) -> Vec<u8> {
    const MOST: u32 = 6; // two lines each and a blank one between them: the box shows sixteen
    let mut text: Vec<String> = lines.iter().take(MOST as usize).map(|l| if l.chars().count() > 160 { l.chars().take(157).chain("...".chars()).collect() } else { l.clone() }).collect();
    if lines.len() > (MOST as usize) {
        text.push(format!("{} {}", lines.len() - (MOST as usize), pick(lang, "more in ddraw.log", "a mais no ddraw.log")));
    }
    // the game's alphabet (Latin-1), without the marks of its own texts
    let byte = |c: char| match c { '{' | '[' => b'(', '}' | ']' => b')', _ => u8::try_from(c as u32).ok().filter(|b| *b >= b' ' || *b == b'\n').unwrap_or(b'?') };
    text.join("\n").chars().map(byte).chain([0]).collect()
}

/// Tells the player what the database asked for (`fit`) and what was refused (`central_data::refused`): a simulated career
/// has it in the log alone, where it already is.
pub(crate) unsafe fn tell() {
    let (fitted, asked) = (FITTED.lock().unwrap_or_else(|e| e.into_inner()).take(), ASKED.lock().unwrap_or_else(|e| e.into_inner()).take());
    let refused = central_data::refused();
    let lang = language();
    let heading = match (&fitted, refused.is_empty()) {
        (Some(_), _) => pick(lang, "This database", "Esta base"),
        (None, false) => pick(lang, "Competition files: what was left out", "Arquivos de competição: o que ficou de fora"),
        (None, true) => pick(lang, "Competition files", "Arquivos de competição"),
    };
    show(heading, &fitted.into_iter().chain(asked).chain(refused).collect::<Vec<_>>());
}

/// A box of the game with these lines (none: no box, nor in a simulated career).
pub(crate) unsafe fn show(heading: &str, lines: &[String]) {
    if lines.is_empty() || std::env::var_os("CM_PARAR_EM").is_some() {
        return;
    }
    let mut heading: Vec<u8> = heading.chars().map(|c| c as u32 as u8).chain([0]).collect();
    let mut body = box_text(lines, language());
    setup_format_title();
    let (dark_red, pale) = (setup_colour(G_GUI_COLOUR_DARK_RED), setup_colour(G_GUI_COLOUR_PALE_GREY));
    exe::confirm_push(G_SETUP_SCREEN_TITLE, heading.as_mut_ptr() as u32, body.as_mut_ptr() as u32, 0, pale as u32 as u32, dark_red as u32 as u32, 0);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn library(k: &str) -> Json {
        Json::parse(LIBRARY.iter().find(|(key, _)| *key == k).unwrap().1).unwrap()
    }

    /// The player's files over the library's, as `central_store::given`.
    fn given(mine: &[(&str, Json)]) -> Vec<(String, Json)> {
        let others = LIBRARY.iter().filter(|(k, _)| !mine.iter().any(|(m, _)| m == k)).map(|(k, t)| (k.to_string(), Json::parse(t).unwrap()));
        mine.iter().map(|(k, f)| (k.to_string(), f.clone())).chain(others).collect()
    }

    /// What goes out of the player's files.
    fn out_of(files: Vec<(String, Json)>, mine: &dyn Fn(&str) -> bool) -> Vec<(String, String)> {
        let instead = |k: &str| LIBRARY.iter().any(|(key, _)| *key == k).then(|| library(k));
        judge(files, &Owners { edited: mine, players: mine, instead: &instead }, None, Lang::En).out
    }

    /// A player's file that does not fit the ones made for the database goes, and the one made in its place serves the others.
    #[test]
    fn the_player_goes_before_what_was_made_for_the_database() {
        let doc = |id: &str, text: &str| Json::parse(&format!(r#"{{"format": "cm0102-central", "kind": "competition", "id": "{id}", "engine": "data"{text}}}"#)).unwrap();
        // three down from the second level and three up from the third, where the original has four
        let made = [doc("eng_first", ""), doc("eng_second", r#", "rules": {"promotion": {"relegated": 3}}"#), doc("eng_third", r#", "rules": {"promotion": {"direct": 2}}"#)];
        let edited = |k: &str| ["eng_first", "eng_second", "eng_third"].contains(&k);
        let over = |id: &str, text: &str| {
            let (over, k) = (doc(id, text), if id == "eng_second" { 1 } else { 2 });
            let mut mine = made.clone();
            mine[k] = over;
            let instead = |key: &str| if key == id { Some(made[k].clone()) } else { Some(library(key)) };
            let files = given(&[("eng_first", mine[0].clone()), ("eng_second", mine[1].clone()), ("eng_third", mine[2].clone())]);
            judge(files, &Owners { edited: &edited, players: &|key| key == id, instead: &instead }, None, Lang::En).out.into_iter().map(|(k, _)| k).collect::<Vec<_>>()
        };
        assert_eq!(over("eng_second", r#", "rules": {"promotion": {"relegated": 9}}"#), ["eng_second"]);
        // what is wrong shows in the other's: so many come up, and the one above sends other so many down
        assert_eq!(over("eng_third", r#", "rules": {"promotion": {"direct": 7}}"#), ["eng_third"]);
        assert!(over("eng_third", r#", "rules": {"promotion": {"direct": 2}, "bench": 7}"#).is_empty());
    }

    #[test]
    fn a_wrong_file_goes_and_the_rest_is_judged_again() {
        let keys = ["kor_league", "kor_fa_cup"];
        let mine = |k: &str| keys.contains(&k);
        let out = out_of(given(&[(keys[0], library(keys[0])), (keys[1], library(keys[1]))]), &mine);
        assert!(out.is_empty(), "{:?}", out); // the library's own files are right
        let mut wrong = library(keys[0]);
        wrong.set("table", "none");
        let out = out_of(given(&[(keys[0], wrong), (keys[1], library(keys[1]))]), &mine);
        assert_eq!(out.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(), [keys[0]]);
        // a file that counts on a new competition goes when it does
        let mut new = library(keys[1]);
        new.set("id", "kor_other_cup");
        new.set("table", "none");
        let mut cup = library(keys[1]);
        cup.at_mut("entrants").and_then(Json::arr_mut).unwrap()[0].set("from", "kor_other_cup");
        let mine = |k: &str| k == keys[1] || k == "kor_other_cup";
        let out = out_of(given(&[("kor_other_cup", new), (keys[1], cup)]), &mine);
        assert_eq!(out.len(), 2, "{:?}", out);
    }

    #[test]
    fn a_club_the_database_lacks_leaves_the_file_in() {
        let mut file = library("kor_league");
        file.set("entrants", Json::parse(r#"[{"clubs": [{"id": 3, "name": "Nobody", "aliases": ["No One"]}, {"id": 4}]}]"#).unwrap());
        let files = [("kor_league".to_string(), file)];
        let of = |path: &str, has| absent(&Finding { level: Level::Error, file: "kor_league".to_string(), path: path.to_string(), message: String::new() }, &files, &|_, _, _| has);
        assert_eq!(of("entrants.0.clubs.0", false).as_deref(), Some("Nobody"));
        assert_eq!((of("entrants.0.clubs.1", false), of("entrants.0", false), of("entrants.0.clubs.0", true)), (None, None, None));
    }

    #[test]
    fn the_box_shows_the_first_and_counts_the_others() {
        let lines: Vec<String> = (0..9).map(|k| format!("file{} ficou de fora: posição {{x}} {}", k, "a".repeat(300))).collect();
        let text = box_text(&lines, Lang::Pt);
        assert_eq!(text.iter().filter(|b| **b == b'\n').count(), 6);
        assert!(text.ends_with(b"\n3 a mais no ddraw.log\0") && text.len() < 1000 && !text.contains(&b'{'));
    }
}
