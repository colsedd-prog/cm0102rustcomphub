//! Every nation of a database, by every start: legal edits, divisions left out, new divisions, save, open again and undo. What does not hold is
//! written in a table. Not run by itself: STRESS_DIR has a folder for each database (STRESS_DB), with its Data and central; STRESS_PHASE says
//! which parts (1 as made, 2 edited at random, 3 the numbers, 4 divisions under others, 5 left out), STRESS_STEP one nation of each so many.
use super::catalogue::Catalogue;
use super::country::{self, Source, Start};
use super::dates::{stage_dates, by_stages, table_dates};
use super::project::{is_comp, Edit, Project};
use super::project::tests::set;
use super::tree::cited;
use super::wizard::{self, NewCompetition};
use super::swaps;
use crate::hub::calendar::{league_rounds, Request};
use crate::hub::json::Json;
use crate::hub::lang::Lang;
use crate::hub::validate::{down_and_up, Level};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};

struct Rng(u64);
impl Rng {
    fn n(&mut self, n: usize) -> usize { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 % n.max(1) as u64) as usize }
}

struct Log(std::fs::File, BTreeMap<String, usize>);
impl Log {
    fn say(&mut self, kind: &str, of: &str, text: &str) {
        *self.1.entry(kind.to_string()).or_default() += 1;
        writeln!(self.0, "{kind}\t{of}\t{}", text.replace(['\n', '\r', '\t'], " ")).unwrap();
    }
}

fn nation_of(k: &str, f: &Json) -> Option<String> { if is_comp(k) { f.at("identity.nation").str().map(str::to_string) } else { None } }

