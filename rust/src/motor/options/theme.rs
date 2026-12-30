//! The colours of the menus and of the buttons (option `theme`): two themes ready made, and one of the player's own, which he makes on a
//! screen of this module and `theme_colours` keeps. A theme gives nine colours; the game asks for each where it makes its own
//! (`gui_init_palette_colours`, the tab bar and the numbers of the bench), and they are made again when the options change.
use super::opt_club::tr;
use super::opt_screen::{button, font_for, foot_buttons, pending, set_pending, text, AT_LEFT, BARE, BUTTON, CENTRE, FILLED, FRAMED};
use super::*;
use cm0102_central::database::bytes;
use std::sync::Mutex;

/// The name of the second theme ready made, and of the screen the option is in.
const THIRD: &str = if cfg!(feature = "clz") { "CLZ" } else { "Third" };

pub(crate) static OPTIONS: &[GameOption] = &[
    GameOption { key: "theme", label: "Colour theme", choices: &["Off", "Black", THIRD, "Custom"] },
    GameOption { key: "theme_colours", label: "The colours of the player's theme", choices: A_TEXT },
];

type Rgb = [u8; 3];
type Colours = [Rgb; 9];

/// What a theme colours: its name, and the word of the game that has the colour.
static PARTS: [([&str; 2], u32); 9] = [
    (["Menus", "Menus"], G_GUI_COLOUR_GREEN),
    (["Grey buttons", "Botões cinza"], G_GUI_COLOUR_GREY),
    (["Main buttons", "Botões principais"], GUI_TAB_BAR_COLOUR),
    (["Buttons of the tactics", "Botões das táticas"], TACTICS_COLOUR_BDD6),
    (["Boxes of the positions", "Caixas de posição"], G_GUI_COLOUR_DARK_BLUE),
    (["Numbers of the bench", "Números do banco"], tactics_build_statics::BENCH_NUMBER),
    (["Bar of the positions", "Barra de posições"], FILTERS_COLOUR_3150),
    (["Boxes of the values", "Caixas de valores"], G_GUI_COLOUR_DARK_PURPLE),
    (["Letters on the buttons", "Letras dos botões"], G_GUI_COLOUR_PALE_CYAN),
];

const BLACK: Colours = [[210, 170, 25], [90, 90, 90], [33, 33, 33], [0, 71, 0], [17, 17, 17], [0, 0, 71], [33, 33, 33], [17, 17, 17], [247, 247, 247]];
const CLZ: Colours = [[210, 170, 25], [128, 128, 128], [32, 0, 40], [0, 0, 65], [40, 50, 115], [215, 30, 75], [165, 10, 60], [210, 170, 25], [255, 255, 255]];

/// The game's own, of the exe that is running (the 1920 x 1080 one has some different ones).
unsafe fn original() -> Colours {
    PARTS.map(|(_, word)| match word {
        GUI_TAB_BAR_COLOUR => tab_bar_colour(),
        tactics_build_statics::BENCH_NUMBER => BENCH_COLOUR,
        _ => interface_colour(word),
    })
}

/// The colours as `theme_colours` has them: nine of six digits each, red, green and blue in hexadecimal.
fn as_text(colours: &Colours) -> String {
    colours.map(|[r, g, b]| format!("{r:02X}{g:02X}{b:02X}")).join(" ")
}

fn from_text(text: &str) -> Option<Colours> {
    let one = |word: &str| (word.len() == 6).then(|| u32::from_str_radix(word, 16).ok())?.map(|n| [(n >> 16) as u8, (n >> 8) as u8, n as u8]);
    let all: Option<Vec<Rgb>> = text.split([' ', ',']).filter(|word| !word.is_empty()).map(one).collect();
    all?.try_into().ok()
}

/// The colours of a theme by its value; `None`: the game's own. (The player's own theme is the game's until he changes it.)
fn colours(theme: u32, own: impl FnOnce() -> Option<String>) -> Option<Colours> {
    match theme {
        0 => None,
        1 => Some(BLACK),
        2 => Some(CLZ),
        _ => from_text(&own()?),
    }
}

fn in_force() -> Option<Colours> {
    colours(option_value!("theme"), || option_text("theme_colours"))
}

/// The colour the theme gives to one of the game's words; `None`: the game's own.
pub(crate) fn colour_of(word: u32) -> Option<Rgb> {
    let at = PARTS.iter().position(|part| part.1 == word)?;
    in_force().map(|colours| colours[at])
}

