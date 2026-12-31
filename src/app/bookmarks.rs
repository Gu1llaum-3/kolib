//! Bookmarks, pinned pages and the table of contents.

use super::*;

impl<M: Device> App<M> {
    /// Finds the page of each bookmark in the current layout.
    pub(super) fn place_bookmarks(&mut self) {
        let Some(l) = &self.reading else { return };
        for (page, m) in &mut self.bookmarks {
            *page = l.page_of(m.position.as_deref(), m.fraction).0;
        }
        self.bookmarks.sort_by_key(|(p, _)| *p);
        for e in &mut self.pins {
            e.page = l.page_of(e.bookmark.position.as_deref(), e.bookmark.fraction).0;
        }
        // Its page number may have changed, and so may its drawing if it is text.
        self.open_item = None;
    }

    pub(super) fn thumbnail_px(&self) -> (u32, u32) {
        (self.px(THUMBNAIL.0), self.px(THUMBNAIL.1))
    }

    pub(super) fn thumbnail_file(&self, m: &Bookmark) -> PathBuf {
        let book = self.books.get(self.opened).map(|l| l.path.as_str()).unwrap_or_default();
        let name = format!("{book}#{}#{}", m.position.as_deref().unwrap_or_default(), m.fraction);
        covers::file_path(&self.directories.data.join("pins"), &(name, self.thumbnail_px()))
    }

    /// Fills the menu strip. Thumbnails come from the disk: drawing a map takes the Kobo too long.
    pub(super) fn show_pins(&mut self) {
        let size = self.thumbnail_px();
        for i in 0..self.pins.len() {
            if self.pins[i].thumbnail.size().width > 0 {
                continue;
            }
            let f = self.thumbnail_file(&self.pins[i].bookmark);
            let image = covers::load(&f, size).unwrap_or_else(|| {
                let Some(l) = &mut self.reading else { return Default::default() };
                let mut grey = l.thumbnail(self.pins[i].page, size);
                covers::dither(&mut grey, size.0 as usize);
                let written =
                    std::fs::create_dir_all(f.parent().unwrap_or(&f)).and_then(|()| std::fs::write(&f, &grey));
                if let Err(e) = written {
                    eprintln!("Thumbnail not kept: {e}");
                }
                grey_image(&grey, size.0, size.1)
            });
            self.pins[i].thumbnail = image;
        }
        let Some(l) = &self.reading else { return };
        let list: Vec<_> = self
            .pins
            .iter()
            .enumerate()
            .map(|(i, e)| ShownPin {
                id: i as i32,
                name: pin_label(l, e.page, &e.bookmark).into(),
                page: e.page as i32 + 1,
                thumbnail: e.thumbnail.clone(),
            })
            .collect();
        self.ui.set_can_pin(list.len() < PINS && self.pins.iter().all(|e| e.page != l.page));
        self.ui.set_pins(ModelRc::new(VecModel::from(list)));
    }

    pub(super) fn add_pin(&mut self) {
        let Some(l) = &mut self.reading else { return };
        if self.pins.len() >= PINS || self.pins.iter().any(|e| e.page == l.page) {
            return;
        }
        let bookmark =
            Bookmark { position: l.position(), fraction: l.fraction(), text: l.first_words(), quarter_turns: 0 };
        self.pins.push(Pin { page: l.page, ..Pin::new(&bookmark) });
        self.save_pins();
    }

    pub(super) fn save_pins(&mut self) {
        self.show_pins();
        if let Some(book) = self.books.get(self.opened) {
            self.state.add_pin(&book.path, self.pins.iter().map(|e| e.bookmark.clone()).collect());
        }
    }

