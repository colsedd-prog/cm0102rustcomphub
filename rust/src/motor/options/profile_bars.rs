//! Option `profile_layout`: the attributes of a player with a bar beside each number, and a second page that reads them: the places
//! where he plays, on the game's pitch, and a note out of a hundred for each of them and for each part of his game. A note is a sum
//! of what the profile shows. It is not the game's own judgement, and the page says so.
use super::central_gate::language;
use super::central_names::text as from_game;
use super::opt_club::tr;
use super::opt_screen::{font_for, text, AT_LEFT, BARE, CENTRE, FILLED};
use super::*;
use cm0102_central::database::bytes;
use player_sheet as ps;

pub(crate) static OPTIONS: &[GameOption] = &[GameOption { key: "profile_layout", label: "Profile with bars", choices: &["Original", "Bars", "Bars and analysis"] }];

/// The id of the button that turns the page, and the parameter of the screen that says which one is on (0 when a profile opens).
const TURN: u32 = 0x660;
const PAGE: u32 = 0x28;

/// The sides of the page: the ones of the game's own table of the attributes.
const LEFT: i32 = 0x6e;
const RIGHT: i32 = 0x30c;
/// The rows of a column of attributes.
const ROWS: i32 = 13;
/// The part of a line for the number, and the space around it.
const NUMBER: i32 = 24;
const GAP: i32 = 5;
/// Where the words end on the right.
const AT_RIGHT: u32 = 0x40;

/// A line of the page: a name, and a number with its bar or some words.
#[derive(Default)]
struct Line {
    name: String,
    words: String,
    bar: Option<Bar>,
    /// The club the words open.
    club: u32,
}

/// A number, the most it is, and whether a high one is bad.
#[derive(Clone, Copy)]
struct Bar {
    value: i32,
    most: i32,
    bad: bool,
}

impl Bar {
    /// The colour: green from three quarters of the most on, yellow from half, orange below. An attribute over 20 is blue, the
    /// deeper the higher.
    fn colour(self) -> [u32; 3] {
        if self.value > self.most {
            let over = (self.value - self.most).min(self.most) as u32 * 0x90 / self.most as u32;
            return [0x50 - over * 0x50 / 0x90, 0xb0 - over, 0xff];
        }
        let good = if self.bad { self.most - self.value } else { self.value };
        match good * 4 / self.most {
            3.. => [0x38, 0xb8, 0x38],
            2 => [0xe0, 0xc8, 0x20],
            _ => [0xe0, 0x78, 0x18],
        }
    }

    /// How much of a line of `room` it takes.
    fn length(self, room: i32) -> i32 {
        self.value.clamp(0, self.most) * room / self.most
    }
}

impl Line {
    /// A number of the profile, or a dash for one the manager does not know.
    fn number(name: String, value: Option<i32>, most: i32) -> Line {
        Line { name, words: value.map_or("-".to_string(), |v| v.to_string()), bar: value.map(|value| Bar { value, most, bad: false }), club: 0 }
    }

    /// Draws it: `[left, top, right, bottom]`, the first `name` of it for the name.
    unsafe fn draw(&self, [x1, y1, x2, y2]: [i32; 4], name: i32, font: u32) {
        let from = x1 + name;
        text([x1, y1, from, y2], BARE, 0, AT_LEFT, font, job_colour(G_GUI_COLOUR_PALE_GREY), &self.name);
        let Some(bar) = self.bar else {
            let place = [if self.name.is_empty() { x1 } else { from }, y1, x2, y2];
            let font = font_for(&self.words, place, 1, font);
            let ink = job_colour(if self.club != 0 || self.name.is_empty() { PROFILE_COLOUR_3152 } else { JOB_COLOUR_BDD4 });
            if self.club != 0 {
                opt_screen::button(place, BARE, 0, font, ink, &self.words, 0x7d5, self.club as u32);
            } else {
                text(place, BARE, 0, if self.words == "-" { CENTRE } else { AT_LEFT }, font, ink, &self.words);
            }
            return;
        };
        // the numbers as the options about them have them
        let ink = if option_on!("coloured_attributes") && bar.most == 20 { read_u16(opt_interface::colour_at(opt_interface::attribute_colour(bar.value))) as u32 } else { job_colour(G_GUI_COLOUR_YELLOW) };
        text([from, y1, from + NUMBER, y2], BARE, 0, AT_RIGHT, font, ink, &self.words);
        let (from, middle) = (from + NUMBER + GAP, (y1 + y2) / 2);
        let [r, g, b] = bar.colour();
        for (to, [r, g, b]) in [(x2, [0x28; 3]), (from + bar.length(x2 - from), [r, g, b])] {
            if to > from {
                text([from, middle - 3, to, middle + 2], FILLED, exe::graphics_rgb_to_pixel(r, g, b, 0), AT_LEFT, 1, 0, "");
            }
        }
    }
}

