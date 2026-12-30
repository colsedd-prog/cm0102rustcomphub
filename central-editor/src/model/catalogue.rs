//! The catalogue of formats (docs/COMPETITION_FILES.md §11.1): a folder beside the program, with every
//! competition as it is or was really played, a file for each in the folder of its place and era. What the list shows comes
//! from the index, read in one go; the files of a set are read when it is opened. A competition, or a whole set, goes into the
//! project as an import does (`exchange`), with what it cannot go without.

use super::bracket::bracket;
use super::changes::differences;
use super::dates::played;
use super::exchange::{self, Import};
use super::menus::{group_of, without_comps, Group};
use super::project::{is_comp, key_of, over_another, read_file, Project, Said, Status};
use super::stages::blocks;
use super::tree::fold;
use super::wizard::other_comps;
use super::years::in_year;
use crate::hub::calendar::Day;
use crate::hub::database::Database;
use crate::hub::json::{object, Json};
use crate::hub::lang::{pick, Lang};
use crate::hub::pack::{names, optional, original, tables, write_ids, FAMILIES};
use crate::hub::schema::words::CONFEDERATIONS;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// The name of the folder, beside the program.
pub const FOLDER: &str = "catalogo";
const INDEX: &str = "indice.json";
const FORMATS: &str = "modelos.json";
/// What a set says of itself.
const SET: &str = "_pacote.json";
/// The place of the national teams, which is of no confederation.
const TEAMS: &str = "selecoes";

/// One of the ways a competition is played.
pub struct Format {
    pub id: String,
    pub name: Said,
    pub about: Said,
}

/// A line of the list: a competition of an era.
pub struct Comp {
    pub id: String,
    pub name: String,
    pub set: usize,
    pub format: Option<usize>,
    pub clubs: Option<i64>,
    /// The leagues come before the cups, and these before the super cups.
    kind: u8,
    /// How it is played.
    pub text: Said,
    folded: String,
}

/// The competitions of a place in an era.
pub struct Set {
    /// Its folder: "aut/2026".
    pub id: String,
    pub place: usize,
    pub year: i32,
    pub label: Said,
    pub era: String,
    pub about: Said,
    /// Whether it has the rules of the country.
    pub nation: bool,
    /// The competitions that are not played with it.
    off: Vec<String>,
    pub comps: Range<usize>,
}

pub struct Place {
    pub name: Said,
    /// A country; else a confederation, the world or the national teams.
    pub country: bool,
    /// The names a database may give the country, by the newest file of it.
    pub nation: Option<Vec<String>>,
    /// The newest first.
    pub sets: Vec<usize>,
    order: usize,
}

pub struct Catalogue {
    pub folder: PathBuf,
    pub formats: Vec<Format>,
    pub places: Vec<Place>,
    pub sets: Vec<Set>,
    pub comps: Vec<Comp>,
    /// The files that could not be read, and why.
    pub unread: Vec<(String, String)>,
    /// What `stamp` said of the folder when it was read.
    pub stamp: u64,
}

/// A number that is another once a set, or a file of one, is put in the folder or taken out of it, or the index is made again.
pub fn stamp(folder: &Path) -> u64 {
    let mut out = DefaultHasher::new();
    let mut see = |at: PathBuf| (at.metadata().and_then(|m| m.modified()).ok(), at).hash(&mut out);
    see(folder.join(INDEX));
    inside(folder, None).into_iter().for_each(|place| inside(&folder.join(&place), None).into_iter().for_each(|era| see(folder.join(&place).join(era))));
    out.finish()
}

/// The files of a set, by key.
pub struct Open {
    pub set: usize,
    pub files: BTreeMap<String, Json>,
    /// The competitions in the order they are shown, each part with its name; one part alone has none.
    pub parts: Vec<(Said, Vec<String>)>,
    /// What the nation's file of each era of the place says of itself.
    nations: Vec<(usize, Said)>,
}

/// What the project has in the place of a file of the catalogue.
#[derive(Clone, PartialEq, Debug)]
pub enum There {
    Nothing,
    /// The original's, or what the game makes of it for the open database.
    Original,
    /// The one of another era of the catalogue.
    Era(String),
    /// One made or changed by the player.
    Mine,
    /// The very one, as it is in the catalogue or with changes of the player's.
    This { changed: bool },
}

/// Why a file goes along.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Why {
    Asked,
    /// It is of the same ladder: clubs go up and down between the two.
    Ladder,
    /// The other is not held without it.
    Needed,
    /// Clubs of the other come from it, and the project does not have it.
    Source,
    /// The two are played together: one sends clubs to a stage of the other.
    Together,
    /// One of the others that go along brings it, for a reason like these.
    Also,
    /// The rules of the country.
    Nation,
    /// The country of the project, which has to have the new ones in its list.
    Listed,
}

/// What the person says of what goes along; without a word, what is best.
#[derive(Clone, Copy, PartialEq, Default)]
pub struct Take {
    /// The rules of the country.
    pub nation: Option<bool>,
    /// The competitions the clubs come from that the project has otherwise.
    pub sources: bool,
}

/// What comes of using a competition, or a set.
#[derive(Default)]
pub struct Plan {
    /// The files that go into the project, and why each one does.
    pub goes: Vec<(String, Why)>,
    /// What the project has in the place of each file of the set.
    pub had: BTreeMap<String, There>,
    /// Whether the rules of the country go too, when that is for the person to say.
    pub nation: Option<bool>,
    /// The competitions the clubs come from that the project has otherwise: they stay as they are, unless they are asked for.
    pub sources: Vec<String>,
    /// Of another era of the catalogue: they go out of the project.
    pub leaves: Vec<String>,
    /// The ones that are turned off with it.
    pub off: Vec<String>,
}

/// Files the project has from a set as the catalogue had it before.
#[derive(Clone, PartialEq, Debug)]
pub struct Older {
    pub set: usize,
    pub keys: Vec<String>,
    /// Whether they are as they came. The ones of an editor that did not write that down may have changes of the player's.
    pub sure: bool,
}

/// What a file of the catalogue was when it went into the project (`about.as_used`): what is played, whatever the order of the
/// members. Another number later says that the player changed it.
fn mark(file: &Json) -> String {
    fn walk(v: &Json, path: &str, out: &mut u64) {
        match v {
            Json::Null => {}
            Json::Obj(m) => m.iter().for_each(|(k, x)| walk(x, &format!("{path}.{k}"), out)),
            Json::Arr(a) => a.iter().enumerate().for_each(|(i, x)| walk(x, &format!("{path}.{i}"), out)),
            _ => *out = out.wrapping_add(format!("{path}={}", v.text()).bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))),
        }
    }
    let mut out = 0;
    file.members().iter().filter(|m| !["format", "version", "kind", "source"].contains(&m.0.as_str()) && !NOT_PLAYED.contains(&m.0.as_str())).for_each(|m| walk(&m.1, &m.0, &mut out));
    format!("{out:016x}")
}

/// Whether a file is as the catalogue had it when it was used; `None` for one that does not say.
fn untouched(file: &Json) -> Option<bool> {
    file.at("about.as_used").str().filter(|m| !m.is_empty()).map(|m| m == mark(file))
}

/// A stage of a season, or the ones side by side: its name and each day it plays, once.
pub struct Phase {
    pub name: String,
    pub days: Vec<Day>,
    /// How many rounds the longest of them has.
    pub rounds: usize,
    pub knockout: bool,
}

impl Phase {
    pub fn first(&self) -> Day {
        self.days[0]
    }

    pub fn last(&self) -> Day {
        self.days[self.days.len() - 1]
    }
}

/// What is said in the two languages, or one text for both.
fn both(v: &Json) -> Said {
    ["en", "pt"].map(|l| v.str().or(v.get(l).str()).unwrap_or("").to_string())
}

/// The folders, or the files that end so, inside one, by name.
fn inside(folder: &Path, end: Option<&str>) -> Vec<String> {
    let all = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let mut out: Vec<String> = all.filter(|e| e.path().is_dir() == end.is_none()).map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| end.is_none_or(|x| n.ends_with(x))).collect();
    out.sort();
    out
}

/// The name a file of a competition goes by.
fn name_of(file: &Json) -> String {
    let new = file.at("new_competition.name");
    [file.get("label"), new, new.get("pt"), file.at("identity.db")].into_iter().find_map(Json::str).unwrap_or(file.get("id").str().unwrap_or("?")).to_string()
}

/// The catalogue in a folder the person points at: the folder itself, or the one inside it.
pub fn find(folder: &Path) -> Option<PathBuf> {
    let is = |f: &PathBuf| [INDEX, FORMATS].iter().any(|n| f.join(n).is_file());
    [folder.to_path_buf(), folder.join(FOLDER), folder.join("central").join(FOLDER)].into_iter().find(is)
}

/// What the folder of a place has: its eras, each with the names of its files and what it says of itself, and the name the
/// nation has in the databases.
struct Found {
    place: String,
    eras: Vec<(String, Vec<String>, Json)>,
    db: Option<Vec<String>>,
}

