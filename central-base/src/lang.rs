//! The two languages of the texts shown to people.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    En,
    /// Brazilian Portuguese
    Pt,
}

/// The text in the language.
pub fn pick(lang: Lang, en: &'static str, pt: &'static str) -> &'static str {
    match lang {
        Lang::En => en,
        Lang::Pt => pt,
    }
}
