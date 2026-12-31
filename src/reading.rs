//! A book open in crengine-ng, which lays it out and draws it. See `engine/bridge.cpp`.

use crate::fonts::FontFace;
use crate::magnifier::Drawing;
use crate::text::TextSettings;
use crate::text_search::{Paragraph, TextSearch};
use std::ffi::{CString, c_char, c_void};
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::ptr::NonNull;
use std::sync::OnceLock;
use std::time::Instant;

/// Space given to books already laid out, out of the Kobo's 8 GB.
const CACHE: i64 = 64 << 20;
/// Pixels kept at most for the image of a pinned page, one byte each: enough for four times the screen width.
const PIXELS_IMAGE: usize = 24_000_000;
/// Below this, an image is a mere ornament.
const IMAGE_SIDE: usize = 300;

/// Crengine reads these files from disk: they travel inside the program and are written when the first book opens.
const FILES: [(&str, &[u8]); 9] = [
    ("Literata.ttf", include_bytes!("../fonts/Literata.ttf")),
    ("Figtree-Regular.ttf", include_bytes!("../fonts/Figtree-Regular.ttf")),
    ("Figtree-Bold.ttf", include_bytes!("../fonts/Figtree-Bold.ttf")),
    ("Bioterata.ttf", include_bytes!("../fonts/Bioterata.ttf")),
    ("OpenDyslexic-Regular.otf", include_bytes!("../fonts/OpenDyslexic-Regular.otf")),
    ("OpenDyslexic-Bold.otf", include_bytes!("../fonts/OpenDyslexic-Bold.otf")),
    ("hyphenation/hyph-fr.pattern", include_bytes!(concat!(env!("ENGINE"), "/share/crengine-ng/hyph/hyph-fr.pattern"))),
    (
        "hyphenation/hyph-en-us.pattern",
        include_bytes!(concat!(env!("ENGINE"), "/share/crengine-ng/hyph/hyph-en-us.pattern")),
    ),
    (
        "hyphenation/hyph-en-gb.pattern",
        include_bytes!(concat!(env!("ENGINE"), "/share/crengine-ng/hyph/hyph-en-gb.pattern")),
    ),
];
const STYLE: &str = include_str!(concat!(env!("ENGINE"), "/share/crengine-ng/epub.css"));

#[repr(C)]
pub struct Settings {
    pub width: i32,
    pub height: i32,
    pub side_margin: i32,
    pub top_margin: i32,
    pub bottom_margin: i32,
    pub body: i32,
    pub line_spacing: i32,
    pub justified: i32,
    pub advanced: i32,
}

type YieldText = extern "C" fn(*mut c_void, i32, bool, *const c_char, i32);

unsafe extern "C" {
    fn engine_prepare(font_face: *const c_char, hyphenation: *const c_char) -> bool;
    fn engine_add_font(file_path: *const c_char);
    fn engine_font_info(file_path: *const c_char, output: *mut u8, place: i32, advanced: *mut bool) -> i32;
    fn engine_texts(v: *mut c_void, yield_text: YieldText, a: *mut c_void);
    fn engine_page_of(v: *mut c_void, piece: i32, sign: i32) -> i32;
    fn engine_frames(v: *mut c_void, page: i32, words: *const i32, frames_of: *mut i32, place: i32) -> i32;
    fn engine_reload_cache(cache: *const c_char, place: i64);
    fn engine_open(
        book: *const c_char,
        css: *const c_char,
        font_face: *const c_char,
        r: *const Settings,
    ) -> *mut c_void;
    fn engine_pages(v: *mut c_void) -> i32;
    fn engine_draw(v: *mut c_void, page: i32, grey: *mut u8, width: i32, height: i32) -> bool;
    fn engine_image_size(v: *mut c_void, page: i32, width: *mut i32, height: *mut i32) -> bool;
    fn engine_image(v: *mut c_void, page: i32, step: i32, grey: *mut u8) -> bool;
    fn engine_position(v: *mut c_void, page: i32, output: *mut u8, place: i32) -> i32;
    fn engine_page(v: *mut c_void, position: *const c_char) -> i32;
    fn engine_text(v: *mut c_void, page: i32, output: *mut u8, place: i32) -> i32;
    fn engine_text_look(v: *mut c_void, page: i32, body: *mut i32, line: *mut i32);
    fn engine_chapter(
        v: *mut c_void,
        number_label: i32,
        output: *mut u8,
        place: i32,
        depth: *mut i32,
        page: *mut i32,
    ) -> i32;
    fn engine_preview(
        document: *const c_char,
        css: *const c_char,
        font_face: *const c_char,
        r: *const Settings,
        grey: *mut u8,
    ) -> bool;
    fn engine_close(v: *mut c_void);
}

