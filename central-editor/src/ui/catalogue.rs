//! The page of the catalogue: the places, the eras and the competitions at the left, what each one is at the right, and the
//! button that puts it, or a whole set, in the project, with what goes along and what it replaces said before.

use super::diagram::cut;
use super::picker::{self, Item};
use super::theme::{self, colors, small};
use super::{config, wizards, App, Page};
use crate::hub::calendar::Day;
use crate::hub::json::Json;
use crate::hub::lang::{pick, Lang};
use crate::model::bracket::counted;
use crate::model::catalogue::{self, Catalogue, Here, Open, Phase, Plan, Take, There, Why, FOLDER};
use crate::model::exchange::Import;
use crate::model::project::is_comp;
use crate::model::say::month;
use crate::model::tree::fold;
use eframe::egui::{self, collapsing_header::CollapsingState, Align, Align2, Color32, FontId, Id, Layout, Pos2, Rect, RichText, Sense, Stroke, TextEdit, Ui, Vec2};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::rc::Rc;

/// The height of a line of the list, and how far in each level goes.
const HIGH: f32 = 28.0;
const LEVEL: f32 = 16.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Chosen {
    Set(usize),
    Comp(usize),
}

/// What is said of the one chosen, made again only when something changes.
struct Made {
    of: (u64, Lang, Chosen, Take),
    plan: Plan,
    /// The files as they go in; none when there is nothing to do.
    import: Option<Import>,
    here: Here,
    season: Vec<Phase>,
}

#[derive(Default)]
pub struct CataloguePage {
    /// The list, once the folder was looked for; without one, there is none.
    list: Option<Option<Catalogue>>,
    opened: BTreeMap<usize, Rc<Open>>,
    search: String,
    era: Option<i32>,
    format: Option<usize>,
    only_used: bool,
    /// The places and the sets that are open in the list.
    places: BTreeSet<usize>,
    sets: BTreeSet<usize>,
    chosen: Option<Chosen>,
    take: Take,
    /// The ones the project has, as of a revision of it.
    used: Option<(u64, Vec<bool>)>,
    made: Option<Made>,
    /// The one chosen is still to be brought into view.
    reveal: bool,
    /// The last time the page was drawn, among the ones of the window.
    drawn: u64,
}

/// What was asked of the page.
enum Asked {
    Choose(Chosen),
    /// The list again, where there is no room for both.
    Back,
    /// Puts what is chosen in the project.
    Use,
    /// The same, file by file.
    Look,
    TakeOut(usize),
    /// The page of a competition of the project.
    File(String),
    Folder,
    Again,
    Take(Take),
    Format(Option<usize>),
}

enum Line {
    Head(&'static str),
    Place(usize, usize, bool),
    Set(usize, usize, bool),
    Part(String),
    Comp(usize, u8),
}

/// Where the catalogue may be: where the person said, beside the program or in the game's folder.
fn folders(app: &App) -> impl Iterator<Item = PathBuf> {
    let asked = app.capture.as_ref().map_or_else(|| app.config.catalogue.clone(), |c| c.catalogue.clone());
    asked.into_iter().chain(config::beside_the_exe("")).chain(app.project.folder.clone())
}

impl CataloguePage {
    /// Reads the list, when it was not read yet.
    pub fn look(&mut self, app: &App) {
        if self.list.is_none() {
            self.list = Some(folders(app).find_map(|f| catalogue::find(&f)).map(|f| Catalogue::read(&f)));
        }
    }

    pub fn list_mut(&mut self) -> Option<&mut Catalogue> {
        self.list.as_mut()?.as_mut()
    }

    fn open(&mut self, set: usize) -> Option<Rc<Open>> {
        if !self.opened.contains_key(&set) {
            let open = Rc::new(self.list.as_mut()?.as_mut()?.open(set));
            self.used = None;
            self.opened.insert(set, open);
        }
        self.opened.get(&set).cloned()
    }

    fn choose(&mut self, chosen: Chosen) {
        (self.chosen, self.take, self.reveal) = (Some(chosen), Take::default(), true);
    }

    pub fn go_to_search(&mut self, text: &str) {
        self.search = text.to_string();
    }

    /// The page of a set ("bra/2026"), of a competition of it ("bra/2026/bra_cup") or of a search ("~paulista").
    pub fn go(&mut self, app: &App, to: &str) {
        self.look(app);
        let Some(Some(c)) = &self.list else { return };
        if let Some(text) = to.strip_prefix('~') {
            return self.go_to_search(text);
        }
        let Some(set) = c.sets.iter().position(|s| to.starts_with(&s.id)) else { return };
        let comp = to.rsplit('/').next().and_then(|id| c.sets[set].comps.clone().find(|i| c.comps[*i].id == id));
        self.places.insert(c.sets[set].place);
        self.sets.insert(set);
        self.choose(comp.map_or(Chosen::Set(set), Chosen::Comp));
    }

    /// What is said of the one chosen, and which ones the project has.
    fn make(&mut self, app: &App) {
        let (p, lang) = (&app.project, app.lang);
        let set = match &self.list {
            Some(Some(c)) => self.chosen.map(|chosen| set_of(c, chosen)),
            _ => None,
        };
        let open = set.and_then(|s| self.open(s));
        let Some(Some(c)) = &self.list else { return };
        if self.used.as_ref().is_none_or(|u| u.0 != p.revision) {
            self.used = Some((p.revision, c.used(p)));
        }
        let (Some(chosen), Some(open)) = (self.chosen, open) else { return };
        let of = (p.revision, lang, chosen, self.take);
        if self.made.as_ref().is_some_and(|m| m.of == of) {
            return;
        }
        let asked = if let Chosen::Comp(i) = chosen { Some(c.comps[i].id.as_str()) } else { None };
        let plan = c.plan(p, &open, asked, self.take);
        let nothing = plan.goes.is_empty() && plan.leaves.is_empty();
        let import = (!nothing).then(|| c.import(p, &open, &plan, lang)).and_then(Result::ok);
        let here = import.as_ref().map_or_else(Default::default, |i| catalogue::in_the_database(p, i, app.year));
        let season = asked.and_then(|k| open.files.get(k)).map(|f| catalogue::season(f, c.sets[open.set].year, lang)).unwrap_or_default();
        self.made = Some(Made { of, plan, import, here, season });
    }

