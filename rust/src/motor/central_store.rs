//! The hub's files in force (docs/COMPETITION_FILES.md, stage 4): for each competition and nation, the
//! player's file over the original library's when there is one, otherwise the original's.
//!
//! A new career takes the player's files from the folder `central\` next to the exe (`<id>.json`, `nation_<id>.json`, or
//! packs with several files) as they are when it starts; from then on they go with the career inside the save
//! (`our_central.tmp`), so editing the folder never changes a career in progress. A saved game without them (from the
//! original game, NickPatcher, CLZ or an older build of ours) takes the folder's, as the options do, but turns nothing off.
use super::*;
use cm0102_central::country;
use cm0102_central::discipline::{number_bodies, OWN};
use cm0102_central::fit::copied;
pub(crate) use cm0102_central::discipline::WORLD;
use cm0102_central::json::{object, Json};
use cm0102_central::lang::pick;
use cm0102_central::library::LIBRARY;
use cm0102_central::pack::original as library_file;
use cm0102_central::pack::{goes_with_the_leagues, in_one_draw, of_another_size, over_made, FAMILIES};
use cm0102_central::rules::of_nations;
use cm0102_central::season::overlay;
use cm0102_central::sides::complete;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

/// The version of the format this build reads (docs/COMPETITION_FILES.md).
const VERSION: i64 = 2;
/// In the state of a career: whether the competitions turned off are the last to get a ruling body.
const LAST_THE_ONES_OFF: &str = "off_last";

/// A file of the player's.
struct Edited {
    /// `eng_prm`, `nation:eng`, `world`.
    key: &'static str,
    /// Where it came from, for the log.
    from: String,
    /// As it came (it may hold only what it changes): what goes into the save.
    raw: Json,
    /// Over the original's; a new competition's or nation's as it is.
    file: Arc<Json>,
    /// What the player wrote, where `numbered` put this in force or marked it because of other files (null: he wrote nothing).
    before: Option<Json>,
}

struct Store {
    edited: Vec<Edited>,
    /// The original library's files read so far.
    built_in: Vec<(&'static str, Arc<Json>)>,
    /// The competitions the player turned off (a pack's `inactive`).
    inactive: Vec<String>,
    /// What the database asks for (`fit`), as it came: under the player's files, and in the place of one that goes out.
    fitted: Vec<Json>,
    /// The options of the game the packs are made for (`options` of a pack).
    options: Json,
    /// What the hub keeps of the career besides the game's own records (`state`).
    state: Json,
}

/// Where a file the database asks for comes from, for the log.
const THIS_DATABASE: &str = "this database";
/// In the state of a career: its database asked for files (`fit`).
const FITTED: &str = "fitted";

static STORE: Mutex<Option<Store>> = Mutex::new(None);
static GENERATION: AtomicU32 = AtomicU32::new(1);

/// The lines already logged in this career (once per id and reason).
static ANNOUNCED: Mutex<Vec<String>> = Mutex::new(Vec::new());

pub(crate) fn announce(msg: String) {
    let mut a = ANNOUNCED.lock().unwrap_or_else(|e| e.into_inner());
    if !a.contains(&msg) {
        linha(&msg);
        a.push(msg);
    }
}

/// Changes whenever the files in force do: what a module works out from them is worked out again.
pub(crate) fn generation() -> u32 {
    GENERATION.load(Relaxed)
}

/// Puts other files in force (`None`: the folder's, read when first asked for).
fn replace(store: Option<Store>) {
    ask_options(store.as_ref().map_or(&Json::Null, |s| &s.options));
    *STORE.lock().unwrap_or_else(|e| e.into_inner()) = store;
    ANNOUNCED.lock().unwrap_or_else(|e| e.into_inner()).clear();
    central_guard::taken(); // the repairs of the career that ends are not told in the next one
    central_data::refused(); // nor what it left out in its seasons
    GENERATION.fetch_add(1, Relaxed);
}

/// The store, with the folder's files when nothing was put in force yet.
fn store() -> MutexGuard<'static, Option<Store>> {
    let mut s = STORE.lock().unwrap_or_else(|e| e.into_inner());
    if s.is_none() {
        let folders = from_folder();
        ask_options(&folders.options);
        *s = Some(folders);
    }
    s
}

/// `central\` next to the exe.
fn folder() -> Option<std::path::PathBuf> {
    std::env::current_exe().ok().map(|p| p.with_file_name("central"))
}

/// The key of a file: its id, `nation:<id>` for a nation, `world`. Kept for the whole process (the ids are few).
fn key_of(doc: &Json) -> Option<&'static str> {
    static KEYS: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
    let id = doc.get("id").str().filter(|i| !i.is_empty())?;
    let key = match doc.get("kind").str()? {
        "competition" if id != WORLD => id.to_string(),
        "nation" => format!("nation:{}", id),
        "world" => WORLD.to_string(),
        _ => return None,
    };
    if let Some((k, _)) = LIBRARY.iter().find(|(k, _)| *k == key) {
        return Some(*k);
    }
    let mut keys = KEYS.lock().unwrap_or_else(|e| e.into_inner());
    Some(keys.iter().copied().find(|k| *k == key).unwrap_or_else(|| {
        keys.push(Box::leak(key.into_boxed_str()));
        keys[keys.len() - 1]
    }))
}

impl Store {
    fn new() -> Store {
        Store { edited: Vec::new(), built_in: Vec::new(), inactive: Vec::new(), fitted: Vec::new(), options: object([]), state: object([]) }
    }

    /// The original library's file.
    fn original(&mut self, id: &str) -> Option<Arc<Json>> {
        if let Some((_, f)) = self.built_in.iter().find(|(k, _)| *k == id) {
            return Some(f.clone());
        }
        let (key, text) = LIBRARY.iter().find(|(k, _)| *k == id)?;
        let mut file = Json::parse(text).ok()?;
        complete(&mut file); // the cups with groups that do not say who goes on from them
        self.built_in.push((*key, Arc::new(file)));
        self.built_in.last().map(|(_, f)| f.clone())
    }

    /// What a new nation starts from: the rules of the one of the original's that it is `like`, without what is that
    /// one's alone.
    fn like(&mut self, doc: &Json) -> Option<Arc<Json>> {
        let mut rules = (*self.original(&format!("nation:{}", doc.get("like").str()?))?).clone();
        for own in ["identity", "roles", "competitions", "competition_count", "key_row", "exe", "presets", "variants", "status", "source",
            "squad.subs_source", "squad.not_foreign", "squad.clubs_sign_only", "calendar_roles.partner_calendar", "calendar_roles.all_stars_break"] {
            rules.remove(own);
        }
        if !rules.get("discipline").arr().is_empty() {
            for body in rules.at_mut("discipline").and_then(Json::arr_mut).into_iter().flatten() {
                // the card rules of a body of its own; the points a red card of the Scottish cup gives are no other's
                ["rule_set", "rules", "name", "exe", "params.red.league_points"].iter().for_each(|own| _ = body.remove(own));
            }
        }
        Some(Arc::new(rules))
    }

