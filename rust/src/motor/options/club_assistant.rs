//! The assistant picks the team (option `assistant_picks_team`): in the Tactics menu of the first team, the manager asks the
//! club's assistant for the eleven and the bench of the next match, with or without a tactic of his own. He picks as the
//! computer's managers do, seeing each player as well as he judges, from who can play that match, within its limits of
//! foreigners. Nothing is sent: the manager looks at it on the screen and changes what he likes.
use super::central_names::text as from_game;
use super::opt_club::{note, tr};
use super::opt_club_scouts::{club_name, name};
use super::*;
use cm0102_central::database::bytes;
use core::cmp::Reverse;

pub(crate) static OPTIONS: &[GameOption] = &[
    GameOption { key: "assistant_picks_team", label: "The assistant picks the team", choices: OFF_ON },
    GameOption { key: "assistant_reserves", label: "Assistant: reserves too", choices: OFF_ON },
    GameOption { key: "assistant_condition", label: "Assistant: condition to start", choices: &["Off", "60", "70", "80", "90"] },
];

/// The ids of the items: in the Tactics menu, the question; in it, its three answers.
pub(crate) const ASK: u32 = 0x650;
const CANCEL: u32 = 0x651;
const TEAM: u32 = 0x652;
const TEAM_AND_TACTIC: u32 = 0x653;

/// How he weighs a player, by the bits of the computer's own choice: the ability as he sees it, the reputation and the
/// form; the condition counts when it is low.
const JUDGED: u32 = 0x20c4;

/// The places of the bench, in this order: goalkeeper, defence, midfield, attack, and again, with an attacking and a
/// defensive midfielder.
const BENCH: [u16; 9] = [1, 4, 16, 64, 4, 16, 32, 8, 64];

/// The assistant who may be asked on a tactics screen: of the club the manager runs, for its first team, out of a match.
unsafe fn assistant(ts: u32) -> Option<Staff> {
    let club = Club(read_usize(ts + tactics_screen::CLUB));
    let off = !option_on!("assistant_picks_team") || club.is_null() || read_usize(ts + tactics_screen::MATCH) != 0 || read_i32(ts + tactics_screen_state::RECORD_INDEX) > -1
        || [tactics_screen_state::RESERVE, tactics_screen::PENALTY_MODE, tactics_screen::READ_ONLY].iter().any(|field| read_u32(ts + field) != 0);
    if off || exe::human_manager_current_controls_club(club, 0, 1) == 0 {
        return None;
    }
    let he = Staff(club.assistant_manager());
    (!he.is_null() && he.club_job() == club && !he.non_player().is_null()).then_some(he)
}

/// The first line of the Tactics menu, for a manager who has an assistant.
pub(crate) unsafe fn menu(ts: u32, menu: u32) {
    if assistant(ts).is_some() {
        let line = bytes(tr("Ask the Assistant for a Team", "Pedir o Time ao Auxiliar"));
        core::ptr::copy_nonoverlapping(line.as_ptr(), JOB_TEXT as *mut u8, line.len());
        tactics_menu_row(2, 1, ASK, 0, menu);
        tactics_menu_separator(menu);
    }
}

/// Opens the question over the tactics screen.
pub(crate) unsafe fn ask(ts: u32) {
    if assistant(ts).is_some() && exe::screenmanager_open_screen(SCREEN_MANAGER, build as *const () as u32, answer as *const () as u32, 1, 0u32, 0) != 0 {
        set_screen_param(0, ts);
        set_screen_param(1, 0);
    }
}

/// The match the screen is for: the club's next one, in the coming weeks.
unsafe fn next_match(ts: u32) -> Option<Fixture> {
    (read_u32(ts + tactics_screen::HAS_MATCH_RECORD) != 0).then_some(Fixture(ts + tactics_screen_state::FIXTURE_COPY))
}

