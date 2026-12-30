//! A game folder open in the editor: the files of the hub in force, what was changed in them, undo, on and off, and
//! saving.
//!
//! In force: a file of `central\` beside the exe, else one inside a pack there, else the built-in library's (the order
//! the game follows). A competition goes by its id and a nation by "nation:<id>". A file may hold only what it changes.
//! Saving writes only the files that are not the original's, each with what it changes, and keeps the one before as
//! `.bak`. It writes over no file but the ones it read a competition or a nation from, each as it was read.
//!
//! A database with other names or other numbers of clubs is played with the files the game makes for it when a career
//! starts (`fit`, in `central-base`): the same ones are made here, and are what a file is shown, compared and taken back to. What
//! is saved is still what differs from the library's, for the game puts a player's file in the place of the one it made.

use crate::hub::country::{nation_of, number, NATION, TAKEN};
use crate::hub::database::{Club, Database};
use crate::hub::fit::{fit, Fitted};
use crate::hub::json::{object, Json};
use crate::hub::lang::{pick, Lang};
use crate::hub::library::LIBRARY;
use crate::hub::pack::{absent, needs, original, over_made, refused};
use crate::hub::rules::structure;
use crate::hub::schema::words::{CONFEDERATIONS, TYPES};
use crate::hub::season::{changes, overlay};
use crate::hub::validate::{validate, Finding, Level};
use super::bracket::counted;
use super::changes::{add_option, differences, place_of};
use super::{dates, stages, up_down};
use super::tree::{fold, word};
use super::wizard::rules_for_another;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub use crate::hub::pack::key_of;

/// The pack with the competitions the player turned off.
const OFF_FILE: &str = "inactive.json";
/// Changes of the same field within this time are one step of undo.
const SAME_CHANGE: Duration = Duration::from_millis(1500);
const STEPS: usize = 100;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    Original,
    Edited,
    New,
    /// As a pack of the folder has it: not of the player's making.
    Packed,
}

#[derive(Clone, Default)]
pub struct Entry {
    /// What the game plays where the player has no file of his: the original's, or what this database asks for in its place.
    pub original: Option<Json>,
    /// What the pack of this place has: it is played where no file by itself holds over it.
    packed: Option<(usize, Json)>,
    /// In force on the disk.
    saved: Option<Json>,
    /// As it is in the editor; `None` for a file taken out.
    pub now: Option<Json>,
    /// The file of `central\` it was read from.
    path: Option<PathBuf>,
    /// The other files there with the same id, out of force.
    others: Vec<PathBuf>,
    /// The pack it was read from.
    pub pack: Option<usize>,
    /// The ready-made options it shows because a pack has them: they stay in the pack.
    lent: Vec<Json>,
}

impl Entry {
    pub fn status(&self) -> Status {
        match (self.base(), self.now.as_ref()) {
            (None, _) => Status::New,
            (o, now) if o != now => Status::Edited,
            _ if self.packed.is_some() => Status::Packed,
            _ => Status::Original,
        }
    }

    /// What a file is changed from, and goes back to: the pack's, else the original's.
    pub fn base(&self) -> Option<&Json> {
        self.packed.as_ref().map(|p| &p.1).or(self.original.as_ref())
    }

    /// Whether the player made it, or changed it.
    pub fn is_mine(&self) -> bool {
        matches!(self.status(), Status::Edited | Status::New)
    }

    /// Not saved yet.
    pub fn changed(&self) -> bool {
        self.now != self.saved
    }

    /// What is of the file alone, without the options of the packs.
    fn own(&self) -> Option<Json> {
        let mut own = self.now.clone()?;
        let rest: Vec<Json> = own.get("presets").arr().iter().filter(|o| !self.lent.contains(o)).cloned().collect();
        if rest.is_empty() && !self.original.as_ref().is_some_and(|o| o.has("presets")) {
            own.remove("presets");
        } else if rest.len() < own.get("presets").arr().len() {
            own.set("presets", rest);
        }
        Some(own)
    }

    /// Whether a place is in an option of a pack.
    fn is_lent(&self, path: &str) -> bool {
        let option = path.strip_prefix("presets.").and_then(|p| p.split('.').next());
        option.zip(self.now.as_ref()).is_some_and(|(i, f)| self.lent.contains(f.get("presets").at(i)))
    }
}

#[derive(Clone)]
pub struct Pack {
    path: PathBuf,
    pub json: Json,
    pub keys: Vec<String>,
}

impl Pack {
    /// The player's own list of what is off.
    fn is_own(&self) -> bool {
        self.json.get("id").str() == Some("inactive") || base_name(&self.path).eq_ignore_ascii_case(OFF_FILE)
    }

    /// The player's list and nothing else.
    pub fn is_list(&self) -> bool {
        self.is_own() && ["files", "presets"].iter().all(|k| self.json.get(k).arr().is_empty())
    }

    fn off(&self) -> impl Iterator<Item = &str> {
        self.json.get("inactive").arr().iter().filter_map(Json::str)
    }
}

/// A sentence in the two languages: `Lang` is the place of each.
pub type Said = [String; 2];

fn both(say: impl Fn(Lang) -> String) -> Said {
    [say(Lang::En), say(Lang::Pt)]
}

/// The files of `central\`, as they were when they were read.
type OnDisk = BTreeMap<PathBuf, Result<Vec<u8>, String>>;

/// Where the clubs of a competition come from; one from outside is a guest.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Area {
    World,
    Continent(i32),
    Nation(i32),
}

impl Area {
    /// Whether a club of this nation, in this continent, is of the area.
    pub fn has(self, nation: i32, continent: i32) -> bool {
        match self {
            Area::World => true,
            Area::Continent(c) => c == continent,
            Area::Nation(n) => n == nation,
        }
    }
}

/// The row of the database the player gives to a competition or an award of the game's.
#[derive(Clone, PartialEq, Debug)]
pub enum Given {
    /// The one of this name.
    Row(String),
    /// None is it.
    Nothing,
    /// The one the game finds by itself.
    Found,
}

/// The continents of the database in the order of the confederations; the first one is the world's.
pub const CONTINENTS: [&str; 7] = ["", "Europe", "South America", "North America", "Africa", "Asia", "Oceania"];

/// One change of a file: a value written at a dotted path, or the member taken out.
#[derive(Clone, Debug, PartialEq)]
pub struct Edit {
    pub path: String,
    pub value: Option<Json>,
}

#[derive(Clone)]
struct Step {
    /// Key, before and after.
    files: Vec<(String, Option<Json>, Option<Json>)>,
    off: Option<(BTreeSet<String>, BTreeSet<String>)>,
    /// What was changed, for the steps that go together.
    tag: String,
    at: Instant,
}

#[derive(Clone)]
pub struct Project {
    pub folder: Option<PathBuf>,
    pub db: Option<Database>,
    /// Why there is no database.
    pub db_error: Option<Said>,
    /// What the game makes to play this database.
    pub fit: Option<Fitted>,
    files: BTreeMap<String, Entry>,
    pub packs: Vec<Pack>,
    /// The files of `central\` the game does not use, and why.
    pub unread: Vec<(String, Said)>,
    on_disk: OnDisk,
    /// The language of the names that are not in the database.
    pub lang: Lang,
    /// The name of a nation in the two languages, by each one it goes by and by its id: the catalogue has them.
    pub nations: BTreeMap<String, Said>,
    /// Turned off, by the player or by a pack.
    off: BTreeSet<String>,
    saved_off: BTreeSet<String>,
    /// The errors of the original files against this database: they are not the player's to answer for.
    of_original: Vec<Known>,
    /// What the files made for this database are warned of, before the player changes them.
    of_fit: Vec<Known>,
    /// The errors the folder already had: they do not hold what the player saves now.
    of_folder: Vec<Known>,
    /// The files that are right and go only because another one is out, as last checked: they do not hold the save either.
    led: std::cell::RefCell<BTreeSet<String>>,
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// Grows with every change.
    pub revision: u64,
}

/// A finding by its file, its place and the value there: the same one whatever else changes in the file. An item that
/// leaves a list moves the ones after it: the place goes without the numbers.
type Known = (String, String, Json);

fn unnumbered(path: &str) -> String {
    path.split('.').filter(|k| k.parse::<usize>().is_err()).collect::<Vec<_>>().join(".")
}

/// The errors of every file, and then what they are only warned of.
fn known(p: &Project, db: Option<&Database>) -> (Vec<Known>, Vec<Known>) {
    let files = p.in_force();
    let files: Vec<(String, &Json)> = files.iter().map(|(k, f)| (k.clone(), &**f)).collect();
    let (errors, warnings): (Vec<Finding>, Vec<Finding>) = validate(&files, &|_| true, db, Lang::En).into_iter().partition(|f| f.level == Level::Error);
    let of = |found: Vec<Finding>| found.iter().filter_map(|f| Some((f.file.clone(), unnumbered(&f.path), p.file(&f.file)?.at(&f.path).clone()))).collect();
    (of(errors), of(warnings))
}

/// The name a file cites a club by: a text alone, or the one of an object or of its `club`.
pub fn club_name(v: &Json) -> Option<&str> {
    [v, v.get("name"), v.get("db"), v.get("club"), v.at("club.name")].into_iter().find_map(Json::str)
}

/// The clubs of the database. Its national teams are rows of the same table, each with the name of its nation.
pub fn clubs(db: &Database) -> impl Iterator<Item = &Club> {
    let nations: BTreeSet<(i32, &str)> = db.nations.iter().map(|n| (n.id, n.name.as_str())).collect();
    db.clubs.iter().filter(move |c| !c.name.is_empty() && !nations.contains(&(c.nation, c.name.as_str())))
}

/// The key of the file of what belongs to no nation: the cards of the matches between nations and options for every file.
pub const WORLD: &str = "world";

/// Whether the key is a competition's.
pub fn is_comp(key: &str) -> bool {
    key != WORLD && !key.starts_with("nation:")
}

/// The name of a key's file in `central\`.
pub fn file_name(key: &str) -> String {
    match key.strip_prefix("nation:") {
        Some(id) => format!("nation_{id}.json"),
        None => format!("{key}.json"),
    }
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

/// Writes a file, with the one before kept as `.bak`; a cut write leaves the one before in its place.
pub fn write_file(path: &Path, text: &str) -> Result<(), String> {
    let write = || {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        if path.exists() {
            std::fs::copy(path, with_suffix(path, ".bak"))?;
        }
        let new = with_suffix(path, ".new");
        std::fs::write(&new, text)?;
        std::fs::rename(&new, path)
    };
    write().map_err(|e: std::io::Error| format!("{}: {}", path.display(), e))
}

/// Takes a file out of force: it becomes the `.bak`.
fn put_away(path: &Path) -> Result<(), String> {
    match path.exists() {
        true => std::fs::rename(path, with_suffix(path, ".bak")).map_err(|e| format!("{}: {}", path.display(), e)),
        false => Ok(()),
    }
}

pub fn read_file(path: &Path) -> Result<Json, String> {
    Json::read(&std::fs::read(path).map_err(|e| e.to_string())?)
}

fn base_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
}

fn on_disk(central: &Path) -> OnDisk {
    let paths = std::fs::read_dir(central).into_iter().flatten().flatten().map(|e| e.path());
    paths.filter(|p| p.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("json"))).map(|p| {
        let bytes = std::fs::read(&p).map_err(|e| e.to_string());
        (p, bytes)
    }).collect()
}

/// The path for a new file: with its name or, when another file has it, with a number too. The game goes by the id inside.
fn free_path(central: &Path, name: &str) -> PathBuf {
    let numbered = (2..).map(|n| format!("{} ({n}).json", name.trim_end_matches(".json")));
    std::iter::once(name.to_string()).chain(numbered).map(|n| central.join(n)).find(|p| !p.exists()).unwrap_or_default()
}

/// A file whose base is another one now: it follows it when nothing was changed.
fn rebased(base: &Option<Json>, now: &Option<Json>, new: &Option<Json>) -> Option<Json> {
    if now == base { new.clone() } else { over_another(base.as_ref(), now.as_ref(), new.as_ref()) }
}

/// What was changed from `base` to `now`, over `there`: another change of the same file.
pub(super) fn over_another(base: Option<&Json>, now: Option<&Json>, there: Option<&Json>) -> Option<Json> {
    let (Some(base), Some(now), Some(there)) = (base, now, there.filter(|t| Some(*t) != base)) else { return now.cloned() };
    let mut out = there.clone();
    for path in changes(base, now) {
        match now.find(&path) {
            Some(v) => out.set(&path, v.clone()),
            None => out.remove(&path),
        };
    }
    Some(out)
}

