//! An agent hired to sell a player of the club (option `sale_agent`). He looks for the clubs that need the player, that the
//! player would go to and that can pay, brings a few final offers one by one, as the computer's clubs make theirs, and then
//! writes what he found. His fee is owed with the first offer he brings; his share, when one of his clubs buys.
use super::central_gate::language;
use super::opt_club::{money, note, spelled, today, tr, Table, ROUNDED};
use super::opt_club_scouts::{asked, club_name, luck, name, owner, rivals};
use super::opt_club_tasks::{add, number, take, tasks, tasks_about, write, Link, Task};
use super::*;
use cm0102_central::database::bytes;
use cm0102_central::json::{object, Json};
use cm0102_central::lang::{pick, Lang};
use cm0102_central::rounds::Day;

pub(crate) static OPTIONS: &[GameOption] = &[
    GameOption { key: "sale_agent", label: "Hire an agent to sell", choices: OFF_ON },
    GameOption { key: "sale_agent_fees", label: "What he asks: %", choices: &["100", "25", "50", "150", "200", "300", "400"] },
    GameOption { key: "sale_agent_window", label: "His share lasts: days", choices: &["60", "15", "30", "90", "120"] },
    GameOption { key: "sale_agent_player_must_accept", label: "The player says yes", choices: &["On", "Off"] },
    GameOption { key: "sale_agent_any_sale", label: "His share: a sale to", choices: &["His clubs", "Any club"] },
];

/// The tasks: an offer on its way, the agent's letter, the days his share lasts after it.
pub(crate) const OFFER: &str = "offer";
pub(crate) const LETTER: &str = "agent";
pub(crate) const SHARE: &str = "share";

/// What agents of 1 to 5 stars ask and bring: the fee in pounds, the share of the sale beside it and alone, in hundredths,
/// and how many offers at most.
const GRADES: [(i64, i64, i64, u32); 5] = [(50_000, 5, 10, 2), (75_000, 8, 15, 3), (100_000, 10, 20, 4), (200_000, 11, 22, 5), (300_000, 12, 25, 5)];
/// The stars of the six who work for a club in a year.
pub(super) const STARS: [u32; 6] = [1, 2, 3, 3, 4, 5];

/// One of the six, or a player's own.
pub(super) struct Agent {
    pub(super) name: String,
    pub(super) stars: u32,
}

impl Agent {
    /// His name is of the club's country.
    pub(super) unsafe fn of(club: Club, k: u32) -> Agent {
        Agent { name: Agent::named(club.nation(), read_i32(club.addr()), k as i32, today().year()), stars: STARS[k as usize] }
    }

    /// A name of a country, from the game's lists: the most common of a few, the same for the same two numbers all year.
    pub(super) unsafe fn named(nation: Nation, a: i32, b: i32, year: i32) -> String {
        let index = if nation.is_null() { 0 } else { nation_name_index(nation.addr()) };
        let pick = |table: u32, count: u32, start: u32, all: u32, what: u32| {
            let (n, first) = if index != 0 && read_i32(index + count) > 15 { (read_i32(index + count), read_i32(index + start)) } else { (name_count_capped(all), 0) };
            let row = |t: u32| {
                let l = luck(read_u32(G_GAME_RANDOM_SEED), a, b, year, what + t);
                read_usize(table) + (first + ((l + 1.0) / 2.0 * (n - 1) as f64) as i32) as u32 * 60
            };
            central_names::text((0..8).map(row).max_by_key(|r| read_i8(*r + names::WEIGHT)).unwrap_or(read_usize(table)))
        };
        use nation_name_index as own;
        let first = pick(G_FIRST_NAME_TABLE, own::FIRST_NAME_COUNT, own::FIRST_NAME_START, 0xae2398, 100);
        format!("{} {}", first, pick(G_SECOND_NAME_TABLE, own::SECOND_NAME_COUNT, own::SECOND_NAME_START, 0xae239c, 200))
    }

    fn grade(&self) -> (i64, i64, i64, u32) {
        let (fee, beside, alone, most) = GRADES[(self.stars - 1) as usize];
        (fee * number("sale_agent_fees") / 100, beside, alone, most)
    }

    unsafe fn reach(&self) -> &'static str {
        match self.stars {
            1 | 2 => tr("the country", "o país"),
            3 => tr("the continent", "o continente"),
            _ => tr("the world", "o mundo"),
        }
    }
}

// The rules.

/// Where a player stands in the squad: 0 in the team, 1 in and out of it, 2 in the reserves, 3 with no place. `selected`: his
/// place in the team sheet; `better`: how many of ours are better where he plays.
fn standing(selected: Option<u32>, better: u32, age: i32) -> u32 {
    match selected {
        Some(k) if k < 11 => 0,
        None if better == 0 => 0,
        _ if better >= 4 || age >= 32 && better >= 2 => 3,
        Some(_) => 1,
        None if better == 1 => 1,
        None => 2,
    }
}

/// The offer an agent gets from a club that would give `ceiling` for a player worth `market`: a better one gets more, and none
/// takes less than `least`. One of the best of the squad (`star`) never goes under his price.
fn price(star: bool, standing: u32, stars: u32, market: f64, ceiling: f64, least: f64, luck: f64) -> Option<i64> {
    let skill = (stars - 1) as f64 / 4.0;
    let v = if star {
        market * (1.05 + 0.2 * skill) * (1.0 + luck * 0.02)
    } else {
        let most = [1.15, 1.05, 1.0, 1.0][standing as usize];
        let (low, high) = [(0.90, 0.97), (0.80, 0.88), (0.65, 0.78), (0.45, 0.60)][standing as usize];
        let top = if market > 0.0 { ceiling.min(market * most) } else { ceiling };
        top * (low + skill * (high - low) + luck * 0.015).clamp(low, high)
    }
    .max(least);
    // a round sum, and never more than the club would give
    let step = if v >= 1e6 { 1e4 } else if v >= 1e5 { 5e3 } else { 1e3 };
    let price = ((v / step).floor() * step) as i64;
    (price > 0 && v <= ceiling).then_some(price)
}

