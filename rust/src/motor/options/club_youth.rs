//! The youth team of a club as a part of it (option `youth_team_own_squad`). The game sees the two as it sees a club and its second
//! team in Spain: one purse, one manager for both when the team has none, contracts that are the club's, and a team that signs nobody
//! by itself. But each has a squad of 50 and a staff of its own, and the club keeps its reserves. Which teams they are is what the
//! database and the hub say (`central_youth`, `cm0102_central::teams`): the one with the name of the club and an age after it, the one
//! a competition of youth teams plays with, and the one made for the career.
use super::central_gate::language;
use super::opt_club::{human_clubs, keep, keep_of, recall, recall_of, today};
use super::opt_club_scouts::{name, owner};
use super::opt_club_tasks::{number, write, Link};
use super::*;
use cm0102_central::json::Json;
use cm0102_central::lang::{pick, Lang};
use cm0102_central::teams::{by_age, Named, Teams};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

pub(crate) static OPTIONS: &[GameOption] = &[
    GameOption { key: "youth_team_own_squad", label: "Youth team of the club", choices: OFF_ON },
    GameOption { key: "youth_team_control", label: "Youth team: run by the manager", choices: &["On", "Off"] },
    GameOption { key: "youth_team_max_age", label: "Youth team: oldest who may go", choices: &["21", "17", "18", "19", "20", "22", "23"] },
    GameOption { key: "youth_team_feed", label: "Youth team: the reserves go down", choices: &["AI only", "Off", "All"] },
    GameOption { key: "youth_team_graduation", label: "Youth team: they leave it at", choices: &["22", "21", "23", "24", "Off"] },
    GameOption { key: "youth_team_price", label: "Youth teams' players are dearer", choices: OFF_ON },
    GameOption { key: "youth_team_price_times", label: "Dearer: their value", choices: &["2.5", "1.5", "2", "3", "5"] },
    GameOption { key: "youth_team_accept", label: "Dearer: the least offer", choices: &["1.8", "1.2", "1.5", "3"] },
];

/// Of the club of a row: the row of the other one of its pair and one, times two, and one more for the first team; 0 without a pair.
/// (The game asks for it at every turn, on several threads.)
static OTHER: [AtomicU32; 0x1_0000] = [const { AtomicU32::new(0) }; 0x1_0000];
static OF: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(u64::MAX);
/// The clubs that have a youth team and the team of each, by their rows.
static PAIRS: Mutex<Vec<(u32, u32)>> = Mutex::new(Vec::new());

thread_local! {
    static OWN: Cell<bool> = const { Cell::new(false) };
}

/// Runs `f` with the pairs of second teams of the game and of the countries' files alone: what says whose each youth team is asks them.
pub(crate) fn own_pairs<T>(f: impl FnOnce() -> T) -> T {
    let before = OWN.replace(true);
    let out = f();
    OWN.set(before);
    out
}

/// The clubs that have a youth team, each with it: in a country with a competition of them the ones that play it, in the others the
/// ones with an age in the name. A club to which the game or its country's file gives another second team keeps that one.
unsafe fn find() -> Vec<(u32, u32)> {
    let known = central_youth::known();
    let mut others: BTreeMap<u32, Vec<Named>> = BTreeMap::new();
    let mut aged = BTreeSet::new();
    for k in 0..(read_i32(G_CLUB_COUNT) - 2 * read_i32(G_NATION_COUNT)).max(0) as u32 {
        let club = club_at(k as i32);
        let Some(nation) = Some(club.nation()).filter(|n| !n.is_null()).map(|n| read_u32(n.addr())).filter(|n| !known.plays(*n)) else { continue };
        let [name, short] = [club::NAME, club::SHORT_NAME].map(|at| central_names::text(club.addr() + at));
        if by_age(&name) || by_age(&short) {
            aged.insert(k);
        }
        others.entry(nation).or_default().push((k as usize, name, short));
    }
    others.retain(|_, clubs| clubs.iter().any(|c| aged.contains(&(c.0 as u32))));
    let mut pairs: Vec<(u32, u32)> = known.pairs().map(|(club, team)| (club as u32, team as u32)).collect();
    for clubs in others.into_values() {
        pairs.extend(Teams::new(clubs, &[]).pairs().filter(|p| aged.contains(&(p.1 as u32))).map(|(club, team)| (club as u32, team as u32)));
    }
    let free = |one: u32, other: u32| {
        let second = own_pairs(|| exe::club_get_linked_b_team(club_at(one as i32), core::ptr::null_mut(), 1));
        second == 0 || read_u32(second) == other
    };
    pairs.retain(|(club, team)| club != team && [club, team].iter().all(|k| (**k as u32) < (OTHER.len() as u32)) && free(*club, *team) && free(*team, *club));
    pairs.sort_unstable();
    pairs
}

