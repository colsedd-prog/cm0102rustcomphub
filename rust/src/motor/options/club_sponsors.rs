//! The sponsor of the club (option `club_sponsorship`, docs/OPTIONS.md): the manager's club gets four offers,
//! he takes one, and the company pays the whole contract at once, for one, three or five seasons. While a contract lasts no
//! other offer comes. The game's own small sponsorship of every month goes on as it was.
use super::opt_club::*;
use super::*;
use cm0102_central::json::{object, Json};
use cm0102_central::rounds::Day;

pub(crate) static OPTIONS: &[GameOption] = &[
    GameOption { key: "club_sponsorship", label: "Choose the sponsor", choices: OFF_ON },
    GameOption { key: "club_sponsorship_amount", label: "Sponsors pay %", choices: &["100", "25", "50", "75", "150", "200", "300", "400"] },
];

/// The contract the offers become, the club's deal in what the career keeps.
const DEALS: &str = "sponsors";
/// A season with less than this ahead does not count in a contract: the money of two contracts is never closer.
const SHORTEST_SEASON: i32 = 150;
/// The most one contract pays.
const MOST: i64 = 200_000_000;

/// The companies when the player has no `sponsors.txt`, none of them real.
const COMPANIES: [&str; 24] = [
    "Norvexa Telecom", "Tarvika Foods", "Belquist Bank", "Orlanto Airlines", "Kestrovar Motors", "Quilmara Beer", "Zandoria Energy", "Fenwold Insurance",
    "Halverton Steel", "Mirabelo Coffee", "Pravento Sports", "Luminard Electric", "Drovask Paints", "Cindervale Travel", "Ostrelle Cosmetics", "Ravendale Tyres",
    "Juntara Logistics", "Yelverna Dairy", "Grumont Cement", "Selvatto Pasta", "Ibexal Software", "Nordalen Shipping", "Vastigo Computers", "Ecolume Lamps",
];

/// What a company offers, or paid.
#[derive(Clone, Debug, PartialEq)]
struct Offer {
    company: String,
    seasons: i32,
    amount: i64,
}

/// What a club has: the offers its manager is to answer, or the contract in force.
#[derive(Clone, Debug, Default, PartialEq)]
struct Deal {
    offers: Vec<Offer>,
    signed: Option<Signed>,
}

#[derive(Clone, Debug, PartialEq)]
struct Signed {
    offer: Offer,
    on: Day,
    /// The first day without it.
    until: Day,
}

impl Offer {
    fn json(&self) -> Json {
        object([("company", self.company.as_str().into()), ("seasons", (self.seasons as i64).into()), ("amount", self.amount.into())])
    }

    fn read(v: &Json) -> Option<Offer> {
        Some(Offer { company: v.get("company").str()?.to_string(), seasons: v.get("seasons").int()? as i32, amount: v.get("amount").int()?.clamp(0, MOST) })
    }
}

impl Deal {
    fn json(&self) -> Json {
        let mut deal = object([]);
        if !self.offers.is_empty() {
            deal.set("offers", self.offers.iter().map(Offer::json).collect::<Vec<Json>>());
        }
        if let Some(s) = &self.signed {
            deal.set("signed", object([("offer", s.offer.json()), ("on", day_json(s.on)), ("until", day_json(s.until))]));
        }
        if deal.members().is_empty() { Json::Null } else { deal }
    }

    fn read(v: &Json) -> Deal {
        let s = v.get("signed");
        let signed = Offer::read(s.get("offer")).zip(json_day(s.get("on"))).zip(json_day(s.get("until")));
        Deal { offers: v.get("offers").arr().iter().filter_map(Offer::read).collect(), signed: signed.map(|((offer, on), until)| Signed { offer, on, until }) }
    }

    unsafe fn of(club: Club) -> Deal {
        Deal::read(&recall_of(DEALS, club))
    }

    unsafe fn keep(&self, club: Club) {
        keep_of(DEALS, club, self.json());
    }
}

