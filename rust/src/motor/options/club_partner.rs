//! A smaller club of the country as the partner of a bigger one (option `partner_club`, docs/OPTIONS.md): for some
//! years the club pays its wages, lends it players without asking, and buys from it at a set price. The bigger clubs of the computer
//! may have one too (option `partner_ai`). A partnership is the club's, whoever manages it.
use super::central_gate::language;
use super::opt_club::*;
use super::opt_club_agents::make_offer;
use super::opt_club_scouts::{club_name, name, owner};
use super::opt_club_tasks::{number, write, Link};
use super::*;
use cm0102_central::database::bytes;
use cm0102_central::json::{object, Json};
use cm0102_central::lang::Lang;
use cm0102_central::rounds::Day;

pub(crate) static OPTIONS: &[GameOption] = &[
    GameOption { key: "partner_club", label: "Partner club", choices: OFF_ON },
    GameOption { key: "partner_reputation", label: "Partner: at most, % of yours", choices: &["60", "40", "50", "70", "80"] },
    GameOption { key: "partner_low_form", label: "Partner: only in low form", choices: &["On", "Off"] },
    GameOption { key: "partner_years", label: "Partner: years", choices: &["3", "1", "2", "5"] },
    GameOption { key: "partner_wages", label: "Partner: wages paid %", choices: &["100", "0", "25", "50", "75"] },
    GameOption { key: "partner_wages_cap", label: "Partner: wages, % of yours", choices: &["None", "10", "25", "50"] },
    GameOption { key: "partner_loans", label: "Partner: loans at once", choices: &["5", "2", "3", "8", "10"] },
    GameOption { key: "partner_loan_months", label: "Partner: months of a loan", choices: &["12", "6", "9"] },
    GameOption { key: "partner_sale_price", label: "Partner: sells at %", choices: &["150", "100", "125", "200", "Off"] },
    GameOption { key: "partner_ai", label: "Partners of computer's clubs", choices: &["Off", "1", "2", "3", "5"] },
    GameOption { key: "partner_ai_age", label: "Partners: oldest they lend", choices: &["21", "19", "20", "23"] },
    GameOption { key: "partner_ai_protected", label: "Partners: best they keep", choices: &["18", "16", "20", "25"] },
    GameOption { key: "partner_ai_month", label: "Partners: loans a month", choices: &["2", "1", "3"] },
];

/// What the career keeps: every partnership there is.
const PARTNERS: &str = "partners";

#[derive(Clone, Copy, Debug, PartialEq)]
struct Pact {
    club: i32,
    partner: i32,
    since: Day,
    until: Day,
    /// The wages paid so far, in pounds.
    paid: i64,
    /// Of a club of the computer's, by the option of theirs.
    computer: bool,
}

impl Pact {
    fn json(&self) -> Json {
        object([("club", (self.club as i64).into()), ("partner", (self.partner as i64).into()), ("since", day_json(self.since)), ("until", day_json(self.until)), ("paid", self.paid.into()), ("computer", self.computer.into())])
    }

    fn read(v: &Json) -> Option<Pact> {
        let n = |k: &str| v.get(k).int();
        Some(Pact { club: n("club")? as i32, partner: n("partner")? as i32, since: json_day(v.get("since"))?, until: json_day(v.get("until"))?, paid: n("paid")?, computer: v.get("computer").bool() == Some(true) })
    }

    unsafe fn clubs(&self) -> (Club, Club) {
        (club_at(self.club as i32), club_at(self.partner as i32))
    }
}

fn pacts() -> Vec<Pact> {
    recall(PARTNERS, |all| all.arr().iter().filter_map(Pact::read).collect())
}

fn keep_pacts(all: &[Pact]) {
    keep(PARTNERS, if all.is_empty() { Json::Null } else { all.iter().map(Pact::json).collect::<Vec<_>>().into() });
}

unsafe fn pact_of(club: Club) -> Option<Pact> {
    let id = read_i32(club.addr());
    thread_local!(static CLUBS: core::cell::RefCell<Listed> = const { core::cell::RefCell::new(Listed::new()) });
    if !CLUBS.with_borrow_mut(|of| of.has(PARTNERS, "club", id)) {
        return None;
    }
    recall(PARTNERS, |all| all.arr().iter().filter(|v| v.get("club").int() == Some(id as i64)).filter_map(Pact::read).find(Pact::on))
}