fn look(folder: &Path, place: &str) -> Found {
    let eras: Vec<_> = inside(&folder.join(place), None).into_iter().filter_map(|era| {
        let at = folder.join(place).join(&era);
        let names = inside(&at, Some(".json"));
        (!names.is_empty()).then(|| (era, names, read_file(&at.join(SET)).unwrap_or(Json::Null)))
    }).collect();
    let newest = eras.iter().rev().find_map(|(era, names, _)| Some(folder.join(place).join(era).join(names.iter().find(|n| n.starts_with("nation_"))?)));
    let db = newest.and_then(|n| read_file(&n).ok()).map(|f| names(&f).map(str::to_string).collect::<Vec<_>>()).filter(|n| !n.is_empty());
    Found { place: place.to_string(), eras, db }
}

/// `look` for every place, some at once: a catalogue has hundreds.
fn look_at_all(folder: &Path) -> Vec<Found> {
    let (places, next) = (inside(folder, None), AtomicUsize::new(0));
    let some = || std::iter::from_fn(|| places.get(next.fetch_add(1, Relaxed)).map(|p| look(folder, p))).collect::<Vec<_>>();
    let mut out: Vec<Found> = std::thread::scope(|s| {
        let all: Vec<_> = (0..8).map(|_| s.spawn(some)).collect();
        all.into_iter().flat_map(|t| t.join().unwrap_or_default()).collect()
    });
    out.sort_by(|a, b| a.place.cmp(&b.place));
    out
}

impl Catalogue {
    /// The list of a folder. A set the index does not have, or has otherwise than its folder, is read from its files.
    pub fn read(folder: &Path) -> Catalogue {
        let mut out = Catalogue { folder: folder.to_path_buf(), formats: Vec::new(), places: Vec::new(), sets: Vec::new(), comps: Vec::new(), unread: Vec::new(), stamp: stamp(folder) };
        let mut read = |name: String| read_file(&folder.join(&name)).map_err(|e| out.unread.push((name, e))).unwrap_or(Json::Null);
        let optional = |name: &str| folder.join(name).is_file();
        let index = if optional(INDEX) { read(INDEX.to_string()) } else { Json::Null };
        let formats = if optional(FORMATS) { read(FORMATS.to_string()) } else { Json::Null };
        out.formats = formats.get("models").arr().iter().map(|m| Format { id: m.get("id").str().unwrap_or("?").to_string(), name: both(m.get("name")), about: both(m.get("about")) }).collect();
        let mut listed: BTreeMap<&str, Vec<&Json>> = BTreeMap::new();
        index.get("competitions").arr().iter().for_each(|c| listed.entry(c.get("in").str().unwrap_or("")).or_default().push(c));
        for Found { place, eras, db } in look_at_all(folder) {
            for (era, names, says) in eras {
                let id = format!("{place}/{era}");
                let comps: Vec<&str> = names.iter().map(|n| n.trim_end_matches(".json")).filter(|n| !n.starts_with('_') && !n.starts_with("nation_") && *n != "world").collect();
                let rows = listed.get(id.as_str()).filter(|rows| rows.len() == comps.len() && rows.iter().all(|r| r.get("id").str().is_some_and(|i| comps.contains(&i))));
                let first = out.comps.len();
                let set = out.sets.len();
                match rows {
                    Some(rows) => rows.iter().for_each(|r| out.comps.push(Comp::of(r, r.get("name").str().map_or_else(|| both(r.get("name"))[1].clone(), str::to_string), r.get("clubs"), r.get("type"), r, set, &out.formats))),
                    None => for n in comps {
                        let name = format!("{id}/{n}.json");
                        match read_file(&folder.join(&name)) {
                            Ok(f) => out.comps.push(Comp::of(&f, name_of(&f), f.at("table.clubs"), f.at("class.type"), f.get("about"), set, &out.formats)),
                            Err(e) => out.unread.push((name, e)),
                        }
                    },
                }
                let era = says.get("era").str().filter(|t| !t.is_empty()).unwrap_or(&era).to_string();
                let label = Some(both(says.get("label"))).filter(|l| l.iter().any(|t| !t.is_empty())).unwrap_or_else(|| [0, 1].map(|_| format!("{place} {era}")));
                let nation = names.iter().any(|n| n.starts_with("nation_"));
                let off = says.get("inactive").arr().iter().filter_map(|i| i.str().map(str::to_string)).collect();
                let year = id.split('/').nth(1).and_then(|y| y.parse().ok()).unwrap_or(0);
                out.sets.push(Set { id, place: out.places.len(), year, label, era, about: both(says.get("about")), nation, off, comps: first..out.comps.len() });
            }
            let mut sets: Vec<usize> = (0..out.sets.len()).filter(|s| out.sets[*s].place == out.places.len()).collect();
            sets.sort_by_key(|s| std::cmp::Reverse(out.sets[*s].year));
            if let Some(newest) = sets.first().map(|s| &out.sets[*s]) {
                let order = CONFEDERATIONS.iter().position(|c| c.0 == place).map_or(if place == TEAMS { 0 } else { 99 }, |i| i + 1);
                let name = match CONFEDERATIONS.iter().find(|c| c.0 == place) {
                    Some(c) => [c.1, c.2].map(str::to_string),
                    None if place == TEAMS => ["National teams", "Seleções"].map(str::to_string),
                    // the name of the set without its era; in English, the one the nation has in the databases
                    None => {
                        let [en, pt] = newest.label.clone().map(|l| l.trim_end_matches(newest.era.as_str()).trim().to_string());
                        [db.as_ref().and_then(|n| n.first().cloned()).filter(|_| en == pt).unwrap_or(en), pt]
                    }
                };
                out.places.push(Place { name, country: order == 99, nation: db, sets, order });
            }
        }
        for c in &mut out.comps {
            let (set, format) = (&out.sets[c.set], c.format.map(|f| out.formats[f].name.join(" ")).unwrap_or_default());
            c.folded = fold(&[c.name.as_str(), &out.places[set.place].name.join(" "), &set.label.join(" "), &set.era, &format, &c.id.replace('_', " ")].join(" "));
        }
        out
    }

    /// The places in the order of the list: the national teams, the confederations and then the countries by name.
    pub fn order(&self, lang: Lang) -> Vec<usize> {
        let mut out: Vec<usize> = (0..self.places.len()).collect();
        out.sort_by_key(|i| (self.places[*i].order, fold(&self.places[*i].name[lang as usize])));
        out
    }

    /// The eras there are, by the year of their folders, the newest first, each with how many competitions it has.
    pub fn eras(&self) -> Vec<(i32, usize)> {
        let mut out: BTreeMap<i32, usize> = BTreeMap::new();
        self.sets.iter().for_each(|s| *out.entry(s.year).or_default() += s.comps.len());
        out.into_iter().rev().collect()
    }

    /// The era of a set in words: the catalogue writes "2004/05 a 2008/09".
    pub fn era(&self, set: usize, lang: Lang) -> String {
        self.sets[set].era.replace(" a ", pick(lang, " to ", " a "))
    }

    /// The name of a set; one that has it in one language alone has it in Portuguese.
    pub fn title(&self, set: usize, lang: Lang) -> String {
        let s = &self.sets[set];
        match lang {
            Lang::En if s.label[0] == s.label[1] => format!("{} {}", self.places[s.place].name[0], self.era(set, lang)),
            _ => s.label[lang as usize].clone(),
        }
    }

    /// Whether a competition has every one of these words, in its name, its place, its era or its format.
    pub fn has(&self, comp: usize, words: &[&str]) -> bool {
        words.iter().all(|w| self.comps[comp].folded.contains(w))
    }

    /// Puts competitions in the order they are shown when their set is not open: the leagues first, and by name.
    pub fn sort(&self, comps: &mut [usize]) {
        comps.sort_by_key(|i| (self.comps[*i].kind, &self.comps[*i].folded));
    }

    /// The competitions the project plays as this catalogue has them: what a file says of itself goes with it.
    pub fn used(&self, p: &Project) -> Vec<bool> {
        self.comps.iter().map(|c| p.file(&c.id).is_some_and(|f| self.is_of(f, c.set, &c.text))).collect()
    }

    /// Whether a file of the project is the one of a set: it says so since it was used; one put in the folder by hand says of
    /// itself the same as the catalogue's.
    fn is_of(&self, now: &Json, set: usize, text: &Said) -> bool {
        match now.at("about.set").str() {
            Some(s) => s == self.sets[set].id,
            None => {
                let of = both(now.get("about"));
                (0..2).any(|l| !text[l].is_empty() && of[l] == text[l])
            }
        }
    }

