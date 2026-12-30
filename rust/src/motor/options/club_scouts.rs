//! One scout sent to watch one player (option `scout_report`), and what he writes when he comes back: how good the player
//! is and may become, whether he would play here, what he would cost, and what he is like. The scout sees what is there
//! through what he is worth himself (`judge`): each part of the letter leans on some of his own attributes, and one he has
//! no eye for is left out. The letter is written once, on the day he is back, and keeps.
use super::central_gate::language;
use super::opt_club::{money, note, spelled, today, tr, Table, ROUNDED};
use super::opt_club_tasks::{add, number, take, tasks, write, Link, Task};
use super::*;
use cm0102_central::database::bytes;
use cm0102_central::json::Json;
use cm0102_central::lang::{pick, Lang};
use cm0102_central::rounds::Day;

pub(crate) static OPTIONS: &[GameOption] = &[
    GameOption { key: "scout_report", label: "Send a scout to a player", choices: OFF_ON },
    GameOption { key: "scout_report_days", label: "Report: days", choices: &["5", "1", "2", "3", "4", "7", "10", "14", "21", "30"] },
    GameOption { key: "scout_report_abroad", label: "Report: more days abroad", choices: &["4", "0", "2", "7", "10", "14", "21", "30"] },
    GameOption { key: "scout_report_price", label: "Report: the price", choices: &["On", "Off"] },
];

/// The task of a scout on his way.
pub(crate) const WATCH: &str = "scout";

/// What a scout is worth, each from 1 to 20.
#[derive(Clone, Copy)]
struct Eye {
    ability: i32,
    potential: i32,
    keepers: i32,
    youngsters: i32,
    tactics: i32,
    people: i32,
    discipline: i32,
    body: i32,
    motivating: i32,
    determination: i32,
}

/// The player as he is.
#[derive(Clone, Copy)]
struct Watched {
    ability: i32,
    potential: i32,
    age: i32,
    keeper: bool,
    /// The means, from 1 to 20, of what makes a team man, of his conduct and of his body.
    team: f64,
    conduct: f64,
    body: f64,
    ambition: i32,
    loyalty: i32,
    pressure: i32,
    big_matches: i32,
    adaptability: i32,
    foreign: bool,
}

/// What the scout made of him: the places are into the phrases below, the best first; `None` where he cannot tell.
#[derive(PartialEq, Debug)]
struct Seen {
    /// Half stars, 1 to 10.
    now: i32,
    later: i32,
    trust: u32,
    place: u32,
    play: Option<(u32, u32)>,
    conduct: Option<u32>,
    traits: Vec<u32>,
    body: Option<u32>,
    settling: Option<u32>,
}

/// How far a scout is from what is there, from -1 to 1: the same all year for the same two in the same career, so another
/// report of his says nothing new and one of another scout does. No draw of the game's goes into it.
pub(crate) fn luck(career: u32, scout: i32, player: i32, year: i32, what: u32) -> f64 {
    let mix = |h: u32, v: u32| {
        let h = (h ^ v).wrapping_mul(0x9e37_79b1);
        h ^ h >> 15
    };
    let h = [scout as u32, player as u32, year as u32, what, 0].into_iter().fold(career | 1, mix);
    (h % 2001) as f64 / 1000.0 - 1.0
}

/// The place of a value among four phrases, the best first.
fn band(v: f64) -> u32 {
    if v >= 15.0 { 0 } else if v >= 12.0 { 1 } else if v >= 9.0 { 2 } else { 3 }
}

fn half_stars(ability: f64) -> i32 {
    ((ability / 20.0).round() as i32).clamp(1, 10)
}

