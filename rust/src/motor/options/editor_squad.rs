//! The squad of a club in edition (`opt_editor`): each view of the game's tab becomes a sheet, with a line for each player and a field for
//! each thing it shows. The players may be marked, for what is done to several at once, and a whole column changed in a box of its own.
use super::central_names::text as from_game;
use super::opt_club::tr;
use super::opt_editor::*;
use super::opt_editor_fields::*;
use super::opt_editor_screen::{add_deed, cell, deed_applies, deed_words, entry_or_grey, help, no_fields, separator, under_the_mouse, Place, FIT, GLAD};
use super::opt_screen::{button, entry, font_for, menu_of, text, AT_LEFT, BARE, BUTTON, CENTRE, FILLED, FRAMED};
use super::*;
use cm0102_central::database::bytes;

/// The ids of its items.
const MARK: u32 = 0x6c0; // a player, by his number
const MARK_ALL: u32 = 0x6c1;
const COLUMN: u32 = 0x6c2; // a field for all the marked, by its place in `FIELDS`
const NAME: u32 = 0x6c3; // the screen of a player
const HIDDEN: u32 = 0x6c4; // the group of the attributes no screen shows
const DO_MARKED: u32 = 0x6c5;
const MOVE_MARKED: u32 = 0x6c6;
const BRING: u32 = 0x6c7;
const HOW: u32 = 0x6c8; // in the box: added, taken or the same for all
const AMOUNT: u32 = 0x6c9;
const PICK: u32 = 0x6ca; // one of a list
const BACK: u32 = 0x6cb;
const OK: u32 = 0x6cc;

/// How many lines of the sheet are on the screen.
static LINES: AtomicU32 = AtomicU32::new(12);

fn rgb(r: u32, g: u32, b: u32) -> u32 {
    unsafe { exe::graphics_rgb_to_pixel(r, g, b, 0) as u32 }
}

/// The edition of a squad begins.
pub(super) fn begins() {
    LINES.store(12, Relaxed);
}

/// What a column shows.
#[derive(Clone, Copy)]
enum What {
    Field(u32),
    /// Of the game, to be read alone: his last ratings, a figure of the season in a kind of match, and his price.
    Form,
    Figure(u32, u32),
    Price,
}

/// The attributes no screen shows, as a group more of the view of the attributes.
const HIDDEN_ONES: [&str; 9] = ["consistency", "big_matches", "dirtiness", "injury_proneness", "natural_fitness", "versatility", "corners", "penalties", "one_on_ones"];

/// The columns of the view the tab is in, and how wide each is, after the mark, the state and the name.
unsafe fn columns(t: &SquadTab, hidden: bool) -> Vec<(What, u8)> {
    let of = |key: &str| What::Field(field(key));
    let v = t.view;
    if v & 2 != 0 {
        vec![(of("squad_status"), 14), (of("wage"), 14), (of("expires"), 13), (of("clause"), 12), (of("number"), 9)]
    } else if v & 0x1000 != 0 {
        vec![(of("places"), 14), (What::Form, 10), (of("morale"), 13), (of("condition"), 7), (What::Figure(6, 1), 6), (What::Figure(6, 0x11), 6), (What::Price, 10)]
    } else if v & 0x20 != 0 {
        vec![(of("nation"), 8), (of("born"), 13), (of("caps"), 7), (of("goals"), 7), (of("morale"), 13), (of("condition"), 7), (What::Price, 10)]
    } else if v & 0x10 != 0 {
        let mut all: Vec<(What, u8)> = if hidden { HIDDEN_ONES.map(|key| (of(key), 6)).into() } else { attributes(t).into_iter().map(|k| (What::Field(k), 6)).collect() };
        all.extend([(of("ability"), 6), (of("potential"), 6)]);
        all
    } else {
        let table = if v & 4 != 0 { 0x98de84 } else { 0x98de90 };
        let mut all: Vec<(What, u8)> = (0..9).map(|k| read_u8(table + k)).take_while(|field| *field != 0xff).map(|field| (What::Figure(t.category as u32, field as u32), 6)).collect();
        all.push((What::Price, 10));
        all
    }
}

/// The group of attributes the view is in, in the order of the game.
unsafe fn attributes(t: &SquadTab) -> Vec<u32> {
    let table = [(0x40, 0x98de9c), (0x80, 0x98dea8), (0x100, 0x98deb4), (0x200, 0x98dec0), (0x400, 0x98decc)].into_iter().find(|(bit, _)| t.view & bit != 0).map_or(0x98de9c, |(_, table)| table);
    exe::crt_qsort(table, 9, 1, 0x487720u32);
    let numbers = (0..9).map(|k| read_u8(table + k)).take_while(|n| *n != 0xff);
    numbers.filter_map(|n| FIELDS.iter().position(|f| matches!(f.kind, Kind::Rating(of) if of == n as u32))).map(|x| x as u32).collect()
}