    pub(super) fn view_pin(&mut self, i: usize) {
        let Some(Pin { page, bookmark, .. }) = self.pins.get(i) else { return };
        let (page, bookmark) = (*page, bookmark.clone());
        if self.open_item.as_ref().is_none_or(|o| o.bookmark != bookmark) {
            // Frees the old one before reading the new one: two large maps would be heavy.
            self.open_item = None;
            let Some(l) = &mut self.reading else { return };
            if l.image_of(page).is_some_and(|(l, h)| l * h > LARGE_IMAGE) {
                self.announce(&localized!("Opening the pinned page…", "J’ouvre la page épinglée…"));
                self.cause = Cause::Detail;
                self.draw();
                self.announce("");
            }
            let Some(l) = &mut self.reading else { return };
            self.ui.set_pin_name(pin_label(l, page, &bookmark).into());
            self.ui.set_pin_page(page as i32 + 1);
            let quarter_turns = bookmark.quarter_turns;
            self.open_item =
                Some(OpenItem { page, bookmark, magnifier: Magnifier::new(l.drawing(page), quarter_turns) });
        }
        self.ui.set_pinned(true);
        self.ui.set_panel(Panel::Pin);
        self.change_magnifier(|_, _| {});
    }

    /// The map will reopen this way round, even on another day.
    pub(super) fn save_rotation(&mut self) {
        let Some(OpenItem { bookmark, magnifier, .. }) = &mut self.open_item else { return };
        let pin = self.pins.iter_mut().find(|e| e.bookmark == *bookmark);
        bookmark.quarter_turns = magnifier.quarter_turns;
        if let Some(e) = pin {
            e.bookmark.quarter_turns = magnifier.quarter_turns;
            self.save_pins();
        }
    }

    pub(super) fn toggle_pin(&mut self) {
        let Some(OpenItem { page, bookmark, .. }) = &self.open_item else { return };
        let before = self.pins.len();
        // The thumbnail stays on disk: pinning again finds it.
        self.pins.retain(|e| e.bookmark != *bookmark);
        let reset_view = self.pins.len() == before;
        if reset_view {
            self.pins.push(Pin { page: *page, ..Pin::new(bookmark) });
        }
        self.ui.set_pinned(reset_view);
        self.save_pins();
    }

    /// Changes the view of the pinned page, then redraws it at the size of its frame.
    pub(super) fn change_magnifier(&mut self, change: impl FnOnce(&mut Magnifier, (u32, u32))) {
        let (l, h) = self.device.size();
        let comic = self.comic.is_some();
        let frame =
            if comic { (l, h - self.px(VIEW_BAR)) } else { (l - self.px(AROUND_PIN.0), h - self.px(AROUND_PIN.1)) };
        let magnifier = match &mut self.comic {
            Some(b) => b.magnifier.as_mut(),
            None => self.open_item.as_mut().map(|o| &mut o.magnifier),
        };
        let Some(magnifier) = magnifier else { return };
        change(magnifier, frame);
        // A comic page that is no longer enlarged becomes the page again.
        if comic && magnifier.zoom < 1.05 {
            self.show(Panel::NoOne);
            return;
        }
        let start = Instant::now();
        let mut grey = magnifier.give_back(frame);
        covers::dither(&mut grey, frame.0 as usize);
        println!("Enlarged view drawn in {} ms.", start.elapsed().as_millis());
        let zoom = (magnifier.zoom * 10.).round() / 10.;
        self.ui.set_pin_zoom(format!("{} ×", decimal(zoom.to_string())).into());
        self.ui.set_pin_image(grey_image(&grey, frame.0, frame.1));
        self.cause = Cause::Screen;
    }

    pub(super) fn add_bookmark(&mut self) {
        let Some(l) = &mut self.reading else { return };
        let page = l.page;
        let before = self.bookmarks.len();
        self.bookmarks.retain(|(p, _)| *p != page);
        if self.bookmarks.len() == before {
            let m =
                Bookmark { position: l.position(), fraction: l.fraction(), text: l.first_words(), quarter_turns: 0 };
            self.bookmarks.push((page, m));
            self.bookmarks.sort_by_key(|(p, _)| *p);
        }
        self.save_bookmarks();
    }