/// Works the pairs out again when the files, the names of the database or its clubs change.
unsafe fn refresh() {
    let now = central_b_teams::now();
    if OF.load(core::sync::atomic::Ordering::Acquire) == now {
        return;
    }
    let mut pairs = PAIRS.lock().unwrap_or_else(|e| e.into_inner());
    *pairs = find();
    OTHER.iter().for_each(|o| o.store(0, Relaxed));
    for (club, team) in pairs.iter() {
        OTHER[*club as u32 as usize].store((team + 1) << 1 | 1, Relaxed);
        OTHER[*team as u32 as usize].store((club + 1) << 1, Relaxed);
    }
    OF.store(now, core::sync::atomic::Ordering::Release);
}

/// Each club that has a youth team, with it.
unsafe fn pairs() -> Vec<(Club, Club)> {
    refresh();
    let pairs = PAIRS.lock().unwrap_or_else(|e| e.into_inner());
    pairs.iter().map(|(club, team)| (club_at(*club as i32), club_at(*team as i32))).collect()
}

/// The other one of the pair of a club, and whether the club is the first team, with the option on or off. No club (a manager out of a
/// job, a player without one) has none.
unsafe fn pair(club: Club) -> Option<(Club, bool)> {
    if OWN.get() || club.is_null() {
        return None;
    }
    refresh();
    let other = OTHER.get(read_u32(club.addr()) as u32 as usize)?.load(Relaxed);
    (other != 0).then(|| (club_at((other >> 1) as i32 - 1), other & 1 != 0))
}

/// In `club_get_linked_b_team`: the same, as the game asks for it.
pub(crate) unsafe fn partner(club: Club) -> Option<(u32, bool)> {
    if !option_on!("youth_team_own_squad") {
        return None;
    }
    pair(club).map(|(other, first)| (other.addr(), first))
}

/// The second team of a club, or the first of a second one, as `club_get_linked_b_team` gives it, where the two share a squad, a staff
/// or a rule: a youth team and its club do not.
pub(crate) unsafe fn second_team(club: impl Addr, is_first: *mut u32) -> u32 {
    if partner(Club(club.addr())).is_some() { 0 } else { exe::club_get_linked_b_team(club, is_first, 1) }
}

/// The youth team of a club.
pub(crate) unsafe fn youth_of(club: Club) -> Option<Club> {
    partner(club).filter(|p| p.1).map(|p| Club(p.0))
}

/// Those of a club's squad and of its staff.
unsafe fn people(club: Club) -> Vec<Staff> {
    let places = [(club::CHAIRMAN, 6), (club::SQUAD, 50), (club::COACHES, 15)].into_iter().flat_map(|(at, n)| (0..n).map(move |k| at + 4 * k));
    places.map(|at| Staff(read_usize(club.addr() + at))).filter(|p| !p.is_null() && read_i32(p.addr()) < read_i32(G_STAFF_COUNT)).collect()
}

/// What the career keeps while its youth teams are of the clubs.
const JOINED: &str = "youth_teams";

/// The contracts of a youth team are its club's, as the game has it for a second team; a career that began without the option has them
/// with the team. With the option off again, each goes back to the team its player is in.
unsafe fn settle() {
    let on = option_on!("youth_team_own_squad");
    let joined = !recall(JOINED, Json::is_null);
    if !on && !joined {
        return;
    }
    let mut moved = 0;
    for (club, team) in pairs() {
        let (from, to) = if on { (team, club) } else { (club, team) };
        if on {
            mend(club, team);
        }
        for p in people(team) {
            let contract = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), p));
            if !contract.is_null() && contract.club() as u32 == read_u32(from.addr()) && p.club_job() == team {
                contract.set_club(read_usize(to.addr()));
                moved += 1;
            }
        }
    }
    if on != joined {
        keep(JOINED, if on { true.into() } else { Json::Null });
    }
    if moved > 0 {
        linha(&format!("club: the youth teams: {} contracts are now {}", moved, if on { "the clubs'" } else { "the teams'" }));
        for (club, team) in pairs() {
            [club, team].map(|c| update_club_wage_bill(c.addr()));
        }
    }
}