    fn lines(&self, c: &Catalogue, lang: Lang) -> Vec<Line> {
        let used = self.used.as_ref().map_or(&[][..], |u| &u.1);
        let search = fold(&self.search);
        let words: Vec<&str> = search.split_whitespace().collect();
        let fits = |i: &usize| {
            let x = &c.comps[*i];
            (self.format.is_none() || x.format == self.format) && (!self.only_used || used.get(*i) == Some(&true)) && self.era.is_none_or(|e| c.sets[x.set].year == e) && c.has(*i, &words)
        };
        let looking = !words.is_empty() || self.format.is_some() || self.only_used;
        let mut out = Vec::new();
        let mut country = None;
        for place in c.order(lang) {
            let found: Vec<(usize, Vec<usize>)> = c.places[place].sets.iter().map(|s| (*s, c.sets[*s].comps.clone().filter(fits).collect::<Vec<_>>())).filter(|x| !x.1.is_empty()).collect();
            if found.is_empty() {
                continue;
            }
            if country != Some(c.places[place].country) {
                country = Some(c.places[place].country);
                out.push(Line::Head(if c.places[place].country { pick(lang, "COUNTRIES", "PAÍSES") } else { pick(lang, "BETWEEN NATIONS", "ENTRE PAÍSES") }));
            }
            // a search opens what it found, unless it found the whole place
            let name = fold(&c.places[place].name.join(" "));
            let whole = !words.is_empty() && self.format.is_none() && !self.only_used && words.iter().all(|w| name.contains(w));
            let open = self.places.contains(&place) || looking && !whole;
            out.push(Line::Place(place, found.iter().map(|x| x.1.len()).sum(), open));
            if !open {
                continue;
            }
            let many = c.places[place].sets.len() > 1;
            for (set, comps) in found {
                if many {
                    let open = self.sets.contains(&set) || looking && !whole;
                    out.push(Line::Set(set, comps.len(), open));
                    if !open {
                        continue;
                    }
                }
                let deep = 1 + many as u8;
                match self.opened.get(&set) {
                    // in the order of the set, by what they are
                    Some(open) => for (title, keys) in &open.parts {
                        let of: Vec<usize> = keys.iter().filter_map(|k| comps.iter().copied().find(|i| c.comps[*i].id == *k)).collect();
                        if !of.is_empty() && !title[lang as usize].is_empty() && comps.len() > 7 {
                            out.push(Line::Part(title[lang as usize].clone()));
                        }
                        out.extend(of.into_iter().map(|i| Line::Comp(i, deep)));
                    },
                    None => {
                        let mut comps = comps;
                        c.sort(&mut comps);
                        out.extend(comps.into_iter().map(|i| Line::Comp(i, deep)));
                    }
                }
            }
        }
        out
    }
}

pub fn page(app: &mut App, ui: &mut Ui) {
    let lang = app.lang;
    let t = |en, pt| pick(lang, en, pt);
    let mut page = std::mem::take(&mut app.catalogue);
    // opened again after another one: the folder may have more
    let now = ui.ctx().cumulative_pass_nr();
    if page.drawn + 1 < now && page.list.as_ref().is_some_and(|l| l.as_ref().is_none_or(|c| catalogue::stamp(&c.folder) != c.stamp)) {
        page = CataloguePage::default();
    }
    page.drawn = now;
    page.look(app);
    // what is open in the list is read, for its order
    let open: Vec<usize> = match &page.list {
        Some(Some(c)) => page.places.iter().filter(|p| c.places[**p].sets.len() == 1).map(|p| c.places[*p].sets[0]).chain(page.sets.iter().copied()).collect(),
        _ => Vec::new(),
    };
    open.into_iter().for_each(|s| _ = page.open(s));
    page.make(app);
    let mut asked = None;
    ui.add_space(6.0);
    let wide = ui.available_width();
    ui.horizontal(|ui| {
        ui.label(theme::title(t("Catalogue", "Catálogo"), 24.0));
        if let Some(Some(c)) = &page.list {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button(small(ui, t("Another folder…", "Outra pasta…"))).on_hover_text(c.folder.display().to_string()).clicked() {
                    asked = Some(Asked::Folder);
                }
                if wide > 480.0 {
                    let countries = c.places.iter().filter(|p| p.country).count();
                    ui.label(small(ui, format!("{}, {}", counted(c.comps.len() as i64, t("competition", "competição"), t("competitions", "competições")), counted(countries as i64, t("country", "país"), t("countries", "países")))));
                }
            });
        }
    });
    ui.label(small(ui, t("Competitions as they are, or were, really played. Choose the ones you want: they go into the files of your game, and undo takes them back.",
        "Competições como são, ou foram, de verdade. Escolha as que você quer jogar: elas entram nos arquivos do seu jogo, e desfazer volta atrás.")).size(14.0));
    ui.add_space(6.0);
    let list = page.list.take().flatten();
    match &list {
        None => empty(ui, lang, &mut asked),
        Some(c) => {
            filters(&mut page, c, ui, lang);
            ui.add_space(6.0);
            let (full, high) = (wide - 14.0, ui.available_height());
            if full < 520.0 {
                // no room for the two: the list, or the one chosen
                match page.chosen {
                    None => tree(&mut page, c, ui, lang, &mut asked),
                    Some(_) => {
                        if link(ui, t("‹ Back to the list", "‹ Voltar à lista")).clicked() {
                            asked = Some(Asked::Back);
                        }
                        detail(&page, app, c, ui, &mut asked);
                    }
                }
            } else {
                let left = (full * 0.42).clamp(270.0, 440.0);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    for (width, is_list) in [(left, true), (full - left, false)] {
                        ui.allocate_ui_with_layout(Vec2::new(width, high), Layout::top_down(Align::Min), |ui| {
                            ui.set_width(width);
                            if is_list { tree(&mut page, c, ui, lang, &mut asked) } else { detail(&page, app, c, ui, &mut asked) }
                        });
                    }
                });
            }
        }
    }
    page.list = Some(list);
    match asked {
        None => {}
        Some(Asked::Choose(c)) => page.choose(c),
        Some(Asked::Back) => (page.chosen, page.reveal) = (None, true),
        Some(Asked::Take(take)) => page.take = take,
        Some(Asked::Format(f)) => page.format = f,
        Some(Asked::File(key)) => app.open_file(&key),
        Some(Asked::Again) => page = CataloguePage::default(),
        Some(Asked::Folder) => {
            if let Some(folder) = rfd::FileDialog::new().set_title(t("The folder of the catalogue", "A pasta do catálogo")).pick_folder() {
                match catalogue::find(&folder) {
                    Some(found) => {
                        app.config.catalogue = Some(found);
                        app.keep_config();
                        page = CataloguePage::default();
                    }
                    None => app.say(t("This folder has no catalogue: look for the one with the file indice.json", "Esta pasta não tem um catálogo: procure a que tem o arquivo indice.json"), true),
                }
            }
        }
        Some(Asked::TakeOut(set)) => {
            if let (Some(Some(c)), Some(open)) = (&page.list, page.opened.get(&set)) {
                let n = c.take_out(&mut app.project, open);
                app.say(format!("{}: {}", t("Taken out; undo brings them back", "Tirados; desfazer traz de volta"), counted(n as i64, t("file", "arquivo"), t("files", "arquivos"))), false);
            }
        }
        Some(ask @ (Asked::Use | Asked::Look)) => match page.made.take().map(|m| m.import) {
            Some(Some(import)) if matches!(ask, Asked::Look) => {
                app.import = Some(wizards::ImportPage { name: String::new(), import });
                app.page = Page::Import;
            }
            Some(Some(import)) => {
                let keys = import.put(&mut app.project);
                let wrong = app.project.findings(lang).iter().filter(|f| app.project.blocks(f)).count() as i64;
                let files = format!("{}: {}", t("In your game", "No seu jogo"), counted(keys.len() as i64, t("file", "arquivo"), t("files", "arquivos")));
                let then = match wrong {
                    0 => t("Save to play", "Grave para jogar").to_string(),
                    n => format!("{} {}", counted(n, t("error does not let them be saved", "erro não deixa gravar"), t("errors do not let them be saved", "erros não deixam gravar")), t("(it is in the list of errors; or undo)", "(está na lista de erros; ou desfaça)")),
                };
                app.say(format!("{files}. {then}"), wrong > 0);
            }
            _ => {}
        },
    }
    app.catalogue = page;
}

