//! What the rest of the game expects of a cup between clubs of several nations, done for the ones the hub plays
//! (docs/COMPETITION_FILES.md, 3.5): the places of the year are given out, the clubs that enter have the mark
//! of the cup until they go out of it, the results count for the nations in UEFA's coefficient, and a match or a stage pays.
//!
//! The mark is `club::CONTINENTAL_COMP_ID`, the row of the one continental cup a club is in this season, with the round it
//! enters in beside it (`club::EURO_SEEDING`). The national cups spare the clubs that have one, the boards set their goals
//! by it, the squads for Europe are registered by it and the players' wishes read it. The game gives the year's places out
//! once a year, whoever asks first: it takes every mark of the continent away and gives the new ones.

use super::central_play::Play;
use super::central_stages::Stage;
use super::*;
use cm0102_central::entrants;
use cm0102_central::json::Json;
use cm0102_central::rounds::CUP_RECORD;
use cm0102_central::rules::of_nations;
use cm0102_central::season::{value, Season};

/// The rows of the club cups of Europe and of South America in the table of key nations (`KEY_NATION_ROWS`).
const EUROPE: u32 = 3;
const SOUTH_AMERICA: u32 = 5;

/// The cups whose code asks for the year's places, by their row.
const ASK: [(u32, &[u32]); 2] = [
    (EUROPE, &[KEY_CLUB_COMP_UEFA_EUROPEAN_CHAMPIONS_LEAGUE, KEY_CLUB_COMP_UEFA_CUP, KEY_CLUB_COMP_INTER_TOTO_CUP]),
    (SOUTH_AMERICA, &[KEY_CLUB_COMP_SOUTH_AMERICAN_COPA_LIBERTADORES]),
];

/// Before the cups of a row start their new season: the places of the year, when the hub plays one of the cups whose code
/// asks for them. The ones the game's code still plays ask again and find it done.
pub(crate) unsafe fn season_turns(row: u32) {
    if ASK.iter().any(|(k, cups)| *k == row && cups.iter().any(|key| central::plays(*key).is_some())) {
        give_places(row);
    }
}

/// Nobody has a place in a career without a country of the continent, where the game makes none of its cups: the mark would be of a cup
/// that is not there, and the transfer market reads the table of the cup of a marked club.
unsafe fn give_places(row: u32) {
    let cups = if row == EUROPE { &EUROPEAN_CLUB_COMPS } else { &SOUTH_AMERICAN_CLUB_COMPS };
    if key_nation_comp_count(key_row(row as i32), cups).is_none() {
        return;
    }
    if row == EUROPE {
        european_turnover_update_seeding();
    } else if read_usize(G_CONMEBOL_SEEDING) != 0 {
        update_for_new_season(read_usize(G_CONMEBOL_SEEDING), 0);
    }
}

/// The news of who qualified for Europe waits for cups that choose their own clubs (`given_out`): in the state of the career, which may
/// be saved, or left, before the next day.
const NEWS_WAIT: &str = "europe_news_waits";

/// After the game gave out the year's places of a row's cups, and before its news of it: the cups the hub plays whose file
/// says who enters, and not that distribution, take the marks back, so that they choose among everyone. Whether there was one. A cup
/// that is not held marks nobody.
pub(crate) unsafe fn given_out(row: u32) -> bool {
    let year = Season { year: read_u16(G_CURRENT_DATE_YEAR) as i32, ..Season::default() };
    let chooses = |file: &Json| !entrants::given_out(file, value(file, "entrants", &year).map_or(&[][..], Json::arr));
    let keys = || ASK.iter().filter(|(k, _)| *k == row).flat_map(|(_, cups)| cups.iter());
    let choose: Vec<u32> = keys().filter(|key| central::plays(**key).is_some()).map(|key| read_u32(*key)).filter(|cup| central::hub_id_of(*cup).and_then(central::file).is_some_and(|file| chooses(&file))).collect();
    // (nobody plays a cup that is off, and the game reads the season of the cup of a marked club; one the database lacks has no row)
    let off = keys().filter(|key| central::off(**key)).map(|key| read_u32(*key)).filter(|cup| *cup != u32::MAX);
    choose.iter().copied().chain(off).for_each(|cup| take_back(cup, &[]));
    if row == EUROPE && !choose.is_empty() {
        central_store::set_state(NEWS_WAIT, true.into());
    }
    !choose.is_empty()
}

