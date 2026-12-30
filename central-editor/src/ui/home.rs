//! The first page: the open folder, what is in it and where to start.

use super::theme::{self, colors, small};
use super::{side, App, Page};
use crate::hub::lang::{pick, Lang};
use crate::model::bracket::counted;
use crate::model::exchange::titled;
use crate::model::project::{clubs, Status};
use crate::model::say::grouped;
use eframe::egui::{self, RichText, Ui};

pub enum Asked {
    Folder,
    Page(Page),
    File(String),
    /// The list of the left with only what is of the player.
    Mine,
    /// Something of an older catalogue, by its place among them.
    Renew(usize),
}

/// The most names the page has of what the player changed.
const FEW: usize = 12;

/// A number with what it counts under it.
fn count(ui: &mut Ui, n: usize, what: &str, lang: Lang) {
    theme::column(ui, 104.0, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.label(theme::title(grouped(n as i64, lang), 21.0));
        ui.add(egui::Label::new(small(ui, what)).extend());
    });
}

pub fn page(app: &App, ui: &mut Ui) -> Option<Asked> {
    let (p, lang) = (&app.project, app.lang);
    let t = |en, pt| pick(lang, en, pt);
    let mut asked = None;
    ui.add_space(6.0);
    ui.label(theme::title(t("The competitions of your game", "As competições do seu jogo"), 26.0));
    ui.label(small(ui, t("Every rule, calendar and entrant the game reads from the central folder, to change, make, import and send to others.", "Cada regra, calendário e participante que o jogo lê da pasta central, para mudar, criar, importar e mandar para os outros.")).size(14.0));
    ui.add_space(10.0);
    theme::card(ui, |ui| {
        match &p.folder {
            None => {
                ui.label(theme::title(t("Start with the game's folder", "Comece pela pasta do jogo"), 17.0));
                ui.label(t("The one with the program and the Data folder. The editor reads the clubs, the nations and the competitions of its database, whatever it is.", "Aquela com o programa e a pasta Data. O editor lê os clubes, os países e as competições da base dela, seja qual for."));
                ui.add_space(6.0);
                if theme::primary(ui, t("Open the game's folder…", "Abrir a pasta do jogo…"), true).clicked() {
                    asked = Some(Asked::Folder);
                }
                ui.add_space(2.0);
                ui.label(small(ui, t("Without it you can look at the original files, and what you change goes with you when you open one.", "Sem ela dá para ver os arquivos originais, e o que você mudar vai junto quando abrir uma.")));
            }
            Some(folder) => {
                ui.horizontal(|ui| {
                    ui.label(theme::title(t("Open folder", "Pasta aberta"), 17.0));
                    ui.add(egui::Label::new(RichText::new(folder.display().to_string()).color(colors(ui).grey)).truncate());
                });
                ui.add_space(6.0);
                match (&p.db, &p.db_error) {
                    (Some(db), _) => {
                        ui.horizontal_top(|ui| {
                            for (n, what) in [(clubs(db).count(), t("clubs", "clubes")), (db.nations.len(), t("nations", "países")), (db.comps.len(), t("competitions", "competições"))] {
                                count(ui, n, what, lang);
                            }
                        });
                        if let Some(links) = &app.links {
                            ui.add_space(6.0);
                            ui.label(links.said.as_str());
                            if ui.button(t("See this database", "Ver esta base")).clicked() {
                                asked = Some(Asked::Page(Page::Database));
                            }
                        }
                    }
                    (None, e) => {
                        let e = e.as_ref().map_or("", |e| &e[lang as usize]);
                        ui.label(RichText::new(format!("⚠ {}: {e}", t("The database could not be read", "Não deu para ler a base"))).color(colors(ui).red));
                    }
                }
            }
        }
    });
    for (i, (name, older)) in app.older.iter().flat_map(|o| &o.1).enumerate() {
        theme::card(ui, |ui| ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("📚").size(16.0).color(colors(ui).green));
            let files = counted(older.keys.len() as i64, t("file", "arquivo"), t("files", "arquivos"));
            ui.label(match older.sure {
                true => format!("{name} {} ({files}).", t("came from an older catalogue", "veio de um catálogo mais antigo")),
                false => format!("{name} {} ({files}).", t("may have come from an older catalogue, or have changes of yours, which updating takes away", "pode ter vindo de um catálogo mais antigo, ou ter mudanças suas, que se perdem ao atualizar")),
            });
            if ui.button(t("Bring it up to date", "Atualizar")).clicked() {
                asked = Some(Asked::Renew(i));
            }
        }));
    }
    theme::card(ui, |ui| {
        ui.label(theme::title(t("What to do", "O que fazer"), 17.0));
        ui.add_space(6.0);
        let actions = [
            ("📚", t("Catalogue", "Catálogo"), t("Competitions as they are really played", "As competições como são de verdade"), Page::Catalogue),
            ("➕", t("New competition", "Competição nova"), t("With the rules of another one, to change", "Com as regras de outra, para mudar"), Page::NewCompetition),
            ("🌍", t("New playable nation", "País jogável novo"), t("Its divisions, their clubs and a cup", "As divisões, os clubes delas e uma copa"), Page::NewNation),
            ("📥", t("Import", "Importar"), t("A competition, a nation or a pack", "Uma competição, um país ou um pacote"), Page::Import),
            ("📤", t("Make a pack", "Montar um pacote"), t("Several files in one, to send to others", "Vários arquivos em um, para mandar aos outros"), Page::Pack),
            ("☰", t("Arrange the menus", "Arrumar os menus"), t("The order and the submenus, your way", "A ordem e os submenus, do seu jeito"), Page::Menus),
        ];
        // two side by side in the smallest window
        let width = if ui.available_width() < 700.0 { 284.0 } else { 330.0 };
        super::form::flow(ui, actions.len(), width, |ui, i| {
            let (symbol, name, help, page) = &actions[i];
            let r = theme::inner(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(*symbol).size(20.0).color(colors(ui).green));
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(RichText::new(*name).color(colors(ui).text));
                        ui.label(small(ui, *help));
                    });
                });
            }).response.interact(egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, *name));
            if r.hovered() || r.has_focus() {
                ui.painter().rect_stroke(r.rect, 10.0, egui::Stroke::new(1.2_f32, colors(ui).green), egui::StrokeKind::Inside);
            }
            if r.clicked() {
                asked = Some(Asked::Page(page.clone()));
            }
        });
    });
    theme::card(ui, |ui| {
        ui.label(theme::title(t("Files of the hub", "Arquivos da central"), 17.0));
        ui.add_space(6.0);
        let of = |s: Status| p.files().filter(|(k, _)| p.entry(k).is_some_and(|e| e.status() == s)).count();
        let fitted = p.files().filter(|(k, _)| p.entry(k).is_some_and(|e| e.status() == Status::Original) && p.is_fitted(k)).count();
        let numbers = [
            (fitted, "adjusted", "ajustado", "ajustados"),
            (of(Status::Original) - fitted, "original", "original", "originais"),
            (of(Status::Packed), "from packs", "de pacote", "de pacotes"),
            (of(Status::Edited), "edited", "editado", "editados"),
            (of(Status::New), "new", "novo", "novos"),
            (p.files().filter(|(k, _)| p.is_off(k)).count(), "turned off", "desligada", "desligadas"),
        ];
        // (what only some folders have is not counted where there is none)
        let numbers: Vec<_> = numbers.into_iter().enumerate().filter(|(i, x)| x.0 > 0 || ![0, 2].contains(i)).map(|x| x.1).collect();
        super::form::flow(ui, numbers.len(), 104.0, |ui, i| {
            let (n, en, one, many) = numbers[i];
            count(ui, n, t(en, if n == 1 { one } else { many }), lang);
        });
        for (name, why) in &p.unread {
            ui.label(RichText::new(format!("⚠ {} {name}: {}", t("The game does not use", "O jogo não usa"), why[lang as usize])).size(13.0).color(colors(ui).yellow));
        }
        for (i, pack) in p.packs.iter().enumerate().filter(|x| !x.1.is_list()) {
            ui.horizontal(|ui| {
                ui.label(RichText::new("📦").color(colors(ui).grey));
                let text = |k: &str| pack.json.get(k).str().unwrap_or("");
                let name = if text("label").is_empty() { text("id") } else { text("label") };
                ui.label(titled(name, text("era")));
                let of = |k: &str| pack.json.get(k).arr().len();
                let has = [(pack.keys.len(), t("file", "arquivo"), t("files", "arquivos")), (of("presets"), t("option", "opção"), t("options", "opções")), (of("inactive"), t("turned off", "desligada"), t("turned off", "desligadas"))];
                ui.label(small(ui, has.iter().filter(|x| x.0 > 0).map(|x| counted(x.0 as i64, x.1, x.2)).collect::<Vec<_>>().join(", ")));
                let out: Vec<String> = p.out_of_force(i).into_iter().map(|k| p.name(k)).collect();
                if !out.is_empty() {
                    let text = format!("{}: {} ({})", t("not in use", "fora de uso"), out.join(", "), t("another file has the place", "há outro no lugar"));
                    ui.add(egui::Label::new(small(ui, text).size(13.0)).truncate());
                }
            });
        }
        let mut mine: Vec<(&String, Status, bool)> = p.files().filter_map(|(k, _)| p.entry(k).map(|e| (k, e.status(), e.changed()))).filter(|x| matches!(x.1, Status::Edited | Status::New) || x.2).collect();
        mine.sort_by_key(|x| (!x.2, p.name(x.0)));
        if !mine.is_empty() {
            ui.add_space(8.0);
            ui.label(RichText::new(t("Edited and new, by you", "Editados e novos, por você")).color(colors(ui).text));
            super::form::flow(ui, mine.len().min(FEW), 330.0, |ui, i| {
                let (key, status, changed) = mine[i];
                ui.horizontal(|ui| {
                    if app.left_out(key) {
                        ui.label(RichText::new("⚠").size(13.0).color(colors(ui).red)).on_hover_text(super::left_out_tip(lang));
                    } else {
                        ui.label(RichText::new("●").size(9.0).color(side::color_of(ui, status)));
                    }
                    let of = p.file(key).and_then(|f| f.at("identity.nation").str()).map_or(String::new(), |n| format!(" · {}", p.name(&format!("nation:{n}"))));
                    let text = format!("{}{of}{}", p.name(key), if changed { " *" } else { "" });
                    if ui.add(egui::Button::new(RichText::new(text).size(14.0)).frame(false).truncate()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        asked = Some(Asked::File(key.clone()));
                    }
                });
            });
            if mine.len() > FEW {
                let text = format!("+ {} {}", mine.len() - FEW, t("in the list at the left", "na lista da esquerda"));
                if ui.add(egui::Button::new(RichText::new(text).size(13.5).color(colors(ui).green)).frame(false)).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    asked = Some(Asked::Mine);
                }
            }
        }
    });
    asked
}