impl Pact {
    /// Whether the option it is by is on.
    fn on(&self) -> bool {
        if self.computer { option_on!("partner_ai") || option_on!("partner_club") } else { option_on!("partner_club") }
    }
}

// The rules.

/// The same day so many years later, 28 February for the 29th in a year without it.
fn years_later(day: Day, years: i32) -> Day {
    let (d, m, y) = day.date();
    let then = Day::new(d, m, y + years);
    if then.date().0 == d { then } else { then.plus(-1) }
}

/// Whether a club of so much reputation, in so good a division and at such a place of it, may be the partner of a bigger one. `form`: its
/// place and how many go up from there, when only a club in low form will do (a place 0: nothing played yet).
fn fits(own: (i32, i32), its: (i32, i32), most: i64, form: Option<(i32, i32)>) -> bool {
    let (reputation, division) = its;
    (reputation as i64) * 100 < own.0 as i64 * most && division < own.1 && form.is_none_or(|(place, up)| place == 0 || place > up.max(4))
}

/// The wages of a month the club pays for its partner: a part of them, and no more than a part of its own (0: no limit).
fn wages(its: i64, own: i64, part: i64, cap: i64) -> i64 {
    let due = its.max(0) * part / 100;
    if cap > 0 { due.min(own.max(0) * cap / 100) } else { due }
}

/// The days of a loan of so many months.
fn loan_days(months: i64) -> i32 {
    (months * 365 / 12) as i32
}

/// The league a club plays in, when this career has it.
unsafe fn league_of(club: Club) -> Option<League> {
    let division = club.division();
    let league = if division.is_null() { 0 } else { central_stages::comp_object(read_u32(division.addr())) };
    (league != 0 && exe::comp_util_is_league_division(read_i32(division.addr())) != 0).then_some(League(league))
}

/// Of a club: its reputation and its division's.
unsafe fn size(club: Club) -> (i32, i32) {
    (club.reputation() as i32, club.division().reputation() as i32)
}

/// Whether a club may be the partner of another one today.
unsafe fn may_be(club: Club, other: Club, taken: &[Pact]) -> bool {
    if other == club || other.nation().is_null() || other.nation() != club.nation() || other.division().is_null() || other.division() == club.division() {
        return false;
    }
    let id = read_i32(other.addr());
    let mut is_first = 0u32;
    let second = exe::club_get_linked_b_team(other, &mut is_first, 1) != 0 && is_first == 0;
    if second || taken.iter().any(|p| p.club == id || p.partner == id) || exe::human_manager_is_human_club(other, 1, 1, 0, 0) != 0 {
        return false;
    }
    let Some(league) = league_of(other) else { return false };
    let form = || {
        let entry = exe::comp_stats_find_club_entry(league.comp_stats(), other);
        let place = if entry == 0 { 0 } else { CompStatsClub(entry).current_position() as i32 };
        (place, (league.promoted_count() + league.promotion_playoff_count()) as i32)
    };
    fits(size(club), size(other), number("partner_reputation"), (option_value!("partner_low_form") == 0).then(form))
}

/// The clubs that may be the partner of one, the best known first.
unsafe fn candidates(club: Club) -> Vec<Club> {
    let taken = pacts();
    if league_of(club).is_none() || taken.iter().any(|p| p.partner == read_i32(club.addr())) {
        return Vec::new();
    }
    let mut all: Vec<Club> = (0..read_i32(G_CLUB_COUNT) - 2 * read_i32(G_NATION_COUNT)).map(|k| club_at(k as i32)).filter(|c| may_be(club, *c, &taken)).collect();
    all.sort_by_key(|c| (core::cmp::Reverse(c.reputation()), read_i32(c.addr())));
    all
}

unsafe fn begin(club: Club, partner: Club, computer: bool) {
    let mut all = pacts();
    let pact = Pact { club: read_i32(club.addr()), partner: read_i32(partner.addr()), since: today(), until: years_later(today(), number("partner_years") as i32), paid: 0, computer };
    all.push(pact);
    keep_pacts(&all);
    linha(&format!("club: {} is the partner of {} until {}", club_name(partner), club_name(club), pact.until));
}

unsafe fn finances(club: Club) -> Finance {
    Finance(exe::financetable_get_club_finance(read_usize(G_FINANCE_TABLE), club))
}

