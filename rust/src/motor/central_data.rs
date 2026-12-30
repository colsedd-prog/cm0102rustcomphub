//! What the parts of the competition hub have in common: the competitions of a nation that this career plays from their
//! files, the ladders that one engine plays whole, and what the hub does without, which the player is told once when the
//! career starts.

use super::*;
use cm0102_central::json::Json;
use cm0102_central::pack::{goes_with_the_leagues, of_another_size};
use std::sync::{Arc, Mutex};

/// A competition this career plays from its file.
#[derive(Clone)]
pub(crate) struct DataComp {
    pub(crate) id: &'static str,
    /// Its row in the club competition table, and the record there.
    pub(crate) row: u32,
    pub(crate) record: u32,
    pub(crate) file: Arc<Json>,
}

impl DataComp {
    /// The competition of an id; `None` for one the database does not have.
    pub(crate) unsafe fn of(id: &str) -> Option<DataComp> {
        let (row, file) = (central::row_of(id)?, central::file(id)?);
        let record = club_comp_record(row as u32);
        Some(DataComp { id: central::id_of(record)?, row, record, file })
    }

    pub(crate) fn is_league(&self) -> bool {
        self.file.at("class.type").str() == Some("league")
    }

    /// Whether it is a level of a ladder: a league, or a cup with groups whose clubs have it as their division.
    pub(crate) fn is_division(&self) -> bool {
        self.is_league() || self.file.at("class.type").str() == Some("group_cup") && self.file.at("table.division").str() == Some(self.id)
    }

    /// The leagues from the top of the country down, then the cups, which take their clubs from them.
    pub(crate) fn order(&self) -> (bool, bool, i64, &'static str) {
        (!self.is_league(), !self.file.at("rules.league_above").is_null(), self.file.at("identity.tier").int().unwrap_or(i64::MAX), self.id)
    }
}

/// Whether a nation plays a competition only when the career loads its lower divisions (`extra_division`, in the list of
/// the nation's file).
fn is_extra(nation: &str, id: &str) -> bool {
    central::file(&format!("nation:{}", nation)).is_some_and(|f| f.get("competitions").arr().iter().any(|c| c.get("id").str() == Some(id) && c.get("extra_division").bool() == Some(true)))
}

/// The competitions this career plays from their files among the ones `of` takes, in that order: the ones turned off are
/// out. Empty with the original's files.
unsafe fn played(of: impl Fn(&str, &Json) -> bool) -> Vec<DataComp> {
    if !central::any() {
        return Vec::new();
    }
    let ids = central::comp_ids().into_iter().filter(|id| central::file(id).is_some_and(|f| of(id, &f)));
    let mut out: Vec<DataComp> = ids.filter_map(|id| DataComp::of(id)).filter(|c| central::class_of(c.record).is_some() && !central::off_comp(c.record)).collect();
    out.sort_by_key(DataComp::order);
    out
}

/// Whether this career leaves a competition of a country out with its lower divisions, which it does not load.
pub(crate) unsafe fn left_out(id: &str, file: &Json) -> bool {
    let loads = |nation: u32| Nation(read_usize(G_NATION_TABLE) + nation as u32 * nation::SIZE).league_selected() & league_selected::LOWER_DIVISIONS_LOADED != 0;
    file.at("identity.nation").str().is_some_and(|of| is_extra(of, id) && !central::nation_row(of).is_some_and(loads))
}

/// The ones of the nation in row `nation`, without the lower divisions this career does not load.
pub(crate) unsafe fn played_in(nation: u32) -> Vec<DataComp> {
    played(|id, file| file.at("identity.nation").str().is_some_and(|of| central::nation_row(of) == Some(nation)) && !left_out(id, file))
}

/// The ones between nations that go with a row of the table of key nations: a continent's, or the world's. A league is
/// not one of them: its clubs are the ones of a division, and theirs is their country's.
pub(crate) unsafe fn played_between(row: u32) -> Vec<DataComp> {
    let mut out = played(|_, file| file.at("identity.nation").is_null());
    out.retain(|c| !c.is_league() && exe::key_nation_index_of_comp(c.record) as u32 == row);
    out
}

/// The rows of the nations whose leagues this career plays.
pub(crate) unsafe fn selected_nations() -> Vec<u32> {
    (0..key_rows() as i32).map(|k| read_usize(key_row(k))).filter(|n| *n != 0 && Nation(*n).league_selected() != 0).map(|n| read_u32(n)).collect()
}

