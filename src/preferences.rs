//! Settings that do not change the layout: what surrounds the page, how to turn it, sleep and language.

use crate::books::state;
use crate::language::Language;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::Duration;

/// Pages between two cleanings when the book has no chapters.
const NO_CHAPTER: u32 = 8;

/// A line above or below the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PageLine {
    Chapter,
    Book,
    Nothing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cleaning {
    Page,
    Chapter,
}

/// Thickness of frames and icons, except for the game grids.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outlines {
    Thin,
    Medium,
    Thick,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TurnPage {
    TapOrSwipe,
    Tap,
    SwipeOnly,
}

/// Time without any touch before Kolib falls asleep by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SleepDelay {
    Five,
    Ten,
    Thirty,
    Never,
}

impl SleepDelay {
    pub fn delay(self) -> Option<Duration> {
        let minutes = match self {
            SleepDelay::Five => 5,
            SleepDelay::Ten => 10,
            SleepDelay::Thirty => 30,
            SleepDelay::Never => return None,
        };
        Some(Duration::from_secs(minutes * 60))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub top: PageLine,
    pub bottom: PageLine,
    pub bar: bool,
    pub cleaning: Cleaning,
    pub outlines: Outlines,
    /// Index of the arrangement in `ui/kolib.slint`, from 0 to 3.
    pub zones: i32,
    pub turn_page: TurnPage,
    pub pinch: bool,
    pub swipe: bool,
    pub sleep_mode: SleepDelay,
    /// None until the person chooses one: Kolib then follows the device.
    pub language: Option<Language>,
}

impl Default for Preferences {
    fn default() -> Self {
        Preferences {
            top: PageLine::Chapter,
            bottom: PageLine::Book,
            bar: true,
            cleaning: Cleaning::Chapter,
            outlines: Outlines::Thin,
            zones: 0,
            turn_page: TurnPage::TapOrSwipe,
            pinch: true,
            swipe: true,
            sleep_mode: SleepDelay::Ten,
            language: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setting {
    Top,
    Bottom,
    Bar,
    Cleaning,
    Outlines,
    Zones,
    TurnPage,
    Pinch,
    Swipe,
    SleepDelay,
    Language,
}

impl Preferences {
    pub fn load(file_path: &Path) -> Self {
        let loaded = std::fs::read(file_path).ok().and_then(|o| serde_json::from_slice::<Preferences>(&o).ok());
        let c = loaded.unwrap_or_default();
        Preferences { zones: c.zones.clamp(0, 3), ..c }
    }

    pub fn save(&self, file_path: &Path) {
        if let Err(e) = state::write(file_path, self) {
            eprintln!("Reading preferences not saved: {e}");
        }
    }

    /// Should the traces be cleared with this page? `before`: the chapter of the previous page and the pages shown since
    /// the last cleaning, none if the book has just been opened.
    pub fn clean(&self, before: Option<(Option<usize>, u32)>, chapter: Option<usize>, no_chapters: bool) -> bool {
        let Some((previous, pages)) = before else { return true };
        match self.cleaning {
            Cleaning::Page => true,
            Cleaning::Chapter if no_chapters => pages + 1 >= NO_CHAPTER,
            Cleaning::Chapter => previous != chapter,
        }
    }

    /// `n` is the index chosen in the list, in the order of the enums. A checkbox toggles without looking at it.
    pub fn choose(&mut self, r: Setting, n: i32) {
        let position = match n {
            0 => PageLine::Chapter,
            1 => PageLine::Book,
            _ => PageLine::Nothing,
        };
        match r {
            Setting::Top => self.top = position,
            Setting::Bottom => self.bottom = position,
            Setting::Bar => self.bar = !self.bar,
            Setting::Cleaning => self.cleaning = if n == 0 { Cleaning::Page } else { Cleaning::Chapter },
            Setting::Outlines => {
                self.outlines = match n {
                    0 => Outlines::Thin,
                    1 => Outlines::Medium,
                    _ => Outlines::Thick,
                }
            }
            Setting::Zones => self.zones = n.clamp(0, 3),
            Setting::TurnPage => {
                self.turn_page = match n {
                    0 => TurnPage::TapOrSwipe,
                    1 => TurnPage::Tap,
                    _ => TurnPage::SwipeOnly,
                }
            }
            Setting::Pinch => self.pinch = !self.pinch,
            Setting::Swipe => self.swipe = !self.swipe,
            Setting::Language => self.language = Some(if n == 0 { Language::French } else { Language::English }),
            Setting::SleepDelay => {
                self.sleep_mode = match n {
                    0 => SleepDelay::Five,
                    1 => SleepDelay::Ten,
                    2 => SleepDelay::Thirty,
                    _ => SleepDelay::Never,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_at_the_right_time() {
        let mut c = Preferences::default();
        assert!(c.clean(None, Some(0), false), "when opening");
        assert!(!c.clean(Some((Some(0), 40)), Some(0), false), "same chapter");
        assert!(c.clean(Some((Some(0), 2)), Some(1), false), "next chapter");
        assert!(!c.clean(Some((None, 6)), None, true) && c.clean(Some((None, 7)), None, true), "without chapters");
        c.choose(Setting::Cleaning, 0);
        assert!(c.clean(Some((Some(0), 0)), Some(0), false));
    }

    #[test]
    fn choices_are_kept() {
        let f = std::env::temp_dir().join(format!("kolib-confort-{}.json", std::process::id()));
        let mut c = Preferences::load(&f);
        assert_eq!(c, Preferences::default());
        for (r, n) in [(Setting::Top, 2), (Setting::Bar, 0), (Setting::Cleaning, 0), (Setting::TurnPage, 2)] {
            c.choose(r, n);
        }
        assert_eq!(
            (c.top, c.bar, c.cleaning, c.turn_page),
            (PageLine::Nothing, false, Cleaning::Page, TurnPage::SwipeOnly)
        );
        c.choose(Setting::Outlines, 2);
        assert_eq!(c.outlines, Outlines::Thick);
        c.save(&f);
        assert_eq!(Preferences::load(&f), c);
        std::fs::write(&f, "{\"zones\": 12}").unwrap();
        assert_eq!(Preferences::load(&f), Preferences { zones: 3, ..Default::default() });
        std::fs::remove_file(f).unwrap();
    }
}