fn c_text(o: &[u8]) -> io::Result<CString> {
    CString::new(o).map_err(io::Error::other)
}

fn c_path(p: &Path) -> io::Result<CString> {
    c_text(p.as_os_str().as_bytes())
}

/// Only once per program: crengine keeps its fonts and hyphenation in global variables.
fn prepare(directory: &Path) -> io::Result<()> {
    static DONE: OnceLock<bool> = OnceLock::new();
    for (name, contents) in FILES {
        let p = directory.join(name);
        if p.metadata().is_ok_and(|m| m.len() == contents.len() as u64) {
            continue;
        }
        std::fs::create_dir_all(p.parent().expect("a file inside a directory"))?;
        std::fs::write(p, contents)?;
    }
    let cache = directory.join("cache");
    std::fs::create_dir_all(&cache)?;
    let (font_face, hyphenation, cache) = (
        c_path(&directory.join(FILES[0].0))?,
        c_text(&[directory.join("hyphenation").as_os_str().as_bytes(), b"/"].concat())?,
        c_path(&cache)?,
    );
    // The trailing slash matters: without it, crengine ignores the directory and silently guesses where to split words.
    // SAFETY: strings valid for the duration of the call, which `OnceLock` only lets happen once.
    let good = *DONE.get_or_init(|| unsafe { engine_prepare(font_face.as_ptr(), hyphenation.as_ptr()) });
    // SAFETY: no book is open during the call: `App` closes the previous one first.
    unsafe { engine_reload_cache(cache.as_ptr(), CACHE) };
    if good { Ok(()) } else { Err(io::Error::other("the font or the hyphenation rules do not open")) }
}

/// Name of a font and whether it is advanced, see `FontFace`. None if the engine could not use it.
pub fn font_info(file_path: &Path) -> Option<(String, bool)> {
    let f = c_path(file_path).ok()?;
    let mut advanced = false;
    // SAFETY: writes at most the announced length of the buffer, and a boolean.
    let name = rendered_text(256, |o, place| unsafe { engine_font_info(f.as_ptr(), o, place, &mut advanced) });
    (!name.is_empty()).then_some((name, advanced))
}

/// Makes the font available. Its files may have been removed from the Kobo: Literata then replaces it.
fn enable(font_face: &FontFace, directory: &Path) -> io::Result<FontFace> {
    let files: Vec<_> = font_face.files.iter().map(|f| directory.join(f)).filter(|f| f.is_file()).collect();
    if files.is_empty() {
        eprintln!("Font not found: {}", font_face.name);
        return Ok(FontFace::default());
    }
    for f in &files {
        let f = c_path(f)?;
        // SAFETY: string valid for the duration of the call.
        unsafe { engine_add_font(f.as_ptr()) };
    }
    Ok(FontFace { files, ..font_face.clone() })
}

extern "C" fn receive_text(a: *mut c_void, piece: i32, new: bool, t: *const c_char, n: i32) {
    // SAFETY: `a` is the vector `Reading::text_search` lends for the duration of the call, `t` has `n` bytes.
    let (all_of, t) =
        unsafe { (&mut *a.cast::<Vec<Paragraph>>(), std::slice::from_raw_parts(t.cast::<u8>(), n.max(0) as usize)) };
    if new || all_of.is_empty() {
        all_of.push(Paragraph::default());
    }
    if let Some(p) = all_of.last_mut() {
        p.add(piece, &String::from_utf8_lossy(t));
    }
}

fn settings(size: (u32, u32), scale: f32, t: &TextSettings, font_face: &FontFace) -> Settings {
    let px = |u: f32| (u * scale).round() as i32;
    Settings {
        width: size.0 as i32,
        height: size.1 as i32,
        side_margin: px(t.side()),
        // Room for the lines around the page, and the bar at the bottom. Kept even without them: changing them needs no new layout.
        top_margin: px(52.),
        bottom_margin: px(48.),
        body: px(t.size as f32),
        line_spacing: t.percentage(),
        justified: t.justified as i32,
        advanced: font_face.advanced as i32,
    }
}