    /// Reads the files of a set. What they say of themselves is what the list shows of them from then on: the index may be older.
    pub fn open(&mut self, set: usize) -> Open {
        let id = self.sets[set].id.clone();
        let folder = self.folder.join(&id);
        let mut files = BTreeMap::new();
        for name in inside(&folder, Some(".json")).into_iter().filter(|n| !n.starts_with('_')) {
            let read = read_file(&folder.join(&name)).and_then(|f| key_of(&f).map(|k| (k, f)).ok_or("no id".to_string()));
            match read {
                Ok((key, file)) => _ = files.insert(key, file),
                Err(e) => {
                    let name = format!("{id}/{name}");
                    if !self.unread.iter().any(|u| u.0 == name) {
                        self.unread.push((name, e));
                    }
                }
            }
        }
        for c in &mut self.comps[self.sets[set].comps.clone()] {
            if let Some(f) = files.get(&c.id) {
                let says = f.get("about");
                (c.text, c.clubs) = (both(says), f.at("table.clubs").int());
                c.format = says.get("model").str().and_then(|m| self.formats.iter().position(|x| x.id == m));
            }
        }
        let nations = match files.keys().find(|k| k.starts_with("nation:")) {
            Some(key) => self.places[self.sets[set].place].sets.iter().filter_map(|s| {
                let name = format!("nation_{}.json", &key["nation:".len()..]);
                Some((*s, both(read_file(&self.folder.join(&self.sets[*s].id).join(name)).ok()?.get("about"))))
            }).collect(),
            None => Vec::new(),
        };
        Open { set, parts: parts(&files), files, nations }
    }

    /// What the project has in the place of a file of a set.
    pub fn there(&self, p: &Project, open: &Open, key: &str) -> There {
        let (Some(file), Some(now), Some(entry)) = (open.files.get(key), p.file(key), p.entry(key)) else { return There::Nothing };
        if self.is_of(now, open.set, &both(file.get("about"))) {
            let ours = if key.starts_with("nation:") { open.pruned(file, &[], &|k| p.file(k).is_none()) } else { file.clone() };
            let ours = exchange::placed(p, key, &open.with_ids(p, ours)).0;
            let of_no_one = |path: &String| NOT_PLAYED.iter().any(|k| path.starts_with(k));
            return There::This { changed: !differences(&ours, now).iter().all(of_no_one) };
        }
        let era = match key.starts_with("nation:") {
            true => open.nations.iter().find(|n| self.is_of(now, n.0, &n.1)).map(|n| n.0),
            false => self.comps.iter().find(|c| c.id == key && self.is_of(now, c.set, &c.text)).map(|c| c.set),
        };
        match era {
            Some(set) => There::Era(self.sets[set].era.clone()),
            None if entry.status() == Status::Original => There::Original,
            None => There::Mine,
        }
    }

    /// The files of the player's that came from a set the catalogue has otherwise now. One he changed since is his.
    pub fn older(&mut self, p: &Project) -> Vec<Older> {
        let mut out: Vec<Older> = Vec::new();
        for (key, f) in p.files().filter(|(k, _)| p.entry(k).is_some_and(|e| e.is_mine())) {
            let Some(set) = f.at("about.set").str().and_then(|s| self.sets.iter().position(|x| x.id == s)) else { continue };
            let sure = match untouched(f) {
                Some(false) => continue,
                None if p.in_a_pack(key) => continue,
                known => known.is_some(),
            };
            match out.iter_mut().find(|o| (o.set, o.sure) == (set, sure)) {
                Some(o) => o.keys.push(key.clone()),
                None => out.push(Older { set, keys: vec![key.clone()], sure }),
            }
        }
        for o in &mut out {
            let open = self.open(o.set);
            o.keys.retain(|k| self.there(p, &open, k) == There::This { changed: true });
        }
        out.retain(|o| !o.keys.is_empty());
        out
    }

    /// Puts the files as the catalogue has them now in the place of older ones, in one step of undo. How many they are.
    pub fn renew(&mut self, p: &mut Project, older: &Older, lang: Lang) -> Result<usize, String> {
        let open = self.open(older.set);
        let why = |k: &String| if is_comp(k) { Why::Asked } else { Why::Nation };
        let plan = Plan { goes: older.keys.iter().map(|k| (k.clone(), why(k))).collect(), ..Plan::default() };
        let mut import = self.import(p, &open, &plan, lang)?;
        import.on = false; // one that is off stays so
        Ok(import.put(p).len())
    }

    /// The name of each country in the two languages, by the names it goes by and by its id.
    pub fn nation_names(&self) -> BTreeMap<String, Said> {
        let mut out = BTreeMap::new();
        for x in self.places.iter().filter(|x| x.country && x.name.iter().all(|n| !n.is_empty())) {
            let id = x.sets.first().and_then(|s| self.sets[*s].id.split('/').next()).unwrap_or("");
            for name in x.name.iter().chain(x.nation.iter().flatten()).map(String::as_str).chain([id]) {
                // (one set is of the clubs of two countries)
                let alone = || [" and Liechtenstein", " e Liechtenstein"].into_iter().zip(&x.name).map(|(other, n)| n.trim_end_matches(other).to_string()).collect::<Vec<_>>();
                out.entry(fold(name)).or_insert_with(|| alone().try_into().unwrap_or_default());
            }
        }
        out
    }

    /// What comes of using a competition of a set, or all of it.
    pub fn plan(&self, p: &Project, open: &Open, asked: Option<&str>, take: Take) -> Plan {
        let set = &self.sets[open.set];
        let comps: BTreeMap<&str, &Json> = open.files.iter().filter(|(k, _)| is_comp(k)).map(|(k, f)| (k.as_str(), f)).collect();
        let state: BTreeMap<&str, There> = open.files.keys().map(|k| (k.as_str(), self.there(p, open, k))).collect();
        // a competition the project has as another era of this place has it
        let used = |k: &str| self.comps.iter().any(|c| c.id == k && c.set != open.set && self.sets[c.set].place == set.place && p.file(k).is_some_and(|f| self.is_of(f, c.set, &c.text)));
        let mut got: BTreeMap<&str, Why> = BTreeMap::new();
        let mut leaves: BTreeSet<&str> = BTreeSet::new();
        let mut plan = Plan::default();
        if let Some(asked) = asked {
            let today: BTreeMap<&str, &Json> = p.files().filter(|(k, _)| is_comp(k)).map(|(k, f)| (k.as_str(), f)).collect();
            let [cites, mine] = [&comps, &today].map(|all| all.iter().map(|(k, f)| (k.to_string(), cited(f, all))).collect::<BTreeMap<_, _>>());
            let (new, old) = (ladders(&comps), ladders(&today));
            let rows = |f: &Json| p.db.as_ref().map_or((None, None), |db| (db.comp(names(f)).map(|c| c.id), own_row(db, f)));
            let lent: Vec<(&str, i32)> = today.iter().filter_map(|(k, f)| match rows(f) { (Some(row), own) if own != Some(row) => Some((*k, row)), _ => None }).collect();
            // the nearest first, for the reason to be the one of the competition that was asked for; without a reason, one that leaves
            let mut todo: VecDeque<(&str, Option<Why>)> = comps.get_key_value(asked).map(|c| (*c.0, Some(Why::Asked))).into_iter().collect();
            let mut others = BTreeSet::new();
            while let Some((k, why)) = todo.pop_front() {
                if got.contains_key(k) || leaves.contains(k) {
                    continue;
                }
                // one that rests on what is not there any more: this set has it otherwise, or it goes with the era it is of
                let mut after = |j: &str| match comps.get_key_value(j) {
                    Some(c) => todo.push_back((*c.0, Some(Why::Also))),
                    None => todo.extend(today.get_key_value(j).filter(|c| used(c.0)).map(|c| (*c.0, None))),
                };
                let Some(why) = why else {
                    leaves.insert(k);
                    mine.iter().filter(|c| c.1.contains_key(k)).for_each(|c| after(c.0));
                    continue;
                };
                got.insert(k, why);
                // the one of the original's that has its row in this database (`names_here`)
                if let Some(row) = rows(comps[k]).1 {
                    lent.iter().filter(|x| x.0 != k && x.1 == row).for_each(|x| after(x.0));
                }
                if !matches!(state[k], There::Nothing | There::This { .. }) {
                    // the ones that take clubs from a stage of it, and the levels its ladder no longer has
                    mine.iter().filter(|(j, c)| *j != k && c.get(k) == Some(&true)).for_each(|c| after(c.0));
                    old.iter().filter(|l| l.contains(&k)).flatten().filter(|j| !new.iter().any(|l| l.contains(&k) && l.contains(j))).for_each(|j| after(j));
                }
                let mut add = |j: &str, reason: Why| todo.extend(comps.get_key_value(j).map(|c| (*c.0, Some(if why == Why::Asked { reason } else { Why::Also }))));
                new.iter().filter(|l| l.contains(&k)).flatten().for_each(|j| add(j, Why::Ladder));
                comps[k].get("needs").arr().iter().filter_map(Json::str).for_each(|j| add(j, Why::Needed));
                TOGETHER.iter().chain(&FAMILIES).filter(|t| t.contains(&k)).flat_map(|t| t.iter()).for_each(|j| add(j, Why::Together));
                for (j, by_place) in &cites[k] {
                    match state[j.as_str()] {
                        There::Nothing => add(j, Why::Source),
                        There::This { .. } => {}
                        _ if *by_place => add(j, Why::Together),
                        _ => {
                            others.extend(comps.get_key_value(j.as_str()).map(|c| *c.0));
                            if take.sources {
                                add(j, Why::Source);
                            }
                        }
                    }
                }
                cites.iter().filter(|(j, c)| c.get(k) == Some(&true) && !matches!(state[j.as_str()], There::Nothing | There::This { .. })).for_each(|c| add(c.0, Why::Together));
            }
            plan.sources = others.into_iter().filter(|k| take.sources || !got.contains_key(k)).map(str::to_string).collect();
        } else {
            got.extend(comps.keys().map(|k| (*k, Why::Asked)));
            leaves.extend(self.comps.iter().map(|c| c.id.as_str()).filter(|k| !got.contains_key(k) && used(k)));
            plan.off = set.off.iter().filter(|k| open.files.get(*k).or(p.file(k)).is_some_and(|f| optional(k, f))).cloned().collect();
        }
        plan.leaves = leaves.into_iter().map(str::to_string).collect();

        let mut goes: Vec<(&str, Why)> = Vec::new();
        for (k, why) in got {
            match state[k] {
                There::This { changed } if why != Why::Asked || !changed => {}
                _ => goes.push((k, why)),
            }
        }
        // in the order they are shown
        let place = |k: &str| open.parts.iter().flat_map(|x| &x.1).position(|x| x == k);
        goes.sort_by_key(|(k, why)| (*why, place(k)));
        if let Some((nation, there)) = state.iter().find(|s| !is_comp(s.0)) {
            // a league is played by the season and the squads of its country; a cup fits in the ones there are, unless its cards are
            // judged by a body that only the country of the set has
            let bodies = |n: Option<&Json>| n.map_or(&[][..], |n| n.get("discipline").arr()).iter().filter_map(|b| b.get("id").str().map(str::to_string)).collect::<Vec<_>>();
            let (ours, now) = (bodies(open.files.get(*nation)), bodies(p.file(nation)));
            let goes_one = |is: &dyn Fn(&Json) -> bool| goes.iter().any(|g| is(comps[g.0]));
            let league = goes_one(&|f| f.at("class.type").str() == Some("league"));
            let judged = goes_one(&|f| f.at("constructor.discipline").str().is_some_and(|b| ours.iter().any(|x| x == b) && !now.iter().any(|x| x == b)));
            let taken = match there {
                There::Nothing => true,
                There::This { changed } => asked.is_none() && *changed,
                there => {
                    let taken = take.nation.unwrap_or(asked.is_none() || judged || *there == There::Original && league);
                    plan.nation = asked.map(|_| taken);
                    taken
                }
            };
            if taken {
                goes.push((nation, Why::Nation));
            } else if self.nation(p, open, nation, &goes, &plan.leaves).is_some_and(|n| Some(&n) != p.file(nation)) {
                goes.push((nation, Why::Listed));
            }
        }
        plan.goes = goes.into_iter().map(|(k, why)| (k.to_string(), why)).collect();
        plan.had = state.into_iter().map(|(k, there)| (k.to_string(), there)).collect();
        plan
    }

