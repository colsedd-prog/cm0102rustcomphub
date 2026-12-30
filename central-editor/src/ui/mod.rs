//! The window: the list by nation at the left, a page at the centre, what was found below. What the screens ask for goes
//! through the model.

pub mod capture;
mod catalogue;
mod config;
mod country;
mod diagram;
mod entrants;
mod form;
mod home;
mod links;
mod menus;
mod pages;
mod picker;
mod rounds;
mod side;
mod table;
mod theme;
mod wizards;

use crate::hub::json::Json;
use crate::hub::lang::{pick, Lang};
use crate::hub::schema;
use crate::hub::validate::{Finding, Level};
use crate::model::bracket::{bracket, counted};
use crate::model::catalogue::Older;
use crate::model::country::first_season;
use crate::model::dates::by_stages;
use crate::model::exchange;
use crate::model::links::needed;
use crate::model::menus::{changed, laid_out, of_path};
use crate::model::project::{file_name, is_comp, write_file, Project, Status, WORLD};
use crate::model::table::tables;
use crate::model::tree::{tree, Branch};
use capture::Capture;
use config::Config;
use eframe::egui::{self, Align, Id, Key, KeyboardShortcut, Layout, Modifiers, RichText, Ui, Vec2, ViewportCommand};
use form::Form;
use pages::Act;
use picker::Lists;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use theme::{colors, small};

/// How long a place that was asked for stays marked.
const MARKED: Duration = Duration::from_millis(2500);
/// The checks run when the changes stop for this long.
const CALM: Duration = Duration::from_millis(250);
/// How long a message stays, and one of something wrong, which is in a line of its own.
const NOTE: Duration = Duration::from_secs(6);
const WARNED: Duration = Duration::from_secs(20);
/// The widest a page gets.
const WIDEST: f32 = 1240.0;

#[derive(Clone, PartialEq, Debug)]
pub enum Page {
    Home,
    /// A file, by its key, and the tab.
    File(String, &'static str),
    NewCompetition,
    NewNation,
    Import,
    Pack,
    /// What the game makes of the open database.
    Database,
    /// The menus of competitions.
    Menus,
    /// The competitions as they are really played, to be used.
    Catalogue,
}

/// The place to show, how many frames still scroll to it and until when it is marked.
struct Goto {
    path: String,
    scroll: u8,
    until: Instant,
}

/// What waits for an answer about the changes that are not saved.
enum Waiting {
    Close,
    Open(PathBuf),
}

pub struct App {
    project: Project,
    lang: Lang,
    page: Page,
    /// The season the dates are shown in.
    year: i32,
    config: Config,
    capture: Option<Capture>,
    lists: Lists,
    tree: Vec<Branch>,
    findings: Vec<Finding>,
    /// What the lists and the findings were made of.
    listed: Option<(u64, Lang)>,
    checked: Option<(u64, Lang)>,
    changed_at: Instant,
    side: side::Side,
    findings_open: bool,
    goto: Option<Goto>,
    note: Option<(String, bool, Instant)>,
    waiting: Option<Waiting>,
    closing: bool,
    competition: Option<wizards::CompetitionPage>,
    country: country::CountryPage,
    /// What the catalogue has for the nations and the competitions without a file.
    ready: side::Ready,
    import: Option<wizards::ImportPage>,
    /// Why the last file chosen to be imported was not read.
    not_read: Option<String>,
    pack: Option<wizards::PackPage>,
    links: Option<links::LinksPage>,
    menus: menus::MenusPage,
    catalogue: catalogue::CataloguePage,
    /// What came from the catalogue as it was before, by the name of its place, as of a revision of the project.
    older: Option<((u64, Lang), Vec<(String, Older)>)>,
}

fn kind_of(key: &str) -> &'static str {
    match key {
        WORLD => "world",
        k if is_comp(k) => "competition",
        _ => "nation",
    }
}

/// Why a file with an error is left out, and what the game plays then.
fn left_out_tip(lang: Lang) -> &'static str {
    pick(lang, "With these errors a new career leaves this file out and plays the original's, or nothing in the place of a new one. Below, a click on each one goes to its field",
        "Com estes erros a carreira nova deixa este arquivo de fora e joga o original, ou nada no lugar de um novo. Abaixo, um clique em cada um leva ao campo")
}

impl App {
    pub fn new(ctx: &egui::Context, capture: Option<Capture>) -> App {
        theme::install(ctx);
        let config = if capture.is_some() { Config::default() } else { Config::read() };
        let lang = match &capture {
            Some(c) if c.english => Lang::En,
            Some(_) => Lang::Pt,
            None => config.lang(),
        };
        ctx.set_theme(match &capture {
            Some(c) if c.light => egui::ThemePreference::Light,
            Some(_) => egui::ThemePreference::Dark,
            None => config.theme(),
        });
        let folder = match &capture {
            Some(c) => c.folder.clone(),
            None => config::own_folder().or(config.folder.clone()).filter(|f| f.is_dir()),
        };
        let project = folder.as_deref().map_or_else(Project::new, Project::open);
        // the season the careers of this folder start in; without a game, the last one that was shown
        let year = if project.db.is_some() { first_season(&project) } else { config.year };
        App {
            project,
            lang,
            page: Page::Home,
            year,
            config,
            capture,
            lists: Lists::default(),
            tree: Vec::new(),
            findings: Vec::new(),
            listed: None,
            checked: None,
            changed_at: Instant::now(),
            side: side::Side::default(),
            findings_open: false,
            goto: None,
            note: None,
            waiting: None,
            closing: false,
            competition: None,
            country: Default::default(),
            ready: Default::default(),
            import: None,
            not_read: None,
            older: None,
            pack: None,
            links: None,
            menus: Default::default(),
            catalogue: Default::default(),
        }
    }

