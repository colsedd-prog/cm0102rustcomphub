//! Rust Tweaks option `grey_signing`: a grey player of the human manager's club becomes a real one (the Tweaks'
//! src/regens/efetivar.rs and CM0102/docs/EFETIVAR_CINZENTOS.md). His profile, which has no Action menu in the original, gets one with a
//! single entry. A person of the database that is spare becomes a regen by the game's own routine, without the contest of the clubs,
//! and takes the names, the birth, the countries, the positions and the attributes of the grey one: a dormant person of the yearly
//! intake or, without one, the head of the regen queue with a sheet of the pool, which costs the career a regen. He signs for some
//! months, at the median wage of the squad. `CM_GREY_TEST=N` signs up to N of any club by itself, for the test careers.
use super::*;

pub(crate) static OPTIONS: &[GameOption] = &[
    GameOption { key: "grey_signing", label: "Sign your grey players", choices: OFF_ON },
    GameOption { key: "grey_signing_months", label: "Signed: contract (months)", choices: &["12", "6", "18", "24", "36", "48", "60"] },
    GameOption { key: "grey_signing_wage", label: "Signed: wage %", choices: &["100", "25", "50", "75", "125", "150", "200", "300"] },
    GameOption { key: "grey_signing_level", label: "Signed: level", choices: &["The squad's", "Less when young"] },
    GameOption { key: "grey_signing_per_week", label: "Signed: in a week", choices: &["No limit", "1", "2", "3", "4", "5", "10"] },
];

/// The entry in the profile's Action menu: a code none of the game's or of our other entries has.
pub(crate) const SIGN: u32 = 0x7a4a;

/// The days (year x 365 + day) of the ones signed, in the save.
const DAYS: &str = "grey_signing";

/// While one is made: neither the contest nor the nation's list gives him a club (`regenerate_as_youth_player`).
static MAKING: AtomicBool = AtomicBool::new(false);

pub(crate) fn making() -> bool {
    MAKING.load(Relaxed)
}

/// The value chosen of an option, as its list has it.
macro_rules! chosen {
    ($key:literal) => {{
        static INDEX: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
        let k = *INDEX.get_or_init(|| option_index($key));
        options()[k as usize].choices[option_value(k) as usize]
    }};
}

fn number(label: &str) -> i32 {
    label.parse().unwrap_or(0)
}

unsafe fn is_grey(p: Staff) -> bool {
    !p.is_null() && read_u32(p.addr()) >= read_u32(G_STAFF_COUNT) && !p.player().is_null()
}

unsafe fn today() -> i32 {
    read_u16(G_CURRENT_DATE_YEAR) as i32 * 365 + read_u16(G_CURRENT_DATE) as i32
}

/// The ones signed in the last seven days.
unsafe fn this_week() -> Vec<i32> {
    let now = today();
    opt_club::recall(DAYS, |all| all.arr().iter().filter_map(|d| d.int()).map(|d| d as i32).filter(|d| (0..7).contains(&(now - d))).collect())
}

/// Where a grey player is in the squad of a team: the original may leave one in two squads, and only the team he says he is of
/// (`create_virtual_player` writes it) is his.
unsafe fn place_in(p: Staff, team: Club) -> Option<u32> {
    let his = !team.is_null() && (p.club_job().addr() == team.addr() || p.national_job().addr() == team.addr());
    (0..50).find(|k| his && team.squad(*k) == p.addr())
}

/// The team of a manager a grey player may be signed for: his club or his national team.
unsafe fn team_for(manager: Staff, p: Staff) -> Option<Club> {
    if !option_on!("grey_signing") || manager.is_null() || !is_grey(p) {
        return None;
    }
    let limit = number(chosen!("grey_signing_per_week"));
    if limit > 0 && this_week().len() as i32 >= limit {
        return None;
    }
    [manager.club_job(), manager.national_job()].into_iter().find(|team| place_in(p, *team).is_some())
}