/// How far from the player's club, or from his own name, the agent's go: in points of reputation.
fn reach_of(stars: u32) -> i32 {
    300 + 700 * stars as i32
}

/// What an unhappy surprise it is, by the player's standing: what his contentment loses.
const UPSET: [i32; 4] = [40, 25, 15, 5];

/// What the agent found: his letter's, in its task until it is written.
#[derive(Clone, PartialEq, Debug, Default)]
pub(super) struct Found {
    pub(super) agent: String,
    /// In hundredths of the sale.
    pub(super) share: i64,
    /// Owed with the first offer.
    pub(super) fee: i64,
    pub(super) standing: u32,
    pub(super) star: bool,
    /// The player hired him.
    pub(super) own: bool,
    /// The clubs that need him, those he would go to, those of them that cannot pay, barred by the rules, or that would give
    /// less than our board takes.
    pub(super) need: i64,
    pub(super) would: i64,
    pub(super) poor: i64,
    pub(super) barred: i64,
    pub(super) low: i64,
    /// The offers brought, and how many fell through on their day.
    pub(super) made: Vec<(i32, i64)>,
    pub(super) fallen: i64,
}

impl Found {
    fn json(&self) -> Json {
        let made: Vec<Json> = self.made.iter().map(|(club, price)| vec![(*club as i64).into(), (*price).into()].into()).collect();
        object([("agent", self.agent.as_str().into()), ("share", self.share.into()), ("fee", self.fee.into()), ("standing", (self.standing as i64).into()), ("star", self.star.into()), ("own", self.own.into()), ("need", self.need.into()),
            ("would", self.would.into()), ("poor", self.poor.into()), ("barred", self.barred.into()), ("low", self.low.into()), ("made", made.into()), ("fallen", self.fallen.into())])
    }

    fn of(v: &Json) -> Found {
        let n = |member: &str| v.get(member).int().unwrap_or(0);
        let made = v.get("made").arr().iter().filter_map(|m| Some((m.arr().first()?.int()? as i32, m.arr().get(1)?.int()?))).collect();
        Found { agent: v.get("agent").str().unwrap_or_default().to_string(), share: n("share"), fee: n("fee"), standing: (n("standing") as u32).min(3), star: v.get("star").bool() == Some(true), own: v.get("own").bool() == Some(true), need: n("need"),
            would: n("would"), poor: n("poor"), barred: n("barred"), low: n("low"), made, fallen: n("fallen") }
    }
}

// The game.

/// The item of the profile's Action menu, among those of `staff_screens_profile_input`.
pub(crate) const HIRE: u32 = 0x7a21;

unsafe fn contract_of(p: Staff) -> Contract {
    Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), p))
}

pub(super) unsafe fn on_loan(p: Staff) -> bool {
    exe::contract_manager_get_loan_contract(read_usize(G_CONTRACT_MANAGER), p) != 0
}

/// The player already wants to go, or is for sale: an agent is no news to him.
unsafe fn wants_out(p: Staff) -> bool {
    let c = contract_of(p);
    exe::staff_is_transfer_listed_or_requested(p, 0u32) != 0 || !c.is_null() && (c.transfer_status() & 8 != 0 || c.morale() < 0)
}

/// Whether an agent of the club still looks for another one for him, to sell him or for a loan.
pub(super) unsafe fn at_work(club: Club, p: Staff) -> bool {
    let (club, p) = (read_i32(club.addr()), read_i32(p.addr()));
    tasks().iter().any(|t| [LETTER, opt_club_agents_more::LOAN_LETTER].contains(&t.what) && t.player == p && t.club == club)
}

/// In the profile's Action menu, after "Set Transfer Status": the text of the item for a player of the manager's own.
pub(crate) unsafe fn menu_item(manager: Staff, p: Staff) -> Option<&'static str> {
    let club = manager.club_job();
    let ours = option_on!("sale_agent") && !club.is_null() && !p.player().is_null() && owner(p) == club && p.club_job() == club && !on_loan(p);
    (ours && !at_work(club, p)).then(|| tr("Hire an Agent to Sell Him", "Contratar Agente (venda)"))
}

const CHOOSE: u32 = 1;
const CANCEL: u32 = 2;
/// He is hired: for the share alone (0), or for the fee and a share (1).
const AGREED: u32 = 3;

/// `loan`: he is to find a club that takes the player on loan (option `loan_agent`).
pub(crate) unsafe fn open(p: Staff, loan: bool) {
    if exe::screenmanager_open_screen(SCREEN_MANAGER, build as *const () as u32, answer as *const () as u32, 1, 0u32, 0) != 0 {
        set_screen_param(0, read_i32(p.addr()) as u32);
        set_screen_param(1, 2); // the first of three stars
        set_screen_param(2, loan as u32);
    }
}

unsafe fn for_a_loan() -> bool {
    get_screen_param(2) != 0
}

