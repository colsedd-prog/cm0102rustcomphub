//! The stages: the diagram of who plays whom, and a card for each stage. A place dragged onto another one of the same
//! stage changes with it; the title of a stage dragged onto another moves the stage.

use super::entrants::open_card;
use super::form::{add_button, Form};
use super::picker::{self, Item};
use super::theme::{self, colors, small};
use crate::hub::json::Json;
use crate::hub::lang::{pick, Lang};
use crate::hub::schema::{competition as lines, Kind};
use crate::model::bracket::{counted, Bracket, Shape};
use crate::model::split::{self, share, split, Split};
use crate::model::stages;
use crate::model::years::in_year;
use eframe::egui::{self, Align, Align2, Color32, DragValue, FontId, Id, Layout, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};
use std::rc::Rc;

const WIDE: f32 = 206.0;
const APART: f32 = 54.0;
const LINE: f32 = 17.0;
const HEAD: f32 = 30.0;
/// The notes under the heading of a column.
const NOTES: usize = 3;
const BETWEEN: f32 = 14.0;
/// How much of the height is seen at once.
const SEEN: f32 = 620.0;

/// What the mouse is dragging.
#[derive(Clone, PartialEq)]
enum Held {
    /// A place: the box and its line.
    Place(usize, usize),
    /// A stage, by its place among the blocks.
    Stage(usize),
}

/// What was asked of the diagram.
enum Asked {
    Swap(String, String),
    Shift(usize, usize),
    Refused,
}

struct Paint {
    group: (Color32, Color32),
    tie: (Color32, Color32),
    text: Color32,
}

const DARK: Paint = Paint {
    group: (Color32::from_rgb(8, 74, 60), Color32::from_rgb(76, 176, 143)),
    tie: (Color32::from_rgb(52, 46, 116), Color32::from_rgb(150, 143, 224)),
    text: Color32::from_gray(238),
};
const LIGHT: Paint = Paint {
    group: (Color32::from_rgb(225, 245, 238), Color32::from_rgb(15, 110, 86)),
    tie: (Color32::from_rgb(238, 237, 254), Color32::from_rgb(83, 74, 183)),
    text: Color32::from_gray(25),
};

/// A text cut to a width.
pub fn cut(ui: &Ui, text: &str, size: f32, color: Color32, width: f32) -> std::sync::Arc<egui::Galley> {
    egui::WidgetText::from(egui::RichText::new(text).size(size).color(color)).into_galley(ui, Some(egui::TextWrapMode::Truncate), width, egui::TextStyle::Body)
}

