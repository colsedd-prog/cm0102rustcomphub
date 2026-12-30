//! The pages of a file: each root member of the schema in its tab. One that is in no tab shows in the last one, so a new
//! member of the format can be edited with nothing more than its line in the schema.

use super::form::{add_button, read_only, At, Form};
use super::theme::{self, colors, small};
use super::{diagram, entrants, rounds, table};
use crate::hub::json::{object, Json};
use crate::hub::lang::Lang;
use crate::hub::schema::{self, Field, Kind, Text2};
use crate::model::bracket::counted;
use crate::model::changes::{applied, differences, has_place, options_elsewhere};
use crate::model::project::{clubs, Project, Status};
use crate::model::say::Say;
use crate::model::table::of_path as of_table;
use eframe::egui::{self, Align, Layout, RichText, TextEdit, Ui};
use std::sync::Arc;

pub struct Tab {
    pub id: &'static str,
    pub name: Text2,
    pub members: &'static [&'static str],
}

const fn tab(id: &'static str, en: &'static str, pt: &'static str, members: &'static [&'static str]) -> Tab {
    Tab { id, name: (en, pt), members }
}

pub static COMPETITION: &[Tab] = &[
    tab("identity", "Identity", "Identidade", &["label", "optional", "identity", "new_competition", "class", "engine", "constructor", "discipline", "needs", "about"]),
    tab("rules", "Rules", "Regras", &["rules", "squad", "deductions", "starting_points", "coefficient", "records", "modes_params"]),
    tab("table", "Clubs and money", "Clubes e dinheiro", &["table", "by_club_count"]),
    // of the blocks of the others: the lines and the columns of each table (`table.rs`)
    tab("screen", "Table", "Tabela", &["table.lines", "table.show"]),
    tab("calendar", "Calendar", "Calendário", &["dates", "generator", "conflicts", "calendar"]),
    tab("stages", "Stages", "Fases", &["stages", "playoff", "groups", "end"]),
    tab("entrants", "Entrants", "Participantes", &["entrants", "teams", "deal", "ranking", "mark", "entrants_rules", "hosts"]),
    tab("turnover", "Turnover", "Virada", &["turnover", "club_status", "keep_final_table"]),
    tab("years", "By year", "Por ano", &["variants"]),
    tab("presets", "Options", "Opções", &["presets"]),
    tab("file", "File", "Arquivo", &[]),
];

pub static NATION: &[Tab] = &[
    tab("identity", "Identity", "Identidade", &["label", "playable", "identity", "like", "roles", "competitions", "competition_count", "lower_divisions_name", "clubs", "clubs_abroad", "club_swaps", "about"]),
    tab("season", "Season", "Temporada", &["season", "banned_dates", "national_team_dates", "calendar_roles"]),
    tab("transfers", "Transfers", "Transferências", &["transfers"]),
    tab("squad", "Squad", "Elenco", &["squad", "b_teams"]),
    tab("discipline", "Discipline", "Disciplina", &["discipline"]),
    tab("awards", "Awards", "Prêmios", &["awards"]),
    // drawn in the page of the menus (`menus.rs`), as the world's
    tab("menu", "Menu", "Menu", &["menu"]),
    tab("years", "By year", "Por ano", &["variants"]),
    tab("presets", "Options", "Opções", &["presets"]),
    tab("file", "File", "Arquivo", &[]),
];

pub static WORLD: &[Tab] = &[
    tab("discipline", "Discipline", "Disciplina", &["discipline"]),
    tab("nations", "Nations", "Países", &["league_groups", "nation_groups", "suspended_nations", "naturalisation", "national_ranking", "national_team_dates"]),
    tab("money", "Registration and money", "Inscrição e dinheiro", &["registration", "money"]),
    tab("menus", "Menus", "Menus", &["menus"]),
    tab("presets", "Options", "Opções", &["presets"]),
    tab("file", "File", "Arquivo", &[]),
];

/// The members drawn by a page of their own.
pub const WHOLE: [&str; 5] = ["calendar", "stages", "entrants", "variants", "presets"];

/// A member of the original's files alone: shown, and not to be changed.
pub const OF_THE_LIBRARY: &str = "by_data";

pub fn tabs(kind: &str) -> &'static [Tab] {
    match kind {
        "nation" => NATION,
        "world" => WORLD,
        _ => COMPETITION,
    }
}

