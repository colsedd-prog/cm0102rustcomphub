//! The calendar: a season seen as a year of days, the rounds as a table, and the generator with what it would make.

use super::form::{add_button, At, Form};
use super::theme::{self, colors, small};
use crate::hub::calendar::{problems, rounds_of, Day, Request, WEEKDAYS};
use crate::hub::json::{object, Json};
use crate::hub::lang::{pick, Lang};
use crate::hub::schema::{self, competition as lines, words, Kind};
use crate::model::bracket::counted;
use crate::model::dates::{by_stages, day_of, played, stage_dates, table_dates};
use crate::model::project::Edit;
use crate::model::say;
use crate::model::tree::word;
use crate::model::years::{in_year, places, under, written_at};
use eframe::egui::{self, FontId, Id, Rect, RichText, Sense, Stroke, Ui, Vec2};
use std::collections::BTreeMap;
use std::sync::Arc;

fn weekday(day: Day, lang: Lang) -> String {
    word(words::WEEKDAYS, WEEKDAYS[day.weekday() as usize], lang).chars().take(3).collect::<String>().to_lowercase()
}

/// "sat 18/08/2001"
pub fn real(day: Day, lang: Lang) -> String {
    format!("{} {day}", weekday(day, lang))
}

/// The rounds of a league as a table: one line for each. Where it does not fit it moves sideways.
pub fn table<'a>(form: &mut Form<'a>, ui: &mut Ui, at: &At<'a>) {
    ui.scope(|ui| {
        // the mark of a place is drawn outside it
        ui.visuals_mut().clip_rect_margin = 8.0;
        egui::ScrollArea::horizontal().id_salt(&at.path).show(ui, |ui| rows(form, ui, at));
    });
}

