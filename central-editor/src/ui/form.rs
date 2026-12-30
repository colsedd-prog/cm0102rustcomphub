//! The forms: any member of a file drawn from its line in the schema, and what was changed in the frame.
//!
//! A member is a row (name and help at the left, the value at the right), a cell (the name over the value, several side
//! by side) or a block with a heading. Only what the file has is drawn; the rest is behind "add a field". What has no
//! line in the schema, and the bridge to the original exe, is shown read-only at the end.

use super::picker::{self, Item, Lists};
use super::theme::{self, colors, small};
use super::{entrants, rounds};
use crate::hub::country::{nation_of, NATION, TAKEN};
use crate::hub::json::Json;
use crate::hub::lang::{pick, Lang};
use crate::hub::rounds::{easter_text, from_easter};
use crate::hub::schema::{self, competition as lines, words, Field, Kind, Text2};
use crate::hub::validate::{Finding, Level};
use crate::model::bracket::{campaign, Bracket};
use crate::model::changes::short;
use crate::model::project::{Edit, Project};
use crate::model::say::{self, Say};
use crate::model::stages;
use crate::model::table::of_path as of_table;
use crate::model::tree::cited;
use crate::model::years::{places, under, written_at};
use eframe::egui::{self, collapsing_header::CollapsingState, Align, DragValue, Id, Layout, Rect, RichText, Stroke, TextEdit, Ui, Vec2};
use std::cell::Cell;
use std::rc::Rc;

pub struct Form<'a> {
    pub p: &'a Project,
    pub key: &'a str,
    pub file: &'a Json,
    /// "competition", "nation" or "world"
    pub kind: &'static str,
    pub lang: Lang,
    pub lists: &'a Lists,
    /// The ones of this file.
    pub findings: Vec<&'a Finding>,
    pub bracket: &'a Bracket,
    /// The place to show, and whether to scroll to it.
    pub goto: Option<(&'a str, bool)>,
    /// Where it was drawn: the page scrolls to it at the end, as an area inside the page keeps for itself what is asked.
    pub place: Cell<Option<Rect>>,
    /// The season the dates are shown in.
    pub year: i32,
    // asked in this frame
    pub edits: Vec<Edit>,
    pub resets: Vec<String>,
    /// Whole files in place of the ones there are.
    pub files: Vec<(String, Json)>,
    /// Another file to open.
    pub open: Option<String>,
    /// A place of this file to go to.
    pub show: Option<String>,
    pub message: Option<String>,
    /// The game's folder is to be opened.
    pub folder: bool,
}

/// A value with its place in the file and what the original, or the pack, has there.
#[derive(Clone)]
pub struct At<'a> {
    pub path: String,
    pub v: &'a Json,
    /// `None` where the file has no original, or the two lists do not go side by side.
    pub o: Option<&'a Json>,
}

fn join(path: &str, key: &str) -> String {
    if path.is_empty() { key.to_string() } else { format!("{path}.{key}") }
}

/// Whether a place is this one or inside it.
fn within(place: &str, path: &str) -> bool {
    place.strip_prefix(path).is_some_and(|r| r.is_empty() || r.starts_with('.'))
}

impl<'a> At<'a> {
    pub fn of(&self, key: &str) -> At<'a> {
        At { path: join(&self.path, key), v: self.v.at(key), o: self.o.map(|o| o.at(key)) }
    }

    pub fn item(&self, i: usize) -> At<'a> {
        let same = self.o.filter(|o| o.arr().len() == self.v.arr().len());
        At { path: join(&self.path, &i.to_string()), v: &self.v.arr()[i], o: same.map(|o| &o.arr()[i]) }
    }

    pub fn changed(&self) -> bool {
        self.o.is_some_and(|o| o != self.v)
    }

    fn last(&self) -> &str {
        self.path.rsplit('.').next().unwrap_or("")
    }
}

/// Whether a kind is this table of members.
pub fn is(kind: Kind, table: &'static [Field]) -> bool {
    matches!(kind, Kind::Group(f) | Kind::Patch(f) if std::ptr::eq(f.as_ptr(), table.as_ptr()) && !f.is_empty())
}

/// Edited in one place: no members or items of its own.
fn single(kind: Kind) -> bool {
    !matches!(kind, Kind::Group(_) | Kind::Patch(_) | Kind::List(_) | Kind::Tuple(_) | Kind::Map(..) | Kind::OneOf(_))
}

fn single_now(kind: Kind, v: &Json) -> bool {
    single(schema::chosen(kind, v))
}

/// A few single values that fit side by side.
fn few(kind: Kind, v: &Json) -> bool {
    match schema::chosen(kind, v) {
        Kind::Group(f) => f.len() <= 6 && f.iter().filter(|f| v.has(f.key)).all(|f| single_now(f.kind, v.get(f.key))),
        Kind::Tuple(f) => f.iter().enumerate().all(|(i, f)| single_now(f.kind, v.at(&i.to_string()))),
        _ => false,
    }
}

/// Whether the control of the kind can draw the value; deeper mistakes show in their own places.
fn fits(kind: Kind, v: &Json) -> bool {
    match kind {
        Kind::Group(_) | Kind::Club => matches!(v, Json::Obj(_)),
        Kind::List(_) => matches!(v, Json::Arr(_)),
        _ => schema::shape(kind, v),
    }
}

/// The controls where "nothing" is one more item of the list.
fn picked(kind: Kind) -> bool {
    matches!(kind, Kind::Choice(_) | Kind::Code(_) | Kind::Comp | Kind::CompName | Kind::Nation | Kind::NationName | Kind::Side | Kind::Club)
}

/// The width a value asks for in a cell.
fn natural(kind: Kind) -> f32 {
    match kind {
        Kind::Int(..) | Kind::Nth(..) | Kind::Bool | Kind::Switch(_) => 92.0,
        Kind::Money | Kind::Date | Kind::RoundDate => 150.0,
        Kind::Choice(w) if std::ptr::eq(w.as_ptr(), words::SLOTS.as_ptr()) || std::ptr::eq(w.as_ptr(), words::WEEKDAYS.as_ptr()) => 128.0,
        Kind::Code(c) if std::ptr::eq(c.as_ptr(), words::ROUND_YEARS.as_ptr()) => 118.0,
        Kind::Choice(_) | Kind::Code(_) | Kind::Nation | Kind::NationName | Kind::Text => 200.0,
        _ => 240.0,
    }
}

const NONE: &str = "\0none";
const GAP: f32 = 14.0;

/// Items of the same width side by side, in as many lines as they take.
pub fn flow(ui: &mut Ui, count: usize, width: f32, mut each: impl FnMut(&mut Ui, usize)) {
    let columns = (((ui.available_width() + GAP) / (width + GAP)) as usize).max(1);
    for line in 0..count.div_ceil(columns) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for i in line * columns..((line + 1) * columns).min(count) {
                theme::column(ui, width, |ui| each(ui, i));
            }
        });
    }
}