/// The wages a club paid last month.
unsafe fn wages_of(club: Club) -> i64 {
    read_i32(finances(club).addr() + finance::LAST_MONTH_TOTALS + (finance::MONTH_WAGES - finance::MONTH_PLAYERS_BOUGHT)) as i64
}

/// The turn of the day: the partnerships that are over; on the 2nd the wages of the month that ended; on the 3rd the clubs of the
/// computer's.
pub(crate) unsafe fn day() {
    let mut all = pacts();
    let computers = option_on!("partner_ai");
    if all.is_empty() && !computers {
        return;
    }
    let (today, before) = (today(), all.clone());
    all.retain(|p| {
        let (club, partner) = p.clubs();
        let together = !club.division().is_null() && club.division() == partner.division();
        let over = today >= p.until || together;
        if over && p.on() {
            tell_over(club, partner, together);
        }
        !over && p.on()
    });
    if today.date().0 == 2 && !all.is_empty() {
        for p in all.iter_mut().filter(|p| p.since < today.plus(-1)) {
            let (club, partner) = p.clubs();
            let sum = wages(wages_of(partner), wages_of(club), number("partner_wages"), number("partner_wages_cap"));
            exe::finance_pay_wages(finances(club), sum as i32);
            credit_income(finances(partner), sum as i32);
            p.paid += sum;
        }
        linha(&format!("club: {} partners, {} pounds of their wages paid so far", all.len(), all.iter().map(|p| p.paid).sum::<i64>()));
    }
    if all != before {
        keep_pacts(&all);
    }
    if computers && today.date().0 == 3 {
        of_the_computer();
    }
}

unsafe fn tell_over(club: Club, partner: Club, together: bool) {
    linha(&format!("club: {} is no longer the partner of {}", club_name(partner), club_name(club)));
    let its = club_name(partner);
    let (title, text) = match language() {
        Lang::Pt => (format!("Fim da parceria com {its}"), format!("A parceria com {its} terminou{}.\n\nO clube não paga mais os salários de lá. Os jogadores emprestados ficam até o fim de cada empréstimo.", if together { ": os dois clubes estão na mesma divisão" } else { " no prazo" })),
        Lang::En => (format!("The partnership with {its} is over"), format!("The partnership with {its} is over{}.\n\nThe club no longer pays the wages there. The players on loan stay until the end of each loan.", if together { ": the two clubs are in the same division" } else { ", on its day" })),
    };
    write(club, &title, &text, &[(its, Link::Club(read_i32(partner.addr())))]);
}

/// The biggest clubs of the computer's in the first division of each country: the ones without a partner look for one, and all of them
/// lend theirs some of the young who are not among their best.
unsafe fn of_the_computer() {
    let how_many = number("partner_ai") as u32;
    for nation in (0..read_i32(G_NATION_COUNT) as u32).map(|k| Nation(read_usize(G_NATION_TABLE) + k * nation::SIZE)) {
        if nation.league_selected() == 0 {
            continue;
        }
        let clubs: Vec<Club> = (0..read_i32(G_CLUB_COUNT) - 2 * read_i32(G_NATION_COUNT)).map(|k| club_at(k as i32)).filter(|c| c.nation() == nation && league_of(*c).is_some()).collect();
        let Some(best) = clubs.iter().map(|c| c.division().reputation()).max() else { continue };
        let mut top: Vec<Club> = clubs.into_iter().filter(|c| c.division().reputation() == best && !c.manager().is_null() && exe::human_manager_is_human_club(*c, 1, 1, 0, 0) == 0).collect();
        top.sort_by_key(|c| (core::cmp::Reverse(c.reputation()), read_i32(c.addr())));
        let mut places = how_many.saturating_sub(pacts().iter().filter(|p| p.computer && p.clubs().0.nation() == nation).count() as u32);
        for club in top.into_iter().take(how_many as usize) {
            if places > 0 && !pacts().iter().any(|p| p.club == read_i32(club.addr())) {
                if let Some(partner) = candidates(club).first() {
                    begin(club, *partner, true);
                    places -= 1;
                }
            }
        }
    }
    for pact in pacts().into_iter().filter(|p| p.computer) {
        let (club, partner) = pact.clubs();
        if [club, partner].iter().any(|c| exe::human_manager_is_human_club(*c, 1, 1, 0, 0) != 0) {
            continue; // (a human came to one of the two: the loans are his, and nobody is sent to him)
        }
        let squad = |p: &Staff| p.job_for_club() == 11 && !p.player().is_null() && owner(*p) == club && !on_loan(*p);
        let teams = core::iter::once(club).chain(opt_club_youth::youth_of(club)); // (its young may be in its youth team)
        let own: Vec<Staff> = teams.flat_map(|c| (0..50).map(move |k| Staff(c.squad(k)))).filter(|p| !p.is_null() && squad(p)).collect();
        let ability = |p: &Staff| p.player().current_ability() as i32;
        let spare = own.iter().filter(|p| (p.age() as i8 as i64) <= number("partner_ai_age") && own.iter().filter(|o| ability(o) > ability(p)).count() as i64 >= number("partner_ai_protected"));
        let mut lent = 0;
        for p in spare {
            if lent < number("partner_ai_month") && squad_of(partner) < 49 && lend(club, partner, *p, 0) {
                lent += 1;
            }
        }
    }
}

