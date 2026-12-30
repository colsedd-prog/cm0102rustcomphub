//! The page of the menus of competitions: a menu as the game draws it and, beside it, the tree it comes from, laid out by
//! dragging its rows, with the buttons or with the keys.

use super::diagram::cut;
use super::picker::{self, Item};
use super::theme::{self, colors, small};
use super::App;
use crate::hub::json::Json;
use crate::hub::lang::{pick, Lang};
use crate::hub::menu::{self, LINE, MAIN};
use crate::model::menus::{self, Listed, Place, Shown, Step, What};
use crate::model::project::{Project, WORLD};
use eframe::egui::{self, Align, Align2, Color32, EventFilter, FontId, Id, Key, Layout, Modifiers, Painter, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, TextEdit, Ui, Vec2};
use std::collections::BTreeSet;
use std::ops::Range;
use std::rc::Rc;

/// The height of a row of the list, and how far in each level goes.
const HIGH: f32 = 28.0;
const LEVEL: f32 = 24.0;
/// The keyboard is with the list when this has the focus.
pub const TREE: &str = "the tree of a menu";

/// The row the buttons and the keys are for.
#[derive(Clone, PartialEq, Debug)]
enum Chosen {
    /// One of the tree.
    Row(Place),
    /// One of those that come after it, by its id.
    After(String),
}

/// What is made of a menu, kept until something changes in the files.
#[derive(Default)]
struct Made {
    of: Option<(u64, Lang, String)>,
    listed: Vec<Listed>,
    shown: Vec<Shown>,
    /// The game's list in groups has something else to offer than the list as it is.
    groups: bool,
}

pub struct MenusPage {
    menu: String,
    chosen: Option<Chosen>,
    /// The submenus closed in the tree, by their names from the top.
    closed: BTreeSet<String>,
    /// The rows lit in the game's menu, from the first menu on.
    lit: Vec<usize>,
    /// The row chosen is still to be brought into view, in the tree and in the game's menu.
    reveal: bool,
    /// The name of the row chosen is to be typed.
    naming: bool,
    /// How far the tree goes in the next frame, while a row is held at one of its ends.
    going: f32,
    made: Made,
}

impl Default for MenusPage {
    fn default() -> MenusPage {
        MenusPage { menu: MAIN.to_string(), chosen: None, closed: BTreeSet::new(), lit: Vec::new(), reveal: false, naming: false, going: 0.0, made: Made::default() }
    }
}

/// What a button or a key does.
#[derive(Clone, PartialEq, Debug)]
enum Act {
    Step(Step),
    /// To the end of a submenu, or of the whole tree.
    To(Place),
    Submenu,
    Line,
    Hide,
    /// The row leaves the tree, and what is in it too; or a submenu alone does.
    Out,
    Dissolve,
}

/// The tree after something was done, and the row chosen in it.
struct Change {
    tree: Vec<Json>,
    chosen: Option<Chosen>,
    /// The changes with the same one, one right after the other, go together.
    tag: &'static str,
    /// The name of the row is to be typed at once.
    naming: bool,
}

fn changed(tree: Vec<Json>, chosen: Option<Chosen>) -> Change {
    Change { tree, chosen, tag: "", naming: false }
}

/// Another page to open.
enum Open {
    Menu(String),
    File(String),
}

/// A line of the list: a row of the tree, the place of an empty one, one of those that come after it.
#[derive(Clone, PartialEq, Debug)]
enum Line {
    Row(Place),
    Start,
    After(usize),
}

/// Where a row that is dropped goes, and how that shows: a line above this one of the list, or this one lit.
#[derive(Clone, PartialEq, Debug)]
enum Target {
    Gap(Place, usize),
    Into(Place, usize),
    Out,
}

impl MenusPage {
    /// Opens a menu, with a row chosen when a place is given.
    pub fn open(&mut self, menu: &str, at: &[usize]) {
        if self.menu != menu {
            *self = MenusPage { menu: menu.to_string(), ..MenusPage::default() };
        }
        self.choose((!at.is_empty()).then(|| Chosen::Row(at.to_vec())));
    }

    fn choose(&mut self, chosen: Option<Chosen>) {
        (self.chosen, self.reveal) = (chosen, true);
    }

    /// The lists of the menu, when something changed; and the row chosen, to be seen.
    fn read(&mut self, p: &Project, lang: Lang) {
        let of = Some((p.revision, lang, self.menu.clone()));
        if self.made.of != of {
            let filled = |groups| menus::filled(p, &self.menu, groups, lang);
            self.made = Made { of, listed: menus::listed(p, &self.menu, lang), shown: menus::shown(p, &self.menu, lang), groups: filled(true) != filled(false) };
            self.reveal = true;
        }
        let tree = menus::tree(p, &self.menu);
        let there = match &self.chosen {
            Some(Chosen::Row(at)) => menus::row(tree, at).is_some(),
            Some(Chosen::After(id)) => menus::outside(tree, &self.made.listed).iter().any(|l| l.id == *id),
            None => true,
        };
        if !there {
            self.chosen = None;
        }
        if self.reveal {
            self.light();
            if let Some(Chosen::Row(at)) = &self.chosen {
                for k in 1..at.len() {
                    self.closed.remove(&names(tree, &at[..k]));
                }
            }
        }
    }

    /// Lights the row chosen in the game's menu, or the nearest one it is in; without one, what was open stays, or the first
    /// submenu shows how they open.
    fn light(&mut self) {
        fn way(rows: &[Shown], is: &dyn Fn(&Shown) -> bool) -> Option<Vec<usize>> {
            rows.iter().enumerate().find_map(|(k, r)| if is(r) { Some(vec![k]) } else { way(&r.inside, is).map(|w| [&[k], &w[..]].concat()) })
        }
        let shown = &self.made.shown;
        let found = match &self.chosen {
            Some(Chosen::Row(at)) => (1..=at.len()).rev().find_map(|n| way(shown, &|r| r.at.as_deref() == Some(&at[..n]))),
            Some(Chosen::After(id)) => way(shown, &|r| r.at.is_none() && matches!(&r.what, What::One(x) if x == id)),
            None if self.lit.is_empty() => shown.iter().position(|r| r.what == What::Menu).map(|k| vec![k]),
            None => None,
        };
        if let Some(found) = found {
            self.lit = found;
        }
        // what is open may not be there any more
        let mut rows = &shown[..];
        let good = self.lit.iter().take_while(|k| rows.get(**k).map(|r| rows = &r.inside).is_some()).count();
        self.lit.truncate(good);
    }