pub fn add_button(ui: &mut Ui, text: &str) -> egui::Response {
    let green = colors(ui).green;
    ui.add(egui::Button::new(RichText::new(format!("➕ {text}")).size(13.0).color(green)).frame(false)).on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// "£ 1,500,000", "1.5m", "1,5 milhão", "500 mil", "1.500,75", "-1", in either language; `None` for what is not one amount for
/// sure.
fn money_typed(text: &str) -> Option<f64> {
    let t: String = text.to_lowercase().chars().filter(|c| !c.is_whitespace() && *c != '£').collect();
    let (sign, t) = t.strip_prefix('-').map_or((1.0, t.as_str()), |t| (-1.0, t));
    let (number, word) = t.split_at(t.find(|c: char| !(c.is_ascii_digit() || ".,".contains(c))).unwrap_or(t.len()));
    let by = match word {
        "" => 1.0,
        "k" | "mil" | "thousand" => 1e3,
        "m" | "mi" | "milhão" | "milhao" | "milhões" | "milhoes" | "million" => 1e6,
        _ => return None,
    };
    let groups: Vec<&str> = number.split(['.', ',']).collect();
    let marks: Vec<char> = number.chars().filter(|c| !c.is_ascii_digit()).collect();
    let thousands = |groups: &[&str], marks: &[char]| (1..=3).contains(&groups[0].len()) && groups[1..].iter().all(|g| g.len() == 3) && marks.windows(2).all(|m| m[0] == m[1]);
    let (last, whole) = groups.split_last()?;
    let n = match &marks[..] {
        [] => number.parse::<f64>().ok()?,
        // "1.500 mil" may be one or the other
        [_] if last.len() == 3 && by == 1e3 => return None,
        _ if by == 1.0 && thousands(&groups, &marks) => groups.concat().parse().ok()?,
        // a decimal part: after a word any, alone only the pence
        [rest @ .., mark] if !last.is_empty() && !rest.contains(mark) && (by > 1.0 || last.len() == 2) && (rest.is_empty() && !whole[0].is_empty() || thousands(whole, rest)) => format!("{}.{last}", whole.concat()).parse().ok()?,
        _ => return None,
    };
    Some((sign * n * by).round())
}

impl<'a> Form<'a> {
    pub fn t(&self, en: &'static str, pt: &'static str) -> &'static str {
        pick(self.lang, en, pt)
    }

    /// What takes a value or the file back: to the pack's, to the original's, or to what the game makes for this database.
    pub fn back(&self) -> &'static str {
        if self.p.in_a_pack(self.key) {
            return self.t("Back to the pack's", "Voltar ao do pacote");
        }
        if self.p.is_fitted(self.key) { self.t("Back to this database's", "Voltar ao desta base") } else { self.t("Back to the original", "Voltar ao original") }
    }

    pub fn say(&self) -> Say<'a> {
        Say { p: self.p, lang: self.lang, stages: &self.bracket.numbers, league: self.file.at("class.type").str() == Some("league") }
    }

    /// The place of a member of the file.
    pub fn at(&self, path: &str) -> At<'a> {
        let original = self.p.entry(self.key).and_then(|e| e.base());
        path.split('.').fold(At { path: String::new(), v: self.file, o: original }, |at, k| match at.v {
            Json::Arr(a) if k.parse::<usize>().is_ok_and(|i| i < a.len()) => at.item(k.parse().unwrap_or(0)),
            _ => at.of(k),
        })
    }

    pub fn put(&mut self, path: &str, v: impl Into<Json>) {
        self.edits.push(Edit { path: path.to_string(), value: Some(v.into()) });
    }

    /// The whole file in the place of this one.
    pub fn replace(&mut self, file: Json) {
        self.files.push((self.key.to_string(), file));
    }

    pub fn take_out(&mut self, path: &str) {
        self.edits.push(Edit { path: path.to_string(), value: None });
    }

    fn id(&self, path: &str, what: &str) -> Id {
        Id::new((self.key, path, what))
    }

    // ------------------------------------------------------------------------------------------------ findings and the place to show

    /// Whether the place to show is this one or inside it.
    pub fn leads(&self, path: &str) -> bool {
        self.goto.is_some_and(|g| g.1 && within(g.0, path))
    }

    /// The mark around the place to show, when it is this one.
    pub fn mark(&self, ui: &Ui, path: &str, rect: Rect) {
        if let Some((_, scroll)) = self.goto.filter(|g| g.0 == path) {
            if scroll {
                ui.scroll_to_rect(rect.expand(24.0), None);
                self.place.set(Some(rect));
            }
            // nothing was found in a page that is a single member: it only opens
            if rect.height() > 0.0 {
                ui.painter().rect_stroke(rect.expand(5.0), 8.0, Stroke::new(2.0_f32, colors(ui).blue), egui::StrokeKind::Outside);
            }
        }
    }

    /// The same for a value drawn in one piece, whatever the place inside it.
    pub fn mark_whole(&self, ui: &Ui, path: &str, rect: Rect) {
        if let Some((place, _)) = self.goto.filter(|g| within(g.0, path)) {
            self.mark(ui, place, rect);
        }
    }

    fn found<'f>(&'f self, path: &'f str, inside: bool) -> impl Iterator<Item = &'a Finding> + 'f {
        self.findings.iter().copied().filter(move |f| f.path == path || inside && within(&f.path, path))
    }

    /// The worst thing found at a place or inside it.
    pub fn worst(&self, path: &str) -> Option<Level> {
        let mut found = self.found(path, true).peekable();
        found.peek()?;
        Some(if found.any(|f| f.level == Level::Error) { Level::Error } else { Level::Warning })
    }

    /// What was found there, in words under the value.
    pub fn notes(&self, ui: &mut Ui, path: &str, inside: bool) {
        for f in self.found(path, inside) {
            let color = if f.level == Level::Error { colors(ui).red } else { colors(ui).yellow }; // with its ⚠
            ui.label(RichText::new(format!("⚠ {}", f.message)).size(12.5).color(color));
        }
    }

    /// The changes by year that give a member of a block another value in the season shown or in a later one, and the way
    /// to each.
    pub fn by_year(&mut self, ui: &mut Ui, f: &Field, path: &str) {
        if self.file.get("variants").arr().is_empty() {
            return;
        }
        let now = written_at(self.file, path, self.year);
        let mut found: Vec<(String, String, String)> = Vec::new();
        for (at, year) in places(self.file, path, self.year) {
            let Some((i, _)) = at.strip_prefix("variants.").and_then(|r| r.split_once('.')).filter(|_| at == now || year > self.year) else { continue };
            let mut when = self.say().when(self.file.at(&format!("variants.{i}")));
            let this = format!("{} {}", self.t("In", "Em"), self.year);
            if at == now && when != this {
                when = format!("{this} ({when})");
            }
            let value = match schema::chosen(f.kind, self.file.at(&at)) {
                Kind::List(_) | Kind::Patch(_) => String::new(),
                _ => format!(": {}", self.say().member(f, self.file.at(&at))),
            };
            found.push((at, when, value));
        }
        let tip = self.t("A change by year gives it another value. A click goes to it", "Uma mudança por ano dá outro valor. Um clique vai até ela");
        let mut link = |ui: &mut Ui, text: String, at: String| {
            let text = RichText::new(text).size(12.5).color(colors(ui).blue);
            if ui.add(egui::Button::new(text).frame(false)).on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.show = Some(at);
            }
        };
        if found.is_empty() {
        } else if found.iter().all(|x| x.2.is_empty()) {
            // a year alone says nothing: what happens in it comes first
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(small(ui, pick(self.lang, "Changes by year:", "Muda por ano:")));
                for (at, when, _) in found {
                    link(ui, format!("↗ {}", when.to_lowercase()), at);
                }
            });
        } else {
            found.into_iter().for_each(|(at, when, value)| link(ui, format!("↗ {when}{value}"), at));
        }
    }

    // ------------------------------------------------------------------------------------------------ rows, cells and blocks

    /// The member taken out, or back to what null means.
    fn less(&mut self, f: &Field, at: &At) {
        match f.null {
            Some(_) if !at.v.is_null() => self.put(&at.path, Json::Null),
            _ => self.take_out(&at.path),
        }
    }

    /// The marks at the end of a member: back to the original, and take out.
    pub fn marks(&mut self, ui: &mut Ui, f: &Field, at: &At, hot: bool, size: f32) {
        let in_tuple = at.last().parse::<usize>().is_ok();
        // a change by year or an option has only the blocks it changes
        let of = at.path.rsplit_once('.').map_or("", |p| p.0);
        let may_go = !f.always || schema::find(self.file, of).is_some_and(|p| matches!(p.kind, Kind::Patch(_)));
        let less = may_go && !in_tuple || f.null.is_some() && !at.v.is_null();
        let changed = at.changed();
        if changed {
            let was = f.null.filter(|_| at.o.is_some_and(Json::is_null)).map(|n| self.t(n.0, n.1).to_string());
            let was = was.unwrap_or_else(|| at.o.map_or(String::new(), |o| self.say().value(f.kind, o)));
            if theme::mini(ui, "⟲", &format!("{}: {was}", self.back()), size, Some(colors(ui).edited)).clicked() {
                self.resets.push(at.path.clone());
            }
        }
        if less {
            let tip = match f.null {
                Some(n) if !at.v.is_null() => format!("{} {}", self.t("Change to:", "Trocar por:"), self.t(n.0, n.1)),
                _ => self.t("Take this field out", "Tirar este campo").to_string(),
            };
            if theme::mini(ui, "✖", &tip, size, (!hot).then_some(egui::Color32::TRANSPARENT)).clicked() {
                self.less(f, at);
            }
        }
    }

    fn row(&mut self, ui: &mut Ui, f: &'static Field, at: &At<'a>) {
        let full = ui.available_width();
        let left = (full * 0.34).clamp(170.0, 320.0);
        let right = full - left - 24.0 - 2.0 * 26.0;
        let top = ui.cursor().min;
        let hot = ui.rect_contains_pointer(Rect::from_min_size(top, Vec2::new(full, ui.data(|d| d.get_temp::<f32>(self.id(&at.path, "height"))).unwrap_or(40.0))));
        let r = ui.push_id(&at.path, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                theme::column(ui, left, |ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.add_space(4.0);
                    ui.label(RichText::new(f.label(self.lang)).color(colors(ui).text));
                    ui.label(small(ui, f.help(self.lang)));
                });
                theme::column(ui, right, |ui| {
                    self.control(ui, f.kind, at, f.null, right);
                    self.notes(ui, &at.path, single_now(f.kind, at.v));
                    self.by_year(ui, f, &at.path);
                });
                ui.spacing_mut().item_spacing.x = 2.0;
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| self.marks(ui, f, at, hot, 24.0));
            }).response
        }).inner;
        ui.data_mut(|d| d.insert_temp(self.id(&at.path, "height"), r.rect.height()));
        self.mark(ui, &at.path, r.rect);
        let y = ui.cursor().min.y + 1.0;
        ui.painter().hline(top.x..=top.x + full, y, Stroke::new(1.0_f32, colors(ui).line.gamma_multiply(0.6)));
        ui.add_space(8.0);
    }

    /// Members side by side, each under its name, in as many lines as they take.
    pub fn cells(&mut self, ui: &mut Ui, all: &[(&'static Field, At<'a>)]) {
        self.cells_and(ui, all, true, 0.0, |_, _| {});
    }

    /// The same, with the names or without them, and with something of the width `tail` after the last one: beside it when
    /// there is room, else below.
    fn cells_and(&mut self, ui: &mut Ui, all: &[(&'static Field, At<'a>)], named: bool, tail: f32, after: impl FnOnce(&mut Self, &mut Ui)) {
        let full = ui.available_width();
        let mut after = Some(after).filter(|_| tail > 0.0);
        let width = |ui: &Ui, f: &Field, v: &Json| {
            let text = |s: &str, size: f32| ui.painter().layout_no_wrap(s.to_string(), egui::FontId::proportional(size), colors(ui).text).size().x;
            let several = matches!(f.kind, Kind::OneOf(k) if k.len() > 1);
            let kind = schema::chosen(f.kind, v);
            let mut own = natural(kind);
            if v.is_null() && !picked(kind) {
                // what nothing means, and the button that sets it
                own = own.max(text(f.null.map_or("–", |n| self.t(n.0, n.1)), 14.5) + text(self.t("Set", "Definir"), 13.0) + 36.0);
            } else if matches!(kind, Kind::Choice(_) | Kind::Code(_) | Kind::Side | Kind::Comp) && own >= 200.0 {
                own = own.max((text(&self.say().member(f, v), 14.5) + 46.0).min(320.0) + if matches!(kind, Kind::Comp) { 28.0 } else { 0.0 });
            }
            (own + if several { 28.0 } else { 0.0 }).max((text(f.label(self.lang), 12.5) + 2.0).min(230.0)).min(full)
        };
        let widths: Vec<f32> = all.iter().map(|(f, at)| width(ui, f, at.v)).collect();
        let mut i = 0;
        while i < all.len() {
            let (mut end, mut used) = (i + 1, widths[i]);
            while end < all.len() && used + GAP + widths[end] <= full {
                used += GAP + widths[end];
                end += 1;
            }
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                for k in i..end {
                    self.cell(ui, all[k].0, &all[k].1, widths[k], named);
                }
                if end == all.len() && used + GAP + tail <= full {
                    if let Some(after) = after.take() {
                        theme::column(ui, tail, |ui| {
                            ui.add_space(17.0);
                            after(self, ui);
                        });
                    }
                }
            });
            i = end;
        }
        if let Some(after) = after {
            after(self, ui);
        }
    }

    fn cell(&mut self, ui: &mut Ui, f: &'static Field, at: &At<'a>, width: f32, named: bool) {
        let area = Rect::from_min_size(ui.cursor().min, Vec2::new(width, 50.0));
        let hot = ui.rect_contains_pointer(area);
        let r = ui.push_id(&at.path, |ui| {
            theme::column(ui, width, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                if named {
                    let color = if at.changed() { colors(ui).edited } else { colors(ui).grey };
                    ui.add(egui::Label::new(RichText::new(f.label(self.lang)).size(12.5).color(color)).truncate().sense(egui::Sense::hover())).on_hover_text(f.help(self.lang));
                }
                self.control(ui, f.kind, at, f.null, width);
                self.notes(ui, &at.path, true);
                ui.min_rect()
            })
        }).inner;
        // over the end of the name, only while the mouse is there
        if hot && named {
            let corner = Rect::from_min_size(egui::pos2(area.right() - 38.0, area.top() - 1.0), Vec2::new(38.0, 18.0));
            let mut over = ui.new_child(egui::UiBuilder::new().max_rect(corner).layout(Layout::right_to_left(Align::Center)).id_salt((&at.path, "marks")));
            over.spacing_mut().item_spacing.x = 0.0;
            self.marks(&mut over, f, at, true, 18.0);
        }
        self.mark(ui, &at.path, r);
    }

    /// A member with a heading and its value below it.
    fn block(&mut self, ui: &mut Ui, f: &'static Field, at: &At<'a>) {
        ui.add_space(4.0);
        let r = ui.push_id(&at.path, |ui| {
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(f.label(self.lang)).size(14.5).strong().color(colors(ui).text));
                    ui.scope(|ui| {
                        ui.set_max_width(ui.available_width() - 60.0);
                        ui.add(egui::Label::new(small(ui, f.help(self.lang))).truncate());
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| self.marks(ui, f, at, true, 22.0));
                });
                self.notes(ui, &at.path, false);
                if at.path.matches('.').count() == 1 {
                    self.by_year(ui, f, &at.path);
                }
                ui.indent("inside", |ui| {
                    let width = ui.available_width();
                    self.control(ui, f.kind, at, f.null, width);
                });
            }).response.rect
        }).inner;
        self.mark(ui, &at.path, r);
    }

    /// A few values on a line, with their name at the left.
    fn strip(&mut self, ui: &mut Ui, f: &'static Field, at: &At<'a>) {
        let full = ui.available_width();
        let left = 156.0;
        let hot = ui.rect_contains_pointer(Rect::from_min_size(ui.cursor().min, Vec2::new(full, 50.0)));
        let r = ui.push_id(&at.path, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                theme::column(ui, left, |ui| {
                    ui.add_space(20.0);
                    let color = if at.changed() { colors(ui).edited } else { colors(ui).text };
                    ui.add(egui::Label::new(RichText::new(f.label(self.lang)).size(14.0).color(color)).wrap().sense(egui::Sense::hover())).on_hover_text(f.help(self.lang));
                });
                let right = full - left - 3.0 * GAP - 40.0;
                theme::column(ui, right, |ui| {
                    if at.v.is_null() {
                        ui.add_space(16.0);
                    }
                    self.control(ui, f.kind, at, f.null, right);
                    self.notes(ui, &at.path, false);
                });
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| self.marks(ui, f, at, hot, 20.0));
            }).response.rect
        }).inner;
        self.mark(ui, &at.path, r);
    }

    /// The members of a block of the file, one under the other.
    pub fn rows(&mut self, ui: &mut Ui, fields: &'static [Field], at: &At<'a>) {
        for f in fields.iter().filter(|f| at.v.has(f.key) && !matches!(f.kind, Kind::Fixed) && !elsewhere(at, f.key)) {
            let one = at.of(f.key);
            let kind = schema::chosen(f.kind, one.v);
            let on_the_side = single(kind) || few(kind, one.v) || matches!(kind, Kind::List(item) if single_now(*item, &Json::Null)) || one.v.is_null();
            if on_the_side { self.row(ui, f, &one) } else { self.block(ui, f, &one) }
            if one.path == TAKEN[1].1 {
                super::pages::own_benches(self, ui);
            }
        }
        self.rest(ui, &[fields], at);
    }

    /// The members of a value inside the file: the single ones side by side, then the others.
    fn grid(&mut self, ui: &mut Ui, tables: &[&'static [Field]], at: &At<'a>) {
        let present = |f: &&'static Field| at.v.has(f.key) && !matches!(f.kind, Kind::Fixed) && !elsewhere(at, f.key);
        let all: Vec<(&'static Field, At<'a>)> = lines_of(tables).filter(present).map(|f| (f, at.of(f.key))).collect();
        let cell = |x: &(&'static Field, At<'a>)| single_now(x.0.kind, x.1.v) || x.1.v.is_null() && picked(x.0.kind);
        let (cells, others): (Vec<_>, Vec<_>) = all.into_iter().partition(cell);
        // the buttons go beside the last cell when nothing comes below it
        let (absent, fixed) = others_of(tables, at);
        let tail = match others.is_empty() {
            true if !fixed.is_empty() && ui.data(|d| d.get_temp::<bool>(self.id(&at.path, "fixed"))).unwrap_or(false) => f32::INFINITY,
            true => 84.0 * f32::from(!absent.is_empty()) + 190.0 * f32::from(!fixed.is_empty()),
            false => 0.0,
        };
        self.cells_and(ui, &cells, true, tail, |form, ui| form.rest(ui, tables, at));
        for (f, one) in &others {
            if few(f.kind, one.v) || one.v.is_null() { self.strip(ui, f, one) } else { self.block(ui, f, one) }
        }
        if !others.is_empty() {
            self.rest(ui, tables, at);
        }
    }

    /// "Add a field", and what is only shown.
    fn rest(&mut self, ui: &mut Ui, tables: &[&'static [Field]], at: &At<'a>) {
        let lang = self.lang;
        let line = |k: &str| lines_of(tables).find(|f| f.key == k);
        let (absent, fixed) = others_of(tables, at);
        if absent.is_empty() && fixed.is_empty() {
            return;
        }
        ui.horizontal(|ui| {
            if !absent.is_empty() {
                let r = add_button(ui, self.t("Field", "Campo")).on_hover_text(self.t("Fields this file does not have", "Campos que este arquivo não tem"));
                let items = || Rc::new(absent.iter().map(|f| Item::new(f.key, f.label(lang), f.help(lang))).collect());
                if let Some(item) = picker::open(ui, self.id(&at.path, "field"), &r, lang, false, items) {
                    self.add_field(at, &item.value, absent.iter().find(|f| f.key == item.value).copied());
                }
            }
            if !fixed.is_empty() {
                let id = self.id(&at.path, "fixed");
                let open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
                let text = format!("{} {} ({})", if open { "▾" } else { "▸" }, self.t("Kept as it is", "Mantido como está"), fixed.len());
                if ui.add(egui::Button::new(small(ui, text)).frame(false)).on_hover_text(self.t("The link to the original program and what the editor does not know", "A ligação com o programa original e o que o editor não conhece")).clicked() {
                    ui.data_mut(|d| d.insert_temp(id, !open));
                }
            }
        });
        if !fixed.is_empty() && ui.data(|d| d.get_temp::<bool>(self.id(&at.path, "fixed"))).unwrap_or(false) {
            for (k, v) in fixed {
                let name = line(k).map_or(k.clone(), |f| f.label(lang).to_string());
                read_only(ui, &name, v);
            }
        }
    }

    fn add_field(&mut self, at: &At<'a>, key: &str, line: Option<&Field>) {
        let path = join(&at.path, key);
        // in a change by year, or in an option, a value starts from the file's own, and a block empty: it holds only
        // what changes
        let own = under(&path).map_or(&Json::Null, |p| self.file.at(&p));
        let first = match (own, line) {
            _ if at.o.is_some_and(|o| o.has(key)) => return self.resets.push(path),
            (Json::Obj(_), _) if key != "calendar" => Json::Obj(Vec::new()),
            // the option's changes by year are added to the file's
            (Json::Arr(_), _) if key == "variants" => Json::Arr(Vec::new()),
            (Json::Null, Some(Field { kind: Kind::Int(1990, 2100), .. })) => (self.year as i64).into(),
            (Json::Null, Some(f)) => f.blank(),
            (Json::Null, None) => return,
            _ => own.clone(),
        };
        self.put(&path, first);
    }

    /// The stage at a place of the file's list, by its name in the diagram.
    pub fn stage_name(&self, at: usize) -> Option<String> {
        let block = stages::blocks(self.file).iter().position(|b| (b.at..b.at + b.len).contains(&at))?;
        self.bracket.title(block).map(str::to_string)
    }

    /// A stage inside a change by year or an option: which one it is, and what changes in it.
    fn stage_changed(&self, at: &At, place: &str, v: &Json) -> Option<String> {
        let place = place.parse::<usize>().ok().filter(|_| at.path.ends_with(".stages"))?;
        let name = self.stage_name(place).unwrap_or_else(|| format!("{} {}", self.t("Stage", "Fase"), place + 1));
        Some([name, self.say().variant(v)].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(": "))
    }

    // ------------------------------------------------------------------------------------------------ values

    /// A value of any kind, drawn in this width.
    pub fn control(&mut self, ui: &mut Ui, kind: Kind, at: &At<'a>, null: Option<Text2>, width: f32) {
        if let Kind::OneOf(kinds) = kind {
            // whatever the way a club is cited, it is picked from the same list
            return match matches!(kinds[0], Kind::Club) && schema::form_of(kinds, at.v).is_some() {
                true => entrants::club(self, ui, at, width),
                false => self.one_of(ui, kinds, at, null, width),
            };
        }
        if at.v.is_null() && !picked(kind) {
            return self.empty(ui, kind, at, null);
        }
        if !at.v.is_null() && !fits(kind, at.v) {
            return self.misfit(ui, kind, at);
        }
        let lang = self.lang;
        match kind {
            Kind::Int(..) if at.path.ends_with("end.third") => {
                let items: Vec<Item> = self.bracket.numbers.iter().map(|(n, name, _)| Item::new(n.to_string(), name, "")).collect();
                let shown = at.v.int().map(|n| self.bracket.numbers.iter().find(|x| x.0 == n).map_or(n.to_string(), |x| x.1.clone()));
                if let Some(n) = self.pick(ui, at, null, shown, width.min(320.0), || Rc::new(items)).and_then(|v| v.str()?.parse::<i64>().ok()) {
                    self.put(&at.path, n);
                }
            }
            Kind::Int(a, b) | Kind::Nth(a, b) => {
                let first = matches!(kind, Kind::Nth(..)) as i64;
                let mut n = at.v.int().unwrap_or(0).saturating_add(first);
                let speed = ((b - a) as f64 / 400.0).clamp(0.05, 40.0);
                if ui.add_sized([72.0, 28.0], DragValue::new(&mut n).range(a + first..=b + first).clamp_existing_to_range(false).speed(speed)).changed() {
                    self.put(&at.path, n - first);
                }
            }
            Kind::Money => {
                let mut n = at.v.int().unwrap_or(0);
                let speed = (n.abs() as f64 / 200.0).clamp(100.0, 100_000.0);
                // what is typed goes in as it is typed: a text that is no amount in the end ("1.500 mil") gives back the one of before
                let id = self.id(&at.path, "typed over");
                let was = ui.data(|d| d.get_temp::<i64>(id)).map(|n| n as f64);
                let field = DragValue::new(&mut n).range(-1..=schema::MONEY_MAX).clamp_existing_to_range(false).speed(speed)
                    .custom_formatter(move |n, _| say::money(n as i64, lang)).custom_parser(move |t| money_typed(t).or(was));
                let r = ui.add_sized([150.0_f32.min(width), 28.0], field);
                if r.gained_focus() {
                    ui.data_mut(|d| d.insert_temp(id, at.v.int().unwrap_or(0)));
                }
                if r.changed() {
                    self.put(&at.path, n);
                }
            }
            Kind::Bool | Kind::Switch(_) => {
                let on = at.v.bool().unwrap_or(at.v.int().is_some_and(|n| n != 0));
                ui.horizontal(|ui| {
                    if theme::switch(ui, on, true).clicked() {
                        match kind {
                            Kind::Switch(yes) => self.put(&at.path, if on { 0 } else { yes }),
                            _ => self.put(&at.path, !on),
                        }
                    }
                    ui.label(if on { self.t("yes", "sim") } else { self.t("no", "não") });
                });
            }
            Kind::Choice(w) => {
                let word = |s: &str| crate::model::tree::word(w, s, lang).to_string();
                // of the systems of cards, the ones the original has: the numbers of a body that has it come with one
                let systems = if std::ptr::eq(w.as_ptr(), words::CARD_SYSTEMS.as_ptr()) { self.p.card_systems() } else { Vec::new() };
                let items = || match systems.is_empty() {
                    true => picker::words(w, lang),
                    false => Rc::new(systems.iter().map(|s| Item::new(s.0, word(s.0), "")).collect()),
                };
                if let Some(v) = self.pick(ui, at, null, at.v.str().map(word), width.min(320.0), items) {
                    let numbers = systems.iter().find(|s| v != *at.v && v.str() == Some(s.0));
                    if let (Some(s), Some((body, _))) = (numbers, at.path.rsplit_once('.')) {
                        self.put(&join(body, "params"), s.1.clone());
                    }
                    self.put(&at.path, v);
                }
            }
            Kind::Code(c) => {
                let shown = at.v.int().map(|n| say::code(c, n, lang));
                if let Some(v) = self.pick(ui, at, null, shown, width.min(320.0), || picker::codes(c, lang)) {
                    self.put(&at.path, v.str().and_then(|s| s.parse::<i64>().ok()).map_or(v.clone(), Json::from));
                }
            }
            Kind::Bits(c) => self.bits(ui, c, at, width.min(420.0)),
            Kind::Date => self.date(ui, at, false),
            Kind::RoundDate => self.date(ui, at, true),
            // in the words the game plays; the converted files say from which table
            Kind::Text if ["carry", "cross"].contains(&at.last()) && !stages::converted(self.file) => {
                let words: &[&str] = if at.last() == "cross" { &["places", "campaign"] } else { &["all", "half", "half_down"] };
                let items = || Rc::new(words.iter().map(|m| Item::new(*m, say::capital(&campaign(m, lang)), "")).collect());
                let shown = at.v.str().map(|m| say::capital(&campaign(m, lang)));
                if let Some(v) = self.pick(ui, at, null, shown, width.min(320.0), items) {
                    self.put(&at.path, v);
                }
            }
            Kind::Text if ["home", "advantage", "cross", "carry"].contains(&at.last()) => self.campaign(ui, at, width),
            Kind::Text if at.path.ends_with("end.champion") => self.champion(ui, at, width),
            Kind::Text => {
                // an option of the library goes by the hub's title until it gets a name
                let option = at.path.strip_prefix("presets.").and_then(|p| p.strip_suffix(".label")).map(|i| self.file.at(&format!("presets.{i}")));
                let title = option.and_then(|v| self.say().option(self.key, v));
                let mut text = if title.is_some() { String::new() } else { at.v.str().unwrap_or("").to_string() };
                // a long one goes on to more lines
                let field = if text.chars().count() > 55 { TextEdit::multiline(&mut text).desired_rows(1) } else { TextEdit::singleline(&mut text) };
                if ui.add(field.hint_text(title.unwrap_or("")).desired_width(width.min(420.0) - 16.0).margin(egui::Margin::symmetric(8, 5))).changed() {
                    self.put(&at.path, text.replace('\n', " "));
                }
            }
            Kind::Comp => {
                let id = at.v.str().unwrap_or("");
                let shown = at.v.str().map(|s| if s.is_empty() { String::new() } else { self.say().comp(s) });
                // "bra_nat_third:0" is a stage of the competition
                let file = id.split(':').next().unwrap_or("");
                let known = self.p.file(file).is_some();
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    // (a league is not above or below itself: the game would never get to the end of such a ladder)
                    let ladder = at.path.ends_with("rules.league_above") || at.path.ends_with("rules.league_below");
                    let comps = if ladder { Rc::new(self.comps().iter().filter(|i| i.value != self.key).cloned().collect()) } else { self.comps() };
                    if let Some(v) = self.pick(ui, at, null, shown, (width - 28.0).min(360.0), || comps) {
                        self.put(&at.path, v);
                    }
                    if known && theme::mini(ui, "↗", self.t("Open this competition", "Abrir esta competição"), 24.0, None).clicked() {
                        self.open = Some(file.to_string());
                    }
                });
            }
            Kind::Nation => {
                let shown = at.v.str().map(|s| if s.is_empty() { String::new() } else { self.p.name(&format!("nation:{s}")) });
                let lists = self.lists;
                if let Some(v) = self.pick(ui, at, null, shown, width.min(320.0), || lists.nations.clone()) {
                    self.put(&at.path, v);
                }
            }
            Kind::CompName | Kind::NationName => {
                let list = if matches!(kind, Kind::CompName) { self.lists.comp_names.clone() } else { self.lists.nation_names.clone() };
                if list.is_empty() {
                    return self.control(ui, Kind::Text, at, null, width); // no database open
                }
                if let Some(v) = self.pick(ui, at, null, at.v.str().map(str::to_string), width.min(360.0), || list) {
                    self.put(&at.path, v);
                }
            }
            Kind::Positions => self.positions(ui, at, width),
            Kind::Side => {
                let place = at.v.str().unwrap_or("");
                let shown = at.v.str().map(|s| self.say().place(s));
                let items = self.places(&at.path);
                if let Some(v) = self.pick(ui, at, null, shown, width.min(300.0), || items) {
                    // the comma that closes a group stays
                    let comma = &place[place.trim_end_matches(',').len()..];
                    self.put(&at.path, format!("{}{comma}", v.str().unwrap_or("")));
                }
            }
            Kind::Club => entrants::club(self, ui, at, width),
            Kind::Group(fields) => self.grid(ui, &[fields], at),
            Kind::Patch(own) => self.grid(ui, &[own, blocks_of_a_file(self.kind)], at),
            Kind::Tuple(fields) => self.cells(ui, &parts(fields, at)),
            Kind::Map(key, item) => self.map(ui, key, *item, at),
            Kind::List(item) => self.list(ui, *item, at, width),
            Kind::Null(meaning) => {
                ui.label(RichText::new(self.t(meaning.0, meaning.1)).italics());
            }
            Kind::Fixed => {
                let text = if at.v.str().is_some() { RichText::new(self.say().value(kind, at.v)) } else { RichText::new(short(at.v, 200)).monospace().size(12.5) };
                let text = text.color(colors(ui).grey);
                theme::column(ui, width, |ui| ui.label(text));
            }
            Kind::OneOf(_) => {}
        }
    }

    /// A list to choose from, with what null means as its first item. The value picked.
    fn pick(&mut self, ui: &mut Ui, at: &At, null: Option<Text2>, shown: Option<String>, width: f32, items: impl FnOnce() -> Rc<Vec<Item>>) -> Option<Json> {
        let lang = self.lang;
        let empty = |ui: &Ui| RichText::new(null.map_or(pick(lang, "Choose", "Escolher"), |n| pick(lang, n.0, n.1))).italics().color(colors(ui).grey);
        let text = match shown.filter(|s| !s.is_empty()) {
            Some(s) => RichText::new(s),
            None => empty(ui),
        };
        let item = picker::picker(ui, self.id(&at.path, "pick"), text, width, lang, || match null {
            None => items(),
            Some(n) => Rc::new(std::iter::once(Item::new(NONE, pick(lang, n.0, n.1), "")).chain(items().iter().cloned()).collect()),
        })?;
        Some(if item.value == NONE { Json::Null } else { item.value.into() })
    }

    fn empty(&mut self, ui: &mut Ui, kind: Kind, at: &At, null: Option<Text2>) {
        ui.horizontal(|ui| {
            ui.set_min_height(28.0);
            ui.label(RichText::new(null.map_or("–", |n| self.t(n.0, n.1))).italics().color(colors(ui).grey));
            if ui.add(egui::Button::new(RichText::new(self.t("Set", "Definir")).size(13.0))).clicked() {
                self.put(&at.path, schema::blank(kind));
            }
        });
    }

    /// A value that does not have the form of its field.
    fn misfit(&mut self, ui: &mut Ui, kind: Kind, at: &At) {
        ui.horizontal(|ui| {
            ui.add(egui::Label::new(RichText::new(short(at.v, 60)).monospace().size(13.0).color(colors(ui).red)).truncate());
            if ui.button(self.t("Start over", "Recomeçar")).on_hover_text(self.t("Put a value of the right form in its place", "Pôr um valor da forma certa no lugar")).clicked() {
                self.put(&at.path, schema::blank(kind));
            }
        });
    }

    /// The number the nation of this competition has for a field it may take from it.
    fn of_the_nation(&self, path: &str) -> Option<i64> {
        let of = TAKEN.iter().find(|t| t.0 == path)?.1;
        self.p.file(&nation_of(self.file)?)?.at(of).int()
    }

    /// A value that may have more than one form, with the button that changes from one to the other.
    fn one_of(&mut self, ui: &mut Ui, kinds: &'static [Kind], at: &At<'a>, null: Option<Text2>, width: f32) {
        let Some(now) = schema::form_of(kinds, at.v) else {
            return if at.v.is_null() { self.empty(ui, kinds[0], at, null) } else { self.misfit(ui, kinds[0], at) };
        };
        let forms: Vec<usize> = (0..kinds.len()).filter(|i| *i == now || !matches!(kinds[*i], Kind::Fixed)).collect();
        // (the system of cards says which numbers it has)
        if forms.len() < 2 || at.last() == "params" {
            return self.control(ui, kinds[now], at, null, width);
        }
        let lang = self.lang;
        let switch = |form: &mut Self, ui: &mut Ui, r: egui::Response| {
            let items = || Rc::new(forms.iter().map(|i| Item::new(i.to_string(), form_name(kinds[*i], lang), if *i == now { form.t("as it is", "como está") } else { "" })).collect());
            let id = form.id(&at.path, "form");
            if let Some(i) = picker::open(ui, id, &r, lang, false, items).and_then(|x| x.value.parse::<usize>().ok()).filter(|i| *i != now) {
                // (a number of its own begins at the one of the nation)
                let of_the_nation = form.of_the_nation(&at.path).filter(|_| matches!(kinds[i], Kind::Int(..)));
                form.put(&at.path, of_the_nation.map_or_else(|| schema::blank(kinds[i]), Json::from));
            }
        };
        if single(kinds[now]) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                self.control(ui, kinds[now], at, null, width - 28.0);
                if let Some(n) = self.of_the_nation(&at.path).filter(|_| at.v.str() == Some(NATION)) {
                    ui.label(RichText::new(n.to_string()).color(colors(ui).grey));
                }
                let r = theme::mini(ui, "⏷", self.t("Another way to fill it in", "Outro jeito de preencher"), 24.0, None);
                switch(self, ui, r);
            });
        } else {
            self.control(ui, kinds[now], at, null, width);
            let text = small(ui, format!("⏷ {}", self.t("Another way to fill it in", "Outro jeito de preencher")));
            let r = ui.add(egui::Button::new(text).frame(false)).on_hover_cursor(egui::CursorIcon::PointingHand);
            switch(self, ui, r);
        }
    }

    fn bits(&mut self, ui: &mut Ui, codes: &'static [schema::Code], at: &At, width: f32) {
        let n = at.v.int().unwrap_or(0);
        let shown = self.say().value(Kind::Bits(codes), at.v);
        let r = picker::button(ui, shown, width);
        let id = self.id(&at.path, "bits");
        if r.clicked() {
            ui.memory_mut(|m| m.toggle_popup(id));
        }
        let lang = self.lang;
        egui::popup_below_widget(ui, id, &r, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
            ui.set_min_width(width.max(300.0));
            for c in codes.iter().filter(|c| c.0 != 0) {
                let mut on = n & c.0 == c.0;
                if theme::check(ui, &mut on, false, pick(lang, c.1, c.2)).clicked() {
                    self.put(&at.path, if on { n | c.0 } else { n & !c.0 });
                }
            }
            let others = n & !codes.iter().fold(0, |a, c| a | c.0);
            if others != 0 {
                ui.label(small(ui, format!("{}: 0x{others:x}", pick(lang, "Others, kept as they are", "Outras, mantidas como estão"))));
            }
        });
    }

    /// A day of the year; the one of a round may be counted from Easter Sunday instead (`by_easter`): so many days before or
    /// after it, chosen in the place of the month.
    fn date(&mut self, ui: &mut Ui, at: &At, by_easter: bool) {
        let after = at.v.str().and_then(from_easter).filter(|_| by_easter);
        let (day, month) = at.v.str().and_then(schema::date).unwrap_or((1, 1));
        let mut d = after.map_or(day as i64, i64::from);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let days = if after.is_some() { -60..=70 } else { 1..=say::days_of_month(month) };
            if ui.add_sized([40.0, 28.0], DragValue::new(&mut d).range(days).speed(0.1)).changed() {
                self.put(&at.path, if after.is_some() { easter_text(d as i32) } else { format!("{d:02}/{month:02}") });
            }
            let lang = self.lang;
            let easter = pick(lang, "days from Easter", "dias da Páscoa");
            let items = || Rc::new((1..=12u8).map(|m| Item::new(m.to_string(), say::month(m, lang), "")).chain(by_easter.then(|| Item::new("0", easter, ""))).collect());
            let shown = if after.is_some() { easter } else { say::month(month, lang) };
            match picker::picker(ui, self.id(&at.path, "month"), shown, 104.0, lang, items).and_then(|i| i.value.parse::<u8>().ok()) {
                Some(0) => self.put(&at.path, easter_text(0)),
                Some(m) => self.put(&at.path, format!("{:02}/{m:02}", d.clamp(1, say::days_of_month(m)))),
                None => {}
            }
        });
    }

    /// A text that must be read as something else: what is typed stays until it can be.
    fn typed(&mut self, ui: &mut Ui, at: &At, shown: &str, width: f32, hint: &str, read: impl Fn(&str) -> Option<Json>) {
        let id = self.id(&at.path, "typed");
        let mut text = ui.data(|d| d.get_temp::<String>(id)).unwrap_or(shown.to_string());
        let wrong = read(&text).is_none();
        let mut field = TextEdit::singleline(&mut text).hint_text(hint).desired_width(width - 16.0).margin(egui::Margin::symmetric(8, 5));
        if wrong {
            field = field.text_color(colors(ui).red);
        }
        let r = ui.add(field);
        if r.changed() {
            if let Some(v) = read(&text) {
                self.put(&at.path, v);
            }
            ui.data_mut(|d| d.insert_temp(id, text));
        } else if !r.has_focus() {
            ui.data_mut(|d| d.remove::<String>(id));
        }
    }

    fn positions(&mut self, ui: &mut Ui, at: &At, width: f32) {
        let text = say::positions_text(at.v, self.lang);
        let beside = width > 360.0;
        ui.horizontal(|ui| {
            self.typed(ui, at, &text, if beside { 150.0 } else { width }, "1-4, 6", say::positions_of);
            if beside {
                ui.label(small(ui, say::positions(at.v, self.lang)));
            }
        });
    }

    /// The places the sides of a stage may name; all of them for the closing of the season.
    fn places(&self, path: &str) -> Rc<Vec<Item>> {
        let mut parts = path.split('.');
        let at = (parts.next() == Some("stages")).then(|| parts.next()?.parse::<usize>().ok()).flatten();
        let before = at.map_or(usize::MAX, |at| stages::blocks(self.file).iter().position(|b| (b.at..b.at + b.len).contains(&at)).unwrap_or(usize::MAX));
        let mut places = stages::places(self.file, before);
        // the clubs of the divisions above and below, for the play-offs between two of them
        let beside = || ["rules.league_above", "rules.league_below"].iter().filter_map(|k| cited(self.file.at(k)));
        for id in beside().filter(|_| !stages::converted(self.file)) {
            places.extend(self.p.file(id).into_iter().flat_map(|f| stages::of_table(id, f.at("table.clubs").int().unwrap_or(0), f.at("rules.promotion"))));
        }
        let say = self.say();
        Rc::new(places.into_iter().map(|p| Item::new(p.clone(), say.place(&p), "")).collect())
    }

    /// Whether a list of sides is one of ties, two by two: not the clubs of a table, nor those of a draw, nor a list with
    /// clubs from outside.
    fn paired(&self, sides: &At) -> bool {
        let stage = self.file.at(sides.path.rsplit_once('.').map_or("", |p| p.0));
        !matches!(stage.get("type").str(), Some("groups" | "league")) && !stages::drawn(stage) && sides.v.arr().iter().all(|s| s.str().is_some())
    }

    /// The table a rule of the stage looks at: "somada", or "somada sem 0 1" without two stages.
    fn campaign(&mut self, ui: &mut Ui, at: &At, width: f32) {
        let text = at.v.str().unwrap_or("");
        let (mode, without) = text.split_once(" sem ").unwrap_or((text, ""));
        let lang = self.lang;
        ui.horizontal(|ui| {
            let items = || Rc::new(["somada", "tabela", "aproveitamento", "lados", "divisao"].iter().map(|m| Item::new(*m, say::capital(&campaign(m, lang)), "")).collect());
            let shown = Some(say::capital(&campaign(mode, lang)));
            if let Some(v) = self.pick(ui, at, None, shown, (width - 60.0).min(240.0), items) {
                let mode = v.str().unwrap_or("").to_string();
                self.put(&at.path, if without.is_empty() { mode } else { format!("{mode} sem {without}") });
            }
            if ["somada", "aproveitamento"].contains(&mode) {
                let r = theme::mini(ui, "⏷", self.t("Stages left out of the sum", "Fases fora da soma"), 24.0, None);
                let id = self.id(&at.path, "without");
                if r.clicked() {
                    ui.memory_mut(|m| m.toggle_popup(id));
                }
                egui::popup_below_widget(ui, id, &r, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
                    ui.set_min_width(260.0);
                    ui.label(small(ui, self.t("Without the matches of", "Sem os jogos de")));
                    let mut out: Vec<i64> = without.split(' ').filter_map(|n| n.parse().ok()).collect();
                    for (n, name, _) in &self.bracket.numbers {
                        let mut on = out.contains(n);
                        if theme::check(ui, &mut on, false, name).clicked() {
                            out.retain(|x| x != n);
                            out.extend(on.then_some(*n));
                            out.sort();
                            let list = out.iter().map(i64::to_string).collect::<Vec<_>>().join(" ");
                            self.edits.push(Edit { path: at.path.clone(), value: Some(if out.is_empty() { mode.into() } else { format!("{mode} sem {list}").into() }) });
                        }
                    }
                });
            }
        });
    }

    fn champion(&mut self, ui: &mut Ui, at: &At, width: f32) {
        let mut items = vec![Item::new("final", self.t("Whoever wins the last stage", "Quem vence a última fase"), ""), Item::new("nenhum", self.t("There is no champion", "Não há campeão"), "")];
        items.extend(self.bracket.numbers.iter().map(|(n, name, _)| Item::new(format!("final {n}"), format!("{}: {name}", self.t("Winner", "Vencedor")), "")));
        items.extend(self.bracket.numbers.iter().map(|(n, name, _)| Item::new(format!("grupo {n}"), format!("{}: {name}", self.t("First place", "1º lugar")), "")));
        let text = at.v.str().unwrap_or("");
        let shown = items.iter().find(|i| i.value == text).map_or(text.to_string(), |i| i.name.clone());
        if let Some(v) = self.pick(ui, at, None, Some(shown), width.min(320.0), || Rc::new(items)) {
            self.put(&at.path, v);
        }
    }

    // ------------------------------------------------------------------------------------------------ lists and maps

    /// The list without an item, or with it in another place.
    fn without(&mut self, at: &At, i: usize) {
        let mut a = at.v.arr().to_vec();
        a.remove(i);
        self.put(&at.path, a);
    }

    fn moved(&mut self, at: &At, i: usize, to: usize) {
        let mut a = at.v.arr().to_vec();
        if to < a.len() {
            a.swap(i, to);
            self.put(&at.path, a);
        }
    }

    pub fn with(&mut self, at: &At, i: usize, v: Json) {
        let mut a = at.v.arr().to_vec();
        a.insert(i.min(a.len()), v);
        self.put(&at.path, a);
    }

    fn list(&mut self, ui: &mut Ui, item: Kind, at: &At<'a>, width: f32) {
        if is(item, lines::LEAGUE_ROUND) {
            return rounds::table(self, ui, at);
        }
        if at.path.ends_with("end.moves") || at.path.ends_with("end.keep") || matches!(item, Kind::List(Kind::Text)) && at.last() == "restart" {
            return self.closing(ui, at);
        }
        if matches!(item, Kind::Club | Kind::OneOf([Kind::Club, ..])) {
            return entrants::clubs(self, ui, at);
        }
        let first = at.v.arr().first().map_or(item, |v| schema::chosen(item, v));
        match first {
            Kind::List(_) => self.lists(ui, item, at),
            Kind::Side if at.last() == "sides" && self.paired(at) => self.ties(ui, item, at),
            _ if at.last() == "sides" => self.ordered(ui, item, at, width),
            Kind::Choice(_) | Kind::Comp | Kind::Code(_) => self.ordered(ui, item, at, width),
            k if single(k) && !matches!(item, Kind::OneOf(_)) => self.chips(ui, item, at),
            _ if at.v.arr().iter().all(|v| few(item, v) || single_now(item, v)) && few_fields(item) => self.short_lines(ui, item, at),
            _ => {
                self.cards(ui, item, at, None);
                self.more(ui, item, at);
            }
        }
    }

    /// The button that adds an item: chosen from the list when the item is one, else a first value.
    pub fn more(&mut self, ui: &mut Ui, item: Kind, at: &At<'a>) {
        let r = add_button(ui, self.t("Add", "Acrescentar"));
        let lang = self.lang;
        let items: Option<Rc<Vec<Item>>> = match item {
            Kind::Choice(w) => Some(picker::words(w, lang)),
            Kind::Code(c) => Some(picker::codes(c, lang)),
            Kind::Comp => Some(self.comps()),
            Kind::Nation => Some(self.lists.nations.clone()),
            Kind::NationName if !self.lists.nation_names.is_empty() => Some(self.lists.nation_names.clone()),
            Kind::CompName if !self.lists.comp_names.is_empty() => Some(self.lists.comp_names.clone()),
            Kind::Side | Kind::OneOf([Kind::Side, ..]) => Some(self.places(&at.path)),
            _ => None,
        };
        let end = at.v.arr().len();
        match items {
            Some(items) => {
                let stay = matches!(item, Kind::NationName | Kind::Side | Kind::OneOf(_) | Kind::Comp);
                if let Some(x) = picker::open(ui, self.id(&at.path, "more"), &r, lang, stay, || items) {
                    let v = if matches!(item, Kind::Code(_)) { x.value.parse::<i64>().map_or(Json::Null, Json::from) } else { x.value.into() };
                    self.with(at, end, v);
                }
            }
            // of two tables whose lines go up
            None if r.clicked() && end > 0 && ["bans", "by_offence"].contains(&at.last()) => {
                if let Some((i, line)) = next_line(at.v.arr(), at.last() == "bans") {
                    self.with(at, i, line);
                }
            }
            None if r.clicked() => {
                // a round of a cup and a match of a day start from the one before
                let like = at.v.arr().last().filter(|_| is(item, lines::CUP_ROUND) || is(item, lines::MATCH_DAY) || matches!(item, Kind::Int(..)));
                // a stage of a change by year says only what changes in it
                let blank = || if at.path.ends_with(".stages") { Json::Obj(Vec::new()) } else { schema::blank(item) };
                self.with(at, end, like.cloned().unwrap_or_else(blank));
            }
            None => {}
        }
    }

    /// One under the other, numbered: the order says who comes first.
    fn ordered(&mut self, ui: &mut Ui, item: Kind, at: &At<'a>, width: f32) {
        let n = at.v.arr().len();
        for i in 0..n {
            let one = at.item(i);
            // a list deep inside others has no room for the names and the buttons side by side
            let narrow = width < 330.0;
            let room = width - if narrow { 30.0 } else { 140.0 };
            let number = |ui: &mut Ui, text: String| _ = ui.add_sized([22.0, 28.0], egui::Label::new(small(ui, text)));
            let value = |form: &mut Self, ui: &mut Ui| {
                number(ui, format!("{}.", i + 1));
                match single_now(item, one.v) {
                    true => form.control(ui, item, &one, None, room),
                    false => theme::column(ui, room, |ui| form.control(ui, item, &one, None, room)),
                }
            };
            let r = ui.push_id(i, |ui| ui.vertical(|ui| {
                if narrow {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        value(self, ui);
                    });
                }
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if narrow { number(ui, String::new()) } else { value(self, ui) }
                    if n > 1 {
                        if theme::mini(ui, "⬆", self.t("Move up", "Subir"), 22.0, (i == 0).then_some(colors(ui).line)).clicked() && i > 0 {
                            self.moved(at, i, i - 1);
                        }
                        if theme::mini(ui, "⬇", self.t("Move down", "Descer"), 22.0, (i + 1 == n).then_some(colors(ui).line)).clicked() {
                            self.moved(at, i, i + 1);
                        }
                    }
                    if theme::mini(ui, "✖", self.t("Take out", "Tirar"), 22.0, None).clicked() {
                        self.without(at, i);
                    }
                });
            }).response.rect).inner;
            self.notes(ui, &one.path, true);
            self.mark(ui, &one.path, r);
        }
        self.more(ui, item, at);
    }

    /// The sides of a stage, a line for each tie: who plays whom.
    fn ties(&mut self, ui: &mut Ui, item: Kind, at: &At<'a>) {
        let n = at.v.arr().len();
        let width = ((ui.available_width() - 110.0) / 2.0).min(340.0);
        for first in (0..n).step_by(2) {
            let both = first..(first + 2).min(n);
            let r = ui.push_id(first, |ui| ui.horizontal(|ui| {
                ui.add_sized([22.0, 28.0], egui::Label::new(small(ui, format!("{}.", first / 2 + 1))));
                for i in both.clone() {
                    if i > first {
                        ui.label(small(ui, "×"));
                    }
                    ui.scope(|ui| self.control(ui, item, &at.item(i), None, width));
                }
                if theme::mini(ui, "✖", self.t("Take the tie out", "Tirar o confronto"), 22.0, None).clicked() {
                    let mut a = at.v.arr().to_vec();
                    a.drain(both.clone());
                    self.put(&at.path, a);
                }
            }).response.rect).inner;
            for i in both {
                let path = join(&at.path, &i.to_string());
                self.notes(ui, &path, true);
                self.mark(ui, &path, r);
            }
        }
        self.more(ui, item, at);
    }

    /// Single values side by side.
    fn chips(&mut self, ui: &mut Ui, item: Kind, at: &At<'a>) {
        flow(ui, at.v.arr().len(), natural(item) + 24.0, |ui, i| {
            let one = at.item(i);
            let r = ui.push_id(i, |ui| ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                self.control(ui, item, &one, None, natural(item));
                if theme::mini(ui, "✖", self.t("Take out", "Tirar"), 20.0, None).clicked() {
                    self.without(at, i);
                }
            }).response.rect).inner;
            self.notes(ui, &one.path, true);
            self.mark(ui, &one.path, r);
        });
        self.more(ui, item, at);
    }

    /// A few values in each item: one line for each.
    fn short_lines(&mut self, ui: &mut Ui, item: Kind, at: &At<'a>) {
        for i in 0..at.v.arr().len() {
            let one = at.item(i);
            let r = ui.push_id(i, |ui| {
                ui.horizontal_top(|ui| {
                    let width = ui.available_width() - 40.0;
                    // items of the same parts have the names of the parts only over the first one
                    let (part, named) = match schema::chosen(item, one.v) {
                        Kind::Tuple(f) if matches!(item, Kind::Tuple(_)) => (Some(f), i == 0),
                        k => (None, !single(k)),
                    };
                    ui.vertical(|ui| {
                        ui.set_max_width(width);
                        match part {
                            Some(f) => self.cells_and(ui, &parts(f, &one), named, 0.0, |_, _| {}),
                            None => self.control(ui, item, &one, None, width),
                        }
                    });
                    ui.vertical(|ui| {
                        ui.add_space(if named { 21.0 } else { 3.0 });
                        if theme::mini(ui, "✖", self.t("Take out", "Tirar"), 22.0, None).clicked() {
                            self.without(at, i);
                        }
                    });
                }).response.rect
            }).inner;
            self.notes(ui, &one.path, false);
            self.mark(ui, &one.path, r);
        }
        self.more(ui, item, at);
    }

    /// Lists inside a list: the groups with their teams, the pots, the pairs.
    fn lists(&mut self, ui: &mut Ui, item: Kind, at: &At<'a>) {
        for i in 0..at.v.arr().len() {
            let one = at.item(i);
            let r = ui.push_id(i, |ui| theme::inner(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(small(ui, format!("{}", i + 1)));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::mini(ui, "✖", self.t("Take out", "Tirar"), 20.0, None).clicked() {
                            self.without(at, i);
                        }
                    });
                });
                let width = ui.available_width();
                self.control(ui, item, &one, None, width);
            }).response.rect).inner;
            self.mark(ui, &one.path, r);
        }
        self.more(ui, item, at);
    }

    /// Items with members of their own: a card that opens, with what the item says in its heading. One that `title` has
    /// none for is not shown.
    pub fn cards(&mut self, ui: &mut Ui, item: Kind, at: &At<'a>, title: Option<&dyn Fn(&Self, usize, &Json) -> Option<String>>) {
        let n = at.v.arr().len();
        for i in 0..n {
            let one = at.item(i);
            let text = match title.map(|t| t(self, i, one.v)) {
                Some(None) => continue,
                Some(Some(t)) => t,
                None => self.stage_changed(at, &i.to_string(), one.v).unwrap_or_else(|| self.summary(item, one.v)),
            };
            let mut act = 0;
            let open = self.card(ui, &one, &text, Some(i + 1), n == 1, |form, ui| {
                for (k, symbol, tip) in [(4, "🗑", form.t("Take out", "Tirar")), (3, "📋", form.t("Duplicate", "Duplicar")), (2, "⬇", form.t("Move down", "Descer")), (1, "⬆", form.t("Move up", "Subir"))] {
                    let stuck = k == 1 && i == 0 || k == 2 && i + 1 == n;
                    if theme::mini(ui, symbol, tip, 24.0, stuck.then_some(colors(ui).line)).clicked() && !stuck {
                        act = k;
                    }
                }
            }, |form, ui| {
                let width = ui.available_width();
                form.control(ui, item, &one, None, width);
            });
            let id = |k: usize| self.id(&join(&at.path, &k.to_string()), "open");
            match act {
                1 | 2 => {
                    let to = if act == 1 { i - 1 } else { i + 1 };
                    // the card stays open in its new place
                    let other = CollapsingState::load_with_default_open(ui.ctx(), id(to), false).is_open();
                    for (k, on) in [(to, open), (i, other)] {
                        let mut s = CollapsingState::load_with_default_open(ui.ctx(), id(k), false);
                        s.set_open(on);
                        s.store(ui.ctx());
                    }
                    self.moved(at, i, to);
                }
                3 => self.with(at, i + 1, one.v.clone()),
                4 => self.without(at, i),
                _ => {}
            }
        }
    }

    /// One card that opens at a click on its heading; whether it is open.
    pub fn card(&mut self, ui: &mut Ui, at: &At<'a>, text: &str, number: Option<usize>, open_first: bool, icons: impl FnOnce(&mut Self, &mut Ui), body: impl FnOnce(&mut Self, &mut Ui)) -> bool {
        let id = self.id(&at.path, "open");
        // the tests draw what is inside too
        let mut state = CollapsingState::load_with_default_open(ui.ctx(), id, open_first || cfg!(test));
        if self.leads(&at.path) {
            state.set_open(true);
        }
        let worst = self.worst(&at.path);
        let r = ui.push_id(&at.path, |ui| theme::inner(ui, |ui| {
            ui.horizontal(|ui| {
                let color = colors(ui).grey;
                let head = ui.scope_builder(egui::UiBuilder::new().sense(egui::Sense::click()), |ui| {
                    ui.set_width(ui.available_width() - 118.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(if state.is_open() { "▾" } else { "▸" }).color(color));
                        if let Some(n) = number {
                            ui.label(RichText::new(n.to_string()).color(color));
                        }
                        if let Some(l) = worst {
                            ui.label(RichText::new("⚠").color(if l == Level::Error { colors(ui).red } else { colors(ui).yellow }));
                        }
                        let changed = at.changed();
                        ui.add(egui::Label::new(RichText::new(text).color(if changed { colors(ui).edited } else { colors(ui).text })).truncate());
                    });
                }).response.on_hover_cursor(egui::CursorIcon::PointingHand);
                if head.clicked() {
                    state.toggle(ui);
                }
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| icons(self, ui));
            });
            self.notes(ui, &at.path, false);
            if state.is_open() {
                ui.add_space(6.0);
                body(self, ui);
            }
        }).response.rect).inner;
        state.store(ui.ctx());
        self.mark(ui, &at.path, r);
        state.is_open()
    }

    /// What an item says, for the heading of its card.
    pub fn summary(&self, item: Kind, v: &Json) -> String {
        let say = self.say();
        let text = match schema::chosen(item, v) {
            k if is(k, lines::CUP_ROUND) => say.cup_round(v),
            k if is(k, lines::LEAGUE_ROUND) => say.league_round(v),
            k if is(k, lines::STAGE) => say.stage(v),
            k if is(k, lines::ENTRANT) => say.entrant(v),
            k if is(k, lines::STAGE_VARIANT) => say.variant(v),
            Kind::List(one) if is(*one, lines::LEAGUE_ROUND) && (1..=6).contains(&v.arr().len()) => v.arr().iter().map(|r| say.date(r)).collect::<Vec<_>>().join(", "),
            Kind::Patch(_) => say.variant(v),
            k => say.value(k, v),
        };
        if text.is_empty() { self.t("New", "Novo").to_string() } else { text }
    }

    /// The key of a map in words. A case of the year's end is the day of December on which the round looked at falls.
    fn key(&self, what: Text2, at: &At, k: &str) -> String {
        let of = at.path.strip_suffix(".cases").map_or(&Json::Null, |p| self.file.at(p));
        match (k.parse::<i64>(), of.get("reference").int()) {
            (Ok(n), Some(round)) if what == lines::BY_DAY => format!("{} {} {} {}/12", self.t("Round", "Rodada"), round + 1, self.t("on", "em"), n + of.get("adjust").int().unwrap_or(0)),
            _ => self.say().key(what, k),
        }
    }

    /// The files of competitions, those of the file's nation before the others.
    fn comps(&self) -> Rc<Vec<Item>> {
        let nation = match self.kind {
            "nation" => self.key.to_string(),
            _ => format!("nation:{}", self.file.at("identity.nation").str().unwrap_or("")),
        };
        let name = self.p.name(&nation);
        let (own, others): (Vec<Item>, Vec<Item>) = self.lists.comps.iter().cloned().partition(|i| i.note == name);
        Rc::new(own.into_iter().chain(others).collect())
    }

    /// The keys a map may still get; none when its keys are numbers to type.
    fn keys(&self, what: Text2, at: &At) -> Vec<Item> {
        let named = |k: &str| Item::new(k, self.key(what, at, k), "");
        let stage = |b: stages::Block| Some(Item::new(b.at.to_string(), self.stage_name(b.at)?, ""));
        let mut out: Vec<Item> = match what {
            _ if what == lines::BY_STAGE => stages::blocks(self.file).into_iter().filter_map(stage).collect(),
            _ if what == lines::BY_DIVISION => self.comps().to_vec(),
            _ if what == lines::BY_COMPETITION => std::iter::once(named("default")).chain(self.comps().iter().cloned()).collect(),
            _ if what == lines::BY_NATION_NAME => self.lists.nation_names.to_vec(),
            _ if what == lines::BY_DAY => ["0", "1", "2", "3", "4", "5", "6", "midweek", "default"].into_iter().map(named).collect(),
            _ => Vec::new(),
        };
        out.retain(|i| !at.v.has(&i.value));
        out
    }

    fn map(&mut self, ui: &mut Ui, key: Text2, item: Kind, at: &At<'a>) {
        for (k, v) in at.v.members() {
            let one = at.of(k);
            let name = self.key(key, at, k);
            if single_now(item, v) {
                let r = ui.push_id(k, |ui| ui.horizontal(|ui| {
                    theme::beside(ui, 220.0, RichText::new(&name).color(colors(ui).text));
                    self.control(ui, item, &one, None, 240.0);
                    if theme::mini(ui, "✖", self.t("Take out", "Tirar"), 22.0, None).clicked() {
                        self.take_out(&one.path);
                    }
                }).response.rect).inner;
                self.notes(ui, &one.path, true);
                self.mark(ui, &one.path, r);
            } else {
                let text = self.stage_changed(at, k, v).unwrap_or_else(|| format!("{name}: {}", self.summary(item, v)));
                let mut out = false;
                self.card(ui, &one, &text, None, at.v.members().len() == 1, |form, ui| out = theme::mini(ui, "🗑", form.t("Take out", "Tirar"), 24.0, None).clicked(), |form, ui| {
                    let width = ui.available_width();
                    form.control(ui, item, &one, None, width);
                });
                if out {
                    self.take_out(&one.path);
                }
            }
        }
        // a new key starts from the value before it; a stage of a change by year says only what changes in it
        let id = self.id(&at.path, "key");
        let like = at.v.members().last().filter(|_| key != lines::BY_STAGE).map(|m| m.1.clone());
        let like = like.unwrap_or_else(|| if key == lines::BY_STAGE { Json::Obj(Vec::new()) } else { schema::blank(item) });
        if [lines::BY_STAGE, lines::BY_DIVISION, lines::BY_COMPETITION, lines::BY_DAY].contains(&key) || key == lines::BY_NATION_NAME && !self.lists.nation_names.is_empty() {
            let r = add_button(ui, self.t(key.0, key.1));
            if let Some(x) = picker::open(ui, id, &r, self.lang, false, || Rc::new(self.keys(key, at))) {
                self.put(&join(&at.path, &x.value), like);
            }
            return;
        }
        let words = at.v.members().iter().any(|m| m.0.parse::<i64>().is_err());
        let mut new = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_default();
        ui.horizontal(|ui| {
            ui.add(TextEdit::singleline(&mut new).hint_text(self.t(key.0, key.1)).desired_width(90.0).margin(egui::Margin::symmetric(8, 5)));
            let typed = match new.trim().parse::<i64>() {
                Ok(n) => Some((n - (key == lines::BY_ROUND) as i64).to_string()),
                Err(_) => Some(new.trim().to_string()).filter(|t| words && !t.is_empty() && !t.contains('.')),
            }.filter(|t| !at.v.has(t));
            if ui.add_enabled(typed.is_some(), egui::Button::new(format!("➕ {}", self.t("Add", "Acrescentar")))).clicked() {
                self.put(&join(&at.path, &typed.unwrap_or_default()), like);
                new.clear();
            }
        });
        ui.data_mut(|d| d.insert_temp(id, new));
    }

    /// The lines of the closing: places and the competition they go to ("4:v 4:p > bra_serie_b"), the competition that
    /// keeps places ("@477 7:v"), the ones that start over.
    fn closing(&mut self, ui: &mut Ui, at: &At<'a>) {
        let what = at.last().to_string();
        let place = |t: &str| t.contains(':') || t.parse::<i64>().is_ok();
        for i in 0..at.v.arr().len() {
            let one = at.item(i);
            let text = if one.v.str().is_some() { one.v.str().unwrap_or("").to_string() } else { one.v.arr().iter().filter_map(Json::str).collect::<Vec<_>>().join(" ") };
            let words: Vec<String> = text.split_whitespace().map(str::to_string).collect();
            let mut new = words.clone();
            let r = ui.push_id(i, |ui| theme::inner(ui, |ui| ui.horizontal_wrapped(|ui| {
                for (k, w) in words.iter().enumerate() {
                    if w == ">" {
                        ui.label(RichText::new("→").color(colors(ui).green));
                        continue;
                    }
                    let (shown, items) = if place(w) { (self.say().place(w), None) } else { (self.say().comp(w), Some(self.comps())) };
                    let list = items.unwrap_or_else(|| self.places(&at.path));
                    if let Some(x) = picker::picker(ui, self.id(&one.path, &format!("word {k}")), shown, if place(w) { 190.0 } else { 240.0 }, self.lang, || list) {
                        new[k] = x.value;
                    }
                    if place(w) && words.iter().filter(|w| place(w)).count() > 1 && theme::mini(ui, "✖", self.t("Take out", "Tirar"), 18.0, None).clicked() {
                        new[k].clear();
                    }
                }
                if what != "restart" {
                    let r = theme::mini(ui, "➕", self.t("One more place", "Mais uma posição"), 22.0, None);
                    let list = self.places(&at.path);
                    if let Some(x) = picker::open(ui, self.id(&one.path, "place"), &r, self.lang, false, || list) {
                        let end = new.iter().position(|w| w == ">").unwrap_or(new.len());
                        new.insert(end, x.value);
                    }
                }
                if theme::mini(ui, "🗑", self.t("Take the line out", "Tirar a linha"), 22.0, None).clicked() {
                    self.without(at, i);
                }
            })).response.rect).inner;
            self.notes(ui, &one.path, true);
            self.mark_whole(ui, &one.path, r);
            new.retain(|w| !w.is_empty());
            if new != words {
                match one.v {
                    Json::Arr(_) => self.put(&one.path, new.into_iter().map(Json::from).collect::<Vec<_>>()),
                    _ => self.put(&one.path, new.join(" ")),
                }
            }
        }
        let r = add_button(ui, self.t("Add", "Acrescentar"));
        let comps = self.comps();
        if let Some(x) = picker::open(ui, self.id(&at.path, "more"), &r, self.lang, false, || comps) {
            let v: Json = match what.as_str() {
                "moves" => format!("1 > {}", x.value).into(),
                "keep" => format!("{} 1", x.value).into(),
                _ => vec![Json::from(x.value)].into(),
            };
            self.with(at, at.v.arr().len(), v);
        }
    }
}