/// A file as the folder keeps it: its header and what differs from the original's. What a file gives holds over the
/// original's changes by year and by number of clubs too, unless it says them again: they go along when that would change
/// them, and one of the original's that is no more gives way to the blocks it changes.
fn written(original: Option<&Json>, now: &Json) -> Json {
    let Some(original) = original else {
        // a new nation keeps the blocks that are not as in the one it is like
        let (mut out, like) = (now.clone(), like(now).unwrap_or(Json::Null));
        for (block, _) in like.members().iter().filter(|(k, v)| !v.is_null() && now.get(k) == v && !["format", "version", "kind"].contains(&k.as_str())) {
            out.remove(block);
        }
        return out;
    };
    let mut out = object(["format", "version", "kind", "id"].map(|k| (k, now.get(k).clone())));
    for path in changes(original, now) {
        if let Some(v) = now.find(&path) {
            out.set(&path, v.clone());
        }
    }
    let the_same = |out: &Json| changes(&overlay(original, out), now).is_empty();
    if !the_same(&out) {
        out.set("variants", now.get("variants").arr().to_vec());
    }
    if !the_same(&out) && now.has("by_club_count") {
        out.set("by_club_count", now.get("by_club_count").clone());
    }
    if !the_same(&out) {
        for (block, _) in original.get("variants").arr().iter().flat_map(|v| v.members()) {
            if let Some(v) = now.find(block) {
                out.set(block, v.clone());
            }
        }
    }
    if the_same(&out) { out } else { now.clone() }
}

/// The rules a new nation has where its file says nothing: those of the original's nation it is `like`.
fn like(file: &Json) -> Option<Json> {
    let key = format!("nation:{}", file.get("like").str().filter(|_| file.get("kind").str() == Some("nation"))?);
    Some(rules_for_another(&Json::parse(LIBRARY.iter().find(|x| x.0 == key)?.1).ok()?))
}

/// A file as the game reads it: over the original's or, a new nation's, over the rules of the original's nation it is
/// `like`.
pub fn over_original(original: Option<&Json>, file: &Json) -> Json {
    match original.cloned().or_else(|| like(file)) {
        Some(o) => overlay(&o, file),
        None => file.clone(),
    }
}

/// A file as it is read again after it is written: what the format has no way to say shows at once.
fn read_again(original: Option<&Json>, now: Json) -> Json {
    let read = over_original(original, &written(original, &now));
    if changes(&read, &now).is_empty() { now } else { read }
}

/// Another structure is played by the hub, not by the original's code of the competition: the file says so from the
/// change that makes one, and no more from the one that takes it back.
fn played_by(entry: &Entry, mut now: Json) -> Json {
    let Some(original) = entry.original.as_ref().filter(|o| o.get("kind").str() == Some("competition")) else { return now };
    let before = entry.now.as_ref().is_some_and(|f| !structure(original, f).is_empty());
    let after = !structure(original, &now).is_empty();
    if after && !before && !now.has("engine") {
        now.set("engine", "data");
    } else if before && !after && !original.has("engine") {
        now.remove("engine");
    }
    now
}

/// A file as the project keeps it; the one it is changed from stays to the letter.
fn settled(entry: &Entry, original: Option<&Json>, file: Json) -> Json {
    if entry.base() == Some(&file) { file } else { played_by(entry, read_again(original, file)) }
}

impl Project {
    /// The built-in library, without a game.
    pub fn new() -> Project {
        let mut p = Project::of_library();
        p.of_original = known(&p, None).0;
        p
    }

    fn of_library() -> Project {
        let files = LIBRARY.iter().filter_map(|(key, _)| {
            let file = original(key)?.clone();
            Some((key.to_string(), Entry { original: Some(file.clone()), saved: Some(file.clone()), now: Some(file), ..Entry::default() }))
        });
        Project {
            folder: None,
            db: None,
            db_error: None,
            fit: None,
            files: files.collect(),
            packs: Vec::new(),
            unread: Vec::new(),
            on_disk: OnDisk::new(),
            lang: Lang::En,
            nations: BTreeMap::new(),
            off: BTreeSet::new(),
            saved_off: BTreeSet::new(),
            of_original: Vec::new(),
            of_fit: Vec::new(),
            of_folder: Vec::new(),
            led: Default::default(),
            undo: Vec::new(),
            redo: Vec::new(),
            revision: 0,
        }
    }

    /// Opens a game's folder, the one with the exe and `Data`. `Data` itself also does, and so does a folder with a
    /// database under any other name.
    pub fn open(folder: &Path) -> Project {
        let mut p = Project::of_library();
        let of_database = folder.join("club.dat").exists();
        let data = if of_database { folder.to_path_buf() } else { folder.join("Data") };
        let is_data = of_database && folder.file_name().is_some_and(|n| n.eq_ignore_ascii_case("Data"));
        let folder = folder.parent().filter(|_| is_data).unwrap_or(folder);
        match Database::open(&data) {
            Ok(db) => p.db = Some(db),
            Err(_) => p.db_error = Some(both(|lang| Database::open_in(&data, lang).err().unwrap_or_default())),
        }
        p.folder = Some(folder.to_path_buf());
        p.read_central();
        if p.db.is_some() { _ = p.refit() } else { p.of_original = known(&Project::of_library(), None).0 }
        p.of_folder = p.known_here();
        p
    }

    /// The files as the checks take them: one of the original's that was changed, as the folder keeps it, for the game reads that
    /// one over the original's (a whole copy would take the changes by year away).
    fn in_force(&self) -> Vec<(String, Cow<'_, Json>)> {
        self.files().map(|(k, f)| {
            (k.clone(), original(k).filter(|o| *o != f).map_or(Cow::Borrowed(f), |o| Cow::Owned(written(Some(o), f))))
        }).collect()
    }

    /// The names the player gives to rows of the database.
    pub fn names_given(&self) -> &Json {
        self.file(WORLD).map_or(&Json::Null, |w| w.get("names"))
    }

    /// Makes the files the game makes for this database, with the names the player gave: the database learns every name, and what
    /// has no file of the player's becomes them. The files that have another base now, each with the one it had.
    fn refit(&mut self) -> Vec<(String, Option<Json>)> {
        // with the player's files in sight, as he wrote them and as the game makes its own for a new career: a row one of them takes is no
        // other competition's, and none of theirs is turned off
        let his = self.files.iter().filter_map(|(key, e)| if e.changed() { e.now.as_ref().map(|now| written(e.original.as_ref(), now)) } else { self.in_the_folder(key) });
        let his: Vec<Json> = his.collect();
        let Some(db) = &mut self.db else { return Vec::new() };
        let made = fit(db, &object([("files", his.into())]), self.lang);
        // the names are of the database, not of the player's file
        let given: BTreeMap<String, &Json> = made.pack.get("files").arr().iter().filter_map(|f| Some((key_of(f)?, f))).filter(|f| f.0 != WORLD).collect();
        let before = self.fit.iter().flat_map(|f| f.pack.get("files").arr()).filter_map(key_of).filter(|k| k != WORLD);
        let keys: BTreeSet<String> = given.keys().cloned().chain(before).collect();
        let mut moved = Vec::new();
        for key in keys {
            let new = given.get(&key).map(|f| over_original(original(&key), f)).or_else(|| original(&key).cloned());
            let (read, packed) = (self.as_read(&key, given.get(&key).copied()), self.as_packed(&key, given.get(&key).copied(), &new));
            let e = self.files.entry(key.clone()).or_default();
            if e.original == new {
                continue;
            }
            let (unchanged, as_packed) = (!e.changed(), e.status() == Status::Packed);
            e.saved = read.or_else(|| rebased(&e.original, &e.saved, &new));
            if let Some(p) = &mut e.packed {
                // (the one in force is the pack's, to the letter)
                p.1 = e.saved.clone().filter(|_| e.path.is_none()).or(packed).unwrap_or(Json::Null);
            }
            if unchanged {
                e.now = e.saved.clone();
            } else if as_packed {
                e.now = e.packed.as_ref().map(|p| p.1.clone());
            } else if e.now == e.original {
                e.now = new.clone();
            }
            moved.push((key, std::mem::replace(&mut e.original, new)));
        }
        self.fit = Some(made);
        let mut alone = Project { files: BTreeMap::new(), ..Project::of_library() };
        for (key, e) in &self.files {
            alone.files.insert(key.clone(), Entry { now: e.original.clone(), ..Entry::default() });
        }
        (self.of_original, self.of_fit) = known(&alone, self.db.as_ref());
        moved
    }

    /// A file as the folder has it, by itself or in a pack.
    fn in_the_folder(&self, key: &str) -> Option<Json> {
        let e = self.files.get(key)?;
        let single = e.path.as_ref().and_then(|p| Json::read(self.on_disk.get(p)?.as_ref().ok()?).ok());
        single.or_else(|| self.of_pack(e.pack?, key))
    }

    /// A file as a pack has it.
    fn of_pack(&self, pack: usize, key: &str) -> Option<Json> {
        self.packs.get(pack)?.json.get("files").arr().iter().find(|f| key_of(f).as_deref() == Some(key) && refused(f, Lang::En).is_none()).cloned()
    }

    /// The same as `as_read`, of what the pack has where a file by itself holds over it; `new` is the original's now.
    fn as_packed(&self, key: &str, made: Option<&Json>, new: &Option<Json>) -> Option<Json> {
        let e = self.files.get(key)?;
        let (pack, was) = e.packed.as_ref()?;
        let mut read = match self.of_pack(*pack, key) {
            Some(raw) => over_original(original(key), &made.and_then(|m| over_made(m, &raw)).unwrap_or(raw)),
            None => new.clone()?,
        };
        if was.has("presets") {
            read.set("presets", was.get("presets").clone());
        }
        Some(read)
    }

    /// The same over what the game makes of it for this database (`over_made`); none for one not in the folder.
    fn as_read(&self, key: &str, made: Option<&Json>) -> Option<Json> {
        let (e, raw) = (self.files.get(key)?, self.in_the_folder(key)?);
        let mut read = over_original(original(key), &made.and_then(|m| over_made(m, &raw)).unwrap_or(raw));
        if let Some(options) = e.saved.as_ref().filter(|_| !e.lent.is_empty()).map(|f| f.get("presets")) {
            read.set("presets", options.clone());
        }
        Some(read)
    }

    /// Whether the game has a file made for this database in the place of the original's.
    pub fn is_fitted(&self, key: &str) -> bool {
        self.files.get(key).is_some_and(|e| e.original.as_ref() != original(key))
    }

    /// Gives a competition or an award (`kind`, as in the file) of the game's, by its names, the row of the database the player
    /// says. A row is of one of them alone.
    pub fn choose(&mut self, kind: &str, names: &[&str], row: &Given) {
        let same = |a: &str, b: &str| a.to_lowercase() == b.to_lowercase();
        let mut given = self.names_given().get(kind).members().to_vec();
        let taken = |v: &Json| matches!(row, Given::Row(r) if v.str().is_some_and(|v| same(v, r)));
        given.iter_mut().filter_map(|g| g.1.arr_mut()).for_each(|several| several.retain(|v| !taken(v)));
        given.retain(|(k, v)| !names.iter().any(|n| same(n, k)) && !taken(v) && !matches!(v, Json::Arr(a) if a.is_empty()));
        let row = match row {
            Given::Row(r) => Some(r.as_str().into()),
            Given::Nothing => Some(Json::Null),
            Given::Found => None,
        };
        given.extend(names.first().zip(row).map(|(n, r)| (n.to_string(), r)));
        let mut world = self.file(WORLD).or(original(WORLD)).cloned().unwrap_or(Json::Null);
        if !matches!(world.get("names"), Json::Obj(_)) {
            world.set("names", object([]));
        }
        world.set(&format!("names.{kind}"), Json::Obj(given));
        if world.get("names").get(kind).members().is_empty() {
            world.remove(&format!("names.{kind}"));
        }
        if world.get("names").members().is_empty() {
            world.remove("names");
        }
        self.change(vec![(WORLD.to_string(), Some(world))], None, "");
    }

    pub fn central(&self) -> Option<PathBuf> {
        self.folder.as_ref().map(|f| f.join("central"))
    }

