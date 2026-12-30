//! Options group: Start and database (NickPatcher list rows 1, 2, 4-15, 92 and 93): start year, names, league swaps,
//! loading, ages, AI tactics, the Euro fixes that go with the year change.
//! Every option is off by default; each NickPatcher patch is an option of its own (docs/OPTIONS.md,
//! docs/OPTIONS.md).
use super::*;

pub(crate) static OPTIONS: &[GameOption] = &[
    GameOption { key: "start_year", label: "Start year", choices: START_YEARS },
    GameOption { key: "force_load_all_players", label: "Load all players", choices: OFF_ON },
    GameOption { key: "ai_tactics", label: "AI tactics pack", choices: AI_TACTICS_PACKS },
    GameOption { key: "ignore_player_histories", label: "Skip player histories", choices: OFF_ON },
    GameOption { key: "allow_young_and_old", label: "Staff ages 20 to 90", choices: OFF_ON },
    GameOption { key: "allow_very_young", label: "Very young players", choices: OFF_ON },
    GameOption { key: "b_teams_50", label: "B teams: 50 players", choices: OFF_ON },
    GameOption { key: "first_name_only", label: "Manager: first name only", choices: OFF_ON },
    GameOption { key: "yugoslavia_to_serbia", label: "Yugoslavia to Serbia", choices: OFF_ON },
    GameOption { key: "euro_fix", label: "Euro fix (Tapani)", choices: OFF_ON },
    GameOption { key: "move_euro_quals", label: "Move Euro qualifiers", choices: OFF_ON },
    GameOption { key: "ni_to_austria", label: "N. Ireland to Austria", choices: OFF_ON },
    GameOption { key: "china_for_korea", label: "Swap S.Korea for China", choices: OFF_ON },
    GameOption { key: "transfer_windows", label: "Transfer windows update", choices: OFF_ON },
    GameOption { key: "update_names", label: "Update names", choices: OFF_ON },
    GameOption { key: "welsh_nl_north", label: "Welsh prem: NL North", choices: OFF_ON },
    GameOption { key: "welsh_nl_south", label: "Welsh prem: NL South", choices: OFF_ON },
];

/// The start years of `start_year`: value 0 is the original (2001), value k the year 1949 + k (the patcher's 1950..2100).
const START_YEARS: &[&str] = &[
    "Off", "1950", "1951", "1952", "1953", "1954", "1955", "1956", "1957", "1958", "1959", "1960", "1961", "1962",
    "1963", "1964", "1965", "1966", "1967", "1968", "1969", "1970", "1971", "1972", "1973", "1974", "1975", "1976",
    "1977", "1978", "1979", "1980", "1981", "1982", "1983", "1984", "1985", "1986", "1987", "1988", "1989", "1990",
    "1991", "1992", "1993", "1994", "1995", "1996", "1997", "1998", "1999", "2000", "2001", "2002", "2003", "2004",
    "2005", "2006", "2007", "2008", "2009", "2010", "2011", "2012", "2013", "2014", "2015", "2016", "2017", "2018",
    "2019", "2020", "2021", "2022", "2023", "2024", "2025", "2026", "2027", "2028", "2029", "2030", "2031", "2032",
    "2033", "2034", "2035", "2036", "2037", "2038", "2039", "2040", "2041", "2042", "2043", "2044", "2045", "2046",
    "2047", "2048", "2049", "2050", "2051", "2052", "2053", "2054", "2055", "2056", "2057", "2058", "2059", "2060",
    "2061", "2062", "2063", "2064", "2065", "2066", "2067", "2068", "2069", "2070", "2071", "2072", "2073", "2074",
    "2075", "2076", "2077", "2078", "2079", "2080", "2081", "2082", "2083", "2084", "2085", "2086", "2087", "2088",
    "2089", "2090", "2091", "2092", "2093", "2094", "2095", "2096", "2097", "2098", "2099", "2100",
];

/// The packs of NickPatcher's AITactics.zip, in its order; value k reads the formation files from the folder
/// `ai_tactics\<pack>` next to the exe (the patcher copies them into Data).
pub(crate) const AI_TACTICS_PACKS: &[&str] = &["Off", "2020 March Data Update Tactics", "2023 Data Update April Tactics", "Aeelon - AI Lite", "Dagi7 AI-Tactics Pack", "info0 - Harder AI Tactics", "Original 3.9.68 Tactics", "samsami - Strongest AI Tactics v2"];

/// The game's start year: 2001 (the original) with `start_year` off.
pub(crate) fn start_year() -> u16 {
    match option_value!("start_year") {
        0 => 2001,
        v => 1949 + v as u16,
    }
}

/// `start_year` on: the year the patcher's YearChanger writes at `site` (the start year + `delta`), else `original`.
/// The first use of each site goes to the log.
pub(crate) fn year_or(site: &'static str, original: u16, delta: i16) -> u16 {
    if !option_on!("start_year") {
        return original;
    }
    let y = (start_year() as i16 + delta) as u16;
    if first_time(site) {
        linha(&format!("option start_year: {} uses {} (the original {})", site, y, original));
    }
    y
}

/// A year of birth the game makes up (1940 to 1965 for who is not a player), with the ages it gives whatever the start year:
/// `start_year` on, as long before it as before 2001. The patcher leaves these years as they are, and in a career that starts
/// in 2026 the coaches the game makes up are 61 to 86 years old.
pub(crate) fn birth_year(site: &'static str, original: u16) -> u16 {
    year_or(site, original, original as i16 - 2001)
}

/// True the first time it is called with `tag` (the log lines of the options).
pub(crate) fn first_time(tag: &'static str) -> bool {
    static SEEN: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if seen.contains(&tag) {
        return false;
    }
    seen.push(tag);
    true
}

/// `year_or` only for a start year before 2001 (the patcher's "Special 5", its old method for going back in time).
pub(crate) fn before_2001_year_or(site: &'static str, original: u16, delta: i16) -> u16 {
    if option_on!("start_year") && start_year() < 2001 {
        year_or(site, original, delta)
    } else {
        original
    }
}

/// The start years for which the patcher applies `fixworldcuppre2000` (1991 and 1994 to 1996).
pub(crate) fn world_cup_pre_2000() -> bool {
    option_on!("start_year") && matches!(start_year(), 1991 | 1994..=1996)
}

/// The year of the 1 January that `database_is_staff_foreign` compares Portuguese contracts with (0x53dae2): 1998 in
/// the original; the start year − 2 before 2001 ("Special 3 from 00/01 code"); 1992 with `fixworldcuppre2000`, which
/// writes only the low byte (0xc8) over the start year − 2.
pub(crate) fn foreign_contract_year() -> u16 {
    if world_cup_pre_2000() {
        let y = (start_year() - 2) & 0xff00 | 0xc8;
        if first_time("database_is_staff_foreign fixworldcuppre2000") {
            linha(&format!("option start_year: database_is_staff_foreign uses {} (fixworldcuppre2000)", y));
        }
        return y;
    }
    before_2001_year_or("database_is_staff_foreign", 0x7ce, -2)
}

/// The shift of the database's dates: the start year − 2001 (0 off). The patcher's datecalcpatch reads it from the exe
/// (the start year written at 0x81b93d) and adds it to the years it loads; it writes no file. The patcher's old method
/// for years before 2001 rewrites the Data files instead; here the in-memory one serves every year (docs/improvements).
pub(crate) fn year_shift(site: &'static str) -> i16 {
    if !option_on!("start_year") {
        return 0;
    }
    // before 2001 the old method (`UpdatePlayerConfig`) moves only the FUTURE_TRANSFER and LOAN years
    if start_year() < 2001 && matches!(site, "player_setup ban" | "player_setup retirement") {
        return 0;
    }
    let shift = start_year() as i16 - 2001;
    if shift != 0 && first_time(site) {
        linha(&format!("option start_year: {} shifted by {} years", site, shift));
    }
    shift
}

/// datecalcpatch (its code at 0x9662b4, called instead of the staff read at 0x52c2b0, and at 0x52c61f): in a new game,
/// after the database is read, the years of every person (birth date +0x12, year of birth +0x18, national contract end
/// +0x33, club contract start +0x40 and end +0x48; only those from 1901 on) and of every staff history row (+8) move by
/// the shift. The days and leap flags stay. Before 2001 the patcher's old method (`UpdateStaff`, which rewrites
/// staff.dat) also moves the national contract start (+0x2b): without it the national contract would end before it
/// starts. With the 3.9.68 database (version 1 people) `load_database` calls this after the people's conversion before
/// 2001, as the old method rewrites staff.dat whatever its version (docs/OPTIONS.md).
pub(crate) unsafe fn shift_database_years() {
    let shift = year_shift("the people's and staff history's years");
    if shift == 0 {
        return;
    }
    let fields: &[u32] = if start_year() < 2001 { &[0x12, 0x18, 0x2b, 0x33, 0x40, 0x48] } else { &[0x12, 0x18, 0x33, 0x40, 0x48] };
    for k in 0..read_i32(G_STAFF_COUNT).max(0) as u32 {
        let p = read_usize(G_STAFF_TABLE) + k * staff::SIZE;
        for &field in fields {
            let y = read_i16(p + field);
            if y >= 1901 {
                write_i16(p + field, y.wrapping_add(shift));
            }
        }
    }
    for k in 0..read_i32(G_STAFF_HISTORY_COUNT).max(0) as u32 {
        let r = read_usize(G_STAFF_HISTORY_TABLE) + k * 0x11 + 8;
        write_i16(r, read_i16(r).wrapping_add(shift));
    }
}

/// comphistory_datecalcpatch (0x539ae9, `database_prune_comp_history_table`): the competition history's years (+8) move
/// by the shift, the national teams' rows at the end (`G_NATION_COMP_HISTORY_COUNT`) by the shift + 1, as the patcher's
/// old method writes nation_comp_history.dat.
pub(crate) unsafe fn shift_comp_history_years() {
    let shift = year_shift("the competition history's years");
    if shift == 0 {
        return;
    }
    let total = read_i32(G_CLUB_COMP_HISTORY_COUNT).max(0);
    let clubs = total - read_i32(G_NATION_COMP_HISTORY_COUNT);
    for k in 0..total {
        let r = read_usize(G_CLUB_COMP_HISTORY_TABLE) + k as u32 * 0x1a + 8;
        write_i16(r, read_i16(r).wrapping_add(if k < clubs { shift } else { shift + 1 }));
    }
}

/// The host table's nation keys (`HostCountry::init_default_table`, 0x5f9970) with `start_year` on: Yugoslavia's
/// European Championship bid becomes Poland (0x5f9dad, every year, "like the Tapani patch does"); from 1993 to 1995
/// Portugal's bid at +0x140 becomes England (0x5f9cb4).
pub(crate) fn host_nation_key(offset: u16, key: u32) -> u32 {
    if !option_on!("start_year") {
        return key;
    }
    if offset == 0x1ae && key == KEY_NATION_YUGOSLAVIA {
        if first_time("host table Yugoslavia") {
            linha("option start_year: the Euro host bid of Yugoslavia is Poland (0x5f9dad)");
        }
        return KEY_NATION_POLAND;
    }
    if offset == 0x140 && key == KEY_NATION_PORTUGAL && (1993..=1995).contains(&start_year()) {
        if first_time("host table Portugal") {
            linha("option start_year: the Euro host bid of Portugal is England (0x5f9cb4)");
        }
        return KEY_NATION_ENGLAND;
    }
    key
}

/// Before 2001: the World Cup's first decision year and first edition (0x5f99a1 and 0x5f99bc, 1997 and 1998 in the
/// original): the first edition after the start year, from 1930 every 4 years, − 5 and − 4.
pub(crate) fn world_cup_host_years() -> Option<(u16, u16)> {
    if !option_on!("start_year") || start_year() >= 2001 {
        return None;
    }
    let y = start_year();
    let i = (1930..2000).step_by(4).find(|&i| i > y)?;
    if first_time("host table World Cup") {
        linha(&format!("option start_year: the World Cup hosts from {} (decided in {})", i - 4, i - 5));
    }
    Some((i - 5, i - 4))
}

/// The European Championship's first edition in the host table (0x5f9c0a, 2000 in the original): the start year − 7
/// when the year mod 4 is 3; before 2001 the first edition from 1960 every 4 years not before the start year, − 4
/// (written after, so it wins).
pub(crate) fn euro_host_first_year() -> Option<u16> {
    if !option_on!("start_year") {
        return None;
    }
    let y = start_year();
    let mut first = (y % 4 == 3).then(|| y - 7);
    if y < 2001 {
        if let Some(i) = (1960..2000).step_by(4).find(|&i| i >= y) {
            first = Some(i - 4);
        }
    }
    if let Some(f) = first {
        if first_time("host table Euro") {
            linha(&format!("option start_year: the European Championship hosts from {}", f));
        }
    }
    first
}

/// The year the Confederations Cup skips (0x58b387, 2001 in the original): (year + 1) − ((year − 1) mod 4).
pub(crate) fn confed_cup_skipped_year() -> Option<i16> {
    if !option_on!("start_year") {
        return None;
    }
    let y = start_year() as i32;
    let skipped = ((y + 1) - (y - 1) % 4) as i16;
    if first_time("FifaConfed") {
        linha(&format!("option start_year: the Confederations Cup skips {} (0x58b387)", skipped));
    }
    Some(skipped)
}

/// The first campaign of a World Cup qualifying section (2004 in the original): Europe (0x9182dc) and South America
/// (0x92036e) start at the start year when it is a multiple of 4; with `fixworldcuppre2000` (1991, 1994 to 1996)
/// Europe, South America and Asia (0x511cb8) start at the start year; in 1989 and 1991 at 1992, in 1993 at 1996, in
/// 1997 at 2000 (the patcher's "World Cup Fixes", written last).
pub(crate) fn wc_qualifying_first_year(site: &'static str, asia: bool) -> i16 {
    if !option_on!("start_year") {
        return 0x7d4;
    }
    let y = start_year();
    let mut first = 0x7d4;
    if !asia && y % 4 == 0 {
        first = y;
    }
    if world_cup_pre_2000() {
        first = y;
    }
    match y {
        1989 | 1991 => first = 1992,
        1993 => first = 1996,
        1997 => first = 2000,
        _ => {}
    }
    if first != 0x7d4 && first_time(site) {
        linha(&format!("option start_year: {} first campaign {} (the original 2004)", site, first));
    }
    first as i16
}

/// The real 2000-2001 campaign is not loaded with another start year (0x918473 Europe, 0x5204b8 South America: jl -> jmp).
/// The patcher does it when the year is a multiple of 4 only: from 2005, 2009... 2025 the qualifying tables of 2001 came
/// in as the current campaign, and never ended.
pub(crate) fn wc_skips_2002_campaign() -> bool {
    option_on!("start_year")
}

/// The base of the Asian section's four-year cycle (0x911c4d, 0x911c88, 0x911ca4): 2000. With `fixworldcuppre2000`
/// the YearChanger writes the start year there, but the European and South American sections keep counting from 2000
/// (0x918251, 0x9182a9, 0x9182c6): with 1991, 1994 and 1995 the Asian campaign starts a year or two before the
/// European one and its play-off reads the European play-off stage before it exists (0x91def0, a null stage: the
/// patched exe falls there too). Kept at 2000, as the patch's own bytes (0xcc: 1996) had it; with 1996 it is the same
/// cycle (docs/OPTIONS.md).
pub(crate) fn wc_asia_cycle_base() -> i32 {
    if world_cup_pre_2000() && start_year() % 4 != 0 && first_time("wc asia cycle base") {
        linha(&format!("fix option start_year: the Asian World Cup qualifying counts its cycle from 2000, not {} (as the European one)", start_year()));
    }
    0x7d0
}

/// Before 2001 (the patcher's "Special 5"): true when the start year is before 2001.
pub(crate) fn before_2001() -> bool {
    option_on!("start_year") && start_year() < 2001
}

/// The World Cup fixes of the old databases: `fixworldcuppre2000` (1991, 1994 to 1996) and the YearChanger's "World
/// Cup Fixes" (1989, 1991, 1993, 1997) write the same five jumps (0x92dfca, 0x91dbbe, 0x91f48c, 0x92eb4c, 0x92f246):
/// the 2002 World Cup's set-ups (the African qualifiers, the real draw, no seeds), the 2000-2001 European results and
/// the Oceania section's 2001 set-up are skipped.
pub(crate) fn world_cup_fixes(site: &'static str) -> bool {
    let on = world_cup_pre_2000() || (option_on!("start_year") && matches!(start_year(), 1989 | 1991 | 1993 | 1997));
    if on && first_time(site) {
        linha(&format!("option start_year: {} (the World Cup fixes of the years before 2000)", site));
    }
    on
}

/// `world_cup_pre_2000` with a line in the log the first time at `site`.
pub(crate) fn world_cup_pre_2000_at(site: &'static str) -> bool {
    let on = world_cup_pre_2000();
    if on && first_time(site) {
        linha(&format!("option start_year: {} (fixworldcuppre2000)", site));
    }
    on
}

/// `before_2001` with a line in the log the first time at `site`.
pub(crate) fn before_2001_at(site: &'static str) -> bool {
    let on = before_2001();
    if on && first_time(site) {
        linha(&format!("option start_year: {} (before 2001)", site));
    }
    on
}

/// The Euro 2000 qualifiers' saved scores the patcher changes so that England does not come twice (0x58284b,
/// 0x58284e, 0x582892, 0x582895): Yugoslavia 1 v Republic of Ireland 0 (18 October 1998, months from 0) becomes 0-10
/// and Malta 0 v Yugoslavia 3 (10 January 1999) 10-0; from 1993 to 1995 and with `fixworldcuppre2000`.
pub(crate) fn euro_2000_score(stage: i8, day: u8, month: u8, year: u16, goals: (u8, u8)) -> (u8, u8) {
    if !(world_cup_pre_2000() || (option_on!("start_year") && (1993..=1995).contains(&start_year()))) || stage != 6 {
        return goals;
    }
    let changed = match (day, month, year, goals) {
        (18, 10, 1998, (1, 0)) => (0, 10),
        (10, 1, 1999, (0, 3)) => (10, 0),
        _ => return goals,
    };
    if first_time(if year == 1998 { "euro 2000 score 1998" } else { "euro 2000 score 1999" }) {
        linha(&format!("option start_year: the Euro 2000 qualifier of {}/{}/{} is {}-{}", day, month, year, changed.0, changed.1));
    }
    changed
}