/// The player of the screen, its manager and his club.
unsafe fn shown() -> (Staff, Staff, Club) {
    let manager = tel26_slot_manager();
    (staff_at(get_screen_param(0) as i32), manager, manager.club_job())
}

unsafe fn finance_of(club: Club) -> u32 {
    exe::financetable_get_club_finance(read_usize(G_FINANCE_TABLE), club)
}

/// Whether the club has the money for a fee.
unsafe fn can_pay(club: Club, fee: i64) -> bool {
    let own = finance_of(club);
    own != 0 && Finance(own).balance() >= fee
}

unsafe extern "C" fn build() {
    let (p, _, club) = shown();
    let (mut fore, mut back) = (0u32, 0u32);
    exe::background_set_staff_picture(p, 0, 0);
    exe::database_get_club_kit_colours(club, 1, &mut fore, &mut back);
    exe::screenmanager_add_screen_title(G_SCREEN_MANAGER, back, fore, bytes(&name(p)).as_ptr() as u32);
    let loan = for_a_loan();
    let what = if loan { tr("Hire an Agent to Loan Him Out", "Contratar Agente (empréstimo)") } else { tr("Hire an Agent to Sell Him", "Contratar Agente (venda)") };
    exe::screenmanager_add_screen_subtitle(G_SCREEN_MANAGER, bytes(what).as_ptr() as u32, 1);
    let chosen = get_screen_param(1).min((STARS.len() - 1) as u32);
    let under = 0x8c + (STARS.len() as i32 + 2) * exe::font_get_height(3) + 0x10;
    let table = Table::new(0x8c, under, &[39, 17, 26, 27, 23]);
    let sums = if loan { [tr("Fee", "Taxa"), tr("Clubs", "Clubes")] } else { [tr("Fee and share", "Taxa e parte"), tr("Share alone", "Só a parte")] };
    table.titles(&[tr("Agent", "Agente"), tr("Stars", "Estrelas"), tr("He looks in", "Procura em"), sums[0], sums[1]]);
    let mut fee_of_chosen = 0;
    for k in 0..STARS.len() {
        let agent = Agent::of(club, k as u32);
        let (mut fee, beside, alone, _) = agent.grade();
        let mut cells = ["*".repeat(agent.stars as usize), agent.reach().to_string(), format!("{} + {}%", money(fee, ROUNDED), beside), format!("{}%", alone)];
        if loan {
            let (its_fee, most) = opt_club_agents_more::loan_grade(agent.stars);
            (fee, cells[1]) = (its_fee, opt_club_agents_more::reach(agent.stars).to_string());
            (cells[2], cells[3]) = (money(fee, ROUNDED), format!("{} {}", tr("up to", "até"), most));
        }
        let colour = if k == (chosen as usize) { G_GUI_COLOUR_YELLOW } else { G_GUI_COLOUR_PALE_GREY };
        if k == (chosen as usize) { fee_of_chosen = fee }
        table.link(0, (k + 2) as u32, false, colour, &agent.name, CHOOSE, k as u32);
        for (column, text) in cells.iter().enumerate() {
            table.text((column + 1) as u32, (k + 2) as u32, true, colour, text);
        }
    }
    let agent = Agent::of(club, chosen);
    let (_, _, _, most) = agent.grade();
    let mut said = match language() {
        Lang::Pt => format!("{} traz até {} propostas finais, a primeira em uns {} dias, e depois conta o que achou. A taxa é paga com a primeira proposta; a parte, se um dos clubes dele comprar.", agent.name, most, 7 - agent.stars),
        Lang::En => format!("{} brings up to {} final offers, the first in some {} days, and then tells what he found. The fee is paid with the first offer; the share, if one of his clubs buys.", agent.name, most, 7 - agent.stars),
    };
    if loan {
        said = opt_club_agents_more::hired_text(&agent);
    } else if !wants_out(p) {
        said += &match language() {
            Lang::Pt => format!("\n\n{} não quer sair: um agente vai deixá-lo descontente, e ele vai culpar você.", name(p)),
            Lang::En => format!("\n\n{} does not want to leave: an agent will upset him, and he will blame you.", name(p)),
        };
    }
    let able = can_pay(club, fee_of_chosen);
    if !able {
        said += tr("\n\nThe club does not have the money for his fee.", "\n\nO clube não tem o dinheiro da taxa dele.");
    }
    note(under + 5, 0x221, &said);
    exe::menubar_build(4, 0);
    let widths: [u8; 3] = [1, 1, 1];
    let bar = tel26_add_area(current_human_display(), [0x64, 0x22b, 0x316, 0x24e, 3, widths.as_ptr() as u32, 1, 0, 1, back, u32::MAX]);
    let (grey, pale) = (job_colour(JOB_COLOUR_317E), job_colour(JOB_COLOUR_3184));
    tel36_langlib()(JOB_TEXT, 0x98a1a0); // "Cancel"
    tel26_area_button([bar, 0, 0, 0x30, grey, 0xc, 3, pale, JOB_TEXT as u32, CANCEL, 0]);
    let (alone, both) = (bytes(tr("Share Alone", "Só a parte")), bytes(if loan { tr("Hire", "Contratar") } else { tr("Fee and Share", "Taxa e parte") }));
    if !loan {
        tel26_area_button([bar, 1, 0, 0x30, grey, 0xc, 3, pale, alone.as_ptr() as u32, AGREED, 0]);
    }
    if able {
        tel26_area_button([bar, 2, 0, 0x30, grey, 0xc, 3, pale, both.as_ptr() as u32, AGREED, 1]);
    } else {
        tel26_area_text([bar, 2, 0, 0x30, grey, 0x2c, 3, pale, both.as_ptr() as u32]);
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
        AGREED => {
            let (p, manager, club) = shown();
            if for_a_loan() {
                if opt_club_agents_more::hire_item(manager, p).is_some() {
                    opt_club_agents_more::hire(manager, club, p, get_screen_param(1).min((STARS.len() - 1) as u32));
                }
            } else if menu_item(manager, p).is_some() {
                hire(manager, club, p, get_screen_param(1).min((STARS.len() - 1) as u32), tel26_item_value(item) != 0);
            }
            -9
        }
        _ => manager_menu_bar(raw),
    }
}

