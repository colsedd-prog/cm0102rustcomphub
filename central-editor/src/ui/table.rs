//! The page of the table of a competition: at the left the table as the game draws it, whose lines are dragged up and down and
//! whose headings change places; at the right the list of the lines, with their names, letters and colours, and the way the
//! groups and the columns come. What is dragged goes to the file when it is let go.

use super::diagram::cut;
use super::form::Form;
use super::picker::{self, Item};
use super::theme::{self, colors, small};
use crate::hub::json::Json;
use crate::hub::lang::{pick, Lang};
use crate::hub::schema::{self, competition as words};
use crate::hub::table_view::{Column, Groups, Line, Mark, Rgb, Stroke as Trace, View, What, COLOURS, COUNTS, FIRST_COLUMN, HEADINGS, LETTERS, MOST_BESIDE, PALE, PLACE, POINTS, YELLOW};
use crate::model::bracket::counted;
use crate::model::project::is_comp;
use crate::model::stages::ordinal;
use crate::model::table::{self as model, Cup, Table, Wrong, READY, SETS};
use eframe::egui::{self, Align, Align2, Color32, FontId, Id, Key, Layout, Modifiers, Painter, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, TextEdit, Ui, Vec2};
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

/// What the page keeps while a file is open.
#[derive(Clone, Default)]
struct State {
    /// Which of the tables of the competition.
    at: String,
    /// The line chosen, by its place in the list.
    chosen: Option<usize>,
    /// Its name is to be typed.
    naming: bool,
    /// All the groups at once, or one of them; while nobody says it, what the game's screen opens on.
    all: Option<bool>,
    /// The page of the groups, or the group.
    page: usize,
    held: Option<Held>,
}

/// What is in the hand.
#[derive(Clone, PartialEq, Debug)]
enum Held {
    /// A line of the table, the group it was taken in and the places it has where it is.
    Edge(usize, usize, i64),
    /// A line of the list.
    Row(usize),
    /// A column of the table.
    Column(usize),
}

/// What was asked in a frame.
enum Asked {
    /// These lines, and the one chosen among them.
    Lines(Vec<Json>, Option<usize>),
    /// The lines of another table, and how it is shown.
    Both(Vec<Json>, Json),
    /// A member of the chosen line alone, so that what is typed is one step of undo.
    Member(String, Json),
    Show(Json),
    /// The game's own table again.
    Game,
}

/// The rows of the list.
const HIGH: f32 = 30.0;
/// The most groups drawn one under the other: the others of the page are told.
const DRAWN: usize = 3;

fn rgb([r, g, b]: Rgb) -> Color32 {
    Color32::from_rgb(r, g, b)
}

fn mixed(a: Color32, b: Color32, part: f32) -> Color32 {
    let of = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * part) as u8;
    Color32::from_rgb(of(a.r(), b.r()), of(a.g(), b.g()), of(a.b(), b.b()))
}


pub fn page(form: &mut Form, ui: &mut Ui) {
    let (lang, file) = (form.lang, form.file);
    let t = |en, pt| pick(lang, en, pt);
    let all = model::tables(file, form.bracket, form.year, lang);
    let id = Id::new((form.key, "the table on the screen"));
    let mut s: State = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    // a place that is asked for brings its table and its line
    if let Some((path, at)) = form.goto.filter(|g| g.1).and_then(|g| Some((g.0, model::of_path(g.0)?))) {
        s.chosen = path.strip_prefix(&format!("{at}.lines.")).and_then(|r| r.split('.').next()?.parse().ok());
        s.at = at;
    }
    // (the bar of the page is over its right edge)
    ui.set_max_width(ui.available_width() - 10.0);
    ui.label(small(ui, t("A line shows what the places of the table are worth: a berth in a cup, promotion, relegation. It only shows it: who goes up and who goes down is said by the rules. A career in progress shows it too.",
        "Uma linha mostra o que as posições da tabela valem: a vaga numa copa, o acesso, a queda. Ela só mostra: quem sobe e quem cai é dito pelas regras. Uma carreira já gravada também a mostra.")).size(14.0));
    ui.add_space(4.0);
    let Some(table) = all.iter().find(|x| x.at == s.at).or(all.first()) else {
        theme::card(ui, |ui| ui.label(t("This competition has no table: it is all ties.", "Esta competição não tem tabela: é só mata-mata.")));
        return;
    };
    s.at = table.at.clone();
    let table = &Table { cups: cups(form, ui), ..table.clone() };
    let (mut list, own) = model::lines(file, table);
    s.chosen = s.chosen.filter(|k| *k < list.len());
    if let Some(Held::Edge(k, _, places)) = s.held {
        list = model::resized(&list, k, places, table);
    }
    let mut asked = None;
    start(form, ui, &mut s, &all, table, &list, own, &mut asked);
    ui.add_space(4.0);
    agreement(form, ui, table, &list, own, &mut asked);
    for path in [table.lines_at(), table.show_at()] {
        if let Some(f) = schema::find(file, &path).and_then(|p| p.field) {
            form.by_year(ui, f, &path);
        }
    }
    ui.add_space(6.0);

    let opens = model::opens(file, table);
    let all_groups = table.groups.len() > 1 && s.all.unwrap_or(matches!(opens, Some(Groups::Together | Groups::SideBySide)));
    let view = model::view(file, table, &list, own, all_groups, lang);
    let full = ui.available_width() - 18.0;
    let left = full * if full < 800.0 { 0.54 } else { 0.57 };
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 18.0;
        theme::column(ui, left, |ui| {
            ui.horizontal(|ui| ui.label(theme::title(t("As the game shows it", "Como o jogo mostra"), 17.0)));
            drawing(form, ui, &mut s, table, &list, &view, &mut asked);
            ui.add_space(2.0);
            ui.label(small(ui, t("Drag a line up or down. Click on a place to choose its line, and drag a heading to change the order of the columns. This is the end of a season: before it, the letters show only when no result takes the club out of its place.",
                "Arraste uma linha para cima ou para baixo. Clique numa posição para escolher a linha dela, e arraste um cabeçalho para mudar a ordem das colunas. É o fim de uma temporada: antes, as letras só aparecem quando nenhum resultado tira mais o clube da posição.")));
        });
        theme::column(ui, full - left, |ui| {
            lines_of(form, ui, &mut s, table, &list, own, &mut asked);
            ui.add_space(10.0);
            how(form, ui, table, opens, &view, own, &mut asked);
        });
    });
    keys(ui, &mut s, table, &list, &mut asked);
    if ui.input(|i| i.pointer.any_released() || i.key_pressed(Key::Escape)) || !ui.input(|i| i.pointer.any_down()) {
        s.held = None;
    }
    // a table longer than the page goes on by itself while something is held at one of its ends
    if let Some(q) = ui.input(|i| i.pointer.latest_pos()).filter(|_| s.held.is_some()) {
        let seen = ui.clip_rect();
        let by = if q.y < seen.top() + 24.0 { 8.0 } else if q.y > seen.bottom() - 24.0 { -8.0 } else { 0.0 };
        if by != 0.0 {
            ui.scroll_with_delta(Vec2::new(0.0, by));
            ui.ctx().request_repaint();
        }
    }
    if let Some(asked) = asked {
        put(form, &mut s, table, file, asked);
        ui.ctx().request_repaint();
    }
    ui.data_mut(|d| d.insert_temp(id, s));
}

/// The way from another page to the one of a table: the season's ("table"), or a stage's ("stages.3").
pub fn link(form: &mut Form, ui: &mut Ui, at: &str) {
    let text = RichText::new(format!("{} ↗", form.t("Its lines, groups and columns on the screen", "As linhas, os grupos e as colunas dela na tela"))).size(13.5).color(colors(ui).green);
    if ui.add(egui::Button::new(text).frame(false)).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        form.show = Some(format!("{at}.lines"));
    }
}

/// The block of the table without what this page has of it.
pub fn without(table: &Json) -> Json {
    let mut out = table.clone();
    ["lines", "show"].iter().for_each(|k| { out.remove(k); });
    out
}

/// What was asked, in the file. The four older lines (`zones`) give way to the ones of the file.
fn put(form: &mut Form, s: &mut State, table: &Table, file: &Json, asked: Asked) {
    let zones = format!("{}.zones", table.at);
    // nothing said is the game's way, but for a stage that would then be shown as the season's table
    let show = |form: &mut Form, v: Json| match v.is_null() {
        true if table.show_at() != "table.show" && !file.at("table.show").is_null() => form.put(&table.show_at(), crate::hub::json::object([])),
        true => form.take_out(&table.show_at()),
        false => form.put(&table.show_at(), v),
    };
    let mut lines = |form: &mut Form, list: Vec<Json>, chosen: Option<usize>| {
        form.put(&table.lines_at(), list);
        if !file.at(&zones).is_null() {
            form.take_out(&zones);
        }
        s.chosen = chosen;
    };
    match asked {
        Asked::Lines(list, chosen) => lines(form, list, chosen),
        Asked::Both(list, v) => {
            lines(form, list, None);
            show(form, v);
        }
        Asked::Member(member, v) => {
            let k = s.chosen.unwrap_or(0);
            let (list, _) = model::lines(file, table);
            match !file.at(&table.lines_at()).is_null() && !v.is_null() {
                true => form.put(&format!("{}.{k}.{member}", table.lines_at()), v),
                false => form.put(&table.lines_at(), model::changed(&list, k, &member, v)),
            }
        }
        Asked::Show(v) => {
            let was = table.said(file, "show");
            let other = |member: &str| v.get(member) != was.get(member);
            // the drawing goes to what was changed
            if other("groups") {
                (s.all, s.page) = (None, 0);
                if let Some(groups) = &table.within {
                    (s.at, s.chosen) = (if v.has("groups") { groups.clone() } else { "table".to_string() }, None);
                    // (the older way to say it)
                    if !v.has("groups") && file.at("table.screen").str() == Some("groups") {
                        form.take_out("table.screen");
                    }
                }
            } else if ["per_page", "gap", "headings"].into_iter().any(other) {
                (s.all, s.page) = (Some(true), 0);
            }
            show(form, v);
        }
        Asked::Game => {
            for path in [table.lines_at(), table.show_at()].iter().filter(|p| !file.at(p).is_null()) {
                form.take_out(path);
            }
            s.chosen = None;
        }
    }
}

// ----------------------------------------------------------------------------------------------- the top of the page