/// What he sees; `rivals`: the abilities of ours who play where he does.
fn judge(eye: &Eye, p: &Watched, rivals: &[i32], luck: &dyn Fn(u32) -> f64) -> Seen {
    let ability = if p.keeper { eye.ability.max((eye.ability + eye.keepers) / 2 + 1) } else { eye.ability };
    let potential = if p.age <= 21 { (eye.potential * 2 + eye.youngsters) / 3 + 1 } else { eye.potential };
    let now = p.ability as f64 + luck(1) * (22 - ability) as f64 * 3.0;
    let later = (p.potential.max(p.ability) as f64 + luck(2) * (22 - potential) as f64 * 4.0).max(now);
    let above = |level: f64| rivals.iter().filter(|r| **r as f64 > level).count();
    let through = |truth: f64, eye: i32, much: f64, what: u32| band((truth + luck(what) * (22 - eye) as f64 * much).round());
    let people = (eye.people * 2 + eye.discipline) / 3;
    let knows = people >= 12;
    let traits = [p.ambition >= 16, p.loyalty >= 16, p.pressure >= 15, p.pressure <= 6, p.big_matches >= 15];
    Seen {
        now: half_stars(now),
        later: half_stars(later),
        trust: band(((ability + potential) / 2) as f64),
        place: match above(now) { 0 => 0, 1 => 1, 2 | 3 => 2, _ => 3 },
        play: (eye.tactics >= 8).then(|| (through(p.team, eye.tactics, 0.35, 4), match above((p.ability - 15) as f64) { 0 | 1 => 0, 2 | 3 => 1, _ => 2 })),
        conduct: (people >= 8).then(|| through(p.conduct, people, 0.4, 5)),
        traits: traits.iter().enumerate().filter(|(_, t)| knows && **t).map(|(k, _)| k).map(|x| x as u32).collect(),
        body: (eye.body >= 8).then(|| through(p.body, eye.body, 0.4, 6)),
        settling: p.foreign.then(|| match (p.adaptability * 2 + eye.people) / 3 { 14.. => 0, 9.. => 1, _ => 2 }),
    }
}

/// What he thinks the club will ask, from and to, for a price of `asked`; `None` for a scout with no head for money. The
/// price itself, which the game shows nobody, is not told: with the best of them it is a tenth away on either side.
fn price(eye: &Eye, asked: i32, luck: &dyn Fn(u32) -> f64) -> Option<(i64, i64)> {
    let head = ((eye.motivating + eye.determination) / 2 * 3 + eye.ability * 2) / 5;
    let about = asked as f64 * (1.0 + luck(3) * (21 - head) as f64 * 0.02);
    let wide = 0.1 + (20 - head) as f64 * 0.01;
    // two figures, as one says a price
    let round = |v: f64| {
        let step = 10f64.powi((v.log10().floor() as i32 - 1).max(0));
        ((v / step).round() * step) as i64
    };
    (head >= 8).then(|| (round(about * (1.0 - wide)), round(about * (1.0 + wide))))
}

/// How many days he is away.
fn days(own: i32, abroad: i32, adaptability: i32, luck: f64) -> i32 {
    (own + abroad - (adaptability >= 15) as i32 + ((luck + 1.0) * 1.5) as i32).max(1)
}

/// Phrases, in English and Portuguese.
type Phrases = [(&'static str, &'static str)];
const TRUST: &Phrases = &[("high", "alta"), ("good", "boa"), ("fair", "média"), ("low", "baixa")];
const PLACE: &Phrases = &[("he would go straight into the team", "entraria direto no time"), ("he would fight for a place", "disputaria a posição"), ("he would begin on the bench", "começaria no banco"),
    ("there would be no room for him", "não teria espaço")];
const PLAY: &Phrases = &[("he plays for the team and reads the game well", "joga para o time e lê bem o jogo"), ("he has good tactical sense", "tem bom senso tático"), ("he fits in, no more", "encaixa, sem se destacar"),
    ("he does as he likes on the pitch", "é pouco disciplinado taticamente")];
const NEED: &Phrases = &[("we are short of players there", "falta gente na posição"), ("there is competition for the place", "há disputa na posição"), ("we are well covered there", "a posição está bem servida")];
const CONDUCT: &Phrases = &[("an example to the others", "exemplar"), ("a good professional", "bom profissional"), ("nothing out of the ordinary", "nada fora do comum"), ("a worry", "preocupante")];
const TRAITS: &Phrases = &[("Very ambitious.", "Muito ambicioso."), ("Very attached to his club.", "Muito ligado ao clube."), ("Copes well with pressure.", "Lida bem com a pressão."), ("Pressure gets to him.", "Sente a pressão."),
    ("Rises to the big matches.", "Cresce nos jogos grandes.")];
const BODY: &Phrases = &[("very strong, and seldom injured", "muito resistente, raramente se machuca"), ("in good shape", "boa condição física"), ("he has had his injuries", "tem histórico de lesões"), ("injured too often", "machuca-se demais")];
const SETTLING: &Phrases = &[("he should settle in quickly", "deve se adaptar rápido"), ("he should settle in with time", "deve se adaptar com o tempo"), ("he may take long to settle in", "pode demorar a se adaptar")];