fn draw_document(document: &Path, style: &str, font_face: &FontFace, r: &Settings) -> io::Result<Vec<u8>> {
    let (d, css, font_face) = (c_path(document)?, c_text(style.as_bytes())?, c_text(font_face.name.as_bytes())?);
    let size = (r.width * r.height) as usize;
    let mut grey = vec![255; size + 1];
    // SAFETY: strings valid for the duration of the call, buffer of the announced size plus its guard byte.
    if !unsafe { engine_preview(d.as_ptr(), css.as_ptr(), font_face.as_ptr(), r, grey.as_mut_ptr()) } {
        return Err(io::Error::other("preview refused by crengine"));
    }
    grey.truncate(size);
    Ok(grey)
}

fn style(t: &TextSettings, font_face: &FontFace) -> String {
    // The style sheet is part of the layout fingerprint: without this change, crengine would keep the old one.
    let s = if t.justified { STYLE.into() } else { STYLE.replacen("text-align: justify", "text-align: left", 1) };
    // Likewise if a font file is replaced with another.
    let bytes: u64 = font_face.files.iter().filter_map(|f| f.metadata().ok()).map(|m| m.len()).sum();
    format!("{s}\n/* {} {bytes} */\n", font_face.name)
}

/// `f` fills a buffer and returns the length written.
fn rendered_text(place: usize, f: impl FnOnce(*mut u8, i32) -> i32) -> String {
    let mut o = vec![0u8; place];
    let n = f(o.as_mut_ptr(), place as i32);
    o.truncate(n.max(0) as usize);
    String::from_utf8_lossy(&o).trim().to_owned()
}

/// The start of a page, for the settings preview.
#[derive(Default)]
pub struct Excerpt {
    pub paragraphs: Vec<String>,
    /// The book's style for this text, relative to the chosen size.
    style: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Chapter {
    /// As the book writes it.
    pub title: String,
    /// 1 for a chapter, 2 for a part of a chapter...
    pub depth: i32,
    pub page: usize,
}

impl Chapter {
    /// Splits "5. Dragonnier" or "IV – Le départ" into number and title. Empty number if the title has none.
    pub fn number_label(&self) -> (&str, &str) {
        let end = self.title.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(0);
        let (n, following) = self.title.split_at(end);
        let digits = n.len() <= 3 && n.chars().all(|c| c.is_ascii_digit());
        let roman = n.len() <= 7 && n.chars().all(|c| "IVXLC".contains(c));
        let title = following.trim_start().trim_start_matches(['.', ':', ')', '-', '–', '—']);
        // Without a sign between the two, "3 hommes et un bébé" would lose its start.
        if n.is_empty()
            || !(digits || roman)
            || title == following.trim_start()
            || !title.starts_with(char::is_whitespace)
        {
            return ("", &self.title);
        }
        match title.trim_start() {
            "" => ("", &self.title),
            t => (n, t),
        }
    }
}

/// The pointer prevents sending an open book to another thread, which crengine does not support.
pub struct Reading {
    view: NonNull<c_void>,
    size: (u32, u32),
    scale: f32,
    pub text: TextSettings,
    pub page: usize,
    pub pages: usize,
    pub chapters: Vec<Chapter>,
    /// Position asked for, and the page it is on. Keeping it avoids drifting back a little with each new layout.
    anchor: Option<(usize, String)>,
}

impl Reading {
    /// `scale`: pixels per mockup unit.
    pub fn open(book: &Path, directory: &Path, size: (u32, u32), scale: f32, text: TextSettings) -> io::Result<Self> {
        let start = Instant::now();
        prepare(directory)?;
        let p = enable(&text.font_face, directory)?;
        let r = settings(size, scale, &text, &p);
        let (l, css, font_face) = (c_path(book)?, c_text(style(&text, &p).as_bytes())?, c_text(p.name.as_bytes())?);
        // SAFETY: strings and settings valid for the duration of the call, crengine copies them.
        let view = unsafe { engine_open(l.as_ptr(), css.as_ptr(), font_face.as_ptr(), &r) };
        let view = NonNull::new(view).ok_or_else(|| io::Error::other("crengine refuses this book"))?;
        // SAFETY: `view` has just been created and is only closed by `Drop`.
        let pages = unsafe { engine_pages(view.as_ptr()) }.max(0) as usize;
        println!("Book opened in {} ms, {pages} pages.", start.elapsed().as_millis());
        let mut reading = Reading { view, size, scale, text, page: 0, pages, chapters: vec![], anchor: None };
        reading.chapters = reading.toc();
        Ok(reading)
    }