/// The places of the squad of a youth team are of who is in it, and of who is lent by it. (Until 25/12/2026 who came back from a loan had the
/// club for his team, with his place in the youth team still, which stayed there when he left: a save has them.)
unsafe fn mend(club: Club, team: Club) {
    for place in (0..50).map(|k| team.addr() + club::SQUAD + 4 * k) {
        let p = Staff(read_usize(place));
        if p.is_null() || read_i32(p.addr()) >= read_i32(G_STAFF_COUNT) || p.club_job() == team || exe::contract_manager_get_loan_contract(read_usize(G_CONTRACT_MANAGER), p) != 0 {
            continue;
        }
        let back = p.club_job() == club && (0..50).all(|k| club.squad(k) != p.addr());
        if back {
            p.set_club_job(team);
        } else {
            write_usize(place, 0);
        }
        linha(&format!("club: player {} {} club {}", read_i32(p.addr()), if back { "is in the youth team again of" } else { "is no longer in the youth team of" }, read_i32(club.addr())));
    }
}

// The team in the hands of the manager.

/// What the career keeps of the clubs whose manager runs the youth team too: `true` for each.
const RUN: &str = "youth_team_run";

unsafe fn is_a_human(manager: Staff) -> bool {
    !manager.is_null() && read_i32(manager.addr()) >= read_i32(G_STAFF_COUNT) - 16
}

/// Whether a youth team is the club of a human's own, who took it with the option off: it goes on being his alone.
unsafe fn is_his_own(team: Club) -> bool {
    is_a_human(team.manager()) && team.manager().club_job() == team
}

/// A youth team that the human manager of its club runs has him for a manager, and no other one has: he gave it up, he left the club,
/// or the option is off.
unsafe fn managers() {
    let humans = human_clubs();
    let may = option_on!("youth_team_own_squad") && option_value!("youth_team_control") == 0;
    for (club, team) in pairs() {
        let human = humans.iter().find(|h| h.1 == club).map(|h| h.0);
        if human.is_none() && !recall(RUN, Json::is_null) {
            keep_of(RUN, club, Json::Null);
        }
        if is_his_own(team) {
            continue;
        }
        let runs = human.filter(|_| may && !recall_of(RUN, club).is_null());
        match runs {
            Some(manager) if team.manager() != manager => {
                make_way(team);
                team.set_manager(manager);
            }
            None if is_a_human(team.manager()) => team.set_manager(Staff(0)),
            _ => {}
        }
    }
}

/// Before the matches of a day are marked as the managers' own: who left his club since the last turn has no youth team any more, and a
/// match of it would be waiting for him.
pub(crate) unsafe fn before_the_marks() {
    if option_on!("youth_team_own_squad") {
        managers();
    }
}

/// The coach who ran a youth team makes way for the manager of the club: he stays as one of its coaches, or leaves when it has five.
unsafe fn make_way(team: Club) {
    let coach = team.manager();
    if coach.is_null() || is_a_human(coach) {
        return;
    }
    let job = if coach.job_for_club() == 12 { 11 } else { 8 }; // one who plays goes on playing
    exe::database_remove_staff_from_club(team, coach, 0u32, 1, 0);
    if exe::database_add_staff_to_club(team, coach, job, 0u32, 1, 0) == 0 {
        exe::contract_manager_remove_contract(read_usize(G_CONTRACT_MANAGER), coach);
    }
}

/// What a youth team is called, by the age in its name.
fn called(team: &str, lang: Lang) -> String {
    let age: String = team.trim_end().chars().rev().take_while(char::is_ascii_digit).collect::<Vec<_>>().into_iter().rev().collect();
    match (lang, age.is_empty()) {
        (_, true) => pick(lang, "youth team", "time de base").to_string(),
        (Lang::Pt, _) => format!("Sub-{age}"),
        _ => format!("U{age}"),
    }
}

unsafe fn name_of(team: Club) -> String {
    called(&central_names::text(team.addr() + club::SHORT_NAME), language())
}

/// The item of the manager's menu, below the squad of the youth team, among the commands of the menu bar.
pub(crate) const RUN_IT: u32 = 0x7a30;

/// Its line: he takes charge of the team, or gives it up.
pub(crate) unsafe fn run_line(manager: Staff) -> Option<String> {
    let club = manager.club_job();
    let team = youth_of(club).filter(|team| option_value!("youth_team_control") == 0 && !is_his_own(*team))?;
    let runs = !recall_of(RUN, club).is_null();
    Some(match (language(), runs) {
        (Lang::Pt, false) => format!("Controlar o {}", name_of(team)),
        (Lang::Pt, true) => format!("Deixar de controlar o {}", name_of(team)),
        (_, false) => format!("Control The {}", name_of(team)),
        (_, true) => format!("Stop Controlling The {}", name_of(team)),
    })
}

