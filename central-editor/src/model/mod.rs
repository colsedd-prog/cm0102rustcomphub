//! The editor without its window: the files of a game folder and what is done with them. Nothing here knows egui, so that
//! the screens can move into the game.

pub mod bracket;
pub mod catalogue;
pub mod changes;
pub mod country;
pub mod dates;
pub mod exchange;
#[cfg(test)]
mod in_game;
pub mod links;
pub mod menus;
pub mod project;
pub mod say;
pub mod split;
pub mod stages;
pub mod swaps;
pub mod table;
pub mod tree;
pub mod up_down;
pub mod wizard;
pub mod years;

#[cfg(test)]
mod tests {
    #[test]
    fn no_window_in_the_model() {
        let window = ["e", "gui"].concat();
        for e in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src/model")).unwrap().flatten() {
            let text = std::fs::read_to_string(e.path()).unwrap();
            assert!(!text.lines().any(|l| l.contains(&window) && !l.starts_with("//!")), "{}", e.path().display());
        }
    }
}
#[cfg(test)]
mod stress;