    /// Changes page. False at the start or end of the book.
    pub fn turn_page(&mut self, n: isize) -> bool {
        match self.page.checked_add_signed(n) {
            Some(p) if p < self.pages => {
                self.page = p;
                true
            }
            _ => false,
        }
    }

    fn toc(&mut self) -> Vec<Chapter> {
        let mut all_of = vec![];
        loop {
            let (mut depth, mut page, mut n) = (0, 0, 0);
            let title = rendered_text(1024, |o, place| {
                // SAFETY: writes at most the announced length, and two integers.
                n = unsafe { engine_chapter(self.view.as_ptr(), all_of.len() as i32, o, place, &mut depth, &mut page) };
                n
            });
            if n < 0 {
                return all_of;
            }
            let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
            let title = if title.is_empty() { "Sans titre".into() } else { title };
            all_of.push(Chapter { title, depth, page: page.max(0) as usize });
        }
    }

    /// The chapter of the current page.
    pub fn chapter(&self) -> Option<usize> {
        self.chapter_of(self.page)
    }

    pub fn chapter_of(&self, page: usize) -> Option<usize> {
        self.chapters.iter().rposition(|c| c.page <= page)
    }

    /// Index of the page within its chapter, from 1, and length of the chapter.
    pub fn place_in_chapter(&self) -> (usize, usize) {
        let start = self.chapter().map_or(0, |i| self.chapters[i].page);
        (self.page - start + 1, self.chapter_page(1).unwrap_or(self.pages) - start)
    }

    /// Start of the next chapter (1), or of the current chapter then the previous one (-1).
    pub fn chapter_page(&self, direction: i32) -> Option<usize> {
        let mut pages = self.chapters.iter().map(|c| c.page);
        if direction > 0 { pages.find(|p| *p > self.page) } else { pages.rfind(|p| *p < self.page) }
    }

    fn paragraphs(&mut self, page: usize) -> Vec<String> {
        // SAFETY: writes at most the announced length.
        let t = rendered_text(1 << 16, |o, place| unsafe { engine_text(self.view.as_ptr(), page as i32, o, place) });
        t.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect()
    }

    /// The first words of the page. Empty if it has no text.
    pub fn first_words(&mut self) -> String {
        let p = self.paragraphs(self.page);
        // A chapter title would say no more than the line below.
        let chosen = p.iter().find(|p| p.chars().count() > 40).or(p.first());
        chosen.map(|p| p.chars().take(100).collect()).unwrap_or_default()
    }

    pub fn excerpt(&mut self) -> Excerpt {
        let paragraphs = self.paragraphs(self.page);
        let (mut body, mut line) = (0, 0);
        // SAFETY: writes two integers.
        unsafe { engine_text_look(self.view.as_ptr(), self.page as i32, &mut body, &mut line) };
        let mut style = String::new();
        if body > 0 {
            style += &format!("font-size: {:.2}em;", body as f32 / (self.text.size as f32 * self.scale));
            if line > 0 {
                style += &format!("line-height: {:.2};", line as f32 / body as f32);
            }
        }
        Excerpt { paragraphs, style }
    }

    /// This excerpt with other settings, without laying out the book again. One byte per pixel.
    pub fn preview(&self, excerpt: &Excerpt, directory: &Path, t: &TextSettings, height: u32) -> io::Result<Vec<u8>> {
        let body: String = excerpt
            .paragraphs
            .iter()
            .map(|p| p.replace('&', "&amp;").replace('<', "&lt;"))
            .map(|p| format!("<p style=\"text-indent: 1.2em; margin: 0; {}\">{p}</p>", excerpt.style))
            .collect();
        let document = directory.join("preview.html");
        let head = "<html><head><meta charset=\"utf-8\"/></head>";
        std::fs::write(&document, format!("{head}<body>{body}</body></html>"))?;
        let p = enable(&t.font_face, directory)?;
        let r = Settings {
            height: height as i32,
            top_margin: (20. * self.scale) as i32,
            bottom_margin: 0,
            ..settings(self.size, self.scale, t, &p)
        };
        draw_document(&document, &style(t, &p), &p, &r)
    }