/// The answer to it.
pub(crate) unsafe fn run(manager: Staff) {
    if manager.is_null() || run_line(manager).is_none() {
        return;
    }
    let club = manager.club_job();
    let runs = recall_of(RUN, club).is_null();
    keep_of(RUN, club, if runs { true.into() } else { Json::Null });
    managers();
    let day = read_usize(G_MATCH_DAY);
    if day != 0 {
        exe::match_day_refresh_human_interest_flags(day); // a match of the team today is his from now on, or is not any more
    }
    linha(&format!("club: the manager of {} {} its youth team", central_mend::names(&[club.addr()]), if runs { "runs" } else { "no longer runs" }));
}

/// Whether a club is a youth team that is part of another one: in the choice of a human's tactic it has the second one, as the reserves
/// do, and the players it picks are its own, not theirs.
pub(crate) unsafe fn is_team(club: u32) -> bool {
    club != 0 && partner(Club(club)).is_some_and(|p| !p.1) && !is_his_own(Club(club))
}

/// Whether a youth team is in the hands of its club's manager: his board is the club's, and the team's has nothing to say to him or of
/// him, nor a job of his to take away.
pub(crate) unsafe fn has_no_board(club: Club) -> bool {
    !club.is_null() && is_a_human(club.manager()) && is_team(club.addr())
}

// From one team to the other.

/// The items of the Action menu of a profile: to the youth team, to the reserves, a member of the staff to the club's own.
pub(crate) const SEND: core::ops::Range<u32> = 0x7a31..0x7a34;

/// Where a player or a member of the staff of the manager's club may go, with the words and the number of its item. The oldest who
/// goes down is of the age of the option, and nobody on loan does.
pub(crate) unsafe fn sends(manager: Staff, p: Staff) -> Vec<(String, u32)> {
    let club = manager.club_job();
    let Some(team) = youth_of(club) else { return Vec::new() };
    let (at, job, lang) = (p.club_job(), p.job_for_club() as u32, language());
    if at != club && at != team || owner(p) != club || exe::contract_manager_get_loan_contract(read_usize(G_CONTRACT_MANAGER), p) != 0 {
        return Vec::new();
    }
    let player = job == 11 && !p.player().is_null();
    let (words, item, to) = match (player, at == club) {
        (true, true) if (p.age() as i8 as i64) <= number("youth_team_max_age") => (format!("{} {}", pick(lang, "Relegate To", "Enviar para o"), name_of(team)), 0, team),
        (true, false) => (pick(lang, "Promote To Reserves", "Enviar para as reservas").to_string(), 1, club),
        (false, true) if matches!(job, 8..=10) => (format!("{} {}", pick(lang, "Send To The", "Enviar para o"), name_of(team)), 0, team),
        (false, false) if matches!(job, 8..=10) => (pick(lang, "Send To The First Team", "Enviar para o time principal").to_string(), 2, club),
        _ => return Vec::new(),
    };
    if exe::database_club_has_room_for_job(to, job, p) != 0 { vec![(words, SEND.start + item)] } else { Vec::new() }
}

/// The answer to one of them.
pub(crate) unsafe fn send(manager: Staff, p: Staff, item: u32) {
    if !sends(manager, p).iter().any(|s| s.1 == item) {
        return;
    }
    let (club, from) = (manager.club_job(), p.club_job());
    let to = if from == club { youth_of(club).unwrap_or(club) } else { club };
    change(p, from, to, if item == SEND.start + 1 { 2 } else { 1 });
}

/// Moves a person from one team of a pair to the other, a player into its first team (1) or its reserves (2), as the game does between
/// a club and its second team: the contract, the club's, stays. False, and nothing changed, when there is no place for him.
unsafe fn change(p: Staff, from: Club, to: Club, squad: u32) -> bool {
    let (job, player) = (p.job_for_club() as u32, !p.player().is_null());
    if exe::database_club_has_room_for_job(to, job, p) == 0 {
        return false;
    }
    if player {
        contract_manager_archive_player_stats(p, 0, -1);
    }
    exe::database_remove_staff_from_club(from, p, 0u32, 1, 0);
    [1, 0].map(|reserves| remove_from_tactics_selection(from.addr(), p, reserves, 1));
    exe::database_add_staff_to_club(to, p, job, 0u32, 1, 0);
    if player {
        set_squad_flags(p, squad);
        moved(p, to);
    }
    true
}

