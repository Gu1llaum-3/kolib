//! Opening a book, moving through it, and what surrounds the page.

use super::*;

impl<M: Device> App<M> {
    /// Prepares the book whose details are open, otherwise those the home screen puts forward.
    pub(super) fn prepare(&mut self) {
        let screen = self.ui.get_screen();
        // While reading, the processor belongs to the pages; while looking for books, to the scan.
        if !self.ready || self.reading.is_some() || self.comic.is_some() || screen == Screen::SleepMode {
            return;
        }
        let card = screen == Screen::Book;
        let wanted: Vec<String> = if card {
            self.books
                .get(self.opened)
                .filter(|l| l.format == Format::Epub)
                .map(|l| l.path.clone())
                .into_iter()
                .collect()
        } else {
            let pile = crate::library::tbr(&self.books, &self.state).into_iter().map(|i| &self.books[i]);
            let in_progress = self.in_progress().into_iter().take(3).map(|i| &self.books[i]);
            in_progress
                .chain(pile.take(5))
                .chain(self.books.iter().take(5))
                .filter(|l| l.format == Format::Epub)
                .map(|l| l.path.clone())
                .collect()
        };
        let (l, h) = self.device.size();
        let scale = self.view_window.scale_factor();
        let (source, directory) = (&self.directories.books, self.directories.data.join("engine"));
        let text = serde_json::to_string(&self.text).unwrap_or_default();
        let outcome = self.preparation.follow(&wanted, card, |book, c| {
            c.arg(source.join(book)).arg(directory).args([
                l.to_string(),
                h.to_string(),
                scale.to_string(),
                text.clone(),
            ]);
        });
        if let Err(e) = outcome {
            eprintln!("Cannot prepare books, they will open more slowly: {e}");
            self.preparation.active = false;
        }
    }

    pub(super) fn read(&mut self) {
        let Some(book) = self.books.get(self.opened) else { return };
        let (sort_key, comic_book) = (book.path.clone(), book.format == Format::Cbz);
        let path = self.directories.books.join(&sort_key);
        // The first opening lays out the whole book: say so before blocking.
        self.announce(&localized!("Opening your book…", "J’ouvre ton livre…"));
        self.ui.set_opens(true);
        self.cause = Cause::Detail;
        self.draw();
        if comic_book {
            self.preparation.stop();
            self.open_comic(&sort_key, &path);
            return;
        }
        self.preparation.give_way(&sort_key);
        let directory = self.directories.data.join("engine");
        match Reading::open(&path, &directory, self.device.size(), self.view_window.scale_factor(), self.text.clone()) {
            Ok(mut l) => {
                self.state.advance(&sort_key, |a| {
                    // A finished book is read again from the start.
                    if a.finished {
                        *a = Default::default();
                    }
                    if a.read_at > 0 {
                        l.go_to(a.position.as_deref(), a.fraction);
                    }
                    a.read_at = now_secs();
                });
                self.reading = Some(l);
                self.bookmarks =
                    self.state.bookmarks.get(&sort_key).into_iter().flatten().map(|m| (0, m.clone())).collect();
                self.pins = self.state.pins.get(&sort_key).into_iter().flatten().map(Pin::new).collect();
                self.place_bookmarks();
                self.enter();
            }
            Err(e) => self.give_up(&path, &e),
        }
    }

    pub(super) fn open_comic(&mut self, sort_key: &str, path: &Path) {
        match Comic::open(path, self.device.size()) {
            Ok(mut b) => {
                self.state.advance(sort_key, |a| {
                    // A finished comic is read again from the start.
                    if a.finished {
                        *a = Default::default();
                    }
                    if a.read_at > 0 {
                        b.go_to(a.position.as_deref(), a.fraction);
                    }
                    a.read_at = now_secs();
                });
                self.comic = Some(b);
                self.ui.set_comic_page(true);
                self.ui.set_bookmarked(false);
                self.enter();
            }
            Err(e) => self.give_up(path, &*e),
        }
    }

    /// Shows the book or comic that has just been opened.
    pub(super) fn enter(&mut self) {
        self.cleaned = None;
        self.announce("");
        let card = self.card(self.opened, (124., 186.));
        self.ui.set_book(card);
        self.ui.set_panel(Panel::NoOne);
        self.ui.set_screen(Screen::Reading);
        self.show_page();
    }

    pub(super) fn give_up(&mut self, path: &Path, e: &dyn std::error::Error) {
        eprintln!("Cannot open {} ({e})", path.display());
        self.announce(&localized!("I can’t open this book.", "Je n’arrive pas à ouvrir ce livre."));
        self.ui.set_screen(Screen::Book);
    }