/// Where to put the catalogue, when it is not found.
fn empty(ui: &mut Ui, lang: Lang, asked: &mut Option<Asked>) {
    let t = |en, pt| pick(lang, en, pt);
    theme::card(ui, |ui| {
        ui.label(theme::title(t("The catalogue is not here yet", "O catálogo ainda não está aqui"), 17.0));
        ui.label(t("It comes apart from the program, in a folder of its own. Put that folder beside the program, with this name:", "Ele vem à parte do programa, numa pasta só dele. Ponha essa pasta ao lado do programa, com este nome:"));
        if let Some(place) = config::beside_the_exe(FOLDER) {
            ui.add(egui::Label::new(RichText::new(place.display().to_string()).monospace().size(13.0).color(colors(ui).text)).wrap().selectable(true));
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if theme::primary(ui, t("I have put it there", "Já pus lá"), true).clicked() {
                *asked = Some(Asked::Again);
            }
            if ui.button(t("It is in another folder…", "Está em outra pasta…")).clicked() {
                *asked = Some(Asked::Folder);
            }
        });
    });
}

fn filters(page: &mut CataloguePage, c: &Catalogue, ui: &mut Ui, lang: Lang) {
    let t = |en, pt| pick(lang, en, pt);
    let wide = ui.available_width();
    let one_row = wide >= 600.0;
    let (era, format) = if wide >= 760.0 { (150.0, 230.0) } else if one_row { (145.0, 158.0) } else { (wide * 0.48 - 4.0, wide * 0.52 - 4.0) };
    let search = if one_row { (wide - era - format - 190.0).clamp(110.0, 300.0) } else { wide - 20.0 };
    let field = |ui: &mut Ui, text: &mut String| _ = ui.add(TextEdit::singleline(text).hint_text(t("Name, country or format", "Nome, país ou formato")).desired_width(search).margin(egui::Margin::symmetric(10, 6)));
    if !one_row {
        field(ui, &mut page.search);
    }
    ui.horizontal(|ui| {
        if one_row {
            field(ui, &mut page.search);
        }
        let shown = page.era.map_or(t("All eras", "Todas as épocas").to_string(), |e| e.to_string());
        let eras = || {
            let all = Item::new("", t("All eras", "Todas as épocas"), "");
            Rc::new(std::iter::once(all).chain(c.eras().into_iter().map(|(year, n)| Item::new(year.to_string(), year.to_string(), n.to_string()))).collect())
        };
        if let Some(i) = picker::picker(ui, Id::new("era of the catalogue"), shown, era, lang, eras) {
            page.era = i.value.parse().ok();
        }
        let shown = page.format.map_or(t("All formats", "Todos os formatos"), |f| c.formats[f].name[lang as usize].as_str()).to_string();
        let formats = || {
            let all = Item::new("", t("All formats", "Todos os formatos"), "");
            let of = |i: usize| c.comps.iter().filter(|x| x.format == Some(i)).count();
            Rc::new(std::iter::once(all).chain(c.formats.iter().enumerate().map(|(i, f)| Item::new(i.to_string(), f.name[lang as usize].as_str(), of(i).to_string()))).collect())
        };
        if let Some(i) = picker::picker(ui, Id::new("format of the catalogue"), shown, format, lang, formats) {
            page.format = i.value.parse().ok();
        }
        if one_row {
            theme::choice(ui, &mut page.only_used, &[(false, t("All", "Todas")), (true, t("In use", "Em uso"))]);
        }
    });
    if !one_row {
        theme::choice(ui, &mut page.only_used, &[(false, t("All", "Todas")), (true, t("In use", "Em uso"))]);
    }
    if let Some(f) = page.format {
        ui.label(small(ui, c.formats[f].about[lang as usize].as_str()).size(13.0));
    }
}

// ------------------------------------------------------------------------------------------------------------ the list

fn tree(page: &mut CataloguePage, c: &Catalogue, ui: &mut Ui, lang: Lang, asked: &mut Option<Asked>) {
    let lines = page.lines(c, lang);
    let used = page.used.clone().map_or(Vec::new(), |u| u.1);
    if lines.is_empty() {
        ui.label(small(ui, pick(lang, "Nothing found", "Nada encontrado")));
        return;
    }
    let chosen_at = lines.iter().position(|l| match (l, page.chosen) {
        (Line::Comp(i, _), Some(Chosen::Comp(x))) => *i == x,
        (Line::Set(s, ..), Some(Chosen::Set(x))) => *s == x,
        (Line::Place(p, ..), Some(Chosen::Set(x))) => c.places[*p].sets == [x],
        _ => false,
    });
    let mut area = egui::ScrollArea::vertical().id_salt("the catalogue").auto_shrink([false, false]);
    let seen = Id::new("the catalogue seen");
    if let Some(y) = chosen_at.filter(|_| std::mem::take(&mut page.reveal)).map(|i| i as f32 * HIGH) {
        let (top, bottom): (f32, f32) = ui.data(|d| d.get_temp(seen)).unwrap_or((0.0, 0.0));
        if y < top || y + HIGH > bottom {
            area = area.vertical_scroll_offset((y - (ui.available_height() / 3.0)).max(0.0));
        }
    }
    let mut toggle = None;
    ui.spacing_mut().item_spacing.y = 0.0;
    area.show_viewport(ui, |ui, view| {
        ui.data_mut(|d| d.insert_temp(seen, (view.top(), view.bottom())));
        ui.set_height(lines.len() as f32 * HIGH);
        let (first, last) = ((view.top() / HIGH).max(0.0) as usize, ((view.bottom() / HIGH).ceil() as usize).min(lines.len()));
        let corner = ui.max_rect().left_top();
        for (i, l) in lines.iter().enumerate().take(last).skip(first) {
            let rect = Rect::from_min_size(corner + Vec2::new(0.0, i as f32 * HIGH), Vec2::new(ui.available_width() - 4.0, HIGH));
            if let Some(clicked) = line(ui, rect, i, l, c, &used, chosen_at == Some(i), lang) {
                toggle = Some((i, clicked));
            }
        }
    });
    let Some((i, arrow)) = toggle else { return };
    match lines[i] {
        Line::Place(p, _, open) => {
            // a place opens on its newest era
            let sets = &c.places[p].sets;
            if open { page.places.remove(&p) } else { page.places.insert(p) };
            if !arrow && (!open || sets.len() == 1) {
                *asked = Some(Asked::Choose(Chosen::Set(sets[0])));
            }
        }
        Line::Set(s, _, open) => {
            let chosen = page.chosen == Some(Chosen::Set(s));
            if arrow || chosen || !open {
                if open { page.sets.remove(&s) } else { page.sets.insert(s) };
            }
            if !arrow {
                *asked = Some(Asked::Choose(Chosen::Set(s)));
            }
        }
        Line::Comp(i, _) => *asked = Some(Asked::Choose(Chosen::Comp(i))),
        _ => {}
    }
}