/// Which table, and what its lines may start from.
#[allow(clippy::too_many_arguments)]
fn start(form: &Form, ui: &mut Ui, s: &mut State, all: &[Table], table: &Table, list: &[Json], own: bool, asked: &mut Option<Asked>) {
    let lang = form.lang;
    let t = |en, pt| pick(lang, en, pt);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
        if all.len() > 1 {
            let groups = |t: &Table| if t.groups.len() > 1 { counted(t.groups.len() as i64, pick(lang, "group", "grupo"), pick(lang, "groups", "grupos")) } else { String::new() };
            let items = || Rc::new(all.iter().map(|t| Item::new(t.at.as_str(), t.name.as_str(), groups(t))).collect());
            if let Some(i) = picker::picker(ui, Id::new((form.key, "which table")), &table.name, 230.0, lang, items) {
                *s = State { at: i.value, ..State::default() };
            }
        }
        ui.label(small(ui, t("Start with", "Começar com")));
        for (id, name) in SETS {
            let set = model::set(id, table);
            let mut text = egui::text::LayoutJob::default();
            for line in &set {
                let of = COLOURS.iter().find(|c| line.get("color").str() == Some(c.name)).map_or(Color32::GRAY, |c| rgb(c.line));
                text.append("■", 0.0, egui::TextFormat::simple(FontId::proportional(11.0), if ui.visuals().dark_mode { of } else { mixed(of, Color32::BLACK, 0.2) }));
            }
            text.append(pick(lang, name.0, name.1), 5.0, egui::TextFormat::simple(FontId::proportional(13.0), colors(ui).text));
            let what = set.iter().zip(model::counts(&set, table)).map(|(l, n)| format!("{}: {}", model::name_of(l, lang), places_said(n, lang))).collect::<Vec<_>>().join("\n");
            if ui.add(egui::Button::new(text)).on_hover_text(what).clicked() {
                *asked = Some(Asked::Lines(set, None));
            }
        }
        let button = |ui: &mut Ui, on: bool, text: &str, tip: &str| ui.add_enabled(on, egui::Button::new(RichText::new(text).size(13.0))).on_hover_text(tip);
        let ruled = model::as_the_rules(list, own, table);
        if button(ui, !own || ruled != list, t("By the rules", "Pelas regras"), t("The champion, the berths in the cups, who goes up and who goes down, with the numbers of the rules: they change with them. Lines of yours keep their names and colours",
            "O campeão, as vagas nas copas, quem sobe e quem cai, com os números das regras: mudam com elas. As suas linhas ficam com os nomes e as cores")).clicked() {
            *asked = Some(Asked::Lines(ruled, None));
        }
        // the other tables of this one first
        let own_tables = all.iter().filter(|t| t.at != table.at && !form.file.at(&t.lines_at()).arr().is_empty()).map(|t| (form.key.to_string(), t.at.clone(), t.name.clone(), pick(lang, "this competition", "esta competição")));
        let others: Vec<(String, String, String, &str)> = own_tables.chain(model::others(form.p, form.key).into_iter().map(|(k, at)| { let name = form.p.name(&k); (k, at, name, "") })).collect();
        let r = button(ui, !others.is_empty(), &format!("{} ⏷", t("Copy from", "Copiar de")), t("The lines and the columns of another competition", "As linhas e as colunas de outra competição"));
        let items = || Rc::new(others.iter().map(|(k, at, name, note)| Item::new(format!("{k} {at}"), name.as_str(), *note)).collect());
        if let Some((k, at)) = picker::open(ui, Id::new((form.key, "copied from")), &r, lang, false, items).as_ref().and_then(|i| i.value.split_once(' ')) {
            if let Some(f) = form.p.file(k) {
                // (what this screen opens on stays, when the other says nothing of it)
                let (show, groups) = (f.at(&format!("{at}.show")), table.said(form.file, "show").get("groups"));
                let show = if show.has("groups") || groups.is_null() { show.clone() } else { model::shown(show, "groups", groups.clone()) };
                *asked = Some(Asked::Both(f.at(&format!("{at}.lines")).arr().to_vec(), show));
            }
        }
        if button(ui, !(own && list.is_empty()), t("No lines", "Sem linhas"), t("The table without a line, a colour or a letter", "A tabela sem nenhuma linha, cor ou letra")).clicked() {
            *asked = Some(Asked::Lines(Vec::new(), None));
        }
        if [table.lines_at(), table.show_at()].iter().any(|path| !form.file.at(path).is_null()) && button(ui, true, &format!("⟲ {}", t("The game's", "Do jogo")), t("Your lines and columns go, and the game's own come back; undo brings yours back",
            "As suas linhas e colunas saem, e voltam as do próprio jogo; desfazer traz as suas de volta")).clicked() {
            *asked = Some(Asked::Game);
        }
    });
}

/// "4 places".
fn places_said(n: i64, lang: Lang) -> String {
    counted(n, pick(lang, "place", "posição"), pick(lang, "places", "posições"))
}

/// What so many clubs of a count of the rules do: "4 go down".
fn does(band: usize, n: i64, table: &Table, lang: Lang) -> String {
    let words = [
        if table.up { ("goes up", "go up", "sobe", "sobem") } else { ("goes through", "go through", "passa de fase", "passam de fase") },
        // (nobody goes up from a cup)
        if table.up { ("plays for promotion", "play for promotion", "joga o acesso", "jogam o acesso") } else { ("goes to the play-off", "go to the play-off", "joga o play-off", "jogam o play-off") },
        ("plays to stay", "play to stay", "joga para ficar", "jogam para ficar"),
        ("goes down", "go down", "cai", "caem"),
    ][band];
    counted(n, pick(lang, words.0, words.2), pick(lang, words.1, words.3))
}

/// What the rules say of this table, with the way there, and where the lines do not say the same.
fn agreement(form: &mut Form, ui: &mut Ui, table: &Table, list: &[Json], own: bool, asked: &mut Option<Asked>) {
    let lang = form.lang;
    let t = |en, pt| pick(lang, en, pt);
    let mut say: Vec<String> = (0..4).filter(|k| table.gives[*k] > 0).map(|k| does(k, table.gives[k], table, lang)).collect();
    if table.champion {
        say.insert(0, t("the first is the champion", "o primeiro é o campeão").to_string());
    }
    if table.by_average > 0 {
        say.push(format!("{} {}", does(3, table.by_average, table, lang), t("by the average of the seasons, from any place", "pela média das temporadas, de qualquer posição")));
    }
    if say.is_empty() {
        say.push(t("nobody goes up or down", "ninguém sobe nem cai").to_string());
    }
    let each = if table.groups.len() > 1 { t(" in each group", " em cada grupo") } else { "" };
    let text = format!("{}{each} {}.", t("By the rules,", "Pelas regras,"), crate::model::say::join(&say, lang));
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(RichText::new(text).size(14.0).color(colors(ui).text));
        let link = RichText::new(format!("{} ↗", t("Change it in the rules", "Mudar nas regras"))).size(13.5).color(colors(ui).green);
        if ui.add(egui::Button::new(link).frame(false)).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            form.show = Some(table.rules.clone());
        }
    });
    // the cups give their places by the ranking, which changes in the career
    let berths = table.berths();
    if !berths.is_empty() {
        let each: Vec<String> = berths.iter().map(|(c, places)| format!("{}, {}", c.name, crate::model::say::positions(&places.iter().map(|n| Json::from(*n)).collect::<Vec<_>>().into(), lang))).collect();
        let text = format!("{} {}.", t("In the cups, by the ranking a career begins with:", "Nas copas, pelo ranking do começo da carreira:"), each.join("; "));
        ui.label(RichText::new(text).size(14.0).color(colors(ui).text));
    }
    let wrong = if own { model::wrong(list, table) } else { Vec::new() };
    if wrong.is_empty() {
        return;
    }
    theme::inner(ui, |ui| ui.horizontal_wrapped(|ui| {
        for w in &wrong {
            ui.label(RichText::new(format!("⚠ {}", not_the_same(w, table, list, lang))).size(14.0).color(colors(ui).yellow)); // with its ⚠
        }
        let missing = wrong.iter().all(|w| w.line.is_none());
        if ui.button(if missing { t("Add the line", "Pôr a linha") } else { t("Fix the line", "Acertar a linha") }).on_hover_text(t("It takes the number of the rules, and follows it when it changes", "Ela fica com o número das regras, e o acompanha quando ele mudar")).clicked() {
            *asked = Some(Asked::Lines(model::by_rules(list, table), None));
        }
    }));
}

/// "By the rules 4 go down, and the line "Relegated" has 3 places."
fn not_the_same(w: &Wrong, table: &Table, list: &[Json], lang: Lang) -> String {
    let rules = match w.rules {
        0 => pick(lang, "nobody goes down", "ninguém cai").to_string(),
        _ => does(w.band, table.gives[w.band], table, lang),
    };
    let line = w.line.and_then(|(k, _)| Some((list.get(k)?, places_said(model::counts(list, table)[k], lang))));
    match (line, lang) {
        (Some((l, places)), Lang::En) => format!("By the rules {rules}, and the line \"{}\" has {places}.", model::name_of(l, lang)),
        (Some((l, places)), Lang::Pt) => format!("Pelas regras {rules}, e a linha \"{}\" tem {places}.", model::name_of(l, lang)),
        (None, Lang::En) => format!("By the rules {rules}, and no line shows it."),
        (None, Lang::Pt) => format!("Pelas regras {rules}, e nenhuma linha mostra isso."),
    }
}

// ---------------------------------------------------------------------------------------------------- the game's table

/// A button of the game's screen: lit at the left and the top, dark at the right and the bottom.
fn button(p: &Painter, at: Rect, fill: Color32) {
    p.rect_filled(at, 0.0, fill);
    let pen = |c| Stroke::new(1.4_f32, c);
    let (light, dark) = (pen(mixed(fill, Color32::WHITE, 0.38)), pen(mixed(fill, Color32::BLACK, 0.68)));
    let at = at.shrink(0.7);
    p.line_segment([at.right_top(), at.right_bottom()], dark);
    p.line_segment([at.left_bottom(), at.right_bottom()], dark);
    p.line_segment([at.left_top(), at.right_top()], light);
    p.line_segment([at.left_top(), at.left_bottom()], light);
}

/// The cups that take clubs by the place in the table, kept while nothing changes in the files.
fn cups(form: &Form, ui: &Ui) -> Vec<Cup> {
    type Kept = Arc<((String, u64, Lang, i32), Vec<Cup>)>;
    let id = Id::new("the cups of the table");
    let of = (form.key.to_string(), form.p.revision, form.lang, form.year);
    if let Some(kept) = ui.data(|d| d.get_temp::<Kept>(id)).filter(|k| k.0 == of) {
        return kept.1.clone();
    }
    let new: Kept = Arc::new((of, model::cups(form.p, form.key, form.year)));
    ui.data_mut(|d| d.insert_temp(id, new.clone()));
    new.1.clone()
}

/// The clubs of a table with their season, kept while nothing changes in the files.
type Season = Arc<((String, String, u64), Vec<Vec<model::Row>>)>;

fn season(form: &Form, ui: &Ui, table: &Table) -> Season {
    let id = Id::new("a season of the table");
    let of = (form.key.to_string(), table.at.clone(), form.p.revision);
    if let Some(kept) = ui.data(|d| d.get_temp::<Season>(id)).filter(|k| k.0 == of) {
        return kept;
    }
    let mut names = model::names(form.p, form.key, table.groups.iter().map(|g| g.clubs as usize).sum()).into_iter();
    let mut clubs: Vec<Vec<String>> = vec![Vec::new(); table.groups.len()];
    // one of the best to each group, then one of the next ones
    for n in 0..table.clubs() {
        clubs.iter_mut().zip(&table.groups).filter(|(_, g)| n < g.clubs).for_each(|(list, _)| list.push(names.next().unwrap_or_default()));
    }
    let new: Season = Arc::new((of, clubs.iter().enumerate().map(|(k, c)| model::season(c, table.games(c.len() as i64), table.points, k)).collect()));
    ui.data_mut(|d| d.insert_temp(id, new.clone()));
    new
}