/// Somebody signed for a second team, by a contract with its club as all of them are, goes to it (the editor). In the pairs of the game only
/// the players do: the two teams have one staff.
pub(crate) unsafe fn go_down(p: Staff, club: Club, team: Club) {
    if youth_of(club) == Some(team) {
        change(p, club, team, 1);
    } else if p.job_for_club() == 11 {
        exe::contract_manager_move_to_reserves(read_usize(G_CONTRACT_MANAGER), p, club);
    }
}

/// Who comes back to his club from a loan goes to its youth team when his place there was kept, as it is in a second team of the game.
pub(crate) unsafe fn back_from_loan(p: Staff) {
    if let Some(team) = youth_of(p.club_job()).filter(|team| (0..50).any(|k| team.squad(k) == p.addr())) {
        p.set_club_job(team);
    }
}

/// A player is in the other team of the pair now: his number was of the squad he left.
pub(crate) unsafe fn moved(p: Staff, to: Club) {
    let numbers = read_usize(G_SQUAD_MANAGER);
    match partner(to) {
        Some((_, false)) => number_squad(to),
        Some((_, true)) => {
            exe::squad_manager_set_squad_number(numbers, p, to, 0);
            if exe::squad_manager_club_uses_squad_numbers(numbers, to, 0) != 0 {
                exe::squad_manager_allocate_squad_number(numbers, to, p);
            }
        }
        None => {}
    }
}

/// Which numbers a squad has when each one has his own, from 1 to 50: who has one that nobody before him has keeps it, and the others
/// have the first free one from 12 on, and then from 1 (0: there is none).
fn own_numbers(before: &[i32]) -> Vec<i32> {
    let mut taken = [false; 51];
    let mut take = |n: i32| (1..=50).contains(&n) && !core::mem::replace(&mut taken[n as u32 as usize], true);
    let kept: Vec<Option<i32>> = before.iter().map(|n| Some(n.abs()).filter(|n| take(*n))).collect();
    kept.into_iter().map(|n| n.or_else(|| (12..=50).chain(1..=11).find(|n| take(*n))).unwrap_or(0)).collect()
}

/// Gives the players of a youth team their numbers, registered (which the game writes as negative ones): the screen of the numbers,
/// which is of the club's squad, has nothing to ask before its matches.
unsafe fn number_squad(team: Club) {
    let numbers = read_usize(G_SQUAD_MANAGER);
    let squad: Vec<Staff> = people(team).into_iter().filter(|p| p.job_for_club() == 11 && !p.player().is_null()).collect();
    let before: Vec<i32> = squad.iter().map(|p| exe::squad_manager_get_squad_number(numbers, *p, team) as i32).collect();
    for ((p, was), n) in squad.iter().zip(&before).zip(own_numbers(&before)) {
        if *was != -n {
            exe::squad_manager_set_squad_number(numbers, *p, team, -n as u32);
        }
    }
}

/// Before the squad numbers are asked for, for a match of a club.
pub(crate) unsafe fn before_match(club: u32) {
    if is_team(club) {
        number_squad(Club(club));
    }
}

// Every month: who is too old leaves, and the reserves come.

/// How many of a computer's club are in its first team by what they can do, whatever their age; and how many players it keeps.
const FIRST: u32 = 18;
const LEAST: u32 = 24;

/// What becomes of a player on the first of a month.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Goes {
    Stays,
    /// From the youth team to the reserves of the club, or away when they are full.
    TooOld,
    /// To the first team of a computer's club.
    GoodEnough,
    Down,
}

/// `age`: the one he turns in the year of the team; `leaves`: the one that is too old for it (none: 0); `better`: how many of the club
/// are better than he, for a computer's club.
fn goes(in_team: bool, reserve: bool, age: i32, leaves: i32, oldest: i32, better: Option<u32>, feed: bool) -> Goes {
    let good = better.is_some_and(|n| n < FIRST);
    let old = leaves > 0 && age >= leaves;
    match (in_team, good, old) {
        (true, true, _) if feed => Goes::GoodEnough,
        (true, _, true) => Goes::TooOld,
        (false, false, false) if feed && reserve && age <= oldest => Goes::Down,
        _ => Goes::Stays,
    }
}

/// The year whose players a youth team of a country has: this one where the season ends with the year; elsewhere the one in which the
/// season began.
unsafe fn year_of(nation: Nation) -> i32 {
    let (_, month, year) = today().date();
    let end = (0..key_rows()).map(|k| key_row(k as i32)).find(|row| read_usize(*row) == nation.addr()).map_or(0, |row| read_u16(row + key_nation_record::SEASON_END_DAY));
    year - (month < 7 && (60..300).contains(&end)) as i32
}