unsafe extern "C" fn build() {
    let ts = get_screen_param(0);
    let he = assistant(ts); // (while the question is open he may be sent away, or the manager take another club)
    let club = Club(read_usize(ts + tactics_screen::CLUB));
    let (mut fore, mut back) = (0u32, 0u32);
    exe::background_set_random_picture();
    exe::database_get_club_kit_colours(club, 1, &mut fore, &mut back);
    exe::screenmanager_add_screen_title(G_SCREEN_MANAGER, back, fore, bytes(&club_name(club)).as_ptr() as u32);
    exe::screenmanager_add_screen_subtitle(G_SCREEN_MANAGER, bytes(tr("The Assistant Picks the Team", "O Auxiliar Escala o Time")).as_ptr() as u32, 1);
    let failed = he.is_none() || get_screen_param(1) != 0;
    let text = if he.is_none() {
        tr("There is no assistant to ask any more.", "Não há mais um auxiliar a quem pedir.").to_string()
    } else if failed {
        tr("# cannot find eleven players for this match: too many are injured, suspended, away or not allowed to play in it. Nothing was changed.",
            "# não encontrou onze jogadores para esta partida: há muitos machucados, suspensos, fora ou sem poder jogar nela. Nada foi mudado.").to_string()
    } else {
        let rival = Club(read_usize(ts + tactics_screen_state::OPPONENT));
        let what = if next_match(ts).is_some() && !rival.is_null() { format!("{} {}", tr("for the match against", "para a partida contra"), club_name(rival)) } else { tr("for the next match", "para a próxima partida").to_string() };
        format!("{} {}{}\n\n{}\n\n{}\n\n{}", tr("# can pick the eleven and the bench", "# pode escalar os titulares e o banco"), what,
            tr(". He chooses with his own judgement, from who can play.", ". Ele escolhe com o próprio julgamento, entre quem pode jogar."),
            tr("The Team: he keeps your tactic and fills its places.", "Só o Time: ele mantém a sua tática e preenche as posições dela."),
            tr("Team and Tactic: he also brings the formation he likes, with its instructions, and sets the mentality, the passing, the pressing and the offside trap. The orders you gave to each player go with the old tactic.",
                "Time e Tática: ele também traz a formação de que gosta, com as instruções dela, e define a mentalidade, o passe, a pressão e a linha de impedimento. As ordens que você deu a cada jogador saem com a tática antiga."),
            tr("The captain and the takers who are still in the eleven stay. You can change everything afterwards.", "O capitão e os batedores que continuarem entre os titulares ficam. Depois você pode mudar tudo."))
    };
    note(0x8c, 0x221, &he.map_or(text.clone(), |he| text.replacen('#', &name(he), 1)));
    exe::menubar_build(4, 0);
    let bar = tel26_add_area(current_human_display(), [0x64, 0x22b, 0x316, 0x24e, 3, 0, 1, 0, 1, back, u32::MAX]);
    let (grey, pale) = (job_colour(JOB_COLOUR_317E), job_colour(JOB_COLOUR_3184));
    for (column, words, id) in [(0, tr("Back", "Voltar"), CANCEL), (1, tr("The Team", "Só o Time"), TEAM), (2, tr("Team and Tactic", "Time e Tática"), TEAM_AND_TACTIC)] {
        if id == CANCEL || !failed {
            tel26_area_button([bar, column, 0, 0x30, grey, 0xc, 3, pale, bytes(words).as_ptr() as u32, id, 0]);
        }
    }
}

unsafe extern "C" fn answer(raw: u32) -> i32 {
    let ts = get_screen_param(0);
    match tel26_item_id(raw as i16) as u32 {
        CANCEL => -9,
        id @ (TEAM | TEAM_AND_TACTIC) => {
            let done = assistant(ts).is_some_and(|he| pick_team(ts, he, id == TEAM_AND_TACTIC));
            set_screen_param(1, !done as u32);
            if done { -9 } else { -11 }
        }
        _ => manager_menu_bar(raw),
    }
}

/// Who can play the match: at the club, not only in its reserves (unless the option says so), fit, not away with his
/// country, allowed to work and to play in the competition, not suspended in it.
unsafe fn who_can_play(club: Club, game: Option<Fixture>) -> Vec<Staff> {
    let mut day = [0u8; 8];
    let (d, y) = game.map_or((read_i16(G_CURRENT_DATE) as u32, read_i16(G_CURRENT_DATE_YEAR) as u32), |g| (g.day() as u32, g.year() as u32));
    exe::new_date(day.as_mut_ptr() as u32, d, y);
    let reserves = option_on!("assistant_reserves");
    let mut all: Vec<Staff> = Vec::new();
    for p in (0..50).map(|k| Staff(club.squad(k))) {
        let his = !p.is_null() && !p.player().is_null() && p.club_job() == club && !all.contains(&p) && (reserves || p.playing_squad() & playing_squad::RESERVES == 0);
        let fit = || exe::injury_get_player_injury_status(read_usize(G_INJURY), p) != 2
            && exe::nationalteams_get_international_duty_club(read_usize(G_NATIONAL_TEAMS), p, day.as_ptr() as u32, club, 0, 0) == 0
            && exe::transfer_manager_player_needs_work_permit(read_usize(G_TRANSFER_MANAGER), p, club, 0) == 0;
        let allowed = || game.is_none_or(|g| {
            let banned = read_i32(g.addr()) != -2 && exe::discipline_is_player_banned(read_usize(G_DISCIPLINE), p, read_usize(g.addr() + fixture::COMPETITION), 1, 0) != 0;
            !banned && exe::transfer_manager_get_ineligibility_code(read_usize(G_TRANSFER_MANAGER), p, g) == 0
        });
        if his && fit() && allowed() {
            all.push(p);
        }
    }
    all
}