/// The lines of these tables; of two for the same member, the first table's.
fn lines_of<'t>(tables: &'t [&'static [Field]]) -> impl Iterator<Item = &'static Field> + 't {
    tables.iter().enumerate().flat_map(move |(i, t)| t.iter().filter(move |f| !tables[..i].iter().any(|t| t.iter().any(|x| x.key == f.key))))
}

/// The members of these tables a value does not have, and what it has and is only shown: what no table knows, and the
/// link to the original.
fn others_of<'v>(tables: &[&'static [Field]], at: &At<'v>) -> (Vec<&'static Field>, Vec<&'v (String, Json)>) {
    let all = || lines_of(tables);
    let absent = all().filter(|f| !at.v.has(f.key) && !matches!(f.kind, Kind::Fixed) && !elsewhere(at, f.key)).collect();
    let fixed = at.v.members().iter().filter(|(k, _)| all().find(|f| f.key == k).is_none_or(|f| matches!(f.kind, Kind::Fixed))).collect();
    (absent, fixed)
}

/// Whether a member has a page of its own: the lines of a table and how it is shown (`table.rs`).
fn elsewhere(at: &At, key: &str) -> bool {
    of_table(&join(&at.path, key)).is_some()
}

/// The line to add to a table, and its place: the bans at so many cards or points, after the last; or the matches or points
/// of an offence and the worse ones, for the first one after the last or else for one left between. None when every offence
/// has its line.
fn next_line(lines: &[Json], bans: bool) -> Option<(usize, Json)> {
    let count = |i: usize, k: &str| lines.get(i).and_then(|l| l.get(k).int()).unwrap_or(0);
    let end = lines.len();
    if bans {
        let (last, before) = (count(end - 1, "at"), end.checked_sub(2).map_or(0, |i| count(i, "at")));
        let mut line = lines[end - 1].clone();
        line.set("at", last + (last - before).max(1));
        return Some((end, line));
    }
    let free = || words::OFFENCES.iter().map(|o| o.0).filter(|n| !(0..end).any(|i| count(i, "from") == *n));
    let code = free().find(|n| *n > count(end - 1, "from")).or(free().last())?;
    let i = (0..end).filter(|i| count(*i, "from") < code).count();
    let mut line = lines[i.saturating_sub(1)].clone();
    line.set("from", code);
    Some((i, line))
}

