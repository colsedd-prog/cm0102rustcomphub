//! Options group "Player search": more filters in the search's Filters box. An age and a value from here to there, the
//! preferred foot, the attributes the game hides, and two of the game's own rows with other limits.
//!
//! What the player asks for lives in the search itself: a `SearchFilters` record has 26 bytes for the ranges of the
//! twelve attributes of the staff, which a search for players never uses. So it goes with the search through its undo, the
//! saved game and the search files, each search has its own, and a game without these options opens them all and does not
//! see it. A search for staff has its ranges there and no filter of these.
use super::central_gate::language;
use super::*;
use cm0102_central::database::{bytes, text as from_bytes};
use cm0102_central::lang::{pick, Lang};

pub(crate) static OPTIONS: &[GameOption] = &[
    GameOption { key: "search_age_range", label: "Age from ... to", choices: OFF_ON },
    GameOption { key: "search_age_bands", label: "Age bands apart", choices: OFF_ON },
    GameOption { key: "search_value_range", label: "Value from ... to", choices: OFF_ON },
    GameOption { key: "search_foot", label: "Preferred foot", choices: OFF_ON },
    GameOption { key: "search_contract_bands", label: "Contract in months", choices: OFF_ON },
    GameOption { key: "search_hidden", label: "Hidden attributes", choices: OFF_ON },
    GameOption { key: "search_hidden_abilities", label: "Hidden: both abilities", choices: OFF_ON },
    GameOption { key: "search_hidden_fog", label: "Hidden: it finds", choices: &["Known", "Anyone"] },
];

/// The attributes the game hides, in the order of the page: the current and the potential ability, then those of
/// `opt_interface::hidden_attribute`.
const HIDDEN: u32 = 2 + opt_interface::HIDDEN_ROWS;
/// Of those, the ones where a high number is bad: the filter is the most he may have, not the least.
const BAD: [u32; 2] = [2 + 4, 2 + 6]; // dirtiness, injury proneness

/// The filters of these options; 0 is one not asked for.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
struct Asked {
    /// From and to.
    age: [u8; 2],
    /// The same, as places in `VALUES`.
    value: [u8; 2],
    /// 1 left, 2 right, 3 either.
    foot: u8,
    hidden: [u8; HIDDEN as usize],
}

/// Where they are in the record, from the first of the staff's least values (`SEARCH_STAFF_MINIMUMS` + 1) on: a mark no
/// such value has, then the numbers. The two counters of the staff's ranges, at the end of the 26 bytes, stay 0.
const PLACE: u32 = SEARCH_STAFF_MINIMUMS + 1;
const MARK: u8 = 0xc5;
const LENGTH: u32 = 1 + 5 + HIDDEN;

impl Asked {
    fn to(self) -> [u8; LENGTH as usize] {
        let mut b = [MARK; LENGTH as usize];
        [self.age[0], self.age[1], self.value[0], self.value[1], self.foot].iter().chain(&self.hidden).enumerate().for_each(|(k, v)| b[k + 1] = *v);
        b
    }

    fn of(b: &[u8; LENGTH as usize]) -> Asked {
        if b[0] != MARK {
            return Asked::default();
        }
        Asked { age: [b[1], b[2]], value: [b[3], b[4]], foot: b[5], hidden: core::array::from_fn(|k| b[6 + k]) }
    }

    unsafe fn read(filters: u32) -> Asked {
        Asked::of(&core::ptr::read((filters + PLACE) as *const [u8; LENGTH as usize])).in_force()
    }

    unsafe fn write(self, filters: u32) {
        if self != Asked::default() {
            core::ptr::write((filters + PLACE) as *mut [u8; LENGTH as usize], self.to());
        } else if read_u8(filters + PLACE) == MARK {
            // as the game leaves the ranges of the staff in a search for players
            for k in 1..=SEARCH_STAFF_ATTRIBUTES {
                write_u8(filters + SEARCH_STAFF_MINIMUMS + k, 1);
                write_u8(filters + SEARCH_STAFF_MAXIMUMS + k, SEARCH_ATTRIBUTE_TOP);
            }
        }
    }

