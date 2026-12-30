//! The bank (option `bank_loan`, docs/OPTIONS.md): the manager borrows for his club, over one to ten years, and the
//! club pays the same every year on the day it was signed, with interest on what it still owes. It may pay a part before its day. The club
//! owes it, not the manager: it goes on paying whoever runs it, and with the option off.
use super::opt_club::*;
use super::*;
use cm0102_central::json::{object, Json};
use cm0102_central::rounds::Day;

pub(crate) static OPTIONS: &[GameOption] = &[
    GameOption { key: "bank_loan", label: "Loans from the bank", choices: OFF_ON },
    GameOption { key: "bank_loan_rate", label: "Interest a year %", choices: &["13.4", "5", "7.5", "10", "15", "20", "25", "30"] },
    GameOption { key: "bank_loan_limit", label: "The bank lends up to", choices: &["Year's pay", "100 million"] },
];

const LOANS: &str = "loans";
const MOST: i64 = 100_000_000;
const LONGEST: i32 = 10;
/// What a payment before its day costs besides, of what is paid.
const FEE: f64 = 2.9;

#[derive(Clone, Debug, PartialEq)]
struct Loan {
    lent: i64,
    /// What is still owed, without the interest since `settled`.
    owed: i64,
    /// A year, in percent.
    rate: f64,
    instalment: i64,
    /// The instalments in all, and the ones paid.
    years: i32,
    paid: i32,
    on: Day,
    /// The interest is paid up to this day.
    settled: Day,
    /// The next instalment was paid before its day: its interest alone is left for it.
    ahead: bool,
}

/// What a payment takes from the club.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Payment {
    /// Of what is owed.
    principal: i64,
    interest: i64,
    fee: i64,
}

impl Payment {
    fn total(self) -> i64 {
        self.principal + self.interest + self.fee
    }
}

/// The payments before their day.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Early {
    /// The last instalment: the loan is a year shorter.
    Last,
    /// The next one: on its day only the interest since now is paid.
    Next,
    All,
}

/// A part of an amount, in percent, the half up.
fn percent(amount: i64, percent: f64) -> i64 {
    (amount as f64 * percent / 100.0 + 0.5).floor() as i64
}

/// The least that, paid every year, clears a loan in that many.
fn instalment(lent: i64, rate: f64, years: i32) -> i64 {
    let clears = |a: i64| (0..years).fold(lent, |owed, _| if owed <= 0 { 0 } else { owed + percent(owed, rate) - a }) <= 0;
    let (mut low, mut high) = (0, lent + percent(lent, rate)); // the highest clears it at once
    while high - low > 1 {
        let middle = (low + high) / 2;
        if clears(middle) { high = middle } else { low = middle }
    }
    high
}

impl Loan {
    fn new(lent: i64, rate: f64, years: i32, on: Day) -> Loan {
        Loan { lent, owed: lent, rate, instalment: instalment(lent, rate, years), years, paid: 0, on, settled: on, ahead: false }
    }

    /// The day of an instalment (from 0): the one the loan was signed on, 28 February for the 29th in a year without it.
    fn day_of(&self, k: i32) -> Day {
        let (d, m, y) = self.on.date();
        let day = Day::new(d, m, y + k + 1);
        if day.date().0 == d { day } else { day.plus(-1) }
    }

    fn due(&self) -> Day {
        self.day_of(self.paid)
    }

    /// The interest from the last settled day to this one, by the days of the year between two instalments.
    fn interest(&self, day: Day) -> i64 {
        let year = self.due() - self.day_of(self.paid - 1);
        percent(self.owed, self.rate * (day - self.settled).max(0) as f64 / year.max(1) as f64)
    }

    /// The next instalment, on its day.
    fn next(&self) -> Payment {
        let interest = self.interest(self.due());
        let principal = if self.ahead { 0 } else if self.paid + 1 >= self.years { self.owed } else { (self.instalment - interest).clamp(0, self.owed) };
        Payment { principal, interest, fee: 0 }
    }

    fn pay_next(&mut self) -> Payment {
        let payment = self.next();
        self.settled = self.due();
        self.owed -= payment.principal;
        self.paid += 1;
        self.ahead = false;
        payment
    }

    fn over(&self) -> bool {
        self.owed <= 0 || self.paid >= self.years
    }