/// The parts of a list of a fixed size, each with its name.
fn parts<'a>(fields: &'static [Field], at: &At<'a>) -> Vec<(&'static Field, At<'a>)> {
    fields.iter().enumerate().map(|(i, f)| (f, at.item(i))).collect()
}

/// Whether the items of the list are always short: a period, a place of a nation.
fn few_fields(item: Kind) -> bool {
    match item {
        Kind::Group(f) => f.len() <= 6,
        Kind::OneOf(k) => k.iter().all(|k| few_fields(*k)),
        k => single(k) || matches!(k, Kind::Tuple(_)),
    }
}

/// The members a year or an option may change: the ones with rules, not the ones that say which file it is. A nation
/// may go to another continent.
fn blocks_of_a_file(kind: &str) -> &'static [Field] {
    use std::sync::LazyLock;
    fn of(kind: &str) -> Vec<Field> {
        let out = ["format", "version", "kind", "id", "source", "status", "label", "optional", "needs", "playable", "identity", "presets", "variants", "new_competition", "exe", "extra", "notes"];
        schema::patched(kind).iter().filter(|f| !out.contains(&f.key) || f.key == "identity" && kind == "nation").copied().collect()
    }
    static BLOCKS: LazyLock<[Vec<Field>; 3]> = LazyLock::new(|| ["competition", "nation", "world"].map(of));
    &BLOCKS[match kind { "nation" => 1, "world" => 2, _ => 0 }]
}

