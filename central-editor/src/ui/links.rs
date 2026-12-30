//! The page of the open database: each competition and each award the game knows, its name there, how it was found and what
//! the game does with it; and the list to choose another one from.

use super::theme::{self, colors, small};
use super::{picker, App, Page};
use crate::hub::lang::pick;
use crate::model::bracket::counted;
use crate::model::links::{awards, choose, countries, rows, summary, Country, How, Link};
use crate::model::project::Given;
use crate::model::tree::fold;
use eframe::egui::{self, Align, Id, Layout, RichText, TextEdit, Ui, Vec2};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq)]
enum Filter {
    NotFound,
    Fitted,
    All,
}

pub struct LinksPage {
    pub said: String,
    countries: Vec<Country>,
    /// The awards, as of one country.
    awards: Vec<Country>,
    search: String,
    /// The one chosen, each list with its own; the first time the list opens on what there is to do.
    filter: [Option<Filter>; 2],
    of_awards: bool,
    /// What else the last choice changed, and the revision it made: another change takes the sentence away.
    changed: (u64, String),
}

const HIGH: f32 = 46.0;
/// A page narrower than this has a line more for what the game does, and a narrower list.
const NARROW: f32 = 800.0;

/// The width of the list of a link.
fn list_width(ui: &Ui) -> f32 {
    if ui.available_width() < NARROW { 252.0 } else { 300.0 }
}

impl LinksPage {
    /// The page with the lists of today; the search and the filter stay.
    pub fn read(app: &App, was: Option<LinksPage>) -> LinksPage {
        let (p, lang) = (&app.project, app.lang);
        let countries = countries(p, lang);
        let all = Country { title: pick(lang, "Awards", "Prêmios").to_string(), nation: None, absent: false, links: awards(p) };
        let made = LinksPage { said: summary(p, &countries, lang), countries, awards: vec![all], search: String::new(), filter: [None; 2], of_awards: false, changed: (0, String::new()) };
        match was {
            Some(w) => LinksPage { search: w.search, filter: w.filter, of_awards: w.of_awards, changed: w.changed, ..made },
            None => made,
        }
    }

    /// All the links, by a search.
    pub fn look_for(&mut self, text: &str) {
        (self.search, self.filter) = (text.to_string(), [Some(Filter::All); 2]);
    }
}

fn fits(l: &Link, filter: Filter) -> bool {
    match filter {
        Filter::NotFound => l.lost(),
        Filter::Fitted => l.fitted(),
        Filter::All => true,
    }
}

