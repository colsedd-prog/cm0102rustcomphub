//! The individual awards of a nation as its file lists them (`awards`, docs/COMPETITION_FILES.md, 8.9): the list
//! takes the place of the game's own for the nation, and gives one to a nation of the hub's, whose place in the award
//! manager's table comes after the game's thirty. The awards are the game's objects, given by its own routines, so the
//! news, the screens, the history and the save are the game's too. A nation without the member keeps the game's list.

use super::central_play::{source_file, vtable_with};
use super::*;
use cm0102_central::awards::{begins, of_two_years};
use cm0102_central::json::Json;
use std::sync::{Arc, Mutex, OnceLock};

/// An award of a list that this career can give.
struct Award {
    /// As the file has it.
    what: Json,
    /// Its row in the database, and the one of the competition whose matches count (`u32::MAX`: the whole nation).
    row: u32,
    comp: u32,
    /// Whether it is of a season of two years, "2026/27".
    two_years: bool,
}

/// The lists in force, by their places in the award manager's table, and the nations whose players are rated by the
/// calendar year for an award of theirs.
static LISTS: Mutex<Vec<(u32, Arc<Vec<Award>>)>> = Mutex::new(Vec::new());
static BY_THE_YEAR: Mutex<Vec<u32>> = Mutex::new(Vec::new());
/// The places of the award manager's table: the game's, then one for each nation of the hub's.
static PLACES: AtomicU32 = AtomicU32::new(award_manager_consts::NATION_AWARD_SLOTS);

pub(crate) fn places() -> u32 {
    PLACES.load(Relaxed)
}

/// The award manager is about to make its table: how many places it has.
pub(crate) fn count() -> u32 {
    LISTS.lock().unwrap_or_else(|e| e.into_inner()).clear();
    BY_THE_YEAR.lock().unwrap_or_else(|e| e.into_inner()).clear();
    PLACES.store(award_manager_consts::NATION_AWARD_SLOTS + (central_nation::ours().len() as u32), Relaxed);
    places()
}

impl Award {
    fn text(&self, member: &str) -> &str {
        self.what.get(member).str().unwrap_or("")
    }

    fn number(&self, member: &str) -> Option<i64> {
        self.what.at(member).int()
    }

    fn day(&self, member: &str) -> Option<(u8, u8)> {
        cm0102_central::schema::date(self.text(member))
    }

    /// Up to which age; -1 for any.
    fn age(&self) -> i32 {
        self.number("age").map_or(-1, |n| n as i32)
    }

    /// The first and the last month of an award of the month, from 1.
    fn months(&self) -> (u8, u8) {
        let month = |member: &str| self.number(member).map_or(1, |n| n.clamp(1, 12) as u8);
        (month("months.0"), month("months.1"))
    }

    /// The bits of the position the game asks for: a midfielder is any between the defence and the attack.
    fn position(&self) -> u32 {
        match self.text("position") {
            "goalkeeper" => 1,
            "defender" => 6,
            "midfielder" => 0x18,
            "attacker" => 0x40,
            _ => 0,
        }
    }

    /// The game's code of the statistic that makes a player the best.
    fn statistic(&self) -> u32 {
        match self.text("by") {
            "goals" => GOALS,
            "assists" => 5,
            "man_of_match" => 12,
            _ => 0x11, // the average rating
        }
    }

    /// What the game builds it from: `list` is the place of the nation's awards in the manager's table, `k` its own in the list.
    unsafe fn spec(&self, list: u32, k: u32, file: u32) -> AwardSpec {
        let of = if self.what.get("national").bool() == Some(true) { u32::MAX } else { self.comp };
        let reputation = |member: &str| self.number(member).unwrap_or(0) as u32;
        let (national, world, two_years, file) = (reputation("reputation.0"), reputation("reputation.1"), self.two_years as u32, file as u32);
        let players = !self.text("kind").starts_with("manager") as u32;
        match self.text("kind") {
            "team_of_week" | "team_of_year" => {
                let formation = ["4-4-2", "4-3-3", "5-3-2", "4-4-2_diamond"].iter().position(|f| *f == self.text("formation")).unwrap_or(0);
                AwardSpec::Team([list, k, self.row, national, world, of, two_years, formation as u32, file, 1])
            }
            "player_of_month" | "manager_of_month" => {
                let (first, last) = self.months();
                let year = begins(first, last, (read_u16(G_CURRENT_DATE_YEAR) as i32, exe::date_get_month(G_CURRENT_DATE) + 1));
                AwardSpec::Month([list, k, self.row, national, world, of, first as u32 - 1, year as u32, last as u32 - 1, (year + (last < first) as i32) as u32, file, players])
            }
            _ => AwardSpec::Year([list, k, self.row, national, world, of, two_years, 0, (self.statistic() == GOALS) as u32, file, players]),
        }
    }