/// The value of the option; a profile without attributes (`blind_mode`) has no second page, which would tell of them.
fn layout() -> u32 {
    option_value!("profile_layout").min(if option_on!("blind_mode") { 1 } else { 2 })
}

/// Whether a profile shows its attributes (and not somebody's other side, nor the matches a scout saw).
unsafe fn has_attributes(p: Staff) -> bool {
    match get_screen_param(4) {
        0 => true,
        2 => exe::scout_manager_find_club_search_entry(read_usize(G_SCOUT_MANAGER), p) == 0,
        _ => false,
    }
}

/// In the first place of the table of the statistics, on the page of the attributes: the button that goes to the other page. `false`: the
/// place is free, for the profile is the game's own.
pub(crate) unsafe fn beside_the_statistics(table: u32, p: Staff) -> bool {
    let layout = layout();
    if layout == 2 && has_attributes(p) {
        let words = if get_screen_param(PAGE) == 0 { tr("Analysis  >", "Análise  >") } else { tr("<  Attributes", "<  Atributos") };
        profile_cell_button(table, 0, 0, 0x30, colour_word(G_GUI_COLOUR_DARK_BLUE), 0xc, 1, colour_word(G_GUI_COLOUR_PALE_GREY), bytes(words).as_ptr() as u32, TURN as u32, 0);
    }
    layout != 0 && has_attributes(p)
}

/// The answer to an item of the profile; `None` for one that is not the button.
pub(crate) unsafe fn answer(id: u32) -> Option<i32> {
    (id == TURN).then(|| {
        set_screen_param(PAGE, 1 - get_screen_param(PAGE).min(1));
        -11
    })
}

/// In the place of the game's table of the attributes, between two heights, once its lines are known; `false`: the game draws its own.
pub(crate) unsafe fn draw(top: i32, bottom: i32, p: Staff, manager: Staff) -> bool {
    let layout = layout();
    if layout == 0 {
        return false;
    }
    for _ in 0..2 {
        // each makes what is behind darker
        profile_area(LEFT as u32, top as u32, RIGHT as u32, bottom as u32, 1, 0, 1, 0, 2, 0, u32::MAX);
    }
    if layout == 2 && get_screen_param(PAGE) != 0 {
        analysis(top, bottom, p, manager);
        return true;
    }
    let columns = attributes(p);
    let (width, height) = ((RIGHT - LEFT) / columns.len() as i32, (bottom - top) / ROWS);
    let name = width - 12 - NUMBER - GAP - if columns.len() > 3 { 34 } else { 62 };
    let font = columns.iter().flatten().map(|line| font_for(&line.name, [0, 0, name, height], 1, 2)).min().unwrap_or(1);
    for (c, lines) in columns.iter().enumerate() {
        let x = LEFT + 8 + c as i32 * width;
        for (k, line) in lines.iter().enumerate() {
            let y = top + k as i32 * height;
            line.draw([x, y, x + width - 12, y + height], name, font);
        }
    }
    true
}

/// The lines of the page of the attributes, by its columns: what the game's table has, in its order, both abilities and the hidden ones
/// when their options are on.
unsafe fn attributes(p: Staff) -> Vec<Vec<Line>> {
    let as_written = |k: u32| from_game(profile_row(k));
    let mut lines: Vec<Line> = (0..31).map(|k| shown(as_written(k), read_u8(profile_row(k) + PROFILE_ROW_VALUE))).collect();
    let mut last = lines.split_off((2 * ROWS as u32) as usize);
    let second = lines.split_off(ROWS as u32 as usize);

    let mut words = [0u8; 0x100];
    let mut extra = |k: u32| {
        profile_extra_row_text(read_u8(profile_row(k) + PROFILE_ROW_VALUE), p, words.as_mut_ptr() as u32);
        Line { name: as_written(k), words: from_game(words.as_ptr() as u32), ..Line::default() }
    };
    last.extend((31..35).map(&mut extra)); // the foot, the form, the morale and the condition
    if exe::injury_get_player_injury_status(read_usize(G_INJURY), p) != 2 {
        let condition = exe::injury_get_condition(read_usize(G_INJURY), p, 1) as i32;
        last[8] = Line::number(format!("{} (%)", last[8].name), Some(condition), 100);
    }
    if let Some(abilities) = opt_profile::abilities(p) {
        for (value, name) in abilities.iter().zip([tr("CA (current)", "CA (atual)"), tr("PA (potential)", "PA (potencial)")]) {
            last.push(Line::number(name.to_string(), *value, 200));
        }
    }
    last.extend(loan(p));
    let mut columns = vec![lines, second, last];
    if option_on!("hidden_attributes") {
        columns.push((0..opt_interface::HIDDEN_ROWS).map(|k| {
            let mut line = shown(from_game(opt_interface::hidden_name(k, language()).as_ptr() as u32), opt_interface::hidden_attribute(k, p));
            if let (4 | 6, Some(bar)) = (k, &mut line.bar) {
                bar.bad = true; // dirtiness and proneness to injuries
            }
            line
        }).collect());
    }
    columns
}