    /// What a button or a key makes of the tree; none when it has nothing to do for the row chosen.
    fn done(&self, act: &Act, tree: &[Json]) -> Option<Change> {
        let row = match &self.chosen {
            Some(Chosen::Row(at)) => Some((at, menus::row(tree, at)?)),
            _ => None,
        };
        let after = match &self.chosen {
            Some(Chosen::After(id)) => Some(Json::from(id.as_str())),
            _ => None,
        };
        // something new goes below the row chosen, or at the end
        let gap = row.and_then(|(at, _)| at.split_last()).map_or(vec![tree.len()], |(last, up)| [up, &[last + 1]].concat());
        let put = |gap: Place, row: Json| changed(menus::with(tree, &gap, row), Some(Chosen::Row(gap)));
        let taken = |at: &Place, gap: &[usize]| menus::moved(tree, at, gap).map(|(tree, at)| changed(tree, Some(Chosen::Row(at))));
        match act {
            Act::Step(step) => row.and_then(|(at, _)| taken(at, &menus::gap(tree, at, *step)?)),
            Act::To(up) => {
                let end = if up.is_empty() { tree.len() } else { menus::row(tree, up)?.get("items").arr().len() };
                let gap = [&up[..], &[end]].concat();
                match (row, after) {
                    (Some((at, _)), _) => taken(at, &gap),
                    (_, Some(id)) => Some(put(gap, id)),
                    _ => None,
                }
            }
            Act::Submenu => {
                let lang = self.made.of.as_ref().map_or(Lang::En, |of| of.1);
                Some(Change { naming: true, ..put(gap, menus::submenu(pick(lang, "New submenu", "Novo submenu").into(), Vec::new())) })
            }
            Act::Line => Some(put(gap, LINE.into())),
            Act::Hide => match (row, after) {
                (Some((_, row)), _) if menus::is_menu(row) || row.str() == Some(LINE) => None,
                (Some((at, row)), _) => Some(changed(menus::replaced(tree, at, menus::hidden(row, &self.menu, !menus::is_hidden(row))), self.chosen.clone())),
                (_, Some(id)) => Some(put(vec![tree.len()], menus::hidden(&id, &self.menu, true))),
                _ => None,
            },
            Act::Out | Act::Dissolve => {
                let (at, row) = row.filter(|(_, row)| *act == Act::Out || menus::is_menu(row))?;
                let new = menus::without(tree, at, *act == Act::Dissolve);
                let id = menu::named(row).str().filter(|id| *id != LINE && self.made.listed.iter().any(|l| l.id == *id));
                let chosen = id.map(|id| Chosen::After(id.to_string())).or_else(|| menus::row(&new, at).map(|_| Chosen::Row(at.clone())));
                Some(changed(new, chosen))
            }
        }
    }

    /// The lines of the list: the rows of the open submenus, and what comes after the tree.
    fn lines(&self, tree: &[Json], after: usize) -> Vec<Line> {
        fn rows(tree: &[Json], up: &mut Place, name: &str, closed: &BTreeSet<String>, out: &mut Vec<Line>) {
            for (k, row) in tree.iter().enumerate() {
                up.push(k);
                out.push(Line::Row(up.clone()));
                let name = key_of(name, row);
                if menus::is_menu(row) && !closed.contains(&name) {
                    rows(row.get("items").arr(), up, &name, closed, out);
                }
                up.pop();
            }
        }
        let mut out = Vec::new();
        rows(tree, &mut Vec::new(), "", &self.closed, &mut out);
        if out.is_empty() {
            out.push(Line::Start);
        }
        out.extend((0..after).map(Line::After));
        out
    }
}

fn key_of(up: &str, row: &Json) -> String {
    format!("{up}\n{}", menus::texts(row).join("/"))
}

/// The names of the submenus that lead to a place, and its own.
fn names(tree: &[Json], at: &[usize]) -> String {
    (1..=at.len()).filter_map(|n| menus::row(tree, &at[..n])).fold(String::new(), |up, row| key_of(&up, row))
}

/// Where a row dropped on the tree goes, at a height in rows; `inside` is how many levels in the mouse is.
fn target(lines: &[Line], tree: &[Json], y: f32, inside: usize) -> Target {
    let i = y.max(0.0) as usize;
    let part = y - i as f32;
    let next = |at: &[usize]| at.split_last().map(|(last, up)| [up, &[last + 1]].concat()).unwrap_or_default();
    // the level of the row below, which the place may not be above
    let under = |i: usize| if let Some(Line::Row(b)) = lines.get(i + 1) { b.len() } else { 1 };
    let Some(Line::Row(at)) = lines.get(i) else { return Target::Gap(vec![tree.len()], lines.iter().filter(|l| matches!(l, Line::Row(_))).count()) };
    match menus::row(tree, at).filter(|r| menus::is_menu(r)).map(|r| r.get("items").arr().len()) {
        Some(_) if part < 0.3 => Target::Gap(at.clone(), i),
        Some(end) if part <= 0.7 => Target::Into([&at[..], &[end]].concat(), i),
        Some(_) if under(i) > at.len() => Target::Gap([&at[..], &[0]].concat(), i + 1),
        None if part < 0.5 => Target::Gap(at.clone(), i),
        // below the last row of a submenu, it goes out of it when the mouse is to the left
        _ => {
            let mut gap = next(at);
            while gap.len() > under(i).max(inside + 1) {
                gap = next(&gap[..gap.len() - 1]);
            }
            Target::Gap(gap, i + 1)
        }
    }
}

/// What the list shows for a row: its own text, or the name of what it names.
fn text_of(p: &Project, menu: &str, row: &Json, lang: Lang) -> String {
    match menu::text(row.get(if menus::is_menu(row) { "menu" } else { "label" }), lang) {
        Some(text) => text.to_string(),
        None if menus::is_menu(row) => pick(lang, "(without a name)", "(sem nome)").to_string(),
        None => match menu::named(row).str() {
            None => "?".to_string(),
            Some(LINE) => pick(lang, "line", "linha").to_string(),
            Some(id) => menus::name_of(p, menu, id, lang),
        },
    }
}

// ------------------------------------------------------------------------------------------------------------ the page