    /// Gives an award of the year, from what the game counted of the competition, of the season or of the calendar year.
    unsafe fn give(&self, this: u32, today: u32, award: u32) {
        let nation = read_i32(read_usize(this + nation_awards_fields::NATION));
        let players = if self.text("players").is_empty() { "at_home" } else { self.text("players") };
        let among = |words: &[&str]| if words.contains(&players) { nation } else { -1 };
        let (own, others) = (among(&["nationals", "nationals_at_home"]), among(&["foreigners"]));
        let (age, position, statistic) = (self.age() as u32, self.position(), self.statistic());
        let cup = self.comp != u32::MAX && !award_league(self.comp).is_null() && award_league(self.comp).comp_type() == comp_type::CUP;
        match self.text("kind") {
            "team_of_year" if cup => nation_awards_award_tournament_team(this, self.comp, award),
            "team_of_year" => nation_awards_award_team_of_season(this, self.comp, award),
            "manager_of_year" if !cup => nation_awards_award_manager_of_year(this, today, award, self.comp),
            "player_of_year" if cup => nation_awards_award_tournament_player(this, self.comp, today, award, age, position, statistic),
            "player_of_year" if self.comp != u32::MAX => nation_awards_award_player_of_year(this, self.comp, today, award, age, position, statistic, own, -1, others, -1),
            "player_of_year" => {
                let at_home = among(&["at_home", "nationals_at_home", "foreigners"]);
                if self.text("matches") == "calendar_year" {
                    let ratings = read_usize(read_usize(G_AWARD_MANAGER) + AWARD_MANAGER_YEAR_RATINGS);
                    let mode = if self.text("by") == "personality" { 5 } else { 0 };
                    nation_awards_award_player_of_year_from_ratings(this, today, award, ratings, own as u32, at_home as u32, others as u32, u32::MAX, u32::MAX, mode, age);
                } else {
                    nation_awards_award_player_of_year_by_stats(this, today, award, at_home, own, others, among(&["nationals_or_at_home"]), age, position, statistic);
                }
            }
            _ => {}
        }
    }

    /// Gives an award of the month that ends: the game keeps who won in the place of the month, when the award has it.
    unsafe fn give_of_month(&self, this: u32, award: u32) {
        let league = if self.comp == u32::MAX { League(0) } else { award_league(self.comp) };
        match self.text("kind") {
            "manager_of_month" if !league.is_null() && league.comp_type() == comp_type::LEAGUE => award_month_manager(award, &self.comp as *const u32 as u32),
            "player_of_month" => {
                let ratings = read_usize(this + nation_awards_fields::MONTH_RATINGS);
                let best = if ratings == 0 { 0 } else { exe::month_ratings_find_best_player(ratings, self.comp as i32, self.age() as u32) };
                if best != 0 {
                    let club = staff_at(read_i32(best) as i32).club_job();
                    let (month, year) = (read_u8(ratings + month_ratings_fields::MONTH) as u32, read_u16(ratings + month_ratings_fields::YEAR) as u32);
                    exe::month_award_set_winner(award, read_i32(best), if club.is_null() { -1 } else { read_i32(club.addr()) }, month, year);
                }
            }
            _ => {}
        }
    }

    /// With the season's summary (`CM_CENTRAL_CHECK=1`), a line for an award just given.
    unsafe fn tell(&self, winners: &[i32]) {
        let name = |id: &i32| {
            let mut name = [0u8; 200];
            exe::database_format_staff_name(staff_at(*id as i32), name.as_mut_ptr() as u32, 200, 1);
            central_names::text(name.as_ptr() as u32)
        };
        let award = central_names::text(read_usize(G_STAFF_COMP_TABLE) + self.row as u32 * STAFF_COMP_ROW + 4);
        let day = (exe::date_get_day_of_month(G_CURRENT_DATE) as u8, exe::date_get_month(G_CURRENT_DATE) as u8 + 1, read_u16(G_CURRENT_DATE_YEAR));
        linha(&format!("central award: {:02}/{:02}/{} {}: {}", day.0, day.1, day.2, award, winners.iter().filter(|id| **id >= 0).map(name).collect::<Vec<_>>().join(", ")));
    }
}

