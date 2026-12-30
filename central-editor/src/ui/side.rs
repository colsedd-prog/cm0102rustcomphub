//! The list by nation at the left: a search, a filter, on and off, and the competitions without a file.

use super::theme::{self, colors, small};
use super::Page;
use crate::hub::lang::{pick, Lang};
use crate::model::catalogue::Catalogue;
use crate::model::country::sets_of;
use crate::model::project::{Project, Status};
use crate::model::tree::{fold, Branch, Group, Row};
use eframe::egui::{self, Align, Color32, FontId, Id, Key, Layout, Modifiers, RichText, Sense, TextEdit, Ui, Vec2};
use crate::hub::pack::names;
use std::collections::{BTreeSet, HashMap};

#[derive(Clone, Copy, PartialEq, Default)]
enum Filter {
    #[default]
    All,
    /// The ones the player changed or made.
    Mine,
    Off,
}

#[derive(Default)]
pub struct Side {
    search: String,
    filter: Filter,
    /// The titles of the open branches.
    open: BTreeSet<String>,
    /// The file to bring into view.
    wanted: Option<String>,
    pub focus: bool,
    /// The line the keys are at.
    at: Option<usize>,
}

/// The list, for the keys.
pub const LIST: &str = "the list of nations";

/// What the catalogue has for what the game does not set up: the seasons of each nation, and the one of each competition of the
/// database. The files of a nation are read when it is open in the list.
#[derive(Default)]
pub struct Ready {
    /// The folder and the language they were read of.
    of: Option<(u64, Lang)>,
    nations: HashMap<i32, String>,
    comps: HashMap<i32, String>,
    read: BTreeSet<i32>,
}

impl Ready {
    pub fn look(&mut self, p: &Project, c: Option<&mut Catalogue>, side: &Side, tree: &[Branch], lang: Lang) {
        let (Some(c), Some(db)) = (c, &p.db) else { return };
        if self.of != Some((c.stamp, lang)) {
            *self = Ready { of: Some((c.stamp, lang)), ..Ready::default() };
            for b in tree.iter().filter(|b| b.group == Group::Others) {
                let Some(id) = b.nation_id else { continue };
                let sets = sets_of(c, p, id);
                if !sets.is_empty() {
                    self.nations.insert(id, sets.iter().map(|s| c.era(*s, lang)).collect::<Vec<_>>().join(", "));
                }
            }
        }
        let looking = !side.search.trim().is_empty();
        for b in tree.iter().filter(|b| b.group != Group::International && b.rows.iter().any(|r| r.key.is_none())) {
            let Some(id) = b.nation_id.filter(|id| !self.read.contains(id)) else { continue };
            if !side.open.contains(&b.title) && !(looking && b.words.contains(&fold(side.search.trim()))) {
                continue;
            }
            self.read.insert(id);
            for set in sets_of(c, p, id) {
                let open = c.open(set);
                for f in open.files.iter().filter(|(k, _)| !k.starts_with("nation:")).map(|x| x.1) {
                    if let Some(row) = db.comp(names(f)) {
                        self.comps.entry(row.id).or_insert_with(|| c.era(set, lang));
                    }
                }
            }
        }
    }

    pub fn of_nation(&self, id: i32) -> Option<&str> {
        self.nations.get(&id).map(String::as_str)
    }
}

pub enum Asked {
    Open(String),
    /// One of the pages that are of no file.
    Page(Page),
    Turn(String, bool),
    /// A competition of the database without a file, and its nation.
    NewCompetition(i32, Option<i32>),
    NewNation(i32),
    /// A search in the catalogue.
    Find(String),
}

enum Line<'a> {
    Group(Group),
    Branch(&'a Branch, bool),
    Row(&'a Branch, &'a Row),
}

const HIGH: f32 = 28.0;

impl Side {
    /// Shows only what the player changed or made.
    pub fn show_mine(&mut self) {
        (self.search, self.filter) = (String::new(), Filter::Mine);
    }

    /// For the captures: a search, with what it finds open.
    pub fn look_for(&mut self, text: &str, tree: &[Branch]) -> bool {
        self.search = text.to_string();
        self.open.extend(tree.iter().filter(|b| b.words.contains(&fold(text))).map(|b| b.title.clone()));
        false
    }