pub fn page(app: &mut App, ui: &mut Ui) {
    let lang = app.lang;
    let t = |en, pt| pick(lang, en, pt);
    let Some(mut page) = app.links.take() else {
        app.page = Page::Home;
        return;
    };
    let (mut asked, mut open): (Option<(Link, Given)>, Option<String>) = (None, None);
    ui.add_space(6.0);
    ui.label(theme::title(t("This database", "Esta base"), 26.0));
    ui.label(small(ui, page.said.as_str()).size(14.0));
    ui.label(small(ui, t("When one is wrong, choose the right one at its side: a new career uses it once you save.", "Se alguma estiver errada, escolha a certa ao lado dela: a carreira nova passa a usá-la depois que você gravar.")).size(14.0));
    if page.changed.0 == app.project.revision && !page.changed.1.is_empty() {
        ui.label(RichText::new(page.changed.1.as_str()).size(14.0).color(colors(ui).edited));
    }
    ui.add_space(8.0);
    if page.awards.iter().any(|c| !c.links.is_empty()) {
        theme::choice(ui, &mut page.of_awards, &[(false, t("Competitions", "Competições")), (true, t("Awards", "Prêmios"))]);
    }
    let lists = if page.of_awards { &page.awards } else { &page.countries };
    let count = |f: Filter| lists.iter().flat_map(|c| &c.links).filter(|l| fits(l, f)).count();
    let filters = [Filter::NotFound, Filter::Fitted, Filter::All].map(|f| (f, count(f)));
    let chosen = &mut page.filter[page.of_awards as usize];
    let first = filters.iter().find(|f| f.1 > 0).map_or(Filter::All, |f| f.0);
    let mut filter = chosen.unwrap_or(first);
    ui.horizontal_wrapped(|ui| {
        let names = [t("Not found", "Não achadas"), t("Adjusted", "Ajustadas"), t("All", "Todas")];
        let names = if page.of_awards { [names[0], t("Chosen", "Escolhidas"), names[2]].map(|n| n.replace("das", "dos")) } else { names.map(str::to_string) };
        let texts: Vec<(Filter, String)> = filters.iter().zip(names).map(|(f, n)| (f.0, format!("{n} ({})", f.1))).collect();
        if theme::choice(ui, &mut filter, &texts.iter().map(|x| (x.0, x.1.as_str())).collect::<Vec<_>>()) {
            *chosen = Some(filter);
        }
        ui.add(TextEdit::singleline(&mut page.search).hint_text(t("Search", "Procurar")).desired_width(200.0).margin(egui::Margin::symmetric(10, 6)));
    });
    ui.add_space(6.0);
    let search = fold(&page.search);
    let words: Vec<&str> = search.split_whitespace().collect();
    let every: Vec<&Link> = lists.iter().flat_map(|c| &c.links).collect();
    let mut shown = 0;
    for c in lists {
        let title = fold(&c.title);
        let found = |l: &&Link| fits(l, filter) && {
            let name = fold(&format!("{} {} {}", l.names.join(" "), l.row.as_deref().unwrap_or(""), title));
            words.iter().all(|w| name.contains(w))
        };
        let links: Vec<&Link> = c.links.iter().filter(found).collect();
        if links.is_empty() {
            continue;
        }
        shown += links.len();
        theme::card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(theme::title(c.title.as_str(), 17.0));
                ui.label(small(ui, links.len().to_string()));
                if c.absent {
                    ui.label(small(ui, t("this database does not have this country", "esta base não tem este país")));
                }
            });
            for l in links {
                let more = ui.available_width() < NARROW && l.does.as_ref().is_some_and(|d| d.chars().count() > 20);
                let high = if more { HIGH + 16.0 } else { HIGH };
                let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), high), egui::Sense::hover());
                if !ui.is_rect_visible(rect) {
                    continue;
                }
                let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(rect).id_salt(l.name()).layout(Layout::right_to_left(Align::Center)));
                let of = if page.of_awards { None } else { Some(c) };
                if let Some(row) = line(app, &mut ui, of, &every, l, more, &mut open) {
                    asked = Some((l.clone(), row));
                }
            }
        });
    }
    if shown == 0 {
        ui.label(small(ui, t("Nothing here", "Nada aqui")));
    }
    let kind = if page.of_awards { "awards" } else { "competitions" };
    if let Some((link, row)) = asked {
        match choose(&mut app.project, kind, &link, &row, lang) {
            Ok(said) => {
                page.changed = (app.project.revision, said.unwrap_or_default());
                app.say(t("Changed; undo takes it back", "Mudado; desfazer volta atrás"), false);
            }
            Err(why) => app.say(why, true),
        }
    }
    app.links = Some(page);
    if let Some(key) = open {
        app.open_file(&key);
    }
}

