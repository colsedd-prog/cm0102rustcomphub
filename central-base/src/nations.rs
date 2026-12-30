//! The nations a list of a file says (FORMATO §8.7): each by the id of its file or by its name in the database, or many at once
//! by a group, which the world's file has (`nation_groups`), but for the ones every database makes (`MADE`).

use crate::json::Json;
use crate::schema::Word;

/// The groups no file writes: the nations of a continent, by its confederation, the ones the database marks as of the European
/// Union, and all of them.
pub static MADE: &[Word] = &[
    ("everyone", "Every nation", "Todos os países"),
    ("eu", "European Union, by the database", "União Europeia, pela base"),
    ("uefa", "Europe", "Europa"),
    ("conmebol", "South America", "América do Sul"),
    ("concacaf", "North America", "América do Norte"),
    ("caf", "Africa", "África"),
    ("afc", "Asia", "Ásia"),
    ("ofc", "Oceania", "Oceania"),
];

/// What a list says, one by one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Said<'a> {
    /// A group of `MADE`.
    Made(&'static str),
    /// The id of a file or a name of the database: a text, or `{"db", "aliases"}`.
    Nation(&'a Json),
}

/// Whether a text names a group, of `MADE` or of the world's file.
pub fn is_group(name: &str, world: &Json) -> bool {
    MADE.iter().any(|m| m.0 == name) || world.get("nation_groups").has(name)
}

/// What a list, or a text by itself, says, with the groups of the world's file opened: one inside itself counts once.
pub fn said<'a>(list: &'a Json, world: &'a Json) -> Vec<Said<'a>> {
    fn open<'a>(v: &'a Json, world: &'a Json, seen: &mut Vec<&'a str>, out: &mut Vec<Said<'a>>) {
        for one in if let Json::Arr(all) = v { all.as_slice() } else { core::slice::from_ref(v) } {
            let name = one.str().unwrap_or_default();
            if let Some(made) = MADE.iter().find(|m| m.0 == name) {
                out.push(Said::Made(made.0));
            } else if !world.get("nation_groups").has(name) {
                out.push(Said::Nation(one));
            } else if !seen.contains(&name) {
                seen.push(name);
                open(world.get("nation_groups").get(name), world, seen, out);
            }
        }
    }
    let mut out = Vec::new();
    if !list.is_null() {
        open(list, world, &mut Vec::new(), &mut out);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nations_of_a_list() {
        let world = Json::parse(r#"{"nation_groups": {"nordic": ["den", "Iceland"], "north": ["nordic", "Estonia", "north"], "empty": []}}"#).unwrap();
        let of = |list: &str| {
            let list = Json::parse(list).unwrap();
            said(&list, &world).iter().map(|s| match s { Said::Made(m) => format!("<{m}>"), Said::Nation(n) => n.str().or(n.get("db").str()).unwrap_or("?").to_string() }).collect::<Vec<_>>().join(" ")
        };
        assert_eq!(of(r#"["spa", "north", {"db": "Pays Basque"}, "eu"]"#), "spa den Iceland Estonia Pays Basque <eu>");
        assert_eq!((of("\"afc\"").as_str(), of("null").as_str(), of("[]").as_str(), of(r#"["empty"]"#).as_str()), ("<afc>", "", "", ""));
        assert!(is_group("nordic", &world) && is_group("caf", &world) && !is_group("den", &world));
        assert_eq!(MADE.iter().filter(|m| crate::pack::CONTINENT_OF.iter().any(|c| c.0 == m.0)).count(), crate::pack::CONTINENT_OF.len());
    }
}