    /// Opens the branch of a file and brings it into view.
    pub fn reveal(&mut self, tree: &[Branch], key: &str) {
        let has = |b: &&Branch| b.key.as_deref() == Some(key) || b.rows.iter().any(|r| r.key.as_deref() == Some(key));
        if let Some(b) = tree.iter().find(has) {
            self.open.insert(b.title.clone());
            self.wanted = Some(key.to_string());
        }
    }

    /// `out` has the files the game leaves out for what is wrong with them.
    #[allow(clippy::too_many_arguments)]
    pub fn show(&mut self, ui: &mut Ui, tree: &[Branch], now: Option<&str>, page: &Page, ready: &Ready, out: &BTreeSet<String>, lang: Lang) -> Option<Asked> {
        let t = |en, pt| pick(lang, en, pt);
        let mut asked = None;
        ui.add_space(8.0);
        let margin = egui::Margin { left: 10, right: if self.search.is_empty() { 10 } else { 30 }, top: 7, bottom: 7 };
        let search = ui.add(TextEdit::singleline(&mut self.search).id(Id::new("search")).hint_text(t("Search nations and competitions", "Procurar países e competições")).desired_width(f32::INFINITY).margin(margin));
        let list = Id::new(LIST);
        let mut to_list = false;
        if !self.search.is_empty() {
            let place = egui::Rect::from_center_size(search.rect.right_center() + Vec2::new(14.0, 0.0), Vec2::splat(22.0));
            let mut end = ui.new_child(egui::UiBuilder::new().max_rect(place).id_salt("clear"));
            if theme::mini(&mut end, "✖", t("Clear the search (Esc)", "Limpar a procura (Esc)"), 22.0, None).clicked() || (search.has_focus() || search.lost_focus()) && ui.input(|i| i.key_pressed(Key::Escape)) {
                self.search.clear();
            }
        }
        if search.has_focus() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown)) {
            (to_list, self.at) = (true, None);
        }
        if std::mem::take(&mut self.focus) {
            search.request_focus();
        }
        theme::choice(ui, &mut self.filter, &[(Filter::All, t("All", "Tudo")), (Filter::Mine, t("Edited and new", "Editados e novos")), (Filter::Off, t("Off", "Desligadas"))]);
        legend(ui, lang);
        ui.add_space(4.0);
        for (to, symbol, name, tip) in [
            (Page::Catalogue, "📚", t("Catalogue", "Catálogo"), t("Competitions as they are really played, to choose and use", "Competições como são de verdade, para escolher e usar")),
            (Page::Menus, "☰", t("Menus of competitions", "Menus de competições"), t("The order, the submenus and the names in the menus of the game", "A ordem, os submenus e os nomes nos menus do jogo")),
        ] {
            ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), HIGH), Layout::left_to_right(Align::Center), |ui| {
                ui.set_min_size(Vec2::new(ui.available_width(), HIGH));
                let on = to == *page;
                if background(ui, on, name).on_hover_text(tip).clicked() {
                    asked = Some(Asked::Page(to));
                }
                let color = if on { ui.visuals().selection.stroke.color } else { colors(ui).text };
                ui.add_space(6.0);
                let left = ui.cursor().left();
                ui.label(RichText::new(symbol).size(14.0).color(if on { color } else { colors(ui).green }));
                ui.add_space((left + 26.0 - ui.cursor().left()).max(0.0));
                ui.label(RichText::new(name).size(14.5).color(color));
            });
        }

        let wanted = fold(&self.search);
        let words: Vec<&str> = wanted.split_whitespace().collect();
        let looking = !words.is_empty() || self.filter != Filter::All;
        let mine = |s: Option<Status>, changed: bool| changed || matches!(s, Some(Status::Edited | Status::New));
        let mut lines: Vec<Line> = Vec::new();
        let mut group = None;
        for b in tree {
            let title = &b.words;
            let whole = words.iter().all(|w| title.contains(w));
            let fits = |r: &&Row| {
                let name = fold(&r.name);
                (whole || words.iter().all(|w| name.contains(w) || title.contains(w))) && match self.filter {
                    Filter::All => true,
                    Filter::Mine => mine(r.status, r.changed),
                    Filter::Off => !r.on,
                }
            };
            let rows: Vec<&Row> = b.rows.iter().filter(fits).collect();
            let itself = whole && match self.filter {
                Filter::All => true,
                Filter::Mine => mine(b.status, b.changed),
                Filter::Off => false,
            };
            if rows.is_empty() && !itself {
                continue;
            }
            if group != Some(b.group) {
                group = Some(b.group);
                lines.push(Line::Group(b.group));
            }
            // a search opens what it found, unless it found the whole nation
            let open = self.open.contains(&b.title) || looking && !(whole && !words.is_empty() && self.filter == Filter::All);
            lines.push(Line::Branch(b, open));
            if open {
                lines.extend(rows.into_iter().map(|r| Line::Row(b, r)));
            }
        }
        if lines.is_empty() {
            ui.add_space(12.0);
            ui.label(small(ui, t("Nothing here", "Nada aqui")));
            if !words.is_empty() {
                let text = RichText::new(t("Look for it in the catalogue", "Procurar no catálogo")).size(13.5).color(colors(ui).green);
                if ui.add(egui::Button::new(text).frame(false)).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    asked = Some(Asked::Find(self.search.trim().to_string()));
                }
            }
        }
        let mut area = egui::ScrollArea::vertical().id_salt("nations").auto_shrink([false, false]);
        // the keys: up and down, right and left to open and close, and Enter
        ui.interact(ui.available_rect_before_wrap(), list, Sense::focusable_noninteractive());
        if to_list {
            ui.memory_mut(|m| m.request_focus(list));
        }
        let keys = to_list || ui.memory(|m| m.has_focus(list));
        let mut moved = None;
        if keys {
            let filter = egui::EventFilter { vertical_arrows: true, horizontal_arrows: true, ..Default::default() };
            ui.memory_mut(|m| m.set_focus_lock_filter(list, filter));
            let [up, down, left, right, enter] = [Key::ArrowUp, Key::ArrowDown, Key::ArrowLeft, Key::ArrowRight, Key::Enter].map(|k| ui.input_mut(|i| i.consume_key(Modifiers::NONE, k)));
            let is_line = |i: &usize| !matches!(lines[*i], Line::Group(_));
            let was = self.at.filter(|i| *i < lines.len() && is_line(i));
            let mut at = was.or_else(|| (0..lines.len()).find(is_line));
            if let Some(i) = at {
                match &lines[i] {
                    _ if was.is_none() => {}
                    _ if up => at = (0..i).rev().find(is_line).or(at),
                    _ if down => at = (i + 1..lines.len()).find(is_line).or(at),
                    Line::Branch(b, false) if right && !b.rows.is_empty() => _ = self.open.insert(b.title.clone()),
                    Line::Branch(b, true) if left => _ = self.open.remove(&b.title),
                    Line::Row(..) if left => at = (0..i).rev().find(|k| matches!(lines[*k], Line::Branch(..))).or(at),
                    Line::Branch(b, _) if enter => asked = b.key.clone().map(Asked::Open).or(b.nation_id.map(Asked::NewNation)),
                    Line::Row(b, r) if enter => asked = open_row(b, r),
                    _ => {}
                }
            }
            moved = at.filter(|_| at != was);
            self.at = at;
        }
        if let Some(y) = moved.map(|i| i as f32 * HIGH) {
            let shown: (f32, f32) = ui.data(|d| d.get_temp(Id::new("nations shown"))).unwrap_or((0.0, 0.0));
            if y < shown.0 || y + HIGH > shown.1 {
                area = area.vertical_scroll_offset(if y < shown.0 { y } else { y + HIGH - (shown.1 - shown.0) });
            }
        }
        if let Some(key) = self.wanted.take() {
            let at = lines.iter().position(|l| match l {
                Line::Branch(b, _) => b.key.as_deref() == Some(&key),
                Line::Row(_, r) => r.key.as_deref() == Some(&key),
                Line::Group(_) => false,
            });
            let id = Id::new("nations shown");
            let shown: (f32, f32) = ui.data(|d| d.get_temp(id)).unwrap_or((0.0, 0.0));
            // only when it is out of view
            if let Some(y) = at.map(|i| i as f32 * HIGH).filter(|y| *y < shown.0 || *y + HIGH > shown.1) {
                area = area.vertical_scroll_offset(((y - (shown.1 - shown.0) / 3.0) / HIGH).floor().max(0.0) * HIGH);
            }
        }
        ui.spacing_mut().item_spacing.y = 0.0;
        area.show_viewport(ui, |ui, view| {
            ui.data_mut(|d| d.insert_temp(Id::new("nations shown"), (view.top(), view.bottom())));
            ui.set_height(lines.len() as f32 * HIGH);
            let first = (view.top() / HIGH).floor().max(0.0) as usize;
            let last = ((view.bottom() / HIGH).ceil() as usize).min(lines.len());
            let top = ui.max_rect().top();
            for (i, l) in lines.iter().enumerate().take(last).skip(first) {
                let rect = egui::Rect::from_min_size(egui::pos2(ui.max_rect().left(), top + i as f32 * HIGH), Vec2::new(ui.available_width(), HIGH));
                if keys && self.at == Some(i) {
                    ui.painter().rect_stroke(rect.shrink2(Vec2::new(1.0, 1.0)), 6.0, egui::Stroke::new(1.2_f32, colors(ui).green), egui::StrokeKind::Inside);
                }
                let mut line = ui.new_child(egui::UiBuilder::new().max_rect(rect).id_salt(i).layout(Layout::left_to_right(Align::Center)));
                // the keys go on from the line of a click
                if !matches!(l, Line::Group(_)) && ui.input(|i| i.pointer.primary_clicked() && i.pointer.interact_pos().is_some_and(|p| rect.contains(p))) && ui.ui_contains_pointer() {
                    self.at = Some(i);
                    ui.memory_mut(|m| m.request_focus(list));
                }
                match l {
                    Line::Group(g) => group_title(&mut line, *g, lang),
                    Line::Branch(b, open) => {
                        if self.branch(&mut line, b, *open, now, ready, out, lang, &mut asked) {
                            if !self.open.remove(&b.title) {
                                self.open.insert(b.title.clone());
                            }
                        }
                    }
                    Line::Row(b, r) => row(&mut line, b, r, now, ready, out, lang, &mut asked),
                }
            }
        });
        asked
    }

    /// Whether its arrow was clicked.
    #[allow(clippy::too_many_arguments)]
    fn branch(&self, ui: &mut Ui, b: &Branch, open: bool, now: Option<&str>, ready: &Ready, out: &BTreeSet<String>, lang: Lang, asked: &mut Option<Asked>) -> bool {
        let c = colors(ui);
        let chosen = b.key.is_some() && b.key.as_deref() == now;
        let r = background(ui, chosen, &b.title);
        let on_chosen = ui.visuals().selection.stroke.color;
        ui.spacing_mut().item_spacing.x = 4.0;
        let mut toggle = false;
        if b.rows.is_empty() {
            ui.add_space(26.0);
        } else {
            toggle = theme::mini(ui, if open { "▾" } else { "▸" }, if open { pick(lang, "Close", "Fechar") } else { pick(lang, "Open", "Abrir") }, 22.0, None).clicked();
        }
        let right = Layout::right_to_left(Align::Center);
        ui.with_layout(right, |ui| {
            ui.add_space(6.0);
            let count = small(ui, if b.rows.is_empty() { String::new() } else { b.rows.len().to_string() });
            ui.label(if chosen { count.color(on_chosen) } else { count });
            match (b.group, b.nation_id) {
                (Group::Others, Some(id)) => {
                    if theme::mini(ui, "➕", pick(lang, "Make it playable", "Tornar jogável"), 22.0, None).clicked() {
                        *asked = Some(Asked::NewNation(id));
                    }
                    if let Some(seasons) = ready.of_nation(id) {
                        let newest = seasons.split(", ").next().unwrap_or("");
                        ui.add(egui::Label::new(RichText::new(format!("{} {newest}", pick(lang, "catalogue", "catálogo"))).size(12.0).color(c.green)).extend())
                            .on_hover_text(format!("{}: {seasons}", pick(lang, "Ready in the catalogue. Click on the plus sign to use it", "Pronto no catálogo. Clique no sinal de mais para usar")));
                    }
                }
                _ if b.key.as_ref().is_some_and(|k| out.contains(k)) => left_out(ui, lang),
                _ => dot(ui, b.status, b.changed, chosen, lang),
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add(egui::Label::new(RichText::new(&b.title).size(14.5).color(if chosen { on_chosen } else if b.group == Group::Others { c.grey } else { c.text })).truncate());
            });
        });
        if r.clicked() {
            match &b.key {
                Some(k) => *asked = Some(Asked::Open(k.clone())),
                None => toggle = true,
            }
            // a nation opens with its competitions
            toggle |= b.key.is_some() && !open;
            // one with only clubs opens as a country to be made
            if b.key.is_none() && b.rows.is_empty() {
                *asked = b.nation_id.map(Asked::NewNation);
            }
        }
        toggle
    }
}