    pub(super) fn close(&mut self) {
        self.note_down();
        self.reading = None;
        self.comic = None;
        self.ui.set_comic_page(false);
        self.ui.set_pin_image(slint::Image::default());
        self.bookmarks.clear();
        self.pins.clear();
        self.open_item = None;
        self.search = None;
        self.ui.set_dans_livre(false);
        self.ui.set_image_page(slint::Image::default());
        self.ui.set_preview(slint::Image::default());
    }

    pub(super) fn go_to_page(&mut self, page: Option<usize>) {
        if let (Some(p), Some(b)) = (page, &mut self.comic)
            && p < b.pages()
            && p != b.page
        {
            b.page = p;
            self.to_save = true;
        }
        if let (Some(p), Some(l)) = (page, &mut self.reading)
            && p < l.pages
            && p != l.page
        {
            l.page = p;
            self.to_save = true;
        }
        self.show_page();
    }

    pub(super) fn show(&mut self, p: Panel) {
        // Leaving the text settings applies them to the book: laying it out again on every tap would take too long.
        let before = self.ui.get_panel();
        let change_text_setting = |p| matches!(p, Panel::Text | Panel::FontFace);
        if change_text_setting(before)
            && !change_text_setting(p)
            && self.reading.as_ref().is_some_and(|l| l.text != self.text)
            && !self.lay_out_again()
        {
            return;
        }
        self.ui.set_panel(p);
        match p {
            Panel::Text => {
                if before != Panel::FontFace {
                    self.excerpt = self.reading.as_mut().map(|l| l.excerpt()).unwrap_or_default();
                }
                self.show_preview();
            }
            Panel::FontFace => {
                self.show_preview();
                self.open_fonts();
            }
            Panel::Search => {
                self.open_search();
                return;
            }
            Panel::Toc => {
                self.ui.set_bookmarked_pages(false);
                self.open_toc();
            }
            Panel::Menu => self.show_pins(),
            Panel::Light | Panel::Pin | Panel::TextMatch | Panel::Enlarged | Panel::NoOne => {}
        }
        // A panel covers text: this is not a mere detail.
        self.cause = Cause::Screen;
        if before == Panel::Enlarged {
            if let Some(b) = &mut self.comic {
                b.magnifier = None;
            }
            // Traces would show from one drawing to the next.
            self.cause = Cause::Everything;
        }
    }

    /// False if the book could not be reopened: we are then back on its details.
    pub(super) fn lay_out_again(&mut self) -> bool {
        let Some(mut l) = self.reading.take() else { return false };
        let (position, fraction) = (l.position(), l.fraction());
        // The numbers of the text pieces are only valid for this opening.
        self.search = None;
        // Only one book open at a time: crengine shares its settings.
        drop(l);
        self.ui.set_panel(Panel::NoOne);
        self.announce(&localized!("Laying out your book again…", "Je remets ton livre en page…"));
        self.cause = Cause::Screen;
        self.draw();
        let path = self.directories.books.join(&self.books[self.opened].path);
        let (size, scale) = (self.device.size(), self.view_window.scale_factor());
        self.announce("");
        match Reading::open(&path, &self.directories.data.join("engine"), size, scale, self.text.clone()) {
            Ok(mut l) => {
                l.go_to(position.as_deref(), fraction);
                self.reading = Some(l);
                self.place_bookmarks();
                self.show_page();
                true
            }
            Err(e) => {
                eprintln!("Cannot lay out again {} ({e})", path.display());
                self.close();
                self.announce(&localized!("I can’t open this book.", "Je n’arrive pas à ouvrir ce livre."));
                self.ui.set_screen(Screen::Book);
                self.fill_in();
                false
            }
        }
    }

    pub(super) fn show_preview(&mut self) {
        self.cause = Cause::Page;
        let t = self.text.clone();
        self.ui.set_text(ShownText {
            font_face: t.font_face.name.as_str().into(),
            size: t.size.to_string().into(),
            line_spacing: decimal(format!("{}.{}", t.line_spacing / 10, t.line_spacing % 10)).into(),
            margin: t.margin.to_string().into(),
            justified: t.justified,
        });
        let Some(l) = &self.reading else { return };
        let (width, h) = self.device.size();
        let font_face = self.ui.get_panel() == Panel::FontFace;
        let height = h - self.px(if font_face { FONT_PREVIEW_TOP } else { PREVIEW_TOP });
        match l.preview(&self.excerpt, &self.directories.data.join("engine"), &t, height) {
            Ok(grey) => self.ui.set_preview(grey_image(&grey, width, height)),
            Err(e) => eprintln!("No preview: {e}"),
        }
    }

