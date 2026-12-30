//! What the editor remembers: `hub-editor.json` beside its exe. Where that cannot be written, nothing is remembered.

use crate::hub::json::{object, Json};
use crate::hub::lang::Lang;
use eframe::egui::ThemePreference;
use std::path::PathBuf;

pub struct Config {
    pub folder: Option<PathBuf>,
    /// The folder of the catalogue, when it is not beside the program.
    pub catalogue: Option<PathBuf>,
    /// `None`: the language of Windows.
    pub english: Option<bool>,
    /// `None`: the theme of Windows.
    pub dark: Option<bool>,
    pub year: i32,
}

impl Default for Config {
    fn default() -> Config {
        Config { folder: None, catalogue: None, english: None, dark: None, year: 2001 }
    }
}

pub fn beside_the_exe(name: &str) -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.join(name))
}

/// The folder of the exe, when it is a game's.
pub fn own_folder() -> Option<PathBuf> {
    let club = beside_the_exe("Data")?.join("club.dat");
    club.is_file().then(|| beside_the_exe("")).flatten()
}

fn windows_in_portuguese() -> bool {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
    }
    // SAFETY: no arguments, no state; the primary language is in the low 10 bits
    unsafe { GetUserDefaultUILanguage() & 0x3ff == 0x16 }
}

impl Config {
    pub fn read() -> Config {
        let text = beside_the_exe("hub-editor.json").and_then(|p| std::fs::read_to_string(p).ok());
        text.and_then(|t| Json::parse(&t).ok()).map(|j| Config::of(&j)).unwrap_or_default()
    }

    fn of(j: &Json) -> Config {
        let year = j.get("year").int().filter(|y| (1990..=2100).contains(y)).unwrap_or(2001) as i32;
        let path = |k: &str| j.get(k).str().map(PathBuf::from);
        Config { folder: path("folder"), catalogue: path("catalogue"), english: j.get("english").bool(), dark: j.get("dark").bool(), year }
    }

    fn json(&self) -> Json {
        let maybe = |b: Option<bool>| b.map_or(Json::Null, Json::from);
        let path = |p: &Option<PathBuf>| p.as_ref().map_or(Json::Null, |f| f.display().to_string().into());
        object([("folder", path(&self.folder)), ("catalogue", path(&self.catalogue)), ("english", maybe(self.english)), ("dark", maybe(self.dark)), ("year", (self.year as i64).into())])
    }

    pub fn write(&self) {
        if let Some(path) = beside_the_exe("hub-editor.json") {
            std::fs::write(path, self.json().text()).ok(); // a folder that cannot be written is not an error
        }
    }

    pub fn lang(&self) -> Lang {
        if self.english.unwrap_or_else(|| !windows_in_portuguese()) { Lang::En } else { Lang::Pt }
    }

    pub fn theme(&self) -> ThemePreference {
        match self.dark {
            Some(true) => ThemePreference::Dark,
            Some(false) => ThemePreference::Light,
            None => ThemePreference::System,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembered() {
        let c = Config { folder: Some("D:\\Jogos\\São CM".into()), catalogue: Some("E:\\catalogo".into()), english: Some(false), dark: None, year: 2026 };
        let back = Config::of(&Json::parse(&c.json().text()).unwrap());
        assert_eq!((back.folder, back.catalogue, back.english, back.dark, back.year), (c.folder, c.catalogue, Some(false), None, 2026));
        assert_eq!(Config::of(&Json::Null).year, 2001);
    }
}