    /// The files in force are all in: the ruling bodies of the hub's own get their numbers (the save keeps the player's
    /// words), and what is turned off is a competition of the library or a new one whose file lets it.
    fn numbered(mut self) -> Store {
        let edited = &self.edited;
        self.inactive.retain(|id| {
            let known = LIBRARY.iter().any(|(k, _)| k == id) || edited.iter().any(|e| e.key == id && e.file.get("optional").bool() == Some(true));
            if !known {
                announce(format!("central: {}: no competition of this id that may be turned off", id));
            }
            known
        });
        // one of a family of the original's takes the others with it
        let by_data = |s: &Store, id: &str| s.edited.iter().any(|e| e.key == id && e.file.get("engine").str() == Some("data"));
        for family in FAMILIES.iter().filter(|f| f.iter().any(|id| by_data(&self, id))).collect::<Vec<_>>() {
            for id in family.iter().filter(|id| !by_data(&self, id)).collect::<Vec<_>>() {
                let was = self.edited.iter().position(|e| e.key == *id).map(|k| self.edited.remove(k));
                let (from, was) = was.map_or(("the finals or a qualifying competition of its own".to_string(), Json::Null), |e| (e.from, e.raw));
                let mut one = if was.is_null() { Json::Obj(Vec::new()) } else { was.clone() };
                for (member, v) in [("format", "cm0102-central"), ("kind", "competition"), ("id", *id), ("engine", "data")] {
                    one.set(member, v);
                }
                if !one.has("version") {
                    one.set("version", VERSION);
                }
                self.add(&one, &from).unwrap_or_else(announce);
                self.edited.iter_mut().filter(|e| e.key == *id).for_each(|e| e.before = Some(was.clone()));
            }
        }
        // a league of another size takes the cups of its country with it, and one in sections is a draw of all then
        let nation = |e: &Edited| e.file.at("identity.nation").str().map(str::to_string);
        let by_hub: Vec<String> = self.edited.iter().filter(|e| e.file.at("class.type").str() == Some("league") && (by_data(&self, e.key) || !LIBRARY.iter().any(|(k, _)| *k == e.key))).filter_map(nation).collect();
        let nations: Vec<String> = self.edited.iter().filter(|e| of_another_size(e.key, &e.file)).filter_map(nation).filter(|n| by_hub.contains(n)).collect();
        for (key, _) in LIBRARY.iter().filter(|(k, t)| t.contains("\"sections\"") && !self.edited.iter().any(|e| e.key == *k)).collect::<Vec<_>>() {
            let with_them = |f: &Json| goes_with_the_leagues(key, f) && f.at("identity.nation").str().is_some_and(|n| nations.iter().any(|x| x == n));
            let Some(mut one) = library_file(key).filter(|f| with_them(f)).and_then(in_one_draw) else { continue };
            for (member, v) in [("format", "cm0102-central"), ("kind", "competition"), ("id", *key), ("engine", "data")] {
                one.set(member, v);
            }
            self.add(&one, "the size of its country's leagues").unwrap_or_else(announce);
            self.edited.iter_mut().filter(|e| e.key == *key).for_each(|e| e.before = Some(Json::Null));
        }
        self.of_the_nations();
        let mut files: Vec<(&str, Json)> = self.edited.iter().map(|e| (e.key, (*e.file).clone())).collect();
        // the ruling bodies are few, and the ones turned off do not take them from the others; a career of before keeps the numbers its save has
        let last = self.state.get(LAST_THE_ONES_OFF).bool() == Some(true);
        let place = |k: &usize| last && self.inactive.iter().any(|i| i == self.edited[*k].key);
        let mut order: Vec<usize> = (0..files.len()).collect();
        order.sort_by_key(place);
        let mut sorted: Vec<(&str, Json)> = order.iter().map(|k| core::mem::replace(&mut files[*k], ("", Json::Null))).collect();
        number_bodies(&mut sorted).into_iter().for_each(announce);
        order.into_iter().zip(sorted).for_each(|(k, f)| files[k] = f);
        self.edited.iter_mut().zip(files).for_each(|(e, (_, file))| e.file = Arc::new(file));
        self
    }

    /// The numbers the competitions take from their nations (`country`), into the files in force; the ones the player has no file of go
    /// in with the nation he changed.
    fn of_the_nations(&mut self) {
        let with_no_file: Vec<(&str, String)> = LIBRARY.iter().filter(|(k, _)| !self.edited.iter().any(|e| e.key == *k)).filter_map(|(k, _)| {
            let nation = country::nation_of(library_file(k)?)?;
            let now = &self.edited.iter().find(|e| e.key == nation)?.file;
            let was = library_file(&nation)?;
            country::TAKEN.iter().any(|(own, of)| country::follows(k, &Json::Null, own) && now.at(of).int().is_some_and(|n| was.at(of).int() != Some(n))).then_some((*k, nation))
        }).collect();
        for (key, nation) in with_no_file {
            let bare = object([("format", "cm0102-central".into()), ("version", VERSION.into()), ("kind", "competition".into()), ("id", key.into())]);
            self.add(&bare, &format!("the bench of {}", nation)).unwrap_or_else(announce);
            self.edited.iter_mut().filter(|e| e.key == key).for_each(|e| e.before = Some(Json::Null));
        }
        for k in 0..self.edited.len() {
            let Some(nation) = country::nation_of(&self.edited[k].file) else { continue };
            let now = self.edited.iter().find(|e| e.key == nation).map(|e| e.file.clone()).or_else(|| self.original(&nation));
            for (own, of) in country::TAKEN {
                if !country::follows(self.edited[k].key, &self.edited[k].raw, own) {
                    continue;
                }
                // with none of the nation, the original's; a new one's constructor then keeps its own
                let n = now.as_ref().and_then(|n| n.at(of).int()).or_else(|| self.original(self.edited[k].key)?.at(own).int());
                let file = Arc::make_mut(&mut self.edited[k].file);
                match n {
                    Some(n) => _ = file.set(own, n),
                    None => _ = file.remove(own),
                }
            }
        }
    }

    /// A new competition that says nothing of its cards counts them in it alone; one of national teams, with the original's of them (a national
    /// team serves the bans of body 0 only). It is written into the player's words, which go into the
    /// save: in one of before that nothing still means the body of its country, which is what the save has.
    fn own_cards(&mut self) {
        let new = |e: &&mut Edited| e.raw.get("kind").str() == Some("competition") && !LIBRARY.iter().any(|(k, _)| *k == e.key);
        for e in self.edited.iter_mut().filter(new).filter(|e| e.file.at("constructor.discipline").is_null()) {
            let body: Json = if of_nations(&e.file) { 0i64.into() } else { OWN.into() };
            e.raw.set("constructor.discipline", body.clone());
            Arc::make_mut(&mut e.file).set("constructor.discipline", body);
        }
    }