/// The computer's own choice of who plays where: people, places (with the second place of each, its orders and its
/// marking, when it is a place of a tactic); somebody or 0 for each place.
unsafe fn best_for(club: Club, he: Staff, people: &[u32], places: &Places) -> Vec<u32> {
    let mut chosen = vec![0u32; places.first.len()];
    if people.is_empty() || chosen.is_empty() {
        return chosen;
    }
    exe::match_man_assign_players_to_positions(people.as_ptr() as u32, people.len() as u32, places.first.as_ptr() as u32, chosen.len() as u32, 0, chosen.as_mut_ptr() as u32, JUDGED, club, 0, he.addr() as u32, 0,
        places.orders.as_ptr() as u32, places.marking.as_ptr() as u32, places.team, places.second.as_ptr() as u32);
    chosen
}

struct Places {
    first: Vec<u16>,
    second: Vec<u16>,
    orders: Vec<u64>,
    marking: Vec<u8>,
    /// The instructions of the team.
    team: u32,
}

/// The team of the assistant goes in the line-up and on the tactics screen. False, and nothing changed, when there are not
/// eleven who can play.
unsafe fn pick_team(ts: u32, he: Staff, with_tactic: bool) -> bool {
    let (club, game, tactics) = (Club(read_usize(ts + tactics_screen::CLUB)), next_match(ts), read_usize(G_TACTICS));
    let all = who_can_play(club, game);
    let mut row = [0u8; 0x91];
    if all.len() < 11 || read_tactics_row(tactics, club.addr(), row.as_mut_ptr(), 0) == 0 {
        return false;
    }
    let undo = read_u32(ts + tactics_screen::CAN_UNDO);
    if with_tactic {
        his_tactic(ts, he);
    }
    let tactic = ts + tactics_screen::FORMATION;
    let bench = game.map_or(9, |g| (g.squad_rules() as u8 & 0xf) as u32).min(BENCH.len() as u32).min((all.len() - 11) as u32);
    let mut places = Places {
        first: (0..11).map(|k| exe::formation_get_slot_position(tactic, k, 0)).collect(),
        second: (0..11).map(|k| exe::formation_get_slot_position(tactic, k, 1)).collect(),
        orders: (0..11).map(|k| exe::formation_get_player_instructions(tactic, k)).collect(),
        marking: (0..11).map(|k| exe::formation_get_marking_type(tactic, k)).collect(),
        team: read_u32(tactic + formation_fields::FLAGS),
    };
    // the eleven come from who is in condition, if there are enough of them
    let least = options()[option_index("assistant_condition") as usize].choices[option_value!("assistant_condition") as u32 as usize].parse().unwrap_or(0);
    let everybody: Vec<u32> = all.iter().map(|p| p.addr()).collect();
    let fresh: Vec<u32> = everybody.iter().copied().filter(|p| exe::injury_get_condition(read_usize(G_INJURY), *p, 1) >= least).collect();
    let mut team = best_for(club, he, if fresh.len() < 11 { &everybody } else { &fresh }, &places);
    // the bench from the others: without a second goalkeeper, one more defender
    let others: Vec<u32> = everybody.iter().copied().filter(|p| !team.contains(p)).collect();
    let keeper = others.iter().any(|p| Staff(*p).player().goalkeeper() as i32 >= 10);
    let seats: Vec<u16> = BENCH[..bench as usize].iter().map(|place| if *place == 1 && !keeper { 4 } else { *place }).collect();
    team.extend(best_for(club, he, &others, &Places { second: vec![0; bench as usize], orders: vec![0; bench as usize], marking: vec![0; bench as usize], team: places.team, first: seats.clone() }));
    places.first.extend(&seats);
    places.second.resize((11 + bench) as usize, 0);
    places.orders.resize((11 + bench) as usize, 0);
    places.marking.resize((11 + bench) as usize, 0);
    if let Some(game) = game.filter(|g| read_i32(g.addr()) != -2) {
        within_the_limit(club, he, game, &everybody, &places, &mut team);
    }
    let twice = team.iter().enumerate().any(|(k, p)| *p != 0 && team[..k].contains(p));
    if twice || team[..11].contains(&0) {
        if with_tactic {
            tactics_restore_undo(ts);
            write_u32(ts + tactics_screen::CAN_UNDO, undo);
        }
        return false;
    }
    write_people(&mut row, club, he, &team);
    write_tactics_row(tactics, club.addr(), row.as_ptr(), 0);
    drop_undo_copies(tactics, club.addr(), 0);
    tactics_screen_read_club_tactics(ts, true);
    write_u32(ts + tactics_screen_state::TEAM_DATA_CHANGED, 1);
    linha(&format!("assistant: {} picked the team of club {} from {} players: {}", name(he), read_u32(club.addr()), all.len(), team.iter().map(|p| if *p == 0 { "-".into() } else { name(Staff(*p)) }).collect::<Vec<_>>().join(", ")));
    true
}

