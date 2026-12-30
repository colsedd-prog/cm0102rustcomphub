//! Three more agents. The one a player of the manager's hires when he asks to leave (option `player_agent`): he looks for a club as the
//! manager's own does (`club_agents`), for nothing. The one of a player of another club who has just been put up for sale at his own
//! wish, who offers him where he would be of use (option `agents_offer_players`). And the one the manager hires to find a club that
//! takes a player on loan (option `loan_agent`): he brings the clubs one by one, and the manager takes one in the player's profile.
use super::central_gate::language;
use super::opt_club::{human_clubs, money, spelled, today, ROUNDED};
use super::opt_club_agents::{at_work, chance as luck_of, may_buy, on_loan, send_out, standing_of, Agent, Buys, Found, STARS};
use super::opt_club_partner::loan_now;
use super::opt_club_scouts::{asked, club_name, luck, name, owner, rivals};
use super::opt_club_tasks::{add, number, take, tasks, write, Link, Task};
use super::*;
use cm0102_central::json::{object, Json};
use cm0102_central::lang::Lang;

pub(crate) static OPTIONS: &[GameOption] = &[
    GameOption { key: "player_agent", label: "Unhappy player's own agent", choices: OFF_ON },
    GameOption { key: "player_agent_chance", label: "He hires one: %", choices: &["35", "10", "20", "50", "75", "100"] },
    GameOption { key: "agents_offer_players", label: "Agents offer you players", choices: OFF_ON },
    GameOption { key: "agents_offer_days", label: "At most one offer in: days", choices: &["5", "1", "3", "10", "15", "30", "60"] },
    GameOption { key: "loan_agent", label: "Hire an agent to loan out", choices: OFF_ON },
    GameOption { key: "loan_agent_fees", label: "What he asks: %", choices: &["100", "25", "50", "150", "200", "300", "400"] },
    GameOption { key: "loan_agent_months", label: "Months of the loan", choices: &["12", "6", "9"] },
    GameOption { key: "loan_agent_validity", label: "The clubs wait: days", choices: &["14", "7", "21", "30", "60"] },
    GameOption { key: "loan_agent_player_choice", label: "The player has a say", choices: OFF_ON },
    GameOption { key: "bosman_on_time", label: "Bosman leaves on time", choices: OFF_ON },
];

/// Option `bosman_on_time`, in the day of the contracts: a player who decided to leave when his contract ends goes once it is over, and
/// the offers for him are called off. The game lets him go on the last day alone, with no offer open, and asks again a month later.
/// Whether he left.
pub(crate) unsafe fn left_on_time(this: u32, date: u32, p: Staff, c: Contract) -> bool {
    if !(option_on!("bosman_on_time") || opt_legends::alone()) || c.leaving_on_bosman() == 0 || !fill_slot_date_before(c.addr() + contract::CONTRACT_EXPIRES, date) {
        return false;
    }
    if p.club_job().is_null() || p.player().is_null() || p.job_for_club() != 0xb || !contract_day_contract(this, p, 4).is_null() {
        return false;
    }
    let transfers = read_usize(G_TRANSFER_MANAGER);
    let all = (0..TransferManagerFields(transfers).offer_capacity() as u32).map(|k| Offer(read_usize(read_usize(transfers) + 4 * k)));
    let open: Vec<Offer> = all.filter(|o| !o.is_null() && o.target_staff_id() == read_usize(p.addr()) && transfer_offer_closed(o.addr()) == 0).collect();
    open.iter().for_each(|o| exe::transfer_manager_collapse_offer(transfers, *o, club_at(o.buyer_club_id() as i32), 0, 1)); // (called off, and told so)
    if exe::transfer_manager_get_offers_for_player(transfers, p, 0u32, 0) != 0 {
        return false;
    }
    linha(&format!("{} left {} for nothing, his contract over; {} offers called off", name(p), club_name(p.club_job()), open.len()));
    contract_day_end_news(this, p, 2, 1);
    exe::transfer_manager_free_transfer_staff(transfers, p, p.club_job(), 0, -1, 0);
    true
}

// The tasks: a player to be offered to a manager, the days without another one; a club for a loan (on its way, and then waiting), and what
// the agent found.
pub(crate) const OFFERED: &str = "offered";
pub(crate) const QUIET: &str = "quiet";
pub(crate) const LOAN_CLUB: &str = "loan_club";
pub(crate) const LOAN_LETTER: &str = "loan_letter";