    /// What a payment today, before its day, takes; `None` when there is none of that kind.
    fn early(&self, what: Early, today: Day) -> Option<Payment> {
        let principal = match what {
            Early::All => self.owed,
            Early::Next => (!self.ahead && self.paid + 1 < self.years).then(|| self.next().principal)?,
            Early::Last => {
                let mut to_the_last = self.clone();
                while to_the_last.paid + 1 < self.years && !to_the_last.over() {
                    to_the_last.pay_next();
                }
                (self.paid + 1 < self.years && !to_the_last.over()).then_some(to_the_last.owed)?
            }
        };
        Some(Payment { principal, interest: self.interest(today), fee: percent(principal, FEE) })
    }

    fn pay_early(&mut self, what: Early, today: Day) -> Option<Payment> {
        let payment = self.early(what, today)?;
        self.settled = today;
        self.owed -= payment.principal;
        match what {
            Early::Last => self.years -= 1,
            Early::Next => self.ahead = true,
            Early::All => {}
        }
        Some(payment)
    }

    fn json(&self) -> Json {
        object([("lent", self.lent.into()), ("owed", self.owed.into()), ("rate", self.rate.into()), ("instalment", self.instalment.into()), ("years", (self.years as i64).into()),
            ("paid", (self.paid as i64).into()), ("on", day_json(self.on)), ("settled", day_json(self.settled)), ("ahead", self.ahead.into())])
    }

    fn read(v: &Json) -> Option<Loan> {
        let n = |k: &str| v.get(k).int();
        Some(Loan { lent: n("lent")?, owed: n("owed")?, rate: v.get("rate").num()?, instalment: n("instalment")?, years: n("years")? as i32, paid: n("paid")? as i32, on: json_day(v.get("on"))?,
            settled: json_day(v.get("settled"))?, ahead: v.get("ahead").bool() == Some(true) })
    }

    unsafe fn of(club: Club) -> Option<Loan> {
        Loan::read(&recall_of(LOANS, club))
    }

    unsafe fn keep(&self, club: Club) {
        keep_of(LOANS, club, if self.over() { Json::Null } else { self.json() });
    }
}

unsafe fn finances(club: Club) -> Finance {
    Finance(exe::financetable_get_club_finance(read_usize(G_FINANCE_TABLE), club))
}

/// The payment leaves the club: the interest and the fee as interest, the rest as other costs.
unsafe fn charge(club: Club, payment: Payment) {
    let fin = finances(club);
    charge_expense(fin, finance::MONTH_INTEREST_PAID, finance::SEASON_INTEREST_PAID, (payment.interest + payment.fee) as i32);
    charge_expense(fin, finance::MONTH_OTHER_COSTS, finance::SEASON_OTHER_COSTS, payment.principal as i32);
}

/// The turn of the day: the instalments whose day has come, of every club that owes, a human's or not.
pub(crate) unsafe fn day() {
    let clubs: Vec<i32> = recall(LOANS, |all| all.members().iter().filter_map(|(id, _)| id.parse().ok()).collect());
    for club in clubs.into_iter().map(|id| club_at(id)) {
        let Some(mut loan) = Loan::of(club) else { continue };
        while !loan.over() && loan.due() <= today() {
            let payment = loan.pay_next();
            charge(club, payment);
            tell(club, &loan, PAID, payment);
        }
        loan.keep(club);
    }
}

unsafe fn tell(club: Club, loan: &Loan, what: i32, payment: Payment) {
    linha(&format!("bank_loan: club {} on {}: {}: {:?}, {} owed, {} of {} paid", read_u32(club.addr()), today(), ["lent", "an instalment", "before its day"][what as u32 as usize], payment, loan.owed, loan.paid, loan.years));
    let (d, m, y) = loan.due().date();
    let left = if loan.over() { 0 } else { loan.owed };
    post(&NEWS, club, &[what, payment.total() as i32, payment.interest as i32, payment.fee as i32, left as i32, loan.years - loan.paid, d, m, y, loan.instalment as i32, (loan.rate * 10.0).round() as i32]);
}

// The news: what happened, what was paid (lent), the interest and the fee in it, what is owed, the instalments left, the day of the next and its amount, the rate.
const LENT: i32 = 0;
const PAID: i32 = 1;
const EARLY: i32 = 2;

pub(crate) static NEWS: News = News { kind: 2, said, button: |_| Button::None, by_itself: |_, _| {} };