    /// The number of filter `what`; `None` for no filter.
    fn at(&mut self, what: u32) -> Option<&mut u8> {
        match what {
            AGE | 1 => self.age.get_mut((what - AGE) as usize),
            VALUE | 3 => self.value.get_mut((what - VALUE) as usize),
            FOOT => Some(&mut self.foot),
            _ => self.hidden.get_mut((what - FIRST_HIDDEN) as usize),
        }
    }

    /// Without those of an option that is off.
    fn in_force(mut self) -> Asked {
        if option_value!("search_age_range") == 0 { self.age = [0; 2] }
        if option_value!("search_value_range") == 0 { self.value = [0; 2] }
        if option_value!("search_foot") == 0 { self.foot = 0 }
        self.hidden[..first_hidden() as usize].fill(0);
        self
    }
}

/// The first of the hidden attributes the page has; past them all with no page.
fn first_hidden() -> u32 {
    if !option_on!("search_hidden") { HIDDEN } else if option_on!("search_hidden_abilities") { 0 } else { 2 }
}

/// Whether a search asks for something of these options: the game takes a search with its own filters as they come for one
/// that lets everyone in.
pub(crate) unsafe fn asks(filters: u32) -> bool {
    read_u8(filters + PLACE) == MARK && Asked::read(filters) != Asked::default()
}

// The tests.

/// The ages the buttons go through, besides "any".
const AGES: core::ops::RangeInclusive<u8> = 14..=45;

/// The values the buttons go through, in pounds, besides "any" in the first place.
const VALUES: [i32; 33] = [0, 25_000, 50_000, 75_000, 100_000, 150_000, 200_000, 300_000, 400_000, 500_000, 750_000, 1_000_000, 1_500_000, 2_000_000, 2_500_000, 3_000_000, 4_000_000, 5_000_000, 6_000_000,
    7_500_000, 10_000_000, 12_500_000, 15_000_000, 20_000_000, 25_000_000, 30_000_000, 40_000_000, 50_000_000, 60_000_000, 75_000_000, 100_000_000, 150_000_000, 200_000_000];

/// Whether a number is in a range of which an end may be open (0).
fn within(v: i32, [from, to]: [i32; 2]) -> bool {
    (from == 0 || v >= from) && (to == 0 || v <= to)
}

fn value_of(place: u8) -> i32 {
    VALUES[(place as u32).min((VALUES.len() - 1) as u32) as usize]
}

/// The foot of a player as the profile words it (`profile_extra_row_text`): 1 left, 2 right, 3 either.
fn foot_of(left: i8, right: i8) -> u8 {
    if left < 15 { 2 } else if right < 14 { 1 } else { 3 }
}

/// Whether the hidden attribute `k` is as asked.
fn hidden_fits(k: u32, asked: u8, v: i32) -> bool {
    asked == 0 || if BAD.contains(&k) { v <= asked as i32 } else { v >= asked as i32 }
}

unsafe fn hidden_value(k: u32, p: Staff) -> i32 {
    match k {
        0 => p.player().current_ability() as i16 as i32,
        1 => p.player().potential_ability() as i16 as i32,
        _ => opt_interface::hidden_attribute(k - 2, p) as i8 as i32,
    }
}

unsafe fn known(manager: Staff, p: Staff) -> bool {
    option_value!("search_hidden_fog") != 0 || well_known(manager, p)
}

/// Whether the manager knows a player through and through, as the game counts it for the attributes it shows.
pub(crate) unsafe fn well_known(manager: Staff, p: Staff) -> bool {
    let table = read_usize(G_FOG_OF_WAR);
    if read_u8(G_ATTRIBUTE_MASKING_ENABLED) == 0 || table == 0 {
        return true;
    }
    let map = exe::fog_of_war_get_manager_map(table, manager);
    map == 0 || exe::fog_of_war_map_get_knowledge_level(map, p) == FOG_FULLY_KNOWN
}

/// In `SearchFilters::player_matches_filter`: whether a player passes the filters of these options.
pub(crate) unsafe fn matches(filters: u32, p: Staff) -> bool {
    if read_u8(filters + PLACE) != MARK {
        return true;
    }
    let asked = Asked::read(filters);
    if asked == Asked::default() {
        return true;
    }
    if p.player().is_null() || !within(p.age() as i8 as i32, asked.age.map(i32::from)) || !within(p.value() as i32, asked.value.map(value_of)) {
        return false;
    }
    let foot = foot_of(p.player().left_foot() as i8, p.player().right_foot() as i8);
    if asked.foot != 0 && asked.foot & foot != asked.foot {
        return false; // one who plays with either has both
    }
    let hidden = asked.hidden.iter().any(|v| *v != 0);
    !hidden || known(search_screen_manager(), p) && asked.hidden.iter().enumerate().all(|(k, v)| *v == 0 || hidden_fits(k as u32, *v, hidden_value(k as u32, p)))
}

