//! The screen of the training by sessions (`opt_club_training`), in the place of the game's: a page of the players, each with his
//! three sessions, and one of the coaches, each with his groups; a group opens in a page of its own. The game's screen, for the
//! schedules that go on underneath, is a page more. What is changed counts with OK alone.
use super::central_gate::language;
use super::central_table::turned;
use super::opt_club::is_human;
use super::opt_club_training::*;
use super::opt_screen::{button, entry, font_for, foot_buttons, menu_of, text, AT_LEFT, BARE, BUTTON, CENTRE, FILLED, FRAMED};
use super::*;
use cm0102_central::database::bytes;
use cm0102_central::lang::{pick, Lang};
use std::sync::{Mutex, MutexGuard};

/// The ids of its items.
const TAB: u32 = 0x680;
const MARK: u32 = 0x681; // a player, by his place in the plan
const MARK_ALL: u32 = 0x682;
const SHOW: u32 = 0x683;
const SEND: u32 = 0x684; // player << 12 | session << 8 | to whom
const SEND_MARKED: u32 = 0x685;
const AFTER_MATCH: u32 = 0x686;
const ASSISTANT: u32 = 0x687;
const EDIT: u32 = 0x688; // coach << 8 | session
const KIND: u32 = 0x689;
const INTENSITY: u32 = 0x68a;
const ATTRIBUTE: u32 = 0x68b;
const CANCEL: u32 = 0x68c;
const OK: u32 = 0x68d;
const ARROWS: u32 = 0x690;

/// Whom the page of the players shows, after the kinds of what they play (0 is everybody).
const WITHOUT: u32 = 6;
const TOO_MUCH: u32 = 7;

/// What the manager is changing.
struct Draft {
    club: Club,
    plan: Plan,
    /// The coaches, the assistant first.
    coaches: Vec<i32>,
    /// The places of the players in the plan, in the order of their names.
    order: Vec<u32>,
    marked: Vec<u32>,
    shows: u32,
    page: u32,
    coaches_page: bool,
    group: Option<Group>,
    said: Option<No>,
}

/// One for each club whose manager opened the screen: with two managers in a game, each goes back to his own. The club is in the parameter 0
/// of the screen.
static DRAFTS: Mutex<Vec<Draft>> = Mutex::new(Vec::new());
/// The game's own screen was asked for.
static THE_GAMES: AtomicBool = AtomicBool::new(false);

fn drafts() -> MutexGuard<'static, Vec<Draft>> {
    DRAFTS.lock().unwrap_or_else(|e| e.into_inner())
}

unsafe fn name(p: i32) -> String {
    let mut text = [0u8; 200];
    exe::database_format_staff_name(staff_at(p as i32), text.as_mut_ptr() as u32, text.len() as u32, 3);
    central_names::text(text.as_ptr() as u32)
}

/// Opens it for a club, in the place of the game's screen; false when that one is to open.
pub(crate) unsafe fn opens(club: u32) -> bool {
    let club = Club(club);
    if !on() || THE_GAMES.swap(false, Relaxed) || club.is_null() || !is_human(club) {
        return false;
    }
    if exe::screenmanager_open_screen(SCREEN_MANAGER, build as *const () as u32, answer as *const () as u32, 1, 0u32, 0) == 0 {
        return true;
    }
    set_screen_param(0, club.addr());
    let plan = plan_of(club);
    let mut order: Vec<u32> = (0..plan.players.len()).filter(|k| of_the_first_team(staff_at(plan.players[*k].id as i32))).map(|x| x as u32).collect();
    order.sort_by_cached_key(|k| name(plan.players[*k as usize].id).to_lowercase());
    let mut coaches: Vec<i32> = Vec::new();
    plan.groups.iter().for_each(|g| if !coaches.contains(&g.coach) { coaches.push(g.coach) });
    let mut drafts = drafts();
    drafts.retain(|d| d.club != club);
    drafts.push(Draft { club, plan, coaches, order, marked: Vec::new(), shows: 0, page: 0, coaches_page: false, group: None, said: None });
    true
}

