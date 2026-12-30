//! The names a file gives its stages and groups in its own words (`labels`, and a text in `label`; docs/improvements/central/
//! FORMATO.en.md §3.2). The game keeps a number for the name of each stage and has the texts of 322; one of a file has a
//! number of ours, from `FIRST` on, in the order the names were first asked for. The list of them goes into the save, so a
//! number never changes in a career, and each is said in the language the game is in then.

use super::*;
use cm0102_central::json::{object, Json};
use cm0102_central::menu;

/// The first number of ours: the game's own end at 1155.
const FIRST: i32 = 0x7000;
/// Where the career keeps them (`central_store::state`): each with its text, its gender and the number of the stage it is
/// a group of.
const LABELS: &str = "labels";
/// The most letters of a name: the texts of the screens and of the news have room for it.
const MOST: u32 = 49;
/// The game's own "Group Stage", which its groups go under.
pub(crate) const GROUP_STAGE: i64 = 0x41c;

/// A name as it is kept.
fn kept(text: &Json, gender: Option<&str>, of: Option<u32>) -> Json {
    object([("text", text.clone()), ("gender", gender.map_or(Json::Null, Json::from)), ("of", of.map_or(Json::Null, |n| (n as i64).into()))])
}

/// The number of a name, given now when it has none.
fn number(text: &Json, gender: Option<&str>, of: Option<u32>) -> u32 {
    let one = kept(text, gender, of);
    let (found, count) = central_store::with_state(LABELS, |all| (all.arr().iter().position(|x| *x == one), all.arr().len()));
    if found.is_none() {
        let mut all = central_store::state(LABELS).arr().to_vec();
        all.push(one);
        central_store::set_state(LABELS, all.into());
    }
    (FIRST as u32 + (found.unwrap_or(count) as u32)) as u32
}

/// Something of the name of a number of ours; `None` for one of the game's.
fn with<T>(id: i32, f: impl FnOnce(&Json) -> T) -> Option<T> {
    let k = u32::try_from(id - FIRST).ok()?;
    central_store::with_state(LABELS, |all| all.arr().get(k as usize).map(f))
}

/// The text of a number of ours, as the game keeps texts, with its end (`comp_util_get_stage_name`).
pub(crate) unsafe fn text(id: i32, size: i32) -> Option<Vec<u8>> {
    let lang = if id < FIRST { return None } else { central_gate::language() };
    with(id, |one| {
        let cut: String = menu::text(one.get("text"), lang).unwrap_or_default().chars().take(MOST.min(size.max(1) as u32 - 1) as usize).collect();
        cm0102_central::database::bytes(&cut)
    })
}

/// Its gender: 1 for a feminine, 0 for the others (`comp_util_get_stage_name_gender`).
pub(crate) fn gender(id: i32) -> Option<u8> {
    with(id, |one| (one.get("gender").str() == Some("f")) as u8)
}

/// The stage it is a group of, −1 for none (`comp_util_get_parent_stage_id`).
pub(crate) fn parent(id: i32) -> Option<i32> {
    with(id, |one| one.get("of").int().unwrap_or(-1) as i32)
}

/// The number of the name `labels` gives to the group `group` of a stage (or to the stage itself, without groups); a
/// `label` in words is the stage's. `None` when the file says it by a number of the game's. A group with a name goes under
/// its stage: the one with a name, the number in `label`, or the game's own group stage.
pub(crate) fn of(labels: &Json, label: &Json, group: u32) -> Option<u32> {
    numbered(labels, label, group, &mut number)
}

fn numbered(labels: &Json, label: &Json, group: u32, number: &mut dyn FnMut(&Json, Option<&str>, Option<u32>) -> u32) -> Option<u32> {
    let said = |v: &Json| menu::texts(v).next().is_some();
    let stage = [labels.get("stage"), label].into_iter().find(|v| said(v)).map(|v| number(v, labels.get("gender").str(), None));
    let under = stage.or(u32::try_from(label.int().unwrap_or(GROUP_STAGE)).ok());
    let own = labels.get("groups").arr().get(group as usize).filter(|v| said(v)).map(|v| number(v, None, under));
    own.or(stage)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_group_goes_under_its_stage() {
        let v = |text: &str| Json::parse(text).unwrap();
        let labels = v(r#"{"stage": {"pt": "Taça Rio", "en": "Rio Cup"}, "gender": "f", "groups": ["Group A", {"pt": "Grupo B"}]}"#);
        let mut all: Vec<Json> = Vec::new();
        let mut of = |labels: &Json, label: &Json, group: u32| numbered(labels, label, group, &mut |text, gender, of| {
            let one = kept(text, gender, of);
            all.iter().position(|x| *x == one).unwrap_or_else(|| { all.push(one); all.len() - 1 }) as u32
        });
        assert_eq!([0, 1, 0, 1, 2].map(|group| of(&labels, &Json::Null, group)), [Some(1), Some(2), Some(1), Some(2), Some(0)], "one without a name goes by the stage's");
        assert_eq!((of(&Json::Null, &v("1052"), 0), of(&Json::Null, &Json::Null, 0), of(&Json::Null, &v("\"Final Four\""), 0)), (None, None, Some(3)));
        let alone = v(r#"{"groups": ["Group A1", "Group A2"]}"#);
        assert_eq!((of(&alone, &Json::Null, 1), of(&alone, &v("1055"), 0)), (Some(4), Some(5)));
        let said = |k: u32| (all[k as usize].get("gender").str().map(str::to_string), all[k as usize].get("of").int());
        assert_eq!([said(0), said(2), said(4), said(5)], [(Some("f".to_string()), None), (None, Some(0)), (None, Some(GROUP_STAGE)), (None, Some(1055))]);
        assert_eq!((gender(1052), parent(1052)), (None, None), "the game's own numbers");
    }
}