fn task(what: &'static str, club: Club, manager: Staff, by: i32, p: Staff, days: i32, more: Json) -> Task {
    unsafe { Task { what, club: read_i32(club.addr()), manager: read_i32(manager.addr()), by, player: read_i32(p.addr()), asked: today(), due: today().plus(days), more } }
}

// The player's own.

/// How likely a player who asks to leave is to hire one, in a hundred: the more ambitious and the less loyal, and with no morale left more
/// so.
fn chance(base: i64, ambition: i32, loyalty: i32, morale: i32) -> f64 {
    let most = base as i32 + (ambition - 10) * 3 + (10 - loyalty) * 3 + if morale < -50 { 15 } else { 0 };
    if base >= 100 { 100.0 } else { most.clamp(5, 85) as f64 }
}

/// The stars of the agent a player of so much reputation gets.
fn stars_for(reputation: i32) -> u32 {
    ([2000, 4000, 6000, 8000].iter().filter(|r| reputation > **r).count() + 1) as u32
}

/// In `CONTRACT_MANAGER::handle_transfer_request`, after a player of a human's club asked to leave: he may have an agent from now on, by
/// one chance in a month.
pub(crate) unsafe fn asked_out(p: Staff, club: Club) {
    let id = read_i32(p.addr());
    if !option_on!("player_agent") || p.player().is_null() || at_work(club, p) || on_loan(p) || p.club_job() != club || club.manager().is_null() {
        return;
    }
    let (_, month, year) = today().date();
    let contract = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), p));
    let morale = if contract.is_null() { 0 } else { contract.morale() as i8 as i32 };
    let drawn = (luck(read_u32(G_GAME_RANDOM_SEED), read_i32(club.addr()), id, year * 12 + month, 21) + 1.0) * 50.0;
    if drawn >= chance(number("player_agent_chance"), p.ambition() as i8 as i32, p.loyalty() as i8 as i32, morale) {
        return;
    }
    let agent = Agent { name: Agent::named(p.nation(), id, 0, year), stars: stars_for(p.player().current_reputation() as i16 as i32) };
    let (standing, star) = standing_of(club, p);
    let until = send_out(club.manager(), club, p, -1, &agent, Found { agent: agent.name.clone(), standing, star, own: true, ..Found::default() });
    let (whom, day) = (name(p), spelled(until));
    let (title, text) = match language() {
        Lang::Pt => (format!("{whom} contratou um agente para sair"), format!("{whom} pediu para sair e contratou o agente {}, que vai oferecê-lo a outros clubes.\n\nAs propostas chegam a você, que decide. O agente conta o que achou até {day}.", agent.name)),
        Lang::En => (format!("{whom} has hired an agent to leave"), format!("{whom} has asked to leave and hired the agent {}, who will offer him to other clubs.\n\nThe offers come to you, and you decide. The agent tells what he found by {day}.", agent.name)),
    };
    write(club, &title, &text, &[(whom, Link::Person(id))]);
}

// The one who offers.

/// What a club asks of another one for a player who is of use there: nobody better than two where he plays, he would go, the rules let him,
/// and the money is there.
unsafe fn of_use(club: Club, p: Staff, seller: Club) -> Option<i64> {
    if p.player().is_null() || seller == club {
        return None;
    }
    let shortlists = read_usize(read_usize(G_TRANSFER_MANAGER) + transfer_manager_fields::SHORTLIST_MANAGER);
    let ability = p.player().current_ability() as i16 as i32;
    if (0..50).all(|k| club.squad(k) != 0) || rivals(club, p).iter().filter(|r| **r > ability).count() >= 2
        || exe::shortlist_manager_staff_interest_in_joining_club(shortlists, p, club, 1, 0, 1, 0) < read_f64(rdata::F64_3_15) {
        return None;
    }
    let price = asked(seller, club, p) as i64;
    (price > 0 && may_buy(club, p, seller, price, false) == Buys::Yes).then_some(price)
}

