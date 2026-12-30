//! What the competitions of a nation take from its file: the bench and the substitutions of its matches (FORMATO.en.md, 3.1 and 5).
//!
//! A competition says `"nation"` in the place of the number, and the nation's file has it. In the original library the ones
//! with their nation's numbers read as if they said the word, so that a change of the nation's goes to all of them and a
//! number of their own, even the original's, stays.

use crate::json::Json;
use crate::pack::original;

/// The word of a competition that takes the number of its nation.
pub const NATION: &str = "nation";
/// The member of a competition and the one of its nation it may take the number from.
pub const TAKEN: [(&str, &str); 2] = [("rules.bench", "squad.subs_named"), ("rules.subs", "squad.subs_used")];

/// The key of the nation of a competition.
pub fn nation_of(comp: &Json) -> Option<String> {
    comp.at("identity.nation").str().filter(|_| comp.get("kind").str() == Some("competition")).map(|n| format!("nation:{n}"))
}

/// The word in the place of the numbers a competition has as its nation.
pub fn worded(comp: &mut Json, nation: &Json) {
    for (own, of) in TAKEN {
        if comp.at(own).int().is_some_and(|n| nation.at(of).int() == Some(n)) {
            comp.set(own, NATION);
        }
    }
}

/// Whether a competition takes `path` from its nation, by what the player's file of it says (null: there is none).
pub fn follows(key: &str, given: &Json, path: &str) -> bool {
    given.find(path).or_else(|| original(key)?.find(path)).and_then(Json::str) == Some(NATION)
}

/// The number a file in force has for `path`: the nation's, when it says the word.
pub fn number(comp: &Json, path: &str, nation: Option<&Json>) -> Option<i64> {
    let of = TAKEN.iter().find(|t| t.0 == path)?.1;
    if comp.at(path).str() == Some(NATION) { nation?.at(of).int() } else { comp.at(path).int() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_follows_the_nation() {
        let said = |key: &str| TAKEN.map(|t| original(key).unwrap().at(t.0).clone());
        assert_eq!(said("eng_prm"), [NATION.into(), NATION.into()]);
        assert_eq!(said("fra_cup"), [3i64.into(), NATION.into()], "each number by itself");
        assert_eq!(said("uefa_cup")[0].str(), None, "of no nation");
        let given = |text: &str| Json::parse(text).unwrap();
        assert!(follows("eng_prm", &Json::Null, "rules.bench") && !follows("eng_prm", &given(r#"{"rules": {"bench": 5}}"#), "rules.bench"));
        assert!(!follows("fra_cup", &Json::Null, "rules.bench") && follows("fra_cup", &given(r#"{"rules": {"bench": "nation"}}"#), "rules.bench"));
        assert!(!follows("alb_first", &given("{}"), "rules.bench"));
        let eng = original("nation:eng");
        assert_eq!((number(original("eng_prm").unwrap(), "rules.bench", eng), number(&given(r#"{"rules": {"bench": 9}}"#), "rules.bench", eng)), (Some(5), Some(9)));
    }
}