/// The players of a team who are there by a contract of the club, and not on loan.
unsafe fn own_players(at: Club, club: Club) -> Vec<Staff> {
    let loan = |p: &Staff| exe::contract_manager_get_loan_contract(read_usize(G_CONTRACT_MANAGER), *p) != 0;
    people(at).into_iter().filter(|p| p.job_for_club() == 11 && !p.player().is_null() && p.club_job() == at && owner(*p) == club && !loan(p)).collect()
}

/// A player of a computer's club with no place for him: the game's own release, whole, but for the one somebody is after.
unsafe fn release(p: Staff, club: Club) -> bool {
    let transfers = read_usize(G_TRANSFER_MANAGER);
    if exe::transfer_manager_get_offers_for_player(transfers, p, 0, 0) != 0 || exe::transfer_manager_get_future_transfer(transfers, p, 0) != 0 || exe::transfer_manager_is_queued_for_free_transfer(transfers, p) != 0 {
        return false;
    }
    exe::staff_records_add_free_release_records(read_usize(G_STAFF_RECORDS), p);
    exe::transfer_manager_free_transfer_staff(transfers, p, club, 0, 0, 0);
    true
}

unsafe fn month() {
    let (feed, leaves, oldest) = (option_value!("youth_team_feed"), number("youth_team_graduation") as i32, number("youth_team_max_age") as i32);
    let humans = human_clubs();
    let mut counts = [0; 4];
    for (club, team) in pairs() {
        if club.nation().league_selected() == 0 {
            continue;
        }
        let human = humans.iter().any(|h| h.1 == club);
        let feeds = feed == 2 || feed == 0 && !human;
        let year = year_of(club.nation());
        let ability = |p: &Staff| p.player().current_ability() as i32;
        let (young, own) = (own_players(team, club), own_players(club, club));
        let able: Vec<i32> = own.iter().map(ability).collect();
        let what = |p: &Staff| {
            let born = if p.date_of_birth_year() > 1800 { p.date_of_birth_year() as i32 } else { year - p.age() as i8 as i32 };
            let better = (!human).then(|| able.iter().filter(|a| **a > ability(p)).count());
            goes(p.club_job() == team, p.playing_squad() & 3 == 2, year - born, leaves, oldest, better.map(|x| x as u32), feeds)
        };
        let (mut up, mut stay, mut down) = (Vec::new(), Vec::new(), Vec::new());
        for p in young {
            match what(&p) {
                Goes::GoodEnough => counts[0] += change(p, team, club, 1) as u32,
                Goes::TooOld if change(p, team, club, 2) => up.push(p),
                Goes::TooOld if human => stay.push(p),
                Goes::TooOld => counts[2] += release(p, club) as u32,
                _ => {}
            }
        }
        let mut left = own.len();
        for p in own {
            if left > (LEAST as usize) && what(&p) == Goes::Down && change(p, club, team, 1) {
                down.push(p);
                left -= 1;
            }
        }
        counts[1] += (up.len() as u32);
        counts[3] += (down.len() as u32);
        number_squad(team);
        if human && !(up.is_empty() && stay.is_empty() && down.is_empty()) {
            tell(club, team, &up, &stay, &down);
        }
    }
    linha(&format!("club: the youth teams of {} clubs: {} to the first team, {} too old to the reserves, {} released, {} down", pairs().len(), counts[0], counts[1], counts[2], counts[3]));
}

/// The letter on who changed team by himself, to the manager of a club.
unsafe fn tell(club: Club, team: Club, up: &[Staff], stay: &[Staff], down: &[Staff]) {
    let lang = language();
    let mut names = [up, stay, down].map(|who| who.iter().map(|p| name(*p)).collect::<Vec<_>>());
    names.iter_mut().for_each(|n| n.sort());
    let title = match lang {
        Lang::Pt => format!("{}: quem mudou de time", name_of(team)),
        Lang::En => format!("{}: who changed team", name_of(team)),
    };
    let links: Vec<(String, Link)> = up.iter().chain(stay).chain(down).map(|p| (name(*p), Link::Person(read_i32(p.addr())))).collect();
    write(club, &title, &letter_text(lang, &name_of(team), &names), &links);
}