impl Draft {
    /// The players the page shows, by their places in the plan.
    unsafe fn shown(&self) -> Vec<u32> {
        let is = |k: &&u32| {
            let p = &self.plan.players[**k as usize];
            match self.shows {
                0 => true,
                WITHOUT => p.with.iter().all(|to| *to < 0),
                TOO_MUCH => self.plan.work(&p.with) > 2 * bears(staff_at(p.id as i32)),
                kind => plays(staff_at(p.id as i32)) as u32 + 1 == kind,
            }
        };
        self.order.iter().filter(is).copied().collect()
    }

    /// Whom a choice of a list means, and back.
    fn to(&self, choice: u32) -> i32 {
        match choice {
            0 => REST,
            1 => GENERAL,
            n => self.coaches[(n - 2) as usize],
        }
    }

    fn send(&mut self, who: &[u32], period: u32, choice: u32) {
        let ids: Vec<i32> = who.iter().map(|k| self.plan.players[*k as usize].id).collect();
        self.said = self.plan.send(&ids, period, self.to(choice)).err();
    }

    /// The list of who may take a session: a rest, the manager, the coaches with what each does and his room.
    unsafe fn choices(&self, menu: u32, period: u32, now: Option<i32>, id: u32, value: u32, lang: Lang) {
        let whom = [pick(lang, "Rest", "Descanso"), pick(lang, "General training", "Treino geral")];
        for (n, words) in whom.into_iter().enumerate() {
            entry(menu, words, now == Some(self.to(n as u32)), id, value | n as u32);
        }
        for (n, coach) in self.coaches.iter().enumerate() {
            let Some(g) = self.plan.group(*coach, period) else { continue };
            let size = self.plan.size(*coach, period);
            let room = if Plan::room(g.kind) > ROOM { size.to_string() } else { format!("{size}/{ROOM}") };
            let words = format!("{} - {} ({room})", surname(*coach), KINDS[g.kind as u32 as usize].0[lang as u32 as usize]);
            entry(menu, &words, now == Some(*coach), id, value | (n as u32 + 2));
        }
    }
}

unsafe fn surname(p: i32) -> String {
    name(p).split(',').next().unwrap_or_default().to_string()
}

/// The colour of a kind of training.
unsafe fn colour(kind: u8) -> u32 {
    let (r, g, b) = [(120, 30, 20), (60, 60, 120), (20, 95, 40), (140, 80, 0), (90, 20, 100), (0, 90, 110), (80, 80, 20), (100, 60, 40), (130, 20, 70), (60, 60, 60)][kind as u32 as usize];
    exe::graphics_rgb_to_pixel(r, g, b, 0) as u32
}

/// Draws it.
unsafe extern "C" fn build() {
    let lang = language();
    let drafts = drafts();
    let Some(d) = drafts.iter().find(|d| d.club.addr() == get_screen_param(0)) else { return };
    exe::background_set_section_picture(6, 0);
    let (mut fore, mut back) = (0u32, 0u32);
    exe::database_get_club_kit_colours(d.club, 1, &mut fore, &mut back);
    let title = format!("{} - {}", opt_club_scouts::club_name(d.club), pick(lang, "Training", "Treinos"));
    exe::screenmanager_add_screen_title(G_SCREEN_MANAGER, back, fore, bytes(&title).as_ptr() as u32);
    exe::menubar_build(4, 0);
    let [grey, pale, yellow] = [G_GUI_COLOUR_GREY, G_GUI_COLOUR_PALE_GREY, G_GUI_COLOUR_YELLOW].map(|c| job_colour(c));

    let tabs = [pick(lang, "Players", "Jogadores"), pick(lang, "Coaches", "Preparadores"), pick(lang, "The game's training", "Treino do jogo")];
    for (k, words) in tabs.into_iter().enumerate() {
        let at = [0x64 + 0xe7 * k as i32, 0x4f, 0x64 + 0xe7 * (k as i32 + 1) - 3, 0x73];
        let chosen = k == (d.coaches_page as u32 as usize);
        button(at, if chosen { FRAMED } else { BUTTON }, grey, font_for(words, at, 1, 2), if chosen { yellow } else { pale }, words, TAB, k as u32);
    }
    match d.group {
        Some(g) => group_page(d, &g, lang),
        None if d.coaches_page => coaches_page(d, lang),
        None => players_page(d, lang),
    }
    if let Some(no) = d.said {
        let words = match no {
            No::Room => pick(lang, "This coach has his 8 players in that session.", "Esse preparador já está com 8 jogadores nesse período."),
            No::Sessions => pick(lang, "This coach has his 2 sessions of the day.", "Esse preparador já trabalha em 2 períodos no dia."),
            No::Attributes => pick(lang, "Choose from 1 to 5 attributes.", "Escolha de 1 a 5 atributos."),
        };
        let at = [0x6e, 0x216, 0x278, 0x228];
        text(at, FILLED, exe::graphics_rgb_to_pixel(90, 20, 20, 0) as u32, CENTRE, font_for(words, at, 1, 2), yellow, words);
    }
    let words = if d.group.is_some() { [pick(lang, "Back", "Voltar"), "OK"] } else { [pick(lang, "Cancel", "Cancelar"), "OK"] };
    foot_buttons(words, [CANCEL, OK]);
}

