//! The competition hub in the engine (docs/COMPETITION_FILES.md): the game's own code sets each
//! competition up, then what the player's file changes of the original library's goes over it, member by member, and is
//! logged. Without a file of the player's nothing here writes: the game is the original's, whatever its options made of
//! it, and `central_check` compares the library with it.
//!
//! A competition is found by the exe's own key of it (`exe.id` in the library's file), which the game resolves by name
//! when it loads the database (set_fixed_key_ids, 0x601a40): whatever the database, the language and the options that
//! rename. One the library does not have is found by its names in the database (`central_names`).

use super::*;
pub(crate) use super::central_store::{active, announce, any, comp_ids, edited, file, original};
use cm0102_central::json::Json;
use cm0102_central::pack::{needs, optional};
use cm0102_central::rounds;
use cm0102_central::rules;
use cm0102_central::season::{value, Season};
use std::sync::{Arc, Mutex, OnceLock};

/// The size of a competition record of the database.
const COMP_RECORD: u32 = 0x6b;

/// The library's competitions and the exe's key of each.
fn keys() -> &'static [(&'static str, u32)] {
    static KEYS: OnceLock<Vec<(&'static str, u32)>> = OnceLock::new();
    KEYS.get_or_init(|| {
        let key = |id: &str| u32::from_str_radix(original(id)?.at("exe.id").str()?.strip_prefix("0x")?, 16).ok();
        comp_ids().into_iter().filter_map(|id| Some((id, key(id)?))).collect()
    })
}

/// The competitions the exe has no key of (the player's new ones) and the row of each, by its names in the database.
fn new_rows() -> Arc<Vec<(&'static str, u32)>> {
    static ROWS: Mutex<Option<((u32, u32), Arc<Vec<(&'static str, u32)>>)>> = Mutex::new(None);
    let now = (central_store::generation(), central_names::generation());
    let mut rows = ROWS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, found)) = rows.as_ref().filter(|(of, _)| *of == now) {
        return found.clone();
    }
    let row = |id: &str| {
        let file = file(id)?;
        let new: Vec<&str> = cm0102_central::menu::texts(file.at("new_competition.name")).collect();
        let names: Vec<&str> = central_names::names_of(file.get("identity")).into_iter().chain(if new.is_empty() { vec![id] } else { new }).collect();
        let written: Vec<String> = names.iter().map(|n| central_rows::as_written(n)).collect(); // as `central_rows` names its row
        central_names::row(central_names::COMPETITIONS, &names.into_iter().chain(written.iter().map(String::as_str)).collect::<Vec<_>>())
    };
    let found: Arc<Vec<_>> = Arc::new(comp_ids().into_iter().filter(|id| !keys().iter().any(|(k, _)| k == id)).filter_map(|id| Some((id, row(id)?))).collect());
    *rows = Some((now, found.clone()));
    found
}

/// The hub's id of the competition in row `row` of the club competition table.
pub(crate) unsafe fn hub_id_of(row: u32) -> Option<&'static str> {
    keys().iter().find(|(_, key)| read_u32(*key) == row).map(|(id, _)| *id).or_else(|| new_rows().iter().find(|(_, r)| *r == row).map(|(id, _)| *id))
}

/// The same for the address of a competition record; `None` for one outside the table.
pub(crate) unsafe fn id_of(record: u32) -> Option<&'static str> {
    let at = record.checked_sub(read_usize(G_CLUB_COMP_TABLE))?;
    (at % COMP_RECORD == 0 && ((at / COMP_RECORD) as i64) < read_i32(G_CLUB_COMP_COUNT) as i64).then(|| hub_id_of((at / COMP_RECORD) as u32))?
}

/// The row of a competition in the club competition table; `None` for one the database does not have.
pub(crate) unsafe fn row_of(id: &str) -> Option<u32> {
    let row = match keys().iter().find(|(k, _)| *k == id) {
        Some((_, key)) => read_u32(*key),
        None => new_rows().iter().find(|(k, _)| *k == id)?.1,
    };
    ((row as i64) < read_i32(G_CLUB_COMP_COUNT) as i64).then_some(row)
}