/// The tab a place of a file is in.
pub fn tab_of(kind: &str, path: &str) -> &'static str {
    let root = path.split('.').next().unwrap_or("");
    if kind == "competition" && of_table(path).is_some() {
        return "screen";
    }
    tabs(kind).iter().find(|t| t.members.contains(&root)).map_or("file", |t| t.id)
}

/// The place that can be shown for a path: the deepest member the file has and the schema knows, but nothing inside a
/// club, which is one button.
pub fn shown(file: &Json, path: &str) -> String {
    // the page of a table is there before its lines are
    if of_table(path).is_some() {
        return path.to_string();
    }
    let mut out = String::new();
    for key in path.split('.') {
        let next = if out.is_empty() { key.to_string() } else { format!("{out}.{key}") };
        let here = if out.is_empty() { file } else { file.at(&out) };
        let there = here.has(key) || key.parse::<usize>().is_ok_and(|i| i < here.arr().len());
        let Some(place) = schema::find(file, &next).filter(|_| there) else { break };
        out = next;
        if matches!(schema::chosen(place.kind, file.at(&out)), Kind::Club) {
            break;
        }
    }
    if out.is_empty() { path.split('.').next().unwrap_or("").to_string() } else { out }
}

/// What a page asks of the file as a whole.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    Export,
    Restore,
    Delete,
    Turn(bool),
}

pub fn show(form: &mut Form, ui: &mut Ui, tab: &str, year: &mut i32) -> Option<Act> {
    let members = tabs(form.kind).iter().find(|t| t.id == tab).map_or(&[][..], |t| t.members);
    // the tables of a career that began before are in its save
    if ["table", "calendar", "stages", "entrants"].contains(&tab) && form.p.entry(form.key).is_some_and(|e| e.original.is_none() || form.file.get("engine").str() == Some("data")) {
        ui.label(small(ui, form.t("How this competition is played goes into new careers only: one that is saved goes on without this file.", "O modo de disputa desta competição só entra em carreira nova: uma carreira já gravada continua sem este arquivo.")));
        ui.add_space(4.0);
    }
    // what was found about the whole of a member that has the page for itself
    if let Some(whole) = members.iter().find(|m| WHOLE.contains(m)) {
        let r = ui.scope(|ui| form.notes(ui, whole, false)).response.rect;
        form.mark(ui, whole, r);
    }
    match (form.kind, tab) {
        (_, "identity") => {
            let act = general(form, ui);
            // the block that makes a new competition is of the ones the database does not have; the original's may be played
            // from their files alone, and a new nation has the rest as in another
            let new = form.p.entry(form.key).is_some_and(|e| e.original.is_none());
            let fits = |k: &str| match k {
                "new_competition" => false,
                "engine" => !new,
                "like" => new,
                "needs" => new || form.file.get("engine").str() == Some("data"),
                _ => true,
            };
            let keys: Vec<&str> = members.iter().skip(2).copied().filter(|k| form.file.has(k) || fits(k)).collect();
            member_cards(form, ui, &keys);
            return act;
        }
        ("competition", "calendar") => rounds::page(form, ui, year),
        ("competition", "screen") => table::page(form, ui),
        ("competition", "stages") => {
            if let Some(f) = line(form, "stages") {
                form.by_year(ui, f, "stages");
            }
            diagram::page(form, ui);
            member_cards(form, ui, &members[1..]);
        }
        ("competition", "entrants") => {
            if let Some(f) = line(form, "entrants") {
                form.by_year(ui, f, "entrants");
            }
            entrants::page(form, ui);
            member_cards(form, ui, &members[1..]);
        }
        (_, "years") => years(form, ui),
        (_, "presets") => presets(form, ui),
        (_, "file") => return file(form, ui),
        _ => member_cards(form, ui, members),
    }
    None
}