/// "Move Euro Quals" (the patcher's secret Ctrl+Shift+L): the Euro 2000 qualifiers' years 1998 and 1999 (every push
/// from 0x57fa60 to 0x582eed and the range of `add_historic_fixture`, 0x582f4a and 0x582f54) become the start year − 2
/// and − 1 (the start year: 2001 with `start_year` off).
pub(crate) fn euro_qualifier_year(year: u16) -> u16 {
    if !option_on!("move_euro_quals") || !(1998..=1999).contains(&year) {
        return year;
    }
    let moved = start_year() - 2001 + year + 1;
    if first_time(if year == 1998 { "move_euro_quals 1998" } else { "move_euro_quals 1999" }) {
        linha(&format!("option move_euro_quals: {} is {}", year, moved));
    }
    moved
}

/// Tapani's Euro fix (`tapanieurofix`, with `tapanispacemaker`): its own option (the patcher's secret Ctrl+Shift+K) and
/// part of the year change before 2001.
pub(crate) fn euro_fix_applies() -> bool {
    option_on!("euro_fix") || before_2001()
}

/// tapanieurofix (0x57c699: `EuroChamp::update_for_date` calls 0x602c6a before `EuroChamp::seed_teams`; its code in the
/// space `tapanispacemaker` frees in `set_key_ids`, 0x602ad0..0x602c86): the finals always get 16 nations. The entrant
/// book (6-byte entries, the team in the first dword): an entry whose team comes again later is emptied (its dword);
/// the entries from the count to 16 are emptied; each empty one of the 16 gets a random European nation's main
/// national team not yet in the book, the nation drawn with a weight by its reputation (`euro_fix_weight`); the count
/// becomes 16 (and `seed_teams` reads the capacity, 16, at 0x57c724, 0x57c9a9 and 0x57c9d7).
///
/// `min_reputation` (0 for tapanieurofix): the packs' copies of the fix (2020 "International Tournament Hosts Update",
/// 7000; 2023 "Tapani_Euro_Patch", 6000: the jump at 0x602c42 to 0x602cd8) also draw again a nation whose reputation
/// (+0x8e) is below it. Guard of ours: when no European nation of that reputation is left to fill an empty place (the
/// 3.9.68 database has 12 European nations of 7000 and 17 of 6000), the floor is dropped for that place, where the
/// patch's loop would never end.
pub(crate) unsafe fn tapani_euro_fix(champ: League, min_reputation: u16) {
    let book = champ.entrant_book();
    if book == 0 {
        return;
    }
    let team = |k: u32| read_u32(book + 6 * k);
    let count = champ.entrant_count() as u16 as u32;
    for k in 0..count.saturating_sub(1) {
        if (k + 1..count).any(|j| team(j) == team(k)) {
            write_u32(book + 6 * k, 0);
        }
    }
    for k in count.min(16)..16 {
        write_u32(book + 6 * k, 0);
        write_u16(book + 6 * k + 4, 0);
    }
    let mut added = 0;
    for k in 0..16 {
        if team(k) != 0 {
            continue;
        }
        let european = |nation: u32| {
            let continent = read_usize(nation + nation::CONTINENT);
            continent != 0 && read_u32(continent) == read_u32(KEY_CONTINENT_EUROPE)
        };
        let reputation = |nation: u32| read_u16(nation + 0x8e);
        let (table, n) = (read_usize(G_NATION_TABLE), read_i32(G_NATION_COUNT).max(0) as u32);
        let floor = if min_reputation > 0 && !(0..n).map(|j| table + j * nation::SIZE).any(|x| european(x) && reputation(x) >= min_reputation
            && !(0..16).any(|j| team(j) == exe::database_get_national_team(x) as u32)) {
            fixed!("option euro fix reputation floor", "no European nation of reputation {} left: the floor is dropped", min_reputation);
            0
        } else {
            min_reputation
        };
        loop {
            let nation = euro_fix_random_nation();
            if !european(nation) || reputation(nation) < floor {
                continue;
            }
            let national = exe::database_get_national_team(nation) as u32;
            if (0..16).any(|j| team(j) == national) {
                continue;
            }
            write_u32(book + 6 * k, national);
            added += 1;
            break;
        }
    }
    champ.set_entrant_count(16);
    if added > 0 || count != 16 {
        fixed!("option euro_fix", "the Euro finals had {} entrants: {} drawn, 16 now", count, added);
    }
}

/// tapanieurofix's draw of a nation (0x602b42): `utils_random`(the sum of every nation's weight), then the first nation
/// whose running sum passes it.
unsafe fn euro_fix_random_nation() -> u32 {
    let (table, count) = (read_usize(G_NATION_TABLE), read_i32(G_NATION_COUNT).max(0) as u32);
    let weight = |k: u32| euro_fix_weight(read_u16(table + k * nation::SIZE + 0x8e));
    let total: i32 = (0..count).map(weight).sum();
    let r = exe::utils_random(total);
    let mut sum = 0;
    for k in 0..count {
        sum += weight(k);
        if sum > r {
            return table + k * nation::SIZE;
        }
    }
    table + (count - 1) * nation::SIZE
}

/// tapanieurofix's weight of a nation by its reputation `rep` (+0x8e; 0x602afc, 0x602ad0, 0x6021ed): x = 3 × rep, the
/// table 0, 1, 3, 5, 10, 12, 14, 15 (0 below, 15 above) × 16 at x / 4096 and the next point, linearly interpolated
/// (in 1/1024 steps), + 1.
fn euro_fix_weight(rep: u16) -> i32 {
    const TABLE: [i32; 8] = [0, 1, 3, 5, 10, 12, 14, 15];
    let point = |i: i32| if (0..=7).contains(&i) { TABLE[i as u32 as usize] } else if i < 0 { 0 } else { 15 };
    let x = 3 * rep as i32;
    let i = x >> 12;
    let (x0, x1) = (i << 12, (i + 1) << 12);
    let (y0, y1) = (point(i) << 4, point(i + 1) << 4);
    let interpolated = ((((y1 - y0) << 10) as i64 * (x - x0) as i64 / (x1 - x0) as i64) as i32 >> 10) + y0;
    interpolated + 1
}

#[cfg(test)]
mod tests {
    use super::central_discipline::tests::{jump, run_at};
    use super::*;
    use std::collections::BTreeMap;
    use std::sync::Mutex;

    /// The temporary folder: each file and what it has.
    static FOLDER: Mutex<BTreeMap<Vec<u8>, &str>> = Mutex::new(BTreeMap::new());

    unsafe extern "C" fn in_the_folder(_folder: u32, name: u32) -> u32 {
        name
    }

    unsafe extern "C" fn is_there(path: u32) -> i32 {
        FOLDER.lock().unwrap().contains_key(&c_string_bytes(path)) as i32
    }

    unsafe extern "C" fn remove(path: u32) -> i32 {
        FOLDER.lock().unwrap().remove(&c_string_bytes(path)).map_or(-1, |_| 0)
    }

    unsafe extern "C" fn rename(old: u32, new: u32) -> i32 {
        let (mut folder, new) = (FOLDER.lock().unwrap(), c_string_bytes(new));
        if folder.contains_key(&new) {
            return -1;
        }
        folder.remove(&c_string_bytes(old)).map_or(-1, |what| folder.insert(new, what).map_or(0, |_| -1))
    }

    #[test]
    fn a_career_saved_and_loaded_twice_keeps_its_last_results() {
        run_at("motor::options::opt_start::tests::saved_and_loaded_twice", &[0x900000], "names");
    }

    #[test]
    #[ignore = "runs in the process that `run_at` prepares"]
    fn saved_and_loaded_twice() {
        let Ok(part) = std::env::var("HUB_PART") else { return };
        let (own, shown) = (b"Junior Cup_552.tmp".to_vec(), b"Copa J\xfanior_552.tmp".to_vec());
        let is = |file: &Vec<u8>, what: &'static str| assert_eq!(*FOLDER.lock().unwrap(), BTreeMap::from([(file.clone(), what)]));
        unsafe {
            jump(FN_UTILS_BUILD_FILE_PATH, in_the_folder as *const ());
            jump(FN_UTILS_FILE_EXISTS, is_there as *const ());
            jump(FN_CRT_REMOVE, remove as *const ());
            jump(FN_CRT_RENAME, rename as *const ());
            let record = Vec::leak(vec![0u8; CLUB_COMP_SIZE as usize]).as_mut_ptr() as u32;
            write_usize(G_CLUB_COMP_TABLE, record);
            write_i32(G_CLUB_COMP_COUNT, 1);
            write_i32(record, 552);
            copy_text((record + competition::NAME) as *mut u8, c"Junior Cup".as_ptr() as *const u8);
            write_name(record + competition::NAME, b"Copa J\xfanior\0", 0);
            for what in ["first", "second"] {
                FOLDER.lock().unwrap().insert(own.clone(), what); // the save writes it under the name of its database
                leave_the_comp_files_of_the_load();
                is(&own, what);
                comp_files_to_names_in_memory();
                is(&shown, what);
            }
            FOLDER.lock().unwrap().insert(own.clone(), "third"); // a save with both, as they were made before
            comp_files_to_names_in_memory();
            is(&shown, "third");
            leave_the_comp_files_of_the_load(); // and one with the other alone
            comp_files_to_names_in_memory();
            is(&shown, "third");
        }
        println!("{}: done", part);
    }

    #[test]
    fn euro_fix_weight_follows_the_table() {
        assert_eq!(euro_fix_weight(0), 1);
        assert_eq!(euro_fix_weight(4096 / 3 + 1), (1 << 4) + 1); // x = 4098: just past the second point
        assert_eq!(euro_fix_weight(10000), (15 << 4) + 1); // x = 30000: past the last point
        assert!(euro_fix_weight(9000) > euro_fix_weight(1000));
    }
}

/// Writes `bytes` over the exe's own data at `address` (the page made writable for it: in the DLL the original's
/// .rdata is read-only). Shared with the packs' data (`opt_packs_s1234::DATA`).
pub(crate) unsafe fn write_exe_data(address: u32, bytes: &[u8]) {
    let mut old = 0u32;
    crate::win::VirtualProtect(address as *mut core::ffi::c_void, bytes.len(), crate::win::PAGE_EXECUTE_READWRITE, &mut old);
    core::ptr::copy_nonoverlapping(bytes.as_ptr(), address as *mut u8, bytes.len());
    crate::win::VirtualProtect(address as *mut core::ffi::c_void, bytes.len(), old, &mut old);
}

/// Yugoslavia_To_Serbia (MiscPatches): the exe's names of the Yugoslavia key, "Yugoslavia" (0x9b12a4, the key nation
/// table) and "YUGOSLAVIA" (0x9d8940, the fixed keys), become "Serbia" and "SERBIA", and the nation called "Yugoslavia"
/// loses its continent (the patch's CHANGENATIONCONTINENT "Yugoslavia" "", which the patcher writes into nation.dat).
/// Run in `load_database` before `set_key_ids`. The patch is for databases with a "Serbia": without one the patched exe
/// does not find the key ("Unable to find the ... index") and stops, and Yugoslavia, out of Europe, leaves euro.cfg's
/// "*Yugoslavia" without a nation (`apply_euro_cfg_order` then spins forever). Here, without a "Serbia", the whole
/// patch is left out (a line in the log), as the packs' other changes that the database lacks (the 2023 to 2026 packs
/// carry this option); off or left out, the key's names are the 3.9.68's.
pub(crate) unsafe fn yugoslavia_to_serbia() {
    let nations = || (0..read_i32(G_NATION_COUNT).max(0) as u32).map(|k| read_usize(G_NATION_TABLE) + k * nation::SIZE);
    let on = option_on!("yugoslavia_to_serbia");
    if !on || !nations().any(|n| c_string_bytes(n + 4) == b"Serbia") {
        if c_string_bytes(0x9b12a4) != b"Yugoslavia" {
            write_exe_data(0x9b12a4, b"Yugoslavia");
            write_exe_data(0x9d8940, b"YUGOSLAVIA");
        }
        if on && first_time("yugoslavia_to_serbia left out") {
            linha("option yugoslavia_to_serbia: left out: the database has no nation called Serbia");
        }
        return;
    }
    write_exe_data(0x9b12a4, b"Serbia\0\0\0\0");
    write_exe_data(0x9d8940, b"SERBIA\0\0\0\0");
    for k in 0..read_i32(G_NATION_COUNT).max(0) as u32 {
        let n = read_usize(G_NATION_TABLE) + k * nation::SIZE;
        if c_string_bytes(n + 4) == b"Yugoslavia" {
            write_usize(n + nation::CONTINENT, 0);
            if first_time("yugoslavia_to_serbia continent") {
                linha(&format!("option yugoslavia_to_serbia: nation {} (Yugoslavia) without a continent", read_i32(n)));
            }
        }
    }
}

/// The formation file `file` (a name in the exe, e.g. "442_v1.pct") of the AI tactics pack chosen in `ai_tactics`:
/// `ai_tactics\<pack>\<file>` next to the exe when it exists (the patcher copies the pack from its AITactics.zip into
/// Data; here the Data folder is not touched: the pack is unpacked there by the player). None: the game's own file.
pub(crate) unsafe fn ai_tactics_file(file: u32) -> Option<Vec<u8>> {
    let pack = opt_difficulty::tactics_pack();
    if pack == 0 {
        return None;
    }
    let mut exe = [0u8; 520];
    let n = crate::win::GetModuleFileNameA(core::ptr::null_mut(), exe.as_mut_ptr(), exe.len() as u32) as u32;
    let mut path = std::path::PathBuf::from(String::from_utf8_lossy(&exe[..n as usize]).into_owned());
    path.set_file_name("ai_tactics");
    path.push(AI_TACTICS_PACKS[pack as usize]);
    path.push(String::from_utf8_lossy(&c_string_bytes(file)).into_owned());
    if !path.is_file() {
        if first_time("ai_tactics missing") {
            linha(&format!("option ai_tactics: {} not found, the game's own files are used", path.display()));
        }
        return None;
    }
    if first_time("ai_tactics pack") {
        linha(&format!("option ai_tactics: the formations come from {}", path.parent().map_or(String::new(), |p| p.display().to_string())));
    }
    let mut bytes = path.to_string_lossy().into_owned().into_bytes();
    bytes.push(0);
    Some(bytes)
}

// ---------- hodgy "Replace Northern Ireland With Austria" (`ni_to_austria`) and `chinapatch` (`china_for_korea`) ----------
// Both patches change, at given sites, the load of a fixed key into another key or into a fixed database row number
// (`mov eax, [key]` -> `mov eax, row`). Here a site passes its key through `ni` or `korea`, which give back the address of
// the other key or of a cell holding the row: the routine reads it as it reads a key. Only the patched sites call them.

/// The database rows the two patches write as fixed numbers (club_comp.dat of 3.9.68: 0xf5 Austrian Premier Division,
/// 0xf6 First Division, 0xf8 Lower Division, 0xf9 Austrian FA Cup; 0xc2 Chinese First Division A, 0xd4 Chinese FA Cup,
/// 0xd5 Chinese FA Super Cup).
static ROWS: [u32; 7] = [0xf5, 0xf6, 0xf8, 0xf9, 0xc2, 0xd4, 0xd5];

/// The address of a cell holding database row `id` (one of `ROWS`), read like a key.
pub(crate) fn row(id: u32) -> u32 {
    let k = ROWS.iter().position(|&r| r == id).unwrap_or_else(|| panic!("no row cell {:#x}", id));
    &ROWS[k] as *const u32 as u32
}

/// `ni_to_austria` (hodgy's "Replace Northern Ireland With Austria", MiscPatches): at the 63 sites the patch changes,
/// Northern Ireland's key reads Austria's (0x9cf3e4 -> 0x9cf228) and the Northern Irish Premier, First and Lower
/// Divisions and Irish Cup read the rows 0xf5, 0xf6, 0xf8 and 0xf9 (the Austrian ones). Other keys pass unchanged.
pub(crate) fn ni(key: u32) -> u32 {
    if !option_on!("ni_to_austria") {
        return key;
    }
    let (to, what) = match key {
        KEY_NATION_NORTHERN_IRELAND => (KEY_NATION_AUSTRIA, "Northern Ireland is Austria"),
        KEY_CLUB_COMP_NORTHERN_IRELAND_PREMIER_DIVISION => (row(0xf5), "the Premier Division is row 0xf5 (Austrian Premier Division)"),
        KEY_CLUB_COMP_NORTHERN_IRELAND_FIRST_DIVISION => (row(0xf6), "the First Division is row 0xf6 (Austrian First Division)"),
        KEY_CLUB_COMP_NORTHERN_IRELAND_LOWER_DIVISION => (row(0xf8), "the Lower Division is row 0xf8 (Austrian Lower Division)"),
        KEY_CLUB_COMP_NORTHERN_IRISH_CUP => (row(0xf9), "the Irish Cup is row 0xf9 (Austrian FA Cup)"),
        _ => return key,
    };
    if first_time(what) {
        linha(&format!("option ni_to_austria: {}", what));
    }
    to
}

/// `china_for_korea` (`chinapatch`): at the sites the patch changes, South Korea's key reads China's
/// (0x9cf484 -> 0x9cf298), the Korean League the row 0xc2 (Chinese First Division A), the Korean FA Cup the row 0xd4
/// (Chinese FA Cup) and the Korean Super Cup the row 0xd5 (Chinese FA Super Cup). Other keys pass unchanged.
pub(crate) fn korea(key: u32) -> u32 {
    if !option_on!("china_for_korea") {
        return key;
    }
    let (to, what) = match key {
        KEY_NATION_SOUTH_KOREA => (KEY_NATION_CHINA, "South Korea is China"),
        KEY_CLUB_COMP_KOREAN_LEAGUE => (row(0xc2), "the Korean League is row 0xc2 (Chinese First Division A)"),
        KEY_CLUB_COMP_KOREAN_FA_CUP => (row(0xd4), "the Korean FA Cup is row 0xd4 (Chinese FA Cup)"),
        KEY_CLUB_COMP_KOREAN_SUPER_CUP => (row(0xd5), "the Korean Super Cup is row 0xd5 (Chinese FA Super Cup)"),
        _ => return key,
    };
    if first_time(what) {
        linha(&format!("option china_for_korea: {}", what));
    }
    to
}