pub fn page(app: &mut App, ui: &mut Ui) {
    let lang = app.lang;
    let t = |en, pt| pick(lang, en, pt);
    let mut page = std::mem::take(&mut app.menus);
    page.read(&app.project, lang);
    let (mut open, mut change) = (None, None);
    ui.add_space(6.0);
    ui.label(theme::title(t("Menus", "Menus"), 24.0));
    ui.label(small(ui, t("The order, the submenus and the names of the game's Competitions menu. Nothing that is played changes, and a saved career shows them too.",
        "A ordem, os submenus e os nomes do menu Competições do jogo. Nada do que é jogado muda, e uma carreira já gravada também os mostra.")).size(14.0));
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        let all = menus::menus(&app.project, lang);
        let name = all.iter().find(|m| m.0 == page.menu).map_or("?", |m| m.1.as_str());
        let laid = menus::laid_out(&app.project);
        let items = || Rc::new(all.iter().map(|(menu, name)| {
            let file = if menu.starts_with("nation:") { menu.as_str() } else { WORLD };
            let note = match menu.as_str() {
                m if laid.iter().any(|l| l.0 == m) && app.project.entry(file).is_some_and(|e| !e.is_mine()) => t("arranged by the pack", "arrumado pelo pacote"),
                m if laid.iter().any(|l| l.0 == m) => t("arranged by you", "arrumado por você"),
                MAIN => "",
                m if m.starts_with("nation:") => t("nation", "país"),
                _ => t("between nations", "entre países"),
            };
            Item::new(menu.as_str(), name.as_str(), note).also(&app.project.nation_words(name))
        }).collect());
        let width = (ui.available_width() - 20.0).min(300.0);
        if let Some(i) = picker::picker(ui, Id::new("which menu"), name, width, lang, items) {
            page.open(&i.value, &[]);
            page.read(&app.project, lang);
        }
        if page.menu.starts_with("nation:") && theme::mini(ui, "↗", t("Open the nation", "Abrir o país"), 28.0, None).clicked() {
            open = Some(Open::File(page.menu.clone()));
        }
        let start = |groups| changed(menus::filled(&app.project, &page.menu, groups, lang), None);
        if menus::tree(&app.project, &page.menu).is_empty() {
            if theme::primary(ui, t("Start from the game's list", "Começar pela lista do jogo"), true).on_hover_text(t("Every one goes in the tree, in the order of the game, to be arranged", "Todas entram na árvore, na ordem do jogo, para arrumar")).clicked() {
                change = Some(start(false));
            }
            let (text, tip) = match page.menu.as_str() {
                MAIN => (t("Start by continent", "Começar por continente"), t("A submenu for each continent", "Um submenu para cada continente")),
                _ => (t("Start in groups", "Começar em grupos"), t("The leagues in sight, and a submenu for each other kind there is: cups, state championships, youth", "As ligas à vista, e um submenu para cada outro tipo que houver: copas, estaduais, base")),
            };
            if page.made.groups && ui.button(text).on_hover_text(tip).clicked() {
                change = Some(start(true));
            }
        } else if ui.button(format!("⟲ {}", t("As the game has it", "Como o jogo tem"))).on_hover_text(t("The tree goes, and the order of the game holds again; undo brings it back", "A árvore sai, e volta a valer a ordem do jogo; desfazer a traz de volta")).clicked() {
            change = Some(changed(Vec::new(), None));
        }
    });
    ui.add_space(6.0);
    change = buttons(&page, &app.project, ui, lang).or(change);
    change = names_of_row(&mut page, &app.project, ui, lang).or(change);
    ui.add_space(6.0);

    // side by side in any window: a menu that does not fit goes over the one it opens from
    let (full, high) = (ui.available_width() - 16.0, ui.available_height());
    let left = full * if full < 800.0 { 0.5 } else { 0.55 };
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 16.0;
        for (width, is_list) in [(left, false), (full - left, true)] {
            ui.allocate_ui_with_layout(Vec2::new(width, high), Layout::top_down(Align::Min), |ui| {
                ui.set_width(width);
                match is_list {
                    true => change = list(&mut page, &app.project, ui, lang, &mut open).or(change.take()),
                    false => preview(&mut page, ui, lang),
                }
            });
        }
    });
    if let Some(c) = change {
        menus::set(&mut app.project, &page.menu, c.tree, c.tag);
        page.choose(c.chosen);
        page.naming |= c.naming;
    }
    if page.reveal || page.naming || page.going != 0.0 {
        ui.ctx().request_repaint();
    }
    app.menus = page;
    match open {
        Some(Open::Menu(menu)) => app.menus.open(&menu, &[]),
        Some(Open::File(key)) => app.open_file(&key),
        None => {}
    }
}

/// A button for each thing that can be done to the row chosen, with its key in the tip.
fn buttons(page: &MenusPage, p: &Project, ui: &mut Ui, lang: Lang) -> Option<Change> {
    let (t, tree) = (|en, pt| pick(lang, en, pt), menus::tree(p, &page.menu));
    let row = if let Some(Chosen::Row(at)) = &page.chosen { menus::row(tree, at) } else { None };
    let hidden = row.is_some_and(menus::is_hidden);
    let mut asked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
        ui.spacing_mut().button_padding = Vec2::new(8.0, 3.0);
        ui.spacing_mut().interact_size.y = 26.0;
        let all = [
            (Act::Step(Step::Up), "⬆", t("Up", "Subir"), "Ctrl+⬆"),
            (Act::Step(Step::Down), "⬇", t("Down", "Descer"), "Ctrl+⬇"),
            (Act::Step(Step::In), "➡", t("In", "Para dentro"), t("Into the submenu beside it (Ctrl+➡)", "No submenu ao lado dela (Ctrl+➡)")),
            (Act::Step(Step::Out), "⬅", t("Out", "Para fora"), t("Out of its submenu (Ctrl+⬅)", "Para fora do submenu dela (Ctrl+⬅)")),
            (Act::Submenu, "➕", t("Submenu", "Submenu"), t("A new submenu, below the row chosen (Insert)", "Um submenu novo, abaixo da linha escolhida (Insert)")),
            (Act::Line, "➕", t("Line", "Linha"), t("A line between two rows", "Uma linha separadora")),
            (Act::Hide, "", if hidden { t("Show", "Mostrar") } else { t("Hide", "Esconder") }, t("A hidden one is played and is not in the menus", "A escondida é jogada e não aparece nos menus")),
            (Act::Dissolve, "", t("Undo the submenu", "Desfazer o submenu"), t("Its rows stay in its place", "As linhas dele ficam no lugar")),
            (Act::Out, "✖", t("Take out", "Tirar"), t("Out of the tree: it goes to the end, in the game's order (Delete)", "Fora da árvore: vai para o fim, na ordem do jogo (Delete)")),
        ];
        for (act, symbol, text, tip) in all {
            // what is only for a submenu shows with one
            if act == Act::Dissolve && !row.is_some_and(menus::is_menu) {
                continue;
            }
            let text = RichText::new(format!("{symbol} {text}").trim().to_string()).size(13.5);
            if ui.add_enabled(page.done(&act, tree).is_some(), egui::Button::new(text)).on_hover_text(tip).clicked() {
                asked = Some(act);
            }
        }
        let r = ui.add_enabled(page.chosen.is_some(), egui::Button::new(RichText::new(format!("{} ⏷", t("Put in", "Levar para"))).size(13.5)));
        let items = || Rc::new(places(tree, &|row| text_of(p, &page.menu, row, lang), lang));
        if let Some(i) = picker::open(ui, Id::new("the submenu to go to"), &r, lang, false, items) {
            asked = Some(Act::To(i.value.split('.').filter_map(|k| k.parse().ok()).collect()));
        }
    });
    asked.and_then(|act| page.done(&act, tree))
}

/// The submenus a row may be put in, by the names that lead to each.
fn places(tree: &[Json], text: &dyn Fn(&Json) -> String, lang: Lang) -> Vec<Item> {
    fn inside(tree: &[Json], up: &str, name: &str, text: &dyn Fn(&Json) -> String, out: &mut Vec<Item>) {
        for (k, row) in tree.iter().enumerate().filter(|(_, r)| menus::is_menu(r)) {
            let (at, own) = (format!("{up}{k}"), text(row));
            let name = if name.is_empty() { own } else { format!("{name} ▸ {own}") };
            out.push(Item::new(at.as_str(), name.as_str(), ""));
            inside(row.get("items").arr(), &format!("{at}."), &name, text, out);
        }
    }
    let mut out = vec![Item::new("", pick(lang, "The end of the tree, in no submenu", "O fim da árvore, fora dos submenus"), "")];
    inside(tree, "", "", text, &mut out);
    out
}