fn line(form: &Form, key: &str) -> Option<&'static Field> {
    schema::root(form.kind).iter().find(|f| f.key == key)
}

/// Which competitions of the original may be left out is not for a file to change: the rest of the game rests on them. With which
/// ones, only for a file the hub plays the competition from.
fn of_the_original(form: &Form, key: &str, at: &At) -> bool {
    (key == "optional" || key == "needs" && form.file.get("engine").str() != Some("data")) && at.o.is_some_and(|o| o == at.v)
}

/// Whether a member says something of a competition as this one: what only some of them have is not offered to the others.
fn is_for(form: &Form, key: &str) -> bool {
    let national = !form.file.at("identity.nation").is_null();
    match key {
        "mark" | "coefficient" => !national,
        "teams" => national && !crate::hub::teams::is_division(form.file),
        "club_status" => form.file.at("class.type").str() == Some("league"),
        _ => true,
    }
}

/// A card for each of these members the file has, and the buttons that add the others.
fn member_cards(form: &mut Form, ui: &mut Ui, keys: &[&str]) {
    let fields: Vec<&'static Field> = keys.iter().filter_map(|k| line(form, k)).collect();
    for f in fields.iter().filter(|f| !form.file.get(f.key).is_null()) {
        let at = form.at(f.key);
        let r = theme::card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(theme::title(f.label(form.lang), 17.0));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| form.marks(ui, f, &at, true, 24.0));
            });
            ui.label(small(ui, f.help(form.lang)));
            form.notes(ui, f.key, false);
            if (form.kind, f.key) == ("competition", "table") {
                table::link(form, ui, "table");
            }
            ui.add_space(8.0);
            let width = ui.available_width();
            ui.add_enabled_ui(!of_the_original(form, f.key, &at), |ui| match f.kind {
                Kind::Group(all) => form.rows(ui, all, &at),
                k => form.control(ui, k, &at, f.null, width),
            });
        }).response.rect;
        form.mark(ui, f.key, r);
    }
    let absent: Vec<&&'static Field> = fields.iter().filter(|f| form.file.get(f.key).is_null() && !matches!(f.kind, Kind::Fixed) && is_for(form, f.key)).collect();
    if !absent.is_empty() {
        theme::card(ui, |ui| {
            ui.label(small(ui, form.t("Not in this file: the game's own rule holds.", "Não estão neste arquivo: vale a regra do próprio jogo.")));
            ui.horizontal_wrapped(|ui| {
                for f in absent {
                    if add_button(ui, f.label(form.lang)).on_hover_text(f.help(form.lang)).clicked() {
                        let original = form.at(f.key).o.filter(|o| !o.is_null());
                        match original {
                            Some(_) => form.resets.push(f.key.to_string()),
                            None => form.put(f.key, f.blank()),
                        }
                    }
                }
            });
        });
    }
}

/// The competitions the bench of the nation does not reach, each with a way to it.
pub fn own_benches(form: &mut Form, ui: &mut Ui) {
    let own = form.p.own_benches(form.key);
    if own.is_empty() {
        return;
    }
    ui.label(small(ui, form.t("The bench above does not reach these competitions, which have numbers of their own:", "O banco acima não vale para estas competições, que têm números próprios:")));
    let mut back: Vec<String> = Vec::new();
    for (key, n) in &own {
        ui.horizontal(|ui| {
            let of = |n: Option<i64>| n.map_or("–".to_string(), |n| n.to_string());
            let (bench, on, subs) = (of(n[0]), form.t("on the bench", "no banco"), form.t("substitutions", "substituições"));
            if ui.link(form.p.name(key)).clicked() {
                form.open = Some(key.clone());
            }
            ui.label(small(ui, format!("{bench} {on}, {} {subs}", of(n[1]))));
            if ui.button(form.t("Use the country's", "Usar o do país")).clicked() {
                back.push(key.clone());
            }
        });
    }
    if own.len() > 1 && ui.button(form.t("Use the country's in all of them", "Usar o do país em todas")).clicked() {
        back = own.into_iter().map(|x| x.0).collect();
    }
    form.files.extend(form.p.with_the_nation(&back).into_iter().filter_map(|(k, f)| Some((k, f?))));
    ui.separator();
}