/// A nation key at a site both patches change (the award gate, the discipline rule sets, the hall of fame, the key
/// nation table, the transfer rules, the ruling bodies).
pub(crate) fn nation(key: u32) -> u32 {
    korea(ni(key))
}

// ---------- `transferwindowpatch` (`transfer_windows`, the transfer half of "Update names + transfer windows") ----------

/// The patch at  changes something: the option is on (the first time of each site goes to the log).
pub(crate) fn transfer_windows_at(site: &'static str) -> bool {
    // Packs: Saturn v1 "Transfer Windows" is this patch's bytes but three (`transfer_windows`).
    let on = option_on!("transfer_windows") || opt_packs::pack_on(opt_packs::S1);
    if on && first_time(site) {
        linha(&format!("option transfer_windows: {}", site));
    }
    on
}

/// The windows of each rules class, read from the 3.9.68 exe and from the patched one by running the constructors
/// (or `init_transfer_windows`) of both: (the original table, the patched window count, the patched table). The
/// tables begin with the rules id, which is how a table is found (Denmark and Sweden get Northern Ireland's and
/// Norway's classes, `transfer_rules_constructor`).
static TRANSFER_WINDOW_TABLES: &[(&[[u8; 6]], u8, &[[u8; 6]])] = &[
    // argentina
    (&[[0x01, 0x00, 0x00, 0x18, 0x06, 0x01], [0x01, 0x00, 0x03, 0x06, 0x07, 0x00], [0x01, 0x01, 0x00, 0x0e, 0x0b, 0x01], [0x01, 0x01, 0x03, 0x04, 0x02, 0x00]],
     2, &[[0x01, 0x00, 0xff, 0x13, 0x05, 0x01], [0x01, 0x00, 0xff, 0x0a, 0x08, 0x00], [0x01, 0x01, 0xff, 0x19, 0x00, 0x01], [0x01, 0x01, 0xff, 0x18, 0x01, 0x00]]),
    // australia
    (&[[0x02, 0x00, 0x06, 0x0b, 0x05, 0x01], [0x02, 0x00, 0xff, 0x11, 0x03, 0x00]],
     2, &[[0x02, 0x00, 0xff, 0x1c, 0x06, 0x01], [0x02, 0x00, 0xff, 0x13, 0x09, 0x00], [0x02, 0x01, 0xff, 0x04, 0x00, 0x01], [0x02, 0x01, 0xff, 0x01, 0x01, 0x00]]),
    // belgium
    (&[[0x03, 0x00, 0xff, 0x01, 0x05, 0x01], [0x03, 0x00, 0xff, 0x1e, 0x05, 0x00], [0x03, 0x01, 0xff, 0x01, 0x05, 0x01], [0x03, 0x01, 0xff, 0x1f, 0x0b, 0x00], [0x03, 0x02, 0xff, 0x01, 0x05, 0x01], [0x03, 0x02, 0xff, 0x1f, 0x02, 0x00]],
     2, &[[0x03, 0x00, 0xff, 0x01, 0x06, 0x01], [0x03, 0x00, 0xff, 0x01, 0x08, 0x00], [0x03, 0x01, 0xff, 0x01, 0x00, 0x01], [0x03, 0x01, 0xff, 0x01, 0x01, 0x00]]),
    // brazil
    (&[[0x04, 0x00, 0x03, 0x0b, 0x0b, 0x01], [0x04, 0x00, 0x05, 0x08, 0x0a, 0x00]],
     2, &[[0x04, 0x00, 0xff, 0x1c, 0x00, 0x01], [0x04, 0x00, 0xff, 0x14, 0x03, 0x00], [0x04, 0x01, 0xff, 0x14, 0x05, 0x01], [0x04, 0x01, 0xff, 0x13, 0x06, 0x00]]),
    // croatia
    (&[[0x05, 0x00, 0xff, 0x01, 0x05, 0x01], [0x05, 0x00, 0xff, 0x1e, 0x02, 0x00]],
     2, &[[0x05, 0x00, 0xff, 0x01, 0x06, 0x01], [0x05, 0x00, 0xff, 0x01, 0x08, 0x00], [0x05, 0x01, 0xff, 0x12, 0x00, 0x01], [0x05, 0x01, 0xff, 0x0f, 0x01, 0x00]]),
    // england
    (&[[0x07, 0x00, 0x01, 0x02, 0x05, 0x01], [0x07, 0x00, 0x04, 0x1a, 0x02, 0x00]],
     2, &[[0x07, 0x00, 0xff, 0x01, 0x06, 0x01], [0x07, 0x00, 0xff, 0x01, 0x08, 0x00], [0x07, 0x01, 0xff, 0x01, 0x00, 0x01], [0x07, 0x01, 0xff, 0x01, 0x01, 0x00]]),
    // finland
    (&[[0x08, 0x00, 0xff, 0x10, 0x0a, 0x01], [0x08, 0x00, 0xff, 0x0f, 0x07, 0x00]],
     2, &[[0x08, 0x00, 0xff, 0x0c, 0x01, 0x01], [0x08, 0x00, 0xff, 0x05, 0x04, 0x00], [0x08, 0x01, 0xff, 0x05, 0x07, 0x01], [0x08, 0x01, 0xff, 0x02, 0x08, 0x00]]),
    // france
    (&[[0x09, 0x00, 0x06, 0x1e, 0x04, 0x01], [0x09, 0x00, 0x03, 0x1f, 0x07, 0x00], [0x09, 0x01, 0x04, 0x01, 0x08, 0x01], [0x09, 0x01, 0x04, 0x14, 0x0b, 0x00], [0x09, 0x02, 0x05, 0x15, 0x0b, 0x01], [0x09, 0x02, 0x04, 0x0a, 0x00, 0x00]],
     3, &[[0x09, 0x00, 0xff, 0x01, 0x06, 0x01], [0x09, 0x00, 0xff, 0x01, 0x08, 0x00], [0x09, 0x01, 0xff, 0x01, 0x08, 0x01], [0x09, 0x01, 0xff, 0x1f, 0x0b, 0x00], [0x09, 0x02, 0xff, 0x01, 0x00, 0x01], [0x09, 0x02, 0xff, 0x01, 0x01, 0x00]]),
    // germany
    (&[[0x0a, 0x00, 0xff, 0x01, 0x06, 0x01], [0x0a, 0x00, 0xff, 0x0f, 0x07, 0x00], [0x0a, 0x01, 0xff, 0x01, 0x06, 0x01], [0x0a, 0x01, 0xff, 0x0f, 0x00, 0x00]],
     2, &[[0x0a, 0x00, 0xff, 0x01, 0x06, 0x01], [0x0a, 0x00, 0xff, 0x01, 0x08, 0x00], [0x0a, 0x01, 0xff, 0x01, 0x00, 0x01], [0x0a, 0x01, 0xff, 0x01, 0x01, 0x00]]),
    // greece
    (&[[0x0b, 0x00, 0x00, 0x16, 0x04, 0x01], [0x0b, 0x00, 0x06, 0x1d, 0x07, 0x00], [0x0b, 0x01, 0xff, 0x01, 0x00, 0x01], [0x0b, 0x01, 0xff, 0x14, 0x00, 0x00]],
     2, &[[0x0b, 0x00, 0xff, 0x01, 0x06, 0x01], [0x0b, 0x00, 0xff, 0x01, 0x08, 0x00], [0x0b, 0x01, 0xff, 0x01, 0x00, 0x01], [0x0b, 0x01, 0xff, 0x01, 0x01, 0x00]]),
    // holland
    (&[[0x0c, 0x00, 0x06, 0x08, 0x05, 0x01], [0x0c, 0x00, 0x05, 0x04, 0x03, 0x00]],
     2, &[[0x0c, 0x00, 0xff, 0x01, 0x06, 0x01], [0x0c, 0x00, 0xff, 0x01, 0x08, 0x00], [0x0c, 0x01, 0xff, 0x01, 0x00, 0x01], [0x0c, 0x01, 0xff, 0x01, 0x01, 0x00]]),
    // ireland
    (&[[0x0d, 0x00, 0xff, 0x0a, 0x04, 0x01], [0x0d, 0x00, 0xff, 0x1f, 0x00, 0x00]],
     2, &[[0x0d, 0x00, 0xff, 0x01, 0x0b, 0x01], [0x0d, 0x00, 0xff, 0x16, 0x01, 0x00], [0x0d, 0x01, 0xff, 0x01, 0x06, 0x01], [0x0d, 0x01, 0xff, 0x1f, 0x06, 0x00]]),
    // italy
    (&[[0x0e, 0x00, 0xff, 0x01, 0x06, 0x01], [0x0e, 0x00, 0x04, 0x1b, 0x09, 0x00], [0x0e, 0x01, 0xff, 0x02, 0x00, 0x01], [0x0e, 0x01, 0xff, 0x1f, 0x00, 0x00], [0x0e, 0x02, 0xff, 0x01, 0x06, 0x01], [0x0e, 0x02, 0xff, 0x1e, 0x03, 0x00]],
     3, &[[0x0e, 0x00, 0xff, 0x01, 0x06, 0x01], [0x0e, 0x00, 0xff, 0x01, 0x08, 0x00], [0x0e, 0x01, 0xff, 0x01, 0x00, 0x01], [0x0e, 0x01, 0xff, 0x1f, 0x00, 0x00], [0x0e, 0x02, 0xff, 0x01, 0x06, 0x01], [0x0e, 0x02, 0xff, 0x1f, 0x02, 0x00]]),
    // japan
    (&[[0x0f, 0x00, 0x06, 0x0c, 0x0b, 0x01], [0x0f, 0x00, 0xff, 0x04, 0x04, 0x00], [0x0f, 0x01, 0x06, 0x1e, 0x04, 0x01], [0x0f, 0x01, 0xff, 0x1d, 0x09, 0x00]],
     2, &[[0x0f, 0x00, 0xff, 0x09, 0x00, 0x01], [0x0f, 0x00, 0xff, 0x01, 0x03, 0x00], [0x0f, 0x01, 0xff, 0x1b, 0x05, 0x01], [0x0f, 0x01, 0xff, 0x1b, 0x06, 0x00]]),
    // korea
    (&[[0x1b, 0x00, 0x00, 0x19, 0x0a, 0x01], [0x1b, 0x00, 0xff, 0x19, 0x06, 0x00]],
     2, &[[0x1b, 0x00, 0xff, 0x05, 0x00, 0x01], [0x1b, 0x00, 0xff, 0x1c, 0x02, 0x00], [0x1b, 0x01, 0xff, 0x1e, 0x05, 0x01], [0x1b, 0x01, 0xff, 0x1d, 0x06, 0x00]]),
    // nireland
    (&[[0x10, 0x00, 0x06, 0x06, 0x04, 0x01], [0x10, 0x00, 0xff, 0x14, 0x02, 0x00]],
     2, &[[0x10, 0x00, 0xff, 0x01, 0x06, 0x01], [0x10, 0x00, 0xff, 0x01, 0x08, 0x00], [0x10, 0x01, 0xff, 0x01, 0x00, 0x01], [0x10, 0x01, 0xff, 0x01, 0x01, 0x00]]),
    // norway
    (&[[0x11, 0x00, 0xff, 0x01, 0x08, 0x01], [0x11, 0x00, 0xff, 0x1f, 0x07, 0x00]],
     2, &[[0x11, 0x00, 0xff, 0x08, 0x00, 0x01], [0x11, 0x00, 0xff, 0x1f, 0x02, 0x00], [0x11, 0x01, 0xff, 0x16, 0x06, 0x01], [0x11, 0x01, 0xff, 0x12, 0x07, 0x00]]),
    // poland
    (&[[0x12, 0x00, 0xff, 0x01, 0x06, 0x01], [0x12, 0x00, 0xff, 0x14, 0x01, 0x00]],
     2, &[[0x12, 0x00, 0xff, 0x01, 0x06, 0x01], [0x12, 0x00, 0xff, 0x01, 0x08, 0x00], [0x12, 0x01, 0xff, 0x01, 0x01, 0x01], [0x12, 0x01, 0xff, 0x01, 0x02, 0x00]]),
    // portugal
    (&[[0x13, 0x00, 0xff, 0x01, 0x05, 0x01], [0x13, 0x00, 0xff, 0x01, 0x08, 0x00], [0x13, 0x01, 0xff, 0x0f, 0x0b, 0x01], [0x13, 0x01, 0xff, 0x0f, 0x00, 0x00]],
     2, &[[0x13, 0x00, 0xff, 0x01, 0x06, 0x01], [0x13, 0x00, 0xff, 0x01, 0x08, 0x00], [0x13, 0x01, 0xff, 0x01, 0x00, 0x01], [0x13, 0x01, 0xff, 0x01, 0x01, 0x00]]),
    // russia
    (&[[0x14, 0x00, 0xff, 0x0f, 0x0b, 0x01], [0x14, 0x00, 0x04, 0x18, 0x02, 0x00], [0x14, 0x01, 0x02, 0x1c, 0x05, 0x01], [0x14, 0x01, 0xff, 0x04, 0x07, 0x00]],
     2, &[[0x14, 0x00, 0xff, 0x09, 0x05, 0x01], [0x14, 0x00, 0xff, 0x01, 0x08, 0x00], [0x14, 0x01, 0xff, 0x1b, 0x00, 0x01], [0x14, 0x01, 0xff, 0x1a, 0x01, 0x00]]),
    // scotland
    (&[[0x15, 0x00, 0x06, 0x1e, 0x04, 0x01], [0x15, 0x00, 0x04, 0x1e, 0x02, 0x00]],
     2, &[[0x15, 0x00, 0xff, 0x01, 0x06, 0x01], [0x15, 0x00, 0xff, 0x01, 0x08, 0x00], [0x15, 0x01, 0xff, 0x01, 0x00, 0x01], [0x15, 0x01, 0xff, 0x01, 0x01, 0x00]]),
    // spain
    (&[[0x16, 0x00, 0x03, 0x11, 0x05, 0x01], [0x16, 0x00, 0x04, 0x14, 0x07, 0x00], [0x16, 0x01, 0xff, 0x0f, 0x0b, 0x01], [0x16, 0x01, 0xff, 0x1f, 0x00, 0x00]],
     2, &[[0x16, 0x00, 0xff, 0x01, 0x06, 0x01], [0x16, 0x00, 0xff, 0x01, 0x08, 0x00], [0x16, 0x01, 0xff, 0x01, 0x00, 0x01], [0x16, 0x01, 0xff, 0x01, 0x01, 0x00]]),
    // turkey
    (&[[0x18, 0x00, 0xff, 0x01, 0x05, 0x01], [0x18, 0x00, 0xff, 0x1f, 0x00, 0x00]],
     2, &[[0x18, 0x00, 0xff, 0x01, 0x06, 0x01], [0x18, 0x00, 0xff, 0x01, 0x08, 0x00], [0x18, 0x01, 0xff, 0x01, 0x00, 0x01], [0x18, 0x01, 0xff, 0x01, 0x01, 0x00]]),
    // usa
    (&[[0x19, 0x00, 0x03, 0x07, 0x00, 0x01], [0x19, 0x00, 0xff, 0x0f, 0x07, 0x00]],
     2, &[[0x19, 0x00, 0xff, 0x12, 0x01, 0x01], [0x19, 0x00, 0xff, 0x0b, 0x04, 0x00], [0x19, 0x01, 0xff, 0x04, 0x06, 0x01], [0x19, 0x01, 0xff, 0x03, 0x07, 0x00]]),
    // wales
    (&[[0x1a, 0x00, 0x00, 0x07, 0x04, 0x01], [0x1a, 0x00, 0xff, 0x14, 0x02, 0x00]],
     2, &[[0x1a, 0x00, 0xff, 0x01, 0x06, 0x01], [0x1a, 0x00, 0xff, 0x01, 0x08, 0x00], [0x1a, 0x01, 0xff, 0x01, 0x00, 0x01], [0x1a, 0x01, 0xff, 0x01, 0x01, 0x00]]),
];

/// The windows `set_transfer_windows` writes with `transfer_windows` on: the patched table of the rules id (the first
/// byte), byte by byte where the patch changes the original (a byte an earlier option changed and the patch leaves
/// stays, as when the patch is applied after it); with `china_for_korea` the South Korean table is China's (the
/// chinapatch is applied after this one and rewrites the whole block). None: the table as given.
pub(crate) fn transfer_windows(count: u8, t: &[[u8; 6]]) -> Option<(u8, Vec<[u8; 6]>)> {
    let id = t.first()?[0];
    let option = option_on!("transfer_windows");
    let saturn = opt_packs::pack_on(opt_packs::S1);
    if !(option || saturn) || (id == 0x1b && option_on!("china_for_korea")) {
        return None;
    }
    let &(orig, n, patched) = TRANSFER_WINDOW_TABLES.iter().find(|e| e.0[0][0] == id)?;
    let mut patched = patched.to_vec();
    // Packs: Saturn v1 "Transfer Windows" differs from transferwindowpatch in three bytes: Italy's winter window closes
    // on 1 February (was 31 January) and Portugal's summer one on 22 September (was 1 September). The option's value
    // wins when both are on.
    if saturn && !option {
        for (rid, k, b, v) in [(0x0e, 3, 3, 1), (0x0e, 3, 4, 1), (0x13, 1, 3, 0x16)] {
            if rid == id {
                patched[k][b] = v;
            }
        }
    }
    // Packs: Saturn v3 "Transfer windows edit" (written over v1's code: only with it or with transferwindowpatch): the
    // windows close on 31 August and 31 January, with some opening dates moved; the bytes it writes over v1's.
    if opt_packs::pack_on(opt_packs::S3) {
        for &(rid, k, v) in opt_packs::SATURN_V3_WINDOW_EDIT.iter().filter(|e| e.0 == id) {
            if let Some(r) = patched.get_mut(k as usize) {
                *r = v;
            }
        }
        fixed!("option pack Transfer windows edit", "rules {:#x}: the windows close on 31 August and 31 January", id);
    }
    // Packs: Saturn v7 "English transfer window update" (written over v1's code, and v3's at 0x579c14): England's
    // summer window opens on 1 June (month 5, was 6) and closes on day 17 moved to weekday 3 (0x579c13..14; the month
    // stays v3's August, or v1's September without v3).
    if id == 7 && opt_packs::pack_on(opt_packs::S7) {
        patched[0][4] = 5;
        patched[1][2] = 3;
        patched[1][3] = 0x11;
        fixed!("option pack English transfer window update", "England: the summer window from 1 June to day 17 of month {} (weekday 3)", patched[1][4]);
    }
    // The option is applied after the earlier ones (a byte an earlier option changed and the patch leaves stays); the
    // Saturn folder before the later Saturn patches (a byte they changed stays): France's two windows (v6), Italy's
    // 18 January (v7). The count the same way: the patch's when it changes it, else the caller's.
    let later = saturn && !option;
    let orig_n = (orig.len() / 2) as u8;
    let n = if n != orig_n && !(later && count != orig_n) { n } else { count };
    let rows = (0..2 * n as u32).filter_map(|k| {
        let p = patched.get(k as usize).or(t.get(k as usize))?;
        let mut r = *p;
        if let (Some(o), Some(cur)) = (orig.get(k as usize), t.get(k as usize)) {
            for b in 0..6 {
                if (!later && p[b] == o[b]) || (later && cur[b] != o[b]) {
                    r[b] = cur[b];
                }
            }
        }
        Some(r)
    }).collect();
    if first_time("transfer windows table") {
        linha(if option { "option transfer_windows: the transfer windows of transferwindowpatch" } else { "fix option pack Transfer Windows: the transfer windows of Saturn v1" });
    }
    Some((n, rows))
}

