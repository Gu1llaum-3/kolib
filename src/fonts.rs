//! The fonts for books: Kolib's own, and those copied into the Kobo's `fonts` directory, the same one as for
//! the Kobo software. Kolib only reads from it.

use crate::language::localized;
use crate::reading;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FontFace {
    pub name: String,
    /// A Kolib font only has a file name, an added font its full path.
    pub files: Vec<PathBuf>,
    /// Its letters change depending on their neighbours: the engine has to work more, and more slowly.
    pub advanced: bool,
}

impl Default for FontFace {
    fn default() -> Self {
        builtin().swap_remove(0)
    }
}

/// In list order. The files travel inside the program, see `lecture.rs`.
pub fn builtin() -> Vec<FontFace> {
    [
        ("Literata", &["Literata.ttf"][..], false),
        ("Figtree", &["Figtree-Regular.ttf", "Figtree-Bold.ttf"], false),
        ("Bioterata", &["Bioterata.ttf"], true),
        ("OpenDyslexic", &["OpenDyslexic-Regular.otf", "OpenDyslexic-Bold.otf"], false),
    ]
    .map(|(name, f, advanced)| FontFace { name: name.into(), files: f.iter().map(PathBuf::from).collect(), advanced })
    .into()
}

impl FontFace {
    /// What helps to choose, to the right of the name.
    pub fn note(&self) -> String {
        match self.name.as_str() {
            _ if self.files.iter().any(|f| f.is_absolute()) => localized!("Added", "Ajoutée"),
            "Bioterata" => localized!("Fast reading", "Lecture rapide"),
            "OpenDyslexic" => localized!("Dyslexia", "Dyslexie"),
            _ => String::new(),
        }
    }
}

/// Kolib's own, then the added ones in alphabetical order. The files of one family make a single line.
pub fn all_marks(added: &Path) -> Vec<FontFace> {
    let mut all_marks = builtin();
    let n = all_marks.len();
    let mut files: Vec<PathBuf> =
        std::fs::read_dir(added).into_iter().flatten().flatten().map(|f| f.path()).filter(|f| is_suitable(f)).collect();
    files.sort();
    for f in files {
        let Some((name, advanced)) = reading::font_info(&f) else {
            eprintln!("Unreadable font: {}", f.display());
            continue;
        };
        match all_marks.iter().position(|p| p.name == name) {
            // Kolib's own keeps its name: the engine would not know which one to take.
            Some(i) if i < n => {}
            Some(i) => {
                all_marks[i].advanced |= advanced;
                all_marks[i].files.push(f);
            }
            None => all_marks.push(FontFace { name, files: vec![f], advanced }),
        }
    }
    all_marks[n..].sort_by_key(|p| p.name.to_lowercase());
    all_marks
}

fn is_suitable(f: &Path) -> bool {
    // Next to each copied file, macOS leaves a "._" of the same name, which is not a font.
    let cache = f.file_name().is_none_or(|n| n.to_string_lossy().starts_with('.'));
    let good = f.extension().is_some_and(|e| e.eq_ignore_ascii_case("ttf") || e.eq_ignore_ascii_case("otf"));
    !cache && good && f.is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_added_fonts() {
        crate::language::set(crate::language::Language::French);
        let d = std::env::temp_dir().join(format!("kolib-fonts-{}", std::process::id()));
        assert_eq!(all_marks(&d), builtin(), "without a directory");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::copy("fonts/BricolageGrotesque.ttf", d.join("Bricolage.TTF")).unwrap();
        std::fs::copy("fonts/BricolageGrotesque.ttf", d.join("Bricolage-Bold.ttf")).unwrap();
        std::fs::copy("fonts/Bioterata.ttf", d.join("Bioterata.ttf")).unwrap();
        std::fs::write(d.join("._Bricolage.ttf"), b"mac").unwrap();
        std::fs::write(d.join("damaged.otf"), b"junk").unwrap();
        let t = all_marks(&d);
        assert_eq!(t.len(), 5, "{t:?}");
        assert!(t[4].name.starts_with("Bricolage Grotesque"), "{t:?}");
        assert_eq!((t[4].files.len(), t[4].note().as_str(), t[4].advanced), (2, "Ajoutée", false));
        std::fs::remove_dir_all(d).unwrap();
        // Kolib's font descriptions tell the truth.
        for p in builtin() {
            for f in &p.files {
                assert_eq!(reading::font_info(&Path::new("fonts").join(f)), Some((p.name.clone(), p.advanced)));
            }
        }
    }
}