/// The statistic of the goals, the only one the game keeps with the winners.
const GOALS: u32 = 2;
/// The size of a row of the awards of the database.
const STAFF_COMP_ROW: u32 = 101;

/// The list of the nation in row `nation` of the database, when its file has one.
unsafe fn listed(nation: u32) -> Option<Vec<Award>> {
    if !central::any() {
        return None;
    }
    let of = |key: &&str| key.strip_prefix("nation:").and_then(central::nation_row) == Some(nation);
    let file = central_store::edited_keys().into_iter().filter(of).find_map(central::file).filter(|f| !f.get("awards").is_null())?;
    let lower = Nation(read_usize(G_NATION_TABLE) + nation as u32 * nation::SIZE).league_selected() & league_selected::LOWER_DIVISIONS_LOADED != 0;
    // the competition: this database has it, and the career plays it
    let plays = |id: &str| {
        let extra = file.get("competitions").arr().iter().any(|c| c.get("id").str() == Some(id) && c.get("extra_division").bool() == Some(true));
        central::row_of(id).filter(|row| (lower || !extra) && !central::off_comp(club_comp_record(*row as u32)))
    };
    let day = |path: &str, common: (u8, u8)| file.at(path).str().and_then(cm0102_central::schema::date).map_or(common, |(day, month)| (month, day));
    let (start, end) = (day("season.start", (7, 24)), day("season.end", (5, 14)));
    let mut out = Vec::new();
    for what in file.get("awards").arr() {
        let names = central_names::names_of(what.get("award"));
        let Some(row) = central_names::row(central_names::AWARDS, &names) else {
            central::announce(format!("central: the award {} is not in this database: nobody wins it", names.first().unwrap_or(&"without a name")));
            continue;
        };
        let comp = match what.get("competition").str() {
            None => u32::MAX,
            Some(id) => match plays(id) {
                Some(row) => row,
                None => continue,
            },
        };
        let mut award = Award { what: what.clone(), row, comp, two_years: false };
        award.two_years = award.day("day").is_some_and(|(day, month)| of_two_years(start, end, (month, day)));
        out.push(award);
    }
    Some(out)
}

/// The awards of the nation in row `nation` of the database, in the place `at` of the manager's table, when its file lists
/// them: new ones or, with the file of a saved game, as they were; 0 when none of them can be given. `None`: the game's own.
pub(crate) unsafe fn made(at: u32, nation: u32, file: u32) -> Option<u32> {
    static VTABLE: OnceLock<u32> = OnceLock::new();
    let list = listed(nation)?;
    if list.is_empty() {
        return Some(0);
    }
    central::announce(format!("central: {} awards from the file of the nation in row {}", list.len(), nation));
    if list.iter().any(|a| a.text("matches") == "calendar_year") {
        BY_THE_YEAR.lock().unwrap_or_else(|e| e.into_inner()).push(nation);
    }
    let monthly = list.iter().any(|a| a.text("kind").ends_with("month")); // (the month turns by them, for the manager too)
    LISTS.lock().unwrap_or_else(|e| e.into_inner()).push((at, Arc::new(list)));
    let ours: [(u32, *const ()); 5] = [(0x0, init as *const ()), (0x4, daily_update as *const ()), (0x8, nation_awards_record_league_match_ratings as *const ()),
        (0xc, on_month_change as *const ()), (0x10, team_of_the_week as *const ())];
    let vtable = *VTABLE.get_or_init(|| vtable_with(NATION_AWARDS_BASE_VTABLE as u32, ours.len() as u32, &ours));
    let class = NationAwardsClass { vtable, nation_key: Some(&nation as *const u32 as u32), nation_id: at as u32, kind: 1, month_ratings: monthly.then_some((source_file(), line!())) };
    let object = exe::crt_operator_new(0x17);
    Some(if object != 0 { nation_awards_construct(object, &class, file, init) } else { 0 })
}

/// The list of an awards object of ours.
unsafe fn list(this: u32) -> Arc<Vec<Award>> {
    let at = read_u32(this + nation_awards_fields::NATION_ID) as u32;
    LISTS.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(k, _)| *k == at).map(|(_, list)| list.clone()).unwrap_or_default()
}

