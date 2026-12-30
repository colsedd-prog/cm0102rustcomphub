//! The price of a ticket (option `ticket_prices`, docs/OPTIONS.md): the manager says what a seat costs at his club's
//! home matches, competition by competition. A dearer ticket keeps people away, a cheaper one brings them, and the gate takes what
//! the price says. A competition he says nothing of stays at the game's own price, which the original has only inside the gate
//! receipts (by the club's reputation, its country and a few clubs), with the game's own crowd.
use super::opt_club::*;
use super::*;
use cm0102_central::json::{object, Json};
use cm0102_central::rounds::Day;
use std::sync::{Mutex, MutexGuard};

pub(crate) static OPTIONS: &[GameOption] = &[
    GameOption { key: "ticket_prices", label: "Set the ticket prices", choices: OFF_ON },
    GameOption { key: "ticket_prices_fans", label: "Fans mind the price", choices: &["Normal", "Little", "Less", "More", "Much"] },
];

/// The prices in what the career keeps: by club, and in it by competition, in the game's money.
const PRICES: &str = "tickets";
/// The competition of the friendlies.
const FRIENDLIES: i32 = -1;
/// The price as times the regular one.
const LEAST: f64 = 0.2;
const MOST: f64 = 3.0;

/// How the crowd falls with the price, by `ticket_prices_fans`.
const MIND: [f64; 5] = [1.3, 0.7, 1.0, 1.6, 2.0];
/// How much less of it in the greatest match, for a dearer ticket.
const BIG_MATCH: f64 = 0.6;

/// The people who come at `price` times the regular one, as a part of the ones who come at that: e to −k × (price − 1), where k is
/// `mind` and, over the regular price, less the more the match matters (`importance`, 0 to 1).
fn turnout(price: f64, importance: f64, mind: f64) -> f64 {
    let k = if price > 1.0 { mind - mind / MIND[0] * BIG_MATCH * importance } else { mind };
    (-k * (price - 1.0)).exp()
}

fn mind() -> f64 {
    MIND[option_value!("ticket_prices_fans") as u32 as usize]
}

/// The home crowd at a price: `asked` people wanted to come at the regular one, `excess` times as many before the game held them to the club's record,
/// and `held` have a season ticket and come at any price. A dearer ticket first loses the ones who found no place.
fn home_crowd(asked: i32, excess: f64, held: f64, part: f64) -> i32 {
    let (asked, held) = (asked as f64, held.min(asked as f64));
    (if part < 1.0 { (held + (asked * excess - held) * part).min(asked) } else { held + (asked - held) * part }) as i32
}

/// The price the manager set, in pounds.
unsafe fn set_price(club: Club, competition: i32) -> Option<f64> {
    recall_of(PRICES, club).get(&competition.to_string()).num()
}

/// Sets it; `None`: the regular one again.
unsafe fn keep_price(club: Club, competition: i32, price: Option<f64>) {
    let mut all = recall_of(PRICES, club);
    if all.is_null() {
        all = object([]);
    }
    let key = competition.to_string();
    match price {
        Some(p) => _ = all.set(&key, p),
        None => _ = all.remove(&key),
    }
    linha(&format!("ticket_prices: club {} on {}: competition {}: {}", read_u32(club.addr()), today(), competition, price.map_or("the regular price".to_string(), |p| format!("{:.3} pounds", p))));
    keep_of(PRICES, club, if all.members().is_empty() { Json::Null } else { all });
}

/// The number of a match's competition; every friendly has the same.
unsafe fn competition_of(game: Fixture) -> i32 {
    let comp = game.competition();
    if comp.is_null() || exe::friendly_is_friendly_competition(read_usize(G_FRIENDLY), comp) != 0 { FRIENDLIES } else { read_i32(comp.addr()) }
}

/// The regular price of a match, in pounds: what the game's gate takes for one person without a season ticket.
unsafe fn regular_price(game: Fixture) -> f64 {
    const PEOPLE: i32 = 1_000_000;
    gate_money(game, PEOPLE, 0.0) as f64 / PEOPLE as f64
}