/// Where the table is, in the 800 × 600 layout.
const TOP: i32 = 170;
const BOTTOM: i32 = 0x216 - 2;

/// The rows of a page: as many as fit with letters that do not grow with the screen, and no more than the game can draw.
unsafe fn rows() -> u32 {
    let wide = display_coords_scaled();
    let height = if wide { scale_y(BOTTOM - TOP) } else { BOTTOM - TOP };
    (height / if wide { 24 } else { 19 }).clamp(8, 26) as u32
}

unsafe fn players_page(d: &Draft, lang: Lang) {
    let rgb = |r, g, b| exe::graphics_rgb_to_pixel(r, g, b, 0) as u32;
    let [grey, pale, yellow, orange] = [G_GUI_COLOUR_GREY, G_GUI_COLOUR_PALE_GREY, G_GUI_COLOUR_YELLOW, G_GUI_COLOUR_ORANGE].map(|c| job_colour(c));
    let (dark, light, chosen, cyan, off) = (rgb(62, 62, 62), rgb(72, 72, 72), rgb(48, 40, 95), rgb(110, 235, 235), rgb(150, 150, 150));
    let shown = d.shown();
    let (rows, last) = (rows(), shown.len().saturating_sub(1) / (rows() as usize));
    let page = d.page.min(last as u32);

    // what is done to several
    let tool = |x: [i32; 2], words: &str, id: u32, menu: bool| {
        let at = [x[0], 0x7c, x[1], 0x90];
        button(at, BUTTON, grey, font_for(words, [x[0], 0x7c, x[1] - if menu { 0x10 } else { 0 }, 0x90], 1, 1), pale, words, id, 0)
    };
    let all = !shown.is_empty() && shown.iter().all(|k| d.marked.contains(k));
    tool([110, 206], if all { pick(lang, "Unmark all", "Desmarcar") } else { pick(lang, "Mark all", "Marcar todos") }, MARK_ALL, false);
    let menu = menu_of(tool([209, 289], pick(lang, "Show", "Filtrar"), 0, true), true);
    let mut shows = vec![pick(lang, "Everybody", "Todos")];
    shows.extend(KINDS[..5].iter().map(|k| k.0[lang as u32 as usize]));
    shows.extend([pick(lang, "Without a coach", "Sem preparador"), pick(lang, "With too much", "Passando do limite")]);
    for (n, words) in shows.into_iter().enumerate() {
        entry(menu, words, n == (d.shows as usize), SHOW, n as u32);
    }
    let menu = menu_of(tool([292, 422], pick(lang, "Train the marked", "Treino dos marcados"), 0, true), true);
    if d.marked.is_empty() {
        entry(menu, pick(lang, "Mark them first, by their names", "Marque antes, clicando nos nomes"), false, 0, 0);
    } else {
        for (period, words) in PERIOD_NAMES.iter().enumerate() {
            let list = menu_of(entry(menu, words[lang as u32 as usize], false, 0, 0), false);
            d.choices(list, period as u32, None, SEND_MARKED, (period as u32) << 8, lang);
        }
    }
    let after = [pick(lang, "After a match: as ever", "Após o jogo: normal"), pick(lang, "After a match: who played rests", "Após o jogo: quem jogou folga"), pick(lang, "After a match: all rest", "Após o jogo: todos folgam")];
    let menu = menu_of(tool([425, 640], after[d.plan.after_match as u32 as usize], 0, true), true);
    for (n, words) in after.into_iter().enumerate() {
        entry(menu, words, n == (d.plan.after_match as u32 as usize), AFTER_MATCH, n as u32);
    }
    tool([643, 780], pick(lang, "The assistant sets it up", "O auxiliar monta"), ASSISTANT, false);
    if last > 0 {
        exe::gui_add_page_buttons(780, 0x215, page as u32 + 1, last as u32 + 1, ARROWS, ARROWS + 1, ARROWS + 2, ARROWS + 3);
    }

    text([110, 0x94, 780, BOTTOM], FILLED, dark, AT_LEFT, 1, pale, "");
    let columns = [[110, 232], [232, 292], [292, 326], [326, 396], [396, 434], [434, 532], [532, 630], [630, 728], [728, 780]];
    let heads = [pick(lang, "Name", "Nome"), pick(lang, "Position", "Posição"), pick(lang, "Age", "Idade"), pick(lang, "Morale", "Moral"), "Cond.", PERIOD_NAMES[0][lang as u32 as usize], PERIOD_NAMES[1][lang as u32 as usize],
        PERIOD_NAMES[2][lang as u32 as usize], pick(lang, "Load", "Carga")];
    for ([x1, x2], words) in columns.into_iter().zip(heads) {
        let at = [x1, 0x96, x2, 0xa8];
        text(at, BUTTON, grey, CENTRE, font_for(words, at, 1, 1), pale, words);
    }
    for (row, &k) in shown.iter().skip((page * rows) as usize).take(rows as usize).enumerate() {
        let (trainee, height) = (&d.plan.players[k as usize], BOTTOM - TOP);
        let (p, y) = (staff_at(trainee.id as i32), |n: u32| TOP + n as i32 * height / rows as i32);
        let at = |c: u32| [columns[c as usize][0] + if c == 0 { 5 } else { 0 }, y(row as u32), columns[c as usize][1], y((row + 1) as u32)];
        let marked = d.marked.contains(&k);
        let ground = if marked { chosen } else if row % 2 == 1 { light } else { dark };
        text([110, y(row as u32), 780, y((row + 1) as u32)], FILLED, ground, AT_LEFT, 1, pale, "");
        let who = name(trainee.id);
        tel26_add_button([at(0)[0] as u32, at(0)[1] as u32, at(0)[2] as u32, at(0)[3] as u32, BARE, 0, AT_LEFT, font_for(&who, at(0), 1, 2), if marked { yellow } else { pale },
            bytes(&who).as_ptr() as u32, MARK, k as u32]);
        let mut words = [0u8; 2000];
        exe::database_format_player_positions(p.player().addr(), words.as_mut_ptr() as u32, 200, 1);
        let position = central_names::text(words.as_ptr() as u32);
        let morale: unsafe extern "stdcall" fn(u32, u32, u32) -> u32 = core::mem::transmute(FN_CONTRACT_MANAGER_WRITE_MORALE_TEXT as usize);
        words[0] = 0;
        morale(p.addr(), words.as_mut_ptr() as u32, 2000);
        let morale = central_names::text(words.as_ptr() as u32);
        let fit = format!("{}%", (exe::injury_get_condition(read_usize(G_INJURY), p.addr(), 1) as i32).clamp(0, 100));
        for (c, words, ink) in [(1, position, cyan), (2, (read_i8(p.addr() + staff::AGE) as i32).to_string(), cyan), (3, morale, yellow), (4, fit, orange)] {
            text(at(c), BARE, 0, CENTRE, font_for(&words, at(c), 1, 1), ink, &words);
        }
        for (period, to) in trainee.with.into_iter().enumerate() {
            let [x1, y1, x2, y2] = at((5 + period) as u32);
            let place = [x1 + 1, y1, x2 - 1, y2];
            let (words, colour, ink) = match d.plan.group(to, period as u32) {
                Some(g) => {
                    let (kind, full) = (KINDS[g.kind as u32 as usize].0[lang as u32 as usize], format!("{} - {}", surname(to), KINDS[g.kind as u32 as usize].0[lang as u32 as usize]));
                    let fits = central_table::width(1, &bytes(&full)) + 0xc <= place[2] - place[0];
                    (if fits { full } else { kind.to_string() }, colour(g.kind), pale)
                }
                None if to == GENERAL => (pick(lang, "General", "Geral").to_string(), rgb(0, 0, 130), pale),
                None => (pick(lang, "Rest", "Descanso").to_string(), ground, off),
            };
            let owner = button(place, FILLED, colour, font_for(&words, place, 1, 1), ink, &words, 0, 0);
            d.choices(menu_of(owner, true), period as u32, Some(to), SEND, (k as u32) << 12 | (period as u32) << 8, lang);
        }
        // how much of what he bears he has: green with room, yellow up to it, red over it
        let (work, most, [x1, y1, x2, y2]) = (d.plan.work(&trainee.with), 2 * bears(p), at(8));
        let middle = (y1 + y2) / 2;
        let ink = if work > most { rgb(230, 60, 40) } else if 4 * work > 3 * most { rgb(240, 200, 0) } else { rgb(60, 200, 70) };
        text([x1 + 5, middle - 2, x2 - 5, middle + 3], FILLED, rgb(30, 30, 30), AT_LEFT, 1, pale, "");
        let long = (x2 - x1 - 10) * work.min(most + 1) / (most + 1);
        if long > 0 {
            text([x1 + 5, middle - 2, x1 + 5 + long, middle + 3], FILLED, ink, AT_LEFT, 1, pale, "");
        }
    }
}