    /// Adds one document (a competition, a nation or a pack of them) read from `from`; a file already in force stays. What
    /// a pack has wrong is logged and the rest of it goes in.
    fn add(&mut self, doc: &Json, from: &str) -> Result<(), String> {
        if doc.get("format").str() != Some("cm0102-central") {
            return Err("not a hub file (no \"format\": \"cm0102-central\")".to_string());
        }
        if let Some(v) = doc.get("version").int().filter(|v| *v > VERSION) {
            return Err(format!("made for a newer version of the hub ({}, this one reads {})", v, VERSION));
        }
        if doc.get("kind").str() == Some("pack") {
            for f in doc.get("files").arr() {
                self.add(f, from).unwrap_or_else(|e| announce(format!("central: {} of {} left out: {}", f.get("id").str().unwrap_or("a file with no id"), from, e)));
            }
            if doc.has("state") && self.state.members().is_empty() {
                self.state = doc.get("state").clone();
            }
            for (key, v) in doc.get("options").members() {
                match self.options.get(key) {
                    Json::Null => _ = self.options.set(key, v.clone()),
                    first if first != v => announce(format!("central: the option {} of {} left out: the one of another pack holds", key, from)),
                    _ => {}
                }
            }
            for id in doc.get("inactive").arr().iter().filter_map(|v| v.str()) {
                match self.original(id).map(|f| f.get("optional").bool() == Some(true)) {
                    Some(false) => announce(format!("central: {} cannot be turned off", id)),
                    _ if self.inactive.iter().any(|i| i == id) => {}
                    _ => self.inactive.push(id.to_string()), // a new one's file may still come (`numbered`)
                }
            }
            return Ok(());
        }
        let key = key_of(doc).ok_or("no \"kind\" and \"id\" of a competition, nation or world file")?;
        if let Some(first) = self.edited.iter().find(|e| e.key == key) {
            announce(format!("central: {} of {} left out: the one of {} holds", key, from, first.from));
            return Ok(());
        }
        announce(format!("central: {} from {}", key, from));
        let base = self.original(key).or_else(|| self.like(doc).filter(|_| key.starts_with("nation:")));
        let mut file = base.map_or_else(|| doc.clone(), |base| overlay(&base, doc));
        complete(&mut file);
        self.edited.push(Edited { key, from: from.to_string(), raw: doc.clone(), file: Arc::new(file), before: None });
        Ok(())
    }

    /// What the database asks for under a file of the player's.
    fn under(&self, key: &str) -> Option<&Json> {
        let mine = self.edited.iter().any(|e| e.key == key && e.from != THIS_DATABASE);
        self.fitted.iter().find(|f| mine && key_of(f) == Some(key))
    }

    /// As the player wrote them: `numbered` adds and marks again what the files that stay need.
    fn as_written(&mut self) {
        self.edited.retain(|e| !e.before.as_ref().is_some_and(Json::is_null));
        self.edited.iter_mut().for_each(|e| if let Some(was) = e.before.take() { e.raw = was; });
    }

    /// The same without some of the files; in the place of a player's comes what the database asks for, when it asks.
    fn without(mut self, keys: &[String]) -> Store {
        self.as_written();
        let mut s = Store { inactive: self.inactive.clone(), fitted: self.fitted.clone(), options: self.options.clone(), state: self.state.clone(), ..Store::new() };
        for e in &self.edited {
            let out = keys.iter().any(|k| k == e.key);
            let Some(raw) = (if out { self.under(e.key) } else { Some(&e.raw) }) else { continue };
            let from = if out { THIS_DATABASE } else { &e.from };
            s.add(raw, from).unwrap_or_else(|why| announce(format!("central: {}: {}", from, why)));
        }
        s.numbered()
    }

    /// The files the database asks for go in under the player's (`over_made`); the names found are of the database, and go
    /// into his world file.
    fn with_fitted(mut self, pack: &Json) -> Store {
        self.as_written();
        // (a league made for one more parallel division goes with the one it is a copy of: a pack that has that one says who plays the level)
        let of_the_packs = |made: &&Json| {
            let of = made.get("id").str().and_then(copied).filter(|of| self.edited.iter().any(|e| e.key == *of));
            of.inspect(|of| announce(format!("central: {} of this database left out: {} is of a player's file", made.get("id").text().trim(), of))).is_none()
        };
        self.fitted = pack.get("files").arr().iter().filter(of_the_packs).cloned().collect();
        self.state.set(FITTED, true); // a saved game does not know where its files came from
        let mut alone = pack.clone();
        alone.set("files", self.fitted.iter().filter(|made| {
            let Some(mine) = self.edited.iter_mut().find(|e| key_of(made) == Some(e.key)) else { return true };
            if mine.key == WORLD {
                mine.raw.set("names", made.get("names").clone());
                return false;
            }
            let both = over_made(made, &mine.raw);
            if let Some(both) = &both {
                announce(format!("central: {} of {} goes over the one of this database", mine.key, mine.from));
                mine.raw = both.clone();
            }
            both.is_none()
        }).cloned().collect::<Vec<_>>());
        self.add(&alone, THIS_DATABASE).unwrap_or_else(|e| announce(format!("central: {}", e)));
        self.without(&[]) // each file over the original's again
    }

    /// Whether the hub plays some competition: with nothing but the rules of nations, or what is turned off, they are all the original's.
    fn plays_some(&self) -> bool {
        self.edited.iter().any(|e| !e.key.starts_with("nation:") && gives_a_structure(e) && !self.inactive.iter().any(|id| id == e.key))
    }

    /// With a competition the hub plays, the ready-made options the original library marks (`with_the_hub`) hold without being asked for:
    /// each under the player's file, which may say otherwise.
    fn with_the_hub(mut self) -> Store {
        if !self.plays_some() {
            return self; // the original's competitions, and its rules
        }
        for (key, file) in LIBRARY.iter().filter(|(_, text)| text.contains("\"with_the_hub\"")).filter_map(|(k, text)| Some((*k, Json::parse(text).ok()?))) {
            for option in file.get("presets").arr().iter().filter(|o| o.get("with_the_hub").bool() == Some(true)) {
                let mut under = option.get("patch").clone();
                if let Some(mine) = self.edited.iter_mut().find(|e| e.key == key) {
                    mine.raw = overlay(&under, &mine.raw);
                } else {
                    ["format", "kind", "id"].iter().for_each(|m| _ = under.set(m, file.get(m).clone()));
                    self.add(&under, "the hub").unwrap_or_else(announce);
                }
                announce(format!("central: {} holds in a career with competitions of the hub, where the player's file of {} does not say otherwise", option.get("name").str().unwrap_or_default(), key));
            }
        }
        self.without(&[]) // each file over the original's again
    }