/// The regular price of a competition for the club, against another as professional as it is.
unsafe fn regular_of(club: Club, competition: i32) -> f64 {
    let mut match_ = [0u8; (fixture::SIZE + 1) as usize];
    let at = match_.as_mut_ptr() as u32;
    for (field, value) in [(fixture::HOME_CLUB, club.addr()), (fixture::AWAY_CLUB, club.addr()), (fixture::COMPETITION, record(competition))] {
        write_usize(at + field, value);
    }
    regular_price(Fixture(at))
}

/// The record of a competition, 0 for the friendlies.
unsafe fn record(competition: i32) -> u32 {
    if competition < 0 { 0 } else { read_usize(G_CLUB_COMP_TABLE) + competition as u32 * NEWS_COMP_SIZE }
}

/// What the manager asks at a match, as times the regular price: `None` for a match that is not his first team's at home, or at the regular price.
unsafe fn asked_price(game: Fixture) -> Option<f64> {
    let home = game.home_club();
    if !option_on!("ticket_prices") || game.neutral_venue() != 0 || game.home_side_mark() == 0 || game.stadium() == 0 || !is_human(home) {
        return None;
    }
    let price = set_price(home, competition_of(game))?;
    let regular = regular_price(game);
    (regular > 0.0).then(|| (price / regular).clamp(LEAST, MOST))
}

/// How much a match matters, from 0 to 1: the competition, how far it has got, a rival, a visitor much greater.
unsafe fn importance(game: Fixture) -> f64 {
    if competition_of(game) == FRIENDLIES {
        return 0.0;
    }
    let (home, away) = (game.home_club(), game.away_club());
    let rival = |a: u32, b: u32| [club::RIVAL1, club::RIVAL2, club::RIVAL3].iter().any(|r| read_usize(a + r) == b);
    let greater = away.reputation() as i32 > home.reputation() as i32 + 1500;
    matters(game.competition().reputation() as i32, game.round_name() as i32, rival(home.addr(), away.addr()) || rival(away.addr(), home.addr()), greater)
}

fn matters(reputation: i32, round: i32, rival: bool, greater: bool) -> f64 {
    let round = match round {
        150..=155 => 0.55,
        130..=135 => 0.35,
        120..=125 => 0.2,
        _ => 0.0,
    };
    (0.25 * ((reputation - 8) as f64 / 12.0).clamp(0.0, 1.0) + round + if rival { 0.2 } else { 0.0 } + if greater { 0.1 } else { 0.0 }).min(1.0)
}

/// The match a club plays at a price of the manager's, from its making to its receipts, which are of the same day.
struct Priced {
    /// The club and its side: the reserves may play on the day.
    club: (u32, u8),
    /// As times the regular price.
    price: f64,
    /// The crowd at that one.
    regular: i32,
}

static PRICED: Mutex<Vec<Priced>> = Mutex::new(Vec::new());

fn priced() -> MutexGuard<'static, Vec<Priced>> {
    PRICED.lock().unwrap_or_else(|e| e.into_inner())
}

unsafe fn at_home(game: Fixture) -> (u32, u8) {
    (read_u32(game.home_club().addr()), game.home_side_mark() as u8)
}

/// In `calculate_match_attendance`, before the places of the stadium: the home and the away people who want to come at the manager's price. `asked` is
/// how many at the regular one, `excess` what the club's record left out of them, `regular` the crowd they would be. `None`: the game's own.
pub(crate) unsafe fn demand(game: Fixture, asked: (i32, i32), excess: f64, regular: (i32, i32)) -> Option<(i32, i32)> {
    let club = at_home(game);
    priced().retain(|m| m.club != club); // its last match
    let price = asked_price(game)?;
    let people = regular.0 + regular.1;
    let part = turnout(price, importance(game), mind());
    let crowd = (home_crowd(asked.0, excess, season_tickets(game) * people as f64, part), (asked.1 as f64 * part) as i32);
    priced().push(Priced { club, price, regular: people });
    linha(&format!("ticket_prices: club {} on {} against {}: {:.2} times the regular price, importance {:.2}: {} + {} want to come, not {} + {}", club.0, today(),
        read_u32(game.away_club().addr()), price, importance(game), crowd.0, crowd.1, asked.0, asked.1));
    Some(crowd)
}