unsafe fn said(item: Item, body: bool) -> Said {
    let n = |k: u32| item.number(k);
    let what = n(0);
    let cash = |k: u32| money(n(k) as i64, WHOLE);
    let headline = match what {
        LENT => tr("Loan from the bank", "Empréstimo liberado"),
        PAID => tr("Loan instalment paid", "Parcela do empréstimo paga"),
        _ => tr("Loan paid before its day", "Empréstimo pago antes do prazo"),
    };
    if !body {
        return Said { text: headline.to_string(), ..Default::default() };
    }
    let first = match what {
        LENT => tr("The bank has put # in the club's account.", "O banco pôs # na conta do clube.").replace('#', &cash(1)),
        _ => format!("{} {} ({} {}{}).", tr("The club paid", "O clube pagou"), cash(1), tr("interest", "juros"), cash(2), if n(3) != 0 { format!(", {} {}", tr("fee", "taxa"), cash(3)) } else { String::new() }),
    };
    let then = if n(4) <= 0 {
        tr("The loan is paid.", "O empréstimo está quitado.").to_string()
    } else {
        format!("{}: {}\n{}: {}\n{}: {}\n{}: {}", tr("Still owed", "Ainda deve"), cash(4), tr("Instalments left", "Parcelas que faltam"), n(5), tr("Next one on", "A próxima em"), spelled(Day::new(n(6), n(7), n(8))),
            tr("A year", "Por ano"), cash(9))
    };
    Said { text: format!("{}\n\n{}", first, then), ..Default::default() }
}

// The page: the form of a loan, or how the one the club has goes and what may be paid before its day.
pub(crate) static PAGE: Page = Page { view: 0x80, name: ("Bank Loan", "Empréstimo"), on: open, draw, answer };

/// With the option off a loan goes on being paid, and its page stays until it is: only a new one is not to be had.
unsafe fn open(club: Club) -> bool {
    option_on!("bank_loan") || Loan::of(club).is_some()
}

const LESS_MONEY: u16 = 0x620;
const MORE_MONEY: u16 = 0x621;
const LESS_YEARS: u16 = 0x622;
const MORE_YEARS: u16 = 0x623;
const MARK_ONE: u16 = 0x624;
const CONFIRM: u16 = 0x625;

/// The steps of the amount: a round tenth of the limit, or a little less.
fn step_of(limit: i64) -> i64 {
    round_step(limit / 10)
}

/// The most the bank lends the club: a year of its wages, or the same for every club.
unsafe fn limit(club: Club) -> i64 {
    if option_value!("bank_loan_limit") == 1 { MOST } else { (finances(club).wage_bill() as i64 * 52).clamp(0, MOST) }
}

unsafe fn rate() -> f64 {
    options()[option_index("bank_loan_rate") as usize].choices[option_value!("bank_loan_rate") as u32 as usize].parse().unwrap_or(13.4)
}

/// The loan on the form: what the manager chose, or half of the limit over five years.
unsafe fn asked(club: Club) -> Option<Loan> {
    let limit = limit(club);
    let step = step_of(limit);
    let most = limit / step;
    let steps = if choice(0) == 0 { (most / 2).max(1) } else { (choice(0) as i64).clamp(1, most.max(1)) };
    let years = if choice(1) == 0 { 5 } else { choice(1).clamp(1, LONGEST) };
    (limit >= 1000).then(|| Loan::new(step * steps, rate(), years, today()))
}