fn say(lang: Lang, phrases: &'static Phrases, k: u32) -> &'static str {
    let (en, pt) = phrases[k as usize];
    pick(lang, en, pt)
}

/// Half stars as they are read: "3.5".
fn stars(lang: Lang, halves: i32) -> String {
    let half = if halves % 2 == 0 { String::new() } else { format!("{}5", pick(lang, ".", ",")) };
    format!("{}{}", halves / 2, half)
}

/// What the letter says of the money, already in words.
enum Money {
    /// The option leaves it out.
    Silent,
    Free,
    Blind,
    No,
    Between(String, String),
}

/// The names and the amounts a letter cites.
struct Named {
    scout: String,
    player: String,
    club: Option<String>,
    age: i32,
    money: Money,
    wage: Option<String>,
}

fn letter(lang: Lang, seen: &Seen, of: &Named) -> String {
    let pt = lang == Lang::Pt;
    let own = |en: &'static str, other: &'static str| pick(lang, en, other);
    let club = of.club.as_ref().map_or(own("without a club", "sem clube").to_string(), |c| c.clone());
    let mut text = if pt { format!("{} observou {} ({} anos, {}).\n\n", of.scout, of.player, of.age, club) } else { format!("{} has watched {} ({}, {}).\n\n", of.scout, of.player, of.age, club) };
    let mut line = |label: &str, what: &str| text += &format!("{}: {}.\n", label, what);
    line(own("Level now", "Nível atual"), &format!("{} {}", stars(lang, seen.now), own("stars out of 5", "estrelas de 5")));
    line(own("What he may become", "O que pode vir a ser"), &format!("{} {}", stars(lang, seen.later), own("stars", "estrelas")));
    line(own("How far to trust it", "Confiança na avaliação"), say(lang, TRUST, seen.trust));
    line(own("In our squad", "No nosso elenco"), say(lang, PLACE, seen.place));
    let cost = match &of.money {
        Money::Silent => None,
        Money::Free => Some(own("there is no fee to pay", "não há taxa a pagar").to_string()),
        Money::Blind => Some(own("I did not look into it", "não fui atrás dos valores").to_string()),
        Money::No => Some(if pt { format!("{} não deve vendê-lo agora", club) } else { format!("{} should not sell him now", club) }),
        Money::Between(from, to) => Some(if pt { format!("{} deve pedir entre {} e {}", club, from, to) } else { format!("{} should ask for between {} and {}", club, from, to) }),
    };
    cost.iter().for_each(|cost| line(own("Price", "Preço"), cost));
    of.wage.iter().for_each(|wage| line(own("His wage", "Salário dele"), wage));
    line(own("On the pitch", "Em campo"), &seen.play.map_or(own("I do not know enough of tactics to say", "não entendo de tática o bastante para opinar").to_string(),
        |(play, need)| format!("{}; {}", say(lang, PLAY, play), say(lang, NEED, need))));
    let conduct = seen.conduct.map_or(own("I could not get to know him", "não consegui conhecê-lo"), |k| say(lang, CONDUCT, k));
    let traits: String = seen.traits.iter().map(|k| format!(". {}", say(lang, TRAITS, *k).trim_end_matches('.'))).collect();
    line(own("Character", "Caráter"), &format!("{}{}", conduct, traits));
    seen.body.iter().for_each(|k| line(own("Fitness", "Físico"), say(lang, BODY, *k)));
    seen.settling.iter().for_each(|k| line(own("In a new country", "Em outro país"), say(lang, SETTLING, *k)));
    text.trim_end().to_string()
}

// The game.

/// The item of the profile's Action menu, among those of `staff_screens_profile_input`.
pub(crate) const SEND: u32 = 0x7a20;

/// The name of a person, as the game writes it.
pub(crate) unsafe fn name(p: Staff) -> String {
    let mut text = [0u8; 200];
    exe::database_format_staff_name(p, text.as_mut_ptr() as u32, text.len() as u32, 1);
    central_names::text(text.as_ptr() as u32)
}

pub(crate) unsafe fn club_name(club: Club) -> String {
    central_names::text(club.addr() + club::SHORT_NAME)
}

unsafe fn eye(scout: Staff) -> Eye {
    let of = |k: u32| (exe::staff_compute_non_player_attribute(scout, scout.non_player(), k) as i8 as i32).clamp(1, 20);
    Eye { ability: of(5), potential: of(6), keepers: of(2), youngsters: of(12), tactics: of(11), people: of(8), discipline: of(7), body: of(10), motivating: of(9), determination: of(4) }
}

unsafe fn watched(p: Staff, club: Club) -> Watched {
    let (sheet, person) = (p.player().addr(), p.addr());
    let own = |at: u32| read_i8(sheet + at) as i32;
    let shown = |k: u32| exe::staff_compute_player_attribute(p, sheet, k) as i8 as f64;
    let trait_of = |at: u32| read_i8(person + at) as i32;
    use player_sheet as ps;
    Watched {
        ability: read_i16(sheet + ps::CURRENT_ABILITY) as i32,
        potential: read_i16(sheet + ps::POTENTIAL_ABILITY) as i32,
        age: p.age() as i8 as i32,
        keeper: own(ps::GOALKEEPER) >= 15,
        team: (shown(29) + shown(31) + shown(23) + shown(9)) / 4.0, // teamwork, work rate, positioning, decisions
        conduct: (trait_of(staff::PROFESSIONALISM) * 2 + trait_of(staff::DETERMINATION) + trait_of(staff::SPORTSMANSHIP) + trait_of(staff::TEMPERAMENT) + 21 - own(ps::DIRTINESS)) as f64 / 6.0,
        body: (own(ps::NATURAL_FITNESS) + 21 - own(ps::INJURY_PRONENESS)) as f64 / 2.0,
        ambition: trait_of(staff::AMBITION),
        loyalty: trait_of(staff::LOYALTY),
        pressure: trait_of(staff::PRESSURE),
        big_matches: own(ps::IMPORTANT_MATCHES),
        adaptability: trait_of(staff::ADAPTABILITY),
        foreign: !p.nation().is_null() && p.nation() != club.nation() && p.second_nation() != club.nation(),
    }
}

/// The places a player is good in, as bits: of the eight of his sheet, those of 15 or more, else his best.
pub(crate) unsafe fn places(p: Staff) -> u32 {
    let own: [i8; 8] = core::array::from_fn(|k| read_i8(p.player().addr() + player_sheet::GOALKEEPER + (k as u32)));
    let good = (0..8).filter(|k| own[*k] >= 15).fold(0, |m, k| m | 1 << k);
    let best = (0..8).max_by_key(|k| (own[*k], core::cmp::Reverse(*k))).unwrap_or(0);
    if good != 0 { good } else { 1 << best }
}

/// The abilities of the club's players of the same places, without him.
pub(crate) unsafe fn rivals(club: Club, p: Staff) -> Vec<i32> {
    let own = places(p);
    let squad = (0..50).map(|k| Staff(club.squad(k))).filter(|s| !s.is_null() && *s != p && !s.player().is_null());
    squad.filter(|s| places(*s) & own != 0).map(|s| s.player().current_ability() as i16 as i32).collect()
}

/// The club that has his contract, which on loan is not the one he plays for.
pub(crate) unsafe fn owner(p: Staff) -> Club {
    let club = Club(profile_contract_club(p.addr()));
    if club.is_null() { p.club_job() } else { club }
}

/// What the owner asks for him from `buyer` (0: he is not for sale).
pub(crate) unsafe fn asked(owner: Club, buyer: Club, p: Staff) -> i32 {
    let contracts = read_usize(G_CONTRACT_MANAGER);
    if exe::human_manager_is_human_club(owner, 0, 1, 0, 0) != 0 {
        return exe::contract_manager_get_human_asking_price(contracts, owner, buyer, p);
    }
    exe::contract_manager_calc_asking_price(contracts, owner, buyer, p, 0, 1, 1)
}

unsafe fn scouts(club: Club) -> Vec<Staff> {
    let mut all = [0u32; 7];
    exe::database_get_club_scouts(club, all.as_mut_ptr());
    all.into_iter().map(Staff).filter(|s| !s.is_null() && !s.non_player().is_null()).collect()
}

/// The task of ours a scout is on.
pub(crate) unsafe fn task_of(scout: Staff) -> Option<Task> {
    if scout.is_null() {
        return None;
    }
    tasks().into_iter().find(|t| t.what == WATCH && t.by == read_i32(scout.addr()))
}

/// Calls a scout of ours back: nobody writes. False for one who is on none of these tasks.
pub(crate) unsafe fn recall(scout: Staff) -> bool {
    !scout.is_null() && !take(|t| t.what == WATCH && t.by == read_i32(scout.addr())).is_empty()
}

/// In the scouts' lists: the line of a scout who is on a task of ours, as the game's "Scout <name> assigned to ...".
pub(crate) unsafe fn heading(scout: Staff) -> Option<String> {
    let task = task_of(scout)?;
    let (who, whom, day) = (name(scout), name(staff_at(task.player as i32)), spelled(task.due));
    Some(match language() {
        Lang::Pt => format!("{} observa {} até {}", who, whom, day),
        Lang::En => format!("Scout {} is watching {} until {}", who, whom, day),
    })
}

/// And the question before he is called back from it.
pub(crate) unsafe fn recall_question(scout: Staff) -> Option<String> {
    let whom = name(staff_at(task_of(scout)?.player as i32));
    Some(match language() {
        Lang::Pt => format!("Chamar {} de volta? O relatório sobre {} não será escrito.", name(scout), whom),
        Lang::En => format!("Recall scout {}? The report on {} will not be written.", name(scout), whom),
    })
}

/// Whether the game has him on an assignment of its own: one of the manager's lists is this scout's and has an aim.
unsafe fn assigned(scout: Staff, manager: Staff) -> bool {
    (0..10).map(|k| exe::scout_manager_get_search(read_usize(G_SCOUT_MANAGER), k, manager)).any(|list| {
        let (mut a, mut b, mut c, mut d, mut e, mut region) = (0u32, 0u32, 0u32, 0u32, 0u32, 0u8);
        list != 0 && read_u8(list + player_search_fields::LIST_TYPE) == 4 && get_scout(list) == scout.addr() && get_scout_assignment(list, &mut a, &mut b, &mut region, &mut c, &mut d, &mut e) != 0
    })
}

/// The day a scout sent now would be back.
unsafe fn back_on(scout: Staff, p: Staff, club: Club) -> Day {
    let at = owner(p);
    let abroad = if !at.is_null() && at.nation() != club.nation() { number("scout_report_abroad") as i32 } else { 0 };
    let luck = luck(read_u32(G_GAME_RANDOM_SEED), read_i32(scout.addr()), read_i32(p.addr()), today().year(), 11);
    today().plus(days(number("scout_report_days") as i32, abroad, scout.adaptability() as i8 as i32, luck))
}

/// In the profile's Action menu, after the game's own "Scout Player": the text of the item for another club's player whom
/// no scout of the manager's is watching.
pub(crate) unsafe fn menu_item(manager: Staff, p: Staff) -> Option<&'static str> {
    let club = manager.club_job();
    let known = option_on!("scout_report") && !club.is_null() && !p.player().is_null() && read_i32(p.addr()) < read_i32(G_STAFF_COUNT) - 0x10;
    let other = || p.club_job() != club && owner(p) != club && exe::player_regen_get_retirement_status(read_usize(G_PLAYER_REGEN), p) != 2;
    let watched = || tasks().iter().any(|t| t.what == WATCH && t.manager == read_i32(manager.addr()) && t.player == read_i32(p.addr()));
    (known && other() && !watched()).then(|| tr("Send One Scout", "Enviar Um Olheiro"))
}