    /// The name of a font, written with it and vertically centred.
    pub fn font_name(
        &self,
        font_face: &FontFace,
        directory: &Path,
        body: f32,
        (l, h): (u32, u32),
    ) -> io::Result<Vec<u8>> {
        let p = enable(font_face, directory)?;
        let document = directory.join("name.html");
        let name = font_face.name.replace('&', "&amp;").replace('<', "&lt;");
        let head = "<html><head><meta charset=\"utf-8\"/></head>";
        std::fs::write(
            &document,
            format!("{head}<body><p style=\"margin: 0; text-indent: 0\">{name}</p></body></html>"),
        )?;
        let t = TextSettings { justified: false, ..self.text.clone() };
        let r = Settings {
            width: l as i32,
            // Twice too tall: some fonts reserve a lot of room above the letters.
            height: 2 * h as i32,
            side_margin: 0,
            top_margin: 0,
            bottom_margin: 0,
            body: (body * self.scale) as i32,
            line_spacing: 100,
            ..settings(self.size, self.scale, &t, &p)
        };
        let grey = draw_document(&document, &style(&t, &p), &p, &r)?;
        let (l, h) = (l as usize, h as usize);
        let ink = |y: &usize| grey[y * l..(y + 1) * l].iter().any(|g| *g < 128);
        let (top, bottom) = ((0..2 * h).find(ink).unwrap_or(0), (0..2 * h).rfind(ink).unwrap_or(0));
        let mut middle = vec![255; l * h];
        for y in 0..h {
            // The line of the original image, its ink brought back to the middle.
            if let Some(de) = (y + (top + bottom) / 2).checked_sub(h / 2).filter(|de| *de < 2 * h) {
                middle[y * l..(y + 1) * l].copy_from_slice(&grey[de * l..(de + 1) * l]);
            }
        }
        Ok(middle)
    }

    /// All the text of the book, to search in.
    pub fn text_search(&mut self) -> TextSearch {
        let start = Instant::now();
        let mut all_of: Vec<Paragraph> = vec![];
        // SAFETY: `receive_text` receives this vector, and is not called afterwards.
        unsafe { engine_texts(self.view.as_ptr(), receive_text, (&raw mut all_of).cast()) };
        let f = TextSearch::new(all_of);
        println!("Book text read in {} ms.", start.elapsed().as_millis());
        f
    }

    /// Page where a match starts, as given by `TextSearch::places`.
    pub fn match_page(&self, places: [i32; 4]) -> usize {
        // SAFETY: the engine ignores an unknown piece number.
        unsafe { engine_page_of(self.view.as_ptr(), places[0], places[1]) }.max(0) as usize
    }

    /// The current page, with this match in white on black.
    pub fn draw_match(&mut self, places: [i32; 4]) -> Vec<u8> {
        const LINES: usize = 16;
        let mut grey = self.draw();
        let mut frames_of = [0; 4 * LINES];
        // SAFETY: four integers read, and four written per announced line.
        let n = unsafe {
            engine_frames(self.view.as_ptr(), self.page as i32, places.as_ptr(), frames_of.as_mut_ptr(), LINES as i32)
        };
        let (l, h) = (self.size.0 as i32, self.size.1 as i32);
        // To the right, the next letter may be touching: "mon" in "monde".
        let margin = (1.5 * self.scale) as i32;
        for c in frames_of[..4 * n as usize].chunks(4) {
            for y in c[1].clamp(0, h)..c[3].clamp(0, h) {
                let line = (y * l) as usize;
                let (a, b) = ((c[0] - margin).clamp(0, l) as usize, c[2].clamp(0, l) as usize);
                grey[line + a..line + b.max(a)].iter_mut().for_each(|g| *g = 255 - *g);
            }
        }
        grey
    }

    /// From 0 to 1.
    pub fn fraction(&self) -> f32 {
        if self.pages < 2 { 0. } else { self.page as f32 / (self.pages - 1) as f32 }
    }

    pub fn last_one(&self) -> bool {
        self.page + 1 >= self.pages
    }

    /// Where the current page stands in the text, to come back to it even if the layout changes.
    pub fn position(&mut self) -> Option<String> {
        if let Some((page, r)) = &self.anchor
            && *page == self.page
        {
            return Some(r.clone());
        }
        // SAFETY: writes at most the announced length of the buffer.
        let r =
            rendered_text(1024, |o, place| unsafe { engine_position(self.view.as_ptr(), self.page as i32, o, place) });
        Some(r).filter(|s| !s.is_empty())
    }

    /// Page of the position, or failing that at the same proportion of the book, and whether the position was found.
    pub fn page_of(&self, position: Option<&str>, fraction: f32) -> (usize, bool) {
        let found = position.and_then(|r| CString::new(r).ok()).and_then(|r| {
            // SAFETY: string valid for the duration of the call.
            usize::try_from(unsafe { engine_page(self.view.as_ptr(), r.as_ptr()) }).ok()
        });
        let last = self.pages.saturating_sub(1);
        (found.unwrap_or((fraction * last as f32).round() as usize).min(last), found.is_some())
    }

