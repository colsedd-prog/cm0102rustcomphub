//! The clubs in the divisions of the player's files, before a career starts (docs/COMPETITION_FILES.md,
//! 3.5): the leagues the hub plays from a file of the player's, in every nation the career plays.

use super::central_data::{played_in, selected_nations, DataComp};
use super::central_play::Play;
use super::*;
use cm0102_central::entrants::holds;
use cm0102_central::json::{object, Json};
use cm0102_central::pack::{club_refs, ClubRef};
use cm0102_central::teams;
use std::sync::Mutex;

/// Whether the filings of `turnover.at_start` are done for the career being created.
static PLACED: AtomicBool = AtomicBool::new(false);

/// By the row of each club, whether the files of the career being created have it playing: a small database keeps it and
/// its people, as a club of a division (FORMATO §3.5).
static PLAYING: Mutex<Vec<bool>> = Mutex::new(Vec::new());

/// Whether the files of the career being created have the club playing (`trim_keeps_person`).
pub(crate) unsafe fn plays(club: Club) -> bool {
    PLAYING.lock().unwrap_or_else(|e| e.into_inner()).get(read_u32(club.addr()) as u32 as usize) == Some(&true)
}

/// The rows of those clubs (`database_trim_club_table`).
pub(crate) fn playing() -> Vec<i32> {
    PLAYING.lock().unwrap_or_else(|e| e.into_inner()).iter().enumerate().filter(|(_, plays)| **plays).map(|(row, _)| row as i32).collect()
}

/// The club a file cites: its youth team, in a competition of them.
pub(crate) unsafe fn cited_by(file: &Json, club: &Json, nation: Option<u32>) -> Option<u32> {
    if teams::youth(file) { central_youth::named(club, nation?) } else { central_names::club(club, nation) }
}

/// The clubs a file has playing: the ones it cites, but not in what its presets would put in it, in a country's rules of the
/// squads (`squad.clubs_sign_only`: whom a club signs, wherever it plays) nor in a ranking.
fn has_playing(file: &Json) -> impl Iterator<Item = ClubRef<'_>> {
    club_refs(file).into_iter().filter(|r| !["presets.", "squad.", "ranking."].iter().any(|of| r.path.starts_with(of)))
}

/// The clubs of the leagues that go by the second division of the club, and the ones the files of the career have playing.
unsafe fn who_plays() -> Vec<bool> {
    let mut plays = vec![false; read_i32(G_CLUB_COUNT).max(0) as u32 as usize];
    let by_the_second = |c: &DataComp| c.file.at("table.club_field").str() == Some("reserve_division");
    let states: Vec<u32> = selected_nations().into_iter().flat_map(|n| played_in(n)).filter(by_the_second).map(|c| c.record).collect();
    for (row, plays) in plays.iter_mut().enumerate().filter(|_| !states.is_empty()) {
        *plays = states.contains(&club_at(row as i32).reserve_division().addr());
    }
    for key in central_store::edited_keys().into_iter().filter(|key| central::active(key)) {
        let Some(file) = central::file(key).filter(|file| !central_data::left_out(key, file)) else { continue };
        let nation = key.strip_prefix("nation:").or(file.at("identity.nation").str()).and_then(central::nation_row);
        for cited in has_playing(&file) {
            if let Some(plays) = cited_by(&file, file.at(&cited.path), nation).and_then(|row| plays.get_mut(row as u32 as usize)) {
                *plays = true;
            }
        }
    }
    plays
}

/// Whether this career plays a competition.
unsafe fn in_play(comp: Competition) -> bool {
    !comp.is_null() && central_stages::comp_object(read_u32(comp.addr())) != 0
}

/// Whether a club plays a state league of this career and no division of it: option `manage_any_team` lets it be managed.
pub(crate) unsafe fn only_its_state(club: Club) -> bool {
    central::any() && !in_play(club.division()) && in_play(club.reserve_division())
}

/// The same club in the hands of a human. The game keeps no books of a club without a division, nor goes through every day of its players:
/// it never had to ask whether a human manages it.
pub(crate) unsafe fn human_in_its_state(club: Club) -> bool {
    let manager = club.manager();
    let human = !manager.is_null() && read_i32(manager.addr()) >= read_i32(G_STAFF_COUNT) - 16 && manager.club_job() == club;
    human && option_on!("manage_any_team") && only_its_state(club)
}