/// The entry of the menu for the person of a profile; `None`: there is none.
pub(crate) unsafe fn menu_item(manager: Staff, p: Staff) -> Option<&'static str> {
    team_for(manager, p).map(|_| opt_club::tr("Make him a real player", "Efetivar no elenco"))
}

/// The entry was chosen: the real player, or why there is none.
pub(crate) unsafe fn chosen_by(manager: Staff, p: Staff) -> Result<Staff, &'static str> {
    let team = team_for(manager, p).ok_or_else(|| opt_club::tr("He is no longer in your squad.", "Ele não está mais no seu elenco."))?;
    let signed = sign(p, team)?;
    let mut days = this_week();
    days.push(today());
    opt_club::keep(DAYS, days.into_iter().map(|d| (d as i64).into()).collect::<Vec<cm0102_central::json::Json>>().into());
    Ok(signed)
}

/// How much of the level a young one has, in %: 55 at 16, five more a year, all of it from 25 on.
fn part_of_the_level(age: i32) -> i32 {
    (55 + 5 * (age - 16)).clamp(55, 100)
}

/// How far the potential is above the ability, by the age: the least and how many more.
fn room_to_grow(age: i32) -> (i32, i32) {
    match age {
        ..=18 => (30, 21),
        19..=21 => (15, 21),
        22..=24 => (5, 16),
        _ => (0, 9),
    }
}

unsafe fn age_of(p: Staff) -> i32 {
    exe::database_get_staff_age(p, G_CURRENT_DATE as *const u16) as i8 as i32
}

/// Whether the ability of a signed one goes by his age.
fn by_age() -> bool {
    option_value!("grey_signing_level") != 0
}

/// The ability and the potential of the one signed: at least the level of the team, for a grey one of a small club has next to none in
/// the original; and the reputations, by the ability, as the regen's.
unsafe fn settle_the_level(p: Staff, team: Club) {
    let (sheet, age) = (p.player(), age_of(p));
    let level = opt_tweaks_career::team_level(team);
    let mut ability = (sheet.current_ability() as i32).max(level + exe::utils_random(11) - 5).clamp(1, 200);
    if by_age() {
        ability = (ability * part_of_the_level(age) / 100).max(1);
    }
    let (least, more) = room_to_grow(age);
    let potential = (sheet.potential_ability() as i32).max(ability + least + exe::utils_random(more)).clamp(ability, 200);
    sheet.set_current_ability(ability as i16);
    write_i16(sheet.addr() + player_sheet::POTENTIAL_ABILITY, potential as i16);
    let known = 0x7d + exe::utils_random(0x2ee) + ability * 15;
    sheet.set_home_reputation(known.min(10_000) as i16);
    sheet.set_current_reputation((known + exe::utils_random(0x32)).min(10_000) as i16);
    sheet.set_world_reputation(1);
}

/// The median wage of the real players of a squad who are no regens, but for one.
unsafe fn median_wage(club: Club, but: Staff) -> Option<i32> {
    let contracts = read_usize(G_CONTRACT_MANAGER);
    let mut wages: Vec<i32> = (0..50).map(|k| Staff(club.squad(k))).filter(|q| !q.is_null() && q.addr() != but.addr() && read_u32(q.addr()) < read_u32(G_STAFF_COUNT) && q.club_job().addr() == club.addr())
        .filter(|q| !opt_tweaks_regens::is_regen(*q)).map(|q| exe::contract_manager_get_contract(contracts, q)).filter(|c| *c != 0).map(|c| read_i32(c + contract::WAGE)).filter(|w| *w > 0).collect();
    wages.sort_unstable();
    wages.get(wages.len() / 2).copied()
}