    pub fn go_to(&mut self, position: Option<&str>, fraction: f32) {
        let (page, found) = self.page_of(position, fraction);
        self.page = page;
        self.anchor = position.filter(|_| found).map(|r| (page, r.to_owned()));
    }

    /// Size of the image of a page showing almost nothing else: a map, a plan.
    pub fn image_of(&mut self, page: usize) -> Option<(usize, usize)> {
        let (mut l, mut h) = (0, 0);
        // SAFETY: writes two integers.
        let found = unsafe { engine_image_size(self.view.as_ptr(), page as i32, &mut l, &mut h) };
        let size = (l.max(0) as usize, h.max(0) as usize);
        let letters: usize = self.paragraphs(page).iter().map(|p| p.chars().count()).sum();
        (found && size.0.min(size.1) >= IMAGE_SIDE && letters < 300).then_some(size)
    }

    /// What is looked at on a pinned page: its original image, finer than the screen, otherwise the page itself.
    pub fn drawing(&mut self, page: usize) -> Drawing {
        if let Some((l, h)) = self.image_of(page) {
            let start = Instant::now();
            let step = (1..).find(|p| (l / p) * (h / p) <= PIXELS_IMAGE).unwrap_or(1);
            let mut d = Drawing { grey: vec![255; (l / step) * (h / step)], l: l / step, h: h / step };
            // SAFETY: the buffer has the size of the image divided by `step`, which the engine computes the same way.
            if unsafe { engine_image(self.view.as_ptr(), page as i32, step as i32, d.grey.as_mut_ptr()) } {
                println!("Image of {l} by {h} read in {} ms.", start.elapsed().as_millis());
                return d;
            }
            eprintln!("Unreadable image on page {}.", page + 1);
        }
        let (l, h) = (self.size.0 as usize, self.size.1 as usize);
        Drawing { grey: self.draw_page(page), l, h }.crop()
    }

    /// A tiny version of a page, in full.
    pub fn thumbnail(&mut self, page: usize, frame: (u32, u32)) -> Vec<u8> {
        let (l, h) = (self.size.0 as usize, self.size.1 as usize);
        Drawing { grey: self.draw_page(page), l, h }.shrink(frame)
    }

    /// The current page, one byte per pixel: 0 black, 255 white.
    pub fn draw(&mut self) -> Vec<u8> {
        self.draw_page(self.page)
    }

    fn draw_page(&mut self, page: usize) -> Vec<u8> {
        let start = Instant::now();
        let (l, h) = self.size;
        // One more byte: crengine marks the end of its images with a guard byte.
        let mut grey = vec![255; (l * h) as usize + 1];
        // SAFETY: the buffer has the announced size, and the view lives as long as `self`.
        if !unsafe { engine_draw(self.view.as_ptr(), page as i32, grey.as_mut_ptr(), l as i32, h as i32) } {
            eprintln!("Cannot draw page {}.", page + 1);
        }
        grey.truncate((l * h) as usize);
        println!("Page {} drawn in {} ms.", page + 1, start.elapsed().as_millis());
        grey
    }
}

impl Drop for Reading {
    fn drop(&mut self) {
        // SAFETY: created by `engine_open`, closed only here.
        unsafe { engine_close(self.view.as_ptr()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chapter_number() {
        for (title, expected) in [
            ("5. Dragonnier et Ra’zac", ("5", "Dragonnier et Ra’zac")),
            ("IV – Le départ", ("IV", "Le départ")),
            ("12 : La fin", ("12", "La fin")),
            ("3 hommes et un bébé", ("", "3 hommes et un bébé")),
            ("1984 - Orwell", ("", "1984 - Orwell")),
            ("Civil. Un mot", ("", "Civil. Un mot")),
            ("Chapitre 5", ("", "Chapitre 5")),
            ("L’enfance", ("", "L’enfance")),
            ("XII", ("", "XII")),
            ("7.", ("", "7.")),
            ("7-9 mai", ("", "7-9 mai")),
            ("Épilogue", ("", "Épilogue")),
        ] {
            let c = Chapter { title: title.into(), depth: 1, page: 0 };
            assert_eq!(c.number_label(), expected);
        }
    }
}
