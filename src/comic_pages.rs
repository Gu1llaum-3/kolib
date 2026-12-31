//! An open comic. The pages are prepared in a separate thread, neighbours included: turning must not wait.

use crate::books::{archive, covers};
use crate::magnifier::{Drawing, Magnifier};
use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Instant;

/// Memory allowed for opening an image: the reader has 512 MB in all.
const MEMORY: u64 = 160 * 1024 * 1024;

#[derive(Clone)]
struct ComicPage {
    drawing: Arc<Drawing>,
    /// Whole, at screen size, in 16 greys.
    view: Arc<Vec<u8>>,
}

pub struct Comic {
    names_fr: Arc<Vec<String>>,
    pub page: usize,
    /// Part of the page, once enlarged.
    pub magnifier: Option<Magnifier>,
    size: (u32, u32),
    ready: HashMap<usize, ComicPage>,
    under_way: HashSet<usize>,
    /// Read by the other thread, which thus skips the pages already gone by.
    current_page: Arc<AtomicUsize>,
    requests: Sender<usize>,
    arrived: Receiver<(usize, Option<ComicPage>)>,
}

impl Comic {
    pub fn open(path: &Path, size: (u32, u32)) -> Result<Self, Box<dyn Error>> {
        let names_fr = Arc::new(archive::comic_pages(path)?);
        if names_fr.is_empty() {
            return Err("aucune image".into());
        }
        let current_page = Arc::new(AtomicUsize::new(0));
        let (requests, pending) = channel();
        let (update, arrived) = channel();
        let (source, list, where_to) = (path.to_path_buf(), names_fr.clone(), current_page.clone());
        std::thread::spawn(move || {
            for i in pending {
                let useful = where_to.load(Ordering::Relaxed).abs_diff(i) <= 1;
                if update.send((i, useful.then(|| prepare(&source, &list[i], size)))).is_err() {
                    break;
                }
            }
        });
        Ok(Comic {
            names_fr,
            page: 0,
            magnifier: None,
            size,
            ready: HashMap::new(),
            under_way: HashSet::new(),
            current_page,
            requests,
            arrived,
        })
    }

    pub fn pages(&self) -> usize {
        self.names_fr.len()
    }

    pub fn last_one(&self) -> bool {
        self.page + 1 >= self.pages()
    }

    pub fn fraction(&self) -> f32 {
        if self.pages() < 2 { 0. } else { self.page as f32 / (self.pages() - 1) as f32 }
    }

    /// The file name: it holds if pages are added or removed.
    pub fn position(&self) -> String {
        self.names_fr[self.page].clone()
    }

    pub fn go_to(&mut self, position: Option<&str>, fraction: f32) {
        let found = position.and_then(|r| self.names_fr.iter().position(|n| n == r));
        let judged = (fraction.clamp(0., 1.) * (self.pages() - 1) as f32).round() as usize;
        self.page = found.unwrap_or(judged);
    }

    pub fn turn_page(&mut self, n: isize) -> bool {
        let wanted_page = self.page.checked_add_signed(n).filter(|p| *p < self.pages());
        self.page = wanted_page.unwrap_or(self.page);
        wanted_page.is_some()
    }

    /// The current page. Only waits if it could not be prepared ahead of time.
    pub fn view(&mut self) -> Arc<Vec<u8>> {
        self.comic_page().view
    }

    /// Enlarges around this point of the screen, which shows the whole page.
    pub fn enlarge(&mut self, (x, y): (f32, f32), zoom: f32) {
        let (l, h) = self.size;
        let mut magnifier = Magnifier::new(self.comic_page().drawing, 0);
        magnifier.swipe_only(l as f32 / 2. - x, h as f32 / 2. - y, self.size);
        magnifier.pinch_by(zoom);
        self.magnifier = Some(magnifier);
    }