/// The news of who qualified for Europe, a day later than the game's when the cups of the year chose their own clubs.
pub(crate) unsafe fn tell_qualifiers() {
    if !central_store::with_state(NEWS_WAIT, |waits| waits.bool() == Some(true)) {
        return;
    }
    central_store::set_state(NEWS_WAIT, Json::Null);
    if read_usize(G_UEFA_SEEDING) != 0 {
        exe::uefa_post_qualifiers_news(read_usize(G_UEFA_SEEDING));
        if central_check::on() {
            linha(&format!("central: who qualified for Europe is told on day {}: {} clubs of the countries of the career", read_i16(G_CURRENT_DATE), european_qualified_clubs().len()));
        }
    }
}

/// Before a cup made at the start of a career looks for its clubs: the places of the year, which a source may ask for. In
/// a career that is under way the turnover of the continent gave them (`season_turns`): a cup with a day of its own may come
/// in another year than theirs. Not one of national teams, which is held without the cups of the continent's clubs: the
/// marks would be of a cup nobody plays, and the game reads the season of the cup of a marked club. Nor in a career that another
/// version saved: the marks are the season's.
pub(crate) unsafe fn before_entrants(this: u32, play: &Play) {
    if of_nations(&play.file) || central_foreign::loading() || central_stages::comp_object(read_u32(League(this).competition().addr())) != 0 {
        return;
    }
    match play.value("identity.confederation").str() {
        Some("uefa") => give_places(EUROPE),
        Some("conmebol") => give_places(SOUTH_AMERICA),
        _ => {}
    }
}

/// The row that is the mark of a cup, and whether its clubs keep it until the season ends (`"mark": "season"`); `None` for
/// a cup that marks nobody.
unsafe fn mark(play: &Play) -> Option<(u32, bool)> {
    if opt_legends::alone() {
        return opt_legends::is_the_cup(play).then(|| central::row_of(play.id)).flatten().map(|row| (row, false)); // (his cup marks its clubs, of one nation as they are)
    }
    let said = play.value("mark");
    let season = said.str() == Some("season");
    (season || said.bool() == Some(true)).then(|| central::row_of(play.id)).flatten().map(|row| (row, season))
}

/// Whether a club may come into a cup for a place that nobody has: one that marks its clubs takes none of another such cup.
pub(crate) unsafe fn free(play: &Play, club: u32) -> bool {
    mark(play).is_none_or(|(row, _)| [u32::MAX, row].contains(&Club(club).continental_comp_id()))
}

/// The nation's entry in UEFA's table of coefficients; `None` outside Europe.
unsafe fn uefa_entry(club: Club) -> Option<u32> {
    let (seeding, nation) = (read_usize(G_UEFA_SEEDING), club.nation().addr());
    if seeding == 0 || nation == 0 {
        return None;
    }
    (0..read_i8(seeding + uefa_seeding::NATION_COUNT) as i32).map(|k| seeding_nation_entry(seeding, k)).find(|e| read_usize(e + 4) == nation)
}

/// Points for the nation of a club in this season's coefficient.
unsafe fn points(club: Club, n: i64) {
    if let Some(at) = uefa_entry(club).filter(|_| n != 0).map(|e| e + uefa_seeding_nation::SEASON_POINTS) {
        write_i16(at, read_i16(at).wrapping_add(n as i16));
    }
}

/// One club more or less of its nation in Europe this season: the points of the nation are shared by so many.
unsafe fn count(club: Club, more: i8) {
    if let Some(at) = uefa_entry(club).map(|e| e + uefa_seeding_nation::CLUBS_IN_CUPS) {
        write_u8(at, read_u8(at).wrapping_add(more as u8));
    }
}

/// The clubs with the mark of a cup.
unsafe fn marked(row: u32) -> impl Iterator<Item = Club> {
    let all = (read_i32(G_CLUB_COUNT) - 2 * read_i32(G_NATION_COUNT)).max(0) as i32;
    (0..all).map(|k| club_at(k)).filter(move |c| c.continental_comp_id() == row)
}

/// The clubs with the mark of a cup lose it, but for the ones that enter.
unsafe fn take_back(row: u32, clubs: &[(u32, u8)]) {
    for club in marked(row).filter(|c| !clubs.iter().any(|e| e.0 == c.addr())) {
        club.set_continental_comp_id(u32::MAX);
        count(club, -1);
    }
}