/// The groups of each page of the game's screen: one, or as many as fit when it has all of them.
fn pages(form: &Form, view: &View, table: &Table) -> Vec<Range<usize>> {
    if view.groups == Groups::One {
        return (0..table.groups.len()).map(|k| k..k + 1).collect();
    }
    let country = form.file.at("identity.nation");
    let others = form.p.files().filter(|(k, f)| is_comp(k) && f.at("identity.nation") == country && !form.p.is_off(k) && !form.p.is_absent(k)).count();
    model::pages(view, table, others)
}

/// The table on the game's screen, with what the mouse does to it.
fn drawing(form: &Form, ui: &mut Ui, s: &mut State, table: &Table, list: &[Json], view: &View, asked: &mut Option<Asked>) {
    let lang = form.lang;
    let t = |en, pt| pick(lang, en, pt);
    let (named, all) = (table.groups.len() > 1, view.groups != Groups::One);
    let pages = pages(form, view, table);
    s.page = s.page.min(pages.len() - 1);
    let page = pages[s.page].clone();
    let most = if view.beside() { 2 * DRAWN } else { DRAWN };
    let shown = page.start..page.end.min(page.start + most);
    let tables: Vec<usize> = table.groups[shown.clone()].iter().map(|g| g.clubs as usize).collect();
    let (plan, rows) = view.plan(&tables, all);
    let season = season(form, ui, table);

    // the sizes of the game's screen, at the width there is
    let gutter = 20.0;
    let full = ui.available_width();
    let inner = full - gutter - 16.0;
    let scale = (inner / 640.0).clamp(0.5, 1.1);
    let (high, letters) = ((21.5 * scale).max(17.0), (15.0 * scale).clamp(10.5, 15.5));
    // the names are larger than the rest, where they have room
    let large = letters * if scale > 0.7 { 1.2 } else { 1.05 };
    let names = view.names();
    // what the screen has under the tables drawn here
    let more = page.end - shown.end;
    let more = match lang {
        _ if more == 0 && (all || table.clubs() > 8) => String::new(),
        _ if more == 0 => t("... and, under it, the matches", "... e, embaixo, os jogos").to_string(),
        Lang::En => format!("... and {} on this page", counted(more as i64, "more group", "more groups")),
        Lang::Pt => format!("... e mais {} nesta página", counted(more as i64, "grupo", "grupos")),
    };
    let font = |size: f32| FontId::proportional(size);
    // the names of the lines, each after a button with its letters, go on to as many rows as they take
    let width_of = |ui: &Ui, text: &str| ui.painter().layout_no_wrap(text.to_string(), font(letters * 0.92), Color32::WHITE).size().x;
    let button_wide = 26.0 * scale.max(0.75);
    let mut legend: Vec<Vec<(Pos2, usize)>> = Vec::new();
    let mut x = f32::INFINITY;
    for (k, (name, _)) in names.iter().enumerate() {
        let w = width_of(ui, name) + button_wide + 18.0;
        if x + w > inner {
            legend.push(Vec::new());
            x = 0.0;
        }
        if let Some(row) = legend.last_mut() {
            row.push((Pos2::new(x, 0.0), k));
        }
        x += w;
    }
    let top = 12.0 + high + 10.0 + high * 1.5 + 8.0;
    let below = legend.len() as f32 * high + if legend.is_empty() { 0.0 } else { 8.0 } + if more.is_empty() { 0.0 } else { high };
    let (whole, r) = ui.allocate_exact_size(Vec2::new(full, top + rows as f32 * high + below + 10.0), Sense::click_and_drag());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, true, t("The table on the game's screen", "A tabela na tela do jogo")));
    let frame = whole.with_min_x(whole.left() + gutter);
    let p = ui.painter_at(whole);
    p.rect_filled(frame, 8.0, Color32::from_rgb(33, 38, 27));
    let area = Rect::from_min_max(frame.min + Vec2::new(8.0, 12.0), frame.max - Vec2::new(8.0, 8.0));
    let write = |at: Pos2, align: Align2, text: &str, size: f32, color: Color32| p.text(at, align, text, font(size), color);

    // the button of the view, the list of the groups and the arrows, which go from one group to the next or turn the pages
    let view_button = Rect::from_min_size(area.min, Vec2::new((118.0 * scale).max(74.0), high));
    button(&p, view_button, rgb(HEADINGS));
    write(view_button.center(), Align2::CENTER_CENTER, t("View  ⏷", "Ver  ⏷"), letters * 0.92, rgb(PALE));
    let mut turns: Vec<(Rect, usize)> = Vec::new();
    let mut x = area.right();
    if named {
        let at = Rect::from_min_max(Pos2::new(x - view_button.width(), area.top()), Pos2::new(x, area.top() + high));
        button(&p, at, rgb(HEADINGS));
        write(at.center(), Align2::CENTER_CENTER, t("Group  ⏷", "Grupo  ⏷"), letters * 0.92, rgb(PALE));
        x = at.left() - 4.0;
        let id = Id::new((form.key, "the list of the groups"));
        let r = ui.interact(at, id, Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, t("Group", "Grupo")));
        let here = |on: bool| if on { "✔" } else { "" };
        let each = table.groups.iter().enumerate().map(|(k, g)| Item::new(k.to_string(), g.name.as_str(), here(!all && k == page.start)));
        let items = || Rc::new(std::iter::once(Item::new("", t("All the groups", "Todos os grupos"), here(all))).chain(each).collect());
        if let Some(i) = picker::open(ui, id, &r, lang, false, items) {
            (s.all, s.page) = (Some(i.value.is_empty()), i.value.parse().unwrap_or(0));
            ui.ctx().request_repaint();
        }
    }
    if pages.len() > 1 {
        let last = pages.len() - 1;
        // (the two for the ends give way in a narrow window)
        let narrow = x - view_button.right() < high * 8.2;
        for (text, to) in [(">>", Some(last)), (">", Some((s.page + 1).min(last))), ("", None), ("<", Some(s.page.saturating_sub(1))), ("<<", Some(0))].into_iter().filter(|(text, _)| !narrow || text.len() < 2) {
            let one = Rect::from_min_max(Pos2::new(x - if to.is_some() { high * 1.15 } else { high * 3.4 }, area.top()), Pos2::new(x, area.top() + high));
            match to {
                Some(to) => {
                    button(&p, one.shrink2(Vec2::new(1.0, 0.0)), rgb(PLACE));
                    write(one.center(), Align2::CENTER_CENTER, text, letters * 0.92, rgb(PALE));
                    turns.push((one, to));
                }
                None => _ = write(one.center(), Align2::CENTER_CENTER, &format!("Pg {}/{}", s.page + 1, pages.len()), letters, rgb(YELLOW)),
            }
            x = one.left();
        }
    }
    let title = Rect::from_min_size(Pos2::new(area.left(), area.top() + high + 10.0), Vec2::new(area.width(), high * 1.5));
    p.rect_filled(title, 0.0, Color32::from_rgb(20, 22, 14));
    let over = match &table.groups[page.start].name {
        _ if all || !named => table.name.clone(),
        group if table.named => format!("{}, {group}", table.name),
        group => group.clone(),
    };
    write(title.center(), Align2::CENTER_CENTER, &over, letters * 1.35, rgb(YELLOW));

    // the grid: the columns by their weights
    let grid = Rect::from_min_max(Pos2::new(area.left(), title.bottom() + 8.0), Pos2::new(area.right(), title.bottom() + 8.0 + rows as f32 * high));
    p.rect_filled(grid.with_max_y(area.bottom()), 0.0, Color32::from_rgb(24, 27, 18));
    let weights = view.weights(false);
    let sum: f32 = weights.iter().map(|w| *w as f32).sum();
    let edges: Vec<f32> = std::iter::once(0.0).chain(weights.iter().scan(0.0, |x, w| { *x += *w as f32; Some(*x) })).map(|x| grid.left() + grid.width() * x / sum).collect();
    let cell = |row: usize, column: usize| Rect::from_min_max(Pos2::new(edges[column], grid.top() + row as f32 * high), Pos2::new(edges[column + 1], grid.top() + (row + 1) as f32 * high));
    let half = |side: usize| view.side(side)..view.side(side) + FIRST_COLUMN + view.columns.len();
    let of_half = |row: usize, side: usize| cell(row, half(side).start).union(cell(row, half(side).end - 1));
    let mut heads: Vec<(Rect, usize)> = Vec::new();
    let mut clubs: Vec<(usize, usize, Rect)> = Vec::new();
    for one in &plan {
        let first = view.side(one.side);
        let group = |g: usize| shown.start + g;
        let mut headings = || for (k, column) in view.columns.iter().enumerate() {
            let at = cell(one.row, first + FIRST_COLUMN + k).shrink2(Vec2::new(0.7, 1.0));
            button(&p, at, rgb(HEADINGS));
            write(at.center(), Align2::CENTER_CENTER, column.heading(lang), letters * 0.9, rgb(PALE));
            heads.push((at, k));
        };
        match one.what {
            What::Headings => headings(),
            What::NameAndHeadings(g) => {
                headings();
                let name = cut(ui, &table.groups[group(g)].name, large, rgb(YELLOW), edges[first + FIRST_COLUMN] - edges[first] - 8.0);
                p.galley(Pos2::new(edges[first] + 4.0, cell(one.row, 0).center().y - name.size().y / 2.0), name, rgb(YELLOW));
            }
            What::Name(g) => _ = write(cell(one.row, first + 2).center(), Align2::CENTER_CENTER, &table.groups[group(g)].name, large, rgb(YELLOW)),
            What::Gap => {}
            What::Line(_, k) => {
                let (at, line) = (of_half(one.row, one.side), &view.lines[k]);
                let (y, pen) = (at.center().y, Stroke::new(1.2_f32, rgb(line.drawn_in)));
                match line.stroke {
                    Some(Trace::Solid) => _ = p.hline(at.x_range(), y, pen),
                    _ => p.extend(egui::Shape::dashed_line(&[Pos2::new(at.left(), y), Pos2::new(at.right(), y)], pen, 4.0 * scale.max(0.8), 2.0 * scale.max(0.8))),
                }
            }
            What::Club(g, place) => {
                let line = view.line_of(place, tables[g]);
                clubs.push((g, place, of_half(one.row, one.side)));
                let row = &season.1[group(g)][place];
                club(ui, &p, &|k| cell(one.row, first + k), row, place, line.map(|k| &view.lines[k]), view, (letters, large), lang);
            }
        }
    }
    if !more.is_empty() {
        write(Pos2::new(grid.center().x, grid.bottom() + high / 2.0), Align2::CENTER_CENTER, &more, letters * 0.95, Color32::from_gray(150));
    }
    let under = grid.bottom() + if more.is_empty() { 0.0 } else { high } + 6.0;
    for (i, row) in legend.iter().enumerate() {
        for (at, k) in row {
            let (name, line) = names[*k];
            let at = Pos2::new(area.left() + 4.0 + at.x, under + (i as f32 + 0.5) * high);
            letters_of(&p, Rect::from_min_max(at - Vec2::new(0.0, high * 0.42), at + Vec2::new(button_wide, high * 0.42)), line, letters * 0.86);
            write(at + Vec2::new(button_wide + 5.0, 0.0), Align2::LEFT_CENTER, name, letters * 0.92, rgb(line.drawn_in));
        }
    }

    // the lines, to be taken by the mouse: their ends in each group, and a bar beside the first ones
    let row_of = |g: usize, place: usize| clubs.iter().find(|c| c.0 == g && c.1 == place).map(|c| c.2);
    let mut ends: Vec<(Rect, usize, usize)> = Vec::new();
    for g in 0..tables.len() {
        for (k, band) in view.bands(tables[g]).into_iter().enumerate().filter(|(_, b)| !b.is_empty()) {
            let at = if view.lines[k].bottom { band.start } else { band.end };
            let near = match (row_of(g, at), at.checked_sub(1).and_then(|a| row_of(g, a))) {
                (Some(below), Some(above)) => Rect::from_x_y_ranges(below.x_range(), above.bottom()..=below.top()),
                (Some(below), None) => Rect::from_x_y_ranges(below.x_range(), below.top()..=below.top()),
                (None, Some(above)) => Rect::from_x_y_ranges(above.x_range(), above.bottom()..=above.bottom()),
                _ => continue,
            };
            ends.push((near.expand2(Vec2::new(0.0, if near.height() < 2.0 { 5.0 } else { 1.0 })), k, g));
            if near.left() > grid.center().x {
                continue; // the second of two groups in a row
            }
            let (Some(a), Some(z)) = (row_of(g, band.start), row_of(g, band.end - 1)) else { continue };
            let on = s.chosen == Some(k);
            let color = if view.lines[k].colour.is_some() { rgb(view.lines[k].drawn_in) } else { Color32::from_gray(150) };
            let x = whole.left() + 9.0;
            p.rect_filled(Rect::from_x_y_ranges(x - if on { 3.5 } else { 2.0 }..=x + if on { 3.5 } else { 2.0 }, a.top() + 2.0..=z.bottom() - 2.0), 3.0, color);
            let knob = Pos2::new(x, near.center().y);
            p.circle(knob, 6.0, color, Stroke::new(1.5_f32, if on { colors(ui).text } else { colors(ui).back }));
            for (from, to) in [(-1.0, -4.0), (1.0, 4.0)] {
                p.add(egui::Shape::convex_polygon(vec![knob + Vec2::new(-2.8, from), knob + Vec2::new(2.8, from), knob + Vec2::new(0.0, to)], Color32::BLACK, Stroke::NONE));
            }
            ends.push((Rect::from_center_size(knob, Vec2::splat(16.0)), k, g));
        }
    }
    // a place for one more line, where the ones there are end
    let mut plus: Vec<(Rect, bool)> = Vec::new();
    if let Some(n) = tables.first() {
        let bands = view.bands(*n);
        let end = |bottom: bool| bands.iter().zip(&view.lines).filter(move |(b, l)| l.bottom == bottom && !b.is_empty()).map(move |(b, _)| if bottom { b.start } else { b.end });
        let (up, down) = (end(false).max().unwrap_or(0), end(true).min().unwrap_or(*n));
        let ways = [(up, false), (down.saturating_sub(1), true)];
        for (place, bottom) in ways.into_iter().take(if down > up + 1 { 2 } else { (down > up) as usize }) {
            if let Some(row) = row_of(0, place) {
                let at = Pos2::new(whole.left() + 9.0, row.center().y + if bottom { -1.0 } else { 1.0 });
                p.circle_stroke(at, 6.0, Stroke::new(1.2_f32, colors(ui).green));
                write(at, Align2::CENTER_CENTER, "➕", 8.0, colors(ui).green);
                plus.push((Rect::from_center_size(at, Vec2::splat(16.0)), bottom));
            }
        }
    }
    if let Some(k) = s.chosen {
        for g in 0..tables.len() {
            if let Some(rows) = clubs.iter().filter(|c| c.0 == g && view.line_of(c.1, tables[g]) == Some(k)).map(|c| c.2).reduce(Rect::union) {
                p.rect_stroke(rows.expand2(Vec2::new(2.0, 1.0)), 2.0, Stroke::new(1.5_f32, Color32::WHITE), StrokeKind::Inside);
            }
        }
    }

    // what the mouse does
    let counts = model::counts(list, table);
    let q = ui.input(|i| i.pointer.latest_pos());
    let hit = |list: &[(Rect, usize)], q: Pos2| list.iter().find(|h| h.0.contains(q)).map(|h| h.1);
    let end_at = |q: Pos2| ends.iter().find(|e| e.0.contains(q)).map(|e| (e.1, e.2));
    let said = |k: usize, g: usize| {
        let band = view.bands(tables[g])[k].clone();
        let (a, z) = (ordinal(band.start as i64 + 1, lang), ordinal(band.end as i64, lang));
        let which = if band.len() == 1 { a } else { format!("{a} {} {z}", t("to", "ao")) };
        format!("{}: {}, {which}", model::name_of(&list[k], lang), places_said(band.len() as i64, lang))
    };
    if r.drag_started() {
        if let Some(q) = ui.input(|i| i.pointer.press_origin()) {
            s.held = end_at(q).map(|(k, g)| Held::Edge(k, g, counts[k])).or_else(|| hit(&heads, q).map(Held::Column));
            if let Some(Held::Edge(k, ..)) = s.held {
                s.chosen = Some(k);
            }
        }
    }
    let tag = |q: Pos2, text: &str| {
        let over = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::new("a line in the hand")));
        let label = over.layout_no_wrap(text.to_string(), font(13.5), Color32::WHITE);
        let size = label.size() + Vec2::new(16.0, 8.0);
        let back = Rect::from_min_size(Pos2::new((q.x + 16.0).min(ui.ctx().screen_rect().right() - size.x - 4.0), q.y - size.y - 4.0), size);
        over.rect_filled(back, 6.0, Color32::from_rgb(0x24, 0x7d, 0x46));
        over.galley(back.min + Vec2::new(8.0, 4.0), label, Color32::WHITE);
    };
    match (s.held.clone(), q) {
        (Some(Held::Edge(k, g, _)), Some(q)) if g < tables.len() && k < list.len() => {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
            // the clubs whose middle is above the mouse are above the line
            let above = clubs.iter().filter(|c| c.0 == g && c.2.center().y < q.y).count() as i64;
            let others: i64 = (0..list.len()).filter(|j| view.lines[*j].bottom == view.lines[k].bottom && if view.lines[k].bottom { *j > k } else { *j < k }).map(|j| counts[j]).sum();
            let places = (if view.lines[k].bottom { tables[g] as i64 - above } else { above } - others).clamp(1, model::most(list, k, table));
            s.held = Some(Held::Edge(k, g, places));
            if let Some(row) = ends.iter().find(|e| e.1 == k && e.2 == g) {
                p.rect_stroke(row.0, 2.0, Stroke::new(1.5_f32, colors(ui).green), StrokeKind::Inside);
            }
            tag(q, &said(k, g));
            if ui.input(|i| i.pointer.any_released()) {
                *asked = Some(Asked::Lines(model::resized(list, k, places, table), Some(k)));
            }
            ui.ctx().request_repaint();
        }
        (Some(Held::Column(from)), Some(q)) => {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            let Some(row) = heads.iter().find(|h| h.1 == from).map(|h| h.0) else { return };
            // of the halves, the one the mouse is over
            let own: Vec<&(Rect, usize)> = heads.iter().filter(|h| (h.0.top() - row.top()).abs() < 1.0 && (h.0.center().x > grid.center().x || !view.beside()) == (q.x > grid.center().x || !view.beside())).collect();
            let to = own.iter().filter(|h| h.0.center().x < q.x).count();
            if let Some(x) = own.get(to).map(|h| h.0.left()).or(own.last().map(|h| h.0.right())) {
                p.vline(x, row.top() - 3.0..=grid.bottom(), Stroke::new(2.0_f32, colors(ui).green));
            }
            tag(q, words::COLUMNS.iter().find(|w| view.columns.get(from) == Column::read(w.0).as_ref()).map_or("", |w| pick(lang, w.1, w.2)));
            if ui.input(|i| i.pointer.any_released()) {
                let mut columns = view.columns.clone();
                let one = columns.remove(from);
                columns.insert(if to > from { to - 1 } else { to }.min(columns.len()), one);
                if columns != view.columns {
                    *asked = Some(Asked::Show(model::shown(table.said(form.file, "show"), "columns", model::of_columns(&columns, view.beside()))));
                }
            }
        }
        (None, Some(q)) if r.hovered() => {
            let turn = turns.iter().find(|x| x.0.contains(q));
            let new = plus.iter().find(|x| x.0.contains(q));
            let on = clubs.iter().find(|c| c.2.contains(q));
            let cursor = match () {
                _ if turn.is_some() || new.is_some() => egui::CursorIcon::PointingHand,
                _ if end_at(q).is_some() => egui::CursorIcon::ResizeVertical,
                _ if hit(&heads, q).is_some() => egui::CursorIcon::Grab,
                _ if on.is_some() => egui::CursorIcon::PointingHand,
                _ => egui::CursorIcon::Default,
            };
            ui.ctx().set_cursor_icon(cursor);
            match (new, end_at(q)) {
                (Some(_), _) => tag(q, t("One more line here", "Mais uma linha aqui")),
                (_, Some((k, g))) => tag(q, &said(k, g)),
                _ => {}
            }
            if r.clicked() {
                if let Some((_, to)) = turn {
                    s.page = *to;
                } else if let Some((_, bottom)) = new {
                    let (list, k) = model::with(list, blank(list, *bottom));
                    s.naming = true;
                    *asked = Some(Asked::Lines(list, Some(k)));
                } else {
                    s.chosen = end_at(q).map(|e| e.0).or_else(|| on.and_then(|c| view.line_of(c.1, tables[c.0])));
                }
            }
        }
        _ => {}
    }
}