    /// The nation of the project once some competitions go in and others out: with the new ones in its list and, when it is of this
    /// very set, in everything the set's file says of them, with what the player changed in it.
    fn nation(&self, p: &Project, open: &Open, key: &str, goes: &[(&str, Why)], leaves: &[String]) -> Option<Json> {
        let (ours, now) = (open.files.get(key)?, p.file(key)?);
        let after = |k: &str| gone(p, goes, leaves, k);
        if let There::This { .. } = self.there(p, open, key) {
            let whole = |gone: &dyn Fn(&str) -> bool| exchange::placed(p, key, &open.pruned(ours, &[], gone)).0;
            return over_another(Some(&whole(&|k| p.file(k).is_none())), Some(now), Some(&whole(&after)));
        }
        let mut out = open.pruned(now, leaves, &after);
        // a nation of the original's has every new competition of its own, without the list; a new nation has the ones of its list
        // alone, and so has any the few of the library that the original has only by name (the Tercera)
        let mut list = out.get("competitions").arr().to_vec();
        let new = |k: &str| (original(key).is_none() || original(k).is_some()) && !list.iter().any(|c| c.get("id").str() == Some(k));
        let new: Vec<Json> = goes.iter().filter(|g| is_comp(g.0) && new(g.0)).map(|g| object([("id", g.0.into())])).collect();
        if !list.is_empty() && !new.is_empty() {
            list.extend(new);
            out.set("competitions", list);
        }
        Some(out)
    }

    /// What a plan puts in the project, as a pack that is imported.
    pub fn import(&self, p: &Project, open: &Open, plan: &Plan, lang: Lang) -> Result<Import, String> {
        let set = &self.sets[open.set];
        let goes: Vec<(&str, Why)> = plan.goes.iter().map(|(k, why)| (k.as_str(), *why)).collect();
        let mut files: Vec<Json> = goes.iter().filter_map(|(k, why)| {
            let file = open.files.get(*k)?;
            let mut file = match why {
                Why::Listed => {
                    let mut n = open.with_ids(p, self.nation(p, open, k, &goes, &plan.leaves)?);
                    // as it came, with the new ones in its list, it still is
                    match p.file(k).and_then(untouched) {
                        Some(true) => _ = n.remove("about.as_used"),
                        None if n.at("about.set").str().is_some() => _ = n.set("about.as_used", ""),
                        _ => {}
                    }
                    return Some(n);
                }
                Why::Nation => open.pruned(file, &[], &|k| gone(p, &goes, &plan.leaves, k)),
                _ => file.clone(),
            };
            file.set("about.set", set.id.as_str());
            Some(open.with_ids(p, file))
        }).collect();
        if let Some(db) = &p.db {
            let stay = p.files().filter(|(k, _)| is_comp(k) && !goes.iter().any(|g| g.0 == *k)).map(|x| x.1);
            names_here(db, &mut files, stay);
        }
        let list = |of: &[String]| of.iter().map(|k| Json::from(k.as_str())).collect::<Vec<_>>();
        let pack = object([("format", "cm0102-central".into()), ("version", 2i64.into()), ("kind", "pack".into()), ("id", set.id.replace('/', "_").into()), ("label", self.title(open.set, lang).into()),
            ("era", set.era.as_str().into()), ("files", files.into()), ("inactive", list(&plan.off).into())]);
        // a pack without files is refused, and here it may only take some out
        let mut out = if goes.is_empty() { Import { off: plan.off.clone(), turn_off: true, ..Import::default() } } else { exchange::of(p, pack, lang)? };
        for (k, f) in out.files.iter_mut().filter(|(_, f)| f.at("about.set").str() == Some(&set.id) && f.at("about.as_used").is_null()) {
            let as_used = mark(&p.as_kept(k, f.clone()));
            f.set("about.as_used", as_used);
        }
        (out.gone, out.on) = (plan.leaves.clone(), true);
        Ok(out)
    }

    /// Takes out of the project what it has of a set: the original's, or the one of a pack, comes back in its place, or nothing. How
    /// many files it was.
    pub fn take_out(&self, p: &mut Project, open: &Open) -> usize {
        let used = open.files.keys().filter(|k| p.entry(k).is_some_and(|e| e.is_mine()) && matches!(self.there(p, open, k), There::This { .. }));
        let files: Vec<(String, Option<Json>)> = used.map(|k| (k.clone(), p.entry(k).and_then(|e| e.base().cloned()))).collect();
        let off = p.off().iter().filter(|k| !self.sets[open.set].off.contains(k)).cloned().collect();
        let count = files.len();
        p.change(files, Some(off), "");
        count
    }
}

impl Open {
    /// A file of the set with its clubs as the open database has them, looked for in the country of the set.
    fn with_ids(&self, p: &Project, mut file: Json) -> Json {
        if let Some(db) = &p.db {
            let nation: Vec<&Json> = self.files.iter().filter(|f| !is_comp(f.0)).map(|f| f.1).collect();
            write_ids(&mut file, &nation, db);
        }
        file
    }

    /// The file of a nation without what it says of the competitions that are not there, of the ones of the set, of its own list
    /// and of some others.
    fn pruned(&self, nation: &Json, others: &[String], gone: &dyn Fn(&str) -> bool) -> Json {
        let listed = nation.get("competitions").arr().iter().filter_map(|c| c.get("id").str());
        let all = self.files.keys().chain(others).map(String::as_str).filter(|k| is_comp(k)).chain(listed);
        let map: BTreeMap<String, Option<String>> = all.filter(|id| gone(id)).map(|id| (id.to_string(), None)).collect();
        if map.is_empty() {
            return nation.clone();
        }
        let gone = |id: &str| map.contains_key(id);
        Json::Obj(nation.members().iter().filter_map(|(k, v)| {
            let v = match k.as_str() {
                "competitions" => v.arr().iter().filter(|c| !c.get("id").str().is_some_and(gone)).cloned().collect::<Vec<_>>().into(),
                "menu" => without_comps(v.arr(), &gone).into(),
                _ if OWN.contains(&k.as_str()) => v.clone(),
                _ => other_comps(v, &map)?,
            };
            Some((k.clone(), v))
        }).collect())
    }
}

