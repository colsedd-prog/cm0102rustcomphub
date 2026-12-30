//! Clubs and entrants: a club as the files cite it, the lists of clubs, and the page of who enters a competition.

use super::form::{add_button, flow, At, Form};
use super::picker::{self, Item};
use super::theme::{self, colors, small};
use crate::hub::json::{object, Json};
use crate::hub::schema::{competition as lines, Kind};
use crate::model::project::{club_name, Area};
use crate::model::swaps;
use eframe::egui::{self, Id, RichText, TextEdit, Ui};
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;
use std::sync::Arc;

/// The part of an item that cites the club: the item itself, or its `club`.
fn cited<'a>(at: &At<'a>) -> At<'a> {
    if at.v.has("club") { at.of("club") } else { at.clone() }
}

/// A club of the database as the files cite it; a guest when it is from outside the area.
fn citation(form: &Form, id: i32, area: Area) -> Json {
    let Some(club) = form.p.db.as_ref().and_then(|db| db.club(id)) else { return Json::Null };
    let mut v = object([("id", (id as i64).into()), ("name", club.name.as_str().into())]);
    if !form.p.is_of(club, area) {
        v.set("guest", true);
    }
    v
}

/// A club, on the button that changes it for another.
pub fn club(form: &mut Form, ui: &mut Ui, at: &At, width: f32) {
    let one = cited(at);
    let area = form.p.area(form.file);
    if form.p.db.is_none() {
        let mut name = club_name(one.v).unwrap_or("").to_string();
        if ui.add(TextEdit::singleline(&mut name).desired_width(width - 16.0).margin(egui::Margin::symmetric(8, 5))).changed() {
            let part = if one.v.has("db") { "db" } else { "name" };
            form.put(&if one.v.str().is_some() { one.path } else { format!("{}.{part}", one.path) }, name);
        }
        return;
    }
    let found = form.p.club(one.v);
    // the mark is in the club, or beside it
    let marked = [at, &one].into_iter().find(|x| x.v.get("guest").bool() == Some(true));
    let guest = marked.is_some();
    let outside = found.is_some_and(|c| !form.p.is_of(c, area));
    let name = found.map(|c| c.name.as_str()).or(club_name(one.v)).unwrap_or_default();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let text = match (name.is_empty(), found.is_some()) {
            (true, _) => RichText::new(form.t("Choose a club", "Escolher um clube")).italics().color(colors(ui).grey),
            (_, true) => RichText::new(name),
            _ => RichText::new(format!("⚠ {name}")).color(colors(ui).yellow),
        };
        let lists = form.lists;
        let from = if guest { Area::World } else { area };
        let star = if guest || outside { 26.0 } else { 0.0 };
        let items = || if found.is_some() { lists.clubs_in(from) } else { lists.clubs_like(name, from) };
        if let Some(x) = picker::picker(ui, Id::new((form.key, &at.path, "club")), text, width - star, form.lang, items) {
            let mut new = x.value.parse().map_or(Json::Null, |id| citation(form, id, area));
            // what is of the place and not of the club stays
            for (k, v) in one.v.members().iter().filter(|m| !["id", "name", "db", "aliases", "guest"].contains(&m.0.as_str())) {
                new.set(k, v.clone());
            }
            form.put(&one.path, new);
        }
        if star > 0.0 {
            let (symbol, tip, color) = if guest {
                ("★", form.t("Guest: from outside, on purpose. Click to take the mark off", "Convidado: de fora, de propósito. Clique para tirar a marca"), colors(ui).blue)
            } else {
                ("☆", form.t("From outside the nation or the continent. Click to mark as a guest", "De fora do país ou do continente. Clique para marcar como convidado"), colors(ui).grey)
            };
            if theme::mini(ui, symbol, tip, 22.0, Some(color)).clicked() {
                match (marked, found) {
                    (Some(x), _) => form.take_out(&format!("{}.guest", x.path)),
                    (None, Some(c)) if one.v.str().is_some() => form.put(&one.path, citation(form, c.id, area)),
                    _ => form.put(&format!("{}.guest", one.path), true),
                }
            }
        }
    });
}