/// The division a club goes by on a list: its own, or its state's when this career plays that one alone.
pub(crate) unsafe fn division_shown(club: Club) -> Competition {
    if only_its_state(club) { club.reserve_division() } else { club.division() }
}

/// Whether `place` filed the clubs of this creation: a league's constructor then files none. It still does under
/// `CM_CENTRAL_DATA`, where the player has no file.
pub(crate) fn placed() -> bool {
    PLACED.load(Relaxed)
}

/// Where the career keeps what the lines of a league's list ask of the database (`if`), each question with its answer.
fn answers_of(id: &str) -> String {
    format!("{id}:lists")
}

/// Whether a line of a list holds (`if`): as the career began with (`keep_answers`), or asked now.
unsafe fn asked(play: &Play, line: &Json, nation: Option<u32>) -> bool {
    let what = line.get("if");
    let kept = central_store::with_state(&answers_of(play.id), |kept| kept.arr().iter().find(|k| k.get("if") == what).and_then(|k| k.get("holds").bool()));
    kept.unwrap_or_else(|| {
        let mut notes = Vec::new();
        let answer = holds(line, &super::central_world::Career, nation, &mut notes);
        notes.iter().for_each(|why| play.log(why));
        answer
    })
}

/// Keeps the answers of the lists of a league before any list moves a club: what they ask is where the database has the clubs,
/// and a list that is followed changes it, for the others of the same question and for the seasons to come.
unsafe fn keep_answers(play: &Play, nation: u32) {
    let lines = play.file.get("entrants").arr().iter().filter(|e| e.has("clubs") && e.has("if"));
    let answers: Vec<Json> = lines.map(|e| object([("if", e.get("if").clone()), ("holds", asked(play, e, Some(nation)).into())])).collect();
    if !answers.is_empty() {
        central_store::set_state(&answers_of(play.id), answers.into());
    }
}

/// The clubs a league's file lists for its season (`entrants[].clubs`; a line may say its years, `from_year` and `until`, and
/// what it asks of the database, `if`), each with the group the list puts it in (`group`, from 1). A line without years says
/// where the clubs are when the career begins (`at_start`); a dated one also in each season up to the one the career begins in
/// (`move_to_lists`).
unsafe fn listed(play: &Play, nation: Option<u32>, at_start: bool) -> Vec<(u32, Option<u32>)> {
    let year = play.season.year as i64;
    let swaps = nation.map_or(Vec::new(), |n| swaps_of(n, play.value("table.club_field").str() == Some("reserve_division")));
    let of_the_year = |e: &&Json| {
        let (from, until) = (e.get("from_year").int(), e.get("until").int());
        from.is_none_or(|y| y <= year) && until.is_none_or(|y| y >= year) && (at_start || from.or(until).is_some())
    };
    play.file.get("entrants").arr().iter().filter(of_the_year).filter(|e| asked(play, e, nation)).flat_map(|e| e.get("clubs").arr()).filter_map(|c| {
        let row = cited_by(&play.file, c, nation);
        if row.is_none() {
            play.log(&format!("the database has no club {}", central_names::names_of(c).first().unwrap_or(&"without a name")));
        }
        row.map(|row| (club_at(row as i32).addr(), c.get("group").int().and_then(|n| u32::try_from(n - 1).ok())))
    }).map(|(club, group)| (swapped(club, &swaps), group)).collect()
}

/// The clubs that change places before the career (`club_swaps` of the nation's file), two by two and in their order: in the divisions
/// (and the sections of them) or, with `state`, in the state leagues.
unsafe fn swaps_of(nation: u32, state: bool) -> Vec<[u32; 2]> {
    let files = central_store::nations().into_iter().filter(|(key, _)| central::nation_row(&key["nation:".len()..]) == Some(nation));
    files.flat_map(|(key, file)| file.get("club_swaps").arr().iter().filter(|s| (s.get("state").bool() == Some(true)) == state).filter_map(|s| {
        let rows: Vec<Option<u32>> = s.get("clubs").arr().iter().map(|c| central_names::club(c, Some(nation))).collect();
        match rows[..] {
            [Some(a), Some(b)] if a != b => Some([a, b].map(|row| club_at(row as i32).addr())),
            _ => {
                central::announce(format!("central: {}: club_swaps: {} is no pair of clubs of this database", key, s.get("clubs").text().split_whitespace().collect::<Vec<_>>().join(" ")));
                None
            }
        }
    }).collect::<Vec<_>>()).collect()
}