/// As the computer's teams do it: who is over the limit of foreigners (or of age) of the match leaves for who costs the
/// team the least, at most twice.
unsafe fn within_the_limit(club: Club, he: Staff, game: Fixture, everybody: &[u32], places: &Places, team: &mut [u32]) {
    for _ in 0..2 {
        let mut rule = [0u8; 8];
        let mut whole = [0u32; 32]; // the count goes through every place of the match
        whole[..team.len()].copy_from_slice(team);
        if exe::transfer_manager_check_matchday_squad_limit(read_usize(G_TRANSFER_MANAGER), club, game, 0, whole.as_ptr() as u32, 2, rule.as_mut_ptr() as u32) == 0 {
            return;
        }
        let (mut eleven, mut bench) = (team[..11].to_vec(), team[11..].to_vec());
        let mut left: Vec<u32> = everybody.iter().copied().filter(|p| !team.contains(p)).collect();
        let (benched, kept) = (bench.len() as u32, left.len() as u32);
        bench.resize(20, 0);
        left.resize(50, 0);
        exe::match_man_apply_squad_restriction(club, he, rule.as_mut_ptr() as u32, JUDGED, 11, benched, kept, eleven.as_mut_ptr() as u32, bench.as_mut_ptr() as u32, left.as_mut_ptr() as u32, whole.as_mut_ptr() as u32,
            places.first.as_ptr() as u32, places.second.as_ptr() as u32, places.orders.as_ptr() as u32, places.marking.as_ptr() as u32, 0);
        team.copy_from_slice(&whole[..team.len()]);
    }
}

/// The tactic of the assistant: the game's own of the formation he likes (without one, the manager's stays), and how he wants
/// it played.
unsafe fn his_tactic(ts: u32, he: Staff) {
    let (tactics, likes) = (read_usize(G_TACTICS), he.non_player());
    let count = |field: u32| read_i32(tactics + field).max(0) as u32;
    let presets = count(tactics_fields::PRESET_TACTIC_COUNT);
    let shape = if (1..=9).contains(&likes.formation()) { read_u32(tactics + 8 + 4 * likes.formation() as u32) } else { 0 };
    let of_his = |k: &u32| shape != 0 && read_u32(exe::tactics_get_tactic_block(tactics, *k, 0) + formation_fields::FORMATION_MASK) == shape;
    let tactic = ts + tactics_screen::FORMATION;
    match (0..presets + count(tactics_fields::CUSTOM_TACTIC_COUNT)).find(of_his) {
        Some(k) if k < presets => _ = set_preset_formation(ts, k),
        other => {
            tactics_save_undo(ts);
            if let Some(k) = other {
                core::ptr::copy_nonoverlapping(exe::tactics_get_tactic_block(tactics, k, 0) as *const u8, tactic as *mut u8, tactics_screen_state::FORMATION_SIZE as usize);
            }
        }
    }
    let sweeper = (0..11).any(|k| exe::formation_get_slot_position(tactic, k, 0) & 2 != 0);
    for order in orders(likes.attacking() as i32, likes.directness() as i32, likes.pressing() as i32, likes.offside() as i32, sweeper) {
        exe::formation_set_team_instruction(tactic, order);
    }
    let named = bytes(&format!("{} ({})", from_game(tactic), tr("assistant", "auxiliar")));
    if named.len() <= (formation_fields::PASSWORD as usize) {
        core::ptr::copy_nonoverlapping(named.as_ptr(), tactic as *mut u8, named.len());
    }
}