/// The clubs of a new season, each with the round it enters in: they get the mark, and the ones that had it and do not
/// enter lose it; with no clubs, for a cup that is not held, nobody keeps it.
pub(crate) unsafe fn entered(play: &Play, clubs: &[(u32, u8)]) {
    if central_check::on() && play.value("identity.nation").is_null() {
        let of = |c: &(u32, u8)| format!("{} ({}, {})", central_mend::names(&[c.0]), country(Club(c.0)), c.1);
        play.log(&format!("{} enter: {}", clubs.len(), clubs.iter().map(of).collect::<Vec<_>>().join(", ")));
    }
    let Some((row, _)) = mark(play) else { return };
    take_back(row, clubs);
    for (club, round) in clubs.iter().map(|(c, r)| (Club(*c), *r)).filter(|(c, _)| c.continental_comp_id() != row) {
        if club.continental_comp_id() == u32::MAX {
            count(club, 1);
        }
        club.set_continental_comp_id(row);
        club.set_euro_seeding(round.max(1));
    }
    if opt_legends::alone() {
        opt_legends::seed(clubs);
    }
}

/// The name of a club's country, for the test's log.
unsafe fn country(club: Club) -> String {
    let nation = club.nation().addr();
    if nation == 0 { "-".to_string() } else { central_names::text(nation + nation::SHORT_NAME) }
}

/// Whether a club is out of a cup with what a knockout decided for it: beaten (2, 0xff) or, in the last stage, the winner (1).
fn is_out(last: bool, outcome: u8) -> bool {
    matches!(outcome, 2 | 0xff) || last && outcome == 1
}

/// A club told what a stage decided for it (`comp_vtable::UPDATE_STAFF_RECORDS_FOR_STATUS`): beaten in a knockout, it has no mark. One
/// a table leaves out may have matches in it still, and keeps the mark until the next stages are made (`went_on`), as in the game's
/// own cups. One that goes on in another cup gets that one's when it comes to its stage (`arrived`).
pub(crate) unsafe fn decided(this: u32, play: &Play, club: u32, outcome: u32, stage: u32) {
    let Some((row, false)) = mark(play) else { return };
    let (club, stage) = (Club(club), stage as u8 as i8 as i32);
    let object = if stage < 0 { this } else { read_usize(League(this).stages() + 4 * stage as u32) };
    let table = object != 0 && League(object).comp_type() == comp_type::LEAGUE;
    if !table && club.continental_comp_id() == row && is_out(stage + 1 == play.stage_count() as i32, outcome as u8) {
        club.set_continental_comp_id(u32::MAX);
    }
}

/// The next stages of a cup are made: a club that is in none of them, and that none to come has a place for, has no mark any more.
pub(crate) unsafe fn went_on(league: League, play: &Play) {
    let Some((row, false)) = mark(play) else { return };
    let still = central_stages::still_in(league, play);
    marked(row).filter(|c| !still.contains(&c.addr())).for_each(|c| c.set_continental_comp_id(u32::MAX));
}

/// A cup is over: nobody is in it.
pub(crate) unsafe fn closed(this: u32) {
    if let Some((row, false)) = Play::at(this).and_then(|play| mark(&play)) {
        marked(row).for_each(|c| c.set_continental_comp_id(u32::MAX));
    }
}

/// The clubs of a table or of a knockout just made: each has the mark (it may come from another cup), and gets what the
/// stage gives for being in it: points for its nation (`coefficient`) and money (`prize_on_entry`), which the news tell with
/// the `label` of the stage.
pub(crate) unsafe fn arrived(comp: League, play: &Play, clubs: &[u32], [gives, prize, label]: [&Json; 3]) {
    if central_check::on() && play.value("identity.nation").is_null() {
        play.log(&format!("stage {}: {} clubs, {} points, {} each: {}", comp.current_stage() as i32, clubs.len(), gives.int().unwrap_or(0), prize.int().unwrap_or(0), central_mend::names(clubs)));
    }
    let row = mark(play).map(|(row, _)| row);
    let book = if comp.comp_type() == comp_type::LEAGUE { 0 } else { comp.entrant_book() };
    let (gives, prize) = (gives.int().unwrap_or(0), prize.int().unwrap_or(0) as i32);
    for club in clubs.iter().map(|c| Club(*c)).filter(|c| !c.is_null()) {
        if let Some(row) = row.filter(|row| club.continental_comp_id() != *row) {
            club.set_continental_comp_id(row);
        }
        if book != 0 && !central_groups::book(comp).contains(&club.addr()) {
            // what the page of the seeds says of one that comes from another cup: the Intertoto (4), the European Cup (5)
            let from = |(key, code): &(u32, u8)| {
                let cup = central_stages::comp_object(read_u32(*key));
                (cup != 0 && cup != comp.addr() && club_in_competition(cup, club.addr()) != 0).then_some(*code)
            };
            entrant_book_append(comp.addr(), club.addr(), [(KEY_CLUB_COMP_INTER_TOTO_CUP, 4), (KEY_CLUB_COMP_UEFA_EUROPEAN_CHAMPIONS_LEAGUE, 5)].iter().find_map(from).unwrap_or(3));
        }
        points(club, gives);
        if prize > 0 && pay(club, prize) {
            exe::comp_send_prize_money_news(comp, club, prize, 0, -1, label.int().unwrap_or(0) as u32, 0u32, -2);
        }
    }
}