fn draw(ui: &mut Ui, b: &Bracket, lang: Lang) -> Option<Asked> {
    let paint = if ui.visuals().dark_mode { &DARK } else { &LIGHT };
    let c = colors(ui);
    // a box alone under a heading that ends with the same words has only its lines
    let bare: Vec<bool> = (0..b.items.len()).map(|i| !b.items[i].lines.is_empty() && b.columns.iter().any(|c| c.items == [i] && c.title.ends_with(&b.items[i].title))).collect();
    let head = |i: usize| if bare[i] { 7.0 } else { HEAD };
    let height = |i: usize| head(i) + b.items[i].lines.len() as f32 * LINE + 8.0;
    let of_column = |k: usize| b.columns[k].items.iter().map(|&i| height(i) + BETWEEN).sum::<f32>();
    let tallest = (0..b.columns.len()).map(of_column).fold(0.0, f32::max);
    let ending = if b.end.is_empty() { 0.0 } else { 34.0 + b.end.len() as f32 * LINE };
    let top = 36.0 + 15.0 * b.columns.iter().map(|c| c.notes.len().min(NOTES)).max().unwrap_or(0) as f32;
    let size = Vec2::new(b.columns.len() as f32 * (WIDE + APART) - APART + 8.0, top + tallest + ending + 6.0);
    let mut asked = None;
    egui::ScrollArea::both().id_salt("diagram").max_height(SEEN).auto_shrink([false, true]).drag_to_scroll(false).show(ui, |ui| {
        let (area, r) = ui.allocate_exact_size(size.max(Vec2::new(ui.available_width(), 0.0)), Sense::click_and_drag());
        let p = ui.painter_at(area);
        let o = area.min + Vec2::new(4.0, 0.0);
        let column_x = |k: usize| o.x + k as f32 * (WIDE + APART);
        let mut boxes = vec![Rect::NOTHING; b.items.len()];
        for (k, column) in b.columns.iter().enumerate() {
            let x = column_x(k);
            let title = cut(ui, &column.title, 15.0, paint.text, WIDE + APART - 8.0);
            p.galley(Pos2::new(x + (WIDE - title.size().x) / 2.0, o.y + 4.0), title, paint.text);
            for (j, note) in column.notes.iter().take(NOTES).enumerate() {
                let note = cut(ui, note, 11.5, c.grey, WIDE + APART - 8.0);
                p.galley(Pos2::new(x + (WIDE - note.size().x) / 2.0, o.y + 25.0 + j as f32 * 15.0), note, c.grey);
            }
            // each column is centred on the tallest one, while all of that is in sight
            let mut y = o.y + top + if top + tallest > SEEN { 0.0 } else { (tallest - of_column(k)) / 2.0 };
            for &i in &column.items {
                boxes[i] = Rect::from_min_size(Pos2::new(x, y), Vec2::new(WIDE, height(i)));
                y += height(i) + BETWEEN;
            }
        }
        // the arrows go under the boxes
        let arrow = |a: Pos2, z: Pos2| {
            let mid = (a.x + z.x) / 2.0;
            p.add(egui::epaint::CubicBezierShape::from_points_stroke([a, Pos2::new(mid, a.y), Pos2::new(mid, z.y), z], false, Color32::TRANSPARENT, Stroke::new(1.3_f32, c.grey)));
            p.add(egui::Shape::convex_polygon(vec![z, z + Vec2::new(-8.0, -4.0), z + Vec2::new(-8.0, 4.0)], c.grey, Stroke::NONE));
        };
        for (i, item) in b.items.iter().enumerate() {
            item.from.iter().for_each(|&f| arrow(boxes[f].right_center(), boxes[i].left_center()));
        }
        // the clubs of one column go to the next without saying who goes where
        for (k, column) in b.columns.iter().enumerate().filter(|(k, c)| *k > 0 && c.follows) {
            let span = |k: usize| b.columns[k].items.iter().map(|i| boxes[*i]).reduce(Rect::union).unwrap_or(Rect::NOTHING);
            let (left, right) = (span(k - 1), span(k));
            for (x, side, many) in [(left.right() + 9.0, left, b.columns[k - 1].items.len() > 1), (right.left() - 9.0, right, column.items.len() > 1)] {
                if many {
                    p.vline(x, side.y_range(), Stroke::new(1.3_f32, c.grey));
                }
            }
            let gap = |many: bool| if many { 9.0 } else { 0.0 };
            arrow(Pos2::new(left.right() + gap(b.columns[k - 1].items.len() > 1), left.center().y), Pos2::new(right.left() - gap(column.items.len() > 1), right.center().y));
        }
        for (i, item) in b.items.iter().enumerate() {
            let (fill, edge) = if item.shape == Shape::Tie { paint.tie } else { paint.group };
            if item.if_level {
                p.rect_filled(boxes[i], 6.0, fill.gamma_multiply(0.5));
                let r = boxes[i].shrink(0.5);
                p.extend(egui::Shape::dashed_line(&[r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()], Stroke::new(1.0_f32, edge), 5.0, 4.0));
            } else {
                p.rect(boxes[i], 6.0, fill, Stroke::new(1.0_f32, edge), StrokeKind::Inside);
            }
            if !bare[i] {
                let title = cut(ui, &item.title, 14.0, paint.text, WIDE - 16.0);
                p.galley(Pos2::new(boxes[i].center().x - title.size().x / 2.0, boxes[i].top() + 6.0), title, paint.text);
            }
            for (j, line) in item.lines.iter().enumerate() {
                let y = boxes[i].top() + head(i) + j as f32 * LINE;
                let text = cut(ui, &line.text, 12.5, paint.text, WIDE - 20.0);
                p.galley(Pos2::new(boxes[i].left() + 10.0, y + 1.0), text, paint.text);
            }
        }
        if !b.end.is_empty() {
            // all of it in view when the columns go on to the right
            let box_ = Rect::from_min_size(Pos2::new(o.x, o.y + top + tallest + 4.0), Vec2::new((size.x - 8.0).max(420.0).min(ui.clip_rect().width() - 16.0), ending - 4.0));
            p.rect(box_, 6.0, c.inner, Stroke::new(1.0_f32, c.line), StrokeKind::Inside);
            p.text(box_.min + Vec2::new(10.0, 14.0), Align2::LEFT_CENTER, pick(lang, "When the season closes", "Quando a temporada fecha"), FontId::proportional(14.0), paint.text);
            for (j, text) in b.end.iter().enumerate() {
                let line = cut(ui, text, 12.5, paint.text, box_.width() - 20.0);
                p.galley(box_.min + Vec2::new(10.0, 27.0 + j as f32 * LINE), line, paint.text);
            }
        }

        // what is under the mouse
        let line_rect = |i: usize, j: usize| Rect::from_min_size(Pos2::new(boxes[i].left() + 4.0, boxes[i].top() + head(i) + j as f32 * LINE), Vec2::new(WIDE - 8.0, LINE));
        let line_at = |q: Pos2| (0..b.items.len()).filter(|i| boxes[*i].contains(q)).find_map(|i| (0..b.items[i].lines.len()).find(|j| line_rect(i, *j).contains(q)).map(|j| (i, j)));
        let place_at = |q: Pos2| line_at(q).filter(|(i, j)| b.items[*i].lines[*j].path.is_some());
        if let Some(text) = r.hover_pos().and_then(line_at).map(|(i, j)| &b.items[i].lines[j].text).filter(|t| cut(ui, t, 12.5, paint.text, WIDE - 20.0).elided) {
            r.clone().on_hover_text_at_pointer(text);
        }
        // a stage is taken by the heading of its column and put on any part of another's; those that share a column, by their boxes
        let stage_at = |q: Pos2, head: bool| (0..b.columns.len()).find_map(|k| {
            let all = Rect::from_min_size(Pos2::new(column_x(k), o.y), Vec2::new(WIDE, top + tallest));
            match b.stage_of(&b.columns[k]) {
                Some(stage) if head => all.with_max_y(o.y + top - 8.0).contains(q).then_some((stage, all)),
                Some(stage) => all.expand2(Vec2::new(APART / 2.0, 0.0)).x_range().contains(q.x).then_some((stage, all)),
                None => b.columns[k].items.iter().find(|i| boxes[**i].contains(q)).and_then(|&i| Some((b.items[i].block?, boxes[i]))),
            }
        });
        let id = Id::new("diagram held");
        if r.drag_started() {
            if let Some(q) = r.interact_pointer_pos() {
                if let Some(h) = place_at(q).map(|(i, j)| Held::Place(i, j)).or_else(|| stage_at(q, true).map(|x| Held::Stage(x.0))) {
                    ui.data_mut(|d| d.insert_temp(id, h));
                }
            }
        }
        let over = r.hover_pos().or(ui.ctx().pointer_latest_pos());
        let held: Option<Held> = ui.data(|d| d.get_temp(id));
        if let (None, Some(q)) = (&held, r.hover_pos()) {
            if place_at(q).is_some() || stage_at(q, true).is_some() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            }
        }
        if let (Some(h), Some(q)) = (held, over) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            let mark = |r: Rect| p.rect_stroke(r, 4.0, Stroke::new(1.5_f32, c.green), StrokeKind::Outside);
            let name = |t: &str| p.text(q + Vec2::new(14.0, 0.0), Align2::LEFT_CENTER, t, FontId::proportional(13.0), c.green);
            match h {
                Held::Place(i, j) => {
                    name(&b.items[i].lines[j].text);
                    if let Some((i, j)) = place_at(q) {
                        mark(line_rect(i, j));
                    }
                }
                Held::Stage(k) => {
                    name(b.title(k).unwrap_or_default());
                    if let Some((_, all)) = stage_at(q, false) {
                        mark(all.expand2(Vec2::new(4.0, 0.0)));
                    }
                }
            }
            if r.drag_stopped() {
                ui.data_mut(|d| d.remove::<Held>(id));
                asked = match h {
                    Held::Place(i, j) => place_at(q).and_then(|(k, l)| {
                        let (from, to) = (b.items[i].lines[j].path.clone()?, b.items[k].lines[l].path.clone()?);
                        let stage = |p: &str| p.split('.').take(3).collect::<Vec<_>>().join(".");
                        match from == to {
                            true => None,
                            false if stage(&from) == stage(&to) => Some(Asked::Swap(from, to)),
                            false => Some(Asked::Refused),
                        }
                    }),
                    Held::Stage(k) => stage_at(q, false).filter(|x| x.0 != k).map(|x| Asked::Shift(k, x.0)),
                };
            }
        }
    });
    asked
}