    /// Saves the place in the book. Only after turning a page: reopening must not move it.
    pub(super) fn note_down(&mut self) {
        if !std::mem::take(&mut self.to_save) {
            return;
        }
        let Some(book) = self.books.get(self.opened) else { return };
        let (fraction, finished, position, chapter, pages_left) = match (&self.comic, &mut self.reading) {
            (Some(b), _) => (b.fraction(), b.last_one(), Some(b.position()), String::new(), b.pages() - b.page - 1),
            (None, Some(l)) => {
                let chapter = l.chapter().map(|i| l.chapters[i].title.clone()).unwrap_or_default();
                (l.fraction(), l.last_one(), l.position(), chapter, l.pages.saturating_sub(l.page + 1))
            }
            (None, None) => return,
        };
        let pages_left = Some(pages_left);
        self.state.advance(&book.path, |a| {
            *a = Progress { fraction, finished, position, chapter, pages_left, read_at: now_secs() };
        });
        // Once finished, it would come back to the TBR pile, like a book to read again.
        if finished {
            self.state.unpile(&book.path);
        }
    }

    pub(super) fn show_comic_page(&mut self) {
        let Some(b) = &mut self.comic else { return };
        let (l, h) = self.device.size();
        self.ui.set_image_page(grey_image(&b.view(), l, h));
        self.ui.set_progress(localized!("{} of {}", "{} sur {}", b.page + 1, b.pages()).into());
        self.ui.set_read_fraction(b.fraction());
        self.ui.set_has_chapters(false);
        self.ui.set_chapter(self.books.get(self.opened).map(|l| l.title.as_str()).unwrap_or_default().into());
        // A comic page is full of greys: without a flash, the previous one would show underneath.
        self.cause = Cause::Everything;
    }

    pub(super) fn show_page(&mut self) {
        if self.comic.is_some() {
            self.show_comic_page();
            return;
        }
        let Some(reading) = &mut self.reading else { return };
        let (l, h) = self.device.size();
        let grey = reading.draw();
        let rest = match reading.chapter_page(1).unwrap_or(reading.pages) - reading.page - 1 {
            0 => localized!("Last page of the chapter", "Dernière page du chapitre"),
            1 => localized!("1 page left in this chapter", "Encore 1 page dans ce chapitre"),
            n => localized!("{n} pages left in this chapter", "Encore {n} pages dans ce chapitre"),
        };
        let chapter = reading.chapter();
        let title = chapter.map(|i| reading.chapters[i].title.as_str()).unwrap_or_default();
        let progress = localized!("{} of {}", "{} sur {}", reading.page + 1, reading.pages);
        let book = self.books.get(self.opened).map(|l| l.title.as_str()).unwrap_or_default();
        let without = reading.chapters.is_empty();
        // Without chapters, the book takes their place, unless the other line already shows it.
        let line = |r: PageLine, other: PageLine| match r {
            PageLine::Chapter if !without => {
                let (n, out_of) = reading.place_in_chapter();
                (title.to_owned(), localized!("{n} of {out_of}", "{n} sur {out_of}"))
            }
            PageLine::Nothing => Default::default(),
            PageLine::Chapter if other == PageLine::Book => Default::default(),
            _ => (book.to_owned(), progress.clone()),
        };
        let (top, bottom) =
            (line(self.preferences.top, self.preferences.bottom), line(self.preferences.bottom, self.preferences.top));
        self.ui.set_page_lines(PageLines {
            top: top.0.into(),
            top_pages: top.1.into(),
            bottom: bottom.0.into(),
            bottom_pages: bottom.1.into(),
        });
        self.ui.set_image_page(grey_image(&grey, l, h));
        self.ui.set_chapter(title.into());
        self.ui.set_rest(rest.into());
        self.ui.set_has_chapters(!without);
        self.ui.set_read_fraction(reading.fraction());
        self.ui.set_progress(progress.into());
        let clean = self.preferences.clean(self.cleaned, chapter, without);
        let since = self.cleaned.map_or(0, |(_, n)| n + 1);
        self.cleaned = Some((chapter, if clean { 0 } else { since }));
        self.cause = if clean { Cause::Everything } else { Cause::Page };
        self.show_bookmark();
    }
}
