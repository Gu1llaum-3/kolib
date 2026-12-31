//! A device without a screen: draws each page into a PNG, and is used by the tests.

use crate::app::App;
use crate::device::{Battery, Device, Event};
use crate::ink::{Grey, Mode, Zone};
use crate::light::Light;
use std::collections::VecDeque;
use std::path::Path;
use std::time::Duration;

pub struct Paper {
    pub size: (u32, u32),
    pub density: f32,
    pub image: Vec<u8>,
    pub to_play: VecDeque<Event>,
    pub shown: Vec<(Zone, Mode)>,
    pub light: Option<Light>,
    pub battery: Battery,
    /// What the battery becomes during sleep, before waking.
    pub asleep: VecDeque<Battery>,
    /// The last sleep screen shown.
    pub sleep_screen: Vec<u8>,
}

impl Paper {
    pub fn new(size: (u32, u32), density: f32) -> Self {
        let image = vec![255; (size.0 * size.1) as usize];
        Paper {
            size,
            density,
            image,
            to_play: VecDeque::new(),
            shown: vec![],
            light: None,
            battery: Battery { charge: 72, plugged_in: false },
            asleep: VecDeque::new(),
            sleep_screen: vec![],
        }
    }
}

impl Device for Paper {
    fn name(&self) -> String {
        "Captures".into()
    }
    fn size(&self) -> (u32, u32) {
        self.size
    }
    fn density(&self) -> f32 {
        self.density
    }
    fn show(&mut self, image: &[Grey], zones: &[(Zone, Mode)]) {
        // Only copy the announced areas: an omission would show in the screenshot, as on the Kobo.
        let l = self.size.0;
        for (z, _) in zones {
            for y in z.y..z.y + z.h {
                for x in z.x..z.x + z.l {
                    let i = (y * l + x) as usize;
                    self.image[i] = image[i].0;
                }
            }
        }
        self.shown.extend_from_slice(zones);
    }
    fn wait(&mut self, _: Duration) -> Vec<Event> {
        if self.to_play.is_empty() {
            std::thread::sleep(Duration::from_millis(5));
        }
        self.to_play.pop_front().into_iter().collect()
    }
    fn sleep(&mut self, displayed: Option<Battery>) -> bool {
        self.sleep_screen.clone_from(&self.image);
        self.battery = self.asleep.pop_front().unwrap_or(self.battery);
        !Battery::changes_sleep_screen(displayed, Some(self.battery))
    }
    fn battery(&self) -> Option<Battery> {
        Some(self.battery)
    }
    fn light_up(&mut self, l: Light) {
        self.light = Some(l);
    }
}

/// Lets the books and covers get ready.
pub fn settle(a: &mut App<Paper>) {
    for _ in 0..2000 {
        a.turn();
        if a.device.to_play.is_empty() && a.idle() {
            a.turn();
            a.turn();
            return;
        }
    }
    panic!("the covers never finish");
}

/// Taps a point given in mockup units.
pub fn tap(a: &mut App<Paper>, x: f32, y: f32) {
    let e = a.device.density / 132.5;
    a.device.to_play.extend([Event::Press(x * e, y * e), Event::Lift(x * e, y * e)]);
    settle(a);
}

/// Keeps the finger down for the duration of a long press.
pub fn press_down(a: &mut App<Paper>, x: f32, y: f32) {
    let e = a.device.density / 132.5;
    a.device.to_play.push_back(Event::Press(x * e, y * e));
    a.turn();
    std::thread::sleep(Duration::from_millis(550));
    a.turn();
    a.device.to_play.push_back(Event::Lift(x * e, y * e));
    settle(a);
}