/// Where a player stands in his squad, and whether he is one of the best of it: of the first three, or the best known.
pub(super) unsafe fn standing_of(club: Club, p: Staff) -> (u32, bool) {
    let ability = p.player().current_ability() as i16 as i32;
    let own = rivals(club, p);
    let selected = u32::try_from(exe::tactics_find_selection_slot(read_usize(G_TACTICS), club, p, 0) as i8).ok();
    let place = standing(selected, own.iter().filter(|r| **r > ability).count() as u32, p.age() as i8 as i32);
    let squad = || (0..50).map(|k| Staff(club.squad(k))).filter(|s| !s.is_null() && *s != p && !s.player().is_null());
    (place, squad().filter(|s| s.player().current_ability() as i16 as i32 > ability).count() < 3 || !squad().any(|s| s.player().current_reputation() > p.player().current_reputation()))
}

unsafe fn hire(manager: Staff, club: Club, p: Staff, k: u32, with_fee: bool) {
    let agent = Agent::of(club, k);
    let (fee, beside, alone, _) = agent.grade();
    let (place, star) = standing_of(club, p);
    if !wants_out(p) {
        let c = contract_of(p);
        if !c.is_null() {
            c.set_morale((c.morale() as i32 - UPSET[place as usize]).max(-100) as i8);
        }
        exe::staff_add_disliked_staff(p, manager, 1);
    }
    // for sale from here on: one who is not hears no club in his first year or so at his own
    exe::shortlist_manager_transfer_list_player(shortlists(), p, 1);
    send_out(manager, club, p, k as i32, &agent, Found { agent: agent.name.clone(), share: if with_fee { beside } else { alone }, fee: if with_fee { fee } else { 0 }, standing: place, star, ..Found::default() });
}

/// An agent sets out for a player: his offers, each on its day, and his letter, whose day is given.
pub(super) unsafe fn send_out(manager: Staff, club: Club, p: Staff, by: i32, agent: &Agent, mut found: Found) -> Day {
    let (id, most) = (read_i32(p.addr()), agent.grade().3);
    let need = needing(club, p, agent);
    found.need = need.len() as i64;
    let mut due = today().plus(6 - agent.stars as i32);
    let task = |what: &'static str, due, more| Task { what, club: read_i32(club.addr()), manager: read_i32(manager.addr()), by, player: id, asked: today(), due, more };
    for (buyer, price) in look(club, p, agent, most, need, &mut found) {
        due = due.plus(1 + (chance(buyer, p, 12) > 0.0) as i32);
        add(&task(OFFER, due, object([("buyer", (read_i32(buyer.addr()) as i64).into()), ("price", price.into())])));
    }
    linha(&format!("club: agent {} ({} stars) for {}: {:?}, his letter on {}", agent.name, agent.stars, name(p), found, due.plus(1)));
    add(&task(LETTER, due.plus(1), found.json()));
    due.plus(1)
}

/// For the tests: an agent for the first player there is from another one each month.
pub(crate) unsafe fn by_itself(manager: Staff, club: Club) {
    let month = today().date().1 as u32;
    let player = (0..50).map(|k| Staff(club.squad((k + month * 7) % 50))).find(|p| !p.is_null() && menu_item(manager, *p).is_some());
    if let Some(p) = player {
        hire(manager, club, p, month % (STARS.len() as u32), month % 2 == 0);
    }
}

/// The luck of a club with a player this year.
pub(super) unsafe fn chance(club: Club, p: Staff, what: u32) -> f64 {
    luck(read_u32(G_GAME_RANDOM_SEED), read_i32(club.addr()), read_i32(p.addr()), today().year(), what)
}

unsafe fn shortlists() -> u32 {
    read_usize(read_usize(G_TRANSFER_MANAGER) + transfer_manager_fields::SHORTLIST_MANAGER)
}

/// The clubs within an agent's reach that need the player, and what ours asks of each for him.
unsafe fn needing(club: Club, p: Staff, agent: &Agent) -> Vec<(Club, i32)> {
    let ability = p.player().current_ability() as i16 as i32;
    let limit = (club.reputation() as i32).max(p.player().current_reputation() as i16 as i32) + reach_of(agent.stars);
    let continent = |n: Nation| if n.is_null() { 0 } else { n.continent() };
    (0..read_i32(G_CLUB_COUNT) as i32).map(|k| club_at(k)).filter(|c| {
        let near = match agent.stars { 1 | 2 => c.nation() == club.nation(), 3 => continent(c.nation()) == continent(club.nation()), _ => true };
        *c != club && near && !c.division().is_null() && !c.manager().is_null() && c.reputation() as i32 <= limit && exe::human_manager_is_human_club(*c, 0, 1, 0, 0) == 0
            && (0..50).filter(|k| c.squad(*k) != 0).count() < 49 && rivals(*c, p).iter().filter(|r| **r > ability).count() < 2
    }).map(|c| (c, asked(club, c, p))).collect()
}

