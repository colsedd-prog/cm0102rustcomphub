//! The page of a country the game does not have yet: where it starts from, its competitions and its rules, all to be seen and
//! changed before it goes into the project. What is drawn is a copy of the project (`model/country.rs`).

use super::form::Form;
use super::picker::{self, Item, Lists};
use super::theme::{self, colors, small};
use super::{pages, wizards, App, Page};
use crate::hub::json::Json;
use crate::hub::lang::{pick, Lang};
use crate::hub::schema::nation::SQUAD;
use crate::hub::validate::{Finding, Level};
use crate::model::bracket::{bracket, counted};
use crate::model::catalogue::{Catalogue, Take};
use crate::model::country::{self, Source, Start};
use crate::model::project::{clubs, Edit, Project};
use crate::model::tree::{cited, fold};
use eframe::egui::{self, Align, DragValue, Id, Layout, RichText, Ui};
use std::collections::BTreeSet;
use std::rc::Rc;

#[derive(Default)]
pub struct CountryPage {
    nation: Option<i32>,
    start: Option<Start>,
    /// The country and the season of "the rules of another", kept while another start is chosen.
    other: Option<(String, Source)>,
    /// The copy of the project with the country in it, and what it was made from.
    made: Option<(Start, Result<Project, String>)>,
    /// The project as it was when the copy was made.
    from: Option<Project>,
    /// The copies of the other starts, as they were left.
    kept: Vec<(Start, Project, Project, BTreeSet<String>)>,
    /// Whether the person was told that it is not in the game yet.
    told: bool,
    lists: Lists,
    /// The competitions that are not wanted.
    out: BTreeSet<String>,
    /// The competition that is open, and which of its pages.
    open: Option<(String, &'static str)>,
    /// The page of the rules of the country that is open.
    block: Option<&'static str>,
    /// What is wrong with it, as of a revision of the copy and what is left out.
    found: Option<((u64, usize), Vec<Finding>)>,
}

/// The pages of a country that are its rules, and the ones of a competition.
const BLOCKS: [(&str, &str, &str); 5] = [("season", "Season", "Temporada"), ("transfers", "Transfers", "Transferências"), ("squad", "Squad", "Elenco"), ("discipline", "Discipline", "Disciplina"), ("awards", "Awards", "Prêmios")];
const OF_A_COMP: [(&str, &str, &str); 4] = [("entrants", "Clubs", "Clubes"), ("rules", "Rules", "Regras"), ("calendar", "Calendar", "Calendário"), ("table", "Money", "Dinheiro")];
/// The rules most people come for.
const QUICK: [&str; 5] = ["subs_named", "subs_used", "foreigners_named", "foreigners_squad", "non_eu_squad"];

/// What was asked of the page.
enum Asked {
    Nation(i32),
    Start(Start),
    Edit(String, Vec<Edit>),
    Files(Vec<(String, Json)>),
    /// A competition of a set of the catalogue.
    Add(usize, String),
    Use { another: bool },
    /// Another season to see the dates in.
    Year(i32),
    Say(String),
    Cancel,
    Folder,
}

impl CountryPage {
    pub fn start(nation: i32) -> CountryPage {
        CountryPage { nation: Some(nation), ..CountryPage::default() }
    }

    fn copy(&self) -> Option<&Project> {
        self.made.as_ref()?.1.as_ref().ok()
    }

    /// A country is being made that the project does not have.
    pub fn is_open(&self, p: &Project) -> bool {
        self.nation.is_some_and(|n| country::key_of_nation(p, n).is_none())
    }

    pub fn can_walk(&self, back: bool) -> bool {
        self.copy().is_some_and(|d| if back { d.can_undo() } else { d.can_redo() })
    }

    /// The last change of the copy, taken back or made again.
    pub fn walk(&mut self, back: bool) {
        if let Some((_, Ok(d))) = &mut self.made {
            if back { d.undo() } else { d.redo() };
        }
    }

    /// Whether there are changes here that closing the window would lose; it is said once.
    pub fn left_behind(&mut self, p: &Project) -> bool {
        let changed = self.is_open(p) && (self.can_walk(true) || !self.out.is_empty() || !self.kept.is_empty());
        changed && !std::mem::replace(&mut self.told, true)
    }

