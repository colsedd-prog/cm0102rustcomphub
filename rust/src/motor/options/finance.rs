//! Options group: Finance (rows 81-83 of the NickPatcher list; docs/OPTIONS.md).
//! Every option is off by default; each NickPatcher patch is an option of its own (docs/OPTIONS.md).
use super::*;

pub(crate) static OPTIONS: &[GameOption] = &[
    // value k = the multiplier k x 0.25, as the patcher's field (0.25 steps; the field goes to 100, the box to 10)
    GameOption { key: "currency_inflation", label: "Currency inflation", choices: &["Off", "0.25", "0.50", "0.75", "1.00", "1.25", "1.50", "1.75", "2.00", "2.25", "2.50", "2.75", "3.00", "3.25", "3.50", "3.75", "4.00", "4.25", "4.50", "4.75", "5.00", "5.25", "5.50", "5.75", "6.00", "6.25", "6.50", "6.75", "7.00", "7.25", "7.50", "7.75", "8.00", "8.25", "8.50", "8.75", "9.00", "9.25", "9.50", "9.75", "10.00"] },
    GameOption { key: "season_tickets_first_year", label: "Season tickets year one", choices: OFF_ON },
    GameOption { key: "see_any_finances", label: "See any club's finances", choices: OFF_ON },
    GameOption { key: "dividends", label: "Larger dividends", choices: OFF_ON },
];

/// The three clubs that pay a dividend at the end of the season: one with shares on the market, one with far more money than
/// it needs, one with plenty.
#[derive(Clone, Copy)]
pub(crate) enum Dividend {
    Listed,
    Rich,
    Well,
}

/// What a point of the club's reputation adds to the dividend (the first two have a draw of up to 500 more), and, with option
/// `dividends`, the most the club pays.
pub(crate) fn dividend_rate(what: Dividend, reputation: i16, larger: bool) -> i32 {
    let small = reputation < if larger && !matches!(what, Dividend::Listed) { 5000 } else { 4000 };
    match (what, small, larger) {
        (Dividend::Listed, true, _) | (Dividend::Rich, false, false) => 1500,
        (Dividend::Listed, false, false) => 2000,
        (Dividend::Listed | Dividend::Rich, false, true) => 3500,
        (Dividend::Rich, true, _) | (Dividend::Well, true, true) => 1000,
        (Dividend::Well, true, false) => 500,
        (Dividend::Well, false, false) => 750,
        (Dividend::Well, false, true) => 3150,
    }
}

/// With the option on no club pays more than it has: at these rates one with hardly enough for them would go into debt.
pub(crate) fn dividend_paid(dividend: i32, balance: i64, larger: bool) -> i32 {
    if larger { (dividend as i64).min(balance) as i32 } else { dividend }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dividends() {
        let rates = |larger| [(Dividend::Listed, 3999), (Dividend::Listed, 4000), (Dividend::Rich, 3999), (Dividend::Rich, 4999), (Dividend::Rich, 9000), (Dividend::Well, 3999), (Dividend::Well, 4999), (Dividend::Well, 9000)]
            .map(|(what, reputation)| dividend_rate(what, reputation, larger));
        assert_eq!(rates(false), [1500, 2000, 1000, 1500, 1500, 500, 750, 750]);
        assert_eq!(rates(true), [1500, 3500, 1000, 1000, 3500, 1000, 1000, 3150]);
        // 3150 a point from a club whose balance is hardly over 3000 a point
        assert_eq!((dividend_paid(28_350_000, 28_000_000, true), dividend_paid(28_350_000, 28_000_000, false)), (28_000_000, 28_350_000));
        assert_eq!(dividend_paid(28_350_000, 49_000_000, true), 28_350_000);
    }
}