fn rows<'a>(form: &mut Form<'a>, ui: &mut Ui, at: &At<'a>) {
    let n = at.v.arr().len();
    let lang = form.lang;
    let field = |k: &str| lines::LEAGUE_ROUND.iter().find(|f| f.key == k);
    // the columns: the number, then the day as it is written, the day it falls on, the time and the rest
    let widths = [26.0, 152.0, 112.0, 128.0, 112.0, 112.0, 74.0];
    if n > 0 {
        ui.horizontal(|ui| {
            for (i, (en, pt)) in [("", ""), ("Date", "Data"), ("Year", "Ano"), ("Weekday", "Dia da semana"), ("", ""), ("Time", "Horário"), ("TV", "TV")].into_iter().enumerate() {
                let text = if i == 4 { format!("{} {}", form.t("In", "Em"), form.year) } else { form.t(en, pt).to_string() };
                theme::column(ui, widths[i], |ui| ui.add(egui::Label::new(small(ui, text)).truncate()));
            }
        });
    }
    // what a round says besides its line, under it
    let under = ["value", "matches", "round", "match", "tv"];
    for i in 0..n {
        let one = at.item(i);
        let more = Id::new((form.key, &one.path, "more"));
        let mut open = ui.data(|d| d.get_temp::<bool>(more)).unwrap_or(false) || under.iter().any(|k| form.leads(&one.of(k).path));
        let cell = |form: &mut Form<'a>, ui: &mut Ui, k: &str, width: f32| {
            let Some(f) = field(k) else { return };
            let r = ui.scope(|ui| form.control(ui, f.kind, &one.of(k), f.null, width)).response.rect;
            form.mark(ui, &one.of(k).path, r);
        };
        let r = ui.push_id(i, |ui| ui.horizontal(|ui| {
            let color = if one.changed() { colors(ui).edited } else { colors(ui).grey };
            ui.add_sized([widths[0], 28.0], egui::Label::new(RichText::new((i + 1).to_string()).size(13.0).color(color)));
            for (k, w) in [("date", widths[1]), ("year", widths[2]), ("weekday", widths[3])] {
                cell(form, ui, k, w);
            }
            let day = day_of(one.v, form.year);
            let text = day.map_or("–".to_string(), |d| real(d, lang));
            let weekend = day.is_some_and(|d| d.weekday() >= 5);
            ui.add_sized([widths[4], 28.0], egui::Label::new(RichText::new(text).size(13.0).color(if weekend { colors(ui).green } else { colors(ui).blue })));
            cell(form, ui, "slot", widths[5]);
            let moved = one.v.get("tv").arr().len();
            let tv = if moved > 0 { moved.to_string() } else { "–".to_string() };
            if ui.add_sized([widths[6] - 20.0, 26.0], egui::Button::new(RichText::new(format!("{tv} {}", if open { "▾" } else { "▸" })).size(13.0))).on_hover_text(form.t("Matches moved for television, the ground and what else the round says", "Jogos mudados pela televisão, o estádio e o que mais a rodada diz")).clicked() {
                open = !open;
            }
            ui.spacing_mut().item_spacing.x = 0.0;
            if theme::mini(ui, "➕", form.t("One more round after this one", "Mais uma rodada depois desta"), 22.0, None).clicked() {
                form.with(at, i + 1, week_after(one.v, form.year));
            }
            if theme::mini(ui, "✖", form.t("Take the round out", "Tirar a rodada"), 22.0, None).clicked() {
                let mut a = at.v.arr().to_vec();
                a.remove(i);
                form.put(&at.path, a);
            }
        }).response.rect).inner;
        form.notes(ui, &one.path, true);
        form.mark(ui, &one.path, r);
        ui.data_mut(|d| d.insert_temp(more, open));
        if open {
            let r = ui.indent(("more", i), |ui| {
                let rest: Vec<_> = under[..4].iter().filter(|k| one.v.has(k)).filter_map(|k| Some((field(k)?, one.of(k)))).collect();
                form.cells(ui, &rest);
                if let Some(f) = field("tv") {
                    let width = ui.available_width();
                    form.control(ui, f.kind, &one.of("tv"), None, width);
                }
            }).response.rect;
            form.mark(ui, &one.of("tv").path, r);
        }
    }
    if add_button(ui, form.t("Round", "Rodada")).clicked() {
        let new = at.v.arr().last().map_or_else(|| schema::blank(Kind::Group(lines::LEAGUE_ROUND)), |r| week_after(r, form.year));
        form.with(at, n, new);
    }
}

/// A round a week after another one, with nothing moved.
fn week_after(round: &Json, year: i32) -> Json {
    let mut v = round.clone();
    if let Some((d, m, y)) = day_of(round, year).map(|d| d.plus(7).date()) {
        v.set("date", format!("{d:02}/{m:02}"));
        v.set("year", (y - year) as i64);
    }
    v.set("tv", Vec::new());
    v
}

