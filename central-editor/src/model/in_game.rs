//! What the pages of the editor do to the files of a real game, written to a folder to be played: `HUB_GAME=<a folder with
//! Data>`, `HUB_GAME_OUT=<where each case leaves its central folder>`, `cargo test --release in_game -- --ignored --nocapture`.
//! `HUB_GAME_ONLY=<part of a name>` makes only those. `HUB_GAME_LINKS=<the game's name>=<the database's>;...` corrects links of
//! the page of the database first (with nothing after the "=": none).

use super::dates::{by_stages, stage_dates, table_dates};
use super::exchange::{self, Choice};
use super::project::tests::set;
use super::project::{Edit, Given, Project};
use super::split::{split, Split};
use super::stages;
use super::wizard::clubs_of;
use super::years::{in_year, written_at};
use crate::hub::json::{object, Json};
use crate::hub::lang::Lang;
use std::path::PathBuf;

const YEAR: i32 = 2001;

fn out(path: &str) -> Edit {
    Edit { path: path.to_string(), value: None }
}

/// "See what it makes" and "Use these dates" of the page Calendar.
fn new_dates(p: &mut Project, key: &str) {
    let file = p.file(key).unwrap().clone();
    let nation = file.at("identity.nation").str().and_then(|n| p.file(&format!("nation:{n}"))).cloned().unwrap_or(Json::Null);
    let now = in_year(&file, YEAR);
    let made = match by_stages(&now) {
        true => stage_dates(&file, &nation, YEAR, Lang::En),
        false => table_dates(&file, &nation, YEAR, Lang::En).map(|x| x.0),
    };
    match made {
        Ok(edits) => _ = p.edit(key, &edits),
        Err(e) => println!("   generator of {key}: {e}"),
    }
}

/// The button "Stage" of the page Stages.
fn stage(p: &mut Project, key: &str, kind: &str) {
    match stages::add(p.file(key).unwrap(), kind, Lang::En) {
        Ok(f) => p.change(vec![(key.to_string(), Some(f))], None, ""),
        Err(e) => println!("   {key}: {e}"),
    }
}

/// The button "Split the table into groups" of the page Stages.
fn split_table(p: &mut Project, key: &str) {
    let file = p.file(key).unwrap().clone();
    let nation = p.file(&format!("nation:{}", file.at("identity.nation").str().unwrap())).unwrap().clone();
    match Split::propose(&file, &nation, YEAR, Lang::En).and_then(|how| split(&file, &nation, &how, YEAR, Lang::En)) {
        Ok(f) => p.change(vec![(key.to_string(), Some(f))], None, ""),
        Err(e) => println!("   {key}: {e}"),
    }
}

fn texts(list: &[&str]) -> Json {
    list.iter().map(|s| Json::from(*s)).collect::<Vec<_>>().into()
}

/// A play-off of four: the final the button makes, with one more round before it.
fn play_off(p: &mut Project, key: &str, at: usize, sides: [&str; 4]) {
    stage(p, key, "knockout");
    let s = format!("stages.{at}");
    let last = p.file(key).unwrap().at(&format!("{s}.rounds.0")).clone();
    p.edit(key, &[set(&format!("{s}.sides"), texts(&sides))]);
    p.edit(key, &[set(&format!("{s}.decides"), "promotion")]);
    let mut first = last.clone();
    first.set("teams", [4i64, 2, 4, 0].map(Json::from).to_vec());
    first.set("name", 130i64);
    let mut last = last;
    last.set("teams", [2i64, 1, 0, 0].map(Json::from).to_vec());
    last.set("match.date", "09/06");
    last.set("draw.date", "04/06");
    p.edit(key, &[set(&format!("{s}.rounds"), vec![first, last])]);
}