/// The name in the hub, on and off, and what the database says.
fn general(form: &mut Form, ui: &mut Ui) -> Option<Act> {
    let mut act = None;
    let nation = form.kind == "nation";
    let words = |form: &Form, key: &str| line(form, key).map_or(("", ""), |f| (f.label(form.lang), f.help(form.lang)));
    theme::card(ui, |ui| {
        let (name, help) = words(form, "label");
        let r = theme::setting(ui, name, help, |ui| {
            let mut text = form.file.get("label").str().unwrap_or("").to_string();
            let hint = form.p.name(form.key);
            if ui.add(TextEdit::singleline(&mut text).hint_text(hint).desired_width(320.0).margin(egui::Margin::symmetric(8, 5))).changed() {
                if text.is_empty() { form.take_out("label") } else { form.put("label", text) }
            }
        });
        form.mark(ui, "label", r);
        let key = if nation { "playable" } else { "optional" };
        // a nation of the original is playable in the game itself
        if !nation || form.file.has(key) || form.p.entry(form.key).is_some_and(|e| e.original.is_none()) {
            let (name, help) = words(form, key);
            let fixed = of_the_original(form, key, &form.at(key));
            let help = if fixed { form.t("The game says which ones the player may leave out", "O jogo diz quais o jogador pode deixar de fora") } else { help };
            let r = theme::setting(ui, name, help, |ui| {
                let on = form.file.get(key).bool().unwrap_or(false);
                if theme::switch(ui, on, !fixed).clicked() {
                    if on { form.take_out(key) } else { form.put(key, true) }
                }
            });
            form.mark(ui, key, r);
        }
        if form.p.may_turn_off(form.key) {
            theme::setting(ui, form.t("On in this game", "Ligada neste jogo"), form.t("Off, the competition is left out of the new careers", "Desligada, a competição fica fora das carreiras novas"), |ui| {
                let (on, without) = (!form.p.is_off(form.key), form.p.without(form.key));
                if theme::switch(ui, on, without.is_none()).clicked() {
                    act = Some(Act::Turn(!on));
                }
                if let Some(k) = without {
                    ui.label(small(ui, format!("{} {}", form.t("Off: not held without", "Desligada: não acontece sem"), form.p.name(k))));
                }
            });
        }
        if let Some(db) = &form.p.db {
            let text = if nation {
                let row = form.p.nation_id(form.key).and_then(|id| db.nations.iter().find(|n| n.id == id));
                row.map(|n| format!("{} · ID {} · {} {}", n.name, n.id, clubs(db).filter(|c| c.nation == n.id).count(), form.t("clubs", "clubes")))
            } else {
                let row = form.p.comp_id(form.key).and_then(|id| db.comps.iter().find(|c| c.id == id));
                row.map(|c| format!("{} · ID {} · {} {}", c.name, c.id, form.t("reputation", "reputação"), c.reputation))
            };
            let own = Project::without_row(form.file);
            let color = colors(ui).grey;
            let text = text.unwrap_or_else(|| match form.file.has("new_competition") {
                true => form.t("a new one, that it does not have", "uma nova, que ela não tem"),
                false if own => form.t("none, the game makes it by itself", "nenhuma, o próprio jogo a monta"),
                false => form.t("not found by its names", "não encontrada pelos nomes"),
            }.to_string());
            ui.label(RichText::new(format!("{}: {text}", form.t("In the open database", "Na base aberta"))).size(13.0).color(color));
        }
    });
    act
}