    /// The player's files as they came and the original's others, by their keys; first, what is turned off.
    fn given(&self) -> Vec<(String, Json)> {
        let mut head = self.pack();
        ["files", "state"].iter().for_each(|m| _ = head.remove(m));
        let mine = self.edited.iter().map(|e| (e.key.to_string(), e.raw.clone()));
        let others = LIBRARY.iter().filter(|(k, _)| !self.edited.iter().any(|e| e.key == *k)).filter_map(|(k, text)| Some((k.to_string(), Json::parse(text).ok()?)));
        core::iter::once(("saved_game".to_string(), head)).chain(mine).chain(others).collect()
    }

    /// The career's files as one pack (what goes into the save).
    fn pack(&self) -> Json {
        object([
            ("format", "cm0102-central".into()),
            ("version", VERSION.into()),
            ("kind", "pack".into()),
            ("id", "saved_game".into()),
            ("inactive", self.inactive.iter().map(|i| i.as_str().into()).collect::<Vec<Json>>().into()),
            ("options", self.options.clone()),
            ("files", self.edited.iter().map(|e| e.raw.clone()).collect::<Vec<Json>>().into()),
            ("state", self.state.clone()),
        ])
    }
}

/// The files of `central\`: the single files first, then the packs (a single file goes over a pack's); a file that does
/// not read is logged and left out, the original in its place.
fn from_folder() -> Store {
    let mut s = Store::new();
    for (doc, name) in documents(&mut |why| announce(why)) {
        s.add(&doc, &name).unwrap_or_else(|e| announce(format!("central: {} left out: {}", name, e)));
    }
    s.own_cards();
    s.state = object([(LAST_THE_ONES_OFF, true.into())]); // (of a pack taken from a save: the memory of another career)
    s.numbered()
}

/// Those files by name.
fn json_files() -> Vec<std::path::PathBuf> {
    let mut files: Vec<std::path::PathBuf> = folder().and_then(|f| std::fs::read_dir(f).ok()).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("json"))).collect();
    files.sort();
    files
}

/// Each with its size and the time it was written: what says that the folder is not the same any more.
pub(crate) fn folder_now() -> Vec<(std::path::PathBuf, u64, Option<std::time::SystemTime>)> {
    json_files().into_iter().map(|p| std::fs::metadata(&p).map_or((p.clone(), 0, None), |m| (p.clone(), m.len(), m.modified().ok()))).collect()
}

/// What those files hold, in the order they count, and where each came from.
fn documents(wrong: &mut dyn FnMut(String)) -> Vec<(Json, String)> {
    let files = json_files();
    let (mut alone, mut packs) = (Vec::new(), Vec::new());
    for path in files {
        let name = format!("central\\{}", path.file_name().unwrap_or_default().to_string_lossy());
        match std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| Json::read(&b)) {
            Ok(doc) if doc.get("kind").str() == Some("pack") => packs.push((doc, name)),
            Ok(doc) => alone.push((doc, name)),
            Err(e) => wrong(format!("central: {} left out: {}", name, e)),
        }
    }
    alone.append(&mut packs);
    alone
}

/// The menus of competitions by the file that has them (`menu` of a nation, `menus` of the world): the folder's as they
/// are now, in a career in progress too, for they change nothing of what is played; then the career's own.
pub(crate) fn menus() -> Vec<(&'static str, Json)> {
    if beside_the_original() {
        return Vec::new();
    }
    let mut all: Vec<(&'static str, Json)> = Vec::new();
    let mut take = |doc: &Json| {
        let tree = [doc.get("menu"), doc.get("menus")].into_iter().find(|t| !t.is_null());
        if let Some((tree, key)) = tree.zip(key_of(doc)).filter(|(_, key)| !all.iter().any(|(k, _)| k == key)) {
            all.push((key, tree.clone()));
        }
    };
    for (doc, _) in documents(&mut |_| ()) {
        if doc.get("kind").str() == Some("pack") { doc.get("files").arr().iter().for_each(&mut take) } else { take(&doc) }
    }
    store().iter().flat_map(|s| &s.edited).for_each(|e| take(&e.raw));
    all
}

/// What the files of the folder say now of how the tables of a competition come on the screen: its `table` and its stages with
/// `lines` and `show` alone, as the menus (`menus`) in a career in progress too, for it changes nothing of what is played.
/// `None` for a competition the folder has no file of: its tables come as the career's file says.
pub(crate) fn on_the_screen(id: &str) -> Option<Arc<Json>> {
    type Tables = std::collections::HashMap<String, Arc<Json>>;
    static HELD: Mutex<Option<(u32, Tables)>> = Mutex::new(None);
    let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
    let now = generation();
    if held.as_ref().is_none_or(|(of, _)| *of != now) {
        let mut all = Tables::new();
        let mut take = |doc: &Json| if doc.get("kind").str() == Some("competition") {
            all.entry(doc.get("id").str().unwrap_or("").to_string()).or_insert_with(|| Arc::new(of_the_screen(doc)));
        };
        for (doc, _) in if beside_the_original() { Vec::new() } else { documents(&mut |_| ()) } {
            if doc.get("kind").str() == Some("pack") { doc.get("files").arr().iter().for_each(&mut take) } else { take(&doc) }
        }
        *held = Some((now, all));
    }
    held.as_ref()?.1.get(id).cloned()
}

/// A file with what says how its tables come on the screen alone, and by which years and stages.
fn of_the_screen(doc: &Json) -> Json {
    const KEPT: [&str; 9] = ["lines", "show", "zones", "screen", "type", "stage", "from", "until", "when"];
    let only = |v: &Json, members: &[&str]| v.members().iter().filter(|(m, _)| members.contains(&m.as_str())).map(|(m, x)| (m.clone(), x.clone())).collect::<Vec<_>>();
    let mut out = only(doc, &KEPT);
    if !doc.get("table").is_null() {
        out.push(("table".to_string(), Json::Obj(only(doc.get("table"), &KEPT))));
    }
    for list in ["stages", "variants"] {
        match doc.get(list) {
            Json::Arr(all) => out.push((list.to_string(), Json::Arr(all.iter().map(of_the_screen).collect()))),
            Json::Obj(all) => out.push((list.to_string(), Json::Obj(all.iter().map(|(k, x)| (k.clone(), of_the_screen(x))).collect()))),
            _ => {}
        }
    }
    Json::Obj(out)
}

/// The hub file of `id` in force (`nation:<id>` for a nation): the player's over the original's.
pub(crate) fn file(id: &str) -> Option<Arc<Json>> {
    let mut s = store();
    let s = s.as_mut()?;
    match s.edited.iter().find(|e| e.key == id) {
        Some(e) => Some(e.file.clone()),
        None => s.original(id),
    }
}

/// The original library's file of `id`; `None` for a new competition or nation.
pub(crate) fn original(id: &str) -> Option<Arc<Json>> {
    store().as_mut()?.original(id)
}

/// What the file of a new nation starts from (`Store::like`).
pub(crate) fn like(doc: &Json) -> Option<Arc<Json>> {
    store().as_mut()?.like(doc)
}

/// The files that are not the original's, by their keys.
pub(crate) fn edited_keys() -> Vec<&'static str> {
    store().as_ref().map_or_else(Vec::new, |s| s.edited.iter().map(|e| e.key).collect())
}

