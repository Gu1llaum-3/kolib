//! Progress and TBR pile. Written on every change: the battery may give out at any time.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Progress {
    /// From 0 to 1.
    pub fraction: f32,
    /// Last read, in seconds.
    pub read_at: u64,
    pub finished: bool,
    /// Place in the text, as the reading engine names it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position: Option<String>,
    /// For the home screen, which does not open the book: the chapter title and the pages left.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub chapter: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pages_left: Option<usize>,
}

/// A bookmarked or pinned page. It follows the text, not the number, which changes with the letter size.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bookmark {
    pub position: Option<String>,
    /// From 0 to 1, in case the position is lost.
    pub fraction: f32,
    /// The first words, to recognise it in the list.
    pub text: String,
    /// Quarter turns to the right, for a pinned page: a map is set upright once and for all.
    #[serde(skip_serializing_if = "is_zero")]
    pub quarter_turns: u8,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub books: HashMap<String, Progress>,
    /// Separate from the progress, which starts from zero when a finished book is read again.
    #[serde(skip_serializing_if = "HashMap::is_empty")]
    pub bookmarks: HashMap<String, Vec<Bookmark>>,
    #[serde(skip_serializing_if = "HashMap::is_empty")]
    pub pins: HashMap<String, Vec<Bookmark>>,
    /// In the chosen order.
    pub pile: Vec<String>,
    #[serde(skip)]
    file_path: PathBuf,
}

impl State {
    pub fn load(file_path: PathBuf) -> Self {
        let mut e = match std::fs::read(&file_path) {
            Err(_) => State::default(),
            Ok(o) => serde_json::from_slice(&o).unwrap_or_else(|e| {
                // Never overwrite an unreadable state: it may be possible to repair it by hand.
                eprintln!("Unreadable state, set aside: {e}");
                let _ = std::fs::rename(&file_path, file_path.with_extension("damaged.json"));
                State::default()
            }),
        };
        e.file_path = file_path;
        e
    }

    pub fn toggle_pile(&mut self, path: &str) {
        match self.pile.iter().position(|c| c == path) {
            Some(i) => {
                self.pile.remove(i);
            }
            None => self.pile.push(path.into()),
        }
        self.save();
    }

    pub fn unpile(&mut self, path: &str) {
        if self.pile.iter().any(|c| c == path) {
            self.toggle_pile(path);
        }
    }

    /// Puts these books of the pile in this order. The others, started or vanished, keep their place: they may come
    /// back.
    pub fn reorder(&mut self, order: Vec<String>) {
        let places: Vec<usize> = (0..self.pile.len()).filter(|i| order.contains(&self.pile[*i])).collect();
        for (i, c) in places.into_iter().zip(order) {
            self.pile[i] = c;
        }
        self.save();
    }

    /// `change` receives the book's progress, empty if it was never opened.
    pub fn advance(&mut self, path: &str, change: impl FnOnce(&mut Progress)) {
        change(self.books.entry(path.into()).or_default());
        self.save();
    }

    /// Replaces the bookmarked pages of the book.
    pub fn add_bookmark(&mut self, path: &str, bookmarks: Vec<Bookmark>) {
        arrange(&mut self.bookmarks, path, bookmarks);
        self.save();
    }

    /// Replaces the pinned pages of the book.
    pub fn add_pin(&mut self, path: &str, pins: Vec<Bookmark>) {
        arrange(&mut self.pins, path, pins);
        self.save();
    }

    fn save(&self) {
        if let Err(e) = write(&self.file_path, self) {
            eprintln!("State not saved: {e}");
        }
    }
}

fn is_zero(n: &u8) -> bool {
    *n == 0
}

fn arrange(all_marks: &mut HashMap<String, Vec<Bookmark>>, path: &str, bookmarks: Vec<Bookmark>) {
    if bookmarks.is_empty() {
        all_marks.remove(path);
    } else {
        all_marks.insert(path.into(), bookmarks);
    }
}

/// Writes next to it then renames: the file is always whole, either the old one or the new one.
pub fn write(file_path: &Path, value: &impl Serialize) -> std::io::Result<()> {
    if let Some(d) = file_path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let temporary = file_path.with_extension("new");
    let mut f = std::fs::File::create(&temporary)?;
    f.write_all(&serde_json::to_vec(value)?)?;
    f.sync_all()?;
    std::fs::rename(temporary, file_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pile_survives_and_damaged_state_is_kept() {
        let d = std::env::temp_dir().join(format!("kolib-state-{}", std::process::id()));
        let f = d.join("state.json");
        let mut e = State::load(f.clone());
        e.toggle_pile("a.epub");
        e.toggle_pile("b.epub");
        e.toggle_pile("a.epub");
        assert_eq!(State::load(f.clone()).pile, ["b.epub"]);
        e.advance("b.epub", |a| a.position = Some("/body/p[3]".into()));
        assert_eq!(State::load(f.clone()).books["b.epub"].position.as_deref(), Some("/body/p[3]"));
        e.add_bookmark("b.epub", vec![Bookmark { text: "Il était".into(), ..Default::default() }]);
        assert_eq!(State::load(f.clone()).bookmarks["b.epub"][0].text, "Il était");
        e.add_bookmark("b.epub", vec![]);
        assert!(State::load(f.clone()).bookmarks.is_empty());
        std::fs::write(&f, "{abîmé").unwrap();
        assert_eq!(State::load(f.clone()).pile.len(), 0);
        assert!(d.join("state.damaged.json").exists());
        std::fs::remove_dir_all(d).unwrap();
    }
}