    fn read_central(&mut self) {
        let Some(central) = self.central() else { return };
        self.on_disk = on_disk(&central);
        let mut single: BTreeMap<String, (Json, PathBuf)> = BTreeMap::new();
        for (path, bytes) in &self.on_disk {
            let name = base_name(path);
            let read = |lang| bytes.clone().and_then(|b| Json::read_in(&b, lang)).and_then(|json| refused(&json, lang).map_or(Ok(json), Err));
            let json = match read(Lang::En) {
                Ok(json) => json,
                Err(_) => {
                    self.unread.push((name, both(|lang| read(lang).err().unwrap_or_default())));
                    continue;
                }
            };
            let Some(key) = key_of(&json) else {
                let (good, bad): (Vec<&Json>, Vec<&Json>) = json.get("files").arr().iter().partition(|f| refused(f, Lang::En).is_none());
                for (i, f) in good.iter().enumerate().filter(|(i, f)| key_of(f).is_some_and(|k| good[..*i].iter().any(|g| key_of(g).as_ref() == Some(&k)))) {
                    self.unread.push((format!("{name}, {} ({})", f.get("id").str().unwrap_or("?"), i + 1), ["the pack has it twice, and the first one counts".into(), "o pacote o traz duas vezes, e vale o primeiro".into()]));
                }
                for f in bad {
                    self.unread.push((format!("{name}, {}", f.get("id").str().unwrap_or("?")), both(|lang| refused(f, lang).unwrap_or_default())));
                }
                let keys = good.into_iter().filter_map(key_of).collect();
                let pack = Pack { path: path.clone(), keys, json };
                self.off.extend(pack.off().map(str::to_string));
                self.packs.push(pack);
                continue;
            };
            match single.get(&key) {
                Some((_, first)) => {
                    let first = base_name(first);
                    self.unread.push((name, [format!("{first} is of the same competition or nation, and comes first"), format!("{first} é da mesma competição ou do mesmo país, e vem antes")]));
                    self.files.entry(key).or_default().others.push(path.clone());
                }
                None => {
                    single.insert(key, (json, path.clone()));
                }
            }
        }
        for (key, (json, path)) in single {
            let json = over_original(original(&key), &json);
            let e = self.files.entry(key).or_default();
            (e.saved, e.now, e.path) = (Some(json.clone()), Some(json), Some(path));
        }
        for (i, pack) in self.packs.iter().enumerate() {
            for json in pack.json.get("files").arr().iter().filter(|f| refused(f, Lang::En).is_none()) {
                let Some(key) = key_of(json) else { continue };
                let json = over_original(original(&key), json);
                let e = self.files.entry(key).or_default();
                if e.packed.is_none() {
                    e.packed = Some((i, json.clone()));
                }
                if e.path.is_none() && e.pack.is_none() {
                    (e.saved, e.now, e.pack) = (Some(json.clone()), Some(json), Some(i));
                }
            }
        }
        // the options of a pack show with those of a file
        for (i, pack) in self.packs.iter().enumerate() {
            for option in pack.json.get("presets").arr() {
                let Some(e) = place_of(option, &self.files().map(|(k, f)| (k.clone(), f)).collect::<Vec<_>>()).and_then(|k| self.files.get_mut(&k)) else { continue };
                if e.now.as_mut().is_some_and(|f| add_option(f, option, false)) {
                    e.lent.push(option.clone());
                }
                if e.packed.is_none() {
                    e.packed = e.original.clone().map(|o| (i, o));
                }
                e.packed.iter_mut().for_each(|p| _ = add_option(&mut p.1, option, false));
                e.saved = e.now.clone();
                e.pack = e.pack.or(Some(i)).filter(|_| e.path.is_none());
            }
        }
        self.saved_off = self.off.clone();
    }

    // ---------------------------------------------------------------------------------------------------- reading

    /// The files of a pack that are out of force: another one of the folder has their place.
    pub fn out_of_force(&self, pack: usize) -> Vec<&str> {
        self.packs[pack].keys.iter().map(String::as_str).filter(|k| self.files.get(*k).is_some_and(|e| e.pack != Some(pack))).collect()
    }

    /// Every file in force, by key.
    pub fn files(&self) -> impl Iterator<Item = (&String, &Json)> {
        self.files.iter().filter_map(|(k, e)| Some((k, e.now.as_ref()?)))
    }

    /// The competitions of a nation with a bench of their own, and how many sit on it and may come on.
    pub fn own_benches(&self, nation: &str) -> Vec<(String, [Option<i64>; 2])> {
        let of = self.files().filter(|(_, f)| nation_of(f).as_deref() == Some(nation));
        of.filter(|(_, f)| TAKEN.iter().any(|t| f.at(t.0).int().is_some())).map(|(k, f)| (k.clone(), TAKEN.map(|t| number(f, t.0, self.file(nation))))).collect()
    }

    /// These competitions with the bench of their nation in the place of their own.
    pub fn with_the_nation(&self, keys: &[String]) -> Vec<(String, Option<Json>)> {
        keys.iter().filter_map(|k| {
            let mut f = self.file(k)?.clone();
            TAKEN.iter().for_each(|t| _ = f.set(t.0, NATION));
            Some((k.clone(), Some(f)))
        }).collect()
    }

    pub fn entry(&self, key: &str) -> Option<&Entry> {
        self.files.get(key)
    }

    pub fn file(&self, key: &str) -> Option<&Json> {
        self.files.get(key)?.now.as_ref()
    }

    /// The names a file gives its competition or nation, the first one first.
    pub fn names(file: &Json) -> impl Iterator<Item = &str> {
        file.at("identity.db").str().into_iter().chain(file.at("identity.db_aliases").arr().iter().filter_map(Json::str))
    }

    pub fn name(&self, key: &str) -> String {
        match self.file(key) {
            Some(file) => self.name_of(key, file),
            None if key == "nation:friendly" => pick(self.lang, "Friendly competitions", "Competições amistosas").to_string(),
            None => key.strip_prefix("nation:").map_or(key, |id| self.nation_name(id)).to_string(),
        }
    }

    /// The name of a nation in the language of the screen; one that nothing translates as it is.
    pub fn nation_name<'a>(&'a self, name: &'a str) -> &'a str {
        self.nations.get(&fold(name)).map_or(name, |n| &n[self.lang as usize])
    }

    /// The names a nation is searched by, whatever the language.
    pub fn nation_words(&self, name: &str) -> String {
        self.nations.get(&fold(name)).map_or(name.to_string(), |n| format!("{name} {}", n.join(" ")))
    }

    /// A file as it stays in the project once it is put there.
    pub(super) fn as_kept(&self, key: &str, file: Json) -> Json {
        settled(self.files.get(key).unwrap_or(&Entry::default()), original(key), file)
    }

    /// The names of some files, the first ones when they are many.
    pub fn some(&self, keys: &[String]) -> String {
        let names = keys.iter().take(4).map(|k| self.name(k)).collect::<Vec<_>>().join(", ");
        if keys.len() > 4 { format!("{names} + {}", keys.len() - 4) } else { names }
    }

    /// Whether the game makes a competition that no database has: its file says so with a null for the name.
    pub fn without_row(file: &Json) -> bool {
        file.find("identity.db").is_some_and(Json::is_null) && !file.has("new_competition")
    }

    /// The name shown for a file: its own label, the database's name, the one in the file, its id.
    pub fn name_of(&self, key: &str, file: &Json) -> String {
        let name = self.name_there(key, file);
        if key.starts_with("nation:") { self.nation_name(&name).to_string() } else { name }
    }

    fn name_there(&self, key: &str, file: &Json) -> String {
        if let Some(label) = file.get("label").str().or(file.at("new_competition.name").str()).filter(|l| !l.is_empty()) {
            return label.to_string();
        }
        if key == WORLD {
            return pick(self.lang, "General rules", "Regras gerais").to_string();
        }
        if Project::without_row(file) {
            return word(TYPES, file.at("class.type").str().unwrap_or(key), self.lang).to_string();
        }
        let known = self.db.as_ref().and_then(|db| match key.starts_with("nation:") {
            true => Project::names(file).find_map(|n| db.nation(n)).map(|n| n.name.clone()),
            false => db.comp(Project::names(file)).map(|c| c.name.clone()),
        });
        known.or_else(|| Project::names(file).next().map(str::to_string)).unwrap_or_else(|| key.trim_start_matches("nation:").to_string())
    }

    /// The row in the database of a nation's file.
    pub fn nation_id(&self, key: &str) -> Option<i32> {
        let file = self.file(key)?;
        Project::names(file).find_map(|n| self.db.as_ref()?.nation(n)).map(|n| n.id)
    }

    pub fn comp_id(&self, key: &str) -> Option<i32> {
        self.db.as_ref()?.comp(Project::names(self.file(key)?)).map(|c| c.id)
    }

    /// Whether the open database does not have the competition of a file: the game does not set it up.
    pub fn is_absent(&self, key: &str) -> bool {
        self.db.is_some() && self.comp_id(key).is_none() && self.file(key).is_some_and(|f| !f.has("new_competition") && !Project::without_row(f))
    }

    /// The club of the database a file cites: the one with the ID when it has one of the names, else the only one with
    /// a name.
    pub fn club(&self, v: &Json) -> Option<&Club> {
        let db = self.db.as_ref()?;
        let v = if v.has("club") { v.get("club") } else { v };
        let names: Vec<&str> = club_name(v).into_iter().chain(v.get("aliases").arr().iter().filter_map(Json::str)).collect();
        let named = |c: &&Club| names.is_empty() || names.iter().any(|n| fold(n) == fold(&c.name) || fold(n) == fold(&c.short));
        let by_id = v.get("id").int().and_then(|i| db.club(i as i32)).filter(named);
        by_id.or_else(|| names.iter().find_map(|n| match db.clubs_named(n)[..] {
            [one] => Some(one),
            _ => None,
        }))
    }

    /// Whether a club is of the area its competition takes them from.
    pub fn is_of(&self, club: &Club, area: Area) -> bool {
        let continent = self.db.as_ref().and_then(|db| db.nations.iter().find(|n| n.id == club.nation)).map_or(-1, |n| n.continent);
        area.has(club.nation, continent)
    }

    /// Where the clubs of a file come from.
    pub fn area(&self, file: &Json) -> Area {
        if file.get("kind").str() == Some("nation") {
            let nation = self.db.as_ref().and_then(|db| Project::names(file).find_map(|n| db.nation(n)));
            return nation.map_or(Area::World, |n| Area::Nation(n.id));
        }
        if let Some(n) = file.at("identity.nation").str() {
            return self.nation_id(&format!("nation:{n}")).map_or(Area::World, Area::Nation);
        }
        let confederation = file.at("identity.confederation").str().and_then(|c| CONFEDERATIONS.iter().position(|x| x.0 == c));
        let name = confederation.and_then(|i| CONTINENTS.get(i)).filter(|n| !n.is_empty());
        name.and_then(|n| self.db.as_ref()?.continents.iter().find(|c| c.1 == **n)).map_or(Area::World, |c| Area::Continent(c.0))
    }

    /// The systems of cards of the original, each with the numbers of the first body that has it.
    pub fn card_systems(&self) -> Vec<(&str, &Json)> {
        let mut out: Vec<(&str, &Json)> = Vec::new();
        for body in self.files.values().filter_map(|e| e.original.as_ref()).flat_map(|f| f.get("discipline").arr()) {
            if let Some(mode) = body.get("mode").str().filter(|m| !out.iter().any(|x| x.0 == *m)) {
                out.push((mode, body.get("params")));
            }
        }
        out
    }

    /// The name of the pack a file is as in.
    pub fn pack_of(&self, key: &str) -> Option<String> {
        let e = self.files.get(key).filter(|e| e.status() == Status::Packed)?;
        let pack = &self.packs.get(e.packed.as_ref()?.0)?.json;
        ["label", "id"].iter().find_map(|k| pack.get(k).str().filter(|t| !t.is_empty())).map(str::to_string)
    }

    /// Whether a pack of the folder has the file of a key.
    pub fn in_a_pack(&self, key: &str) -> bool {
        self.packs.iter().any(|p| p.keys.iter().any(|k| k == key))
    }

    /// Whether the player, and no pack, turned a competition off.
    pub fn turned_off(&self, key: &str) -> bool {
        self.off.contains(key) && !self.packs.iter().any(|p| !p.is_own() && p.off().any(|o| o == key))
    }

    /// The files that are not saved yet.
    pub fn unsaved(&self) -> Vec<&String> {
        self.files.iter().filter(|(_, e)| e.changed()).map(|(k, _)| k).collect()
    }

    pub fn is_saved(&self) -> bool {
        self.off == self.saved_off && !self.files.values().any(Entry::changed)
    }

    // ---------------------------------------------------------------------------------------------------- changing