    pub(super) fn save_bookmarks(&mut self) {
        self.show_bookmark();
        if let Some(book) = self.books.get(self.opened) {
            self.state.add_bookmark(&book.path, self.bookmarks.iter().map(|(_, m)| m.clone()).collect());
        }
    }

    pub(super) fn show_bookmark(&self) {
        let page = self.reading.as_ref().map(|l| l.page);
        self.ui.set_bookmarked(self.bookmarks.iter().any(|(p, _)| Some(*p) == page));
    }

    /// Lines per page of the table of contents, depending on the tab. The heights are those of `ui/kolib.slint`.
    pub(super) fn toc_lines(&self) -> usize {
        let h = self.device.size().1 as f32 / self.view_window.scale_factor();
        let line = if self.ui.get_bookmarked_pages() { 88. } else { 70. };
        (((h - 136. - 58.) / line) as usize).max(1)
    }

    /// Shows the chosen tab: chapters from where one is reading, bookmarked pages from the first.
    pub(super) fn open_toc(&mut self) {
        let current = self.reading.as_ref().and_then(|l| l.chapter()).unwrap_or(0);
        self.toc_page = if self.ui.get_bookmarked_pages() { 0 } else { current / self.toc_lines() };
        self.fill_toc();
    }

    pub(super) fn fill_toc(&mut self) {
        let Some(l) = &self.reading else { return };
        let per_page = self.toc_lines();
        let bookmarked_pages = self.ui.get_bookmarked_pages();
        let total = if bookmarked_pages { self.bookmarks.len() } else { l.chapters.len() };
        let pages = total.div_ceil(per_page).max(1);
        self.toc_page = self.toc_page.min(pages - 1);
        self.ui.set_toc_page(self.toc_page as i32);
        self.ui.set_toc_pages(pages as i32);
        if bookmarked_pages {
            let visible = self.bookmarks.iter().enumerate().skip(self.toc_page * per_page).take(per_page);
            let list: Vec<_> = visible
                .map(|(i, (page, m))| ShownBookmark {
                    id: i as i32,
                    text: if m.text.is_empty() {
                        localized!("Page without text", "Page sans texte").into()
                    } else {
                        m.text.as_str().into()
                    },
                    chapter: l.chapter_of(*page).map(|c| l.chapters[c].title.as_str()).unwrap_or_default().into(),
                    page: *page as i32 + 1,
                })
                .collect();
            self.ui.set_bookmarks(ModelRc::new(VecModel::from(list)));
            return;
        }
        let current = l.chapter();
        let visible = l.chapters.iter().enumerate().skip(self.toc_page * per_page).take(per_page);
        let list: Vec<_> = visible
            .map(|(i, c)| Chapter {
                id: i as i32,
                number_label: c.number_label().0.into(),
                title: c.number_label().1.into(),
                depth: c.depth,
                page: c.page as i32 + 1,
                current: Some(i) == current,
            })
            .collect();
        // Over the whole book: the column must not come and go from one page of the table of contents to the next.
        self.ui.set_numbered(l.chapters.iter().any(|c| !c.number_label().0.is_empty()));
        self.ui.set_toc(ModelRc::new(VecModel::from(list)));
    }
}

impl Pin {
    /// Its page and thumbnail are still to be found.
    pub(super) fn new(bookmark: &Bookmark) -> Self {
        Pin { page: 0, bookmark: bookmark.clone(), thumbnail: Default::default() }
    }
}

/// The chapter names a map or a list of characters well; before the first one, there is none.
fn pin_label(l: &Reading, page: usize, m: &Bookmark) -> String {
    match l.chapter_of(page) {
        Some(c) => l.chapters[c].title.clone(),
        None if m.text.is_empty() => localized!("Picture", "Image"),
        None => m.text.clone(),
    }
}