/// Builds the awards, each read from the file of a saved game when there is one.
unsafe extern "thiscall" fn init(this: u32, file: u32) {
    let at = read_u32(this + nation_awards_fields::NATION_ID);
    let specs: Vec<AwardSpec> = list(this).iter().enumerate().map(|(k, a)| a.spec(at, k as u32, file)).collect();
    nation_awards_build(this, &specs, source_file(), line!());
}

/// The awards of the day, and the ones of the month that begin a new season with its first month: until then the screen has
/// the winners of the last one.
unsafe extern "thiscall" fn daily_update(this: u32, today: u32) {
    for (k, a) in list(this).iter().enumerate() {
        let award = nation_award(this, k as u32);
        if award == 0 {
            continue;
        }
        if a.text("kind").ends_with("month") {
            let (first, year) = (read_u8(award + month_award_fields::SLOT_MONTH), read_u16(award + month_award_fields::SLOT_YEAR));
            if first == exe::date_get_month(today) && year < read_u16(today + cm_date::YEAR) {
                month_award_start_new_season(award, year.wrapping_add(1));
            }
        } else if a.day("day").is_some_and(|(day, month)| awards_day_is(today, day as u32, month as u32 - 1)) {
            let team = a.text("kind") == "team_of_year";
            let (list, first, last, size) = if team { (award_manager_consts::TEAM_AWARD_FILE, TEAM_AWARD_HISTORY_FIRST, TEAM_AWARD_HISTORY_LAST, TEAM_RECORD_SIZE) }
                else { (award_manager_consts::YEAR_AWARD_FILE, YEAR_AWARD_HISTORY_FIRST, YEAR_AWARD_HISTORY_LAST, YEAR_RECORD_SIZE) };
            let before = read_u32(award + last);
            a.give(this, today, award);
            if central_check::on() && read_u32(award + last) != before {
                let record = newest_history_record(read_usize(read_usize(G_AWARD_MANAGER) + list), award + first, award + last, size).unwrap_or_default();
                let id = |at: u32| record.get(at as usize..(at + 4) as usize).map_or(-1, |b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]));
                a.tell(&if team { (0..11).map(|k| id(k * TEAM_AWARD_SLOT_SIZE)).collect::<Vec<_>>() } else { (0..3).map(|k| id(2 + k * YEAR_RECORD_ENTRY + 0xc)).collect() });
            }
        }
    }
    nation_awards_base_daily_update(this, today);
}

/// The awards of the month that ends (the game empties the month's ratings after it).
unsafe extern "thiscall" fn on_month_change(this: u32) {
    for (k, a) in list(this).iter().enumerate() {
        let award = nation_award(this, k as u32);
        if award == 0 || !a.text("kind").ends_with("month") {
            continue;
        }
        let winners = || (0..read_i8(award + MONTH_AWARD_SLOT_COUNT).max(0) as u32).map(|s| read_i32(award + s * MONTH_AWARD_SLOT_SIZE + month_award_fields::SLOT_WINNER_ID)).collect::<Vec<_>>();
        let before = winners();
        a.give_of_month(this, award);
        if central_check::on() {
            before.iter().zip(winners()).filter(|(was, now)| **was != *now).for_each(|(_, now)| a.tell(&[now]));
        }
    }
}

/// The team of the week of a competition, when its award is opened.
unsafe extern "thiscall" fn team_of_the_week(this: u32, award: u32) {
    if let Some((_, a)) = list(this).iter().enumerate().find(|(k, a)| a.text("kind") == "team_of_week" && nation_award(this, *k as u32) == award) {
        nation_awards_build_team_of_the_week(this, a.comp, award);
    }
}

/// Whether a match counts for a player in the calendar year's ratings because of an award of ours: he is of the nation, or the
/// competition is (`award_rating_filter_selected_nations` has the game's nations).
pub(crate) unsafe fn by_the_year(person: u32, fixture: u32) -> bool {
    let nations = BY_THE_YEAR.lock().unwrap_or_else(|e| e.into_inner());
    if nations.is_empty() {
        return false;
    }
    let is = |nation: u32| nation != 0 && nations.contains(&read_u32(nation));
    person != 0 && is(Staff(person).nation().addr()) || fixture != 0 && !Fixture(fixture).competition().is_null() && is(Fixture(fixture).competition().nation().addr())
}