/// The crowd of a match at the regular price was not over this (option `attendance`, which has the places of the stadium out of the way while the
/// crowd is made).
pub(crate) unsafe fn at_most(game: Fixture, places: i32) {
    let club = at_home(game);
    priced().iter_mut().filter(|m| m.club == club).for_each(|m| m.regular = m.regular.min(places));
}

/// The part of the crowd that has a season ticket, which the game counts in the club's own league alone.
unsafe fn season_tickets(game: Fixture) -> f64 {
    let home = game.home_club();
    let fin = exe::financetable_get_club_finance(read_usize(G_FINANCE_TABLE), home);
    if fin != 0 && home.division() == game.competition() { read_f32(fin + finance::SEASON_TICKET_RATIO) as f64 } else { 0.0 }
}

/// In `calc_gate_receipts`: what the gate takes from a crowd at a price of the manager's; `None` for the game's own. `holders` is the part with a season
/// ticket of the crowd there would be at the regular price, and all of those came.
pub(crate) unsafe fn gate(game: Fixture, crowd: i32, holders: f64) -> Option<i32> {
    let (club, price, regular) = {
        let all = priced();
        let club = if all.is_empty() { return None } else { at_home(game) };
        all.iter().find(|m| m.club == club).map(|m| (club.0, m.price, m.regular))?
    };
    let taken = ftol(gate_money(game, crowd, (holders * regular as f64 / crowd as f64).min(1.0)) as f64 * price);
    linha(&format!("ticket_prices: club {} on {}: {} came and the gate took {}, not {} and {}", club, today(), crowd, taken, regular, gate_money(game, regular, holders)));
    Some(taken)
}

// The page: a line for each competition of the club, with its price and the buttons that change it.
pub(crate) static PAGE: Page = Page { view: 0x40, name: ("Ticket Prices", "Ingressos"), on: |_| option_on!("ticket_prices"), draw, answer };

const CHEAPER: u16 = 0x610;
const DEARER: u16 = 0x611;
const NEXT_PAGE: u16 = 0x612;

/// The competitions a club sets prices in: its league, then the others it plays in this season or has a price for, by their names, then the friendlies.
unsafe fn competitions(club: Club) -> Vec<i32> {
    let mut list = [0u8; 0x20];
    let l = list.as_mut_ptr() as u32;
    exe::new_llist(l);
    let (now, mut others) = (today(), Vec::new());
    let of = |day: Day| ((day - Day::new(1, 1, day.year())) as u32, day.year() as u32);
    let ((d0, y0), (d1, y1)) = (of(now.plus(-120)), of(now.plus(240)));
    exe::fixture_manager_find_fixtures(read_usize(G_FIXTURE_MANAGER), d0, y0, d1, y1, read_u32(club.addr()), l, u32::MAX, (-2i32) as u32, 1);
    write_u32(l + llist::CURSOR, read_u32(l + llist::HEAD));
    loop {
        let game = Fixture(exe::llist_get_next(l));
        if game.is_null() {
            break;
        }
        others.push(competition_of(game));
    }
    exe::drop_llist(l);
    others.extend(recall_of(PRICES, club).members().iter().filter_map(|(k, _)| k.parse::<i32>().ok()));
    others.retain(|c| (0..read_i32(G_CLUB_COMP_COUNT)).contains(c));
    others.sort_unstable();
    others.dedup();
    others.sort_by_cached_key(|c| (record(*c) != club.division().addr(), title(*c)));
    others.push(FRIENDLIES);
    others
}

unsafe fn title(competition: i32) -> String {
    if competition < 0 { tr("Friendlies", "Amistosos").to_string() } else { central_names::text(record(competition) + competition::SHORT_NAME) }
}

/// What the prices of a competition are counted in, of the player's money: the least the game shows of it, or a hundredth of that for a ticket of a few.
unsafe fn coin(regular: f64) -> f64 {
    let least = read_f64(CURRENCY_SCALE);
    if regular * read_f64(CURRENCY_RATE) < 5.0 * least { least / 100.0 } else { least }
}