/// The rules constructor of setup_transfer_rules' slot with `transfer_windows` on (0x8d2892, 0x8d2d05): Denmark gets
/// Northern Ireland's (0x7936d0) and Sweden Norway's (0x7944f0).
pub(crate) fn transfer_rules_constructor(constructor: u32) -> u32 {
    match constructor {
        // Packs: Saturn v8 "Danish transfer window" / "Swedish transfer window" rewrite these calls after v1 (not after
        // the option, whose value wins).
        0x555460 if (option_on!("transfer_windows") || !opt_packs::pack_on(opt_packs::S8)) && transfer_windows_at("Denmark's rules are Northern Ireland's class") => 0x7936d0,
        0x893d80 if (option_on!("transfer_windows") || !opt_packs::pack_on(opt_packs::S8)) && transfer_windows_at("Sweden's rules are Norway's class") => 0x7944f0,
        c => c,
    }
}

#[cfg(test)]
mod transfer_window_tests {
    use super::*;

    #[test]
    fn every_table_has_its_id_and_full_windows() {
        for &(orig, n, patched) in TRANSFER_WINDOW_TABLES {
            assert_eq!(patched.len(), (2 * n as u32) as usize);
            assert!(patched.iter().all(|r| r[0] == orig[0][0]));
        }
        assert_eq!(TRANSFER_WINDOW_TABLES.len(), 25);
    }
}

// ---------- NamePatcher ("Update names", `update_names`; also China's names with `china_for_korea`) ----------
// The patcher rewrites names in club_comp.dat, nation_comp.dat, staff_comp.dat, nation.dat, nat_club.dat, euro.cfg and
// eng.lng, and points the exe's pushes of the old names at new strings. Here nothing is written to a file: the same
// replacements are made on the tables in memory, byte for byte as the patcher makes them in the files (each table is
// laid out as its file), right after the keys are matched (`set_key_ids` keeps finding the old names, which is what
// the patched exe's renamed key strings achieve), again after eng.lng is copied over the tables, and on the eng.lng
// name tables. Before the database goes into a save the old names are put back, so the save still opens in 3.9.68.

/// The file a rename is made in.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum NameFile {
    ClubComp,
    NationComp,
    StaffComp,
}

/// One rename of the patcher: a competition (`PatchClubComp`, `PatchNationComp`: the name's first occurrence, then the
/// short name's next occurrence after it, then the acronym 79 bytes after the name) or an award (`PatchStaffAward`:
/// every occurrence of the name).
pub(crate) struct Rename {
    file: NameFile,
    old: &'static [u8],
    new: &'static [u8],
    short: Option<(&'static [u8], &'static [u8])>,
    acronym: Option<&'static [u8]>,
    ignore_case: bool,
}

const fn comp(file: NameFile, old: &'static [u8], new: &'static [u8], short: Option<(&'static [u8], &'static [u8])>, acronym: Option<&'static [u8]>, ignore_case: bool) -> Rename {
    Rename { file, old, new, short, acronym, ignore_case }
}

const fn award(old: &'static [u8], new: &'static [u8], ignore_case: bool) -> Rename {
    Rename { file: NameFile::StaffComp, old, new, short: None, acronym: None, ignore_case }
}