/// Of those, the clubs that make an offer, and what: the best first, and of equal ones the club nearest to his name.
unsafe fn look(club: Club, p: Staff, agent: &Agent, most: u32, need: Vec<(Club, i32)>, found: &mut Found) -> Vec<(Club, i64)> {
    let mut offers: Vec<(Club, i64)> = Vec::new();
    let least = least(club, p);
    // his own agent offers him as one who is for sale, which his club has not said: without it he hears no club
    let contract = contract_of(p);
    let said = (found.own && !contract.is_null()).then(|| contract.transfer_status());
    if let Some(marks) = said {
        contract.set_transfer_status(marks | transfer_status::TRANSFER_LISTED | transfer_status::TRANSFER_REQUESTED);
    }
    for (c, market) in need {
        if exe::shortlist_manager_staff_interest_in_joining_club(shortlists(), p, c, 1, 0, 1, 0) < read_f64(rdata::F64_3_15) {
            continue; // the computer's clubs buy from there on
        }
        found.would += 1;
        let most = ceiling(c, p) as f64;
        match price(found.star, found.standing, agent.stars, market as f64, most, least, chance(c, p, 9)) {
            Some(v) => offers.push((c, v)),
            None => found.low += (most > 0.0 && most < least) as i64,
        }
    }
    if let Some(marks) = said {
        contract.set_transfer_status(marks);
    }
    let fame = p.player().current_reputation() as i16 as i32;
    offers.sort_by_key(|(c, v)| (core::cmp::Reverse(*v), (c.reputation() as i32 - fame).abs(), read_i32(c.addr())));
    let mut brought = Vec::new();
    for (c, v) in offers {
        if brought.len() == (most as usize) {
            break;
        }
        match may_buy(c, p, club, v, found.own) {
            Buys::Yes => brought.push((c, v)),
            Buys::Barred => found.barred += 1,
            Buys::Poor => found.poor += 1,
            Buys::Bidding => {}
        }
    }
    brought
}

/// The least our board lets him go for (`MANAGER_MANAGER::check_board_transfer_veto`: half of what he is worth, or a sixth of it when
/// he is not happy here), and some more, for what may change until the sale.
unsafe fn least(club: Club, p: Staff) -> f64 {
    let contracts = read_usize(G_CONTRACT_MANAGER);
    let worth = exe::contract_manager_calc_asking_price(contracts, club, club, p, 0, 0, 1).min(exe::contract_manager_calc_player_value(contracts, p, club, 0, -1, 1)) as f64;
    let any_sum = (club.reputation() as f64 * 0.2).powi(2).clamp(150_000.0, 2_000_000.0);
    if option_on!("board_allows_offers") || worth <= any_sum {
        return 0.0;
    }
    let c = contract_of(p);
    worth * if !c.is_null() && c.happiness() > 0 { 0.55 } else { 0.2 }
}

/// What a club would give for the player at the most (`Shortlist_Manager::value_player_for_club`), for a place in its list where
/// he plays.
unsafe fn ceiling(club: Club, p: Staff) -> i32 {
    let mask = exe::formation_get_position_mask(p.player());
    let position = [1u16, 2, 4, 0x10, 8, 0x20].into_iter().find(|m| mask & m != 0).unwrap_or(0x40);
    let mut place = [0u8; 0x40];
    let at = place.as_mut_ptr() as u32;
    write_u8(at, 0xb); // a player
    write_u16(at + shortlist_slot::POSITION, position);
    write_i32(at + shortlist_slot::PRICE, 10_000);
    write_i32(at + shortlist_slot::TARGET_STAFF_ID, read_i32(p.addr()));
    write_i32(at + shortlist_slot::REPLACEMENT_STAFF_ID, -1);
    write_i32(at + shortlist_slot::OFFER_REF, -1);
    let mut score = 0;
    exe::shortlist_manager_value_player_for_club(shortlists(), club, p, at, &mut score, -1, 0)
}

#[derive(PartialEq)]
pub(super) enum Buys {
    Yes,
    Bidding,
    Barred,
    Poor,
}

/// Whether it is settled already where he goes: a move with a day, or a contract agreed with a club. Nobody makes an offer for him then,
/// nor does an agent go on looking.
pub(crate) unsafe fn is_going(p: Staff) -> bool {
    let transfers = read_usize(G_TRANSFER_MANAGER);
    exe::transfer_manager_get_future_transfer(transfers, p, 0 as u32) != 0 || exe::transfer_manager_get_agreed_contract_club(transfers, p, 0) != 0
}

/// Whether a club may make an offer of so much today. `own`: of the player's own agent, who has asked him already.
pub(super) unsafe fn may_buy(buyer: Club, p: Staff, seller: Club, price: i64, own: bool) -> Buys {
    let transfers = read_usize(G_TRANSFER_MANAGER);
    if exe::transfer_manager_find_club_offer_for_player(transfers, p, buyer, 1) != 0 {
        return Buys::Bidding;
    }
    let mut why = 0u16;
    if exe::transfer_manager_can_sign_player(transfers, buyer, G_CURRENT_DATE, p, seller, 1, &mut why) == 0 && why != 9 {
        return Buys::Barred; // (9: the computer's clubs bid all the same)
    }
    let purse = finance_of(buyer);
    let able = purse != 0 && exe::finance_get_transfer_budget(purse, p.addr() as u32, 0, 0u32, 1, 0) >= price;
    if able && (own || option_value!("sale_agent_player_must_accept") == 0 || has_his_wage(buyer, p)) { Buys::Yes } else { Buys::Poor }
}