/// When the options change: the game makes its colours again, and those it makes once are to be made once more.
pub(crate) unsafe fn paint() {
    static PAINTED: Mutex<Option<Colours>> = Mutex::new(None);
    let mut painted = PAINTED.lock().unwrap_or_else(|e| e.into_inner());
    let now = in_force();
    if *painted == now {
        return;
    }
    *painted = now;
    write_u8(GUI_TAB_BAR_COLOUR_ONCE, read_u8(GUI_TAB_BAR_COLOUR_ONCE) & !1);
    // the numbers of the bench, and the place under the mouse, which has the colour of the grey buttons
    write_u8(tactics_build_statics::GUARD, read_u8(tactics_build_statics::GUARD) & !0x41);
    let init: unsafe extern "C" fn() = core::mem::transmute(FN_GUI_INIT_PALETTE_COLOURS as usize);
    init();
}

// The screen where the player makes his own.

/// The ids of its items. A colour has three numbers, and the value says which: the red, the green, the blue.
const PART: u32 = 0x670;
const CELL: u32 = 0x671; // number << 8 | cell
const LESS: u32 = 0x672;
const MORE: u32 = 0x673;
const READY: u32 = 0x674;
const FROM: u32 = 0x675;
const BACK: u32 = 0x676;
const OK: u32 = 0x677;

/// The cells of the line of a number, and what each one is worth.
const CELLS: i32 = 16;
const CELL_IS: i32 = 17;

/// Black, white, grey, red, wine, orange, yellow, green, dark green, blue, dark blue, purple.
const READY_MADE: [Rgb; 12] = [[0; 3], [255; 3], [128; 3], [200, 0, 0], [110, 10, 40], [230, 120, 0], [240, 220, 0], [0, 150, 0], [0, 64, 0], [0, 80, 220], [0, 0, 100], [100, 0, 130]];

/// The colours being made, and which of the nine the player is changing.
static MAKING: Mutex<(Colours, u32)> = Mutex::new(([[0; 3]; 9], 0));

/// Opens it, over the screen of the options, with the colours of the theme chosen there.
pub(crate) unsafe fn open() {
    if exe::screenmanager_open_screen(SCREEN_MANAGER, build as *const () as u32, answer as *const () as u32, 1, 0u32, 0) == 0 {
        return;
    }
    let chosen = colours(pending("theme"), || Some(text_said(pending("theme_colours"))));
    *MAKING.lock().unwrap_or_else(|e| e.into_inner()) = (chosen.unwrap_or(original()), 0);
}

unsafe fn pixel([r, g, b]: Rgb) -> u32 {
    exe::graphics_rgb_to_pixel(r as u32, g as u32, b as u32, 0)
}

/// Some words in a place, in the largest font up to `most` in which they fit; a button when they have an id.
unsafe fn label(place: [i32; 4], style: u32, colour: u32, align: u32, most: u32, ink: u32, words: &str, id: Option<(u32, u32)>) {
    let font = font_for(words, place, 1, most);
    match id {
        Some((id, value)) => _ = button(place, style, colour, font, ink, words, id, value),
        None => _ = text(place, style, colour, align, font, ink, words),
    }
}