/// The line of an attribute, by its byte in the table: with stars or with nothing where those options ask for it, and no bar then.
unsafe fn shown(name: String, value: u8) -> Line {
    let value = Some(value as i8 as i32).filter(|v| *v >= 0);
    let line = Line::number(name, value, 20);
    match value {
        Some(v) if option_on!("attribute_stars") => Line { words: "*".repeat(match v { ..=5 => 1, 6..=9 => 2, 10..=13 => 3, 14..=17 => 4, _ => 5 }), bar: None, ..line },
        Some(_) if option_on!("blind_mode") => Line { words: String::new(), bar: None, ..line },
        _ => line,
    }
}

/// Whose player on loan he is, or that he leaves for nothing, in the words of the game's table.
unsafe fn loan(p: Staff) -> Option<Line> {
    let lang = staff_tab_lang();
    let mut said = None;
    if exe::contract_manager_get_loan_contract(read_usize(G_CONTRACT_MANAGER), p) != 0 {
        let (contract, club) = contract_tab_lookup(p);
        if !contract.is_null() && club != 0 {
            let gender = read_i8(club + club::SHORT_GENDER_NAME) as i32;
            lang(JOB_TEXT, 0xa85834u32, gender, gender, club + club::SHORT_NAME); // "On loan from {}<%s - Club>{}"
            said = Some(club);
        }
    }
    if said.is_none() && exe::transfer_manager_is_queued_for_free_transfer(read_usize(G_TRANSFER_MANAGER), p) != 0 {
        lang(JOB_TEXT, 0xa85820u32); // "Given free transfer"
        said = Some(0);
    }
    said.map(|club| Line { words: from_game(JOB_TEXT), club, ..Line::default() })
}

// The second page.

/// A place on the pitch: its name in the game, where the sheet of a player has how good he is there, its line on the pitch, and
/// the attributes it asks for, by their numbers in the game: the first three count three times.
struct Place {
    name: Option<(u32, u32, bool, u32)>,
    at: u32,
    line: u32,
    asks: [u8; 8],
}

static PLACES: [Place; 8] = [
    // handling, reflexes, agility; anticipation, decisions, positioning, jumping, passing
    Place { name: Some(POSITION_GOALKEEPER), at: ps::GOALKEEPER, line: 1, asks: [14, 24, 3, 4, 9, 23, 17, 22] },
    // positioning, marking, tackling; anticipation, pace, heading, decisions, passing
    Place { name: Some(POSITION_SWEEPER), at: ps::SWEEPER, line: 2, asks: [23, 19, 28, 4, 21, 15, 9, 22] },
    // marking, tackling, positioning; heading, strength, anticipation, decisions, jumping
    Place { name: Some(POSITION_DEFENDER), at: ps::DEFENDER, line: 4, asks: [19, 28, 23, 15, 27, 4, 9, 17] },
    // the wing back: crossing, pace, tackling; stamina, passing, off the ball, work rate, positioning
    Place { name: None, at: ps::WING_BACK, line: 8, asks: [8, 21, 28, 26, 22, 20, 31, 23] },
    // tackling, positioning, passing; anticipation, decisions, stamina, teamwork, work rate
    Place { name: Some(POSITION_DEFENSIVE_MIDFIELDER), at: ps::DEFENSIVE_MIDFIELDER, line: 8, asks: [28, 23, 22, 4, 9, 26, 29, 31] },
    // passing, creativity, decisions; technique, teamwork, stamina, anticipation, work rate
    Place { name: Some(POSITION_MIDFIELDER), at: ps::MIDFIELDER, line: 0x10, asks: [22, 7, 9, 30, 29, 26, 4, 31] },
    // creativity, passing, off the ball; technique, dribbling, decisions, finishing, flair
    Place { name: Some(POSITION_ATTACKING_MIDFIELDER), at: ps::ATTACKING_MIDFIELDER, line: 0x20, asks: [7, 22, 20, 30, 11, 9, 12, 13] },
    // finishing, off the ball, anticipation; technique, decisions, pace, heading, strength
    Place { name: Some(POSITION_STRIKER), at: ps::ATTACKER, line: 0x40, asks: [12, 20, 4, 30, 9, 21, 15, 27] },
];

