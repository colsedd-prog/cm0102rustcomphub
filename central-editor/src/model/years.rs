//! A file in one season: the changes by year that hold laid over it (FORMATO, section 4).

use crate::hub::json::Json;
use crate::hub::season::{overlay, Season};

/// The members of a change that say when it holds, or are for the reader.
const WHEN: [&str; 4] = ["from", "until", "when", "note"];

/// The changes of a file or of a stage that hold, each with its place; the last one wins.
fn holding(of: &Json, year: i32) -> impl DoubleEndedIterator<Item = (usize, &Json)> {
    of.get("variants").arr().iter().enumerate().filter(move |(_, v)| Season { year, ..Season::default() }.holds(v))
}

/// The stages a change writes, each with its place in the file's list: they come in a list or by their places.
pub fn by_place(stages: &Json) -> impl Iterator<Item = (usize, &Json)> {
    stages.arr().iter().enumerate().chain(stages.members().iter().filter_map(|(k, s)| Some((k.parse().ok()?, s))))
}

/// Where the file itself has what a change by year, or a ready-made option, writes at this path.
pub fn under(path: &str) -> Option<String> {
    let mut parts = path.split('.').peekable();
    let mut out: Vec<&str> = Vec::new();
    while let Some(p) = parts.next() {
        match p {
            "variants" | "presets" => {
                parts.next();
                parts.next_if_eq(&"patch");
            }
            _ => out.push(p),
        }
    }
    (!out.is_empty() && out.len() < path.split('.').count()).then(|| out.join("."))
}

/// Where a member is written for a season: in the last change by year that holds and gives it, else in the file itself.
pub fn written_at(file: &Json, path: &str, year: i32) -> String {
    /// In the changes of `of`, or in itself.
    fn within(of: &Json, path: &str, year: i32) -> Option<String> {
        let changed = holding(of, year).rev().find_map(|(i, v)| Some(format!("variants.{i}.{}", itself(v, path, year)?)));
        changed.or_else(|| itself(of, path, year))
    }
    fn itself(of: &Json, path: &str, year: i32) -> Option<String> {
        // a stage has changes of its own
        let stage = path.strip_prefix("stages.").and_then(|p| p.split_once('.'));
        match stage {
            Some((k, member)) => Some(format!("stages.{k}.{}", within(of.find(&format!("stages.{k}"))?, member, year)?)),
            None => of.find(path).map(|_| path.to_string()),
        }
    }
    within(file, path, year).unwrap_or(path.to_string())
}

/// Every place a member is written at for some season, with the season nearest to `year` it holds in; the file's own
/// first.
pub fn places(file: &Json, path: &str, year: i32) -> Vec<(String, i32)> {
    let mut out: Vec<(String, i32)> = Vec::new();
    for y in (0..=12).flat_map(|d| [year + d, year - d]) {
        let at = written_at(file, path, y);
        if !out.iter().any(|x| x.0 == at) {
            out.push((at, y));
        }
    }
    out.sort_by_key(|x| (x.0 != path, x.0.clone()));
    out
}

