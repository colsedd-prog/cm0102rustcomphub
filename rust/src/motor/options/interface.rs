//! Options group: Interface and video (rows 112-136).
//! Every option is off by default; each NickPatcher patch is an option of its own (docs/OPTIONS.md).
use super::*;
use cm0102_central::lang::Lang;

/// The game speeds of the patcher's form (`SpeedHack`): the divisor of `clock()` (10000 = the original), value 0 first.
pub(crate) const GAME_SPEED_DIVISORS: [i64; 8] = [10000, 20000, 5000, 2500, 1250, 500, 50, 1];

pub(crate) static OPTIONS: &[GameOption] = &[
    GameOption { key: "coloured_attributes", label: "Coloured attributes", choices: OFF_ON },
    GameOption { key: "star_players", label: "Stars on own squad", choices: OFF_ON },
    GameOption { key: "hidden_attributes", label: "Show hidden attributes", choices: OFF_ON },
    GameOption { key: "tactics_positions", label: "Positions in condition", choices: OFF_ON },
    GameOption { key: "no_splash", label: "No splash screen", choices: OFF_ON },
    GameOption { key: "close_window", label: "Close by the window", choices: OFF_ON },
    GameOption { key: "game_speed", label: "Game speed", choices: &["Default", "x0.5", "x2", "x4", "x8", "x20", "x200", "Max"] },
    GameOption { key: "font_plus_one", label: "Fonts one size up", choices: OFF_ON },
    GameOption { key: "scoreboard", label: "Other scoreboard", choices: OFF_ON },
    GameOption { key: "attribute_stars", label: "Attributes as stars", choices: OFF_ON },
    GameOption { key: "blind_mode", label: "Blind mode", choices: OFF_ON },
    GameOption { key: "masking_off", label: "Masking off by default", choices: OFF_ON },
    GameOption { key: "search_highlight", label: "Highlight in search", choices: OFF_ON },
    GameOption { key: "find_all_players", label: "Find all players", choices: OFF_ON },
    GameOption { key: "all_jobs", label: "All jobs in one list", choices: OFF_ON },
    GameOption { key: "offer_values_75m", label: "Offer values to 75m", choices: OFF_ON },
    GameOption { key: "offer_values_175m", label: "Offer values to 175m", choices: OFF_ON },
    GameOption { key: "compare_no_confirm", label: "Compare without asking", choices: OFF_ON },
    GameOption { key: "page_down", label: "Page Down patch", choices: OFF_ON },
    GameOption { key: "combine_apps", label: "History: apps summed", choices: OFF_ON },
    GameOption { key: "combine_apps_league", label: "History: league apps", choices: OFF_ON },
    GameOption { key: "comp_colours", label: "Competition's own colours", choices: OFF_ON },
    GameOption { key: "club_continental_place", label: "Continental place of a club", choices: OFF_ON },
    GameOption { key: "club_nation_by_ground", label: "Club's nation by its ground", choices: OFF_ON },
    GameOption { key: "show_wing_backs", label: "Wing backs in the positions", choices: OFF_ON },
    GameOption { key: "vacancies_view", label: "Every vacancy in one view", choices: OFF_ON },
    GameOption { key: "window_title", label: "Title of the window", choices: A_TEXT },
];

#[link(name = "user32")]
extern "system" {
    fn SetWindowTextW(window: u32, text: *const u16) -> i32;
}

/// Option `window_title`: the words in the bar of the game's window, from the moment there is one, and again when the options
/// change. Without a text they are the game's own.
pub(crate) unsafe fn name_the_window() {
    static IN_THE_BAR: AtomicU32 = AtomicU32::new(0);
    let (window, title) = (read_usize(MAIN_WINDOW), option_value!("window_title"));
    if window == 0 || IN_THE_BAR.swap(title, Relaxed) == title {
        return;
    }
    let words = option_text("window_title").unwrap_or_else(|| central_names::text(config_life_fns::TEXT_TITLE));
    SetWindowTextW(window, words.encode_utf16().chain([0]).collect::<Vec<u16>>().as_ptr());
}

/// Option `vacancies_view`: in the place of a nation in the View menu of Job Information (which has -1 for "International"),
/// the clubs of every country played that have no manager.
pub(crate) const VACANCIES: u32 = u32::MAX - 1;

/// Its line in the menu, and its name over the list.
pub(crate) unsafe fn vacancies_name() -> &'static str {
    opt_club::tr("All Vacancies", "Todas as Vagas")
}