/// The ids of the items of the screen.
const CHOOSE: u32 = 1;
const CANCEL: u32 = 2;
const CONFIRM: u32 = 3;

/// Opens the screen on a player with the best of the free scouts chosen; false for a club without scouts.
pub(crate) unsafe fn open(manager: Staff, p: Staff) -> bool {
    let club = manager.club_job();
    let all = scouts(club);
    if all.is_empty() {
        return false;
    }
    let free = all.iter().filter(|s| task_of(**s).is_none() && !assigned(**s, manager));
    let best = free.max_by_key(|s| (eye(**s).ability + eye(**s).potential, core::cmp::Reverse(read_i32(s.addr())))).map_or(-1, |s| read_i32(s.addr()));
    if exe::screenmanager_open_screen(SCREEN_MANAGER, build as *const () as u32, answer as *const () as u32, 1, 0u32, 0) != 0 {
        set_screen_param(0, read_i32(p.addr()) as u32);
        set_screen_param(1, best as u32);
    }
    true
}

/// The player of the screen, its manager and his club.
unsafe fn shown() -> (Staff, Staff, Club) {
    let manager = tel26_slot_manager();
    (staff_at(get_screen_param(0) as i32), manager, manager.club_job())
}

/// The screen, as the game's "Request Physio Report": who may go, what each is worth and when he would be back.
unsafe extern "C" fn build() {
    let (p, manager, club) = shown();
    let (mut fore, mut back) = (0u32, 0u32);
    exe::background_set_staff_picture(p, 0, 0);
    exe::database_get_club_kit_colours(club, 1, &mut fore, &mut back);
    exe::screenmanager_add_screen_title(G_SCREEN_MANAGER, back, fore, bytes(&name(p)).as_ptr() as u32);
    exe::screenmanager_add_screen_subtitle(G_SCREEN_MANAGER, bytes(tr("Send One Scout", "Enviar Um Olheiro")).as_ptr() as u32, 1);
    let line = exe::font_get_height(3);
    let under = 0x8c + 2 * line + 0x10; // two lines
    note(0x8c, under, &match language() {
        Lang::Pt => format!("Qual olheiro vai observar {}? Ele volta com um relatório, tão bom quanto ele.", name(p)),
        Lang::En => format!("Which scout will watch {}? He comes back with a report as good as he is.", name(p)),
    });
    let table = Table::new(under + 5, 0x221, &[21, 11, 10, 24]);
    table.titles(&[tr("Scout", "Olheiro"), tr("Ability", "Habilidade"), tr("Potential", "Potencial"), tr("Back on", "Volta em")]);
    let chosen = get_screen_param(1) as i32;
    for (k, s) in scouts(club).into_iter().enumerate() {
        let (line, id) = (k + 2, read_i32(s.addr()));
        let (busy, on) = match task_of(s) {
            Some(t) => (true, format!("{} {}", tr("away until", "fora até"), spelled(t.due))),
            None if assigned(s, manager) => (true, tr("on another assignment", "em outra tarefa").to_string()),
            None => (false, spelled(back_on(s, p, club))),
        };
        let colour = if busy { G_GUI_COLOUR_GREY } else if id == chosen { G_GUI_COLOUR_YELLOW } else { G_GUI_COLOUR_PALE_GREY };
        if busy {
            table.text(0, line as u32, false, colour, &name(s));
        } else {
            table.link(0, line as u32, false, colour, &name(s), CHOOSE, id as u32);
        }
        for (column, text) in [eye(s).ability.to_string(), eye(s).potential.to_string(), on].iter().enumerate() {
            table.text((column + 1) as u32, line as u32, true, colour, text);
        }
    }
    exe::menubar_build(4, 0);
    let widths: [u8; 2] = [3, 1];
    let bar = tel26_add_area(current_human_display(), [0x64, 0x22b, 0x316, 0x24e, 2, widths.as_ptr() as u32, 1, 0, 1, back, u32::MAX]);
    let (grey, pale) = (job_colour(JOB_COLOUR_317E), job_colour(JOB_COLOUR_3184));
    tel36_langlib()(JOB_TEXT, 0x98a1a0); // "Cancel"
    tel26_area_button([bar, 0, 0, 0x30, grey, 0xc, 3, pale, JOB_TEXT as u32, CANCEL, 0]);
    tel36_langlib()(JOB_TEXT, 0x98a198); // "Confirm"
    if chosen >= 0 {
        tel26_area_button([bar, 1, 0, 0x30, grey, 0xc, 3, pale, JOB_TEXT as u32, CONFIRM, 0]);
    } else {
        tel26_area_text([bar, 1, 0, 0x30, grey, 0x2c, 3, pale, JOB_TEXT as u32]);
    }
}