/// The parts of a player's game, with the attributes of each.
static PARTS: [([&str; 2], &[u8]); 6] = [
    (["Technique", "Técnica"], &[22, 30, 11, 7]),      // passing, technique, dribbling, creativity
    (["Defending", "Defesa"], &[19, 28, 23, 4]),       // marking, tackling, positioning, anticipation
    (["Attacking", "Ataque"], &[12, 20, 13, 18]),      // finishing, off the ball, flair, long shots
    (["Physical", "Físico"], &[1, 3, 21, 27, 26]),     // acceleration, agility, pace, strength, stamina
    (["Mental", "Mental"], &[4, 9, 10, 29]),           // anticipation, decisions, determination, teamwork
    (["Goalkeeping", "Goleiro"], &[14, 24, 3, 23]),    // handling, reflexes, agility, positioning
];

/// The note, from 0 to 100, of some attributes with what each one counts: all of them at 1 give 0, and at 20 give 100. `None` when the
/// manager does not know one of them.
fn note(of: impl Iterator<Item = (Option<i32>, i32)>) -> Option<i32> {
    let (mut sum, mut whole) = (0, 0);
    for (value, counts) in of {
        sum += (value?.clamp(1, 20) - 1) * counts;
        whole += 19 * counts;
    }
    Some((sum * 100 + whole / 2) / whole)
}

/// How well he must play somewhere to have it on the page, and to have it in green.
const FAIR: i32 = 10;
const GOOD: i32 = 15;

unsafe fn analysis(top: i32, bottom: i32, p: Staff, manager: Staff) {
    let sheet = p.player().addr();
    let good_at = |at: u32| read_i8(sheet + at) as i32;
    let known = |i: u8| {
        let v = if read_u8(G_ATTRIBUTE_MASKING_ENABLED) != 0 { exe::staff_get_player_attribute_for_viewer(manager, p, i as u32) } else { exe::staff_compute_player_attribute(p, p.player(), i as u32) };
        Some(v as i8 as i32).filter(|v| *v >= 0)
    };
    // on the larger screen a step across is longer than a step down
    let across = |n: i32| if display_coords_scaled() { n * exe_immediate(0x601e7e as *const i32) / exe_immediate(0x601e62 as *const i32) } else { n };
    let high = bottom - top - 8;
    let (x1, y1, y2) = (LEFT + 6, top + 4, bottom - 4);
    let x2 = x1 + across(high * 2 / 3);
    let (mut pitch, mut point) = ([0i32; 4], [0i32; 2]);
    let ([left, up, right, down], [x, y]) = (&mut pitch, &mut point);
    draw_pitch(x1, y1, x2, y2, left, up, right, down, 0, u32::MAX, high as f32 / 105.0);
    let (mut notes, mut dots) = (Vec::new(), Vec::new());
    for place in PLACES.iter().filter(|place| good_at(place.at) >= FAIR) {
        let sides: &[(u32, u32)] = if place.line == 1 { &[(ps::GOALKEEPER, 0)] } else { &[(ps::LEFT_SIDE, 0x80), (ps::CENTRAL, 0x200), (ps::RIGHT_SIDE, 0x800)] };
        for (side, column) in sides.iter().filter(|(side, _)| good_at(*side) >= FAIR) {
            get_pitch_point_for_position_flags(place.line | column, x1, y1, x2, y2, x, y, 0);
            dots.push((good_at(place.at).min(good_at(*side)) >= GOOD, *x, *y));
        }
        notes.push((place_name(place), note(place.asks.iter().enumerate().map(|(k, i)| (known(*i), if k < 3 { 3 } else { 1 })))));
    }
    // two places may be at one point, the wing back and the defensive midfielder: the better one is over the other
    dots.sort();
    for (good, x, y) in dots {
        let [r, g, b] = if good { [0x38, 0xd0, 0x38] } else { [0xe8, 0xd0, 0x20] };
        let place = [x - 7, y - 7, x + 7, y + 7].map(|n| n as u32);
        let k = tel26_add_item(current_human_display(), [1, place[0], place[1], place[2], place[3], 0, 0, 0x10030, exe::graphics_rgb_to_pixel(r, g, b, 0), 0, 0, 0, job_colour(G_GUI_COLOUR_BLACK), 0, 0, 0, 0, u32::MAX]) as i16;
        if k >= 0 {
            // the game only fills a circle that is as wide as it is high, and the larger screen makes everything wider
            use display_item::{X1, X2, Y1, Y2};
            let item = display_item_at(current_human_display(), k);
            let [x1, y1, x2, y2] = [X1, Y1, X2, Y2].map(|at| read_i32(item + at));
            let (x, y, half) = ((x1 + x2) / 2, (y1 + y2) / 2, (y2 - y1) / 2);
            for (at, v) in [(X1, x - half), (Y1, y - half), (X2, x + half), (Y2, y + half)] {
                write_i32(item + at, v);
            }
        }
    }
    let parts = PARTS.iter().map(|(name, of)| (tr(name[0], name[1]).to_string(), note(of.iter().map(|i| (known(*i), 1))))).collect();

    let (from, high) = (x2 + 0x10, (bottom - top - 4) / 11);
    let middle = from + (RIGHT - from) * 55 / 100;
    let lists: [([i32; 2], &str, Vec<(String, Option<i32>)>); 2] = [([from, middle - 0x10], tr("By place, out of 100", "Por posição, até 100"), notes), ([middle, RIGHT - 0xa], tr("By part, out of 100", "Por área, até 100"), parts)];
    for ([x1, x2], title, lines) in lists {
        let place = [x1, top + 4, x2, top + 4 + high];
        text(place, BARE, 0, AT_LEFT, font_for(title, place, 1, 3), job_colour(G_GUI_COLOUR_YELLOW), title);
        let name = (x2 - x1) * 52 / 100;
        let font = lines.iter().map(|(words, _)| font_for(words, [0, 0, name, high], 1, 2)).min().unwrap_or(1);
        for (k, (words, value)) in lines.into_iter().enumerate() {
            let y = top + 4 + high * (k as i32 + 1) + 4;
            Line::number(words, value, 100).draw([x1, y, x2, y + high], name, font);
        }
    }
    let (words, place) = (tr("Estimates from the attributes on the profile. The game does not go by them.", "Estimativas, feitas dos atributos do perfil. O jogo não se guia por elas."), [from, bottom - 4 - high, RIGHT - 0xa, bottom - 4]);
    text(place, BARE, 0, AT_LEFT, font_for(words, place, 1, 2), job_colour(G_GUI_COLOUR_PALE_GREY), words);
}

