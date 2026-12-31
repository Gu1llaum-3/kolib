//! Searching the text of a book, ignoring accents, capitals and punctuation.

use crate::library::{flatten_text, flatten_with_positions};

/// Characters shown before the word found, and in total: roughly two lines.
const BEFORE: usize = 40;
const EXCERPT: usize = 112;

/// The text of a paragraph, as the book writes it. The engine knows it in pieces.
#[derive(Default)]
pub struct Paragraph {
    signs: Vec<char>,
    flat: String,
    /// Index of the first character of each piece, and number of the piece.
    pieces: Vec<(usize, i32)>,
}

impl Paragraph {
    pub fn add(&mut self, piece: i32, text: &str) {
        self.pieces.push((self.signs.len(), piece));
        self.signs.extend(text.chars());
    }

    /// To be called once the paragraph is complete.
    pub fn finish(&mut self) {
        self.flat = flatten_text(&self.signs.iter().collect::<String>());
    }

    fn empty(&self) -> bool {
        self.flat.is_empty()
    }

    /// The piece holding this character, and its index within it.
    fn place(&self, sign: usize) -> (i32, i32) {
        let i = self.pieces.partition_point(|(d, _)| *d <= sign).max(1) - 1;
        (self.pieces[i].1, (sign - self.pieces[i].0) as i32)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextMatch {
    paragraph: usize,
    start: usize,
    end: usize,
}

pub struct Excerpt {
    pub before: String,
    pub word: String,
    pub after: String,
}

/// The whole text of an open book. The piece numbers are only valid for this opening.
#[derive(Default)]
pub struct TextSearch(Vec<Paragraph>);

impl TextSearch {
    pub fn new(mut p: Vec<Paragraph>) -> Self {
        p.iter_mut().for_each(Paragraph::finish);
        p.retain(|p| !p.empty());
        TextSearch(p)
    }

    /// The words starting with `query`, in book order: "or" must not find "for".
    pub fn search_for(&self, query: &str) -> Vec<TextMatch> {
        let r = flatten_text(query);
        // A single letter would return nearly the whole book.
        if r.chars().nth(1).is_none() {
            return vec![];
        }
        let mut found = vec![];
        for (paragraph, p) in self.0.iter().enumerate() {
            let mut places = None;
            for (i, _) in p.flat.match_indices(&r) {
                if i > 0 && p.flat.as_bytes()[i - 1] != b' ' {
                    continue;
                }
                // Redone only here: keeping the place of every character of the book would be heavy on the Kobo.
                let places = places.get_or_insert_with(|| flatten_with_positions(&p.signs).1);
                let (start, end) = (places[i], places[i + r.len() - 1] + 1);
                found.push(TextMatch { paragraph, start, end });
            }
        }
        found
    }

    /// Start and end of the match for the engine: piece and index of the character.
    pub fn places(&self, p: TextMatch) -> [i32; 4] {
        let q = &self.0[p.paragraph];
        let ((a, b), (c, d)) = (q.place(p.start), q.place(p.end - 1));
        [a, b, c, d + 1]
    }

    pub fn excerpt(&self, p: TextMatch) -> Excerpt {
        let s = &self.0[p.paragraph].signs;
        let mut start = p.start.saturating_sub(BEFORE);
        if start > 0 {
            // At the start of a word.
            start += s[start..p.start].iter().position(|c| c.is_whitespace()).map_or(0, |i| i + 1);
        }
        let mut end = (start + EXCERPT).max(p.end).min(s.len());
        if end < s.len() {
            end = s[p.end..end].iter().rposition(|c| c.is_whitespace()).map_or(end, |i| p.end + i);
        }
        // Books put line breaks in the middle of sentences.
        let clean = |a: usize, b: usize| {
            let mut o = String::new();
            for c in &s[a..b] {
                match c {
                    '\u{ad}' => {}
                    c if c.is_whitespace() && *c != '\u{a0}' && *c != '\u{202f}' => {
                        if !o.ends_with(' ') {
                            o.push(' ');
                        }
                    }
                    c => o.push(*c),
                }
            }
            o
        };
        let (before, after) = (clean(start, p.start), clean(p.end, end));
        Excerpt {
            before: if start > 0 { format!("… {before}") } else { before.trim_start().into() },
            word: clean(p.start, p.end),
            after: if end < s.len() { format!("{}…", after.trim_end()) } else { after.trim_end().into() },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn book() -> TextSearch {
        let mut a = Paragraph::default();
        a.add(7, "\n  L’");
        // A word may change piece halfway through: a drop cap, italics.
        a.add(9, "É");
        a.add(11, "té de\n Phi\u{ad}léas, encore l'ete !");
        let mut b = Paragraph::default();
        b.add(20, &format!("{}Vingt-et-un cœurs {}", "avant ".repeat(20), "après ".repeat(40)));
        let mut c = Paragraph::default();
        c.add(30, " \n ");
        TextSearch::new(vec![a, c, b])
    }

    #[test]
    fn finds_and_locates() {
        let f = book();
        assert_eq!(f.0.len(), 2, "without the empty paragraphs");
        let t = f.search_for("ÉTÉ");
        assert_eq!(t.len(), 2);
        assert_eq!(f.places(t[0]), [9, 0, 11, 2]);
        assert_eq!(f.search_for("phileas").len(), 1, "despite a hidden break");
        assert_eq!(f.search_for("l ete de phi").len(), 1, "across the pieces");
        assert_eq!(f.search_for("vingt et un coeurs").len(), 1);
        assert!(f.search_for("core").is_empty(), "in the middle of a word");
        assert!(f.search_for("e").is_empty() && f.search_for(" ’ ").is_empty() && f.search_for("zz").is_empty());
    }

    #[test]
    fn shows_an_excerpt() {
        let f = book();
        let e = f.excerpt(f.search_for("ete")[0]);
        assert_eq!(
            (e.before.as_str(), e.word.as_str(), e.after.as_str()),
            ("L’", "Été", " de Philéas, encore l'ete !")
        );
        let e = f.excerpt(f.search_for("vingt")[0]);
        assert_eq!(e.word, "Vingt");
        assert!(e.before.starts_with("… avant ") && e.before.ends_with(" avant "), "{}", e.before);
        assert!(e.after.starts_with("-et-un cœurs après") && e.after.ends_with(" après…"), "{}", e.after);
    }
}