/// The game's own bands of age for players, in the order of their buttons (low 0x100..0x1000).
const BANDS: [(i8, i8); 5] = [(i8::MIN, 18), (19, 25), (26, 30), (31, 35), (36, i8::MAX)];

/// In `search_age_matches`: whether an age is in band `k`; `None`: the game's own bands.
pub(crate) fn in_band(k: u32, age: i8) -> Option<bool> {
    let (from, to) = *BANDS.get(k as usize).filter(|_| option_on!("search_age_bands"))?;
    Some((from..=to).contains(&age))
}

/// The name of a band; `None` for the game's.
pub(crate) fn band_name(k: u32) -> Option<&'static str> {
    ["0-18", "19-25", "26-30", "31-35", "36+"].get(k as usize).copied().filter(|_| option_on!("search_age_bands"))
}

/// Whether a player's contract is what the button asks for, with the option: 1 he may be approached now (no club, no contract,
/// one without an end, or the last six months, by the game's own rule), 2 it ends within the year. `None`: the game's rule.
pub(crate) unsafe fn contract_fits(button: u32, p: Staff, contract: u32) -> Option<bool> {
    if button == 0 || !option_on!("search_contract_bands") {
        return None;
    }
    let now = p.club_job().is_null() || contract == 0 || exe::staff_contract_is_rolling(contract) != 0 || exe::staff_contract_get_expiry_band(contract) != 0;
    let band = if now { 1 } else if exe::staff_contract_days_to_end_date(contract) < 0x16d { 2 } else { 0 };
    Some(button & band != 0)
}

/// The names of those two buttons.
pub(crate) unsafe fn contract_names() -> Option<[&'static str; 2]> {
    let lang = language();
    option_on!("search_contract_bands").then(|| [pick(lang, "< 6 months", "< 6 meses"), pick(lang, "< 1 year", "< 1 ano")])
}

// The box.

/// The ids of the items of these options in the Filters box; the value: which filter (`what`), what is done to it.
pub(crate) const STEP: u32 = 0x40;
const DOWN: u32 = 0;
const UP: u32 = 1;
/// The number itself: the next of a few.
const NEXT: u32 = 2;
/// The name: on with a usual number, or off.
const SWITCH: u32 = 3;
/// The filters by their numbers: the ages and the values, the foot (the choice itself), the hidden attributes.
const AGE: u32 = 0;
const VALUE: u32 = 2;
const FOOT: u32 = 4;
const FIRST_HIDDEN: u32 = 5;

/// One step along the line of a bound, from its first place to its last; its open end (0, "any") is below the first for one
/// that is the least (`least`), above the last for one that is the most.
fn step(v: u8, up: bool, first: u8, last: u8, least: bool) -> u8 {
    let (first, last) = (first as i32, last as i32);
    let at = if v != 0 { v as i32 } else if least { first - 1 } else { last + 1 };
    let to = (at + if up { 1 } else { -1 }).clamp(first - least as i32, last + !least as i32);
    if (first..=last).contains(&to) { to as u8 } else { 0 }
}

/// The line of a filter: its first and last places, whether it is the least one asks for, and what a place counts for.
fn line_of(what: u32) -> (u8, u8, bool, u8) {
    match what {
        AGE | 1 => (*AGES.start(), *AGES.end(), what == AGE, 1),
        VALUE | 3 => (1, VALUES.len() as u8 - 1, what == VALUE, 1),
        _ if what < FIRST_HIDDEN + 2 => (1, 20, true, 10), // the abilities, by tens
        _ if BAD.contains(&(what - FIRST_HIDDEN)) => (1, 19, false, 1),
        _ => (2, 20, true, 1),
    }
}

fn stepped(v: u8, what: u32, up: bool) -> u8 {
    let (first, last, least, unit) = line_of(what);
    step(v / unit, up, first, last, least) * unit
}

