//! The discipline of the ruling bodies from the hub (docs/COMPETITION_FILES.md, section 8.4). A body whose card
//! rules the player's files change is judged by its rule (`cm0102_central::discipline`) in place of its own routines: the
//! cards of each match, the warning that one more booking bans and the new season. Every other body keeps its routines, and
//! `CM_CENTRAL_CHECK=1` compares them with the original library's rules at every verdict.
use super::central_store::{announce, any, comp_ids, edited, file, generation, nations, WORLD};
use super::*;
use cm0102_central::discipline::{body_of, edited_rules, library_bodies, of_a_stage, Cards, Count, MatchDay, NewSeason, Rule, Start, OWN_BODIES};
use cm0102_central::json::Json;
use cm0102_central::season::stage_at;
use core::sync::atomic::{AtomicPtr, AtomicU64, Ordering::{Acquire, Release}};
use std::sync::{Mutex, OnceLock};

/// A player's entry in a body (`ruling_body_entry`).
type Entry = [u8; 0xe];

struct Table {
    generation: u32,
    rules: Vec<(u8, Rule)>,
    stages: Vec<StageRule>,
}

/// The rule of a stage with a table of bans of its own (`bookings`): the competition, the item of its `stages` and the body.
struct StageRule {
    comp: &'static str,
    item: u32,
    set: u8,
    rule: Rule,
}

/// The rules the career's files change, by the body's rule set. The match threads read them without a lock: the table is
/// built once for each change of the files, and an old one is never freed, since a thread may still be on it (one small
/// table per career).
fn rules() -> &'static [(u8, Rule)] {
    &table().rules
}

fn table() -> &'static Table {
    static TABLE: AtomicPtr<Table> = AtomicPtr::new(core::ptr::null_mut());
    static BUILD: Mutex<()> = Mutex::new(());
    let now = generation();
    let built = || unsafe { TABLE.load(Acquire).as_ref() }.filter(|t| t.generation == now);
    if let Some(t) = built() {
        return t;
    }
    let _one = BUILD.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(t) = built() {
        return t;
    }
    let files: Vec<_> = if any() {
        nations().into_iter().chain(file(WORLD).map(|f| (WORLD, f))).filter(|(k, _)| edited(k)).chain(on_their_own()).collect()
    } else {
        Vec::new()
    };
    let (rules, said) = edited_rules(&files.iter().map(|(k, f)| (*k, &**f)).collect::<Vec<_>>(), &comp_ids());
    said.into_iter().for_each(announce);
    let t = Box::into_raw(Box::new(Table { generation: now, rules, stages: of_the_stages() }));
    TABLE.store(t, Release);
    unsafe { &*t }
}

/// The rules of the stages with bans of their own, of the competitions the career's files change.
fn of_the_stages() -> Vec<StageRule> {
    let mut out = Vec::new();
    for (comp, doc) in comp_ids().into_iter().filter(|k| any() && edited(k)).filter_map(|k| Some((k, file(k)?))) {
        for (item, table) in doc.get("stages").arr().iter().enumerate().map(|(item, s)| (item, s.get("bookings"))).filter(|(_, table)| !table.is_null()) {
            let bodies: Vec<_> = nations().into_iter().chain(file(WORLD).map(|f| (WORLD, f))).collect();
            let rule = body_of(&doc, bodies.iter().map(|(_, f)| &**f)).ok_or_else(|| "no ruling body".to_string()).and_then(|body| Ok((body.get("rule_set").int().unwrap_or(-1) as u8, of_a_stage(&body, table, &comp_ids())?)));
            match rule {
                Ok((set, rule)) => {
                    announce(format!("central: {}: stage item {} has bans of its own in body {}: {}", comp, item, set, table.text().split_whitespace().collect::<Vec<_>>().join(" ")));
                    out.push(StageRule { comp, item: item as u32, set, rule });
                }
                Err(why) => announce(format!("central: {}: stages.{}.bookings: {}: the body's rule holds", comp, item, why)),
            }
        }
    }
    out
}

/// The rule of the stage of a competition a body judges a match in, or warns about (`number`: the stage in the game's object, -1 the
/// competition's own), when it has bans of its own.
unsafe fn stage_rule(this: u32, row: u32, year: i32, number: i32) -> Option<&'static StageRule> {
    let stages = &table().stages;
    let id = if stages.is_empty() { None } else { central::hub_id_of(row) }?;
    let set = read_u8(this + ruling_body::RULE_SET_INDEX);
    let of_comp = || stages.iter().filter(|s| s.comp == id && s.set == set);
    of_comp().next()?;
    let play = central_play::Play::of(club_comp_record(row as u32), year)?;
    let number = play.season.number(number)?;
    let item = [true, false].iter().find_map(|table| stage_at(&play.file, number, *table))?.0;
    of_comp().find(|s| s.item == (item as u32))
}

/// The same for the stage a competition is in now.
unsafe fn stage_rule_now(this: u32, competition: u32) -> Option<&'static StageRule> {
    let comp = if competition == 0 || table().stages.is_empty() { 0 } else { central_stages::comp_object(read_u32(competition)) };
    if comp == 0 {
        return None;
    }
    stage_rule(this, read_u32(competition), League(comp).year() as i32, League(comp).current_stage() as i32)
}

/// The body's rule when the player's files change it; `None`: its own routines hold.
unsafe fn rule_of(this: u32) -> Option<&'static Rule> {
    let set = read_u8(this + ruling_body::RULE_SET_INDEX);
    rules().iter().find(|r| r.0 == set).map(|r| &r.1)
}

/// Whether the body's edited rule reads the players without a card too; `None` without an edited rule.
pub(crate) unsafe fn every_player(this: u32) -> Option<bool> {
    rule_of(this).map(|r| r.every_player())
}

/// The verdict on one player's match: the body's edited rule's, or its own routine's (`routine`, on the same `entry`).
pub(crate) unsafe fn verdict(this: u32, row: MatchRecordRow, fixture: u32, entry: u32, routine: impl FnOnce() -> CardVerdict) -> CardVerdict {
    let game = Fixture(fixture);
    let of_stage = stage_rule(this, game.comp_id() as u32, game.season_year() as i32, game.stage_index() as i8 as i32);
    if let Some(rule) = of_stage.map(|s| &s.rule).or_else(|| rule_of(this)) {
        let v = verdict_by(rule, this, row, fixture, entry, |points| scotland_cup_red_league_ban(row, fixture, points));
        match of_stage {
            Some(stage) => tell_stage_ban(stage, row, entry, &v),
            None => tell_ban(this, row, entry, &v),
        }
        return v;
    }
    let before = *(entry as *const Entry);
    let v = routine();
    if central_check::on() {
        check(this, row, fixture, before, *(entry as *const Entry), &v);
    }
    v
}

/// Logs the 1st, the 2nd, the 4th, the 8th... ban of the stages with a table of their own (a player sent off has the body's).
unsafe fn tell_stage_ban(stage: &StageRule, row: MatchRecordRow, entry: u32, v: &CardVerdict) {
    static BANS: AtomicU32 = AtomicU32::new(0);
    let Some(ban) = v.ban.as_ref().filter(|_| row.red_card() == 0) else { return };
    let n = BANS.fetch_add(1, Relaxed) + 1;
    if n.is_power_of_two() || central_check::on() {
        linha(&format!("central: discipline: ban {} by the bookings of a stage: {} (item {}): player {}, {} matches, {} yellow cards so far", n, stage.comp, stage.item, row.staff_id(), ban.matches,
            read_u8(entry + ruling_body_entry::YELLOW_CARDS)));
    }
}

/// Logs the 1st, the 2nd, the 4th, the 8th... ban of each body of the hub's own, with the cards that gave it.
unsafe fn tell_ban(this: u32, row: MatchRecordRow, entry: u32, v: &CardVerdict) {
    static BANS: [AtomicU32; 0x80] = [const { AtomicU32::new(0) }; 0x80];
    let set = read_u8(this + ruling_body::RULE_SET_INDEX);
    if (set as i64) < OWN_BODIES {
        return;
    }
    if let Some(b) = &v.ban {
        let n = BANS[(set as u32 & 0x7f) as usize].fetch_add(1, Relaxed) + 1;
        if n.is_power_of_two() {
            linha(&format!("central: discipline: ban {} by body {} ({}): player {}, {} matches, {} yellow cards in the season{}", n, set, competition_of(set).unwrap_or("a nation's"), row.staff_id(), b.matches,
                read_u8(entry + ruling_body_entry::YELLOW_CARDS), if row.red_card() != 0 { ", sent off" } else { "" }));
        }
    }
}

/// What the edited rule of a league body makes of the points a cup's red card puts on a player's entry there: his ban as its
/// matches (0: none), the number of its text and its start; `None` without an edited rule, with the entry as it was.
pub(crate) unsafe fn league_points_ban(league: u32, entry: u32, points: u16, fixture: u32) -> Option<(u8, u16, [u8; 8])> {
    let rule = rule_of(league)?;
    let mut count = count_of(entry);
    let ban = rule.red_card_points(points as i32, &match_day(fixture), &mut count);
    write_count(entry, &count);
    Some(ban.map_or((0, 0, [0; 8]), |b| (b.matches as u8, b.amount as u16, first_day(rule, league, b.start))))
}

/// Whether one more booking bans the player of `entry` (0: no) and for how many matches, by the body's edited rule or its own
/// routine. `competition` is the address of the competition record asked about, or 0.
pub(crate) unsafe fn one_booking_from_ban(this: u32, entry: u32, matches: u32, days: u32, competition: u32) -> u32 {
    match stage_rule_now(this, competition as u32).map(|s| &s.rule).or_else(|| rule_of(this)) {
        Some(rule) => one_booking(rule, entry, matches, days, competition),
        None => warning_routine(this)(this, entry, matches, days, competition),
    }
}