/// The names of the row chosen, typed.
fn names_of_row(page: &mut MenusPage, p: &Project, ui: &mut Ui, lang: Lang) -> Option<Change> {
    let (t, tree) = (|en, pt| pick(lang, en, pt), menus::tree(p, &page.menu));
    let naming = std::mem::take(&mut page.naming);
    let mut change = None;
    ui.add_space(2.0);
    ui.horizontal_wrapped(|ui| {
        ui.set_min_height(30.0);
        let row = match &page.chosen {
            Some(Chosen::Row(at)) => menus::row(tree, at).map(|row| (at.clone(), row)),
            _ => None,
        };
        let Some((at, row)) = row.filter(|(_, r)| r.str() != Some(LINE)) else {
            ui.label(small(ui, match &page.chosen {
                None => t("Choose a row to give it another name or to move it.", "Escolha uma linha para dar outro nome a ela ou mudá-la de lugar."),
                Some(Chosen::Row(_)) => t("A line has no name.", "Uma linha separadora não tem nome."),
                Some(Chosen::After(_)) => t("In the tree it may have another name: drag it there, or press Enter.", "Na árvore ela pode ter outro nome: arraste para lá, ou aperte Enter."),
            }));
            return;
        };
        let own = menu::named(row).str().map(|id| menus::name_of(p, &page.menu, id, lang)).unwrap_or_default();
        let (mut texts, mut typed) = (menus::texts(row), false);
        // the two on a line, whatever the window
        let wide = (ui.available_width() / 2.0 - 180.0).clamp(90.0, 200.0);
        for (k, name) in [t("Name in the menu", "Nome no menu"), t("In English, if another", "Em inglês, se for outro")].into_iter().enumerate() {
            ui.label(small(ui, name));
            let id = Id::new("the name of a row of a menu").with(k);
            let r = ui.add(TextEdit::singleline(&mut texts[k]).id(id).hint_text(if k == 0 { own.as_str() } else { "" }).desired_width(wide).margin(egui::Margin::symmetric(8, 4)));
            if k == 0 && naming {
                r.request_focus();
                // the whole name, to be typed over
                let mut state = TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
                let end = egui::text::CCursor::new(texts[0].chars().count());
                state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), end)));
                state.store(ui.ctx(), id);
            }
            typed |= r.changed();
            // back to the list, for which this Enter is not
            if r.lost_focus() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) {
                ui.memory_mut(|m| m.request_focus(Id::new(TREE)));
            }
            ui.add_space(6.0);
        }
        if typed {
            let new = menus::renamed(row, &page.menu, [&texts[0], &texts[1]]);
            change = Some(Change { tag: "the name of a row of a menu", ..changed(menus::replaced(tree, &at, new), page.chosen.clone()) });
        }
    });
    change
}

// ------------------------------------------------------------------------------------------------------------ the list

/// The name of a column and how it is used; in a low window that is in the tip.
fn heading(ui: &mut Ui, name: &str, help: &str) {
    let low = ui.available_height() < 400.0;
    let name = ui.label(theme::title(name, 17.0));
    if low {
        name.on_hover_text(help);
    } else {
        ui.label(small(ui, help));
    }
    ui.add_space(4.0);
}

/// The tree and what comes after it, as they are drawn in a frame.
struct List<'a> {
    page: &'a mut MenusPage,
    p: &'a Project,
    tree: &'a [Json],
    listed: Vec<Listed>,
    after: Vec<Listed>,
    lines: Vec<Line>,
    lang: Lang,
    /// The row chosen comes into view in this frame; one that is chosen in it, in the next.
    reveal: bool,
    /// The row in the hand.
    held: Option<Chosen>,
    change: Option<Change>,
    open: Option<Open>,
}

/// One of the two parts of the list: all its rows, what is seen of them, and what paints there.
struct Part {
    r: egui::Response,
    area: Rect,
    paint: Painter,
}

fn list(page: &mut MenusPage, p: &Project, ui: &mut Ui, lang: Lang, open: &mut Option<Open>) -> Option<Change> {
    let t = |en, pt| pick(lang, en, pt);
    let tree = menus::tree(p, &page.menu);
    let listed = page.made.listed.clone();
    let after: Vec<Listed> = menus::outside(tree, &listed).into_iter().cloned().collect();
    let lines = page.lines(tree, after.len());
    let own = lines.len() - after.len();
    let (id, held_id) = (Id::new(TREE), Id::new("the row in the hand"));
    let held = ui.data(|d| d.get_temp(held_id));
    let reveal = std::mem::take(&mut page.reveal);
    let mut all = List { page, p, tree, listed, after, lines, lang, reveal, held, change: None, open: None };
    heading(ui, t("Arrange", "Arrumar"), t("Drag a row to its place, or into a submenu. On the keyboard, the arrows choose and Ctrl with an arrow moves.", "Arraste uma linha para o lugar dela, ou para dentro de um submenu. No teclado, as setas escolhem e Ctrl com uma seta move."));

    // what comes after the tree is always in sight, so that it can be dragged in; each part scrolls by itself
    let head = HIGH + 2.0 * ui.spacing().item_spacing.y;
    let room = ui.available_height();
    let rest = if all.after.is_empty() { 0.0 } else { all.after.len() as f32 * HIGH + 10.0 + head };
    let rest = rest.min((room - own as f32 * HIGH - 24.0).max(room * 0.42));
    // with room below its last row, to drop one there
    let tree_part = all.part(ui, id, (room - rest).min((own + 2) as f32 * HIGH + 10.0), 0..own);
    let mut after_part = None;
    if rest > 0.0 {
        ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), HIGH), Layout::left_to_right(Align::Center), |ui| {
            ui.set_min_height(HIGH);
            let c = colors(ui);
            let text = format!("{} ({})", t("AT THE END, IN THE GAME'S ORDER", "NO FIM, NA ORDEM DO JOGO"), all.after.len());
            ui.label(RichText::new(text).size(11.5).color(c.grey)).on_hover_text(t("What the tree does not have comes after it", "O que a árvore não tem vem depois dela"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let text = RichText::new(format!("➕ {}", t("All", "Todas"))).size(12.5).color(c.green);
                if ui.add(egui::Button::new(text).frame(false)).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(t("Put them all in the tree, in this order", "Pôr todas na árvore, nesta ordem")).clicked() {
                    let more = all.after.iter().map(|l| Json::from(l.id.as_str()));
                    all.change = Some(changed(tree.iter().cloned().chain(more).collect(), None));
                }
            });
        });
        after_part = Some(all.part(ui, id.with("after"), rest - head, own..all.lines.len()));
    }
    all.keys(ui, &tree_part.r);
    all.hand(ui, &tree_part, after_part.as_ref());
    let (change, held) = (all.change, all.held);
    if let Some(o) = all.open {
        *open = Some(o);
    }
    ui.data_mut(|d| match held {
        Some(held) => _ = d.insert_temp(held_id, held),
        None => d.remove::<Chosen>(held_id),
    });
    change
}