/// NamePatcher.RunPatch's renames, in its order (tools/nomes_namepatcher.py reads them from
/// NamePatcher.cs).
static NAME_PATCH: &[Rename] = &[
    comp(NameFile::NationComp, b"European Football Championship", b"UEFA European Championship", None, None, false),
    comp(NameFile::NationComp, b"European Championship Qualifying", b"UEFA European Championship Qualifying", Some((b"Euro Ch'ship Quals", b"European Championship Qlf")), None, false),
    comp(NameFile::NationComp, b"Copa America", b"Copa Am\xe9rica", Some((b"Copa America", b"Copa Am\xe9rica")), None, false),
    comp(NameFile::NationComp, b"Oceania Nations Cup", b"OFC Nations Cup", Some((b"OFC Nations Cup", b"OFC Nations Cup")), None, false),
    comp(NameFile::NationComp, b"Asian Cup", b"AFC Asian Cup", Some((b"Asian Cup", b"Asian Cup")), None, false),
    comp(NameFile::NationComp, b"Confederations Cup", b"FIFA Confederations Cup", Some((b"Confederations Cup", b"Confederations Cup")), None, false),
    comp(NameFile::ClubComp, b"Asian Club Championship", b"AFC Champions League", Some((b"Club Championship", b"Champions League")), None, false),
    comp(NameFile::ClubComp, b"CONCACAF Champions Cup", b"CONCACAF Champions League", Some((b"Champions Cup", b"Champions League")), None, false),
    comp(NameFile::ClubComp, b"European Champions Cup", b"UEFA Champions League", Some((b"Champions Cup", b"Champions League")), None, false),
    comp(NameFile::ClubComp, b"European Super Cup", b"UEFA Super Cup", Some((b"Super Cup", b"Super Cup")), None, false),
    comp(NameFile::ClubComp, b"FIFA Club World Championship", b"FIFA Club World Cup", Some((b"World Championship", b"Club World Cup")), None, false),
    comp(NameFile::ClubComp, b"Inter-American Cup", b"Copa Interamericana", Some((b"Inter-American Cup", b"Copa Interamericana")), None, false),
    comp(NameFile::ClubComp, b"Inter-Toto Cup", b"UEFA Europa League Qualifying", Some((b"Inter-Toto Cup", b"Europa League Qualifying")), None, false),
    comp(NameFile::ClubComp, b"Oceania Champions Cup", b"OFC Champions League", Some((b"OFC Champions Cup", b"Champions League")), None, false),
    comp(NameFile::ClubComp, b"South American Copa Libertadores", b"Copa Libertadores de Am\xe9rica", Some((b"Copa Libertadores", b"Copa Libertadores")), None, false),
    comp(NameFile::ClubComp, b"South American Copa Mercosur", b"Copa Sudamericana", Some((b"Copa Mercosur", b"Copa Sudamericana")), None, false),
    comp(NameFile::ClubComp, b"UEFA Cup", b"UEFA Europa League", Some((b"UEFA Cup", b"Europa League")), None, false),
    comp(NameFile::ClubComp, b"African Champions League", b"CAF Champions League", Some((b"African Champions League", b"CAF Champions League")), None, false),
    comp(NameFile::ClubComp, b"African Super Cup", b"CAF Super Cup", Some((b"African Super Cup", b"CAF Super Cup")), None, false),
    comp(NameFile::ClubComp, b"Arab Club Champions Cup", b"Arab World Club Cup", Some((b"Arab Champions Cup", b"Arab World Club Cup")), None, false),
    comp(NameFile::ClubComp, b"CONCACAF Cup Winners Cup", b"Cup Winners Cup", Some((b"Cup Winners Cup", b"Cup Winners Cup")), None, false),
    comp(NameFile::ClubComp, b"European Cup Winners Cup", b"Cup Winners' Cup", Some((b"Cup Winners Cup", b"Cup Winners' Cup")), None, false),
    comp(NameFile::ClubComp, b"Gulf Club Champions Cup", b"GCC Champions League", Some((b"Gulf Club Champions Cup", b"GCC Champions League")), None, false),
    comp(NameFile::ClubComp, b"South American CONMEBOL Cup", b"Copa CONMEBOL", Some((b"CONMEBOL Cup", b"Copa CONMEBOL")), None, false),
    comp(NameFile::ClubComp, b"South American Recopa", b"Recopa Sudamericana", Some((b"Recopa", b"Recopa Sudamericana")), None, false),
    comp(NameFile::ClubComp, b"South American Super Cup", b"Supercopa Libertadores", Some((b"Super Cup", b"Supercopa Libertadores")), None, false),
    comp(NameFile::ClubComp, b"American Major League", b"Major League Soccer", Some((b"Major League", b"Major League Soccer")), Some(b"MLS"), false),
    comp(NameFile::ClubComp, b"American A-League", b"American USL Championship", Some((b"A-League", b"USL Championship")), Some(b"CH"), false),
    comp(NameFile::ClubComp, b"American D3-Pro League", b"American USL League One", Some((b"D3-Pro League", b"USL League 1")), Some(b"L1"), false),
    comp(NameFile::ClubComp, b"American MLS All-Stars", b"MLS All-Stars", Some((b"MLS All - Stars", b"MLS All-Stars")), Some(b"MLS"), false),
    comp(NameFile::ClubComp, b"US Open Cup", b"Lamar Hunt U.S. Open Cup", Some((b"Open Cup", b"U.S. Open Cup")), None, false),
    comp(NameFile::ClubComp, b"Argentine Premier Division", b"Argentine Primera Divisi\xf3n", Some((b"Premier Division", b"Primera Divisi\xf3n")), Some(b"D1"), false),
    comp(NameFile::ClubComp, b"Argentine Second Division", b"Argentine Primera Nacional", Some((b"Second Division", b"Primera Nacional")), Some(b"D1N"), false),
    comp(NameFile::ClubComp, b"Argentine Third Division", b"Argentine Third Division", Some((b"Third Division", b"Torneo Federal A")), Some(b"D3A"), false),
    comp(NameFile::ClubComp, b"Argentine Metropolitan Zone", b"Copa Argentina", Some((b"Metropolitan Zone", b"Copa Argentina")), Some(b"CA"), false),
    comp(NameFile::ClubComp, b"Argentine Interior Zone", b"Argentine Interior Zone", Some((b"Interior Zone", b"Primera C")), Some(b"D4"), false),
    comp(NameFile::ClubComp, b"Australian National Soccer League", b"Australian A-League", Some((b"National Soccer League", b"A-League")), Some(b"A-L"), false),
    comp(NameFile::ClubComp, b"New South Wales State League", b"New South Wales State League", Some((b"NSW Winter League", b"NPL Northern NSW")), Some(b"NSW"), false),
    comp(NameFile::ClubComp, b"New South Wales Super League", b"New South Wales Super League", Some((b"NSW Super League", b"NPL NSW")), Some(b"NSW"), false),
    comp(NameFile::ClubComp, b"Queensland Premier League", b"Queensland Premier League", Some((b"Qld Premier League", b"NPL Queensland")), Some(b"QNS"), false),
    comp(NameFile::ClubComp, b"South Australian Premier League", b"South Australian Premier League", Some((b"SA Premier League", b"NPL South Australia")), Some(b"STH"), false),
    comp(NameFile::ClubComp, b"South Australian State League", b"South Australian State League", Some((b"SA State League", b"NPL ACT")), Some(b"ACT"), false),
    comp(NameFile::ClubComp, b"Victorian Premier League", b"Victorian Premier League", Some((b"Vic Premier League", b"NPL Victoria")), Some(b"VIC"), false),
    comp(NameFile::ClubComp, b"Victorian State League", b"Victorian State League", Some((b"Vic State League", b"NPL Northern Australia")), Some(b"NTH"), false),
    comp(NameFile::ClubComp, b"Western Australian Premier League", b"Western Australian Premier League", Some((b"WA Premier League", b"NPL Western Australia")), Some(b"WST"), false),
    comp(NameFile::ClubComp, b"Western Australian State League", b"Western Australian State League", Some((b"WA State League", b"NPL Tasmania")), Some(b"TAS"), false),
    comp(NameFile::ClubComp, b"Austrian Premier Division", b"Austrian Bundesliga", Some((b"Premier Division", b"Bundesliga")), Some(b"BL"), false),
    comp(NameFile::ClubComp, b"Austrian First Division", b"Austrian 2. Liga", Some((b"First Division", b"2. Liga")), Some(b"2L"), false),
    comp(NameFile::ClubComp, b"Austrian Lower Division", b"Austrian Regionalliga", Some((b"Lower Division", b"Regionalliga")), Some(b"RL"), false),
    comp(NameFile::ClubComp, b"Austrian FA Cup", b"\xd6FB-Cup", Some((b"Austrian FA Cup", b"\xd6FB-Cup")), None, false),
    comp(NameFile::ClubComp, b"Belgian First Division", b"Belgian Pro League", Some((b"First Division", b"Pro League")), Some(b"PL"), false),
    comp(NameFile::ClubComp, b"Belgian Second Division", b"Belgian Challenger Pro League", Some((b"Second Division", b"Challenger Pro League")), Some(b"CPL"), false),
    comp(NameFile::ClubComp, b"Belgian Third Division", b"Belgian National Division 1", Some((b"Third Division", b"National 1")), Some(b"ND1"), false),
    comp(NameFile::ClubComp, b"Belgian Third Division A", b"Belgian National Division 1 A", Some((b"Third Division A", b"National 1 A")), Some(b"N1A"), false),
    comp(NameFile::ClubComp, b"Belgian Third Division B", b"Belgian National Division 1 B", Some((b"Third Division B", b"National 1 B")), Some(b"N1B"), false),
    comp(NameFile::ClubComp, b"Belgian Cup", b"Coupe de Belgique", Some((b"Belgian Cup", b"Coupe de Belgique")), None, false),
    comp(NameFile::ClubComp, b"Belgian Super Cup", b"Supercoupe de Belgique", Some((b"Super Cup", b"Supercoupe")), None, false),
    comp(NameFile::ClubComp, b"Belgian League Cup", b"Belgian League Cup", Some((b"League Cup", b"Coupe de la Ligue Pro")), None, false),
    comp(NameFile::ClubComp, b"Belgian Fourth Division A", b"Belgian Division 2 A", Some((b"Fourth Division A", b"Division 2 A")), Some(b"D2A"), false),
    comp(NameFile::ClubComp, b"Belgian Fourth Division B", b"Belgian Division 2 B", Some((b"Fourth Division B", b"Division 2 B")), Some(b"D2B"), false),
    comp(NameFile::ClubComp, b"Belgian Fourth Division C", b"Belgian Division 2 C", Some((b"Fourth Division C", b"Division 2 C")), Some(b"D2C"), false),
    comp(NameFile::ClubComp, b"Belgian Fourth Division D", b"Belgian Division 2 D", Some((b"Fourth Division D", b"Division 2 D")), Some(b"D2D"), false),
    comp(NameFile::ClubComp, b"Brazilian National First Division", b"Brazilian Campeonato S\xe9rie A", Some((b"National First Division", b"S\xe9rie A")), Some(b"A"), false),
    comp(NameFile::ClubComp, b"Brazilian National Second Division", b"Brazilian Campeonato S\xe9rie B", Some((b"National Second Division", b"S\xe9rie B")), Some(b"B"), false),
    comp(NameFile::ClubComp, b"Brazilian National Third Division", b"Brazilian Campeonato S\xe9rie C", Some((b"National Third Division", b"S\xe9rie C")), Some(b"C"), false),
    comp(NameFile::ClubComp, b"Brazilian Bahia State Championship", b"Brazilian Campeonato Baiano", Some((b"Bahia State C'ship", b"Campeonato Baiano")), Some(b"BA1"), false),
    comp(NameFile::ClubComp, b"Brazilian Central State Championship", b"Brazilian Campeonato Central", Some((b"Central State C'ship", b"Campeonato Central")), Some(b"CE"), false),
    comp(NameFile::ClubComp, b"Brazilian Ga\xfacho State Championship", b"Brazilian Campeonato Ga\xfacho", Some((b"Ga\xfacho State C'ship", b"Campeonato Ga\xfacho")), Some(b"RS"), false),
    comp(NameFile::ClubComp, b"Brazilian Goi\xe1s State Championship", b"Brazilian Campeonato Goiano", Some((b"Goi\xe1s State C'ship", b"Campeonato Goiano")), Some(b"GO"), false),
    comp(NameFile::ClubComp, b"Brazilian Minas Gerais State Championship", b"Brazilian Campeonato Mineiro", Some((b"Minas State C'ship", b"Campeonato Mineiro")), Some(b"MG"), false),
    comp(NameFile::ClubComp, b"Brazilian North State Championship", b"Brazilian Campeonato Norte", Some((b"North State C'ship", b"Campeonato Norte")), Some(b"NO"), false),
    comp(NameFile::ClubComp, b"Brazilian Northeast State Championship", b"Brazilian Campeonato Nordeste", Some((b"Northeast State C'ship", b"Campeonato Nordeste")), Some(b"NE"), false),
    comp(NameFile::ClubComp, b"Brazilian Paran\xe1 State Championship", b"Brazilian Campeonato Paranaense", Some((b"Paran\xe1 State C'ship", b"Campeonato Paranaense")), Some(b"PR"), false),
    comp(NameFile::ClubComp, b"Brazilian Pernambuco State Championship", b"Brazilian Campeonato Pernambucano", Some((b"Pernambuco State C'ship", b"Campeonato Pernambucano")), Some(b"PE"), false),
    comp(NameFile::ClubComp, b"Brazilian Rio de Janeiro State Championship", b"Brazilian Campeonato Carioca", Some((b"Rio State C'ship", b"Campeonato Carioca")), Some(b"RJ"), false),
    comp(NameFile::ClubComp, b"Brazilian Santa Catarina State Championship", b"Brazilian Campeonato Catarinense", Some((b"Sta Catarina State C'ship", b"Campeonato Catarinense")), Some(b"SC"), false),
    comp(NameFile::ClubComp, b"Brazilian S\xe3o Paulo State Championship", b"Brazilian Campeonato Paulista", Some((b"S\xe3o Paulo State C'ship", b"Campeonato Paulista")), Some(b"SP"), false),
    comp(NameFile::ClubComp, b"Brazilian Cup", b"Copa do Brasil", Some((b"Brazilian Cup", b"Copa do Brasil")), None, false),
    comp(NameFile::ClubComp, b"Brazilian Champions Cup", b"Brazilian Copa dos Campe\xf5es", Some((b"Brazilian Champions Cup", b"Copa dos Campe\xf5es")), None, false),
    comp(NameFile::ClubComp, b"Brazilian Central Regional Cup", b"Brazilian Central Regional Cup", Some((b"Central Cup", b"Copa Central")), None, false),
    comp(NameFile::ClubComp, b"Brazilian North Regional Cup", b"Brazilian North Regional Cup", Some((b"North Cup", b"Copa Verde")), None, false),
    comp(NameFile::ClubComp, b"Brazilian Northeast Regional Cup", b"Brazilian Northeast Regional Cup", Some((b"Northeast Cup", b"Copa do Nordeste")), None, false),
    comp(NameFile::ClubComp, b"Brazilian Rio-S\xe3o Paulo Tournement", b"Brazilian Rio-S\xe3o Paulo Tournement", Some((b"Rio-SP Tournement", b"Torneio Rio-S\xe3o Paulo")), None, false),
    comp(NameFile::ClubComp, b"Brazilian South-Minas Regional Cup", b"Brazilian South-Minas Regional Cup", Some((b"South-Minas Cup", b"Copa Sul-Minas")), None, false),
    comp(NameFile::ClubComp, b"Brazilian Ta\xe7a Brazil", b"Brazilian Ta\xe7a Brazil", Some((b"Ta\xe7a Brazil", b"Ta\xe7a Brasil")), None, false),
    comp(NameFile::ClubComp, b"Chinese First Division A", b"Chinese Super League", Some((b"First Division A", b"Super League")), Some(b"CSL"), false),
    comp(NameFile::ClubComp, b"Chinese First Division B", b"Chinese League One", Some((b"First Division B", b"League One")), Some(b"CL1"), false),
    comp(NameFile::ClubComp, b"Chinese Second Division", b"Chinese League Two", Some((b"Second Division", b"League Two")), Some(b"CL2"), false),
    comp(NameFile::ClubComp, b"Chinese Lower Division", b"Chinese Lower Division", Some((b"Lower Division", b"Lower Division")), Some(b"CLD"), false),
    comp(NameFile::ClubComp, b"Croatian First Division", b"Croatian HNL", Some((b"First Division", b"HNL")), Some(b"HNL"), false),
    comp(NameFile::ClubComp, b"Croatian Second Division", b"Croatian Prva NL", Some((b"Second Division", b"1. NL")), Some(b"1NL"), false),
    comp(NameFile::ClubComp, b"Croatian Second Division North", b"Croatian Prva NL North", Some((b"Second Division North", b"1. NL North")), Some(b"1LN"), false),
    comp(NameFile::ClubComp, b"Croatian Second Division South", b"Croatian Prva NL South", Some((b"Second Division South", b"1. NL South")), Some(b"1LS"), false),
    comp(NameFile::ClubComp, b"Croatian Third Division Central", b"Croatian Druga NL Central", Some((b"Croatian Third Division C", b"2. NL Central")), Some(b"2LC"), false),
    comp(NameFile::ClubComp, b"Croatian Third Division East", b"Croatian Druga NL East", Some((b"Croatian Third Division E", b"2. NL East")), Some(b"2LE"), false),
    comp(NameFile::ClubComp, b"Croatian Third Division North", b"Croatian Druga NL North", Some((b"Croatian Third Division N", b"2. NL North")), Some(b"2LN"), false),
    comp(NameFile::ClubComp, b"Croatian Third Division South", b"Croatian Druga NL South", Some((b"Croatian Third Division S", b"2. NL South")), Some(b"2LS"), false),
    comp(NameFile::ClubComp, b"Croatian Third Division West", b"Croatian Druga NL West", Some((b"Croatian Third Division W", b"2. NL West")), Some(b"2LW"), false),
    comp(NameFile::ClubComp, b"Croatian Lower Division", b"Croatian Treca NL", Some((b"Lower Division", b"3. NL")), Some(b"3NL"), false),
    comp(NameFile::ClubComp, b"Croatian Cup", b"Hrvatski Kup", Some((b"Croatian Cup", b"Hrvatski Kup")), None, false),
    comp(NameFile::ClubComp, b"Croatian Super Cup", b"Croatian Super Cup", Some((b"Super Cup", b"Superkup")), None, false),
    comp(NameFile::ClubComp, b"Czech First Division", b"Czech First League", Some((b"First Division", b"First League")), Some(b"L1"), false),
    comp(NameFile::ClubComp, b"Czech Second Division", b"Czech National Football League", Some((b"Second Division", b"National League")), Some(b"NFL"), false),
    comp(NameFile::ClubComp, b"Czech Third Division CFL", b"Bohemian Football League", Some((b"Third Division CFL", b"Bohemian League")), Some(b"BFL"), false),
    comp(NameFile::ClubComp, b"Czech Third Division MSFL", b"Moravian-Silesian Football League", Some((b"Third Division MSFL", b"Moravian-Silesian League")), Some(b"MFL"), false),
    comp(NameFile::ClubComp, b"Czech FA Cup", b"Poh\xe1r FACR", Some((b"Czech FA Cup", b"Poh\xe1r FACR")), None, false),
    comp(NameFile::ClubComp, b"Danish Premier Division", b"Danish Superliga", Some((b"Premier Division", b"Superliga")), Some(b"DSL"), false),
    comp(NameFile::ClubComp, b"Danish First Division", b"Danish 1st Division", Some((b"First Division", b"1st Division")), Some(b"D1"), false),
    comp(NameFile::ClubComp, b"Danish Second Division", b"Danish 2nd Division", Some((b"Second Division", b"2nd Division")), Some(b"D2"), false),
    comp(NameFile::ClubComp, b"Danish Kvalifikationsr\xe6kken", b"Danish 3rd Division", Some((b"Danish Kvalifikationsr\xe6kk", b"3rd Division")), Some(b"D3"), false),
    comp(NameFile::ClubComp, b"Danish Cup", b"DBU Pokalen", Some((b"Danish Cup", b"DBU Pokalen")), None, false),
    comp(NameFile::ClubComp, b"Dutch Premier Division", b"Dutch Eredivisie", Some((b"Premier Division", b"Eredivisie")), Some(b"ERE"), false),
    comp(NameFile::ClubComp, b"Dutch First Division", b"Dutch Eerste Divisie", Some((b"First Division", b"Eerste Divisie")), Some(b"ED"), false),
    comp(NameFile::ClubComp, b"Dutch Cup", b"KNVB Beker", Some((b"Dutch Cup", b"KNVB Beker")), None, false),
    comp(NameFile::ClubComp, b"Dutch Super Cup", b"Johan Cruijff Schaal", Some((b"Super Cup", b"Johan Cruijff Schaal")), None, false),
    comp(NameFile::ClubComp, b"English Premier Division", b"English Premier League", Some((b"Premier Division", b"Premier League")), Some(b"EPL"), false),
    comp(NameFile::ClubComp, b"English First Division", b"English Football League Championship", Some((b"First Division", b"Championship")), Some(b"FLC"), false),
    comp(NameFile::ClubComp, b"English Second Division", b"English Football League One", Some((b"Second Division", b"League One")), Some(b"FL1"), false),
    comp(NameFile::ClubComp, b"English Third Division", b"English Football League Two", Some((b"Third Division", b"League Two")), Some(b"FL2"), false),
    comp(NameFile::ClubComp, b"English Conference", b"English National League", Some((b"Conference", b"National League")), Some(b"ENL"), false),
    comp(NameFile::ClubComp, b"English Football EFL Cup", b"English Football League Cup", Some((b"League Cup", b"EFL Cup")), None, false),
    comp(NameFile::ClubComp, b"English Vans Trophy", b"English Football League Trophy", Some((b"Vans Trophy", b"Football League Trophy")), None, false),
    comp(NameFile::ClubComp, b"English Charity Shield", b"English FA Community Shield", Some((b"Charity Shield", b"FA Community Shield")), None, false),
    comp(NameFile::ClubComp, b"English Conference Cup", b"Conference League Cup", Some((b"Conference Cup", b"Conference League Cup")), None, false),
    award(b"English Players Player of the Year", b"English PFA Players' Player of the Year", false),
    award(b"English Players Young Player of the Year", b"English PFA Young Player of the Year", false),
    award(b"English Premier Division Team of the Week", b"English Premier League Team of the Week", false),
    award(b"English Premier Division Manager of the Month", b"English Premier League Manager of the Month", false),
    award(b"English Premier Division Player of the Month", b"English Premier League Player of the Month", false),
    award(b"English Premier Division Young Player of the Month", b"English Premier League Young Player of the Month", false),
    award(b"English Premier Division Manager of the Year", b"English Premier League Manager of the Year", false),
    award(b"English Players Premier Division Select", b"English Premier League Team of the Year", false),
    award(b"English First Division Team of the Week", b"EFL Championship Team of the Week", false),
    award(b"English First Division Manager of the Month", b"EFL Championship Manager of the Month", false),
    award(b"English First Division Player of the Month", b"EFL Championship Player of the Month", false),
    award(b"English First Division Young Player of the Month", b"EFL Championship Young Player of the Month", false),
    award(b"English First Division Manager of the Year", b"EFL Championship Manager of the Year", false),
    award(b"English Players First Division Select", b"EFL Championship Team of the Year", false),
    award(b"English Second Division Team of the Week", b"EFL One Team of the Week", false),
    award(b"English Second Division Manager of the Month", b"EFL One Manager of the Month", false),
    award(b"English Second Division Player of the Month", b"EFL One Player of the Month", false),
    award(b"English Second Division Young Player of the Month", b"EFL One Young Player of the Month", false),
    award(b"English Second Division Manager of the Year", b"EFL One Manager of the Year", false),
    award(b"English Players Second Division Select", b"EFL One Team of the Year", false),
    award(b"English Third Division Team of the Week", b"EFL Two Team of the Week", false),
    award(b"English Third Division Manager of the Month", b"EFL Two Manager of the Month", false),
    award(b"English Third Division Player of the Month", b"EFL Two Player of the Month", false),
    award(b"English Third Division Young Player of the Month", b"EFL Two Young Player of the Month", false),
    award(b"English Third Division Manager of the Year", b"EFL Two Manager of the Year", false),
    award(b"English Players Third Division Select", b"EFL Two Team of the Year", false),
    award(b"English Conference Team of the Week", b"English National League Team of the Week", false),
    award(b"English Conference Manager of the Month", b"English National League Manager of the Month", false),
    award(b"English Conference Player of the Month", b"English National League Player of the Month", false),
    award(b"English Conference Young Player of the Month", b"English National League Young Player of the Month", false),
    award(b"English Conference Manager of the Year", b"English National League Manager of the Year", false),
    award(b"English Players Conference Select", b"English National League Team of the Year", false),
    comp(NameFile::ClubComp, b"Finnish Premier Division", b"Finnish Veikkausliiga", Some((b"Premier Division", b"Veikkausliiga")), Some(b"VL"), false),
    comp(NameFile::ClubComp, b"Finnish First Division", b"Finnish Ykk\xf6sliiga", Some((b"First Division", b"Ykk\xf6sliiga")), Some(b"YL"), false),
    comp(NameFile::ClubComp, b"Finnish First Division North", b"Finnish Ykk\xf6sliiga North", Some((b"First Division North", b"Ykk\xf6sliiga North")), Some(b"YLN"), false),
    comp(NameFile::ClubComp, b"Finnish First Division South", b"Finnish Ykk\xf6sliiga South", Some((b"First Division South", b"Ykk\xf6sliiga South")), Some(b"YLS"), false),
    comp(NameFile::ClubComp, b"Finnish Second Division East", b"Finnish Ykk\xf6nen East", Some((b"Second Division East", b"Ykk\xf6nen East")), Some(b"YkE"), false),
    comp(NameFile::ClubComp, b"Finnish Second Division North", b"Finnish Ykk\xf6nen North", Some((b"Second Division North", b"Ykk\xf6nen North")), Some(b"YkN"), false),
    comp(NameFile::ClubComp, b"Finnish Second Division South", b"Finnish Ykk\xf6nen South", Some((b"Second Division South", b"Ykk\xf6nen South")), Some(b"YkN"), false),
    comp(NameFile::ClubComp, b"Finnish Second Division West", b"Finnish Ykk\xf6nen West", Some((b"Second Division West", b"Ykk\xf6nen West")), Some(b"YkS"), false),
    comp(NameFile::ClubComp, b"Finnish Lower Division", b"Finnish Kakkonen", Some((b"Lower Division", b"Kakkonen")), Some(b"Kak"), false),
    comp(NameFile::ClubComp, b"Finnish Cup", b"Suomen Cup", Some((b"Finnish Cup", b"Suomen Cup")), None, false),
    award(b"Finnish Premier Division Top Goalscorer", b"Finnish Veikkausliiga Top Goalscorer", false),
    award(b"Finnish Premier Division Player of the Month", b"Finnish Veikkausliiga Player of the Month", false),
    award(b"Finnish Premier Division Manager of the Month", b"Finnish Veikkausliiga Manager of the Month", false),
    award(b"Finnish Premier Division Team of the Year", b"Finnish Veikkausliiga Team of the Year", false),
    award(b"Finnish Premier Division Team of the Week", b"Finnish Veikkausliiga Team of the Week", false),
    award(b"Finnish First Division Top Goalscorer", b"Finnish Ykk\xf6nen Top Goalscorer", false),
    award(b"Finnish First Division Player of the Month", b"Finnish Ykk\xf6nen Player of the Month", false),
    award(b"Finnish First Division Manager of the Month", b"Finnish Ykk\xf6nen Manager of the Month", false),
    award(b"Finnish First Division Team of the Year", b"Finnish Ykk\xf6nen Team of the Year", false),
    award(b"Finnish First Division Team of the Week", b"Finnish Ykk\xf6nen Team of the Week", false),
    comp(NameFile::ClubComp, b"Scottish Premier Division", b"Scottish Premiership", Some((b"Premier Division", b"Premiership")), Some(b"PRM"), false),
    comp(NameFile::ClubComp, b"Scottish First Division", b"Scottish Championship", Some((b"First Division", b"Championship")), Some(b"C"), false),
    comp(NameFile::ClubComp, b"Scottish Second Division", b"Scottish League One", Some((b"Second Division", b"League One")), Some(b"L1"), false),
    comp(NameFile::ClubComp, b"Scottish Third Division", b"Scottish League Two", Some((b"Third Division", b"League Two")), Some(b"L2"), false),
    award(b"Scottish Player of the Year", b"PFA Scotland Players' Player of the Year", false),
    award(b"Scottish Young Player of the Year", b"PFA Scotland Young Player of the Year", false),
    award(b"Scottish Premier Division Team of the Week", b"SPFL Premiership Team of the Week", false),
    award(b"Scottish Premier Division Manager of the Month", b"SPFL Premiership Manager of the Month", false),
    award(b"Scottish Premier Division Player of the Month", b"SPFL Premiership Player of the Month", false),
    award(b"Scottish Premier Division Young Player of Month", b"SPFL Premiership Young Player of the Month", false),
    award(b"Scottish Premier Division Manager of the Year", b"SPFL Premiership Manager of the Year", false),
    award(b"Scottish Premier Division Team of the Year", b"SPFL Premiership Team of the Year", false),
    award(b"Scottish First Division Team of the Week", b"SPFL Championship Team of the Week", false),
    award(b"Scottish First Division Manager of the Month", b"SPFL Championship Manager of the Month", false),
    award(b"Scottish First Division Player of the Month", b"SPFL Championship Player of the Month", false),
    award(b"Scottish First Division Young Player of Month", b"SPFL Championship Young Player of the Month", false),
    award(b"Scottish First Division Manager of the Year", b"SPFL Championship Manager of the Year", false),
    award(b"Scottish First Division Team of the Year", b"SPFL Championship Team of the Year", false),
    award(b"Scottish Second Division Team of the Week", b"SPFL League One Team of the Week", false),
    award(b"Scottish Second Division Manager of the Month", b"SPFL League One Manager of the Month", false),
    award(b"Scottish Second Division Player of the Month", b"SPFL League One Player of the Month", false),
    award(b"Scottish Second Division Young Player of Month", b"SPFL League One Young Player of the Month", false),
    award(b"Scottish Second Division Manager of the Year", b"SPFL League One Manager of the Year", false),
    award(b"Scottish Second Division Team of the Year", b"SPFL League One Team of the Year", false),
    award(b"Scottish Third Division Team of the Week", b"SPFL League Two Team of the Week", false),
    award(b"Scottish Third Division Manager of the Month", b"SPFL League Two Manager of the Month", false),
    award(b"Scottish Third Division Player of the Month", b"SPFL League Two Player of the Month", false),
    award(b"Scottish Third Division Young Player of Month", b"SPFL League Two Young Player of the Month", false),
    award(b"Scottish Third Division Manager of the Year", b"SPFL League Two Manager of the Year", false),
    award(b"Scottish Third Division Team of the Year", b"SPFL League Two Team of the Year", false),
    comp(NameFile::ClubComp, b"Spanish First Division", b"Spanish La Liga", Some((b"First Division", b"La Liga")), Some(b"LL"), false),
    comp(NameFile::ClubComp, b"Spanish Second Division", b"Spanish La Liga 2", Some((b"Second Division", b"La Liga 2")), Some(b"LL2"), false),
    comp(NameFile::ClubComp, b"Spanish Second Division B", b"Spanish Primera Federaci\xf3n", Some((b"Second Division B", b"Primera Federaci\xf3n")), Some(b"PF"), false),
    comp(NameFile::ClubComp, b"Spanish Second Division B1", b"Spanish Primera Federaci\xf3n Group 1", Some((b"Second Division B1", b"Primera Federaci\xf3n G1")), Some(b"PF1"), false),
    comp(NameFile::ClubComp, b"Spanish Second Division B2", b"Spanish Primera Federaci\xf3n Group 2", Some((b"Second Division B2", b"Primera Federaci\xf3n G2")), Some(b"PF2"), false),
    comp(NameFile::ClubComp, b"Spanish Second Division B3", b"Spanish Primera Federaci\xf3n Group 3", Some((b"Second Division B3", b"Primera Federaci\xf3n G3")), Some(b"PF3"), false),
    comp(NameFile::ClubComp, b"Spanish Second Division B4", b"Spanish Primera Federaci\xf3n Group 4", Some((b"Second Division B4", b"Primera Federaci\xf3n G4")), Some(b"PF4"), false),
    comp(NameFile::ClubComp, b"Spanish Lower Division", b"Spanish Segunda Federaci\xf3n", Some((b"Lower Division", b"Segunda Federaci\xf3n")), Some(b"2F"), false),
    comp(NameFile::ClubComp, b"Spanish Cup", b"Spanish Copa del Rey", Some((b"Spanish Cup", b"Copa del Rey")), None, false),
    comp(NameFile::ClubComp, b"Spanish Super Cup", b"Supercopa de Espa\xf1a", Some((b"Super Cup", b"Supercopa")), None, false),
    comp(NameFile::ClubComp, b"German First Division", b"German Bundesliga", Some((b"First Division", b"Bundesliga")), Some(b"BUN"), false),
    comp(NameFile::ClubComp, b"German Second Division", b"German 2. Bundesliga", Some((b"Second Division", b"2. Bundesliga")), Some(b"2B"), false),
    comp(NameFile::ClubComp, b"German Regional", b"German 3. Liga", Some((b"Regional", b"3. Liga")), Some(b"3L"), false),
    comp(NameFile::ClubComp, b"German Regional Division East", b"German 3. Liga Osten", Some((b"Regional Division East", b"3. Liga Osten")), Some(b"3LO"), false),
    comp(NameFile::ClubComp, b"German Regional Division North", b"German 3. Liga Nord", Some((b"Regional Division North", b"3. Liga Nord")), Some(b"3LN"), false),
    comp(NameFile::ClubComp, b"German Regional Division South", b"German 3. Liga S\xfcd", Some((b"Regional Division South", b"3. Liga S\xfcd")), Some(b"3LS"), false),
    comp(NameFile::ClubComp, b"German Regional Division West/Southwest", b"German 3. Liga West", Some((b"Regional Division West", b"3. Liga West")), Some(b"3LW"), false),
    comp(NameFile::ClubComp, b"German Cup", b"German DFB-Pokal", Some((b"German Cup", b"DFB-Pokal")), None, false),
    comp(NameFile::ClubComp, b"German League Cup", b"German DFB-Ligapokal", Some((b"German League Cup", b"DFB-Ligapokal")), None, false),
    award(b"German First Division Team of the Week", b"German Bundesliga Team of the Week", false),
    award(b"German First Division Player of the Month", b"German Bundesliga Player of the Month", false),
    award(b"German First Division Manager of the Year", b"German Bundesliga Manager of the Year", false),
    award(b"German First Division Top Goalscorer", b"German Bundesliga Top Goalscorer", false),
    award(b"German Second Division Team of the Week", b"German 2. Bundesliga Team of the Week", false),
    award(b"German Second Division Player of the Month", b"German 2. Bundesliga Player of the Month", false),
    award(b"German Second Division Manager of the Year", b"German 2. Bundesliga Manager of the Year", false),
    award(b"German Second Division Top Goalscorer", b"German 2. Bundesliga Top Goalscorer", false),
    comp(NameFile::ClubComp, b"Greek National A Division", b"Greek Super League", Some((b"National A Division", b"Super League")), Some(b"GSL"), false),
    comp(NameFile::ClubComp, b"Greek National B Division", b"Greek Super League 2", Some((b"National B Division", b"Super League 2")), Some(b"GS2"), false),
    comp(NameFile::ClubComp, b"Greek Lower Division", b"Greek Gamma Ethniki", Some((b"Lower Division", b"Gamma Ethniki")), Some(b"GE"), false),
    comp(NameFile::ClubComp, b"Greek Cup", b"Kypello Elladas", Some((b"Greek Cup", b"Kypello Elladas")), None, false),
    award(b"Greek Premier Division Team of the Week", b"Greek Superleague Team of the Week", false),
    award(b"Greek Premier Division Player of the Year", b"Greek Superleague Player of the Year", false),
    award(b"Greek Premier Division Manager of the Year", b"Greek Superleague Manager of the Year", false),
    award(b"Greek Premier Division Top Goalscorer", b"Greek Superleague Top Goalscorer", false),
    award(b"Greek Second Division Team of the Week", b"Greek Football League Team of the Week", false),
    award(b"Greek Second Division Player of the Year", b"Greek Football League Player of the Year", false),
    award(b"Greek Second Division Manager of the Year", b"Greek Football League Manager of the Year", false),
    award(b"Greek Second Division Top Goalscorer", b"Greek Football League Top Goalscorer", false),
    comp(NameFile::ClubComp, b"Portuguese Premier League", b"Liga Portugal 1", Some((b"Premier League", b"Liga Portugal 1")), Some(b"LP1"), false),
    comp(NameFile::ClubComp, b"Portuguese Second League", b"Liga Portugal 2", Some((b"Second League", b"Liga Portugal 2")), Some(b"LP2"), false),
    comp(NameFile::ClubComp, b"Portuguese Second Division B", b"Liga 3", Some((b"Second Division B", b"Liga 3")), Some(b"L3"), false),
    comp(NameFile::ClubComp, b"Portuguese Second Division B Central", b"Liga 3 Central", Some((b"Second Division B Central", b"Liga 3 Central")), Some(b"L3C"), false),
    comp(NameFile::ClubComp, b"Portuguese Second Division B North", b"Liga 3 North", Some((b"Second Division B North", b"Liga 3 North")), Some(b"L3N"), false),
    comp(NameFile::ClubComp, b"Portuguese Second Division B South", b"Liga 3 South", Some((b"Second Division B South", b"Liga 3 South")), Some(b"L3S"), false),
    comp(NameFile::ClubComp, b"Portuguese Third Division", b"Campeonato de Portugal", Some((b"Third Division", b"Campeonato de Portugal")), Some(b"CdP"), false),
    comp(NameFile::ClubComp, b"Portuguese Cup", b"Ta\xe7a de Portugal", Some((b"Portuguese Cup", b"Ta\xe7a de Portugal")), None, false),
    comp(NameFile::ClubComp, b"Portuguese Super Cup", b"Superta\xe7a C\xe2ndido de Oliveira", Some((b"Super Cup", b"Superta\xe7a")), None, false),
    comp(NameFile::ClubComp, b"Northern Irish League Premier Division", b"NIFL Premiership", Some((b"Premier Division", b"Premiership")), Some(b"PRM"), true),
    comp(NameFile::ClubComp, b"Northern Irish League First Division", b"NIFL Championship", Some((b"First Division", b"Championship")), Some(b"FLC"), true),
    comp(NameFile::ClubComp, b"Northern Irish League Lower Division", b"Northern Irish League Lower Division", Some((b"Lower Division", b"Intermediate League")), Some(b"INT"), true),
    comp(NameFile::ClubComp, b"Northern Irish Cup", b"Irish Football Association Challenge Cup", Some((b"Irish Cup", b"Irish Cup")), None, true),
    comp(NameFile::ClubComp, b"Northern Irish League Cup", b"NIFL Cup", Some((b"League Cup", b"League Cup")), None, true),
    comp(NameFile::ClubComp, b"Northern Irish Charity Shield", b"NIFL Charity Shield", Some((b"Charity Shield", b"Charity Shield")), None, true),
    comp(NameFile::ClubComp, b"Irish Premier Division", b"League of Ireland Premier Division", Some((b"Premier Division", b"Premier Division")), Some(b"PRM"), false),
    comp(NameFile::ClubComp, b"Irish First Division", b"League of Ireland First Division", Some((b"First Division", b"First Division")), Some(b"D1"), false),
    comp(NameFile::ClubComp, b"Irish Leinster Senior League Premier", b"Irish Leinster Senior League Premier", Some((b"Leinster Senior Premier", b"LSL Senior Division")), Some(b"LSL"), false),
    comp(NameFile::ClubComp, b"Irish Leinster Senior League Division One", b"Irish Leinster Senior League Division One", Some((b"Leinster Division One", b"LSL Senior 1")), Some(b"LD1"), false),
    comp(NameFile::ClubComp, b"Irish Senior Challenge Cup", b"FAI Cup", Some((b"Senior Challenge Cup", b"FAI Cup")), None, false),
    comp(NameFile::ClubComp, b"Irish League Cup", b"League of Ireland Cup", Some((b"League Cup", b"League of Ireland Cup")), None, false),
    comp(NameFile::ClubComp, b"Italian Cup", b"Coppa Italia", Some((b"Italian Cup", b"Coppa Italia")), None, false),
    comp(NameFile::ClubComp, b"Italian Serie C Cup", b"Coppa Italia Serie C", Some((b"Serie C Cup", b"Coppa Italia Serie")), Some(b"C"), false),
    comp(NameFile::ClubComp, b"Italian Super Cup", b"Supercoppa Italiana", Some((b"Super Cup", b"Supercoppa")), None, false),
    comp(NameFile::ClubComp, b"Italian C1 Super Cup", b"Supercoppa Serie C", Some((b"C1 Super Cup", b"Supercoppa Serie")), Some(b"C"), false),
    award(b"Italian Serie A Manager of the Year", b"Italian Serie A Panchina d'Oro", false),
    award(b"Italian Serie A Top Goalscorer", b"Italian Serie A Capocannoniere", false),
    award(b"Italian Serie B Manager of the Year", b"Italian Serie B Panchina d'Argento", false),
    comp(NameFile::ClubComp, b"Japanese J-League 1", b"Japanese J1 League", Some((b"J-League 1", b"J1 League")), Some(b"J1"), false),
    comp(NameFile::ClubComp, b"Japanese J-League 2", b"Japanese J2 League", Some((b"J-League 2", b"J2 League")), Some(b"J2"), false),
    comp(NameFile::ClubComp, b"Japanese Administrative Division", b"Japanese J3 League", Some((b"Japanese Administrative D", b"J3 League")), Some(b"J3"), false),
    comp(NameFile::ClubComp, b"Japanese University League", b"Japanese University League", Some((b"Japanese University League", b"Football League")), Some(b"JFL"), false),
    comp(NameFile::ClubComp, b"Japanese Cup", b"Japanese J.League Cup", Some((b"Japanese Cup", b"J.League Cup")), None, false),
    comp(NameFile::ClubComp, b"Japanese Football League", b"Japanese Regional Leagues", Some((b"JFL", b"Regional Leagues")), Some(b"Reg"), false),
    comp(NameFile::ClubComp, b"Korean Amateur League", b"K League 2", Some((b"Amateur League", b"K League 2")), Some(b"KL2"), false),
    comp(NameFile::ClubComp, b"Korean League", b"K League 1", Some((b"K-League", b"K League 1")), Some(b"KL1"), false),
    comp(NameFile::ClubComp, b"Mexican First Division", b"Liga MX", Some((b"First Division", b"Liga MX")), Some(b"MX"), false),
    comp(NameFile::ClubComp, b"Mexican First Division A", b"Liga de Expansi\xf3n MX", Some((b"First Division A", b"Liga de Expansi\xf3n")), Some(b"Exp"), false),
    comp(NameFile::ClubComp, b"Mexican Second Division", b"Liga Premier de M\xe9xico", Some((b"Second Division", b"Liga Premier")), Some(b"Prm"), false),
    comp(NameFile::ClubComp, b"Norwegian Premier Division", b"Norwegian Eliteserien", Some((b"Premier Division", b"Eliteserien")), Some(b"E"), false),
    comp(NameFile::ClubComp, b"Norwegian First Division", b"Norwegian 1. Divisjon", Some((b"First Division", b"1. Divisjon")), Some(b"D1"), false),
    comp(NameFile::ClubComp, b"Norwegian Second Division Group 1", b"Norwegian 2. Divisjon Group 1", Some((b"Second Division Group 1", b"2. Divisjon Group 1")), Some(b"D2"), false),
    comp(NameFile::ClubComp, b"Norwegian Second Division Group 2", b"Norwegian 2. Divisjon Group 2", Some((b"Second Division Group 2", b"2. Divisjon Group 2")), Some(b"D2"), false),
    comp(NameFile::ClubComp, b"Norwegian Second Division Group 3", b"Norwegian 2. Divisjon Group 3", Some((b"Second Division Group 3", b"2. Divisjon Group 3")), Some(b"D2"), false),
    comp(NameFile::ClubComp, b"Norwegian Second Division Group 4", b"Norwegian 2. Divisjon Group 4", Some((b"Second Division Group 4", b"2. Divisjon Group 4")), Some(b"D2"), false),
    comp(NameFile::ClubComp, b"Norwegian Second Division Group 5", b"Norwegian 2. Divisjon Group 5", Some((b"Second Division Group 5", b"2. Divisjon Group 5")), Some(b"D2"), false),
    comp(NameFile::ClubComp, b"Norwegian Second Division Group 6", b"Norwegian 2. Divisjon Group 6", Some((b"Second Division Group 6", b"2. Divisjon Group 6")), Some(b"D2"), false),
    comp(NameFile::ClubComp, b"Norwegian Second Division Group 7", b"Norwegian 2. Divisjon Group 7", Some((b"Second Division Group 7", b"2. Divisjon Group 7")), Some(b"D2"), false),
    comp(NameFile::ClubComp, b"Norwegian Second Division Group 8", b"Norwegian 2. Divisjon Group 8", Some((b"Second Division Group 8", b"2. Divisjon Group 8")), Some(b"D2"), false),
    comp(NameFile::ClubComp, b"Norwegian Third Division", b"Norwegian 3. Divisjon", Some((b"Third Division", b"3. Divisjon")), Some(b"D3"), false),
    comp(NameFile::ClubComp, b"Norwegian Cup", b"Norwegian Cupen", Some((b"Norwegian Cup", b"Cupen")), None, false),
    comp(NameFile::ClubComp, b"Polish First Division", b"Polish Ekstraklasa", Some((b"First Division", b"Ekstraklasa")), Some(b"L1"), false),
    comp(NameFile::ClubComp, b"Polish Second Division", b"Polish I Liga", Some((b"Second Division", b"I Liga")), Some(b"LI"), false),
    comp(NameFile::ClubComp, b"Polish Lower Division", b"Polish II Liga", Some((b"Lower Division", b"II Liga")), Some(b"L2"), false),
    comp(NameFile::ClubComp, b"Polish FA Cup", b"Puchar Polski", Some((b"Polish FA Cup", b"Puchar Polski")), None, false),
    comp(NameFile::ClubComp, b"Polish League Cup", b"Puchar Ekstraklasa", Some((b"League Cup", b"Puchar Ekstraklasa")), None, false),
    comp(NameFile::ClubComp, b"Polish Super Cup", b"SuperPuchar Polski", Some((b"Super Cup", b"SuperPuchar")), None, false),
    comp(NameFile::ClubComp, b"French First Division", b"French Ligue 1", Some((b"First Division", b"Ligue 1")), Some(b"L1"), false),
    comp(NameFile::ClubComp, b"French Second Division", b"French Ligue 2", Some((b"Second Division", b"Ligue 2")), Some(b"L2"), false),
    comp(NameFile::ClubComp, b"French National", b"French Championnat National 1", Some((b"National", b"National 1")), Some(b"N1"), false),
    comp(NameFile::ClubComp, b"French Cup", b"Coupe de France", Some((b"French Cup", b"Coupe de France")), None, false),
    comp(NameFile::ClubComp, b"French League Cup", b"Coupe de la Ligue", Some((b"League Cup", b"Coupe de la Ligue")), None, false),
    comp(NameFile::ClubComp, b"French Champions Trophy", b"Troph\xe9e des Champions", Some((b"Champions Trophy", b"Troph\xe9e des Champions")), None, false),
    comp(NameFile::ClubComp, b"French CFA", b"French Championnat National 2", Some((b"CFA", b"National 2")), Some(b"N2"), false),
    comp(NameFile::ClubComp, b"French Lower Division", b"French Championnat National 3", Some((b"Lower Division", b"National 3")), Some(b"N3"), false),
    award(b"French First Division Team of the Week", b"French Ligue 1 Team of the Week", false),
    award(b"French First Division Team of the Year", b"French Ligue 1 Team of the Year", false),
    award(b"French Players First Division Player of the Year", b"French Ligue 1 Players' Player of the Year", false),
    award(b"French First Division Player of the Year", b"French Ligue 1 Player of the Year", false),
    award(b"French First Division Goalkeeper of the Year", b"French Ligue 1 Goalkeeper of the Year", false),
    award(b"French Second Division Team of the Week", b"French Ligue 2 Team of the Week", false),
    award(b"French Second Division Team of the Year", b"French Ligue 2 Team of the Year", false),
    award(b"French Players Second Division Player of the Year", b"French Ligue 2 Players' Player of the Year", false),
    award(b"French Second Division Player of the Year", b"French Ligue 2 Player of the Year", false),
    award(b"French Second Division Goalkeeper of the Year", b"French Ligue 2 Goalkeeper of the Year", false),
    award(b"French Players National Player of the Year", b"French National Players' Player of the Year", false),
    comp(NameFile::ClubComp, b"Turkish Premier Division", b"Turkish S\xfcper Lig", Some((b"Premier Division", b"S\xfcper Lig")), Some(b"TSL"), false),
    comp(NameFile::ClubComp, b"Turkish 2. Division Category A", b"TFF 1. Lig", Some((b"2. Division Category A", b"1. Lig")), Some(b"1L"), false),
    comp(NameFile::ClubComp, b"Turkish 2. Division Category B", b"TFF 2. Lig", Some((b"2. Division Category B", b"2. Lig")), Some(b"2L"), false),
    comp(NameFile::ClubComp, b"Turkish 2. Division Category B G1", b"TFF 2. Lig G1", Some((b"2. Division Category B1", b"2. Lig G1")), Some(b"2L1"), false),
    comp(NameFile::ClubComp, b"Turkish 2. Division Category B G2", b"TFF 2. Lig G2", Some((b"2. Division Category B2", b"2. Lig G2")), Some(b"2L2"), false),
    comp(NameFile::ClubComp, b"Turkish 2. Division Category B G3", b"TFF 2. Lig G3", Some((b"2. Division Category B3", b"2. Lig G3")), Some(b"2L3"), false),
    comp(NameFile::ClubComp, b"Turkish 2. Division Category B G4", b"TFF 2. Lig G4", Some((b"2. Division Category B4", b"2. Lig G4")), Some(b"2L4"), false),
    comp(NameFile::ClubComp, b"Turkish 2. Division Category B G5", b"TFF 2. Lig G5", Some((b"2. Division Category B5", b"2. Lig G5")), Some(b"2L5"), false),
    comp(NameFile::ClubComp, b"Turkish Lower Division", b"Turkish Lower Division", Some((b"Lower Division", b"TFF 3. Lig")), Some(b"3L"), false),
    comp(NameFile::ClubComp, b"Turkish FA Cup", b"T\xfcrkiye Kupasi", Some((b"Turkish FA Cup", b"T\xfcrkiye Kupasi")), None, false),
    comp(NameFile::ClubComp, b"Swedish Cup", b"Svenska Cupen", Some((b"Swedish Cup", b"Svenska Cupen")), Some(b""), false),
    comp(NameFile::ClubComp, b"Swedish First Division", b"Swedish Superettan", Some((b"First Division", b"Superettan")), Some(b"Sup"), false),
    comp(NameFile::ClubComp, b"Swedish Premier Division", b"Swedish Allsvenskan", Some((b"Premier Division", b"Allsvenskan")), Some(b"All"), false),
    comp(NameFile::ClubComp, b"Swedish Second Division", b"Swedish Ettan", Some((b"Second Division", b"Ettan")), Some(b"Ett"), false),
    comp(NameFile::ClubComp, b"Swedish Second Division East Gotaland", b"Swedish Ettan East Gotaland", Some((b"Second Division", b"Ettan EG")), Some(b"Ett"), false),
    comp(NameFile::ClubComp, b"Swedish Second Division East Svealand", b"Swedish Ettan East Svealand", Some((b"Second Division", b"Ettan ES")), Some(b"Ett"), false),
    comp(NameFile::ClubComp, b"Swedish Second Division North", b"Swedish Ettan North", Some((b"Second Division", b"Ettan N")), Some(b"Ett"), false),
    comp(NameFile::ClubComp, b"Swedish Second Division South Gotaland", b"Swedish Ettan South Gotaland", Some((b"Second Division", b"Ettan SG")), Some(b"Ett"), false),
    comp(NameFile::ClubComp, b"Swedish Second Division West Gotaland", b"Swedish Ettan West Gotaland", Some((b"Second Division", b"Ettan WG")), Some(b"Ett"), false),
    comp(NameFile::ClubComp, b"Swedish Second Division West Svealand", b"Swedish Ettan West Svealand", Some((b"Second Division", b"Ettan WS")), Some(b"Ett"), false),
    comp(NameFile::ClubComp, b"Swedish Third Division East Svealand", b"Swedish Division 2 East Svealand", Some((b"Third Division", b"Division 2 ES")), Some(b"D2"), false),
    comp(NameFile::ClubComp, b"Swedish Third Division Middle Gotaland", b"Swedish Division 2 Middle Gotaland", Some((b"Third Division", b"Division 2 MG")), Some(b"D2"), false),
    comp(NameFile::ClubComp, b"Swedish Third Division Middle Norrland", b"Swedish Division 2 Middle Norrland", Some((b"Third Division", b"Division 2 MN")), Some(b"D2"), false),
    comp(NameFile::ClubComp, b"Swedish Third Division North Norrland", b"Swedish Division 2 North Norrland", Some((b"Third Division", b"Division 2 NN")), Some(b"D2"), false),
    comp(NameFile::ClubComp, b"Swedish Third Division North Svealand", b"Swedish Division 2 North Svealand", Some((b"Third Division", b"Division 2 NS")), Some(b"D2"), false),
    comp(NameFile::ClubComp, b"Swedish Third Division Northeast Gotaland", b"Swedish Division 2 Northeast Gotaland", Some((b"Third Division", b"Division 2 NEG")), Some(b"D2"), false),
    comp(NameFile::ClubComp, b"Swedish Third Division Northwest Gotaland", b"Swedish Division 2 Northwest Gotaland", Some((b"Third Division", b"Division 2 NWG")), Some(b"D2"), false),
    comp(NameFile::ClubComp, b"Swedish Third Division South Gotaland", b"Swedish Division 2 South Gotaland", Some((b"Third Division", b"Division 2 SG")), Some(b"D2"), false),
    comp(NameFile::ClubComp, b"Swedish Third Division South Norrland", b"Swedish Division 2 South Norrland", Some((b"Third Division", b"Division 2 SN")), Some(b"D2"), false),
    comp(NameFile::ClubComp, b"Swedish Third Division Southeast Gotaland", b"Swedish Division 2 Southeast Gotaland", Some((b"Third Division", b"Division 2 SEG")), Some(b"D2"), false),
    comp(NameFile::ClubComp, b"Swedish Third Division Southwest Gotaland", b"Swedish Division 2 Southwest Gotaland", Some((b"Third Division", b"Division 2 SWG")), Some(b"D2"), false),
    comp(NameFile::ClubComp, b"Swedish Third Division West Svealand", b"Swedish Division 2 West Svealand", Some((b"Third Division", b"Division 2 WS")), Some(b"D2"), false),
    comp(NameFile::ClubComp, b"Swiss Cup", b"Schweizer Cup", Some((b"Swiss Cup", b"Schweizer Cup")), Some(b""), false),
    comp(NameFile::ClubComp, b"Swiss Lower Division", b"Swiss Promotion League", Some((b"Lower Division", b"Promotion League")), Some(b"PL"), false),
    comp(NameFile::ClubComp, b"Swiss National Division A", b"Swiss Super League", Some((b"Division A", b"Super League")), Some(b"SL"), false),
    comp(NameFile::ClubComp, b"Swiss National Division B", b"Swiss Challenge League", Some((b"Division B", b"Challenge League")), Some(b"CL"), false),
    comp(NameFile::ClubComp, b"Welsh Premier Division", b"Welsh Cymru Premier", Some((b"Premier Division", b"Cymru Premier")), Some(b"PRM"), false),
    award(b"Turkish Premier Division Team of the Week", b"Turkish S\xfcper Lig Team of the Week", false),
    award(b"Turkish Premier Division Team of the Year", b"Turkish S\xfcper Lig Team of the Year", false),
    award(b"Turkish First Division Team of the Week", b"TFF 1. Lig Team of the Week", false),
    award(b"Turkish First Division Team of the Year", b"TFF 1. Lig Team of the Year", false),
    award(b"FIFA World Player of the Year", b"Ballon d'Or", false),
    award(b"World Footballer Of The Year", b"Best FIFA Men's Player", true),
    award(b"European Footballer of the Year", b"UEFA Men's Player of the Year", false),
    award(b"South American Footballer of the Year", b"Rey del F\xfatbol de Am\xe9rica", false),
    award(b"Oceania Player of the Year", b"Oceania Footballer of the Year", false),
];