    fn t(&self, en: &'static str, pt: &'static str) -> &'static str {
        pick(self.lang, en, pt)
    }

    /// A message for a few seconds.
    fn say(&mut self, text: impl Into<String>, error: bool) {
        self.note = Some((text.into(), error, Instant::now()));
    }

    /// The message still to be shown.
    fn said(&self) -> Option<(&str, bool)> {
        self.note.as_ref().filter(|(_, error, at)| at.elapsed() < if *error { WARNED } else { NOTE }).map(|n| (n.0.as_str(), n.1))
    }

    // ------------------------------------------------------------------------------------------------ what is asked

    fn open_file(&mut self, key: &str) {
        if self.project.file(key).is_none() {
            return;
        }
        // the same tab when the other file has it
        let tab = match &self.page {
            Page::File(_, tab) if pages::tabs(kind_of(key)).iter().any(|t| t.id == *tab) => tab,
            _ => pages::tabs(kind_of(key))[0].id,
        };
        self.page = Page::File(key.to_string(), tab);
        self.listed = None;
        self.refresh();
        self.side.reveal(&self.tree, key);
    }

    /// Opens a file at a place; what is of a pack is in the first page. A menu has a page of its own.
    fn go(&mut self, key: &str, path: &str) {
        if let Some((menu, at)) = of_path(key, path) {
            self.page = Page::Menus;
            return self.menus.open(&menu, &at);
        }
        self.open_file(key);
        let Some(file) = self.project.file(key) else {
            self.page = Page::Home;
            return;
        };
        let path = pages::shown(file, path);
        self.page = Page::File(key.to_string(), pages::tab_of(kind_of(key), &path));
        self.goto = Some(Goto { path, scroll: 5, until: Instant::now() + MARKED });
    }

    /// Whether the game leaves a file out as it is, though that does not hold the save.
    fn left_out(&self, key: &str) -> bool {
        self.findings.iter().any(|f| f.file == key && f.level == Level::Error && !self.project.blocks(f))
    }

    /// Opens a game's folder; whether it can be saved to right away. What was changed before there was one goes with it, over
    /// what the folder has of the same files.
    fn open_folder(&mut self, folder: &Path) -> bool {
        let mut p = Project::open(folder);
        let both = if self.project.folder.is_none() { p.take(&self.project) } else { Vec::new() };
        if let Some(e) = &p.db_error {
            let text = format!("{}: {}", self.t("The database could not be read", "Não deu para ler a base"), e[self.lang as usize]);
            self.say(text, true);
        }
        if !both.is_empty() {
            let names = p.some(&both);
            let text = format!("{}: {names}", self.t("The folder had these too, and your changes were added. See them and save", "A pasta já tinha estes, e as suas mudanças foram somadas. Confira e grave"));
            self.say(text, true);
        }
        self.project = p;
        if self.project.db.is_some() {
            self.year = first_season(&self.project);
        }
        (self.listed, self.checked, self.page) = (None, None, Page::Home);
        (self.competition, self.import, self.pack, self.links) = (None, None, None, None);
        (self.not_read, self.older) = (None, None);
        (self.menus, self.catalogue, self.country, self.ready) = Default::default();
        self.lists = Lists::default();
        self.config.folder = self.project.folder.clone();
        self.keep_config();
        both.is_empty()
    }

    /// Asks for the folder to open; whether it is open and can be saved to right away.
    fn ask_folder(&mut self) -> bool {
        let mut dialog = rfd::FileDialog::new().set_title(self.t("The game's folder", "A pasta do jogo"));
        if let Some(f) = self.project.folder.as_ref().or(self.config.folder.as_ref()) {
            dialog = dialog.set_directory(f);
        }
        if let Some(folder) = dialog.pick_folder() {
            if self.project.folder.is_none() || self.project.is_saved() {
                return self.open_folder(&folder);
            }
            self.waiting = Some(Waiting::Open(folder));
        }
        false
    }

    /// A file dialog that starts in the game's folder.
    fn dialog(&self, kinds: &[&str]) -> rfd::FileDialog {
        let dialog = rfd::FileDialog::new().add_filter(self.t("Files of the hub", "Arquivos da central"), kinds);
        match &self.project.folder {
            Some(f) => dialog.set_directory(f),
            None => dialog,
        }
    }

    fn save_as(&mut self, name: &str, json: &Json) {
        let Some(path) = self.dialog(&["json"]).set_file_name(name).save_file() else { return };
        match write_file(&path, &json.text()) {
            Ok(()) => self.say(format!("{}: {}", self.t("Saved", "Gravado"), path.display()), false),
            Err(e) => self.say(e, true),
        }
    }

    fn read_import(&mut self, path: &Path) {
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        match exchange::read(&self.project, path, self.lang) {
            Ok(import) => (self.import, self.not_read) = (Some(wizards::ImportPage { name, import }), None),
            // the one read before is not what was chosen now
            Err(e) => (self.import, self.not_read) = (None, Some(format!("{name}: {e}"))),
        }
    }

    /// Whether everything is in the folder.
    fn save(&mut self) -> bool {
        if self.project.folder.is_none() && !self.ask_folder() {
            return false;
        }
        if self.project.is_saved() {
            return true;
        }
        match self.project.save(self.lang) {
            Ok(names) => {
                let text = if names.len() > 4 { counted(names.len() as i64, self.t("file", "arquivo"), self.t("files", "arquivos")) } else { names.join(", ") };
                self.findings = self.project.findings(self.lang);
                let out: Vec<String> = self.project.files().map(|f| f.0).filter(|k| self.left_out(k)).cloned().collect();
                let mut text = format!("{}: {text}", self.t("Saved in the central folder", "Gravado na pasta central"));
                if !out.is_empty() {
                    text = format!("{text}. {}: {}", self.t("The game leaves out", "O jogo deixa de fora"), self.project.some(&out));
                }
                let error = !out.is_empty();
                self.say(text, error);
                self.listed = None;
                self.checked = None;
                true
            }
            Err(e) => {
                self.findings_open = true;
                self.say(format!("{}: {e}", self.t("Not saved", "Não gravado")), true);
                false
            }
        }
    }

    fn walk(&mut self, back: bool) {
        // the page of a new country has a copy of its own
        if self.page == Page::NewNation {
            return self.country.walk(back);
        }
        let menus = laid_out(&self.project);
        let key = if back { self.project.undo() } else { self.project.redo() };
        if let Some(menu) = changed(&menus, &laid_out(&self.project)) {
            // where it is seen
            self.page = Page::Menus;
            self.menus.open(&menu, &[]);
        } else if let Some(key) = key {
            match self.project.file(&key) {
                // the marks of the list say what was taken back
                _ if self.page == Page::Catalogue => {}
                Some(_) if key == WORLD && self.page == Page::Database => {}
                Some(_) if matches!(&self.page, Page::File(k, _) if *k == key) => {}
                Some(_) => self.open_file(&key),
                None => self.page = Page::Home,
            }
        }
    }

    fn set_year(&mut self, year: i32) {
        if self.year != year {
            (self.year, self.config.year) = (year, year);
            self.keep_config();
        }
    }

    fn keep_config(&mut self) {
        if self.capture.is_none() {
            self.config.write();
        }
    }

    // ------------------------------------------------------------------------------------------------ every frame

    /// The lists of the files in force, and the checks once the changes stop.
    fn refresh(&mut self) {
        let now = (self.project.revision, self.lang);
        if self.listed != Some(now) {
            let same_folder = self.listed.is_some_and(|l| l.1 == self.lang);
            self.listed = Some(now);
            self.project.lang = self.lang;
            self.lists.read(&self.project, self.lang, same_folder);
            self.tree = tree(&self.project, self.lang);
            let was = self.links.take();
            self.links = needed(&self.project).then(|| links::LinksPage::read(self, was));
            self.changed_at = Instant::now();
        }
        let calm = self.checked.is_none() || self.capture.is_some() || self.changed_at.elapsed() > CALM;
        if self.checked != Some(now) && calm {
            self.checked = Some(now);
            self.findings = self.project.findings(self.lang);
        }
    }

    fn keys(&mut self, ctx: &egui::Context) {
        let pressed = |modifiers: Modifiers, key: Key| ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(modifiers, key)));
        if pressed(Modifiers::COMMAND, Key::S) {
            self.save();
        }
        if pressed(Modifiers::COMMAND, Key::O) {
            self.ask_folder();
        }
        if pressed(Modifiers::COMMAND, Key::F) {
            self.side.focus = true;
        }
        // a text field has its own undo
        if !ctx.wants_keyboard_input() || ctx.memory(|m| [menus::TREE, side::LIST].iter().any(|list| m.has_focus(Id::new(*list)))) {
            if pressed(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || pressed(Modifiers::COMMAND, Key::Y) {
                self.walk(false);
            } else if pressed(Modifiers::COMMAND, Key::Z) {
                self.walk(true);
            }
        }
    }

    fn top(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let t = |en, pt| pick(lang, en, pt);
        ui.horizontal_centered(|ui| {
            let home = ui.add(egui::Button::new(theme::title(t("Competition Hub", "Central de Competições"), 18.0)).frame(false)).on_hover_cursor(egui::CursorIcon::PointingHand);
            if home.on_hover_text(t("The first page", "A primeira página")).clicked() {
                self.page = Page::Home;
            }
            ui.add_space(8.0);
            let folder = self.project.folder.as_ref().map_or(t("Open the game's folder", "Abrir a pasta do jogo").to_string(), |f| {
                let name = f.file_name().unwrap_or(f.as_os_str()).to_string_lossy();
                let up = f.parent().and_then(Path::file_name).map(|n| format!("{}\\", n.to_string_lossy())).unwrap_or_default();
                format!("{up}{name}")
            });
            let tip = self.project.folder.as_ref().map(|f| f.display().to_string()).unwrap_or_default();
            if ui.add(egui::Button::new(folder).truncate().min_size(Vec2::new(120.0, 30.0))).on_hover_text(format!("{} (Ctrl+O)\n{tip}", t("Open another folder", "Abrir outra pasta"))).clicked() {
                self.ask_folder();
            }
            ui.add_space(4.0);
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let line = colors(ui).line;
                for (back, symbol, tip, can) in [
                    (true, "⟲", t("Undo (Ctrl+Z)", "Desfazer (Ctrl+Z)"), self.can_walk(true)),
                    (false, "⟳", t("Redo (Ctrl+Y)", "Refazer (Ctrl+Y)"), self.can_walk(false)),
                ] {
                    if theme::mini(ui, symbol, tip, 30.0, (!can).then_some(line)).clicked() && can {
                        self.walk(back);
                    }
                }
            });
            ui.add_space(4.0);
            let mut page = None;
            ui.menu_button(format!("➕ {}", t("New", "Novo")), |ui| {
                ui.set_min_width(210.0);
                for (text, to) in [(t("Competition", "Competição"), Page::NewCompetition), (t("Playable nation", "País jogável"), Page::NewNation), (t("Pack", "Pacote"), Page::Pack)] {
                    if ui.button(text).clicked() {
                        page = Some(to);
                        ui.close_menu();
                    }
                }
            });
            if ui.button(t("Import", "Importar")).clicked() {
                page = Some(Page::Import);
            }
            if let Some(page) = page {
                self.start(page);
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                // the list of the ones turned off has no file of its own to count
                let n = self.project.unsaved().len().max(!self.project.is_saved() as usize);
                let text = if n > 0 { format!("{} ({n})", t("Save", "Gravar")) } else { t("Save", "Gravar").to_string() };
                let saved = self.project.is_saved();
                if theme::primary(ui, text, !saved).on_hover_text(if saved { t("Nothing to save", "Nada para gravar") } else { "Ctrl+S" }).clicked() {
                    self.save();
                }
                ui.add_space(6.0);
                let dark = ui.visuals().dark_mode;
                if theme::mini(ui, if dark { "☀" } else { "🌙" }, if dark { t("Light", "Claro") } else { t("Dark", "Escuro") }, 30.0, None).clicked() {
                    ui.ctx().set_theme(if dark { egui::ThemePreference::Light } else { egui::ThemePreference::Dark });
                    self.config.dark = Some(!dark);
                    self.keep_config();
                }
                let mut lang = self.lang;
                if ui.allocate_ui_with_layout(Vec2::new(76.0, 30.0), Layout::left_to_right(Align::Center), |ui| theme::choice(ui, &mut lang, &[(Lang::Pt, "PT"), (Lang::En, "EN")])).inner {
                    self.lang = lang;
                    self.config.english = Some(lang == Lang::En);
                    self.keep_config();
                }
            });
        });
    }

    /// Opens the page of something new.
    fn start(&mut self, page: Page) {
        let from = match &self.page {
            Page::File(k, _) if kind_of(k) == "competition" => Some(k.clone()),
            _ => None,
        };
        match page {
            Page::NewCompetition => self.competition = Some(wizards::CompetitionPage::start(self, from.as_deref(), None, None)),
            Page::Pack => self.pack = Some(wizards::PackPage::start(self)),
            // the one that was being made is still there
            Page::NewNation => if !self.country.is_open(&self.project) {
                self.country = Default::default();
            },
            _ => {}
        }
        self.page = page;
    }

    /// What was found, always in sight; a click goes to the field.
    fn found(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let t = |en, pt| pick(lang, en, pt);
        let holding = self.findings.iter().filter(|f| self.project.blocks(f)).count();
        // a file that could not be read is out too, whatever is right with the others
        let unread = self.project.unread.len();
        let errors = self.findings.iter().filter(|f| f.level == Level::Error).count() + unread;
        let warnings = self.findings.len() + unread - errors;
        ui.horizontal(|ui| {
            let c = colors(ui);
            if errors + warnings == 0 {
                ui.label(RichText::new(format!("✔ {}", t("Nothing wrong with the edited and new files", "Nada errado nos arquivos editados e novos"))).size(13.5).color(c.green));
            } else {
                let symbol = if self.findings_open { "▾" } else { "▸" };
                let head = ui.add(egui::Button::new(RichText::new(symbol).color(c.grey)).frame(false));
                let mut texts = Vec::new();
                if errors > 0 {
                    let text = counted(errors as i64, t("error", "erro"), t("errors", "erros"));
                    let out: BTreeSet<&str> = self.findings.iter().filter(|f| f.level == Level::Error && !self.project.blocks(f)).map(|f| f.file.as_str()).collect();
                    let files = counted((out.len() + unread) as i64, t("file", "arquivo"), t("files", "arquivos"));
                    let text = if holding > 0 { format!("{text}, {} {}", holding, if holding == 1 { t("holds the saving", "impede a gravação") } else { t("hold the saving", "impedem a gravação") }) } else { text };
                    let text = if out.len() + unread == 0 { text } else { format!("{text}; {} {files} {}", t("the game leaves", "o jogo deixa"), t("out", "de fora")) };
                    texts.push(ui.add(egui::Label::new(RichText::new(text).size(13.5).color(c.red)).sense(egui::Sense::click())));
                }
                if warnings > 0 {
                    texts.push(ui.add(egui::Label::new(RichText::new(format!("⚠ {}", counted(warnings as i64, t("warning", "aviso"), t("warnings", "avisos")))).size(13.5).color(c.yellow)).sense(egui::Sense::click())));
                }
                if head.clicked() || texts.iter().any(|r| r.clicked()) {
                    self.findings_open = !self.findings_open;
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some((text, false)) = self.said() {
                    ui.add(egui::Label::new(RichText::new(text).size(13.5).color(c.green)).truncate());
                }
            });
        });
        if let Some((text, true)) = self.said() {
            ui.label(RichText::new(text).size(13.5).color(colors(ui).red));
        }
        if !self.findings_open || errors + warnings == 0 {
            return;
        }
        let mut go = None;
        egui::ScrollArea::vertical().id_salt("found").min_scrolled_height(190.0).max_height(190.0).auto_shrink([false, true]).show_rows(ui, 24.0, errors + warnings, |ui, rows| {
            for i in rows {
                let Some(f) = i.checked_sub(unread).map(|i| &self.findings[i]) else {
                    let (name, why) = &self.project.unread[i];
                    ui.horizontal(|ui| {
                        let c = colors(ui);
                        ui.set_height(24.0);
                        ui.label(RichText::new("⚠").color(c.red));
                        ui.label(RichText::new(name).size(13.5).color(c.text));
                        ui.add(egui::Label::new(RichText::new(&why[lang as usize]).size(13.5).color(c.text)).truncate());
                    });
                    continue;
                };
                let r = ui.scope_builder(egui::UiBuilder::new().sense(egui::Sense::click()), |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let c = colors(ui);
                        ui.set_height(24.0);
                        ui.label(RichText::new("⚠").color(if f.level == Level::Error { c.red } else { c.yellow }));
                        ui.label(RichText::new(self.project.name(&f.file)).size(13.5).color(c.text));
                        let place = self.project.file(&f.file).map(|file| schema::place(file, &f.path, lang)).unwrap_or_default();
                        // some messages begin with the place
                        let message = f.message.strip_prefix(&place).and_then(|m| m.strip_prefix(": ")).filter(|_| !place.is_empty()).unwrap_or(&f.message);
                        ui.add(egui::Label::new(small(ui, place.as_str())).truncate());
                        ui.add(egui::Label::new(RichText::new(message).size(13.5).color(c.text)).truncate());
                    });
                }).response.on_hover_cursor(egui::CursorIcon::PointingHand);
                if r.has_focus() {
                    ui.painter().rect_stroke(r.rect, 6.0, egui::Stroke::new(1.2_f32, colors(ui).green), egui::StrokeKind::Inside);
                }
                if r.clicked() {
                    go = Some((f.file.clone(), f.path.clone()));
                }
            }
        });
        if let Some((file, path)) = go {
            self.go(&file, &path);
        }
    }

    fn centre(&mut self, ui: &mut Ui) {
        match self.page.clone() {
            // a menu has a page of its own
            Page::File(key, tab) if of_path(&key, tab).is_some() => self.go(&key, tab),
            Page::File(key, tab) => return self.file(ui, &key, tab),
            _ => {}
        }
        if self.page == Page::Menus {
            return menus::page(self, ui);
        }
        if self.page == Page::Catalogue {
            return catalogue::page(self, ui);
        }
        let mut area = egui::ScrollArea::vertical().id_salt(format!("{:?}", self.page)).auto_shrink([false, false]);
        if let Some(y) = self.capture.as_ref().and_then(|c| c.scroll) {
            area = area.vertical_scroll_offset(y);
        }
        area.show(ui, |ui| {
            ui.set_max_width(ui.available_width().min(WIDEST));
            match self.page {
                Page::NewCompetition => wizards::competition(self, ui),
                Page::NewNation => country::page(self, ui),
                Page::Import => wizards::import(self, ui),
                Page::Pack => wizards::pack(self, ui),
                Page::Database => links::page(self, ui),
                _ => match home::page(self, ui) {
                    Some(home::Asked::Folder) => _ = self.ask_folder(),
                    Some(home::Asked::Page(p)) => self.start(p),
                    Some(home::Asked::File(k)) => self.open_file(&k),
                    Some(home::Asked::Mine) => self.side.show_mine(),
                    Some(home::Asked::Renew(i)) => self.renew(i),
                    None => {}
                },
            }
            ui.add_space(20.0);
        });
    }

    fn file(&mut self, ui: &mut Ui, key: &str, tab: &'static str) {
        let lang = self.lang;
        let t = |en, pt| pick(lang, en, pt);
        let (p, kind) = (&self.project, kind_of(key));
        let (Some(file), Some(entry)) = (p.file(key), p.entry(key)) else {
            self.page = Page::Home;
            return;
        };
        self.goto = self.goto.take().filter(|g| g.until > Instant::now());
        let made = bracket(file, &|id: &str| p.name(id), lang);
        let mut form = Form {
            p, key, file, kind, lang,
            lists: &self.lists,
            findings: self.findings.iter().filter(|f| f.file == key).collect(),
            bracket: &made,
            goto: self.goto.as_ref().map(|g| (g.path.as_str(), g.scroll > 0)),
            place: Default::default(),
            year: self.year,
            edits: Vec::new(), resets: Vec::new(), files: Vec::new(), open: None, show: None, message: None, folder: false,
        };
        let (mut act, mut to, mut year) = (None, tab, self.year);

        // the heading
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.scope(|ui| {
                ui.set_max_width(ui.available_width() - 180.0);
                ui.add(egui::Label::new(theme::title(p.name(key), 24.0)).truncate());
            });
            let status = entry.status();
            let text = match status {
                Status::Original if p.is_fitted(key) => t("adjusted to this database", "ajustado a esta base"),
                Status::Original => t("original", "original"),
                Status::Edited => t("edited", "editado"),
                Status::New => t("new", "novo"),
                Status::Packed => t("from a pack", "do pacote"),
            };
            let color = side::color_of(ui, status);
            theme::pill(ui, text, color);
            if p.is_off(key) {
                theme::pill(ui, t("off", "desligada"), colors(ui).red);
            }
            if self.left_out(key) {
                theme::pill(ui, t("the game leaves it out", "o jogo deixa de fora"), colors(ui).red).on_hover_text(left_out_tip(lang));
            }
        });
        let of = match (kind, file.at("identity.nation").str()) {
            ("nation", _) => t("Nation", "País").to_string(),
            ("world", _) => t("Cards in the matches between nations, and options for every file", "Cartões nos jogos entre países e opções para todos os arquivos").to_string(),
            (_, Some(n)) => p.name(&format!("nation:{n}")),
            _ => crate::model::tree::word(schema::words::CONFEDERATIONS, file.at("identity.confederation").str().unwrap_or(""), lang).to_string(),
        };
        let what = crate::model::tree::word(schema::words::TYPES, file.at("class.type").str().unwrap_or(""), lang);
        let parts: Vec<&str> = [of.as_str(), what, key.trim_start_matches("nation:")].into_iter().filter(|s| !s.is_empty()).collect();
        ui.label(small(ui, parts.join(" · ")).size(13.5));
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            for x in pages::tabs(kind) {
                let c = colors(ui);
                let on = x.id == tab;
                let worst = form.findings.iter().filter(|f| pages::tab_of(kind, &f.path) == x.id).map(|f| f.level).min_by_key(|l| *l != Level::Error);
                // (the lines of the table are of the page beside)
                let of_the_table = |v: &Json| table::without(v);
                let changed = entry.base().is_some() && x.members.iter().map(|m| (form.at(m), *m == "table")).any(|(at, table)| at.changed() && (!table || at.o.map(of_the_table) != Some(of_the_table(at.v))));
                let empty = match x.id {
                    "identity" => false,
                    "calendar" if by_stages(file) => false,
                    "screen" => tables(file, &made, self.year, lang).is_empty(),
                    _ => !x.members.is_empty() && x.members.iter().all(|m| file.get(m).is_null() || file.get(m) == &Json::Arr(Vec::new())),
                };
                let color = match () {
                    _ if on => ui.visuals().selection.stroke.color,
                    _ if empty => c.grey,
                    _ => c.text,
                };
                let mut text = egui::text::LayoutJob::default();
                let mut add = |s: &str, color| text.append(s, 0.0, egui::TextFormat::simple(egui::FontId::proportional(14.5), color));
                match worst {
                    Some(Level::Error) => add("⚠ ", c.red),
                    Some(_) => add("⚠ ", c.yellow),
                    None => {}
                }
                add(pick(lang, x.name.0, x.name.1), color);
                if changed {
                    add(" ●", if on { color } else { c.edited });
                }
                if ui.add(egui::Button::new(text).fill(if on { c.chosen } else { c.button }).min_size(Vec2::new(0.0, 30.0))).clicked() {
                    to = x.id;
                }
            }
        });
        ui.add_space(6.0);
        let mut area = egui::ScrollArea::vertical().id_salt((key, tab)).auto_shrink([false, false]);
        if let Some(y) = self.capture.as_ref().and_then(|c| c.scroll) {
            area = area.vertical_scroll_offset(y);
        }
        area.show(ui, |ui| {
            ui.set_max_width(ui.available_width().min(WIDEST));
            act = pages::show(&mut form, ui, tab, &mut year);
            if let Some(place) = form.place.take() {
                // of one taller than the page, the start
                ui.scroll_to_rect(place, Some(if place.height() > ui.clip_rect().height() { Align::Min } else { Align::Center }));
            }
            ui.add_space(20.0);
        });

        // what was asked, in the order it can be done
        let Form { edits, resets, files, open, show, message, folder, .. } = form;
        self.set_year(year);
        if to != tab {
            self.page = Page::File(key.to_string(), to);
        }
        if let Some(g) = &mut self.goto {
            g.scroll = g.scroll.saturating_sub(1);
            ui.ctx().request_repaint();
        }
        if !edits.is_empty() || !resets.is_empty() || !files.is_empty() {
            self.goto = None;
        }
        let mut said = self.project.edit(key, &edits);
        for path in &resets {
            said = self.project.reset(key, path).or(said);
        }
        if let Some(said) = said {
            self.say(said, false);
        }
        if !files.is_empty() {
            self.project.change(files.into_iter().map(|(k, f)| (k, Some(f))).collect(), None, "");
        }
        if let Some(m) = message {
            self.say(m, true);
        }
        match act {
            Some(Act::Turn(on)) => self.project.turn(key, on),
            Some(Act::Restore) => {
                if let Some(said) = self.project.restore(key) {
                    self.say(said, false);
                }
            }
            Some(Act::Delete) => {
                self.project.change(vec![(key.to_string(), None)], None, "");
                self.say(self.t("Taken out; undo brings it back", "Tirado; desfazer traz de volta"), false);
                self.page = Page::Home;
            }
            Some(Act::Export) => {
                if let Some(json) = exchange::export(&self.project, key) {
                    self.save_as(&file_name(key), &json);
                }
            }
            None => {}
        }
        if folder {
            self.ask_folder();
            return;
        }
        if let Some(path) = show {
            self.go(key, &path);
        }
        if let Some(k) = open {
            self.open_file(&k);
        }
    }

    fn can_walk(&self, back: bool) -> bool {
        match (self.page == Page::NewNation, back) {
            (true, _) => self.country.can_walk(back),
            (_, true) => self.project.can_undo(),
            _ => self.project.can_redo(),
        }
    }

    /// The question about the changes that are not saved.
    fn question(&mut self, ctx: &egui::Context) {
        // a new country that is not in the game yet is shown once before the window closes
        if ctx.input(|i| i.viewport().close_requested()) && !self.closing && self.capture.is_none() && self.country.left_behind(&self.project) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.page = Page::NewNation;
            self.say(self.t("This country is not in your game yet: use it, or close again to leave it", "Este país ainda não está no seu jogo: use-o, ou feche de novo para deixá-lo").to_string(), true);
            return;
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.closing && self.capture.is_none() && !self.project.is_saved() {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.waiting = Some(Waiting::Close);
        }
        let Some(waiting) = self.waiting.take() else { return };
        let lang = self.lang;
        let t = |en, pt| pick(lang, en, pt);
        // save first or not; `stay` gives up
        let (mut answer, mut stay) = (None, false);
        let modal = egui::Modal::new(Id::new("unsaved")).show(ctx, |ui| {
            ui.set_width(420.0);
            ui.label(theme::title(t("There are changes that are not saved", "Há mudanças que não foram gravadas"), 18.0));
            let names: Vec<String> = self.project.unsaved().into_iter().take(6).map(|k| self.project.name(k)).collect();
            ui.label(small(ui, names.join(", ")));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if theme::primary(ui, t("Save", "Gravar"), true).clicked() {
                    answer = Some(true);
                }
                if ui.button(t("Go on without saving", "Seguir sem gravar")).clicked() {
                    answer = Some(false);
                }
                stay = ui.button(t("Cancel", "Cancelar")).clicked();
            });
        });
        stay |= modal.should_close();
        match answer {
            Some(save) => {
                if save && !self.save() {
                    return;
                }
                match waiting {
                    Waiting::Open(folder) => _ = self.open_folder(&folder),
                    Waiting::Close => {
                        self.closing = true;
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                }
            }
            None if stay => {}
            None => self.waiting = Some(waiting),
        }
    }

    /// Brings what came from an older catalogue up to date.
    fn renew(&mut self, at: usize) {
        let older = self.older.take().and_then(|(_, mut all)| (at < all.len()).then(|| all.swap_remove(at).1));
        let Some((older, c)) = older.zip(self.catalogue.list_mut()) else { return };
        match c.renew(&mut self.project, &older, self.lang) {
            Ok(n) => self.say(format!("{}: {}. {}", self.t("Brought up to date", "Atualizado"), counted(n as i64, self.t("file", "arquivo"), self.t("files", "arquivos")), self.t("Save to play; undo takes it back", "Grave para jogar; desfazer volta atrás")), false),
            Err(e) => self.say(e, true),
        }
    }

    /// The names of the countries in the two languages, and what is of an older catalogue, once there is one.
    fn learn(&mut self) {
        let of = (self.project.revision, self.lang);
        let Some(c) = self.catalogue.list_mut() else { return };
        if self.project.nations.is_empty() {
            self.project.nations = c.nation_names();
            if !self.project.nations.is_empty() {
                self.listed = None;
            }
        }
        if self.page == Page::Home && self.older.as_ref().is_none_or(|o| o.0 != of) {
            let all = c.older(&self.project).into_iter().map(|o| (c.places[c.sets[o.set].place].name[self.lang as usize].clone(), o)).collect();
            self.older = Some((of, all));
        }
    }

    /// The page a capture asks for.
    fn capture_page(&mut self, page: &str) {
        self.goto = None;
        match page {
            "home" => self.page = Page::Home,
            // (with a search in the list at the left: "home=mexico")
            _ if page.starts_with("home=") => {
                self.page = Page::Home;
                self.refresh();
                let title = self.side.look_for(&page["home=".len()..], &self.tree);
                self.side.focus = title;
            }
            "new-competition" => self.start(Page::NewCompetition),
            "pack" => self.start(Page::Pack),
            // (of a country: "new-competition=eng")
            _ if page.starts_with("new-competition=") => {
                self.competition = Some(wizards::CompetitionPage::of_nation(self, &page["new-competition=".len()..]));
                self.page = Page::NewCompetition;
            }
            _ if page.starts_with("catalogue") => {
                self.page = Page::Catalogue;
                let mut catalogue = catalogue::CataloguePage::default();
                catalogue.go(self, page.split_once('=').map_or("", |x| x.1));
                self.catalogue = catalogue;
            }
            _ if page.starts_with("menus") => {
                self.page = Page::Menus;
                self.menus.open(page.split_once('=').map_or("main", |x| x.1), &[]);
            }
            _ if page.starts_with("database") => {
                self.page = Page::Database;
                if let Some((links, (_, text))) = self.links.as_mut().zip(page.split_once('=')) {
                    links.look_for(text);
                }
            }
            _ if page.starts_with("new-nation") => {
                self.start(Page::NewNation);
                let name = page.split_once('=').map_or("", |x| x.1);
                let (name, more) = name.split_once('/').unwrap_or((name, ""));
                if let Some(id) = self.project.db.as_ref().and_then(|db| db.nation(name)).map(|n| n.id) {
                    self.country = country::CountryPage::start(id);
                    self.country.show(more);
                }
            }
            _ if page.starts_with("import") => {
                self.page = Page::Import;
                if let Some((_, path)) = page.split_once('=') {
                    self.read_import(Path::new(path));
                }
            }
            _ => {
                if let Some((key, path)) = page.split_once('@') {
                    self.go(key, path);
                    if let Some(g) = &mut self.goto {
                        g.until += Duration::from_secs(20);
                    }
                    return;
                }
                let (key, tab) = page.rsplit_once(':').filter(|x| x.0 != "nation").unwrap_or((page, "identity"));
                self.open_file(key);
                if let Some(x) = pages::tabs(kind_of(key)).iter().find(|x| x.id == tab) {
                    self.page = Page::File(key.to_string(), x.id);
                }
            }
        }
    }
}