fn background(ui: &mut Ui, chosen: bool, name: &str) -> egui::Response {
    let rect = ui.max_rect().shrink2(Vec2::new(0.0, 1.0));
    let r = ui.interact(rect, ui.id().with("line"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, chosen, name));
    let c = colors(ui);
    if chosen || r.contains_pointer() || r.has_focus() {
        ui.painter().rect_filled(rect, 6.0, if chosen { c.chosen } else { c.inner });
    }
    r
}

fn group_title(ui: &mut Ui, g: Group, lang: Lang) {
    let text = match g {
        Group::International => pick(lang, "BETWEEN NATIONS", "ENTRE PAÍSES"),
        Group::Playable => pick(lang, "PLAYABLE NATIONS", "PAÍSES JOGÁVEIS"),
        Group::Others => pick(lang, "THE OTHER NATIONS", "OS OUTROS PAÍSES"),
    };
    ui.add_space(4.0);
    let c = colors(ui);
    ui.painter().text(ui.max_rect().left_bottom() + Vec2::new(4.0, -6.0), egui::Align2::LEFT_BOTTOM, text, FontId::proportional(11.5), c.grey);
}

/// What the marks of the list are, for nobody to take them for warnings.
fn legend(ui: &mut Ui, lang: Lang) {
    let c = colors(ui);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(3.0, 0.0);
        let mut mark = |color: Color32, ring: bool, text: &str| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(14.0, 18.0), Sense::hover());
            if ring {
                ui.painter().circle_stroke(rect.center(), 6.0, egui::Stroke::new(1.2_f32, color));
            } else {
                ui.painter().circle_filled(rect.center(), 3.5, color);
            }
            ui.label(small(ui, text).size(12.0));
            ui.add_space(7.0);
        };
        mark(c.edited, false, pick(lang, "edited", "editado"));
        mark(c.blue, false, pick(lang, "new", "novo"));
        mark(c.grey, true, pick(lang, "not saved yet", "falta gravar"));
        ui.label(RichText::new("📦").size(12.0).color(c.grey));
        ui.label(small(ui, pick(lang, "from a pack", "de pacote")).size(12.0));
    });
}