/// chinapatch's renames (PatcherForm: `PatchStaffAward` with ignoreCase, and the Chinese league in club_comp.dat).
static CHINA_NAMES: &[Rename] = &[
    award(b"South Korean Best 11 Of The Year", b"Chinese Super League Best XI", true),
    award(b"South Korean Most Assisted Player Of The Year", b"Chinese Super League Top Assistor", true),
    award(b"South Korean Top Goal Scorer Of The Year", b"Chinese Super League Top Scorer", true),
    award(b"South Korean Young Player Of The Year", b"Super League Young Player Of the Year", true),
    award(b"South Korean Manager Of The Year", b"Super League Manager Of the Year", true),
    award(b"South Korean Player Of The Month", b"Super League Player Of the Month", true),
    award(b"South Korean Player Of The Year", b"Super League Player Of The Year", true),
    comp(NameFile::ClubComp, b"Chinese First Division A", b"Chinese Super League", Some((b"First Division A", b"Super League")), Some(b"CSL"), false),
];

/// Every byte range the renames wrote: (address, the bytes before, the bytes after), to put the old names back before
/// a save and the new ones after it.
static NAME_WRITES: std::sync::Mutex<Vec<(u32, Vec<u8>, Vec<u8>)>> = std::sync::Mutex::new(Vec::new());