/// The new season of a body, once for each of its competitions that starts again: what its edited rule does with the counts, or
/// its own routine (vtable slot 0).
pub(crate) unsafe fn new_season(this: u32) {
    let before = read_i32(this + ruling_body::ENTRY_COUNT);
    let run = |at: u32| core::mem::transmute::<usize, unsafe extern "thiscall" fn(u32)>(at as usize)(this);
    match rule_of(this) {
        None => run(read_usize(read_usize(this))),
        Some(r) if matches!(r.new_season, NewSeason::Clear | NewSeason::Keep) => run(new_season_routine(r.new_season)),
        Some(r) => for k in 0..read_i32(this + ruling_body::ENTRY_COUNT).max(0) as u32 {
            let e = read_usize(this + ruling_body::ENTRIES) + k * 0xe;
            let mut count = count_of(e);
            r.start_season(&mut count, read_u16(G_CURRENT_DATE_YEAR) as i32);
            write_count(e, &count);
        },
    }
    if by_list(this) && central_check::on() {
        linha(&format!("central check: discipline: the new season of {} on day {} of {}: {} players before it, {} after", competition_of(read_u8(this + ruling_body::RULE_SET_INDEX)).unwrap_or("?"),
            read_i16(G_CURRENT_DATE), read_u16(G_CURRENT_DATE_YEAR), before, read_i32(this + ruling_body::ENTRY_COUNT)));
    }
}

// ---------- the bodies of the hub's own ----------

/// How many places the table of bodies has in this career: the game's 43, or every one a rule set can name when the career
/// has bodies of the hub's own.
static PLACES: AtomicU32 = AtomicU32::new(RULE_SETS.len() as u32);

pub(crate) fn places() -> u32 {
    PLACES.load(Relaxed)
}

/// Whether this career has the body of a rule set (a nation's is there only when its league is in the game).
pub(crate) unsafe fn held(set: u8) -> bool {
    (set as u32) < places() && ruling_body_of_rule(read_usize(G_DISCIPLINE), set) != 0
}

/// The competitions whose cards count in them alone, with their files.
fn on_their_own() -> impl Iterator<Item = (&'static str, std::sync::Arc<Json>)> {
    comp_ids().into_iter().filter(|k| edited(k)).filter_map(|k| Some((k, file(k)?))).filter(|(_, f)| f.at("discipline.rule_set").int().is_some())
}

/// The competition a body is of, when its cards count in it alone.
fn competition_of(set: u8) -> Option<&'static str> {
    on_their_own().find(|(_, f)| f.at("discipline.rule_set").int() == Some(set as i64)).map(|(k, _)| k)
}

/// The place in the players' records of the body of a competition whose cards count in it alone: none of the four, which the
/// bodies of the league, the cups, the continent and the world take, and where another one would lose their cards. It looks for a
/// player in its own list.
const NO_PLACE: u8 = 4;

pub(crate) unsafe fn by_list(this: u32) -> bool {
    read_u8(this + ruling_body::RECORD_SLOT) == NO_PLACE
}

/// The place of a player in the list of such a body; -1 when he is not in it.
/// ponytail: from the first to the last, some thousands at most; an index by person if a list ever grows.
pub(crate) unsafe fn place_in_list(this: u32, id: u32) -> i32 {
    let entries = read_usize(this + ruling_body::ENTRIES);
    let count = if entries == 0 { 0 } else { read_i32(this + ruling_body::ENTRY_COUNT) };
    (0..count).find(|k| read_u32(entries + *k as u32 * 0xe + ruling_body_entry::PERSON_ID) == id).unwrap_or(-1)
}

/// The rule sets of such bodies in this career.
pub(crate) unsafe fn own_sets() -> impl Iterator<Item = u32> {
    (OWN_BODIES as u32..places() as u32).filter(|set| held(*set as u8) && by_list(ruling_body_of_rule(read_usize(G_DISCIPLINE), *set as u8)))
}

/// A player's entries in such bodies, each with its body: his record does not know of them.
pub(crate) unsafe fn own_entries(id: u32) -> Vec<(u32, u32)> {
    own_sets().map(|set| ruling_body_of_rule(read_usize(G_DISCIPLINE), set as u8)).filter_map(|body| {
        let k = place_in_list(body, id);
        (k != -1).then(|| (body, ruling_body_entry_at(body, k)))
    }).collect()
}

/// Takes a player and his bans out of such bodies: of all, or of the ones that do not cover his new club.
pub(crate) unsafe fn leave_own_bodies(discipline: u32, id: u32, club: Option<Club>) {
    for (body, entry) in own_entries(id) {
        if club.is_none_or(|club| !ruling_body_covers_club(body, club)) {
            release_entry_ban(discipline, id, entry);
            write_u32(entry + ruling_body_entry::PERSON_ID, u32::MAX);
        }
    }
}

/// The new season of the body of a competition that starts again by itself, when it is of that competition alone.
pub(crate) unsafe fn own_season(comp: u32) {
    let set = League(comp).discipline_rule();
    if set != discipline_rule::NONE && held(set) {
        let body = ruling_body_of_rule(read_usize(G_DISCIPLINE), set);
        if by_list(body) {
            new_season(body);
        }
    }
}

/// The bookings of the players of some clubs, or of everyone (`None`: in a competition of national teams), start again in the body of
/// a competition (`wipe_bookings`), as the game does before the last eight of the Champions League. The bans stay.
pub(crate) unsafe fn wipe(comp: League, clubs: Option<&[u32]>) {
    let set = comp.discipline_rule();
    if set == discipline_rule::NONE || !held(set) {
        return;
    }
    let body = ruling_body_of_rule(read_usize(G_DISCIPLINE), set);
    let Some(rule) = rule_of(body).or_else(|| library(set).map(|l| &l.1)) else { return };
    for entry in (0..read_i32(body + ruling_body::ENTRY_COUNT)).map(|k| ruling_body_entry_at(body, k)) {
        let id = read_i32(entry + ruling_body_entry::PERSON_ID);
        if id != -1 && clubs.is_none_or(|clubs| clubs.contains(&read_usize(staff_at(id as i32).addr() + staff::CLUB_JOB))) {
            let mut count = count_of(entry);
            rule.wipe(&mut count);
            write_count(entry, &count);
        }
    }
}

/// With `CM_CENTRAL_CHECK=1`, before the bans of a match are served: whoever played in a competition banned in it by its own cards is
/// wrong; whoever was banned in another one's alone is told of, the 1st, the 2nd, the 4th... of them.
pub(crate) unsafe fn check_played(this: u32, fixture: Fixture, record: u32) {
    static ELSEWHERE: AtomicU32 = AtomicU32::new(0);
    let Some(here) = central::hub_id_of(fixture.comp_id() as u32).filter(|_| central_check::on()) else { return };
    let name = |body: u32| competition_of(read_u8(body + ruling_body::RULE_SET_INDEX)).unwrap_or("?");
    for (side, k) in (0..2).flat_map(|side| (0..20).map(move |k| (side, k))) {
        let row = MatchRecordRow(record + side * 0x625 + match_record::ROW_STAFF_ID + k * 0x49);
        let id = row.staff_id();
        if id < 0 || id >= read_i32(G_STAFF_COUNT) || k > 10 && row.minute_on() as u8 == 0xff {
            continue;
        }
        for (body, _) in own_entries(id as u32).into_iter().filter(|(body, _)| is_player_banned(*body, staff_at(id as i32).addr(), 0, 1, 0) != 0) {
            if body == this {
                announce(format!("central invariant: discipline: player {} played in {} banned in it", id, here));
                continue;
            }
            let n = ELSEWHERE.fetch_add(1, Relaxed) + 1;
            if n.is_power_of_two() {
                linha(&format!("central check: discipline: player {} played in {} on day {} of {}, banned in {} alone ({} so far)", id, here, fixture.day(), fixture.year(), name(body), n));
            }
        }
    }
}

/// With `CM_CENTRAL_CHECK=1`, what a save has of such bodies: the line of the save and the one of the load are the same.
pub(crate) unsafe fn tell_lists(when: &str, table: u32) {
    if !central_check::on() {
        return;
    }
    let of = |set: u32| {
        let body = Some(read_usize(table + 4 * set)).filter(|b| *b != 0 && by_list(*b))?;
        let count = read_i32(body + ruling_body::ENTRY_COUNT).max(0);
        let entries = || (0..count).map(move |k| ruling_body_entry_at(body, k));
        let bytes = entries().flat_map(|e| (0..0xe).map(move |k| read_u8(e + k)));
        let sum = bytes.fold(0u32, |sum, b| sum.rotate_left(5) ^ b as u32);
        Some(format!("{} has {} players, {} with a ban, {:08x}", set, count, entries().filter(|e| read_i16(e + ruling_body_entry::BAN_INDEX) != -1).count(), sum))
    };
    linha(&format!("central check: discipline {}: {}", when, (OWN_BODIES as u32..places()).filter_map(of).collect::<Vec<_>>().join("; ")));
}

/// With `CM_CENTRAL_CHECK=1`, each day: a player is once in the list of such a body, and his ban is one in force, of that body and of
/// nobody else.
pub(crate) unsafe fn check_lists() {
    let d = read_usize(G_DISCIPLINE);
    let mut bans = std::collections::BTreeSet::new();
    for set in own_sets() {
        let body = ruling_body_of_rule(d, set as u8);
        let mut players = std::collections::BTreeSet::new();
        for e in (0..read_i32(body + ruling_body::ENTRY_COUNT)).map(|k| ruling_body_entry_at(body, k)).filter(|e| read_i32(e + ruling_body_entry::PERSON_ID) != -1) {
            let (id, index) = (read_i32(e + ruling_body_entry::PERSON_ID), read_i16(e + ruling_body_entry::BAN_INDEX));
            let ban = read_usize(d + discipline_fields::BANS) + index.max(0) as u32 * 20;
            let mut held = || (0..read_i16(d + discipline_fields::BAN_COUNT)).contains(&index) && (read_u8(ban) != 0xff || read_i16(ban + ban_record::DAYS) != -1)
                && (0..4).any(|k| read_u8(ban + ban_record::RULES + k) == set as u8) && bans.insert(index);
            if !players.insert(id) || index != -1 && !held() {
                announce(format!("central invariant: discipline: player {} of body {} is in its list twice or has a ban ({}) that is not his", id, set, index));
            }
        }
    }
}