fn years(form: &mut Form, ui: &mut Ui) {
    let at = form.at("variants");
    theme::card(ui, |ui| {
        ui.label(theme::title(form.t("Changes by year", "Mudanças por ano"), 17.0));
        ui.label(small(ui, form.t("What is written here holds over the rest of the file in its years. Changes add up; of two that say the same, the last one holds.", "O que está escrito aqui vale sobre o resto do arquivo nos anos dele. As mudanças se somam; de duas que dizem o mesmo, vale a última.")));
        ui.add_space(6.0);
        let Some(Kind::List(item)) = line(form, "variants").map(|f| f.kind) else { return };
        form.cards(ui, *item, &at, None);
        if add_button(ui, form.t("Year", "Ano")).clicked() {
            let last = at.v.arr().iter().filter_map(|v| v.get("from").int()).max();
            let end = at.v.arr().len();
            entrants::open_card(ui, form, &format!("variants.{end}"));
            form.with(&at, end, object([("from", last.map_or(form.year as i64, |y| y + 1).into())]));
        }
    });
}

/// What an option changes, kept while nothing changes in the files.
struct Choice {
    files: Vec<(String, Json)>,
    /// The names of the files that change in the same way, and each change.
    said: Vec<(Vec<String>, Vec<Change>)>,
    /// Whether the hub knows what it changes.
    place: bool,
}

/// The place, and what it was and is.
type Change = (String, String);

/// Of a file: its options, and the other files that have one for it.
type Kept = Arc<((String, u64, Lang), Vec<Choice>, Vec<String>)>;

fn choices(form: &Form, ui: &Ui, options: &[Json]) -> Kept {
    let id = egui::Id::new("choices");
    let of = (form.key.to_string(), form.p.revision, form.lang);
    if let Some(kept) = ui.data(|d| d.get_temp::<Kept>(id)).filter(|k| k.0 == of) {
        return kept;
    }
    let all = options.iter().map(|v| {
        let files = applied(form.p, form.key, v);
        let mut said: Vec<(Vec<String>, Vec<Change>)> = Vec::new();
        for (key, new) in &files {
            let Some(old) = form.p.file(key) else { continue };
            let changes: Vec<Change> = differences(old, new).iter().map(|path| in_words(&form.say(), path, old, new)).collect();
            // the order of the members in the file does not count
            match said.iter_mut().find(|s| s.1.len() == changes.len() && changes.iter().all(|c| s.1.contains(c))) {
                Some(s) => s.0.push(form.p.name(key)),
                None => said.push((vec![form.p.name(key)], changes)),
            }
        }
        Choice { files, said, place: has_place(form.p, form.key, v) }
    });
    let new: Kept = Arc::new((of, all.collect(), options_elsewhere(form.p, form.key)));
    ui.data_mut(|d| d.insert_temp(id, new.clone()));
    new
}