/// The cups of the countries where a league of `by_data` has another number of clubs than the original's, or is new.
fn cups_of_other_sizes(files: &[(&'static str, Arc<Json>)], by_data: &[&str]) -> Vec<&'static str> {
    let nations: Vec<&str> = files.iter().filter(|(id, f)| by_data.contains(id) && of_another_size(id, f)).filter_map(|(_, f)| f.at("identity.nation").str()).collect();
    files.iter().filter(|(id, f)| goes_with_the_leagues(id, f) && f.at("identity.nation").str().is_some_and(|n| nations.contains(&n))).map(|(id, _)| *id).collect()
}

/// The cups one engine plays together, for the game's code of each writes its clubs into the object of another: the hub plays
/// the second ones when it plays one of the first.
const TOGETHER: [(&[&str], &[&str]); 2] = [
    (&["uefa_champions_league", "uefa_cup", "uefa_intertoto_cup"], &["uefa_champions_league", "uefa_cup", "uefa_intertoto_cup"]),
    (&["conmebol_libertadores"], &["fifa_intercontinental_cup"]),
];

/// Whether the hub plays `id` because it plays `other`.
pub(crate) fn goes_with(other: &str, id: &str) -> bool {
    TOGETHER.iter().any(|(first, then)| first.contains(&other) && then.contains(&id))
}

/// Whether the hub plays a competition for one the player gives it: a league of the same ladder, for one engine plays a
/// ladder whole (the game's code of a league and the hub's move the clubs each on its own count), a cup of a country
/// whose leagues have other numbers of clubs, or one of the cups that go together (`central::by_file` asks it).
pub(crate) fn goes_with_the_players(id: &str) -> bool {
    static OF: Mutex<Option<(u32, Vec<String>)>> = Mutex::new(None);
    if !central::any() {
        return false;
    }
    let now = central_store::generation();
    let mut of = OF.lock().unwrap_or_else(|e| e.into_inner());
    if of.as_ref().is_none_or(|(g, _)| *g != now) {
        let files: Vec<(&'static str, Arc<Json>)> = central::comp_ids().into_iter().filter_map(|id| Some((id, central::file(id)?))).collect();
        // the player's: with "engine": "data", or one the game has no code of
        let ours = |id: &str, f: &Json| central::edited(id) && (central::original(id).is_none() || f.get("engine").str() == Some("data"));
        let by_data: Vec<&str> = files.iter().filter(|(id, f)| ours(id, f)).map(|(id, _)| *id).collect();
        let mut ids: Vec<String> = ladders(&files).into_iter().filter(|l| l.iter().any(|id| by_data.contains(&id.as_str()))).flatten().collect();
        for id in ids.iter().filter(|id| !by_data.contains(&id.as_str())) {
            central::announce(format!("central: {} is played from its file too: another league of its ladder is", id));
        }
        let leagues: Vec<&str> = by_data.iter().copied().chain(ids.iter().map(String::as_str)).collect();
        let cups = cups_of_other_sizes(&files, &leagues);
        for id in cups.iter().filter(|id| !by_data.contains(id)) {
            central::announce(format!("central: {} is played from its file too: a league of its country has another number of clubs", id));
        }
        ids.extend(cups.into_iter().map(str::to_string));
        // and the ones of a country whose second teams stay out of them: the game's code knows only its own pairs
        let out = central_b_teams::countries_out();
        ids.extend(files.iter().filter(|(id, f)| goes_with_the_leagues(id, f) && f.at("class.modes.sections").is_null() && f.at("identity.nation").str().is_some_and(|n| out.contains(&n))).map(|(id, _)| id.to_string()));
        for id in files.iter().map(|(id, _)| *id).filter(|id| !by_data.contains(id) && by_data.iter().any(|other| goes_with(other, id))) {
            central::announce(format!("central: {} is played from its file too: a cup that goes with it is", id));
            ids.push(id.to_string());
        }
        *of = Some((now, ids));
    }
    of.as_ref().is_some_and(|(_, ids)| ids.iter().any(|x| x == id))
}

/// The ladders of the leagues with none above: the ids of the league and of the ones it turns over with, by
/// `turnover.ladder` or, without it, by the links down.
fn ladders(files: &[(&'static str, Arc<Json>)]) -> Vec<Vec<String>> {
    let of = |id: &str| files.iter().find(|(k, _)| *k == id).map(|(_, f)| f);
    let below = |f: &Json| f.at("rules.league_below").str().or(f.at("rules.league_below.id").str()).map(str::to_string);
    let tops = files.iter().filter(|(_, f)| f.at("class.type").str() == Some("league") && f.at("rules.league_above").is_null());
    tops.map(|(top, f)| {
        let mut ladder = vec![top.to_string()];
        ladder.extend(ladder_ids(f.at("turnover.ladder")));
        if ladder.len() == 1 {
            while let Some(next) = of(&ladder[ladder.len() - 1]).and_then(|f| below(f)).filter(|n| !ladder.contains(n)) {
                ladder.push(next);
            }
        }
        ladder.retain(|id| of(id).is_some());
        ladder
    }).filter(|l| l.len() > 1).collect()
}

/// Every id a `turnover.ladder` names, whatever the shape of its levels.
fn ladder_ids(v: &Json) -> Vec<String> {
    let own = v.str().or(v.get("id").str()).map(str::to_string);
    let division = Some(v.get("division")).filter(|d| !d.is_null());
    own.into_iter().chain(v.arr().iter().chain(division).flat_map(ladder_ids)).collect()
}

static REFUSED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Something of the player's files that the game does without: in the log now, and in one box when the career starts
/// (`central_gate::tell`).
pub(crate) fn refuse(what: String) {
    let mut list = REFUSED.lock().unwrap_or_else(|e| e.into_inner());
    if !list.contains(&what) {
        central::announce(format!("central: {}", what));
        list.push(what);
    }
}

/// Something for the same box that the log has in other words.
pub(crate) fn tell(what: String) {
    let mut list = REFUSED.lock().unwrap_or_else(|e| e.into_inner());
    if !list.contains(&what) {
        list.push(what);
    }
}

/// What was refused since the last time it was asked.
pub(crate) fn refused() -> Vec<String> {
    core::mem::take(&mut *REFUSED.lock().unwrap_or_else(|e| e.into_inner()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The cups of Europe go together, and the Intercontinental Cup with the Libertadores; the library has them of types the
    /// hub plays.
    #[test]
    fn the_cups_that_go_together() {
        assert!(goes_with("uefa_cup", "uefa_champions_league") && goes_with("conmebol_libertadores", "fifa_intercontinental_cup"));
        assert!(!goes_with("fifa_intercontinental_cup", "conmebol_libertadores") && !goes_with("uefa_cup", "uefa_super_cup"));
        for id in TOGETHER.iter().flat_map(|(_, then)| then.iter()) {
            let kind = central::original(id).and_then(|f| f.at("class.type").str().map(str::to_string));
            assert!(kind.as_deref().is_some_and(|kind| cm0102_central::rules::PLAYED.contains(&kind)), "{id}: {kind:?}");
        }
    }

    #[test]
    fn the_ids_of_a_ladder() {
        let ladder = Json::parse(r#"["a", ["b", "c"], {"division": "d", "section": "x"}, {"id": "e", "if": "lower_divisions_loaded"}, {"others": true}, {"db": "Z"}]"#).unwrap();
        assert_eq!(ladder_ids(&ladder), ["a", "b", "c", "d", "e"]);
        assert!(ladder_ids(&Json::Null).is_empty());
        let league = |above: &str, below: &str| Arc::new(Json::parse(&format!(r#"{{"class": {{"type": "league"}}, "rules": {{"league_above": {}, "league_below": {}}}}}"#, above, below)).unwrap());
        let files = [("a", league("null", "\"b\"")), ("b", league("\"a\"", r#"{"id": "c", "if": "lower_divisions_loaded"}"#)), ("c", league("\"b\"", "null")), ("z", league("null", "null"))];
        assert_eq!(ladders(&files), [["a", "b", "c"]]);
    }

    #[test]
    fn the_cups_of_a_league_of_another_size() {
        let of = |id: &str| central::original(id).unwrap();
        let resized = |id: &str| { let mut f = (*of(id)).clone(); f.set("table.clubs", 10i64); Arc::new(f) };
        let files = |league: Arc<Json>| [("den_prm", league), ("den_cup", of("den_cup")), ("fin_cup", of("fin_cup")), ("eng_prm", resized("eng_prm")), ("eng_fa_cup", of("eng_fa_cup"))];
        assert!(cups_of_other_sizes(&files(of("den_prm")), &["den_prm"]).is_empty());
        assert_eq!(cups_of_other_sizes(&files(resized("den_prm")), &["den_prm"]), ["den_cup"]);
        assert!(cups_of_other_sizes(&files(resized("den_prm")), &["eng_prm"]).is_empty()); // the FA Cup's own code finds its clubs
    }
}