/// In the same routine, after a club of the computer's put a player up for sale because he asked: of those of a day, the most valued one is
/// offered to each manager to whose club he is of use, and then nobody for some days.
pub(crate) unsafe fn just_listed(p: Staff, seller: Club) {
    if !option_on!("agents_offer_players") || p.player().is_null() || on_loan(p) {
        return;
    }
    for (manager, club) in human_clubs() {
        let id = read_i32(club.addr());
        let waits = |t: &Task| t.club == id && (t.what == QUIET || t.what == OFFERED && staff_at(t.player as i32).value() as i32 >= p.value() as i32);
        if tasks().iter().any(waits) || of_use(club, p, seller).is_none() {
            continue;
        }
        take(|t| t.what == OFFERED && t.club == id);
        add(&task(OFFERED, club, manager, read_i32(seller.addr()), p, 1, Json::Null));
    }
}

/// About how much: the first two figures.
fn about(sum: i64) -> i64 {
    let mut unit = 1;
    while sum / unit >= 100 {
        unit *= 10;
    }
    (sum + unit / 2) / unit * unit
}

pub(crate) unsafe fn offered(task_: &Task) {
    let (p, seller) = (staff_at(task_.player as i32), club_at(task_.by as i32));
    let Some(club) = task_.own_club().filter(|_| owner(p) == seller && !on_loan(p) && !opt_club_agents::is_going(p)) else { return };
    let Some(price) = of_use(club, p, seller) else { return };
    add(&task(QUIET, club, club.manager(), -1, p, number("agents_offer_days") as i32, Json::Null));
    let (whom, from, sum, age) = (name(p), club_name(seller), money(about(price), ROUNDED), p.age() as i8);
    linha(&format!("club: {} of {} is offered to {} for about {}", whom, from, club_name(club), about(price)));
    let (title, text) = match language() {
        Lang::Pt => (format!("Um agente oferece {whom}"), format!("O agente de {whom}, de {age} anos, diz que ele pediu para sair do clube, {from}, e que viria para o seu.\n\nO clube pede cerca de {sum}. Se você o quiser, faça a proposta no perfil dele.")),
        Lang::En => (format!("An agent offers you {whom}"), format!("The agent of {whom}, aged {age}, says he has asked to leave his club, {from}, and would come to yours.\n\nThe club asks about {sum}. If you want him, make an offer from his profile.")),
    };
    write(club, &title, &text, &[(whom, Link::Person(task_.player)), (from, Link::Club(task_.by))]);
}

// The one for a loan.

/// What agents of 1 to 5 stars ask, in pounds, and how many clubs they bring at most.
const LOAN_GRADES: [(i64, u32); 5] = [(20_000, 2), (30_000, 3), (40_000, 4), (70_000, 5), (100_000, 5)];

pub(super) fn loan_grade(stars: u32) -> (i64, u32) {
    let (fee, most) = LOAN_GRADES[(stars - 1) as usize];
    (fee * number("loan_agent_fees") / 100, most)
}

/// Where he looks: one star in the country, two in the continent, the others everywhere.
pub(super) unsafe fn reach(stars: u32) -> &'static str {
    match stars {
        1 => opt_club::tr("the country", "o país"),
        2 => opt_club::tr("the continent", "o continente"),
        _ => opt_club::tr("the world", "o mundo"),
    }
}

unsafe fn within(stars: u32, club: Club, other: Club) -> bool {
    let continent = |c: Club| if c.nation().is_null() { 0 } else { c.nation().continent() };
    match stars { 1 => other.nation() == club.nation(), 2 => continent(other) == continent(club), _ => true }
}

/// What the screen says of the chosen one.
pub(super) unsafe fn hired_text(agent: &Agent) -> String {
    let (most, days, months, wait) = (loan_grade(agent.stars).1, first_day(agent.stars), number("loan_agent_months"), number("loan_agent_validity"));
    match language() {
        Lang::Pt => format!("{} traz até {most} clubes que ficam com o jogador emprestado por {months} meses, o primeiro em uns {days} dias. A taxa é paga com o primeiro clube; sem nenhum, ele não cobra. O salário continua com o seu clube.\n\nCada clube espera a sua resposta por {wait} dias, no menu Ação do perfil do jogador.", agent.name),
        Lang::En => format!("{} brings up to {most} clubs that take the player on loan for {months} months, the first in some {days} days. The fee is paid with the first club; without any he charges nothing. Your club goes on paying the wage.\n\nEach club waits {wait} days for your answer, in the Action menu of the player's profile.", agent.name),
    }
}