type Case = (&'static str, fn(&mut Project));

const CASES: &[Case] = &[
    ("eng22", |p| {
        p.edit("eng_prm", &[set("table.clubs", 22i64)]);
        new_dates(p, "eng_prm");
    }),
    ("eng18", |p| {
        p.edit("eng_prm", &[set("table.clubs", 18i64)]);
        new_dates(p, "eng_prm");
    }),
    ("ger20", |p| {
        p.edit("ger_first", &[set("table.clubs", 20i64)]);
        new_dates(p, "ger_first");
    }),
    ("sco_three_legs", |p| {
        p.edit("sco_first", &[set("rules.legs", 3i64)]);
        new_dates(p, "sco_first");
    }),
    ("den_four_legs", |p| {
        p.edit("den_prm", &[set("rules.legs", 4i64)]);
        new_dates(p, "den_prm");
    }),
    ("eng_four_down", |p| {
        p.edit("eng_prm", &[set("rules.promotion.relegated", 4i64)]);
        p.edit("eng_first", &[set("rules.promotion.direct", 3i64)]);
    }),
    ("ger_four_down", |p| {
        p.edit("ger_first", &[set("rules.promotion.relegated", 4i64)]);
        p.edit("ger_second", &[set("rules.promotion.direct", 4i64)]);
    }),
    ("spa_four_down", |p| {
        p.edit("spa_first", &[set("rules.promotion.relegated", 4i64)]);
        p.edit("spa_second", &[set("rules.promotion.direct", 4i64)]);
    }),
    ("ger_play_off", |p| {
        p.edit("ger_second", &[set("rules.promotion.direct", 2i64)]);
        p.edit("ger_second", &[set("rules.promotion.playoff_up", 4i64)]);
        play_off(p, "ger_second", 0, ["table:3", "table:6", "table:4", "table:5"]);
    }),
    ("eng_title_play_off", |p| {
        stage(p, "eng_prm", "knockout");
    }),
    ("den_split", |p| {
        p.edit("den_prm", &[set("rules.legs", 2i64)]);
        p.edit("den_prm", &[set("dates", object([("end", "05/05".into())]))]);
        new_dates(p, "den_prm");
        for (i, (sides, decides, down)) in [(["table:1", "table:2", "table:3", "table:4", "table:5", "table:6"], "title", 0i64), (["table:7", "table:8", "table:9", "table:10", "table:11", "table:12"], "relegation", 2)].into_iter().enumerate() {
            stage(p, "den_prm", "league");
            let s = format!("stages.{i}");
            p.edit("den_prm", &[set(&format!("{s}.sides"), texts(&sides))]);
            p.edit("den_prm", &[set(&format!("{s}.legs"), 1i64)]);
            p.edit("den_prm", &[set(&format!("{s}.carry"), "all")]);
            p.edit("den_prm", &[set(&format!("{s}.decides"), decides)]);
            p.edit("den_prm", &[set(&format!("{s}.places"), object([("direct", (1 - i as i64).into()), ("playoff_up", 0i64.into()), ("playoff_down", 0i64.into()), ("relegated", down.into())]))]);
            let round = p.file("den_prm").unwrap().at(&format!("{s}.rounds.0")).clone();
            let rounds: Vec<Json> = ["28/05", "01/06", "04/06", "08/06", "11/06"].iter().map(|d| {
                let mut r = round.clone();
                r.set("date", *d);
                r.set("weekday", Json::Null);
                r
            }).collect();
            p.edit("den_prm", &[set(&format!("{s}.rounds"), rounds)]);
        }
    }),
    // "Split the table into groups", as it is proposed
    ("eng_split", |p| split_table(p, "eng_prm")),
    ("den_first_split", |p| split_table(p, "den_first")),
    // the league below goes along by itself
    ("eng_two_down", |p| {
        p.edit("eng_prm", &[set("rules.promotion.relegated", 2i64)]);
    }),
    ("nir_two_groups", |p| {
        p.edit("nir_lge_cup", &[set("stages.0.count", 2i64)]);
        p.edit("nir_lge_cup", &[set("stages.0.size", 10i64), set("stages.0.qualify", 4i64)]);
        new_dates(p, "nir_lge_cup");
    }),
    ("eng_cup_dates", |p| new_dates(p, "eng_fa_cup")),
    ("ger_cup_dates", |p| new_dates(p, "ger_cup")),
    ("eng_bench_points", |p| {
        p.edit("eng_prm", &[set("rules.bench", 7i64)]);
        p.edit("eng_prm", &[set("rules.points_win", 2i64)]);
    }),
    ("bra_points", |p| {
        p.edit("bra_nat_first", &[set("rules.bench", 7i64)]);
        p.edit("bra_nat_first", &[set("rules.points_win", 2i64)]);
    }),
    ("eng_off", |p| {
        p.turn("eng_charity", false);
        p.turn("eng_auto_cup", false);
    }),
    ("eng_new_list", |p| {
        let mut list: Vec<Json> = vec![];
        let db = p.db.as_ref().unwrap();
        let nation = p.nation_id("nation:eng").unwrap();
        let (first, second) = (p.comp_id("eng_prm").unwrap(), p.comp_id("eng_first").unwrap());
        for (division, skip, n) in [(first, 0, 14), (second, 0, 6)] {
            list.extend(clubs_of(db, nation).into_iter().filter(|c| c.division == division).skip(skip).take(n).map(|c| object([("id", (c.id as i64).into()), ("name", c.name.as_str().into())])));
        }
        p.edit("eng_prm", &[set("entrants", vec![object([("clubs", list.into())])])]);
    }),
    ("sco_two_groups", |p| {
        p.edit("sco_third", &[set("table.clubs", 5i64)]);
        p.edit("sco_third", &[set("rules.promotion.direct", 1i64)]);
        new_dates(p, "sco_third");
        stage(p, "sco_third", "league");
        let rounds = p.file("sco_third").unwrap().at("calendar.rounds").clone();
        p.edit("sco_third", &[out("stages.0.sides"), set("stages.0.phase", 0i64), set("stages.0.size", 5i64), set("stages.0.legs", 4i64), out("stages.0.decides"), set("stages.0.rounds", rounds)]);
        stage(p, "sco_third", "knockout");
        p.edit("sco_third", &[set("stages.1.sides", texts(&["table:1", "stage:0:1"]))]);
    }),
    ("eng_cup_no_replays", |p| {
        for i in 0..9 {
            let round = format!("stages.0.rounds.{i}");
            if p.file("eng_fa_cup").unwrap().at(&format!("{round}.pairing.0")).int() == Some(1) {
                p.edit("eng_fa_cup", &[set(&format!("{round}.pairing.0"), 0i64), set(&format!("{round}.bits.1"), 3i64)]);
            }
        }
    }),
    ("ger_cup_32", |p| {
        p.edit("ger_cup", &[out("stages.0.rounds.0")]);
        p.edit("ger_cup", &[out("variants.0.stages.0.rounds.0"), set("table.clubs", 32i64)]);
        p.edit("ger_cup", &[out("entrants.0")]);
        p.edit("ger_cup", &[out("entrants.0")]);
        p.edit("ger_cup", &[set("entrants.0.count", 14i64)]);
        new_dates(p, "ger_cup");
    }),
    ("spa22", |p| {
        p.edit("spa_first", &[set("table.clubs", 22i64)]);
        new_dates(p, "spa_first");
    }),
    ("bra_24", |p| {
        p.edit("bra_nat_first", &[set("table.clubs", 24i64)]);
        new_dates(p, "bra_nat_first");
    }),
    ("hol_16", |p| {
        p.edit("hol_prm", &[set("table.clubs", 16i64)]);
        new_dates(p, "hol_prm");
    }),
    // a pack out of the changes of other cases, and in again: in this database, or in the one of another HUB_GAME
    ("pack_out", |p| {
        case("eng18")(p);
        case("eng_new_list")(p);
        case("eng_off")(p);
        case("ger_play_off")(p);
        let keys = p.files().filter(|(k, _)| p.entry(k).unwrap().changed()).map(|(k, _)| k.clone()).chain(["eng_charity".to_string(), "eng_auto_cup".to_string()]).collect();
        std::fs::write(pack(), exchange::export_pack(p, &keys, "Another England", "2001/02").text()).unwrap();
    }),
    ("pack_in", |p| {
        let mut i = exchange::read(p, &pack(), Lang::En).unwrap();
        i.missing.iter_mut().for_each(|(m, choice)| {
            println!("   missing in {}: {} {:?}", m.file, m.path, m.name);
            *choice = Choice::Leave;
        });
        println!("   put: {:?}, off {:?}", i.put(p), p.off());
    }),
    // over files already changed, undone, done again
    ("pack_over", |p| {
        p.edit("eng_prm", &[set("rules.bench", 7i64), set("table.clubs", 24i64)]);
        p.edit("ger_second", &[set("rules.bench", 6i64)]);
        case("pack_in")(p);
        p.undo();
        assert_eq!(p.file("eng_prm").unwrap().at("table.clubs").int(), Some(24));
        p.redo();
        assert_eq!(p.file("eng_prm").unwrap().at("table.clubs").int(), Some(18));
        p.edit("ita_ser_a", &[set("rules.bench", 9i64)]);
        p.restore("ita_ser_a");
    }),
    // the ones the game made for a database of today
    ("today_none", |_| {}),
    ("today_league", |p| {
        for key in ["eng_prm", "eng_conf", "ita_ser_c1b_3"].iter().filter(|k| p.file(k).is_some()).collect::<Vec<_>>() {
            assert!(p.is_fitted(key), "{key}");
            p.edit(key, &[set("rules.bench", 7i64)]);
            p.edit(key, &[set("rules.points_win", 2i64)]);
        }
    }),
    // files that are not read, beside one that is
    ("broken", |p| {
        let central = p.central().unwrap();
        std::fs::create_dir_all(&central).unwrap();
        let file = |version: i64, id: &str, more: &str| format!(r#"{{"format": "cm0102-central", "version": {version}, "kind": "competition", "id": "{id}", "rules": {{"bench": 7}}{more}"#);
        for (name, text) in [("eng_prm", file(2, "eng_prm", "")), ("ger_first", file(1, "ger_first", "}")), ("ita_ser_a", file(3, "ita_ser_a", "}")), ("sco_prm", String::new())] {
            std::fs::write(central.join(format!("{name}.json")), text).unwrap();
        }
        *p = Project::open(central.parent().unwrap());
        p.unread.iter().for_each(|x| println!("   {x:?}"));
        p.edit("spa_first", &[set("rules.bench", 9i64)]);
    }),
    // changed, saved, and back to the original's
    ("back", |p| {
        let central = p.central().unwrap();
        case("eng_bench_points")(p);
        case("ger_play_off")(p);
        println!("   {:?}", p.save(Lang::En));
        *p = Project::open(central.parent().unwrap());
        p.restore("eng_prm");
        p.restore("ger_second");
        println!("   {:?}, left: {:?}", p.save(Lang::En), std::fs::read_dir(&central).unwrap().flatten().map(|e| e.file_name()).collect::<Vec<_>>());
        p.undo();
        p.undo();
        p.redo();
    }),
];

fn case(name: &str) -> fn(&mut Project) {
    CASES.iter().find(|c| c.0 == name).unwrap().1
}

fn pack() -> PathBuf {
    folders().unwrap().1.join("pack.json")
}

fn folders() -> Option<(PathBuf, PathBuf)> {
    Some((std::env::var("HUB_GAME").ok()?.into(), std::env::var("HUB_GAME_OUT").ok()?.into()))
}

#[test]
#[ignore = "makes files to be played: HUB_GAME and HUB_GAME_OUT"]
fn in_game() {
    let (game, to) = folders().expect("HUB_GAME and HUB_GAME_OUT");
    let only = std::env::var("HUB_GAME_ONLY").unwrap_or_default();
    for (name, make) in CASES.iter().filter(|c| only.split(',').any(|o| c.0.contains(o))) {
        let central = game.join("central");
        std::fs::remove_dir_all(&central).ok();
        let mut p = Project::open(&game);
        println!("== {name}");
        for (name, row) in std::env::var("HUB_GAME_LINKS").unwrap_or_default().split(';').filter_map(|l| l.split_once('=')) {
            p.choose("competitions", &[name], &if row.is_empty() { Given::Nothing } else { Given::Row(row.to_string()) });
        }
        make(&mut p);
        for f in p.findings(Lang::En) {
            println!("   {:?} {} {}: {}", f.level, f.file, f.path, f.message);
        }
        let saved = p.save(Lang::En);
        println!("   saved: {saved:?}");
        let to = to.join(name);
        std::fs::remove_dir_all(&to).ok();
        std::fs::create_dir_all(&to).unwrap();
        for e in saved.iter().flat_map(|_| std::fs::read_dir(&central).unwrap()).flatten() {
            std::fs::copy(e.path(), to.join(e.file_name())).unwrap();
        }
        let again = Project::open(&game);
        for (k, _) in p.files().filter(|(k, f)| again.file(k) != Some(*f)) {
            println!("   NOT READ AS WRITTEN: {k}");
        }
        std::fs::remove_dir_all(&central).ok();
    }
}

/// Every league with two clubs more, two less, a round robin more, each with new dates, and with a final; every cup with new
/// dates: what holds the save.
#[test]
#[ignore = "HUB_GAME"]
fn every_competition() {
    let mut p = Project::open(&PathBuf::from(std::env::var("HUB_GAME").unwrap()));
    let only = std::env::var("HUB_GAME_ONLY").unwrap_or_default();
    let leagues: Vec<String> = p.files().filter(|(k, f)| f.at("class.type").str() == Some("league") && k.contains(&only)).map(|(k, _)| k.clone()).collect();
    for key in leagues {
        let was = p.file(&key).unwrap().clone();
        for (what, path, more) in [("two more", "table.clubs", 2), ("two less", "table.clubs", -2), ("a leg more", "rules.legs", 1), ("two points a win", "rules.points_win", -1), ("one on the bench more", "rules.bench", 1), ("one more down", "rules.promotion.relegated", 1)] {
            let Some(n) = in_year(&was, YEAR).at(path).int() else { continue };
            println!("== {key} {what}");
            p.edit(&key, &[set(&written_at(&was, path, YEAR), n + more)]);
            if matches!(more, 2 | -2) || path == "rules.legs" {
                new_dates(&mut p, &key);
            } else if p.file(&key).unwrap().get("engine") != was.get("engine") {
                println!("played by the hub");
            }
            held(&mut p);
        }
        println!("== {key} a final");
        stage(&mut p, &key, "knockout");
        held(&mut p);
    }
    let cups: Vec<String> = p.files().filter(|(k, f)| f.at("class.type").str().is_some_and(|t| t.contains("cup")) && k.contains(&only)).map(|(k, _)| k.clone()).collect();
    for key in cups {
        println!("== {key} new dates");
        new_dates(&mut p, &key);
        held(&mut p);
    }
}

/// What holds the save of the files, which then go back to what they were.
fn held(p: &mut Project) {
    p.findings(Lang::En).iter().filter(|f| p.blocks(f)).for_each(|f| println!("   {} {}: {}", f.file, f.path, f.message));
    while p.undo().is_some() {}
}