/// A grey player of a team becomes a real one, in his place.
unsafe fn sign(grey: Staff, team: Club) -> Result<Staff, &'static str> {
    let place = place_in(grey, team).ok_or_else(|| opt_club::tr("He is no longer in your squad.", "Ele não está mais no seu elenco."))?;
    let nobody = || opt_club::tr("The game has no free place for one more player now. Try again in a few weeks.", "O jogo não tem agora uma vaga livre para mais um jogador. Tente de novo daqui a algumas semanas.");
    let in_the_first_team = read_u8(grey.addr() + staff::PLAYING_SQUAD) & 1 == 1;
    let sheet_of_grey: [u8; 70] = *(grey.player().addr() as *const [u8; 70]);
    let who: [u8; 0x1e] = *((grey.addr() + 4) as *const [u8; 0x1e]);
    MAKING.store(true, Relaxed);
    let made = opt_tweaks_regens::spare_person_reborn(&sheet_of_grey, grey.nation());
    MAKING.store(false, Relaxed);
    let (p, of_the_queue) = made.ok_or_else(|| {
        fixed!("option grey_signing", "no spare person: nobody dormant, and the regen queue or the pool of sheets is empty");
        nobody()
    })?;
    // his names, birth and countries, and the whole sheet (the regen's routine changes the ability), but for its number
    core::ptr::copy_nonoverlapping(who.as_ptr(), (p.addr() + 4) as *mut u8, who.len());
    core::ptr::copy_nonoverlapping(sheet_of_grey.as_ptr().add(4), (p.player().addr() + 4) as *mut u8, 66);
    write_u8(p.player().addr() + 4, 0); // the shirt comes with the contract
    p.set_age(age_of(p) as i16);
    settle_the_level(p, team);
    // a grey one has 10 in all of it
    for at in staff::ADAPTABILITY..staff::ADAPTABILITY + 8 {
        write_u8(p.addr() + at, (5 + exe::utils_random(16)) as u8);
    }
    if exe::database_is_national_team(team) != 0 {
        call_up(p, grey, team, place);
        in_the_line_up(team, grey, p);
        return Ok(p);
    }
    team.set_squad(place, 0);
    if !opt_tweaks_regens::sign(p.addr(), team.addr()) {
        team.set_squad(place, grey.addr());
        opt_tweaks_regens::back_to_sleep(p);
        return Err(opt_club::tr("There is no room for him in the squad.", "Não há lugar para ele no elenco."));
    }
    in_the_line_up(team, grey, p);
    let contracts = read_usize(G_CONTRACT_MANAGER);
    let median = median_wage(team, p);
    if in_the_first_team {
        let up: unsafe extern "thiscall" fn(u32, u32, u32) -> u32 = core::mem::transmute(0x4cc0b0u32 as usize);
        up(contracts, p.addr(), team.addr());
    }
    let c = exe::contract_manager_get_contract(contracts, p);
    if c != 0 {
        let (mut day, mut year) = (read_u16(G_CURRENT_DATE) as i32 + number(chosen!("grey_signing_months")) * 365 / 12, read_u16(G_CURRENT_DATE_YEAR) as i32);
        while day > 364 {
            (day, year) = (day - 365, year + 1);
        }
        // one with a last day: the regen of a human manager's club has the one of a month
        write_u16(c + contract::CONTRACT_EXPIRES, day as u16);
        write_u16(c + contract::CONTRACT_EXPIRES_YEAR, year as u16);
        write_u16(p.addr() + staff::DATE_EXPIRES_CLUB, day as u16);
        write_u16(p.addr() + staff::DATE_EXPIRES_CLUB + 2, year as u16);
        write_u8(c + contract::CONTRACT_TYPE, read_u8(c + contract::CONTRACT_TYPE) & 0xc0 | 2);
        if let Some(median) = median {
            let part = if by_age() { part_of_the_level(age_of(p)) as i64 } else { 100 };
            let wage = median as i64 * number(chosen!("grey_signing_wage")) as i64 * part * part / 1_000_000;
            write_i32(c + contract::WAGE, (wage as i32).max(55));
        }
    }
    fixed!("option grey_signing", "grey player {} is person {} of club {} now: age {}, ability {}, potential {}, wage {} (the median {:?}), from {}", read_i32(grey.addr()), read_i32(p.addr()), read_i32(team.addr()), age_of(p),
        p.player().current_ability(), p.player().potential_ability(), if c != 0 { read_i32(c + contract::WAGE) } else { 0 }, median, if of_the_queue { "the regen queue" } else { "the dormant" });
    Ok(p)
}