/// The days of a season, a month on each line. Weekend days are green and the others blue; the days without matches
/// are dark, and a day with something wrong is red. What the colours are is said below.
fn year_of_days(ui: &mut Ui, days: &BTreeMap<Day, (String, bool)>, closed: &[(Day, Day)], lang: Lang) {
    let (Some(first), Some(last)) = (days.keys().next(), days.keys().last()) else { return };
    let ((_, m, y), (_, m2, y2)) = (first.date(), last.date());
    let months = ((y2 - y) * 12 + m2 - m + 1).clamp(1, 26);
    let (cell, label) = (17.0, 62.0);
    let (rect, r) = ui.allocate_exact_size(Vec2::new(label + 31.0 * cell, (months + 1) as f32 * cell), Sense::hover());
    let c = colors(ui);
    let font = FontId::proportional(11.5);
    let p = ui.painter_at(rect);
    for d in [1, 5, 10, 15, 20, 25, 30] {
        p.text(egui::pos2(rect.left() + label + (d as f32 - 0.5) * cell, rect.top() + cell / 2.0), egui::Align2::CENTER_CENTER, d.to_string(), font.clone(), c.grey);
    }
    for i in 0..months {
        let (year, month) = (y + (m - 1 + i) / 12, (m - 1 + i) % 12 + 1);
        let top = rect.top() + (i + 1) as f32 * cell;
        let name: String = say::month(month as u8, lang).chars().take(3).collect();
        p.text(egui::pos2(rect.left(), top + cell / 2.0), egui::Align2::LEFT_CENTER, format!("{name} {year}"), font.clone(), c.grey);
        for d in 1..=31 {
            let day = Day::new(d, month, year);
            if day.date() != (d, month, year) {
                continue;
            }
            let square = Rect::from_min_size(egui::pos2(rect.left() + label + (d - 1) as f32 * cell, top), Vec2::splat(cell)).shrink(1.5);
            let off = closed.iter().any(|x| x.0 <= day && day <= x.1);
            let (fill, edge) = match days.get(&day) {
                Some((_, true)) => (c.red, c.red),
                Some(_) if day.weekday() >= 5 => (c.green, c.green),
                Some(_) => (c.blue, c.blue),
                None if off => (c.back, c.grey.gamma_multiply(0.5)),
                None if day.weekday() >= 5 => (c.inner, c.grey.gamma_multiply(0.45)),
                None => (c.inner, c.line),
            };
            p.rect(square, 3.0, fill, Stroke::new(1.0_f32, edge), egui::StrokeKind::Inside);
            if r.hover_pos().is_some_and(|m| square.contains(m)) {
                let what = days.get(&day).map(|x| x.0.as_str()).or(off.then_some(if lang == Lang::En { "no matches" } else { "sem jogos" }));
                r.clone().on_hover_text_at_pointer(what.map_or(real(day, lang), |t| format!("{}\n{t}", real(day, lang))));
            }
        }
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(4.0, 0.0);
        let mut mark = |fill, edge, text: &str| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
            ui.painter().rect(Rect::from_center_size(rect.center(), Vec2::splat(11.0)), 3.0, fill, Stroke::new(1.0_f32, edge), egui::StrokeKind::Inside);
            ui.label(small(ui, text));
            ui.add_space(8.0);
        };
        mark(c.green, c.green, pick(lang, "weekend", "fim de semana"));
        mark(c.blue, c.blue, pick(lang, "midweek", "meio da semana"));
        if !closed.is_empty() {
            mark(c.back, c.grey.gamma_multiply(0.5), pick(lang, "no matches allowed", "dia sem jogos"));
        }
        if days.values().any(|d| d.1) {
            mark(c.red, c.red, pick(lang, "clash", "choque"));
        }
    });
}

/// What the generator would make, kept while nothing changes.
#[derive(Clone)]
struct Preview {
    of: (String, u64, i32, Lang),
    made: Arc<Result<Made, String>>,
}

struct Made {
    edits: Vec<Edit>,
    /// The days, for the picture.
    days: BTreeMap<Day, (String, bool)>,
    problems: Vec<String>,
    count: usize,
    /// Whether the dates of other years are made too.
    others: bool,
}

fn make(form: &Form, nation: &Json) -> Result<Made, String> {
    let (year, lang) = (form.year, form.lang);
    let others = |edits: &[Edit]| {
        let rounds = edits.iter().filter(|e| e.path.ends_with("rounds") && e.value.is_some());
        rounds.filter(|e| under(&e.path).map_or(written_at(form.file, &e.path, year) != e.path, |own| written_at(form.file, &own, year) != e.path)).count() > 0
    };
    if by_stages(&in_year(form.file, year)) {
        let edits = stage_dates(form.file, nation, year, lang)?;
        let mut new = form.file.clone();
        edits.iter().for_each(|e| {
            new.set(&e.path, e.value.clone().unwrap_or(Json::Null));
        });
        let days = days_in_words(form, &in_year(&new, year), &[]);
        return Ok(Made { count: days.len(), others: others(&edits), edits, days, problems: Vec::new() });
    }
    let (edits, rounds, r) = table_dates(form.file, nation, year, lang)?;
    let wrong = problems(&rounds, &r);
    let days = rounds.iter().enumerate().map(|(i, x)| (x.day, (form_round(lang, i), wrong.iter().any(|w| w.0 == i)))).collect();
    Ok(Made { count: rounds.len(), others: others(&edits), edits, days, problems: wrong.into_iter().map(|(i, t)| format!("{}: {t}", form_round(lang, i))).collect() })
}