/// A name that does not fit is cut in the middle: many of a country begin with the same words, and end each in its own way.
fn middle(ui: &Ui, text: &str, size: f32, color: Color32, width: f32) -> std::sync::Arc<egui::Galley> {
    let letters: Vec<char> = text.chars().collect();
    let mut keep = letters.len();
    let mut out = cut(ui, text, size, color, f32::INFINITY);
    while out.size().x > width && keep > 8 {
        keep -= 1;
        let end = (keep / 2).min(10);
        let part = |of: &[char]| of.iter().collect::<String>().trim().to_string();
        out = cut(ui, &format!("{}…{}", part(&letters[..keep - end]), part(&letters[letters.len() - end..])), size, color, f32::INFINITY);
    }
    if out.size().x > width { cut(ui, text, size, color, width) } else { out }
}

/// A line of the list; whether it was clicked, and if on its arrow.
#[allow(clippy::too_many_arguments)]
fn line(ui: &mut Ui, rect: Rect, at: usize, l: &Line, c: &Catalogue, used: &[bool], chosen: bool, lang: Lang) -> Option<bool> {
    let k = colors(ui);
    let paint = ui.painter().clone();
    let title = match l {
        Line::Head(text) => {
            paint.text(rect.left_bottom() + Vec2::new(4.0, -6.0), Align2::LEFT_BOTTOM, text, FontId::proportional(11.5), k.grey);
            return None;
        }
        Line::Part(text) => {
            paint.text(Pos2::new(rect.left() + 2.0 * LEVEL + 18.0, rect.bottom() - 5.0), Align2::LEFT_BOTTOM, text.to_uppercase(), FontId::proportional(11.0), k.grey);
            return None;
        }
        Line::Place(p, ..) => c.places[*p].name[lang as usize].clone(),
        Line::Set(s, ..) => c.era(*s, lang),
        Line::Comp(i, _) => c.comps[*i].name.clone(),
    };
    let title = title.as_str();
    let r = ui.interact(rect.shrink2(Vec2::new(0.0, 1.0)), Id::new(("line of the catalogue", at)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, chosen, title));
    if chosen || r.hovered() || r.has_focus() {
        paint.rect_filled(rect.shrink2(Vec2::new(0.0, 1.0)), 6.0, if chosen { k.chosen } else { k.inner });
    }
    let ink = ui.visuals().selection.stroke.color;
    let (text, grey) = if chosen { (ink, ink.gamma_multiply(0.75)) } else { (k.text, k.grey) };
    // at the right: the mark of the ones in use, how many there are and what it is
    let mut right = rect.right() - 8.0;
    let mut write = |s: &str, size: f32, color: Color32, most: f32| {
        let g = cut(ui, s, size, color, most);
        right -= g.size().x;
        paint.galley(Pos2::new(right, rect.center().y - g.size().y / 2.0), g, color);
        right -= 8.0;
    };
    let green = if chosen { ink } else { k.green };
    let of = |range: std::ops::Range<usize>| range.filter(|i| used.get(*i) == Some(&true)).count();
    let (deep, arrow, size) = match l {
        Line::Place(p, n, open) => {
            write(&n.to_string(), 12.5, grey, 60.0);
            if let [one] = c.places[*p].sets[..] {
                write(&c.era(one, lang), 12.5, grey, 90.0);
            }
            if c.places[*p].sets.iter().any(|s| of(c.sets[*s].comps.clone()) > 0) {
                write("✔", 13.0, green, 20.0);
            }
            (0.0, Some(*open), 14.5)
        }
        Line::Set(s, n, open) => {
            let (all, there) = (c.sets[*s].comps.len(), of(c.sets[*s].comps.clone()));
            write(&n.to_string(), 12.5, grey, 60.0);
            if there > 0 {
                write(&if there == all { "✔".to_string() } else { format!("✔ {there}/{all}") }, 13.0, green, 70.0);
            }
            (1.0, Some(*open), 14.0)
        }
        Line::Comp(i, deep) => {
            let x = &c.comps[*i];
            if used.get(*i) == Some(&true) {
                write("✔", 13.0, green, 20.0);
            }
            // the name first; the format in what is left
            let left = rect.width() - *deep as f32 * LEVEL - 60.0 - cut(ui, title, 14.0, text, f32::INFINITY).size().x;
            if let Some(f) = x.format.filter(|_| left > 60.0) {
                write(&c.formats[f].name[lang as usize], 12.0, grey, left);
            }
            (*deep as f32, None, 14.0)
        }
        _ => return None,
    };
    let x = rect.left() + deep * LEVEL;
    if let Some(open) = arrow {
        paint.text(Pos2::new(x + 12.0, rect.center().y), Align2::CENTER_CENTER, if open { "▾" } else { "▸" }, FontId::proportional(14.0), grey);
    }
    let from = x + if arrow.is_some() { 24.0 } else { 18.0 };
    let name = middle(ui, title, size, text, (right - from).max(20.0));
    paint.galley(Pos2::new(from, rect.center().y - name.size().y / 2.0), name, text);
    let clicked = r.clicked().then(|| arrow.is_some() && r.interact_pointer_pos().is_some_and(|q| q.x < x + 22.0));
    if let Line::Comp(i, _) = l {
        let format = c.comps[*i].format.map_or("", |f| c.formats[f].name[lang as usize].as_str());
        r.on_hover_text(format!("{title}\n{format}"));
    }
    clicked
}

// ------------------------------------------------------------------------------------------------------- the one chosen