/// What the positions view tells of each player, by what it is in the order of, and whether that can be edited.
fn beside_the_name(sort: u32) -> Option<&'static str> {
    [(0x20, "number"), (0x80, ""), (0x100, "morale"), (0x200, "condition"), (0x2000, "nation"), (0x4000, "born"), (0x8000, "caps"), (0x10000, "goals"), (0x20000, "wage"), (0x40000, "expires"), (0x2000_0000, ""),
        (0x80000, ""), (0x100000, ""), (0x200000, ""), (0x400000, ""), (0x800000, "")].into_iter().find(|(bit, _)| sort & bit != 0).map_or(Some("places"), |(_, key)| (!key.is_empty()).then_some(key))
}

/// The players of the tab: in its order when it was drawn first, for the lines not to jump while a column is typed; a new order, filter or
/// side begins again.
unsafe fn listed(t: &mut SquadTab, s: &Session) -> Vec<Staff> {
    let asked = vec![t.club as u32, t.reserves, t.sort, t.filter, t.category as u32, t.p19 as u32, t.p1a as u32];
    if s.order.0 == asked {
        return s.order.1.iter().map(|id| staff_at(*id as i32)).filter(|p| is_editable(*p)).collect();
    }
    club_screen_squad_tab_list(t);
    let list = t.list.as_mut_ptr() as u32;
    write_u32(list + llist::CURSOR, read_u32(list + llist::HEAD));
    let mut people = Vec::new();
    while exe::llist_get_current(list) != 0 {
        people.push(Staff(read_usize(exe::llist_get_next(list))));
    }
    people.retain(|p| is_editable(*p));
    let ids = people.iter().map(|p| id_of(*p)).collect();
    with_session(|s| s.order = (asked, ids));
    people
}

/// In the tab, in the place of the team sheet and of the list: the line of help and the sheet; the area of the sheet, for its scroll.
pub(crate) unsafe fn draw(t: &mut SquadTab) -> u32 {
    no_fields();
    let Some(s) = session() else { return 0 };
    let people = listed(t, &s);
    let idle = if t.view & 0xc != 0 {
        tr("This view is read-only. Choose another one in View.", "Esta visão é só de leitura. Escolha outra em Ver.")
    } else {
        tr("Click and type. Tab moves across, Enter goes to the player below.", "Clique e digite. Tab vai ao lado, Enter ao jogador de baixo.")
    };
    let [first, waiting] = help(&s, idle);
    let marked = people.iter().filter(|p| s.marked.contains(&id_of(**p))).count();
    let second = match (s.waiting(), marked) {
        (0, 0) => (String::new(), waiting.1),
        (0, 1) => (tr("1 marked", "1 marcado").to_string(), waiting.1),
        (0, n) => (format!("{n} {}", tr("marked", "marcados")), waiting.1),
        _ => waiting,
    };
    let (y, middle) = (t.top, if second.0.is_empty() { 0x308 } else { 0x210 });
    text([0x6e, y, 0x30c, y + 0x14], FILLED, rgb(30, 8, 8), AT_LEFT, 1, 0, "");
    for ((words, ink), at, align) in [(first, [0x72, y, middle, y + 0x14], AT_LEFT), (second, [0x212, y, 0x308, y + 0x14], 0x40)] {
        text(at, BARE, 0, align, font_for(&words, at, 1, 2), ink, &words);
    }
    t.top += 0x19;
    if t.view & 1 != 0 { several_in_a_line(t, &s, &people) } else { sheet(t, &s, &people) }
}