pub fn make(a: &mut App<Paper>, directory: &Path) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all(directory)?;
    let (l, h) = a.device.size;
    let e = a.device.density / 132.5;
    let (lm, hm) = (l as f32 / e, h as f32 / e);
    let keep = |a: &App<Paper>, name: &str| {
        image::save_buffer(directory.join(format!("{name}.png")), &a.device.image, l, h, image::ColorType::L8)
    };
    settle(a);
    keep(a, "home")?;
    a.device.battery = Battery { charge: 100, plugged_in: true };
    settle(a);
    keep(a, "home-charging")?;
    a.device.to_play.push_back(Event::Sleep);
    settle(a);
    image::save_buffer(directory.join("sleep-charging.png"), &a.device.sleep_screen, l, h, image::ColorType::L8)?;
    a.device.battery = Battery { charge: 72, plugged_in: false };
    settle(a);
    tap(a, lm - 115., 24.);
    keep(a, "home-light")?;
    tap(a, 40., 500.);
    let tabs = a.tabs();
    let tab = move |a: &mut App<Paper>, n: usize| {
        tap(a, lm * (n as f32 + 0.5) / tabs as f32, hm - 30.);
    };
    // Finding a book. The dots of the first one are in the same spot on both models, give or take a few units.
    tab(a, 1);
    keep(a, "books")?;
    tap(a, 40., 124.);
    keep(a, "books-filter")?;
    tap(a, 300., 400.);
    tap(a, 120., 124.);
    keep(a, "books-sort")?;
    tap(a, 400., 400.);
    tap(a, 123., 340.);
    keep(a, "book-actions")?;
    tap(a, 300., 60.);
    tap(a, lm - 45., 124.);
    keep(a, "books-list")?;
    tap(a, lm - 90., 124.);
    tap(a, 110., 70.);
    keep(a, "authors")?;
    tap(a, 200., 70.);
    keep(a, "series")?;
    tap(a, 200., 130.);
    keep(a, "one-series")?;
    // The book with the longest summary of the demo, on two pages.
    tap(a, 30., 70.);
    tap(a, 110., 70.);
    tap(a, 200., 124.);
    tap(a, 123., 340.);
    tap(a, 200., hm - 153.);
    keep(a, "book-long")?;
    tap(a, 200., 380.);
    keep(a, "summary")?;
    tap(a, lm - 40., hm - 87.);
    keep(a, "summary-more")?;
    tap(a, 30., 70.);
    tap(a, 30., 70.);
    tap(a, lm - 35., 70.);
    // "ver", for Jules Verne.
    let key_width = (lm - 16.) / 10.;
    for (column, row) in [(3., 3.), (2., 1.), (3., 1.)] {
        tap(a, 8. + key_width * (column + 0.5), hm - 276. + 54. * (row + 0.5));
    }
    keep(a, "search")?;
    tap(a, lm - 50., hm - 30.);
    keep(a, "search-all")?;
    tap(a, 30., 36.);
    // The TBR pile: the tab, arranging it, adding books to it, by hand then through the search.
    tap(a, 30., 70.);
    tap(a, 293., 70.);
    keep(a, "tbr")?;
    tap(a, lm - 45., 124.);
    keep(a, "tbr-list")?;
    tap(a, lm - 90., 124.);
    tap(a, lm - 315., 124.);
    keep(a, "tbr-sort")?;
    tap(a, 200., 200.);
    keep(a, "tbr-sort-chosen")?;
    tap(a, lm - 50., 70.);
    tap(a, lm - 189., 124.);
    keep(a, "tbr-add")?;
    tap(a, 40., 124.);
    keep(a, "tbr-add-filter")?;
    tap(a, 300., 400.);
    tap(a, lm - 139., 70.);
    for (column, row) in [(3., 3.), (2., 1.), (3., 1.)] {
        tap(a, 8. + key_width * (column + 0.5), hm - 276. + 54. * (row + 0.5));
    }
    keep(a, "tbr-search")?;
    tap(a, 30., 36.);
    tap(a, lm - 50., 70.);
    if tabs > 4 {
        tab(a, 2);
        keep(a, "comics")?;
        tap(a, 80., 200.);
        keep(a, "comics-series")?;
        tap(a, 80., 220.);
        tap(a, lm - 30., 400.);
        keep(a, "comic-page")?;
        tap(a, lm / 2., 360.);
        keep(a, "comic-menu")?;
        tap(a, lm / 2., 360.);
        press_down(a, lm - 100., hm - 150.);
        keep(a, "comic-enlarged")?;
        tap(a, 60., hm - 30.);
        tap(a, lm / 2., 360.);
        tap(a, 60., 68.);
    }
    tab(a, tabs - 2);
    keep(a, "statistics")?;
    tab(a, tabs - 1);
    keep(a, "settings")?;
    tap(a, 200., 270.);
    keep(a, "settings-sleep")?;
    tap(a, 100., 500.);
    tap(a, 200., 338.);
    keep(a, "settings-language")?;
    tap(a, 100., 580.);
    tap(a, 200., 470.);
    keep(a, "about")?;
    tap(a, 30., 70.);
    tap(a, 200., 122.);
    keep(a, "games")?;
    let bottom = hm - 52.;
    tap(a, 200., 160.);
    keep(a, "sudoku-rules")?;
    tap(a, lm - 100., bottom);
    keep(a, "sudoku-new")?;
    // Random digits and notes, enough to see the grid at work.
    let corner = lm / 2. - 243.;
    for i in 0..81 {
        tap(a, corner + 54. * ((i % 9) as f32 + 0.5), 56. + 54. * ((i / 9) as f32 + 0.5));
        match i % 7 {
            0 => tap(a, corner + 54. * ((i % 9) as f32 + 0.5), 590.),
            3 => {
                tap(a, lm / 2. + 160., 660.);
                for c in [1, 4, 8] {
                    tap(a, corner + 54. * (c as f32 + 0.5), 590.);
                }
                tap(a, lm / 2. + 160., 660.);
            }
            _ => {}
        }
    }
    keep(a, "sudoku")?;
    tap(a, lm - 37., 27.);
    tap(a, 100., bottom);
    // The small grid: a digit and three notes.
    for (i, digits) in [(0, &[2][..]), (1, &[2]), (8, &[1, 4, 6]), (15, &[2, 3, 5]), (22, &[5])] {
        let notes = digits.len() > 1;
        tap(a, corner + 81. * ((i % 6) as f32 + 0.5), 56. + 81. * ((i / 6) as f32 + 0.5));
        if notes {
            tap(a, lm / 2. + 160., 660.);
        }
        for c in digits {
            tap(a, corner + 81. * (*c as f32 - 0.5), 590.);
        }
        if notes {
            tap(a, lm / 2. + 160., 660.);
        }
    }
    keep(a, "sudoku-small")?;
    tap(a, lm - 37., 27.);
    keep(a, "sudoku-small-rules")?;
    tap(a, lm - 100., bottom);
    tap(a, 30., 27.);
    tap(a, 200., 270.);
    keep(a, "crowns-rules")?;
    tap(a, lm - 100., bottom);
    let top = 54. + (hm - 620.) / 2. + 5.;
    // Two crowns in conflict, another on its own, a few crosses.
    for (l, c) in [(1, 2), (1, 2), (2, 2), (6, 5), (6, 5), (4, 7), (5, 0)] {
        tap(a, lm / 2. - 240. + 60. * (c as f32 + 0.5), top + 60. * (l as f32 + 0.5));
    }
    keep(a, "crowns")?;
    tap(a, 30., 27.);
    tap(a, 200., 364.);
    keep(a, "sun-and-moon-rules")?;
    tap(a, lm - 100., bottom);
    let top = 54. + (hm - 620.) / 2. + 2.;
    for i in [0, 1, 2, 8, 9, 15, 15, 20, 22, 22, 27, 34] {
        tap(a, corner + 81. * ((i % 6) as f32 + 0.5), top + 81. * ((i / 6) as f32 + 0.5));
    }
    keep(a, "sun-and-moon")?;
    tap(a, 30., 27.);
    tap(a, 200., 468.);
    keep(a, "minesweeper-rules")?;
    tap(a, lm - 100., bottom);
    let cell = |a: &mut App<Paper>, i: usize| {
        tap(a, corner + 54. * ((i % 9) as f32 + 0.5), top + 54. * ((i / 9) as f32 + 0.5));
    };
    cell(a, 40);
    tap(a, lm / 2. + 100., bottom);
    [0, 8, 9, 77].into_iter().for_each(|i| cell(a, i));
    keep(a, "minesweeper")?;
    tap(a, 30., 27.);
    tap(a, 200., 572.);
    keep(a, "twelve-heads-rules")?;
    tap(a, lm - 100., bottom);
    tap(a, lm / 2. - 90., 500.);
    keep(a, "twelve-heads")?;
    tap(a, lm - 100., bottom);
    keep(a, "twelve-heads-strike")?;
    tap(a, 30., 27.);
    keep(a, "games-in-progress")?;
    tap(a, 30., 70.);
    tap(a, 200., 210.);
    keep(a, "page-settings")?;
    tap(a, 400., 195.);
    keep(a, "page-settings-list")?;
    tap(a, 100., 330.);
    tap(a, 400., 166. + 428. + 29.);
    keep(a, "page-settings-outlines")?;
    tap(a, 100., 330.);
    tap(a, lm - 50., hm - 33.);
    keep(a, "gesture-settings")?;
    tap(a, 60., 32.);
    tab(a, 0);
    // The details through a long press on the current book, already started: three actions.
    a.device.to_play.push_back(Event::Press(80. * e, 130. * e));
    settle(a);
    std::thread::sleep(Duration::from_millis(520));
    settle(a);
    a.device.to_play.push_back(Event::Lift(80. * e, 130. * e));
    settle(a);
    tap(a, 200., hm - 153.);
    keep(a, "book")?;
    tap(a, 300., 301.);
    keep(a, "reading")?;
    tap(a, lm - 40., hm / 2.);
    keep(a, "reading-next")?;
    let (menu, text, toc) = ((lm / 2., hm / 2.), (lm - 185., 68.), (lm - 135., 68.));
    tap(a, menu.0, menu.1);
    keep(a, "menu")?;
    tap(a, lm - 285., 68.);
    keep(a, "book-settings")?;
    tap(a, 60., 32.);
    tap(a, menu.0, menu.1);
    tap(a, lm - 235., 68.);
    keep(a, "light")?;
    tap(a, text.0, text.1);
    keep(a, "text")?;
    // Speed reading, to see it at work, then back to Literata.
    tap(a, lm - 100., 136.);
    tap(a, 150., 287.);
    keep(a, "font")?;
    tap(a, 150., 179.);
    tap(a, 30., 127.);
    tap(a, menu.0, hm - 60.);
    // "mon", then the whole list and the page of the third match.
    tap(a, menu.0, menu.1);
    tap(a, lm - 85., 68.);
    for (column, row) in [(9., 2.), (8., 1.), (5., 3.)] {
        tap(a, 8. + key_width * (column + 0.5), hm - 276. + 54. * (row + 0.5));
    }
    keep(a, "find")?;
    tap(a, lm - 50., hm - 30.);
    keep(a, "find-all")?;
    tap(a, 200., 102. + 88. * 2.5);
    keep(a, "find-page")?;
    tap(a, lm - 80., 24.);
    tap(a, menu.0, menu.1);
    tap(a, text.0, text.1);
    tap(a, toc.0, toc.1);
    keep(a, "contents")?;
    // Two bookmarked pages, the corner of the second, then the list.
    let bookmark = (lm - 35., 68.);
    tap(a, lm - 45., 37.);
    tap(a, menu.0, menu.1);
    tap(a, bookmark.0, bookmark.1);
    keep(a, "menu-bookmarked")?;
    tap(a, menu.0, menu.1);
    tap(a, 40., hm / 2.);
    tap(a, menu.0, menu.1);
    tap(a, bookmark.0, bookmark.1);
    tap(a, menu.0, menu.1);
    keep(a, "reading-bookmarked")?;
    tap(a, menu.0, menu.1);
    tap(a, toc.0, toc.1);
    tap(a, 200., 97.);
    keep(a, "bookmarks")?;
    // Pin the page on screen, then look at it upright, rotated and enlarged.
    tap(a, lm - 45., 37.);
    tap(a, menu.0, menu.1);
    let tile = (60., hm - 178.);
    tap(a, tile.0, tile.1);
    keep(a, "menu-pinned")?;
    tap(a, tile.0, tile.1);
    keep(a, "pin")?;
    tap(a, lm - 101., 87.);
    keep(a, "pin-rotated")?;
    tap(a, 180., hm - 91.);
    tap(a, 180., hm - 91.);
    keep(a, "pin-zoomed")?;
    println!("Screenshots in {}", directory.display());
    Ok(())
}