/// The ready-made options: what each one changes, and the button that applies it.
fn presets(form: &mut Form, ui: &mut Ui) {
    let at = form.at("presets");
    let kept = choices(form, ui, at.v.arr());
    theme::card(ui, |ui| {
        ui.label(theme::title(form.t("Ready-made options", "Opções prontas"), 17.0));
        ui.label(small(ui, form.t("Sets of values that are applied at once; undo takes them back.", "Conjuntos de valores aplicados de uma vez; desfazer volta atrás.")));
        ui.add_space(6.0);
        let shown: Vec<(&Json, &Choice)> = at.v.arr().iter().zip(&kept.1).filter(|x| !waits(form, x.0, x.1)).collect();
        if shown.is_empty() {
            ui.label(form.t("This file has none.", "Este arquivo não tem nenhuma."));
        }
        let waiting = at.v.arr().len() - shown.len();
        for (v, choice) in shown {
            let empty = v.get("patch").members().is_empty();
            let new = &choice.files;
            theme::inner(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if empty {
                            ui.label(small(ui, form.t("not filled in yet", "ainda não preenchida")));
                        } else if !choice.place {
                            ui.label(small(ui, form.t("the hub does not know what it changes", "a central não conhece o que ela muda")));
                        } else if new.is_empty() {
                            theme::pill(ui, form.t("in force", "em vigor"), colors(ui).green);
                        } else if ui.button(form.t("Apply", "Aplicar")).clicked() {
                            form.files.extend(new.iter().cloned());
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.add(egui::Label::new(RichText::new(option_name(form, v)).size(15.0).color(colors(ui).text)).truncate());
                        });
                    });
                });
                let own = new.len() == 1 && new[0].0 == form.key;
                for (names, changes) in choice.said.iter().take(8) {
                    if !own {
                        let files = || counted(names.len() as i64, form.t("file", "arquivo"), form.t("files", "arquivos"));
                        ui.label(small(ui, if names.len() > 6 { files() } else { names.join(", ") }));
                    }
                    for c in changes.iter().take(8) {
                        change_line(ui, c);
                    }
                    if changes.len() > 8 {
                        ui.label(small(ui, format!("+ {}", changes.len() - 8)));
                    }
                }
                if choice.said.len() > 8 {
                    let others: usize = choice.said[8..].iter().map(|s| s.0.len()).sum();
                    ui.label(small(ui, format!("+ {}", counted(others as i64, form.t("file", "arquivo"), form.t("files", "arquivos")))));
                }
            });
        }
        if waiting > 0 {
            let n = counted(waiting as i64, form.t("option of the original", "opção do original"), form.t("options of the original", "opções do original"));
            ui.label(small(ui, format!("{n} {}", form.t("that the hub does not apply yet, kept in the file", if waiting == 1 { "que a central ainda não aplica, mantida no arquivo" } else { "que a central ainda não aplica, mantidas no arquivo" }))));
        }
        if !kept.2.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label(small(ui, form.t("Options of other files change this one too:", "Opções de outros arquivos também mudam este:")));
                for k in &kept.2 {
                    let name = RichText::new(form.p.name(k)).size(13.0).color(colors(ui).green);
                    if ui.add(egui::Button::new(name).frame(false)).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        form.open = Some(k.clone());
                    }
                }
            });
        }
    });
    if let Some(Kind::List(item)) = line(form, "presets").map(|f| f.kind) {
        theme::card(ui, |ui| {
            ui.label(theme::title(form.t("Edit the options", "Editar as opções"), 17.0));
            ui.label(small(ui, form.t("What each option writes in the file.", "O que cada opção escreve no arquivo.")));
            ui.add_space(6.0);
            let name = |form: &Form, i: usize, v: &Json| (!kept.1.get(i).is_some_and(|c| waits(form, v, c))).then(|| option_name(form, v));
            form.cards(ui, *item, &at, Some(&name));
            form.more(ui, *item, &at);
        });
    }
}

/// An option of the original without values, or for what the hub does not know: nothing to apply or to change.
fn waits(form: &Form, v: &Json, choice: &Choice) -> bool {
    let original = form.p.entry(form.key).and_then(|e| e.original.as_ref());
    !choice.place && original.is_some_and(|o| o.get("presets").arr().contains(v))
}

fn option_name(form: &Form, v: &Json) -> String {
    let own = v.get("label").str().filter(|l| !l.is_empty()).or(v.get("name").str()).unwrap_or("?");
    form.say().option(form.key, v).unwrap_or(own).to_string()
}

fn in_words(say: &Say, path: &str, old: &Json, new: &Json) -> Change {
    // the place is read in the version that has it
    let whole = if schema::find(new, path).is_some() { new } else { old };
    let (old, new) = (old.at(path), new.at(path));
    let words = |v: &Json| match schema::find(whole, path) {
        Some(p) => p.field.map_or_else(|| say.value(p.kind, v), |f| say.member(f, v)),
        None => crate::model::changes::short(v, 60),
    };
    (schema::place(whole, path, say.lang), format!("{}  →  {}", words(old), words(new)))
}

fn change_line(ui: &mut Ui, (place, values): &Change) -> egui::Response {
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = 18.0;
        let mut text = egui::text::LayoutJob::default();
        for (part, before, color) in [(place, 0.0, colors(ui).text), (values, 8.0, colors(ui).grey)] {
            text.append(part, before, egui::TextFormat::simple(egui::FontId::proportional(13.0), color));
        }
        ui.add(egui::Label::new(text).truncate())
    }).inner
}