/// The heads of the first columns and the sheet, laid out as the game's list (`club_screen_squad_tab_header`).
unsafe fn sheet(t: &mut SquadTab, s: &Session, people: &[Staff]) -> u32 {
    let (top, bottom) = (t.top, t.bottom);
    t.add_area([0x6e, top as u32, 0x30c, bottom as u32, 1, 0, 1, 0, 2, 0, u32::MAX]);
    let height = bottom - top - 0x10;
    let rows = height / exe::font_get_height(2);
    let row_height = (height as f64 / rows as f64 + 0.5) as i32;
    let columns = columns(t, s.hidden);
    let mut widths: Vec<u8> = vec![5, 5, 0x17];
    widths.extend(columns.iter().map(|(_, width)| *width));
    let whole: i32 = widths.iter().map(|w| *w as i32).sum();
    let scrolls = people.len() as i32 > rows - 1;
    let right = if scrolls { 0x2f6 } else { 0x30c };
    let room = |width: u8| (right - 0x6e) * width as i32 / whole;
    let (grey, pale) = (squad_colour(0xae317e), squad_colour(0xae3184));
    let head = t.add_area([0x6e, (top + 8) as u32, right as u32, (row_height + top + 7) as u32, widths.len() as u32, widths.as_ptr() as u32, 1, 0, 1, 0, u32::MAX]);
    let title = |column: u32, words: &str, align: u32, id: u32, value: u32| {
        let font = font_for(words, [0, 0, room(widths[column as usize]) - 4, 19], 1, 1);
        Place::In(head, column as i32, 0).item(if id != 0 { 2 } else { 1 }, BUTTON, grey, align, font, pale, bytes(words).as_ptr() as u32, 0, id, value);
    };
    Place::In(head, 0, 0).item(0x2002, BUTTON, grey, CENTRE, 1, pale, bytes("").as_ptr() as u32, 0, MARK_ALL, 0);
    title(1, "Inf", CENTRE, 0, 0);
    title(2, tr("  Name", "  Nome"), AT_LEFT, 0, 0);
    for (n, (what, _)) in columns.iter().enumerate() {
        match what {
            What::Field(k) => title((n + 3) as u32, &FIELDS[*k as usize].name(true), CENTRE, if ways(FIELDS[*k as usize].kind).is_empty() { 0 } else { COLUMN }, *k as u32),
            What::Form => title((n + 3) as u32, tr("Form", "Forma"), CENTRE, 0, 0),
            What::Price => title((n + 3) as u32, tr("Value", "Valor"), CENTRE, 0, 0),
            What::Figure(_, figure) => {
                let label: unsafe extern "thiscall" fn(u32, u32, u32, u32) = core::mem::transmute(FN_PLAYER_STATS_GET_FIELD_LABEL as usize);
                title((n + 3) as u32, &said_by(|out| label(read_usize(0xb74350), *figure, out, 2000)), CENTRE, 0, 0);
            }
        }
    }
    LINES.store(rows as u32 - 1, Relaxed);
    let area = t.add_area([0x6e, (row_height + top + 8) as u32, 0x30c, (bottom - 8) as u32, widths.len() as u32, widths.as_ptr() as u32, rows as u32 - 1, 0, 1, 0, u32::MAX]);
    for (row, p) in people.iter().enumerate() {
        let row = row as i32;
        person(t, s, area, *p, [row, 0], called(*p), name_font(&called(*p), room(0x17), 2));
        for (n, (what, width)) in columns.iter().enumerate() {
            let column = n as i32 + 3;
            let read = |words: &str, font: u32, ink: u32| _ = Place::In(area, column, row).item(1, BARE, 0, CENTRE, font, ink, bytes(words).as_ptr() as u32, 0, 0, 0);
            match what {
                What::Field(k) => match his_loan(t.club, *p, *k) {
                    Some(loan) => read(&said_of_a_loan(*k, loan), 1, pale),
                    None => cell(s, Place::In(area, column, row), *p, *k, [row, column], room(*width)),
                },
                What::Form => read(&said_by(|out| _ = exe::playerstats_format_recent_ratings(read_usize(G_PLAYER_STATS), p.player(), out, 200)), 1, pale),
                What::Figure(kind, figure) => {
                    squad_stat(p.player().addr(), *kind, *figure, INFO_TAB_TEXT);
                    read(&from_game(INFO_TAB_TEXT), 2, pale);
                }
                What::Price => {
                    squad_value_text(p.addr());
                    read(&from_game(INFO_TAB_TEXT), 1, pale);
                }
            }
        }
    }
    area
}

/// The positions view: two players in a line, or as many as the game has there, each with what they are in the order of.
unsafe fn several_in_a_line(t: &mut SquadTab, s: &Session, people: &[Staff]) -> u32 {
    let each = read_u8(0x459a3b) as u32 / 4; // (the exe of a larger screen has three)
    let widths: Vec<u8> = [6u8, 5, 0x1c, 0x12].repeat(each as usize);
    let whole: i32 = widths.iter().map(|w| *w as i32).sum();
    let room = |width: i32| (0x2f6 - 0x6e) * width / whole;
    // (the nationality is the club in the squad of a country)
    let of_a_country = t.sort & 0x2000 != 0 && exe::nationalteams_is_national_or_all_star_team(read_usize(G_NATIONAL_TEAMS), t.club) != 0;
    let key = beside_the_name(t.sort).filter(|_| !of_a_country);
    // the head: to mark everybody, and what is beside the names, for all the marked
    let (top, grey, pale) = (t.top + 0x15, squad_colour(0xae317e), squad_colour(0xae3184));
    let rows = (t.bottom - top - 0x10) / exe::font_get_height(3);
    let right = if people.len().div_ceil(each as usize) as i32 > rows { 0x2f6 } else { 0x30c }; // (the bar at the side)
    let head = t.add_area([0x6e, t.top as u32, right, top as u32 - 1, widths.len() as u32, widths.as_ptr() as u32, 1, 0, 1, 0, u32::MAX]);
    Place::In(head, 0, 0).item(0x2002, BUTTON, grey, CENTRE, 1, pale, bytes("").as_ptr() as u32, 0, MARK_ALL, 0);
    if let Some(k) = key.map(field) {
        let (words, id) = (FIELDS[k as usize].name(true), if ways(FIELDS[k as usize].kind).is_empty() { 0 } else { COLUMN });
        for n in 0..each {
            Place::In(head, 4 * n as i32 + 3, 0).item(if id != 0 { 2 } else { 1 }, BUTTON, grey, CENTRE, font_for(&words, [0, 0, room(0x12) - 4, 19], 1, 1), pale, bytes(&words).as_ptr() as u32, 0, id, k as u32);
        }
    }
    LINES.store(rows as u32, Relaxed);
    let area = t.add_area([0x6e, top as u32, 0x30c, t.bottom as u32, widths.len() as u32, widths.as_ptr() as u32, rows as u32, 0, 2, 0, u32::MAX]);
    // (as the game has the names in this view, all of one size)
    let names: Vec<String> = people.iter().map(|p| said_by(|out| _ = exe::database_format_staff_name(*p, out, 200, 4))).collect();
    let font = if names.iter().all(|name| name_font(name, room(0x1c), 3) == 3) { 3 } else { 2 };
    for (n, (p, name)) in people.iter().zip(names).enumerate() {
        let (row, column) = ((n / (each as usize)) as i32, 4 * (n % (each as usize)) as i32);
        let font = name_font(&name, room(0x1c), font);
        person(t, s, area, *p, [row, column], name, font);
        if let Some(key) = key.filter(|key| his_loan(t.club, *p, field(key)).is_none()) {
            cell(s, Place::In(area, column + 3, row), *p, field(key), [row, column + 3], room(0x12));
        } else {
            // the game's own, to be read alone
            let contract = exe::contract_manager_get_contract_for_club(read_usize(G_CONTRACT_MANAGER), *p, t.club);
            let injury = exe::injury_get_player_injury_status(read_usize(G_INJURY), *p);
            club_screen_squad_tab_sort_cell(t, area, p.addr(), column, row, injury, contract, contract, &mut [0u8; 0x7d0]);
        }
    }
    area
}