/// The seasons and the money of the four offers, by the squad's wages of a week and the club's average crowd: twelve weeks of wages for a season;
/// what the crowd is worth for a season (107 pounds a head; the wages again without one); and the middle of the two for three seasons, × 2.1, and for five,
/// × 3: the longer the contract, the more at once and the less a season.
fn amounts(wages: i64, crowd: i64) -> [(i32, i64); 4] {
    let by_wages = wages * 12;
    let by_crowd = if crowd > 0 { (crowd * 500 * 400 + 931) / 1863 } else { by_wages };
    let middle = (by_wages + by_crowd) / 2;
    [(1, by_wages), (1, by_crowd), (3, middle * 21 / 10), (5, middle * 3)]
}

/// The first day without a contract signed today: the end of that many seasons of the club's country, whose season ends every year on that day (from 0)
/// of it.
fn ends(today: Day, season_end: i32, seasons: i32) -> Day {
    let in_year = |year: i32| Day::new(1, 1, year).plus(season_end);
    let first = (today.year()..).find(|&y| in_year(y) - today >= SHORTEST_SEASON).unwrap_or(today.year());
    in_year(first + seasons - 1)
}

/// The day of the year the season of the club's country ends.
unsafe fn season_end(club: Club) -> i32 {
    read_u16(key_row(exe::key_nation_index_of_club(club) as i32) + key_nation_record::SEASON_END_DAY) as i32
}

/// The companies there are: the player's (`sponsors.txt` next to the exe, one to a line), with the game's own after them when they are too few.
fn companies() -> Vec<String> {
    let file = std::env::current_exe().ok().and_then(|p| std::fs::read(p.with_file_name("sponsors.txt")).ok()).unwrap_or_default();
    let text = String::from_utf8(file).unwrap_or_else(|e| cm0102_central::database::text(e.as_bytes()));
    let mut all: Vec<String> = text.trim_start_matches('\u{feff}').lines().map(|l| l.trim().chars().take(24).collect::<String>()).filter(|l| !l.is_empty()).collect();
    if all.len() < 4 {
        all.extend(COMPANIES.map(str::to_string));
    }
    all
}

/// The turn of the day: a club of a human with no contract in force and no offer to answer gets four. With the option off no one waits for an answer: the
/// offers are gone, and a contract stays until its end.
pub(crate) unsafe fn day() {
    if !option_on!("club_sponsorship") {
        if let Some(deals) = recall(DEALS, without_offers) {
            keep(DEALS, deals);
        }
        return;
    }
    for (_, club) in human_clubs() {
        let deal = Deal::of(club);
        if deal.offers.is_empty() && deal.signed.is_none_or(|s| s.until <= today()) {
            offer(club);
        }
    }
}

/// The deals without the clubs that have offers to answer; `None` when no club has.
fn without_offers(deals: &Json) -> Option<Json> {
    let mut left = deals.clone();
    for (club, _) in deals.members().iter().filter(|(_, deal)| !deal.get("offers").is_null()) {
        left.remove(club);
    }
    (left.members().len() < deals.members().len()).then(|| if left.members().is_empty() { Json::Null } else { left })
}

/// Four companies come to the club.
unsafe fn offer(club: Club) {
    let mut stats = [0u8; squad_stats::SIZE as usize];
    club_screen_collect_squad_stats(club.addr(), 0, stats.as_mut_ptr() as u32);
    let wages = read_i32(stats.as_ptr() as u32 + squad_stats::WAGE_BILL_SQUAD) as i64;
    if wages <= 0 {
        return; // nobody to put the name on
    }
    let percent = options()[option_index("club_sponsorship_amount") as usize].choices[option_value!("club_sponsorship_amount") as u32 as usize].parse::<i64>().unwrap_or(100);
    let mut names = companies();
    let offers = amounts(wages, club.attendance() as i64).map(|(seasons, amount)| {
        let company = names.swap_remove((exe::utils_random(names.len() as i32) as u32 % (names.len() as u32)) as usize);
        Offer { company, seasons, amount: (amount * percent / 100).min(MOST) }
    });
    linha(&format!("club_sponsorship: club {} on {}: wages {} a week, crowd {}: {}", read_u32(club.addr()), today(), wages, club.attendance(),
        offers.iter().map(|o| format!("{} {} x {}", o.company, o.seasons, o.amount)).collect::<Vec<_>>().join(", ")));
    Deal { offers: offers.to_vec(), signed: None }.keep(club);
    post(&OFFERS, club, &[read_u32(club.addr()) as i32, 0]);
}