/// Whether the player has a file of `id`.
pub(crate) fn edited(id: &str) -> bool {
    store().as_ref().is_some_and(|s| s.edited.iter().any(|e| e.key == id))
}

/// Whether the game runs side by side with the original (`CM_COMPARAR=1`, and the synthetic entries of `CM_AUTOTESTE=1`):
/// it is the original's then, without the hub.
pub(crate) fn beside_the_original() -> bool {
    static BESIDE: OnceLock<bool> = OnceLock::new();
    *BESIDE.get_or_init(|| ["CM_COMPARAR", "CM_AUTOTESTE"].iter().any(|v| crate::win::ambiente(v)))
}

/// Whether the player, or the database, changes anything: with nothing, the hub does nothing in the engine.
pub(crate) fn any() -> bool {
    !beside_the_original() && store().as_ref().is_some_and(|s| !s.edited.is_empty() || !s.inactive.is_empty())
}

/// The files a new career's database asks for (`central_gate::fit`), under the player's.
pub(crate) fn fit(pack: &Json) {
    let mut held = store();
    if let Some(s) = held.take() {
        *held = Some(s.with_fitted(pack));
    }
    GENERATION.fetch_add(1, Relaxed);
}

/// Whether the career's database asked for files of its own (`fit`): one of another year than the original's.
pub(crate) fn fitted() -> bool {
    !beside_the_original() && with_state(FITTED, |v| v.bool() == Some(true))
}

/// Whether the career is more than the original's competitions on a database of its year: the hub plays some, or the database asked
/// for files (`fitted`).
pub(crate) fn plays_some() -> bool {
    fitted() || !beside_the_original() && store().as_ref().is_some_and(Store::plays_some)
}

/// What a new career has with the hub, once its files are the ones that stay (`Store::with_the_hub`).
pub(crate) fn with_the_hub() {
    let mut held = STORE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(old) = held.take() {
        *held = Some(old.with_the_hub());
    }
    GENERATION.fetch_add(1, Relaxed);
}

/// Whether the file of `id` in force is the player's, and not only what the database asks for.
pub(crate) fn of_the_player(id: &str) -> bool {
    store().as_ref().is_some_and(|s| s.edited.iter().any(|e| e.key == id && e.from != THIS_DATABASE))
}

/// The file that takes the place of the one in force when it goes out: the one the database asks for, when it is under a
/// player's, or the original's; `None` for a new competition or nation.
pub(crate) fn instead(id: &str) -> Option<Json> {
    let made = store().as_ref().and_then(|s| s.under(id).cloned());
    made.or_else(|| LIBRARY.iter().find(|(k, _)| *k == id).and_then(|(_, text)| Json::parse(text).ok()))
}

/// Takes files of the player's out of force: in their place, what the database asks for or the original's (`instead`); a new
/// competition or nation is gone. The others are put in force again from what the player wrote: the ruling bodies of the hub's own are numbered in the order
/// of the files, a ban keeps the numbers, and a saved game numbers them from the files it has.
pub(crate) fn leave_out(keys: &[String]) {
    let mut held = STORE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(old) = held.take() {
        *held = Some(old.without(keys));
    }
    GENERATION.fetch_add(1, Relaxed);
}

/// A career that another version of the game saved (`central_foreign`) takes the folder's files whole, as a new one does, with the year it
/// `began` in for the one their options ask for. False, and nothing is in force, when the folder has no competition for it.
pub(crate) fn take_over(began: i32) -> bool {
    replace(None);
    let mut s = from_folder();
    if !s.plays_some() {
        return false;
    }
    if s.options.has("start_year") {
        s.options.set("start_year", began as i64);
    }
    ask_options(&s.options);
    *STORE.lock().unwrap_or_else(|e| e.into_inner()) = Some(s);
    true
}

/// The player's files as they came, then the original's others: what `cm0102_central::validate` asks for. The first is
/// the pack of them all without its files, which says what is turned off.
pub(crate) fn given() -> Vec<(String, Json)> {
    store().as_ref().map_or_else(Vec::new, Store::given)
}

/// The options of the game the career's packs ask for.
pub(crate) fn asks() -> Json {
    store().as_ref().map_or(Json::Null, |s| s.options.clone())
}

/// Whether a file gives a structure, which only a career that began with it can have: its tables are in the save.
fn gives_a_structure(e: &Edited) -> bool {
    e.raw.get("engine").str() == Some("data") || !LIBRARY.iter().any(|(k, _)| *k == e.key)
        || e.raw.get("discipline").arr().iter().any(|b| b.get("rule_set").is_null()) || e.raw.at("constructor.discipline").str() == Some(OWN) // a ruling body more
        || !e.raw.get("b_teams").members().is_empty() && e.raw.at("b_teams.in_cups").bool() != Some(true) // its country's cups are the hub's then
        || !e.raw.get("awards").is_null() // the save has each award in its place
}

/// What the hub keeps of the career under a name, besides the game's own records (the group each club was drawn into, the
/// points of earlier seasons): it goes into the save with the files. Null for what was never set.
pub(crate) fn state(name: &str) -> Json {
    store().as_ref().map_or(Json::Null, |s| s.state.get(name).clone())
}

/// The same without a copy.
pub(crate) fn with_state<T>(name: &str, f: impl FnOnce(&Json) -> T) -> T {
    f(store().as_ref().map_or(&Json::Null, |s| s.state.get(name)))
}

pub(crate) fn set_state(name: &str, value: Json) {
    if let Some(s) = store().as_mut() {
        s.state.set(name, value);
    }
}

/// Whether the competition is on (every one is, but the ones the player turned off).
pub(crate) fn active(id: &str) -> bool {
    store().as_ref().is_none_or(|s| !s.inactive.iter().any(|i| i == id))
}

/// Every key in force: the library's, then the new ones.
fn keys() -> Vec<&'static str> {
    let mut all: Vec<&'static str> = LIBRARY.iter().map(|(k, _)| *k).collect();
    if let Some(s) = store().as_ref() {
        all.extend(s.edited.iter().map(|e| e.key).filter(|k| !LIBRARY.iter().any(|(l, _)| l == k)));
    }
    all
}

/// The ids of the competitions in force.
pub(crate) fn comp_ids() -> Vec<&'static str> {
    keys().into_iter().filter(|k| !k.starts_with("nation:") && *k != WORLD).collect()
}

/// The nations in force, with their files.
pub(crate) fn nations() -> Vec<(&'static str, Arc<Json>)> {
    keys().into_iter().filter(|k| k.starts_with("nation:")).filter_map(|k| file(k).map(|f| (k, f))).collect()
}

/// A new career: the folder's files, read again (`free_game_data`, as `options_from_cfg`), and at once, for what they ask of
/// the options holds from the first screen on.
pub(crate) fn central_from_folder() {
    opt_legends::forget();
    replace(None);
    any();
}