impl List<'_> {
    fn t(&self, en: &'static str, pt: &'static str) -> &'static str {
        pick(self.lang, en, pt)
    }

    fn chosen_of(&self, line: &Line) -> Option<Chosen> {
        match line {
            Line::Row(at) => Some(Chosen::Row(at.clone())),
            Line::After(k) => Some(Chosen::After(self.after[*k].id.clone())),
            Line::Start => None,
        }
    }

    /// The line of the row chosen.
    fn on(&self) -> Option<usize> {
        self.page.chosen.as_ref().and_then(|x| self.lines.iter().position(|l| self.chosen_of(l).as_ref() == Some(x)))
    }

    /// Some of the lines in a box that scrolls by itself: a click chooses, and what is dragged is taken in the hand.
    fn part(&mut self, ui: &mut Ui, id: Id, high: f32, lines: Range<usize>) -> Part {
        let c = colors(ui);
        egui::Frame::new().fill(c.card).corner_radius(10.0).stroke(Stroke::new(1.0_f32, c.line)).inner_margin(4.0).show(ui, |ui| {
            let high = (high - 10.0).max(HIGH);
            egui::ScrollArea::vertical().id_salt((id, &self.page.menu)).max_height(high).min_scrolled_height(high).auto_shrink([false, false]).drag_to_scroll(false).show(ui, |ui| {
                let (_, area) = ui.allocate_space(Vec2::new(ui.available_width(), (lines.len() as f32 * HIGH).max(high)));
                let r = ui.interact(area, id, Sense::click_and_drag());
                let rect_of = |i: usize| Rect::from_min_size(area.min + Vec2::new(0.0, (i - lines.start) as f32 * HIGH), Vec2::new(area.width(), HIGH));
                let line_at = |q: Pos2| Some(lines.start + ((q.y - area.top()) / HIGH).max(0.0) as usize).filter(|i| lines.contains(i));
                if self.page.going != 0.0 && lines.start == 0 {
                    ui.scroll_with_delta(Vec2::new(0.0, std::mem::take(&mut self.page.going)));
                }
                if let Some(i) = self.on().filter(|i| self.reveal && lines.contains(i)) {
                    if !ui.clip_rect().contains_rect(rect_of(i)) {
                        ui.scroll_to_rect(rect_of(i), Some(Align::Center));
                    }
                }
                if let Some(q) = r.interact_pointer_pos().filter(|_| r.clicked()) {
                    ui.memory_mut(|m| m.request_focus(Id::new(TREE)));
                    self.click(line_at(q), q.x - area.left());
                }
                if r.double_clicked() && matches!(self.page.chosen, Some(Chosen::Row(_))) {
                    self.page.naming = true;
                }
                if r.drag_started() {
                    self.held = ui.input(|i| i.pointer.press_origin()).and_then(line_at).and_then(|i| self.chosen_of(&self.lines[i]));
                    if self.held.is_some() {
                        self.page.choose(self.held.clone());
                    }
                }
                let over = ui.input(|i| i.pointer.latest_pos()).filter(|_| self.held.is_none() && ui.rect_contains_pointer(area)).and_then(line_at);
                if over.is_some_and(|i| self.lines[i] != Line::Start) && r.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                }
                let on = self.on();
                for i in lines.clone() {
                    if ui.is_rect_visible(rect_of(i)) {
                        self.line(ui, i, rect_of(i), on == Some(i), over == Some(i));
                    }
                }
                Part { r, area, paint: ui.painter().clone() }
            }).inner
        }).inner
    }

    /// A click on a line: it is chosen; on the arrow of a submenu, that opens or closes.
    fn click(&mut self, line: Option<usize>, x: f32) {
        let line = line.map(|i| self.lines[i].clone());
        match &line {
            Some(Line::Row(at)) if menus::row(self.tree, at).is_some_and(menus::is_menu) && (level(at) + 12.0..level(at) + 32.0).contains(&x) => {
                let name = names(self.tree, at);
                if !self.page.closed.remove(&name) {
                    self.page.closed.insert(name);
                }
            }
            _ => self.page.choose(line.and_then(|l| self.chosen_of(&l))),
        }
    }

    fn line(&mut self, ui: &mut Ui, i: usize, rect: Rect, chosen: bool, over: bool) {
        let (c, paint, lang) = (colors(ui), ui.painter().clone(), self.lang);
        let line = self.lines[i].clone();
        if line == Line::Start {
            let text = self.t("Nothing is arranged yet, and the order of the game holds. Drag a row here from below, or start from the game's list.", "Nada foi arrumado ainda, e vale a ordem do jogo. Arraste uma linha de baixo para cá, ou comece pela lista do jogo.");
            let text = paint.layout(text.to_string(), FontId::proportional(13.0), c.grey, rect.width() - 24.0);
            paint.galley(rect.min + Vec2::new(12.0, 10.0), text, c.grey);
            return;
        }
        let back = rect.shrink2(Vec2::new(0.0, 1.0));
        if chosen || over {
            paint.rect_filled(back, 6.0, if chosen { c.chosen } else { c.inner });
        }
        if chosen && ui.memory(|m| m.has_focus(Id::new(TREE))) {
            paint.rect_stroke(back, 6.0, Stroke::new(1.0_f32, c.green), StrokeKind::Inside);
        }
        let ink = ui.visuals().selection.stroke.color;
        let (text, grey) = if chosen { (ink, ink.gamma_multiply(0.75)) } else { (c.text, c.grey) };
        // a text from one place on, and where it ends
        let write = |x: f32, text: &str, size: f32, color: Color32, end: f32| {
            let g = cut(ui, text, size, color, (end - x).max(10.0));
            let to = x + g.size().x;
            paint.galley(Pos2::new(x, rect.center().y - g.size().y / 2.0), g, color);
            to
        };
        let (left, right) = (rect.left(), rect.right() - 12.0);
        let grip = |x: f32| for (dx, dy) in [(0.0, -4.0), (0.0, 0.0), (0.0, 4.0), (4.0, -4.0), (4.0, 0.0), (4.0, 4.0)] {
            paint.circle_filled(Pos2::new(left + x + dx, rect.center().y + dy), 1.1, grey.gamma_multiply(0.8));
        };
        let whole_name = |l: &Listed, name: &str, x: f32| if l.whole != name && right - x > 90.0 {
            write(x + 10.0, &l.whole, 12.0, grey, right - 50.0);
        };
        let named;
        match &line {
            Line::Start => return,
            Line::After(k) => {
                let l = &self.after[*k];
                grip(8.0);
                let end = write(left + 22.0, &l.name, 14.0, text, right - 60.0);
                whole_name(l, &l.name, end);
                named = Some(l.id.clone());
            }
            Line::Row(at) => {
                let Some(row) = menus::row(self.tree, at) else { return };
                let x = left + level(at);
                // the submenus it is in
                for k in (1..at.len()).filter(|_| !chosen) {
                    paint.vline(left + level(&at[..k]) + 22.0, rect.y_range(), Stroke::new(1.0_f32, c.line));
                }
                grip(level(at) + 4.0);
                let one = self.listed.iter().find(|l| Some(l.id.as_str()) == menu::named(row).str());
                let (is_menu, name) = (menus::is_menu(row), text_of(self.p, &self.page.menu, row, lang));
                if row.str() == Some(LINE) {
                    let end = write(x + 34.0, &name, 12.0, grey, right);
                    paint.hline(end + 8.0..=right, rect.center().y, Stroke::new(1.0_f32, grey));
                    return;
                }
                let hidden = menus::is_hidden(row);
                let shows = !hidden && if is_menu { row.get("items").arr().iter().any(|r| r.str() != Some(LINE)) } else { one.is_some() };
                let closed = is_menu && self.page.closed.contains(&names(self.tree, at));
                if is_menu {
                    paint.text(Pos2::new(x + 22.0, rect.center().y), Align2::CENTER_CENTER, if closed { "▸" } else { "▾" }, FontId::proportional(15.0), if chosen { ink } else { c.green });
                }
                let end = write(x + 34.0, &name, if is_menu { 14.5 } else { 14.0 }, if chosen || shows { text } else { c.grey }, right - 60.0);
                if hidden {
                    paint.hline(x + 34.0..=end, rect.center().y + 1.0, Stroke::new(1.0_f32, grey));
                }
                // why it does not show in the game; or the name the rest of the editor has for it
                match one {
                    _ if hidden => _ = write(end + 10.0, self.t("hidden", "escondida"), 12.0, grey, right - 30.0),
                    _ if !shows => _ = write(end + 10.0, menus::why_not(self.p, &self.page.menu, row, lang), 12.0, grey, right),
                    Some(l) => whole_name(l, &name, end),
                    None if closed => _ = write(end + 10.0, &format!("({})", row.get("items").arr().len()), 12.0, grey, right),
                    None => {}
                }
                named = one.map(|l| l.id.clone());
            }
        }
        if let Some(id) = named.filter(|_| chosen || over) {
            self.icons(ui, rect, &id, matches!(line, Line::After(_)));
        }
    }

    /// The buttons at the end of a row: to the menu it stands for or to the file of its competition, and into the tree.
    fn icons(&mut self, ui: &mut Ui, rect: Rect, id: &str, after: bool) {
        let whole = self.page.menu == MAIN;
        let mut end = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(Vec2::new(6.0, 2.0))).layout(Layout::right_to_left(Align::Center)).id_salt(("icons", id)));
        end.spacing_mut().item_spacing.x = 0.0;
        if theme::mini(&mut end, "↗", if whole { self.t("Arrange this menu", "Arrumar este menu") } else { self.t("Open the competition", "Abrir a competição") }, 24.0, None).clicked() {
            self.open = Some(if whole { Open::Menu(menus::opens(id)) } else { Open::File(id.to_string()) });
        }
        if after && theme::mini(&mut end, "➕", self.t("Put it at the end of the tree (Enter)", "Pôr no fim da árvore (Enter)"), 24.0, None).clicked() {
            let gap = vec![self.tree.len()];
            self.change = Some(changed(menus::with(self.tree, &gap, id.into()), Some(Chosen::Row(gap))));
        }
    }

    /// The keys, while the list has them: the arrows choose, with Ctrl they move; the others are in the tips of the buttons.
    fn keys(&mut self, ui: &Ui, r: &egui::Response) {
        if !r.has_focus() {
            return;
        }
        ui.memory_mut(|m| m.set_focus_lock_filter(r.id, EventFilter { vertical_arrows: true, horizontal_arrows: true, ..Default::default() }));
        let pressed = |modifiers: Modifiers, key: Key| ui.input_mut(|i| i.consume_key(modifiers, key));
        let acts = [(Key::ArrowUp, Step::Up), (Key::ArrowDown, Step::Down), (Key::ArrowRight, Step::In), (Key::ArrowLeft, Step::Out)].map(|(key, step)| (Modifiers::COMMAND, key, Act::Step(step)));
        for (modifiers, key, act) in acts.into_iter().chain([(Modifiers::NONE, Key::Insert, Act::Submenu), (Modifiers::NONE, Key::Delete, Act::Out)]) {
            if pressed(modifiers, key) {
                self.change = self.page.done(&act, self.tree);
                return;
            }
        }
        if pressed(Modifiers::NONE, Key::F2) || pressed(Modifiers::NONE, Key::Enter) {
            match self.page.chosen {
                Some(Chosen::After(_)) => self.change = self.page.done(&Act::To(Vec::new()), self.tree),
                _ => self.page.naming = true,
            }
            return;
        }
        let (up, down) = (pressed(Modifiers::NONE, Key::ArrowUp), pressed(Modifiers::NONE, Key::ArrowDown));
        if up || down {
            let last = self.lines.len() - 1;
            let to = self.on().map_or(0, |on| if down { (on + 1).min(last) } else { on.saturating_sub(1) });
            if let Some(chosen) = self.chosen_of(&self.lines[to]) {
                self.page.choose(Some(chosen));
                ui.ctx().request_repaint();
            }
        }
        // to the side a submenu opens or closes, and a row goes to the one it is in
        let (left, right) = (pressed(Modifiers::NONE, Key::ArrowLeft), pressed(Modifiers::NONE, Key::ArrowRight));
        if let Some(Chosen::Row(at)) = self.page.chosen.clone().filter(|_| left || right) {
            let (name, is_menu) = (names(self.tree, &at), menus::row(self.tree, &at).is_some_and(menus::is_menu));
            if right {
                self.page.closed.remove(&name);
            } else if is_menu && !self.page.closed.contains(&name) {
                self.page.closed.insert(name);
            } else if at.len() > 1 {
                self.page.choose(Some(Chosen::Row(at[..at.len() - 1].to_vec())));
            }
        }
    }

    /// The row in the hand, the place it would take, and what comes of it when it is dropped there.
    fn hand(&mut self, ui: &Ui, tree: &Part, after: Option<&Part>) {
        let (Some(from), Some(q)) = (self.held.clone(), ui.input(|i| i.pointer.latest_pos())) else { return };
        let (down, released, given_up) = ui.input(|i| (i.pointer.any_down(), i.pointer.any_released(), i.key_pressed(Key::Escape)));
        if given_up || !down && !released {
            (self.held, self.page.going) = (None, 0.0);
            return;
        }
        let c = colors(ui);
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        let view = tree.paint.clip_rect();
        let over_tree = view.expand2(Vec2::new(12.0, 6.0)).contains(q);
        let drop = match after {
            _ if over_tree => {
                let inside = ((q.x - tree.area.left() - 6.0) / LEVEL).max(0.0) as usize;
                Some(target(&self.lines, self.tree, (q.y.clamp(view.top(), view.bottom()) - tree.area.top()) / HIGH, inside))
            }
            Some(after) if after.paint.clip_rect().expand(12.0).contains(q) => Some(Target::Out),
            _ => None,
        };
        let goes = match (&from, &drop) {
            (Chosen::Row(at), Some(Target::Gap(gap, _) | Target::Into(gap, _))) => !(gap.len() > at.len() && gap.starts_with(at)),
            (Chosen::After(_), Some(Target::Out)) | (_, None) => false,
            _ => true,
        };
        let pen = Stroke::new(2.0_f32, if goes { c.green } else { c.red });
        let row_of = |i: usize| Rect::from_min_size(tree.area.min + Vec2::new(0.0, i as f32 * HIGH), Vec2::new(tree.area.width(), HIGH));
        match &drop {
            Some(Target::Gap(gap, above)) => {
                let (x, y) = (tree.area.left() + level(gap) + 8.0, tree.area.top() + (*above as f32 * HIGH).max(2.0));
                tree.paint.hline(x..=tree.area.right() - 8.0, y, pen);
                tree.paint.circle_filled(Pos2::new(x, y), 4.0, pen.color);
            }
            Some(Target::Into(_, i)) => _ = tree.paint.rect_stroke(row_of(*i).shrink(1.0), 6.0, pen, StrokeKind::Inside),
            Some(Target::Out) => {
                if let Some(part) = after.filter(|_| goes) {
                    part.paint.rect_stroke(part.paint.clip_rect().shrink(2.0), 8.0, Stroke::new(1.5_f32, c.blue), StrokeKind::Inside);
                }
            }
            None => {}
        }
        let row = match &from {
            Chosen::Row(at) => menus::row(self.tree, at).cloned().unwrap_or(Json::Null),
            Chosen::After(id) => id.as_str().into(),
        };
        let name = text_of(self.p, &self.page.menu, &row, self.lang);
        let over = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::new("the row in the hand")));
        let label = cut(ui, &name, 14.0, Color32::WHITE, 260.0);
        let back = Rect::from_min_size(q + Vec2::new(14.0, 4.0), label.size() + Vec2::new(16.0, 8.0));
        over.rect_filled(back, 6.0, Color32::from_rgb(0x24, 0x7d, 0x46));
        over.galley(back.min + Vec2::new(8.0, 4.0), label, Color32::WHITE);
        // a long tree goes on by itself at its ends
        self.page.going = if !over_tree { 0.0 } else if q.y < view.top() + 20.0 { 8.0 } else if q.y > view.bottom() - 20.0 { -8.0 } else { 0.0 };
        if !down {
            (self.held, self.page.going) = (None, 0.0);
            ui.memory_mut(|m| m.request_focus(Id::new(TREE)));
            if goes {
                self.change = match (&from, drop) {
                    (Chosen::Row(at), Some(Target::Gap(gap, _) | Target::Into(gap, _))) => menus::moved(self.tree, at, &gap).map(|(tree, at)| changed(tree, Some(Chosen::Row(at)))),
                    (Chosen::After(id), Some(Target::Gap(gap, _) | Target::Into(gap, _))) => Some(changed(menus::with(self.tree, &gap, id.as_str().into()), Some(Chosen::Row(gap)))),
                    _ => self.page.done(&Act::Out, self.tree),
                };
            }
        }
    }
}