// The loans.

unsafe fn on_loan(p: Staff) -> bool {
    exe::contract_manager_get_loan_contract(read_usize(G_CONTRACT_MANAGER), p) != 0
}

unsafe fn squad_of(club: Club) -> u32 {
    (0..50).filter(|k| club.squad(*k) != 0).count() as u32
}

/// The club's players on loan at its partner, by the partnership or not.
unsafe fn lent_to(club: Club, partner: Club) -> Vec<Staff> {
    (0..50).map(|k| Staff(partner.squad(k))).filter(|p| !p.is_null() && read_i32(p.addr()) < read_i32(G_STAFF_COUNT) && owner(*p) == club && on_loan(*p)).collect()
}

/// The day the contract of a player with his club ends.
unsafe fn contract_end(p: Staff) -> Option<Day> {
    let c = Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), p));
    (!c.is_null()).then(|| Day::new(1, 1, c.contract_expires_year() as i32).plus(c.contract_expires() as i32))
}

/// Lends a player to the partner from today, by the rules of the country for loans and never past his contract; false when it cannot be,
/// with the reason in the game's words at `why` (0: nobody reads it).
unsafe fn lend(club: Club, partner: Club, p: Staff, why: u32) -> bool {
    (lent_to(club, partner).len() as i64) < number("partner_loans") && loan_now(club, partner, p, number("partner_loan_months"), why)
}

/// The same for any club that takes one, for so many months.
pub(super) unsafe fn loan_now(club: Club, partner: Club, p: Staff, months: i64, why: u32) -> bool {
    let transfers = read_usize(G_TRANSFER_MANAGER);
    let until = contract_end(p).unwrap_or(today()).min(today().plus(loan_days(months)));
    let refused = if exe::human_manager_is_human_club(partner, 1, 1, 0, 0) != 0 {
        Some(tr("Another manager runs that club now.", "Esse clube agora é de outro técnico."))
    } else if until - today() < 30 {
        Some(tr("His contract with the club ends too soon.", "O contrato dele com o clube acaba logo."))
    } else {
        None
    };
    if let Some(reason) = refused {
        if why != 0 {
            let said = bytes(reason);
            core::ptr::copy_nonoverlapping(said.as_ptr(), why as *mut u8, said.len());
        }
        return false;
    }
    if exe::transfer_manager_can_loan_player(transfers, partner, p, why) == 0 {
        return false;
    }
    let date = |day: Day| {
        let mut date = [0u32; 2];
        exe::new_date(date.as_mut_ptr() as u32, (day - Day::new(1, 1, day.year())) as u32, day.year() as u32);
        date
    };
    let (mut from, mut to) = (date(today()), date(until));
    add_config_loan(transfers, p.addr(), partner.addr(), from.as_mut_ptr() as u32, to.as_mut_ptr() as u32);
    let done = on_loan(p) && p.club_job() == partner;
    linha(&format!("club: {} lends {} to {} until {}: {}", club_name(club), name(p), club_name(partner), until, if done { "done" } else { "it could not be" }));
    done
}

/// The item of the Action menu of a profile.
pub(crate) const LEND: u32 = 0x7a38;

