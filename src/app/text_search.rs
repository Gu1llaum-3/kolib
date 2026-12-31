//! Searching the open book: the keyboard and the list of matches, then the page of one of them.

use super::shelves::Gesture;
use super::*;
use crate::language::localized;
use crate::text_search::{TextMatch, TextSearch};
use crate::{Shelf, TextMatch as ShownMatch};
use slint::StyledText;

/// Around the list, with the keyboard or the page footer. These measurements are also in `ui/books.slint`.
const AROUND: f32 = 102.;
const KEYBOARD: f32 = 282.;
const FOOTER: f32 = 50.;
const LINE: f32 = 88.;

/// Kept as long as the book is open and not laid out again: coming back to the search finds its results.
#[derive(Default)]
pub(super) struct Search {
    text: TextSearch,
    query: String,
    text_matches: Vec<TextMatch>,
    keyboard: bool,
    page: usize,
    /// The match being shown.
    current: usize,
    /// The page being read before.
    origin: usize,
}

impl<M: Device> App<M> {
    #[cfg(test)]
    pub fn text_matches(&self) -> (usize, Vec<String>) {
        use slint::Model;
        let r = self.ui.global::<Shelf>();
        (
            self.search.as_ref().map_or(0, |r| r.text_matches.len()),
            r.get_text_matches().iter().map(|p| p.location.into()).collect(),
        )
    }

    pub(super) fn open_search(&mut self) {
        let Some(l) = &self.reading else { return };
        let origin = l.page;
        if let Some(r) = &mut self.search {
            r.origin = origin;
            r.keyboard = r.query.is_empty();
            self.fill_matches();
            return;
        }
        // Reading the whole text takes a moment: show the screen first.
        self.search = Some(Search { keyboard: true, origin, ..Default::default() });
        self.fill_matches();
        self.ui.global::<Shelf>().set_found(localized!("Reading the book…", "Je lis le livre…").into());
        self.cause = Cause::Screen;
        self.draw();
        if let (Some(l), Some(r)) = (&mut self.reading, &mut self.search) {
            r.text = l.text_search();
        }
        self.fill_matches();
        self.cause = Cause::Detail;
    }

    /// The keyboard gestures, shared with the book search.
    pub(super) fn search_in_book(&mut self, g: Gesture) {
        let Some(r) = &mut self.search else { return };
        self.cause = Cause::Detail;
        match g {
            Gesture::TypeKey(c) => shelves::type_key(&mut r.query, &c),
            Gesture::Erase => {
                r.query.pop();
            }
            Gesture::ClearAll => {
                r.query.clear();
                r.keyboard = true;
                self.cause = Cause::Screen;
            }
            Gesture::Keyboard(m) => {
                r.keyboard = m;
                self.cause = Cause::Screen;
            }
            Gesture::TurnPage(n) => {
                r.page = r.page.saturating_add_signed(n as isize);
                self.cause = Cause::Screen;
                self.fill_matches();
                return;
            }
            _ => return,
        }
        r.page = 0;
        r.text_matches = r.text.search_for(&r.query);
        self.fill_matches();
    }

    fn fill_matches(&mut self) {
        let (Some(l), Some(r)) = (&self.reading, &mut self.search) else { return };
        let height = self.device.size().1 as f32 / self.view_window.scale_factor();
        let per_page = ((height - AROUND - if r.keyboard { KEYBOARD } else { FOOTER }) / LINE).max(1.) as usize;
        let pages = r.text_matches.len().div_ceil(per_page).max(1);
        r.page = r.page.min(pages - 1);
        let visible = r.text_matches.iter().enumerate().skip(r.page * per_page).take(per_page);
        let list: Vec<_> = visible
            .map(|(i, p)| {
                let page = l.match_page(r.text.places(*p));
                let location = match l.chapter_of(page).map(|c| l.chapters[c].title.as_str()) {
                    Some(c) => localized!("{}, page {}", "{}, page {}", short(c), page + 1),
                    None => localized!("Page {}", "Page {}", page + 1),
                };
                let e = r.text.excerpt(*p);
                let text = format!("{}**{}**{}", neutral(&e.before), neutral(&e.word), neutral(&e.after));
                let text = StyledText::from_markdown(&text)
                    .unwrap_or_else(|_| StyledText::from_plain_text(&format!("{}{}{}", e.before, e.word, e.after)));
                ShownMatch { id: i as i32, text, location: location.into() }
            })
            .collect();
        let g = self.ui.global::<Shelf>();
        g.set_text_matches(ModelRc::new(VecModel::from(list)));
        g.set_page(r.page as i32);
        g.set_pages(pages as i32);
        g.set_keyboard(r.keyboard);
        g.set_query(r.query.as_str().into());
        g.set_found(match r.text_matches.len() {
            _ if r.query.trim().chars().count() < 2 => "".into(),
            0 => localized!("No matches", "Aucun passage trouvé").into(),
            1 => localized!("1 match", "1 passage trouvé").into(),
            n => localized!("{n} matches", "{n} passages trouvés").into(),
        });
    }

    /// Shows the page of a match. The place in the book is left alone: this is only a look.
    pub(super) fn show_match(&mut self, i: usize) {
        let (Some(l), Some(r)) = (&mut self.reading, &mut self.search) else { return };
        let Some(p) = r.text_matches.get(i) else { return };
        r.current = i;
        let places = r.text.places(*p);
        l.page = l.match_page(places).min(l.pages.saturating_sub(1));
        let grey = l.draw_match(places);
        let (l, h) = self.device.size();
        self.ui.set_image_page(grey_image(&grey, l, h));
        self.ui.set_current_match(i as i32 + 1);
        self.ui.set_matches_found(r.text_matches.len() as i32);
        self.ui.set_origin_page(r.origin as i32 + 1);
        self.ui.set_panel(Panel::TextMatch);
        self.cause = Cause::Page;
    }

    pub(super) fn neighbour_match(&mut self, n: i32) {
        if let Some(i) = self.search.as_ref().and_then(|r| r.current.checked_add_signed(n as isize)) {
            self.show_match(i);
        }
    }

    /// Back to the list, on the page holding the match being looked at.
    pub(super) fn back_to_matches(&mut self) {
        let height = self.device.size().1 as f32 / self.view_window.scale_factor();
        if let Some(r) = &mut self.search {
            r.keyboard = false;
            r.page = r.current / ((height - AROUND - FOOTER) / LINE).max(1.) as usize;
        }
        self.ui.set_panel(Panel::Search);
        self.fill_matches();
        self.cause = Cause::Screen;
    }

    /// Closes the search, on the page being read before or on that of the match.
    pub(super) fn quit_matches(&mut self, come_back: bool) {
        let (Some(l), Some(r)) = (&mut self.reading, &self.search) else { return };
        if come_back {
            l.page = r.origin;
        } else if l.page != r.origin {
            self.to_save = true;
        }
        self.ui.set_panel(Panel::NoOne);
        self.show_page();
    }
}

/// A long chapter title must not push out the page number.
fn short(title: &str) -> String {
    match title.char_indices().nth(42) {
        Some((i, _)) => format!("{}…", title[..i].trim_end()),
        None => title.into(),
    }
}

/// The book's text must not be mistaken for formatting.
fn neutral(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        if c.is_ascii_punctuation() {
            o.push('\\');
        }
        o.push(c);
    }
    o
}