/// A new career with the files of a pack alone, whatever the folder has (`opt_legends`).
pub(crate) fn only(pack: &Json) {
    let mut s = Store::new();
    s.add(pack, "the game").unwrap_or_else(announce);
    s.own_cards();
    replace(Some(s.numbered()));
}

/// Before the `*.tmp` files are packed: the career's files into `our_central.tmp` (a pack; empty when every file is the
/// original's, so the loaded career does not take the folder's of that day).
/// False when it could not be written: the save would have no rules, and is not to be made.
pub(crate) unsafe fn central_to_save(temporary: *const u8) -> bool {
    let text = store().as_ref().map(|s| s.pack().text()).unwrap_or_default();
    if std::fs::write(save_file(temporary, c"our_central.tmp"), text).is_err() {
        linha("central: our_central.tmp could not be written: the career is not saved");
        return false;
    }
    true
}

/// The player hears that the career was not saved; of the copy before a turnover, which nobody asked for, with the next news.
pub(crate) unsafe fn not_saved() {
    if super::central_copy::went_wrong(|| "the rules of the competitions could not be written".to_string()) {
        return;
    }
    let lang = super::central_gate::language();
    super::central_gate::show(pick(lang, "The career was not saved", "A carreira não foi salva"), &[pick(lang, "The rules of its competitions could not be written. See whether the disk is full, and save again.",
        "Não foi possível gravar as regras das competições. Veja se o disco está cheio e salve de novo.").to_string()]);
}

/// The folder's files for a career in progress. Nothing is turned off in one: the matches of the competition are in the
/// save, and the game asks for its object on their day.
fn folder_in_progress() {
    let mut s = from_folder();
    if !s.inactive.is_empty() {
        linha(&format!("central: {} stay: a competition is only turned off in a new career", s.inactive.join(", ")));
        s.inactive.clear();
    }
    if !s.options.members().is_empty() {
        linha("central: the options the packs ask for are for a new career: this one keeps its own");
        s.options = object([]);
    }
    let (out, kept): (Vec<Edited>, Vec<Edited>) = core::mem::take(&mut s.edited).into_iter().partition(gives_a_structure);
    s.edited = kept;
    if !out.is_empty() {
        linha(&format!("central: {} left out: only a new career begins with another structure", out.iter().map(|e| e.key).collect::<Vec<_>>().join(", ")));
    }
    *STORE.lock().unwrap_or_else(|e| e.into_inner()) = Some(s);
}