unsafe fn coaches_page(d: &Draft, lang: Lang) {
    let rgb = |r, g, b| exe::graphics_rgb_to_pixel(r, g, b, 0) as u32;
    let [grey, pale, yellow] = [G_GUI_COLOUR_GREY, G_GUI_COLOUR_PALE_GREY, G_GUI_COLOUR_YELLOW].map(|c| job_colour(c));
    let (dark, light, off) = (rgb(62, 62, 62), rgb(72, 72, 72), rgb(150, 150, 150));
    text([110, 0x7e, 780, BOTTOM], FILLED, dark, AT_LEFT, 1, pale, "");
    let columns = [[110, 300], [300, 460], [460, 620], [620, 780]];
    for (c, [x1, x2]) in columns.into_iter().enumerate() {
        let words = if c == 0 { pick(lang, "Coach", "Preparador") } else { PERIOD_NAMES[c - 1][lang as u32 as usize] };
        let at = [x1, 0x80, x2, 0x94];
        text(at, BUTTON, grey, CENTRE, font_for(words, at, 1, 1), pale, words);
    }
    if d.coaches.is_empty() {
        let (at, words) = ([110, 0xd0, 780, 0xf0], pick(lang, "The club has no coaches: everybody does the general training.", "O clube não tem preparadores: todos fazem o treino geral."));
        text(at, BARE, 0, CENTRE, font_for(words, at, 1, 3), pale, words);
    }
    for (row, &coach) in d.coaches.iter().enumerate() {
        let (y, c) = (0x98 + 0x3e * row as i32, staff_at(coach as i32));
        text([110, y, 780, y + 0x3b], FILLED, if row % 2 == 1 { light } else { dark }, AT_LEFT, 1, pale, "");
        let (who, at) = (name(coach), [118, y + 6, 298, y + 0x1c]);
        text(at, BARE, 0, AT_LEFT, font_for(&who, at, 1, 3), pale, &who);
        let best = (0..KINDS.len() as u8 - 1).max_by_key(|k| (level(c, *k, false), -(*k as i32))).unwrap_or(0);
        let words = format!("{}: {} ({})", pick(lang, "Best at", "Melhor em"), KINDS[best as u32 as usize].0[lang as u32 as usize].to_lowercase(), level(c, best, false));
        let at = [118, y + 0x1e, 298, y + 0x34];
        text(at, BARE, 0, AT_LEFT, font_for(&words, at, 1, 1), yellow, &words);
        for period in 0..PERIODS {
            let ([x1, x2], size) = (columns[(period + 1) as usize], d.plan.size(coach, period));
            let Some(g) = d.plan.group(coach, period) else { continue };
            let (at, below) = ([x1 + 4, y + 5, x2 - 4, y + 0x1f], [x1 + 4, y + 0x21, x2 - 4, y + 0x37]);
            let words = if size > 0 { KINDS[g.kind as u32 as usize].0[lang as u32 as usize] } else { pick(lang, "Free", "Livre") };
            button(at, BUTTON, if size > 0 { colour(g.kind) } else { rgb(80, 80, 80) }, font_for(words, at, 1, 2), if size > 0 { pale } else { off }, words, EDIT, (coach as u32) << 8 | period as u32);
            let words = if size == 0 {
                pick(lang, "nobody", "ninguém").to_string()
            } else {
                let of = if Plan::room(g.kind) > ROOM { size.to_string() } else { format!("{size}/{ROOM}") };
                format!("{} - {of} - {} {}", INTENSITIES[g.intensity as u32 as usize][lang as u32 as usize], pick(lang, "level", "nível"), level(c, g.kind, false))
            };
            text(below, BARE, 0, CENTRE, font_for(&words, below, 1, 1), if size > 0 { yellow } else { off }, &words);
        }
    }
}