/// A new line, of one place, in a colour no other has.
fn blank(list: &[Json], bottom: bool) -> Json {
    let mut line = crate::hub::json::object([("places", 1i64.into()), ("color", model::free_color(list).into())]);
    if bottom {
        line.set("from", "bottom");
    }
    line
}

/// The button with the letters of a line, in its colour: dark red when it has none. The letters are as large as fit.
fn letters_of(p: &Painter, at: Rect, line: &Line, size: f32) {
    let (fill, ink) = line.colour.map_or((rgb(LETTERS), rgb(PALE)), |c| (rgb(c.button), rgb(c.text)));
    button(p, at, fill);
    let text = match &line.mark {
        Some(Mark::Letters(t)) => t.as_str(),
        Some(Mark::Game(t)) => t,
        None => return,
    };
    let wide = p.layout_no_wrap(text.to_string(), FontId::proportional(size), ink).size().x;
    p.text(at.center(), Align2::CENTER_CENTER, text, FontId::proportional(size * (at.width() - 2.0).min(wide) / wide.max(1.0)), ink);
}

/// The row of a club: its place, the letters of its line, its name and its numbers.
#[allow(clippy::too_many_arguments)]
fn club(ui: &Ui, p: &Painter, cell: &dyn Fn(usize) -> Rect, row: &model::Row, place: usize, line: Option<&Line>, view: &View, (letters, large): (f32, f32), lang: Lang) {
    let write = |at: Pos2, text: &str, size: f32, color: Color32| p.text(at, Align2::CENTER_CENTER, text, FontId::proportional(size), color);
    let colour = line.and_then(|l| l.colour);
    let gap = Vec2::new(0.7, 0.8);
    let (own, ink) = colour.map_or((rgb(PLACE), rgb(PALE)), |c| (rgb(c.button), rgb(c.text)));
    let at = cell(0).shrink2(gap);
    button(p, at, own);
    write(at.center(), &ordinal(place as i64 + 1, lang), letters * 0.86, ink);
    if let Some(line) = line.filter(|l| l.mark.is_some()) {
        letters_of(p, cell(1).shrink2(gap), line, letters * 0.86);
    }
    let name = cell(2);
    let text = cut(ui, &row.club, large, rgb(PALE), name.width() - 4.0);
    p.galley(Pos2::new(name.left() + 3.0, name.center().y - text.size().y / 2.0), text, rgb(PALE));
    for (k, column) in view.columns.iter().enumerate() {
        let n = match column {
            Column::Played => row.won + row.drawn + row.lost,
            Column::Won => row.won,
            Column::Drawn => row.drawn,
            Column::Lost => row.lost,
            Column::For => row.scored,
            Column::Against => row.conceded,
            Column::Difference => row.scored - row.conceded,
            Column::Points => row.points,
        };
        let at = cell(FIRST_COLUMN + k).shrink2(gap);
        if *column == Column::Points {
            button(p, at, rgb(POINTS));
        }
        write(at.center(), &n.to_string(), letters, rgb(PALE));
    }
}