/// What has to hold of a project after a change; `p` is the one before.
fn check(l: &mut Log, of: &str, p: &Project, d: &Project, nation: &str, year: i32) {
    for f in d.findings(Lang::En) {
        let mine = d.file(&f.file) != p.file(&f.file);
        match f.level {
            Level::Error if d.blocks(&f) => l.say(if mine { "ERROR" } else { "ERROR_OTHER" }, of, &format!("{} {} {}", f.file, f.path, f.message)),
            Level::Error => l.say("ERROR_NOT_HELD", of, &format!("{} {} {}", f.file, f.path, f.message)),
            _ if mine => l.say("WARN", of, &format!("{} {} {}", f.file, f.path, f.message)),
            _ => {}
        }
    }
    let id = nation.trim_start_matches("nation:");
    let comps: BTreeSet<String> = d.files().filter(|(k, f)| nation_of(k, f).as_deref() == Some(id)).map(|x| x.0.clone()).collect();
    if let Some(n) = d.file(nation) {
        let listed: Vec<String> = n.get("competitions").arr().iter().filter_map(|c| c.get("id").str().map(str::to_string)).collect();
        let set: BTreeSet<String> = listed.iter().cloned().collect();
        if set != comps || listed.len() != set.len() { l.say("LIST", of, &format!("{nation} lists {listed:?}, has {comps:?}")); }
        for r in ["top_league", "main_cup", "league_cup", "super_cup"] {
            if let Some(k) = n.at(&format!("roles.{r}")).str() { if d.file(k).is_none() { l.say("ROLE", of, &format!("{r} {k} has no file")); } }
        }
        if n.at("roles.top_league").str().is_none() { l.say("NO_TOP", of, &format!("{nation} has no top league; {} comps", comps.len())); }
    } else { l.say("NO_NATION", of, nation); }
    let mut seen: BTreeMap<i64, String> = BTreeMap::new();
    for k in &comps {
        let f = d.file(k).unwrap();
        for (path, v) in [("rules.league_below", f.at("rules.league_below")), ("rules.league_above", f.at("rules.league_above"))] {
            if let Some(o) = cited(v) { if d.file(o).is_none() { l.say("DANGLING", of, &format!("{k} {path} {o}")); } }
        }
        for v in f.at("turnover.ladder").arr() { if let Some(o) = cited(v) { if d.file(o).is_none() { l.say("DANGLING", of, &format!("{k} ladder {o}")); } } }
        if f.at("class.type").str() != Some("league") { continue; }
        if d.file(k) != p.file(k) && !f.at("dates.setup").is_null() { l.say("SETUP", of, &format!("{k} dates.setup {}", f.at("dates.setup").text())); }
        let n = d.file(nation).unwrap_or(&Json::Null);
        for y in [year, year + 1, year + 2, year + 3] {
            if !f.has("calendar") { if f.get("stages").arr().is_empty() { l.say("NO_CALENDAR", of, k); } break; }
            let (have, want) = (league_rounds(f, y).len(), Request::read(&[f], n, y, Lang::En).map(|r| r.rounds));
            match want {
                Ok(w) if have < w && have > 0 => { l.say("ROUNDS", of, &format!("{k} {y}: {have} rounds of {w}")); break; }
                Ok(w) if w > 0 && have == 0 && f.get("stages").arr().is_empty() => { l.say("ROUNDS0", of, &format!("{k} {y}: none of {w}")); break; }
                Err(e) => { l.say("REQUEST", of, &format!("{k} {y}: {e}")); break; }
                _ => {}
            }
        }
        // two sides
        if let Some(u) = cited(f.at("rules.league_above")).filter(|u| d.file(u).is_some_and(|x| nation_of(u, x).as_deref() == Some(id))) {
            let up = d.file(u).unwrap();
            let sisters: Vec<&String> = comps.iter().filter(|x| cited(d.file(x).unwrap().at("rules.league_above")) == Some(u)).collect();
            if sisters.len() == 1 {
                for y in year..year + 4 {
                    let (down, ups) = (down_and_up(up, y).0, down_and_up(f, y).1);
                    let size = |y| super::years::in_year(up, y).at("table.clubs").int().unwrap_or(0);
                    if let Some(n) = down { if !ups.is_empty() && !ups.contains(&(n + size(y + 1) - size(y))) { l.say("SIDES", of, &format!("{y}: {u} down {n}, {k} up {ups:?}")); break; } }
                }
            }
            if let Some(b) = cited(up.at("rules.league_below")) { if b != k && sisters.len() == 1 { l.say("LINK", of, &format!("{k} above {u}, whose below is {b}")); } }
            else { l.say("LINK", of, &format!("{k} is under {u}, which has none below")); }
        } else if down_and_up(f, year).1.iter().any(|n| *n > 0) && d.file(k) != p.file(k) {
            l.say("UP_NOWHERE", of, &format!("{k} sends {:?} up, above {:?}", down_and_up(f, year).1, f.at("rules.league_above").text()));
        }
        let below = cited(f.at("rules.league_below")).filter(|b| d.file(b).is_some());
        if below.is_none() && down_and_up(f, year).0.unwrap_or(0) > 0 && d.file(k) != p.file(k) {
            l.say("DOWN_NOWHERE", of, &format!("{k} sends {:?} down, below {:?} lower {}", down_and_up(f, year).0, f.at("rules.league_below").text(), f.at("rules.league_below_if").text()));
        }
        // a season squeezed in a part of the country's
        if d.file(k) != p.file(k) && f.get("stages").arr().is_empty() {
            let days: Vec<_> = league_rounds(f, year).iter().map(|x| x.day).collect();
            if let (Ok(whole), Some(a), Some(b)) = (Request::read(&[&crate::hub::json::object([("class", f.get("class").clone())])], n, year, Lang::En), days.first(), days.last()) {
                let span = |a: crate::hub::calendar::Day, b: crate::hub::calendar::Day| (0..800).take_while(|x| a.plus(*x) < b).count();
                let (played, all) = (span(*a, *b), span(whole.start, whole.end));
                if played * 2 < all { l.say("SQUEEZED", of, &format!("{k}: {} rounds from {a} to {b}, the country's season {} to {}", days.len(), whole.start, whole.end)); }
            }
        }
        // clubs: what the page says against what the file asks for and the lists
        let (asks, has) = country::clubs_of(d, k);
        let ids: Vec<i64> = f.get("entrants").arr().iter().filter(|e| !e.has("from_year") && !e.has("if")).flat_map(|e| e.get("clubs").arr()).filter_map(|c| d.club(c)).map(|c| c.id as i64).collect();
        let named: usize = f.get("entrants").arr().iter().map(|e| e.get("clubs").arr().len()).sum();
        if named > ids.len() && !f.get("entrants").arr().iter().any(|e| e.has("from_year") || e.has("if")) { l.say("CLUB_LOST", of, &format!("{k}: {named} named, {} found", ids.len())); }
        for c in ids { if let Some(o) = seen.insert(c, k.clone()) { l.say("CLUB_TWICE", of, &format!("{c} in {o} and {k}")); } }
        match (asks, has) {
            (Some(a), Some(h)) if h < a => l.say("FEW", of, &format!("{k} asks {a}, has {h}")),
            (Some(a), Some(h)) if h > a => l.say("MANY", of, &format!("{k} asks {a}, has {h}")),
            (Some(a), None) => l.say("NONE_SAID", of, &format!("{k} asks {a}, page says nothing of the clubs it has")),
            (None, x) => l.say("NO_NUMBER", of, &format!("{k} has {x:?}")),
            _ => {}
        }
    }
}