/// The patcher's search (ByteWriter.SearchBytes): the first `pat` in `[start, end)` from `from`, comparing printable
/// ASCII without case when `ignore_case`.
unsafe fn find_bytes(start: u32, end: u32, from: u32, pat: &[u8], ignore_case: bool) -> Option<u32> {
    if pat.is_empty() || end < start + (pat.len() as u32) {
        return None;
    }
    let hay = core::slice::from_raw_parts(start as *const u8, (end - start) as usize);
    let same = |a: u8, b: u8| a == b || (ignore_case && (32..127).contains(&a) && (32..127).contains(&b) && a.to_ascii_uppercase() == b.to_ascii_uppercase());
    (from.saturating_sub(start)..=(hay.len() - pat.len()) as u32).find(|&i| pat.iter().enumerate().all(|(k, &b)| same(hay[(i + (k as u32)) as usize], b))).map(|i| start + i)
}

/// The patcher's write (ByteWriter.WriteToFile with padTo): `s` at `at`, then zeros up to `pad` bytes; logged.
pub(crate) unsafe fn write_name(at: u32, s: &[u8], pad: u32) {
    let mut bytes = s.to_vec();
    bytes.resize(bytes.len().max(pad as usize), 0);
    let before = core::slice::from_raw_parts(at as *const u8, bytes.len()).to_vec();
    if before == bytes {
        return;
    }
    core::ptr::copy_nonoverlapping(bytes.as_ptr(), at as *mut u8, bytes.len());
    NAME_WRITES.lock().unwrap_or_else(|e| e.into_inner()).push((at, before, bytes));
}

fn with_zero(s: &[u8]) -> Vec<u8> {
    let mut v = s.to_vec();
    v.push(0);
    v
}

/// One rename in one table (`[start, end)`, laid out as the file): `first_only` for a competition and for eng.lng
/// (BinFileReplace with one replacement), every occurrence for an award in staff_comp.dat. Returns whether it found
/// the name.
unsafe fn apply_rename(r: &Rename, (start, end): (u32, u32), lng: bool) -> bool {
    let (old, new) = (with_zero(r.old), with_zero(r.new));
    let mut at = Vec::new();
    let mut from = start;
    while let Some(p) = find_bytes(start, end, from, &old, r.ignore_case) {
        at.push(p);
        if r.file != NameFile::StaffComp || lng {
            break;
        }
        from = p + 1;
    }
    for &p in &at {
        write_name(p, &new, old.len() as u32);
    }
    let Some(&p) = at.first() else { return false };
    if r.file != NameFile::StaffComp {
        if let Some((os, ns)) = r.short {
            let (os, ns) = (with_zero(os), with_zero(ns));
            if let Some(q) = find_bytes(start, end, p + (new.len() as u32), &os, r.ignore_case) {
                write_name(q, &ns, os.len() as u32);
            }
        }
        if let Some(a) = r.acronym {
            if p + 79 + 3 <= end {
                write_name(p + 79, a, 3);
            }
        }
    }
    true
}

/// The tables of the database, as the files: club competitions without the nation ones and the reserve rows, the
/// nation competitions, the staff competitions.
unsafe fn database_name_region(file: NameFile) -> (u32, u32) {
    let (table, count, size) = match file {
        NameFile::ClubComp => (read_usize(G_CLUB_COMP_TABLE), database_save_count_club_comps(), 0x6b),
        NameFile::NationComp => (read_usize(DATABASE_SAVE_NATION_COMP_TABLE), read_i32(DATABASE_SAVE_NATION_COMP_COUNT), 0x6b),
        NameFile::StaffComp => (read_usize(G_STAFF_COMP_TABLE), read_i32(DATABASE_SAVE_STAFF_COMP_COUNT), 0x65),
    };
    if table == 0 || count <= 0 {
        return (0, 0);
    }
    (table, table + count as u32 * size)
}

/// The eng.lng name tables (`english_name_tables`), when loaded.
unsafe fn english_name_region(file: NameFile) -> (u32, u32) {
    let t = read_usize(G_ENGLISH_NAME_TABLES);
    if t == 0 {
        return (0, 0);
    }
    let (rows, count, size) = match file {
        NameFile::ClubComp => (english_name_tables::CLUB_COMP_ROWS, english_name_tables::CLUB_COMP_COUNT, 0x53),
        NameFile::NationComp => (english_name_tables::NATION_COMP_ROWS, english_name_tables::NATION_COMP_COUNT, 0x53),
        NameFile::StaffComp => (english_name_tables::STAFF_COMP_ROWS, english_name_tables::STAFF_COMP_COUNT, 0x4f),
    };
    let (table, count) = (read_usize(t + rows), read_i32(t + count));
    if table == 0 || count <= 0 {
        return (0, 0);
    }
    (table, table + count as u32 * size)
}

/// PatchHolland: in nation.dat the first "Holland" becomes "Netherlands" (52 bytes), 52 bytes on the short name too
/// (27) and 79 bytes on the three letters "NED"; in nat_club.dat every "Holland" becomes "Netherlands". In eng.lng the
/// nation's name and short name (`lng`: the nation rows, 109 bytes).
unsafe fn apply_holland(lng: bool) {
    let (nations, count, size) = if lng {
        let t = read_usize(G_ENGLISH_NAME_TABLES);
        if t == 0 {
            return;
        }
        (read_usize(t + english_name_tables::NATION_ROWS), read_i32(t + english_name_tables::NATION_COUNT), 0x6d)
    } else {
        (read_usize(G_NATION_TABLE), read_i32(G_NATION_COUNT), nation::SIZE)
    };
    if nations == 0 || count <= 0 {
        return;
    }
    let end = nations + count as u32 * size;
    if let Some(p) = find_bytes(nations, end, nations, b"Holland", false) {
        write_name(p, b"Netherlands", if lng { 0 } else { 52 });
        write_name(p + 52, b"Netherlands", if lng { 0 } else { 27 });
        if !lng {
            write_name(p + 79, b"NED", 0);
        }
    }
    if !lng {
        let (clubs, n) = (read_usize(G_NAT_CLUB_TABLE), read_i32(DATABASE_SAVE_NAT_CLUB_COUNT));
        if clubs != 0 && n > 0 {
            let end = clubs + n as u32 * club::SIZE;
            let mut from = clubs;
            let mut at = Vec::new();
            while let Some(p) = find_bytes(clubs, end, from, b"Holland", false) {
                at.push(p);
                from = p + 1;
            }
            for p in at {
                write_name(p, b"Netherlands", 7);
            }
        }
    }
}