unsafe extern "C" fn build() {
    let (colours, at) = *MAKING.lock().unwrap_or_else(|e| e.into_inner());
    let (panel, cell) = (pixel([0, 0x38, 0]), pixel([0, 0x28, 0]));
    let [pale, yellow, black, grey] = [G_GUI_COLOUR_PALE_GREY, G_GUI_COLOUR_YELLOW, G_GUI_COLOUR_BLACK, G_GUI_COLOUR_GREY].map(|c| job_colour(c));
    let on = pixel([0x60, 0xe8, 0x60]);
    crate::rng::put_back(|| exe::background_set_random_picture());
    exe::screenmanager_add_screen_title(SCREEN_MANAGER, pixel([0, 0x58, 0]), yellow, bytes(tr("The Colours of the Game", "As Cores do Jogo")).as_ptr() as u32);
    exe::menubar_build(4, 0);
    text([0x64, 0x4c, 0x316, 0x226], BUTTON, panel, AT_LEFT, 1, pale, "");
    label([0x6e, 0x50, 0x30c, 0x62], BARE, 0, CENTRE, 3, pale, tr("Choose on the left what to change, and its colour on the right.", "Escolha à esquerda o que mudar, e a cor à direita."), None);

    // the nine, each with its colour
    for (k, (name, _)) in PARTS.iter().enumerate() {
        let y = 0x70 + 0x1b * k as i32;
        text([0x6e, y, 0x86, y + 0x16], BUTTON, pixel(colours[k]), AT_LEFT, 1, pale, "");
        let (style, ink) = if k == (at as usize) { (FRAMED, yellow) } else { (BUTTON, on) };
        label([0x8c, y, 0x118, y + 0x16], style, cell, CENTRE, 2, ink, tr(name[0], name[1]), Some((PART, k as u32)));
    }

    // the three numbers of the one that is changing: each cell has the colour it would make
    let of = colours[at as usize];
    for (n, name) in [tr("Red", "Vermelho"), tr("Green", "Verde"), tr("Blue", "Azul")].into_iter().enumerate() {
        let y = 0x70 + 0x1b * n as i32;
        label([0x12a, y, 0x166, y + 0x14], BARE, 0, AT_LEFT, 2, pale, name, None);
        for (x, sign, id) in [(0x168, "-", LESS), (0x2ca, "+", MORE)] {
            label([x, y, x + 0x12, y + 0x14], BUTTON, grey, CENTRE, 2, pale, sign, Some((id, n as u32)));
        }
        for k in 0..CELLS {
            let mut made = of;
            made[n] = (k * CELL_IS) as u8;
            let (x, here) = (0x17e + k * 0x15, (of[n] as i32 + CELL_IS / 2) / CELL_IS == k);
            button([x, y, x + 0x13, y + 0x14], if here { FRAMED } else { FILLED }, pixel(made), 1, pale, "", CELL, (n as i32 * 0x100 + k) as u32);
        }
        label([0x2e0, y, 0x30a, y + 0x14], BARE, 0, CENTRE, 2, yellow, &of[n].to_string(), None);
    }
    let y = 0xc4;
    label([0x12a, y, 0x17a, y + 0x14], BARE, 0, AT_LEFT, 2, pale, tr("Ready", "Prontas"), None);
    for (k, colour) in READY_MADE.iter().enumerate() {
        let x = 0x17e + k as i32 * 0x1c;
        button([x, y, x + 0x1a, y + 0x14], BUTTON, pixel(*colour), 1, pale, "", READY, k as u32);
    }

    sample(&colours, pale, yellow, black);

    let y = 0x204;
    label([0x6e, y, 0xe6, y + 0x16], BARE, 0, AT_LEFT, 2, pale, tr("Begin from", "Começar de"), None);
    for (k, theme) in [tr("Original", "Original"), tr("Black", "Preto"), THIRD].into_iter().enumerate() {
        let x = 0xe8 + k as i32 * 0x5a;
        label([x, y, x + 0x56, y + 0x16], BUTTON, grey, CENTRE, 1, pale, theme, Some((FROM, k as u32)));
    }
    label([0x1fa, y, 0x30a, y + 0x16], BARE, 0, CENTRE, 2, on, tr(SAID_AT_THE_FOOT[0], SAID_AT_THE_FOOT[1]), None);
    foot_buttons([tr("Back", "Voltar"), "OK"], [BACK, OK]);
}

#[cfg(feature = "clz")]
const SAID_AT_THE_FOOT: [&str; 2] = ["They count when you confirm the CLZ screen.", "Valem quando você confirmar a tela CLZ."];
#[cfg(not(feature = "clz"))]
const SAID_AT_THE_FOOT: [&str; 2] = [""; 2];