unsafe fn draw(club: Club, top: i32, bottom: i32) {
    let height = |lines: i32| lines * exe::font_get_height(3) + 0x10;
    let years = |n: i32| format!("{} {}", n, if n == 1 { tr("year", "ano") } else { tr("years", "anos") });
    if let Some(loan) = Loan::of(club) {
        let middle = top + height(4);
        let table = Table::new(top, middle, &[3, 4]);
        let rows = [(tr("  Lent", "  Emprestado"), format!("{}, {}% {}", money(loan.lent, WHOLE), loan.rate, tr("a year", "por ano"))), (tr("  Still owed", "  Ainda deve"), money(loan.owed, WHOLE)),
            (tr("  Instalments paid", "  Parcelas pagas"), format!("{} / {}", loan.paid, loan.years)), (tr("  Next one", "  A próxima"), format!("{}: {}", spelled(loan.due()), money(loan.next().total(), WHOLE)))];
        for (k, (name, value)) in rows.iter().enumerate() {
            table.text(0, k as u32, false, G_GUI_COLOUR_PALE_GREY, name);
            table.text(1, k as u32, false, G_GUI_COLOUR_YELLOW, value);
        }
        let under = middle + 0xa + height(5);
        let table = Table::new(middle + 0xa, under, &[6, 4, 4, 3]);
        table.titles(&[tr("  Pay early", "  Pagar antes"), tr("To pay", "A pagar"), tr("Interest", "Juros"), tr("Fee", "Taxa")]);
        let mut line = 1;
        for (what, value, name) in [(Early::Last, 1, tr("  The last instalment", "  A última parcela")), (Early::Next, 2, tr("  The next instalment", "  A próxima parcela")), (Early::All, 3, tr("  All of it", "  Tudo"))] {
            let Some(payment) = loan.early(what, today()) else { continue };
            let colour = if choice(2) == value { G_GUI_COLOUR_YELLOW } else { G_GUI_COLOUR_PALE_GREY };
            for (column, text) in [name.to_string(), money(payment.total(), WHOLE), money(payment.interest, WHOLE), money(payment.fee, WHOLE)].iter().enumerate() {
                table.link(column as u32, line, column > 0, colour, text, MARK_ONE as u32, value as u32);
            }
            line += 1;
        }
        if choice(2) > 0 {
            table.button(3, 4, tr("Confirm", "Confirmar"), CONFIRM as u32, 0);
        }
        return note(under + 0xa, bottom, &format!("{} {}%. {}", tr("Paying early costs the interest up to today and a fee of", "Pagar antes custa os juros até hoje e uma taxa de"), FEE,
            tr("The interest of the years to come is not charged.", "Os juros dos anos seguintes não são cobrados.")));
    }
    let Some(loan) = asked(club) else {
        return note(top, bottom, tr("The bank does not lend to a club this small.", "O banco não empresta a um clube tão pequeno."));
    };
    let under = top + height(8);
    let table = Table::new(top, under, &[4, 4, 1, 1]);
    let whole: i64 = {
        let mut l = loan.clone();
        core::iter::from_fn(|| (!l.over()).then(|| l.pay_next().total())).sum()
    };
    let rows = [(tr("  Amount", "  Valor"), money(loan.lent, WHOLE)), (tr("  Length", "  Prazo"), years(loan.years)), (tr("  To pay a year", "  A pagar por ano"), money(loan.instalment, WHOLE)),
        (tr("  To pay in all", "  A pagar no total"), money(whole, WHOLE)), (tr("  Interest a year", "  Juros por ano"), format!("{}%", loan.rate))];
    for (k, (name, value)) in rows.iter().enumerate() {
        table.text(0, (k + 1) as u32, false, G_GUI_COLOUR_PALE_GREY, name);
        table.text(1, (k + 1) as u32, false, G_GUI_COLOUR_YELLOW, value);
    }
    for (row, less, more) in [(1, LESS_MONEY, MORE_MONEY), (2, LESS_YEARS, MORE_YEARS)] {
        table.button(2, row, "-", less as u32, 0);
        table.button(3, row, "+", more as u32, 0);
    }
    table.button(1, 7, tr("Confirm", "Confirmar"), CONFIRM as u32, 0);
    note(under + 0xa, bottom, tr("The money is in the club's account at once, and the club pays the same on this day of every year. The club owes it, whoever its manager is. One loan at a time.",
        "O dinheiro entra na conta do clube na hora, e o clube paga o mesmo valor neste dia de todo ano. A dívida é do clube, seja quem for o técnico. Um empréstimo de cada vez."));
}