/// How a form of a value is called in the list of its forms.
fn form_name(kind: Kind, lang: Lang) -> String {
    let t = |en, pt| pick(lang, en, pt).to_string();
    match kind {
        Kind::Int(..) | Kind::Nth(..) => t("A number", "Um número"),
        Kind::Money => t("An amount", "Um valor"),
        Kind::Bool | Kind::Switch(_) => t("Yes or no", "Sim ou não"),
        Kind::Choice([only]) => t(only.1, only.2),
        Kind::Choice(_) => t("One of the options", "Uma das opções"),
        Kind::Code(_) => t("A name of the game", "Um nome do jogo"),
        Kind::Text => t("A text", "Um texto"),
        Kind::Comp => t("A competition", "Uma competição"),
        Kind::Nation => t("A nation of the hub", "Um país da central"),
        Kind::NationName => t("A nation of the database", "Um país da base"),
        Kind::Side => t("A place", "Uma posição"),
        Kind::Group(f) if std::ptr::eq(f, lines::ENTRANT) => t("Clubs from outside", "Clubes de fora"),
        Kind::OneOf(k) => k.iter().filter(|k| !matches!(k, Kind::Fixed)).map(|k| form_name(*k, lang)).collect::<Vec<_>>().join(" / "),
        Kind::Map(key, _) => format!("{} {}", t("By", "Por"), pick(lang, key.0, key.1).to_lowercase()),
        Kind::Group(f) | Kind::Tuple(f) => f.iter().take(3).map(|f| f.label(lang)).collect::<Vec<_>>().join(", "),
        Kind::List(item) => format!("{}: {}", t("A list", "Uma lista"), form_name(*item, lang).to_lowercase()),
        Kind::Null(n) => t(n.0, n.1),
        _ => t("Another form", "Outra forma"),
    }
}

