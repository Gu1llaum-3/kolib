//! Chooses what to refresh and how. The only place where speed, traces and flashes are balanced.

use slint::platform::software_renderer::{PremultipliedRgbaColor, TargetPixel};

/// A pixel of the screen: 0 black, 255 white.
#[repr(transparent)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grey(pub u8);

fn luminance(r: u8, g: u8, b: u8) -> u8 {
    ((r as u32 * 77 + g as u32 * 150 + b as u32 * 29) >> 8) as u8
}

impl TargetPixel for Grey {
    fn blend(&mut self, c: PremultipliedRgbaColor) {
        let rest = (255 - c.alpha as u32) * self.0 as u32 / 255;
        self.0 = (rest + luminance(c.red, c.green, c.blue) as u32).min(255) as u8;
    }

    fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Grey(luminance(r, g, b))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Zone {
    pub x: u32,
    pub y: u32,
    pub l: u32,
    pub h: u32,
}

impl Zone {
    pub fn area(&self) -> u32 {
        self.l * self.h
    }

    pub fn union(self, z: Zone) -> Zone {
        let (x, y) = (self.x.min(z.x), self.y.min(z.y));
        Zone { x, y, l: (self.x + self.l).max(z.x + z.l) - x, h: (self.y + self.h).max(z.y + z.h) - y }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Black and white, the fastest, leaves traces. For a button under the finger.
    Fast,
    /// Greys, without a flash. For menus and lists.
    Interface,
    /// For a page of text, without a flash and with few traces.
    Text,
    /// With a flash: clears every trace. For images and cleaning.
    Full,
}

/// What has just happened, hence what the screen must show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    /// The finger lands.
    Press,
    /// A small change in place: finger lifted, clock, cover ready.
    Detail,
    /// Another screen, or another page of a list.
    Screen,
    /// A page of a book.
    Page,
    /// Sleep, wake-up, cleaning requested or due.
    Everything,
}

/// Number of screen changes before a cleaning flash.
const BEFORE_CLEANING: u32 = 8;

#[derive(Default)]
pub struct Ink {
    since_cleaning: u32,
    pub updates: u32,
    pub flashes: u32,
}

impl Ink {
    pub fn choose(&mut self, zones: &[Zone], cause: Cause, l: u32, h: u32) -> Vec<(Zone, Mode)> {
        let Some(everything) = zones.iter().copied().reduce(Zone::union) else {
            return vec![];
        };
        let screen = Zone { x: 0, y: 0, l, h };
        let choice = match cause {
            Cause::Press => zones.iter().map(|z| (*z, Mode::Fast)).collect(),
            Cause::Detail => zones.iter().map(|z| (*z, Mode::Interface)).collect(),
            // Pages do not count: `App` decides when to clean them, following the chosen setting.
            Cause::Page => vec![(everything, Mode::Text)],
            Cause::Screen => {
                self.since_cleaning += 1;
                if self.since_cleaning >= BEFORE_CLEANING {
                    vec![(screen, Mode::Full)]
                } else {
                    // A single area: several updates side by side are seen one after the other.
                    vec![(everything, Mode::Interface)]
                }
            }
            Cause::Everything => vec![(screen, Mode::Full)],
        };
        for (_, m) in &choice {
            self.updates += 1;
            if *m == Mode::Full {
                self.flashes += 1;
                self.since_cleaning = 0;
            }
        }
        choice
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Zone = Zone { x: 10, y: 10, l: 20, h: 20 };
    const B: Zone = Zone { x: 100, y: 50, l: 10, h: 10 };

    #[test]
    fn a_press_only_touches_the_button() {
        let mut e = Ink::default();
        assert_eq!(e.choose(&[A], Cause::Press, 1080, 1440), vec![(A, Mode::Fast)]);
        assert_eq!(e.flashes, 0);
    }

    #[test]
    fn a_screen_goes_out_in_one_update() {
        let mut e = Ink::default();
        let expected = Zone { x: 10, y: 10, l: 100, h: 50 };
        assert_eq!(e.choose(&[A, B], Cause::Screen, 1080, 1440), vec![(expected, Mode::Interface)]);
    }

    #[test]
    fn cleans_regularly() {
        let mut e = Ink::default();
        for _ in 0..BEFORE_CLEANING * 2 {
            e.choose(&[A], Cause::Screen, 1080, 1440);
        }
        assert_eq!(e.flashes, 2);
    }

    #[test]
    fn pages_do_not_clean_by_themselves() {
        let mut e = Ink::default();
        for _ in 0..BEFORE_CLEANING * 2 {
            assert_eq!(e.choose(&[A], Cause::Page, 1080, 1440), vec![(A, Mode::Text)]);
        }
    }

    #[test]
    fn nothing_to_show() {
        assert!(Ink::default().choose(&[], Cause::Everything, 1080, 1440).is_empty());
    }
}