unsafe fn answer(club: Club, id: u16, value: u32) -> Option<i32> {
    let owes = Loan::of(club);
    match (id, owes) {
        (MARK_ONE, Some(_)) => choose(2, value as i32),
        (CONFIRM, Some(mut loan)) if choice(2) > 0 => {
            let what = [Early::Last, Early::Next, Early::All][(choice(2) - 1).min(2) as u32 as usize];
            if let Some(payment) = loan.pay_early(what, today()) {
                charge(club, payment);
                loan.keep(club);
                tell(club, &loan, EARLY, payment);
            }
            no_choices();
        }
        (CONFIRM, None) => {
            let loan = asked(club)?;
            credit_income(finances(club), loan.lent as i32);
            loan.keep(club);
            tell(club, &loan, LENT, Payment { principal: loan.lent, ..Default::default() });
            no_choices();
        }
        (LESS_MONEY | MORE_MONEY | LESS_YEARS | MORE_YEARS, None) => {
            let loan = asked(club)?;
            let steps = (loan.lent / step_of(limit(club))) as i32;
            match id {
                LESS_MONEY => choose(0, (steps - 1).max(1)),
                MORE_MONEY => choose(0, steps + 1), // (`asked` keeps it within the limit)
                LESS_YEARS => choose(1, (loan.years - 1).max(1)),
                _ => choose(1, (loan.years + 1).min(LONGEST)),
            }
        }
        _ => return None,
    }
    Some(-11)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn signed(lent: i64, years: i32) -> Loan {
        Loan::new(lent, 13.4, years, Day::new(10, 7, 2001))
    }

    #[test]
    fn the_same_every_year() {
        let of = |millions: i64, years| instalment(millions * 1_000_000, 13.4, years);
        assert_eq!([of(5, 1), of(5, 3), of(5, 5), of(5, 10)], [5_670_000, 2_132_007, 1_435_473, 936_226]);
        assert_eq!([of(50, 1), of(50, 3), of(50, 5), of(50, 10)], [56_700_000, 21_320_071, 14_354_726, 9_362_258]);
        assert_eq!([of(100, 1), of(100, 3), of(100, 5), of(100, 10)], [113_400_000, 42_640_143, 28_709_451, 18_724_515]);
        // to the last one, which clears what is left
        let mut loan = signed(50_000_000, 5);
        let paid: Vec<Payment> = core::iter::from_fn(|| (!loan.over()).then(|| loan.pay_next())).collect();
        assert_eq!(paid.iter().map(|p| p.interest).collect::<Vec<_>>(), [6_700_000, 5_674_267, 4_511_085, 3_192_037, 1_696_237]);
        assert_eq!((paid[4].total(), paid.iter().map(|p| p.total()).sum::<i64>(), loan.owed), (14_354_722, 71_773_626, 0));
        assert!(instalment(1000, 0.0, 10) == 100 && instalment(1, 30.0, 10) >= 1);
    }

    #[test]
    fn on_the_same_day_of_every_year() {
        let loan = Loan::new(1_000_000, 10.0, 5, Day::new(29, 2, 2004));
        assert_eq!([0, 1, 2, 3].map(|k| loan.day_of(k).date()), [(28, 2, 2005), (28, 2, 2006), (28, 2, 2007), (29, 2, 2008)]);
        assert_eq!(loan.interest(loan.due()), 100_000, "a whole year, whatever its days");
    }

    #[test]
    fn a_payment_before_its_day() {
        let on = Day::new(10, 7, 2001);
        // at once: the principal and the fee
        let loan = signed(50_000_000, 5);
        let p = |what| loan.early(what, on).unwrap();
        assert_eq!((p(Early::Last), p(Early::Next)), (Payment { principal: 12_658_485, interest: 0, fee: 367_096 }, Payment { principal: 7_654_726, interest: 0, fee: 221_987 }));
        assert_eq!(p(Early::All).total(), 51_450_000);
        // on the eve of each day the interest of the year is paid all the same
        let mut loan = signed(50_000_000, 5);
        let mut whole = 0;
        while !loan.over() {
            let eve = loan.due().plus(-1);
            whole += loan.pay_early(Early::Next, eve).map_or(0, |p| p.total()) + loan.pay_next().total();
        }
        assert!(whole > 71_773_626, "{}", whole);
        // the last one: a year less, and the others the same
        let mut loan = signed(50_000_000, 5);
        loan.pay_early(Early::Last, on).unwrap();
        assert_eq!((loan.years, loan.next().total(), loan.owed), (4, 14_354_726, 50_000_000 - 12_658_485));
        while !loan.over() {
            assert!(loan.pay_next().total() <= 14_354_726);
        }
        assert_eq!(loan.owed, 0);
        // the only one left has no other after it
        let one = signed(1_000_000, 1);
        assert!(one.early(Early::Last, on).is_none() && one.early(Early::Next, on).is_none());
    }

    #[test]
    fn a_loan_comes_back_from_the_save() {
        let mut loan = signed(5_000_000, 3);
        loan.pay_next();
        loan.pay_early(Early::Next, Day::new(1, 1, 2003)).unwrap();
        assert_eq!(Loan::read(&Json::parse(&loan.json().text()).unwrap()), Some(loan));
        assert_eq!(Loan::read(&Json::Null), None);
    }
}