/// Where a row begins, by its level.
fn level(at: &[usize]) -> f32 {
    4.0 + at.len().saturating_sub(1) as f32 * LEVEL
}

// ------------------------------------------------------------------------------------------------------ the game's menu

/// The colours of the game's menus and of its bar, as they are on its screen.
const ROWS: [Color32; 2] = [Color32::from_rgb(0, 130, 0), Color32::from_rgb(0, 142, 0)];
const EDGE: [Color32; 2] = [Color32::from_rgb(12, 198, 17), Color32::from_rgb(0, 45, 0)];
const GROOVE: [Color32; 2] = [Color32::from_rgb(0, 106, 0), Color32::from_rgb(0, 190, 0)];
const LIT: Color32 = Color32::from_rgb(255, 255, 0);
const INK: Color32 = Color32::from_rgb(6, 26, 6);
const SCREEN: Color32 = Color32::from_rgb(18, 20, 16);
const BAR: Color32 = Color32::from_rgb(67, 76, 100);
const BAR_EDGE: [Color32; 2] = [Color32::from_rgb(98, 108, 136), Color32::from_rgb(40, 46, 64)];
const ROW: f32 = 21.0;
const LETTERS: f32 = 13.5;

/// How many rows the tallest menu has, whatever is open.
fn tallest(rows: &[Shown]) -> usize {
    rows.iter().map(|r| tallest(&r.inside)).max().unwrap_or(0).max(rows.len())
}