fn file(form: &mut Form, ui: &mut Ui) -> Option<Act> {
    let mut act = None;
    let entry = form.p.entry(form.key)?;
    let (status, fitted) = (entry.status(), form.p.is_fitted(form.key));
    theme::card(ui, |ui| {
        ui.label(theme::title(form.t("The file", "O arquivo"), 17.0));
        ui.add_space(4.0);
        let name = form.p.path_of(form.key);
        let where_ = match (status, entry.pack.and_then(|i| form.p.packs.get(i))) {
            (Status::Original, _) if form.p.in_folder(form.key) => format!("central\\{name}: {}", if fitted { form.t("as the game plays it in this database", "como o jogo a joga nesta base") } else { form.t("the same as the original", "igual ao original") }),
            (Status::Original, _) if fitted => form.t("Made by the game for this database: there is no file in the folder.", "Feito pelo jogo para esta base: não há arquivo na pasta.").to_string(),
            (Status::Original, _) => form.t("The original of the game, inside the program: there is no file in the folder.", "O original do jogo, dentro do programa: não há arquivo na pasta.").to_string(),
            (Status::Packed, _) if form.p.in_folder(form.key) => format!("central\\{name}: {}", form.t("the same as in the pack", "igual ao do pacote")),
            (_, Some(pack)) if !entry.changed() => format!("{} \"{}\"", form.t("It comes from the pack", "Vem do pacote"), pack.json.get("label").str().unwrap_or("?")),
            (Status::Edited, _) if form.p.in_a_pack(form.key) => format!("central\\{name}: {}", form.t("changed from the pack's", "mudado em relação ao do pacote")),
            (Status::Edited, _) => format!("central\\{name}: {}", form.t("changed from the original", "mudado em relação ao original")),
            (Status::Packed, _) => form.t("As in the pack.", "Como no pacote.").to_string(),
            (Status::New, _) => format!("central\\{name}: {}", form.t("the original does not have it", "o original não o tem")),
        };
        ui.label(where_);
        if entry.changed() {
            ui.label(RichText::new(form.t("Not saved yet.", "Ainda não gravado.")).color(colors(ui).edited));
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui.button(form.t("Export…", "Exportar…")).clicked() {
                act = Some(Act::Export);
            }
            if status == Status::Edited && ui.button(form.back()).clicked() {
                act = Some(Act::Restore);
            }
            if form.p.can_delete(form.key) && ui.button(form.t("Delete the file", "Apagar o arquivo")).clicked() {
                act = Some(Act::Delete);
            }
        });
    });
    if let Some(original) = entry.base().filter(|_| status == Status::Edited) {
        let changed = differences(original, form.file);
        theme::card(ui, |ui| {
            ui.label(theme::title(form.t("What was changed", "O que foi mudado"), 17.0));
            ui.label(small(ui, if form.p.in_a_pack(form.key) { form.t("From the pack's to this file. A click goes to the field.", "Do que está no pacote para este arquivo. Um clique vai ao campo.") } else if fitted { form.t("From what this database asks for to this file. A click goes to the field.", "Do que esta base pede para este arquivo. Um clique vai ao campo.") } else { form.t("From the original to this file. A click goes to the field.", "Do original para este arquivo. Um clique vai ao campo.") }));
            ui.add_space(6.0);
            for path in changed.iter().take(200) {
                ui.horizontal(|ui| {
                    if theme::mini(ui, "⟲", form.back(), 22.0, Some(colors(ui).edited)).clicked() {
                        form.resets.push(path.clone());
                    }
                    let r = change_line(ui, &in_words(&form.say(), path, original, form.file));
                    if r.interact(egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        form.show = Some(path.clone());
                    }
                });
            }
            if changed.len() > 200 {
                ui.label(small(ui, format!("+ {}", changed.len() - 200)));
            }
        });
    }
    let in_tabs = |k: &str| tabs(form.kind).iter().any(|t| t.members.contains(&k));
    let fixed = |f: &Field| matches!(f.kind, Kind::Fixed) || f.key == OF_THE_LIBRARY;
    let others: Vec<&str> = schema::root(form.kind).iter().filter(|f| !in_tabs(f.key) && !fixed(f) && form.file.has(f.key)).map(|f| f.key).collect();
    theme::card(ui, |ui| {
        ui.label(theme::title(form.t("Kept as it is", "Mantido como está"), 17.0));
        ui.label(small(ui, form.t("What identifies the file, the link to the original program and what the editor does not know.", "O que identifica o arquivo, a ligação com o programa original e o que o editor não conhece.")));
        ui.add_space(6.0);
        let root = At { path: String::new(), v: form.file, o: None };
        for key in &others {
            if let Some(f) = line(form, key) {
                let width = ui.available_width() - 200.0;
                let r = ui.horizontal(|ui| {
                    theme::beside(ui, 180.0, small(ui, f.label(form.lang)));
                    form.control(ui, f.kind, &root.of(key), f.null, width);
                }).response.rect;
                form.notes(ui, key, true);
                form.mark(ui, key, r);
            }
        }
        let nothing_missing = |k: &str, v: &Json| k == "status" && v.str() == Some("complete");
        for (k, v) in form.file.members().iter().filter(|(k, v)| !nothing_missing(k, v) && line(form, k).is_none_or(fixed)) {
            let r = read_only(ui, line(form, k).map_or(k.as_str(), |f| f.label(form.lang)), v);
            form.notes(ui, k, true);
            form.mark(ui, k, r);
        }
    });
    theme::card(ui, |ui| {
        let id = ui.make_persistent_id((form.key, "text"));
        let mut open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
        ui.horizontal(|ui| {
            if ui.add(egui::Button::new(theme::title(format!("{} {}", if open { "▾" } else { "▸" }, form.t("The text of the file", "O texto do arquivo")), 17.0)).frame(false)).clicked() {
                open = !open;
                ui.data_mut(|d| d.insert_temp(id, open));
            }
            if open && ui.button(form.t("Copy", "Copiar")).clicked() {
                ui.ctx().copy_text(form.file.text());
            }
        });
        if open {
            let text = form.file.text();
            let all: Vec<&str> = text.lines().collect();
            egui::ScrollArea::both().max_height(420.0).auto_shrink([false, true]).show_rows(ui, 17.0, all.len(), |ui, rows| {
                for l in rows {
                    ui.add(egui::Label::new(RichText::new(all[l]).monospace().size(12.5)).extend());
                }
            });
        }
    });
    act
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every member of the format has a place: a tab of its own or the last one.
    #[test]
    fn tabs_of_every_member() {
        for kind in ["competition", "nation", "world"] {
            let all = tabs(kind);
            for t in all {
                let file = object([("kind", kind.into())]);
                assert!(t.members.iter().all(|m| schema::find(&file, m).is_some()), "{kind} {}: a member the format does not have", t.id);
            }
            let without: Vec<&str> = schema::root(kind).iter().filter(|f| !matches!(f.kind, Kind::Fixed) && f.key != OF_THE_LIBRARY && tab_of(kind, f.key) == "file").map(|f| f.key).collect();
            // the rules of a nation are only for its ready-made options
            assert_eq!(without, if kind == "nation" { vec!["source", "rules"] } else { vec!["source"] });
        }
        assert_eq!(tab_of("competition", "stages.0.rounds.1"), "stages");
    }

    #[test]
    fn the_nearest_place_that_shows() {
        let f = Json::parse(r#"{"kind": "competition", "rules": {"bench": 5}, "stages": [{"type": "final"}]}"#).unwrap();
        assert_eq!(shown(&f, "rules.bench"), "rules.bench");
        assert_eq!(shown(&f, "rules.subs"), "rules");
        assert_eq!(shown(&f, "stages.0.rounds.2.match"), "stages.0");
        assert_eq!(shown(&f, "table.clubs"), "table");
    }
}