/// The loan somebody is at the club by, for a field of a contract: the squad has the terms of the loan, as in the game's views, and they are
/// only to be read. The ones he has with his own club are on his screen.
unsafe fn his_loan(club: u32, p: Staff, k: u32) -> Option<Contract> {
    let loan = if FIELDS[k as usize].of_the_contract() && FIELDS[k as usize].key != "number" { loan_to(Club(club), p) } else { Contract(0) };
    (!loan.is_null()).then_some(loan)
}

/// The ink of a name, as in the game's rows: who is on loan or on trial has one of his own, at this club or away from it.
unsafe fn ink_of(club: u32, p: Staff) -> u32 {
    let contracts = read_usize(G_CONTRACT_MANAGER);
    let here = Contract(exe::contract_manager_get_contract_for_club(contracts, p, club));
    let passing = !here.is_null() && here.contract_type() & 0x3f == 5 || exe::contract_manager_get_loan_contract(contracts, p) != 0;
    squad_colour(match (passing && exe::database_is_national_team(club) == 0, p.club_job().addr() == club) {
        (false, _) => 0xae3184,
        (_, true) => 0xae3152,
        _ => 0xaebdde,
    })
}

/// The greatest font, up to one, in which a name fits.
unsafe fn name_font(name: &str, room: i32, most: u32) -> u32 {
    font_for(name, [0, 0, room - 8, exe::font_get_height(most as i32)], 1, most)
}

/// The mark, the state and the name of a player.
unsafe fn person(t: &mut SquadTab, s: &Session, area: u32, p: Staff, [row, column]: [i32; 2], name: String, font: u32) {
    exe::training_manager_update_player_training(read_usize(G_TRAINING_MANAGER), p, 0); // (as the game's own rows do)
    let (id, pale) = (id_of(p), squad_colour(0xae3184));
    let marked = s.marked.contains(&id);
    let (flags, colour) = if marked { (0x2002, squad_colour(0xaebdec)) } else { (2, squad_colour(0xaebe04)) };
    Place::In(area, column, row).item(flags, BUTTON, colour, CENTRE, 1, pale, bytes("").as_ptr() as u32, 0, MARK, id as u32);
    if s.deeds.iter().any(|d| d.0 == id) {
        Place::In(area, column + 1, row).item(1, BUTTON, rgb(0, 90, 0), CENTRE, 1, rgb(60, 230, 60), bytes("ok").as_ptr() as u32, 0, 0, 0);
    } else {
        club_screen_squad_tab_status(t, area, p.addr(), column, row);
    }
    Place::In(area, column + 2, row).item(2, BARE, 0, AT_LEFT, font, if marked { squad_colour(0xaebdec) } else { ink_of(t.club, p) }, bytes(&format!(" {name}")).as_ptr() as u32, 0, NAME, id as u32);
}

/// Among the menus of the tab, where the kept teams are: what may be done to the marked.
pub(crate) unsafe fn tools(top: i32) {
    let Some(s) = session() else { return };
    let bar = [0x16d, top, 0x20d, top + 0x14];
    let (words, grey, pale) = (tr("Marked players", "Ações dos marcados"), squad_colour(0xae317e), squad_colour(0xae3184));
    let menu = menu_of(button(bar, BUTTON, grey, font_for(words, bar, 1, 1), pale, words, 0, 0), true);
    let marked = marked_here(&s);
    if marked.is_empty() {
        entry_or_grey(menu, tr("Mark players first, in the squares on the left", "Marque antes, nos quadrinhos à esquerda"), false, 0, 0);
        return;
    }
    let who: Vec<Staff> = marked.iter().map(|id| staff_at(*id as i32)).collect();
    let deeds = |all: &[u32]| all.iter().for_each(|n| entry_or_grey(menu, deed_words(*n), who.iter().any(|p| deed_applies(*n, *p)), DO_MARKED, *n as u32));
    deeds(&[FIT, GLAD, 0, 1, 2, 3, 4]);
    separator(menu);
    entry(menu, tr("Add to the attributes...", "Somar nos atributos..."), false, COLUMN, ALL as u32);
    entry(menu, tr("Renew the contracts...", "Renovar os contratos..."), false, COLUMN, field("expires") as u32);
    separator(menu);
    deeds(&[5, 6]);
    for (n, words) in [(0, tr("Move to another club...", "Mudar de clube...")), (1, tr("Loan out...", "Emprestar...")), (3, tr("Release", "Rescindir os contratos"))] {
        entry_or_grey(menu, words, who.iter().any(|p| opt_editor_move::moves(*p, opt_editor_move::MOVES[n])), MOVE_MARKED, n as u32);
    }
}