/// What a cup of several stages does with a club that a stage before the last one decides: 6 through to the next one, 0xfe
/// out, as the game says it of a group; 0 for the winner of a round that is not the last of its knockout.
fn between(outcome: u8, knockout: bool) -> u8 {
    match (outcome, knockout) {
        (0 | 1 | 6, false) | (1, true) => 6,
        (3 | 0xfe, false) | (2 | 0xff, true) => 0xfe,
        (other, _) => other,
    }
}

/// The stages that come after stage `k` (−1: the cup's own) together, the next of its phases; not the groups only shown, which are
/// inside a table.
pub(crate) fn next_stages(play: &Play, k: i32) -> Vec<Stage<'_>> {
    let of = |k: i32| if k < 0 { Some(0) } else { play.stage(k as u32).and_then(|s| s.phase()) };
    let phase = of(k);
    let next = (k + 1..play.stage_count() as i32).find(|n| of(*n) != phase).map(&of);
    (0..play.stage_count()).filter(|n| next.is_some_and(|next| of(*n as i32) == next)).filter_map(|n| play.stage(n)).filter(|s| !s.shown_only()).collect()
}

/// A word of a round of a knockout, as the game has it.
fn word(round: &[u8], at: u32) -> u32 {
    u16::from_le_bytes([round[at as usize], round[(at + 1) as usize]]) as u32
}

/// How many clubs play a stage.
pub(crate) fn size(stage: &Stage) -> u32 {
    if stage.knockout() { stage.rounds().unwrap_or_default().chunks_exact(CUP_RECORD).map(|r| word(r, cup_round::NEW_TEAMS)).sum() } else { stage.size() }
}

/// The places of a club (now, at best, at worst) counted in the whole cup, which the board and the screens read. A stage has
/// so many of each place as it has groups, and its first places go through: at best they win the cup, and at the worst they
/// are the last of the next stage. The others come after everyone the next stages have.
pub(crate) fn progress(play: &Play, stage: u32, places: [u32; 3]) -> [u32; 3] {
    let k = stage as u8 as i8 as i32;
    let next = next_stages(play, k);
    if next.is_empty() {
        return places;
    }
    let after = |stages: &[Stage]| stages.iter().map(size).sum::<u32>() as u32;
    let of_all = |k: i32, place: u32, later: u32, goes_through: u32| {
        let own = if k < 0 { None } else { play.stage(k as u32) };
        // (groups side by side, the places of each that go through)
        let (groups, goes) = match own.filter(|s| !s.knockout()) {
            Some(own) => ((0..play.stage_count()).filter(|n| play.stage(*n).is_some_and(|s| !s.knockout() && !s.shown_only() && s.phase() == own.phase())).count() as u32, own.through()),
            None => {
                let rounds = if k < 0 { play.rounds(false) } else { play.stage(k as u32).and_then(|s| s.rounds().ok()) }.unwrap_or_default();
                (1, rounds.chunks_exact(CUP_RECORD).last().map_or(1, |r| word(r, cup_round::TIES)) as u32)
            }
        };
        match place {
            0 => 0,
            p if p <= goes => goes_through,
            p => (later + (p - goes - 1) * groups + 1).min(255),
        }
    };
    // the last place of the next stage: of its table, or of the ones beaten in the first round of its knockout
    let (to, beyond) = (&next[0], next_stages(play, next[0].number_in_game() as i32));
    let ties = || to.rounds().unwrap_or_default().chunks_exact(CUP_RECORD).next().map_or(1, |r| word(r, cup_round::TIES)) as u32;
    let last = match (to.knockout(), beyond.is_empty()) {
        (false, _) => of_all(to.number_in_game() as i32, to.size() as u32, after(&beyond), 1),
        (true, true) => ties() + 1,
        (true, false) => after(&beyond) + 1,
    };
    let later = after(&next);
    let [now, best, worst] = places.map(|p| p as u8 as u32);
    [of_all(k, now, later, if k < 0 { last } else { now }), of_all(k, best, later, 1), of_all(k, worst, later, last)]
}