    #[cfg(test)]
    pub fn is_chosen(&self) -> bool {
        self.nation.is_some()
    }

    /// For the captures: the start ("rules=mar", "bare"), or what is open ("rules:mex_first", "squad").
    pub fn show(&mut self, more: &str) {
        for word in more.split('+').filter(|w| !w.is_empty()) {
            match word.split_once(['=', ':']) {
                Some(("rules", id)) if word.contains('=') => self.other = Some((id.to_string(), Source::Game)),
                Some((tab, key)) => self.open = OF_A_COMP.iter().find(|x| x.0 == tab).map(|x| (key.to_string(), x.0)),
                None if word == "bare" => self.start = Some(Start::Bare),
                None => self.block = BLOCKS.iter().find(|x| x.0 == word).map(|x| x.0),
            }
        }
    }
}

pub fn page(app: &mut App, ui: &mut Ui) {
    let lang = app.lang;
    let t = |en, pt| pick(lang, en, pt);
    let mut page = std::mem::take(&mut app.country);
    let mut catalogue = std::mem::take(&mut app.catalogue);
    catalogue.look(app);
    let mut asked = None;
    ui.add_space(6.0);
    if app.project.db.is_none() {
        ui.label(theme::title(t("New playable nation", "País jogável novo"), 24.0));
        ui.add_space(6.0);
        theme::card(ui, |ui| {
            ui.label(t("Open the game's folder first: the countries and their clubs come from its database.", "Abra antes a pasta do jogo: os países e os clubes vêm da base dela."));
            ui.add_space(4.0);
            if theme::primary(ui, t("Open the game's folder…", "Abrir a pasta do jogo…"), true).clicked() {
                asked = Some(Asked::Folder);
            }
        });
    } else {
        body(app, &mut page, catalogue.list_mut(), ui, &mut asked);
    }
    match asked {
        None => {}
        Some(Asked::Nation(id)) => page = CountryPage::start(id),
        Some(Asked::Start(start)) => {
            if let Start::Rules(id, of) = &start {
                page.other = Some((id.clone(), *of));
            }
            // what was changed in a start is there when the person comes back to it
            let out = std::mem::take(&mut page.out);
            if let (Some((was, Ok(d))), Some(from)) = (page.made.take(), page.from.take()) {
                if d.can_undo() || !out.is_empty() {
                    page.kept.push((was, d, from, out));
                }
            }
            if let Some(i) = page.kept.iter().position(|k| k.0 == start) {
                let (was, d, from, out) = page.kept.remove(i);
                page.lists = Lists::default();
                page.lists.read(&d, lang, false);
                (page.made, page.from, page.out, page.found) = (Some((was, Ok(d))), Some(from), out, None);
            }
            (page.start, page.open) = (Some(start), None);
        }
        Some(Asked::Edit(key, edits)) => if let Some((_, Ok(d))) = &mut page.made {
            if let Some(said) = d.edit(&key, &edits) {
                app.say(said, false);
            }
        },
        Some(Asked::Files(files)) => if let Some((_, Ok(d))) = &mut page.made {
            d.change(files.into_iter().map(|(k, f)| (k, Some(f))).collect(), None, "");
        },
        Some(Asked::Add(set, id)) => if let (Some((_, Ok(d))), Some(c)) = (&mut page.made, catalogue.list_mut()) {
            let open = c.open(set);
            let plan = c.plan(d, &open, Some(&id), Take::default());
            match c.import(d, &open, &plan, lang) {
                Ok(import) => _ = import.put(d),
                Err(e) => app.say(e, true),
            }
            page.lists.read(d, lang, true);
        },
        Some(Asked::Year(year)) => app.year = year,
        Some(Asked::Say(text)) => app.say(text, false),
        Some(Asked::Use { another }) => if let (Some((_, Ok(d))), Some(from)) = (&page.made, &page.from) {
            let d = country::without(d, &page.out, from, app.year, lang);
            let n = country::put(&mut app.project, &d, from);
            let key = page.nation.and_then(|id| country::key_of_nation(&app.project, id));
            app.say(format!("{}: {}. {}", t("In your game", "No seu jogo"), counted(n as i64, t("file", "arquivo"), t("files", "arquivos")), t("Save to play", "Grave para jogar")), false);
            page = CountryPage::default();
            app.listed = None;
            app.refresh();
            match key {
                Some(k) if another => {
                    app.competition = Some(wizards::CompetitionPage::of_nation(app, &k["nation:".len()..]));
                    app.page = Page::NewCompetition;
                }
                Some(k) => app.open_file(&k),
                None => app.page = Page::Home,
            }
        },
        Some(Asked::Cancel) => (page, app.page) = (CountryPage::default(), Page::Home),
        Some(Asked::Folder) => {
            (app.catalogue, app.country) = (catalogue, page);
            if app.ask_folder() {
                app.page = Page::NewNation;
            }
            return;
        }
    }
    app.catalogue = catalogue;
    app.country = page;
}

fn body(app: &App, page: &mut CountryPage, mut c: Option<&mut Catalogue>, ui: &mut Ui, asked: &mut Option<Asked>) {
    let lang = app.lang;
    let t = |en, pt| pick(lang, en, pt);
    let (p, year) = (&app.project, app.year);
    let Some(db) = &p.db else { return };
    let season = country::season_name(country::first_season(p), None);
    let sets = page.nation.zip(c.as_deref()).map_or(Vec::new(), |(id, c)| country::sets_of(c, p, id));
    let row = page.nation.and_then(|id| db.nations.iter().find(|n| n.id == id));
    // the heading: which country, what there is of it and the season of the database
    ui.horizontal(|ui| {
        let place = c.as_deref().and_then(|c| sets.first().map(|s| c.places[c.sets[*s].place].name[lang as usize].clone()));
        let name = place.or_else(|| row.map(|n| p.nation_name(&n.name).to_string())).unwrap_or_else(|| t("New country", "País novo").to_string());
        ui.label(theme::title(name, 24.0));
        if !sets.is_empty() {
            theme::pill(ui, t("ready in the catalogue", "pronto no catálogo"), colors(ui).green);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(small(ui, format!("{} {season}", t("Season of your database:", "Temporada da sua base:"))).size(13.5));
        });
    });
    ui.label(small(ui, t("Choose where to start from, see what comes and change what you like. It goes into your game only at the end.", "Escolha de onde começar, veja o que vem e mude o que quiser. Só entra no seu jogo no fim.")).size(14.0));
    ui.add_space(8.0);
    theme::card(ui, |ui| theme::setting(ui, t("Country", "País"), "", |ui| {
        let taken: BTreeSet<i32> = p.files().filter(|(k, _)| k.starts_with("nation:")).filter_map(|(k, _)| p.nation_id(k)).collect();
        let ready = &app.ready;
        let items = || {
            let mut count = std::collections::HashMap::new();
            clubs(db).for_each(|c| *count.entry(c.nation).or_insert(0i64) += 1);
            let mut free: Vec<_> = db.nations.iter().filter(|n| !n.name.is_empty() && !taken.contains(&n.id)).collect();
            free.sort_by_key(|n| fold(p.nation_name(&n.name)));
            let note = |n: i32| {
                let clubs = counted(*count.get(&n).unwrap_or(&0), t("club", "clube"), t("clubs", "clubes"));
                ready.of_nation(n).map_or(clubs.clone(), |s| format!("{} {s} · {clubs}", t("catalogue", "catálogo")))
            };
            Rc::new(free.iter().map(|n| Item::new(n.id.to_string(), p.nation_name(&n.name), note(n.id)).also(&p.nation_words(&n.name))).collect())
        };
        let shown = row.map_or(t("Choose the country", "Escolher o país"), |n| p.nation_name(&n.name)).to_string();
        if let Some(id) = picker::picker(ui, Id::new("new nation"), shown, 300.0, lang, items).and_then(|x| x.value.parse().ok()) {
            *asked = Some(Asked::Nation(id));
        }
    }));
    let Some(nation) = page.nation else { return };
    if let Some(key) = country::key_of_nation(p, nation) {
        theme::card(ui, |ui| ui.label(format!("{} {}", p.name(&key), t("is in your game already: open it in the list at the left.", "já está no seu jogo: abra na lista da esquerda."))));
        return;
    }