/// The same for a reference of a file: a hub id, `{"id"}`, or the name in the database (`{"db", "aliases"}`, a text).
pub(crate) unsafe fn row_of_ref(of: &Json) -> Option<u32> {
    of.str().or(of.get("id").str()).and_then(|id| row_of(id)).or_else(|| central_names::row(central_names::COMPETITIONS, &central_names::names_of(of)))
}

/// The row of a nation by the exe's own key (the library's: a player's file gives no address), or by its name in the database.
pub(crate) fn nation_row(id: &str) -> Option<u32> {
    let id_of_file = format!("nation:{}", id);
    let file = file(&id_of_file);
    let names = file.as_ref().map_or(vec![id], |f| central_names::names_of(f.get("identity")));
    let key = original(&id_of_file).and_then(|f| u32::from_str_radix(f.at("exe.key").str()?.strip_prefix("0x")?, 16).ok());
    let by_key = key.map(|k| unsafe { read_u32(k) }).filter(|row| (*row as i64) < unsafe { read_i32(G_NATION_COUNT) } as i64);
    by_key.or_else(|| central_names::row(central_names::NATIONS, &names))
}

/// Whether the competition of row `row` is a new one of national teams, and then whether it is a final phase
/// (`international_finals` among its roles): the game knows its own by the exe's keys.
pub(crate) fn of_nations(row: u32) -> Option<bool> {
    if !any() {
        return None;
    }
    let id = new_rows().iter().find(|(_, r)| *r == row)?.0;
    let file = file(id).filter(|f| rules::of_nations(f))?;
    Some(file.at("identity.roles").arr().iter().any(|r| r.str() == Some("international_finals")))
}

/// A class of the hub's that plays a competition from its file: the size of the object and its constructor.
pub(crate) struct DataClass {
    pub(crate) size: u32,
    pub(crate) construct: unsafe extern "thiscall" fn(u32, u32, u32) -> u32,
}

/// The class that plays a competition from its file alone, when it is not the game's code of it that does: one the game
/// has no code of, the player's file with `"engine": "data"`, the ones that go with it (`central_data::goes_with_the_players`),
/// or one of the test's list (`CM_CENTRAL_DATA=kor_league,wel_first`: the career must be the one the game's code plays).
fn by_file(id: &str) -> Option<DataClass> {
    static TEST: OnceLock<Vec<String>> = OnceLock::new();
    let test = TEST.get_or_init(|| std::env::var("CM_CENTRAL_DATA").unwrap_or_default().split(',').map(str::to_string).collect());
    let ours = || edited(id) && (original(id).is_none() || file(id).is_some_and(|f| f.get("engine").str() == Some("data"))) || central_data::goes_with_the_players(id);
    let asked = test.iter().any(|t| t == id || central_data::goes_with(t, id)) && !crate::win::ambiente("CM_COMPARAR") || any() && ours();
    match file(id).filter(|_| asked)?.at("class.type").str()? {
        "league" => Some(DataClass { size: central_league::DATA_LEAGUE_SIZE, construct: central_league::construct_data_league }),
        "cup" | "super_cup" => Some(DataClass { size: central_cup::DATA_CUP_SIZE, construct: central_cup::construct_data_cup }),
        "group_cup" => Some(DataClass { size: central_league::DATA_LEAGUE_SIZE, construct: central_groups::construct }),
        _ => None,
    }
}

/// The same for the record of a competition.
pub(crate) unsafe fn class_of(record: u32) -> Option<DataClass> {
    id_of(record).and_then(by_file)
}

/// The same for the competition of the exe's key `key`.
pub(crate) fn plays(key: u32) -> Option<DataClass> {
    keys().iter().find(|(_, k)| *k == key).and_then(|(id, _)| by_file(id))
}

/// Whether the hub plays the competition of a record from a file of the player's own.
pub(crate) unsafe fn of_the_players_file(record: u32) -> bool {
    any() && id_of(record).is_some_and(|id| central_store::of_the_player(id) && by_file(id).is_some())
}

/// Whether the player turned off the competition of the exe's key `key`, or the database does not have it (its key is −1).
pub(crate) fn off(key: u32) -> bool {
    any() && (keys().iter().find(|(_, k)| *k == key).is_some_and(|(id, _)| is_off(id)) || absent(key))
}

/// Whether the database does not have the competition of the exe's key `key` (its world file gives the others their names).
fn absent(key: u32) -> bool {
    central_names::renamed() && (unsafe { read_i32(key) } == -1 || opt_legends::is_kept(unsafe { read_u32(key) }))
}