/// What the project has in the place of a competition, or of the rules of a country, in words, and its colour; `pack` is the name of
/// the one it is as in, which is not of the player's doing.
fn in_words(there: &There, pack: Option<&str>, rules: bool, ui: &Ui, lang: Lang) -> (String, Color32) {
    let (one, many) = (|en, pt| pick(lang, en, pt), |en, pt| pick(lang, en, pt));
    let t = |x: [&'static str; 4]| if rules { many(x[2], x[3]) } else { one(x[0], x[1]) }.to_string();
    let c = colors(ui);
    match there {
        There::Mine | There::Era(_) if pack.is_some() => (format!("{} {}", t(["your game has the one of the pack", "o seu jogo tem a do pacote", "your game has the ones of the pack", "o seu jogo tem as do pacote"]), pack.unwrap_or("")), c.grey),
        There::This { changed: true } if pack.is_some() => (format!("{} {}", one("in use, in the version of the pack", "em uso, na versão do pacote"), pack.unwrap_or("")), c.green),
        There::Nothing => (one("not in your game", "não está no seu jogo").to_string(), c.grey),
        There::Original => (t(["your game has the original one", "o seu jogo tem a original", "your game has the original ones", "o seu jogo tem as originais"]), c.grey),
        There::Era(era) => (format!("{} {era}", t(["your game has the one of", "o seu jogo tem a de", "your game has the ones of", "o seu jogo tem as de"])), c.grey),
        There::Mine => (t(["your game has one with your changes", "o seu jogo tem uma com mudanças suas", "your game has yours", "o seu jogo tem as suas"]), c.edited),
        There::This { changed: false } => (one("in use", "em uso").to_string(), c.green),
        There::This { changed: true } => (one("in use, with your changes", "em uso, com mudanças suas").to_string(), c.green),
    }
}

/// The mark that the page is to go to what comes of using the one chosen.
const TO_THE_PLAN: &str = "to what goes";

/// A few words that are clicked.
fn link(ui: &mut Ui, text: &str) -> egui::Response {
    let text = RichText::new(text).size(13.0).color(colors(ui).green);
    ui.add(egui::Button::new(text).frame(false).truncate()).on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn detail(page: &CataloguePage, app: &App, c: &Catalogue, ui: &mut Ui, asked: &mut Option<Asked>) {
    let lang = app.lang;
    let t = |en, pt| pick(lang, en, pt);
    let made = page.made.as_ref().filter(|m| Some(m.of.2) == page.chosen);
    let (Some(chosen), Some(made)) = (page.chosen, made) else { return formats(c, ui, lang, asked) };
    let set = set_of(c, chosen);
    let Some(open) = page.opened.get(&set) else { return };
    let used = page.used.as_ref().map_or(&[][..], |u| &u.1);
    let there_all = c.sets[set].comps.clone().filter(|i| used.get(*i) == Some(&true)).count();

    // the button is always in sight
    let foot = 46.0;
    let high = ui.available_height() - foot;
    ui.allocate_ui(Vec2::new(ui.available_width(), high), |ui| {
        ui.set_min_height(high);
        egui::ScrollArea::vertical().id_salt(("of the catalogue", format!("{chosen:?}"))).auto_shrink([false, false]).show(ui, |ui| {
            ui.set_width(ui.available_width() - 6.0);
            match chosen {
                Chosen::Comp(i) => {
                    competition(app, c, i, open, made, ui, asked);
                    goes(app, c, open, made, ui, asked);
                }
                Chosen::Set(s) => whole(app, c, s, open, made, there_all, ui, asked),
            }
            ui.add_space(10.0);
        });
    });
    ui.horizontal(|ui| {
        ui.set_min_height(foot - 8.0);
        let broken = matches!(chosen, Chosen::Comp(i) if !open.files.contains_key(&c.comps[i].id));
        let nothing = made.plan.goes.is_empty() && made.plan.leaves.is_empty() && !broken;
        let label = match chosen {
            _ if nothing => t("✔ In use", "✔ Em uso"),
            Chosen::Comp(_) => t("Use this competition", "Usar esta competição"),
            Chosen::Set(_) => t("Use the whole set", "Usar o conjunto inteiro"),
        };
        if theme::primary(ui, label, made.import.is_some() && !made.here.no_country).clicked() {
            *asked = Some(Asked::Use);
        }
        if nothing {
            if let Chosen::Comp(i) = chosen {
                if ui.button(t("Open it", "Abrir")).clicked() {
                    *asked = Some(Asked::File(c.comps[i].id.clone()));
                }
            }
        }
        // (what is as a pack has it has nowhere to go back to)
        let comps = |i: usize| c.comps[i].id.as_str();
        let mine = c.sets[set].comps.clone().any(|i| used.get(i) == Some(&true) && app.project.entry(comps(i)).is_some_and(|e| e.is_mine()));
        let packed = c.sets[set].comps.clone().any(|i| app.project.in_a_pack(comps(i)));
        let back = if packed { t("The ones of the pack come back in their place", "As do pacote voltam no lugar") } else { t("The original ones come back in their place", "As originais voltam no lugar") };
        if mine && matches!(chosen, Chosen::Set(_)) && ui.button(t("Take it out", "Tirar")).on_hover_text(back).clicked() {
            *asked = Some(Asked::TakeOut(set));
        }
        if let Some(import) = &made.import {
            let n = import.files.len();
            let text = if n == 1 { t("only this file changes", "muda só este arquivo").to_string() } else { format!("{} {}", n, t("files change: see which", "arquivos mudam: ver quais")) };
            if link(ui, &text).clicked() {
                ui.data_mut(|d| d.insert_temp(Id::new(TO_THE_PLAN), true));
            }
        }
    });
}

fn set_of(c: &Catalogue, chosen: Chosen) -> usize {
    match chosen {
        Chosen::Set(s) => s,
        Chosen::Comp(i) => c.comps[i].set,
    }
}

/// The formats, each with how many competitions it has, when nothing is chosen.
fn formats(c: &Catalogue, ui: &mut Ui, lang: Lang, asked: &mut Option<Asked>) {
    let t = |en, pt| pick(lang, en, pt);
    egui::ScrollArea::vertical().id_salt("the formats").auto_shrink([false, false]).show(ui, |ui| {
        ui.add(egui::Label::new(theme::title(t("Choose a country or a tournament in the list", "Escolha um país ou um torneio na lista"), 17.0)).wrap());
        ui.label(small(ui, t("Or see who plays each format:", "Ou veja quem joga cada formato:")));
        ui.add_space(6.0);
        for (i, f) in c.formats.iter().enumerate() {
            let n = c.comps.iter().filter(|x| x.format == Some(i)).count();
            if n == 0 {
                continue;
            }
            let r = theme::inner(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(small(ui, n.to_string()));
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(egui::Label::new(RichText::new(f.name[lang as usize].as_str()).color(colors(ui).text)).truncate()));
                    });
                });
                ui.label(small(ui, f.about[lang as usize].as_str()));
            }).response.interact(Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, f.name[lang as usize].as_str()));
            if r.hovered() || r.has_focus() {
                ui.painter().rect_stroke(r.rect, 10.0, Stroke::new(1.2_f32, colors(ui).green), egui::StrokeKind::Inside);
            }
            if r.clicked() {
                *asked = Some(Asked::Format(Some(i)));
            }
        }
        unread(c, "", ui, lang);
    });
}

/// The files that could not be read, of the ones whose place begins so.
fn unread(c: &Catalogue, place: &str, ui: &mut Ui, lang: Lang) {
    for (name, why) in c.unread.iter().filter(|u| u.0.starts_with(place)).take(8) {
        let text = format!("⚠ {} {name}: {}", pick(lang, "Could not be read:", "Não deu para ler:"), crate::model::say::unreadable(why, lang));
        ui.add(egui::Label::new(RichText::new(text).size(12.5).color(colors(ui).yellow)).wrap()); // with its ⚠
    }
}

/// A text of the catalogue, that has it in the two languages or in one alone.
fn words(v: &Json, lang: Lang) -> &str {
    v.get(pick(lang, "en", "pt")).str().or(v.str()).unwrap_or("")
}

fn bullets(ui: &mut Ui, items: &[Json], lang: Lang) {
    for x in items {
        let text = words(x, lang);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(RichText::new("•").size(13.5).color(colors(ui).grey));
            ui.add(egui::Label::new(RichText::new(text).size(13.5)).wrap());
        });
    }
}

/// What is not as in reality, closed when it is long. The catalogue may have it in Portuguese alone.
fn not_as_real(ui: &mut Ui, about: &Json, lang: Lang) {
    let items = about.get("not_as_real").arr();
    if items.is_empty() {
        return;
    }
    let t = |en, pt| pick(lang, en, pt);
    theme::card(ui, |ui| {
        let title = format!("{} ({})", t("Not as in reality", "Diferente da realidade"), items.len());
        let id = ui.make_persistent_id(("not as real", about.get("pt").str().unwrap_or("")));
        let state = CollapsingState::load_with_default_open(ui.ctx(), id, items.len() < 4);
        state.show_header(ui, |ui| {
            ui.label(theme::title(title, 15.0));
            if lang == Lang::En && items.iter().any(|x| x.str().is_some()) {
                ui.label(small(ui, "in Portuguese"));
            }
        }).body_unindented(|ui| bullets(ui, items, lang));
    });
}