impl Comp {
    fn of(file: &Json, name: String, clubs: &Json, kind: &Json, says: &Json, set: usize, formats: &[Format]) -> Comp {
        let format = says.get("model").str().and_then(|m| formats.iter().position(|f| f.id == m));
        let kind = match kind.str() {
            Some("league") => 0,
            Some("super_cup") => 2,
            _ => 1,
        };
        Comp { id: file.get("id").str().unwrap_or("?").to_string(), name, set, format, clubs: clubs.int(), kind, text: both(says), folded: String::new() }
    }
}


/// The cups the hub plays together when one of them is played from its file (FORMATO §3.5), besides the ones of national teams.
const TOGETHER: [&[&str]; 1] = [&["uefa_champions_league", "uefa_cup", "uefa_intertoto_cup"]];

/// The names a file goes by are the database's, and what it says of itself and the options it offers are not played.
const NOT_PLAYED: [&str; 4] = ["identity", "new_competition", "about", "presets"];

/// The members of a competition that cite no other one by its id, or only in words.
const OWN: [&str; 9] = ["id", "about", "identity", "label", "source", "notes", "presets", "exe", "new_competition"];

/// The first of a competition's names that the database has, and not one that was given to a row of it for the original's sake.
fn own_name<'a>(db: &Database, file: &'a Json) -> Option<&'a str> {
    names(file).find(|n| db.has("competitions", n) == Some(true))
}

fn own_row(db: &Database, file: &Json) -> Option<i32> {
    db.comp(own_name(db, file)).map(|c| c.id)
}

/// Makes the names of the competitions that come good in the open database, with `stay`, the project's others. One it does not
/// have is made by the game. Where a row was given to one of the original's (the Mercosur's is the Sudamericana's now) and
/// another has it by its own name, the first goes to a row of its own, or is made too.
fn names_here<'a>(db: &Database, files: &mut [Json], stay: impl Iterator<Item = &'a Json>) {
    let row = |f: &Json| db.comp(names(f)).map(|c| c.id);
    let by_name = |f: &Json| own_row(db, f).filter(|own| row(f) == Some(*own));
    let mut taken: BTreeSet<i32> = stay.filter_map(by_name).collect();
    taken.extend(files.iter().filter_map(by_name));
    for f in files.iter_mut().filter(|f| f.get("kind").str() == Some("competition")) {
        let make = |f: &mut Json| if !f.has("new_competition") {
            f.set("new_competition", object([("name", name_of(f).into())]));
        };
        match row(f) {
            None => make(f),
            Some(row) if by_name(f).is_none() && taken.contains(&row) => match own_row(db, f).filter(|own| !taken.contains(own)) {
                Some(own) => {
                    let first = own_name(db, f).unwrap_or("").to_string();
                    let others: Vec<Json> = names(f).filter(|n| *n != first).map(Json::from).collect();
                    f.set("identity.db", first);
                    f.set("identity.db_aliases", others);
                    taken.insert(own);
                }
                None => {
                    f.set("identity.db", name_of(f));
                    f.remove("identity.db_aliases");
                    make(f);
                }
            },
            _ => {}
        }
    }
}

/// Whether a competition is not in the project once some go in and others out; the original's come back instead.
fn gone(p: &Project, goes: &[(&str, Why)], leaves: &[String], k: &str) -> bool {
    !goes.iter().any(|g| g.0 == k) && (p.file(k).is_none() || leaves.iter().any(|l| l == k) && original(k).is_none())
}

/// The competitions a file cites, each with whether it is by what only that edition of it has: a place in one of its stages
/// ("x:stage:1:2"), one of a cup beyond the two of the final ("x:7"), or its hosts.
fn cited(file: &Json, of: &BTreeMap<&str, &Json>) -> BTreeMap<String, bool> {
    fn walk(key: &str, v: &Json, of: &BTreeMap<&str, &Json>, out: &mut BTreeMap<String, bool>) {
        if OWN.contains(&key) {
            return;
        }
        if of.contains_key(key) {
            out.entry(key.to_string()).or_default();
        }
        if let Some(id) = v.get("of").str().filter(|id| key == "hosts" && of.contains_key(id)) {
            out.insert(id.to_string(), true);
        }
        if let Some(s) = v.str() {
            let mut parts = s.split(':');
            if let Some((id, file)) = parts.next().and_then(|id| of.get_key_value(id)) {
                let league = file.at("class.type").str() == Some("league");
                *out.entry(id.to_string()).or_default() |= parts.next().is_some_and(|place| place.parse::<i64>().map_or(true, |n| n > 2 && !league));
            }
        }
        v.members().iter().for_each(|m| walk(&m.0, &m.1, of, out));
        v.arr().iter().for_each(|x| walk("", x, of, out));
    }
    let mut out = BTreeMap::new();
    file.members().iter().for_each(|m| walk(&m.0, &m.1, of, &mut out));
    out
}

/// The ladders the files have, from the top, each with the league that has it.
fn ladders<'a>(all: &BTreeMap<&'a str, &'a Json>) -> Vec<Vec<&'a str>> {
    fn walk<'a>(v: &'a Json, all: &BTreeMap<&'a str, &'a Json>, out: &mut Vec<&'a str>) {
        if let Some(id) = v.str().filter(|id| all.contains_key(id) && !out.contains(id)) {
            out.push(id);
        }
        v.arr().iter().chain(v.members().iter().map(|m| &m.1)).for_each(|x| walk(x, all, out));
    }
    all.iter().filter(|x| !x.1.at("turnover.ladder").is_null()).map(|(k, f)| {
        let mut out = Vec::new();
        walk(f.at("turnover.ladder"), all, &mut out);
        if !out.contains(k) {
            out.insert(0, k);
        }
        out
    }).collect()
}

/// The competitions of a set as they are shown: of a country by what they are, the leagues from the top; of the others, by
/// confederation.
fn parts(files: &BTreeMap<String, Json>) -> Vec<(Said, Vec<String>)> {
    let above = |f: &Json| super::tree::cited(f.at("rules.league_above")).and_then(|up| files.get(up));
    let level = |f: &Json| std::iter::successors(above(f), |f| above(f)).take(files.len()).count();
    let ladders = ladders(&files.iter().map(|(k, f)| (k.as_str(), f)).collect());
    let in_ladder = |key: &str| ladders.iter().find_map(|l| l.iter().position(|k| *k == key));
    let mut of: BTreeMap<usize, Vec<(usize, String, &String)>> = BTreeMap::new();
    for (key, file) in files.iter().filter(|f| is_comp(f.0)) {
        let (part, place) = if file.at("identity.nation").is_null() {
            let confederation = file.at("identity.confederation").str();
            (10 + CONFEDERATIONS.iter().position(|c| Some(c.0) == confederation).unwrap_or(99), 0)
        } else {
            // a division played in groups is a league all the same
            match (group_of(file), in_ladder(key)) {
                (Group::State, _) => (2, 0),
                (Group::Youth, _) => (3, 0),
                (_, Some(place)) => (0, place),
                (Group::League, None) => (0, level(file)),
                (Group::Cup, None) => (1, (file.at("class.type").str() == Some("super_cup")) as usize),
            }
        };
        of.entry(part).or_default().push((place, fold(&name_of(file)), key));
    }
    let alone = of.len() == 1;
    of.into_iter().map(|(part, mut all)| {
        all.sort();
        let name = match part {
            _ if alone => ["", ""],
            0 => ["Leagues", "Ligas"],
            1 => ["Cups", "Copas"],
            2 => ["State championships", "Estaduais"],
            3 => ["Youth", "Base"],
            n => CONFEDERATIONS.get(n - 10).map_or(["Others", "Outras"], |c| [c.1, c.2]),
        };
        (name.map(str::to_string), all.into_iter().map(|x| x.2.clone()).collect())
    }).collect()
}