/// The bodies of the hub's own this career has (`cm0102_central::discipline::number_bodies`), in the order of their rule
/// sets, each with the row of its nation and the one of its continent (-1 for none): of the nations whose league is in the game, as the
/// original's, and of the competitions whose cards count in them alone, those of a continent or of the world always.
unsafe fn own_bodies() -> Vec<(RulingBodyClass, u32, u32)> {
    let own = || rules().iter().filter(|r| r.0 as i64 >= OWN_BODIES);
    let mut out = Vec::new();
    for (key, file) in nations().into_iter().filter(|_| own().next().is_some()) {
        let Some(row) = central::nation_row(&key["nation:".len()..]) else { continue };
        let nation = Nation(read_usize(G_NATION_TABLE) + row as u32 * nation::SIZE);
        if nation.league_selected() == 0 {
            continue;
        }
        // the nation's bodies: the rule set and the place in the players' records, the league's or the cups'
        let bodies: Vec<(u8, u8)> = file.get("discipline").arr().iter().filter_map(|b| {
            let of_cups = matches!(b.get("slot").str().or(b.get("id").str()), Some("cup" | "regional"));
            Some((b.get("rule_set").int()? as u8, of_cups as u8))
        }).collect();
        let first = |place: u8| bodies.iter().find(|b| b.1 == place).map_or(0xff, |b| b.0);
        let at = nation.continent();
        let (continent, continental_rule) = [(KEY_CONTINENT_EUROPE, 1), (KEY_CONTINENT_SOUTH_AMERICA, 2), (KEY_CONTINENT_ASIA, 0x29), (KEY_CONTINENT_OCEANIA, 0x23)]
            .into_iter().find(|c| at != 0 && read_u32(c.0) == read_u32(at)).map_or((None, 0xff), |(key, rule)| (Some(key), rule));
        out.extend(own().filter_map(|(rule_set, rule)| {
            let record_slot = bodies.iter().find(|b| b.0 == *rule_set)?.1;
            Some((RulingBodyClass { vtable: own_vtable() as u32, record_slot, rule_set: *rule_set, scale: rule.scale, nation: None, continent: None,
                league_rule: first(0), cup_rule: first(1), continental_rule }, row, continent.map_or(u32::MAX, |key| read_u32(key))))
        }));
    }
    for (_, file) in on_their_own() {
        let Some((rule_set, rule)) = own().find(|r| Some(r.0 as i64) == file.at("discipline.rule_set").int()) else { continue };
        let nation = file.at("identity.nation").str();
        let row = nation.and_then(central::nation_row);
        if nation.is_some() && row.is_none_or(|row| Nation(read_usize(G_NATION_TABLE) + row as u32 * nation::SIZE).league_selected() == 0) {
            continue;
        }
        let continent = file.at("identity.confederation").str().filter(|_| row.is_none()).map_or(0, |c| central_rows::continent(c));
        out.push((RulingBodyClass { vtable: own_vtable() as u32, record_slot: NO_PLACE, rule_set: *rule_set, scale: rule.scale, nation: None, continent: None,
            league_rule: 0xff, cup_rule: 0xff, continental_rule: 0xff }, row.unwrap_or(u32::MAX), if continent == 0 { u32::MAX } else { read_u32(continent) }));
    }
    out.sort_by_key(|b| b.0.rule_set);
    out.dedup_by_key(|b| b.0.rule_set); // two nations' files with one number: one body, as the save has one list of it
    out
}

/// The size of the table of bodies of a career about to start or to load.
pub(crate) unsafe fn size_table() -> u32 {
    PLACES.store(if own_bodies().is_empty() { RULE_SETS.len() as u32 } else { 0x80 }, Relaxed);
    places() as u32
}

/// The bodies of the hub's own in their places, after the game's (`file`: the save's open item, which has them in this order).
pub(crate) unsafe fn create_own_bodies(table: u32, file: u32) {
    let file = if central_foreign::loading() { 0 } else { file }; // (another version's save has the game's alone: these begin with no cards)
    for (class, nation, continent) in own_bodies() {
        let body = exe::crt_operator_new(0x23);
        if body != 0 {
            ruling_body_class_construct(body, file, &class);
            write_u32(body + ruling_body::NATION_ID, nation);
            write_u32(body + ruling_body::CONTINENT_ID, continent);
        }
        write_usize(table + 4 * class.rule_set as u32, body);
    }
}

/// A body's routines: the ones all share, the cards by the rule of its file (as every body with an edited rule) and its name.
fn own_vtable() -> u32 {
    static TABLE: OnceLock<u32> = OnceLock::new();
    *TABLE.get_or_init(|| unsafe { central_play::vtable_with(CROATIA_RULING_BODY.vtable as u32, 8, &[(0x10, own_name as *const ())]) })
}

/// The nationality of the body's nation, as the original's bodies; the short name of the competition a body is of.
unsafe extern "thiscall" fn own_name(this: u32, out: u32, len: i32, form: u32) -> u32 {
    if by_list(this) {
        let row = competition_of(read_u8(this + ruling_body::RULE_SET_INDEX)).and_then(|id| central::row_of(id));
        let name = row.map_or(0, |row| club_comp_record(row as u32) + competition::SHORT_NAME);
        let letters = (0..if name == 0 { 0 } else { (len - 1).clamp(0, 25) as u32 }).map(|k| read_u8(name + k)).take_while(|c| *c != 0);
        letters.chain([0]).enumerate().for_each(|(k, c)| write_u8(out + (k as u32), c));
        return 1;
    }
    let nation = read_usize(G_NATION_TABLE) + read_u32(this + ruling_body::NATION_ID) as u32 * nation::SIZE;
    if len < 0x14 { 0 } else { exe::nation_get_nationality_adjective(nation, out, len as u32, form) }
}

// ---------- the rule on the engine's records ----------

/// The routine of the new season (vtable slot 0 of a body) that does this with the counts.
fn new_season_routine(counts: NewSeason) -> u32 {
    match counts {
        NewSeason::Clear => 0x7e7ed0,       // RulingBody::start_new_season
        NewSeason::Keep => 0x7df3c0,        // RbInternational's
        NewSeason::ClearPoints => 0x7e0ec0, // RbNorthernIreland's
        NewSeason::RollBans => 0x7e2980,    // RbScotlandLeague's
    }
}

/// The body's own answer to the warning (vtable slot 0x14, `is_one_booking_from_ban`).
unsafe fn warning_routine(this: u32) -> unsafe extern "thiscall" fn(u32, u32, u32, u32, u32) -> u32 {
    core::mem::transmute((read_usize(read_usize(this) + 0x14)) as usize)
}

/// The date a ban starts: by its own start, or by the rule's. Where the player left the rule's as it was, a pack that has
/// the body's bans start on the same day holds.
unsafe fn first_day(rule: &Rule, this: u32, start: Option<Start>) -> [u8; 8] {
    let set = read_u8(this + ruling_body::RULE_SET_INDEX);
    let by_pack = !rule.own_start && (set == ENGLAND_RULING_BODY.rule_set && english_ban_starts_today() || set == IRELAND_RULING_BODY.rule_set && irish_ban_starts_today());
    match start.unwrap_or(if by_pack { Start::In(0) } else { rule.starts }) {
        Start::In(days) => ban_start_in(days),
        Start::Next(weekday) => first_weekday_after_today(weekday),
        Start::FromToday(weekday) => date_moved_to_weekday(ban_start_today(), weekday),
        Start::DayOfMonth(day) => day_of_this_or_next_month(day),
    }
}

/// The counts of a player's entry.
unsafe fn count_of(entry: u32) -> Count {
    Count {
        yellows: read_u8(entry + ruling_body_entry::YELLOW_CARDS),
        reds: read_u8(entry + ruling_body_entry::RED_CARDS),
        points: read_u16(entry + ruling_body_entry::DISCIPLINE_POINTS),
        history: core::array::from_fn(|k| read_u8(entry + ruling_body_entry::RULE_HISTORY + (k as u32))),
    }
}

unsafe fn write_count(entry: u32, c: &Count) {
    write_u8(entry + ruling_body_entry::YELLOW_CARDS, c.yellows);
    write_u8(entry + ruling_body_entry::RED_CARDS, c.reds);
    write_u16(entry + ruling_body_entry::DISCIPLINE_POINTS, c.points);
    (0..3).for_each(|k| write_u8(entry + ruling_body_entry::RULE_HISTORY + k, c.history[k as usize]));
}

unsafe fn match_day(fixture: u32) -> MatchDay {
    let f = Fixture(fixture);
    MatchDay { year: f.year() as i32, day: f.day() as i16 as i32, season: f.season_year() as i32 }
}