/// What a click on an item of these options makes of the filters; `None` for one that changes nothing.
fn clicked(mut asked: Asked, value: u32) -> Option<Asked> {
    let (what, op) = ((value >> 8) as u32, value & 0xff);
    let was = asked;
    let k = what.wrapping_sub(FIRST_HIDDEN); // (of a hidden attribute)
    // the numbers a click on the number goes through, and the one a click on the name begins with
    let (few, usual): (&[u8], u8) = match what {
        AGE | 1 => (&[18, 21, 24, 27, 30, 33], 0),
        VALUE | 3 => (&[4, 9, 11, 17, 20, 23, 27], 0),
        _ if k < 2 => (&[100, 120, 140, 160, 180], 100),
        _ if BAD.contains(&k) => (&[5, 10, 15], 10),
        _ => (&[10, 15, 20], 10),
    };
    let v = asked.at(what)?;
    *v = match op {
        _ if what == FOOT => op as u8,
        SWITCH => if *v == 0 { usual } else { 0 },
        NEXT => few.iter().copied().find(|n| n > v).unwrap_or(0),
        _ => stepped(*v, what, op == UP),
    };
    // from is never over to: a step over it is none, and a jump takes the other along
    for (range, first) in [(&mut asked.age, AGE), (&mut asked.value, VALUE)] {
        if range[1] != 0 && range[0] > range[1] {
            if op != NEXT {
                return None;
            }
            range[(1 - (what - first)) as usize] = range[(what - first) as usize];
        }
    }
    (asked != was).then_some(asked)
}

/// A click on an item of these options: the screen is drawn again. The game's own bands of the same row go back to "any".
pub(crate) unsafe fn click(filters: u32, value: u32) {
    let Some(asked) = clicked(Asked::read(filters), value) else { return };
    match (value >> 8) as u32 {
        AGE | 1 => _ = search_filters_set_option_mask(filters, 0x80),
        VALUE | 3 => _ = search_filters_set_option_mask(filters, 0x4000000),
        _ => {}
    }
    asked.write(filters);
}

/// The player takes one of the game's own bands (`mask`: its bit): the range of the same thing goes; whether there was one.
pub(crate) unsafe fn own_band(filters: u32, mask: u64) -> bool {
    let mut asked = Asked::read(filters);
    if mask & 0x3ff80 != 0 { asked.age = [0; 2] }
    if mask & 0xc000000 != 0 { asked.value = [0; 2] }
    let had = asked != Asked::read(filters);
    if had {
        asked.write(filters);
    }
    had
}

/// "Clear" on a page of the box (3: the hidden attributes); `game` clears what the game has on it, which takes the bytes of these
/// options with the attributes.
pub(crate) unsafe fn clear(filters: u32, page: u8, game: impl FnOnce()) {
    let asked = Asked::read(filters);
    if page != PAGE {
        game();
    }
    let left = match page {
        1 => Asked { hidden: asked.hidden, ..Asked::default() },
        PAGE => Asked { hidden: [0; HIDDEN as usize], ..asked },
        _ => asked,
    };
    left.write(filters);
}

/// The page of the hidden attributes, after the game's General and Attributes.
pub(crate) const PAGE: u8 = 3;

pub(crate) fn has_page() -> bool {
    option_on!("search_hidden")
}

pub(crate) unsafe fn page_name() -> &'static str {
    pick(language(), "Hidden", "Ocultos")
}

/// How many rows these options add to the General page.
pub(crate) fn rows() -> u32 {
    option_on!("search_age_range") as u32 + option_on!("search_value_range") as u32 + option_on!("search_foot") as u32
}

unsafe fn text(words: &str) {
    filters_copy_text(bytes(words).as_ptr() as u32);
}

/// A button of these options: the name of a filter or a sign.
unsafe fn sign(area: u32, col: u32, row: u32, words: &str, on: bool, value: u32) {
    let (c, words) = (job_colour, bytes(words));
    let cell = [area, col, row, 0x30, c(FILTERS_COLOUR_3150), 0xc, 1, c(JOB_COLOUR_3184), words.as_ptr() as u32];
    if on {
        tel26_area_button([cell[0], cell[1], cell[2], cell[3], cell[4], cell[5], cell[6], cell[7], cell[8], STEP, value]);
    } else {
        tel26_area_text(cell);
    }
}