unsafe extern "C" fn answer(raw: u32) -> i32 {
    let item = raw as i16;
    match tel26_item_id(item) as u32 {
        CHOOSE => {
            set_screen_param(1, tel26_item_value(item) as u32);
            -11
        }
        CANCEL => -9,
        CONFIRM => {
            let (p, manager, club) = shown();
            let scout = staff_at(get_screen_param(1) as i32);
            if !club.is_null() && scouts(club).contains(&scout) && task_of(scout).is_none() {
                send(manager, club, scout, p);
            }
            -9
        }
        _ => manager_menu_bar(raw),
    }
}

unsafe fn send(manager: Staff, club: Club, scout: Staff, p: Staff) {
    let due = back_on(scout, p, club);
    add(&Task { what: WATCH, club: read_i32(club.addr()), manager: read_i32(manager.addr()), by: read_i32(scout.addr()), player: read_i32(p.addr()), asked: today(), due, more: Json::Null });
    linha(&format!("club: scout {} goes to watch {} and is back on {}", name(scout), name(p), due));
}

/// For the tests: every free scout goes to a player.
pub(crate) unsafe fn by_itself(manager: Staff, club: Club) {
    let all = read_i32(G_STAFF_COUNT);
    for scout in scouts(club).into_iter().filter(|s| task_of(*s).is_none() && !assigned(*s, manager)) {
        let (day, month, year) = today().date();
        let first = (luck(year as u32, read_i32(scout.addr()), day, month, 13) + 1.0) / 2.0 * (all - 1) as f64;
        let player = (0..all).map(|k| staff_at(((first as i32 + k) % all) as i32)).find(|p| menu_item(manager, *p).is_some());
        if let Some(p) = player {
            send(manager, club, scout, p);
        }
    }
}