impl eframe::App for App {
    fn raw_input_hook(&mut self, _: &egui::Context, raw: &mut egui::RawInput) {
        if let Some(c) = &mut self.capture {
            c.input(raw);
        }
    }

    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.refresh();
        if let Some(page) = self.capture.as_mut().and_then(Capture::page) {
            self.capture_page(&page);
        }
        self.keys(ctx);
        let frame = |ctx: &egui::Context, x: i8, y: i8| egui::Frame::new().fill(ctx.style().visuals.panel_fill).inner_margin(egui::Margin::symmetric(x, y));
        egui::TopBottomPanel::top("top").exact_height(52.0).frame(frame(ctx, 16, 8)).show(ctx, |ui| self.top(ui));
        egui::TopBottomPanel::bottom("found").frame(frame(ctx, 16, 6)).show(ctx, |ui| self.found(ui));
        egui::SidePanel::left("nations").default_width(340.0).width_range(270.0..=520.0).frame(frame(ctx, 12, 4)).show(ctx, |ui| {
            let now = match &self.page {
                Page::File(k, _) => Some(k.clone()),
                _ => None,
            };
            let mut catalogue = std::mem::take(&mut self.catalogue);
            catalogue.look(self);
            self.ready.look(&self.project, catalogue.list_mut(), &self.side, &self.tree, self.lang);
            self.catalogue = catalogue;
            self.learn();
            let out: BTreeSet<String> = self.findings.iter().map(|f| &f.file).filter(|k| self.left_out(k)).cloned().collect();
            match self.side.show(ui, &self.tree, now.as_deref(), &self.page, &self.ready, &out, self.lang) {
                Some(side::Asked::Find(text)) => {
                    self.catalogue.go_to_search(&text);
                    self.page = Page::Catalogue;
                }
                Some(side::Asked::Open(k)) => self.open_file(&k),
                Some(side::Asked::Page(page)) => self.page = page,
                Some(side::Asked::Turn(k, on)) => self.project.turn(&k, on),
                Some(side::Asked::NewNation(id)) => {
                    self.country = country::CountryPage::start(id);
                    self.page = Page::NewNation;
                }
                Some(side::Asked::NewCompetition(id, nation)) => {
                    self.competition = Some(wizards::CompetitionPage::start(self, None, Some(id), nation));
                    self.page = Page::NewCompetition;
                }
                None => {}
            }
        });
        egui::CentralPanel::default().frame(frame(ctx, 16, 4)).show(ctx, |ui| self.centre(ui));
        self.question(ctx);
        self.refresh();
        if self.checked != self.listed {
            ctx.request_repaint_after(CALM);
        }
        if self.said().is_some() {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
        if let Some(c) = &mut self.capture {
            c.step(ctx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::project::tests::Folder;
    use crate::model::wizard::tests::with_database;

    /// A frame of the page at the centre, in the smallest window: how much wider than its place the page is, and what
    /// was drawn.
    fn frame(ctx: &egui::Context, app: &mut App) -> (f32, Vec<egui::epaint::ClippedShape>) {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(660.0, 540.0));
        let mut over = 0.0;
        let out = ctx.run(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ctx| {
            app.refresh();
            egui::CentralPanel::default().frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 4))).show(ctx, |ui| {
                let width = ui.available_width();
                app.centre(ui);
                over = ui.min_rect().width() - width;
            });
        });
        (over, out.shapes)
    }

    /// The colour of the warnings is only of the warnings: each place that uses it has their sign.
    #[test]
    fn yellow_is_a_warning() {
        let mut others = Vec::new();
        for at in std::fs::read_dir("src/ui").unwrap().flatten().map(|e| e.path()).filter(|p| !p.ends_with("theme.rs")) {
            let text = std::fs::read_to_string(&at).unwrap();
            others.extend(text.lines().filter(|l| l.contains(concat!(".", "yellow")) && !l.contains('⚠')).map(|l| format!("{}: {}", at.display(), l.trim())));
        }
        assert!(others.is_empty(), "{others:#?}");
    }

    /// With only a pack in the folder nothing is of the player's: not in the list, nor in the page of a new pack; and an import that
    /// cannot be read leaves no other one in its place.
    #[test]
    fn a_folder_with_only_a_pack() {
        let folder = Folder::new("ui_pack");
        with_database(&folder);
        std::fs::create_dir_all(folder.0.join("central")).unwrap();
        std::fs::write(folder.0.join("central/pack.json"), r#"{"format": "cm0102-central", "version": 2, "kind": "pack", "id": "p", "label": "Mine", "inactive": ["bra_reg_rio"],
            "files": [{"format": "cm0102-central", "kind": "competition", "id": "eng_prm", "rules": {"bench": 9}}]}"#).unwrap();
        let mut capture = Capture::default();
        capture.folder = Some(folder.0.clone());
        let mut app = App::new(&egui::Context::default(), Some(capture));
        app.refresh();
        let mine = |app: &App| app.tree.iter().flat_map(|b| b.rows.iter().map(|r| r.status).chain([b.status])).filter(|s| matches!(s, Some(Status::Edited | Status::New))).count();
        assert_eq!((mine(&app), wizards::PackPage::start(&app).keys.len(), app.project.pack_of("eng_prm").as_deref()), (0, 0, Some("Mine")));
        app.project.edit("eng_prm", &[crate::model::project::tests::set("rules.subs", 5i64)]);
        app.refresh();
        assert_eq!((mine(&app), wizards::PackPage::start(&app).keys.len()), (1, 1));
        let (good, bad) = (folder.0.join("good.json"), folder.0.join("bad.json"));
        std::fs::write(&good, r#"{"format": "cm0102-central", "version": 2, "kind": "competition", "id": "eng_prm", "rules": {"bench": 8}}"#).unwrap();
        std::fs::write(&bad, "{").unwrap();
        app.read_import(&good);
        assert!(app.import.is_some());
        app.read_import(&bad);
        assert!(app.import.is_none() && app.not_read.as_ref().is_some_and(|e| e.starts_with("bad.json")));
    }

    /// The keys walk the list at the left: down from the search, a country opened and closed, a file opened.
    #[test]
    fn the_list_with_the_keys() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx, Some(Capture::default()));
        app.lang = Lang::En;
        app.side.focus = true;
        let asked = std::cell::RefCell::new(None);
        let key = |app: &mut App, key: Option<Key>| {
            let events = key.map(|key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }).into_iter().collect();
            _ = ctx.run(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(340.0, 700.0))), events, ..Default::default() }, |ctx| {
                app.refresh();
                egui::CentralPanel::default().show(ctx, |ui| {
                    let got = app.side.show(ui, &app.tree, None, &Page::Home, &app.ready, &BTreeSet::new(), Lang::En);
                    if got.is_some() {
                        *asked.borrow_mut() = got;
                    }
                });
            });
        };
        key(&mut app, None);
        key(&mut app, None);
        // from the search to the first line, FIFA; open, its first competition, and that one asked for
        for k in [Key::ArrowDown, Key::ArrowRight, Key::ArrowDown, Key::Enter] {
            key(&mut app, Some(k));
        }
        let first = app.tree[0].rows[0].key.clone();
        assert!(matches!(asked.take(), Some(side::Asked::Open(k)) if Some(&k) == first.as_ref()));
        // left goes to the branch and closes it: the next line down is the next branch
        for k in [Key::ArrowLeft, Key::ArrowLeft, Key::ArrowDown, Key::ArrowRight, Key::ArrowDown, Key::Enter] {
            key(&mut app, Some(k));
        }
        let second = app.tree[1].rows[0].key.clone();
        assert!(matches!(asked.take(), Some(side::Asked::Open(k)) if Some(&k) == second.as_ref()));
    }

    /// The season chosen is the one kept, and what is changed before a folder that has the same file is not saved at once.
    #[test]
    fn the_season_and_the_folder() {
        let folder = Folder::new("ui_folder");
        std::fs::create_dir_all(folder.0.join("central")).unwrap();
        std::fs::write(folder.0.join("central/eng_prm.json"), r#"{"format": "cm0102-central", "kind": "competition", "id": "eng_prm", "rules": {"bench": 9}}"#).unwrap();
        let mut app = App::new(&egui::Context::default(), Some(Capture::default()));
        app.set_year(2026);
        assert_eq!((app.year, app.config.year), (2026, 2026));
        app.project.edit("eng_prm", &[crate::model::project::tests::set("rules.subs", 5i64)]);
        assert!(!app.open_folder(&folder.0) && app.said().is_some_and(|n| n.1 && n.0.contains("English Premier Division")));
        assert!(app.save() && app.project.is_saved() && folder.read("eng_prm.json").contains("9"));
    }

    /// A menu laid out with the mouse and with the keys: started in groups, a row dragged into a submenu and out of the tree, a
    /// new submenu named, a row moved, and all of it undone.
    #[test]
    fn a_menu_laid_out() {
        use crate::model::menus::{texts, tree};
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx, Some(Capture::default()));
        ctx.all_styles_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
        app.lang = Lang::En;
        app.go("nation:sco", "menu");
        assert_eq!(app.page, Page::Menus);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(1000.0, 900.0));
        let run = |app: &mut App, events: Vec<egui::Event>| {
            ctx.run(egui::RawInput { screen_rect: Some(screen), events, ..Default::default() }, |ctx| {
                app.refresh();
                app.keys(ctx);
                egui::CentralPanel::default().show(ctx, |ui| app.centre(ui));
            }).shapes
        };
        // the last place a text is drawn at: the list is after the game's menu
        let place = |app: &mut App, text: &str| {
            let shapes = (0..3).map(|_| run(app, Vec::new())).last().unwrap();
            let at = |s: &egui::epaint::ClippedShape| if let egui::Shape::Text(t) = &s.shape { (t.galley.text() == text).then(|| t.pos + Vec2::new(4.0, 6.0)) } else { None };
            shapes.iter().rev().find_map(at).unwrap_or_else(|| panic!("no {text}"))
        };
        let press = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        let drag = |app: &mut App, from: egui::Pos2, to: egui::Pos2| {
            run(app, vec![egui::Event::PointerMoved(from)]);
            run(app, vec![press(from, true)]);
            for i in 1..=4 {
                run(app, vec![egui::Event::PointerMoved(from + (to - from) * (i as f32 / 4.0))]);
            }
            run(app, vec![press(to, false)]);
            run(app, Vec::new());
        };
        let key = |app: &mut App, key: Key, modifiers: Modifiers| {
            run(app, vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }]);
            run(app, Vec::new());
        };
        fn line(tree: &[Json]) -> String {
            let name = |r: &Json| texts(r).into_iter().rfind(|t| !t.is_empty()).unwrap_or_default();
            tree.iter().map(|r| r.str().map_or_else(|| format!("{}[{}]", name(r), line(r.get("items").arr())), str::to_string)).collect::<Vec<_>>().join(" ")
        }
        let is = |app: &App, text: &str| assert_eq!(line(tree(&app.project, "nation:sco")), text);
        // a row chosen, with a click or with the keys, is lit in the game's menu, in its row
        let lit = |app: &mut App| {
            let shapes = (0..2).map(|_| run(app, Vec::new())).last().unwrap();
            let of = |s: &egui::epaint::ClippedShape| if let egui::Shape::Rect(r) = &s.shape { (r.fill == egui::Color32::from_rgb(255, 255, 0)).then_some(r.rect) } else { None };
            let rect = shapes.iter().find_map(of).expect("nothing is lit");
            shapes.iter().find_map(|s| if let egui::Shape::Text(t) = &s.shape { rect.contains(t.pos + Vec2::new(4.0, 6.0)).then(|| t.galley.text().to_string()) } else { None })
        };
        let last = place(&mut app, "Scottish League Challenge Cup");
        drag(&mut app, last, last);
        assert_eq!(lit(&mut app).as_deref(), Some("Scottish League Challenge Cup"));
        key(&mut app, Key::ArrowUp, Modifiers::NONE);
        assert_eq!(lit(&mut app).as_deref(), Some("Scottish League Cup"));
        let start = place(&mut app, "Start in groups");
        drag(&mut app, start, start);
        is(&app, "sco_prm sco_first sco_second sco_third - Cups[sco_fa_cup sco_lge_cup sco_chal_cup]");
        // onto the middle of the submenu
        let (from, to) = (place(&mut app, "Scottish Third Division"), place(&mut app, "Cups"));
        drag(&mut app, from, to);
        is(&app, "sco_prm sco_first sco_second - Cups[sco_fa_cup sco_lge_cup sco_chal_cup sco_third]");
        // it is the one chosen: up and out with the keys
        let control = Modifiers { ctrl: true, command: true, ..Modifiers::NONE };
        key(&mut app, Key::ArrowUp, control);
        is(&app, "sco_prm sco_first sco_second - Cups[sco_fa_cup sco_lge_cup sco_third sco_chal_cup]");
        key(&mut app, Key::ArrowLeft, control);
        is(&app, "sco_prm sco_first sco_second - Cups[sco_fa_cup sco_lge_cup sco_chal_cup] sco_third");
        // a new submenu is named at once; the name typed goes over the one it had
        key(&mut app, Key::Insert, Modifiers::NONE);
        run(&mut app, "Low".chars().map(|c| egui::Event::Text(c.to_string())).collect());
        key(&mut app, Key::Enter, Modifiers::NONE);
        is(&app, "sco_prm sco_first sco_second - Cups[sco_fa_cup sco_lge_cup sco_chal_cup] sco_third Low[]");
        // back in the list, up to the row before it and out of the tree: it is at the end, and goes in again
        key(&mut app, Key::ArrowUp, Modifiers::NONE);
        key(&mut app, Key::Delete, Modifiers::NONE);
        is(&app, "sco_prm sco_first sco_second - Cups[sco_fa_cup sco_lge_cup sco_chal_cup] Low[]");
        key(&mut app, Key::Enter, Modifiers::NONE);
        is(&app, "sco_prm sco_first sco_second - Cups[sco_fa_cup sco_lge_cup sco_chal_cup] Low[] sco_third");
        // dropped on what comes after the tree it leaves it too; given up with Escape, it stays
        key(&mut app, Key::Delete, Modifiers::NONE);
        let (from, to) = (place(&mut app, "Scottish First Division"), place(&mut app, "Scottish Third Division"));
        run(&mut app, vec![egui::Event::PointerMoved(from), press(from, true)]);
        run(&mut app, vec![egui::Event::PointerMoved(to)]);
        key(&mut app, Key::Escape, Modifiers::NONE);
        run(&mut app, vec![press(to, false)]);
        is(&app, "sco_prm sco_first sco_second - Cups[sco_fa_cup sco_lge_cup sco_chal_cup] Low[]");
        drag(&mut app, from, to);
        is(&app, "sco_prm sco_second - Cups[sco_fa_cup sco_lge_cup sco_chal_cup] Low[]");
        // with another page open, undo goes where the change is seen
        app.page = Page::Home;
        run(&mut app, vec![egui::Event::Key { key: Key::Z, physical_key: None, pressed: true, repeat: false, modifiers: control }]);
        assert_eq!(app.page, Page::Menus);
        is(&app, "sco_prm sco_first sco_second - Cups[sco_fa_cup sco_lge_cup sco_chal_cup] Low[]");
        while app.project.can_undo() {
            app.walk(true);
        }
        is(&app, "");
    }

    /// The catalogue with the mouse: a country opened, a cup read and used, undone where it is seen, the whole set used and taken
    /// out; a search opens what it finds, and one file is chosen in the page of an import.
    #[test]
    fn the_catalogue_is_used() {
        let folder = Folder::new("ui_catalogue");
        let p = with_database(&folder);
        crate::model::catalogue::tests::invented(&folder.0.join("catalogo"), &p);
        let ctx = egui::Context::default();
        let mut capture = Capture::default();
        capture.folder = Some(folder.0.clone());
        let mut app = App::new(&ctx, Some(capture));
        ctx.all_styles_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
        app.lang = Lang::En;
        app.page = Page::Catalogue;
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(1000.0, 1600.0));
        let run = |app: &mut App, events: Vec<egui::Event>| {
            ctx.run(egui::RawInput { screen_rect: Some(screen), events, ..Default::default() }, |ctx| {
                app.refresh();
                app.keys(ctx);
                egui::CentralPanel::default().show(ctx, |ui| app.centre(ui));
            }).shapes
        };
        let texts = |app: &mut App| {
            let shapes = (0..3).map(|_| run(app, Vec::new())).last().unwrap();
            shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some((t.galley.text().to_string(), t.pos + Vec2::new(4.0, 6.0))) } else { None }).collect::<Vec<_>>()
        };
        let shows = |app: &mut App, text: &str| texts(app).iter().any(|t| t.0.contains(text));
        let click = |app: &mut App, text: &str| {
            let mut all = texts(app).into_iter().filter(|t| t.0 == text);
            // the button of a page comes after the title that says the same
            let pos = if text == "Import" { all.last() } else { all.next() }.unwrap_or_else(|| panic!("no {text}")).1;
            for pressed in [true, false] {
                run(app, vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
            }
        };
        assert!(shows(&mut app, "6 competitions, 2 countries") && shows(&mut app, "Round robin"));
        // the country opens on its newest era, and says what comes of using it
        click(&mut app, "Austria");
        assert!(shows(&mut app, "Austria 2026") && shows(&mut app, "All of it.") && shows(&mut app, "New in your game: 3"));
        click(&mut app, "2026");
        click(&mut app, "2010");
        click(&mut app, "2010");
        click(&mut app, "2026");
        click(&mut app, "Austrian Cup");
        assert!(shows(&mut app, "aut_cup, always the same.") && shows(&mut app, "in Portuguese"));
        assert!(shows(&mut app, "With it go the ones its clubs come from:"), "{:?}", texts(&mut app).into_iter().map(|t| t.0).collect::<Vec<_>>());
        click(&mut app, "Use this competition");
        assert_eq!((app.project.file("aut_cup").is_some(), app.page.clone()), (true, Page::Catalogue));
        assert!(app.said().is_some_and(|n| !n.1 && n.0.starts_with("In your game: 4 files")), "{:?}", app.said());
        assert!(shows(&mut app, "✔ In use"));
        let control = Modifiers { ctrl: true, command: true, ..Modifiers::NONE };
        run(&mut app, vec![egui::Event::Key { key: Key::Z, physical_key: None, pressed: true, repeat: false, modifiers: control }]);
        assert!(app.project.is_saved() && app.page == Page::Catalogue && shows(&mut app, "Use this competition"));
        click(&mut app, "2026");
        click(&mut app, "Use the whole set");
        assert!(app.project.file("aut_second").is_some() && shows(&mut app, "in use"));
        click(&mut app, "Take it out");
        assert!(app.project.is_saved() && app.project.file("nation:aut").is_none());
        // a country put in the folder with the program open is there when the page is opened again
        let more = folder.0.join("catalogo/xyz/2026");
        std::fs::create_dir_all(&more).unwrap();
        std::fs::copy(folder.0.join("catalogo/eng/2026/eng_charity.json"), more.join("eng_charity.json")).unwrap();
        assert!(shows(&mut app, "2 countries"));
        app.page = Page::Home;
        run(&mut app, Vec::new());
        app.page = Page::Catalogue;
        assert!(shows(&mut app, "3 countries"));
        // a search, and the choice file by file
        app.catalogue.go_to_search("second division");
        assert!(shows(&mut app, "Austria Second Division") && !shows(&mut app, "Austria First Division") && !shows(&mut app, "2010"));
        click(&mut app, "Austria Second Division");
        click(&mut app, "Choose file by file…");
        assert!(app.page == Page::Import && app.import.as_ref().is_some_and(|i| i.import.files.len() == 3));
        click(&mut app, "Import");
        assert!(app.page == Page::Catalogue && app.project.file("aut_second").is_some() && shows(&mut app, "in use"));
    }

    fn walk(v: &Json, path: &str, out: &mut Vec<String>) {
        let mut one = |k: &str, x: &Json| {
            let path = if path.is_empty() { k.to_string() } else { format!("{path}.{k}") };
            walk(x, &path, out);
            out.push(path);
        };
        v.members().iter().for_each(|(k, x)| one(k, x));
        v.arr().iter().enumerate().for_each(|(i, x)| one(&i.to_string(), x));
    }

    /// Every place of a file that has a line in the schema is found: its page opens with it in sight, and marked.
    #[test]
    fn every_place_is_found() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx, Some(Capture::default()));
        ctx.all_styles_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
        let files: Vec<(String, Json)> = app.project.files().map(|(k, f)| (k.clone(), f.clone())).collect();
        let mut seen = std::collections::HashSet::new();
        let mut lost = Vec::new();
        for (key, file) in &files {
            let mut all = Vec::new();
            walk(file, "", &mut all);
            for path in all {
                // one place of each form is enough; an option without values, or for what the hub does not know, is not shown
                let form: Vec<&str> = path.split('.').map(|k| if k.parse::<i64>().is_ok() { "*" } else { k }).collect();
                let known = schema::find(file, &path).is_some_and(|p| !matches!(schema::chosen(p.kind, file.at(&path)), schema::Kind::Fixed));
                let option = path.strip_prefix("presets.").map(|r| file.at(&format!("presets.{}", r.split('.').next().unwrap())));
                let empty = option.is_some_and(|o| !crate::model::changes::has_place(&app.project, key, o));
                if !known || empty || form[0] == pages::OF_THE_LIBRARY || pages::WHOLE.contains(&&path[..]) || !seen.insert((kind_of(key), form.join("."))) {
                    continue;
                }
                app.go(key, &path);
                let mut shapes = Vec::new();
                for _ in 0..4 {
                    shapes = frame(&ctx, &mut app).1;
                }
                let mark = |s: &egui::epaint::ClippedShape| matches!(&s.shape, egui::Shape::Rect(r) if r.stroke.width == 2.0 && s.clip_rect.intersects(r.rect));
                if !shapes.iter().any(mark) {
                    lost.push(format!("{key}@{path}"));
                }
            }
        }
        assert!(seen.len() > 1000 && lost.is_empty(), "{} of {}: {lost:#?}", lost.len(), seen.len());
    }

    /// An amount of money typed on the page: a text that is no amount for sure leaves the one there was.
    #[test]
    fn money_on_the_page() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx, Some(Capture::default()));
        ctx.all_styles_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
        let place = "table.tv";
        app.go("eng_prm", place);
        let mut shapes = Vec::new();
        for _ in 0..4 {
            shapes = frame(&ctx, &mut app).1;
        }
        let row = shapes.iter().find_map(|s| if let egui::Shape::Rect(r) = &s.shape { Some(r.rect).filter(|_| r.stroke.width == 2.0) } else { None }).unwrap();
        let was = app.project.file("eng_prm").unwrap().at(place).int();
        let mut run = |app: &mut App, events: Vec<egui::Event>| {
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(660.0, 540.0));
            let _ = ctx.run(egui::RawInput { screen_rect: Some(screen), events, ..Default::default() }, |ctx| {
                app.refresh();
                egui::CentralPanel::default().frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 4))).show(ctx, |ui| app.centre(ui));
            });
        };
        let mut typed = |app: &mut App, text: &str| {
            // somewhere of the row is the field
            for x in (row.left() as i32..row.right() as i32).step_by(40) {
                let pos = egui::pos2(x as f32, row.center().y);
                let press = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
                run(app, vec![egui::Event::PointerMoved(pos)]);
                run(app, vec![press(true)]);
                run(app, vec![press(false)]);
                run(app, Vec::new());
                if ctx.wants_keyboard_input() {
                    break;
                }
            }
            text.chars().for_each(|c| run(app, vec![egui::Event::Text(c.to_string())]));
            run(app, vec![egui::Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }]);
            run(app, Vec::new());
            app.project.file("eng_prm").unwrap().at(place).int()
        };
        assert_eq!(typed(&mut app, "500 mil"), Some(500_000));
        assert_eq!(typed(&mut app, "1.500 mil"), Some(500_000));
        assert_ne!(was, Some(500_000));
    }

    /// Every page of every file draws in the two languages, all of it open, no wider than the smallest window leaves it.
    #[test]
    fn every_page_fits_the_smallest_window() {
        let folder = Folder::new("pages");
        with_database(&folder);
        std::fs::create_dir_all(folder.0.join("central")).unwrap();
        std::fs::write(folder.0.join("central/world.json"), include_str!("../../../central/biblioteca/world.json")).unwrap();
        let pack = folder.0.join("pack.json");
        let clubs = ["Nowhere FC", "A Welsh Guest with a Rather Long Name Indeed", "Alpha", "Lost", "Gone"].map(|n| format!(r#"{{"name": "{n}"}}"#)).join(", ");
        std::fs::write(&pack, format!(r#"{{"format": "cm0102-central", "version": 2, "kind": "competition", "id": "eng_charity", "entrants": [{{"clubs": [{clubs}]}}]}}"#)).unwrap();
        let ctx = egui::Context::default();
        let mut capture = Capture::default();
        capture.folder = Some(folder.0.clone());
        let mut app = App::new(&ctx, Some(capture));
        app.read_import(&pack);
        app.capture_page("new-nation=Austria");
        assert!(app.country.is_chosen() && app.import.as_ref().is_some_and(|i| i.import.missing.len() == 4));
        // a tree of three levels in the menu of England, and one of all the nations in the whole one
        let tree = |text: &str| Json::parse(text).unwrap().arr().to_vec();
        crate::model::menus::set(&mut app.project, "nation:eng", tree(r#"["eng_prm", {"menu": "The other ones, with a rather long name", "items": [{"menu": "Deeper", "items": ["eng_prm", "nope"]}, "-"]}, {"comp": "eng_prm", "hidden": true}]"#), "");
        let whole = crate::model::menus::filled(&app.project, "main", true, Lang::En);
        crate::model::menus::set(&mut app.project, "main", whole, "");
        let files = app.project.files().flat_map(|(k, _)| pages::tabs(kind_of(k)).iter().map(|t| Page::File(k.clone(), t.id)));
        let all: Vec<Page> = [Page::Home, Page::NewCompetition, Page::NewNation, Page::Import, Page::Pack, Page::Menus].into_iter().chain(files).collect();
        let mut wide = Vec::new();
        for lang in [Lang::En, Lang::Pt] {
            app.lang = lang;
            for page in &all {
                let mut over = 0.0;
                // the widths of one frame are used in the next
                for _ in 0..2 {
                    app.page = page.clone();
                    over = frame(&ctx, &mut app).0;
                }
                if over > 0.5 {
                    wide.push(format!("{lang:?} {page:?}: {over}"));
                }
                // a name with only its three dots left says nothing
                app.page = page.clone();
                let dots = |s: &egui::epaint::ClippedShape| matches!(&s.shape, egui::Shape::Text(t) if t.galley.elided && t.galley.size().x < 24.0 && t.galley.text().chars().count() > 3);
                if frame(&ctx, &mut app).1.iter().any(dots) {
                    wide.push(format!("{lang:?} {page:?}: a name is only dots"));
                }
            }
        }
        // the catalogue: without one, the list, a competition, a set, and all of it in use
        let catalogue = |app: &mut App, to: &str, wide: &mut Vec<String>| for lang in [Lang::En, Lang::Pt] {
            app.lang = lang;
            app.capture_page(to);
            let over = (0..3).map(|_| frame(&ctx, app).0).last().unwrap();
            if over > 0.5 {
                wide.push(format!("{lang:?} {to}: {over}"));
            }
        };
        catalogue(&mut app, "catalogue", &mut wide);
        crate::model::catalogue::tests::invented(&folder.0.join("catalogo"), &app.project);
        for to in ["catalogue", "catalogue=aut/2026", "catalogue=aut/2010/aut_cup", "catalogue=eng/2026/eng_charity", "catalogue=~second division"] {
            catalogue(&mut app, to, &mut wide);
        }
        assert!(wide.is_empty(), "{wide:#?}");
        assert_eq!(app.project.name("world"), "Regras gerais");
        // the page of a database of today, with each of its lists
        let folder = Folder::new("pages_of_today");
        crate::model::links::tests::isle(&folder);
        assert!(app.open_folder(&folder.0));
        for page in [Page::Database, Page::Home] {
            let shapes = (0..2).map(|_| { app.page = page.clone(); frame(&ctx, &mut app) }).last().unwrap();
            assert!(shapes.0 <= 0.5 && shapes.1.len() > 25 && app.page == page, "{page:?} {} {}", shapes.0, shapes.1.len());
        }
    }
}
