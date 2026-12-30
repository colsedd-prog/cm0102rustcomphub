//! The finances and the information of a club in edition (`opt_editor`), in the place of the game's: the club, its ground and its shirts, what
//! it has, and the entries of its books.
use super::opt_club::tr;
use super::opt_editor::*;
use super::opt_editor_fields::*;
use super::opt_editor_screen::{cell, lay, no_fields, page_entry, panel, Page, Place, LINE};
use super::opt_screen::{button, font_for, menu_of, text, AT_LEFT, BARE, BUTTON, CENTRE, FILLED};
use super::*;

const CLUB: Page = (&[(335, 130), (335, 170)], &[
    (0, ["The club", "O clube"], &["club_reputation", "club_status", "plc", "training_ground", "attendance", "min_attendance", "max_attendance", "board_confidence", "supporters_confidence"]),
    (1, ["Rivals and people", "Rivais e pessoas"], &["rival", "rival_2", "rival_3", "idol", "idol_2", "idol_3", "unwanted", "unwanted_2", "unwanted_3"]),
]);
const GROUND: Page = (&[(335, 110), (335, 150)], &[
    (0, ["The ground", "O estádio"], &["own_stadium", "capacity", "seats", "expansion", "roof", "heating"]),
    (1, ["The kits", "Os uniformes"], &["home_shirt", "home_text", "away_shirt", "away_text", "third_shirt", "third_text"]),
]);

/// The place of each page, and its view in the game's screen.
const FINANCES: u32 = 2;
const INCOME: u32 = 3;
const EXPENDITURE: u32 = 4;
const VIEWS: [u32; 5] = [1, 0, 2, 4, 8];

unsafe fn title(page: u32) -> &'static str {
    [tr("The club", "Clube"), tr("Ground and kits", "Estádio e uniformes"), tr("Finances", "Finanças"), tr("Income", "Receitas"), tr("Expenditure", "Despesas")][page as usize]
}

/// The page the edition begins with: the one of the view that is on the screen. `whole`: from the entry of the menu with everything about the
/// club, which opens it whatever the screen shows.
pub(super) unsafe fn page_for(whole: bool) -> u32 {
    if whole && get_screen_param(4) as u8 != 5 {
        set_screen_param(4, 5);
        return 0;
    }
    (VIEWS.iter().position(|view| *view == get_screen_param(0x1b)).unwrap_or(0) as u32)
}

/// In the place of the game's page, under the names of the tabs.
pub(crate) unsafe fn draw(club: Club, top: i32, bottom: i32) {
    no_fields();
    let Some(s) = session() else { return };
    let page = s.everything.unwrap_or(0).min((VIEWS.len() - 1) as u32);
    let (pale, grey, yellow) = (job_colour(G_GUI_COLOUR_PALE_GREY), job_colour(G_GUI_COLOUR_GREY), job_colour(G_GUI_COLOUR_YELLOW));
    let menu = menu_of(button([0x6e, top, 0xeb, top + 0x14], BUTTON, grey, 1, pale, tr("View", "Ver"), 0, 0), true);
    (0..VIEWS.len()).for_each(|n| page_entry(menu, title(n as u32), n == (page as usize), n as u32));
    let dark = rgb(24, 32, 24);
    let y = top + 0x19;
    text([0x6e, y, 0x30c, y + 0x23], FILLED, dark, CENTRE, 3, yellow, title(page));
    let (y, foot) = (y + 0x28, bottom - 0x2a);
    text([0x6e, y, 0x30c, foot - 4], FILLED, rgb(38, 52, 22), AT_LEFT, 1, pale, "");
    let of = Staff(club.addr());
    let idle = tr("Click a field to change it: Tab goes to the one beside it, Enter to the one below.", "Clique num campo para mudar: Tab vai para o lado e Enter para o de baixo.");
    let more = match page {
        0 => {
            lay(&s, of, CLUB, y + 6, &mut [0; 2]);
            tr("Each of the two pulls the other week by week: change both.", "As duas confianças se puxam semana a semana: mude as duas.")
        }
        1 => {
            lay(&s, of, GROUND, y + 6, &mut [0; 2]);
            tr("The ground is the same for every club that plays in it.", "O estádio é o mesmo para todos os clubes que jogam nele.")
        }
        FINANCES => {
            finances(&s, club, y + 6);
            if !FIELDS[field("funds") as usize].is_of(of) {
                tr("The league of this club is not in the career: it may spend what it has in the bank.", "A liga deste clube não está na carreira: ele pode gastar o que tem em caixa.")
            } else if club_has_finances(club) {
                tr("The game sets a floor and a ceiling for the funds of this club.", "Os fundos têm o piso e o teto que o jogo dá a este clube.")
            } else {
                tr("The game keeps no accounts for this club: its balance goes back near zero every day.", "O jogo não faz as contas deste clube: o saldo volta para perto de zero todo dia.")
            }
        }
        _ => {
            books(&s, club, page == INCOME, y + 6);
            tr("The entries are only a record: they do not change the balance.", "Os lançamentos são só registro: não mexem no saldo.")
        }
    };
    panel(&s, foot, bottom, idle, &[more]);
}