    // where it starts from
    let mut of = country::rules(c.as_deref(), p, lang);
    // (its own are the set of the catalogue)
    if let Some(this) = c.as_deref().and_then(|c| sets.first().map(|s| country::id_of(&c.sets[*s].id).to_string())) {
        of.retain(|x| x.0 != this);
    }
    let first = |id: &str| of.iter().find(|x| x.0 == id).and_then(|x| x.2.first()).map(|x| x.0);
    // the country a capture asked for has the first of its seasons
    if let (Some((id, from)), None) = (&mut page.other, &page.start) {
        *from = first(id).unwrap_or(Source::Original);
        page.start = Some(Start::Rules(id.clone(), *from));
    }
    let start = page.start.get_or_insert_with(|| sets.first().map_or(Start::Bare, |s| Start::Set(*s))).clone();
    let (other, from) = page.other.get_or_insert_with(|| {
        // another one than this
        let this = c.as_deref().and_then(|c| sets.first().map(|s| c.sets[*s].id.clone())).unwrap_or_default();
        let id = ["arg", "por"].into_iter().find(|id| first(id).is_some() && !this.starts_with(id)).unwrap_or("arg").to_string();
        let from = first(&id).unwrap_or(Source::Original);
        (id, from)
    }).clone();
    theme::card(ui, |ui| {
        ui.label(theme::title(t("Start from", "Começar com"), 17.0));
        ui.add_space(4.0);
        for set in &sets {
            let Some(c) = c.as_deref() else { break };
            let s = &c.sets[*set];
            let what = counted(s.comps.len() as i64, t("competition", "competição"), t("competitions", "competições"));
            let rules = if s.nation { t("with the rules of the country", "com as regras do país") } else { t("without the rules of the country", "sem as regras do país") };
            let on = start == Start::Set(*set);
            if ui.radio(on, format!("{}, {}", c.title(*set, lang), t("from the catalogue", "do catálogo"))).clicked() && !on {
                *asked = Some(Asked::Start(Start::Set(*set)));
            }
            ui.horizontal(|ui| {
                ui.add_space(24.0);
                ui.label(small(ui, format!("{what}, {rules}")));
            });
        }
        ui.horizontal_wrapped(|ui| {
            let on = matches!(start, Start::Rules(..));
            if ui.radio(on, t("The rules of another country", "As regras de outro país")).clicked() && !on {
                *asked = Some(Asked::Start(Start::Rules(other.clone(), from)));
            }
            ui.add_space(8.0);
            let name = of.iter().find(|x| x.0 == other).map_or(other.clone(), |x| x.1.clone());
            let items = || Rc::new(of.iter().map(|x| Item::new(x.0.as_str(), x.1.as_str(), x.2.iter().map(|s| s.1.split(',').next().unwrap_or("")).collect::<Vec<_>>().join(" · "))).collect());
            if let Some(x) = picker::picker(ui, Id::new("rules of another"), name, 210.0, lang, items) {
                if let Some(from) = first(&x.value) {
                    *asked = Some(Asked::Start(Start::Rules(x.value, from)));
                }
            }
            // only the seasons there is a file of
            let seasons = of.iter().find(|x| x.0 == other).map_or(&[][..], |x| &x.2);
            let shown = seasons.iter().find(|s| s.0 == from).map_or(String::new(), |s| s.1.clone());
            let items = || Rc::new(seasons.iter().enumerate().map(|(i, s)| Item::new(i.to_string(), s.1.as_str(), "")).collect());
            if let Some(s) = picker::picker(ui, Id::new("season of the rules"), shown, 210.0, lang, items).and_then(|x| seasons.get(x.value.parse::<usize>().ok()?)) {
                *asked = Some(Asked::Start(Start::Rules(other.clone(), s.0)));
            }
        });
        let on = start == Start::Bare;
        if ui.radio(on, t("From zero, with the clubs of your database", "Do zero, com os clubes da sua base")).clicked() && !on {
            *asked = Some(Asked::Start(Start::Bare));
        }
    });