/// Whether a club is in it: one that nobody manages, not a national team nor another club's B team, in a division that is
/// played. (The caller has seen that it may be managed.)
pub(crate) unsafe fn is_vacancy(club: Club) -> bool {
    let (division, mut parent) = (club.division(), 0u32);
    club.manager().is_null() && !division.is_null() && exe::database_is_national_team(club) == 0
        && read_u32((read_usize(0xadadfc) as i32 + read_i32(division.addr()) as i32 * 4) as u32) != 0
        && (exe::club_get_linked_b_team(club, &mut parent, 1) == 0 || parent != 0)
}

/// The list (10 bytes for each, the club first) from the best division down, and in it from the best club.
pub(crate) unsafe fn sort_vacancies(list: u32, count: u32) {
    let all = core::slice::from_raw_parts_mut(list as *mut [u8; 10], count as usize);
    let worth = |entry: &[u8; 10]| {
        let club = Club(u32::from_le_bytes([entry[0], entry[1], entry[2], entry[3]]) as u32);
        (read_i16(club.division().addr() + competition::REPUTATION), club.reputation() as i16, read_i32(club.addr()))
    };
    all.sort_by_key(|entry| core::cmp::Reverse(worth(entry)));
}

/// Option `club_continental_place`: what goes after the status of a club that has a place in a continental competition.
pub(crate) unsafe fn continental_place(club: Club) -> Option<String> {
    let id = club.continental_comp_id() as i32;
    let known = option_on!("club_continental_place") && (0..read_i32(G_CLUB_COMP_COUNT)).contains(&id);
    known.then(|| format!(" ({})", central_names::text(club_comp_at(id) + 4)))
}

/// Option `club_nation_by_ground`: the nation of the city of the club's ground, for its page.
pub(crate) unsafe fn nation_by_ground(club: Club) -> Option<Nation> {
    let ground = club.stadium();
    let city = if !option_on!("club_nation_by_ground") || ground.is_null() { 0 } else { ground.city() };
    (city != 0).then(|| Nation(read_usize(city + city::NATION))).filter(|nation| !nation.is_null())
}

/// Option `show_wing_backs`: the names of the position, short and whole.
pub(crate) unsafe fn wing_back_names() -> Option<[u32; 2]> {
    let (short, whole) = if central_gate::language() == Lang::Pt { (c"AL", c"Ala") } else { (c"WB", c"Wing Back") };
    option_on!("show_wing_backs").then_some([short, whole].map(|name| name.as_ptr() as u32))
}

/// Writes `option <text>` to the log the first time (`flag` is the caller's own), for the proof.
pub(crate) fn log_once(flag: &AtomicU32, text: &str) {
    if flag.swap(1, Relaxed) == 0 {
        linha(&format!("option {}", text));
    }
}

/// The 20 colours (RGB 565, values 1 to 20) of "Enable coloured attributes" (`colouredattributes`: the table its
/// routine reads at 0x9660f8), from grey (1) to dark red (20).
const ATTRIBUTE_COLOURS_565: [u16; 20] = [
    0xc614, 0xc610, 0xc60f, 0xc60e, 0xc58c, 0xe70b, 0xf788, 0xffc4, 0xffc0, 0xffe0, 0xffe0, 0xfee0, 0xfe80, 0xfde0,
    0xfd80, 0xf480, 0xf380, 0xf2c0, 0xf1c2, 0xf162,
];

/// A colour word for the drawing calls that take the address of a colour (they read it at once): written just before
/// each call.
static COLOUR_SLOT: AtomicU32 = AtomicU32::new(0);

/// The address of a colour word holding `pixel`.
pub(crate) fn colour_at(pixel: u16) -> u32 {
    COLOUR_SLOT.store(pixel as u32, Relaxed);
    COLOUR_SLOT.as_ptr() as u32
}

/// A 565 colour in the screen's pixel format.
pub(crate) unsafe fn pixel_565(c: u16) -> u16 {
    let c = c as u32;
    exe::graphics_rgb_to_pixel((c >> 11) << 3, (c >> 5 & 0x3f) << 2, (c & 0x1f) << 3, 0) as u16
}

/// "Coloured attributes": the colour of attribute value `v` (the patch's table; outside 1..20 the patch reads the
/// bytes around its table, here the nearest end), in the screen's pixel format.
pub(crate) unsafe fn attribute_colour(v: i32) -> u16 {
    static LOGGED: AtomicU32 = AtomicU32::new(0);
    log_once(&LOGGED, "coloured_attributes: the attribute values in the patch's colours");
    pixel_565(ATTRIBUTE_COLOURS_565[(v.clamp(1, 20) - 1) as u32 as usize])
}

