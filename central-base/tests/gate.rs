//! What the game runs on the player's files before a new career: `validate` over the whole library and the database, whose
//! panic would close the game. Members of every file are changed for odd values, one after the other.
use cm0102_central::database::Database;
use cm0102_central::json::Json;
use cm0102_central::lang::Lang;
use cm0102_central::library::LIBRARY;
use cm0102_central::validate::{validate, Level};
use std::time::Instant;

const ODD: [&str; 16] = ["null", "-1", "0", "1", "7", "4096", "2147483648", "9223372036854775807", "-9223372036854775808", "1.5e300", "\"\"", "\"ção 13..2\"", "[]", "[[], -3, null]", "{}", "true"];

/// The way to every member of a file.
fn paths(v: &Json, at: &str, out: &mut Vec<String>) {
    let below = |k: &str| if at.is_empty() { k.to_string() } else { format!("{at}.{k}") };
    for (k, v) in v.members() {
        out.push(below(k));
        paths(v, &below(k), out);
    }
    for (k, v) in v.arr().iter().enumerate() {
        out.push(below(&k.to_string()));
        paths(v, &below(&k.to_string()), out);
    }
}

#[test]
fn odd_values_are_refused_and_never_a_panic() {
    let mut library: Vec<(String, Json)> = LIBRARY.iter().map(|(k, t)| (k.to_string(), Json::parse(t).unwrap())).collect();
    // `CM_GATE_DATA`: Data folders, with ';' between them
    let folders = std::env::var("CM_GATE_DATA").unwrap_or_default();
    let mut dbs = vec![None];
    for folder in folders.split(';').filter(|f| !f.is_empty()) {
        let start = Instant::now();
        dbs.push(Some(Database::open_in(folder.as_ref(), Lang::En).unwrap()));
        println!("{folder}: read in {} ms", start.elapsed().as_millis());
    }
    for db in &dbs {
        let refs: Vec<(String, &Json)> = library.iter().map(|(k, f)| (k.clone(), f)).collect();
        let start = Instant::now();
        let found = validate(&refs, &|_| true, db.as_ref(), Lang::En);
        println!("the whole library: {} ms, {} errors", start.elapsed().as_millis(), found.iter().filter(|f| f.level == Level::Error).count());
        let start = Instant::now();
        validate(&refs, &|k| k == "kor_league", db.as_ref(), Lang::En);
        println!("one file: {} ms", start.elapsed().as_millis());
    }
    let (mut seed, times) = (20011u64, std::env::var("CM_GATE_TIMES").ok().and_then(|t| t.parse().ok()).unwrap_or(100));
    let mut random = |n: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n
    };
    let mut refused = 0;
    for turn in 0..times {
        let k = random(library.len());
        let (key, right) = library[k].clone();
        let mut ways = Vec::new();
        paths(&right, "", &mut ways);
        let mut wrong = right.clone();
        let mut done = String::new();
        for _ in 0..1 + random(3) {
            let (way, odd) = (&ways[random(ways.len())], ODD[random(ODD.len())]);
            wrong.set(way, Json::parse(odd).unwrap());
            done += &format!(" {way} = {odd}");
        }
        println!("{turn}: {key}{done}"); // the last one is the one of a panic
        library[k].1 = wrong;
        let refs: Vec<(String, &Json)> = library.iter().map(|(k, f)| (k.clone(), f)).collect();
        refused += dbs.iter().filter(|db| validate(&refs, &|of| of == key, db.as_ref(), Lang::Pt).iter().any(|f| f.level == Level::Error)).count();
        library[k].1 = right;
    }
    assert!(refused * 2 > times * dbs.len(), "{refused} refused");
}
