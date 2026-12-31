//! The books on the device, their progress and their covers.

pub mod archive;
pub mod covers;
pub mod state;

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Format {
    Epub,
    Cbz,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Book {
    /// Path from the books directory. Also used as the key for the progress.
    pub path: String,
    pub title: String,
    pub author: String,
    pub series_name: Option<String>,
    pub volume: Option<f32>,
    /// Comic or manga. Mandatory in the index: an index from before the series is thus rebuilt in full.
    pub comic: bool,
    pub format: Format,
    /// File date, in seconds: order of the recent additions.
    pub added: u64,
    pub bytes: u64,
    /// Cover file within the archive.
    pub cover: Option<String>,
}

fn format(p: &Path) -> Option<Format> {
    match p.extension()?.to_str()?.to_lowercase().as_str() {
        "epub" => Some(Format::Epub),
        "cbz" => Some(Format::Cbz),
        _ => None,
    }
}

fn files(directory: &Path, found: &mut Vec<PathBuf>) {
    let Ok(inputs) = std::fs::read_dir(directory) else { return };
    for e in inputs.flatten() {
        // The Kobo's hidden directories (.kobo, .adds) hold its protected purchases and its settings.
        if e.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let p = e.path();
        match e.file_type() {
            Ok(t) if t.is_dir() => files(&p, found),
            Ok(_) if format(&p).is_some() => found.push(p),
            _ => {}
        }
    }
}

/// "Brume, tome 4", "Brume T04 (2019)" or "Brume - 04": the series and the number.
fn series_from_name(name: &str) -> Option<(String, f32)> {
    let mut n = name.trim();
    while let Some(i) = n.rfind(['(', '[']).filter(|_| n.ends_with([')', ']'])) {
        n = n[..i].trim_end();
    }
    let start = n.trim_end_matches(|c: char| c.is_ascii_digit());
    let digits = &n[start.len()..];
    // Any longer, and it is a year or a title such as "1984".
    if !(1..=3).contains(&digits.len()) {
        return None;
    }
    let edges = |c: char| c.is_whitespace() || matches!(c, ',' | '-' | '–' | '_' | '#' | '.' | '°' | ':');
    let mut series_name = start.trim_end_matches(edges);
    // The word must stand apart: "Bat 3" does not lose its "t".
    for word in ["tome", "volume", "vol", "t", "v", "n"] {
        let Some(cut) = series_name.len().checked_sub(word.len()).filter(|c| series_name.is_char_boundary(*c)) else {
            continue;
        };
        if series_name[cut..].eq_ignore_ascii_case(word) && series_name[..cut].ends_with(edges) {
            series_name = series_name[..cut].trim_end_matches(edges);
            break;
        }
    }
    (!series_name.is_empty()).then(|| Some((series_name.into(), digits.parse().ok()?)))?
}

/// The summary, only read when asked for: keeping all 561 in the index would make it slow to open.
pub fn summary(directory: &Path, l: &Book) -> Option<String> {
    archive::summary(&directory.join(&l.path), l.format).ok().flatten()
}

/// Reads the directory. `index` avoids reopening books already known and unchanged.
pub fn walk(directory: &Path, index: &Path, mut forward: impl FnMut(usize, usize)) -> Vec<Book> {
    let known: HashMap<String, Book> = std::fs::read(index)
        .ok()
        .and_then(|o| serde_json::from_slice::<Vec<Book>>(&o).ok())
        .unwrap_or_default()
        .into_iter()
        .map(|l| (l.path.clone(), l))
        .collect();
    let mut found = vec![];
    files(directory, &mut found);
    let total = found.len();
    let mut books = Vec::with_capacity(total);
    let mut new_books = 0;
    let start = std::time::Instant::now();
    for (i, p) in found.into_iter().enumerate() {
        let (Some(f), Ok(m)) = (format(&p), p.metadata()) else { continue };
        let path = p.strip_prefix(directory).unwrap_or(&p).to_string_lossy().into_owned();
        let added = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
        if let Some(l) = known.get(&path).filter(|l| l.added == added && l.bytes == m.len()) {
            books.push(l.clone());
            continue;
        }
        new_books += 1;
        forward(i + 1, total);
        let mut info = archive::info(&p, f).unwrap_or_else(|e| {
            eprintln!("Unreadable book, kept under its file name: {path} ({e})");
            archive::Info::default()
        });
        let name = p.file_stem().unwrap_or_default().to_string_lossy().replace(".kepub", "");
        // Few comics state their series: often only the file name carries the number.
        if info.series_name.is_none()
            && (info.comic || f == Format::Cbz)
            && let Some((series_name, volume)) = series_from_name(&name)
        {
            (info.series_name, info.volume) = (Some(series_name), Some(volume));
        }
        books.push(Book {
            title: info.title.unwrap_or(name),
            author: info.author.unwrap_or_default(),
            series_name: info.series_name,
            volume: info.volume,
            comic: info.comic || f == Format::Cbz,
            cover: info.cover,
            format: f,
            added,
            bytes: m.len(),
            path,
        });
    }
    println!("{total} books, {new_books} of them to scan, in {} ms.", start.elapsed().as_millis());
    books.sort_by(|a, b| b.added.cmp(&a.added).then_with(|| a.title.cmp(&b.title)));
    if (new_books > 0 || known.len() != books.len())
        && let Err(e) = state::write(index, &books)
    {
        eprintln!("Index not saved: {e}");
    }
    books
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn series_in_the_file_name() {
        let s = |n: &str| series_from_name(n);
        for n in ["Brume, tome 4", "Brume T04", "Brume - 04", "Brume #4", "Brume vol. 4 (2019) [Num]", "Brume_004"] {
            assert_eq!(s(n), Some(("Brume".into(), 4.)), "{n}");
        }
        assert_eq!(s("Bat 3"), Some(("Bat".into(), 3.)));
        for n in ["Brume", "1984", "12", "Été 1999", ""] {
            assert_eq!(s(n), None, "{n}");
        }
    }

    #[test]
    fn reads_the_demo_books() {
        let index = std::env::temp_dir().join(format!("kolib-index-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&index);
        let directory = Path::new("demo/books");
        let mut opened = 0;
        let books = walk(directory, &index, |_, _| opened += 1);
        assert!(books.len() >= 8);
        assert_eq!(opened, books.len());
        let l = books.iter().find(|l| l.title == "Le Tour du monde en 80 jours").expect("title read");
        assert_eq!(l.author, "Jules Verne");
        assert!(l.cover.is_some());
        assert_eq!((l.series_name.as_deref(), l.volume, l.comic), (Some("Voyages extraordinaires"), Some(11.), false));
        assert!(summary(directory, l).expect("a summary").starts_with("Phileas Fogg parie"));
        let comic: Vec<_> = books.iter().filter(|l| l.comic).map(|l| (l.series_name.as_deref(), l.volume)).collect();
        assert_eq!(comic.len(), 2);
        assert!(comic.contains(&(Some("Le Phare"), Some(2.))), "{comic:?}");
        assert!(books.iter().any(|l| l.format == Format::Cbz && l.cover.is_some()));

        // On the second pass, no book is opened any more.
        opened = 0;
        assert_eq!(walk(directory, &index, |_, _| opened += 1), books);
        assert_eq!(opened, 0);
        let _ = std::fs::remove_file(&index);
    }
}