fn form_round(lang: Lang, i: usize) -> String {
    format!("{} {}", if lang == Lang::En { "Round" } else { "Rodada" }, i + 1)
}

/// The days of the file with what is played on each.
fn days_in_words(form: &Form, file: &Json, wrong: &[(usize, String)]) -> BTreeMap<Day, (String, bool)> {
    let mut out: BTreeMap<Day, (String, bool)> = BTreeMap::new();
    for (i, x) in played(file, form.year).into_iter().enumerate() {
        let text = match x.path.split('.').collect::<Vec<_>>()[..] {
            ["calendar", ..] => form_round(form.lang, i),
            ["stages", at, list, k, ..] => {
                let round = file.at(&format!("stages.{at}.{list}.{k}"));
                let name = at.parse().ok().and_then(|at| form.stage_name(at));
                let what = if round.has("match") { form.say().cup_round(round) } else { form_round(form.lang, k.parse().unwrap_or(0)) };
                name.map_or(what.clone(), |n| if what.starts_with(&n) { what.clone() } else { format!("{n}: {what}") })
            }
            _ => form.t("Play-off", "Play-off").to_string(),
        };
        let bad = wrong.iter().any(|w| w.0 == i);
        let e = out.entry(x.day).or_insert((text.clone(), false));
        if !e.0.contains(&text) {
            e.0 = format!("{}\n{text}", e.0);
        }
        e.1 |= bad;
    }
    out
}