/// The stages of a competition in the season of a year, in the order they are played; the ones side by side are one.
pub fn season(file: &Json, year: i32, lang: Lang) -> Vec<Phase> {
    let file = &in_year(file, year);
    let made = bracket(file, &|id| id.to_string(), lang);
    let of = blocks(file);
    // the days of each stage by the column it is drawn in; the table comes before them
    let mut out: BTreeMap<usize, BTreeMap<Option<usize>, BTreeSet<Day>>> = BTreeMap::new();
    for x in played(file, year) {
        let stage = x.path.strip_prefix("stages.").and_then(|s| s.split('.').next()?.parse::<usize>().ok());
        let block = stage.and_then(|at| of.iter().position(|b| (b.at..b.at + b.len).contains(&at)));
        let column = |b: usize| made.columns.iter().position(|c| c.items.iter().any(|i| made.items[*i].block == Some(b))).unwrap_or(made.columns.len() + b);
        out.entry(block.map_or(0, |b| column(b) + 1)).or_default().entry(block).or_default().insert(x.day);
    }
    // "Champions path: 2nd qualifying round"
    let alone = |name: &str| name.rsplit(": ").next().unwrap_or(name).to_string();
    let mut out: Vec<Phase> = out.into_iter().map(|(k, stages)| {
        let blocks: Vec<usize> = stages.keys().flatten().copied().collect();
        let mut names: Vec<&str> = blocks.iter().filter_map(|b| made.title(*b)).collect();
        names.dedup();
        // a knockout has a column for each round
        let rounds: Vec<&str> = made.columns.iter().filter(|c| blocks.len() == 1 && made.stage_of(c) == Some(blocks[0])).map(|c| c.title.as_str()).collect();
        let name = match &names[..] {
            [] => pick(lang, "Table", "Tabela").to_string(),
            [_] if rounds.len() > 1 => format!("{} → {}", rounds[0], alone(rounds[rounds.len() - 1])),
            [one] => one.to_string(),
            [a, b] => format!("{a} {} {b}", pick(lang, "and", "e")),
            _ => made.columns.get(k - 1).map_or(names[0], |c| c.title.as_str()).to_string(),
        };
        let kind = blocks.first().and_then(|b| file.get("stages").arr()[of[*b].at].get("type").str());
        let rounds = stages.values().map(BTreeSet::len).max().unwrap_or(0);
        Phase { name, days: stages.into_values().flatten().collect::<BTreeSet<_>>().into_iter().collect(), rounds, knockout: !matches!(kind, None | Some("league" | "groups")) }
    }).collect();
    out.sort_by_key(Phase::first);
    // side by side with the same name are one: the ties of a round that are a stage each, the paths of a qualifying round
    let mut all: Vec<Phase> = Vec::new();
    for x in out {
        match all.iter_mut().find(|y| alone(&y.name) == alone(&x.name) && x.first() <= y.last()) {
            Some(y) => {
                if y.name != x.name {
                    y.name = alone(&x.name);
                }
                y.days = y.days.iter().copied().chain(x.days).collect::<BTreeSet<_>>().into_iter().collect();
                y.rounds = y.rounds.max(x.rounds);
            }
            None => all.push(x),
        }
    }
    all
}

/// What the open database has otherwise than the files.
#[derive(Default)]
pub struct Here {
    /// It does not have the country, which cannot be played in it.
    pub no_country: bool,
    /// The leagues with another number of clubs: how many they have and how many they are to have.
    pub sizes: Vec<(String, i64, i64)>,
    /// The clubs it does not have.
    pub clubs: Vec<String>,
    /// How many clubs the leagues of the country ask for and how many there are, when those are fewer.
    pub short: Option<(i64, i64)>,
}

pub fn in_the_database(p: &Project, import: &Import, year: i32) -> Here {
    let Some(db) = &p.db else { return Here::default() };
    let no_country = import.files.iter().any(|(k, f)| !is_comp(k) && names(f).next().is_some() && names(f).all(|n| db.nation(n).is_none()));
    let division = |k: &str, f: &Json| f.at("table.division").str() == Some(k) || f.at("class.type").str() == Some("league");
    let sizes = import.files.iter().filter(|(k, f)| is_comp(k) && division(k, f)).filter_map(|(k, f)| {
        let (now, row) = (in_year(f, year), db.comp(names(f))?);
        let asked = now.at("table.clubs").int()? * tables(&now);
        let state = now.at("table.club_field").str() == Some("reserve_division");
        let here = db.clubs.iter().filter(|c| if state { c.reserve_division == row.id } else { c.division == row.id }).count() as i64;
        (here > 0 && here != asked).then(|| (p.name_of(k, f), here, asked))
    }).collect();
    let mut clubs: Vec<String> = import.missing.iter().filter(|m| m.0.path.starts_with("entrants")).map(|m| m.0.name.clone()).collect();
    clubs.sort();
    clubs.dedup();
    let nation = import.files.iter().find(|(k, _)| !is_comp(k)).and_then(|(_, f)| names(f).find_map(|n| db.nation(n))).map(|n| n.id);
    let short = nation.and_then(|n| super::country::short(p, n, import.files.iter().filter(|(k, _)| is_comp(k)).map(|x| &x.1), year));
    Here { no_country, sizes, clubs, short }
}

#[cfg(test)]
pub mod tests {
    use super::super::project::tests::{set, Folder};
    use super::super::project::write_file;
    use super::super::wizard::tests::with_database;
    use super::super::wizard::{self, NewNation};
    use super::*;
    use crate::hub::validate::Level;
    use std::fmt::Write;
    use std::time::Instant;

    /// A catalogue in a folder: Austria in two eras, one with two divisions and a cup and the other with one and the cup, and
    /// England with its Charity Shield and a file that is broken. The index has only the first.
    pub fn invented(folder: &Path, p: &Project) {
        let put = |name: String, f: &Json| write_file(&folder.join(name), &f.text()).unwrap();
        let about = |f: &mut Json, id: &str, era: &str| {
            // the cup says the same in every era
            let (model, pt, en) = if id.ends_with("cup") { ("knockout", "sempre igual".to_string(), "always the same".to_string()) } else { ("table", format!("como era em {era}"), format!("as it was in {era}")) };
            f.set("about", object([("pt", format!("{id}, {pt}.").into()), ("en", format!("{id}, {en}.").into()), ("model", model.into()), ("not_as_real", vec![Json::from("Nada a dizer.")].into())]));
        };
        let mut rows = Vec::new();
        for (era, divisions) in [("2026", 2), ("2010", 1)] {
            let mut n = NewNation::propose(p, 2, 2001);
            n.rules = "nation:por".to_string();
            n.resize(p, divisions);
            n.by_reputation(p, 12);
            for (key, mut f) in wizard::nation(p, &n, 2026, Lang::En).unwrap() {
                about(&mut f, &key, era);
                let id = f.get("id").str().unwrap().to_string();
                if is_comp(&key) {
                    f.set("label", name_of(&f));
                    if era == "2026" {
                        let says = f.get("about");
                        rows.push(object([("id", id.as_str().into()), ("in", "aut/2026".into()), ("name", name_of(&f).into()), ("type", f.at("class.type").clone()), ("clubs", f.at("table.clubs").clone()), ("model", says.get("model").clone()), ("pt", says.get("pt").clone()), ("en", says.get("en").clone())]));
                    }
                }
                put(format!("aut/{era}/{}.json", key.replace(':', "_")), &f);
            }
            put(format!("aut/{era}/{SET}"), &object([("label", format!("Áustria {era}").into()), ("era", era.into()), ("about", object([("pt", "Tudo.".into()), ("en", "All of it.".into())])), ("inactive", Vec::<Json>::new().into())]));
        }
        let mut shield = p.file("eng_charity").unwrap().clone();
        about(&mut shield, "eng_charity", "2026");
        shield.set("rules.bench", 9i64);
        put("eng/2026/eng_charity.json".to_string(), &shield);
        std::fs::write(folder.join("eng/2026/eng_prm.json"), "{").unwrap();
        put(INDEX.to_string(), &object([("kind", "index".into()), ("competitions", rows.into())]));
        let format = |id: &str, en: &str, pt: &str| object([("id", id.into()), ("name", object([("pt", pt.into()), ("en", en.into())])), ("about", object([("pt", pt.into()), ("en", en.into())]))]);
        put(FORMATS.to_string(), &object([("models", vec![format("table", "Round robin", "Pontos corridos"), format("knockout", "Knockout", "Mata-mata")].into())]));
    }

    fn errors(p: &Project) -> Vec<String> {
        p.findings(Lang::En).into_iter().filter(|f| f.level == Level::Error).map(|f| format!("{} {}: {}", f.file, f.path, f.message)).collect()
    }

    /// The names of what goes, each with its reason.
    fn goes(plan: &Plan) -> String {
        plan.goes.iter().map(|(k, why)| format!("{k} {why:?}")).collect::<Vec<_>>().join(", ")
    }