/// "Attributes as stars" (`JL_MakeAttributesShowAsStars`): the format of attribute value `v`, the game's own star
/// texts: below 6 "  *", below 10 "  **", below 14 "  ***", below 18 "  ****", else "  *****".
pub(crate) fn attribute_star_format(v: i32) -> u32 {
    static LOGGED: AtomicU32 = AtomicU32::new(0);
    log_once(&LOGGED, "attribute_stars: the player attributes as 1 to 5 stars");
    match v {
        ..=5 => 0xa85900,
        6..=9 => 0xa85904,
        10..=13 => 0xa8590c,
        14..=17 => 0xa85914,
        _ => 0xa8591c,
    }
}

/// "Blind mode" (`HideAttributesPlayerScreen68TapaniSaturn`): the format of an attribute value, four blanks.
pub(crate) fn blind_format() -> u32 {
    static LOGGED: AtomicU32 = AtomicU32::new(0);
    log_once(&LOGGED, "blind_mode: the player attributes blank on the player screen");
    0x99c356 // "    "
}

/// "Stars on own squad" (`showstarplayers`), logged the first time.
pub(crate) fn star_players() -> bool {
    static LOGGED: AtomicU32 = AtomicU32::new(0);
    option_on!("star_players") && { log_once(&LOGGED, "star_players: the stars on the human's squad"); true }
}

/// "Find all players" (`FindAllPlayers`), logged the first time.
pub(crate) fn find_all_players() -> bool {
    static LOGGED: AtomicU32 = AtomicU32::new(0);
    option_on!("find_all_players") && { log_once(&LOGGED, "find_all_players: every player known to the search"); true }
}

/// "All jobs in one list" (`AllAvailableJobsInOnePlace`), logged the first time.
pub(crate) fn all_jobs() -> bool {
    static LOGGED: AtomicU32 = AtomicU32::new(0);
    option_on!("all_jobs") && { log_once(&LOGGED, "all_jobs: every club in the job list"); true }
}

/// The divisor of `clock()` (FILETIME ticks per millisecond) for the "Game speed" option.
pub(crate) fn game_speed_divisor() -> i64 {
    let d = GAME_SPEED_DIVISORS[option_value!("game_speed") as u32 as usize];
    if d != 10000 {
        static LOGGED: AtomicU32 = AtomicU32::new(0);
        log_once(&LOGGED, &format!("game_speed: clock() divides by {} (the original 10000)", d));
    }
    d
}

/// "Page Down patch" (`PageDownPatch`): a Page Down pressed (the patch's flag byte at 0x987cfa) and not yet taken by
/// the screen loop.
static PAGE_DOWN: AtomicU32 = AtomicU32::new(0);

/// The window's Page Down: the flag is set (with the option on).
pub(crate) fn page_down_pressed() {
    if option_on!("page_down") {
        PAGE_DOWN.store(1, Relaxed);
    }
}

/// The screen loop's end check (`ScreenManager::monitor`, before the −7 test): a pending Page Down is taken and ends
/// the loop as −7 does.
pub(crate) fn page_down_taken() -> bool {
    if PAGE_DOWN.swap(0, Relaxed) == 0 {
        return false;
    }
    static LOGGED: AtomicU32 = AtomicU32::new(0);
    log_once(&LOGGED, "page_down: a Page Down ended the screen loop");
    true
}

/// The record and the `subs` flag of a season row's statistics on the history tab (`e` the row's entry): the original
/// `e + 4` with the substitute appearances in brackets; "History: apps summed" (`CombineApps`) without the brackets;
/// "History: league apps" (`CombineAppsLeagueOnly`, which carries CombineApps' byte) the league record at `e - 0xa8`
/// without the brackets.
pub(crate) fn history_season_record(e: u32) -> (u32, u32) {
    static LOGGED: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
    if option_on!("combine_apps_league") {
        log_once(&LOGGED[0], "combine_apps_league: the history's seasons from the league record, apps summed");
        (e - 0xa8, 0)
    } else if option_on!("combine_apps") {
        log_once(&LOGGED[1], "combine_apps: the history's appearances summed");
        (e + 4, 0)
    } else {
        (e + 4, 1)
    }
}