/// The contract with the company of an offer: its money is in the club's account at once. `by_the_board`: the manager was away.
unsafe fn sign(club: Club, manager: Staff, k: u32, by_the_board: bool) {
    let Some(offer) = Deal::of(club).offers.get(k as usize).cloned() else { return };
    let until = ends(today(), season_end(club), offer.seasons);
    let fin = Finance(exe::financetable_get_club_finance(read_usize(G_FINANCE_TABLE), club));
    add_to_i32(fin.addr() + finance::MONTH_SPONSORSHIP, offer.amount as i32);
    add_to_i32(fin.addr() + finance::SEASON_SPONSORSHIP, offer.amount as i32);
    add_to_balance(fin, offer.amount);
    let (d, m, y) = until.date();
    for item in inbox(manager, &OFFERS).into_iter().filter(|i| club_of(*i) == club && i.number(CHOSEN) == 0) {
        item.set_words(manager, COMPANY, &offer.company);
        for (at, value) in [(AMOUNT, offer.amount as i32), (SEASONS, offer.seasons), (UNTIL, d), (UNTIL + 1, m), (UNTIL + 2, y), (BY_BOARD, by_the_board as i32), (CHOSEN, k as i32 + 1)] {
            item.set(manager, at, value);
        }
    }
    linha(&format!("club_sponsorship: club {} on {}: {} for {} seasons, {} until {}{}", read_u32(club.addr()), today(), offer.company, offer.seasons, offer.amount, until, if by_the_board { ", by the board" } else { "" }));
    Deal { offers: Vec::new(), signed: Some(Signed { offer, on: today(), until }) }.keep(club);
}

// The news: the club, which offer was taken (0 none yet), and then the contract.
const CHOSEN: u32 = 1;
const BY_BOARD: u32 = 2;
const AMOUNT: u32 = 3;
const SEASONS: u32 = 4;
const UNTIL: u32 = 5;
const COMPANY: u32 = 8;

pub(crate) static OFFERS: News = News { kind: 1, said, button, by_itself };

unsafe fn club_of(item: Item) -> Club {
    club_at(item.number(0) as i32)
}

unsafe fn seasons(n: i32) -> String {
    format!("{} {}", n, if n == 1 { tr("season", "temporada") } else { tr("seasons", "temporadas") })
}

unsafe fn said(item: Item, body: bool) -> Said {
    let text = if item.number(CHOSEN) == 0 {
        if !body {
            tr("Sponsorship offers", "Propostas de patrocínio").to_string()
        } else {
            let offers: Vec<String> = Deal::of(club_of(item)).offers.iter().map(|o| format!("{}: {}, {}", o.company, seasons(o.seasons), money(o.amount, ROUNDED))).collect();
            if offers.is_empty() || !option_on!("club_sponsorship") {
                tr("The offers of sponsorship are no longer open.", "As propostas de patrocínio não estão mais abertas.").to_string() // the option was turned off
            } else {
                format!("{}\n\n{}", tr("Four companies want their name on the club's shirts. The one you choose pays the whole contract at once, and no other offer comes while it lasts.",
                    "Quatro empresas querem o nome delas na camisa do clube. A escolhida paga o contrato inteiro de uma vez, e não chega outra proposta enquanto ele durar."), offers.join("\n"))
            }
        }
    } else if !body {
        tr("New sponsorship contract", "Novo contrato de patrocínio").to_string()
    } else {
        let until = Day::new(item.number(UNTIL), item.number(UNTIL + 1), item.number(UNTIL + 2));
        let who = if item.number(BY_BOARD) != 0 {
            tr("With you away, the board signed with", "Na sua ausência, a diretoria fechou com")
        } else {
            tr("The club signed with", "O clube fechou com")
        };
        format!("{} {}.\n\n{}: {}\n{}: {}\n{}: {}\n\n{}", who, item.words(COMPANY), tr("Paid at once", "Pago de uma vez"), money(item.number(AMOUNT) as i64, ROUNDED),
            tr("Length", "Duração"), seasons(item.number(SEASONS)), tr("Until", "Até"), spelled(until), tr("The next offers come when it ends.", "As próximas propostas vêm quando ele acabar."))
    };
    Said { text, links: Vec::new() }
}