/// At their right: somebody comes from another club.
pub(crate) unsafe fn bring(t: &SquadTab, top: i32) {
    if exe::database_is_national_team(t.club) == 0 {
        let (at, words) = ([0x212, top, 0x28e, top + 0x14], tr("Bring a player...", "Trazer jogador..."));
        button(at, BUTTON, squad_colour(0xae317e), font_for(words, at, 1, 1), squad_colour(0xae3184), words, BRING, 0);
    }
}

/// Whether the group of attributes on the screen is the one of the editor.
pub(crate) fn hidden() -> bool {
    session().is_some_and(|s| s.hidden)
}

/// At the end of the groups of attributes: the ones no screen shows.
pub(crate) unsafe fn hidden_group(t: &mut SquadTab, menu: u32) {
    let hidden = hidden();
    separator(menu);
    entry(menu, tr("Hidden", "Ocultos"), hidden, HIDDEN, 0);
    if hidden {
        let title = bytes(tr("Hidden Attributes", "Atributos Ocultos"));
        t.title[..title.len()].copy_from_slice(&title);
    }
}

/// The line of the sheet somebody is typing in, on the screen.
pub(super) unsafe fn bring_to_sight(line: i32) {
    let (first, lines) = (get_screen_param(0xa) as i32, LINES.load(Relaxed) as i32);
    let first = if line < first { line } else { first.max(line - lines + 1) };
    set_screen_param(0xa, first as u32);
}

/// How far the sheet is scrolled is kept before it is drawn again.
pub(super) unsafe fn keep_the_scroll() {
    if get_screen_param(4) as u8 == 1 {
        set_screen_param(0xa, exe::screenmanager_get_area_scroll_row(G_SCREEN_MANAGER, get_screen_param(0xb)));
    }
}

/// The answer to an item of these; `None` for another.
pub(super) unsafe fn answer(item: u32, id: u32, value: u32) -> Option<i32> {
    match id {
        MARK => {
            let who = value as i32;
            with_session(|s| match s.marked.iter().position(|id| *id == who) {
                Some(at) => _ = s.marked.remove(at),
                None => s.marked.push(who),
            });
        }
        MARK_ALL => _ = with_session(|s| {
            let all = s.order.1.clone();
            s.marked = if all.iter().all(|id| s.marked.contains(id)) { Vec::new() } else { all };
        }),
        COLUMN => {
            open_box(value);
            return Some(-4);
        }
        NAME => {
            with_session(|s| (s.visiting, s.everything) = (Some(value as i32), None));
            exe::staff_screens_open_staff_profile(staff_at(value as i32).addr() as u32, 1, 1, 0, 0);
            return Some(-4);
        }
        HIDDEN => _ = with_session(|s| s.hidden = !s.hidden),
        DO_MARKED => add_deed(&session().map_or(Vec::new(), |s| marked_here(&s)), value),
        MOVE_MARKED => {
            opt_editor_move::open(session().map_or(Vec::new(), |s| marked_here(&s)), None, opt_editor_move::MOVES[value.min((opt_editor_move::MOVES.len() - 1) as u32) as usize]);
            return Some(-4);
        }
        BRING => {
            opt_editor_move::open(Vec::new(), session().and_then(|s| s.club).map(|id| club_at(id as i32)), opt_editor_move::MOVES[0]);
            return Some(-4);
        }
        7 => {
            with_session(|s| s.hidden = false); // a group of the game's own
            return None;
        }
        _ => return None,
    }
    let _ = item;
    write_u32(G_MOUSE_LEFT_BUTTON_DOWN, 0);
    Some(-11)
}

// The box that changes a column for all the marked.

#[derive(Clone, Copy, PartialEq, Debug)]
enum Way {
    Add,
    Take,
    Same,
}

/// The ways a field may be changed for several; none for what each has of his own.
fn ways(kind: Kind) -> &'static [Way] {
    match kind {
        Kind::Number(..) | Kind::Rating(_) | Kind::Hidden(_) | Kind::Craft(_) | Kind::Percent | Kind::Wage | Kind::Money | Kind::Bonus => &[Way::Add, Way::Take, Way::Same],
        Kind::Expiry | Kind::Country | Kind::Second | Kind::Club | Kind::Someone | Kind::List(..) => &[Way::Same],
        _ => &[], // (his own, and what a squad does not show)
    }
}