/// Whether a club would offer him a contract he takes. (It is only written here, and nobody gets it.)
unsafe fn has_his_wage(buyer: Club, p: Staff) -> bool {
    let mut terms = [0u32; 0x14];
    let at = terms.as_mut_ptr() as u32;
    exe::new_staff_contract(at);
    exe::contract_manager_offer_contract(read_usize(G_CONTRACT_MANAGER), p, buyer.addr() as u32, at as u32, -1, 1.0, 2) != 0
}

/// The day of an offer: it is made if everything still stands.
pub(crate) unsafe fn offer(task: &Task) {
    let (buyer, price) = (club_at(task.more.get("buyer").int().unwrap_or(-1) as i32), task.more.get("price").int().unwrap_or(0));
    let p = staff_at(task.player as i32);
    let club = task.own_club().filter(|club| !p.player().is_null() && owner(p) == *club && p.club_job() == *club && !on_loan(p));
    let Some(mut letter) = take(|t| t.what == LETTER && t.player == task.player && t.club == task.club).pop() else { return };
    let mut found = Found::of(&letter.more);
    let stands = club.is_some_and(|club| !buyer.is_null() && !is_going(p) && exe::human_manager_is_human_club(buyer, 0, 1, 0, 0) == 0 && may_buy(buyer, p, club, price, found.own) == Buys::Yes);
    if let Some(club) = club.filter(|_| stands) {
        make_offer(buyer, p, price);
        found.made.push((read_i32(buyer.addr()), price));
        if found.fee > 0 && found.made.len() == 1 {
            exe::finance_pay_other_costs(finance_of(club), found.fee as u32);
        }
        linha(&format!("club: agent {} brings {}'s offer of {} for {}", found.agent, club_name(buyer), price, name(p)));
    } else {
        found.fallen += 1;
        linha(&format!("club: agent {}: the offer of {} for {} falls through", found.agent, club_name(buyer), name(p)));
    }
    letter.more = found.json();
    add(&letter);
}

/// An offer as a computer's club makes it, final: the fee at once, no clause.
pub(super) unsafe fn make_offer(buyer: Club, p: Staff, price: i64) {
    let mut offer = [0u8; 0x48];
    let at = offer.as_mut_ptr() as u32;
    exe::new_transfer_offer(at);
    let o = Offer(at);
    o.set_buyer_club_id(read_i32(buyer.addr()) as u32);
    o.set_target_staff_id(read_i32(p.addr()) as u32);
    o.set_job_type(0xb);
    o.set_fee(price as u32);
    o.set_offer_type(0);
    o.set_serial(u32::MAX);
    o.set_negotiation_index(u32::MAX);
    o.set_status(0);
    o.set_terms_state(0);
    o.set_player_aware(0);
    o.set_response_round(0);
    o.set_pre_contract(0);
    o.set_completion_timing(o.completion_timing() & 0xf0);
    o.set_offer_kind(o.offer_kind() & !0xf | FINAL);
    o.set_appearance_fee(0);
    o.set_appearance_games(0xa);
    o.set_international_fee(0);
    o.set_international_games(0xa);
    o.set_sell_on_percent(0);
    o.set_instalments(0);
    exe::transfer_manager_add_transfer_offer(read_usize(G_TRANSFER_MANAGER), at as *mut u8, core::ptr::null_mut());
    exe::drop_transfer_offer(at);
}

/// The kind of an offer the club will not raise.
const FINAL: u32 = 2;

const STANDINGS: [(&str, &str); 4] = [("in the team", "titular"), ("in and out of the team", "no rodízio"), ("in the reserves", "reserva"), ("with no place in the squad", "sem espaço no elenco")];