/// A price in coins.
unsafe fn coins(price: f64, coin: f64) -> i64 {
    ((price * read_f64(CURRENCY_RATE) / coin).round() as i64).max(1)
}

unsafe fn price_text(coins: i64, coin: f64) -> String {
    let whole = |amount: i64| {
        let mut text = [0u8; 200];
        exe::cash_format_money(text.as_mut_ptr() as u32, text.len() as u32, amount, 2);
        central_names::text(text.as_ptr() as u32)
    };
    let amount = coins as f64 * coin;
    if coin >= 1.0 {
        return whole(amount.round() as i64);
    }
    // the game writes no cents: they go in the place of the 0 of "£0"
    let point = match read_u8(CURRENCY_DECIMAL_SEPARATOR) {
        b',' => ",",
        _ => ".",
    };
    whole(0).replacen('0', &format!("{:.2}", amount).replace('.', point), 1)
}

/// The price a button leads to, in coins: a round step of a tenth of the regular one or less. It stops at the regular price on the way and goes no
/// further than the limits.
fn stepped(now: i64, regular: i64, up: bool) -> i64 {
    let (least, most) = ((regular as f64 * LEAST).ceil() as i64, (regular as f64 * MOST) as i64);
    let now = now.clamp(least, most);
    let step = round_step(regular / 10);
    let to = if up { now + step } else { now - step };
    if now != regular && (now - regular).signum() != (to - regular).signum() {
        regular
    } else if (least..=most).contains(&to) {
        to
    } else {
        now
    }
}

unsafe fn draw(club: Club, top: i32, bottom: i32) {
    let all = competitions(club);
    let words = bottom - 3 * exe::font_get_height(3) - 0x10; // the note under the list
    let table = Table::new(top, words - 0xa, &[18, 6, 6, 6, 6, 1, 3, 3]);
    table.titles(&[tr("  Competition", "  Campeonato"), tr("Price", "Preço"), tr("Regular", "Normal"), tr("Crowd", "Público"), tr("Gate", "Renda")]);
    // under the titles and an empty line; the last one turns the page when they do not fit
    let lines = table.lines.saturating_sub(2).max(2);
    let on_page = if all.len() > (lines as usize) { lines - 1 } else { lines };
    let pages = all.len().div_ceil(on_page as usize);
    let page = (choice(0) as u32).min((pages - 1) as u32);
    for (k, c) in all.iter().enumerate().skip((page * on_page) as usize).take(on_page as usize) {
        let line = k - ((page * on_page) as usize) + 2;
        let regular = regular_of(club, *c);
        let coin = coin(regular);
        let own = set_price(club, *c).map(|p| p.clamp(regular * LEAST, regular * MOST));
        let times = own.filter(|_| regular > 0.0).map_or(1.0, |p| p / regular);
        let part = turnout(times, 0.0, mind());
        let colour = if own.is_some() { G_GUI_COLOUR_YELLOW } else { G_GUI_COLOUR_PALE_GREY };
        let percent = |x: f64| format!("{:.0}%", x * 100.0);
        table.text(0, line as u32, false, G_GUI_COLOUR_PALE_GREY, &format!("  {}", title(*c)));
        for (column, text) in [price_text(coins(own.unwrap_or(regular), coin), coin), price_text(coins(regular, coin), coin), percent(part), percent(part * times)].iter().enumerate() {
            table.text((column + 1) as u32, line as u32, true, colour, text);
        }
        table.button(6, line as u32, "-", CHEAPER as u32, k as u32);
        table.button(7, line as u32, "+", DEARER as u32, k as u32);
    }
    if pages > 1 {
        table.button(0, table.lines - 1, &format!("{} {}/{}", tr("Page", "Página"), page + 1, pages), NEXT_PAGE as u32, ((page + 1) % (pages as u32)) as u32);
    }
    note(words, bottom, tr("Crowd and Gate: in an ordinary match, against the regular price. Season tickets do not change. With the stadium full, a dearer ticket first loses the people who would have stayed outside.",
        "Público e Renda: num jogo comum, em relação ao preço normal. O cartão anual não muda. Com o estádio cheio, o ingresso mais caro perde primeiro quem ficaria de fora."));
}

