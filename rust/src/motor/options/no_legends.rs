//! A version without the legends mode: what the rest of the game asks of it, answered as in a career that is not of the legends.
use super::*;
use std::path::PathBuf;

pub(crate) const OPTIONS: &[GameOption] = &[];
pub(crate) const ID_BUTTON: u32 = 0x6a0;

pub(crate) enum Saves {
    All,
    Others,
}

pub(crate) fn on() -> bool { false }
pub(crate) fn alone() -> bool { false }
pub(crate) fn folder() -> Option<PathBuf> { None }
pub(crate) fn forget() {}
pub(crate) fn list(_: Saves) {}
pub(crate) unsafe fn listed(_: u32) -> bool { true }
pub(crate) unsafe fn refuses(_: u32) -> bool { false }
pub(crate) unsafe fn keep_for_the_missing(_: impl Iterator<Item = u32>) {}
pub(crate) fn is_kept(_: u32) -> bool { false }
pub(crate) fn is_the_cup(_: &central_play::Play) -> bool { false }
pub(crate) unsafe fn seed(_: &[(u32, u8)]) {}
pub(crate) unsafe fn in_pots(clubs: Vec<u32>, _: u32) -> Vec<Vec<u32>> { vec![clubs] }
pub(crate) fn expected(k: u32, _: u32) -> u32 { k + 1 }
pub(crate) fn progress(_: u32, _: i32, places: [u32; 3]) -> Option<[u32; 3]> { Some(places) }
pub(crate) unsafe fn cup_records(_: u32, _: u32, _: u8, _: i32, _: u32, _: u32) -> u32 { 0 }
pub(crate) unsafe fn names_from(nation: u32, _: bool) -> u32 { nation }
pub(crate) unsafe fn open() {}
pub(crate) unsafe fn give_up() -> i32 { 0 }