/// He is back, and writes; nobody to write to, nothing.
pub(crate) unsafe fn back(task: &Task) {
    let Some(club) = task.own_club() else { return };
    let (scout, p, lang) = (staff_at(task.by as i32), staff_at(task.player as i32), language());
    if p.player().is_null() || owner(p) == club {
        return; // he plays for us by now
    }
    let (who, whom) = (name(scout), name(p));
    let links = [(whom.clone(), Link::Person(task.player)), (who.clone(), Link::Person(task.by))];
    let title = match lang {
        Lang::Pt => format!("Relatório de {} sobre {}", who, whom),
        Lang::En => format!("Report of {} on {}", who, whom),
    };
    let nothing = if !scouts(club).contains(&scout) {
        Some(match lang {
            Lang::Pt => format!("{} não é mais olheiro do clube: ninguém terminou o relatório sobre {}.", who, whom),
            Lang::En => format!("{} is no longer a scout of the club: nobody finished the report on {}.", who, whom),
        })
    } else if exe::player_regen_get_retirement_status(read_usize(G_PLAYER_REGEN), p) == 2 {
        Some(match lang {
            Lang::Pt => format!("{} foi observar {}, que parou de jogar.", who, whom),
            Lang::En => format!("{} went to watch {}, who has given up playing.", who, whom),
        })
    } else {
        None
    };
    if let Some(text) = nothing {
        return write(club, &title, &text, &links);
    }
    // the manager comes to know the player, as when a scout of the game's own lists sees him
    if read_u8(G_ATTRIBUTE_MASKING_ENABLED) != 0 {
        let map = exe::fog_of_war_get_manager_map(read_usize(G_FOG_OF_WAR), club.manager());
        if map != 0 {
            exe::fog_of_war_map_raise_knowledge(map, p, scout);
        }
    }
    let career = read_u32(G_GAME_RANDOM_SEED);
    let luck = |what: u32| luck(career, task.by, task.player, task.asked.year(), what);
    let eye = eye(scout);
    let seen = judge(&eye, &watched(p, club), &rivals(club, p), &luck);
    let at = owner(p);
    let money = if option_value!("scout_report_price") != 0 {
        Money::Silent
    } else if at.is_null() {
        Money::Free
    } else {
        match asked(at, club, p) {
            asked if asked <= 0 => Money::No,
            asked => price(&eye, asked, &luck).map_or(Money::Blind, |(from, to)| Money::Between(money(from, ROUNDED), money(to, ROUNDED))),
        }
    };
    let contract = exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), p);
    let wage = (contract != 0 && !at.is_null() && !matches!(money, Money::Silent)).then(|| {
        let mut text = [0u8; 200];
        exe::staff_contract_format_wage_text(contract, text.as_mut_ptr() as u32, 1, 2);
        central_names::text(text.as_ptr() as u32)
    });
    let named = Named { scout: who, player: whom, club: (!at.is_null()).then(|| club_name(at)), age: p.age() as i8 as i32, money, wage };
    let text = letter(lang, &seen, &named);
    let club_link = named.club.clone().map(|words| (words, Link::Club(read_i32(at.addr()))));
    write(club, &title, &text, &links.into_iter().chain(club_link).collect::<Vec<_>>());
    linha(&format!("club: the report of {} on {}: {:?}", named.scout, named.player, seen));
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: Eye = Eye { ability: 18, potential: 18, keepers: 10, youngsters: 10, tactics: 18, people: 18, discipline: 15, body: 18, motivating: 18, determination: 18 };
    const POOR: Eye = Eye { ability: 7, potential: 7, keepers: 4, youngsters: 4, tactics: 5, people: 5, discipline: 5, body: 5, motivating: 5, determination: 5 };
    const PLAYER: Watched = Watched { ability: 140, potential: 170, age: 24, keeper: false, team: 15.0, conduct: 13.0, body: 10.0, ambition: 17, loyalty: 10, pressure: 5, big_matches: 12, adaptability: 15, foreign: true };

    #[test]
    fn what_he_sees_is_the_player_through_what_he_is_worth() {
        let seen = judge(&GOOD, &PLAYER, &[150, 120, 90], &|_| 0.0);
        assert_eq!(seen, Seen { now: 7, later: 9, trust: 0, place: 1, play: Some((0, 0)), conduct: Some(1), traits: vec![0, 3], body: Some(2), settling: Some(0) });
        // at his worst a good one is half a star away, a poor one two
        let worst = |eye: &Eye| 7 - judge(eye, &PLAYER, &[], &|_| -1.0).now;
        assert_eq!((worst(&GOOD), worst(&POOR)), (1, 2));
        let poor = judge(&POOR, &PLAYER, &[150, 145, 141], &|_| 0.0);
        assert_eq!((poor.trust, poor.place, poor.play, poor.conduct, &poor.traits, poor.body), (3, 2, None, None, &vec![], None));
        assert_eq!(judge(&GOOD, &PLAYER, &[150; 4], &|_| 0.0).place, 3);
        // what he may become is never under what he is
        let done = Watched { potential: 140, ..PLAYER };
        let seen = judge(&GOOD, &done, &[], &|k| if k == 1 { 1.0 } else { -1.0 });
        assert!(seen.later >= seen.now);
        // an eye for goalkeepers and for the young
        let keeper = |keepers| judge(&Eye { keepers, ..POOR }, &Watched { keeper: true, ..PLAYER }, &[], &|_| 1.0).now;
        assert!(keeper(20) < keeper(4));
        let young = |youngsters| judge(&Eye { youngsters, ..POOR }, &Watched { age: 18, ability: 60, ..PLAYER }, &[], &|_| -1.0).later;
        assert!(young(20) > young(4));
    }

    #[test]
    fn stars_and_days() {
        assert_eq!([1.0, 70.0, 140.0, 200.0, 260.0].map(half_stars), [1, 4, 7, 10, 10]);
        assert_eq!([stars(Lang::En, 7), stars(Lang::Pt, 7), stars(Lang::Pt, 8)], ["3.5", "3,5", "4"]);
        assert_eq!([(0, 10, -1.0), (0, 15, -1.0), (0, 10, 1.0), (4, 10, -1.0), (4, 10, 1.0)].map(|(abroad, adaptable, luck)| days(5, abroad, adaptable, luck)), [5, 4, 8, 9, 12]);
        assert_eq!(days(1, 0, 20, -1.0), 1);
    }

    #[test]
    fn the_price_is_about_what_they_ask() {
        assert_eq!(price(&GOOD, 10_000_000, &|_| 0.0), Some((8_800_000, 11_000_000)));
        assert_eq!(price(&GOOD, 55, &|_| 0.0), Some((48, 62)));
        assert_eq!(price(&POOR, 10_000_000, &|_| 0.0), None);
        // no luck puts what they ask in the letter as it is
        for k in -10..=10 {
            let (from, to) = price(&GOOD, 10_000_000, &|_| k as f64 / 10.0).unwrap();
            assert!(from < 10_000_000 && to > 10_000_000);
        }
    }

    #[test]
    fn luck_is_of_the_two_and_of_the_year() {
        let one = luck(7, 10, 20, 2001, 1);
        assert_eq!(one, luck(7, 10, 20, 2001, 1));
        assert!([luck(8, 10, 20, 2001, 1), luck(7, 11, 20, 2001, 1), luck(7, 10, 21, 2001, 1), luck(7, 10, 20, 2002, 1), luck(7, 10, 20, 2001, 2)].iter().all(|o| *o != one));
        let many: Vec<f64> = (0..4000).map(|k| luck(7, k, 20, 2001, 1)).collect();
        assert!(many.iter().all(|l| (-1.0..=1.0).contains(l)) && (many.iter().sum::<f64>() / 4000.0).abs() < 0.05);
        assert!(many.iter().any(|l| *l < -0.95) && many.iter().any(|l| *l > 0.95));
    }

    #[test]
    fn the_letter_in_both_languages() {
        let seen = judge(&GOOD, &PLAYER, &[150], &|_| 0.0);
        let of = || Named { scout: "João Silva".into(), player: "Ronaldo".into(), club: Some("Inter".into()), age: 24, money: Money::Between("8.8M".into(), "11M".into()), wage: Some("25K p/w".into()) };
        let (en, pt) = (letter(Lang::En, &seen, &of()), letter(Lang::Pt, &seen, &of()));
        assert!(en.starts_with("João Silva has watched Ronaldo (24, Inter).\n\nLevel now: 3.5 stars out of 5.\nWhat he may become: 4.5 stars.\nHow far to trust it: high.\n"), "{en}");
        assert!(en.contains("Price: Inter should ask for between 8.8M and 11M.\n") && en.contains("Character: a good professional. Very ambitious. Pressure gets to him.\n"), "{en}");
        assert!(pt.contains("Nível atual: 3,5 estrelas de 5.") && pt.contains("Em outro país: deve se adaptar rápido."), "{pt}");
        assert!([&en, &pt].iter().all(|t| !t.contains("..") && !t.contains(" .") && !t.ends_with('\n')));
        let silent = letter(Lang::En, &seen, &Named { money: Money::Silent, wage: None, club: None, ..of() });
        assert!(!silent.contains("Price") && silent.contains("without a club"));
    }
}