/// The records of the people of a club in a cup of several stages: each stage before the last one says who goes through to
/// the next and who does not, the last one is a cup's.
pub(crate) unsafe fn stage_records(this: u32, play: &Play, club: u32, outcome: u32, stage: u32, game: u32, last: u32) -> u32 {
    if opt_legends::alone() {
        return opt_legends::cup_records(this, club, outcome as u8, stage as u8 as i8 as i32, game, last);
    }
    let (k, comp, game) = (stage as u8 as i8 as i32, League(this).competition().addr(), Fixture(game));
    let next = next_stages(play, k);
    let own = if k < 0 { None } else { play.stage(k as u32) };
    let knockout = k < 0 || central_stages::is_knockout(League(this), play, k as u32);
    let rounds = own.as_ref().map_or_else(|| play.rounds(false), |s| s.rounds().ok()).unwrap_or_default();
    let count = (rounds.len() / CUP_RECORD) as u32;
    if next.is_empty() {
        return if knockout { group_cup_staff_records(this, club, outcome, stage, game.addr(), last, k as i8, 0, count, "hub cup of stages") } else { 0 };
    }
    // how a qualifying round weighs in a career: a little, and more the later it is; a table of clubs as the game's groups
    let weight = |round: i16| scale_by_round(1, 0x14, round, count.max(1));
    match between(outcome as u8, knockout) {
        6 => {
            let to = next.first().filter(|s| s.knockout()).and_then(|s| s.rounds().ok());
            // (1052: the group stage)
            let (label, round) = to.map_or((1052, 0), |rounds| (0, word(&rounds, cup_round::ROUND_CODE) as u32));
            european_cup_add_qualified_record(club, comp, label, round, if knockout { weight(game.round_number()) } else { 0x32 });
        }
        0xfe if knockout => european_cup_add_knocked_out_record(club, comp, game.round_prefix() as u16 as u32, game.round_name() as u16 as u32, weight(game.round_number())),
        0xfe => european_cup_add_failed_to_qualify_record(club, comp, 1052, 0x32),
        0 if knockout => {
            let to = rounds.chunks_exact(CUP_RECORD).nth((game.round_number().max(0) as u32 + 1) as usize).map_or(0, |r| word(r, cup_round::ROUND_CODE) as u32);
            european_cup_add_qualified_record(club, comp, game.round_prefix() as u16 as u32, to, weight(game.round_number()));
        }
        _ => {}
    }
    0
}

/// "qualify for Phase 1" of the game's Champions League: through to the groups.
const THROUGH_TO_THE_GROUPS: u32 = 0x9c4a1c;

/// What the news say of a club in a cup of several stages, by what its stage decided.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn stage_news(this: u32, play: &Play, club_id: u32, outcome: u32, stage: u32, [a4, a5, a6, a8]: [u32; 4], news: u32, text: u32) {
    if opt_legends::alone() {
        return exe::comp_build_fate_news_text(this, club_id, outcome, stage as u8 as i8 as i32, a4, a5 as u32, a6, 0, a8, news, text); // (his cup has the game's own words)
    }
    let k = stage as u8 as i8 as i32;
    let next = next_stages(play, k);
    // (a stage the file does not have, of a season that goes on from another version's save: only what a match decided comes with one)
    let knockout = k < 0 || play.stage(k as u32).map_or(a5 != 0, |s| s.knockout());
    if !knockout {
        let said = if next.is_empty() { outcome as u8 } else { between(outcome as u8, false) };
        return central_groups::group_news(this, club_id, said as u32, stage, [a4, a5, a6, a8], news, text, next.first().filter(|s| s.knockout()));
    }
    let comp = League(this).competition();
    if news == 0 && outcome as u8 == 1 && next.first().is_some_and(|s| !s.knockout()) {
        return european_cup_fate_text(text, club_id, THROUGH_TO_THE_GROUPS, comp.short_gender_name() as u8, comp.short_name_addr(), comp.addr());
    }
    exe::comp_build_fate_news_text(this, club_id, outcome, k, a4, a5 as u32, a6, 0, a8, news, text)
}