/// Its words, for a player of the manager's club who may go to the partner. (Another manager who took the partner is asked by an offer.)
pub(crate) unsafe fn lend_item(manager: Staff, p: Staff) -> Option<String> {
    let club = manager.club_job();
    let pact = (!club.is_null()).then(|| pact_of(club)).flatten()?;
    let partner = pact.clubs().1;
    let may = p.job_for_club() == 11 && !p.player().is_null() && owner(p) == club && (p.club_job() == club || opt_club_youth::youth_of(club) == Some(p.club_job())) && !on_loan(p);
    (may && exe::human_manager_is_human_club(partner, 1, 1, 0, 0) == 0 && squad_of(partner) < 50 && (lent_to(club, partner).len() as i64) < number("partner_loans")).then(|| format!("{} {}", tr("Loan To", "Emprestar para o"), club_name(partner)))
}

/// The answer to it: false when he cannot go, with the reason in the text at `why`.
pub(crate) unsafe fn lend_him(manager: Staff, p: Staff, why: u32) -> bool {
    let club = manager.club_job();
    lend_item(manager, p).is_none() || pact_of(club).is_some_and(|pact| lend(club, pact.clubs().1, p, why))
}

/// The heading over the reason.
pub(crate) unsafe fn refused() -> &'static str {
    tr("The loan cannot be made", "O empréstimo não pode ser feito")
}

/// The answer of a partner to an offer of its club for one of its players (0 takes it): it sells for the price they set.
pub(crate) unsafe fn sells(seller: Club, p: Staff, offer: i64, buyer: Club, loan: u32, by_the_game: u8) -> u8 {
    if by_the_game == 0 || loan as u8 != 0 || seller.is_null() || buyer.is_null() || p.is_null() || !(option_on!("partner_club") || option_on!("partner_ai")) {
        return by_the_game;
    }
    let theirs = pact_of(buyer).is_some_and(|pact| pact.partner == read_i32(seller.addr())) && {
        let price = number("partner_sale_price");
        price > 0 && offer * 100 >= (p.value() as i32 as i64) * price
    };
    if !theirs {
        return by_the_game;
    }
    linha(&format!("club: {} takes the {} of {} for {}, by their partnership", club_name(seller), offer, club_name(buyer), name(p)));
    0
}

// The page.

pub(crate) static PAGE: Page = Page { view: 0x100, name: ("Partner Club", "Clube Parceiro"), on: |_| option_on!("partner_club"), draw, answer };

const CHOOSE: u16 = 0x630;
const CONFIRM: u16 = 0x631;
const VISIT: u16 = 0x632;
const PLAYER: u16 = 0x633;
const END: u16 = 0x634;
const MORE: u16 = 0x635;

/// The division a club goes by; a partner may drop out of them all while the partnership goes on.
unsafe fn division_name(club: Club) -> String {
    let division = central_clubs::division_shown(club);
    if division.is_null() { "-".to_string() } else { central_names::text(division.addr() + competition::SHORT_NAME) }
}

