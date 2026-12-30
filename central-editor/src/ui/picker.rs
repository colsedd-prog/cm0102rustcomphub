//! A button that opens a list with a search box, for every choice from the shortest set of words to all the clubs.

use super::theme::{colors, small};
use crate::hub::lang::{pick, Lang};
use crate::hub::schema::{Code, Word};
use crate::model::project::{clubs, Area, Project, WORLD};
use crate::model::tree::fold;
use eframe::egui::{self, Align2, FontId, Id, Key, RichText, Sense, TextEdit, Ui, Vec2};
use std::cmp::Reverse;
use std::rc::Rc;

#[derive(Clone, Debug)]
pub struct Item {
    /// What goes to the file.
    pub value: String,
    pub name: String,
    pub note: String,
    folded: String,
}

impl Item {
    pub fn new(value: impl Into<String>, name: impl Into<String>, note: impl Into<String>) -> Item {
        let (name, note) = (name.into(), note.into());
        Item { value: value.into(), folded: fold(&format!("{name} {note}")), name, note }
    }

    /// Found by these words too.
    pub fn also(mut self, words: &str) -> Item {
        self.folded = format!("{} {}", self.folded, fold(words));
        self
    }
}

pub fn words(words: &[Word], lang: Lang) -> Rc<Vec<Item>> {
    Rc::new(words.iter().map(|w| Item::new(w.0, pick(lang, w.1, w.2), "")).collect())
}

pub fn codes(codes: &[Code], lang: Lang) -> Rc<Vec<Item>> {
    Rc::new(codes.iter().map(|c| Item::new(c.0.to_string(), pick(lang, c.1, c.2), "")).collect())
}

/// The lists of the open folder.
#[derive(Default)]
pub struct Lists {
    /// The files of competitions, by id.
    pub comps: Rc<Vec<Item>>,
    /// The files of nations, by id.
    pub nations: Rc<Vec<Item>>,
    /// The competitions and the nations of the database, by name.
    pub comp_names: Rc<Vec<Item>>,
    pub nation_names: Rc<Vec<Item>>,
    /// The clubs of the database by ID, each with its nation and continent.
    clubs: Rc<Vec<Item>>,
    places: Vec<(i32, i32)>,
}

impl Lists {
    /// Reads the lists again; the ones of the database stay when it is the same, in the same language.
    pub fn read(&mut self, p: &Project, lang: Lang, same_database: bool) {
        let nation_of = |f: &crate::hub::json::Json| f.at("identity.nation").str().map(|n| p.name(&format!("nation:{n}"))).unwrap_or_else(|| pick(lang, "international", "internacional").to_string());
        let out = self;
        let by_name = |mut v: Vec<Item>| {
            v.sort_by(|a, b| a.folded.cmp(&b.folded));
            Rc::new(v)
        };
        let (nations, comps): (Vec<_>, Vec<_>) = p.files().filter(|(k, _)| *k != WORLD).partition(|(k, _)| k.starts_with("nation:"));
        out.comps = by_name(comps.into_iter().map(|(k, f)| Item::new(k.as_str(), p.name(k), nation_of(f))).collect());
        out.nations = by_name(nations.into_iter().map(|(k, _)| {
            let name = p.name(k);
            let words = p.nation_words(&name);
            Item::new(k.trim_start_matches("nation:"), name, "").also(&words)
        }).collect());
        if let Some(db) = p.db.as_ref().filter(|_| !same_database) {
            let nation = |id: i32| db.nations.iter().find(|n| n.id == id).map(|n| n.name.as_str()).unwrap_or("");
            let nations: std::collections::HashMap<i32, (&str, i32)> = db.nations.iter().map(|n| (n.id, (n.name.as_str(), n.continent))).collect();
            out.comp_names = by_name(db.comps.iter().filter(|c| !c.name.is_empty()).map(|c| Item::new(c.name.as_str(), c.name.as_str(), nation(c.nation))).collect());
            out.nation_names = by_name(db.nations.iter().filter(|n| !n.name.is_empty()).map(|n| Item::new(n.name.as_str(), n.name.as_str(), "").also(&p.nation_words(&n.name))).collect());
            let mut all: Vec<(Item, (i32, i32))> = clubs(db).map(|c| {
                let (name, continent) = nations.get(&c.nation).copied().unwrap_or(("", -1));
                (Item::new(c.id.to_string(), c.name.as_str(), name), (c.nation, continent))
            }).collect();
            all.sort_by(|a, b| a.0.folded.cmp(&b.0.folded));
            out.places = all.iter().map(|c| c.1).collect();
            out.clubs = Rc::new(all.into_iter().map(|c| c.0).collect());
        }
    }