fn letter_text(lang: Lang, team: &str, [up, stay, down]: &[Vec<String>; 3]) -> String {
    let parts = [(up, format!("Too old for the {team} now, and in your reserves:"), format!("Passaram da idade do {team} e estão nas suas reservas:")),
        (stay, format!("Too old for the {team} too, but your squad is full, and they stay there:"), format!("Também passaram da idade, mas o seu elenco está cheio, e eles continuam no {team}:")),
        (down, format!("From your reserves to the {team}:"), format!("Das suas reservas para o {team}:"))];
    parts.into_iter().filter(|p| !p.0.is_empty()).map(|(who, en, pt)| format!("{}\n   {}", if lang == Lang::Pt { pt } else { en }, who.join("\n   "))).collect::<Vec<_>>().join("\n\n")
}

// What the players of the computer's youth teams cost (option `youth_team_price`), in the same club or not.

/// The number of times an option says.
fn times(key: &str) -> f64 {
    let k = option_index(key);
    options()[k as usize].choices[option_value(k) as u32 as usize].parse().unwrap_or(1.0)
}

/// Whether a player is of a youth team of the computer's, and not there on loan.
unsafe fn is_jewel(p: Staff) -> bool {
    let at = p.club_job();
    if at.is_null() || p.player().is_null() || read_i32(p.addr()) >= read_i32(G_STAFF_COUNT) {
        return false;
    }
    let of_human = |c: Club| exe::human_manager_is_human_club(c, 1, 1, 0, 0) != 0;
    pair(at).is_some_and(|(club, first)| !first && !of_human(club) && !of_human(at)) && exe::contract_manager_get_loan_contract(read_usize(G_CONTRACT_MANAGER), p) == 0
}

/// The value of a player (`calc_player_value`), so many times the game's for one of them; the clause he has goes on saying the most.
pub(crate) unsafe fn dearer(p: Staff, value: i32) -> i32 {
    if value <= 0 || p.is_null() || !option_on!("youth_team_price") || !is_jewel(p) {
        return value;
    }
    let contract = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), p));
    cap_value_at_release_fee(contract, value as f64 * times("youth_team_price_times"))
}

/// Whether an offer for one of them is not worth an answer: `value` is the dearer one, `times` the game's, and the club wants `least` times
/// the game's.
fn too_little(offer: i64, value: i32, times: f64, least: f64) -> bool {
    (offer as f64) < value as f64 / times * least
}

/// The answer of a computer's club to an offer (0 takes it, 1 haggles, 2 refuses): for one of them, less than so many times what he is
/// worth is refused, but for the price of his clause.
pub(crate) unsafe fn answer(p: Staff, offer: i64, loan: u32, by_the_game: u8) -> u8 {
    if by_the_game == 2 || loan as u8 != 0 || p.is_null() || !option_on!("youth_team_price") || !is_jewel(p) {
        return by_the_game;
    }
    let cm = read_usize(G_CONTRACT_MANAGER);
    let contract = Contract(exe::contract_manager_get_contract(cm, p));
    if !contract.is_null() && exe::staff_contract_has_active_release_clause(contract) != 0 && offer >= contract.release_fee() as i32 as i64 {
        return by_the_game;
    }
    let value = exe::contract_manager_calc_player_value(cm, p, owner(p), 0, -1, 0);
    if too_little(offer, value, times("youth_team_price_times"), times("youth_team_accept")) { 2 } else { by_the_game }
}

/// The turn of the day.
pub(crate) unsafe fn day() {
    let on = option_on!("youth_team_own_squad");
    if on || !recall(JOINED, Json::is_null) {
        managers();
        settle();
    }
    if on && today().date().0 == 1 {
        month();
    }
}

/// For the tests (`CM_CLUB_TEST`): a manager without a club, or with one that has no youth team, goes to the best known that has.
pub(crate) unsafe fn a_club_to_test() {
    if !option_on!("youth_team_own_squad") || human_clubs().iter().any(|h| youth_of(h.1).is_some()) {
        return;
    }
    let best = pairs().into_iter().map(|p| p.0).filter(|c| club_can_be_managed(c.addr()) != 0).max_by_key(|c| c.reputation());
    if let (Some(manager), Some(best)) = ((0..16).find_map(|k| active_human_manager(k)), best) {
        exe::appoint_human_manager_to_club(manager, best);
        linha(&format!("club: the test's manager is at {}", central_mend::names(&[best.addr()])));
    }
}