/// The day the first club comes, from the hiring on.
pub(super) fn first_day(stars: u32) -> i32 {
    5 - stars as i32 / 2
}

/// The item of the profile's Action menu that hires him, and the ones that take one of his clubs.
pub(crate) const HIRE: u32 = 0x7a39;
pub(crate) const ACCEPT: core::ops::Range<u32> = 0x7a40..0x7a48;

unsafe fn is_ours(club: Club, p: Staff) -> bool {
    !club.is_null() && !p.player().is_null() && p.job_for_club() == 11 && owner(p) == club && !on_loan(p) && (p.club_job() == club || opt_club_youth::youth_of(club) == Some(p.club_job()))
}

pub(crate) unsafe fn hire_item(manager: Staff, p: Staff) -> Option<&'static str> {
    (option_on!("loan_agent") && is_ours(manager.club_job(), p) && !at_work(manager.club_job(), p)).then(|| opt_club::tr("Hire an Agent to Loan Him Out", "Contratar Agente (empréstimo)"))
}

/// The clubs that wait for an answer of a club about a player, each with its task.
unsafe fn waiting(club: Club, p: Staff) -> Vec<(i32, Task)> {
    let club_of = |t: &Task| t.more.get("club").int().unwrap_or(-1) as i32;
    let (club, p) = (read_i32(club.addr()), read_i32(p.addr()));
    tasks().into_iter().filter(|t| t.what == LOAN_CLUB && t.player == p && t.club == club && t.more.get("came").bool() == Some(true)).map(|t| (club_of(&t), t)).collect()
}

pub(crate) unsafe fn accept_items(manager: Staff, p: Staff) -> Vec<(String, u32)> {
    if !is_ours(manager.club_job(), p) {
        return Vec::new();
    }
    let words = |club: i32| format!("{} {}", opt_club::tr("Loan Him To", "Aceitar empréstimo:"), unsafe { club_name(club_at(club as i32)) });
    waiting(manager.club_job(), p).iter().zip(ACCEPT).map(|((club, _), item)| (words(*club), item)).collect()
}

/// The answer to one of them: the loan is made at once and the other clubs hear no; false, with the reason at `why`, when the rules bar it.
pub(crate) unsafe fn accept(manager: Staff, p: Staff, item: u32, why: u32) -> bool {
    let (club, id) = (manager.club_job(), read_i32(p.addr()));
    let Some((to, _)) = waiting(club, p).into_iter().nth((item - ACCEPT.start) as usize).filter(|_| is_ours(club, p)) else { return true };
    let done = loan_now(club, club_at(to as i32), p, number("loan_agent_months"), why);
    if done {
        take(|t| t.player == id && t.club == read_i32(club.addr()) && [LOAN_CLUB, LOAN_LETTER].contains(&t.what));
    }
    done
}

pub(super) unsafe fn hire(manager: Staff, club: Club, p: Staff, k: u32) {
    let agent = Agent::of(club, k);
    let (fee, most) = loan_grade(agent.stars);
    let clubs = clubs_for(club, p, agent.stars, most);
    let mut days = first_day(agent.stars);
    for (n, to) in clubs.iter().enumerate() {
        days += if n == 0 { 0 } else { 1 + (luck_of(*to, p, 22) > 0.0) as i32 };
        add(&task(LOAN_CLUB, club, manager, k as i32, p, days, object([("club", (read_i32(to.addr()) as i64).into()), ("came", false.into())])));
    }
    linha(&format!("club: agent {} ({} stars) for a loan of {}: {} clubs", agent.name, agent.stars, name(p), clubs.len()));
    add(&task(LOAN_LETTER, club, manager, k as i32, p, days + 1, object([("agent", agent.name.as_str().into()), ("fee", fee.into()), ("clubs", Vec::<Json>::new().into())])));
}