unsafe fn answer(club: Club, id: u16, value: u32) -> Option<i32> {
    match id {
        CHEAPER | DEARER => {
            let competition = *competitions(club).get(value as u32 as usize)?;
            let coin = coin(regular_of(club, competition));
            let regular = coins(regular_of(club, competition), coin);
            let now = set_price(club, competition).map_or(regular, |p| coins(p, coin));
            let to = stepped(now, regular, id == DEARER);
            keep_price(club, competition, (to != regular).then(|| to as f64 * coin / read_f64(CURRENCY_RATE)));
        }
        NEXT_PAGE => choose(0, value as i32),
        _ => return None,
    }
    Some(-11)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_comes_at_a_price() {
        let part = |price: f64, importance: f64| (turnout(price, importance, MIND[0]) * 1000.0).round();
        assert_eq!([0.2, 0.5, 0.75, 1.0, 1.25, 1.5, 3.0].map(|p| part(p, 0.0)), [2829.0, 1916.0, 1384.0, 1000.0, 723.0, 522.0, 74.0]);
        // the greatest match loses fewer to a dearer ticket and wins no more by a cheaper one
        assert_eq!([0.5, 1.5, 3.0].map(|p| part(p, 1.0)), [1916.0, 705.0, 247.0]);
        // whatever the fans mind, the dearer, the fewer
        for mind in MIND {
            for importance in [0.0, 0.5, 1.0] {
                let parts: Vec<f64> = (2..=30).map(|p| turnout(p as f64 / 10.0, importance, mind)).collect();
                assert!(parts.windows(2).all(|w| w[0] > w[1]) && turnout(1.0, importance, mind) == 1.0);
            }
        }
    }

    #[test]
    fn the_crowd_at_home() {
        assert_eq!(home_crowd(20_000, 1.0, 0.0, 1.0), 20_000);
        assert_eq!((home_crowd(20_000, 1.0, 0.0, 0.5), home_crowd(20_000, 1.0, 0.0, 1.5)), (10_000, 30_000));
        // the ones with a season ticket come at any price
        assert_eq!((home_crowd(20_000, 1.0, 8_000.0, 0.5), home_crowd(20_000, 1.0, 8_000.0, 1.5)), (14_000, 26_000));
        assert_eq!(home_crowd(5_000, 1.0, 8_000.0, 0.1), 5_000);
        // more wanted to come than the record: the dearer ticket loses those first
        assert_eq!((home_crowd(20_000, 2.0, 0.0, 0.5), home_crowd(20_000, 2.0, 0.0, 0.25), home_crowd(20_000, 2.0, 0.0, 1.1)), (20_000, 10_000, 22_000));
    }

    #[test]
    fn how_much_a_match_matters() {
        assert_eq!((matters(8, 0, false, false), matters(20, 0, false, false), matters(20, 150, true, true)), (0.0, 0.25, 1.0));
        assert!((matters(14, 131, true, false) - 0.675).abs() < 1e-9);
    }

    #[test]
    fn the_buttons_of_a_price() {
        let walk = |from: i64, regular: i64, up: bool| core::iter::successors(Some(from), move |p| Some(stepped(*p, regular, up)).filter(|to| to != p)).collect::<Vec<_>>();
        assert_eq!(walk(9, 9, false), [9, 8, 7, 6, 5, 4, 3, 2], "a fifth of it, and no less");
        assert_eq!(walk(24, 9, true), [24, 25, 26, 27], "three times it, and no more");
        assert_eq!((&walk(45, 45, false)[..3], &walk(160, 160, true)[..3]), (&[45, 43, 41][..], &[160, 170, 180][..]));
        // whatever the price was, the regular one is on the way
        assert!(walk(12, 45, true).contains(&45) && walk(100, 45, false).contains(&45) && walk(77, 160, true).contains(&160));
        assert_eq!((stepped(1, 45, true), stepped(1_000, 45, false)), (11, 133), "a price of another day comes back within the limits");
    }
}