/// The least and the most of what a sum may give.
fn limits(kind: Kind) -> (i64, i64) {
    match kind {
        Kind::Number(least, most) => (least, most),
        Kind::Percent => (1, 100),
        Kind::Rating(_) | Kind::Hidden(_) | Kind::Craft(_) => (1, 20),
        Kind::Wage => (1, MOST_WAGE),
        _ => (0, MOST_MONEY),
    }
}

/// In the place of a field: every attribute of the game's screens at once.
const ALL: u32 = 0xffff;

#[derive(Clone, Copy)]
struct Column {
    field: u32,
    way: Way,
    /// The one chosen of a list.
    picked: Option<i64>,
}

static COLUMN_BOX: Mutex<Column> = Mutex::new(Column { field: 0, way: Way::Add, picked: None });
static LETTERS: [AtomicU8; 0x20] = [const { AtomicU8::new(0) }; 0x20];
const LONGEST: i32 = 14;

fn the_box() -> std::sync::MutexGuard<'static, Column> {
    COLUMN_BOX.lock().unwrap_or_else(|e| e.into_inner())
}

unsafe fn open_box(k: u32) {
    if exe::screenmanager_open_screen(SCREEN_MANAGER, build_box as *const () as u32, answer_box as *const () as u32, 1, 0u32, 0) != 0 {
        *the_box() = Column { field: k, way: if k == ALL { Way::Add } else { ways(FIELDS[k as usize].kind)[0] }, picked: None };
        LETTERS.iter().for_each(|b| b.store(0, Relaxed));
    }
}

/// The marked who are on the sheet: the ones a filter leaves out are not touched.
fn marked_here(s: &Session) -> Vec<i32> {
    s.order.1.iter().filter(|id| s.marked.contains(id)).copied().collect()
}

/// Whom a column is changed for: the marked, or everybody when nobody is; of a contract, not who is at the club on loan.
unsafe fn whom(s: &Session, k: u32) -> Vec<i32> {
    let marked = marked_here(s);
    let all = if marked.is_empty() { s.order.1.clone() } else { marked };
    let club = s.club.map_or(0, |id| club_at(id as i32).addr());
    all.into_iter().filter(|who| k == ALL || his_loan(club, staff_at(*who as i32), k).is_none()).collect()
}

/// What would be of somebody: what he has now, what he would have when something was typed or chosen, and the values of the fields.
struct Line {
    who: i32,
    now: String,
    then: Option<String>,
    values: Vec<(u32, i64)>,
}

/// That of each who has the field, with the draft in the game, or what is wrong with what was typed.
unsafe fn worked_out(b: Column, who: &[i32]) -> Result<Vec<Line>, String> {
    if b.field == ALL {
        return all_worked_out(b, who);
    }
    let f = &FIELDS[b.field as usize];
    values(b, who).map(|all| all.into_iter().map(|(who, v)| {
        let p = staff_at(who as i32);
        Line { who, now: f.shown(p), then: v.map(|v| f.shown_as(p, v)), values: v.into_iter().map(|v| (b.field, v)).collect() }
    }).collect())
}

/// The same for every attribute: the mean of them is what is shown.
unsafe fn all_worked_out(b: Column, who: &[i32]) -> Result<Vec<Line>, String> {
    let words = from_game(LETTERS.as_ptr() as u32);
    let typed = if words.trim().is_empty() { None } else { Some(amount_in(&words).ok_or_else(|| tr("Type a number.", "Digite um número.").to_string())?) };
    let ratings: Vec<u32> = (0..FIELDS.len()).filter(|k| matches!(FIELDS[*k].kind, Kind::Rating(_))).map(|x| x as u32).collect();
    let mean = |of: &[i64]| format!("{} {:.1}", tr("average", "média"), of.iter().sum::<i64>() as f64 / of.len().max(1) as f64).replace('.', tr(".", ","));
    Ok(who.iter().map(|who| {
        let p = staff_at(*who as i32);
        let now: Vec<i64> = ratings.iter().map(|k| FIELDS[*k as usize].now(p)).collect();
        let then = typed.map(|n| now.iter().map(|v| match b.way { Way::Add => v + n, Way::Take => v - n, Way::Same => n }.clamp(1, 20)).collect::<Vec<i64>>());
        Line { who: *who, now: mean(&now), then: then.as_ref().map(|then| mean(then)), values: then.map_or(Vec::new(), |then| ratings.iter().copied().zip(then).collect()) }
    }).collect())
}

/// The value each who has the field would have, with the draft in the game (`None` with nothing typed or chosen yet), or what is wrong.
unsafe fn values(b: Column, who: &[i32]) -> Result<Vec<(i32, Option<i64>)>, String> {
    let f = &FIELDS[b.field as usize];
    let words = from_game(LETTERS.as_ptr() as u32);
    let (least, most) = limits(f.kind);
    let value = |p: Staff| -> Result<Option<i64>, String> {
        if matches!(f.kind, Kind::List(..)) || words.trim().is_empty() {
            return Ok(b.picked);
        }
        let typed = match (b.way, f.kind) {
            // (a number to add is no value of the field: 1 to 20 may take 1 to 19)
            (Way::Same, _) | (_, Kind::Wage | Kind::Money | Kind::Bonus) => f.meant(p, &words)?.max(0),
            _ => amount_in(&words).ok_or_else(|| tr("Type a number.", "Digite um número.").to_string())?,
        };
        let now = f.now(p).max(least);
        Ok(Some(match b.way {
            Way::Add => (now + typed).clamp(least, most),
            Way::Take => (now - typed).clamp(least, most),
            Way::Same => f.meant(p, &words)?,
        }))
    };
    who.iter().map(|id| (*id, staff_at(*id as i32))).filter(|(_, p)| f.is_of(*p)).map(|(id, p)| Ok((id, value(p)?))).collect()
}