fn competition(app: &App, c: &Catalogue, i: usize, open: &Open, made: &Made, ui: &mut Ui, asked: &mut Option<Asked>) {
    let lang = app.lang;
    let t = |en, pt| pick(lang, en, pt);
    let (x, set) = (&c.comps[i], &c.sets[c.comps[i].set]);
    let file = open.files.get(&x.id).unwrap_or(&Json::Null);
    let about = file.get("about");
    ui.add(egui::Label::new(theme::title(x.name.as_str(), 21.0)).wrap());
    unread(c, &format!("{}/{}.json", set.id, x.id), ui, lang);
    let clubs = x.clubs.map(|n| if file.at("rules.club_type").int() == Some(4) { counted(n, t("team", "seleção"), t("teams", "seleções")) } else { counted(n, t("club", "clube"), t("clubs", "clubes")) });
    let parts = [Some(c.places[set.place].name[lang as usize].clone()), Some(c.era(x.set, lang)), clubs];
    ui.label(small(ui, parts.into_iter().flatten().collect::<Vec<_>>().join(" · ")).size(13.5));
    ui.add_space(2.0);
    ui.horizontal_wrapped(|ui| {
        let there = made.plan.had.get(&x.id).unwrap_or(&There::Nothing);
        let (text, color) = in_words(there, app.project.pack_of(&x.id).as_deref(), false, ui, lang);
        theme::pill(ui, &text, color);
        if *there != There::Nothing && link(ui, t("see the one of your game", "ver a do seu jogo")).clicked() {
            *asked = Some(Asked::File(x.id.clone()));
        }
    });
    ui.add_space(4.0);
    ui.add(egui::Label::new(x.text[lang as usize].as_str()).wrap());
    if let Some(f) = x.format {
        ui.add_space(4.0);
        let mut text = egui::text::LayoutJob::default();
        let font = |size| FontId::proportional(size);
        text.append(&format!("{}: {}. ", t("Format", "Formato"), c.formats[f].name[lang as usize]), 0.0, egui::TextFormat::simple(font(13.5), colors(ui).text));
        text.append(&c.formats[f].about[lang as usize], 0.0, egui::TextFormat::simple(font(13.5), colors(ui).grey));
        let r = ui.add(egui::Label::new(text).wrap().sense(Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(t("See the others that play it", "Ver as outras que o jogam"));
        if r.clicked() {
            *asked = Some(Asked::Format(Some(f)));
        }
    }
    ui.add_space(6.0);
    calendar(ui, &made.season, lang);
    not_as_real(ui, about, lang);
    let more = [(t("Prizes in reality", "Prêmios de verdade"), "prize_real"), (t("Written from", "Escrita a partir de"), "regulation")];
    for (name, key) in more {
        let text = words(about.get(key), lang);
        if !text.is_empty() && text != set.era {
            ui.add(egui::Label::new(small(ui, format!("{name}: {text}"))).wrap());
        }
    }
    ui.add_space(4.0);
}

/// "28 January", "1º de fevereiro".
fn day(d: Day, with_year: bool, lang: Lang) -> String {
    let (day, m, y) = d.date();
    let name = month(m as u8, lang);
    match lang {
        Lang::En => if with_year { format!("{day} {name} {y}") } else { format!("{day} {name}") },
        Lang::Pt => {
            let day = if day == 1 { "1º".to_string() } else { day.to_string() };
            if with_year { format!("{day} de {name} de {y}") } else { format!("{day} de {name}") }
        }
    }
}

/// The season in short: the first and the last day, a line of time with a mark on each day it plays, and the stages.
fn calendar(ui: &mut Ui, season: &[Phase], lang: Lang) {
    let t = |en, pt| pick(lang, en, pt);
    let (Some(first), Some(last)) = (season.iter().map(Phase::first).min(), season.iter().map(Phase::last).max()) else { return };
    theme::card(ui, |ui| {
        ui.label(theme::title(t("Calendar", "Calendário"), 15.0));
        let years = first.date().2 != last.date().2;
        ui.label(if first == last { day(first, true, lang) } else { format!("{} {} {} {}", t("From", "De"), day(first, years, lang), t("to", "a"), day(last, years, lang)) });
        ui.add_space(4.0);
        // the months of the season, whole
        let ((_, m, y), (_, m2, y2)) = (first.date(), last.date());
        let months = (y2 - y) * 12 + m2 - m + 1;
        let month_of = |k: i32| Day::new(1, (m - 1 + k).rem_euclid(12) + 1, y + (m - 1 + k).div_euclid(12));
        let (start, whole) = (month_of(0), (month_of(months) - month_of(0)) as f32);
        let c = colors(ui);
        let color = |x: &Phase| if x.knockout { c.blue } else { c.green };
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 12.0), Sense::hover());
        let at = |d: Day| rect.left() + (d - start) as f32 / whole * rect.width();
        ui.painter().rect_filled(rect, 4.0, c.inner);
        for x in season {
            let band = Rect::from_x_y_ranges(at(x.first())..=at(x.last().plus(1)).max(at(x.first()) + 2.0), rect.y_range());
            ui.painter().rect_filled(band, 3.0, color(x).gamma_multiply(0.25));
        }
        for x in season {
            x.days.iter().for_each(|d| _ = ui.painter().rect_filled(Rect::from_min_size(Pos2::new(at(*d), rect.top()), Vec2::new(2.0, rect.height())), 0.0, color(x)));
        }
        let (names, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 13.0), Sense::hover());
        let step = (months / 14 + 1) as usize;
        for k in (0..months).step_by(step) {
            let letters = if rect.width() / months as f32 > 30.0 { 3 } else { 1 };
            let name: String = month(month_of(k).date().1 as u8, lang).chars().take(letters).collect();
            ui.painter().text(Pos2::new(at(month_of(k)), names.center().y), Align2::LEFT_CENTER, if letters == 1 { name.to_uppercase() } else { name }, FontId::proportional(11.0), c.grey);
        }
        let short = |d: Day| { let (n, m, _) = d.date(); format!("{n} {}", month(m as u8, lang).chars().take(3).collect::<String>()) };
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.spacing_mut().interact_size.y = 18.0;
        const MOST: usize = 14;
        for x in season.iter().take(MOST) {
            ui.horizontal(|ui| {
                let (dot, _) = ui.allocate_exact_size(Vec2::new(8.0, 18.0), Sense::hover());
                ui.painter().circle_filled(dot.center(), 3.5, color(x));
                let n = x.rounds as i64;
                let rounds = if x.knockout { counted(n, t("round", "fase"), t("rounds", "fases")) } else { counted(n, t("round", "rodada"), t("rounds", "rodadas")) };
                let when = if x.days.len() == 1 { short(x.first()) } else { format!("{rounds}, {} – {}", short(x.first()), short(x.last())) };
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(small(ui, when));
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(egui::Label::new(RichText::new(x.name.as_str()).size(13.5)).truncate()));
                });
            });
        }
        if season.len() > MOST {
            ui.label(small(ui, format!("+ {}", season.len() - MOST)));
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn whole(app: &App, c: &Catalogue, s: usize, open: &Open, made: &Made, there: usize, ui: &mut Ui, asked: &mut Option<Asked>) {
    let lang = app.lang;
    let t = |en, pt| pick(lang, en, pt);
    let set = &c.sets[s];
    ui.add(egui::Label::new(theme::title(c.title(s, lang), 21.0)).wrap());
    let nation = open.files.iter().find(|f| !is_comp(f.0));
    let rules = nation.map(|_| t("the rules of the country", "as regras do país").to_string());
    let parts = [Some(counted(set.comps.len() as i64, t("competition", "competição"), t("competitions", "competições"))), rules];
    ui.label(small(ui, parts.into_iter().flatten().collect::<Vec<_>>().join(" · ")).size(13.5));
    ui.add_space(2.0);
    ui.horizontal_wrapped(|ui| {
        let (text, color) = match there {
            0 => (t("not in your game", "não está no seu jogo").to_string(), colors(ui).grey),
            n if n == set.comps.len() => (t("in use", "em uso").to_string(), colors(ui).green),
            n => (format!("{n} {} {} {}", t("of", "de"), set.comps.len(), t("in use", "em uso")), colors(ui).green),
        };
        theme::pill(ui, &text, color);
    });
    ui.add_space(4.0);
    ui.add(egui::Label::new(set.about[lang as usize].as_str()).wrap());
    unread(c, &format!("{}/", set.id), ui, lang);
    ui.add_space(6.0);
    goes(app, c, open, made, ui, asked);
    theme::card(ui, |ui| {
        ui.label(theme::title(t("The competitions", "As competições"), 15.0));
        for (title, keys) in &open.parts {
            if !title[lang as usize].is_empty() {
                ui.add_space(4.0);
                ui.label(small(ui, title[lang as usize].to_uppercase()).size(11.5));
            }
            for key in keys {
                let Some(i) = set.comps.clone().find(|i| c.comps[*i].id == *key) else { continue };
                let x = &c.comps[i];
                let (rect, r) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::click());
                r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, x.name.as_str()));
                if !ui.is_rect_visible(rect) {
                    continue;
                }
                let k = colors(ui);
                if r.hovered() || r.has_focus() {
                    ui.painter().rect_filled(rect.expand2(Vec2::new(4.0, 0.0)), 6.0, k.hover);
                }
                // the format gives its place to a name that needs it
                let whole = cut(ui, &x.name, 14.0, k.text, f32::INFINITY).size().x;
                let side = if whole > rect.width() * 0.6 - 50.0 { 1.0 } else { 0.6 };
                let n = cut(ui, &x.clubs.map_or(String::new(), |n| n.to_string()), 12.5, k.grey, 40.0);
                let name = middle(ui, &x.name, 14.0, k.text, rect.width() * side - 50.0);
                let y = |g: &egui::Galley| rect.center().y - g.size().y / 2.0;
                ui.painter().galley(Pos2::new(rect.left(), y(&name)), name, k.text);
                ui.painter().galley(Pos2::new(rect.left() + rect.width() * side - 12.0 - n.size().x, y(&n)), n, k.grey);
                if side < 1.0 {
                    let format = cut(ui, x.format.map_or("", |f| c.formats[f].name[lang as usize].as_str()), 12.5, k.grey, rect.width() * 0.4);
                    ui.painter().galley(Pos2::new(rect.left() + rect.width() * 0.6, y(&format)), format, k.grey);
                }
                if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    *asked = Some(Asked::Choose(Chosen::Comp(i)));
                }
            }
        }
    });
    if let Some((key, file)) = nation {
        theme::card(ui, |ui| {
            ui.label(theme::title(t("The rules of the country", "As regras do país"), 15.0));
            let (text, color) = in_words(&made.plan.had[key], app.project.pack_of(key).as_deref(), true, ui, lang);
            theme::pill(ui, &text, color);
            ui.add(egui::Label::new(words(file.get("about"), lang)).wrap());
        });
        not_as_real(ui, file.get("about"), lang);
    }
}

