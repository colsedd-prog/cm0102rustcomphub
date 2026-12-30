//! The ranking a competition puts clubs in order by, where its file says "ranking" (docs/COMPETITION_FILES.md, 3.3): the list
//! of its file or of another one (`ranking`), whose points go out a season at a time, and what the career gives, two points for a
//! win and one for a draw in the matches of the competitions that use it, but for the qualifying rounds (`cm0102_central::ranking`). What
//! each season gave is in the career's save (`central_store::set_state`). A competition of national teams without a list has the game's
//! own ranking of them.

use super::central_play::Play;
use super::*;
use cm0102_central::json::{object, Json};
use cm0102_central::ranking::{self, Won, SEASONS};
use cm0102_central::rules::of_nations;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

/// The place of who has none: after all the others.
const LAST: i32 = i32::MAX / 2;

/// The competition whose file has the list another goes by (itself, or the one its `ranking` names), and that file.
fn list_of(id: &str, file: &Json) -> Option<(String, Arc<Json>)> {
    let said = file.get("ranking");
    let of = if said.is_null() { return None } else { said.str().unwrap_or(id).to_string() };
    central::file(&of).filter(|f| f.get("ranking").has("clubs")).map(|f| (of, f))
}

fn seasons(file: &Json) -> i32 {
    file.at("ranking.seasons").int().map_or(SEASONS, |n| n.clamp(1, 20) as i32)
}

fn state(id: &str) -> String {
    format!("{id}:ranking")
}

/// The clubs of a list by their rows, looked for by name once in a career (`generation`).
fn clubs(id: &str, file: &Json) -> Arc<Vec<(u32, f64)>> {
    type Lists = Vec<(String, Arc<Vec<(u32, f64)>>)>;
    static LISTS: Mutex<([u32; 2], Lists)> = Mutex::new(([0; 2], Vec::new()));
    let now = [central_store::generation(), central_names::generation()];
    let mut lists = LISTS.lock().unwrap_or_else(|e| e.into_inner());
    if lists.0 != now {
        *lists = (now, Vec::new());
    }
    if let Some((_, list)) = lists.1.iter().find(|l| l.0 == id) {
        return list.clone();
    }
    let of = |c: &Json| Some((central_names::club(c.get("club"), None)?, c.get("points").num()?));
    let list: Arc<Vec<(u32, f64)>> = Arc::new(file.at("ranking.clubs").arr().iter().filter_map(of).collect());
    lists.1.push((id.to_string(), list.clone()));
    list
}

/// The points of the clubs in the ranking of a competition as its season of `year` begins.
fn points(id: &str, file: &Json, year: i32) -> BTreeMap<u32, f64> {
    let Some((of, file)) = list_of(id, file) else { return BTreeMap::new() };
    let (first, won) = central_store::with_state(&state(&of), |kept| {
        let season = |(year, clubs): &(String, Json)| Some((year.parse().ok()?, clubs.members().iter().filter_map(|(club, n)| Some((club.parse().ok()?, n.num()?))).collect()));
        (kept.get("first").int().map_or(year, |first| first as i32), kept.get("seasons").members().iter().filter_map(season).collect::<Won>())
    });
    ranking::points(&clubs(&of, &file), seasons(&file), first, &won, year)
}

/// The place of each club, or national team, by its row, the best the lowest.
pub(crate) struct Places(BTreeMap<u32, i32>);

impl Places {
    /// As the season of `year` of a competition begins; of national teams, as they are today.
    pub(crate) unsafe fn of(id: &str, file: &Json, year: i32) -> Places {
        let teams = read_usize(G_NATIONAL_TEAMS);
        if !of_nations(file) || !file.get("ranking").is_null() || teams == 0 {
            return Places(ranking::places(&points(id, file, year)));
        }
        let table = read_usize(teams + national_teams_fields::FIFA_RANKING);
        let (all, nations) = (read_i32(G_CLUB_COUNT).max(0) as i32, 2 * read_i32(G_NATION_COUNT).max(0) as i32);
        let place = |k: i32| {
            let team = club_at(k);
            let nation = team.nation().addr();
            let at = if nation == 0 { 0 } else { read_i16(ranking_entry(table, nation) + fifa_ranking_entry::POSITION) as i32 };
            (at > 0).then(|| (read_u32(team.addr()), at))
        };
        Places(if table == 0 { BTreeMap::new() } else { ((all - nations).max(0)..all).filter_map(place).collect() })
    }

    pub(crate) fn place(&self, club: u32) -> i32 {
        self.0.get(&club).copied().unwrap_or(LAST)
    }
}