/// The same, on the first of a month: the manager takes charge of the youth team, and one player and one member of the staff go down in the
/// odd months and come back in the others. The log says what a player of another club's youth team costs.
pub(crate) unsafe fn by_itself(manager: Staff, club: Club) {
    let Some(team) = youth_of(club) else { return };
    let jewel = pairs().into_iter().flat_map(|(_, team)| people(team)).filter(|p| is_jewel(*p)).max_by_key(|p| p.player().current_ability());
    if let Some(p) = jewel.filter(|_| option_on!("youth_team_price")) {
        let cm = read_usize(G_CONTRACT_MANAGER);
        let least = player_value_by_the_original_rules(cm, p.addr(), owner(p).addr(), 0, u32::MAX, 0) as f64 * times("youth_team_accept");
        let ours = exe::contract_manager_calc_player_value(cm, p, owner(p), 0, -1, 0);
        linha(&format!("club: {} costs {} and not {}: an offer of {} is answered {}, one of {}: {}", name(p), ours, (least / times("youth_team_accept")) as i64, least as i64 - 1, answer(p, least as i64 - 1, 0, 1), least as i64 + 1, answer(p, least as i64 + 1, 0, 1)));
    }
    if recall_of(RUN, club).is_null() {
        run(manager);
    }
    let from = if today().date().1 % 2 == 1 { club } else { team };
    for player in [true, false] {
        let who = people(from).into_iter().filter(|p| p.player().is_null() != player).find_map(|p| Some((p, sends(manager, p).first()?.1)));
        if let Some((p, item)) = who {
            send(manager, p, item);
            linha(&format!("club: {} is now at {}", name(p), central_mend::names(&[p.club_job().addr()])));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_of_the_team() {
        assert_eq!(["Santos U21", "Bahia  Sub-20 ", "Betis B"].map(|n| [called(n, Lang::En), called(n, Lang::Pt)]), [["U21", "Sub-21"], ["U20", "Sub-20"], ["youth team", "time de base"]].map(|n| n.map(String::from)));
    }

    #[test]
    fn who_has_no_club_has_no_youth_team() {
        assert!(unsafe { pair(Club(0)) }.is_none());
    }

    #[test]
    fn who_changes_team_on_the_first_of_a_month() {
        // in the youth team: too old, good enough for a computer's first team, neither
        let young = |age, better| goes(true, false, age, 22, 21, better, true);
        assert_eq!([young(22, Some(30)), young(21, Some(30)), young(18, Some(17)), young(18, Some(18)), young(22, None), young(21, None)],
            [Goes::TooOld, Goes::Stays, Goes::GoodEnough, Goes::Stays, Goes::TooOld, Goes::Stays]);
        assert_eq!((goes(true, false, 30, 0, 21, None, true), goes(true, false, 18, 22, 21, Some(0), false)), (Goes::Stays, Goes::Stays), "each of the two rules off");
        // in the club: the young reserves who are not among its best, and nobody who would be back in a month
        let own = |reserve, age, better, feed| goes(false, reserve, age, 22, 23, better, feed);
        assert_eq!([own(true, 21, Some(18), true), own(true, 21, Some(17), true), own(false, 19, Some(30), true), own(true, 22, Some(30), true), own(true, 19, None, true), own(true, 19, Some(30), false)],
            [Goes::Down, Goes::Stays, Goes::Stays, Goes::Stays, Goes::Down, Goes::Stays]);
    }

    #[test]
    fn the_letter() {
        let names = |n: &[&str]| n.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        assert_eq!(letter_text(Lang::Pt, "Sub-21", &[names(&["Ana", "Bia"]), vec![], names(&["Caio"])]), "Passaram da idade do Sub-21 e estão nas suas reservas:\n   Ana\n   Bia\n\nDas suas reservas para o Sub-21:\n   Caio");
        assert!(letter_text(Lang::En, "U21", &[vec![], names(&["Dan"]), vec![]]).starts_with("Too old for the U21 too, but your squad is full"));
    }

    #[test]
    fn the_least_offer() {
        // a player of 100 thousand costs 250; the club hears no offer below 180
        assert_eq!([179_999, 180_000, 250_000].map(|offer| too_little(offer, 250_000, 2.5, 1.8)), [true, false, false]);
    }

    #[test]
    fn a_number_for_each_one() {
        assert_eq!(own_numbers(&[-9, 0, 9, 12, 0, 51]), [9, 13, 14, 12, 15, 16]);
        let all = own_numbers(&[0; 50]);
        assert_eq!((all[0], all[38], all[39], all[49]), (12, 50, 1, 11));
        assert_eq!(own_numbers(&[7; 51])[50], 0, "the place that has no number left");
    }
}