/// The letter on what he found, in words; `offers`: the clubs and the sums he brought.
fn letter_text(lang: Lang, player: &str, found: &Found, offers: &[(String, String)], until: Option<&str>) -> String {
    let place = pick(lang, STANDINGS[found.standing as usize].0, STANDINGS[found.standing as usize].1);
    let clubs = |n: i64| if lang == Lang::Pt { format!("{} clube{}", n, if n == 1 { "" } else { "s" }) } else { format!("{} club{}", n, if n == 1 { "" } else { "s" }) };
    let mut text = match (lang, found.own) {
        (Lang::Pt, false) => format!("{} procurou um clube para {}, {}.\n\n", found.agent, player, place),
        (Lang::En, false) => format!("{} looked for a club for {}, {}.\n\n", found.agent, player, place),
        (Lang::Pt, true) => format!("O agente de {}, {}, procurou um clube para ele, {} no seu.\n\n", player, found.agent, place),
        (Lang::En, true) => format!("The agent of {}, {}, looked for a club for him, {} at yours.\n\n", player, found.agent, place),
    };
    text += &match (lang, found.need, found.would) {
        (Lang::Pt, 0, _) => "Ao alcance dele, nenhum clube precisa de um jogador assim.\n".to_string(),
        (Lang::En, 0, _) => "Within his reach no club needs a player like him.\n".to_string(),
        (Lang::Pt, n, 0) => format!("{} {} de um jogador assim, mas ele não aceitaria nenhum.\n", clubs(n), if n == 1 { "precisa" } else { "precisam" }),
        (Lang::En, n, 0) => format!("{} {} a player like him, but he would go to none of them.\n", clubs(n), if n == 1 { "needs" } else { "need" }),
        (Lang::Pt, n, w) => format!("{} {} de um jogador assim, e ele aceitaria {}.\n", clubs(n), if n == 1 { "precisa" } else { "precisam" }, w),
        (Lang::En, n, w) => format!("{} {} a player like him, and he would go to {}.\n", clubs(n), if n == 1 { "needs" } else { "need" }, w),
    };
    if offers.is_empty() {
        text += pick(lang, "None made an offer.\n", "Nenhum fez proposta.\n");
    } else {
        text += pick(lang, "\nThe final offers he brought:\n", "\nAs propostas finais que ele trouxe:\n");
        offers.iter().for_each(|(club, sum)| text += &format!("   {}: {}\n", club, sum));
    }
    for (n, en, one, more) in [(found.fallen, "had agreed and drew back", "tinha acertado e desistiu", "tinham acertado e desistiram"), (found.poor, "would buy but cannot pay the price or his wage", "compraria, mas não tem como pagar o preço ou o salário dele", "comprariam, mas não têm como pagar o preço ou o salário dele"),
        (found.low, "would give less than our board accepts", "pagaria menos do que a nossa diretoria aceita", "pagariam menos do que a nossa diretoria aceita"),
        (found.barred, "could not sign him by the transfer rules", "não pode contratá-lo pelas regras de transferência", "não podem contratá-lo pelas regras de transferência")] {
        if n > 0 {
            text += &format!("\n{} {}.", clubs(n), pick(lang, en, if n == 1 { one } else { more }));
        }
    }
    if found.star && found.would > 0 {
        text += pick(lang, "\nHe is one of the best we have: no offer under his price was taken.", "\nEle é um dos melhores do elenco: proposta abaixo do preço dele não foi aceita.");
    }
    if let Some(until) = until {
        text += &match lang {
            Lang::Pt => format!("\n\nSe um desses clubes o comprar até {}, {}% da venda é do agente.", until, found.share),
            Lang::En => format!("\n\nIf one of these clubs buys him by {}, {}% of the sale is the agent's.", until, found.share),
        };
    }
    text.trim_end().to_string()
}

/// He tells what he found; his share lasts some days more, and for as long the player goes to the clubs of an agent of his own.
pub(crate) unsafe fn letter(task: &Task) {
    let found = Found::of(&task.more);
    let until = today().plus(number("sale_agent_window") as i32);
    let lasts = found.share > 0 && (!found.made.is_empty() || option_on!("sale_agent_any_sale"));
    if lasts || found.own && !found.made.is_empty() {
        add(&Task { what: SHARE, due: until, ..task.clone() });
    }
    let Some(club) = task.own_club() else { return };
    let (p, lang) = (staff_at(task.player as i32), language());
    let named: Vec<(Club, i64)> = found.made.iter().map(|(id, v)| (club_at(*id as i32), *v)).collect();
    let mut offers = Vec::new();
    for (c, v) in &named {
        offers.push((club_name(*c), money(*v, ROUNDED)));
    }
    let title = match lang {
        Lang::Pt => format!("{}: um clube para {}", found.agent, name(p)),
        Lang::En => format!("{}: a club for {}", found.agent, name(p)),
    };
    let day = if lasts { Some(spelled(until)) } else { None };
    let links = core::iter::once((name(p), Link::Person(task.player))).chain(named.iter().zip(&offers).map(|((c, _), (words, _))| (words.clone(), Link::Club(read_i32(c.addr())))));
    linha(&format!("club: the letter of agent {}: {:?}", found.agent, found));
    write(club, &title, &letter_text(lang, &name(p), &found, &offers, day.as_deref().filter(|_| !named.is_empty())), &links.collect::<Vec<_>>());
}

/// The days of his share are over, but for a sale already agreed for a later day.
pub(crate) unsafe fn share_over(task: &Task) {
    if exe::transfer_manager_get_future_transfer(read_usize(G_TRANSFER_MANAGER), staff_at(task.player as i32), 0) != 0 {
        add(&Task { due: today().plus(7), ..task.clone() });
    }
}

/// In `TRANSFER_MANAGER::finalise_transfer`, before the player goes: the share of the agent who brought the buyer.
pub(crate) unsafe fn sold(p: Staff, seller: Club, buyer: Club, fee: i64) {
    if seller.is_null() || !tasks_about(read_i32(p.addr())).iter().any(|t| [OFFER, LETTER, SHARE].contains(&t.what)) {
        return;
    }
    let of = take(|t| t.player == read_i32(p.addr()) && [OFFER, LETTER, SHARE].contains(&t.what));
    let any = option_on!("sale_agent_any_sale");
    let his = |t: &&Task| t.what != OFFER && t.club == read_i32(seller.addr()) && (any || Found::of(&t.more).made.iter().any(|m| m.0 == read_i32(buyer.addr())));
    let Some(task) = of.iter().rev().find(his) else { return };
    let found = Found::of(&task.more);
    let share = fee * found.share / 100;
    let purse = finance_of(seller);
    if share <= 0 || purse == 0 {
        return;
    }
    exe::finance_pay_other_costs(purse, share as u32);
    linha(&format!("club: agent {}: {}% of the {} for {}: {}", found.agent, found.share, fee, name(p), share));
    let Some(club) = task.own_club() else { return };
    let (whom, to, sum, his) = (name(p), club_name(buyer), money(fee, ROUNDED), money(share, ROUNDED));
    let (title, text) = match language() {
        Lang::Pt => (format!("A parte de {} na venda de {}", found.agent, whom), format!("{} foi para {} por {}.\n\nA parte do agente {} é {}% da venda, {}, já tirada do dinheiro do clube.", whom, to, sum, found.agent, found.share, his)),
        Lang::En => (format!("{}'s share of the sale of {}", found.agent, whom), format!("{} has gone to {} for {}.\n\nThe share of the agent {} is {}% of the sale, {}, already taken from the club's money.", whom, to, sum, found.agent, found.share, his)),
    };
    write(club, &title, &text, &[(whom, Link::Person(task.player)), (to, Link::Club(read_i32(buyer.addr())))]);
}