/// "−", the number of filter `what` and "+", from a column on: the number in yellow when it is asked for, a sign that would
/// change nothing as a text.
unsafe fn stepper(area: u32, col: u32, row: u32, mut asked: Asked, what: u32, words: &str) {
    let value = |op: u32| (what as u32) << 8 | op;
    sign(area, col, row, "-", clicked(asked, value(DOWN)).is_some(), value(DOWN));
    sign(area, col + 2, row, "+", clicked(asked, value(UP)).is_some(), value(UP));
    text(words);
    let colour = if asked.at(what).is_some_and(|v| *v != 0) { job_colour(JOB_COLOUR_BDEC) } else { job_colour(FILTERS_STATIC_GREEN) };
    tel26_area_button([area, col + 1, row, 1, 0, 0xc, 2, colour, FILTERS_TEXT as u32, STEP, value(NEXT)]);
}

/// A row "from ... to": its two steppers. `body` makes the area of the columns, `words` says a number.
unsafe fn range_row(body: &dyn Fn(&[u8]) -> u32, row: u32, name: &str, mut asked: Asked, what: u32, words: impl Fn(u8) -> String) {
    let (lang, area) = (language(), body(&[8, 3, 1, 5, 1, 1, 3, 1, 5, 1, 3]));
    text(name);
    filters_heading(area, row);
    for (what, col, label) in [(what, 1, pick(lang, "From", "De")), (what + 1, 6, pick(lang, "to", "até"))] {
        text(label);
        tel26_area_text([area, col, row, 1, 0, 0xc, 2, job_colour(FILTERS_COLOUR_3154), FILTERS_TEXT as u32]);
        let said = asked.at(what).filter(|v| **v != 0).map_or(pick(lang, "Any", "Qualquer").to_string(), |v| words(*v));
        stepper(area, col + 1, row, asked, what, &said);
    }
}

pub(crate) unsafe fn age_row(filters: u32, body: &dyn Fn(&[u8]) -> u32, row: u32) {
    range_row(body, row, pick(language(), " Age Range", " Faixa de idade"), Asked::read(filters), AGE, |v| v.to_string());
}

pub(crate) unsafe fn value_row(filters: u32, body: &dyn Fn(&[u8]) -> u32, row: u32) {
    let amount = |v: u8| {
        let (cash, mut out) = (value_of(v) as u32, [0u8; 0xc8]);
        exe::cash_format_money(out.as_mut_ptr() as u32, 0xc8, exe::cash_get_display_amount(&cash, 5), 5);
        central_names::text(out.as_ptr() as u32)
    };
    range_row(body, row, pick(language(), " Value Range", " Faixa de valor"), Asked::read(filters), VALUE, amount);
}

/// The row of the foot, in the words of the game.
pub(crate) unsafe fn foot_row(filters: u32, area: u32, row: u32) {
    let foot = Asked::read(filters).foot as u32;
    filters_text(0xa85874); // "Preferred Foot"
    let words = format!(" {}", central_names::text(FILTERS_TEXT));
    text(&words);
    filters_heading(area, row);
    let lang = language();
    filters_text1(0xa7fdf8, FILTERS_NO_COMMENT); // "Any"
    let any = central_names::text(FILTERS_TEXT);
    // (words of ours: a game in Portuguese has one word for "Any" and for "Either")
    for (k, words) in [any.as_str(), pick(lang, "Left", "Esquerdo"), pick(lang, "Right", "Direito"), pick(lang, "Either", "Ambos")].into_iter().enumerate() {
        let (k, col) = (k as u32, k as u32 + 1);
        text(words);
        if foot == k { filters_chosen(area, col, row, 0, 0) } else { filters_option_button(area, col, row, STEP, (FOOT as u32) << 8 | k) }
    }
}