/// The list of a field that is chosen from one, for several: what every one of them may have.
unsafe fn choices(b: Column, who: &[i32]) -> Vec<(i64, String)> {
    let Kind::List(all, _) = FIELDS[b.field as usize].kind else { return Vec::new() };
    let of: Vec<Vec<(i64, String)>> = who.iter().map(|id| staff_at(*id as i32)).filter(|p| FIELDS[b.field as usize].is_of(*p)).map(|p| all(p)).collect();
    let Some(first) = of.first() else { return Vec::new() };
    first.iter().filter(|(v, _)| of.iter().all(|one| one.iter().any(|(other, _)| other == v))).cloned().collect()
}

unsafe extern "C" fn build_box() {
    with_the_draft(|| draw_box());
}

unsafe fn draw_box() {
    let Some(s) = session() else { return };
    let b = *the_box();
    let who = whom(&s, b.field);
    let (kind, name) = if b.field == ALL { (Kind::Number(1, 20), tr("All the attributes", "Todos os atributos").to_string()) } else { (FIELDS[b.field as usize].kind, FIELDS[b.field as usize].name(false)) };
    let (pale, yellow, green, grey) = (job_colour(G_GUI_COLOUR_PALE_GREY), job_colour(G_GUI_COLOUR_YELLOW), rgb(0x60, 0xe8, 0x60), job_colour(G_GUI_COLOUR_GREY));
    let panel = rgb(0, 0x38, 0);
    // over the squad, darker
    exe::background_set_picture(0);
    tel26_add_area(current_human_display(), [0, 0, 0x31f, 0x257, 1, 0, 1, 0, 2, 0, u32::MAX]);
    let [x1, y1, x2, y2] = [0xc8, 0x78, 0x2b4, 0x1d2];
    text([x1, y1, x2, y2], BUTTON, panel, AT_LEFT, 1, pale, "");
    let title = match (marked_here(&s).is_empty(), who.len()) {
        (true, n) => format!("{name}: {} ({n})", tr("the whole squad", "o elenco todo")),
        (false, 1) => format!("{name}: {}", called(staff_at(who[0] as i32))),
        (false, 0) => name,
        (false, n) => format!("{name}: {} {n} {}", tr("the", "os"), tr("marked", "marcados")),
    };
    let at = [x1 + 0xa, y1 + 8, x2 - 0xa, y1 + 0x2c];
    text(at, BUTTON, 0, CENTRE, font_for(&title, at, 1, 4), pale, &title);
    let mut y = y1 + 0x38;
    if let Kind::List(..) = kind {
        let all = choices(b, &who);
        let words = all.iter().find(|(v, _)| b.picked == Some(*v)).map_or(tr("Choose...", "Escolha...").to_string(), |(_, words)| words.clone());
        let at = [x1 + 0x78, y, x2 - 0x78, y + 0x14];
        let menu = menu_of(button(at, BUTTON, grey, font_for(&words, at, 1, 2), pale, &words, 0, 0), true);
        all.iter().enumerate().for_each(|(n, (v, words))| _ = entry(menu, words, b.picked == Some(*v), PICK, n as u32));
        y += 0x1e;
    } else {
        let names = [(Way::Add, tr("Add", "Somar")), (Way::Take, tr("Subtract", "Tirar")), (Way::Same, tr("The same for all", "Igual para todos"))];
        let ways = ways(kind);
        for (n, (way, words)) in names.into_iter().filter(|(way, _)| ways.contains(way)).enumerate() {
            let x = x1 + 0x14 + 0x90 * n as i32;
            let (at, chosen) = ([x, y, x + 0x8c, y + 0x14], way == b.way);
            button(at, if chosen { FRAMED } else { BUTTON }, if chosen { rgb(0, 0x4c, 0) } else { panel }, font_for(words, at, 1, 2), if chosen { yellow } else { green }, words, HOW, way as u32);
        }
        y += 0x1e;
        let (label, words) = ([x1 + 0x14, y, x1 + 0xa0, y + 0x14], if b.way == Way::Same { tr("Value", "Valor") } else { tr("How much", "Quanto") });
        text(label, BARE, 0, AT_LEFT, font_for(words, label, 1, 2), pale, words);
        write_u32(DISPLAY_KEY_CODE, 0);
        let at = [x1 + 0xa4, y, x1 + 0x130, y + 0x14];
        Place::On(at).item(0x80038, FILLED | 0x800, rgb(0, 0, 160), CENTRE, font_for("", at, 1, 2), rgb(255, 255, 255), LETTERS.as_ptr() as u32, -LONGEST, AMOUNT, 0);
        let (at, takes) = ([x1 + 0x138, y, x2 - 8, y + 0x14], if b.way == Way::Same && b.field != ALL { FIELDS[b.field as usize].takes() } else { tr("Enter shows the result", "Enter mostra como fica").to_string() });
        text(at, BARE, 0, AT_LEFT, font_for(&takes, at, 1, 1), green, &takes);
        y += 0x1e;
    }
    // how each would be
    const SHOWN: u32 = 8;
    match worked_out(b, &who) {
        Ok(all) => {
            for (n, line_of) in all.iter().take(SHOWN as usize).enumerate() {
                let (p, y) = (staff_at(line_of.who as i32), y + 0x13 * n as i32);
                let ats = [[x1 + 0x14, y, x1 + 0x104, y + 0x12], [x1 + 0x108, y, x1 + 0x158, y + 0x12], [x1 + 0x158, y, x1 + 0x180, y + 0x12], [x1 + 0x180, y, x2 - 0x10, y + 0x12]];
                text([x1 + 0xa, y, x2 - 0xa, y + 0x12], FILLED, if n % 2 == 0 { rgb(0, 0x32, 0) } else { rgb(0, 0x2c, 0) }, AT_LEFT, 1, pale, "");
                let mut line = vec![(ats[0], called(p), AT_LEFT, pale), (ats[1], line_of.now.clone(), CENTRE, yellow)];
                if let Some(then) = &line_of.then {
                    line.extend([(ats[2], tr("to", "para").to_string(), CENTRE, grey), (ats[3], then.clone(), CENTRE, green)]);
                }
                for (at, words, align, ink) in line {
                    text(at, BARE, 0, align, font_for(&words, at, 1, 2), ink, &words);
                }
            }
            if all.len() > (SHOWN as usize) {
                let (at, words) = ([x1 + 0x14, y + 0x13 * SHOWN as i32, x2 - 0x14, y + 0x13 * SHOWN as i32 + 0x12], format!("{} {}{}", tr("and", "e mais"), all.len() - (SHOWN as usize), tr(" more", "")));
                text(at, BARE, 0, AT_LEFT, font_for(&words, at, 1, 1), pale, &words);
            }
        }
        Err(why) => {
            let at = [x1 + 0x14, y, x2 - 0x14, y + 0x14];
            text(at, BARE, 0, AT_LEFT, font_for(&why, at, 1, 2), rgb(255, 120, 60), &why);
        }
    }
    for (at, words, id) in [([x1 + 0xa, y2 - 0x2a, x1 + 0x140, y2 - 0xa], tr("Cancel", "Cancelar"), BACK), ([x1 + 0x144, y2 - 0x2a, x2 - 0xa, y2 - 0xa], "Ok", OK)] {
        button(at, BUTTON, grey, 3, pale, words, id, 0);
    }
}