/// Whether a list of clubs is the one of all the clubs of a league, and not of the few that come in.
fn is_whole(listed: u32, asked: Option<i64>) -> bool {
    asked.is_none_or(|asked| 2 * listed as i64 >= asked)
}

/// Who has the place of a club once the swaps are made.
fn swapped(club: u32, swaps: &[[u32; 2]]) -> u32 {
    swaps.iter().fold(club, |at, [a, b]| if at == *a { *b } else if at == *b { *a } else { at })
}

/// Whether a nation has state leagues: the other division of a club is then its state league, and elsewhere the section of its division.
unsafe fn has_states(nation: u32) -> bool {
    played_in(nation).iter().any(|c| c.file.at("table.club_field").str() == Some("reserve_division"))
}

unsafe fn exchange([a, b]: [u32; 2], state: bool, by_state: bool) {
    for (_, field) in [(!state, club::DIVISION), (state || !by_state, club::RESERVE_DIVISION)].into_iter().filter(|f| f.0) {
        let was = read_usize(a + field);
        write_usize(a + field, read_usize(b + field));
        write_usize(b + field, was);
    }
}

/// The clubs found for a division whose clubs are chosen for a season: until the one the career begins in, as `find` finds them with the
/// swaps undone, and then the swaps made in the list, which would be undone by it.
pub(crate) unsafe fn chosen_with_swaps<N>(nation: u32, state: bool, year: i32, find: impl FnOnce() -> (Vec<u32>, N)) -> (Vec<u32>, N) {
    let swaps = if year > central_nation::first_calendar_year() { Vec::new() } else { swaps_of(nation, state) };
    let by_state = !swaps.is_empty() && has_states(nation);
    swaps.iter().rev().for_each(|two| exchange(*two, state, by_state));
    let (list, notes) = find();
    swaps.iter().for_each(|two| exchange(*two, state, by_state));
    (list.into_iter().map(|club| swapped(club, &swaps)).collect(), notes)
}

/// The swaps, in the database: before anything asks where a club plays, and once. The lists of the leagues follow them (`listed`).
unsafe fn swap_clubs(nation: u32) {
    let by_state = has_states(nation);
    for state in [false, true] {
        for [a, b] in swaps_of(nation, state) {
            exchange([a, b], state, by_state);
            central::announce(format!("central: {} change places{}", central_mend::names(&[a, b]), if state { " in the state leagues" } else { "" }));
        }
    }
}

/// The clubs of a season's groups in the order the groups take them, one after the other: the ones a list puts in a group
/// go to it, while it has room, and the others keep their order in what is left.
fn by_group(clubs: &[u32], sizes: &[u32], group_of: impl Fn(u32) -> Option<u32>) -> Vec<u32> {
    let mut groups: Vec<Vec<u32>> = vec![Vec::new(); sizes.len()];
    let mut others = Vec::new();
    for club in clubs {
        match group_of(*club).filter(|g| groups.get(*g as usize).is_some_and(|clubs| clubs.len() < (sizes[*g as usize] as usize))) {
            Some(g) => groups[g as usize].push(*club),
            None => others.push(*club),
        }
    }
    let mut others = others.into_iter();
    for (group, size) in groups.iter_mut().zip(sizes) {
        group.extend(others.by_ref().take((size - (group.len() as u32)) as usize));
    }
    groups.into_iter().flatten().chain(others).collect()
}

/// The same with the lists of the season of `play`; its clubs as they come when no list has a group.
pub(crate) unsafe fn in_their_groups(play: &Play, clubs: Vec<u32>, sizes: &[u32]) -> Vec<u32> {
    if !play.file.get("entrants").arr().iter().flat_map(|e| e.get("clubs").arr()).any(|c| c.has("group")) {
        return clubs;
    }
    let of = listed(play, play.file.at("identity.nation").str().and_then(central::nation_row), true);
    by_group(&clubs, sizes, |club| of.iter().find(|(c, _)| *c == club).and_then(|(_, group)| *group))
}

/// The clubs of a nation, without its national teams.
unsafe fn clubs_of(nation: u32) -> Vec<Club> {
    let record = read_usize(G_NATION_TABLE) + nation as u32 * nation::SIZE;
    (0..read_i32(G_CLUB_COUNT) - 2 * read_i32(G_NATION_COUNT)).map(|k| club_at(k as i32)).filter(|c| c.nation().addr() == record).collect()
}