// ----------------------------------------------------------------------------------------------------------- the list

/// Every line, from the top of the table down, and what the chosen one is.
fn lines_of(form: &Form, ui: &mut Ui, s: &mut State, table: &Table, list: &[Json], own: bool, asked: &mut Option<Asked>) {
    let lang = form.lang;
    let t = |en, pt| pick(lang, en, pt);
    ui.horizontal(|ui| {
        ui.label(theme::title(t("The lines", "As linhas"), 17.0));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let r = super::form::add_button(ui, t("Line", "Linha")).on_hover_text(t("One of the usual ones, or one of yours", "Uma das de sempre, ou uma sua"));
            let there: Vec<String> = list.iter().map(|l| model::name_of(l, lang)).collect();
            let items = || {
                let own = Item::new("", t("Another one, with a name of yours", "Outra, com um nome seu"), "");
                let ready = READY.iter().map(|r| Item::new(r.id, pick(lang, r.name.0, r.name.1), if there.iter().any(|n| n == pick(lang, r.name.0, r.name.1)) { t("already there", "já está") } else { "" }));
                Rc::new(std::iter::once(own).chain(ready).collect())
            };
            if let Some(i) = picker::open(ui, Id::new((form.key, "a new line of the table")), &r, lang, false, items) {
                // (one that has nothing to follow is of one place)
                let ready = |table: &Table| Some(model::of_ready(&i.value, 1, table)).filter(|l| !l.is_null());
                let line = ready(table).or_else(|| ready(&Table { cups: Vec::new(), ..table.clone() })).unwrap_or_else(|| blank(list, false));
                s.naming = i.value.is_empty();
                let (list, k) = model::with(list, line);
                *asked = Some(Asked::Lines(list, Some(k)));
            }
        });
    });
    if !own {
        ui.label(small(ui, t("These are the game's own. Change one, or start with a set above, and they become yours.", "Estas são as do próprio jogo. Mude uma, ou comece com um conjunto acima, e elas passam a ser suas.")));
    }
    let c = colors(ui);
    let (top, bottom) = model::in_order(list);
    // the lines, with the places that have none between the two parts
    let rows: Vec<Option<usize>> = top.iter().map(|k| Some(*k)).chain([None]).chain(bottom.iter().map(|k| Some(*k))).collect();
    let view = model::view(form.file, table, list, own, false, lang);
    let bands = view.bands(table.clubs() as usize);
    let all = egui::Frame::new().fill(c.card).corner_radius(10.0).stroke(Stroke::new(1.0_f32, c.line)).inner_margin(4.0).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let (area, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), rows.len() as f32 * HIGH), Sense::hover());
        for (i, k) in rows.iter().enumerate() {
            let rect = Rect::from_min_size(area.min + Vec2::new(0.0, i as f32 * HIGH), Vec2::new(area.width(), HIGH));
            match k {
                None => {
                    let (a, z) = (top.iter().map(|k| bands[*k].end).max().unwrap_or(0), bottom.iter().map(|k| bands[*k].start).min().unwrap_or(table.clubs() as usize));
                    let text = match () {
                        _ if a >= z => t("every place has a line", "todas as posições têm linha").to_string(),
                        _ if a + 1 == z => format!("{}: {}", ordinal(z as i64, lang), t("no line", "sem linha")),
                        _ => format!("{} {} {}: {}", ordinal(a as i64 + 1, lang), t("to", "ao"), ordinal(z as i64, lang), t("no line", "sem linha")),
                    };
                    let label = cut(ui, &text, 12.0, c.grey, rect.width() - 40.0);
                    let end = rect.left() + 20.0 + label.size().x;
                    ui.painter().galley(Pos2::new(rect.left() + 20.0, rect.center().y - label.size().y / 2.0), label, c.grey);
                    ui.painter().hline(end + 8.0..=rect.right() - 10.0, rect.center().y, Stroke::new(1.0_f32, c.line));
                }
                Some(k) => row(form, ui, s, table, list, *k, rect, bands[*k].clone(), asked),
            }
        }
        // a line in the hand goes above or below another one
        if let (Some(Held::Row(from)), Some(q)) = (s.held.clone(), ui.input(|i| i.pointer.latest_pos())) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            if !area.expand(HIGH).contains(q) {
                return; // let go far from the list, it stays where it was
            }
            let to = (((q.y - area.top()) / HIGH).round().max(0.0) as usize).min(rows.len());
            ui.painter().hline(area.left() + 6.0..=area.right() - 6.0, area.top() + to as f32 * HIGH, Stroke::new(2.0_f32, c.green));
            if ui.input(|i| i.pointer.any_released()) && from < list.len() {
                let low = to > top.len();
                let (new, k) = model::moved(list, from, low, if low { to - top.len() - 1 } else { to });
                *asked = Some(Asked::Lines(new, Some(k)));
            }
        }
    }).response.rect;
    let at = table.said_at(form.file, "lines");
    form.notes(ui, &at, true);
    form.mark(ui, &at, all);
    match s.chosen {
        Some(k) => details(form, ui, s, table, list, k, asked),
        None if !list.is_empty() => _ = ui.label(small(ui, t("Click on a line to change its name, its colour or its letters.", "Clique numa linha para mudar o nome, a cor ou as letras dela."))),
        None => {}
    }
}

/// A line of the list: its colour, letters and name, and how many places it has.
#[allow(clippy::too_many_arguments)]
fn row(form: &Form, ui: &mut Ui, s: &mut State, table: &Table, list: &[Json], k: usize, rect: Rect, band: Range<usize>, asked: &mut Option<Asked>) {
    let lang = form.lang;
    let t = |en, pt| pick(lang, en, pt);
    let (c, line) = (colors(ui), &list[k]);
    let r = ui.interact(rect, Id::new((form.key, "a line of the list", k)), Sense::click_and_drag());
    r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, s.chosen == Some(k), model::name_of(line, lang)));
    let (on, over) = (s.chosen == Some(k), ui.rect_contains_pointer(rect) && s.held.is_none());
    if r.clicked() {
        s.chosen = Some(k);
    }
    if r.double_clicked() {
        (s.chosen, s.naming) = (Some(k), true);
    }
    if r.drag_started() {
        (s.chosen, s.held) = (Some(k), Some(Held::Row(k)));
    }
    if over {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }
    let p = ui.painter().clone();
    if on || over {
        p.rect_filled(rect.shrink2(Vec2::new(0.0, 1.0)), 6.0, if on { c.chosen } else { c.inner });
    }
    let ink = if on { ui.visuals().selection.stroke.color } else { c.text };
    let grey = if on { ink.gamma_multiply(0.75) } else { c.grey };
    for (dx, dy) in [(0.0, -4.0), (0.0, 0.0), (0.0, 4.0), (4.0, -4.0), (4.0, 0.0), (4.0, 4.0)] {
        p.circle_filled(rect.left_center() + Vec2::new(7.0 + dx, dy), 1.1, grey);
    }
    // the button of the game with its letters
    let mark = Rect::from_center_size(rect.left_center() + Vec2::new(36.0, 0.0), Vec2::new(32.0, 19.0));
    let colour = COLOURS.iter().find(|x| line.get("color").str() == Some(x.name));
    button(&p, mark, colour.map_or(rgb(if line.has("mark") { LETTERS } else { PLACE }), |x| rgb(x.button)));
    p.text(mark.center(), Align2::CENTER_CENTER, crate::hub::menu::text(line.get("mark"), lang).unwrap_or(""), FontId::proportional(12.0), colour.map_or(rgb(PALE), |x| rgb(x.text)));
    // the places at the right, one more or one less
    let mut end = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(Vec2::new(4.0, 2.0))).layout(Layout::right_to_left(Align::Center)).id_salt(("the end of a line", k)));
    end.spacing_mut().item_spacing.x = 0.0;
    if theme::mini(&mut end, "✖", t("Take the line out (Delete)", "Tirar a linha (Delete)"), 22.0, (!on && !over).then_some(Color32::TRANSPARENT)).clicked() {
        let mut new = list.to_vec();
        new.remove(k);
        *asked = Some(Asked::Lines(new, None));
    }
    let n = model::counts(list, table)[k];
    let follows = follows(line, lang);
    if theme::mini(&mut end, "+", t("One more place", "Mais uma posição"), 22.0, Some(if n < model::most(list, k, table) { ink } else { c.line })).clicked() {
        *asked = Some(Asked::Lines(model::resized(list, k, n + 1, table), Some(k)));
    }
    let number = end.add_sized([22.0, 22.0], egui::Label::new(RichText::new(n.to_string()).size(14.5).color(ink)).sense(Sense::hover()));
    if follows.is_some() {
        number.on_hover_text(t("It changes by itself, with the rules or with the ranking of the countries", "Muda sozinho, com as regras ou com o ranking dos países"));
    }
    if theme::mini(&mut end, "−", t("One place fewer", "Menos uma posição"), 22.0, Some(if n > 1 { ink } else { c.line })).clicked() && n > 1 {
        *asked = Some(Asked::Lines(model::resized(list, k, n - 1, table), Some(k)));
    }
    let right = end.min_rect().left() - 4.0;
    let left = mark.right() + 8.0;
    let name = cut(ui, &model::name_of(line, lang), 14.0, ink, (right - left).max(20.0));
    let used = left + name.size().x;
    p.galley(Pos2::new(left, rect.center().y - name.size().y / 2.0), name, ink);
    let which = match band.len() {
        0 => t("not shown", "não aparece").to_string(),
        1 => ordinal(band.start as i64 + 1, lang),
        _ => format!("{} {} {}", ordinal(band.start as i64 + 1, lang), t("to", "ao"), ordinal(band.end as i64, lang)),
    };
    let which = follows.map_or(which.clone(), |by| format!("{which} · {by}"));
    if right - used > 50.0 {
        let text = cut(ui, &which, 12.0, grey, right - used - 8.0);
        p.galley(Pos2::new(used + 8.0, rect.center().y - text.size().y / 2.0), text, grey);
    }
    form.mark_whole(ui, &format!("{}.{k}", table.said_at(form.file, "lines")), rect);
}