/// `Rule::judge` on the engine's records: the counts are the entry's, the bans go out as the bodies' routines give them.
/// `league_ban` puts a red card's points on the league's count and says whether the league banned him: then the cup's ban
/// drops.
unsafe fn verdict_by(rule: &Rule, this: u32, row: MatchRecordRow, fixture: u32, entry: u32, league_ban: impl FnOnce(u16) -> bool) -> CardVerdict {
    let cards = Cards { bookings: row.yellow_cards(), red: row.red_card() != 0, offences: [row.first_card_offence(), row.second_card_offence()] };
    let mut count = count_of(entry);
    let v = rule.judge(&cards, &match_day(fixture), &mut count);
    write_count(entry, &count);
    let mut rules = [0xffu8; 4];
    rules[(read_u8(this + ruling_body::RECORD_SLOT) as u32 & 3) as usize] = read_u8(this + ruling_body::RULE_SET_INDEX);
    let mut pending = Vec::new();
    if let Some(start) = v.offence_ban {
        let mut scaled = [0u8; 8]; // the only field of the body the length reads
        scaled[ruling_body::BAN_SCALE as usize] = rule.scale;
        pending.extend(pending_points_ban(scaled.as_ptr() as u32, row, fixture, rules, || first_day(rule, this, Some(start))));
    }
    if let Some(b) = v.window_ban {
        let mut node = france_booking_node(row, fixture, rules);
        let p = node.as_mut_ptr() as u32;
        write_u8(p + ban_record::MATCHES, b.matches as u8);
        write_u16(p + ban_record::REASON_AMOUNT, b.amount as u16);
        copy_record_date(p + pending_ban::EFFECTIVE_DATE, first_day(rule, this, b.start).as_ptr() as u32);
        pending.push(node);
    }
    let by_league = v.league_points != 0 && league_ban(v.league_points as u16);
    if v.in_both {
        for (slot, set) in [read_u8(this + ruling_body::LEAGUE_RULE_SET), read_u8(this + ruling_body::CUP_RULE_SET)].into_iter().enumerate().filter(|x| x.1 != 0xff) {
            rules[slot] = set;
        }
    }
    let ban = v.ban.filter(|_| !by_league).map(|b| ImmediateBan { matches: b.matches as u8, reason: b.reason, amount: b.amount as i16, rules, start: first_day(rule, this, b.start) });
    CardVerdict { pending, ban }
}

/// Today for a warning, with the season of the competition of the record `competition`; today's year without one.
unsafe fn today(competition: u32) -> MatchDay {
    let year = read_u16(G_CURRENT_DATE_YEAR) as i32;
    let object = League(if competition != 0 { comp_object_of_record(competition) } else { 0 });
    MatchDay { year, day: read_i16(G_CURRENT_DATE) as i32, season: if object.is_null() { year } else { object.year() as i32 } }
}

/// `Rule::one_booking` on a player's entry, with the outputs of the bodies' routines: the matches, and no days.
unsafe fn one_booking(rule: &Rule, entry: u32, matches: u32, days: u32, competition: u32) -> u32 {
    let comp = || (competition != 0).then(|| central::hub_id_of(read_u32(competition as u32))).flatten();
    let said = rule.one_booking(&count_of(entry), &today(competition as u32), comp);
    one_booking_outputs(matches, days);
    if let (Some(m), true) = (said, matches != 0) {
        write_u8(matches, m as u8);
    }
    said.is_some() as u32
}

// ---------- the original library against the routines (`CM_CENTRAL_CHECK`) ----------

/// The original library's body of a rule set, with its rule.
fn library(set: u8) -> Option<&'static (Json, Rule)> {
    static BODIES: OnceLock<Vec<(Json, Rule)>> = OnceLock::new();
    let read = || {
        let comps = comp_ids();
        library_bodies().into_iter().filter_map(|(_, b)| Rule::read(&b, &comps).ok().map(|r| (b, r))).collect()
    };
    BODIES.get_or_init(read).iter().find(|(b, _)| b.get("rule_set").int() == Some(set as i64))
}

/// Logs what a body does otherwise than the library says, the first time.
fn tell(set: u8, what: Option<String>) {
    static TOLD: AtomicU64 = AtomicU64::new(0);
    let bit = 1 << (set & 63);
    if let Some(what) = what.filter(|_| TOLD.fetch_or(bit, Relaxed) & bit == 0) {
        announce(format!("central check: discipline {}: {}", library(set).and_then(|(b, _)| b.get("name").str()).unwrap_or("?"), what));
    }
}

/// The game's bodies against the library's (on the first day of the check).
pub(crate) unsafe fn check_bodies() {
    for set in 0..43 {
        let this = ruling_body_of_rule(read_usize(G_DISCIPLINE), set);
        if this != 0 {
            tell(set, library(set).map_or(Some(format!("no rule set {} in the library", set)), |(b, r)| body_differs(b, r, this)));
        }
    }
}

/// The verdict of a body's routine against the library's rule, then the warning on the entry the routine left.
unsafe fn check(this: u32, row: MatchRecordRow, fixture: u32, before: Entry, after: Entry, theirs: &CardVerdict) {
    static CHECKED: AtomicU32 = AtomicU32::new(0);
    let set = read_u8(this + ruling_body::RULE_SET_INDEX);
    let Some((_, rule)) = library(set) else { return };
    tell(set, verdict_differs(rule, this, row, fixture, before, after, theirs));
    tell(set, warning_differs(rule, this, after, Fixture(fixture).competition().addr() as u32));
    let n = CHECKED.fetch_add(1, Relaxed) + 1;
    if n.is_power_of_two() {
        linha(&format!("central check: discipline: {} verdicts", n));
    }
}

/// What a body of a file says otherwise than the game's: its scale, its record, the rule sets of its area and the routine of its
/// new season.
unsafe fn body_differs(file: &Json, rule: &Rule, this: u32) -> Option<String> {
    let slot = ["league", "cup", "continental", "world"].iter().position(|s| file.get("slot").str() == Some(s)).map(|k| k as u8);
    let area = ["league", "cup", "continental"].map(|k| file.get("rules").get(k).int().map(|n| n as u8));
    let ours = (rule.scale, slot, area, new_season_routine(rule.new_season));
    let area = [ruling_body::LEAGUE_RULE_SET, ruling_body::CUP_RULE_SET, ruling_body::CONTINENTAL_RULE_SET].map(|k| Some(read_u8(this + k)));
    let theirs = (read_u8(this + ruling_body::BAN_SCALE), Some(read_u8(this + ruling_body::RECORD_SLOT)), area, read_usize(read_usize(this)));
    (ours != theirs).then(|| format!("scale, slot, rules and new season {:x?} in the library, {:x?} in the game", ours, theirs))
}

/// What the rule says otherwise than the body's routine on one verdict: `before` and `after` are the player's entry, `theirs`
/// the routine's verdict (without a ban when the league took over the cup's red card).
unsafe fn verdict_differs(rule: &Rule, this: u32, row: MatchRecordRow, fixture: u32, before: Entry, after: Entry, theirs: &CardVerdict) -> Option<String> {
    let mut entry = before;
    let ours = verdict_by(rule, this, row, fixture, entry.as_mut_ptr() as u32, |_| theirs.ban.is_none());
    (ours != *theirs || entry != after).then(|| {
        format!("{} bookings, red {}, offences {} {}, {:?}, entry {:x?}: the rule {:x?} and entry {:x?}, the game {:x?} and entry {:x?}", row.yellow_cards(), row.red_card(),
            row.first_card_offence(), row.second_card_offence(), match_day(fixture), before, ours, entry, theirs, after)
    })
}