unsafe fn group_page(d: &Draft, g: &Group, lang: Lang) {
    let rgb = |r, g, b| exe::graphics_rgb_to_pixel(r, g, b, 0) as u32;
    let (pale, yellow) = (job_colour(G_GUI_COLOUR_PALE_GREY), job_colour(G_GUI_COLOUR_YELLOW));
    let (panel, on, off, orange) = (rgb(0, 0x38, 0), rgb(0, 0x4c, 0), rgb(0x60, 0xe8, 0x60), job_colour(G_GUI_COLOUR_ORANGE));
    text([110, 0x7e, 780, BOTTOM], BUTTON, panel, AT_LEFT, 1, pale, "");
    let (title, at) = (format!("{} - {}", name(g.coach), PERIOD_NAMES[g.period as usize][lang as u32 as usize]), [118, 0x84, 772, 0xa0]);
    text(at, FILLED, 0, CENTRE, font_for(&title, at, 1, 4), pale, &title);
    let label = |y: i32, words: &str| text([118, y, 268, y + 20], BARE, 0, AT_LEFT, font_for(words, [118, y, 268, y + 20], 1, 3), pale, words);
    let choice = |n: u32, y: i32, words: &str, chosen: bool, id: u32, value: u32| {
        let (x, y) = (272 + 167 * (n as i32 % 3), y + 23 * (n as i32 / 3));
        let at = [x, y, x + 163, y + 20];
        button(at, if chosen { FRAMED } else { BUTTON }, if chosen { on } else { panel }, font_for(words, at, 1, 2), if chosen { yellow } else { off }, words, id, value as u32);
    };
    label(0xa8, pick(lang, "Training", "Treino"));
    KINDS.iter().enumerate().for_each(|(k, (words, _))| choice(k as u32, 0xa8, words[lang as u32 as usize], g.kind == k as u8, KIND, k as u32));
    label(0x108, pick(lang, "Intensity", "Intensidade"));
    INTENSITIES.iter().enumerate().for_each(|(k, words)| choice(k as u32, 0x108, words[lang as u32 as usize], g.intensity == k as u8, INTENSITY, k as u32));
    label(0x124, pick(lang, "For (up to 5)", "Para (até 5)"));
    if g.kind == OWN {
        OF_ONES_OWN.iter().enumerate().for_each(|(n, k)| choice(n as u32, 0x124, ATTRIBUTES[*k as usize].name[lang as u32 as usize], g.attributes >> k & 1 != 0, ATTRIBUTE, *k));
    } else {
        // (what a kind is for is its own; choosing one of them makes it the manager's)
        let of_it = (0..ATTRIBUTES.len()).filter(|k| g.attributes >> k & 1 != 0);
        for (n, k) in of_it.enumerate() {
            let (x, y) = (272 + 167 * (n as i32 % 3), 0x124 + 23 * (n as i32 / 3));
            let (at, words) = ([x, y, x + 163, y + 20], ATTRIBUTES[k].name[lang as u32 as usize]);
            text(at, BARE, 0, CENTRE, font_for(words, at, 1, 2), yellow, words);
        }
    }
    let (size, how_good) = (d.plan.size(g.coach, g.period), level(staff_at(g.coach as i32), g.kind, false));
    let set_piece = (0..ATTRIBUTES.len()).any(|k| g.attributes >> k & 1 != 0 && ATTRIBUTES[k].set_piece);
    let words = match lang {
        Lang::Pt => format!("Nível {how_good} neste treino. Jogadores: {size}. Até 4, rende mais."),
        Lang::En => format!("Level {how_good} at this training. Players: {size}. With up to 4 it works better."),
    };
    let line = |y: i32, words: &str, ink: u32| text([118, y, 772, y + 0x12], BARE, 0, CENTRE, font_for(words, [118, y, 772, y + 0x12], 1, 2), ink, words);
    line(0x1ec, &words, pale);
    if g.intensity == 2 {
        line(0x1fe, pick(lang, "Hard: it takes more of the day, tires more and brings more injuries.", "Forte: ocupa mais do dia, cansa mais e aumenta o risco de lesão."), orange);
    } else if set_piece {
        line(0x1fe, pick(lang, "Only these attributes go up. Without training, part of it is lost.", "Só estes atributos sobem. Sem treinar, parte se perde."), off);
    }
}