/// "Fonts one size up" (`Increase_Font_Size_By_1`): an item's font (field 11 of `Display::add_item`) one up, 7 at most
/// (the patch's signed test: one up below 8, else 7).
pub(crate) fn font_plus_one(font: u32) -> u32 {
    static LOGGED: AtomicU32 = AtomicU32::new(0);
    log_once(&LOGGED, "font_plus_one: the items' fonts one size up");
    let up = (font as i32).wrapping_add(1);
    if up < 8 { up as u32 } else { 7 }
}

/// The 12 colours (RGB 565) of "Highlight in search" (`TapaniHighlightPlayersInSearch`, its table at 0x9663b6): grey to
/// white, then yellow to orange. Index −1 reads the patch's code bytes before the table (0x90c3).
const SEARCH_COLOURS_565: [u16; 13] = [0x90c3, 0x8410, 0x9492, 0xa514, 0xb596, 0xc618, 0xd69a, 0xe71c, 0xf79e, 0xffff, 0xffdc, 0xff90, 0xfc00];

/// "Highlight in search": the name colour of a person in the search list who has no other colour: without a player
/// sheet the original's ([0xae3184]); a player by the sum of his 31 attributes (`staff_compute_player_attribute`, the
/// real values, not masked): sum × 5 / 256 − 1 into the table (past its end, the last colour).
pub(crate) unsafe fn search_highlight_colour(p: Staff) -> u16 {
    if p.player().is_null() {
        return read_u16(0xae3184);
    }
    static LOGGED: AtomicU32 = AtomicU32::new(0);
    log_once(&LOGGED, "search_highlight: the search's players coloured by their attributes");
    let sum: u32 = (1..=31).map(|i| exe::staff_compute_player_attribute(p, p.player(), i) as u32).sum();
    let index = ((sum * 5) >> 8) as u32; // the patch's index + 1
    pixel_565(SEARCH_COLOURS_565[index.min((SEARCH_COLOURS_565.len() - 1) as u32) as usize])
}

/// The values of the offer drop-downs (the bid screen's three and the transfer status screen's): the original ten
/// (`TS_FEE_STEPS`, 0 to 20m), or the 13 of "Offer values to 75m" (`GiveMoreOptionsInOfferDropDown`) or of "Offer values
/// to 175m" (`GiveMoreOptionsInOfferDropDownV2`, the same bytes written later: it wins with both on).
pub(crate) fn offer_steps() -> &'static [u32] {
    const TO_75M: [u32; 13] = [0, 100000, 250000, 500000, 1000000, 2500000, 5000000, 10000000, 15000000, 20000000, 30000000, 50000000, 75000000];
    const TO_175M: [u32; 13] = [0, 100000, 500000, 1000000, 5000000, 15000000, 30000000, 50000000, 75000000, 100000000, 125000000, 150000000, 175000000];
    static LOGGED: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
    if option_on!("offer_values_175m") {
        log_once(&LOGGED[0], "offer_values_175m: the offer drop-downs to 175m");
        &TO_175M
    } else if option_on!("offer_values_75m") {
        log_once(&LOGGED[1], "offer_values_75m: the offer drop-downs to 75m");
        &TO_75M
    } else {
        &TS_FEE_STEPS
    }
}

/// The scoreboard of the match screen and the match details: the names' right / left edges and text style, the
/// scores' rectangles and the aggregate line's right edge.
pub(crate) struct Scoreboard {
    pub(crate) home_name_x2: u32,
    pub(crate) away_name_x1: u32,
    pub(crate) name_style: u32,
    pub(crate) home_score: [u32; 4],
    pub(crate) away_score: [u32; 4],
    pub(crate) aggregate_x2: u32,
}

/// The original scoreboard, or "Other scoreboard" (`ScoreboardPatch`): the two scores side by side in the middle
/// (0x194..0x1bc and 0x1bf..0x1e8, as tall as the names), the names up to them in style 0 (aligned to the scores), the
/// aggregate line to 0x311.
pub(crate) fn scoreboard() -> &'static Scoreboard {
    const ORIGINAL: Scoreboard = Scoreboard { home_name_x2: 0x1bc, away_name_x1: 0x1be, name_style: 1, home_score: [0x18f, 0xf, 0x1b7, 0x41], away_score: [0x2e9, 0xf, 0x311, 0x41], aggregate_x2: 0x2e4 };
    const PATCHED: Scoreboard = Scoreboard { home_name_x2: 0x194, away_name_x1: 0x1e8, name_style: 0, home_score: [0x194, 0xa, 0x1bc, 0x46], away_score: [0x1bf, 0xa, 0x1e8, 0x46], aggregate_x2: 0x311 };
    if option_on!("scoreboard") {
        static LOGGED: AtomicU32 = AtomicU32::new(0);
        log_once(&LOGGED, "scoreboard: the scores side by side between the names");
        &PATCHED
    } else {
        &ORIGINAL
    }
}