/// The clubs of his reach that would take a player: the ones where the fewest are better than he, and of equal ones the nearest to his name.
unsafe fn clubs_for(club: Club, p: Staff, stars: u32, most: u32) -> Vec<Club> {
    let transfers = read_usize(G_TRANSFER_MANAGER);
    let (ability, fame) = (p.player().current_ability() as i16 as i32, p.player().current_reputation() as i16 as i32);
    let limit = (club.reputation() as i32).max(fame) + 600 + 800 * stars as i32;
    let mut all: Vec<(u32, i32, Club)> = (0..read_i32(G_CLUB_COUNT) as i32).map(|k| club_at(k)).filter(|c| {
        *c != club && within(stars, club, *c) && !c.division().is_null() && !c.manager().is_null() && c.reputation() as i32 <= limit && !opt_club_youth::is_team(c.addr())
            && exe::human_manager_is_human_club(*c, 1, 1, 0, 0) == 0 && (0..50).filter(|k| c.squad(*k) != 0).count() < 49
    }).map(|c| (rivals(c, p).iter().filter(|r| **r > ability).count(), (c.reputation() as i32 - fame).abs(), c)).filter(|c| c.0 < 3).map(|x| (x.0 as u32, x.1, x.2)).collect();
    all.sort_by_key(|c| (c.0, c.1, unsafe { read_i32(c.2.addr()) }));
    let shortlists = read_usize(transfers + transfer_manager_fields::SHORTLIST_MANAGER);
    let would = |c: Club| option_value!("loan_agent_player_choice") == 0 || exe::shortlist_manager_staff_interest_in_joining_club(shortlists, p, c, 1, 0, 1, 0) >= read_f64(rdata::F64_3_15);
    all.into_iter().map(|c| c.2).filter(|c| would(*c) && exe::transfer_manager_can_loan_player(transfers, *c, p, 0) != 0).take(most as usize).collect()
}

/// A club comes, or it has waited long enough.
pub(crate) unsafe fn loan_club(task_: &Task) {
    if task_.more.get("came").bool() == Some(true) {
        return;
    }
    let p = staff_at(task_.player as i32);
    let to = club_at(task_.more.get("club").int().unwrap_or(-1) as i32);
    let Some(club) = task_.own_club().filter(|club| is_ours(*club, p) && !to.is_null() && exe::human_manager_is_human_club(to, 1, 1, 0, 0) == 0 && !opt_club_agents::is_going(p) && exe::transfer_manager_can_loan_player(read_usize(G_TRANSFER_MANAGER), to, p, 0) != 0) else { return };
    let Some(mut letter) = take(|t| t.what == LOAN_LETTER && t.player == task_.player && t.club == task_.club).pop() else { return };
    let mut clubs = letter.more.get("clubs").arr().to_vec();
    if clubs.is_empty() {
        let finances = exe::financetable_get_club_finance(read_usize(G_FINANCE_TABLE), club);
        exe::finance_pay_other_costs(finances, letter.more.get("fee").int().unwrap_or(0) as u32); // owed with the first one
    }
    clubs.push((read_i32(to.addr()) as i64).into());
    letter.more.set("clubs", Json::from(clubs));
    add(&letter);
    let days = number("loan_agent_validity") as i32;
    let mut more = task_.more.clone();
    more.set("came", true);
    add(&Task { due: today().plus(days), more, ..task_.clone() });
    let (whom, who, day) = (name(p), club_name(to), spelled(today().plus(days)));
    let months = number("loan_agent_months");
    linha(&format!("club: {who} would take {whom} on loan"));
    let (title, text) = match language() {
        Lang::Pt => (format!("{who} quer {whom} emprestado"), format!("{who} quer {whom} emprestado por {months} meses. O salário continua com o seu clube.\n\nPara aceitar, abra o perfil dele, menu Ação, até {day}.")),
        Lang::En => (format!("{who} want {whom} on loan"), format!("{who} want {whom} on loan for {months} months. Your club goes on paying his wage.\n\nTo accept, open his profile, the Action menu, by {day}.")),
    };
    write(club, &title, &text, &[(whom, Link::Person(task_.player)), (who, Link::Club(read_i32(to.addr())))]);
}