    if page.made.as_ref().is_none_or(|m| m.0 != start) {
        let made = country::draft(p, c.as_deref_mut(), nation, &start, year, lang);
        if let Ok(d) = &made {
            page.lists = Lists::default();
            page.lists.read(d, lang, false);
        }
        // (the country itself is not a change to take back)
        let made = made.map(|mut d| { d.forget_steps(); d });
        (page.made, page.from, page.found) = (Some((start, made)), Some(p.clone()), None);
    }
    let CountryPage { made: Some((_, made)), from: Some(from), lists, out, open, block, found, .. } = page else { return };
    let d = match made {
        Ok(d) => &*d,
        Err(e) => {
            theme::card(ui, |ui| ui.label(RichText::new(format!("⚠ {e}")).color(colors(ui).yellow)));
            return;
        }
    };
    let Some(key) = country::key_of_nation(d, nation) else {
        theme::card(ui, |ui| ui.label(t("This set has only competitions: choose also where the rules of the country come from.", "Este conjunto só tem competições: escolha outro começo, com as regras do país.")));
        return;
    };
    let all = country::comps_of(d, &key);
    let now = (d.revision, out.len());
    if found.as_ref().is_none_or(|f| f.0 != now) {
        let whole = country::without(d, out, from, year, lang);
        *found = Some((now, whole.findings(lang).into_iter().filter(|f| f.file == key || all.contains(&f.file)).collect()));
    }
    let found = found.as_ref().map_or(&[][..], |f| &f.1);
    competitions(d, c, lists, found, year, lang, &sets, &all, out, open, ui, asked);
    of_the_country(d, lists, found, year, lang, &key, &all, block, ui, asked);