/// The clubs picked one by one.
pub fn clubs(form: &mut Form, ui: &mut Ui, at: &At) {
    let n = at.v.arr().len();
    flow(ui, n, 276.0, |ui, i| {
        let one = at.item(i);
        let r = ui.push_id(i, |ui| ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            club(form, ui, &one, 250.0);
            if theme::mini(ui, "✖", form.t("Take out", "Tirar"), 22.0, None).clicked() {
                let mut a = at.v.arr().to_vec();
                a.remove(i);
                form.put(&at.path, a);
            }
        }).response.rect).inner;
        form.notes(ui, &one.path, true);
        form.mark_whole(ui, &one.path, r);
    });
    let area = form.p.area(form.file);
    let here: BTreeSet<i32> = at.v.arr().iter().filter_map(|c| form.p.club(c)).map(|c| c.id).collect();
    ui.horizontal_wrapped(|ui| {
        if form.p.db.is_none() {
            if add_button(ui, form.t("Club", "Clube")).clicked() {
                form.with(at, n, object([("name", "".into())]));
            }
            ui.label(small(ui, form.t("Open the game's folder to pick from its clubs", "Abra a pasta do jogo para escolher entre os clubes dela")));
            return;
        }
        let mut areas = vec![(area, form.t("Club", "Clube"))];
        if area != Area::World {
            areas.push((Area::World, form.t("Guest", "Convidado")));
        }
        for (from, text) in areas {
            let r = add_button(ui, text);
            let lists = form.lists;
            // the ones already in are not offered again
            let items = || Rc::new(lists.clubs_in(from).iter().filter(|c| c.value.parse().is_ok_and(|id| !here.contains(&id))).cloned().collect());
            if let Some(x) = picker::open(ui, Id::new((form.key, &at.path, text)), &r, form.lang, true, items) {
                let new = x.value.parse().map_or(Json::Null, |id| citation(form, id, area));
                let place = at.v.arr().iter().filter_map(|c| c.get("slot").int()).max();
                form.with(at, n, match place {
                    Some(last) => object([("slot", (last + 1).into()), ("club", new)]),
                    None => new,
                });
            }
        }
        ui.label(small(ui, crate::model::bracket::counted(n as i64, form.t("club", "clube"), form.t("clubs", "clubes"))));
    });
}

/// Two clubs change divisions, each in the place of the other: chosen from the clubs of the nation, whatever says where they play.
fn swap(form: &mut Form, ui: &mut Ui) {
    let Some((nation, state)) = swaps::of_league(form.p, form.file) else { return };
    theme::card(ui, |ui| {
        ui.label(theme::title(form.t("Change divisions", "Trocar de divisão"), 17.0));
        ui.label(small(ui, form.t("Choose two clubs: each one takes the place of the other, whatever the lists below and the database say. It holds in a new career.",
            "Escolha dois clubes: cada um fica no lugar do outro, seja o que for que as listas abaixo e a base digam. Vale em carreira nova.")));
        ui.add_space(6.0);
        if form.p.db.is_none() {
            ui.label(form.t("Open the game's folder first: the clubs come from its database.", "Abra antes a pasta do jogo: os clubes vêm da base dela."));
            form.folder |= theme::primary(ui, form.t("Open the game's folder…", "Abrir a pasta do jogo…"), true).clicked();
            return;
        }
        // where every club plays is worked out again only when a file changes
        let id = Id::new(("swaps", &nation, state, form.p.revision, form.lang == crate::hub::lang::Lang::Pt));
        let places = ui.data(|d| d.get_temp::<Arc<HashMap<i32, String>>>(id)).unwrap_or_else(|| {
            let places = Arc::new(swaps::places(form.p, &nation, state, form.lang));
            ui.data_mut(|d| d.insert_temp(id, places.clone()));
            places
        });
        let chosen = Id::new((form.key, "swap"));
        let mut two: [Option<i32>; 2] = ui.data(|d| d.get_temp(chosen)).unwrap_or_default();
        let name = |id: i32| form.p.db.as_ref().and_then(|db| db.club(id)).map_or(String::new(), |c| c.name.clone());
        ui.horizontal_wrapped(|ui| {
            for i in 0..2 {
                if i == 1 {
                    ui.label("⇄");
                }
                let (lists, places) = (form.lists, places.clone());
                let items = || Rc::new(lists.clubs_in(Area::World).iter().filter_map(|c| Some(Item::new(c.value.as_str(), c.name.as_str(), places.get(&c.value.parse().ok()?)?.as_str()))).collect());
                let shown = two[i].map_or_else(|| RichText::new(form.t("Choose a club", "Escolher um clube")).italics().color(colors(ui).grey), |id| RichText::new(name(id)));
                if let Some(x) = picker::picker(ui, chosen.with(i), shown, 250.0, form.lang, items) {
                    two[i] = x.value.parse().ok();
                }
            }
            if theme::primary(ui, form.t("Change", "Trocar"), matches!(two, [Some(a), Some(b)] if places.get(&a) != places.get(&b))).clicked() {
                if let [Some(a), Some(b)] = two {
                    form.files.extend(swaps::with(form.p, &nation, [a, b], state).map(|file| (nation.clone(), file)));
                    two = [None; 2];
                }
            }
        });
        ui.data_mut(|d| d.insert_temp(chosen, two));
        match two {
            [Some(a), Some(b)] if places.get(&a) == places.get(&b) => _ = ui.label(small(ui, form.t("They are in the same division already.", "Os dois já estão na mesma divisão."))),
            _ => two.iter().flatten().filter_map(|id| Some((name(*id), places.get(id)?))).for_each(|(club, at)| _ = ui.label(small(ui, format!("{club}: {at}")))),
        }
        let done: Vec<(usize, String)> = form.p.file(&nation).into_iter().flat_map(|f| swaps::made(f, state)).map(|(i, s)| (i, swaps::names(s).join("  ⇄  "))).collect();
        for (i, text) in done {
            ui.push_id(i, |ui| ui.horizontal(|ui| {
                ui.label(text);
                if theme::mini(ui, "✖", form.t("Take out", "Tirar"), 22.0, None).clicked() {
                    form.files.extend(swaps::without(form.p, &nation, i).map(|file| (nation.clone(), file)));
                }
            }));
        }
    });
}