/// The clubs of a cup, for the squads registered for Europe and the screens: the ones of its stages and, but for the first
/// registration (`step` 1, before the qualifying rounds), the ones that wait for a later stage.
pub(crate) unsafe extern "thiscall" fn club_list(this: u32, out: *mut u32, step: u32) -> u16 {
    const MOST: u16 = 200; // the game's list
    let mut n = comp_collect_club_list(this, out, step);
    if step as u8 == 1 || *out == 0 || Play::at(this).is_none_or(|play| mark(&play).is_none()) {
        return n;
    }
    for club in central_groups::book(League(this)) {
        if club != 0 && n < MOST && !(0..n as u32).any(|k| read_usize(*out + 4 * k) == club) {
            write_usize(*out + 4 * n as u32, club);
            n += 1;
        }
    }
    n
}

/// What the cups paid since the last line of the test's log (`told`), in thousands.
static PAID: AtomicU32 = AtomicU32::new(0);

/// Prize money for a club; false when the game has no accounts of it yet.
unsafe fn pay(club: Club, amount: i32) -> bool {
    let account = if read_usize(G_FINANCE_TABLE) == 0 { 0 } else { european_cup_club_finance(club.addr()) };
    if account != 0 {
        european_cup_add_prize_money(account, amount);
        PAID.fetch_add((amount / 1000) as u32, Relaxed);
    }
    account != 0
}

/// Who won a match: 0 the home side, 1 the other, `None` a draw; with extra time, after it.
fn winner(goals: [i8; 2], extra: [i8; 2]) -> Option<u32> {
    let [home, away] = if extra[0] != -1 { extra } else { goals };
    (home != away).then_some((home < away) as u32)
}

/// Who gets the points of a match, and how many: the winner two, or each side of a draw one.
unsafe fn shared(f: Fixture) -> (Vec<Club>, i64) {
    let sides = [f.home_club(), f.away_club()];
    let won = winner([f.home_goals() as i8, f.away_goals() as i8], [f.home_goals_extra_time() as i8, f.away_goals_extra_time() as i8]);
    (won.map_or(sides.to_vec(), |k| vec![sides[k as usize]]), if won.is_some() { 2 } else { 1 })
}

/// A result in the ranking of clubs the competition goes by (`ranking`).
pub(crate) unsafe fn ranking_result(this: u32, fixture: u32) {
    if let Some(play) = Play::at(this).filter(|play| fixture != 0 && !play.file.get("ranking").is_null()) {
        let (clubs, each) = shared(Fixture(fixture));
        central_ranking::count(&play, Fixture(fixture).stage_index() as i8 as i32, &clubs, each);
    }
}

/// A result, before the table or the knockout has it: two points for the nation of the winner or one for each side's
/// (`"coefficient": true`), the same in the ranking of clubs (`ranking`), and what the match pays.
pub(crate) unsafe fn result(this: u32, fixture: u32) {
    let Some(play) = Play::at(this).filter(|_| fixture != 0) else { return };
    let f = Fixture(fixture);
    let (of_it, each) = shared(f);
    if play.value("coefficient").bool() == Some(true) {
        of_it.iter().for_each(|club| points(*club, each));
    }
    if !play.file.get("ranking").is_null() {
        central_ranking::count(&play, f.stage_index() as i8 as i32, &of_it, each);
    }
    match_money(this, &play, f);
}

/// What a match pays (`table.match_prize`): to the winner, to each side of a draw and to the loser; in every stage, in the tables alone
/// (`"stage": "groups"`) or in the competition's own table (`"stage": "table"`).
pub(crate) unsafe fn match_money(this: u32, play: &Play, f: Fixture) {
    let prize = play.value("table.match_prize");
    let stage = f.stage_index();
    let of_a_table = || {
        let object = if stage == stage_index::MAIN { this } else { read_usize(League(this).stages() + 4 * stage as u32) };
        object != 0 && League(object).comp_type() == comp_type::LEAGUE
    };
    let paid = match prize.get("stage").str() {
        _ if prize.is_null() => false,
        Some("groups") => of_a_table(),
        Some("table") => stage == stage_index::MAIN,
        _ => true,
    };
    if !paid {
        return;
    }
    let (of_it, _) = shared(f);
    let amount = |name: &str| prize.get(name).int().unwrap_or(0) as i32;
    let lost = [f.home_club(), f.away_club()].into_iter().filter(|club| !of_it.contains(club));
    let won = amount(if of_it.len() == 1 { "win" } else { "draw" });
    for (club, amount) in of_it.iter().map(|club| (*club, won)).chain(lost.map(|club| (club, amount("loss")))) {
        if amount > 0 && pay(club, amount) {
            european_cup_send_prize_money_news(this, club, amount as u32, f);
        }
    }
}