    // the end
    theme::card(ui, |ui| {
        if let Some((asks, has)) = country::short(d, nation, all.iter().filter(|k| !out.contains(*k)).filter_map(|k| d.file(k)), country::first_season(p)) {
            let few = match lang {
                Lang::En => format!("⚠ The leagues ask for {asks} clubs, and your database has {has} of this country: the last divisions go short."),
                Lang::Pt => format!("⚠ As ligas pedem {asks} clubes, e a sua base tem {has} deste país: as últimas divisões ficam incompletas."),
            };
            ui.label(RichText::new(few).size(13.5).color(colors(ui).yellow)); // with its ⚠
        }
        let errors: Vec<&Finding> = found.iter().filter(|f| f.level == Level::Error).collect();
        for f in errors.iter().take(4) {
            ui.label(RichText::new(format!("⚠ {}: {}", d.name(&f.file), f.message)).size(13.0).color(colors(ui).red));
        }
        if errors.len() > 4 {
            ui.label(small(ui, format!("{} {}", t("and more:", "e mais:"), errors.len() - 4)));
        }
        ui.horizontal(|ui| {
            if theme::primary(ui, t("Use it in my game", "Usar no meu jogo"), true).clicked() {
                *asked = Some(Asked::Use { another: false });
            }
            if ui.button(t("Use it and make another competition…", "Usar e criar outra competição…")).clicked() {
                *asked = Some(Asked::Use { another: true });
            }
            if ui.button(t("Cancel", "Cancelar")).clicked() {
                *asked = Some(Asked::Cancel);
            }
        });
        ui.label(small(ui, t("Then save, and start a new career with the country chosen.", "Depois grave, e comece uma carreira nova com o país escolhido.")));
    });
}

/// A page of one of the files of the copy, drawn here; what was changed in it.
///
/// What it opens besides (a page of the file that is not among these) is told of.
fn part(d: &Project, lists: &Lists, found: &[Finding], year: i32, lang: Lang, key: &str, ui: &mut Ui, asked: &mut Option<Asked>, draw: impl FnOnce(&mut Form, &mut Ui, &mut i32)) {
    let Some(file) = d.file(key) else { return };
    let made = bracket(file, &|id: &str| d.name(id), lang);
    let mut form = Form {
        p: d, key, file, lang, lists,
        kind: if key.starts_with("nation:") { "nation" } else { "competition" },
        findings: found.iter().filter(|f| f.file == key).collect(),
        bracket: &made,
        goto: None,
        place: Default::default(),
        year,
        edits: Vec::new(), resets: Vec::new(), files: Vec::new(), open: None, show: None, message: None, folder: false,
    };
    let mut season = year;
    draw(&mut form, ui, &mut season);
    let Form { mut edits, resets, files, show, open, message, .. } = form;
    edits.extend(resets.into_iter().map(|path| Edit { path, value: None }));
    if !edits.is_empty() {
        *asked = Some(Asked::Edit(key.to_string(), edits));
    } else if !files.is_empty() {
        *asked = Some(Asked::Files(files));
    } else if season != year {
        *asked = Some(Asked::Year(season));
    } else if let Some(text) = message {
        *asked = Some(Asked::Say(text));
    } else if show.is_some() || open.is_some() {
        *asked = Some(Asked::Say(pick(lang, "This page opens once the country is in your game: \"Use it in my game\", at the end", "Esta página abre depois que o país estiver no seu jogo: \"Usar no meu jogo\", no fim").to_string()));
    }
}