    #[test]
    fn a_catalogue_is_read() {
        let f = Folder::new("catalogue_read");
        let p = with_database(&f);
        let folder = f.0.join(FOLDER);
        assert!(find(&f.0).is_none());
        invented(&folder, &p);
        assert_eq!((find(&f.0), find(&folder)), (Some(folder.clone()), Some(folder.clone())));
        let mut c = Catalogue::read(&folder);
        // the one the index does not have is read from its files, and the broken one is said
        assert_eq!((c.comps.len(), c.sets.len(), c.formats.len()), (6, 3, 2));
        assert!(c.unread.len() == 1 && c.unread[0].0 == "eng/2026/eng_prm.json", "{:?}", c.unread);
        let places = |lang: Lang| c.order(lang).into_iter().map(|i| c.places[i].name[lang as usize].clone()).collect::<Vec<_>>();
        assert_eq!((places(Lang::Pt), places(Lang::En)), (vec!["Áustria".to_string(), "eng".to_string()], vec!["Austria".to_string(), "eng".to_string()]));
        assert_eq!(c.eras(), [(2026, 4), (2010, 2)]);
        let found = |text: &str| { let text = fold(text); let words: Vec<&str> = text.split_whitespace().collect(); (0..c.comps.len()).filter(|i| c.has(*i, &words)).map(|i| c.comps[i].id.as_str()).collect::<Vec<_>>() };
        assert_eq!(found("áustria mata 2010"), ["aut_cup"]);
        assert_eq!(found("second div"), ["aut_second"]);
        let open = c.open(c.sets.iter().position(|s| s.id == "aut/2026").unwrap());
        let shown: Vec<(&str, String)> = open.parts.iter().map(|x| (x.0[1].as_str(), x.1.join(" "))).collect();
        assert_eq!(shown, [("Ligas", "aut_first aut_second".to_string()), ("Copas", "aut_cup".to_string())]);
        // the season in short
        let of = |k: &str| season(&open.files[k], 2026, Lang::Pt).iter().map(|x| format!("{} {} {}", x.name, x.days.len(), x.knockout)).collect::<Vec<_>>().join(", ");
        assert_eq!(of("aut_first"), "Tabela 22 false");
        assert_eq!(of("aut_cup"), "1ª fase → Final 5 true");
    }

    #[test]
    fn what_goes_with_a_competition() {
        let f = Folder::new("catalogue_use");
        let mut p = with_database(&f);
        let folder = f.0.join("other").join(FOLDER);
        invented(&folder, &p);
        let mut c = Catalogue::read(&folder);
        let sets: Vec<usize> = ["aut/2026", "aut/2010", "eng/2026"].iter().map(|id| c.sets.iter().position(|s| s.id == *id).unwrap()).collect();
        let open: Vec<Open> = sets.iter().map(|s| c.open(*s)).collect();
        let c = c;
        let put = |p: &mut Project, set: usize, asked: Option<&str>, take: Take| {
            let plan = c.plan(p, &open[set], asked, take);
            let import = c.import(p, &open[set], &plan, Lang::En).unwrap();
            import.put(p);
            assert_eq!(errors(p), Vec::<String>::new(), "{asked:?} {}", goes(&plan));
            format!("{}; {}", goes(&plan), plan.leaves.join(" "))
        };
        let ids = |p: &Project| p.file("nation:aut").map(|n| n.get("competitions").arr().iter().filter_map(|c| c.get("id").str().map(str::to_string)).collect::<Vec<_>>().join(" ")).unwrap_or_default();
        let used = |p: &Project| c.used(p).iter().zip(&c.comps).filter(|x| *x.0).map(|x| format!("{} {}", x.1.id, c.sets[x.1.set].year)).collect::<Vec<_>>().join(", ");
        // a division, with the other one of its ladder and the rules of the country, which has nothing of the cup
        assert_eq!(put(&mut p, 0, Some("aut_second"), Take::default()), "aut_second Asked, aut_first Ladder, nation:aut Nation; ");
        assert_eq!((ids(&p), used(&p)), ("aut_first aut_second".to_string(), "aut_first 2026, aut_second 2026".to_string()));
        assert!(p.file("nation:aut").unwrap().at("roles.main_cup").is_null());
        assert_eq!(c.there(&p, &open[0], "nation:aut"), There::This { changed: false });
        p.undo();
        assert!(p.is_saved() && used(&p).is_empty());
        p.redo();
        // the cup after it: the country gets it, and keeps what the player changed
        p.edit("nation:aut", &[set("season.end", "24/05")]);
        assert_eq!(c.there(&p, &open[0], "nation:aut"), There::This { changed: true });
        assert_eq!(put(&mut p, 0, Some("aut_cup"), Take::default()), "aut_cup Asked, nation:aut Listed; ");
        let nation = p.file("nation:aut").unwrap();
        assert_eq!((ids(&p).as_str(), nation.at("roles.main_cup").str(), nation.at("season.end").str()), ("aut_first aut_second aut_cup", Some("aut_cup"), Some("24/05")));
        assert!(goes(&c.plan(&p, &open[0], Some("aut_cup"), Take::default())).is_empty(), "it is there");
        // the same place in another era: the second division leaves, and the cup, that has its clubs, comes too
        let before = c.plan(&p, &open[1], Some("aut_first"), Take::default());
        assert_eq!((before.nation, &before.had["nation:aut"]), (Some(false), &There::Era("2026".to_string())));
        let over = put(&mut p, 1, Some("aut_first"), Take { nation: Some(true), sources: false });
        assert!(over.contains("aut_first Asked") && over.contains("nation:aut Nation") && over.ends_with("; aut_second"), "{over}");
        assert!(p.file("aut_second").is_none() && !ids(&p).contains("aut_second"), "{}", ids(&p));
        p.undo();
        assert_eq!(put(&mut p, 1, None, Take::default()), "aut_first Asked, aut_cup Asked, nation:aut Nation; aut_second");
        assert_eq!(used(&p), "aut_cup 2010, aut_first 2010");
        // out again: nothing is left
        assert_eq!(c.take_out(&mut p, &open[1]), 3);
        assert!(p.is_saved(), "the files that were not of the original's are gone");
        // a file put in the folder by hand is known by what it says, and one of an index that is older by the set it came from
        p.change(vec![("aut_first".to_string(), open[0].files.get("aut_first").cloned())], None, "");
        assert_eq!(used(&p), "aut_first 2026");
        p.undo();
        put(&mut p, 0, None, Take::default());
        p.edit("aut_first", &[set("about.pt", "Outro texto."), set("about.en", "Another text.")]);
        assert_eq!((used(&p).as_str(), c.there(&p, &open[0], "aut_first")), ("aut_first 2026, aut_second 2026, aut_cup 2026", There::This { changed: false }));
        // saved and read again, it is the same
        p.save(Lang::En).unwrap();
        let again = Project::open(&f.0);
        assert!(open[0].files.keys().all(|k| c.there(&again, &open[0], k) == There::This { changed: false }), "{:?}", c.plan(&again, &open[0], None, Take::default()).had);
        // in the place of the original's, whose changes by the player are lost
        let mut p = Project::new();
        p.edit("eng_charity", &[set("rules.subs", 7i64)]);
        assert_eq!(c.there(&p, &open[2], "eng_charity"), There::Mine);
        assert_eq!(put(&mut p, 2, Some("eng_charity"), Take::default()), "eng_charity Asked; ");
        let rules = p.file("eng_charity").unwrap().get("rules");
        assert_eq!((rules.get("bench").int(), rules.get("subs") == crate::hub::pack::original("eng_charity").unwrap().at("rules.subs")), (Some(9), true));
    }

    /// A set used, and then changed in the catalogue: the files as they came are told of and brought up to date in one step, and one
    /// the player changed is left alone. The ones of an editor that wrote nothing down may be older.
    #[test]
    fn a_newer_catalogue() {
        let f = Folder::new("catalogue_newer");
        let p = with_database(&f);
        let folder = f.0.join("other").join(FOLDER);
        invented(&folder, &p);
        let mut c = Catalogue::read(&folder);
        let set = c.sets.iter().position(|s| s.id == "aut/2026").unwrap();
        let put = |p: &mut Project, c: &mut Catalogue, asked: Option<&str>| {
            let open = c.open(set);
            let plan = c.plan(p, &open, asked, Take::default());
            c.import(p, &open, &plan, Lang::En).unwrap().put(p);
        };
        // one competition and then the others, for the country to be the one with a new list
        let mut p = p;
        put(&mut p, &mut c, Some("aut_second"));
        put(&mut p, &mut c, None);
        p.save(Lang::En).unwrap();
        let mut p = Project::open(&f.0);
        assert!(p.files().filter(|(_, f)| f.at("about.set").str().is_some()).count() == 4 && p.files().all(|(_, f)| untouched(f) != Some(false)));
        assert_eq!(c.older(&p), []);
        // two of the files change in the catalogue
        for name in ["aut_first", "aut_cup"] {
            let at = folder.join(format!("aut/2026/{name}.json"));
            let mut file = read_file(&at).unwrap();
            file.set("rules.bench", 9i64);
            write_file(&at, &file.text()).unwrap();
        }
        p.edit("aut_cup", &[set_bench(7)]);
        let older = c.older(&p);
        assert_eq!(older, [Older { set, keys: vec!["aut_first".to_string()], sure: true }]);
        assert_eq!(c.renew(&mut p, &older[0], Lang::En), Ok(1));
        assert_eq!((p.file("aut_first").unwrap().at("rules.bench").int(), c.older(&p)), (Some(9), vec![]));
        p.undo();
        assert_eq!((c.older(&p).len(), p.file("aut_first").unwrap().at("rules.bench").int()), (1, None));
        // as an older editor saved them
        let mut old = p.file("aut_first").unwrap().clone();
        old.remove("about.as_used");
        p.change(vec![("aut_first".to_string(), Some(old))], None, "");
        assert_eq!(c.older(&p), [Older { set, keys: vec!["aut_first".to_string()], sure: false }]);
    }

    fn set_bench(n: i64) -> super::super::project::Edit {
        set("rules.bench", n)
    }