/// Puts the clubs of the lists in their leagues: a league whose file lists clubs has those, and the others of its division
/// go to the level below. `leagues` of one nation, each in its season.
unsafe fn follow_lists(nation: u32, leagues: &mut Vec<(&DataComp, Play)>, at_start: bool) {
    let (of_nation, record) = (clubs_of(nation), read_usize(G_NATION_TABLE) + nation as u32 * nation::SIZE);
    // from the top down: the next level's own list then sends the ones it does not have further
    let levels: Vec<_> = leagues.iter().filter(|(league, play)| league.is_league() && play.value("rules.league_above").is_null())
        .flat_map(|(top, play)| central_turnover::ladder(top.record, play)).collect();
    leagues.sort_by_key(|(league, _)| levels.iter().position(|l| l.has(league.record)).unwrap_or(levels.len()));
    if at_start {
        leagues.iter().filter(|(_, play)| !central_turnover::chosen(play)).for_each(|(_, play)| keep_answers(play, nation));
    }
    let mut given: Vec<(u32, &str)> = Vec::new();
    for (league, play) in leagues.iter() {
        if central_turnover::chosen(play) {
            continue; // its clubs are chosen each year (`central_turnover::choose`)
        }
        // a state league has its clubs by their second division
        let state = play.value("table.club_field").str() == Some("reserve_division");
        let field = if state { club::RESERVE_DIVISION } else { club::DIVISION };
        let plays_in = |c: &Club, division: u32| read_usize(c.addr() + field) == division;
        let listed: Vec<u32> = listed(play, Some(nation), at_start).into_iter().map(|(club, _)| club).filter(|club| {
            let division = read_usize(club + field);
            let short = division != league.record && the_games(division);
            if short {
                play.log(&format!("the club of row {} stays in {}, which the game's own code plays with every club it has", read_u32(*club), central::id_of(division).unwrap_or_default()));
            }
            !short
        }).collect();
        if listed.is_empty() {
            continue;
        }
        // a list of a few clubs says who comes in, and the league keeps the ones it has: somebody who moves one club writes that one alone
        let whole = is_whole(listed.len() as u32, play.value("table.clubs").int());
        if !whole {
            play.log(&format!("a list of {} clubs: they come in, and the others stay", listed.len()));
        }
        let below = central_turnover::level_below(league.record, leagues);
        let out = if state { state_lower_division(league.record) } else { central_turnover::outside(record) };
        for club in of_nation.iter().filter(|c| whole && plays_in(c, league.record) && !listed.contains(&c.addr())).collect::<Vec<_>>() {
            let fewest = below.iter().copied().min_by_key(|d| of_nation.iter().filter(|c| plays_in(c, *d)).count());
            write_usize(club.addr() + field, fewest.unwrap_or(out));
        }
        for club in listed {
            if let Some((_, other)) = given.iter().find(|(c, _)| *c == club && !state) {
                play.log(&format!("the club of row {} is in the list of {} too: it plays here", read_u32(club), other));
            }
            if !state {
                given.push((club, league.id));
            }
            write_usize(club + field, league.record);
        }
    }
}

/// Between two seasons of the ladder `levels`: while the seasons are the ones before the player comes in, and the one he
/// begins in, the clubs are where the lists of the season `next` say, whatever the matches of the creation gave.
pub(crate) unsafe fn move_to_lists(top: League, levels: &[central_turnover::Level], next: i32) {
    if !central::any() || next > central_nation::first_calendar_year() {
        return;
    }
    let nation = read_u32(read_usize(top.competition().addr() + competition::NATION));
    let comps = played_in(nation);
    let mut leagues: Vec<(&DataComp, Play)> = comps.iter().filter(|c| c.is_division() && levels.iter().any(|l| l.has(c.record))).filter_map(|c| Some((c, Play::of(c.record, next)?))).collect();
    follow_lists(nation, &mut leagues, false);
}