/// Puts clubs in the order of the ranking of a competition in its season of `year`, the ones without a place in it after the others and by
/// their reputation; with `picks`, the best three times as many are drawn after it.
pub(crate) unsafe fn put_in_order(list: &mut [u32], id: &str, year: i32, picks: Option<u32>) {
    let Some(file) = central::file(id) else { return };
    central_world::put_in_order(list, "reputation", None);
    let places = Places::of(id, &file, year);
    list.sort_by_key(|club| places.place(read_u32(*club)));
    if central_check::on() {
        let points = points(id, &file, year);
        let of = |club: &u32| {
            let row = read_u32(*club);
            format!("{} {}", central_mend::names(&[*club]), points.get(&row).map_or_else(|| places.0.get(&row).map_or("-".to_string(), i32::to_string), |n| format!("{n:.0}")))
        };
        central::announce(format!("central: {} in {}: by the ranking: {}", id, year, list.iter().take(64).map(of).collect::<Vec<_>>().join(", ")));
    }
    if let Some(picks) = picks {
        exe::comp_util_shuffle_pointer_array(list.as_mut_ptr() as u32, (3 * picks).min(list.len() as u32) as u32);
    }
}

/// The seed of each club by the ranking, the best the lowest: a byte of the game's, and so 127 at most.
pub(crate) unsafe fn seeds(play: &Play, clubs: &[u32]) -> Vec<u8> {
    let mut order = clubs.to_vec();
    put_in_order(&mut order, play.id, play.season.year, None);
    clubs.iter().map(|club| order.iter().position(|o| o == club).map_or(127, |k| 1 + (k * 126 / clubs.len().max(126)) as u8)).collect()
}

/// Whether a stage (−1 the first) is of the qualifying rounds of a cup, the knockouts before the first of its tables.
fn qualifying(play: &Play, stage: i32) -> bool {
    let table = (0..play.stage_count()).find(|k| play.stage(*k).is_some_and(|s| !s.knockout()));
    matches!(play.file.at("class.type").str(), Some("cup" | "super_cup")) && table.is_some_and(|table| stage < table as i32)
}

/// A result: what each of these clubs won in it goes into this season's account of the ranking the competition uses. The qualifying
/// rounds give nothing: who begins in them plays more matches than the champion.
pub(crate) unsafe fn count(play: &Play, stage: i32, clubs: &[Club], each: i64) {
    let Some((of, file)) = list_of(play.id, &play.file).filter(|_| !qualifying(play, stage)) else { return };
    let (name, year) = (state(&of), play.season.year);
    let mut kept = central_store::state(&name);
    if kept.is_null() {
        kept = object([("first", (year as i64).into()), ("seasons", Json::Obj(Vec::new()))]);
    }
    for club in clubs {
        let at = format!("seasons.{year}.{}", read_u32(club.addr()));
        let had = kept.at(&at).int().unwrap_or(0);
        kept.set(&at, had + each);
    }
    let old: Vec<String> = kept.get("seasons").members().iter().map(|s| s.0.clone()).filter(|y| y.parse::<i32>().is_ok_and(|y| y < year - seasons(&file))).collect();
    old.iter().for_each(|y| { kept.remove(&format!("seasons.{y}")); });
    central_store::set_state(&name, kept);
}

#[cfg(test)]
mod tests {
    use super::*;
    use cm0102_central::season::{numbered, Season};

    #[test]
    fn the_qualifying_rounds_give_nothing() {
        let of = |kind: &str, stages: &str| {
            let file = Json::parse(&format!(r#"{{"class": {{"type": "{kind}"}}, "stages": [{stages}]}}"#)).unwrap();
            let season = Season { stages: numbered(&file, &Season::default()), ..Season::default() };
            let play = Play { id: "x", file: Arc::new(file), season, mended: false, list_drawn: Default::default(), pots_drawn: Default::default() };
            (-1..3).filter(|k| qualifying(&play, *k)).collect::<Vec<_>>()
        };
        let (first, second, league, last) = (r#"{"type": "knockout", "stage": -1}"#, r#"{"type": "knockout", "stage": 0}"#, r#"{"type": "groups", "stage": 1, "count": 1}"#, r#"{"type": "knockout", "stage": 2}"#);
        assert_eq!(of("cup", &[first, second, league, last].join(", ")), [-1, 0]);
        assert_eq!(of("cup", &[first, second].join(", ")), [0; 0], "a cup of knockouts alone counts whole");
        assert_eq!(of("league", second), [0; 0]);
    }
}