/// The kinds of stage that can be added, from the schema. The game plays a stage of a league as ties or as a table.
fn kinds(form: &Form) -> Rc<Vec<Item>> {
    let Some(Kind::Choice(words)) = lines::STAGE.iter().find(|f| f.key == "type").map(|f| f.kind) else { return Rc::default() };
    let league = form.file.at("class.type").str() == Some("league") && !stages::converted(form.file);
    Rc::new(words.iter().filter(|w| !league || ["knockout", "league"].contains(&w.0)).map(|w| Item::new(w.0, pick(form.lang, w.1, w.2), "")).collect())
}

pub fn page(form: &mut Form, ui: &mut Ui) {
    let bracket = form.bracket;
    theme::card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(theme::title(form.t("How it is played", "Como se joga"), 17.0));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let r = add_button(ui, form.t("Stage", "Fase"));
                let items = kinds(form);
                if let Some(x) = picker::open(ui, Id::new((form.key, "new stage")), &r, form.lang, false, || items) {
                    match stages::add(form.file, &x.value, form.lang) {
                        Ok(f) => {
                            let at = stages::blocks(&f).last().map_or(0, |b| b.at);
                            open_card(ui, form, &format!("stages.{at}"));
                            form.replace(f);
                        }
                        Err(e) => form.message = Some(e),
                    }
                }
                let is_league = form.file.at("class.type").str() == Some("league");
                if is_league && add_button(ui, form.t("Split the table into groups", "Dividir a tabela em grupos")).on_hover_text(form.t("When the regular season is over: one group for the title and one for the relegation, or more", "Quando acaba a fase de todos contra todos: um grupo do título e um do rebaixamento, ou mais")).clicked() {
                    match Split::propose(form.file, nation(form), form.year, form.lang) {
                        Ok(how) => ui.data_mut(|d| d.insert_temp(Id::new((form.key, "split")), how)),
                        Err(e) => form.message = Some(e),
                    }
                }
            });
        });
        split_form(form, ui);
        ui.label(small(ui, form.t("Drag a place onto another of the same stage to change them; drag the title of a stage to move it.", "Arraste uma posição sobre outra da mesma fase para trocá-las; arraste o título de uma fase para mudá-la de lugar.")));
        ui.add_space(8.0);
        if bracket.columns.is_empty() {
            ui.label(form.t("This file has no stages: the game's own hold.", "Este arquivo não tem fases: valem as do próprio jogo."));
            return;
        }
        match draw(ui, bracket, form.lang) {
            Some(Asked::Swap(a, b)) => {
                let mut f = form.file.clone();
                stages::swap(&mut f, &a, &b);
                form.replace(f);
            }
            Some(Asked::Shift(a, b)) => change(form, stages::shift(form.file, a, b, form.lang)),
            Some(Asked::Refused) => form.message = Some(form.t("places change only inside the same stage", "as posições só trocam dentro da mesma fase").to_string()),
            None => {}
        }
    });

    let blocks = stages::blocks(form.file);
    if !blocks.is_empty() {
        theme::card(ui, |ui| {
            ui.label(theme::title(form.t("Stages", "Fases"), 17.0));
            ui.label(small(ui, form.t("In the order they are played: a stage comes after the ones its clubs come from.", "Na ordem em que são jogadas: uma fase vem depois daquelas de onde vêm os clubes dela.")));
            ui.add_space(6.0);
            for (i, b) in blocks.iter().enumerate() {
                let at = form.at(&format!("stages.{}", b.at));
                let name = bracket.title(i).unwrap_or_default().to_string();
                let said = form.say().stage(at.v);
                // a stage of one round has its name
                let name = if said.split(" · ").next() == Some(&name) { String::new() } else { name };
                let text = [name, said].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ");
                let mut act = 0;
                form.card(ui, &at, &text, Some(i + 1), blocks.len() == 1, |form, ui| {
                    for (k, symbol, tip, stuck) in [
                        (3, "🗑", form.t("Take the stage out", "Tirar a fase"), false),
                        (2, "⬇", form.t("Later", "Mais tarde"), i + 1 == blocks.len()),
                        (1, "⬆", form.t("Earlier", "Mais cedo"), i == 0),
                    ] {
                        if theme::mini(ui, symbol, tip, 24.0, stuck.then_some(colors(ui).line)).clicked() && !stuck {
                            act = k;
                        }
                    }
                }, |form, ui| {
                    if ["league", "groups"].contains(&at.v.get("type").str().unwrap_or("")) {
                        super::table::link(form, ui, &at.path);
                    }
                    let width = ui.available_width();
                    form.control(ui, Kind::Group(lines::STAGE), &at, None, width);
                });
                match act {
                    1 => change(form, stages::shift(form.file, i, i - 1, form.lang)),
                    2 => change(form, stages::shift(form.file, i, i + 1, form.lang)),
                    3 => change(form, stages::remove(form.file, i, form.lang)),
                    _ => {}
                }
            }
        });
    }
}