    fn comic_page(&mut self) -> ComicPage {
        let here = self.page;
        self.current_page.store(here, Ordering::Relaxed);
        self.ready.retain(|i, _| i.abs_diff(here) <= 1);
        self.request(here);
        let comic_page = loop {
            if let Some(p) = self.ready.get(&here) {
                break p.clone();
            }
            let Ok((i, p)) = self.arrived.recv() else { break white_light(self.size) };
            self.under_way.remove(&i);
            match p {
                Some(p) if i.abs_diff(here) <= 1 => {
                    self.ready.insert(i, p);
                }
                // Skipped before one came back to it.
                _ => self.request(here),
            }
        };
        // The next one first: it is nearly always the one to come.
        self.request(here + 1);
        if here > 0 {
            self.request(here - 1);
        }
        comic_page
    }

    fn request(&mut self, i: usize) {
        if i < self.pages() && !self.ready.contains_key(&i) && self.under_way.insert(i) {
            let _ = self.requests.send(i);
        }
    }
}

fn white_light((l, h): (u32, u32)) -> ComicPage {
    let grey = vec![255; (l * h) as usize];
    ComicPage { view: Arc::new(grey.clone()), drawing: Arc::new(Drawing { grey, l: l as usize, h: h as usize }) }
}

/// A damaged image becomes a white page: the rest of the comic can still be read.
fn prepare(source: &Path, name: &str, size: (u32, u32)) -> ComicPage {
    let start = Instant::now();
    let drawing = match decoder(source, name) {
        Ok(d) => Arc::new(d),
        Err(e) => {
            eprintln!("Unreadable comic page: {name} ({e})");
            return white_light(size);
        }
    };
    let read_page = start.elapsed().as_millis();
    let mut view = drawing.shrink(size);
    covers::dither(&mut view, size.0 as usize);
    let total = start.elapsed().as_millis();
    println!("Comic page of {} by {}: read in {read_page} ms, ready in {total} ms.", drawing.l, drawing.h);
    ComicPage { drawing, view: Arc::new(view) }
}

fn decoder(source: &Path, name: &str) -> Result<Drawing, Box<dyn Error>> {
    let bytes = archive::read(source, name)?;
    let mut reader = image::ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(MEMORY);
    reader.limits(limits);
    let image = reader.decode()?.into_luma8();
    let (l, h) = (image.width() as usize, image.height() as usize);
    Ok(Drawing { grey: image.into_raw(), l, h })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn lighthouse() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("demo/books/Le Phare, tome 1.cbz")
    }

    #[test]
    fn turns_returns_and_finds_its_page() {
        let mut b = Comic::open(&lighthouse(), (540, 720)).unwrap();
        assert_eq!((b.pages(), b.page, b.last_one()), (3, 0, false));
        let first = b.view();
        assert!(first.iter().all(|g| g % 17 == 0) && first.iter().any(|g| *g < 100));
        assert!(!b.turn_page(-1) && b.turn_page(1));
        assert_ne!(b.view(), first);
        // Fast and far, without looking at the pages in between.
        assert!(b.turn_page(1) && b.last_one() && !b.turn_page(1));
        let position = b.position();
        b.view();
        assert!(b.turn_page(-2));
        assert_eq!(b.view(), first);
        b.go_to(Some(&position), 0.);
        assert_eq!(b.page, 2);
        b.go_to(Some("disparue.jpg"), 0.5);
        assert_eq!(b.page, 1);
    }

    #[test]
    fn enlarges_the_spot_tapped() {
        // Four quarters of different greys, in the screen's format.
        let grey = (0..400 * 400).map(|i| [0, 80, 160, 240][(i / 400 / 200) * 2 + i % 400 / 200]).collect();
        let mut b = Comic::open(&lighthouse(), (400, 400)).unwrap();
        b.ready.insert(0, ComicPage { drawing: Arc::new(Drawing { grey, l: 400, h: 400 }), view: Arc::default() });
        for (dot, wanted) in [((50., 50.), 0), ((350., 50.), 80), ((50., 350.), 160), ((350., 350.), 240)] {
            b.enlarge(dot, 2.);
            let o = b.magnifier.as_mut().unwrap().give_back((400, 400));
            assert_eq!([o[10 * 400 + 10], o[390 * 400 + 389]], [wanted, wanted]);
        }
    }

    #[test]
    fn rejects_what_is_not_a_comic() {
        assert!(Comic::open(Path::new("absente.cbz"), (540, 720)).is_err());
    }
}