fn rgb(r: u32, g: u32, b: u32) -> u32 {
    unsafe { exe::graphics_rgb_to_pixel(r, g, b, 0) as u32 }
}

/// Where the columns of the amounts begin and how wide they are.
const FIRST: i32 = 0x12c;
const WIDE: i32 = 120;

fn column(n: u32, y: i32) -> [i32; 4] {
    let x = FIRST + WIDE * n as i32;
    [x + 2, y, x + WIDE - 2, y + LINE - 3]
}

unsafe fn label(words: &str, y: i32, ink: u32) {
    let at = [0x76, y, FIRST - 4, y + LINE - 3];
    text(at, BARE, 0, AT_LEFT, font_for(words, at, 1, 2), ink, words);
}

/// The names of the columns.
unsafe fn heads(y: i32) {
    let orange = job_colour(G_GUI_COLOUR_ORANGE);
    label(&words_at(0x98fb68), y, orange);
    for (n, words) in COLUMNS.into_iter().enumerate() {
        let (at, words) = (column(n as u32, y), words_at(words));
        text(at, BARE, 0, CENTRE, font_for(&words, at, 1, 2), orange, &words);
    }
}

/// A line of sums, which are only read: the income, the expenditure and one less the other of each column.
unsafe fn sums(name: &str, y: i32, of: impl Fn(u32) -> i64) {
    label(name, y, job_colour(G_GUI_COLOUR_PALE_GREY));
    for (n, block) in LEDGER_BLOCKS.into_iter().enumerate() {
        let (at, amount) = (column(n as u32, y), of(block));
        let words = sum(amount);
        text(at, BARE, 0, CENTRE, font_for(&words, at, 1, 2), if amount < 0 { rgb(255, 120, 60) } else { job_colour(G_GUI_COLOUR_YELLOW) }, &words);
    }
}

/// The page the game calls the finances: the sums, and what the club has and may spend, which are fields.
unsafe fn finances(s: &Session, club: Club, top: i32) {
    let fin = books_of(club);
    heads(top);
    sums(&words_at(0x98fb2c), top + LINE * 2, |block| money_view_income_total(fin, block));
    sums(&words_at(0x98fb1c), top + LINE * 3, |block| money_view_expenditure_total(fin, block));
    sums(&words_at(0x98fb0c), top + LINE * 5, |block| money_view_income_total(fin, block) - money_view_expenditure_total(fin, block));
    for (n, key) in ["bank_balance", "funds"].into_iter().enumerate() {
        let y = top + LINE * (7 + n as i32);
        label(&FIELDS[field(key) as usize].name(false), y, job_colour(G_GUI_COLOUR_PALE_GREY));
        cell(s, Place::On([FIRST + 2, y, FIRST + WIDE * 2 - 2, y + LINE - 3]), Staff(club.addr()), field(key), [n as i32, 0], WIDE * 2);
    }
}

/// The entries of the income or of the expenditure, each a field, and their sum.
unsafe fn books(s: &Session, club: Club, income: bool, top: i32) {
    let (side, rows) = if income { ("income", LEDGER_INCOME_ROWS) } else { ("expenditure", LEDGER_EXPENDITURE_ROWS) };
    heads(top);
    for (line, (name, ..)) in rows.into_iter().enumerate() {
        let y = top + LINE * (line as i32 + 1);
        label(&words_at(name), y, job_colour(G_GUI_COLOUR_PALE_GREY));
        for n in 0..COLUMNS.len() {
            cell(s, Place::On(column(n as u32, y)), Staff(club.addr()), field(&format!("{side}_{line}_{n}")), [line as i32, n as i32], WIDE - 4);
        }
    }
    let fin = books_of(club);
    sums(tr("Total", "Total"), top + LINE * (rows.len() as i32 + 1), |block| if income { money_view_income_total(fin, block) } else { money_view_expenditure_total(fin, block) });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pages_of_a_club_have_its_fields() {
        let keys: Vec<&str> = [CLUB, GROUND].iter().flat_map(|page| page.1.iter()).flat_map(|part| part.2.iter().copied()).collect();
        for f in FIELDS.iter().filter(|f| of_a_club(field(f.key)) && !matches!(f.kind, Kind::Entry(..) | Kind::Cash | Kind::Funds)) {
            assert!(keys.contains(&f.key), "{} is in no page", f.key);
        }
        assert!(keys.iter().all(|key| of_a_club(field(key))) && EXPENDITURE == ((VIEWS.len() - 1) as u32));
    }
}