/// The same for the address of a competition record.
pub(crate) unsafe fn off_comp(record: u32) -> bool {
    any() && (id_of(record).is_some_and(is_off) || central_names::renamed() && (record == read_usize(G_CLUB_COMP_TABLE).wrapping_sub(COMP_RECORD) || record != 0 && opt_legends::is_kept(read_u32(record))))
}

/// Whether a competition is off: by the player, or because one it needs is or the database does not have it (the Champions
/// Cup of Brazil has the state champions, unless its file says that it does without them: `needs`). Only one marked `optional` goes
/// off: the others are what the rest of the country stands on, so of a competition of the library that is the library's word.
fn is_off(id: &'static str) -> bool {
    if nobody_enters(id) {
        announce(format!("central: {} off: its file says that nobody enters", id));
        return true;
    }
    let Some(f) = file(id) else { return false };
    let without = needs(id, &f).iter().filter_map(Json::str).find(|n| !active(n) || keys().iter().any(|(id, key)| id == n && absent(*key)));
    if active(id) && without.is_none() {
        return false;
    }
    if !optional(id, &f) {
        announce(format!("central: {} cannot be turned off", id));
        return false;
    }
    announce(match without {
        Some(n) => format!("central: {} off, without {}", id, n),
        None => format!("central: {} off", id),
    });
    true
}

/// Whether the player's file leaves a cup between nations of the original's without anyone (`"entrants": []`): it is not held,
/// as the Intertoto Cup after 2008. The hub plays the ones that counted on it.
fn nobody_enters(id: &str) -> bool {
    let empty = |f: Arc<Json>| f.has("entrants") && f.get("entrants").arr().is_empty() && f.at("identity.nation").is_null() && f.at("class.type").str() != Some("league");
    edited(id) && original(id).is_some() && by_file(id).is_some() && file(id).is_some_and(empty)
}

/// Logs the player's files that nothing reads (once the keys have their rows): of a competition the database does not
/// have, or of a new one that no class of the hub plays.
pub(crate) unsafe fn tell_unknown() {
    for id in comp_ids().into_iter().filter(|id| edited(id) && (row_of(id).is_none() || original(id).is_none() && by_file(id).is_none())) {
        announce(format!("central: {}: the game has no such competition: its file does nothing", id));
    }
}

/// A competition with a file of the player's: the original's and the one in force.
struct Edits {
    id: &'static str,
    was: Arc<Json>,
    now: Arc<Json>,
    season: Season<'static>,
}

/// What the player changes of the competition of an object of the game (a stage's too); `None` for nothing.
unsafe fn edits(comp: u32) -> Option<Edits> {
    if !any() || comp == 0 {
        return None;
    }
    let object = League(comp);
    let id = id_of(object.competition().addr()).filter(|id| edited(id) && by_file(id).is_none())?;
    let (was, now) = (original(id)?, file(id)?);
    Some(Edits { id, season: season(object, &was), was, now })
}

/// The season of an object; the round robins and the clubs only of a league (a cup keeps other things there).
pub(crate) unsafe fn season(comp: League, file: &Json) -> Season<'static> {
    let league = file.at("class.type").str() == Some("league") && comp.comp_type() == comp_type::LEAGUE;
    let of_league = |n: i16| if league { n as i64 } else { 0 };
    Season { year: comp.year() as i32, legs: of_league(comp.legs()), clubs: of_league(comp.club_count()), ..Season::default() }
}