pub fn page(form: &mut Form, ui: &mut Ui, year: &mut i32) {
    let lang = form.lang;
    let nation_key = form.file.at("identity.nation").str().map(|n| format!("nation:{n}"));
    let nation = nation_key.and_then(|k| form.p.file(&k)).unwrap_or(&Json::Null);
    let now = in_year(form.file, form.year);
    let request = Request::read(&[&now], nation, form.year, lang);
    let main = rounds_of(now.get("calendar"), form.year);
    // the original's own calendar is not the player's to answer for
    let as_it_was = form.p.entry(form.key).is_some_and(|e| !e.is_mine());
    let wrong = request.as_ref().map(|r| problems(&main, r)).ok().filter(|_| !as_it_was).unwrap_or_default();
    let days = days_in_words(form, &now, &wrong);
    // the calendars the file has for different years, and the one of this season
    let all = places(form.file, "calendar", form.year);
    let calendar = written_at(form.file, "calendar", form.year);
    if let Some((_, y)) = all.iter().find(|x| x.0 == "calendar" && calendar != x.0).filter(|_| form.leads("calendar")) {
        *year = *y;
    }

    theme::card(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(theme::title(form.t("The season", "A temporada"), 17.0));
            ui.label(small(ui, form.t("starting in", "que começa em")));
            ui.add(egui::DragValue::new(year).range(1990..=2100).speed(0.05)).on_hover_text(form.t("The season to see: what changes by year changes with it", "A temporada que se vê: o que muda por ano muda com ela"));
            if let (Some(a), Some(b)) = (days.keys().next(), days.keys().last()) {
                let midweek = days.keys().filter(|d| d.weekday() < 5).count();
                let count = counted(days.len() as i64, form.t("day with matches", "dia com jogos"), form.t("days with matches", "dias com jogos"));
                ui.label(small(ui, format!("{count} · {} – {} · {midweek} {}", real(*a, lang), real(*b, lang), form.t("in midweek", "no meio da semana"))));
            }
        });
        if all.len() > 1 {
            let names: Vec<String> = all.iter().map(|(at, _)| match at.strip_suffix(".calendar") {
                Some(change) => form.say().when(form.file.at(change)),
                None => form.t("The other years", "Os outros anos").to_string(),
            }).collect();
            let options: Vec<(usize, &str)> = names.iter().enumerate().map(|(i, n)| (i, n.as_str())).collect();
            let mut chosen = all.iter().position(|x| x.0 == calendar).unwrap_or(0);
            ui.horizontal(|ui| {
                ui.label(small(ui, form.t("The dates change by year:", "As datas mudam por ano:")));
                if theme::choice(ui, &mut chosen, &options) {
                    *year = all[chosen].1;
                }
            });
        }
        ui.add_space(6.0);
        let closed = request.as_ref().map(|r| r.breaks.clone()).unwrap_or_default();
        if days.is_empty() {
            ui.label(form.t("This file has no dates: the game's own hold, or the generator can make them.", "Este arquivo não tem datas: valem as do próprio jogo, ou o gerador pode criá-las."));
        }
        year_of_days(ui, &days, &closed, lang);
        for (i, text) in &wrong {
            ui.label(RichText::new(format!("⚠ {}: {text}", form_round(lang, *i))).size(12.5).color(colors(ui).yellow));
        }
    });
    generator(form, ui, nation);

    let at = form.at(&calendar);
    if !at.v.is_null() {
        theme::card(ui, |ui| {
            ui.label(theme::title(form.t("The dates", "As datas"), 17.0));
            ui.label(small(ui, form.t("A date with a weekday moves to the nearest such day of the season.", "Uma data com dia da semana vai para o dia desses mais próximo na temporada.")));
            ui.add_space(4.0);
            if calendar != "calendar" {
                form.notes(ui, &calendar, false);
            }
            form.rows(ui, lines::CALENDAR, &at);
        });
    }
}