/// Applies the renames of the options that are on to the database tables (`lng` false) or to the eng.lng name tables
/// (`lng` true). Called after `set_key_ids` in `load_database`, after eng.lng is copied over the tables and when the
/// eng.lng name tables are loaded.
pub(crate) unsafe fn apply_names(lng: bool) {
    let lists: Vec<(&'static str, &[Rename])> = [("update_names", NAME_PATCH, option_on!("update_names")), ("china_for_korea", CHINA_NAMES, option_on!("china_for_korea"))]
        .into_iter().filter(|e| e.2).map(|e| (e.0, e.1)).collect();
    if lists.is_empty() || (lng && read_usize(G_ENGLISH_NAME_TABLES) == 0) {
        return;
    }
    if option_on!("update_names") {
        apply_holland(lng);
    }
    for (key, list) in lists {
        let mut found = 0;
        for r in list {
            let region = if lng { english_name_region(r.file) } else { database_name_region(r.file) };
            if region.0 != 0 && apply_rename(r, region, lng) {
                found += 1;
            }
        }
        let tag = match (key, lng) {
            ("update_names", false) => "update_names database",
            ("update_names", true) => "update_names eng.lng",
            (_, false) => "china_for_korea database names",
            _ => "china_for_korea eng.lng names",
        };
        if first_time(tag) {
            linha(&format!("option {}: {} of {} names found and renamed in the {}", key, found, list.len(), if lng { "eng.lng name tables" } else { "database" }));
        }
    }
}

/// A new database in memory (load_database): the old writes no longer apply.
pub(crate) fn forget_name_writes() {
    unsafe { forget_shown_competitions() };
    NAME_WRITES.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

/// Around the database's save (`save_database_for_game`): `back` puts the old names back (in the reverse order of the
/// writes, where the new ones still are), so the saved tables are 3.9.68's; then the new ones again.
pub(crate) unsafe fn names_for_save(back: bool) {
    let writes = NAME_WRITES.lock().unwrap_or_else(|e| e.into_inner());
    let set = |&(at, ref before, ref after): &(u32, Vec<u8>, Vec<u8>)| {
        let (from, to): (&Vec<u8>, &Vec<u8>) = if back { (after, before) } else { (before, after) };
        if core::slice::from_raw_parts(at as *const u8, from.len()) == &from[..] {
            core::ptr::copy_nonoverlapping(to.as_ptr(), at as *mut u8, to.len());
        }
    };
    if back {
        writes.iter().rev().for_each(set);
    } else {
        writes.iter().for_each(set);
    }
}

/// The files, in the temporary folder, of the competitions with another name in memory than in the save's own database: the one
/// under the save's name and the one under the name in memory. A competition's file is "<name>_<id>.tmp".
unsafe fn comp_files_of_two_names() -> Vec<[[u8; 0x104]; 2]> {
    let files = || -> Vec<Vec<u8>> {
        (0..read_i32(G_CLUB_COMP_COUNT).max(0) as u32).map(|k| {
            let record = read_usize(G_CLUB_COMP_TABLE) + CLUB_COMP_SIZE * k;
            let mut file: Vec<u8> = c_string_bytes(record + competition::NAME).iter().map(|&c| if c == b'/' || c == b'.' { b'_' } else { c }).collect();
            file.extend(format!("_{}.tmp\0", read_i32(record)).bytes());
            file
        }).collect()
    };
    let in_memory = files();
    names_for_save(true);
    let saved = files();
    names_for_save(false);
    let path = |file: &[u8]| {
        let mut p = [0u8; 0x104];
        copy_text(p.as_mut_ptr(), exe::utils_build_file_path(0x987da0, file.as_ptr() as u32) as *const u8); // "CM3_TEMP"
        p
    };
    saved.iter().zip(&in_memory).filter(|(old, new)| old != new).map(|(old, new)| [path(old), path(new)]).collect()
}

/// After a save's `*.tmp` files are unpacked: a competition's file was written with the name of the save's own database
/// (`names_for_save`), and the competition looks for it under its name in memory. Where an option or the hub renames the
/// competition the file is renamed too; without it, the competition would begin a new season. It is the last one written, and
/// takes the place of one under the name in memory, which a load left in the folder and a save before 23/12/2026 took along; with
/// that one alone (the saves made before 21/12/2026) it stays.
pub(crate) unsafe fn comp_files_to_names_in_memory() {
    let mut renamed = 0;
    for [saved, in_memory] in comp_files_of_two_names() {
        if exe::utils_file_exists(saved.as_ptr() as u32) != 0 {
            exe::crt_remove(in_memory.as_ptr());
            renamed += (exe::crt_rename(saved.as_ptr(), in_memory.as_ptr()) == 0) as u32;
        }
    }
    if renamed > 0 {
        linha(&format!("options: {} competition files of the save take the names the options give", renamed));
    }
}

/// Before a save takes the `*.tmp` files: the ones the load renamed are as the career was then, and stay out of it.
pub(crate) unsafe fn leave_the_comp_files_of_the_load() {
    for [saved, in_memory] in comp_files_of_two_names() {
        if exe::utils_file_exists(saved.as_ptr() as u32) != 0 {
            exe::crt_remove(in_memory.as_ptr());
        }
    }
}

/// euro.cfg's "Holland" (PatchHolland's TextFileReplace): a line read from it with `update_names` on has "Netherlands".
pub(crate) unsafe fn euro_cfg_line(line: u32) {
    if !option_on!("update_names") {
        return;
    }
    let text = c_string_bytes(line);
    if !text.windows(7).any(|w| w == b"Holland") {
        return;
    }
    let mut v = Vec::new();
    let mut i = 0;
    while i < text.len() {
        if text[i..].starts_with(b"Holland") {
            v.extend_from_slice(b"Netherlands");
            i += 7;
        } else {
            v.push(text[i]);
            i += 1;
        }
    }
    v.push(0);
    core::ptr::copy_nonoverlapping(v.as_ptr(), line as *mut u8, v.len());
}

/// The league selection's name of a nation's extra division (PatchExeString from 0x9eb02c, and the new code at
/// 0x66a076): Germany "3. Liga", Sweden "Division 1", England "National Leagues", Spain "Segunda División B" and
/// Portugal "Campeonato de Portugal"; `name` otherwise.
pub(crate) fn extra_division_name(name: u32, spain: bool) -> u32 {
    if !option_on!("update_names") {
        return name;
    }
    let new: &'static [u8] = match name {
        0x9eb064 => b"3. Liga\0",
        0x9eb02c => b"Division 1\0",
        0x9eb078 => b"National Leagues\0",
        0x9eb03c if spain => b"Segunda Divisi\xf3n B\0",
        0x9eb03c => b"Campeonato de Portugal\0",
        _ => return name,
    };
    if first_time("update_names extra division") {
        linha("option update_names: the league selection's extra divisions renamed");
    }
    new.as_ptr() as u32
}

/// The game's name with the year (NamePatcher and YearChanger, 0x9cd33d and 0xa8029d): "YY/YY" in the window title and
/// "YYYY/YY" on the Setup screens, from the start year: the original's own, 2001, without the option.
pub(crate) unsafe fn write_title_year() {
    let y = start_year() as u32;
    let short = format!("{:02}/{:02}\0", y % 100, (y + 1) % 100);
    let long = format!("{}/{:02}\0", y, (y + 1) % 100);
    write_exe_data(0x9cd33d, short.as_bytes());
    write_exe_data(0xa8029d, long.as_bytes());
}

/// transferwindowpatch's text (0x9ccf56): the French story "...sign another on a free transfer until December." ends
/// "until January.".
pub(crate) unsafe fn transfer_window_texts() {
    if transfer_windows_at("the French free transfer story until January") {
        write_exe_data(0x9ccf56, b"January.\0");
    }
}

// ---------- "Replace Welsh premier with" National League North / South (`welsh_nl_north`, `welsh_nl_south`) ----------
// englishleaguenorthpatch, englishleaguenorthawards or englishleaguesouthawards, tapanispacemaker,
// englishleaguenorthpatchrelegation and the zip's "[HIDDEN} 3.9.68 to Saturn 9 - FA Cup Changes": the League of Wales
// object plays an English division, the one whose name the Welsh Premier key now matches. The patcher writes the name
// of an updated database ("English National League North"/"South", NamePatcher); 3.9.68 has neither, and the rows the
// patch itself fixes (the awards, the Conference exchange) are 0x168 "English Northern Premier League Premier Division"
// and 0x167 "English Southern League Premier Division", which the englishleaguenorthpatch's own name also matches: those
// are the fallbacks here. With both on, the south (written after) wins.

/// The row of the replacement: Some(0x168) north, Some(0x167) south, None off.
pub(crate) fn welsh_league() -> Option<u32> {
    if option_on!("welsh_nl_south") {
        Some(0x167)
    } else if option_on!("welsh_nl_north") {
        Some(0x168)
    } else {
        None
    }
}

/// `welsh_league` with a line in the log the first time at `site`.
pub(crate) fn welsh_at(site: &'static str) -> bool {
    let on = welsh_league().is_some();
    if on && first_time(site) {
        linha(&format!("option welsh_nl: {}", site));
    }
    on
}

/// The replacement's number of clubs (0x925b3c and 0x925b46: the patcher counts them in club.dat).
static WELSH_CLUBS: AtomicU32 = AtomicU32::new(0x17);

/// After `set_key_ids` (load_database): the Welsh Premier key matches the replacement's name (0x6110db: the name at
/// 0xad56b8; the patcher's name of an updated database, then englishleaguenorthpatch's own "english northern premier
/// league premier division", then the row the awards fix); the six Welsh award keys take the rows 0x15c..0x161
/// (0x613d00..0x613d9d, by name in 3.9.68 the same rows); the clubs of the division are counted; England's extra
/// division label becomes "Conference Divisions<%s - COMMENT - Lower divisions>" (0x9eb08b, 0x9eb095).
pub(crate) unsafe fn welsh_key() {
    let Some(row) = welsh_league() else { return };
    let names: &[&[u8]] = if row == 0x167 { &[b"English National League South"] } else { &[b"English National League North", b"english northern premier league premier division"] };
    let table = read_usize(G_CLUB_COMP_TABLE);
    let count = database_save_count_club_comps().max(0) as u32;
    let found = names.iter().find_map(|name| (0..count).find(|&k| c_string_bytes(table + k as u32 * 0x6b + 4).eq_ignore_ascii_case(name)));
    let id = found.unwrap_or(row);
    write_u32(KEY_CLUB_COMP_WELSH_PREMIER_DIVISION, id);
    for (k, key) in [KEY_STAFF_COMP_WELSH_TEAM_OF_THE_WEEK, KEY_STAFF_COMP_WELSH_PLAYER_OF_THE_YEAR, KEY_STAFF_COMP_WELSH_YOUNG_PLAYER_OF_THE_YEAR,
        KEY_STAFF_COMP_WELSH_TOP_GOALSCORER, KEY_STAFF_COMP_WELSH_MANAGER_OF_THE_YEAR, KEY_STAFF_COMP_WELSH_MANAGER_OF_THE_MONTH].into_iter().enumerate() {
        write_u32(key, 0x15c + k as u32);
    }
    let clubs = (0..read_i32(G_CLUB_COUNT).max(0) as u32)
        .filter(|&i| { let d = read_usize(read_usize(G_CLUB_TABLE) + i * club::SIZE + club::DIVISION); d != 0 && read_u32(d) == id })
        .count() as u32;
    WELSH_CLUBS.store(clubs, Relaxed);
    write_exe_data(0x9eb08b, b"s<%s - CO");
    write_exe_data(0x9eb095, b"MENT - Lower divisions>\0\0");
    linha(&format!("option welsh_nl: the Welsh Premier key is row {:#x} ({}), {} clubs", id,
        String::from_utf8_lossy(&c_string_bytes(table + id as u32 * 0x6b + 4)), clubs));
}

/// The replacement's number of clubs (WelFirst::create_table).
pub(crate) fn welsh_clubs() -> i16 {
    WELSH_CLUBS.load(Relaxed) as i16
}

/// The Welsh awards' nation (0x90eafe): England's.
pub(crate) fn welsh_awards_nation(key: u32) -> u32 {
    if key == KEY_NATION_WALES && welsh_at("the Welsh awards belong to England") { KEY_NATION_ENGLAND } else { key }
}

/// englishleaguenorthpatch's Conference exchange (0x5751f8, `EngPrm::exchange_conference_feeder_clubs`): the bottom
/// clubs of the Conference (the comp object 0x5d) as many as it relegates (+0xc1) go down to the replacement (the comp
/// object 0x168, 0x167 for the south: 0x1751ff) and its top as many come up, one pair at a time from the highest
/// relegated position. The patch leaves the candidate list allocated (ponytail: freed here).
pub(crate) unsafe fn welsh_conference_exchange(this: League) {
    let objects = read_usize(G_COMP_OBJECT_TABLE);
    let row = welsh_league().unwrap_or(0x168) as u32;
    let (league, conference) = (League(read_usize(objects + row * 4)), League(read_usize(objects + 0x5d * 4)));
    if league.is_null() || conference.is_null() {
        return; // ponytail: the patch would read a null object
    }
    let relegated = read_u8(conference.addr() + 0xc1) as i32;
    let clubs = read_u8(conference.addr() + 0x3e) as i32;
    let mut c = relegated;
    while c > 0 {
        let down = read_usize(exe::league_get_table_row(conference, clubs - c));
        exe::league_relegate_club_to_division(this, down, read_usize(league.addr() + 4), 1);
        let up = read_usize(exe::league_get_table_row(league, c - 1));
        exe::league_move_club_to_division(this, up, read_usize(conference.addr() + 4), 1);
        c -= 1;
    }
    fixed!("option welsh_nl", "{} clubs exchanged between the Conference and the replacement", relegated.max(0));
}

/// The FA Cup rounds of "3.9.68 to Saturn 9 - FA Cup Changes" (read from the patched routine): the dates, the counts of
/// rounds 0 to 3, the replays of rounds 5 and 6 and the prizes. The counts of rounds 4 and 5 stay the routine's own.
pub(crate) const FA_CUP_ROUNDS_S9: [EngCcCupCupRound; 9] = [
    cql10r((9, 9, 0, 5), (21, 9, 0, 5, 1, 0), 0xdc, (0, 0, 3), 4, (0x40, 0x20, 0x40, 0), (1, 0, 10), (0, 0xc35, 0)),
    cql10r((22, 9, 0, 6), (11, 10, 0, 5, 1, 0), 0xa, (0, 0, 3), 4, (0x50, 0x28, 0x30, 0x40), (1, 1, 10), (0, 0x1194, 0)),
    cql10r((12, 10, 0, 6), (2, 11, 0, 5, 1, 0), 0x14, (0, 0, 3), 4, (0x28, 0x14, 0, 0), (1, 1, 10), (0, 0x1a5e, 0)),
    cql10r((3, 11, 0, 6), (6, 0, 1, 5, 1, 0), 0x1e, (0, 0, 3), 4, (0x40, 0x20, 0x2c, 0x70), (1, 1, 10), (0, 0x41eb, 0)),
    cql10r((7, 0, 1, 6), (27, 0, 1, 5, 1, 0), 0x28, (0, 0, 3), 4, (0x20, 0x10, 0, 0), (1, 1, 10), (0, 0x57e4, 0)),
    cql10r((28, 0, 1, 6), (7, 2, 1, 2, 2, 0), 0x32, (0, 3, 3), 4, (0x10, 8, 0, 0), (0, 1, 10), (0, 0xafc8, 0)),
    cql10r((8, 2, 1, 3), (31, 2, 1, 5, 1, 0), 0x78, (0, 3, 0), 6, (8, 4, 0, 0), (0, 1, 10), (0, 0x15f90, 0)),
    cql10r((1, 3, 1, 6), (21, 3, 1, 5, 1, 0x2a), 0x82, (0, 3, 0), 6, (4, 2, 0, 0), (0, 1, 10), (0, 0x36ee8, 0x1b774)),
    cql10r((22, 3, 1, 0), (26, 4, 1, 5, 1, 4), 0x96, (0, 3, 0), 6, (2, 1, 0, 0), (0, 1, 0), (0, 0x1b7740, 0x36ee8)),
];

/// The FA Cup round table with the Welsh replacement: the routine's own table (`t`, built with the 5th round entry
/// branch, which the patch makes the only one: 0x56f55d, 0x56f658) with the patch's rounds, the counts of rounds 4 and
/// 5 kept.
pub(crate) fn fa_cup_s9_rounds(t: &mut [EngCcCupCupRound; 9]) {
    if !welsh_at("the FA Cup of Saturn 9") {
        return;
    }
    for (k, r) in FA_CUP_ROUNDS_S9.iter().enumerate() {
        let teams = t[k].teams;
        t[k] = *r;
        if k == 4 || k == 5 {
            t[k].teams = teams;
        }
    }
}

/// The FA Cup entrants with the Welsh replacement (0x56fab0, the Saturn 9 code): 156 clubs (+0x3e = 0x9c) in four
/// groups, each the strongest of its divisions (`relegation_candidates`, 0x601d94): 18 English clubs of the Southern,
/// Isthmian and "A Lower" divisions (0x167, 0x166, 0x165), 46 of the Conference and the replacement's row 0x168, 48
/// of the Third and Second Divisions, 44 of the First and Premier. Seed and status of each entry are not written by
/// the patch (leftovers of the malloc; 0 here). A group with fewer candidates than places reads past the list in the
/// patch (3.9.68 has 45 clubs for 46 places); here the next ones of the first group's list take the places left, for a
/// tie with nobody in it puts the first draw off every day and the cup is never played. Returns 1.
pub(crate) unsafe fn fa_cup_s9_entrants(this: Cup) -> i32 {
    write_u16(this.addr() + 0x3e, 0x9c);
    let list = exe::crt_malloc(0x3a8);
    write_usize(this.addr() + 0xa7, list);
    if list == 0 {
        return 1; // ponytail: the patch writes through a null list
    }
    let key = |k: u32| read_u32(k);
    let england = key(KEY_NATION_ENGLAND);
    let groups: [(u32, Vec<u32>, u32); 4] = [
        (england, vec![0x165, 0x166, 0x167], 0x12),
        (u32::MAX, vec![0x168, key(KEY_CLUB_COMP_ENGLISH_CONFERENCE)], 0x2e),
        (u32::MAX, vec![key(KEY_CLUB_COMP_ENGLISH_THIRD_DIVISION), key(KEY_CLUB_COMP_ENGLISH_SECOND_DIVISION)], 0x30),
        (u32::MAX, vec![key(KEY_CLUB_COMP_ENGLISH_FIRST_DIVISION), key(KEY_CLUB_COMP_ENGLISH_PREMIER_DIVISION)], 0x2c),
    ];
    let mut at = list;
    let lists = groups.map(|(nation, divisions, n)| {
        let found: Vec<u32> = opt_competitions::relegation_candidates(nation, &divisions).chunks_exact(6).map(|c| u32::from_le_bytes(c[..4].try_into().unwrap())).collect();
        (found, n)
    });
    let mut spare = lists[0].0.iter().skip(lists[0].1 as usize);
    for (found, n) in &lists {
        for k in 0..*n {
            let club = found.get(k as usize).or_else(|| spare.next()).copied().unwrap_or(0);
            write_u32(at, club);
            write_u16(at + 4, 0);
            at += 6;
        }
    }
    fixed!("option welsh_nl", "the FA Cup of Saturn 9: 156 entrants");
    1
}

/// The menu bar's England competitions with the replacement (0x75f864 -> 0x575280): the competition of slot `k` of an
/// entry with `comps`, counting `count` (the entry's byte +0xc, which the patch raises at slot 0 and lowers from slot 10
/// on): for England with 10 or more, the replacement's object (the comp object of the Welsh Premier key) goes in at
/// slot 5 and the later ones move down one.
pub(crate) unsafe fn welsh_menu_comp(entry: u32, k: u32) -> u32 {
    let comps = read_usize(entry + 0x10);
    let normal = read_usize(comps + k * 4);
    if welsh_league().is_none() {
        return normal;
    }
    let first = read_usize(comps);
    let nation = if first != 0 && read_usize(first + 4) != 0 { read_usize(read_usize(first + 4) + 0x5d) } else { 0 };
    if nation == 0 || read_u32(nation) != read_u32(KEY_NATION_ENGLAND) || (read_u8(entry + 0xc) as i8) < 0xa {
        return normal;
    }
    if k == 0 {
        write_u8(entry + 0xc, read_u8(entry + 0xc).wrapping_add(1));
    }
    if k >= 0xa {
        write_u8(entry + 0xc, read_u8(entry + 0xc).wrapping_sub(1));
    }
    match k {
        0..=4 => normal,
        5 => read_usize(read_usize(G_COMP_OBJECT_TABLE) + 4 * read_usize(KEY_CLUB_COMP_WELSH_PREMIER_DIVISION)),
        _ => read_usize(comps + (k - 1) * 4),
    }
}