/// What the rule says otherwise than the body's routine on the warning, for a player's entry and a competition record.
unsafe fn warning_differs(rule: &Rule, this: u32, entry: Entry, competition: u32) -> Option<String> {
    let e = entry.as_ptr() as u32;
    let answer = |ask: &dyn Fn(u32, u32) -> u32| {
        let mut out = [0x55u8; 2];
        let p = out.as_mut_ptr() as u32;
        (ask(p, p + 1) != 0).then_some(out)
    };
    let ours = answer(&|m, d| one_booking(rule, e, m, d, competition));
    let theirs = answer(&|m, d| warning_routine(this)(this, e, m, d, competition));
    (ours != theirs).then(|| format!("the warning on entry {:x?}, day {}: the rule {:x?}, the game {:x?}", entry, read_i16(G_CURRENT_DATE), ours, theirs))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use cm0102_central::discipline::{MOST_AMOUNT, MOST_MATCHES};
    use cm0102_central::json::object;
    use cm0102_central::rounds;
    use std::os::windows::{io::AsRawHandle, process::CommandExt};

    /// The bodies by their rule set.
    const BODIES: [&RulingBodyClass; 43] = [
        &INTERNATIONAL_RULING_BODY, &EUROPE_RULING_BODY, &SOUTH_AMERICA_RULING_BODY, &ARGENTINA_RULING_BODY, &BELGIUM_LEAGUE_RULING_BODY,
        &BELGIUM_CUP_RULING_BODY, &BRAZIL_NATIONAL_RULING_BODY, &BRAZIL_REGIONAL_RULING_BODY, &DENMARK_RULING_BODY, &ENGLAND_RULING_BODY,
        &FINLAND_LEAGUE_RULING_BODY, &FINLAND_CUP_RULING_BODY, &FRANCE_RULING_BODY, &GERMANY_LEAGUE_RULING_BODY, &GERMANY_CUP_RULING_BODY,
        &HOLLAND_RULING_BODY, &IRELAND_RULING_BODY, &ITALY_LEAGUE_RULING_BODY, &ITALY_CUP_RULING_BODY, &JAPAN_LEAGUE_RULING_BODY,
        &JAPAN_CUP_RULING_BODY, &NORWAY_LEAGUE_RULING_BODY, &NORWAY_CUP_RULING_BODY, &PORTUGAL_RULING_BODY, &SCOTLAND_LEAGUE_RULING_BODY,
        &SCOTLAND_CUP_RULING_BODY, &SPAIN_LEAGUE_RULING_BODY, &SPAIN_CUP_RULING_BODY, &SWEDEN_LEAGUE_RULING_BODY, &SWEDEN_CUP_RULING_BODY,
        &USA_RULING_BODY, &POLAND_RULING_BODY, &GREECE_RULING_BODY, &CROATIA_RULING_BODY, &AUSTRALIA_RULING_BODY, &OCEANIA_RULING_BODY,
        &NORTHERN_IRELAND_RULING_BODY, &TURKEY_LEAGUE_RULING_BODY, &TURKEY_CUP_RULING_BODY, &RUSSIA_RULING_BODY, &WALES_RULING_BODY,
        &ASIA_RULING_BODY, &KOREA_RULING_BODY,
    ];

    /// The body's own verdict; `league_ban` answers for the Scottish league.
    unsafe fn routine(this: u32, row: MatchRecordRow, fixture: u32, e: u32, league_ban: impl FnOnce() -> bool) -> CardVerdict {
        let raw = row.addr();
        match read_u8(this + ruling_body::RULE_SET_INDEX) {
            0 => international_card_verdict(row, e),
            1 => europe_card_verdict(row, e),
            2 => south_america_card_verdict(row, e),
            3 => argentina_card_verdict(row, e),
            4 => belgium_league_card_verdict(this, row, fixture, e),
            5 => belgium_cup_card_verdict(this, row, fixture, e),
            6 => brazil_national_card_verdict(this, raw, fixture, e),
            7 => brazil_regional_card_verdict(this, raw, fixture, e),
            8 => denmark_card_verdict(this, row, fixture, e),
            9 => england_card_verdict(row, Fixture(fixture), e),
            10 => finland_league_card_verdict(this, raw, fixture, e),
            11 => finland_cup_card_verdict(this, raw, fixture, e),
            12 => france_card_verdict(this, row, fixture, e),
            13 => germany_league_card_verdict(this, raw, fixture, e),
            14 => germany_cup_card_verdict(this, raw, fixture, e),
            15 => holland_card_verdict(this, row, fixture, e),
            16 => ireland_card_verdict(this, row, fixture, e),
            17 => italy_league_card_verdict(this, row, fixture, e),
            18 => italy_cup_card_verdict(this, row, fixture, e),
            19 => japan_league_card_verdict(raw, e),
            20 => japan_cup_card_verdict(raw, e),
            21 => norway_league_card_verdict(row, e),
            22 => norway_cup_card_verdict(row, e),
            23 => portugal_card_verdict(this, row, fixture, e),
            24 => scotland_league_card_verdict(row, e),
            25 => scotland_cup_card_verdict(row, e, league_ban),
            26 => spain_league_card_verdict(this, row, fixture, e),
            27 => spain_cup_card_verdict(this, row, fixture, e),
            28 => sweden_card_verdict(this, row, fixture, e, &SWEDEN_LEAGUE_RULING_BODY, false),
            29 => sweden_cup_card_verdict(this, row, fixture, e),
            30 => usa_card_verdict(row, e),
            31 => poland_card_verdict(this, row, fixture, e),
            32 => greece_card_verdict(this, row, fixture, e),
            33 => croatia_card_verdict(this, row, fixture, e),
            34 => australia_card_verdict(row, e),
            35 => oceania_card_verdict(row, e),
            36 => northern_ireland_card_verdict(row, e),
            37 => turkey_league_card_verdict(this, row, fixture, e),
            38 => turkey_cup_card_verdict(this, row, fixture, e),
            39 => russia_card_verdict(this, row, fixture, e),
            40 => wales_card_verdict(this, row, fixture, e),
            41 => asia_card_verdict(row, e),
            _ => korea_card_verdict(this, row, fixture, e),
        }
    }

    /// The object of a body, by its class: the game's fields, then a vtable with its routines of the new season and of the
    /// warning (several bodies share one).
    fn object_of(set: u32) -> Vec<u32> {
        let class = BODIES[set as usize];
        let warning: unsafe extern "thiscall" fn(u32, u32, u32, u32, u32) -> u32 = match set {
            0 | 2 | 20 | 41 => rb_japan_cup_is_one_booking_from_ban,
            3 | 13 | 14 | 26 | 40 => rb_wales_is_one_booking_from_ban,
            8 => rb_denmark_is_one_booking_from_ban,
            9 => rb_england_is_one_booking_from_ban,
            12 => rb_france_is_one_booking_from_ban,
            15 => rb_holland_is_one_booking_from_ban,
            16 => rb_ireland_is_one_booking_from_ban,
            17 => rb_italy_league_is_one_booking_from_ban,
            18 | 27 => rb_italy_cup_is_one_booking_from_ban,
            21 => rb_norway_league_is_one_booking_from_ban,
            22 => rb_norway_cup_is_one_booking_from_ban,
            23 => rb_portugal_is_one_booking_from_ban,
            24 => rb_scotland_league_is_one_booking_from_ban,
            25 => rb_scotland_cup_is_one_booking_from_ban,
            28 | 29 => rb_sweden_league_is_one_booking_from_ban,
            30 => rb_usa_is_one_booking_from_ban,
            31 => rb_poland_is_one_booking_from_ban,
            34 => rb_australia_is_one_booking_from_ban,
            36 => rb_northern_ireland_is_one_booking_from_ban,
            37 | 38 => rb_turkey_league_is_one_booking_from_ban,
            39 => rb_russia_is_one_booking_from_ban,
            42 => rb_korea_is_one_booking_from_ban,
            _ => rb_greece_is_one_booking_from_ban,
        };
        let mut object = vec![0u32; 0x20];
        let this = object.as_mut_ptr() as u32;
        object[0] = this + 0x40;
        object[0x10] = new_season_routine(match set { 0 => NewSeason::Keep, 24 => NewSeason::RollBans, 36 => NewSeason::ClearPoints, _ => NewSeason::Clear });
        object[0x15] = warning as u32;
        for (at, v) in [(ruling_body::RECORD_SLOT, class.record_slot), (ruling_body::RULE_SET_INDEX, class.rule_set), (ruling_body::BAN_SCALE, class.scale),
                        (ruling_body::LEAGUE_RULE_SET, class.league_rule), (ruling_body::CUP_RULE_SET, class.cup_rule), (ruling_body::CONTINENTAL_RULE_SET, class.continental_rule)] {
            unsafe { write_u8(this + at, v) };
        }
        object
    }

    #[test]
    fn the_library_describes_the_bodies_of_the_code() {
        assert_eq!(library_bodies().len(), BODIES.len());
        for (set, class) in BODIES.iter().enumerate() {
            assert_eq!(class.rule_set as u32, set as u32);
            let (file, rule) = library(set as u8).unwrap();
            assert_eq!(unsafe { body_differs(file, rule, object_of(set as u32).as_ptr() as u32) }, None);
            assert_eq!(rule.every_player(), matches!(set, 12 | 16), "{}", set); // those whose slot 8 is `run_entry_card_rules`
        }
    }

    /// The points of the Scottish cup's red card on the league's count: the league's rule against its routine.
    #[test]
    fn the_cup_red_card_counts_in_the_league() {
        let (_, rule) = library(24).unwrap();
        for (past, season, points) in (0..=0x3f).flat_map(|p| (0..=7).flat_map(move |s| (0..=40).map(move |n| (p, s, n)))) {
            let mut count = Count { yellows: 1, reds: 1, points, history: [past, season, 0] };
            let mut entry: Entry = [0; 0xe];
            let e = entry.as_mut_ptr() as u32;
            let theirs = unsafe {
                write_count(e, &Count { points: points + 12, ..count });
                let (matches, amount) = scotland_points_bans(e);
                ((matches != 0).then_some((matches as i32, 0, amount as i32, Some(Start::In(0)))), count_of(e))
            };
            let ban = rule.red_card_points(12, &MatchDay { year: 2001, day: 300, season: 2001 }, &mut count);
            assert_eq!((ban.map(|b| (b.matches, b.reason, b.amount, b.start)), count), theirs);
        }
    }

    /// The regions of the exe the routines below use: the routines of the dates, of the discipline, of the lists, of the bodies
    /// and of the CRT, the currency (asked for when other files come into force), the days before each month, the keys, the
    /// competitions' objects and today with the statics of the dates.
    const REGIONS: [u32; 12] = [0x410000, 0x540000, 0x550000, 0x680000, 0x7d0000, 0x7e0000, 0x940000, 0x980000, 0x9b0000, 0x9c0000, 0xad0000, 0xae0000];

    /// Runs a part of `with_the_addresses` and returns what it said. The routines call others at their fixed addresses of the
    /// exe, so it runs in a process of its own (this test's program again), with those addresses taken before its first
    /// instruction and filled with our versions of the routines.
    fn run(part: &str) -> String {
        run_at("motor::central_discipline::tests::with_the_addresses", &[], part)
    }

    /// The same for a part of an ignored test of another module, by its whole name, with more regions.
    pub(crate) fn run_at(test: &str, more: &[u32], part: &str) -> String {
        #[link(name = "ntdll")]
        extern "system" {
            fn NtResumeProcess(process: *mut core::ffi::c_void) -> i32;
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn VirtualAllocEx(process: *mut core::ffi::c_void, at: u32, size: u32, kind: u32, protection: u32) -> u32;
        }
        for _ in 0..50 {
            let mut child = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", test, "--ignored", "--nocapture"]).env("HUB_PART", part)
                .stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).creation_flags(4).spawn().unwrap(); // CREATE_SUSPENDED
            let process = child.as_raw_handle();
            if REGIONS.iter().chain(more).any(|r| unsafe { VirtualAllocEx(process, *r, 0x10000, 0x3000, 0x40) } != *r) {
                child.kill().unwrap(); // something of Windows is at one of them in this process
                child.wait().unwrap();
                continue;
            }
            assert_eq!(unsafe { NtResumeProcess(process) }, 0);
            let out = child.wait_with_output().unwrap();
            let said = String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
            assert!(out.status.success() && said.contains(&format!("{}: done", part)), "{}", said);
            return said;
        }
        panic!("the exe's addresses are taken in every process");
    }

    /// Every rule of the library against its body's routine.
    #[test]
    fn every_rule_judges_as_its_routine() {
        assert!(run("sweep").contains("43 bodies: 0 differences"));
    }

    #[test]
    fn the_new_season_does_what_the_rule_says() {
        run("new_season");
    }

    #[test]
    fn a_body_of_one_competition_keeps_its_own_list() {
        run("list");
    }

    #[test]
    fn a_player_banned_in_several_leaves_each_as_he_moves() {
        run("moves");
    }

    #[test]
    fn the_rules_follow_the_files() {
        run("files");
    }

    #[test]
    fn the_warning_knows_the_season() {
        run("warning");
    }

    /// The matches of the sweep: the cards, the counts before, the day, the year and the season.
    fn matches(set: u32, each: &mut dyn FnMut(Cards, Count, i32, i32, i32)) {
        let history = if set == 12 { [0, 0xc2, 0x3c] } else { [0x5a, 0xc3, 0x3c] }; // no booking yet in the French window
        let every_player = matches!(set, 12 | 16);
        let cards = |first: i8, second: i8, each: &mut dyn FnMut(Cards)| {
            for (bookings, red) in (0..=3).flat_map(|b| [(b, false), (b, true)]).filter(|c| every_player || c.0 > 0 || c.1) {
                each(Cards { bookings, red, offences: [first, second] });
            }
        };
        // every pair of offences with every total and every red card before
        for (first, second) in (-1..=12).flat_map(|a| (-1..=12).map(move |b| (a, b))) {
            cards(first, second, &mut |c| for total in 0..=60u8 {
                for reds in 0..=3 {
                    each(c, Count { yellows: total, reds, points: total as u16, history }, 300, 2001, 2001);
                }
            });
        }
        // every day of a leap and of three common years, for the season of its year and of the one before
        for (year, day) in [2001, 2002, 2003, 2004].iter().flat_map(|y| (0..365 + (y % 4 == 0) as i32).map(move |d| (*y, d))) {
            for offence in [-1, 10] {
                cards(offence, offence, &mut |c| for total in [1, 4, 9, 13, 14, 19] {
                    each(c, Count { yellows: total, reds: 1, points: total as u16, history }, day, year, year);
                    each(c, Count { yellows: total, reds: 1, points: total as u16, history }, day, year, year - 1);
                });
            }
        }
        // every history of the three bodies that keep one, and higher totals (from 128 on the routines read a negative
        // number, and the matches of the Scottish bans pass 255)
        let histories: Vec<[u8; 3]> = match set {
            12 => (0..0x400u32).filter(|w| w.count_ones() <= 2).map(|w| [w as u8, 0xc2 | (w >> 8 & 1) as u8, 0x3c | (w >> 9) as u8]).collect(),
            16 => (0..=0xff).map(|h| [h, 0xc3, 0x3c]).collect(),
            24 => (0..=0xff).flat_map(|h| (0xf0..=0xff).map(move |s| [h, s, 0x3c])).collect(),
            _ => vec![history],
        };
        for h in histories {
            for offence in [-1, 0, 5, 9, 12] {
                cards(offence, offence, &mut |c| for total in if set == 24 { (0..=60).step_by(5) } else { (0..=124).step_by(1) } {
                    each(c, Count { yellows: total, reds: 0, points: total as u16, history: h }, 40, 2002, 2001);
                });
            }
        }
    }

    /// Puts a routine of ours at an address of the exe.
    pub(crate) unsafe fn jump(at: u32, to: *const ()) {
        write_u8(at, 0xe9);
        write_u32(at + 1, (to as u32).wrapping_sub(at + 5) as u32);
    }

    #[test]
    #[ignore = "runs in the process that `run` prepares"]
    fn with_the_addresses() {
        let Ok(part) = std::env::var("HUB_PART") else { return };
        unsafe {
            use crate::date;
            jump(FN_DATE_OPERATOR_3D, date::copia as *const ());
            jump(FN_DATE_DATE, date::new_date as *const ());
            jump(FN_DATE_DATE_549F70, date::from_dmy as *const ());
            jump(FN_DATE_DATE_54A110, date::default_date as *const ());
            jump(FN_DATE_GET_NEAREST_WEEKDAY, date::adjust_week as *const ());
            jump(FN_DATE_GET_WEEKDAY, date::weekday as *const ());
            jump(FN_DATE_ADD_DAYS, date::mais as *const ());
            jump(FN_DATE_ADD_WEEKS, date::add_weeks as *const ());
            jump(FN_DATE_SUB_DAYS, date::menos as *const ());
            jump(FN_DATE_DAYS_SINCE, date::days_until as *const ());
            jump(FN_DATE_SET, date_set as *const ());
            jump(FN_DATE_GET_MONTH, date_get_month as *const ());
            jump(FN_DISCIPLINE_FIND_HELD_BAN, find_held_ban as *const ());
            jump(FN_DISCIPLINE_SET_SLOT, discipline_set_slot as *const ());
            jump(FN_LLIST_GET_NEXT, next_list_item as *const ());
            jump(FN_RULINGBODY_COMPACT_ENTRIES, compact_entries as *const ());
            jump(FN_RULINGBODY_FIND_OR_ADD_DISCIPLINE_ENTRY, find_or_add_discipline_entry as *const ());
            jump(FN_RULINGBODY_DETACH_BAN, detach_ban as *const ());
            jump(FN_DISCIPLINE_RELEASE_BAN, release_ban as *const ());
            jump(new_season_routine(NewSeason::Clear), ruling_body_start_new_season as *const ());
            jump(new_season_routine(NewSeason::Keep), rb_international_start_new_season as *const ());
            jump(new_season_routine(NewSeason::ClearPoints), rb_northern_ireland_start_new_season as *const ());
            jump(new_season_routine(NewSeason::RollBans), rb_scotland_league_start_new_season as *const ());
            jump(FN_CRT_REALLOC, same_block as *const ());
            [0xae2469, 0xae249e, 0xae2430, 0xae2418].iter().for_each(|guard| write_u8(*guard, 1)); // the statics of the dates are built
            for month in 0..12 {
                for (table, year) in [(DAYS_BEFORE_MONTH, 2001), (DAYS_BEFORE_MONTH_LEAP, 2004)] {
                    write_i16(table + 2 * month, (rounds::Day::new(0, month as i32 + 1, year) - rounds::Day::new(1, 1, year)) as i16);
                }
            }
            write_u32(KEY_CLUB_COMP_PORTUGUESE_SECOND_DIVISION_B, 77);
            let objects = [0u32; 79]; // the two competitions of `compare` have none: the season of a warning is today's year
            write_usize(G_COMP_OBJECT_TABLE, objects.as_ptr() as u32);
            match part.as_str() {
                "sweep" => sweep(),
                "new_season" => new_seasons(),
                "files" => files(),
                "list" => own_list(),
                "moves" => own_moves(),
                _ => season_of_a_warning(),
            }
        }
        println!("{}: done", part);
    }

    /// `realloc` for a table that already has the room.
    unsafe extern "C" fn same_block(block: u32, _size: u32) -> u32 {
        block
    }

    /// `_makepath` of a folder and a file name.
    unsafe extern "C" fn make_path(out: *mut u8, _drive: u32, folder: *const core::ffi::c_char, name: *const core::ffi::c_char, _extension: u32) {
        let text = |p| std::ffi::CStr::from_ptr(p).to_str().unwrap();
        let path = format!("{}\\{}\0", text(folder), text(name));
        core::ptr::copy_nonoverlapping(path.as_ptr(), out, path.len());
    }

    unsafe fn sweep() {
        let mut wrong = 0;
        for set in 0..BODIES.len() {
            let (file, rule) = library(set as u8).unwrap();
            let (n, first) = compare(set as u32, file, rule, u32::MAX);
            if let Some(first) = &first {
                println!("{} {}: {} differences, the first: {}", set, file.get("name").str().unwrap(), n, first);
            }
            wrong += n;
        }
        println!("{} bodies: {} differences", BODIES.len(), wrong);
        assert_eq!(wrong, 0);
        packs_move_the_start();
        every_number_is_seen();
    }

    /// Puts bodies with these values changed in force, as the files of a saved game.
    unsafe fn load(bodies: &[(u8, &[(&str, &str)])]) {
        let edited = |(set, changes): &(u8, &[(&str, &str)])| {
            let key = library_bodies().into_iter().find(|(_, b)| b.get("rule_set").int() == Some(*set as i64)).unwrap().0;
            let mut f = (*central_store::original(key).unwrap()).clone();
            let at = f.get("discipline").arr().iter().position(|b| b.get("rule_set").int() == Some(*set as i64)).unwrap();
            for (path, value) in *changes {
                assert!(f.set(&format!("discipline.{}.params.{}", at, path), Json::parse(value).unwrap()), "{}", path);
            }
            f
        };
        in_force(bodies.iter().map(edited).collect());
    }

    /// Puts files in force, as the ones of a saved game.
    pub(crate) unsafe fn in_force(files: Vec<Json>) {
        jump(FN_CRT_MAKEPATH, make_path as *const ());
        let pack = object([("format", "cm0102-central".into()), ("kind", "pack".into()), ("files", files.into())]);
        let folder = std::env::temp_dir().join(format!("hub_in_force_{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("our_central.tmp"), pack.text()).unwrap();
        let name = std::ffi::CString::new(folder.to_str().unwrap()).unwrap();
        central_store::central_from_save(name.as_ptr() as *const u8);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// The matches of the warning by the body's edited rule or its routine for a player with so many yellow cards; 0 for none.
    unsafe fn warned(set: u32, yellows: u8, competition: u32) -> u8 {
        let object = object_of(set);
        let (mut entry, mut matches): (Entry, u8) = ([0; 0xe], 0);
        write_count(entry.as_mut_ptr() as u32, &Count { yellows, ..Count::default() });
        let says = one_booking_from_ban(object.as_ptr() as u32, entry.as_ptr() as u32, &raw mut matches as u32, 0, competition);
        if says != 0 { matches } else { 0 }
    }

    /// Each change of the files in force puts other rules in the place of the bodies' routines.
    unsafe fn files() {
        crate::date::new_date(G_CURRENT_DATE as *mut _, 250, 2001);
        let says = || [warned(9, 2, 0), warned(9, 4, 0), warned(13, 1, 0), warned(13, 4, 0)];
        assert_eq!(says(), [0, 1, 0, 1]);
        load(&[(9, &[("bans.0.at", "3")])]);
        assert_eq!(says(), [1, 0, 0, 1]);
        load(&[(13, &[("then", r#"{"from": 2, "every": 2, "matches": 3}"#)])]);
        assert_eq!(says(), [0, 1, 3, 0]);
        load(&[]);
        assert_eq!(says(), [0, 1, 0, 1]);
    }

    /// The dates of a ban count from the season of the competition asked about.
    unsafe fn season_of_a_warning() {
        load(&[(13, &[("then", "null"), ("bans", r#"[{"at": 5, "matches": 1, "until": {"date": "31/12", "year": 0}}]"#)])]);
        crate::date::new_date(G_CURRENT_DATE as *mut _, 70, 2002);
        let mut objects = [[0u8; 0x100]; 2];
        let mut table = [0u32; 79];
        for (k, o) in objects.iter_mut().enumerate() {
            table[77 + k] = o.as_mut_ptr() as u32;
            League(table[77 + k]).set_year(2001 + k as i16);
        }
        write_usize(G_COMP_OBJECT_TABLE, table.as_ptr() as u32);
        let records = [77u32, 78];
        assert_eq!([&raw const records[0] as u32, &raw const records[1] as u32, 0].map(|c| warned(13, 4, c)), [0, 1, 1]);
    }

    /// What each `new_season` leaves of four players in a body whose own routine does something else, the first and the second time
    /// in one night (it comes once for each competition of the body): one without a card; the same, with the body's slot held
    /// by a loan; one with cards; one with cards and a ban of this year.
    unsafe fn new_seasons() {
        let cards = Count { yellows: 3, reds: 1, points: 9, history: [0x0a, 2, 0] };
        let cleared = Count { yellows: 0, reds: 0, points: 0, ..cards };
        let points = Count { yellows: 3, ..cleared };
        let rolled = |c: Count, past: u8| Some(Count { history: [past, 0, 218], ..c }); // 218: the year 2002
        let cases: [(u8, &[(&str, &str)], [Option<Count>; 4]); 6] = [
            (0, &[("new_season", "\"clear\"")], [None, None, None, Some(cleared)]),
            (13, &[("new_season", "\"keep\"")], [None, None, Some(cards), Some(cards)]),
            (24, &[("new_season", "\"clear\""), ("grows_with_seasons", "null")], [None, None, None, Some(cleared)]),
            (24, &[("new_season", "\"clear_points\""), ("grows_with_seasons", "null")], [Some(Count::default()), Some(Count::default()), Some(points), Some(points)]),
            (36, &[("new_season", "\"clear\"")], [None, None, None, Some(cleared)]),
            (36, &[("new_season", "\"roll_bans\""), ("grows_with_seasons", "2")], [rolled(Count::default(), 0), rolled(Count::default(), 0), rolled(points, 0x11), rolled(points, 0x11)]),
        ];
        crate::date::new_date(G_CURRENT_DATE as *mut _, 170, 2002);
        let mut wrong = Vec::new();
        for (set, changes, stays) in cases {
            load(&[(set, changes)]);
            let mut object = object_of(set as u32);
            let (mut entries, mut records, mut discipline) = ([0u8; 104 * 0xe], [0xffu8; 4 * 29], [0u8; 0x40]);
            let (mut ban, mut held, mut node) = ([0u8; 20], [0u8; 10], [0u8; 14]);
            let [this, table, record, d] = [object.as_mut_ptr() as u32, entries.as_mut_ptr() as u32, records.as_mut_ptr() as u32, discipline.as_mut_ptr() as u32];
            let [ban, held, node] = [ban.as_mut_ptr() as u32, held.as_mut_ptr() as u32, node.as_mut_ptr() as u32];
            let slot = read_u8(this + ruling_body::RECORD_SLOT);
            let slot_of = |player: u32| record + 29 * player + 5 * slot as u32;
            write_usize(G_DISCIPLINE, d);
            write_usize(d + discipline_fields::BANS, ban);
            write_u16(ban + ban_record::START_DATE + 2, 2002);
            write_usize(d + discipline_fields::PERSON_RECORDS, record);
            for (player, count) in [Count::default(), Count::default(), cards, cards].iter().enumerate() {
                let e = table + ((player * 0xe) as u32);
                write_u32(e + ruling_body_entry::PERSON_ID, player as u32);
                write_i16(e + ruling_body_entry::BAN_INDEX, if player == 3 { 0 } else { -1 });
                write_count(e, count);
                discipline_set_slot(d, player as i32, slot as i8, set, player as u32);
                write_u8(record + ((29 * player) as u32) + discipline_record::HELD_BAN_COUNT, (player == 1) as u8);
            }
            // the second player's slot in the list of the held ones, and the loan club's body in its place
            write_u32(held, 1);
            write_u8(held + held_ban::SLOT, slot);
            core::ptr::copy_nonoverlapping(slot_of(1) as *const u8, (held + held_ban::SLOT_DATA) as *mut u8, 5);
            discipline_set_slot(d, 1, slot as i8, 99, 5);
            write_usize(node, held);
            write_u16(d + discipline_fields::HELD_BANS, 1);
            write_usize(d + discipline_fields::HELD_BANS_HEAD, node);
            write_usize(this + ruling_body::ENTRIES, table);
            write_u32(this + ruling_body::ENTRY_COUNT, 4);
            let expected: Vec<_> = stays.iter().enumerate().filter_map(|(player, c)| Some((player as u32, (*c)?))).collect();
            let slots: Vec<_> = (0..4).map(|player| expected.iter().position(|x| x.0 == player).map_or(-1, |at| at as i32)).collect();
            for time in ["first", "second"] {
                new_season(this);
                let left: Vec<_> = (0..read_u32(this + ruling_body::ENTRY_COUNT) as u32).map(|k| (read_u32(table + k * 0xe), count_of(table + k * 0xe))).collect();
                let at: Vec<_> = (0..4).map(|player| read_i32(1 + if player == 1 { held + held_ban::SLOT_DATA } else { slot_of(player) })).collect();
                if (&left, &at) != (&expected, &slots) || (read_u8(slot_of(1)), read_i32(slot_of(1) + 1)) != (99, 5) {
                    wrong.push(format!("body {} {:?}, the {} time: {:x?}, slots {:?}, the loan's {} {}; not {:x?}, slots {:?}, the loan's 99 5", set, changes, time, left, at,
                        read_u8(slot_of(1)), read_i32(slot_of(1) + 1), expected, slots));
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// The players of a body of one competition: they come in, are found and go out by its list, and their records, whose places are of
    /// others, stay as they are; the new season leaves the ones with a ban of late.
    unsafe fn own_list() {
        crate::date::new_date(G_CURRENT_DATE as *mut _, 170, 2002);
        let mut object = object_of(33); // the new season of most
        let (mut entries, mut records, mut discipline, mut ban) = ([0u8; 104 * 0xe], [0u8; 6 * 29], [0u8; 0x40], [0u8; 20]);
        let [this, table, record, d, ban] = [object.as_mut_ptr() as u32, entries.as_mut_ptr() as u32, records.as_mut_ptr() as u32, discipline.as_mut_ptr() as u32, ban.as_mut_ptr() as u32];
        write_u8(this + ruling_body::RECORD_SLOT, NO_PLACE);
        write_u8(this + ruling_body::RULE_SET_INDEX, 43);
        write_usize(this + ruling_body::ENTRIES, table);
        write_u32(this + ruling_body::ENTRY_CAPACITY, 104);
        write_usize(G_DISCIPLINE, d);
        write_usize(d + discipline_fields::BANS, ban);
        write_usize(d + discipline_fields::PERSON_RECORDS, record);
        write_u16(ban + ban_record::START_DATE + 2, 2002);
        for k in 0..6 {
            (0..4).for_each(|slot| discipline_set_slot(d, k, slot, 43, 9)); // of another body, whatever it says
        }
        let before = core::slice::from_raw_parts(record as *const u8, 6 * 29).to_vec();
        let found = |id: u32| find_or_add_discipline_entry(this, id, 0);
        assert_eq!(found(3), 0);
        for (k, id) in [5u32, 3, 4].into_iter().enumerate() {
            let entry = find_or_add_discipline_entry(this, id, 1);
            assert_eq!((entry, found(id), read_u32(entry), read_i16(entry + ruling_body_entry::BAN_INDEX)), (table + ((k * 0xe) as u32), entry, id, -1));
            write_count(entry, &Count { yellows: 1 + k as u8, ..Count::default() });
        }
        assert_eq!(find_or_add_discipline_entry(this, 3, 1), found(3), "he is there already");
        write_i16(found(4) + ruling_body_entry::BAN_INDEX, 0);
        free_entry(this, found(5));
        assert_eq!((found(5), read_u32(this + ruling_body::ENTRY_COUNT)), (0, 3));
        new_season(this);
        assert_eq!((found(5), found(3), found(4), read_u32(this + ruling_body::ENTRY_COUNT)), (0, 0, table, 1));
        assert_eq!((count_of(table), read_i16(table + ruling_body_entry::BAN_INDEX)), (Count::default(), 0));
        assert_eq!(core::slice::from_raw_parts(record as *const u8, 6 * 29), before);
    }

    /// A player with a ban in the league and in two competitions that count their own cards: sold inside the country he keeps them all,
    /// sold abroad he leaves the country's competition and keeps the continent's, and when he retires he leaves both; the league's ban
    /// is never theirs to lift.
    unsafe fn own_moves() {
        let (nation, league, continental) = (5u32, 9u8, 44u8);
        let mut objects = [object_of(9), object_of(33), object_of(33)];
        let (mut entries, mut bodies, mut discipline, mut bans) = ([[0u8; 4 * 0xe]; 3], [0u32; 0x80], [0u8; 0x40], [0u8; 3 * 20]);
        let mut record = [0xffu8; 8 * 29];
        let [d, ban, record] = [discipline.as_mut_ptr() as u32, bans.as_mut_ptr() as u32, record.as_mut_ptr() as u32];
        write_usize(G_DISCIPLINE, d);
        write_usize(d + discipline_fields::RULING_BODIES, bodies.as_mut_ptr() as u32);
        write_usize(d + discipline_fields::BANS, ban);
        write_u16(d + discipline_fields::BAN_COUNT, 3);
        write_usize(d + discipline_fields::PERSON_RECORDS, record);
        (0..8).for_each(|p| write_u8(record + 29 * p + discipline_record::HELD_BAN_COUNT, 0));
        PLACES.store(0x80, Relaxed);
        for (k, set) in [league, 43, continental].into_iter().enumerate() {
            let this = objects[k].as_mut_ptr() as u32;
            bodies[set as u32 as usize] = this;
            write_u8(this + ruling_body::RULE_SET_INDEX, set);
            write_u8(this + ruling_body::RECORD_SLOT, if k == 0 { 0 } else { NO_PLACE });
            write_u32(this + ruling_body::NATION_ID, if set == continental { u32::MAX } else { nation });
            write_u32(this + ruling_body::CONTINENT_ID, 1);
            write_usize(this + ruling_body::ENTRIES, entries[k].as_mut_ptr() as u32);
            write_u32(this + ruling_body::ENTRY_CAPACITY, 4);
            for player in [6u32, 3] { // another one before him in every list
                write_i16(find_or_add_discipline_entry(this, player, 1) + ruling_body_entry::BAN_INDEX, if player == 3 { k as i16 } else { -1 });
            }
            write_u8(ban + ((20 * k) as u32) + ban_record::MATCHES, 2);
            (0..4).for_each(|r| write_u8(ban + ((20 * k) as u32) + ban_record::RULES + r, if r == 0 { set } else { 0xff }));
        }
        let continents = [1u32, 0];
        let mut nations = [[0u8; nation::SIZE as usize]; 2];
        let clubs = [nation, 7].map(|id| {
            let at = nations[(id != nation) as u32 as usize].as_mut_ptr() as u32;
            write_u32(at, id);
            write_usize(at + nation::CONTINENT, continents.as_ptr() as u32);
            let mut club = vec![0u8; club::SIZE as usize];
            write_usize(club.as_mut_ptr() as u32 + club::NATION, at);
            club
        });
        let club = |k: u32| Some(Club(clubs[k as usize].as_ptr() as u32));
        let banned = || [league, 43, continental].map(|set| {
            let entry = find_or_add_discipline_entry(bodies[set as u32 as usize], 3, 0);
            entry != 0 && read_i16(entry + ruling_body_entry::BAN_INDEX) != -1
        });
        assert_eq!(own_sets().collect::<Vec<_>>(), [43, 44]);
        for (to, stays) in [(club(0), [true, true, true]), (club(1), [true, false, true]), (None, [true, false, false])] {
            leave_own_bodies(d, 3, to);
            assert_eq!((banned(), [0, 1, 2].map(|k| read_u8(ban + 20 * k) != 0xff)), (stays, stays));
        }
        assert_eq!(own_entries(6).len(), 2, "the others stay");
        // the bookings start again in the body of a competition: of the players of some clubs, or of everyone; nobody's in the others
        let (mut comp, mut people) = (vec![0u8; LEAGUE_OBJECT_SIZE as u32 as usize], vec![0u8; (8 * staff::SIZE) as usize]);
        let (comp, people) = (League(comp.as_mut_ptr() as u32), people.as_mut_ptr() as u32);
        write_usize(G_STAFF_TABLE, people);
        write_usize(people + 6 * staff::SIZE + staff::CLUB_JOB, 500);
        comp.set_discipline_rule(league);
        let entry = |set: u8, player: u32| find_or_add_discipline_entry(bodies[set as u32 as usize], player, 1);
        let players = [(league, 6), (league, 3), (continental, 6)];
        players.iter().for_each(|(set, player)| write_count(entry(*set, *player), &Count { yellows: 2, reds: 1, points: 30, ..Count::default() }));
        let counted = || players.map(|(set, player)| (count_of(entry(set, player)).yellows, count_of(entry(set, player)).points));
        for (clubs, left) in [(Some(&[500u32, 7][..]), [(0, 0), (2, 30), (2, 30)]), (None, [(0, 0), (0, 0), (2, 30)])] {
            wipe(comp, clubs);
            assert_eq!(counted(), left);
        }
        assert_eq!(count_of(entry(league, 6)).reds, 1);
    }

    /// The packs that have the English and the Irish bans start on the same day hold where the rule keeps its `starts`.
    unsafe fn packs_move_the_start() {
        for (set, pack) in [(9, "saturn_v3"), (16, "saturn_v1")] {
            let (file, _) = library(set).unwrap();
            let mut rule = Rule::read(file, &comp_ids()).unwrap();
            options::set_option(pack, 1);
            assert_eq!(compare(set as u32, file, &rule, 1), (0, None));
            rule.own_start = true;
            assert!(compare(set as u32, file, &rule, 1).0 > 0);
            options::set_option(pack, 0);
        }
    }

    /// The numbers of the library's rules that say the same as the next one: at the counts between the two no warning comes.
    const SAME: &[&str] = &["england params.warning.up_to 19", "england params.warning.silent.under 5", "holland params.warning.up_to 2",
                            "russia params.warning.every 3", "russia params.warning.up_to 3"];

    /// The sweep tells every number of the library's rules from the next one, but those of `SAME` and the first offence code of
    /// a list, whose number holds below it too.
    unsafe fn every_number_is_seen() {
        fn numbers(at: &str, v: &Json, out: &mut Vec<(String, i64)>) {
            out.extend(v.int().map(|n| (at.to_string(), n)));
            v.members().iter().for_each(|(k, v)| numbers(&format!("{}.{}", at, k), v, out));
            v.arr().iter().enumerate().for_each(|(k, v)| numbers(&format!("{}.{}", at, k), v, out));
        }
        let mut same = Vec::new();
        for set in 0..BODIES.len() {
            let (file, _) = library(set as u8).unwrap();
            let mut all = Vec::new();
            ["scale", "params", "rules"].iter().for_each(|k| numbers(k, file.get(k), &mut all));
            for (path, n) in all.into_iter().filter(|x| !x.0.ends_with("by_offence.0.from")) {
                let mut other = file.clone();
                // one more; one less where one more does not read
                let Some(rule) = [n + 1, n - 1].into_iter().find_map(|n| {
                    other.set(&path, n);
                    Rule::read(&other, &comp_ids()).ok()
                }) else {
                    continue;
                };
                if compare(set as u32, &other, &rule, 1).0 == 0 {
                    same.push(format!("{} {} {}", file.get("name").str().unwrap(), path, n));
                }
            }
        }
        assert_eq!(same, SAME);
    }

    /// How many matches and warnings the rule and the body's routines answer otherwise, and the first one; stops at `most`.
    unsafe fn compare(set: u32, file: &Json, rule: &Rule, most: u32) -> (u32, Option<String>) {
        let object = object_of(set);
        let this = object.as_ptr() as u32;
        let (n, mut first) = (core::cell::Cell::new(0), None);
        let mut differs = |what: Option<String>| if let Some(what) = what {
            n.set(n.get() + 1);
            first.get_or_insert(what);
        };
        differs(body_differs(file, rule, this));
        matches(set, &mut |cards, count, day, year, season| {
            if n.get() >= most {
                return;
            }
            let mut row: [u8; 0x49] = core::array::from_fn(|k| k as u8 ^ 0x5a);
            row[match_record_row::YELLOW_CARDS as usize] = cards.bookings;
            row[match_record_row::RED_CARD as usize] = cards.red as u8;
            row[match_record_row::FIRST_CARD_OFFENCE as usize] = cards.offences[0] as u8;
            row[match_record_row::SECOND_CARD_OFFENCE as usize] = cards.offences[1] as u8;
            let mut fixture: [u8; 0x4f] = core::array::from_fn(|k| k as u8 ^ 0xa5);
            let f = fixture.as_mut_ptr() as u32;
            write_u16(f + fixture::DAY, day as u16);
            write_u16(f + fixture::YEAR, year as u16);
            write_u16(f + fixture::SEASON_YEAR, season as u16);
            crate::date::new_date(G_CURRENT_DATE as *mut _, day as u32, year as u32);
            let row = MatchRecordRow(row.as_ptr() as u32);
            let mut before: Entry = [0x77; 0xe];
            write_count(before.as_mut_ptr() as u32, &count);
            // the Scottish cup's red card asks the league, which bans him or not
            for by_league in [false, true].into_iter().take((1 + (set == 25) as u32) as usize) {
                let (mut after, mut asked) = (before, 0);
                let mut theirs = routine(this, row, f, after.as_mut_ptr() as u32, || {
                    asked = 12;
                    by_league
                });
                if let Some(b) = &mut theirs.ban { // the Scottish league's have no end
                    b.matches = b.matches.min(MOST_MATCHES as u8);
                    b.amount = b.amount.min(MOST_AMOUNT as i16);
                }
                differs(verdict_differs(rule, this, row, f, before, after, &theirs));
                let points = rule.judge(&cards, &match_day(f), &mut count.clone()).league_points;
                differs((points != asked).then(|| format!("{:?}: {} points for the league, {} in the game", cards, points, asked)));
            }
        });
        let comp = [77u32, 78];
        // no match leaves more on the count in the two Scottish bodies: each ban takes its points or bookings off it
        for total in 0..=[124u8, 15, 1][match set { 24 => 1, 25 => 2, _ => 0 }] {
            let histories: Vec<[u8; 3]> = match set {
                12 => (0..0x400u32).filter(|w| w.count_ones() <= 2).map(|w| [w as u8, (w >> 8 & 1) as u8, (w >> 9) as u8]).collect(),
                // from the seventh points ban of a season on, the routine says one match more than the ban has
                24 => (0..=0xff).flat_map(|h| (0..=0xf).filter(|s| s & 7 < 7).map(move |s| [h, s, 0])).collect(),
                _ => vec![[0x5a, 0xc3, 0x3c]],
            };
            for h in histories {
                let mut e: Entry = [0; 0xe];
                write_count(e.as_mut_ptr() as u32, &Count { yellows: total, reds: 1, points: total as u16, history: h });
                for day in 0..if set == 9 { 366 } else { 1 } {
                    write_i16(G_CURRENT_DATE, day);
                    for record in [0, comp[0..].as_ptr() as u32, comp[1..].as_ptr() as u32].into_iter().filter(|_| n.get() < most) {
                        differs(warning_differs(rule, this, e, record));
                    }
                }
            }
        }
        (n.get(), first)
    }
}