/// The answer to a click: −11 draws it again, −9 goes back to the screen before, −4 another opened.
unsafe extern "C" fn answer(item: u32) -> i32 {
    let (id, value) = (tel26_item_id(item as i16) as u32, tel26_item_value(item as i16) as u32);
    let mut drafts = drafts();
    let Some(d) = drafts.iter_mut().find(|d| d.club.addr() == get_screen_param(0)) else { return -9 };
    if (TAB..ARROWS + 4).contains(&id) {
        d.said = None;
    }
    match id {
        TAB if value == 2 => {
            let club = d.club;
            drop(drafts);
            THE_GAMES.store(true, Relaxed);
            exe::training_screens_open(club);
            return -4;
        }
        TAB => {
            d.coaches_page = value == 1;
            d.group = None;
        }
        MARK => match d.marked.iter().position(|k| *k == value) {
            Some(n) => _ = d.marked.remove(n),
            None => d.marked.push(value),
        },
        MARK_ALL => {
            let shown = d.shown();
            if shown.iter().all(|k| d.marked.contains(k)) {
                d.marked.retain(|k| !shown.contains(k));
            } else {
                d.marked.extend(shown.into_iter().filter(|k| !d.marked.contains(k)).collect::<Vec<_>>());
            }
        }
        SHOW => (d.shows, d.page) = (value, 0),
        SEND => d.send(&[value >> 12], value >> 8 & 0xf, value & 0xff),
        SEND_MARKED => d.send(&d.marked.clone(), value >> 8 & 0xf, value & 0xff),
        AFTER_MATCH => d.plan.after_match = value as u8,
        ASSISTANT => {
            ask_the_assistant(d.club, &mut d.plan);
            d.marked.clear();
        }
        EDIT => d.group = d.plan.group((value >> 8) as i32, value & 0xff).copied(),
        KIND => {
            if let Some(g) = &mut d.group {
                (g.kind, g.attributes) = (value as u8, KINDS[value as usize].1);
            }
        }
        INTENSITY => d.group.iter_mut().for_each(|g| g.intensity = value as u8),
        ATTRIBUTE => {
            if let Some(g) = &mut d.group {
                let new = g.attributes ^ 1 << value;
                if (1..=MOST).contains(&new.count_ones()) {
                    g.attributes = new;
                } else {
                    d.said = Some(No::Attributes);
                }
            }
        }
        CANCEL if d.group.is_some() => d.group = None,
        CANCEL => return -9,
        OK => match d.group {
            Some(g) => {
                d.said = d.plan.set(g).err();
                if d.said.is_none() {
                    d.group = None;
                }
            }
            None => {
                keep_plan(d.club, &d.plan);
                return -9;
            }
        },
        _ if (ARROWS..ARROWS + 4).contains(&id) => {
            let last = d.shown().len().saturating_sub(1) / (rows() as usize);
            d.page = turned((id - ARROWS) as u16, d.page.min(last as u32), last as u32);
        }
        _ => {
            drop(drafts);
            return comp_click_menubar(item);
        }
    }
    -11
}