/// Whether a match counts when the game looks for the ones that clash with another: not one of a marked cup of UEFA, as
/// in the game's own three (`shared_return_zero_ret8`).
pub(crate) unsafe extern "thiscall" fn counts_for_clash(this: u32, game: u32, other: u32) -> u32 {
    if of_uefa(this) { 0 } else { counts_for_fixture_clash(this, game, other) }
}

/// Whether an object is a cup of UEFA that marks its clubs: the squads are registered for it as for the game's own three, and
/// who played for another club may not play in it.
pub(crate) unsafe fn of_uefa(cup: u32) -> bool {
    cup != 0 && Play::at(cup).is_some_and(|play| mark(&play).is_some() && play.value("identity.confederation").str() == Some("uefa"))
}

/// The rows of such cups besides the game's own three: the new ones of the player's files.
pub(crate) unsafe fn more_of_uefa() -> Vec<u32> {
    if !central::any() {
        return Vec::new();
    }
    let of_the_game = EUROPEAN_REGISTRATION_CUPS.map(|key| read_u32(key));
    (0..read_i32(G_COMP_OBJECT_COUNT).max(0) as u32).filter(|row| !of_the_game.contains(row) && of_uefa(central_stages::comp_object(*row))).collect()
}

/// Whether the Champions League of this career has a knockout before its groups, as the game's own: the first stage of the
/// hub's may be a group.
pub(crate) unsafe fn champions_league_qualifies() -> bool {
    let object = central_stages::comp_object(read_u32(KEY_CLUB_COMP_UEFA_EUROPEAN_CHAMPIONS_LEAGUE));
    object == 0 || League(object).comp_type() != comp_type::LEAGUE
}