unsafe fn draw(club: Club, top: i32, bottom: i32) {
    let height = |lines: i32| lines * exe::font_get_height(3) + 0x10;
    let part = number("partner_wages");
    let sale = |words: &str| if number("partner_sale_price") > 0 { words.replace('#', &number("partner_sale_price").to_string()) } else { String::new() };
    if let Some(pact) = pact_of(club) {
        let partner = pact.clubs().1;
        let lent = lent_to(club, partner);
        let middle = top + height(6);
        let table = Table::new(top, middle, &[3, 4]);
        table.text(0, 0, false, G_GUI_COLOUR_PALE_GREY, tr("  Partner", "  Parceiro"));
        table.link(1, 0, false, G_GUI_COLOUR_YELLOW, &format!("{} ({})", club_name(partner), division_name(partner)), VISIT as u32, 0);
        let rows = [(tr("  Until", "  Até"), spelled(pact.until)), (tr("  Wages paid so far", "  Salários pagos até hoje"), money(pact.paid, WHOLE)),
            (tr("  Their wages in a month", "  Salários deles por mês"), money(wages_of(partner), WHOLE)), (tr("  Our players there", "  Jogadores nossos lá"), format!("{} / {}", lent.len(), number("partner_loans")))];
        for (k, (name, value)) in rows.iter().enumerate() {
            table.text(0, (k + 1) as u32, false, G_GUI_COLOUR_PALE_GREY, name);
            table.text(1, (k + 1) as u32, false, G_GUI_COLOUR_YELLOW, value);
        }
        table.button(1, 5, if choice(1) == 0 { tr("End the partnership", "Encerrar a parceria") } else { tr("Click again to end it", "Clique de novo para encerrar") }, END as u32, 0);
        let help = lent.len() < 2; // there is no room for it under more
        let under = if help { middle + 0xa + height(2 + lent.len() as i32) } else { bottom };
        if !lent.is_empty() {
            let table = Table::new(middle + 0xa, under, &[5, 4]);
            table.titles(&[tr("  On loan there", "  Emprestados"), tr("Until", "Até")]);
            let rows = (table.lines - 1 - (lent.len() >= (table.lines as usize)) as u32).max(1);
            let first = turned(&table, lent.len() as u32, rows, tr("More players", "Mais jogadores"));
            for (k, p) in lent.iter().skip(first as usize).enumerate().take(rows as usize) {
                let loan = Contract(exe::contract_manager_get_loan_contract(read_usize(G_CONTRACT_MANAGER), *p));
                table.link(0, (k + 1) as u32, false, G_GUI_COLOUR_PALE_GREY, &format!("  {}", name(*p)), PLAYER as u32, read_u32(p.addr()));
                table.text(1, (k + 1) as u32, true, G_GUI_COLOUR_YELLOW, &spelled(Day::new(1, 1, loan.contract_expires_year() as i32).plus(loan.contract_expires() as i32)));
            }
        }
        if help {
            let to_buy = sale(tr(" To buy: an offer, which they take from #% of the value on.", " Para comprar: uma proposta, que eles aceitam a partir de #% do valor."));
            note(if lent.is_empty() { middle + 0xa } else { under + 0xa }, bottom, &format!("{}{}", tr("To lend: the Action menu of the player.", "Para emprestar: o menu Ação do jogador."), to_buy));
        }
        return;
    }
    let all = candidates(club);
    let deal = match language() {
        Lang::Pt => format!("Por {} ano(s): paga {}% dos salários dele, empresta até {} jogadores na hora{}.", number("partner_years"), part, number("partner_loans"), sale(" e compra os de lá por #% do valor")),
        Lang::En => format!("For {} year(s): it pays {}% of its wages, lends it up to {} players at once{}.", number("partner_years"), part, number("partner_loans"), sale(" and buys theirs at #% of the value")),
    };
    if all.is_empty() {
        return note(top, bottom, &format!("{}\n\n{}", tr("No club of the country may be the partner of yours now.", "Nenhum clube do país pode ser parceiro do seu agora."), rules()));
    }
    let under = bottom - height(4) - 0xa;
    let table = Table::new(top, under, &[6, 5, 3, 4]);
    table.titles(&[tr("  Club", "  Clube"), tr("Division", "Divisão"), tr("Place", "Posição"), tr("Wages/month", "Salários/mês")]);
    let rows = (table.lines - 2).max(1);
    let first = turned(&table, all.len() as u32, rows, tr("Other clubs", "Outros clubes"));
    for (k, c) in all.iter().skip(first as usize).enumerate().take(rows as usize) {
        let (id, entry) = (read_u32(c.addr()), league_of(*c).map_or(0, |l| exe::comp_stats_find_club_entry(l.comp_stats(), *c)));
        let place = if entry == 0 { 0 } else { CompStatsClub(entry).current_position() };
        let colour = if choice(0) == id as i32 + 1 { G_GUI_COLOUR_YELLOW } else { G_GUI_COLOUR_PALE_GREY };
        for (column, text) in [format!("  {}", club_name(*c)), division_name(*c), if place == 0 { "-".to_string() } else { place.to_string() }, money(wages_of(*c), WHOLE)].iter().enumerate() {
            table.link(column as u32, (k + 1) as u32, column > 0, colour, text, CHOOSE as u32, id);
        }
    }
    if choice(0) > 0 {
        table.button(3, table.lines - 1, tr("Sign", "Firmar parceria"), CONFIRM as u32, 0);
    }
    note(under + 0xa, bottom, &format!("{}\n{}", deal, rules()));
}

/// The first of a list on the page shown, `rows` of them in each, and the button that turns it, on the last line.
unsafe fn turned(table: &Table, all: u32, rows: u32, words: &str) -> u32 {
    let pages = all.div_ceil(rows).max(1);
    let page = choice(2).max(0) as u32 % pages;
    if pages > 1 {
        table.button(0, table.lines - 1, &format!("{} ({}/{})", words, page + 1, pages), MORE as u32, 0);
    }
    page * rows
}