/// The place of a grey player in the line-ups of his team is the signed one's: left there, his old record would go on playing.
unsafe fn in_the_line_up(team: Club, grey: Staff, p: Staff) {
    let tactics = read_usize(G_TACTICS);
    for reserves in 0..2 {
        let place = exe::tactics_find_selection_slot(tactics, team, grey, reserves);
        if exe::tactics_remove_player_from_selection(tactics, team, grey, reserves, 1) != 0 && place < 20 {
            exe::tactics_set_selected_player(tactics, team, place as u32, p, reserves);
        }
    }
}

/// In a national team he has no club, and the call-up of the grey one; its fields come from a real player called up, if there is one.
unsafe fn call_up(p: Staff, grey: Staff, team: Club, place: u32) {
    let real = |q: &Staff| !q.is_null() && read_u32(q.addr()) < read_u32(G_STAFF_COUNT) && q.national_job().addr() == team.addr();
    let like = (0..50).map(|k| Staff(team.squad(k))).find(real).unwrap_or(grey);
    core::ptr::copy_nonoverlapping((like.addr() + staff::NATIONAL_JOB) as *const u8, (p.addr() + staff::NATIONAL_JOB) as *mut u8, (staff::CLUB_JOB - staff::NATIONAL_JOB) as usize);
    let squad = match read_u8(like.addr() + staff::PLAYING_SQUAD) & 0xc { 0 => 4, bits => bits };
    write_u8(p.addr() + staff::PLAYING_SQUAD, read_u8(p.addr() + staff::PLAYING_SQUAD) & 3 | squad);
    team.set_squad(place, p.addr());
    fixed!("option grey_signing", "grey player {} is person {} now, called up by team {}, with no club", read_i32(grey.addr()), read_i32(p.addr()), read_i32(team.addr()));
}

/// Whether a real player of the squad has the names of a new grey one: the game draws them by the club and the place, so the one in the
/// place of a signed one is born with his.
pub(crate) unsafe fn names_again(team: Club, grey: Staff) -> bool {
    let same = |q: u32| q != 0 && q != grey.addr() && read_u32(q) < read_u32(G_STAFF_COUNT) && [4, 8].iter().all(|at| read_usize(q + at) == read_usize(grey.addr() + at));
    (0..50).any(|k| same(team.squad(k)))
}

/// After the game made a grey player: the test careers sign some by themselves.
pub(crate) unsafe fn created(team: Club) {
    static LEFT: AtomicI32 = AtomicI32::new(-1);
    if !option_on!("grey_signing") {
        return;
    }
    if LEFT.load(Relaxed) < 0 {
        LEFT.store(std::env::var("CM_GREY_TEST").ok().and_then(|n| n.parse().ok()).unwrap_or(0), Relaxed);
    }
    if LEFT.load(Relaxed) == 0 || exe::utils_random(200) != 0 {
        return;
    }
    let one = (0..50).map(|k| Staff(team.squad(k))).find(|p| is_grey(*p) && place_in(*p, team).is_some());
    if one.is_some_and(|p| sign(p, team).is_ok()) {
        LEFT.fetch_sub(1, Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn by_the_age() {
        assert_eq!([15, 16, 17, 18, 21, 24, 25, 33].map(part_of_the_level), [55, 55, 60, 65, 80, 95, 100, 100]);
        assert_eq!([15, 18, 19, 22, 30].map(|age| room_to_grow(age).0), [30, 30, 15, 5, 0]);
        assert_eq!(number("No limit"), 0);
    }
}