fn keys_changed(p: &Project, d: &Project) -> Vec<String> {
    let all: BTreeSet<&String> = p.files().chain(d.files()).map(|x| x.0).collect();
    all.into_iter().filter(|k| p.file(k) != d.file(k)).cloned().collect()
}

fn random_edit(r: &mut Rng, d: &mut Project, nation: &str, year: i32) -> String {
    let comps = country::comps_of(d, nation);
    if comps.is_empty() { return "nothing".into(); }
    let leagues: Vec<String> = comps.iter().filter(|k| d.file(k).unwrap().at("class.type").str() == Some("league")).cloned().collect();
    let one = comps[r.n(comps.len())].clone();
    match r.n(6) {
        0 | 1 => {
            let pairs: Vec<(String, String)> = leagues.iter().filter_map(|l| Some((cited(d.file(l)?.at("rules.league_above"))?.to_string(), l.clone()))).filter(|(u, l)| country::exchanged(d, u, l).is_some()).collect();
            if pairs.is_empty() { return "no pair".into(); }
            let (u, l) = &pairs[r.n(pairs.len())];
            let n = [0, 1, 2, 3, 4, 5, 8][r.n(7)];
            let files = country::exchange(d, u, l, n);
            d.change(files.into_iter().map(|(k, f)| (k, Some(f))).collect(), None, "");
            let now = country::exchanged(d, u, l);
            format!("exchange {u}/{l} {n}{}", if now != Some(n) { format!(" !!READS {now:?}") } else { String::new() })
        }
        2 => {
            let n = [5i64, 7, 9, 12][r.n(4)];
            let said = d.edit(nation, &[set("squad.subs_named", n), set("squad.subs_used", 5i64)]);
            format!("bench {n} {said:?}")
        }
        3 => {
            let f = d.file(&one).unwrap().clone();
            let n = d.file(nation).unwrap().clone();
            let made = if by_stages(&f) { stage_dates(&f, &n, year, Lang::En) } else { table_dates(&f, &n, year, Lang::En).map(|x| x.0) };
            match made { Ok(e) => { d.edit(&one, &e); format!("dates {one} {}", e.len()) } Err(e) => format!("dates {one} refused: {e}") }
        }
        4 => {
            let Some(l) = (!leagues.is_empty()).then(|| leagues[r.n(leagues.len())].clone()) else { return "no league".into() };
            let n = d.file(&l).unwrap().at("table.clubs").int().unwrap_or(12) + [2, -2, 4][r.n(3)];
            let said = d.edit(&l, &[set("table.clubs", n)]);
            format!("size {l} {n} {said:?}")
        }
        _ => {
            let places = swaps::places(d, nation, false, Lang::En);
            let mut ids: Vec<(i32, String)> = places.into_iter().collect();
            ids.sort();
            if ids.len() < 2 { return "no clubs".into(); }
            let (a, b) = (ids[r.n(ids.len())].clone(), ids[r.n(ids.len())].clone());
            if a.1 == b.1 { return "same division".into(); }
            let Some(f) = swaps::with(d, nation, [a.0, b.0], false) else { return "no swap".into() };
            d.change(vec![(nation.to_string(), Some(f))], None, "");
            format!("swap {} {}", a.0, b.0)
        }
    }
}