    /// The clubs of a nation, of a continent, or all of them.
    pub fn clubs_in(&self, area: Area) -> Rc<Vec<Item>> {
        if area == Area::World {
            return self.clubs.clone();
        }
        Rc::new(self.clubs.iter().zip(&self.places).filter(|(_, p)| area.has(p.0, p.1)).map(|x| x.0.clone()).collect())
    }

    /// The clubs of an area for the place of one the database does not have: first the ones with most of its name, where a
    /// word counts more the fewer clubs have it.
    pub fn clubs_like(&self, name: &str, area: Area) -> Rc<Vec<Item>> {
        let mut all = self.clubs_in(area);
        let name = fold(name);
        let words: Vec<(&str, usize)> = name.split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 2)
            .map(|w| (w, 1_000_000 / self.clubs.iter().filter(|i| i.folded.contains(w)).count().max(1))).collect();
        Rc::make_mut(&mut all).sort_by_cached_key(|i| Reverse(words.iter().filter(|w| i.folded.contains(w.0)).map(|w| w.1).sum::<usize>()));
        all
    }
}

#[derive(Clone, Default)]
struct Search {
    text: String,
    at: usize,
}

/// More items than this have a search box.
const SHORT: usize = 9;
const ROW: f32 = 26.0;

/// A button the size of a field, with what is chosen written on it; the whole text in the tip when it is cut.
pub fn button(ui: &mut Ui, shown: impl Into<egui::WidgetText>, width: f32) -> egui::Response {
    let (shown, width): (egui::WidgetText, f32) = (shown.into(), width.max(40.0));
    let r = ui.add_sized([width, 28.0], egui::Button::new("").min_size(Vec2::new(width, 28.0)));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, shown.text()));
    let galley = shown.clone().into_galley(ui, Some(egui::TextWrapMode::Truncate), width - 32.0, egui::TextStyle::Button);
    let cut = galley.elided;
    let color = ui.style().interact(&r).text_color();
    ui.painter().galley(egui::pos2(r.rect.left() + 10.0, r.rect.center().y - galley.size().y / 2.0), galley, color);
    ui.painter().text(egui::pos2(r.rect.right() - 12.0, r.rect.center().y), Align2::CENTER_CENTER, "⏷", FontId::proportional(11.0), colors(ui).grey);
    if cut { r.on_hover_text(shown.text()) } else { r }
}

/// The button with its list; the item picked in this frame.
pub fn picker(ui: &mut Ui, id: Id, shown: impl Into<egui::WidgetText>, width: f32, lang: Lang, items: impl FnOnce() -> Rc<Vec<Item>>) -> Option<Item> {
    let r = button(ui, shown, width);
    open(ui, id, &r, lang, false, items)
}