/// The page: as the game's of the attributes, two in a row.
pub(crate) unsafe fn hidden_page(filters: u32, area: u32) {
    let (asked, lang) = (Asked::read(filters), language());
    for (n, k) in (first_hidden()..HIDDEN).enumerate() {
        let (col, row, what, v) = (n as u32 % 2 * 5, n as u32 / 2, FIRST_HIDDEN + k, asked.hidden[k as usize]);
        // where nothing is asked, the number that lets everyone in
        let (name, any) = match k {
            0 => (pick(lang, "Current Ability", "Habilidade atual").to_string(), 0),
            1 => (pick(lang, "Potential Ability", "Habilidade potencial").to_string(), 0),
            _ => (from_bytes(opt_interface::hidden_name(k - 2, lang)), if BAD.contains(&k) { 20 } else { 1 }),
        };
        text(&if BAD.contains(&k) { format!(" {} ({})", name, pick(lang, "most", "máx.")) } else { format!(" {}", name) });
        let colour = if v != 0 { job_colour(JOB_COLOUR_BDEC) } else { job_colour(FILTERS_COLOUR_3154) };
        tel26_area_button([area, col, row, 1, 0, 1, 2, colour, FILTERS_TEXT as u32, STEP, (what as u32) << 8 | SWITCH]);
        stepper(area, col + 1, row, asked, what, &if v == 0 { any } else { v }.to_string());
    }
}
/// The columns of the page.
pub(crate) const HIDDEN_COLUMNS: [u8; 9] = [7, 1, 1, 1, 1, 7, 1, 1, 1];

#[cfg(test)]
mod tests {
    use super::*;

    /// A record as the game makes one.
    fn record() -> Vec<u8> {
        let mut r = vec![0u8; 0x99];
        for k in 1..=SEARCH_STAFF_ATTRIBUTES {
            r[(SEARCH_STAFF_MINIMUMS + k) as usize] = 1;
            r[(SEARCH_STAFF_MAXIMUMS + k) as usize] = SEARCH_ATTRIBUTE_TOP;
        }
        r
    }

    #[cfg(feature = "clz")] // (its options are of that screen)
    #[test]
    fn what_is_asked_lives_in_the_bytes_of_the_staff() {
        const KEYS: [&str; 5] = ["search_age_range", "search_value_range", "search_foot", "search_hidden", "search_hidden_abilities"];
        KEYS.iter().for_each(|key| set_option(key, 1));
        let (mut r, clean) = (record(), record());
        let at = r.as_mut_ptr() as u32;
        let mut asked = Asked { age: [19, 25], value: [11, 0], foot: 3, ..Asked::default() };
        asked.hidden[12] = 15;
        unsafe {
            assert_eq!((Asked::read(at), asks(at)), (Asked::default(), false));
            asked.write(at);
            assert_eq!((Asked::read(at), asks(at)), (asked, true));
            // nothing outside the ranges of the staff, whose counters (they say whether they count) stay 0
            let own = SEARCH_STAFF_MINIMUMS + 1..=SEARCH_STAFF_MAXIMUMS + SEARCH_STAFF_ATTRIBUTES;
            assert!(r.iter().zip(&clean).enumerate().all(|(k, (a, b))| a == b || own.contains(&(k as u32))));
            assert_eq!([r[SEARCH_STAFF_RANGES_SET as usize], r[SEARCH_STAFF_RANGES_SHOWN as usize]], [0, 0]);
            // an option that is off does not filter
            set_option("search_age_range", 0);
            assert_eq!(Asked::read(at).age, [0, 0]);
            set_option("search_hidden_abilities", 0);
            let mut both = asked;
            both.hidden[0] = 120;
            assert_eq!((both.in_force().hidden[0], both.in_force().hidden[12]), (0, 15));
            Asked::default().write(at);
            assert_eq!(r, clean, "with nothing asked the record is the game's");
            // a search for staff keeps its own ranges through a "Clear" of the page they are not on
            write_u8(at + SEARCH_STAFF_MINIMUMS + 3, 15);
            let staff = r.clone();
            clear(at, 1, || ());
            assert_eq!(r, staff);
        }
        KEYS.iter().for_each(|key| set_option(key, 0));
    }