/// Every number between every two divisions.
fn numbers(l: &mut Log, of: &str, d: &Project, nation: &str, year: i32) {
    for low in country::comps_of(d, nation) {
        let Some(up) = d.file(&low).and_then(|f| cited(f.at("rules.league_above"))).filter(|u| d.file(u).is_some()).map(str::to_string) else { continue };
        let n0 = country::exchanged(d, &up, &low);
        let y_down = down_and_up(d.file(&up).unwrap(), year).0;
        let y_up = down_and_up(d.file(&low).unwrap(), year).1;
        let Some(n0) = n0 else { l.say("PAGE_STAGES", of, &format!("{up}/{low}: down {y_down:?} up {y_up:?}")); continue };
        if y_down != Some(n0) || !y_up.contains(&n0) { l.say("PAGE_NUMBER", of, &format!("{up}/{low}: the page says {n0}, the check counts down {y_down:?} up {y_up:?}")); }
        for n in 0..=8 {
            let mut e = d.clone();
            e.change(country::exchange(d, &up, &low, n).into_iter().map(|(k, f)| (k, Some(f))).collect(), None, "");
            let now = country::exchanged(&e, &up, &low);
            if now != Some(n) { l.say("NUMBER_READS", of, &format!("{up}/{low}: put {n}, shows {now:?}")); }
            for y in [year, year + 1, year + 2] {
                let (a, b) = (down_and_up(e.file(&up).unwrap(), y).0, down_and_up(e.file(&low).unwrap(), y).1);
                if a != Some(n) || !b.contains(&n) { l.say("NUMBER_SIDES", of, &format!("{up}/{low} {y}: put {n}, down {a:?} up {b:?}")); break; }
            }
            let had: BTreeSet<String> = d.findings(Lang::En).into_iter().filter(|f| f.level == Level::Error).map(|f| f.file + &f.path + &f.message).collect();
            let new: Vec<_> = e.findings(Lang::En).into_iter().filter(|f| !had.contains(&(f.file.clone() + &f.path + &f.message)) && f.level == Level::Error).collect();
            if let Some(f) = new.first() { l.say(if n == n0 { "NUMBER_SAME_ERROR" } else { "NUMBER_ERROR" }, of, &format!("{up}/{low} from {n0} to {n}: {} {} {}", f.file, f.path, f.message)); }
        }
    }
}

/// Each competition not wanted, alone.
fn untick(l: &mut Log, of: &str, p: &Project, d: &Project, nation: &str) {
    let ladders = |x: &Project| x.files().filter(|(k, f)| nation_of(k, f).as_deref() == Some(nation.trim_start_matches("nation:")) && f.at("turnover.ladder").arr().len() > 1).count();
    let errors = |x: &Project| x.findings(Lang::En).into_iter().filter(|f| x.blocks(f)).map(|f| format!("{} {} {}", f.file, f.path, f.message)).collect::<BTreeSet<_>>();
    let base = errors(d);
    for k in country::comps_of(d, nation) {
        let q = country::without(d, &[k.clone()].into(), p, country::first_season(p), Lang::En);
        let left = country::comps_of(&q, nation);
        let leagues = left.iter().filter(|k| q.file(k).unwrap().at("class.type").str() == Some("league")).count();
        if let Some(e) = errors(&q).iter().find(|e| !base.contains(*e)) { l.say("UNTICK_ERROR", of, &format!("without {k}: {e}")); }
        else if q.file(nation).is_some_and(|n| n.at("roles.top_league").str().is_none()) && leagues > 0 { l.say("UNTICK_NO_TOP", of, &format!("without {k}: {leagues} leagues, no top league, ladders {} -> {}, no error; warnings {:?}", ladders(d), ladders(&q), q.findings(Lang::En).into_iter().filter(|f| left.contains(&f.file) || f.file == nation).map(|f| f.message).take(2).collect::<Vec<_>>())); }
        else {
            let far = left.iter().filter(|x| { let f = q.file(x).unwrap(); f.at("class.type").str() == Some("league") && down_and_up(f, 2001).1.iter().any(|n| *n > 0) && cited(f.at("rules.league_above")).is_none() }).cloned().collect::<Vec<_>>();
            if !far.is_empty() { l.say("UNTICK_NO_ABOVE", of, &format!("without {k}: {far:?} send clubs up to no league, no error")); }
        }
    }
}

/// What the files made with the rules of another have that the ones made from zero do not.
fn left_over(l: &mut Log, of: &str, p: &Project, d: &Project, bare: &Project) {
    let kinds = |x: &Project| { let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new(); for (k, f) in x.files().filter(|(k, f)| p.file(k) != Some(*f)) { let kind = if is_comp(k) { f.at("class.type").str().unwrap_or("?") } else { "nation" }; for (m, v) in f.members() { out.entry(kind.to_string()).or_default().insert(m.clone()); if ["table", "rules", "class", "squad"].contains(&m.as_str()) { v.members().iter().for_each(|x| _ = out.entry(kind.to_string()).or_default().insert(format!("{m}.{}", x.0))); } } } out };
    let was = kinds(bare);
    for (kind, all) in kinds(d) { for m in all { if !was.get(&kind).is_some_and(|w| w.contains(&m)) { l.say("LEFT", of, &format!("{kind} {m}")); } } }
}