/// The sign of a file the game leaves out, in the place of its dot.
fn left_out(ui: &mut Ui, lang: Lang) {
    ui.label(RichText::new("⚠").size(13.0).color(colors(ui).red)).on_hover_text(super::left_out_tip(lang));
}

/// What a file is: nothing for the original's, a dot for an edited one and another for a new one, a box for one of a pack; a ring
/// while not saved. On the chosen row the dot is of the colour of the text.
fn dot(ui: &mut Ui, status: Option<Status>, changed: bool, chosen: bool, lang: Lang) {
    let c = colors(ui);
    let (color, text) = match status {
        Some(Status::Edited) => (c.edited, pick(lang, "Edited by you", "Editado por você")),
        Some(Status::New) => (c.blue, pick(lang, "New, made by you", "Novo, feito por você")),
        Some(Status::Packed) if !changed => {
            ui.label(RichText::new("📦").size(12.0).color(if chosen { ui.visuals().selection.stroke.color } else { c.grey })).on_hover_text(pick(lang, "From a pack", "De um pacote"));
            return;
        }
        _ if changed => (c.grey, pick(lang, "Taken back", "Voltou atrás")),
        _ => return,
    };
    let color = if chosen { ui.visuals().selection.stroke.color } else { color };
    let (rect, r) = ui.allocate_exact_size(Vec2::new(14.0, 20.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 3.5, color);
    if changed {
        ui.painter().circle_stroke(rect.center(), 6.0, egui::Stroke::new(1.2_f32, color));
    }
    let more = if changed { pick(lang, "not saved yet", "ainda não gravado") } else { "" };
    let text = [text, more].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(", ");
    r.on_hover_text(text);
}

/// What a competition of the list opens: its file, or the page that makes one.
fn open_row(b: &Branch, r: &Row) -> Option<Asked> {
    match (&r.key, r.comp) {
        (Some(k), _) => Some(Asked::Open(k.clone())),
        // the competitions of a country come with the country
        (None, _) if b.group == Group::Others && b.nation_id.is_some() => b.nation_id.map(Asked::NewNation),
        (None, id) => Some(Asked::NewCompetition(id?, b.nation_id.filter(|_| b.group == Group::Playable))),
    }
}

#[allow(clippy::too_many_arguments)]
fn row(ui: &mut Ui, b: &Branch, r: &Row, now: Option<&str>, ready: &Ready, out: &BTreeSet<String>, lang: Lang, asked: &mut Option<Asked>) {
    let c = colors(ui);
    let chosen = r.key.is_some() && r.key.as_deref() == now;
    let back = background(ui, chosen, &r.name);
    let on_chosen = ui.visuals().selection.stroke.color;
    let dim = r.key.is_none() || r.absent || !r.on;
    ui.add_space(26.0);
    ui.spacing_mut().item_spacing.x = 4.0;
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.add_space(6.0);
        if let Some(key) = r.key.as_ref().filter(|_| r.may_turn_off) {
            let tip = match &r.without {
                Some(n) => format!("{} {n}", pick(lang, "Off: not held without", "Desligada: não acontece sem")),
                None if r.on => pick(lang, "On: click to leave it out of the game", "Ligada: clique para deixá-la fora do jogo").to_string(),
                None => pick(lang, "Off: click to put it in the game", "Desligada: clique para pô-la no jogo").to_string(),
            };
            if theme::switch(ui, r.on, r.without.is_none()).on_hover_text(tip).clicked() {
                *asked = Some(Asked::Turn(key.clone(), !r.on));
            }
        }
        if r.key.as_ref().is_some_and(|k| out.contains(k)) { left_out(ui, lang) } else { dot(ui, r.status, r.changed, chosen, lang) }
        let there = r.comp.filter(|_| r.key.is_none()).and_then(|id| ready.comps.get(&id));
        let note = match there {
            Some(season) => RichText::new(format!("{} {season}", pick(lang, "in the catalogue,", "no catálogo,"))).size(12.5).color(c.green),
            None => small(ui, r.note.as_str()),
        };
        ui.add(egui::Label::new(if chosen { note.color(on_chosen) } else { note }).extend());
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            let color = if chosen { on_chosen } else if dim { c.grey } else { c.text };
            let color = if !r.on { color.gamma_multiply(0.7) } else { color };
            let name = ui.add(egui::Label::new(RichText::new(&r.name).size(14.0).color(color)).truncate());
            if r.absent {
                name.on_hover_text(pick(lang, "The open database does not have this competition", "A base aberta não tem esta competição"));
            }
        });
    });
    if back.clicked() {
        *asked = open_row(b, r).or(asked.take());
    }
    if r.key.is_none() {
        let ready = r.comp.is_some_and(|id| ready.comps.contains_key(&id));
        back.on_hover_text(if ready { pick(lang, "The catalogue has its file. Click to use it", "O catálogo tem o arquivo dela. Clique para usar") } else { pick(lang, "The game does not set this competition up. Click to make a file for it", "O jogo não monta esta competição. Clique para criar um arquivo para ela") });
    }
}

/// The colour a status goes by.
pub fn color_of(ui: &Ui, s: Status) -> Color32 {
    let c = colors(ui);
    match s {
        Status::Original | Status::Packed => c.grey,
        Status::Edited => c.edited,
        Status::New => c.blue,
    }
}