/// The instructions of the team by what he likes, each from 1 to 20: the mentality, the passing, the pressing and the
/// offside trap, which a sweeper would spoil.
fn orders(attacking: i32, directness: i32, pressing: i32, offside: i32, sweeper: bool) -> [u32; 4] {
    [match attacking {
        ..=7 => 0x8000,
        8..=13 => 0x20000,
        _ => 0x10000,
    }, match directness {
        ..=8 => 2,
        9..=14 => 1,
        15..=18 => 4,
        _ => 8,
    }, if pressing >= 15 { 0x100 } else { 0x80 }, if offside >= 14 && !sweeper { 0x400 } else { 0x200 }]
}

/// The two who take something: who already did and is still in the eleven, then the best of it.
fn takers(before: [i32; 2], eleven: &[(i32, i32)]) -> [i32; 2] {
    let mut best = eleven.to_vec();
    best.sort_by_key(|(id, worth)| (Reverse(*worth), *id));
    let still = before.into_iter().filter(|id| eleven.iter().any(|(of, _)| of == id));
    let mut own: Vec<i32> = Vec::new();
    for id in still.chain(best.iter().map(|b| b.0)) {
        if !own.contains(&id) {
            own.push(id);
        }
    }
    [0, 1].map(|k| own.get(k).copied().unwrap_or(-1))
}

/// Writes the team in the row of the line-up, with the captain, the playmakers and the takers.
unsafe fn write_people(row: &mut [u8; 0x91], club: Club, he: Staff, team: &[u32]) {
    let id = |p: u32| if p == 0 { -1 } else { read_i32(p) };
    let base = row.as_mut_ptr() as u32;
    for k in 0..20 {
        write_i32(base + tactics_row::SELECTION + 4 * k, id(team.get(k as usize).copied().unwrap_or(0)));
    }
    let seen: Vec<i32> = team[..11].iter().map(|p| perceived_ability(he.addr(), *p, club.addr(), 2, -1) as i32).collect();
    let eleven = |good: &dyn Fn(PlayerSheet) -> i32| -> Vec<(i32, i32)> { team[..11].iter().zip(&seen).map(|(p, seen)| (id(*p), good(Staff(*p).player()) * 10 + seen)).collect() };
    let pair = |at: u32, people: Vec<(i32, i32)>| {
        let [first, second] = takers([read_i32(at), read_i32(at + 4)], &people);
        write_i32(at, first);
        write_i32(at + 4, second);
    };
    write_i32(base + tactics_row::CAPTAIN, takers([read_i32(base + tactics_row::CAPTAIN), -1], &eleven(&|p| p.leadership() as i32))[0]);
    pair(base + tactics_row::PLAYMAKER, eleven(&|p| p.passing() as i32 + p.vision() as i32));
    // free kicks from the left and from the right, corners from each side, penalties
    let good: [&dyn Fn(PlayerSheet) -> i32; 5] = [&|p| p.free_kicks() as i32, &|p| p.free_kicks() as i32, &|p| p.corners() as i32, &|p| p.corners() as i32, &|p| p.penalties() as i32];
    for (kind, good) in good.into_iter().enumerate() {
        pair(base + tactics_row::SET_PIECE_TAKERS + ((8 * kind) as u32), eleven(good));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_took_it_goes_on_taking_it() {
        let eleven = [(10, 150), (11, 190), (12, 170), (13, 190)];
        assert_eq!(takers([12, -1], &eleven), [12, 11]);
        assert_eq!(takers([99, 10], &eleven), [10, 11], "the first has left the team: the second goes up");
        assert_eq!(takers([-1, -1], &eleven), [11, 13]);
        assert_eq!(takers([11, 11], &eleven), [11, 13], "nobody is both");
        assert_eq!(takers([-1, -1], &eleven[..1]), [10, -1]);
    }

    #[test]
    fn he_asks_for_what_he_likes() {
        // each by the row of the screen it is on: mentality, passing, pressing, offside trap
        let row = |k: u32| TEAM_INSTRUCTION_ROWS[k as usize].1.iter().map(|c| c.2).collect::<Vec<_>>();
        for level in 0..=20 {
            let got = orders(level, level, level, level, level % 2 == 0);
            assert!([0, 1, 3, 4].iter().zip(got).all(|(k, bit)| row(*k).contains(&bit)), "{level}: {got:x?}");
        }
        assert_eq!(orders(5, 5, 5, 5, false), [0x8000, 2, 0x80, 0x200]);
        assert_eq!(orders(18, 19, 18, 18, false), [0x10000, 8, 0x100, 0x400]);
        assert_eq!(orders(10, 10, 10, 18, true), [0x20000, 1, 0x80, 0x200]);
    }
}