/// What gives a line its number, when it is not the person.
fn follows(line: &Json, lang: Lang) -> Option<&'static str> {
    match line.get("places") {
        Json::Str(_) => Some(pick(lang, "by the rules", "pelas regras")),
        v if v.has("cup") => Some(pick(lang, "by the cup", "pela copa")),
        _ => None,
    }
}

/// What the chosen line is: everything but the name and the letters is chosen, not typed.
fn details(form: &Form, ui: &mut Ui, s: &mut State, table: &Table, list: &[Json], k: usize, asked: &mut Option<Asked>) {
    let lang = form.lang;
    let t = |en, pt| pick(lang, en, pt);
    let line = &list[k];
    let naming = std::mem::take(&mut s.naming);
    ui.add_space(4.0);
    theme::inner(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 5.0;
        let full = ui.available_width();
        let beside = (full * 0.27).clamp(62.0, 104.0);
        // a name at the left, and what is chosen at the right
        let field = |ui: &mut Ui, name: &str, body: &mut dyn FnMut(&mut Ui)| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                theme::beside(ui, beside, small(ui, name));
                theme::column(ui, full - beside - 8.0, |ui| body(ui));
            });
        };
        // the two languages of a text, the second one when it is another
        let mut typed = None;
        let mut text = |ui: &mut Ui, member: &'static str, most: usize, focus: bool, hint: &str| {
            let was = model::texts(line.get(member));
            let mut now = was.clone();
            let room = ui.available_width();
            let mut one = |ui: &mut Ui, i: usize, width: f32| {
                if i == 1 {
                    ui.label(small(ui, "EN"));
                }
                let id = Id::new((form.key, "the text of a line", member, i));
                let r = ui.add(TextEdit::singleline(&mut now[i]).id(id).char_limit(most).hint_text(if i == 0 { hint } else { was[0].as_str() }).desired_width(width).margin(egui::Margin::symmetric(7, 4)));
                if i == 0 && focus {
                    r.request_focus();
                }
            };
            // a name has a row for each language where the two do not fit in one
            let rows: &[(&[usize], f32)] = match most < 10 {
                true => &[(&[0, 1], 44.0)],
                false if room < 240.0 => &[(&[0], room - 16.0), (&[1], room - 44.0)],
                false => &[(&[0, 1], (room - 34.0) / 2.0 - 16.0)],
            };
            for (languages, width) in rows {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    languages.iter().for_each(|i| one(ui, *i, *width));
                });
            }
            if now != was {
                // one language alone goes to its own place, so that what is typed is one step
                let of_one = line.get(member).members().len() == 2;
                typed = Some(match (of_one, now[0] != was[0]) {
                    (true, first) if now.iter().all(|t| !t.is_empty()) => Asked::Member(format!("{member}.{}", if first { "pt" } else { "en" }), now[!first as usize].as_str().into()),
                    _ => Asked::Member(member.to_string(), model::of_texts([&now[0], &now[1]])),
                });
            }
        };
        field(ui, t("Name", "Nome"), &mut |ui| text(ui, "name", 40, naming, t("Name", "Nome")));
        let mut chosen = None;
        field(ui, t("Letters", "Letras"), &mut |ui| {
            text(ui, "mark", 3, false, "");
            let mut on = line.get("always").bool() == Some(true);
            if theme::check(ui, &mut on, false, RichText::new(t("from the first day", "desde o primeiro dia")).size(13.0)).on_hover_text(t("Without it, the letters show when no result takes the club out of these places", "Sem isto, as letras aparecem quando nenhum resultado tira mais o clube destas posições")).clicked() {
                chosen = Some((model::changed(list, k, "always", if on { true.into() } else { Json::Null }), k));
            }
        });
        let mut choose = |member: &str, v: Json| chosen = Some((model::changed(list, k, member, v), k));
        field(ui, t("Colour", "Cor"), &mut |ui| ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(4.0);
            for w in words::COLOURS {
                let (rect, r) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                let on = line.get("color").str() == Some(w.0);
                let color = COLOURS.iter().find(|c| c.name == w.0).map_or(Color32::GRAY, |c| rgb(c.button));
                ui.painter().rect_filled(rect.shrink(2.0), 4.0, color);
                if on || r.hovered() || r.has_focus() {
                    ui.painter().rect_stroke(rect.shrink(0.5), 5.0, Stroke::new(if on { 2.0_f32 } else { 1.0 }, colors(ui).text), StrokeKind::Inside);
                }
                r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, on, pick(lang, w.1, w.2)));
                if r.on_hover_text(pick(lang, w.1, w.2)).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    choose("color", w.0.into());
                }
            }
            if theme::mini(ui, "✖", t("No colour: the game's blue", "Sem cor: o azul do jogo"), 22.0, None).clicked() {
                choose("color", Json::Null);
            }
        }).inner);
        field(ui, t("Places", "Posições"), &mut |ui| {
            // a number, a count of the rules, or what the table gives in a cup from the lines above down
            let now = line.get("places");
            let counted = |v: &Json| model::counts(&model::changed(list, k, "places", v.clone()), table)[k];
            let cups = table.by_the_cups();
            let cup = |id: &str, main: bool| {
                let name = table.cups.iter().find(|c| c.id == id).map_or_else(|| form.p.name(id), |c| c.name.clone());
                format!("{}: {name}", if main { t("The direct berths", "As vagas diretas") } else { t("The berths", "As vagas") })
            };
            let shown = match now {
                Json::Str(w) => COUNTS.iter().position(|c| c == w).map_or(w.clone(), |i| format!("{} ({})", t("By the rules", "Pelas regras"), does(i, table.gives[i], table, lang))),
                v if v.has("cup") => cup(v.get("cup").str().unwrap_or(""), v.has("round")),
                _ => t("A number of yours", "Um número seu").to_string(),
            };
            let ways: Vec<(Json, String)> = words::OF_THE_RULES.iter().map(|w| (Json::from(w.0), pick(lang, w.1, w.2).to_string())).chain(cups.iter().map(|(c, v, main)| (v.clone(), cup(&c.id, *main)))).collect();
            let items = || Rc::new(std::iter::once(Item::new("", t("A number of yours", "Um número seu"), "")).chain(ways.iter().enumerate().map(|(i, (v, name))| Item::new(i.to_string(), name.as_str(), format!("{} {}", t("now", "agora"), counted(v))))).collect());
            let width = ui.available_width();
            if let Some(i) = picker::picker(ui, Id::new((form.key, "places by the rules")), RichText::new(shown).size(13.5), width, lang, items) {
                let way = i.value.parse::<usize>().ok().and_then(|i| ways.get(i));
                choose("places", way.map_or_else(|| counted(now).max(1).into(), |w| w.0.clone()));
            }
        });
        field(ui, t("Stroke", "Traço"), &mut |ui| {
            let mut now = line.get("line").str().unwrap_or("dashed").to_string();
            let was = now.clone();
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(4.0);
                for (w, name) in [("dashed", t("dashed", "tracejado")), ("solid", t("solid", "cheio")), ("none", t("none", "nenhum"))] {
                    let on = now == w;
                    let text = RichText::new(name).size(13.0).color(if on { ui.visuals().selection.stroke.color } else { colors(ui).text });
                    if ui.add(egui::Button::new(text).fill(if on { colors(ui).chosen } else { colors(ui).button })).clicked() {
                        now = w.to_string();
                    }
                }
            });
            if now != was {
                choose("line", if now == "dashed" { Json::Null } else { now.into() });
            }
        });
        let mut moved = None;
        field(ui, t("Counted", "Contada"), &mut |ui| {
            let low = model::from_bottom(line);
            let mut now = low;
            theme::choice(ui, &mut now, &[(false, t("from the first", "do primeiro")), (true, t("from the last", "do último"))]);
            if now != low {
                moved = Some(model::moved(list, k, now, if now { 0 } else { usize::MAX }));
            }
        });
        if let Some(new) = chosen.or(moved).map(|(new, k)| Asked::Lines(new, Some(k))).or(typed) {
            *asked = Some(new);
        }
    });
}

// ----------------------------------------------------------------------------------------- the groups and the columns