/// A piece of the game in the colours that are being made: a menu, the main buttons, the squad and the tactics.
unsafe fn sample(colours: &Colours, pale: u32, yellow: u32, black: u32) {
    let [menu, grey, main, tactics, position, bench, bar, value, letters] = colours.map(|c| pixel(c));
    text([0x12a, 0xe4, 0x30a, 0x1b8], 2, 0, AT_LEFT, 1, pale, "");
    label([0x130, 0xe8, 0x304, 0xfa], BARE, 0, CENTRE, 2, yellow, tr("How it looks", "Como fica"), None);
    for (k, tab) in [tr("Squad", "Elenco"), tr("Transfers", "Transferências"), tr("Fixtures", "Calendário"), tr("Finances", "Finanças")].into_iter().enumerate() {
        let (x, (style, ink)) = (0x130 + k as i32 * 0x76, if k == 0 { (FRAMED, yellow) } else { (BUTTON, letters) });
        label([x, 0x100, x + 0x73, 0x11c], style, main, CENTRE, 1, ink, tab, None);
    }
    label([0x130, 0x124, 0x1c6, 0x138], BUTTON, grey, CENTRE, 1, pale, tr("View", "Ver"), None);
    for (k, line) in [tr(" First team", " Time principal"), tr(" Reserves", " Reservas"), tr(" Everybody", " Todos")].into_iter().enumerate() {
        let y = 0x13a + k as i32 * 0x14;
        label([0x130, y, 0x1c6, y + 0x14], FILLED, menu, AT_LEFT, 1, black, line, None);
    }
    for (k, place) in tr("GK DL DR DC DC ML MR MC MC FC FC", "GO DE DD DC DC ME MD MC MC AC AC").split(' ').enumerate() {
        let x = 0x1d4 + k as i32 * 0x1b;
        label([x, 0x124, x + 0x1a, 0x138], BUTTON, bar, CENTRE, 1, yellow, place, None);
    }
    for (k, (place, name, rating)) in [("DC", "Silva, J", "7.42"), ("MC", "Costa, R", "8.10"), ("SB1", "Souza, A", "6.75")].into_iter().enumerate() {
        let y = 0x140 + k as i32 * 0x18;
        label([0x1d4, y, 0x1fa, y + 0x15], BUTTON, if k == 2 { bench } else { position }, CENTRE, 1, pale, place, None);
        label([0x202, y, 0x2b0, y + 0x15], BARE, 0, AT_LEFT, 2, pale, name, None);
        label([0x2c4, y, 0x2fc, y + 0x15], BUTTON, value, CENTRE, 1, letters, rating, None);
    }
    for (k, words) in [tr("Set Pieces", "Bolas Paradas"), tr("Player", "Jogador"), tr("Team", "Equipe")].into_iter().enumerate() {
        let x = 0x130 + k as i32 * 0x9e;
        label([x, 0x194, x + 0x9a, 0x1b0], BUTTON, tactics, CENTRE, 1, letters, words, None);
    }
}

unsafe extern "C" fn answer(item: u32) -> i32 {
    let (id, value) = (tel26_item_id(item as i16) as u32, tel26_item_value(item as i16) as u32);
    let mut making = MAKING.lock().unwrap_or_else(|e| e.into_inner());
    let (colours, at) = &mut *making;
    match id {
        PART => *at = value.min((PARTS.len() - 1) as u32),
        CELL => colours[*at as usize][(value >> 8) as usize] = (value as i32 % 0x100 * CELL_IS) as u8,
        LESS => colours[*at as usize][value as usize] = colours[*at as usize][value as usize].saturating_sub(1),
        MORE => colours[*at as usize][value as usize] = colours[*at as usize][value as usize].saturating_add(1),
        READY => colours[*at as usize] = READY_MADE[value as usize],
        FROM => *colours = [original(), BLACK, CLZ][value as usize],
        BACK | OK => {
            if id == OK {
                set_pending("theme", 3);
                set_pending("theme_colours", said(&as_text(colours)));
            }
            return -9;
        }
        _ => {
            drop(making);
            return comp_click_menubar(item);
        }
    }
    -11
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_colours_as_a_text() {
        assert_eq!(as_text(&BLACK), "D2AA19 5A5A5A 212121 004700 111111 000047 212121 111111 F7F7F7");
        assert_eq!([BLACK, CLZ].map(|c| from_text(&as_text(&c))), [Some(BLACK), Some(CLZ)]);
        assert_eq!(from_text(" d2aa19,5a5a5a, 212121 004700 111111 000047 212121 111111 f7f7f7 "), Some(BLACK));
        assert_eq!(["", "D2AA19", "D2AA19 5A5A5A 212121 004700 111111 000047 212121 111111 F7F7", "zzaa19 5A5A5A 212121 004700 111111 000047 212121 111111 F7F7F7"].map(from_text), [None; 4]);
    }

    #[test]
    fn the_theme_of_each_value() {
        let of = |theme, own: &str| colours(theme, || Some(own.to_string()));
        assert_eq!((of(0, ""), of(1, ""), of(2, ""), of(3, "")), (None, Some(BLACK), Some(CLZ), None));
        assert_eq!(of(3, &as_text(&CLZ)), Some(CLZ));
        assert!(PARTS.iter().enumerate().all(|(k, part)| !PARTS[..k].iter().any(|p| p.1 == part.1)), "each has a word of its own");
    }
}
