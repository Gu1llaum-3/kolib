//! The interface language. Screens are written in English in `ui/` and translated through `lang/fr/LC_MESSAGES/kolib.po`.
//! Sentences built in Rust go through `localized!`, which shows both languages side by side.

use serde::{Deserialize, Serialize};
use std::cell::Cell;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    French,
    English,
}

thread_local! {
    // Per thread: only the screen's thread writes sentences, and tests do not interfere with each other.
    static ENGLISH: Cell<bool> = const { Cell::new(true) };
}

impl Language {
    /// From a locale such as `fr_FR`. English for every language Kolib does not have.
    pub fn from_locale(locale: &str) -> Self {
        if locale.trim().starts_with("fr") { Language::French } else { Language::English }
    }

    /// From the settings file of the Kobo software.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub fn from_nickel(conf: &str) -> Self {
        Self::from_locale(conf.lines().find_map(|l| l.strip_prefix("CurrentLocale=")).unwrap_or_default())
    }
}

/// For the sentences built in Rust.
pub fn set(l: Language) {
    ENGLISH.set(l == Language::English);
}

/// For the rest of the interface. To be called once the window exists: Slint does not know its languages before.
pub fn speak(l: Language) {
    set(l);
    // English is the source language: Slint names it with an empty string.
    let name = if l == Language::French { "fr" } else { "" };
    if let Err(e) = slint::select_bundled_translation(name) {
        eprintln!("Interface language unchanged: {e}");
    }
}

pub fn english() -> bool {
    ENGLISH.get()
}

/// `localized!("{n} pages read", "{n} pages lues")`: the sentence in the current language.
macro_rules! localized {
    ($en:literal, $fr:literal $(, $a:expr)* $(,)?) => {
        if crate::language::english() { format!($en $(, $a)*) } else { format!($fr $(, $a)*) }
    };
}
pub(crate) use localized;

/// A number with a decimal comma, or point.
pub fn decimal(n: String) -> String {
    if english() { n } else { n.replace('.', ",") }
}

#[cfg(test)]
mod tests {
    use super::Language;
    use std::collections::BTreeSet;
    use std::path::Path;

    fn read(path: &str) -> String {
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).unwrap()
    }

    /// The quoted strings of a line, and whether `@tr(` precedes them.
    fn quoted_strings(line: &str) -> Vec<(bool, String)> {
        let mut found = vec![];
        let mut rest = line;
        while let Some(i) = rest.find('"') {
            // `@tr("context" => "text")` when one English word has two translations.
            let after_context = rest[..i].trim_end().ends_with("=>") && !found.is_empty();
            let translated = after_context || rest[..i].ends_with("@tr(");
            let following = &rest[i + 1..];
            let end = following.find('"').expect(line);
            let mut text = following[..end].to_owned();
            if after_context {
                let (_, context): (bool, String) = found.pop().expect("a context");
                text = format!("{context} => {text}");
            }
            found.push((translated, text));
            rest = &following[end + 1..];
        }
        found
    }

    #[test]
    fn follows_the_kobo() {
        let of = |l: &str| Language::from_nickel(&format!("[ApplicationPreferences]\n{l}\n[PowerOptions]\nx=1\n"));
        assert_eq!([of("CurrentLocale=fr_FR"), of("CurrentLocale=fr")], [Language::French; 2]);
        assert_eq!([of("CurrentLocale=de_DE"), of("x=fr")], [Language::English; 2]);
    }

    /// A text added to a screen without its translation would mix the two languages.
    #[test]
    fn everything_is_translated() {
        // Proper nouns, and languages written in their own.
        let allowed = ["Kolib", "Literata", "Figtree", "Bricolage Grotesque", "Français", "English"];
        let trace = |s: &str| s.starts_with('M') && s[1..].starts_with(|c: char| c.is_ascii_digit());
        let mut requests = BTreeSet::new();
        for f in ["ui/kolib.slint", "ui/books.slint", "ui/games.slint", "ui/theme.slint"] {
            for l in read(f).lines().filter(|l| !l.trim_start().starts_with("//") && !l.starts_with("import")) {
                for (translated, s) in quoted_strings(l) {
                    if translated {
                        requests.insert(s);
                    } else {
                        let words = s.chars().filter(|c| c.is_alphabetic()).count() > 1;
                        let accepted = allowed.contains(&s.as_str()) || trace(&s) || s.starts_with("É\\n");
                        assert!(!words || accepted, "{f}: \"{s}\" is not inside @tr()");
                    }
                }
            }
        }
        let po = read("lang/fr/LC_MESSAGES/kolib.po");
        let mut known = BTreeSet::new();
        // The first block is the header.
        for block in po.split("\n\n").skip(1).filter(|b| !b.trim().is_empty()) {
            let value = |sort_key: &str| {
                let l = block.lines().find_map(|l| l.strip_prefix(sort_key)).expect(block);
                l.trim().trim_matches('"').to_owned()
            };
            let (mut en, fr) = (value("msgid "), value("msgstr "));
            assert!(!fr.is_empty(), "\"{en}\" has no French");
            assert_eq!(fr.matches("{").count(), en.matches("{").count(), "{en}");
            if block.contains("msgctxt ") {
                en = format!("{} => {en}", value("msgctxt "));
            }
            assert!(known.insert(en.clone()), "\"{en}\" is there twice");
        }
        let missing: Vec<_> = requests.difference(&known).collect();
        let unused: Vec<_> = known.difference(&requests).collect();
        assert!(missing.is_empty() && unused.is_empty(), "to translate: {missing:?}, left over: {unused:?}");
    }
}