/// How the groups come, which columns there are, and the names of the lines under the table.
fn how(form: &Form, ui: &mut Ui, table: &Table, opens: Option<Groups>, view: &View, own: bool, asked: &mut Option<Asked>) {
    let lang = form.lang;
    let t = |en, pt| pick(lang, en, pt);
    let show = table.said(form.file, "show");
    let mut put = |member: &str, v: Json| *asked = Some(Asked::Show(model::shown(show, member, v)));
    let (groups, within) = (table.groups.len() > 1, table.within.is_some());
    ui.label(theme::title(if groups || within { t("The groups and the columns", "Os grupos e as colunas") } else { t("The columns", "As colunas") }, 17.0));
    let whole = theme::inner(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        if groups || within {
            ui.label(RichText::new(t("The game's screen opens on", "A tela do jogo abre em")).size(13.5));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(6.0);
                let ways = [(None, Json::Null, t("The overall table", "Tabela geral")), (Some(Groups::One), "one".into(), t("One group", "Um grupo")), (Some(Groups::Together), "together".into(), t("All of them", "Todos juntos")),
                    (Some(Groups::SideBySide), "side_by_side".into(), t("Side by side", "Lado a lado"))];
                for (is, word, name) in ways.into_iter().filter(|w| within || w.0.is_some()) {
                    if picture(ui, is, name, opens == is) && opens != is {
                        put("groups", word);
                    }
                }
            });
            if groups {
                ui.label(small(ui, t("There, the Group button goes to any of the groups, and to all of them.", "Lá, o botão Grupo vai a qualquer um dos grupos, e a todos.")));
                ui.add_space(2.0);
                ui.label(RichText::new(t("On the screen with all of them", "Na tela com todos")).size(13.5));
                setting(ui, t("On a page", "Por página"), &mut |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    let n = view.per_page.map_or(0, |n| n as i64);
                    if theme::mini(ui, "+", t("One more", "Mais um"), 24.0, None).clicked() {
                        put("per_page", (n + 1).min(16).into());
                    }
                    ui.label(RichText::new(if n == 0 { t("as many as fit", "quantos couberem").to_string() } else { n.to_string() }).size(13.5));
                    if theme::mini(ui, "−", t("One fewer; at the end, as many as fit", "Menos um; no fim, quantos couberem"), 24.0, None).clicked() && n > 0 {
                        put("per_page", if n == 1 { Json::Null } else { (n - 1).into() });
                    }
                });
                setting(ui, t("Space between the groups", "Espaço entre os grupos"), &mut |ui| {
                    if theme::switch(ui, view.gap, true).clicked() {
                        put("gap", if view.gap { false.into() } else { Json::Null });
                    }
                });
                setting(ui, t("Headings in each group", "Cabeçalhos em cada grupo"), &mut |ui| {
                    if theme::switch(ui, view.each, true).on_hover_text(t("On, each group has its name and the headings in one row; off, the headings are only at the top", "Ligado, cada grupo tem o nome e os cabeçalhos numa linha; desligado, os cabeçalhos ficam só no alto")).clicked() {
                        put("headings", if view.each { "once".into() } else { Json::Null });
                    }
                });
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(4.0);
            // the ones shown in their order, then the others
            let all = words::COLUMNS.iter().filter_map(|w| Some((Column::read(w.0)?, w)));
            let word = |c: &Column| all.clone().find(|x| x.0 == *c).map(|x| x.1);
            let off = all.clone().filter(|x| !view.columns.contains(&x.0)).map(|x| x.0);
            for column in view.columns.iter().copied().chain(off) {
                let Some(w) = word(&column) else { continue };
                let on = view.columns.contains(&column);
                let c = colors(ui);
                let text = RichText::new(format!("{} {}", if on { "✔" } else { "➕" }, pick(lang, w.1, w.2))).size(13.0).color(if on { ui.visuals().selection.stroke.color } else { c.grey });
                let full = !on && view.beside() && view.columns.len() >= MOST_BESIDE;
                let r = ui.add_enabled(!full && !(on && view.columns.len() == 1), egui::Button::new(text).fill(if on { c.chosen } else { c.button }));
                if r.on_hover_text(if on { t("Shown: a click takes it out", "Aparece: um clique a tira") } else { t("Not shown: a click puts it in", "Não aparece: um clique a põe") }).on_disabled_hover_text(t("Two groups in a row have room for four", "Dois grupos lado a lado têm lugar para quatro")).clicked() {
                    let mut new = view.columns.clone();
                    match on {
                        true => new.retain(|x| *x != column),
                        // before the points, when they are the last ones
                        false => new.insert(new.len() - (new.last() == Some(&Column::Points)) as usize, column),
                    }
                    put("columns", model::of_columns(&new, view.beside()));
                }
            }
        });
        setting(ui, t("Names of the lines under the table", "Nomes das linhas embaixo da tabela"), &mut |ui| {
            if theme::switch(ui, view.legend, own && view.lines.iter().any(|l| l.name.is_some())).clicked() {
                put("legend", if view.legend { false.into() } else { Json::Null });
            }
        });
        form.notes(ui, &table.show_at(), true);
    }).response.rect;
    form.mark_whole(ui, &table.show_at(), whole);
}

/// A name, in as much room as is left of what is at its right.
fn setting(ui: &mut Ui, name: &str, body: &mut dyn FnMut(&mut Ui)) {
    ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), 26.0), Layout::right_to_left(Align::Center), |ui| {
        body(ui);
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(egui::Label::new(RichText::new(name).size(13.5)).wrap()));
    });
}

/// A button with a small picture of how the groups come.
fn picture(ui: &mut Ui, groups: Option<Groups>, name: &str, on: bool) -> bool {
    let c = colors(ui);
    let text = ui.painter().layout_no_wrap(name.to_string(), FontId::proportional(12.5), if on { ui.visuals().selection.stroke.color } else { c.text });
    let (rect, r) = ui.allocate_exact_size(Vec2::new(text.size().x.max(48.0) + 16.0, 62.0), Sense::click());
    r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, on, name));
    let p = ui.painter();
    p.rect(rect, 7.0, if on { c.chosen } else { c.button }, Stroke::new(1.0_f32, if r.hovered() || r.has_focus() { c.green } else { c.line }), StrokeKind::Inside);
    let table = |x: f32, y: f32, w: f32, n: usize| {
        p.rect_filled(Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 3.0)), 0.0, rgb(YELLOW));
        for i in 0..n {
            let y = y + 5.0 + i as f32 * 4.0;
            p.rect_filled(Rect::from_min_size(Pos2::new(x, y), Vec2::new(5.0, 3.0)), 0.0, Color32::from_rgb(70, 90, 230));
            p.rect_filled(Rect::from_min_size(Pos2::new(x + 6.0, y), Vec2::new(w - 6.0, 3.0)), 0.0, Color32::from_gray(150));
        }
    };
    let (x, y) = (rect.center().x, rect.top() + 7.0);
    p.rect_filled(Rect::from_min_size(Pos2::new(x - 22.0, y - 1.0), Vec2::new(44.0, 34.0)), 2.0, Color32::from_rgb(33, 38, 27));
    match groups {
        None => table(x - 19.0, y, 38.0, 7),
        Some(Groups::One) => table(x - 19.0, y + 6.0, 38.0, 4),
        Some(Groups::Together) => { table(x - 19.0, y + 1.0, 38.0, 2); table(x - 19.0, y + 17.0, 38.0, 2); }
        Some(Groups::SideBySide) => { table(x - 20.0, y + 6.0, 19.0, 4); table(x + 1.0, y + 6.0, 19.0, 4); }
    }
    p.galley(Pos2::new(x - text.size().x / 2.0, rect.bottom() - text.size().y - 5.0), text, c.text);
    r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// The keys, while no field has them: the arrows choose, with Ctrl they move the line, + and - change its places and Delete