/// In the interest of a player in a club, and in the contract between them: he goes where the agent took him, for what they pay, the
/// manager's (by the option) or his own.
pub(crate) unsafe fn obliged(p: Staff, club: Club) -> bool {
    let (ours, own) = (option_on!("sale_agent") && option_value!("sale_agent_player_must_accept") == 0, option_on!("player_agent"));
    if !(ours || own) || p.is_null() || club.is_null() {
        return false;
    }
    let (p, club) = (read_i32(p.addr()), read_i32(club.addr()));
    let brought = |found: Found| (if found.own { own } else { ours }) && found.made.iter().any(|m| m.0 == club);
    tasks_about(p).iter().any(|t| [LETTER, SHARE].contains(&t.what) && brought(Found::of(&t.more)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn where_he_stands() {
        let of = |selected, better, age| standing(selected, better, age);
        assert_eq!([of(Some(3), 5, 34), of(None, 0, 25), of(Some(12), 1, 25), of(None, 1, 25), of(None, 2, 25), of(None, 2, 33), of(Some(15), 4, 25)], [0, 0, 1, 1, 2, 3, 3]);
    }

    #[test]
    fn what_a_club_offers() {
        // a better agent gets more, and nobody more than the club would give
        let of = |standing, stars, ceiling: f64| price(false, standing, stars, 1_000_000.0, ceiling, 0.0, 0.0).unwrap();
        assert_eq!([of(0, 1, 5e6), of(0, 5, 5e6), of(3, 1, 5e6), of(3, 5, 5e6)], [1_035_000, 1_110_000, 450_000, 600_000].map(|v: i64| if v >= 1_000_000 { v / 10_000 * 10_000 } else { v }));
        assert_eq!(of(0, 5, 500_000.0), 485_000);
        for standing in 0..4 {
            for luck in [-1.0, 0.0, 1.0] {
                assert!(price(false, standing, 5, 3e6, 777_777.0, 0.0, luck).unwrap() <= 777_777);
                assert!(price(true, standing, 5, 3e6, 3.9e6, 0.0, luck).is_none_or(|v| v <= 3_900_000 && v >= 3_000_000));
            }
        }
        // one of the best does not go for less than his price
        assert_eq!(price(true, 0, 3, 2_000_000.0, 2_100_000.0, 0.0, 0.0), None);
        assert_eq!(price(true, 0, 1, 2_000_000.0, 2_200_000.0, 0.0, 0.0), Some(2_100_000));
        assert_eq!((price(false, 0, 3, 0.0, 0.0, 0.0, 0.0), price(false, 0, 1, 0.0, 10_000.0, 0.0, 0.0)), (None, Some(9_000)));
        // our board has the last word on how little
        assert_eq!([5e6, 2.2e6, 2.19e6].map(|ceiling| price(false, 3, 1, 4e6, ceiling, 2.2e6, 0.0)), [Some(2_200_000), Some(2_200_000), None]);
    }

    #[test]
    fn what_he_found_goes_to_the_save_and_back() {
        let found = Found { agent: "José Souza".into(), share: 10, fee: 100_000, standing: 2, star: true, own: true, need: 30, would: 12, poor: 3, barred: 1, low: 2, made: vec![(12, 4_500_000), (77, 3_000_000_000)], fallen: 1 };
        assert_eq!(Found::of(&Json::parse(&found.json().text()).unwrap()), found);
        assert_eq!(Found::of(&Json::Null), Found::default());
    }

    #[test]
    fn his_letter() {
        let mut found = Found { agent: "John Smith".into(), share: 10, need: 30, would: 12, poor: 3, made: vec![(1, 1)], ..Found::default() };
        let offers = [("Leeds".to_string(), "£4.5M".to_string())];
        let en = letter_text(Lang::En, "Le Tissier", &found, &offers, Some("12th March"));
        assert!(en.contains("30 clubs need a player like him, and he would go to 12.") && en.contains("   Leeds: £4.5M\n") && en.contains("3 clubs would buy but cannot pay the price or his wage.") && en.ends_with("by 12th March, 10% of the sale is the agent's."), "{en}");
        found = Found { agent: "John Smith".into(), need: 1, ..Found::default() };
        let pt = letter_text(Lang::Pt, "Le Tissier", &found, &[], None);
        assert!(pt.contains("1 clube precisa de um jogador assim, mas ele não aceitaria nenhum.") && pt.ends_with("Nenhum fez proposta."), "{pt}");
        found.own = true;
        assert!(letter_text(Lang::Pt, "Le Tissier", &found, &[], None).starts_with("O agente de Le Tissier, John Smith, procurou um clube para ele, titular no seu."));
    }

    #[test]
    fn six_agents() {
        assert!(STARS.iter().all(|s| (1..=5).contains(s)) && GRADES.windows(2).all(|w| w[0].0 < w[1].0 && w[0].1 < w[1].1 && w[0].2 < w[1].2 && w[0].3 <= w[1].3));
        assert!(GRADES.iter().all(|g| g.2 > g.1), "without a fee the share is more");
        assert_eq!(reach_of(1), 1000);
    }
}