/// A link: its name and what is of it at the left, in a line `more` or not, the row at the right; the other row asked for.
fn line(app: &App, ui: &mut Ui, of: Option<&Country>, every: &[&Link], l: &Link, more: bool, open: &mut Option<String>) -> Option<Given> {
    let lang = app.lang;
    let t = |en, pt| pick(lang, en, pt);
    let (c, wide) = (colors(ui), list_width(ui));
    let mut asked = None;
    ui.spacing_mut().item_spacing.x = 6.0;
    if matches!(l.how, How::Name | How::Made) {
        ui.allocate_ui_with_layout(Vec2::new(wide, HIGH), Layout::left_to_right(Align::Center), |ui| {
            ui.set_width(wide);
            ui.add_space(10.0);
            ui.add(egui::Label::new(RichText::new(l.row.as_deref().unwrap_or("")).color(c.grey)).truncate())
                .on_hover_text(if l.how == How::Made { t("This database has one league more here, and the game plays it too", "Esta base tem uma liga a mais aqui, e o jogo a joga também") } else { t("The database has it by the very name the game looks for", "A base a tem com o próprio nome que o jogo procura") });
        });
    } else {
        let text = l.row.as_deref().unwrap_or(if l.how == How::None { t("none", if of.is_some() { "nenhuma" } else { "nenhum" }) } else { t("choose…", "escolher…") });
        let text = RichText::new(text).color(if l.row.is_some() { c.text } else { c.grey });
        let items = || {
            let none = picker::Item::new("", t("None", if of.is_some() { "Nenhuma" } else { "Nenhum" }), "");
            let all = rows(&app.project, of, every, l).into_iter().map(|r| {
                let note = r.of.unwrap_or_else(|| if r.clubs > 0 { counted(r.clubs as i64, t("club", "clube"), t("clubs", "clubes")) } else { String::new() });
                picker::Item::new(r.name.as_str(), r.name.as_str(), note)
            });
            Rc::new(std::iter::once(none).chain(all).collect())
        };
        if let Some(i) = picker::picker(ui, Id::new(("link", l.name())), text, wide, lang, items) {
            asked = Some(if i.value.is_empty() { Given::Nothing } else { Given::Row(i.value) });
        }
        if matches!(l.how, How::Chosen | How::None) && theme::mini(ui, "⟲", t("Let the game find it by itself", "Deixar o jogo achar sozinho"), 28.0, Some(c.edited)).clicked() {
            asked = Some(Given::Found);
        }
    }
    ui.with_layout(Layout::top_down(Align::Min), |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.add_space(3.0);
        let name = RichText::new(l.title()).size(14.5).color(c.text);
        let sense = if l.key.is_some() { egui::Sense::click() } else { egui::Sense::hover() };
        let button = ui.add(egui::Button::new(name).sense(sense).frame(false).truncate().min_size(Vec2::new(0.0, 20.0)));
        if let Some(key) = &l.key {
            if button.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                *open = Some(key.clone());
            }
        }
        // an award is masculine in Portuguese
        let g = |en, pt, award| t(en, if of.is_some() { pt } else { award });
        let (how, color) = match l.how {
            How::Name => (t("same name", "mesmo nome"), c.grey),
            How::Made => (t("a league more, of this database", "uma liga a mais, desta base"), c.green),
            How::Place => (t("recognised by its place", "reconhecida pelo lugar"), c.green),
            How::Chosen => (g("chosen by you", "escolhida por você", "escolhido por você"), c.edited),
            How::None => (g("none, chosen by you: the game goes without it", "nenhuma, escolha sua: o jogo segue sem ela", "nenhum, escolha sua: o jogo segue sem ele"), c.edited),
            How::NotFound if l.key.as_ref().is_some_and(|k| app.project.is_off(k) || app.project.off().contains(k)) => (t("off, and this database does not have it", "desligada, e esta base não a tem"), c.grey),
            How::NotFound if l.lost() => (g("this database does not have it: the game goes without it", "não existe nesta base: o jogo segue sem ela", "não existe nesta base: o jogo segue sem ele"), c.red),
            How::NotFound => (t("this database does not have it, and it is not missed", "esta base não tem, e não faz falta"), c.grey),
        };
        let mut text = egui::text::LayoutJob::default();
        let mut add = |s: &str, color| text.append(s, 0.0, egui::TextFormat::simple(egui::FontId::proportional(12.5), color));
        add(how, color);
        if let Some(does) = &l.does {
            add(&format!("{}{does}", if more { "\n" } else { " · " }), c.grey);
        } else if l.row.is_some() && l.key.is_some() {
            add(t(" · as in the original", " · como no original"), c.grey);
        }
        let label = egui::Label::new(text);
        ui.add(if more { label } else { label.truncate() });
    });
    asked
}