/// The name of a place in the words the game has for it.
unsafe fn place_name(place: &Place) -> String {
    let Some((_, name, empty, _)) = place.name else { return tr("Wing Back", "Ala").to_string() };
    if empty {
        staff_tab_lang()(JOB_TEXT, name, 0xad9c64u32);
    } else {
        staff_tab_lang()(JOB_TEXT, name);
    }
    from_game(JOB_TEXT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_notes() {
        let of = |values: &[Option<i32>], counts: &[i32]| note(values.iter().copied().zip(counts.iter().copied()));
        assert_eq!((of(&[Some(20); 4], &[1; 4]), of(&[Some(1); 4], &[1; 4]), of(&[Some(35); 4], &[1; 4])), (Some(100), Some(0), Some(100)), "from 1 to 20, and no more over it");
        assert_eq!(of(&[Some(20), Some(1)], &[3, 1]), Some(75), "the first ones count more");
        assert_eq!(of(&[Some(20), None], &[1, 1]), None, "one that is not known");
        for (asks, name) in PLACES.iter().map(|p| (&p.asks[..], "a place")).chain(PARTS.iter().map(|p| (p.1, p.0[0]))) {
            assert!(asks.iter().enumerate().all(|(k, i)| (1..=31).contains(i) && !asks[..k].contains(i)), "{name}: an attribute of the game, once");
        }
    }

    #[test]
    fn the_bars() {
        let bar = |value, bad| Bar { value, most: 20, bad };
        let [green, yellow, orange] = [15, 10, 9].map(|v| bar(v, false).colour());
        assert!(green != yellow && yellow != orange && bar(14, false).colour() == yellow && bar(20, false).colour() == green);
        assert_eq!([5, 10, 19].map(|v| bar(v, true).colour()), [green, yellow, orange], "a high number is bad in some");
        assert!(bar(21, false).colour()[2] == 0xff && bar(40, false).colour()[1] < bar(21, false).colour()[1], "over 20, a deeper blue");
        assert_eq!([0, 10, 20, 30, -7].map(|v| bar(v, false).length(60)), [0, 30, 60, 60, 0]);
    }
}