/// After the `*.tmp` files are unpacked: the saved game's files, or the folder's for a save without them.
/// False when the save has rules and they do not read: without them nobody would play its competitions, and it is not to be loaded.
pub(crate) unsafe fn central_from_save(temporary: *const u8) -> bool {
    replace(None);
    let Ok(text) = std::fs::read(save_file(temporary, c"our_central.tmp")) else {
        linha("central: the saved game has no rules of ours: the ones of the folder");
        folder_in_progress();
        return true;
    };
    if text.is_empty() {
        folder_in_progress();
        return true;
    }
    let mut s = Store::new();
    match Json::read(&text).and_then(|doc| s.add(&doc, "the saved game")) {
        Ok(()) => {
            linha(&format!("central: the saved game's rules ({} edited files, {} competitions off)", s.edited.len(), s.inactive.len()));
            ask_options(&s.options);
            *STORE.lock().unwrap_or_else(|e| e.into_inner()) = Some(s.numbered());
            central_rules::currency_again();
            true
        }
        Err(e) => {
            linha(&format!("central: the saved game's rules do not read ({}): not loaded", e));
            let lang = super::central_gate::language();
            super::central_gate::show(pick(lang, "This career cannot be loaded", "Esta carreira não pode ser carregada"), &[pick(lang, "The rules of its competitions do not read: the save is of a newer version of the game, or it was cut short.",
                "As regras das competições dela não puderam ser lidas: o arquivo é de uma versão mais nova do jogo, ou foi cortado.").to_string()]);
            super::central_foreign::refuse();
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An option the library marks holds with a competition of the hub, under what the player's own file says.
    /// Of a file only what says how its tables come, with the years and the stages it is for.
    #[test]
    fn what_the_screen_takes_of_a_file() {
        let doc = Json::parse(r#"{"kind": "competition", "id": "x", "rules": {"legs": 2}, "table": {"clubs": 4, "lines": [{"places": 1}]}, "stages": [{"type": "groups", "stage": [-1, 2], "size": 4, "show": {"gap": false}}],
            "variants": [{"from": 2027, "table": {"tv": 1, "show": {"groups": "one"}}, "stages": {"0": {"lines": [], "qualify": 1}}}]}"#).unwrap();
        let expected = r#"{"table": {"lines": [{"places": 1}]}, "stages": [{"type": "groups", "stage": [-1, 2], "show": {"gap": false}}], "variants": [{"from": 2027, "table": {"show": {"groups": "one"}}, "stages": {"0": {"lines": []}}}]}"#;
        assert_eq!(of_the_screen(&doc), Json::parse(expected).unwrap());
    }

    #[test]
    fn what_comes_with_the_hub() {
        let spain = |files: &[&str]| {
            let mut s = Store::new();
            files.iter().for_each(|f| s.add(&Json::parse(&format!(r#"{{"format": "cm0102-central", {f}}}"#)).unwrap(), "test").unwrap());
            let s = s.with_the_hub();
            s.edited.iter().find(|e| e.key == "nation:spa").map(|e| (e.file.at("squad.not_foreign").arr().len(), e.file.at("squad.foreigners_named").int()))
        };
        let (hub, plain) = (r#""kind": "competition", "id": "eng_fa_cup", "engine": "data""#, r#""kind": "competition", "id": "eng_prm", "rules": {"points_win": 2}"#);
        let own = |squad: &str| format!(r#""kind": "nation", "id": "spa", "squad": {squad}"#);
        assert_eq!((spain(&[plain]), spain(&[hub])), (None, Some((1, None))));
        // the file of a new country is no competition, nor is one turned off
        assert_eq!(spain(&[r#""kind": "nation", "id": "aut", "like": "cro", "identity": {"db": "Austria"}"#]), None);
        let off = r#""kind": "competition", "id": "x_cup", "optional": true"#;
        assert_eq!((spain(&[off]), spain(&[off, r#""kind": "pack", "inactive": ["x_cup"]"#])), (Some((1, None)), None));
        assert_eq!(spain(&[hub, own(r#"{"foreigners_named": 3}"#).as_str()]), Some((1, Some(3))));
        assert_eq!(spain(&[hub, own(r#"{"not_foreign": null}"#).as_str()]), Some((0, None)));
        assert_eq!(spain(&[own(r#"{"foreigners_named": 3}"#).as_str()]), Some((0, Some(3))));
    }

    #[test]
    fn a_career_keeps_its_files() {
        let prm = Json::parse(LIBRARY.iter().find(|(k, _)| *k == "eng_prm").unwrap().1).unwrap();
        let mine = Json::parse(r#"{"format": "cm0102-central", "kind": "competition", "id": "eng_prm", "rules": {"points_win": 2}}"#).unwrap();
        let pack = Json::parse(r#"{"format": "cm0102-central", "kind": "pack", "inactive": ["eng_league_cup", "eng_prm", "bra_reg_bahia"],
            "files": [{"id": "x"}, {"format": "cm0102-central", "kind": "competition", "id": "sui_prm"}]}"#).unwrap();
        let new = &pack.get("files").arr()[1];
        let mut s = Store::new();
        s.add(&mine, "test").unwrap();
        s.add(&prm, "test").unwrap(); // already in force: the first stays
        s.add(&pack, "test").unwrap(); // the bad file, the unknown id and the league that cannot go off are passed over
        assert!(s.add(&object([("id", "x".into())]), "test").is_err());
        assert!(s.add(&object([("format", "cm0102-central".into()), ("version", 3i64.into()), ("kind", "pack".into())]), "test").is_err());
        // to the save and back: as they came, and over the original's again
        let mut back = Store::new();
        back.add(&Json::parse(&s.pack().text()).unwrap(), "test").unwrap();
        let mut cup = object([("format", "cm0102-central".into()), ("kind", "competition".into()), ("id", "sui_cup".into()), ("optional", true.into())]);
        let off = |file: &Json| {
            let mut s = Store::new();
            s.add(&Json::parse(r#"{"format": "cm0102-central", "kind": "pack", "inactive": ["sui_cup", "eng_prm", "nothing", "bra_reg_bahia"]}"#).unwrap(), "test").unwrap();
            s.add(file, "test").unwrap();
            s.numbered().inactive
        };
        assert_eq!(off(&cup), ["sui_cup", "bra_reg_bahia"], "a new one goes off when its file lets it");
        cup.remove("optional");
        assert_eq!(off(&cup), ["bra_reg_bahia"]);
        let back = back.numbered();
        assert_eq!((back.edited.len(), back.inactive.clone()), (2, vec!["bra_reg_bahia".to_string()]));
        assert_eq!((&back.edited[0].raw, back.edited[0].file.at("rules.points_win").int()), (&mine, Some(2)));
        assert_eq!(back.edited[0].file.at("rules.points_draw"), prm.at("rules.points_draw"));
        assert_eq!((back.edited[1].key, &*back.edited[1].file), ("sui_prm", new));
        // what the hub keeps of the career goes with them, also when a file goes out, and so do the options the packs ask for
        s.state.set("groups", 3i64);
        for year in [2026i64, 2027] {
            s.add(&object([("format", "cm0102-central".into()), ("kind", "pack".into()), ("options", object([("start_year", year.into())]))]), "test").unwrap();
        }
        let mut back = Store::new();
        back.add(&s.pack(), "test").unwrap();
        let back = back.without(&["eng_prm".to_string()]);
        assert_eq!((back.state.at("groups").int(), s.given()[0].1.has("state"), back.options.get("start_year").int()), (Some(3), false, Some(2026)));
    }

    #[test]
    fn a_new_nation_is_like_another() {
        let doc = Json::parse(r#"{"format": "cm0102-central", "kind": "nation", "id": "aut", "like": "cro", "playable": true,
            "identity": {"db": "Austria"}, "season": {"end": "24/05"}}"#).unwrap();
        let mut s = Store::new();
        s.add(&doc, "test").unwrap();
        let (file, cro) = (s.edited[0].file.clone(), s.original("nation:cro").unwrap());
        assert_eq!((file.at("identity.db").str(), file.at("season.end").str()), (Some("Austria"), Some("24/05")));
        assert_eq!(file.at("season.start"), cro.at("season.start"));
        assert!(file.get("roles").is_null() && file.get("competitions").is_null() && file.get("exe").is_null());
        // the card rules of the other, in a body of its own
        let league = Json::parse(r#"{"format": "cm0102-central", "kind": "competition", "id": "aut_x", "identity": {"nation": "aut"}, "constructor": {"discipline": "national"}}"#).unwrap();
        s.add(&league, "test").unwrap();
        let s = s.numbered();
        assert_eq!([s.edited[0].file.at("discipline.0.rule_set").int(), s.edited[1].file.at("constructor.discipline").int()], [Some(43), Some(43)]);
        assert_eq!(s.edited[0].file.at("discipline.0.params"), cro.at("discipline.0.params"));
        assert_eq!(s.edited[1].raw.at("constructor.discipline").str(), Some("national"));
        // what only the other has stays with it
        for (like, own) in [("sco", "\"league_points\""), ("usa", "\"all_stars_break\"")] {
            let mut s = Store::new();
            s.add(&Json::parse(&format!(r#"{{"format": "cm0102-central", "kind": "nation", "id": "aut", "like": "{like}"}}"#)).unwrap(), "test").unwrap();
            assert!(s.original(&format!("nation:{like}")).unwrap().text().contains(own) && !s.edited[0].file.text().contains(own), "{like}");
        }
    }

    /// The cards of a new competition count in it alone, but in a save of before, which has no body for it.
    #[test]
    fn a_new_competition_counts_its_own_cards() {
        let doc = Json::parse(r#"{"format": "cm0102-central", "kind": "competition", "id": "eng_x_cup", "identity": {"nation": "eng"}, "class": {"type": "cup"}}"#).unwrap();
        let bodies = |s: &Store| (s.edited[0].file.at("constructor.discipline").int(), s.edited[0].file.at("discipline.rule_set").int());
        let mut s = Store::new();
        s.add(&doc, "test").unwrap();
        assert_eq!(bodies(&s.numbered()), (Some(9), None), "a save of before");
        let mut s = Store::new();
        s.add(&doc, "test").unwrap();
        s.own_cards();
        let s = s.numbered();
        assert_eq!(bodies(&s), (Some(43), Some(43)));
        let mut back = Store::new();
        back.add(&s.pack(), "test").unwrap();
        assert_eq!(bodies(&back.numbered()), (Some(43), Some(43)));
        assert_eq!(bodies(&s.without(&[])), (Some(43), Some(43)));
        // one of the World Cup's family takes the others with it, as the player wrote them
        let mut s = Store::new();
        let asked = |id: &str, more: &str| Json::parse(&format!(r#"{{"format": "cm0102-central", "kind": "competition", "id": "{id}"{more}}}"#)).unwrap();
        s.add(&asked("fifa_wcq_asia", r#", "rules": {"bench": 9}"#), "test").unwrap();
        s.add(&asked("fifa_world_cup", r#", "engine": "data""#), "test").unwrap();
        let s = s.numbered();
        let of = |id: &str| s.edited.iter().find(|e| e.key == id).map(|e| (e.file.get("engine").str() == Some("data"), e.file.at("rules.bench").int()));
        assert_eq!((s.edited.len(), of("fifa_wcq_asia"), of("fifa_wcq_oceania").map(|x| x.0), of("uefa_euro")), (7, Some((true, Some(9))), Some(true), None));
        // national teams: the original's body of them
        let mut s = Store::new();
        s.add(&Json::parse(r#"{"format": "cm0102-central", "kind": "competition", "id": "x_gold_cup", "class": {"type": "group_cup"}, "rules": {"club_type": 4}}"#).unwrap(), "test").unwrap();
        s.own_cards();
        assert_eq!(bodies(&s.numbered()), (Some(0), None));
    }

    #[test]
    fn files_go_out_of_force() {
        let doc = |text: &str| Json::parse(&format!(r#"{{"format": "cm0102-central", {}}}"#, text)).unwrap();
        let mut s = Store::new();
        for text in [r#""kind": "competition", "id": "eng_prm", "rules": {"points_win": 2}"#, r#""kind": "competition", "id": "eng_first", "engine": "data""#,
            r#""kind": "competition", "id": "sui_prm""#, r#""kind": "nation", "id": "eng", "discipline": [{"id": "national"}]"#, r#""kind": "nation", "id": "ger", "awards": []"#] {
            s.add(&doc(text), "test").unwrap();
        }
        assert_eq!(s.edited.iter().map(gives_a_structure).collect::<Vec<_>>(), [false, true, true, true, true]);
        let given = s.given();
        assert_eq!((given[0].0.as_str(), given.len()), ("saved_game", LIBRARY.len() + 2)); // the pack and the new league
        assert!(given[0].1.get("files").is_null() && given[1].1.at("rules.points_draw").is_null());
        let s = s.without(&["eng_first".to_string(), "sui_prm".to_string(), "nation:ger".to_string()]);
        assert_eq!(s.edited.iter().map(|e| e.key).collect::<Vec<_>>(), ["eng_prm", "nation:eng"]);
        assert_eq!(s.edited[1].file.at("discipline.0.rule_set").int(), Some(43));
    }

    /// On a database with other numbers of clubs, what the player's file does not say is as the database asks for; when it goes
    /// out, all of it is, and then the original's.
    #[test]
    fn a_file_goes_over_the_one_made_for_the_database() {
        let doc = |text: &str| Json::parse(&format!(r#"{{"format": "cm0102-central", {}}}"#, text)).unwrap();
        let mut s = Store::new();
        s.add(&doc(r#""kind": "competition", "id": "eng_conf", "rules": {"bench": 7}"#), "mine").unwrap();
        let made = doc(r#""kind": "pack", "inactive": ["bra_reg_bahia"], "files": [
            {"format": "cm0102-central", "kind": "competition", "id": "eng_conf", "engine": "data", "table": {"clubs": 24}},
            {"format": "cm0102-central", "kind": "competition", "id": "eng_prm", "engine": "data"}]"#);
        let of = |s: &Store, k: u32| (s.edited[k as usize].key, s.edited[k as usize].from.clone(), s.edited[k as usize].file.at("rules.bench").int(), s.edited[k as usize].file.at("table.clubs").int());
        let bench = s.original("eng_conf").unwrap().at("rules.bench").int();
        assert!(bench != Some(7) && s.state.get(FITTED).is_null());
        let s = s.with_fitted(&made);
        assert_eq!((of(&s, 0), s.edited.len(), s.inactive.len()), (("eng_conf", "mine".to_string(), Some(7), Some(24)), 2, 1));
        assert!(s.under("eng_conf").is_some() && s.under("eng_prm").is_none());
        let mut back = Store::new();
        back.add(&s.pack(), "the saved game").unwrap();
        assert_eq!((back.edited[0].file.at("rules.bench").int(), back.edited[0].file.at("table.clubs").int()), (Some(7), Some(24)), "the save has it whole");
        assert_eq!((s.state.get(FITTED).bool(), back.state.get(FITTED).bool()), (Some(true), Some(true)), "and knows that the database asked for files");
        let conf = ["eng_conf".to_string()];
        let s = s.without(&conf);
        assert_eq!((of(&s, 0), s.edited.len()), (("eng_conf", THIS_DATABASE.to_string(), bench, Some(24)), 2));
        let s = s.without(&conf);
        assert_eq!((s.edited.iter().map(|e| e.key).collect::<Vec<_>>(), s.inactive.len()), (vec!["eng_prm"], 1));
    }

    /// The bench of a nation goes to its competitions but to the ones with a number of their own, the original's or the player's, and
    /// only what he wrote says it in the save.
    #[test]
    fn the_bench_of_a_nation() {
        let doc = |text: &str| Json::parse(&format!(r#"{{"format": "cm0102-central", "version": 2, {}}}"#, text)).unwrap();
        let mut s = Store::new();
        for text in [r#""kind": "nation", "id": "eng", "squad": {"subs_named": 7}"#, r#""kind": "competition", "id": "eng_second", "rules": {"bench": 5}"#,
            r#""kind": "competition", "id": "eng_charity", "rules": {"subs": "nation"}"#,
            r#""kind": "nation", "id": "alb", "like": "cro", "squad": {"subs_named": 9, "subs_used": 5}"#,
            r#""kind": "competition", "id": "alb_first", "identity": {"nation": "alb"}, "class": {"type": "league"}, "rules": {"bench": "nation", "subs": "nation"}"#,
            r#""kind": "competition", "id": "alb_cup", "identity": {"nation": "alb"}, "class": {"type": "cup"}, "rules": {"bench": 4, "subs": "nation"}"#] {
            s.add(&doc(text), "test").unwrap();
        }
        let s = s.numbered();
        let of = |s: &Store, id: &str| s.edited.iter().find(|e| e.key == id).map(|e| ["rules.bench", "rules.subs"].map(|p| e.file.at(p).int().unwrap()));
        let all = |s: &Store| ["eng_prm", "eng_fa_cup", "eng_second", "eng_charity", "alb_first", "alb_cup", "sco_prm"].map(|id| of(s, id));
        let want = [Some([7, 3]), Some([7, 3]), Some([5, 3]), Some([7, 3]), Some([9, 5]), Some([4, 5]), None];
        assert_eq!(all(&s), want);
        let mut back = Store::new();
        back.add(&s.pack(), "the saved game").unwrap();
        assert_eq!(all(&back.numbered()), want);
        let s = s.without(&["nation:eng".to_string()]);
        assert_eq!((of(&s, "eng_prm"), of(&s, "eng_charity")), (None, Some([7, 3])));
    }

    #[test]
    fn the_world_is_neither_a_competition_nor_a_nation() {
        let world = file(WORLD).unwrap();
        assert_eq!(key_of(&world), Some(WORLD));
        assert_eq!(world.get("discipline").arr().len(), 5);
        assert!(!comp_ids().contains(&WORLD) && nations().iter().all(|(k, _)| *k != WORLD));
        let named_world = object([("kind", "competition".into()), ("id", WORLD.into())]);
        assert_eq!(key_of(&named_world), None);
    }
}