/// Who may be a partner, in words.
unsafe fn rules() -> String {
    let form = option_value!("partner_low_form") == 0;
    match language() {
        Lang::Pt => format!("Só um clube do país, de divisão abaixo da sua e menos de {}% da sua reputação{}.", number("partner_reputation"), if form { ", fora dos primeiros da tabela" } else { "" }),
        Lang::En => format!("Only a club of the country, in a division below yours, of less than {}% of your reputation{}.", number("partner_reputation"), if form { ", not among the first of its table" } else { "" }),
    }
}

unsafe fn answer(club: Club, id: u16, value: u32) -> Option<i32> {
    match (id, pact_of(club)) {
        (CHOOSE, None) => choose(0, value as i32 + 1),
        (MORE, _) => {
            choose(0, 0);
            choose(2, choice(2) + 1)
        }
        (CONFIRM, None) => {
            let partner = club_at((choice(0) - 1) as i32);
            if choice(0) > 0 && candidates(club).contains(&partner) {
                begin(club, partner, false);
            }
            no_choices();
        }
        (VISIT, Some(pact)) => {
            exe::open_club_squad_screen(pact.clubs().1, 0u32, 0, 1, 0);
            return Some(-4);
        }
        (PLAYER, Some(_)) => {
            exe::staff_screens_open_staff_profile(staff_at(value as i32).addr() as u32, 1, 1, 0, 0);
            return Some(-4);
        }
        (END, Some(_)) if choice(1) == 0 => choose(1, 1),
        (END, Some(pact)) => {
            keep_pacts(&pacts().into_iter().filter(|p| p.club != pact.club).collect::<Vec<_>>());
            linha(&format!("club: {} ends its partnership", club_name(club)));
            no_choices();
        }
        _ => return None,
    }
    Some(-11)
}

/// For the tests (`CM_CLUB_TEST`), on the first of a month: the best known club there is as the partner, a player for it, and an offer for its
/// most valued one at the price of the deal.
pub(crate) unsafe fn by_itself(manager: Staff, club: Club) {
    if !option_on!("partner_club") {
        return;
    }
    if pact_of(club).is_none() {
        if let Some(partner) = candidates(club).first() {
            begin(club, *partner, false);
        }
    }
    let spare = (0..50).rev().map(|k| Staff(club.squad(k))).find(|p| !p.is_null() && lend_item(manager, *p).is_some());
    if let Some(p) = spare {
        lend_him(manager, p, 0);
    }
    let Some(partner) = pact_of(club).map(|pact| pact.clubs().1) else { return };
    let theirs = (0..50).map(|k| Staff(partner.squad(k))).filter(|p| !p.is_null() && !p.player().is_null() && owner(*p) == partner && p.value() as i32 > 0);
    if let Some(p) = theirs.max_by_key(|p| p.value() as i32) {
        make_offer(club, p, p.value() as i32 as i64 * number("partner_sale_price") / 100);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_may_be_a_partner() {
        let of = |its, form| fits((7000, 15), its, 60, form);
        assert_eq!([of((4199, 12), None), of((4200, 12), None), of((3000, 15), None), of((3000, 16), None)], [true, false, false, false]);
        assert_eq!([of((3000, 12), Some((0, 4))), of((3000, 12), Some((4, 2))), of((3000, 12), Some((5, 2))), of((3000, 12), Some((6, 6))), of((3000, 12), Some((7, 6)))], [true, false, true, false, true]);
    }

    #[test]
    fn the_wages_and_the_days() {
        assert_eq!([wages(100_001, 900_000, 100, 0), wages(100_001, 900_000, 25, 0), wages(100_001, 900_000, 100, 10), wages(-5, 10, 100, 10)], [100_001, 25_000, 90_000, 0]);
        assert_eq!([12, 6, 9].map(loan_days), [365, 182, 273]);
        assert_eq!([years_later(Day::new(29, 2, 2028), 3), years_later(Day::new(29, 2, 2028), 4), years_later(Day::new(31, 12, 2026), 1)].map(|d| d.date()), [(28, 2, 2031), (29, 2, 2032), (31, 12, 2027)]);
    }

    #[test]
    fn a_partnership_goes_to_the_save_and_back() {
        let pact = Pact { club: 12, partner: 700, since: Day::new(3, 7, 2026), until: Day::new(3, 7, 2029), paid: 3_000_000_000, computer: true };
        assert_eq!(Pact::read(&Json::parse(&pact.json().text()).unwrap()), Some(pact));
        assert_eq!(Pact::read(&Json::Null), None);
    }
}