/// A new division under the last ones, with the rules of others.
fn under(l: &mut Log, of: &str, d: &Project, c: &mut Catalogue, nation: &str, year: i32, sources: &[(String, Option<usize>)], n: i64) {
    let nat = nation.trim_start_matches("nation:").to_string();
    let bottoms = country::bottoms(d, nation);
    if bottoms.is_empty() { l.say("NO_BOTTOM", of, &format!("{:?}", country::comps_of(d, nation))); }
    for b in bottoms {
        for (from, set) in sources {
            let of = format!("{of} / under {b} x{n}, rules of {from} {}", set.map_or(String::new(), |s| c.sets[s].id.clone()));
            let r = match country::with_comp(d, Some(c), from, set.map_or(Source::Game, Source::Set)) { Ok(r) => r, Err(e) => { l.say("UNDER_NO_FILE", &of, &e); continue } };
            let new = NewCompetition { from: from.clone(), nation: Some(nat.clone()), confederation: None, comp: None, name: "Under Division".into(), short: String::new(), abbreviation: String::new(), reputation: 5 };
            match catch_unwind(AssertUnwindSafe(|| wizard::competition(&r, &new, year, Lang::En))) {
                Err(_) => l.say("PANIC", &of, "competition"),
                Ok(Err(e)) => l.say("UNDER_REFUSED", &of, &e),
                Ok(Ok(mut files)) => {
                    country::connect(d, &mut files, &b, n);
                    let mut q = d.clone();
                    q.change(files.into_iter().map(|(k, f)| (k, Some(f))).collect(), None, "");
                    check(l, &of, d, &q, nation, year);
                }
            }
        }
    }
}

fn new_folder(from: &Path, to: &Path) {
    std::fs::remove_dir_all(to.join("central")).ok();
    std::fs::create_dir_all(to.join("central")).unwrap();
    if !to.join("Data").exists() { std::fs::create_dir_all(to.join("Data")).unwrap(); for e in std::fs::read_dir(from.join("Data")).unwrap().flatten() { std::fs::copy(e.path(), to.join("Data").join(e.file_name())).unwrap(); } }
    for e in std::fs::read_dir(from.join("central")).into_iter().flatten().flatten() { std::fs::copy(e.path(), to.join("central").join(e.file_name())).unwrap(); }
}