/// Names one after the other; of many, the first ones and how many more, until they are asked for.
fn names(ui: &mut Ui, id: impl std::hash::Hash, all: &[String], lang: Lang) {
    const FEW: usize = 8;
    let id = ui.make_persistent_id(id);
    let open = all.len() <= FEW + 2 || ui.data(|d| d.get_temp(id).unwrap_or(false));
    let text = all.iter().take(if open { all.len() } else { FEW }).cloned().collect::<Vec<_>>().join(", ");
    ui.add(egui::Label::new(RichText::new(text).size(13.5).color(colors(ui).grey)).wrap());
    let more = all.len().saturating_sub(FEW);
    if !open && link(ui, &pick(lang, "and # more", "e mais #").replace('#', &more.to_string())).clicked() {
        ui.data_mut(|d| d.insert_temp(id, true));
    }
}

/// What goes into the project, what it takes the place of and what comes of it.
fn goes(app: &App, c: &Catalogue, open: &Open, made: &Made, ui: &mut Ui, asked: &mut Option<Asked>) {
    let (p, lang, plan) = (&app.project, app.lang, &made.plan);
    let t = |en, pt| pick(lang, en, pt);
    let set = &c.sets[open.set];
    let name = |k: &String| open.files.get(k).filter(|_| is_comp(k)).map(|f| p.name_of(k, f)).unwrap_or_else(|| p.name(k));
    if made.import.is_none() && plan.sources.is_empty() && plan.nation.is_none() {
        return; // it is in use, whole
    }
    let card = theme::card(ui, |ui| {
        ui.label(theme::title(t("If you use it", "Se você usar"), 15.0));
        let part = |ui: &mut Ui, title: String, color: Color32, list: Vec<String>| {
            ui.add_space(4.0);
            let sign = if color == colors(ui).yellow { "⚠ " } else { "" };
            ui.add(egui::Label::new(RichText::new(format!("{sign}{title}")).size(13.5).color(color)).wrap());
            names(ui, (&set.id, &title), &list, lang);
        };
        let text = colors(ui).text;
        let warn = colors(ui).yellow; // with the ⚠
        if made.here.no_country {
            ui.add(egui::Label::new(RichText::new(t("⚠ Your database does not have this country, and the game cannot play it.", "⚠ A sua base não tem este país, e o jogo não pode jogá-lo.")).size(13.5).color(warn)).wrap());
        }
        let of = |why: Why| plan.goes.iter().filter(|g| g.1 == why).map(|g| name(&g.0)).collect::<Vec<_>>();

        for (why, en, pt) in [
            (Why::Ladder, "With it go the divisions it exchanges clubs with:", "Vão junto as divisões com que ela troca clubes:"),
            (Why::Needed, "With it go the ones it is not held without:", "Vão junto as que ela precisa para acontecer:"),
            (Why::Source, "With it go the ones its clubs come from:", "Vão junto as de onde vêm os clubes:"),
            (Why::Together, "With it go the ones it is played together with:", "Vão junto as que se jogam com ela, uma mandando clubes para a outra:"),
            (Why::Also, "And these, that the ones above need:", "E mais estas, que as de cima pedem:"),
        ] {
            let list = of(why);
            if !list.is_empty() {
                part(ui, t(en, pt).to_string(), text, list);
            }
        }
        // what each one takes the place of
        let comps: Vec<&String> = plan.goes.iter().map(|g| &g.0).filter(|k| is_comp(k)).collect();
        if let [one] = comps[..] {
            let (what, color) = match &plan.had[one] {
                There::Mine | There::Era(_) | There::This { .. } if p.pack_of(one).is_some() => (format!("{} {}.", t("It takes the place of the one of the pack", "Entra no lugar da do pacote"), p.pack_of(one).unwrap_or_default()), text),
                There::Nothing => (t("It is new in your game.", "É nova no seu jogo.").to_string(), text),
                There::Original => (t("It takes the place of the original one.", "Entra no lugar da original.").to_string(), text),
                There::Era(era) => (format!("{} {era}.", t("It takes the place of the one of", "Entra no lugar da de")), text),
                There::Mine => (t("⚠ It takes the place of yours, with the changes you made.", "⚠ Entra no lugar da sua, com as mudanças que você fez.").to_string(), warn),
                There::This { .. } => (t("⚠ It goes back to what it is here, without your changes.", "⚠ Volta a ser como está aqui, sem as suas mudanças.").to_string(), warn),
            };
            ui.add(egui::Label::new(RichText::new(what).size(13.5).color(color)).wrap());
        } else {
            let mut by: BTreeMap<(u8, &str), Vec<String>> = BTreeMap::new();
            let packs: BTreeMap<&String, String> = comps.iter().filter_map(|k| Some((*k, p.pack_of(k)?))).collect();
            for k in comps {
                let place = match &plan.had[k] {
                    There::Mine | There::Era(_) | There::This { .. } if packs.contains_key(k) => (1, packs[k].as_str()),
                    There::Original => (0, ""),
                    There::Era(era) => (2, era.as_str()),
                    There::Mine | There::This { .. } => (3, ""),
                    There::Nothing => (4, ""),
                };
                by.entry(place).or_default().push(name(k));
            }
            for ((kind, era), list) in by {
                let n = list.len();
                match kind {
                    0 => part(ui, format!("{} ({n}):", t("In the place of the original ones", "No lugar das originais")), text, list),
                    1 => part(ui, format!("{} {era} ({n}):", t("In the place of the ones of the pack", "No lugar das do pacote")), text, list),
                    2 => part(ui, format!("{} {era} ({n}):", t("In the place of the ones of", "No lugar das de")), text, list),
                    3 => part(ui, format!("{} ({n}):", t("In the place of the ones you changed", "No lugar das que você mudou")), warn, list),
                    _ => {
                        ui.add_space(4.0);
                        ui.label(RichText::new(format!("{}: {n}", t("New in your game", "Novas no seu jogo"))).size(13.5));
                    }
                }
            }
        }
        if !plan.leaves.is_empty() {
            part(ui, t("These leave, for they are of another era:", "Saem estas, que são de outra época:").to_string(), warn, plan.leaves.iter().map(|k| p.name(k)).collect());
        }
        if !plan.off.is_empty() {
            part(ui, t("Turned off with this set:", "Ficam desligadas com este conjunto:").to_string(), text, plan.off.iter().map(name).collect());
        }
        // the rules of the country, and the choices
        let mut take = made.of.3;
        let rules = t("season, transfers, squads, cards and menu", "temporada, transferências, elencos, cartões e menu");
        let had = plan.had.iter().find(|h| !is_comp(h.0)).map(|h| h.1);
        ui.add_space(4.0);
        if let Some(mut on) = plan.nation {
            let label = format!("{} {}", t("Bring the rules of the country in", "Trazer as regras do país em"), c.era(open.set, lang));
            if theme::check(ui, &mut on, false, RichText::new(label).size(14.0)).changed() {
                take.nation = Some(on);
            }
            let pack = plan.had.keys().find(|k| !is_comp(k)).and_then(|k| p.pack_of(k));
            let (now, color) = in_words(had.unwrap_or(&There::Nothing), pack.as_deref(), true, ui, lang);
            let mut job = egui::text::LayoutJob::default();
            for (part, color) in [(format!("{rules}; "), colors(ui).grey), (now, color)] {
                job.append(&part, 0.0, egui::TextFormat::simple(FontId::proportional(12.5), color));
            }
            ui.add(egui::Label::new(job).wrap());
        } else if plan.goes.iter().any(|g| g.1 == Why::Nation) {
            ui.add(egui::Label::new(RichText::new(format!("{}: {rules}.", t("With the rules of the country", "Com as regras do país"))).size(13.5)).wrap());
        }
        if plan.goes.iter().any(|g| g.1 == Why::Listed) {
            ui.label(small(ui, t("The rules of the country in your game stay, with these in its list.", "As regras do país no seu jogo ficam, com estas na lista delas.")));
        }
        if !plan.sources.is_empty() {
            ui.add_space(4.0);
            let label = format!("{} {} ({})", t("Bring too the others clubs come from, as in", "Trazer também as outras de onde vêm clubes, como em"), c.era(open.set, lang), plan.sources.len());
            theme::check(ui, &mut take.sources, false, RichText::new(label).size(14.0));
            names(ui, "the sources", &plan.sources.iter().map(name).collect::<Vec<_>>(), lang);
            if !take.sources {
                ui.label(small(ui, t("Without this, they come from the ones your game has.", "Sem isto, eles vêm das que o seu jogo tem.")));
            }
        }
        if take != made.of.3 {
            *asked = Some(Asked::Take(take));
        }
        // the open database
        if p.db.is_some() && !plan.goes.is_empty() {
            if let Some((asked, here)) = made.here.short {
                let few = match lang {
                    Lang::En => format!("⚠ The leagues of this country ask for {asked} clubs, and your database has {here} of it: the last divisions go short."),
                    Lang::Pt => format!("⚠ As ligas deste país pedem {asked} clubes, e a sua base tem {here} dele: as últimas divisões ficam incompletas."),
                };
                ui.label(RichText::new(few).size(13.5).color(warn));
            }
            if !made.here.sizes.is_empty() {
                let list = made.here.sizes.iter().map(|(name, here, asked)| format!("{name} ({here} → {asked})")).collect();
                part(ui, t("Your database has another number of clubs in these. The game sets it right when the career begins: the best come up from below, or the last ones go down:", "A sua base tem outro número de clubes nestas. O jogo acerta quando a carreira começa: sobem os melhores de baixo, ou descem os últimos:").to_string(), text, list);
            }
            if !made.here.clubs.is_empty() {
                let title = format!("{} ({}):", t("Clubs your database does not have; others take their places", "Clubes que a sua base não tem; outros ficam com as vagas"), made.here.clubs.len());
                part(ui, title, text, made.here.clubs.clone());
            }
        }
        if !plan.goes.is_empty() {
            ui.add_space(6.0);
            if link(ui, t("Choose file by file…", "Escolher arquivo por arquivo…")).clicked() {
                *asked = Some(Asked::Look);
            }
        }
    });
    if ui.data_mut(|d| d.remove_temp::<bool>(Id::new(TO_THE_PLAN))).is_some() {
        card.response.scroll_to_me(Some(Align::TOP));
    }
}