/// Whether a menu, or one that opens from it, goes on in "...".
fn goes_on(rows: &[Shown]) -> bool {
    rows.iter().any(|r| r.what == What::More && r.text == "..." || goes_on(&r.inside))
}

fn preview(page: &mut MenusPage, ui: &mut Ui, lang: Lang) {
    let t = |en, pt| pick(lang, en, pt);
    let mut help = t("Point at a submenu to open it; a click chooses the row.", "Aponte para um submenu para abri-lo; um clique escolhe a linha.").to_string();
    if page.menu == MAIN {
        help = format!("{help} {}", t("In a career, only its nations show.", "Numa carreira só aparecem os países dela."));
    }
    if goes_on(&page.made.shown) {
        help = format!("{help} {}", t("The menu has room for 25 rows and a submenu for 30: the others are in \"...\", to its side.", "O menu tem lugar para 25 linhas, e um submenu para 30: as outras ficam em \"...\", ao lado."));
    }
    heading(ui, t("As the game shows it", "Como o jogo mostra"), &help);
    egui::ScrollArea::vertical().id_salt(("the game's menu", &page.menu)).auto_shrink([false, false]).show(ui, |ui| {
        let rows = &page.made.shown;
        if let Some(way) = game(ui, rows, &mut page.lit, lang) {
            // of what another menu lists, or the game puts there, the nearest row that is of this one
            let (mut inside, mut chosen) = (&rows[..], None);
            for k in way {
                let row = &inside[k];
                let after = match &row.what {
                    What::One(id) if page.made.listed.iter().any(|l| l.id == *id) => Some(Chosen::After(id.clone())),
                    _ => None,
                };
                chosen = row.at.clone().map(Chosen::Row).or(after).or(chosen);
                inside = &row.inside;
            }
            (page.chosen, page.reveal) = (chosen, true);
        }
    });
}