/// The file of the competition's nation; null for one between nations.
fn nation<'a>(form: &Form<'a>) -> &'a Json {
    form.file.at("identity.nation").str().and_then(|n| form.p.file(&format!("nation:{n}"))).unwrap_or(&Json::Null)
}

/// How the table splits, while it is being said: a first proposal is there, and nothing changes until it is accepted.
fn split_form(form: &mut Form, ui: &mut Ui) {
    let id = Id::new((form.key, "split"));
    let Some(mut how) = ui.data(|d| d.get_temp::<Split>(id)) else { return };
    let (lang, mut clubs) = (form.lang, how.sizes.iter().sum::<i64>());
    // the league may have got another size since it was proposed
    if let Some(now) = in_year(form.file, form.year).at("table.clubs").int().filter(|n| *n != clubs && (4..=256).contains(n)) {
        (clubs, how.sizes) = (now, share(now, how.sizes.len().min(now as usize / 2)));
    }
    let t = |en, pt| pick(lang, en, pt);
    let rounds = |n: i64| counted(n, t("round", "rodada"), t("rounds", "rodadas"));
    let mut done = false;
    ui.add_space(6.0);
    theme::inner(ui, |ui| {
        ui.label(small(ui, t("All of it is made at once: the groups, their clubs by the places of the table, their days, and what each one decides. The first group has the title and the clubs that go up; the last one, those that go down.",
            "Tudo é feito de uma vez: os grupos, os clubes deles pelas posições da tabela, os dias e o que cada um decide. O primeiro grupo fica com o título e com quem sobe; o último, com quem cai.")));
        ui.add_space(4.0);
        theme::setting(ui, t("Groups", "Grupos"), t("How many, from the top of the table down", "Quantos, do alto da tabela para baixo"), |ui| {
            let mut n = how.sizes.len();
            if ui.add(DragValue::new(&mut n).range(2..=split::MOST.min(clubs as usize / 2)).speed(0.03)).changed() {
                how.sizes = share(clubs, n);
            }
        });
        theme::setting(ui, t("Clubs in each group", "Clubes em cada grupo"), t("The others change with one, so that all the clubs of the league are in", "Os outros mudam com um, para caberem todos os clubes da liga"), |ui| { ui.horizontal(|ui| {
            for i in 0..how.sizes.len() {
                // the next group, or the one before the last, gives or takes the difference
                let other = if i + 1 < how.sizes.len() { i + 1 } else { i - 1 };
                let both = how.sizes[i] + how.sizes[other];
                if ui.add(DragValue::new(&mut how.sizes[i]).range(2..=both - 2).speed(0.05)).changed() {
                    how.sizes[other] = both - how.sizes[i];
                }
            }
        }); });
        theme::setting(ui, t("Regular season", "Fase de todos contra todos"), t("How many times each pair meets before the split", "Quantas vezes cada par se enfrenta antes da divisão"), |ui| { ui.horizontal(|ui| {
            ui.add(DragValue::new(&mut how.season_legs).range(1..=6).speed(0.03));
            ui.label(small(ui, rounds(how.season_rounds())));
        }); });
        theme::setting(ui, t("In the groups", "Nos grupos"), t("How many times each pair of a group meets", "Quantas vezes cada par de um grupo se enfrenta"), |ui| { ui.horizontal(|ui| {
            ui.add(DragValue::new(&mut how.legs).range(1..=4).speed(0.03));
            ui.label(small(ui, format!("{} · {} {}", rounds(how.group_rounds()), rounds(how.season_rounds() + how.group_rounds()), t("in all", "ao todo"))));
        }); });
        theme::setting(ui, t("Points", "Pontos"), t("What the clubs bring from the table to their group", "O que os clubes levam da tabela para o grupo"), |ui| {
            theme::choice(ui, &mut how.carry, &[(Some("all"), t("All", "Todos")), (Some("half"), t("Half", "Metade")), (None, t("From zero", "Do zero"))]);
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if theme::primary(ui, t("Make the groups", "Fazer os grupos"), true).clicked() {
                match split(form.file, nation(form), &how, form.year, lang) {
                    Ok(f) => {
                        form.replace(f);
                        done = true;
                    }
                    Err(e) => form.message = Some(e),
                }
            }
            done |= ui.button(t("Close", "Fechar")).clicked();
        });
    });
    ui.add_space(6.0);
    ui.data_mut(|d| if done { d.remove::<Split>(id) } else { d.insert_temp(id, how) });
}

fn change(form: &mut Form, new: Result<Json, String>) {
    match new {
        Ok(f) => form.replace(f),
        Err(e) => form.message = Some(e),
    }
}