fn generator(form: &mut Form, ui: &mut Ui, nation: &Json) {
    let lang = form.lang;
    theme::card(ui, |ui| {
        ui.label(theme::title(form.t("Make the dates", "Gerar as datas"), 17.0));
        ui.label(small(ui, form.t("Spreads the rounds over the season by these settings. Nothing changes until you accept.", "Distribui as rodadas pela temporada com estes ajustes. Nada muda até você aceitar.")));
        ui.add_space(6.0);
        for (key, fields) in [("dates", lines::DATES), ("generator", lines::GENERATOR), ("conflicts", lines::CONFLICTS)] {
            let at = form.at(key);
            let Some(f) = lines::COMPETITION.iter().find(|f| f.key == key) else { continue };
            if at.v.is_null() {
                continue;
            }
            let open = key == "generator" || form.leads(key);
            let text = form.say().value(f.kind, at.v);
            form.card(ui, &at, &format!("{}: {text}", f.label(lang)), None, open, |_, _| {}, |form, ui| form.rows(ui, fields, &at));
        }
        // a first set of values for the blocks the file does not have
        let missing: Vec<(&str, &str, Json)> = [
            ("dates", form.t("Dates of the season", "Datas da temporada"), first_dates(form.file, nation, form.year)),
            ("generator", form.t("Settings of the generator", "Ajustes do gerador"), first_settings()),
            ("conflicts", form.t("Clashes with other dates", "Choques com outras datas"), object([("national_team_dates", "next_free_day".into()), ("banned_dates", "next_free_day".into())])),
        ].into_iter().filter(|x| form.file.get(x.0).is_null()).collect();
        if !missing.is_empty() {
            ui.horizontal(|ui| {
                for (key, text, first) in missing {
                    if add_button(ui, text).clicked() {
                        form.put(key, first);
                    }
                }
            });
        }
        ui.add_space(6.0);
        let id = Id::new((form.key, "preview"));
        let mut on = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
        let of = (form.key.to_string(), form.p.revision, form.year, lang);
        ui.horizontal(|ui| {
            if ui.button(if on { form.t("Close the preview", "Fechar a prévia") } else { form.t("See what it makes", "Ver o que ele gera") }).clicked() {
                on = !on;
                ui.data_mut(|d| d.insert_temp(id, on));
            }
            if !on {
                return;
            }
            let kept: Option<Preview> = ui.data(|d| d.get_temp(id.with("made")));
            let preview = kept.filter(|k| k.of == of).unwrap_or_else(|| {
                let new = Preview { of, made: Arc::new(make(form, nation)) };
                ui.data_mut(|d| d.insert_temp(id.with("made"), new.clone()));
                new
            });
            match &*preview.made {
                Err(e) => {
                    ui.label(RichText::new(format!("⚠ {e}")).color(colors(ui).red));
                }
                Ok(made) => {
                    if theme::primary(ui, form.t("Use these dates", "Usar estas datas"), true).clicked() {
                        form.edits.extend(made.edits.iter().cloned());
                        ui.data_mut(|d| d.insert_temp(id, false));
                    }
                }
            }
        });
        let shown: Option<Preview> = ui.data(|d| d.get_temp(id.with("made"))).filter(|_| on);
        if let Some(Ok(made)) = shown.as_ref().map(|p| &*p.made) {
            ui.add_space(6.0);
            theme::inner(ui, |ui| {
                if let (Some(a), Some(b)) = (made.days.keys().next(), made.days.keys().last()) {
                    let midweek = made.days.keys().filter(|d| d.weekday() < 5).count();
                    let count = counted(made.count as i64, form.t("round", "rodada"), form.t("rounds", "rodadas"));
                    ui.label(format!("{count} · {} – {} · {midweek} {}", real(*a, lang), real(*b, lang), form.t("in midweek", "no meio da semana")));
                }
                if made.others {
                    ui.label(small(ui, form.t("The dates this file has for other years are made again too.", "As datas que este arquivo tem para outros anos também são refeitas.")));
                }
                if made.edits.iter().any(|e| e.path.ends_with("rounds_from_main")) {
                    ui.label(small(ui, form.t("The halves or periods of the season go along: each keeps its share of the rounds.", "Os turnos ou períodos da temporada vão junto: cada um fica com a parte dele das rodadas.")));
                }
                let closed = Request::read(&[&in_year(form.file, form.year)], nation, form.year, lang).map(|r| r.breaks).unwrap_or_default();
                year_of_days(ui, &made.days, &closed, lang);
                for text in made.problems.iter().take(12) {
                    ui.label(RichText::new(format!("⚠ {text}")).size(12.5).color(colors(ui).yellow));
                }
            });
        }
    });
}

/// The season of the nation, or the days between the first and the last match the file has now.
fn first_dates(file: &Json, nation: &Json, year: i32) -> Json {
    let days: Vec<Day> = played(&in_year(file, year), year).into_iter().map(|x| x.day).collect();
    let text = |d: Option<&Day>| d.map(|d| d.date()).map(|(d, m, _)| format!("{d:02}/{m:02}"));
    let of = |k: &str, own: Option<String>, last: &str| Json::from(own.or(nation.at(&format!("season.{k}")).str().map(str::to_string)).unwrap_or(last.to_string()));
    object([("start", of("start", text(days.iter().min()), "01/08")), ("end", of("end", text(days.iter().max()), "31/05"))])
}

fn first_settings() -> Json {
    object([("weekdays", vec![Json::from("sat")].into()), ("midweek", vec![Json::from("wed")].into()), ("slot", "afternoon".into()), ("min_rest_days", 2i64.into())])
}