#[test]
#[ignore]
fn everything() {
    let var = |k: &str, d: &str| std::env::var(k).unwrap_or(d.to_string());
    let dir = PathBuf::from(var("STRESS_DIR", ""));
    let (which, step, phase) = (var("STRESS_DB", "orig"), var("STRESS_STEP", "1").parse::<usize>().unwrap(), var("STRESS_PHASE", "12"));
    let from = dir.join(&which);
    let work = dir.join(format!("{which}_work"));
    new_folder(&from, &work);
    let p = Project::open(&work);
    let year = country::first_season(&p);
    let mut c = Catalogue::read(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../central/catalogo")));
    let mut l = Log(std::fs::File::create(dir.join(format!("{which}_{phase}.tsv"))).unwrap(), BTreeMap::new());
    let mut r = Rng(var("STRESS_SEED", "88172645463325252").parse().unwrap());
    let taken: BTreeSet<i32> = p.files().filter(|(k, _)| k.starts_with("nation:")).filter_map(|(k, _)| p.nation_id(k)).collect();
    let nations: Vec<(i32, String)> = p.db.as_ref().unwrap().nations.iter().filter(|n| !n.name.is_empty() && !taken.contains(&n.id)).map(|n| (n.id, n.name.clone())).collect();
    let rules: Vec<(String, Source, String)> = country::rules(Some(&c), &p, Lang::En).into_iter().flat_map(|x| x.2.into_iter().map(move |s| (x.0.clone(), s.0, s.1))).collect();
    let t0 = std::time::Instant::now();
    println!("{which}: year {year}, {} nations free, {} sets of rules", nations.len(), rules.len());
    // the leagues whose rules may be copied: the project's and the catalogue's
    let mut leagues: Vec<(String, Option<usize>)> = p.files().filter(|(_, f)| f.at("class.type").str() == Some("league")).map(|x| (x.0.clone(), None)).collect();
    let of_cat: Vec<(String, usize)> = c.comps.iter().map(|x| (x.id.clone(), x.set)).collect();
    for (id, set) in of_cat { if c.open(set).files.get(&id).is_some_and(|f| f.at("class.type").str() == Some("league")) { leagues.push((id, Some(set))); } }
    let mut at = 0;
    if (phase.contains('3') || phase.contains('4')) && var("STRESS_OWN", "1") == "1" {
        let mine: Vec<String> = p.files().map(|x| x.0).filter(|k| k.starts_with("nation:")).cloned().collect();
        for (i, k) in mine.iter().enumerate() {
            if phase.contains('3') { numbers(&mut l, &format!("game {k}"), &p, k, year); }
            if phase.contains('4') {
                let some: Vec<_> = if i == 12 || k == "nation:eng" { leagues.clone() } else { (0..4).map(|_| { at += 1; leagues[at % leagues.len()].clone() }).collect() };
                under(&mut l, &format!("game {k}"), &p, &mut c, k, year, &some, 1 + (i % 3) as i64);
            }
        }
        println!("game's own done {:?} {:?}", t0.elapsed(), l.1);
    }
    let mut turn = 0;
    for (i, (id, name)) in nations.iter().enumerate().filter(|x| x.0 % step == 0) {
        let sets = country::sets_of(&c, &p, *id);
        let mut starts: Vec<(Start, String)> = sets.iter().map(|s| (Start::Set(*s), format!("set {}", c.sets[*s].id))).collect();
        starts.push((Start::Bare, "bare".into()));
        for _ in 0..3 { let x = &rules[turn % rules.len()]; turn += 1; starts.push((Start::Rules(x.0.clone(), x.1), format!("rules {} {}", x.0, x.2))); }
        // three countries with all of them
        if [40, 90, 140].contains(&i) { starts.extend(rules.iter().map(|x| (Start::Rules(x.0.clone(), x.1), format!("rules {} {}", x.0, x.2)))); }
        let mut good: Vec<(Project, String)> = Vec::new();
        for (start, said) in &starts {
            let of = format!("{name} / {said}");
            match catch_unwind(AssertUnwindSafe(|| country::draft(&p, Some(&mut c), *id, start, year, Lang::En))) {
                Err(_) => l.say("PANIC", &of, "draft"),
                Ok(Err(e)) => l.say("REFUSED", &of, &e),
                Ok(Ok(d)) => {
                    let Some(key) = country::key_of_nation(&d, *id) else { l.say("NO_NATION", &of, ""); continue };
                    if phase.contains('1') && catch_unwind(AssertUnwindSafe(|| check(&mut l, &of, &p, &d, &key, year))).is_err() { l.say("PANIC", &of, "check"); }
                    if phase.contains('5') { if matches!(start, Start::Rules(..)) { if let Ok(b) = country::draft(&p, None, *id, &Start::Bare, year, Lang::En) { left_over(&mut l, &of, &p, &d, &b); } } else { untick(&mut l, &of, &p, &d, &key); } }
                    if phase.contains('3') && !matches!(start, Start::Rules(..)) { numbers(&mut l, &of, &d, &key, year); }
                    if phase.contains('4') && !matches!(start, Start::Rules(..)) { let some: Vec<_> = (0..2).map(|_| { at += 1; leagues[at % leagues.len()].clone() }).collect(); under(&mut l, &of, &d, &mut c, &key, year, &some, 1 + (at % 3) as i64); }
                    if d.findings(Lang::En).iter().any(|f| d.blocks(f)) { continue; }
                    if good.len() < 3 || matches!(start, Start::Set(_) | Start::Bare) { good.push((d, of)); }
                }
            }
        }
        if phase.contains('2') && !good.is_empty() {
            let (d, of) = good.swap_remove(r.n(good.len()));
            let mut l2 = |l: &mut Log, r: &mut Rng| {
                let key = country::key_of_nation(&d, *id).unwrap();
                let mut d = d.clone();
                let mut story = String::new();
                let mut errors_before = d.findings(Lang::En).iter().filter(|f| d.blocks(f)).count();
                for _ in 0..4 {
                    let before = d.clone();
                    let what = random_edit(r, &mut d, &key, year);
                    if what.contains("!!") || what.contains("refused") { l.say("EDIT", &of, &what); }
                    story += &format!(" | {what}");
                    let e: Vec<_> = d.findings(Lang::En).into_iter().filter(|f| d.blocks(f)).collect();
                    if e.len() > errors_before { l.say("EDIT_ERROR", &format!("{of}: {what}"), &format!("{} {} {}", e[0].file, e[0].path, e[0].message)); d = before; } else { errors_before = e.len(); }
                }
                // some competitions are not wanted
                let all = country::comps_of(&d, &key);
                let out: BTreeSet<String> = all.iter().filter(|_| r.n(4) == 0).cloned().collect();
                let whole = country::without(&d, &out, &p, year, Lang::En);
                story += &format!(" | without {out:?}");
                let of2 = format!("{of}{story}");
                check(l, &format!("[after] {of2}"), &p, &whole, &key, year);
                let mut q = p.clone();
                country::put(&mut q, &whole, &p);
                if !keys_changed(&q, &whole).is_empty() { l.say("PUT", &of2, &format!("{:?}", keys_changed(&q, &whole))); }
                // a new division under each bottom
                let nat = key.trim_start_matches("nation:").to_string();
                for b in country::bottoms(&q, &key) {
                    let sources = [b.clone(), "eng_prm".into(), "arg_prm".into(), "mex_first".into(), "sco_prm".into(), "ger_regional".into(), "bra_nat_first".into(), "ita_ser_c1a".into(), "usa_mls".into()];
                    let f0 = sources[r.n(sources.len())].clone();
                    if q.file(&f0).is_none() { continue; }
                    let n = NewCompetition { from: f0.clone(), nation: Some(nat.clone()), confederation: None, comp: None, name: "Under Division".into(), short: String::new(), abbreviation: String::new(), reputation: 5 };
                    match wizard::competition(&q, &n, year, Lang::En) {
                        Err(e) => l.say("UNDER_REFUSED", &of2, &format!("{f0}: {e}")),
                        Ok(mut files) => {
                            let before = q.clone();
                            country::connect(&q, &mut files, &b, 1 + r.n(4) as i64);
                            q.change(files.into_iter().map(|(k, f)| (k, Some(f))).collect(), None, "");
                            check(l, &format!("[under {b} from {f0}] {of2}"), &before, &q, &key, year);
                        }
                    }
                }
                // save, load, undo
                let wrong = q.findings(Lang::En).into_iter().filter(|f| q.blocks(f)).count();
                new_folder(&from, &work);
                match q.save(Lang::En) {
                    Err(e) => { if wrong == 0 { l.say("SAVE", &of2, &e); } }
                    Ok(_) => {
                        let again = Project::open(&work);
                        for k in keys_changed(&q, &again) {
                            let (a, b) = (q.file(&k), again.file(&k));
                            let paths = a.zip(b).map(|(a, b)| super::changes::differences(a, b));
                            l.say("READ_BACK", &of2, &format!("{k}: {:?}", paths.map(|p| p.into_iter().take(6).collect::<Vec<_>>())));
                        }
                        let e: Vec<_> = again.findings(Lang::En).into_iter().filter(|f| f.level == Level::Error).collect();
                        let e0: BTreeSet<String> = q.findings(Lang::En).into_iter().filter(|f| f.level == Level::Error).map(|f| f.file + &f.path).collect();
                        for f in e.iter().filter(|f| !e0.contains(&(f.file.clone() + &f.path))).take(3) { l.say("ERROR_READ_BACK", &of2, &format!("{} {} {}", f.file, f.path, f.message)); }
                    }
                }
                while q.undo().is_some() || q.can_undo() {}
                if !keys_changed(&p, &q).is_empty() { l.say("UNDO", &of2, &format!("{:?}", keys_changed(&p, &q))); }
            };
            if catch_unwind(AssertUnwindSafe(|| l2(&mut l, &mut r))).is_err() { l.say("PANIC", &of, "phase 2"); }
        }
        if i % 20 == 0 { println!("{i} {name} {:?} {:?}", t0.elapsed(), l.1); }
    }
    println!("{:?}\n{:#?}", t0.elapsed(), l.1);
    let _ = Edit { path: String::new(), value: None };
}



