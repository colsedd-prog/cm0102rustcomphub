//! How hard a career is (option `difficulty`). Easy and Hard give the clubs of the computer another set of tactics. Insane
//! has those of Hard, and the players of a computer's team are better in the matches against a human manager, more of it
//! away from his ground; what their pages show does not change. The level is that of the career's first day: it is kept in
//! the save, and changing the option later is for the next career.
use super::opt_club::{keep, recall};
use super::*;
use cm0102_central::json::{object, Json};
use std::sync::OnceLock;

const PERCENTS: [&[&str]; 2] = [&["20", "0", "5", "10", "15", "30", "40", "50"], &["50", "0", "5", "10", "15", "20", "30", "40"]];

pub(crate) static OPTIONS: &[GameOption] = &[
    GameOption { key: "difficulty", label: "Difficulty", choices: &["Original", "Easy", "Hard", "Insane"] },
    GameOption { key: "difficulty_bonus_home", label: "Insane: bonus at your ground", choices: PERCENTS[0] },
    GameOption { key: "difficulty_bonus_away", label: "Insane: bonus elsewhere", choices: PERCENTS[1] },
];

/// The level that has the bonus.
const INSANE: u32 = 3;

/// The pack of tactics of each level, by its place in `AI_TACTICS_PACKS` (0: the game's own). The one the player chose in
/// `ai_tactics` comes before it.
pub(crate) fn tactics_pack() -> u32 {
    match option_value!("ai_tactics") {
        0 => [0, 3, 7, 7][option_value!("difficulty") as u32 as usize],
        own => own as u32,
    }
}

const KEPT: &str = "difficulty";

/// The bonus of the career, in percent, at the ground of the human's club and elsewhere: read at every sum of a match.
static BONUS: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];

/// A new career begins, with the level of the option.
pub(crate) fn begin() {
    let level = option_value!("difficulty");
    if level != 0 {
        let percent = |key: &str| opt_club_tasks::number(key).into();
        let bonus = if level == INSANE { [percent("difficulty_bonus_home"), percent("difficulty_bonus_away")] } else { [Json::from(0i64), 0i64.into()] };
        keep(KEPT, object([("level", (level as i64).into()), ("bonus", bonus.to_vec().into())]));
        linha(&format!("difficulty: the career begins at level {}, with {} of the tactics", OPTIONS[0].choices[level as u32 as usize], opt_start::AI_TACTICS_PACKS[tactics_pack() as usize]));
    }
    of_the_career();
}

/// What the career keeps is in force: it began, was loaded, or ended.
pub(crate) fn of_the_career() {
    let bonus = recall(KEPT, |kept| [0, 1].map(|k| kept.get("bonus").arr().get(k).and_then(Json::int).unwrap_or(0).clamp(0, 100) as u32));
    BONUS.iter().zip(bonus).for_each(|(b, percent)| b.store(percent, Relaxed));
}

/// What the bonus is for: what a player does with the ball and against it. Not how much he runs, how he behaves or how he
/// plays with the others.
const BETTER: [u32; 28] = {
    use match_player::*;
    [ACCELERATION, AGILITY, ANTICIPATION, BALANCE, BRAVERY, CORNERS, CROSSING, DECISIONS, DRIBBLING, FINISHING, FLAIR, FREE_KICKS, HANDLING, HEADING, JUMPING, LONG_SHOTS, MARKING, MOVEMENT, ONE_ON_ONES, PACE,
        PASSING, PENALTIES, POSITIONING, REFLEXES, STRENGTH, TACKLING, THROW_INS, VISION]
};

/// After the attributes of a player in a match were worked out, from his page and his condition, and before what comes of
/// them: those of the computer's team against a human's go up. They are worked out anew each time, so it does not add up.
pub(crate) unsafe fn bonus(player: MatchPlayer) {
    if BONUS.iter().all(|b| b.load(Relaxed) == 0) || player.engine().is_null() {
        return;
    }
    let fixture = player.engine().r#match();
    if fixture == 0 {
        return;
    }
    let club = |side: bool| Club(read_usize(fixture + if side { fixture::AWAY_CLUB } else { fixture::HOME_CLUB }));
    let (his, other) = (club(player.side() != 0), club(player.side() == 0));
    // who is on holiday, or lets the computer decide, does not play the match (the tests' career has nobody else)
    static TEST: OnceLock<bool> = OnceLock::new();
    let holiday = *TEST.get_or_init(|| crate::win::ambiente("CM_CLUB_TEST")) as u32;
    let human = |c: Club| !c.is_null() && exe::human_manager_is_human_club(c, holiday, 1, 0, 0) != 0;
    if human(other) && !human(his) {
        let at_home = exe::comp_util_get_fixture_venue_side(other, fixture) == 1;
        let factor = 1.0 + BONUS[!at_home as u32 as usize].load(Relaxed) as f32 / 100.0;
        BETTER.iter().for_each(|attribute| better(player.addr() + attribute, factor));
    }
}

unsafe fn better(attribute: u32, factor: f32) {
    let v = read_f32(attribute);
    if v > 0.0 && v <= 1000.0 {
        write_f32(attribute, v * factor);
    }
}

/// For the tests: how the human's club is doing in its league, to see what the level costs it.
pub(crate) unsafe fn by_itself(club: Club) {
    let division = club.division();
    let league = if division.is_null() { 0 } else { read_usize(read_usize(G_COMP_OBJECT_TABLE) + 4 * read_u32(division.addr()) as u32) };
    let entry = if league == 0 { 0 } else { exe::comp_stats_find_club_entry(read_usize(league + 8), club) };
    if entry != 0 {
        let of = |field: u32| read_u8(entry + field);
        linha(&format!("difficulty: level {}, bonus {:?}: the club is at place {} after {} matches", recall(KEPT, |kept| kept.get("level").int().unwrap_or(0)), BONUS, of(comp_stats_club::CURRENT_POSITION),
            of(comp_stats_club::MATCHES_PLAYED)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bonus_is_for_what_he_has() {
        assert!(BETTER.windows(2).all(|w| w[0] < w[1]), "none twice");
        let mut values = [10.0f32, 0.0, -3.0, 1001.0, 16.0];
        values.iter_mut().for_each(|v| unsafe { better(v as *mut f32 as u32, 1.5) });
        assert_eq!(values, [15.0, 0.0, -3.0, 1001.0, 24.0]);
    }

    #[test]
    fn the_levels() {
        assert_eq!([3, 7].map(|k| opt_start::AI_TACTICS_PACKS[k]), ["Aeelon - AI Lite", "samsami - Strongest AI Tactics v2"]);
        assert_eq!(PERCENTS.map(|p| p[0]), ["20", "50"]);
    }
}