/// The list below a button of any kind. With `stay` it is open until a click outside, to pick several.
pub fn open(ui: &mut Ui, id: Id, r: &egui::Response, lang: Lang, stay: bool, items: impl FnOnce() -> Rc<Vec<Item>>) -> Option<Item> {
    let id = id.with("list");
    let opened = r.clicked();
    if opened {
        ui.memory_mut(|m| m.toggle_popup(id));
        ui.data_mut(|d| d.insert_temp(id, Search::default()));
    }
    if !ui.memory(|m| m.is_popup_open(id)) {
        return None;
    }
    let mut picked = None;
    let below = ui.ctx().screen_rect().bottom() - r.rect.bottom();
    let side = if below < 330.0 && r.rect.top() > below { egui::AboveOrBelow::Above } else { egui::AboveOrBelow::Below };
    egui::popup::popup_above_or_below_widget(ui, id, r, side, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
        ui.set_min_width(r.rect.width().max(320.0));
        let items = items();
        let mut search: Search = ui.data(|d| d.get_temp(id)).unwrap_or_default();
        if items.len() > SHORT {
            let field = ui.add(TextEdit::singleline(&mut search.text).hint_text(pick(lang, "Search", "Procurar")).desired_width(f32::INFINITY));
            if opened {
                field.request_focus();
            }
            if field.changed() {
                search.at = 0;
            }
            ui.add_space(2.0);
        }
        let wanted = fold(&search.text);
        let found: Vec<&Item> = items.iter().filter(|i| wanted.split_whitespace().all(|w| i.folded.contains(w))).collect();
        let (down, up, enter) = ui.input(|i| (i.key_pressed(Key::ArrowDown), i.key_pressed(Key::ArrowUp), i.key_pressed(Key::Enter)));
        search.at = (search.at + down as usize).min(found.len().saturating_sub(1)).saturating_sub(up as usize);
        if found.is_empty() {
            ui.label(small(ui, pick(lang, "Nothing found", "Nada encontrado")));
        }
        let mut area = egui::ScrollArea::vertical().max_height(290.0).auto_shrink([false, true]);
        if up || down {
            area = area.vertical_scroll_offset((search.at as f32 * ROW - 130.0).max(0.0));
        }
        area.show_rows(ui, ROW, found.len(), |ui, rows| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for i in rows {
                let item = found[i];
                let (rect, row) = ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW), Sense::click());
                let row = row.on_hover_cursor(egui::CursorIcon::PointingHand);
                row.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::SelectableLabel, true, &item.name));
                let c = colors(ui);
                if row.hovered() || i == search.at {
                    ui.painter().rect_filled(rect, 6.0, if row.hovered() { c.hover } else { c.inner });
                }
                let note = egui::WidgetText::from(RichText::new(&item.note).size(12.0).color(c.grey)).into_galley(ui, Some(egui::TextWrapMode::Truncate), rect.width() * 0.42, egui::TextStyle::Small);
                let name = egui::WidgetText::from(RichText::new(&item.name).color(c.text)).into_galley(ui, Some(egui::TextWrapMode::Truncate), rect.width() - note.size().x - 28.0, egui::TextStyle::Button);
                ui.painter().galley(egui::pos2(rect.left() + 8.0, rect.center().y - name.size().y / 2.0), name, c.text);
                ui.painter().galley(egui::pos2(rect.right() - 8.0 - note.size().x, rect.center().y - note.size().y / 2.0), note, c.grey);
                if row.clicked() || enter && i == search.at {
                    picked = Some(item.clone());
                }
            }
        });
        ui.data_mut(|d| d.insert_temp(id, search));
    });
    if picked.is_some() && !stay {
        ui.memory_mut(|m| m.close_popup());
    }
    picked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_likely_clubs_come_first() {
        let names = [("Club Deportes Cali", 2), ("Club Deportes Iquique", 1), ("Club Deportes Quito", 2), ("Cobreloa", 1), ("Deportes Concepción", 2)];
        let clubs = Rc::new(names.iter().map(|n| Item::new(n.0, n.0, "")).collect());
        let lists = Lists { clubs, places: names.iter().map(|n| (n.1, 0)).collect(), ..Default::default() };
        let first = |name: &str, area| lists.clubs_like(name, area)[0].name.clone();
        // the common words are rare among the two of the nation
        assert_eq!(first("Club de Deportes Cobreloa", Area::Nation(1)), "Cobreloa");
        assert_eq!(first("Club de Deportes Concepcion", Area::World), "Deportes Concepción");
        assert_eq!(first("Club de Deportes Concepcion", Area::Nation(1)), "Club Deportes Iquique");
        // nothing in common: in the order of the list
        assert_eq!(first("Nobody", Area::World), "Club Deportes Cali");
    }
}