/// What he found.
pub(crate) unsafe fn loan_letter(task_: &Task) {
    let p = staff_at(task_.player as i32);
    let Some(club) = task_.own_club().filter(|club| is_ours(*club, p)) else { return };
    let clubs: Vec<Club> = task_.more.get("clubs").arr().iter().filter_map(Json::int).map(|id| club_at(id as i32)).collect();
    let (agent, whom) = (task_.more.get("agent").str().unwrap_or_default().to_string(), name(p));
    let names: Vec<String> = clubs.iter().map(|c| club_name(*c)).collect();
    let title = match language() {
        Lang::Pt => format!("{agent}: um clube para o empréstimo de {whom}"),
        Lang::En => format!("{agent}: a club for the loan of {whom}"),
    };
    let links = core::iter::once((whom.clone(), Link::Person(task_.player))).chain(names.iter().cloned().zip(clubs.iter().map(|c| Link::Club(read_i32(c.addr()))))).collect::<Vec<_>>();
    write(club, &title, &letter_text(language(), &agent, &whom, &names), &links);
}

fn letter_text(lang: Lang, agent: &str, player: &str, clubs: &[String]) -> String {
    let list = clubs.iter().map(|c| format!("\n   {c}")).collect::<String>();
    match (lang, clubs.is_empty()) {
        (Lang::Pt, true) => format!("{agent} procurou um clube que ficasse com {player} emprestado e não achou nenhum. Ele não cobra nada."),
        (Lang::En, true) => format!("{agent} looked for a club to take {player} on loan and found none. He charges nothing."),
        (Lang::Pt, _) => format!("{agent} terminou de procurar um clube para o empréstimo de {player}. Querem ficar com ele:\n{list}\n\nCada um espera a sua resposta alguns dias, no menu Ação do perfil do jogador."),
        (Lang::En, _) => format!("{agent} has finished looking for a club for the loan of {player}. These would take him:\n{list}\n\nEach one waits some days for your answer, in the Action menu of the player's profile."),
    }
}

/// For the tests (`CM_CLUB_TEST`), on the first of a month: one clicks for the manager, and a player asks to leave, one who has nothing left
/// to like there.
pub(crate) unsafe fn by_itself(manager: Staff, club: Club) {
    let month = today().date().1 as u32;
    let squad: Vec<Staff> = (0..50).map(|k| Staff(club.squad((k + month * 11) % 50))).filter(|p| !p.is_null()).collect();
    if let Some((p, item)) = squad.iter().find_map(|p| Some((*p, accept_items(manager, *p).first()?.1))) {
        accept(manager, p, item, 0);
    }
    let contract = |p: &Staff| exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), *p);
    if let Some(p) = squad.iter().filter(|p| hire_item(manager, **p).is_some() && contract(p) != 0).nth(2) {
        Contract(contract(p)).set_morale(-60);
        handle_transfer_request(read_usize(G_CONTRACT_MANAGER), contract(p));
    }
    if let Some(p) = squad.iter().find(|p| hire_item(manager, **p).is_some()) {
        hire(manager, club, *p, month % (STARS.len() as u32));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_hires_an_agent() {
        assert_eq!([chance(35, 10, 10, 0), chance(35, 20, 1, -60), chance(35, 1, 20, 0), chance(35, 15, 8, -51), chance(100, 1, 20, 0)], [35.0, 85.0, 5.0, 71.0, 100.0]);
        assert_eq!([0, 2000, 2001, 6500, 9000].map(stars_for), [1, 1, 2, 4, 5]);
    }

    #[test]
    fn about_how_much() {
        assert_eq!([1_234_567, 987, 99, 1_250_000, 995_000, 0].map(about), [1_200_000, 990, 99, 1_300_000, 1_000_000, 0]);
    }

    #[test]
    fn a_better_agent_is_sooner_and_brings_more() {
        assert_eq!([1, 2, 3, 4, 5].map(first_day), [5, 4, 4, 3, 3]);
        assert!(LOAN_GRADES.windows(2).all(|w| w[0].0 < w[1].0 && w[0].1 <= w[1].1) && ACCEPT.len() >= (LOAN_GRADES[4].1 as usize));
    }

    #[test]
    fn what_he_writes() {
        let pt = letter_text(Lang::Pt, "José Souza", "Caio", &["Santos".to_string(), "Bahia".to_string()]);
        assert!(pt.contains("Querem ficar com ele:\n\n   Santos\n   Bahia\n\n"), "{pt}");
        assert!(letter_text(Lang::En, "John", "Caio", &[]).ends_with("He charges nothing."));
    }
}