    #[test]
    fn the_buttons_of_the_ages() {
        let go = |mut a: Asked, clicks: &[(u32, u32)]| {
            for (what, op) in clicks {
                a = clicked(a, (*what as u32) << 8 | op).unwrap_or(a);
            }
            a.age
        };
        let any = Asked::default();
        assert_eq!(go(any, &[(0, DOWN)]), [0, 0]);
        assert_eq!(go(any, &[(0, UP), (0, UP)]), [15, 0]);
        assert_eq!(go(any, &[(0, UP), (0, DOWN)]), [0, 0]);
        assert_eq!(go(any, &[(1, UP)]), [0, 0]);
        assert_eq!(go(any, &[(1, DOWN), (1, DOWN)]), [0, 44]);
        assert_eq!(go(any, &[(1, DOWN), (1, UP)]), [0, 0]);
        // from does not pass to, nor to from
        let one = Asked { age: [20, 20], ..any };
        assert_eq!([go(one, &[(0, UP)]), go(one, &[(1, DOWN)]), go(one, &[(0, DOWN)])], [[20, 20], [20, 20], [19, 20]]);
        assert_eq!(go(any, &[(0, NEXT), (0, NEXT)]), [21, 0]);
        assert_eq!(go(Asked { age: [33, 0], ..any }, &[(0, NEXT)]), [0, 0]);
        // the ends stay where they are
        assert_eq!([go(Asked { age: [45, 0], ..any }, &[(0, UP)]), go(Asked { age: [0, 14], ..any }, &[(1, DOWN)])], [[45, 0], [0, 14]]);
        assert!(within(19, [19, 25]) && within(25, [19, 25]) && !within(26, [19, 25]) && within(99, [19, 0]) && !within(26, [0, 25]) && within(3, [0, 0]));
    }

    #[test]
    fn the_buttons_of_the_values() {
        let click = |a: Asked, what: u32, op: u32| clicked(a, (what as u32) << 8 | op).unwrap_or(a).value;
        let any = Asked::default();
        assert_eq!([click(any, 2, UP), click(any, 3, DOWN), click(any, 2, DOWN), click(any, 3, UP)], [[1, 0], [0, 32], [0, 0], [0, 0]]);
        assert_eq!(click(Asked { value: [5, 5], ..any }, 2, UP), [5, 5]);
        assert_eq!(click(Asked { value: [0, 1], ..any }, 3, DOWN), [0, 1]);
        assert!(VALUES.windows(2).all(|w| w[0] < w[1]) && value_of(200) == 200_000_000);
    }

    #[test]
    fn the_hidden_attributes() {
        let click = |v: u8, k: u32, op: u32| {
            let mut a = Asked::default();
            a.hidden[k as usize] = v;
            clicked(a, ((FIRST_HIDDEN + k) as u32) << 8 | op).unwrap_or(a).hidden[k as usize]
        };
        assert_eq!([click(0, 0, SWITCH), click(100, 0, SWITCH), click(100, 0, UP), click(200, 0, UP), click(10, 0, DOWN), click(180, 1, NEXT), click(0, 1, UP)], [100, 0, 110, 200, 0, 0, 10]);
        assert_eq!([click(0, 4, SWITCH), click(0, 4, UP), click(2, 4, DOWN), click(20, 4, UP), click(15, 4, NEXT), click(20, 4, NEXT)], [10, 2, 0, 20, 20, 0]);
        // of the bad ones, the most he may have
        let dirty = BAD[0];
        assert_eq!([click(0, dirty, DOWN), click(19, dirty, UP), click(1, dirty, DOWN), click(0, dirty, UP), click(0, dirty, NEXT), click(15, dirty, NEXT)], [19, 0, 1, 0, 5, 0]);
        assert!(hidden_fits(dirty, 8, 8) && !hidden_fits(dirty, 8, 9) && hidden_fits(4, 8, 8) && !hidden_fits(4, 8, 7) && hidden_fits(4, 0, 1));
        let names = BAD.map(|k| from_bytes(opt_interface::hidden_name(k - 2, Lang::En)));
        assert_eq!(names, ["Dirtiness", "Injury Prone"]);
    }

    #[test]
    fn feet_and_bands() {
        assert_eq!([foot_of(20, 5), foot_of(20, 13), foot_of(15, 14), foot_of(14, 20), foot_of(5, 5)], [1, 1, 3, 2, 2]);
        // one who asks for the left takes who plays with either; one who asks for either, him alone
        let fits = |asked: u8, foot: u8| asked & foot == asked;
        assert_eq!([(1, 1), (1, 3), (1, 2), (2, 3), (3, 3), (3, 1)].map(|(a, f)| fits(a, f)), [true, true, false, true, true, false]);
        assert!((0..=60i8).all(|age| BANDS.iter().filter(|(from, to)| (*from..=*to).contains(&age)).count() == 1), "each age in one band");
    }
}