    /// Puts files (`None` takes one out) and the list of what is off in one step of undo. Changes with the same `tag`,
    /// one right after the other, are one step.
    pub fn change(&mut self, files: Vec<(String, Option<Json>)>, off: Option<BTreeSet<String>>, tag: &str) {
        let mut step = Step { files: Vec::new(), off: None, tag: tag.to_string(), at: Instant::now() };
        for (key, after) in files {
            let entry = self.files.entry(key.clone()).or_default();
            let after = after.map(|f| settled(entry, original(&key), f));
            if entry.now != after {
                let before = std::mem::replace(&mut entry.now, after.clone());
                step.files.push((key, before, after));
            }
        }
        if let Some(off) = off.filter(|o| *o != self.off) {
            step.off = Some((std::mem::replace(&mut self.off, off.clone()), off));
        }
        if step.files.is_empty() && step.off.is_none() {
            return;
        }
        self.revision += 1;
        if other_names(&step) {
            // what was changed in a file goes over what the game makes of it now
            for (key, base) in self.refit() {
                let Some(e) = self.files.get_mut(&key).filter(|e| e.now != e.original && e.status() != Status::Packed) else { continue };
                let after = rebased(&base, &e.now, &e.original);
                let before = std::mem::replace(&mut e.now, after.clone());
                match step.files.iter_mut().find(|f| f.0 == key) {
                    Some(f) => f.2 = after,
                    None if before != after => step.files.push((key, before, after)),
                    None => {}
                }
            }
        }
        self.redo.clear();
        let same = |last: &&mut Step| {
            !tag.is_empty() && last.tag == tag && last.at.elapsed() < SAME_CHANGE && last.off.is_none() && step.off.is_none()
                && last.files.iter().map(|f| &f.0).eq(step.files.iter().map(|f| &f.0))
        };
        if let Some(last) = self.undo.last_mut().filter(same) {
            last.at = step.at;
            for (old, new) in last.files.iter_mut().zip(step.files) {
                old.2 = new.2;
            }
            return;
        }
        self.undo.push(step);
        if self.undo.len() > STEPS {
            self.undo.remove(0);
        }
    }

    /// Writes values into a file, as one step; with it goes the league below, when other clubs come down to it. What was changed
    /// there is told. A number comes digit by digit, or as it is dragged ("18" is 1 before): what goes with it follows from
    /// what the files were before the first of them.
    pub fn edit(&mut self, key: &str, edits: &[Edit]) -> Option<String> {
        if edits.is_empty() {
            return None; // a page only opened changes nothing: the file read again may not be the one of a pack to the letter
        }
        let paths: Vec<&str> = edits.iter().map(|e| e.path.as_str()).collect();
        // what is typed or dragged goes together; each item picked for a list is a step
        let typed = |v: &Json| matches!(v, Json::Num(_) | Json::Str(_)) || !v.arr().is_empty() && v.arr().iter().all(|n| n.num().is_some());
        let tag = if edits.is_empty() || !edits.iter().all(|e| e.value.as_ref().is_some_and(typed)) { String::new() } else { format!("{key} {}", paths.join(" ")) };
        let number = matches!(edits, [e] if e.value.as_ref().is_some_and(|v| v.int().is_some()));
        let first: Vec<_> = self.undo.iter().rev().take_while(|s| number && s.tag == tag).flat_map(|s| &s.files).map(|f| (f.0.clone(), f.1.clone())).collect();
        let mut now: BTreeMap<String, Option<Json>> = BTreeMap::new();
        for (k, before) in first {
            let Some(e) = self.files.get_mut(&k) else { continue };
            let was = std::mem::replace(&mut e.now, before);
            now.entry(k).or_insert(was);
        }
        let (mut files, said) = self.edited(key, edits).unwrap_or_default();
        for (k, was) in now {
            let Some(e) = self.files.get_mut(&k) else { continue };
            let before = std::mem::replace(&mut e.now, was);
            if !files.iter().any(|f| f.0 == k) {
                files.push((k, before));
            }
        }
        self.change(files, None, &tag);
        said
    }

    /// The files after the edits, and what is to be told.
    #[allow(clippy::type_complexity)]
    fn edited(&self, key: &str, edits: &[Edit]) -> Option<(Vec<(String, Option<Json>)>, Option<String>)> {
        let entry = self.files.get(key)?;
        let before = entry.now.as_ref()?;
        let mut file = before.clone();
        for e in edits {
            match &e.value {
                Some(v) => {
                    file.set(&e.path, v.clone());
                }
                None => unset(&mut file, original(key), &e.path),
            }
        }
        if edits.iter().any(|e| e.path.starts_with("stages.")) {
            stages::settle(before, &mut file);
            stages::side_by_side(before, &mut file);
        }
        for (calendar, _) in edits.iter().filter_map(|e| e.path.split_once(".rounds")) {
            dates::settle(before, &mut file, calendar);
        }
        // back to the values it is changed from is that one, whatever the order of the members
        if let Some(o) = entry.base().filter(|o| **o != file && differences(o, &file).is_empty()) {
            file = o.clone();
        }
        let (below, said) = match edits.iter().any(|e| up_down::concerns(&e.path)) {
            true => up_down::other_half(self, key, before, &mut file, self.lang),
            false => (None, None),
        };
        // whose code plays it (`engine`) follows from the file before the change too
        let whole = |(k, f): (String, Json)| {
            let f = self.files.get(&k).map(|e| settled(e, e.original.as_ref(), f.clone())).unwrap_or(f);
            (k, Some(f))
        };
        Some(([(key.to_string(), file)].into_iter().chain(below).map(whole).collect(), said))
    }

    /// The value of the original, or of the pack, back at a place of a file; what was changed in the league below is told.
    pub fn reset(&mut self, key: &str, path: &str) -> Option<String> {
        let original = self.files.get(key).and_then(Entry::base)?;
        let (up, last) = path.rsplit_once('.').unwrap_or(("", path));
        let up = if up.is_empty() { original } else { original.at(up) };
        let has = up.has(last) || last.parse::<usize>().is_ok_and(|i| i < up.arr().len());
        let value = has.then(|| original.at(path).clone());
        self.edit(key, &[Edit { path: path.to_string(), value }])
    }

    /// The original, or what the pack has, back in the place of a file, with the other half of it in the league below, which is told.
    pub fn restore(&mut self, key: &str) -> Option<String> {
        let entry = self.files.get(key)?;
        let original = entry.base()?.clone();
        let (below, said) = entry.now.as_ref().map_or((None, None), |now| up_down::other_half(self, key, now, &mut original.clone(), self.lang));
        self.change([(key.to_string(), original)].into_iter().chain(below).map(|(k, f)| (k, Some(f))).collect(), None, "");
        said
    }