unsafe fn button(item: Item) -> Button {
    let open = option_on!("club_sponsorship") && item.number(CHOSEN) == 0 && !Deal::of(club_of(item)).offers.is_empty();
    if open { Button::Respond(respond) } else { Button::None }
}

unsafe extern "C" fn respond(manager: u32, _news: u32) {
    open_page(Staff(manager).club_job(), &PAGE);
}

/// The board takes the season that pays more.
unsafe fn by_itself(item: Item, manager: Staff) {
    let club = club_of(item);
    let offers = Deal::of(club).offers;
    let best = (0..offers.len()).filter(|k| offers[*k].seasons == 1).max_by_key(|k| (offers[*k].amount, core::cmp::Reverse(*k)));
    sign(club, manager, best.unwrap_or(0) as u32, true);
}

// The page: the offers, one of them marked and then confirmed; or the contract in force.
pub(crate) static PAGE: Page = Page { view: 0x20, name: ("Sponsorship", "Patrocínio"), on: |_| option_on!("club_sponsorship"), draw, answer };

const MARK_ONE: u16 = 0x600;
const CONFIRM: u16 = 0x601;

unsafe fn draw(club: Club, top: i32, bottom: i32) {
    let deal = Deal::of(club);
    let line = exe::font_get_height(3);
    let height = |lines: i32| lines * line + 0x10;
    if !deal.offers.is_empty() {
        let under = top + height(8);
        let table = Table::new(top, under, &[5, 3, 3, 3]);
        table.titles(&[tr("  Company", "  Empresa"), tr("Length", "Duração"), tr("Pays now", "À vista"), tr("Per season", "Por temporada")]);
        let marked = choice(0) - 1;
        for (k, o) in deal.offers.iter().enumerate() {
            let colour = if k as i32 == marked { G_GUI_COLOUR_YELLOW } else { G_GUI_COLOUR_PALE_GREY };
            for (column, text) in [format!("  {}", o.company), seasons(o.seasons), money(o.amount, ROUNDED), money(o.amount / o.seasons.max(1) as i64, ROUNDED)].iter().enumerate() {
                table.link(column as u32, (k + 2) as u32, column > 0, colour, text, MARK_ONE as u32, k as u32 + 1);
            }
        }
        if marked >= 0 {
            table.button(3, 7, tr("Confirm", "Confirmar"), CONFIRM as u32, 0);
        }
        note(under + 0xa, bottom, tr("Click a company to mark it, then Confirm. It pays the whole contract at once, and no other offer comes while the contract lasts. The longer it is, the more money now and the less a season.",
            "Clique numa empresa para marcá-la e depois em Confirmar. Ela paga o contrato inteiro de uma vez, e não chega outra proposta enquanto ele durar. Quanto mais longo, mais dinheiro agora e menos por temporada."));
        return;
    }
    let Some(s) = deal.signed else {
        return note(top, bottom, tr("The club has no sponsor. The offers come with the next day.", "O clube não tem patrocinador. As propostas chegam no próximo dia."));
    };
    let under = top + height(7);
    let table = Table::new(top, under, &[2, 3]);
    let rows = [(tr("  Sponsor", "  Patrocinador"), s.offer.company.clone()), (tr("  Length", "  Duração"), seasons(s.offer.seasons)), (tr("  Paid at once", "  Pago de uma vez"), money(s.offer.amount, WHOLE)),
        (tr("  Signed on", "  Assinado em"), spelled(s.on)), (tr("  Until", "  Até"), spelled(s.until))];
    for (k, (name, value)) in rows.iter().enumerate() {
        table.text(0, (k + 1) as u32, false, G_GUI_COLOUR_PALE_GREY, name);
        table.text(1, (k + 1) as u32, false, G_GUI_COLOUR_YELLOW, value);
    }
    note(under + 0xa, bottom, tr("The next offers come when this contract ends.", "As próximas propostas vêm quando este contrato acabar."));
}