/// "Show hidden attributes" (`addadditionalcolumns`): the rows it adds to the player attribute table, after the 36 of
/// the original, in the order of its routine (`HIDDEN_NAMES`; its "Ambition" text is never shown).
pub(crate) const HIDDEN_ROWS: u32 = 11;

/// Their names: in English the patch's own, and in Portuguese.
static HIDDEN_NAMES: [[&[u8]; 2]; HIDDEN_ROWS as usize] = [
    [b"Adaptability\0", b"Adaptabilidade\0"],
    [b"Big Matches\0", b"Jogos decisivos\0"],
    [b"Consistency\0", b"Regularidade\0"],
    [b"Corners\0", b"Escanteios\0"],
    [b"Dirtiness\0", b"Jogo sujo\0"],
    [b"Fitness\0", b"Preparo natural\0"],
    [b"Injury Prone\0", b"Les\xf5es\0"],
    [b"Loyalty\0", b"Lealdade\0"],
    [b"One on Ones\0", b"Um contra um\0"],
    [b"Penalties\0", b"P\xeanaltis\0"],
    [b"Versatility\0", b"Versatilidade\0"],
];

/// The column weights of the 8-column table: in English (languages 0 and 1) name 3 and value 2 (`addadditionalcolumns`);
/// in the other languages, whose names are longer, the first two values 1 (`addadditionalcolumns_italy`, "Secret
/// Attributes Tighter Spacing For Italian Language", which the patcher offers for Italian only).
pub(crate) unsafe fn hidden_attribute_weights() -> [u8; 8] {
    if read_i32(G_LANGLIB_LANGUAGE) > 1 { [3, 1, 3, 1, 3, 2, 3, 2] } else { [3, 2, 3, 2, 3, 2, 3, 2] }
}

/// The name of hidden attribute `i` (0..11), with its zero.
pub(crate) fn hidden_name(i: u32, lang: Lang) -> &'static [u8] {
    HIDDEN_NAMES[i as usize][lang as u32 as usize]
}

/// Hidden row `i` (0..11) of player `p`: its name (a C string) and its value.
pub(crate) unsafe fn hidden_attribute_row(i: u32, p: Staff) -> (u32, u8) {
    static LOGGED: AtomicU32 = AtomicU32::new(0);
    log_once(&LOGGED, "hidden_attributes: the player screen with the hidden attributes");
    (hidden_name(i, central_gate::language()).as_ptr() as u32, hidden_attribute(i, p))
}

/// Hidden attribute `i` (0..11) of player `p`, read as the patch reads it: the person's adaptability and loyalty, the
/// player sheet's consistency, corners, dirtiness, important matches, injury proneness, natural fitness and versatility as
/// they are, one on ones through `player_attribute_rating_with_scaled_ability` (`player_attribute_rating` for a
/// goalkeeping rating of 14 or more) and penalties through `player_attribute_rating`.
pub(crate) unsafe fn hidden_attribute(i: u32, p: Staff) -> u8 {
    use player_sheet as ps;
    let sheet = p.player().addr();
    let byte = |at: u32| read_u8(sheet + at);
    match i {
        0 => p.adaptability() as u8,
        1 => byte(ps::IMPORTANT_MATCHES),
        2 => byte(ps::CONSISTENCY),
        3 => byte(ps::CORNERS),
        4 => byte(ps::DIRTINESS),
        5 => byte(ps::NATURAL_FITNESS),
        6 => byte(ps::INJURY_PRONENESS),
        7 => p.loyalty() as u8,
        8 => {
            let v = byte(ps::ONE_ON_ONES) as i8 as i32 as u32;
            if (read_i8(sheet + ps::GOALKEEPER) as i32) < 0xe {
                exe::player_attribute_rating_with_scaled_ability(sheet, v)
            } else {
                exe::player_attribute_rating(sheet, v)
            }
        }
        9 => exe::player_attribute_rating(sheet, byte(ps::PENALTIES) as i8 as i32 as u32),
        _ => byte(ps::VERSATILITY),
    }
}