/// A club the database gives no country (a second team, or one it has closed) that is in a division of a country the hub plays, or that the files
/// of the country name, is of that country, and a second team of its first one's: the game makes no player up for a club of no country, which would
/// line up nobody.
unsafe fn give_countries(nation: u32) {
    let ours = |n: Nation| !n.is_null() && read_u32(n.addr()) == nation;
    let files = central_store::edited_keys().into_iter().filter_map(central::file).filter(|f| f.at("identity.nation").str().and_then(central::nation_row) == Some(nation));
    let named: Vec<u32> = files.flat_map(|file| club_refs(&file).into_iter().filter(|r| !r.path.starts_with("presets.")).filter_map(|r| cited_by(&file, file.at(&r.path), Some(nation))).collect::<Vec<_>>()).collect();
    let mut given = Vec::new();
    for club in central_turnover::clubs().filter(|c| c.nation().is_null()) {
        let (division, first) = (club.division(), central_b_teams::first_team(club));
        let of = [if division.is_null() { Nation(0) } else { division.nation() }, if first.is_null() { Nation(0) } else { first.nation() }];
        if let Some(country) = of.into_iter().find(|n| ours(*n)).or_else(|| named.contains(&read_u32(club.addr())).then(|| central_people::nation_at(nation))) {
            club.set_nation(country);
            given.push(club.addr());
        }
    }
    if !given.is_empty() {
        central::announce(format!("central: {} clubs of no country are of the one they play in: {}", given.len(), central_mend::names(&given)));
    }
}

/// Puts the clubs where the files say: before the database throws away the people of the clubs with no division
/// (`first`: the filings of `turnover.at_start` are done only then, for `{"outside": ..}` cannot be done twice), and
/// again after its clubs are cut. First by the lists (`follow_lists`), then each league has as many as it plays with
/// (`central_turnover::settle`), ladder by ladder.
pub(crate) unsafe fn place(first: bool) {
    if first {
        PLACED.store(false, Relaxed);
        central_youth::make(); // the lists may cite them
    }
    // the first season of a league of the calendar year is the one of the career's first day, which `create_game` asks for only
    // after the clubs are cut: a career led from Brazil begins in December, with the season of the year after
    if first && central::any() {
        setup_set_game_start_date();
    }
    let (now, begins) = (read_u16(G_CURRENT_DATE_YEAR) as i32, read_u16(G_GAME_START_DATE_YEAR) as i32);
    // the year of the career's first day: `create_game` has yet to move the date back four weeks
    let first_day = begins - (read_i16(G_GAME_START_DATE) < 28) as i32;
    for nation in selected_nations() {
        if first && central::any() {
            swap_clubs(nation);
        }
        let comps = played_in(nation);
        let by = |year: &str| central::any() && comps.iter().any(|c| c.is_division() && c.file.at("constructor.year").str() == Some(year));
        let year = match () {
            _ if central::any() && central_nation::of_the_calendar(nation) || by("start_plus4_weeks") => begins.max(now),
            _ if by("start(0)") => first_day.max(now), // Scandinavia, South Korea and the United States: of the year of the first day
            _ => now,
        };
        let mut leagues: Vec<(&DataComp, Play)> = comps.iter().filter(|c| c.is_division()).filter_map(|c| Some((c, Play::of(c.record, year)?))).collect();
        if leagues.is_empty() {
            continue;
        }
        if first {
            leagues.iter().for_each(|(league, play)| central_turnover::file_clubs(league.record, play));
            PLACED.store(true, Relaxed);
        }
        give_countries(nation);
        let of_nation = clubs_of(nation);
        if central_nation::is_ours(nation) {
            let (lower, known) = (club_comp_record(read_u32(KEY_CLUB_COMP_A_LOWER_DIVISION) as u32), central_youth::known());
            // (not a youth team made for its competition: without a division no league takes it, `central_turnover::clubs`)
            of_nation.iter().filter(|c| c.division().is_null() && !known.made(read_u32(c.addr()) as u32)).for_each(|c| write_usize(c.addr() + club::DIVISION, lower));
        }
        follow_lists(nation, &mut leagues, true);
        for (top, play) in leagues.iter().filter(|(league, play)| league.is_league() && play.value("rules.league_above").is_null()) {
            let levels = central_turnover::ladder(top.record, play);
            if !play.by_state() {
                central_b_teams::first_day(&levels, &of_nation);
            }
            central_turnover::join(None, &levels, year);
            let moved = central_turnover::settle(None, &levels, |_| Some(year), |k| central_turnover::still_to_come(play, &levels, k));
            if !play.by_state() {
                central_turnover::keep_second_teams_below(None, &levels, |_| Some(year));
            }
            central_turnover::choose(None, &levels, year);
            central_turnover::split_at_start(play, &moved, |row| comps.iter().any(|c| c.row == row));
        }
        give_countries(nation); // the ones the lists brought in
    }
    let plays = if first && central::any() { who_plays() } else { Vec::new() };
    if plays.contains(&true) {
        central::announce(format!("central: {} clubs of the files of this career stay in a database of any size, with their people", plays.iter().filter(|p| **p).count()));
    }
    *PLAYING.lock().unwrap_or_else(|e| e.into_inner()) = plays;
}