unsafe fn answer(club: Club, id: u16, value: u32) -> Option<i32> {
    match id {
        MARK_ONE => choose(0, value as i32),
        CONFIRM if choice(0) > 0 => {
            sign(club, club.manager(), choice(0) as u32 - 1, false);
            no_choices();
        }
        _ => return None,
    }
    Some(-11)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_companies_offer() {
        assert_eq!(amounts(100_000, 30_000), [(1, 1_200_000), (1, 3_220_612), (3, 4_641_642), (5, 6_630_918)]);
        // no crowd known: the wages alone
        assert_eq!(amounts(100_000, 0), [(1, 1_200_000), (1, 1_200_000), (3, 2_520_000), (5, 3_600_000)]);
        // a season of a longer contract always pays less
        for (wages, crowd) in [(1, 1), (5_000, 900), (2_000_000, 80_000)] {
            let a = amounts(wages, crowd);
            let middle = (a[0].1 + a[1].1) / 2;
            assert!(a[2].1 / 3 <= middle && a[3].1 / 5 <= a[2].1 / 3, "{:?}", a);
        }
    }

    #[test]
    fn a_contract_ends_with_the_season() {
        let end = Day::new(1, 7, 2001) - Day::new(1, 1, 2001); // the seasons of Europe
        let of = |d, m, y, n| ends(Day::new(d, m, y), end, n).date();
        assert_eq!((of(3, 7, 2001, 1), of(3, 7, 2001, 2), of(3, 7, 2001, 5)), ((1, 7, 2002), (1, 7, 2003), (1, 7, 2006)));
        assert_eq!(of(3, 7, 2001, 3), (30, 6, 2004), "the game's day has the same number in a leap year");
        assert_eq!(of(5, 1, 2002, 1), (1, 7, 2002), "half a season is a season");
        assert_eq!(of(20, 5, 2002, 1), (1, 7, 2003), "its last weeks are not");
        // a country of the calendar year
        assert_eq!(ends(Day::new(10, 1, 2002), 0, 1).date(), (1, 1, 2003));
    }

    #[test]
    fn a_deal_comes_back_from_the_save() {
        let offers: Vec<Offer> = [("Um", 1, 5), ("Dois", 3, 200_000_000)].map(|(c, seasons, amount)| Offer { company: c.to_string(), seasons, amount }).to_vec();
        let open = Deal { offers: offers.clone(), signed: None };
        let closed = Deal { offers: Vec::new(), signed: Some(Signed { offer: offers[1].clone(), on: Day::new(3, 7, 2001), until: Day::new(1, 7, 2004) }) };
        for deal in [open, closed, Deal::default()] {
            assert_eq!(Deal::read(&deal.json()), deal);
        }
        assert!(Deal::default().json().is_null());
        // what does not read is nothing
        assert_eq!(Deal::read(&Json::parse(r#"{"offers": [{"company": 3}], "signed": {"offer": {}}}"#).unwrap()), Deal::default());
    }

    #[test]
    fn with_the_option_off_no_offer_waits() {
        let (open, signed) = (r#"{"offers": [{"company": "Um", "seasons": 1, "amount": 5}]}"#, r#"{"signed": {"offer": {"company": "Um", "seasons": 3, "amount": 5}, "on": [3, 7, 2001], "until": [1, 7, 2004]}}"#);
        let left = |deals: &str| without_offers(&Json::parse(deals).unwrap()).map(|d| d.members().iter().map(|m| m.0.clone()).collect::<Vec<_>>());
        assert_eq!(left(&format!(r#"{{"7": {}, "8": {}}}"#, open, signed)), Some(vec!["8".to_string()]), "a contract stays");
        assert_eq!(left(&format!(r#"{{"7": {}}}"#, open)), Some(vec![]));
        assert_eq!((left(&format!(r#"{{"8": {}}}"#, signed)), without_offers(&Json::Null)), (None, None));
    }

    #[test]
    fn there_are_always_four_companies() {
        let mut names = COMPANIES.to_vec();
        names.sort_unstable();
        names.dedup();
        assert!(names.len() == 24 && names.iter().all(|n| n.chars().count() <= 24) && companies().len() >= 4);
    }
}