/// The file as it is in a season, with no changes by year left in it.
pub fn in_year(file: &Json, year: i32) -> Json {
    let mut out = file.clone();
    out.remove("variants");
    for (_, v) in holding(file, year) {
        let mut own = v.clone();
        WHEN.iter().chain(&["stages"]).for_each(|k| {
            own.remove(k);
        });
        out = overlay(&out, &own);
        for (i, s) in by_place(v.get("stages")) {
            let Some(all) = out.at_mut("stages") else { continue };
            if all.is_null() {
                *all = Json::Arr(Vec::new());
            }
            let Some(all) = all.arr_mut() else { continue };
            match all.get_mut(i) {
                Some(old) => *old = overlay(old, s),
                None => all.push(s.clone()),
            }
        }
    }
    if let Some(stages) = out.at_mut("stages").and_then(Json::arr_mut) {
        stages.iter_mut().filter(|s| s.has("variants")).for_each(|s| *s = in_year(s, year));
    }
    if out.get("stages").is_null() && !file.has("stages") {
        out.remove("stages"); // `at_mut` made it
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub::library::LIBRARY;
    use crate::hub::season::{stage_value, value};

    #[test]
    fn a_season_of_a_file() {
        let f = Json::parse(r#"{"rules": {"legs": 2, "bench": 5}, "calendar": {"rounds": [1], "extra": 1}, "stages": [{"size": 4, "rounds": [1], "variants": [{"when": "even_year", "size": 5}]}, {"size": 2}],
            "variants": [{"from": 2000, "rules": {"legs": 3}, "calendar": {"rounds": [2]}}, {"from": 2001, "until": 2001, "note": "x", "rules": {"legs": 4}, "stages": {"1": {"size": 9}}}]}"#).unwrap();
        let legs = |y| (written_at(&f, "rules.legs", y), in_year(&f, y).at("rules.legs").int());
        assert_eq!((legs(1999), legs(2000), legs(2001)), (("rules.legs".into(), Some(2)), ("variants.0.rules.legs".into(), Some(3)), ("variants.1.rules.legs".into(), Some(4))));
        assert_eq!(written_at(&f, "rules.bench", 2001), "rules.bench");
        assert_eq!((written_at(&f, "stages.0.size", 2000).as_str(), written_at(&f, "stages.0.size", 2001).as_str(), written_at(&f, "stages.1.size", 2001).as_str()), ("stages.0.variants.0.size", "stages.0.size", "variants.1.stages.1.size"));
        let now = in_year(&f, 2001);
        assert_eq!(now.text(), Json::parse(r#"{"rules": {"legs": 4, "bench": 5}, "calendar": {"rounds": [2]}, "stages": [{"size": 4, "rounds": [1], "variants": [{"when": "even_year", "size": 5}]}, {"size": 9}]}"#).map(|mut j| {
            j.remove("stages.0.variants");
            j.text()
        }).unwrap());
        assert_eq!(places(&f, "calendar", 2001), [("calendar".to_string(), 1999), ("variants.0.calendar".to_string(), 2001)]);
        assert_eq!(places(&f, "rules.bench", 2001), [("rules.bench".to_string(), 2001)]);
        let own = |p: &str| under(p).unwrap_or_default();
        assert_eq!([own("variants.0.rules.legs"), own("presets.1.patch.rules"), own("stages.2.variants.0.size"), own("rules.legs"), own("variants.0")], ["rules.legs", "rules", "stages.2.size", "", ""]);
    }

    /// The same as the game's reader in every file of the library, and the place says where the value is.
    #[test]
    fn as_the_game_reads_it() {
        let mut changed = 0;
        for (key, text) in LIBRARY {
            let f = Json::parse(text).unwrap();
            for year in 1998..=2004 {
                let (now, season) = (in_year(&f, year), Season { year, ..Season::default() });
                assert!(!now.has("variants") && now.has("stages") == f.has("stages"), "{key}");
                changed += (now.get("calendar") != f.get("calendar")) as usize;
                for path in ["calendar", "rules.legs", "rules.promotion.relegated", "table.clubs", "table.tv", "squad.non_eu_named.default"] {
                    assert_eq!(value(&f, path, &season), now.find(path), "{key} {year} {path}");
                    assert_eq!(f.find(&written_at(&f, path, year)), now.find(path), "{key} {year} {path}");
                }
                for k in 0..f.get("stages").arr().len() {
                    for member in ["rounds", "size", "legs"] {
                        let path = format!("stages.{k}.{member}");
                        assert_eq!(stage_value(&f, k, member, &season), now.find(&path), "{key} {year} {path}");
                        assert_eq!(f.find(&written_at(&f, &path, year)), now.find(&path), "{key} {year} {path}");
                    }
                }
            }
        }
        assert!(changed > 20, "{changed}");
    }
}