/// takes it out.
fn keys(ui: &Ui, s: &mut State, table: &Table, list: &[Json], asked: &mut Option<Asked>) {
    if ui.ctx().wants_keyboard_input() || list.is_empty() || asked.is_some() {
        return;
    }
    let pressed = |modifiers: Modifiers, key: Key| ui.input_mut(|i| i.consume_key(modifiers, key));
    let (top, bottom) = model::in_order(list);
    let order: Vec<usize> = top.iter().chain(&bottom).copied().collect();
    let Some(k) = s.chosen else { return };
    let at = order.iter().position(|x| *x == k).unwrap_or(0);
    let n = model::counts(list, table)[k];
    let low = model::from_bottom(&list[k]);
    let within = if low { at - top.len() } else { at };
    let lines = |x: (Vec<Json>, usize)| Some(Asked::Lines(x.0, Some(x.1)));
    match () {
        _ if pressed(Modifiers::COMMAND, Key::ArrowUp) => *asked = lines(if low && within == 0 { model::moved(list, k, false, usize::MAX) } else { model::moved(list, k, low, within.saturating_sub(1)) }),
        _ if pressed(Modifiers::COMMAND, Key::ArrowDown) => *asked = lines(if !low && within + 1 == top.len() { model::moved(list, k, true, 0) } else { model::moved(list, k, low, within + 2) }),
        _ if pressed(Modifiers::NONE, Key::ArrowUp) => s.chosen = Some(order[at.saturating_sub(1)]),
        _ if pressed(Modifiers::NONE, Key::ArrowDown) => s.chosen = Some(order[(at + 1).min(order.len() - 1)]),
        _ if pressed(Modifiers::NONE, Key::Plus) => *asked = lines((model::resized(list, k, n + 1, table), k)),
        _ if pressed(Modifiers::NONE, Key::Minus) && n > 1 => *asked = lines((model::resized(list, k, n - 1, table), k)),
        _ if pressed(Modifiers::NONE, Key::F2) => s.naming = true,
        _ if pressed(Modifiers::NONE, Key::Delete) => {
            let mut new = list.to_vec();
            new.remove(k);
            *asked = Some(Asked::Lines(new, None));
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::capture::Capture;
    use crate::ui::{App, Page};
    use eframe::egui::{epaint::ClippedShape, Event, PointerButton, RawInput, Shape};

    /// The editor with a hand on the mouse and on the keys.
    struct Hand {
        ctx: egui::Context,
        app: App,
        time: f64,
    }

    impl Hand {
        fn new() -> Hand {
            let ctx = egui::Context::default();
            let mut app = App::new(&ctx, Some(Capture::default()));
            ctx.all_styles_mut(|s| s.scroll_animation = egui::style::ScrollAnimation::none());
            app.lang = Lang::En;
            Hand { ctx, app, time: 0.0 }
        }

        fn run(&mut self, events: Vec<Event>) -> Vec<ClippedShape> {
            let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 1500.0));
            let app = &mut self.app;
            self.time += 0.02;
            self.ctx.run(RawInput { screen_rect: Some(screen), events, time: Some(self.time), ..Default::default() }, |ctx| {
                app.refresh();
                app.keys(ctx);
                egui::CentralPanel::default().show(ctx, |ui| app.centre(ui));
            }).shapes
        }

        fn texts(&mut self) -> Vec<(String, Pos2)> {
            let shapes = (0..3).map(|_| self.run(Vec::new())).last().unwrap();
            shapes.iter().filter_map(|s| if let Shape::Text(t) = &s.shape { Some((t.galley.text().to_string(), t.pos + t.galley.size() / 2.0)) } else { None }).collect()
        }

        fn place(&mut self, text: &str) -> Pos2 {
            let all = self.texts();
            all.iter().rfind(|t| t.0 == text).unwrap_or_else(|| panic!("no {text} in {:?}", all.iter().map(|t| &t.0).collect::<Vec<_>>())).1
        }

        /// A line in the list, whose row has the buttons of the places.
        fn row(&mut self, name: &str) -> Pos2 {
            let all = self.texts();
            all.iter().find(|t| t.0 == name && all.iter().any(|m| m.0 == "−" && (m.1.y - t.1.y).abs() < 4.0)).unwrap_or_else(|| panic!("no {name} in the list")).1
        }

        fn shows(&mut self, text: &str) -> bool {
            self.texts().iter().any(|t| t.0.contains(text))
        }

        fn press(&mut self, pos: Pos2, pressed: bool) {
            self.run(vec![Event::PointerMoved(pos), Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
        }

        fn click(&mut self, pos: Pos2) {
            self.time += 1.0; // or two clicks are a double one
            self.press(pos, true);
            self.press(pos, false);
            self.run(Vec::new());
        }

        fn drag(&mut self, from: Pos2, to: Pos2) {
            self.run(vec![Event::PointerMoved(from)]);
            self.press(from, true);
            for i in 1..=6 {
                self.run(vec![Event::PointerMoved(from + (to - from) * (i as f32 / 6.0))]);
            }
            self.press(to, false);
            self.run(Vec::new());
        }

        fn key(&mut self, key: Key, modifiers: Modifiers) {
            self.run(vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }]);
            self.run(Vec::new());
        }

        /// The letters and the places of each line in the file.
        fn lines(&self) -> String {
            let list = self.app.project.file("eng_prm").unwrap().at("table.lines").arr();
            list.iter().map(|l| format!("{}{}", crate::hub::menu::text(l.get("mark"), Lang::En).unwrap_or("?"), l.get("places").str().map_or_else(|| l.get("places").int().unwrap().to_string(), |w| format!(" {w}")))).collect::<Vec<_>>().join(" ")
        }

        fn show(&self) -> &Json {
            self.app.project.file("eng_prm").unwrap().at("table.show")
        }
    }

    /// The lines of a table laid out with the mouse: a ready set, a line dragged in the table and one in the list, a heading, a
    /// line that does not agree with the rules put right, and all of it undone.
    #[test]
    fn the_lines_with_the_mouse() {
        let mut h = Hand::new();
        h.app.go("eng_prm", "table.lines");
        assert_eq!(h.app.page, Page::File("eng_prm".into(), "screen"));
        assert!(h.shows("By the rules, the first is the champion and 3 go down.") && h.shows("the game's own"));
        let set = h.place("■■■■■Brazilian league");
        h.click(set);
        assert_eq!(h.lines(), "C1 L3 PL1 S6 R relegated");
        // the line under the 4th place is let go two places down, and the ones after it go along
        let (third, fourth) = (h.place("3rd"), h.place("4th"));
        let row = fourth.y - third.y;
        let line = Pos2::new(fourth.x + 60.0, fourth.y + row);
        h.drag(line, Pos2::new(line.x, fourth.y + 3.2 * row));
        assert_eq!(h.lines(), "C1 L5 PL1 S6 R relegated");
        assert!(h.shows("2nd to 6th"));
        // the one drag is one step back
        h.key(Key::Z, Modifiers { ctrl: true, command: true, ..Modifiers::NONE });
        assert_eq!(h.lines(), "C1 L3 PL1 S6 R relegated");
        // in the list, above another one, and to the end of the table
        let (from, to) = (h.row("Sudamericana"), h.row("Libertadores"));
        h.drag(from, to - Vec2::new(0.0, 10.0));
        assert_eq!(h.lines(), "C1 S6 L3 PL1 R relegated");
        let (from, to) = (h.row("Champions"), h.row("Relegated"));
        h.drag(from, to - Vec2::new(0.0, 10.0));
        assert_eq!(h.lines(), "S6 L3 PL1 C1 R relegated");
        assert_eq!(h.app.project.file("eng_prm").unwrap().at("table.lines.3.from").str(), Some("bottom"));
        h.key(Key::Z, Modifiers { ctrl: true, command: true, ..Modifiers::NONE });
        // a heading before all the others: the points come first
        let (from, to) = (h.place("Pts"), h.place("Pld"));
        h.drag(from, to - Vec2::new(12.0, 0.0));
        assert_eq!(h.show().at("columns.0").str(), Some("points"));
        let difference = h.place("➕ Goal difference");
        h.click(difference);
        assert_eq!(h.show().get("columns").arr().len(), 8);
        // a line of the list is chosen, and the keys are for it
        let own = h.row("Sudamericana");
        h.click(own);

        h.key(Key::Minus, Modifiers::NONE);
        assert_eq!(h.lines(), "C1 S5 L3 PL1 R relegated");
        h.key(Key::Delete, Modifiers::NONE);
        assert_eq!(h.lines(), "C1 L3 PL1 R relegated");
        // two go down by the line, and three by the rules
        let own = h.row("Relegated");
        h.click(own);
        h.key(Key::Minus, Modifiers::NONE);
        assert!(h.lines().ends_with("R2") && h.shows("By the rules 3 go down, and the line \"Relegated\" has 2 places."));
        let right = h.place("Fix the line");
        h.click(right);
        assert!(h.lines().ends_with("R relegated") && !h.shows("⚠"));
        // one more, of the ready ones
        let more = h.place("➕ Line");
        h.click(more);
        let cup = h.place("UEFA Cup");
        h.click(cup);
        assert_eq!(h.lines(), "C1 L3 PL1 U1 R relegated");
        // the way to the rules, and back to a line
        let rules = h.place("Change it in the rules ↗");
        h.click(rules);
        assert_eq!(h.app.page, Page::File("eng_prm".into(), "rules"));
        h.app.go("eng_prm", "table.lines.1.color");
        let shapes = (0..4).map(|_| h.run(Vec::new())).last().unwrap();
        let mark = |s: &ClippedShape| matches!(&s.shape, Shape::Rect(r) if r.stroke.width == 2.0 && s.clip_rect.intersects(r.rect));
        assert!(h.app.page == Page::File("eng_prm".into(), "screen") && shapes.iter().any(mark));
        // a table without a line, and the game's own again
        let none = h.place("No lines");
        h.click(none);
        assert!(h.app.project.file("eng_prm").unwrap().at("table.lines") == &Json::Arr(Vec::new()) && h.shows("1st to 20th: no line"));
        let game = h.place("⟲ The game's");
        h.click(game);
        assert!(h.app.project.is_saved(), "{}", h.lines());
    }

    /// A name typed is one step of undo, and a new line asks for its own at once.
    #[test]
    fn a_name_typed() {
        let mut h = Hand::new();
        h.app.go("eng_prm", "table.lines");
        let set = h.place("■Champions only");
        h.click(set);
        let more = h.place("➕ Line");
        h.click(more);
        let other = h.place("Another one, with a name of yours");
        h.click(other);
        for c in "Cup".chars() {
            h.run(vec![Event::Text(c.to_string())]);
        }
        h.run(Vec::new());
        let name = |h: &Hand| h.app.project.file("eng_prm").unwrap().at("table.lines.1.name").str().map(str::to_string);
        assert_eq!((name(&h).as_deref(), h.app.project.file("eng_prm").unwrap().at("table.lines").arr().len()), (Some("Cup"), 2));
        h.app.walk(true);
        assert_eq!(name(&h), None);
    }

    /// Every way the groups come draws, with the pages turned.
    #[test]
    fn the_groups() {
        let mut h = Hand::new();
        h.app.go("fifa_world_cup", "table.show");
        // one group, with its matches under it, and the arrows go to the next
        assert!(h.shows("Go through") && h.shows("Group A") && !h.shows("Group B") && h.shows("Pg 1/8") && h.shows("the matches"));
        let next = h.place(">");
        h.click(next);
        assert!(h.shows("Group B") && !h.shows("Group A") && h.shows("Pg 2/8"));
        // the list goes to any of them, and to all: that changes nothing in the file
        let list = h.place("Group  ⏷");
        h.click(list);
        let every = h.place("All the groups");
        h.click(every);
        assert!(h.shows("Group A") && h.shows("Group C") && h.shows("more groups on this page") && h.app.project.is_saved());
        let list = h.place("Group  ⏷");
        h.click(list);
        let last = h.place("Group H");
        h.click(last);
        assert!(h.shows("Pg 8/8") && !h.shows("Group A"));
        // what the game's screen opens on is in the file, and the drawing goes there
        let of = |h: &Hand| h.app.project.file("fifa_world_cup").unwrap().at("table.show").clone();
        let beside = h.place("Side by side");
        h.click(beside);
        assert_eq!(of(&h).get("groups").str(), Some("side_by_side"));
        assert!(h.shows("Dif") && h.shows("Group F") && !h.texts().iter().any(|t| t.0 == "Won"));
        let one = h.place("One group");
        h.click(one);
        assert!(h.shows("Pg 1/8") && h.shows("Won"));
        // and so is what is only for the screen with all of them
        let (row, end) = (h.place("Headings in each group"), h.place("+"));
        h.click(Pos2::new(end.x, row.y));
        assert_eq!((of(&h).get("groups").str(), of(&h).get("headings").str()), (Some("one"), Some("once")));
        assert!(h.shows("Group C"));
        h.app.walk(true);
        h.app.walk(true);
        assert_eq!(of(&h).get("groups").str(), Some("side_by_side"));
    }

    /// A league whose groups are only shown: the page is of the overall table until the screen is told to open on them.
    #[test]
    fn the_groups_inside_a_table() {
        let mut h = Hand::new();
        let mut file = h.app.project.file("eng_prm").unwrap().clone();
        file.set("stages", Json::parse(r#"[{"type": "groups", "stage": [0, 1, 2, 3], "phase": 0, "count": 4, "display_only": 1, "places": {"direct": 2}}]"#).unwrap());
        h.app.project.change(vec![("eng_prm".into(), Some(file))], None, "");
        h.app.go("eng_prm", "table.lines");
        assert!(h.shows("The overall table") && !h.shows("Group  ⏷") && h.shows("3 go down"));
        let together = h.place("All of them");
        h.click(together);
        let show = |h: &Hand| h.show().get("groups").str().map(str::to_string);
        assert_eq!(show(&h).as_deref(), Some("together"));
        assert!(h.shows("Group  ⏷") && h.shows("2 go through"));
        // its lines are its own
        let set = h.place("■Champions only");
        h.click(set);
        assert_eq!(h.app.project.file("eng_prm").unwrap().at("stages.0.lines").arr().len(), 1);
        // over one of them, the name the file gives the stage goes first
        let mut file = h.app.project.file("eng_prm").unwrap().clone();
        file.set("table.label", "First Cup");
        h.app.project.change(vec![("eng_prm".into(), Some(file))], None, "");
        let one = h.place("One group");
        h.click(one);
        assert!(h.shows("First Cup, Group") && h.shows("Pg 1/4"));
        let overall = h.place("The overall table");
        h.click(overall);
        assert!(show(&h).is_none() && !h.shows("Group  ⏷") && h.shows("3 go down"));
    }

    /// Every table of a folder of files draws with a set of lines, whatever way its groups come: HUB_EXTRA_FILES=central/catalogo.
    #[test]
    #[ignore]
    fn every_table_of_a_folder() {
        let mut h = Hand::new();
        h.app.capture = None; // the checks wait for the changes to stop
        let mut folders = vec![std::path::PathBuf::from(std::env::var_os("HUB_EXTRA_FILES").expect("HUB_EXTRA_FILES"))];
        let mut seen = 0;
        while let Some(folder) = folders.pop() {
            for path in std::fs::read_dir(folder).unwrap().flatten().map(|e| e.path()) {
                if path.is_dir() {
                    folders.push(path);
                    continue;
                }
                let Some(mut f) = crate::model::project::read_file(&path).ok().filter(|f| f.get("kind").str() == Some("competition")) else { continue };
                let key = f.get("id").str().unwrap().to_string();
                let bracket = crate::model::bracket::bracket(&f, &|id| id.to_string(), Lang::En);
                for table in model::tables(&f, &bracket, 2026, Lang::En) {
                    for groups in ["together", "side_by_side", "one"] {
                        f.set(&table.lines_at(), model::set("europe", &table));
                        f.set(&table.show_at(), crate::hub::json::object([("groups", groups.into())]));
                        h.app.project.change(vec![(key.clone(), Some(f.clone()))], None, "");
                        h.app.go(&key, &table.lines_at());
                        h.run(Vec::new());
                        assert!(h.app.page == Page::File(key.clone(), "screen") && h.shows("The lines"), "{} {}", path.display(), table.at);
                        seen += 1;
                    }
                }
            }
        }
        println!("{seen} tables");
    }
}