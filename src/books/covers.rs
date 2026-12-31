//! Covers reduced once to their exact size, in 16 greys, then kept on disk.

use super::{Book, archive};
use slint::{Image, Rgb8Pixel, SharedPixelBuffer};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};

pub type Size = (u32, u32);
pub type SortKey = (String, Size);

struct Requested {
    sort_key: SortKey,
    source: PathBuf,
    name: String,
}

/// Prepares the covers in a separate thread: the screen never waits for an image.
pub struct Covers {
    directory: PathBuf,
    books: PathBuf,
    images: HashMap<SortKey, Image>,
    under_way: HashSet<SortKey>,
    /// Requested ahead of time: their arrival changes nothing on screen.
    ahead: HashSet<SortKey>,
    requests: Sender<Requested>,
    ready: Receiver<(SortKey, bool)>,
}

impl Covers {
    pub fn new(books: &Path, directory: PathBuf) -> Self {
        let (requests, pending) = channel::<Requested>();
        let (finished, ready) = channel();
        let _ = std::fs::create_dir_all(&directory);
        let cache = directory.clone();
        std::thread::spawn(move || {
            for d in pending {
                let r = prepare(&d.source, &d.name, d.sort_key.1)
                    .and_then(|o| Ok(std::fs::write(file_path(&cache, &d.sort_key), o)?));
                if let Err(e) = &r {
                    eprintln!("Unreadable cover: {} ({e})", d.sort_key.0);
                }
                if finished.send((d.sort_key, r.is_ok())).is_err() {
                    break;
                }
            }
        });
        Covers {
            directory,
            books: books.into(),
            images: HashMap::new(),
            under_way: HashSet::new(),
            ahead: HashSet::new(),
            requests,
            ready,
        }
    }

    /// The image, or an empty one if it is still being prepared.
    pub fn image(&mut self, l: &Book, size: Size) -> Image {
        let Some(name) = &l.cover else { return Image::default() };
        // The date in the key: a replaced book finds its new cover.
        let sort_key = (format!("{}@{}", l.path, l.added), size);
        self.ahead.remove(&sort_key);
        if let Some(i) = self.images.get(&sort_key) {
            return i.clone();
        }
        if let Some(i) = load(&file_path(&self.directory, &sort_key), size) {
            // Only a few screens are used often: start from scratch rather than keep everything.
            if self.images.len() > 60 {
                self.images.clear();
            }
            self.images.insert(sort_key, i.clone());
            return i;
        }
        if self.under_way.insert(sort_key.clone()) {
            let _ = self.requests.send(Requested { sort_key, source: self.books.join(&l.path), name: name.clone() });
        }
        Image::default()
    }

    /// Prepares an image that will probably be needed soon.
    pub fn prefetch(&mut self, l: &Book, size: Size) {
        let Some(name) = &l.cover else { return };
        let sort_key = (format!("{}@{}", l.path, l.added), size);
        if !self.images.contains_key(&sort_key)
            && !file_path(&self.directory, &sort_key).exists()
            && self.under_way.insert(sort_key.clone())
        {
            self.ahead.insert(sort_key.clone());
            let _ = self.requests.send(Requested { sort_key, source: self.books.join(&l.path), name: name.clone() });
        }
    }

    /// Like `image`, but waits: the sleep screen always shows a complete cover.
    pub fn wait_for_image(&mut self, l: &Book, size: Size) -> Image {
        for _ in 0..50 {
            let i = self.image(l, size);
            if i.size().width > 0 || self.nothing_under_way() {
                return i;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
            self.release();
        }
        Image::default()
    }

    pub fn nothing_under_way(&self) -> bool {
        self.under_way.is_empty()
    }

    /// True if new images are ready. A failed image is not requested again.
    pub fn release(&mut self) -> bool {
        let mut new_covers = false;
        while let Ok((sort_key, good)) = self.ready.try_recv() {
            self.under_way.remove(&sort_key);
            let expected = !self.ahead.remove(&sort_key);
            if good {
                new_covers |= expected;
            } else {
                self.images.insert(sort_key, Image::default());
            }
        }
        new_covers
    }
}

pub fn file_path(directory: &Path, (name, (l, h)): &SortKey) -> PathBuf {
    // FNV-1a: short, stable from one version to the next.
    let e = name.bytes().fold(0xcbf29ce484222325u64, |e, o| (e ^ o as u64).wrapping_mul(0x100000001b3));
    directory.join(format!("{e:016x}-{l}x{h}.grey"))
}

pub fn load(p: &Path, (l, h): Size) -> Option<Image> {
    let o = std::fs::read(p).ok().filter(|o| o.len() == (l * h) as usize)?;
    let mut t = SharedPixelBuffer::<Rgb8Pixel>::new(l, h);
    for (p, g) in t.make_mut_slice().iter_mut().zip(o) {
        *p = Rgb8Pixel::new(g, g, g);
    }
    Some(Image::from_rgb8(t))
}

fn prepare(source: &Path, name: &str, (l, h): Size) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let bytes = archive::read(source, name)?;
    let image = image::load_from_memory(&bytes)?.into_luma8();
    let small = image::DynamicImage::ImageLuma8(image).resize_to_fill(l, h, image::imageops::FilterType::Triangle);
    let mut o = small.into_luma8().into_raw();
    dither(&mut o, l as usize);
    Ok(o)
}

/// Floyd-Steinberg towards the screen's 16 greys, otherwise gradients show bands.
pub fn dither(o: &mut [u8], l: usize) {
    let mut errors = vec![0i32; o.len()];
    for i in 0..o.len() {
        let wanted = (o[i] as i32 + errors[i] / 16).clamp(0, 255);
        let rendered = (wanted + 8) / 17 * 17;
        o[i] = rendered as u8;
        let e = wanted - rendered;
        let x = i % l;
        for (dx, dy, fraction) in [(1i32, 0, 7), (-1, 1, 3), (0, 1, 5), (1, 1, 1)] {
            let nx = x as i32 + dx;
            let j = i as i32 + dx + dy * l as i32;
            if nx >= 0 && nx < l as i32 && (j as usize) < o.len() {
                errors[j as usize] += e * fraction;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sixteen_greys_and_same_lightness() {
        let mut o = vec![100u8; 64 * 64];
        dither(&mut o, 64);
        assert!(o.iter().all(|g| g % 17 == 0));
        let average = o.iter().map(|g| *g as u32).sum::<u32>() / o.len() as u32;
        assert!((98..=102).contains(&average), "{average}");
    }
}