/// The clubs with each continental cup's mark (and their players registered for Europe), what the cups paid since the line before and the
/// nations with points in UEFA's coefficient (points / clubs), for the test's log (`central_check::daily`).
pub(crate) unsafe fn told() -> String {
    let mut marks: std::collections::BTreeMap<u32, [u32; 2]> = Default::default();
    for club in (0..read_i32(G_CLUB_COUNT) as i32).map(|k| club_at(k)).filter(|c| c.continental_comp_id() != u32::MAX) {
        marks.entry(club.continental_comp_id()).or_default()[0] += 1;
    }
    for club in (0..read_i32(G_STAFF_COUNT) as i32).map(|k| staff_at(k)).filter(|p| p.squad_selected_for() == 2).map(|p| p.club_job()).filter(|c| !c.is_null()) {
        marks.entry(club.continental_comp_id()).or_default()[1] += 1;
    }
    let marks: Vec<String> = marks.into_iter().map(|(row, [n, players])| format!("{} {} ({} registered)", central::hub_id_of(row).map_or(row.to_string(), str::to_string), n, players)).collect();
    let seeding = read_usize(G_UEFA_SEEDING);
    let entries = (0..if seeding == 0 { 0 } else { read_i8(seeding + uefa_seeding::NATION_COUNT) as i32 }).map(|k| seeding_nation_entry(seeding, k));
    let of = |e: u32| (central_names::text(read_usize(e + 4) + 4), read_i16(e + uefa_seeding_nation::SEASON_POINTS), read_u8(e + uefa_seeding_nation::CLUBS_IN_CUPS));
    let nations: Vec<String> = entries.map(of).filter(|(_, points, _)| *points != 0).map(|(name, points, clubs)| format!("{} {}/{}", name, points, clubs)).collect();
    format!("{}; paid {} thousand; coefficient: {}", marks.join(", "), PAID.swap(0, Relaxed), nations.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_is_out() {
        // the winner of a final that leads to another stage stays
        assert_eq!([0, 1, 2, 0xff].map(|o| is_out(false, o)), [false, false, true, true]);
        assert!(is_out(true, 1));
    }

    #[test]
    fn what_a_stage_decides() {
        assert_eq!([0, 1, 6, 0xfe, 3].map(|o| between(o, false)), [6, 6, 6, 0xfe, 0xfe]);
        assert_eq!([0, 1, 2, 0xff].map(|o| between(o, true)), [0, 6, 0xfe, 0xfe]);
    }

    /// The numbers of the original's Champions League (`european_cup_set_club_progress`): 55 clubs in three qualifying
    /// rounds, eight groups, four groups and the quarter-finals.
    #[test]
    fn how_far_a_club_is() {
        let groups = |stage: &str, count: i64, phase: i64| format!(r#"{{"type": "groups", "stage": {stage}, "count": {count}, "size": 4, "qualify": 2, "phase": {phase}, "rounds": []}}"#);
        let round = |teams: &str| format!(r#"{{"draw": {{"date": "01/01"}}, "match": {{"date": "02/01", "slot": "evening"}}, "home": 0, "name": 120, "bits": [0, 0, 0], "match_category": 8, "teams": {teams}, "pairing": [0, 2, 7], "prizes": [0, 0, 0]}}"#);
        let file = format!(r#"{{"class": {{"type": "cup"}}, "table": {{"clubs": 71}}, "stages": [{{"type": "knockout", "stage": -1, "rounds": [{}, {}, {}]}}, {}, {}, {{"type": "knockout", "stage": 12, "phase": 3, "rounds": [{}, {}]}}]}}"#,
            round("[18, 9, 18, 0]"), round("[28, 14, 19, 18]"), round("[32, 16, 18, 37]"), groups("[0, 7]", 8, 1), groups("[8, 11]", 4, 2), round("[8, 4, 8, 0]"), round("[4, 2, 0, 0]"));
        let play = Play { id: "uefa_champions_league", file: std::sync::Arc::new(Json::parse(&file).unwrap()), season: Default::default(), mended: false, list_drawn: Default::default(), pots_drawn: Default::default() };
        let of = |stage: i32, places| progress(&play, stage as u32, places);
        assert_eq!((of(-1, [1, 1, 1]), of(-1, [17, 17, 33]), of(-1, [47, 0, 47])), ([25, 1, 25], [33, 33, 49], [63, 0, 63]));
        assert_eq!((of(0, [1, 1, 2]), of(7, [3, 3, 4])), ([1, 1, 13], [17, 17, 25]));
        assert_eq!((of(8, [2, 1, 2]), of(11, [3, 3, 4])), ([2, 1, 5], [9, 9, 13]));
        assert_eq!(of(12, [1, 2, 3]), [1, 2, 3]);
    }

    /// A table of eight with two groups inside, each shown as a table of its own: the 5th, the first one out, comes after the four that go
    /// through, the 6th after it, and the ones out before the table after its eight.
    #[test]
    fn a_group_only_shown_is_no_stage() {
        let round = |teams: &str| format!(r#"{{"draw": {{"date": "01/01"}}, "match": {{"date": "02/01", "slot": "evening"}}, "home": 0, "name": 120, "bits": [0, 0, 0], "match_category": 8, "teams": {teams}, "pairing": [0, 2, 7], "prizes": [0, 0, 0]}}"#);
        let file = format!(r#"{{"class": {{"type": "cup"}}, "stages": [{{"type": "knockout", "stage": -1, "rounds": [{}]}}, {{"type": "league", "stage": 0, "size": 8, "qualify": 4, "opponents": {{"groups": 2}}, "rounds": []}},
            {{"type": "groups", "stage": [1, 2], "count": 2, "size": 4, "display_only": 1}}, {{"type": "knockout", "stage": 3, "rounds": [{}, {}]}}]}}"#, round("[8, 4, 8, 0]"), round("[4, 2, 4, 0]"), round("[2, 1, 0, 0]"));
        let play = Play { id: "x", file: std::sync::Arc::new(Json::parse(&file).unwrap()), season: Default::default(), mended: false, list_drawn: Default::default(), pots_drawn: Default::default() };
        assert_eq!(progress(&play, 0, [5, 6, 8]), [5, 6, 8]);
        assert_eq!(progress(&play, u32::MAX, [5, 5, 5]), [9, 9, 9]);
    }

    #[test]
    fn who_won() {
        assert_eq!([winner([2, 1], [-1, -1]), winner([0, 1], [-1, -1]), winner([1, 1], [-1, -1])], [Some(0), Some(1), None]);
        assert_eq!([winner([1, 1], [1, 2]), winner([1, 1], [0, 0])], [Some(1), None]); // after extra time
    }
}