/// Whether a division is a league that the game's own code plays in this career, and not a lower one the career does not
/// load: its table wants all of its clubs, so none goes to a league of the hub's.
unsafe fn the_games(division: u32) -> bool {
    if division == 0 || central::class_of(division).is_some() || central::off_comp(division) {
        return false;
    }
    let (nation, Some(id)) = (read_usize(division + competition::NATION), central::id_of(division)) else { return false };
    let selected = if nation == 0 { 0 } else { Nation(nation).league_selected() };
    let extra = |of: &str| central::file(&format!("nation:{}", of)).is_some_and(|f| f.get("competitions").arr().iter().any(|c| c.get("id").str() == Some(id) && c.get("extra_division").bool() == Some(true)));
    selected != 0 && central::original(id).is_some_and(|f| {
        f.at("class.type").str() == Some("league") && f.at("class.name_only").bool() != Some(true)
            && (selected & league_selected::LOWER_DIVISIONS_LOADED != 0 || !f.at("identity.nation").str().is_some_and(extra))
    })
}

/// The division below a state league of Brazil, whose clubs `turnover.state_exchange` brings up; none for another.
pub(crate) unsafe fn state_lower_division(league: u32) -> u32 {
    BRA_STATE_LEAGUE_KEYS.iter().position(|k| comp_record_of_key(*k) == league).map_or(0, |k| comp_record_of_key(BRA_STATE_LOWER_DIVISION_KEYS[k]))
}

#[cfg(test)]
mod tests {
    use super::{by_group, has_playing, is_whole, swapped};
    use cm0102_central::json::Json;

    #[test]
    fn short_lists() {
        assert_eq!([1, 9, 10, 20].map(|n| is_whole(n, Some(20))), [false, false, true, true]);
        assert!(is_whole(1, None));
    }

    #[test]
    fn swaps() {
        // 1 and 2 change places, and then 2 and 3: where 1 was there is 3
        let all = [[1, 2], [2, 3]];
        assert_eq!([1, 2, 3, 4].map(|club| swapped(club, &all)), [3, 1, 2, 4]);
    }

    #[test]
    fn a_rule_that_names_a_club_does_not_have_it_playing() {
        let spain = Json::parse(r#"{"kind": "nation", "id": "spa", "squad": {"clubs_sign_only": [{"clubs": ["Athletic"], "nations": ["spa"]}]}, "b_teams": {"pairs": [["First", "Second"]]},
            "presets": [{"id": "x", "patch": {"squad": {"clubs_sign_only": [{"clubs": ["Another"]}]}}}]}"#).unwrap();
        let cup = Json::parse(r#"{"kind": "competition", "id": "x_cup", "entrants": [{"clubs": ["Athletic"]}], "ranking": {"clubs": [{"club": "Real Madrid", "points": 9}]}}"#).unwrap();
        let names = |file: &Json| has_playing(file).map(|r| r.names[0].to_string()).collect::<Vec<_>>();
        assert_eq!((names(&spain), names(&cup)), (vec!["First".to_string(), "Second".to_string()], vec!["Athletic".to_string()]));
    }

    #[test]
    fn the_groups_of_a_list() {
        let of = |club: u32| [(7, 0), (3, 1), (5, 1), (4, 1), (9, 8)].iter().find(|(c, _)| *c == club).map(|(_, g)| *g);
        // the third one of the second group has no room in it, and a group there is not is none
        assert_eq!(by_group(&[1, 2, 3, 4, 5, 6, 7, 9], &[3, 2, 2], of), [7, 1, 2, 3, 4, 5, 6, 9]);
        assert_eq!(by_group(&[1, 2, 3], &[2, 2], |_| None), [1, 2, 3]);
        assert_eq!(by_group(&[1, 2], &[1], |_| Some(0)), [1, 2], "the ones over wait for the knockout");
    }
}