    /// Every set of a real catalogue saved in a folder, with a copy of the `Data` of `HUB_GAME` when there is one, and read again: it
    /// is all in use, as it is in the catalogue. What is not goes to the file `HUB_OUT`.
    #[test]
    #[ignore = "needs the folder of a catalogue"]
    fn every_set_is_read_again() {
        let var = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty()).map(PathBuf::from);
        let f = Folder::new("catalogue_again");
        if let Some(game) = var("HUB_GAME") {
            std::fs::create_dir_all(f.0.join("Data")).unwrap();
            for name in inside(&game.join("Data"), Some("")) {
                std::fs::copy(game.join("Data").join(&name), f.0.join("Data").join(&name)).unwrap();
            }
        }
        let mut c = Catalogue::read(&find(&var("HUB_CATALOGUE").expect("HUB_CATALOGUE is not set")).expect("no catalogue there"));
        let (only, mut log, mut bad) = (std::env::var("HUB_ONLY").unwrap_or_default(), String::new(), 0);
        for s in (0..c.sets.len()).filter(|s| c.sets[*s].id.starts_with(&only)).collect::<Vec<_>>() {
            std::fs::remove_dir_all(f.0.join("central")).ok();
            let mut p = Project::open(&f.0);
            let open = c.open(s);
            let plan = c.plan(&p, &open, None, Take::default());
            c.import(&p, &open, &plan, Lang::En).unwrap().put(&mut p);
            if let Err(e) = p.save(Lang::En) {
                writeln!(log, "{}: not saved: {}", c.sets[s].id, e).unwrap();
                continue;
            }
            let again = Project::open(&f.0);
            for (key, file) in &open.files {
                let there = c.there(&again, &open, key);
                let touched = again.file(key).and_then(untouched) != Some(true);
                if there != (There::This { changed: false }) || touched {
                    bad += 1;
                    let ours = exchange::placed(&again, key, &open.with_ids(&again, if is_comp(key) { file.clone() } else { open.pruned(file, &[], &|k| again.file(k).is_none()) })).0;
                    writeln!(log, "{} {key}: {there:?} {} {:?}", c.sets[s].id, if touched { "(not as it came)" } else { "" }, differences(&ours, again.file(key).unwrap_or(&Json::Null)).iter().take(6).collect::<Vec<_>>()).unwrap();
                }
            }
        }
        writeln!(log, "{bad} files read otherwise").unwrap();
        std::fs::write(var("HUB_OUT").expect("HUB_OUT is not set"), log).unwrap();
    }

    /// Every set of a real catalogue, and every competition of it alone, put in a project: `HUB_CATALOGUE` is its folder,
    /// `HUB_GAME` a game's (only read; without it, the library alone), and what is wrong goes to the file `HUB_OUT`.
    #[test]
    #[ignore = "needs the folder of a catalogue"]
    fn the_whole_catalogue() {
        let var = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty()).map(PathBuf::from);
        let mut p = var("HUB_GAME").map_or_else(Project::new, |f| Project::open(&f));
        let mut log = String::new();
        let start = Instant::now();
        let mut c = Catalogue::read(&find(&var("HUB_CATALOGUE").expect("HUB_CATALOGUE is not set")).expect("no catalogue there"));
        writeln!(log, "{} competitions, {} sets, {} places, {} formats read in {:?}; {:?}", c.comps.len(), c.sets.len(), c.places.len(), c.formats.len(), start.elapsed(), c.unread).unwrap();
        let again = Instant::now();
        let (stamp, stamped) = (super::stamp(&c.folder), again.elapsed());
        assert_eq!((Catalogue::read(&c.folder).comps.len(), stamp), (c.comps.len(), c.stamp));
        writeln!(log, "and again in {:?}, with its stamp in {:?}", again.elapsed() - stamped, stamped).unwrap();
        for i in c.order(Lang::Pt) {
            writeln!(log, "  {} | {} {:?}", c.places[i].name[1], c.places[i].name[0], c.places[i].sets.iter().map(|s| c.sets[*s].era.as_str()).collect::<Vec<_>>()).unwrap();
        }
        let wrong = |p: &Project| p.findings(Lang::En).into_iter().filter(|f| f.level == Level::Error).map(|f| format!("{} {}: {}", f.file, f.path, f.message)).collect::<Vec<_>>();
        let before = wrong(&p);
        let only = std::env::var("HUB_ONLY").unwrap_or_default();
        let deep = std::env::var("HUB_DEEP").is_ok();
        let (mut bad, mut slowest) = (0, (std::time::Duration::ZERO, String::new()));
        for s in 0..c.sets.len() {
            if !c.sets[s].id.starts_with(&only) {
                continue;
            }
            let t = Instant::now();
            let open = c.open(s);
            let read = t.elapsed();
            let whole = c.plan(&p, &open, None, Take::default());
            let import = c.import(&p, &open, &whole, Lang::En).unwrap();
            let Here { no_country, sizes, clubs, .. } = in_the_database(&p, &import, 2001);
            if no_country {
                continue; // the page does not let it be used
            }
            let t2 = Instant::now();
            import.put(&mut p);
            writeln!(log, "== {} ({} files read in {:?}, planned and put in {:?}): turned off {:?}, sizes {:?}, clubs not there {}", c.sets[s].id, open.files.len(), read, t.elapsed() - read, whole.off, sizes, clubs.len()).unwrap();
            writeln!(log, "   put {:?}; {}", t2.elapsed(), open.parts.iter().map(|x| format!("{}: {}", x.0[1], x.1.join(" "))).collect::<Vec<_>>().join(" | ")).unwrap();
            let not_used: Vec<&str> = c.used(&p).iter().enumerate().filter(|(i, u)| c.sets[s].comps.contains(i) && !**u).map(|(i, _)| c.comps[i].id.as_str()).collect();
            let of_whole: Vec<String> = wrong(&p).into_iter().filter(|w| !before.contains(w)).collect();
            bad += (!of_whole.is_empty() || !not_used.is_empty()) as usize;
            of_whole.iter().take(12).for_each(|w| writeln!(log, "   WHOLE {w}").unwrap());
            if !not_used.is_empty() {
                writeln!(log, "   NOT SEEN AS USED {not_used:?}").unwrap();
            }
            let again = c.plan(&p, &open, None, Take::default());
            if !again.goes.is_empty() || !again.leaves.is_empty() {
                writeln!(log, "   A SECOND TIME {:?} {:?}", again.goes, again.leaves).unwrap();
            }
            if deep {
                // over it, each competition of the other eras of the place
                for other in c.places[c.sets[s].place].sets.clone().into_iter().filter(|o| *o != s) {
                    let open = c.open(other);
                    for i in c.sets[other].comps.clone() {
                        let id = c.comps[i].id.clone();
                        let plan = c.plan(&p, &open, Some(&id), Take::default());
                        if plan.goes.is_empty() {
                            writeln!(log, "   OVER IT {} of {}: nothing goes, the project has {:?}", id, c.sets[other].id, plan.had.get(&id)).unwrap();
                            continue;
                        }
                        c.import(&p, &open, &plan, Lang::En).unwrap().put(&mut p);
                        let of: Vec<String> = wrong(&p).into_iter().filter(|w| !before.contains(w) && !of_whole.contains(w)).collect();
                        if !of.is_empty() {
                            writeln!(log, "   OVER IT {} of {}: goes {:?} leaves {:?}: {} errors: {}", id, c.sets[other].id, plan.goes.iter().map(|g| g.0.as_str()).collect::<Vec<_>>(), plan.leaves, of.len(), of[..of.len().min(3)].join(" // ")).unwrap();
                        }
                        p.undo();
                    }
                }
            }
            p.undo();
            assert!(p.is_saved(), "{}: undo leaves something", c.sets[s].id);
            for i in c.sets[s].comps.clone() {
                let id = c.comps[i].id.clone();
                let t = Instant::now();
                let plan = c.plan(&p, &open, Some(&id), Take { nation: std::env::var("HUB_NATION").ok().map(|n| n == "1"), sources: false });
                if plan.goes.is_empty() {
                    writeln!(log, "   ALONE {id}: nothing goes, the project has {:?}", plan.had.get(&id)).unwrap();
                    continue;
                }
                let import = c.import(&p, &open, &plan, Lang::En).unwrap();
                if t.elapsed() > slowest.0 {
                    slowest = (t.elapsed(), id.clone());
                }
                import.put(&mut p);
                let of: Vec<String> = wrong(&p).into_iter().filter(|w| !before.contains(w)).collect();
                if !of.is_empty() {
                    bad += 1;
                    writeln!(log, "   ALONE {id}: goes {:?} others {:?}: {} errors: {}", plan.goes, plan.sources, of.len(), of[..of.len().min(3)].join(" // ")).unwrap();
                }
                p.undo();
            }
        }
        writeln!(log, "{bad} with errors; the slowest plan: {slowest:?}").unwrap();
        std::fs::write(var("HUB_OUT").expect("HUB_OUT is not set"), log).unwrap();
    }
}