    /// Whether a file can be taken out: one the original does not have and that does not come in a pack.
    pub fn can_delete(&self, key: &str) -> bool {
        self.files.get(key).is_some_and(|e| e.original.is_none()) && !self.in_a_pack(key)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    fn walk(&mut self, back: bool) -> Option<String> {
        let step = if back { self.undo.pop() } else { self.redo.pop() }?;
        let put = |p: &mut Project| for (key, before, after) in &step.files {
            if let Some(e) = p.files.get_mut(key) {
                e.now = if back { before.clone() } else { after.clone() };
            }
        };
        put(self);
        if other_names(&step) {
            self.refit();
            put(self);
        }
        if let Some((before, after)) = &step.off {
            self.off = if back { before.clone() } else { after.clone() };
        }
        self.revision += 1;
        let key = step.files.first().map(|f| f.0.clone());
        if back { self.redo.push(step) } else { self.undo.push(Step { tag: String::new(), ..step }) }
        key
    }

    /// Takes the last step back; the key of the file it changed.
    pub fn undo(&mut self) -> Option<String> {
        self.walk(true)
    }

    /// What was done up to here is not to be taken back.
    pub fn forget_steps(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }

    pub fn redo(&mut self) -> Option<String> {
        self.walk(false)
    }

    // ---------------------------------------------------------------------------------------------------- on and off

    /// The file that says whether a competition may be turned off: the original's own, when it is one of its.
    fn turned_by(&self, key: &str) -> Option<&Json> {
        let e = self.files.get(key)?;
        e.original.as_ref().or(e.now.as_ref())
    }

    /// Whether the game turns a competition off by itself in this database: its clubs are not there.
    pub fn off_here(&self, key: &str) -> bool {
        self.fit.as_ref().is_some_and(|f| f.pack.get("inactive").arr().iter().any(|i| i.str() == Some(key)))
    }

    /// Whether the game lets the player turn a competition off.
    pub fn may_turn_off(&self, key: &str) -> bool {
        !self.off_here(key) && self.turned_by(key).is_some_and(|f| f.get("optional").bool() == Some(true))
    }

    /// A competition turned off that this one is not held without.
    pub fn without(&self, key: &str) -> Option<&str> {
        let e = self.files.get(key)?;
        needs(key, e.now.as_ref().or(e.original.as_ref())?).iter().filter_map(Json::str).find(|n| self.off.contains(*n) || self.off_here(n))
    }

    /// Whether a competition is out of the game: by the player, or because one it needs is.
    pub fn is_off(&self, key: &str) -> bool {
        self.off_here(key) || self.may_turn_off(key) && (self.off.contains(key) || self.without(key).is_some())
    }

    pub fn turn(&mut self, key: &str, on: bool) {
        let mut off = self.off.clone();
        if on { off.remove(key) } else { off.insert(key.to_string()) };
        self.change(Vec::new(), Some(off), "");
    }

    /// The ones the player turned off.
    pub fn off(&self) -> &BTreeSet<String> {
        &self.off
    }

    // ---------------------------------------------------------------------------------------------------- checking

    /// What is wrong with the files that are not the original's and with the packs, the errors first. An error leaves its
    /// file out of a new career, with the original's or nothing in its place; what the game takes a file with is a warning.
    pub fn findings(&self, lang: Lang) -> Vec<Finding> {
        self.found(lang, &|f| self.blocks(f))
    }

    /// `findings`, `held` saying which errors do not let the files be saved.
    fn found(&self, lang: Lang, held: &dyn Fn(&Finding) -> bool) -> Vec<Finding> {
        let written = self.in_force();
        let mut files: Vec<(String, &Json)> = written.iter().map(|(k, f)| (k.clone(), &**f)).collect();
        // of a pack, what is not in its files; what is off counts as its list does, saved or not
        let packs: Vec<(String, Json)> = self.packs.iter().map(|p| {
            let keep = |k: &str, v: &Json| match k {
                "inactive" => v.str().is_none_or(|i| self.off.contains(i)),
                "presets" => place_of(v, &files).is_none(), // the others are with the files they are for
                _ => true,
            };
            let members = p.json.members().iter().filter(|m| m.0 != "files").map(|(k, v)| match v {
                Json::Arr(a) => (k.clone(), a.iter().filter(|x| keep(k, x)).cloned().collect::<Vec<_>>().into()),
                _ => (k.clone(), v.clone()),
            });
            (base_name(&p.path), Json::Obj(members.collect()))
        }).collect();
        let off = object([("inactive", self.off.iter().map(|i| Json::from(i.as_str())).chain(self.fit.iter().flat_map(|f| f.pack.get("inactive").arr().to_vec())).collect::<Vec<_>>().into())]);
        files.extend(packs.iter().map(|(name, pack)| (name.clone(), pack)).chain([(String::new(), &off)]));
        // the ones made for this database are the game's to take or to leave out too
        let mine = |k: &str| self.files.get(k).map_or(!k.is_empty(), |e| e.now.as_ref() != original(k));
        let (mut all, mut out) = (Vec::new(), BTreeSet::new());
        self.led.borrow_mut().clear();
        loop {
            let mut found = validate(&files, &|k| mine(k) && !out.contains(k), self.db.as_ref(), lang);
            for f in found.iter_mut().filter(|f| f.level == Level::Error) {
                if !self.is_file(&f.file) || self.files.get(&f.file).is_some_and(|e| e.is_lent(&f.path)) || absent(f, &files, self.db.as_ref()).is_some() {
                    f.level = Level::Warning;
                }
            }
            let wrong: BTreeSet<String> = found.iter().filter(|f| f.level == Level::Error).map(|f| f.file.clone()).collect();
            if !out.is_empty() {
                let with = pick(lang, "With the original in the place of what stays out", "Com o original no lugar do que fica de fora");
                found.iter_mut().filter(|f| f.level == Level::Error).for_each(|f| f.message = format!("{with}: {}", f.message));
                self.led.borrow_mut().extend(wrong.iter().cloned());
            }
            // as in the game, one that is out may take others that count on it; while the save is held it is only one mistake
            let last = wrong.is_empty() || found.iter().any(held);
            all.extend(found.into_iter().filter(|f| last || wrong.contains(&f.file)));
            if last {
                break;
            }
            files.retain(|f| !wrong.contains(&f.0));
            files.extend(wrong.iter().filter_map(|k| Some((k.clone(), original(k)?))));
            out.extend(wrong);
        }
        all.extend(self.files.iter().filter_map(|(k, e)| self.of_other_clubs(k, e, lang)));
        all.sort_by_key(|f| f.level != Level::Error);
        // what holds for several stages or seasons is told of the same place more than once
        let mut said = BTreeSet::new();
        let of_fit = |f: &Finding| self.is_fitted(&f.file) && (self.is_known(&self.of_fit, f) || self.files.get(&f.file).is_some_and(|e| e.status() == Status::Original));
        all.retain(|f| f.level == Level::Error || !of_fit(f));
        all.retain(|f| said.insert((f.file.clone(), f.path.clone(), f.message.clone())));
        all
    }

    /// A file that has a league with the original's number of clubs where this database has another: the game takes it as it is.
    fn of_other_clubs(&self, key: &str, e: &Entry, lang: Lang) -> Option<Finding> {
        let clubs = |f: Option<&Json>| f?.at("table.clubs").int();
        let (here, now) = (clubs(e.original.as_ref())?, clubs(e.now.as_ref())?);
        let message = match lang {
            Lang::En => format!("This database has {here} clubs in this league, and the file plays it with {now}, the number of the original. To play it with the {here}, use \"Back to this database's\" in The file, and make your changes again."),
            Lang::Pt => format!("Esta base tem {here} clubes nesta liga, e o arquivo a joga com {now}, o número do original. Para jogar com os {here}, use \"Voltar ao desta base\" em O arquivo e refaça as suas mudanças."),
        };
        // (one that tells of the real competition says its number on purpose)
        let told = e.now.as_ref().is_some_and(|f| f.has("about"));
        (here != now && !told && clubs(original(key)) == Some(now)).then(|| Finding { level: Level::Warning, file: key.to_string(), path: "table.clubs".to_string(), message })
    }

    /// The errors the folder has: of each file, and of the ones that count on another the game leaves out.
    fn known_here(&self) -> Vec<Known> {
        let out = self.found(Lang::En, &|_| false).into_iter().filter(|f| f.level == Level::Error);
        let out = out.filter_map(|f| Some((f.file.clone(), unnumbered(&f.path), self.file(&f.file)?.at(&f.path).clone())));
        known(self, self.db.as_ref()).0.into_iter().chain(out).collect()
    }

    /// Whether the game has, or will have, a file of the player's or of its own making for the key:
    /// not of a pack, nor of what only got the options of one, which are for the editor.
    fn is_file(&self, key: &str) -> bool {
        self.is_fitted(key) || self.files.get(key).is_some_and(|e| e.path.is_some() || e.changed() || e.pack.is_some_and(|i| self.packs[i].keys.iter().any(|k| k == key)))
    }

    fn is_known(&self, list: &[Known], f: &Finding) -> bool {
        list.iter().any(|k| k.0 == f.file && k.1 == unnumbered(&f.path) && self.file(&f.file).is_some_and(|file| *file.at(&f.path) == k.2))
    }

    /// Whether a finding of the last check holds the save: an error that was not in the folder yet, nor is of the original's
    /// own file, nor comes from another one that is out.
    pub fn blocks(&self, f: &Finding) -> bool {
        f.level == Level::Error && !self.led.borrow().contains(&f.file) && !self.is_known(&self.of_folder, f) && !self.is_known(&self.of_original, f)
    }

    // ---------------------------------------------------------------------------------------------------- saving

    /// The file of `central\` a key was read from, or is to be saved to.
    pub fn path_of(&self, key: &str) -> String {
        let read = self.files.get(key).and_then(|e| e.path.clone());
        read.or_else(|| Some(free_path(&self.central()?, &file_name(key)))).map_or_else(|| file_name(key), |p| base_name(&p))
    }

    /// Whether a file of its own in `central\` gives it.
    pub fn in_folder(&self, key: &str) -> bool {
        self.files.get(key).is_some_and(|e| e.path.is_some())
    }

    /// Puts what was changed in another project over this one, in one step of undo; the keys of the files that this one has
    /// otherwise than the other had them.
    pub fn take(&mut self, from: &Project) -> Vec<String> {
        let (mut files, mut both) = (Vec::new(), Vec::new());
        for (key, e) in from.files.iter().filter(|(_, e)| e.changed()) {
            let there = self.file(key);
            // one that nothing was changed in follows what the game makes for the database, with the names of each side
            let untouched = e.saved == e.original && self.entry(key).is_some_and(|x| x.now == x.original);
            if there != e.saved.as_ref() && !untouched {
                both.push(key.clone());
            }
            files.push((key.clone(), over_another(e.saved.as_ref(), e.now.as_ref(), there)));
        }
        let off = self.off.iter().chain(from.off.difference(&from.saved_off)).filter(|i| from.off.contains(*i) || !from.saved_off.contains(*i)).cloned().collect();
        self.change(files, Some(off), "");
        both
    }

    /// Writes what changed to `central\`; the names of the files written or taken out. Nothing is written while there
    /// is an error the folder did not have, nor over what another program wrote there: that is read, with the changes over it.
    pub fn save(&mut self, lang: Lang) -> Result<Vec<String>, String> {
        let Some(central) = self.central() else { return Err(pick(lang, "no game folder is open", "nenhuma pasta do jogo está aberta").to_string()) };
        if on_disk(&central) != self.on_disk {
            let mut now = Project::open(self.folder.as_deref().unwrap_or(&central));
            let both = now.take(self);
            (now.lang, now.revision, now.nations) = (self.lang, self.revision + 1, std::mem::take(&mut self.nations));
            *self = now;
            let text = pick(lang, "the central folder was changed outside this window; it was read again, with your changes over it. See if it is right and save again",
                "a pasta central foi mudada fora desta janela; ela foi lida de novo, com as suas mudanças por cima. Veja se está certo e grave de novo");
            let both = if both.is_empty() { String::new() } else { format!(" ({}: {})", pick(lang, "changed there and here", "mudado lá e aqui"), self.some(&both)) };
            return Err(format!("{text}{both}"));
        }
        let errors = self.findings(lang).iter().filter(|f| self.blocks(f)).count();
        if errors > 0 {
            let errors = counted(errors as i64, pick(lang, "error", "erro"), pick(lang, "errors", "erros"));
            return Err(format!("{errors} {}", pick(lang, "to fix first", "a corrigir antes")));
        }
        let done = self.write(&central, lang);
        self.on_disk = on_disk(&central);
        self.of_folder = self.known_here();
        done
    }

    fn write(&mut self, central: &Path, lang: Lang) -> Result<Vec<String>, String> {
        let mut done = Vec::new();
        let made = self.fit.as_ref().map_or(&[][..], |f| f.pack.get("files").arr());
        for (key, e) in self.files.iter_mut().filter(|(_, e)| e.changed()) {
            let packed = self.packs.iter().any(|p| p.keys.contains(key));
            let as_packed = e.status() == Status::Packed;
            match &e.own() {
                Some(now) if !as_packed && (packed || e.original.as_ref() != Some(now)) => {
                    let path = e.path.clone().unwrap_or_else(|| free_path(central, &file_name(key)));
                    let mut file = written(original(key), now);
                    // the ladder of a file that says nothing of it is the one of this database: the original's is said too
                    if let Some(made) = made.iter().find(|m| key_of(m).as_deref() == Some(key)) {
                        let read = over_original(original(key), over_made(made, &file).as_ref().unwrap_or(&file));
                        for path in changes(&read, now).into_iter().filter(|p| p.starts_with("turnover.")) {
                            now.find(&path).into_iter().for_each(|v| _ = file.set(&path, v.clone()));
                        }
                    }
                    write_file(&path, &file.text())?;
                    done.push(base_name(&path));
                    (e.path, e.pack) = (Some(path), None);
                }
                // with every other file of the same id, which would be in force with this one gone
                _ => {
                    for path in e.path.iter().chain(&e.others) {
                        put_away(path)?;
                        done.push(base_name(path));
                    }
                    e.path = None;
                    e.others.clear();
                    e.pack = e.packed.as_ref().map(|p| p.0);
                }
            }
            e.saved = e.now.clone();
        }
        if self.off != self.saved_off {
            done.extend(self.save_off(central, lang)?);
        }
        self.unread.retain(|u| !u.0.ends_with(".json") || central.join(&u.0).exists());
        Ok(done)
    }

    /// The competitions turned off: the player's list in a pack of its own; one turned on again leaves the list of the
    /// pack that had it.
    fn save_off(&mut self, central: &Path, lang: Lang) -> Result<Vec<String>, String> {
        let mut done = Vec::new();
        let mut more: Vec<String> = self.off.iter().filter(|i| !self.packs.iter().any(|p| p.off().any(|o| o == *i))).cloned().collect();
        if !more.is_empty() && !self.packs.iter().any(Pack::is_own) {
            let label = pick(lang, "Competitions turned off", "Competições desligadas");
            let json = object([("format", "cm0102-central".into()), ("version", 2i64.into()), ("kind", "pack".into()), ("id", "inactive".into()),
                ("label", label.into()), ("inactive", Json::Arr(Vec::new())), ("files", Json::Arr(Vec::new()))]);
            self.packs.push(Pack { path: free_path(central, OFF_FILE), json, keys: Vec::new() });
        }
        for pack in &mut self.packs {
            let mut list: Vec<String> = pack.off().filter(|i| self.off.contains(*i)).map(str::to_string).collect();
            if pack.is_own() {
                list.append(&mut more);
            }
            if pack.off().eq(list.iter().map(String::as_str)) {
                continue;
            }
            let empty = list.is_empty();
            pack.json.set("inactive", list.into_iter().map(Json::from).collect::<Vec<_>>());
            if empty && pack.is_list() { put_away(&pack.path)? } else { write_file(&pack.path, &pack.json.text())? }
            done.push(base_name(&pack.path));
        }
        self.saved_off = self.off.clone();
        Ok(done)
    }
}

/// Whether a step gives the rows of the database other names.
fn other_names(step: &Step) -> bool {
    let names = |f: &Option<Json>| f.as_ref().map_or(Json::Null, |f| f.get("names").clone());
    step.files.iter().any(|f| f.0 == WORLD && names(&f.1) != names(&f.2))
}

/// Takes a member out. Outside the blocks taken whole, an absent member is the original's: one the original has is
/// written as null, and a list of its first level as an empty one.
fn unset(file: &mut Json, original: Option<&Json>, path: &str) {
    let whole = path.split_once('.').is_some_and(|(block, _)| ["calendar", "stages", "entrants", "variants"].contains(&block));
    let in_list = path.rsplit_once('.').is_some_and(|(up, _)| matches!(file.at(up), Json::Arr(_)));
    match original.map_or(&Json::Null, |o| o.at(path)) {
        Json::Null => file.remove(path),
        _ if whole || in_list => file.remove(path),
        Json::Arr(_) if !path.contains('.') => file.set(path, Json::Arr(Vec::new())),
        _ => file.set(path, Json::Null),
    };
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::hub::schema;

    /// A folder of its own under the temporary one, deleted at the end.
    pub struct Folder(pub PathBuf);

    impl Folder {
        pub fn new(name: &str) -> Folder {
            let path = std::env::temp_dir().join(format!("hub_editor_{}_{}", name, std::process::id()));
            std::fs::remove_dir_all(&path).ok();
            std::fs::create_dir_all(&path).unwrap();
            Folder(path)
        }

        pub fn read(&self, name: &str) -> String {
            std::fs::read_to_string(self.0.join("central").join(name)).unwrap_or_default()
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.0).ok();
        }
    }

    pub fn set(path: &str, value: impl Into<Json>) -> Edit {
        Edit { path: path.to_string(), value: Some(value.into()) }
    }

    fn library(key: &str) -> String {
        LIBRARY.iter().find(|x| x.0 == key).unwrap().1.replace("\r\n", "\n")
    }