/// The rules of the player's file over the ones the competition's code wrote in its object, main or of a stage. A
/// competition `loaded` from a save brings its own, but for the discipline rule, which the save does not have.
pub(crate) unsafe fn apply(comp: u32, loaded: bool) {
    let Some(e) = edits(comp) else { return };
    let object = League(comp);
    let (stage, league) = (object.stage_index() as i8 as i32, object.comp_type() == comp_type::LEAGUE);
    let field = |rule: &rules::Rule| core::slice::from_raw_parts_mut((comp + (rule.at as u32)) as *mut u8, rule.size);
    let holds = |rule: &rules::Rule, raw: Option<u32>| raw.is_some_and(|raw| *field(rule) == raw.to_le_bytes()[..rule.size]);
    let mut done = Vec::new();
    for (rule, said, raw) in rules::changed(&e.was, &e.now, stage, league, &e.season) {
        if loaded && rule.path != "constructor.discipline" || holds(rule, raw) {
            continue;
        }
        match taken(&e, object, rule.path, raw) {
            Ok(raw) => {
                done.push(format!("{} {}", rule.path, flat(said)));
                field(rule).copy_from_slice(&raw.to_le_bytes()[..rule.size]);
            }
            Err(why) => announce(format!("central: {}: {} {} {}: the code's holds", e.id, rule.path, flat(said), why)),
        }
    }
    // an edit that ended is still in the object when only the constructor writes the rule
    for (rule, old, own) in ended(&e, league).into_iter().filter(|_| stage == -1 && !loaded) {
        let raw = (rule.raw)(own);
        if !holds(rule, old) || holds(rule, raw) {
            continue;
        }
        match raw {
            Some(raw) => {
                done.push(format!("{} {} again", rule.path, flat(own)));
                field(rule).copy_from_slice(&raw.to_le_bytes()[..rule.size]);
            }
            None => announce(format!("central: {}: the edit of {} ended, and the original's file has no value to put back: it stays", e.id, rule.path)),
        }
    }
    if !done.is_empty() {
        announce(format!("central: {} stage {}: {}", e.id, stage, done.join(", ")));
    }
    if stage == -1 {
        let unread = rules::unread(&e.was, &e.now);
        if !unread.is_empty() {
            announce(format!("central: {}: the competition's code does its own: {}", e.id, unread.join(", ")));
        }
    }
}

/// The rules of the competition's own that the player's file changed in an earlier season (up to four years back: the
/// World Cup's last) and no longer does (`until`, a later variant): the value it gave and the original's.
fn ended(e: &Edits, league: bool) -> Vec<(&'static rules::Rule, Option<u32>, &Json)> {
    let changed = |year| rules::changed(&e.was, &e.now, -1, league, &Season { year, ..e.season.clone() });
    let now = changed(e.season.year);
    let before = (1..=4).flat_map(|back| changed(e.season.year - back)).filter(|(rule, ..)| now.iter().all(|(r, ..)| r.path != rule.path));
    before.map(|(rule, _, old)| (rule, old, rules::said(&e.was, rule, -1, league, &e.season).into_iter().flatten().last().unwrap_or(&Json::Null))).collect()
}