/// Buttons that open one of the parts below them; the one that is open closes.
fn doors(ui: &mut Ui, doors: &[(&'static str, &'static str, &'static str)], lang: Lang, open: Option<&str>) -> Option<Option<&'static str>> {
    let mut out = None;
    for (id, en, pt) in doors {
        let (on, c) = (open == Some(id), colors(ui));
        let text = RichText::new(pick(lang, en, pt)).size(13.5).color(if on { ui.visuals().selection.stroke.color } else { c.text });
        if ui.add(egui::Button::new(text).fill(if on { c.chosen } else { c.button })).clicked() {
            out = Some((!on).then_some(*id));
        }
    }
    out
}

/// How a competition is played, in a few words.
fn played(c: Option<&Catalogue>, f: &Json, lang: Lang) -> String {
    let model = f.at("about.model").str().and_then(|m| c?.formats.iter().find(|x| x.id == m)).map(|x| x.name[lang as usize].clone());
    model.unwrap_or_else(|| match f.at("class.type").str() {
        Some("league") if f.get("stages").arr().is_empty() => pick(lang, "All against all", "Pontos corridos"),
        Some("league") => pick(lang, "Table and stages", "Tabela e fases"),
        Some("super_cup") => pick(lang, "Super cup", "Supercopa"),
        _ => pick(lang, "Knockout", "Mata-mata"),
    }.to_string())
}

#[allow(clippy::too_many_arguments)]
fn competitions(d: &Project, c: Option<&mut Catalogue>, lists: &Lists, found: &[Finding], year: i32, lang: Lang, sets: &[usize], all: &[String], out: &mut BTreeSet<String>, open: &mut Option<(String, &'static str)>, ui: &mut Ui, asked: &mut Option<Asked>) {
    let t = |en, pt| pick(lang, en, pt);
    let c = c.as_deref();
    theme::card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(theme::title(t("Competitions", "Competições"), 17.0));
            let more: Vec<(usize, usize)> = c.map_or(Vec::new(), |c| sets.iter().flat_map(|s| c.sets[*s].comps.clone().map(move |i| (*s, i))).filter(|(_, i)| !all.contains(&c.comps[*i].id)).collect());
            if let Some(c) = c.filter(|_| !more.is_empty()) {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let r = ui.button(format!("➕ {}", t("From the catalogue", "Do catálogo")));
                    let items = || Rc::new(more.iter().map(|(s, i)| Item::new(format!("{s}#{}", c.comps[*i].id), c.comps[*i].name.as_str(), c.era(*s, lang))).collect());
                    if let Some((set, id)) = picker::open(ui, Id::new("another of the catalogue"), &r, lang, false, items).and_then(|x| x.value.split_once('#').and_then(|(s, id)| Some((s.parse().ok()?, id.to_string())))) {
                        *asked = Some(Asked::Add(set, id));
                    }
                });
            }
        });
        for key in all {
            let Some(f) = d.file(key) else { continue };
            ui.separator();
            let mut on = !out.contains(key);
            let wide = ui.available_width() > 720.0;
            // the pages of it and how many clubs, from the right to the left when they are beside its name
            let mut of_it = |ui: &mut Ui, back: bool| {
                let now = open.as_ref().filter(|o| o.0 == *key).map(|o| o.1);
                let mut doors_of = OF_A_COMP;
                if back {
                    doors_of.reverse();
                }
                if let Some(to) = doors(ui, &doors_of, lang, now) {
                    *open = to.map(|tab| (key.clone(), tab));
                }
                let (asks, has) = country::clubs_of(d, key);
                let text = match (asks, has) {
                    (Some(n), Some(h)) if h < n => format!("⚠ {n} {}, {} {h}", t("clubs", "clubes"), t("your database has", "a sua base tem")),
                    (Some(n), Some(_)) => format!("{n} {}", t("clubs of your database", "clubes da sua base")),
                    (Some(n), None) => format!("{n} {}", t("clubs", "clubes")),
                    _ => String::new(),
                };
                let few = asks.zip(has).is_some_and(|(n, h)| h < n);
                let text = small(ui, text);
                ui.label(if few { text.color(colors(ui).yellow) } else { text }); // with its ⚠
            };
            ui.horizontal(|ui| {
                if theme::check(ui, &mut on, false, "").changed() {
                    if on { out.remove(key); } else { out.insert(key.clone()); }
                }
                let width = (ui.available_width() - if wide { 500.0 } else { 0.0 }).max(160.0);
                ui.vertical(|ui| {
                    ui.set_max_width(width);
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.label(RichText::new(d.name(key)).size(15.0).color(if on { colors(ui).text } else { colors(ui).grey }));
                    let from = match f.at("about.set").str() {
                        Some(set) => format!("{} {}", t("file of the catalogue,", "arquivo do catálogo,"), c.and_then(|c| c.sets.iter().position(|s| s.id == set).map(|s| c.era(s, lang))).unwrap_or_else(|| set.to_string())),
                        None => t("made here", "criada aqui").to_string(),
                    };
                    let how = format!("{} · {from}", played(c, f, lang));
                    ui.add(egui::Label::new(small(ui, how.as_str())).truncate()).on_hover_text(how);
                });
                if wide {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| of_it(ui, true));
                }
            });
            if !wide {
                ui.horizontal_wrapped(|ui| of_it(ui, false));
            }
            if let Some((_, tab)) = open.as_ref().filter(|o| o.0 == *key) {
                theme::inner(ui, |ui| {
                    let there = if *tab == "entrants" { country::clubs_there(d, key) } else { Vec::new() };
                    if !there.is_empty() {
                        ui.label(RichText::new(t("The clubs your database has in this division", "Os clubes que a sua base tem nesta divisão")).color(colors(ui).text));
                        ui.label(small(ui, there.join(", ")).size(13.5));
                        ui.add_space(6.0);
                    }
                    part(d, lists, found, year, lang, key, ui, asked, |form, ui, season| _ = pages::show(form, ui, tab, season));
                });
            }
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn of_the_country(d: &Project, lists: &Lists, found: &[Finding], year: i32, lang: Lang, key: &str, all: &[String], block: &mut Option<&'static str>, ui: &mut Ui, asked: &mut Option<Asked>) {
    let t = |en, pt| pick(lang, en, pt);
    theme::card(ui, |ui| {
        ui.label(theme::title(t("Rules of the country", "Regras do país"), 17.0));
        ui.add_space(4.0);
        part(d, lists, found, year, lang, key, ui, asked, |form, ui, _| {
            let at = form.at("squad");
            let cells: Vec<_> = QUICK.iter().filter_map(|k| SQUAD.iter().find(|f| f.key == *k)).map(|f| (f, at.of(f.key))).collect();
            form.cells(ui, &cells);
        });
        // between each two divisions
        let league = |k: &&String| d.file(k).is_some_and(|f| f.at("class.type").str() == Some("league"));
        for lower in all.iter().filter(league) {
            let Some(upper) = d.file(lower).and_then(|f| cited(f.at("rules.league_above"))).filter(|u| d.file(u).is_some()) else { continue };
            theme::setting(ui, t("Go up and down", "Sobem e caem"), &format!("{} · {}", d.name(upper), d.name(lower)), |ui| {
                let Some(mut n) = country::exchanged(d, upper, lower) else {
                    ui.label(small(ui, t("Decided in the stages of each one", "Decidido nas fases de cada uma")));
                    return;
                };
                let size = |k: &str| d.file(k).and_then(|f| f.at("table.clubs").int()).unwrap_or(16);
                let most = ((size(upper).min(size(lower)) - 1) / 2).clamp(n, 8.max(n));
                if ui.add_sized([72.0, 28.0], DragValue::new(&mut n).range(0..=most).speed(0.04)).changed() {
                    *asked = Some(Asked::Files(country::exchange(d, upper, lower, n)));
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(small(ui, t("All the others:", "Todas as outras:")));
            if let Some(to) = doors(ui, &BLOCKS, lang, *block) {
                *block = to;
            }
        });
        if let Some(tab) = *block {
            theme::inner(ui, |ui| part(d, lists, found, year, lang, key, ui, asked, |form, ui, season| _ = pages::show(form, ui, tab, season)));
        }
    });
}