/// Draws the menus open one beside the other, from the bar of the game; the mouse opens them. The way to the row clicked.
fn game(ui: &mut Ui, rows: &[Shown], lit: &mut Vec<usize>, lang: Lang) -> Option<Vec<usize>> {
    let size = Vec2::new(ui.available_width(), (tallest(rows) as f32 * ROW).max(110.0) + 28.0);
    let (area, r) = ui.allocate_exact_size(size, Sense::click());
    let p = ui.painter_at(area);
    p.rect_filled(area, 10.0, SCREEN);
    // the bar of the game, where there is room for it
    let bar = if area.width() > 430.0 { 88.0 } else { 0.0 };
    if bar > 0.0 {
        p.rect_filled(area.with_max_x(area.left() + bar), egui::CornerRadius { nw: 10, sw: 10, ne: 0, se: 0 }, BAR);
        let button = Rect::from_min_size(area.min + Vec2::new(3.0, 12.0), Vec2::new(bar - 6.0, 44.0));
        bevel(&p, button, BAR_EDGE);
        p.text(button.center(), Align2::CENTER_CENTER, pick(lang, "Competitions", "Competições"), FontId::proportional(12.5), Color32::from_gray(225));
    }
    let width = |r: &Shown| p.layout_no_wrap(r.text.clone(), FontId::proportional(LETTERS), INK).size().x + if r.inside.is_empty() { 30.0 } else { 40.0 };
    // where each open menu is: beside the row it opens from; without room for all of them, each one goes over a part of the
    // one before it
    let start = area.min + Vec2::new(bar.max(8.0), 12.0);
    let room = area.right() - 6.0 - start.x;
    let boxes = |lit: &[usize]| {
        let mut out: Vec<(Rect, &[Shown])> = Vec::new();
        let (mut rows, mut corner) = (rows, start);
        for level in 0..=lit.len() {
            let size = Vec2::new(rows.iter().map(width).fold(110.0, f32::max).min(room), rows.len() as f32 * ROW + 4.0);
            let one = Rect::from_min_size(Pos2::new(corner.x, corner.y.min(area.bottom() - size.y - 10.0).max(area.top() + 4.0)), size);
            out.push((one, rows));
            let Some((k, row)) = lit.get(level).and_then(|k| Some((*k, rows.get(*k)?))).filter(|(_, r)| !r.inside.is_empty()) else { break };
            (rows, corner) = (&row.inside, Pos2::new(one.right(), one.top() + k as f32 * ROW));
        }
        let last = out.last().map_or(0.0, |b| b.0.width());
        let part = ((room - last) / (corner.x - start.x).max(1.0)).min(1.0);
        for (one, _) in &mut out {
            let x = start.x + ((one.left() - start.x) * part).min(room - one.width());
            *one = one.translate(Vec2::new(x - one.left(), 0.0));
        }
        out
    };
    let mut clicked = None;
    if let Some(q) = r.hover_pos() {
        // the last one opened is over the others
        let hit = boxes(lit).into_iter().enumerate().rev().find(|(_, b)| b.0.contains(q)).map(|(level, b)| (level, ((q.y - b.0.top() - 2.0) / ROW).max(0.0) as usize, b.1));
        if let Some((level, k, row)) = hit.and_then(|(level, k, rows)| Some((level, k, rows.get(k)?))).filter(|h| h.2.what != What::Line) {
            lit.truncate(level);
            lit.push(k);
            if row.what != What::Own {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                clicked = r.clicked().then(|| lit.clone());
            }
        }
    }
    for (level, (at, rows)) in boxes(lit).into_iter().enumerate() {
        p.rect_filled(at.translate(Vec2::new(3.0, 3.0)), 0.0, Color32::from_black_alpha(110));
        for (k, row) in rows.iter().enumerate() {
            let one = Rect::from_min_size(at.min + Vec2::new(0.0, 2.0 + k as f32 * ROW), Vec2::new(at.width(), ROW));
            p.rect_filled(one, 0.0, if lit.get(level) == Some(&k) { LIT } else { ROWS[k % 2] });
            if row.what == What::Line {
                for (y, color) in [(-0.5, GROOVE[0]), (0.5, GROOVE[1])] {
                    p.hline(at.left() + 5.0..=at.right() - 5.0, one.center().y + y, Stroke::new(1.0_f32, color));
                }
                continue;
            }
            let text = cut(ui, &row.text, LETTERS, INK, at.width() - 28.0);
            p.galley(Pos2::new(at.left() + 14.0, one.center().y - text.size().y / 2.0), text, INK);
            if !row.inside.is_empty() {
                let tip = Pos2::new(at.right() - 7.0, one.center().y);
                p.add(egui::Shape::convex_polygon(vec![tip, tip + Vec2::new(-5.0, -5.0), tip + Vec2::new(-5.0, 5.0)], INK, Stroke::NONE));
            }
        }
        bevel(&p, at, EDGE);
    }
    clicked
}

/// The edge of what stands out of the screen: lit at the left and the top, dark at the right and the bottom.
fn bevel(p: &Painter, at: Rect, [light, dark]: [Color32; 2]) {
    let pen = |color| Stroke::new(2.0_f32, color);
    let at = at.shrink(1.0);
    p.line_segment([at.right_top(), at.right_bottom()], pen(dark));
    p.line_segment([at.left_bottom(), at.right_bottom()], pen(dark));
    p.line_segment([at.left_top(), at.right_top()], pen(light));
    p.line_segment([at.left_top(), at.left_bottom()], pen(light));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree() -> Vec<Json> {
        Json::parse(r#"["a", {"menu": "M", "items": ["b", {"menu": "N", "items": ["c"]}]}, "d"]"#).unwrap().arr().to_vec()
    }

    /// The lines are a, M, b, N, c, d: a row dropped on each part of them.
    #[test]
    fn where_a_row_is_dropped() {
        let tree = tree();
        let page = MenusPage::default();
        let lines = page.lines(&tree, 0);
        assert_eq!(lines.len(), 6);
        let at = |y, inside| target(&lines, &tree, y, inside);
        assert_eq!((at(0.2, 0), at(0.8, 0)), (Target::Gap(vec![0], 0), Target::Gap(vec![1], 1)));
        assert_eq!((at(1.1, 0), at(1.5, 0), at(1.9, 0)), (Target::Gap(vec![1], 1), Target::Into(vec![1, 2], 1), Target::Gap(vec![1, 0], 2)));
        // below the last row of two submenus: in the inner one, in the outer one or in none, by where the mouse is
        assert_eq!([at(4.9, 4), at(4.9, 1), at(4.9, 0)], [Target::Gap(vec![1, 1, 1], 5), Target::Gap(vec![1, 2], 5), Target::Gap(vec![2], 5)]);
        assert_eq!((at(5.9, 0), at(9.0, 0)), (Target::Gap(vec![3], 6), Target::Gap(vec![3], 6)));
        // a closed one, and an empty tree
        let mut page = MenusPage::default();
        page.closed.insert(names(&tree, &[1]));
        let lines = page.lines(&tree, 2);
        assert_eq!((lines.len(), target(&lines, &tree, 1.9, 0)), (5, Target::Gap(vec![2], 2)));
        assert_eq!(target(&page.lines(&[], 1), &[], 0.4, 0), Target::Gap(vec![0], 0));
    }

    /// What the buttons do to the row chosen, and which have nothing to do for it.
    #[test]
    fn the_buttons() {
        let tree = tree();
        let of = |chosen: Option<Chosen>, act: Act| MenusPage { chosen, ..MenusPage::default() }.done(&act, &tree).map(|c| (c.tree.len(), c.chosen));
        let row = |at: &[usize]| Some(Chosen::Row(at.to_vec()));
        assert_eq!(of(row(&[0]), Act::Step(Step::Down)), Some((3, row(&[1]))));
        assert_eq!(of(row(&[0]), Act::Step(Step::In)), Some((2, row(&[0, 0]))));
        assert_eq!(of(row(&[0]), Act::To(vec![1, 1])), Some((2, row(&[0, 1, 1]))));
        assert_eq!(of(row(&[1, 0]), Act::Line), Some((3, row(&[1, 1]))));
        assert_eq!(of(None, Act::Submenu), Some((4, row(&[3]))));
        assert_eq!(of(row(&[1]), Act::Dissolve), Some((4, row(&[1]))));
        assert_eq!(of(Some(Chosen::After("x".into())), Act::To(Vec::new())), Some((4, row(&[3]))));
        assert_eq!(of(Some(Chosen::After("x".into())), Act::Hide), Some((4, row(&[3]))));
        for (chosen, act) in [(None, Act::Out), (row(&[1]), Act::Hide), (row(&[0]), Act::Dissolve), (row(&[1]), Act::To(vec![1])), (row(&[0]), Act::Step(Step::Up))] {
            assert_eq!(of(chosen.clone(), act.clone()), None, "{chosen:?} {act:?}");
        }
    }
}