    /// A file of a pack is not the player's until he changes it, and it goes back to what the pack has, in the same session or after it
    /// was saved and read again; then no file by itself is left over it.
    #[test]
    fn back_to_the_pack() {
        for database in [false, true] {
            let f = Folder::new("back");
            if database {
                super::super::wizard::tests::with_database(&f);
            }
            let pack = r#"{"format": "cm0102-central", "version": 2, "kind": "pack", "id": "p", "label": "The pack", "files": [
                {"format": "cm0102-central", "version": 2, "kind": "competition", "id": "eng_prm", "rules": {"bench": 9}},
                {"format": "cm0102-central", "version": 2, "kind": "nation", "id": "aut", "like": "por", "playable": true, "identity": {"db": "Austria"}, "season": {"end": "24/05"}}],
                "presets": [{"name": "six", "targets": ["ita_ser_a"], "patch": {"rules": {"bench": 6}}}]}"#;
            write_file(&f.0.join("central/pack.json"), pack).unwrap();
            let mut p = Project::open(&f.0);
            let status = |p: &Project, k: &str| p.entry(k).unwrap().status();
            let bench = |p: &Project| p.file("eng_prm").unwrap().at("rules.bench").int();
            for k in ["eng_prm", "nation:aut", "ita_ser_a"] {
                assert_eq!(status(&p, k), Status::Packed, "{k}");
            }
            assert_eq!((p.pack_of("eng_prm").as_deref(), status(&p, "eng_first")), (Some("The pack"), Status::Original));
            // a value back, and then the file
            p.edit("eng_prm", &[set("rules.bench", 7i64)]);
            assert_eq!(status(&p, "eng_prm"), Status::Edited);
            p.reset("eng_prm", "rules.bench");
            assert!(p.is_saved() && status(&p, "eng_prm") == Status::Packed && bench(&p) == Some(9));
            for k in ["eng_prm", "nation:aut", "ita_ser_a"] {
                p.edit(k, &[set("label", "Mine")]);
            }
            p.edit("eng_prm", &[set("rules.bench", 7i64)]);
            p.save(Lang::En).unwrap();
            assert!(f.read("eng_prm.json").contains("7") && f.read("nation_aut.json").contains("Mine"));
            let mut p = Project::open(&f.0);
            assert_eq!((status(&p, "eng_prm"), status(&p, "nation:aut"), bench(&p)), (Status::Edited, Status::Edited, Some(7)));
            for k in ["eng_prm", "nation:aut", "ita_ser_a"] {
                p.restore(k);
                assert_eq!(status(&p, k), Status::Packed, "{k}");
            }
            assert!(bench(&p) == Some(9) && p.out_of_force(0).len() == 2);
            p.save(Lang::En).unwrap();
            assert!(["eng_prm", "nation_aut", "ita_ser_a"].iter().all(|k| !f.0.join(format!("central/{k}.json")).exists()) && p.out_of_force(0).is_empty());
            let p = Project::open(&f.0);
            assert!(bench(&p) == Some(9) && ["eng_prm", "nation:aut", "ita_ser_a"].iter().all(|k| status(&p, k) == Status::Packed));
        }
    }

    /// A new nation says the rules it is `like` another in, and what its file says over them.
    #[test]
    fn a_nation_like_another() {
        let f = Folder::new("like");
        let text = r#"{"format": "cm0102-central", "version": 2, "kind": "nation", "id": "aut", "like": "por", "playable": true, "identity": {"db": "Austria"}, "season": {"end": "24/05"}}"#;
        write_file(&f.0.join("central/nation_aut.json"), text).unwrap();
        let mut p = Project::open(&f.0);
        let of = |p: &Project, key: &str, path: &str| p.file(key).unwrap().at(path).clone();
        assert!(p.is_saved() && p.entry("nation:aut").unwrap().status() == Status::New);
        assert_eq!((of(&p, "nation:aut", "season.end").str(), of(&p, "nation:aut", "season.start")), (Some("24/05"), of(&p, "nation:por", "season.start")));
        assert_eq!(of(&p, "nation:aut", "discipline.0.params"), of(&p, "nation:por", "discipline.0.params"));
        let own = ["discipline.0.rule_set", "roles", "competitions", "presets", "squad.subs_source"];
        assert!(own.iter().all(|path| of(&p, "nation:aut", path).is_null() && !of(&p, "nation:por", path).is_null()));
        // a member taken out is the other's again, as the game reads it
        p.edit("nation:aut", &[Edit { path: "season.end".into(), value: None }]);
        assert_eq!(of(&p, "nation:aut", "season.end"), of(&p, "nation:por", "season.end"));
    }

    /// Every library file opened from the folder and written again, whole, with a value changed and changed back.
    #[test]
    fn every_library_file_comes_back_unchanged() {
        let f = Folder::new("unchanged");
        let mut p = Project::open(&f.0);
        for (key, _) in LIBRARY {
            p.edit(key, &[set("label", "x")]);
        }
        // the original of the second Japanese league has a round on 31 April: only a warning
        assert_eq!(p.save(Lang::En).unwrap().len(), LIBRARY.len());
        // each with only what it changes
        assert!(LIBRARY.iter().all(|(key, _)| Json::parse(&f.read(&file_name(key))).unwrap().members().len() == 5));
        let mut p = Project::open(&f.0);
        assert!(p.is_saved() && p.unread.is_empty());
        for (key, _) in LIBRARY {
            assert_eq!(p.entry(key).unwrap().status(), Status::Edited, "{key}");
            p.edit(key, &[Edit { path: "label".into(), value: None }]);
            assert_eq!(p.file(key), original(key), "{key}");
        }
        p.save(Lang::En).unwrap();
        assert!(!f.0.join("central/eng_prm.json").exists() && f.0.join("central/eng_prm.json.bak").exists());
        assert!(LIBRARY.iter().all(|(key, _)| p.entry(key).unwrap().status() == Status::Original));
    }

    /// Every member of every library file: its value written over itself changes nothing; another value is written, read
    /// back and undone.
    #[test]
    fn every_member_is_written_and_read() {
        fn leaves(v: &Json, path: &str, out: &mut Vec<String>) {
            let join = |k: &str| if path.is_empty() { k.to_string() } else { format!("{path}.{k}") };
            match v {
                Json::Obj(m) if !m.is_empty() => m.iter().filter(|(k, _)| !k.contains('.')).for_each(|(k, x)| leaves(x, &join(k), out)),
                Json::Arr(a) if !a.is_empty() => a.iter().enumerate().for_each(|(i, x)| leaves(x, &join(&i.to_string()), out)),
                _ => out.push(path.to_string()),
            }
        }
        let mut p = Project::new();
        let mut count = 0;
        for (key, _) in LIBRARY {
            let file = p.file(key).unwrap().clone();
            let mut all = Vec::new();
            leaves(&file, "", &mut all);
            let same: Vec<Edit> = all.iter().map(|path| set(path, file.at(path).clone())).collect();
            p.edit(key, &same);
            assert_eq!(p.entry(key).unwrap().status(), Status::Original, "{key}");
            // one of every seven, for the time it takes
            for path in all.iter().step_by(7) {
                let other = if matches!(file.at(path), Json::Arr(_)) { Json::from(vec!["another".into()]) } else { "another".into() };
                p.edit(key, &[set(path, other.clone())]);
                assert_eq!(p.file(key).unwrap().at(path), &other, "{key} {path}");
                assert_eq!(p.undo().as_deref(), Some(*key));
                count += 1;
            }
            assert_eq!(p.file(key).unwrap(), &file, "{key}");
        }
        assert!(count > 5000, "{count}");
    }

    /// A day of the dates that hold in the other years: the season of 2001 keeps its own, in the checks as in the game.
    #[test]
    fn a_change_beside_a_change_by_year() {
        for (key, path, v) in [("pol_second", "calendar.rounds.18.date", "11/03"), ("pol_lge_cup", "stages.0.rounds.3.draw.date", "02/11")] {
            let mut p = Project::new();
            let years = p.file(key).unwrap().get("variants").clone();
            p.edit(key, &[set(path, v)]);
            assert_eq!(p.file(key).unwrap().get("variants"), &years, "{key}");
            let errors: Vec<_> = p.findings(Lang::En).into_iter().filter(|f| f.level == Level::Error).collect();
            assert!(errors.is_empty(), "{key}: {errors:?}");
        }
    }

    #[test]
    fn undo_redo_and_what_goes_together() {
        let mut p = Project::new();
        p.edit("eng_prm", &[set("rules.bench", 6i64)]);
        p.edit("eng_prm", &[set("rules.bench", 7i64)]); // the same field right after: one step
        p.edit("eng_prm", &[set("rules.subs", 5i64)]);
        assert_eq!(p.unsaved(), ["eng_prm"]);
        p.undo();
        assert_eq!((p.file("eng_prm").unwrap().at("rules.bench").int(), p.file("eng_prm").unwrap().at("rules.subs").str()), (Some(7), Some(NATION)));
        p.undo();
        assert_eq!(p.entry("eng_prm").unwrap().status(), Status::Original);
        assert!(!p.can_undo() && p.can_redo());
        p.redo();
        assert_eq!(p.file("eng_prm").unwrap().at("rules.bench").int(), Some(7));
        p.restore("eng_prm");
        assert!(p.is_saved());
        // a member the original has is taken out as null: an absent one would be the original's
        p.edit("eng_prm", &[Edit { path: "rules.bench".into(), value: None }, Edit { path: "calendar.rounds.0".into(), value: None }]);
        let f = p.file("eng_prm").unwrap();
        assert!(f.get("rules").has("bench") && f.at("rules.bench").is_null());
        p.edit("bra_nat_first", &[Edit { path: "variants".into(), value: None }]);
        assert_eq!(p.file("bra_nat_first").unwrap().get("variants"), &Json::Arr(Vec::new()), "without the member the original's would hold");
        p.reset("bra_nat_first", "variants");
        assert_eq!(p.entry("bra_nat_first").unwrap().status(), Status::Original);
        p.edit("eng_first", &[set("rules.bench", 7i64), Edit { path: "rules.legs".into(), value: None }, set("rules.round_count", 9i64)]);
        for path in ["rules.bench", "rules.legs", "rules.round_count"] {
            assert_eq!(p.entry("eng_first").unwrap().status(), Status::Edited);
            p.reset("eng_first", path);
        }
        assert_eq!(p.entry("eng_first").unwrap().status(), Status::Original, "the order of the members does not count");
        let f = p.file("eng_prm").unwrap();
        assert_eq!(f.at("calendar.rounds").arr().len() + 1, p.entry("eng_prm").unwrap().original.as_ref().unwrap().at("calendar.rounds").arr().len());
    }

    /// Only what differs from the original is written, the file before stays as .bak, an error stops everything.
    #[test]
    fn saving() {
        let f = Folder::new("saving");
        let mut p = Project::open(&f.0);
        assert!(p.db.is_none() && p.db_error.is_some());
        p.edit("eng_prm", &[set("rules.bench", 7i64)]);
        p.edit("nation:eng", &[set("squad.subs_named", 7i64)]);
        assert_eq!(p.save(Lang::En).unwrap(), ["eng_prm.json", "nation_eng.json"]);
        assert_eq!(std::fs::read_dir(f.0.join("central")).unwrap().count(), 2);
        let first = f.read("eng_prm.json");
        let last = |p: &Project| p.file("eng_prm").unwrap().at("calendar.christmas.reference").int();
        let was = last(&p);
        p.edit("eng_prm", &[Edit { path: "calendar.rounds.3".into(), value: None }]);
        assert_eq!(last(&p), was.map(|n| n - 1), "the year's end goes by the last round before it");
        p.undo();
        assert_eq!(Json::parse(&first).unwrap().at("rules.bench").int(), Some(7));
        p.edit("eng_prm", &[set("rules.bench", 9i64)]);
        p.save(Lang::En).unwrap();
        assert_eq!(f.read("eng_prm.json.bak"), first);
        let second = f.read("eng_prm.json");
        p.edit("eng_prm", &[set("rules.bench", 99i64)]);
        assert_eq!(p.save(Lang::En).unwrap_err(), "1 error to fix first");
        assert_eq!(f.read("eng_prm.json"), second);
        // what makes the dates is for the hub: the game has nothing to say of it
        p.edit("eng_prm", &[set("rules.bench", 9i64), set("generator.min_rest_days", 3i64), set("conflicts.banned_dates", "postpone")]);
        assert!(!p.findings(Lang::En).iter().any(|f| ["generator", "conflicts"].iter().any(|k| f.path.starts_with(k))), "{:?}", p.findings(Lang::En));
        assert!(!p.file("eng_prm").unwrap().has("engine"));
        // another structure is for the hub to play, and the original's again is for the game's code
        p.edit("eng_prm", &[set("rules.legs", 1i64)]);
        assert_eq!(p.file("eng_prm").unwrap().get("engine").str(), Some("data"));
        p.edit("eng_prm", &[set("rules.legs", 2i64)]);
        assert!(!p.file("eng_prm").unwrap().has("engine"));
        // a file with only what it changes
        std::fs::write(f.0.join("central/ita_a.json"), r#"{"format": "cm0102-central", "version": 2, "kind": "competition", "id": "ita_ser_a", "rules": {"bench": 8}}"#).unwrap();
        std::fs::write(f.0.join("central/broken.json"), "{").unwrap();
        let mut p = Project::open(&f.0);
        assert_eq!(p.unread.len(), 1);
        let ita = p.file("ita_ser_a").unwrap();
        assert_eq!((ita.at("rules.bench").int(), ita.at("rules.legs").int()), (Some(8), Some(2)));
        // it is written back to the file it came from
        p.edit("ita_ser_a", &[set("rules.bench", 9i64)]);
        assert_eq!(p.save(Lang::En).unwrap(), ["ita_a.json"]);
        // an error the folder already had does not hold another file, and one more on the same place does
        let text = f.read("ita_a.json").replace("\"bench\": 9", "\"bench\": 9, \"legs\": 40");
        std::fs::write(f.0.join("central/ita_a.json"), text).unwrap();
        let mut p = Project::open(&f.0);
        assert!(p.findings(Lang::En).iter().any(|f| f.level == Level::Error && f.path == "rules.legs"));
        p.edit("eng_prm", &[set("rules.bench", 8i64)]);
        p.save(Lang::En).unwrap();
        p.edit("ita_ser_a", &[set("rules.legs", 41i64)]);
        p.save(Lang::En).unwrap_err();
    }

    /// A page that is only open asks for no edit in every frame.
    #[test]
    fn a_page_only_opened() {
        let f = Folder::new("only_opened");
        std::fs::create_dir_all(f.0.join("central")).unwrap();
        let league = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../central/biblioteca/bra_nat_third.json"));
        let league = league.unwrap_or_else(|_| library("bra_nat_third"));
        let mut league = Json::parse(&league).unwrap();
        league.remove("table.section");
        league.set("rules.subs", 5i64);
        put(&f, "pack.json", object([("format", "cm0102-central".into()), ("version", 2i64.into()), ("kind", "pack".into()), ("id", "pack".into()), ("files", vec![league].into())]).text());
        let mut p = Project::open(&f.0);
        p.edit("bra_nat_third", &[]);
        assert!(p.unsaved().is_empty() && !p.can_undo(), "{:?}", p.unsaved());
    }

    /// The player's list in a file of its own, and a pack that turns one off.
    #[test]
    fn on_and_off() {
        let f = Folder::new("off");
        std::fs::create_dir_all(f.0.join("central")).unwrap();
        std::fs::write(f.0.join("central/modern.json"), r#"{"format": "cm0102-central", "version": 2, "kind": "pack", "id": "modern", "label": "Modern Brazil", "inactive": ["bra_reg_rio"], "files": []}"#).unwrap();
        let mut p = Project::open(&f.0);
        assert!(p.may_turn_off("bra_reg_rio") && !p.may_turn_off("eng_prm"));
        assert!(p.is_off("bra_reg_rio") && !p.is_off("bra_reg_sp"));
        p.turn("bra_reg_sp", false);
        assert_eq!(p.save(Lang::En).unwrap(), ["inactive.json"]);
        let mut p = Project::open(&f.0);
        assert!(p.is_off("bra_reg_sp") && p.is_off("bra_reg_rio") && p.is_saved());
        p.turn("bra_reg_rio", true);
        p.turn("bra_reg_sp", true);
        p.undo();
        p.redo();
        assert_eq!(p.save(Lang::En).unwrap(), ["inactive.json", "modern.json"]);
        assert!(!f.0.join("central/inactive.json").exists());
        let mut p = Project::open(&f.0);
        assert!(p.off().is_empty());
        // the check knows what is off
        p.edit("eng_prm", &[set("table.clubs", 22i64)]);
        let shield = |p: &Project| p.findings(Lang::En).iter().any(|f| f.message.contains("English Charity Shield"));
        assert!(shield(&p));
        p.turn("eng_charity", false);
        assert!(!shield(&p));
        // one that is not marked does not go off, and only a new one is marked by hand
        p.turn("eng_prm", false);
        p.edit("eng_prm", &[set("optional", true)]);
        assert!(!p.may_turn_off("eng_prm") && !p.is_off("eng_prm"));
        p.change(vec![("eng_new".to_string(), p.file("eng_prm").cloned())], None, "");
        p.turn("eng_new", false);
        assert!(p.may_turn_off("eng_new") && p.is_off("eng_new"));
        // the Champions Cup of Brazil has the state champions
        assert!(!p.is_off("bra_champ_cup") && p.without("bra_champ_cup").is_none());
        p.turn("bra_reg_rio", false);
        assert_eq!((p.is_off("bra_champ_cup"), p.without("bra_champ_cup"), p.off().contains("bra_champ_cup")), (true, Some("bra_reg_rio"), false));
        // and does without them in a file that says so and is what the hub plays
        p.edit("bra_champ_cup", &[set("engine", "data"), set("needs", Vec::<Json>::new())]);
        assert!(!p.is_off("bra_champ_cup") && p.without("bra_champ_cup").is_none());
    }

    /// A file of a pack is in force until one of the same name is in the folder; the original over a pack is written.
    #[test]
    fn packs_in_force() {
        let f = Folder::new("packs");
        std::fs::create_dir_all(f.0.join("central")).unwrap();
        let mut file = Json::parse(&library("eng_prm")).unwrap();
        file.set("rules.bench", 9i64);
        let mut new = file.clone();
        new.set("id", "eng_new");
        new.set("identity.roles", Vec::new());
        std::fs::write(f.0.join("central/pack.json"), object([("format", "cm0102-central".into()), ("kind", "pack".into()), ("files", vec![file, new].into())]).text()).unwrap();
        std::fs::write(f.0.join("central/options.json"), r#"{"format": "cm0102-central", "kind": "pack", "presets": [{"name": "nine", "targets": ["spa_*", "!spa_c*"], "patch": {"rules": {"bench": 9}}}]}"#).unwrap();
        let mut p = Project::open(&f.0);
        // a pack with options alone: with those of the nation they are for, which is not a file the player changed
        let e = p.entry("nation:spa").unwrap();
        assert_eq!((e.pack, e.changed(), e.now.as_ref().unwrap().get("presets").arr().last().unwrap().get("name").str()), (Some(0), false, Some("nine")));
        assert_eq!((p.entry("eng_prm").unwrap().pack, p.entry("eng_prm").unwrap().status(), p.entry("eng_new").unwrap().status()), (Some(1), Status::Packed, Status::Packed));
        assert!(!p.can_delete("eng_new") && p.out_of_force(1).is_empty() && p.restore("eng_prm").is_none() && p.is_saved());
        // the original's rules in its place are a change like any other
        p.change(vec![("eng_prm".to_string(), original("eng_prm").cloned())], None, "");
        assert_eq!((p.save(Lang::En).unwrap(), p.out_of_force(1)), (vec!["eng_prm.json".to_string()], vec!["eng_prm"]));
        let p = Project::open(&f.0);
        assert_eq!((p.entry("eng_prm").unwrap().status(), p.out_of_force(1)), (Status::Edited, vec!["eng_prm"]));
    }

    /// A file as the folder has it, with only what it changes.
    fn part(id: &str, more: &str) -> String {
        format!(r#"{{"format": "cm0102-central", "version": 2, "kind": "competition", "id": "{id}", {more}}}"#)
    }

    fn put(f: &Folder, name: &str, text: impl AsRef<str>) {
        write_file(&f.0.join("central").join(name), text.as_ref()).unwrap();
    }

    fn bench(p: &Project, key: &str) -> Option<i64> {
        p.file(key).unwrap().at("rules.bench").int()
    }

    /// A competition with the bench of its nation goes with it; one with a number of its own, even the original's, stays, and may be sent back.
    #[test]
    fn the_bench_of_a_nation() {
        let f = Folder::new("bench");
        let mut p = Project::open(&f.0);
        let own = |p: &Project| p.own_benches("nation:eng").into_iter().map(|x| x.0).collect::<Vec<_>>();
        assert_eq!(own(&p), ["eng_charity", "eng_fa_trophy"]);
        p.edit("eng_prm", &[set("rules.bench", 5i64)]);
        assert_eq!(own(&p), ["eng_charity", "eng_fa_trophy", "eng_prm"]);
        p.edit("nation:eng", &[set("squad.subs_named", 7i64)]);
        assert_eq!(p.save(Lang::En).unwrap(), ["eng_prm.json", "nation_eng.json"]);
        assert_eq!(Json::parse(&f.read("eng_prm.json")).unwrap().at("rules.bench").int(), Some(5));
        let mut p = Project::open(&f.0);
        assert_eq!((bench(&p, "eng_prm"), p.file("eng_first").unwrap().at("rules.bench").str()), (Some(5), Some(NATION)));
        p.change(p.with_the_nation(&["eng_prm".to_string()]), None, "");
        assert_eq!((own(&p).len(), p.entry("eng_prm").unwrap().status()), (2, Status::Original));
    }

    /// No file is written over but the one the competition came from, whatever its name.
    #[test]
    fn a_save_writes_over_nothing_else() {
        let f = Folder::new("over");
        let pack = |files: &str| format!(r#"{{"format": "cm0102-central", "kind": "pack", "id": "eng_prm", "files": [{files}]}}"#);
        put(&f, "eng_prm.json", pack(&[part("eng_prm", r#""rules": {"bench": 7}"#), part("eng_first", r#""rules": {"bench": 8}"#)].join(", ")));
        put(&f, "eng_second.json", "{ broken");
        put(&f, "eng_third.json", part("eng_conf", r#""rules": {"bench": 6}"#));
        let before = ["eng_prm.json", "eng_second.json", "eng_third.json"].map(|n| f.read(n));
        let mut p = Project::open(&f.0);
        assert_eq!(p.path_of("eng_prm"), "eng_prm (2).json");
        for key in ["eng_prm", "eng_second", "eng_third"] {
            p.edit(key, &[set("rules.subs", 5i64)]);
        }
        assert_eq!(p.save(Lang::En).unwrap(), ["eng_prm (2).json", "eng_second (2).json", "eng_third (2).json"]);
        assert_eq!(before, ["eng_prm.json", "eng_second.json", "eng_third.json"].map(|n| f.read(n)));
        let p = Project::open(&f.0);
        assert_eq!((bench(&p, "eng_prm"), bench(&p, "eng_first"), p.file("eng_second").unwrap().at("rules.subs").int()), (Some(7), Some(8), Some(5)));
    }

    /// What the game does not read is not shown as in force, and an id that is no file name takes nothing out of the folder.
    #[test]
    fn what_the_game_does_not_read() {
        let f = Folder::new("refused");
        put(&f, "eng_prm.json", r#"{"kind": "competition", "id": "eng_prm", "rules": {"bench": 8}}"#);
        put(&f, "out.json", format!(r#"{{"format": "cm0102-central", "kind": "pack", "files": [{}, {}]}}"#, part("../../outside", r#""rules": {"bench": 8}"#), part("eng_first", r#""rules": {"bench": 8}"#)));
        put(&f, "pack.json", r#"{"kind": "pack", "inactive": ["bra_reg_rio"], "files": []}"#);
        let mut p = Project::open(&f.0);
        assert_eq!(p.unread.iter().map(|u| u.0.as_str()).collect::<Vec<_>>(), ["eng_prm.json", "out.json, ../../outside", "pack.json"]);
        assert!(p.unread[0].1[1].contains("central de competições") && p.unread[1].1[0].contains("not an id"));
        assert_eq!((bench(&p, "eng_prm"), bench(&p, "eng_first"), p.off().len(), p.file("../../outside")), (None, Some(8), 0, None));
        // nor the second of one id in a pack
        put(&f, "out.json", format!(r#"{{"format": "cm0102-central", "kind": "pack", "files": [{}, {}]}}"#, part("eng_first", r#""rules": {"bench": 8}"#), part("eng_first", r#""rules": {"bench": 6}"#)));
        p = Project::open(&f.0);
        assert!(p.unread[1].0 == "out.json, eng_first (2)" && p.unread.len() == 3 && bench(&p, "eng_first") == Some(8), "{:?}", p.unread);
        // the file that is not read stays, and the new one has the place
        p.edit("eng_prm", &[set("rules.bench", 7i64)]);
        assert_eq!(p.save(Lang::En).unwrap(), ["eng_prm (2).json"]);
        assert!(f.read("eng_prm.json").contains("8"));
    }

    /// Of two files of one id the second is told of, and none is left when the original comes back.
    #[test]
    fn two_files_of_one_id() {
        let f = Folder::new("two");
        put(&f, "eng_prm - Copia.json", part("eng_prm", r#""rules": {"bench": 8}"#));
        put(&f, "eng_prm.json", part("eng_prm", r#""rules": {"bench": 9}"#));
        let mut p = Project::open(&f.0);
        assert!(bench(&p, "eng_prm") == Some(8) && p.unread.len() == 1 && p.unread[0].0 == "eng_prm.json" && p.path_of("eng_prm") == "eng_prm - Copia.json");
        p.restore("eng_prm");
        assert_eq!(p.save(Lang::En).unwrap(), ["eng_prm - Copia.json", "eng_prm.json"]);
        assert!(p.unread.is_empty() && p.path_of("eng_prm") == "eng_prm.json");
        assert_eq!(Project::open(&f.0).entry("eng_prm").unwrap().status(), Status::Original);
    }

    /// The list of what is off keeps the files somebody put in it.
    #[test]
    fn files_in_the_list_of_what_is_off() {
        let f = Folder::new("list");
        put(&f, "inactive.json", format!(r#"{{"format": "cm0102-central", "kind": "pack", "id": "inactive", "inactive": ["bra_reg_rio"], "files": [{}]}}"#, part("eng_prm", r#""rules": {"bench": 9}"#)));
        let mut p = Project::open(&f.0);
        assert!(bench(&p, "eng_prm") == Some(9) && !p.packs[0].is_list());
        p.turn("bra_reg_sp", false);
        p.turn("bra_reg_rio", true);
        assert_eq!(p.save(Lang::En).unwrap(), ["inactive.json"]);
        p.turn("bra_reg_sp", true);
        assert_eq!(p.save(Lang::En).unwrap(), ["inactive.json"]);
        let p = Project::open(&f.0);
        assert!(bench(&p, "eng_prm") == Some(9) && p.off().is_empty());
    }

    /// What another window saved in the meantime is read, with the changes of this one over it, before anything is written.
    #[test]
    fn two_windows() {
        let f = Folder::new("windows");
        put(&f, "ita_ser_a.json", part("ita_ser_a", r#""rules": {"bench": 8}"#));
        let (mut a, mut b) = (Project::open(&f.0), Project::open(&f.0));
        a.edit("eng_prm", &[set("rules.bench", 9i64)]);
        a.restore("ita_ser_a");
        a.turn("bra_reg_rio", false);
        a.save(Lang::En).unwrap();
        b.edit("eng_prm", &[set("rules.subs", 4i64)]);
        b.edit("ita_ser_a", &[set("rules.subs", 5i64)]);
        b.turn("bra_reg_sp", false);
        let said = b.save(Lang::Pt).unwrap_err();
        assert!(said.contains("fora desta janela") && said.ends_with("(mudado lá e aqui: English Premier Division, Italian Serie A)") && !b.is_saved(), "{said}");
        let both = |p: &Project| ["rules.bench", "rules.subs"].map(|k| p.file("eng_prm").unwrap().at(k).int());
        assert_eq!((both(&b), b.is_off("bra_reg_rio"), b.is_off("bra_reg_sp")), ([Some(9), Some(4)], true, true));
        b.save(Lang::En).unwrap();
        let p = Project::open(&f.0);
        assert_eq!((both(&p), p.off().len(), p.file("ita_ser_a").unwrap().at("rules.subs").int()), ([Some(9), Some(4)], 2, Some(5)));
    }

    /// What is changed before a folder is open goes over what the folder has of the same file, and not in its place.
    #[test]
    fn changes_from_before_the_folder() {
        let f = Folder::new("before");
        put(&f, "eng_prm.json", part("eng_prm", r#""rules": {"bench": 9, "subs": 5}"#));
        let mut old = Project::new();
        old.edit("eng_prm", &[set("rules.points_win", 2i64)]);
        old.edit("eng_first", &[set("rules.points_win", 2i64)]);
        let mut p = Project::open(&f.0);
        assert_eq!(p.take(&old), ["eng_prm"], "only the one both have is told");
        assert_eq!(["bench", "subs", "points_win"].map(|k| p.file("eng_prm").unwrap().at("rules").get(k).int()), [Some(9), Some(5), Some(2)]);
        assert_eq!(p.unsaved(), ["eng_first", "eng_prm"]);
    }

    /// What the window says of a file is what the game does with it: a club the database lacks leaves nothing out, a
    /// competition it lacks leaves the file out, without holding the save.
    #[test]
    fn what_the_game_leaves_out() {
        let f = Folder::new("left_out");
        let mut p = crate::model::wizard::tests::with_database(&f);
        p.edit("eng_first", &[set("rules.bench", 7i64)]); // not in this database
        p.edit("eng_prm", &[set("entrants", vec![object([("clubs", ["Nobody", "Alpha", "No One"].map(|n| object([("name", n.into())])).to_vec().into())])])]);
        let of = |p: &Project, key: &str| p.findings(Lang::En).into_iter().filter(|f| f.file == key && f.level == Level::Error).collect::<Vec<_>>();
        let out = of(&p, "eng_first");
        assert!(out.iter().any(|f| f.path == "identity.db") && out.iter().all(|f| !p.blocks(f)), "{out:?}");
        assert_eq!(of(&p, "eng_prm"), []);
        p.save(Lang::En).unwrap();
        // the first one goes and the other changes its place in the list
        p.edit("eng_prm", &[Edit { path: "entrants.0.clubs.0".into(), value: None }]);
        p.save(Lang::En).unwrap();
        // an error the folder already had is the same one when the list moves
        put(&f, "por_cup.json", part("por_cup", r#""entrants": [{"from": "eng_prm", "positions": "1..4"}, {"from": "nowhere", "winner": true}]"#));
        let mut p = Project::open(&f.0);
        assert!(!of(&p, "por_cup").is_empty());
        p.edit("por_cup", &[Edit { path: "entrants.0".into(), value: None }]);
        assert!(of(&p, "por_cup").iter().any(|f| f.path == "entrants.0.from"));
        p.save(Lang::En).unwrap();
    }

    /// A new competition the game leaves out takes along the one that counts on it.
    #[test]
    fn one_out_takes_another() {
        let f = Folder::new("another_out");
        let mut new = Json::parse(&library("kor_fa_cup")).unwrap();
        new.set("id", "kor_other_cup");
        new.set("table", "none");
        put(&f, "kor_other_cup.json", new.text());
        put(&f, "kor_fa_cup.json", part("kor_fa_cup", r#""entrants": [{"from": "kor_other_cup", "winner": true}]"#));
        let mut p = Project::open(&f.0);
        let out: BTreeSet<String> = p.findings(Lang::En).into_iter().filter(|f| f.level == Level::Error).map(|f| f.file).collect();
        assert!(["kor_fa_cup", "kor_other_cup"].iter().all(|k| out.contains(*k)), "{out:?}");
        p.edit("eng_prm", &[set("rules.bench", 7i64)]);
        p.save(Lang::En).unwrap(); // they were so in the folder
        // the 25th place of a league: right here, and not with the original in the place of the league, which is out
        let mut p = crate::model::wizard::tests::with_database(&f);
        p.edit("eng_first", &[set("table.clubs", 26i64)]); // not in this database
        let table = dates::table_dates(p.file("eng_first").unwrap(), p.file("nation:eng").unwrap(), 2001, Lang::En).unwrap().0;
        p.edit("eng_first", &table);
        p.edit("eng_prm", &[set("entrants", vec![object([("from", "eng_first".into()), ("positions", "7..26".into())])])]);
        let found = p.findings(Lang::En);
        assert!(found.iter().any(|f| f.file == "eng_prm" && f.level == Level::Error && f.message.starts_with("With the original") && !p.blocks(f)), "{found:?}");
        p.save(Lang::En).unwrap();
    }

    /// What is wrong in a pack is told, with the name of its file, and holds nothing.
    #[test]
    fn what_is_wrong_in_a_pack() {
        let f = Folder::new("wrong_pack");
        put(&f, "modern.json", r#"{"format": "cm0102-central", "kind": "pack", "id": "modern", "inactive": ["nowhere"], "files": [],
            "presets": [{"name": "x", "targets": ["nowhere"], "patch": {"rules": {"bench": 99}}}]}"#);
        let p = Project::open(&f.0);
        let found = p.findings(Lang::En);
        assert!(["inactive.0", "presets.0.targets.0", "presets.0.patch.rules.bench"].iter().all(|at| found.iter().any(|f| f.path == *at)), "{found:?}");
        assert!(found.iter().all(|f| f.file == "modern.json" && f.level == Level::Warning));
    }

    /// The option of a pack stays in the pack: what is wrong in it takes no file of the player's out of the game.
    #[test]
    fn the_option_of_a_pack_stays_there() {
        let f = Folder::new("lent");
        let own = r#"{"name": "mine", "label": "Mine", "patch": {"rules": {"bench": 6}}}"#;
        put(&f, "eng_prm.json", part("eng_prm", &format!(r#""rules": {{"bench": 7}}, "presets": [{own}]"#)));
        put(&f, "modern.json", r#"{"format": "cm0102-central", "version": 2, "kind": "pack", "id": "modern", "files": [], "presets": [
            {"name": "x", "label": "X", "targets": ["eng_prm"], "patch": {"rules": {"bench": 99}}}, {"label": "no name", "targets": ["eng_first"], "patch": {"rules": {"bench": 8}}}]}"#);
        let mut p = Project::open(&f.0);
        let names = |p: &Project| p.file("eng_prm").unwrap().get("presets").arr().iter().filter_map(|o| o.get("name").str().map(str::to_string)).collect::<Vec<_>>();
        let found = |p: &Project| p.findings(Lang::En).into_iter().filter(|f| f.file == "eng_prm").map(|f| (f.path, f.level)).collect::<Vec<_>>();
        assert!(names(&p).contains(&"x".to_string()) && found(&p) == [("presets.1.patch.rules.bench".to_string(), Level::Warning)], "{:?}", found(&p));
        p.edit("eng_prm", &[set("rules.subs", 4i64)]);
        p.edit("eng_first", &[set("rules.subs", 4i64)]);
        p.save(Lang::En).unwrap();
        let of = |name: &str| Json::parse(&f.read(name)).unwrap().get("presets").arr().iter().filter_map(|o| o.get("label").str().map(str::to_string)).collect::<Vec<_>>();
        assert_eq!((of("eng_prm.json"), of("eng_first.json").len()), (vec!["Mine".to_string()], 0));
        assert_eq!(names(&Project::open(&f.0)), names(&p));
    }

    /// Three clubs picked one after the other are three steps, and what is typed is one.
    #[test]
    fn each_club_picked_is_a_step() {
        let mut p = Project::new();
        let clubs = |n: usize| ["A", "B", "C"][..n].iter().map(|c| object([("name", (*c).into())])).collect::<Vec<_>>();
        for n in 1..=3 {
            p.edit("eng_charity", &[set("entrants.0.clubs", clubs(n))]);
        }
        p.undo();
        assert_eq!(p.file("eng_charity").unwrap().at("entrants.0.clubs").arr().len(), 2);
        for label in ["S", "Sh", "Shield"] {
            p.edit("eng_charity", &[set("label", label)]);
        }
        p.undo();
        assert!(!p.file("eng_charity").unwrap().has("label"));
    }

    /// Each system of cards the original has is one of the list, with numbers that fit their line.
    #[test]
    fn systems_of_cards() {
        let p = Project::new();
        let line = |k: &str| schema::nation::DISCIPLINE.iter().find(|f| f.key == k).unwrap();
        let systems = p.card_systems();
        assert!(systems.len() >= 3);
        for (mode, numbers) in systems {
            assert_eq!(schema::misfits("nation", line("mode"), &mode.into(), Lang::En), []);
            assert_eq!(schema::misfits("nation", line("params"), numbers, Lang::En), [], "{mode}");
        }
    }

    /// The file of the world: read, edited and saved like the others.
    #[test]
    fn the_world() {
        let f = Folder::new("world");
        std::fs::create_dir_all(f.0.join("central")).unwrap();
        std::fs::write(f.0.join("central/world.json"), include_str!("../../../central/biblioteca/world.json")).unwrap();
        let mut p = Project::open(&f.0);
        assert!(p.unread.is_empty() && !is_comp(WORLD));
        assert_eq!(p.name(WORLD), "General rules");
        assert!(!p.findings(Lang::En).iter().any(|f| f.file == WORLD), "{:?}", p.findings(Lang::En));
        p.edit(WORLD, &[set("discipline.1.scale", 7i64)]);
        assert_eq!(p.save(Lang::En).unwrap(), ["world.json"]);
        assert_eq!(Project::open(&f.0).file(WORLD).unwrap().at("discipline.1.scale").int(), Some(7));
        p.edit(WORLD, &[set("discipline.1.scale", 21i64)]);
        p.save(Lang::En).unwrap_err();
    }

    /// What is written, read again over the original, is what the editor had, whatever the original changes by year.
    #[test]
    fn only_what_differs_is_written() {
        let f = Folder::new("written");
        let mut p = Project::open(&f.0);
        let text = |p: &Project, key: &str| written(original(key), p.file(key).unwrap());
        p.edit("eng_prm", &[set("rules.bench", 7i64), set("table.prize_fund", 9i64)]);
        assert_eq!(text(&p, "eng_prm").members().iter().map(|m| m.0.as_str()).collect::<Vec<_>>(), ["format", "version", "kind", "id", "rules", "table"]);
        // the Scottish league has other numbers from 1999 and from 2000 on: they stay
        p.edit("sco_prm", &[set("rules.legs", 1i64), set("rules.bench", 7i64)]);
        assert_eq!(text(&p, "sco_prm").get("variants"), p.file("sco_prm").unwrap().get("variants"));
        p.edit("sco_first", &[Edit { path: "variants".into(), value: None }]);
        p.edit("ger_cup", &[set("variants.0.stages", Vec::new())]);
        // the only change by year of the original, in other years
        p.edit("eng_second", &[set("variants.0.from", 2004i64), set("variants.0.until", 2005i64)]);
        assert_eq!(p.file("eng_second").unwrap().get("variants").arr().len(), 1);
        let before: Vec<Json> = ["eng_prm", "sco_prm", "sco_first", "ger_cup", "eng_second"].iter().map(|k| p.file(k).unwrap().clone()).collect();
        p.save(Lang::En).unwrap();
        let p = Project::open(&f.0);
        for f in &before {
            assert!(differences(f, p.file(f.get("id").str().unwrap()).unwrap()).is_empty(), "{}", f.get("id").text());
        }
        assert!(p.is_saved());
    }
}