unsafe extern "C" fn answer_box(item: u32) -> i32 {
    let (id, value) = (tel26_item_id(item as i16) as u32, tel26_item_value(item as i16) as u32);
    let b = *the_box();
    match id {
        AMOUNT => match under_the_mouse().filter(|other| *other != item as i16 && read_u32(G_MOUSE_LEFT_BUTTON_DOWN) != 0) {
            Some(other) => answer_box(other as u16 as u32), // it was left for a button
            None => -11,
        },
        HOW => {
            the_box().way = [Way::Add, Way::Take, Way::Same][value.min(2) as usize];
            -11
        }
        PICK => {
            let who = session().map_or(Vec::new(), |s| whom(&s, b.field));
            let picked = with_the_draft(|| choices(b, &who)).get(value as usize).map(|(v, _)| *v);
            the_box().picked = picked;
            -11
        }
        BACK => -9,
        OK => {
            let Some(s) = session() else { return -9 };
            let who = whom(&s, b.field);
            let Ok(all) = with_the_draft(|| worked_out(b, &who)) else { return -11 };
            let mut draft = s.draft;
            all.into_iter().for_each(|line| line.values.into_iter().for_each(|(k, v)| change(&mut draft, line.who, k, v)));
            with_session(|s| s.draft = draft);
            -9
        }
        _ => 0, // (no bar of menus here, nor what it does to its items on each look)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_each_view_edits_is_there() {
        HIDDEN_ONES.iter().for_each(|key| assert!(field(key) > 0));
        let sorts = [4u32, 8, 0x20, 0x80, 0x100, 0x200, 0x2000, 0x4000, 0x8000, 0x10000, 0x20000, 0x40000, 0x80000, 0x800000];
        let keys = sorts.map(beside_the_name);
        assert_eq!(keys[..7], [Some("places"), Some("places"), Some("number"), None, Some("morale"), Some("condition"), Some("nation")]);
        keys.iter().flatten().for_each(|key| _ = field(key));
    }

    #[test]
    fn a_column_has_a_way_or_is_each_ones_own() {
        for f in FIELDS.iter() {
            assert!(ways(f.kind).iter().all(|w| *w != Way::Add) || limits(f.kind).0 < limits(f.kind).1, "{}", f.key);
        }
        assert!(ways(FIELDS[field("number") as usize].kind).is_empty() && ways(FIELDS[field("morale") as usize].kind) == [Way::Same]);
    }
}