/// What a list of picked clubs does in a league that is not what it looks like.
fn about_lists(form: &Form, ui: &mut Ui) {
    if swaps::of_league(form.p, form.file).is_none() {
        return;
    }
    // (the ones that lose clubs have the ⚠)
    let mut say = |text: String| _ = ui.label(if text.starts_with('⚠') { small(ui, text).color(colors(ui).yellow) } else { small(ui, text) });
    for (n, asked) in swaps::short_lists(form.file) {
        if 2 * n < asked {
            say(match form.lang {
                crate::hub::lang::Lang::En => format!("A list has {n} of the {asked} clubs: they come in, and the others stay."),
                crate::hub::lang::Lang::Pt => format!("Uma lista tem {n} dos {asked} clubes: eles entram, e os outros ficam."),
            });
            continue;
        }
        say(match form.lang {
            crate::hub::lang::Lang::En => format!("⚠ A list has {n} of the {asked} clubs: the ones that are not in it leave the league. To move one club, use \"Change divisions\"."),
            crate::hub::lang::Lang::Pt => format!("⚠ Uma lista tem {n} dos {asked} clubes: os que não estão nela saem da liga. Para mudar um clube só, use \"Trocar de divisão\"."),
        });
    }
    if form.file.get("entrants").arr().iter().any(|e| e.has("clubs") && e.has("from_year")) {
        say(form.t("⚠ Each list holds in its own year. A career of Brazil begins in December and takes the list of the next year.",
            "⚠ Cada lista vale no ano dela. A carreira do Brasil começa em dezembro e já usa a lista do ano seguinte.").to_string());
    }
}

/// Who enters, line by line.
pub fn page(form: &mut Form, ui: &mut Ui) {
    swap(form, ui);
    let at = form.at("entrants");
    theme::card(ui, |ui| {
        ui.label(theme::title(form.t("Who enters", "Quem entra"), 17.0));
        ui.label(small(ui, form.t("The lines are read in order: the first ones take their places first.", "As linhas valem em ordem: as primeiras ocupam as vagas antes.")));
        ui.add_space(6.0);
        if let Json::Obj(_) = at.v {
            return form.rows(ui, lines::CONTINENTAL_ENTRANTS, &at);
        }
        if at.v.arr().is_empty() {
            let league = form.file.at("class.type").str() == Some("league");
            ui.label(if league {
                form.t("The clubs of this league are the ones its division has in the database.", "Os clubes desta liga são os que a divisão dela tem na base.")
            } else {
                form.t("The file does not say who enters: the game's own rule holds.", "O arquivo não diz quem entra: vale a regra do próprio jogo.")
            });
            ui.add_space(4.0);
        }
        about_lists(form, ui);
        form.cards(ui, Kind::Group(lines::ENTRANT), &at, None);
        let r = add_button(ui, form.t("Line", "Linha"));
        let nation = form.file.at("identity.nation").str().unwrap_or("").to_string();
        let total = form.file.at("table.clubs").int().unwrap_or(32);
        let first: Vec<(Json, Item)> = [
            (r#"{"from": "", "positions": "1..4"}"#.to_string(), "Places of a competition", "Posições de uma competição", "the 1st to 4th of a league", "do 1º ao 4º de uma liga"),
            (r#"{"from": "", "winner": true}"#.to_string(), "The champion of a competition", "O campeão de uma competição", "", ""),
            (r#"{"clubs": []}"#.to_string(), "Clubs picked one by one", "Clubes escolhidos um a um", "guests too", "convidados também"),
            (format!(r#"{{"from": {{"nation": "{nation}"}}, "order": "reputation", "fill_to": {total}}}"#), "The best clubs of a nation, up to the number", "Os melhores clubes de um país, até completar", "by reputation", "pela reputação"),
            (r#"{"holder": true}"#.to_string(), "The holder", "O atual campeão", "", ""),
        ].into_iter().enumerate().filter_map(|(i, (text, en, pt, note_en, note_pt))| Some((Json::parse(&text).ok()?, Item::new(i.to_string(), form.t(en, pt), form.t(note_en, note_pt))))).collect();
        let items = || Rc::new(first.iter().map(|x| x.1.clone()).collect());
        if let Some(v) = picker::open(ui, Id::new((form.key, "new line")), &r, form.lang, false, items).and_then(|x| first.get(x.value.parse::<usize>().ok()?)) {
            let end = at.v.arr().len();
            open_card(ui, form, &format!("entrants.{end}"));
            form.with(&at, end, v.0.clone());
        }
    });
}

/// A card that is open the first time it is drawn: the one of an item just added.
pub fn open_card(ui: &Ui, form: &Form, path: &str) {
    let mut s = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), Id::new((form.key, path, "open")), true);
    s.set_open(true);
    s.store(ui.ctx());
}