/// A value of a file in one line, for the log.
fn flat(v: &Json) -> String {
    v.text().split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The main object of a competition; the object itself while its constructor runs, which the table does not have yet.
unsafe fn main_of(object: League) -> League {
    match central_stages::comp_object(read_u32(object.competition().addr())) {
        0 => object,
        main => League(main),
    }
}

/// The game's value of a rule of the player's file, or why the game does not take it in this career.
unsafe fn taken(e: &Edits, object: League, path: &str, raw: Option<u32>) -> Result<u32, String> {
    let raw = raw.ok_or("has no place in the game")?;
    if path == "constructor.discipline" {
        // the code of these three asks the ruling body without looking whether there is one
        let asks = matches!(e.id, "uefa_champions_league" | "uefa_euro" | "fifa_world_cup");
        let none = raw == discipline_rule::NONE as u32;
        if none && asks || !none && !central_discipline::held(raw as u8) {
            return Err("is no ruling body of this career".to_string());
        }
    }
    if matches!(path, "rules.promotion.direct" | "rules.promotion.relegated") {
        // a table built for a part of the season has no division above or below
        let down = path == "rules.promotion.relegated";
        let (row, code) = if down {
            (object.lower_division_id() as u32, [object.relegated_count(), object.relegation_playoff_count()])
        } else {
            (object.upper_division_id() as u32, [object.promoted_count(), object.promotion_playoff_count()])
        };
        let other = if row == u32::MAX || object.stage_index() != stage_index::MAIN { None } else { hub_id_of(row) };
        let Some(other) = other.and_then(|id| Some([original(id)?, file(id)?])) else {
            return Err(format!("does not go in, there is no division {} it in this career", if down { "below" } else { "above" }));
        };
        let own = [e.was.clone(), e.now.clone()];
        let (upper, lower) = if down { (own, other) } else { (other, own) };
        exchange(&upper, &lower, e.season.year, raw as i64, code)?;
    }
    Ok(raw)
}

/// Whether `to` clubs go down from the upper league and as many come up from the lower one (the original's file and the
/// one in force of each): the code moves each side on its own count, and the next season needs its number of clubs. Where
/// its own numbers differ, the upper league has no link down to the lower one (Turkey's First), a play-off gives a place
/// or an option has other numbers than the original's file, only the code knows who goes (`code`: the places and the
/// play-off places it wrote for the side of the edit).
fn exchange(upper: &[Arc<Json>; 2], lower: &[Arc<Json>; 2], year: i32, to: i64, code: [u8; 2]) -> Result<(), String> {
    let season = Season { year, ..Season::default() };
    let n = |file: &Json, path: &str| value(file, path, &season).and_then(Json::int).unwrap_or(-1);
    let (down, up, playoff_down, playoff_up) = ("rules.promotion.relegated", "rules.promotion.direct", "rules.promotion.playoff_down", "rules.promotion.playoff_up");
    let room = |file: &Json| (n(file, "table.clubs") - n(file, playoff_down) - n(file, playoff_up)) / 2;
    let (own, going, coming) = (n(&upper[0], down), n(&upper[1], down), n(&lower[1], up));
    let below = value(&upper[0], "rules.league_below", &season).and_then(|b| b.str().or(b.get("id").str()));
    let why = if code.map(i64::from) != [own, 0] || below != lower[0].get("id").str() || own != n(&lower[0], up) || n(&upper[0], playoff_down) != 0 || n(&lower[0], playoff_up) != 0 {
        ", and the code gives other places there (play-offs, groups, an option)"
    } else if going != to || coming != to {
        ""
    } else if !(1..=room(&upper[0]).min(room(&lower[0]))).contains(&to) {
        ", and it goes from one club to half of a table" // with none the champion of the lower one comes up all the same
    } else {
        return Ok(());
    };
    let id = |file: &Json| file.get("id").str().unwrap_or_default().to_string();
    Err(format!("does not go in, {} would go down from {} and {} come up from {}{}", going, id(&upper[0]), coming, id(&lower[0]), why))
}

/// The round table the competition's code built for a stage, with the rounds the player's file changes.
pub(crate) unsafe fn stage_table(comp: u32, stage: i32, table: u32, count: i16, league: bool) {
    let Some(e) = edits(comp) else { return };
    let size = if league { rounds::LEAGUE_RECORD } else { rounds::CUP_RECORD };
    let code = core::slice::from_raw_parts_mut(table as *mut u8, (count.max(0) as u32 * (size as u32)) as usize);
    match rounds::edit(&e.was, &e.now, stage, &e.season, league, code) {
        Ok(done) if done.is_empty() => {}
        Ok(done) => announce(format!("central: {} stage {} in {}: rounds {}", e.id, stage, e.season.year, done.iter().map(|r| (r + 1).to_string()).collect::<Vec<_>>().join(" "))),
        Err(why) => announce(format!("central: {} stage {} in {}: the code's rounds hold: {}", e.id, stage, e.season.year, why)),
    }
}

/// An amount the code of a competition pays as it goes: the player's, up to `max`, for one the original's file has.
unsafe fn money(comp: u32, path: &str, max: i64, of: impl Fn(&Json) -> Option<i64>, code: i32) -> i32 {
    if comp == 0 || League(comp).stage_index() != stage_index::MAIN {
        return code; // a stage's: the file has the competition's own
    }
    if let Some((id, file)) = id_of(League(comp).competition().addr()).filter(|_| central_check::on()).and_then(|id| Some((id, original(id)?))) {
        central_check::amount(id, path, value(&file, path, &season(League(comp), &file)).and_then(&of), code);
    }
    let Some(e) = edits(comp) else { return code };
    let said = value(&e.now, path, &e.season);
    match (value(&e.was, path, &e.season).and_then(&of), said.and_then(&of)) {
        (None | Some(0), _) => code,
        (was, now) if was == now => code,
        (_, Some(now)) if (0..=max).contains(&now) => {
            announce(format!("central: {} {} {} (code {})", e.id, path, now, code));
            now as i32
        }
        _ => {
            announce(format!("central: {}: {} {} is no amount from 0 to {}: the code's {} holds", e.id, path, said.map_or(String::new(), flat), max, code));
            code
        }
    }
}

/// The prize a place is worth in the table of a league (`calc_prize_fund`), or in the one of its second stage (the
/// Polish First Division, which has no fund before it). The fund is n(n+1)/2 of them.
pub(crate) unsafe fn prize_share(league: u32, code: i32) -> i32 {
    let of_stage = id_of(League(league).competition().addr()).and_then(original).is_some_and(|f| f.at("stages.1.prize_fund.share").int().is_some());
    let n = League(league).club_count() as i64;
    money(league, if of_stage { "stages.1.prize_fund.share" } else { "table.prize_share" }, i32::MAX as i64 / (n * (n + 1) / 2).max(1), Json::int, code)
}

/// The TV money of each club of a league (`pay_tv_rights`): one amount, or one for the clubs that were in each division
/// (`filter`, the record of it).
pub(crate) unsafe fn tv(league: u32, filter: u32, code: i32) -> i32 {
    let division = id_of(filter);
    money(league, "table.tv", i32::MAX as i64, |tv| tv.int().or_else(|| tv.get(division?).int()), code)
}

/// The prize of a match of a cup (`"win"`, `"draw"`).
pub(crate) unsafe fn match_prize(cup: u32, result: &str, code: i32) -> i32 {
    money(cup, &format!("table.match_prize.{}", result), i32::MAX as i64, Json::int, code)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cm0102_central::season::overlay;

    #[test]
    fn an_edit_ends_with_the_original_value() {
        let was = original("eng_fa_cup").unwrap();
        let now = Arc::new(overlay(&was, &Json::parse(r#"{"variants": [{"from": 2002, "until": 2003, "rules": {"bench": 7}}]}"#).unwrap()));
        let of = |year| {
            let e = Edits { id: "eng_fa_cup", was: was.clone(), now: now.clone(), season: Season { year, ..Season::default() } };
            ended(&e, false).into_iter().map(|(rule, old, own)| (rule.path, old, own.int())).collect::<Vec<_>>()
        };
        assert!(of(2002).is_empty() && of(2003).is_empty() && of(2008).is_empty());
        assert_eq!(of(2004), [("rules.bench", Some(7), Some(5)); 2]); // once for each season of it
    }

    #[test]
    fn as_many_go_down_as_come_up() {
        let files = |id: &str, member: &str, n: i64| {
            let was = original(id).unwrap();
            let edit = Json::parse(&format!(r#"{{"rules": {{"promotion": {{"{}": {}}}}}}}"#, member, n)).unwrap();
            [was.clone(), Arc::new(overlay(&was, &edit))]
        };
        let goes = |upper: &str, down: i64, lower: &str, up: i64, year: i32| {
            let own = value(&original(upper).unwrap(), "rules.promotion.relegated", &Season { year, ..Season::default() }).and_then(Json::int).unwrap() as u8;
            exchange(&files(upper, "relegated", down), &files(lower, "direct", up), year, down, [own, 0])
        };
        assert_eq!(goes("sco_prm", 2, "sco_first", 2, 2001), Ok(()));
        assert_eq!(goes("eng_third", 2, "eng_conf", 2, 2001), Ok(())); // linked by {"id", "if"}
        let why = goes("sco_prm", 2, "sco_first", 1, 2001).unwrap_err();
        assert!(why.contains("2 would go down from sco_prm and 1 come up from sco_first"), "{}", why);
        // more than half of the ten clubs of the lower one, and none
        assert!(goes("sco_prm", 5, "sco_first", 5, 2001).is_ok() && goes("sco_prm", 6, "sco_first", 6, 2001).is_err() && goes("sco_prm", 0, "sco_first", 0, 2001).is_err());
        // the option of a second club up from the Conference, one of a play-off
        let third = |code| exchange(&files("eng_third", "relegated", 3), &files("eng_conf", "direct", 3), 2001, 3, code);
        assert!(third([1, 0]).is_ok() && third([2, 0]).is_err() && third([1, 1]).is_err());
        // play-offs (Scotland's only in 1999), groups, and an upper league that cannot change its side
        for (upper, lower, year) in [("sco_prm", "sco_first", 1999), ("eng_prm", "eng_first", 2001), ("hol_prm", "hol_first", 2001), ("tur_first", "tur_second", 2001)] {
            assert!(goes(upper, 2, lower, 2, year).is_err(), "{}", upper);
        }
    }
}