/// A value nobody edits here.
pub fn read_only(ui: &mut Ui, name: &str, v: &Json) -> Rect {
    ui.horizontal_top(|ui| {
        theme::column(ui, 180.0, |ui| ui.add(egui::Label::new(small(ui, name)).truncate()));
        ui.add(egui::Label::new(RichText::new(short(v, 400)).monospace().size(12.0).color(colors(ui).grey)).wrap().selectable(true));
    }).response.rect
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_as_typed() {
        for (text, n) in [("£ 1.500.000", 1_500_000.0), ("1,500", 1500.0), ("1.5m", 1_500_000.0), ("20k", 20_000.0), ("-1", -1.0), ("£ -1", -1.0),
            ("500 mil", 500_000.0), ("1,5 mi", 1_500_000.0), ("2 milhões", 2_000_000.0), ("1.500,75", 1501.0), ("1.250m", 1_250_000.0), ("1,234.50", 1235.0), ("300000", 300_000.0)] {
            assert_eq!(money_typed(text), Some(n), "{text}");
        }
        for text in ["uma parte do fundo", "", "2 reais", "1.500 mil", "1,5", "1.50.000", "12 34 x", "m"] {
            assert_eq!(money_typed(text), None, "{text}");
        }
    }

    #[test]
    fn what_goes_on_a_line() {
        let kind = |k: &str| lines::CUP_ROUND.iter().find(|f| f.key == k).unwrap().kind;
        let v = Json::parse(r#"{"date": "17/05", "year": 1, "weekday": "sun"}"#).unwrap();
        assert!(few(kind("draw"), &v) && !few(kind("match_days"), &Json::Arr(Vec::new())));
        assert!(few(kind("bits"), &Json::parse("[0, 1, 2]").unwrap()));
        assert!(blocks_of_a_file("competition").iter().any(|f| f.key == "rules") && !blocks_of_a_file("competition").iter().any(|f| f.key == "identity"));
        // a change of the stages has a line of its own, and one is enough
        let Kind::List(Kind::Group(option)) = schema::root("competition").iter().find(|f| f.key == "presets").unwrap().kind else { panic!() };
        let Kind::Patch(own) = option.iter().find(|f| f.key == "patch").unwrap().kind else { panic!() };
        let stages: Vec<_> = lines_of(&[own, blocks_of_a_file("competition")]).filter(|f| f.key == "stages").collect();
        assert!(stages.len() == 1 && std::ptr::eq(stages[0], own.iter().find(|f| f.key == "stages").unwrap()));
        // an option of the world's file has the members of a competition and those of a nation
        assert!(["stages", "squad"].iter().all(|k| blocks_of_a_file("world").iter().filter(|f| f.key == *k).count() == 1));
    }

    #[test]
    fn the_next_line_of_a_table() {
        let next = |text: &str, bans| next_line(Json::parse(text).unwrap().arr(), bans).map(|(i, l)| (i, short(&l, 99)));
        assert_eq!(next(r#"[{"at": 5, "matches": 1}, {"at": 10, "matches": 2}]"#, true), Some((2, r#"{"at": 15, "matches": 2}"#.into())));
        assert_eq!(next(r#"[{"at": 4}]"#, true), Some((1, r#"{"at": 8}"#.into())));
        assert_eq!(next(r#"[{"from": -1, "value": 1}, {"from": 9, "value": 2}]"#, false), Some((2, r#"{"from": 10, "value": 2}"#.into())));
        assert_eq!(next(r#"[{"from": 10, "value": 1}, {"from": 12, "value": 5}]"#, false), Some((1, r#"{"from": 11, "value": 1}"#.into())));
        let all: Vec<Json> = words::OFFENCES.iter().map(|o| crate::hub::json::object([("from", o.0.into())])).collect();
        assert!(next_line(&all, false).is_none());
    }
}
