//! Connects the books, the Slint interface and the device.

mod bookmarks;
mod fonts;
mod games;
mod reading;
mod settings;
mod shelves;
mod text_search;
mod twelve_heads;

use crate::books::{
    self, Book, Format,
    covers::{self, Covers},
    state::{Bookmark, Progress, State},
};
use crate::comic_pages::Comic;
use crate::device::{Battery, Device, Event};
use crate::ink::{Cause, Grey, Ink, Zone};
use crate::language::{self, decimal, localized};
use crate::light::Light;
use crate::magnifier::Magnifier;
use crate::preferences::{PageLine, Preferences, Setting as ReadingSetting, TurnPage};
use crate::preparation::Preparation;
use crate::reading::{Excerpt, Reading};
use crate::text::{Setting, TextSettings};
use crate::{
    Book as BookCard, Bookmark as ShownBookmark, Chapter, Fact, Kolib, Light as ShownLight, PageLines, Panel,
    Pin as ShownPin, Preferences as ShownPreferences, ReadingSetting as ReadingButton, Screen, Setting as TextButton,
    TextSettings as ShownText,
};
use fonts::FontChoice;
use games::{Move, Section};
use shelves::{Gesture, Shelves};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, PlatformError, PointerEventButton, WindowAdapter, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, ModelRc, PhysicalSize, Rgb8Pixel, SharedPixelBuffer, VecModel};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use text_search::Search;
use twelve_heads::Table;

/// The mockups are drawn for the H2O at half its size: 265 dots per inch give a scale of 2.
const MOCKUP_DENSITY: f32 = 132.5;
/// Where the preview starts below the text settings and below the font list, as in `ui/kolib.slint`.
const PREVIEW_TOP: f32 = 404.;
const FONT_PREVIEW_TOP: f32 = 436.;
/// Length of a swipe that turns the page, in mockup units: one centimetre.
const SWIPE_LENGTH: f32 = 52.;
/// Strip on the left edge where moving up and down sets the light, and finger travel for one step.
const LIGHT_EDGE: f32 = 64.;
const LIGHT_NOTCH: f32 = 44.;
/// Pinned pages per book: as many as fit in one strip of the menu.
const PINS: usize = 3;
/// Inside of a pinned page's thumbnail, and space taken around the page once open.
/// As in `ui/kolib.slint`.
const THUMBNAIL: (f32, f32) = (43., 57.);
const AROUND_PIN: (f32, f32) = (44., 242.);
/// Bar below an enlarged comic page, as in `ui/kolib.slint`.
const VIEW_BAR: f32 = 62.;
/// Magnification of a long press: at twice the size, a comic is roughly as large as on paper.
const COMIC_ZOOM: f32 = 2.;
/// Beyond this, reading the image takes long enough on the Kobo to say so.
const LARGE_IMAGE: usize = 2_000_000;
/// Duration of a long press, and how far the finger may move meanwhile, in mockup units.
const LONG_PRESS: Duration = Duration::from_millis(500);
const JITTER: f32 = 16.;

struct SlintPlatform(Rc<MinimalSoftwareWindow>, Instant);

impl Platform for SlintPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(self.0.clone())
    }

    fn duration_since_start(&self) -> Duration {
        self.1.elapsed()
    }
}

/// What the interface asks for. Handled afterwards: never while Slint is calling Kolib.
enum Action {
    GoTo(Screen),
    Back,
    /// The finger has just landed on this book.
    PressBook(i32),
    Shelves(Gesture),
    Read,
    ResumeReading(i32),
    LeafTo(i32),
    Close,
    Show(Panel),
    AdjustReading,
    Aim(f32),
    NeighbourChapter(i32),
    ChooseChapter(i32),
    LeafToc(i32),
    /// Bookmarks the page on screen, or removes its bookmark.
    AddBookmark,
    ChooseBookmark(i32),
    RemoveBookmark(i32),
    /// Pins the page on screen.
    AddPin,
    ViewPin(i32),
    /// In the open pinned page: remove or restore it, zoom one step, rotate it, drag it, go to it.
    TogglePin,
    ZoomBy(i32),
    RotatePin,
    DragPin(f32, f32),
    GoToPin,
    /// Chapters or bookmarked pages.
    TocTab(bool),
    Adjust(Setting, i32),
    ChooseFont(i32),
    TurnFonts(i32),
    /// Inside the book: open a match, go to the next one, return to the list, or close the search.
    ViewMatch(i32),
    NeighbourMatch(i32),
    BackToMatches,
    QuitMatches(bool),
    Preferences(ReadingSetting, i32),
    /// Warmth or brightness, the wanted step, and whether the finger is up.
    LightUp(bool, i32, bool),
    Play(Move),
    Clean,
    Quit,
}

enum ScanMessage {
    Progress(usize, usize),
    Books(Vec<Book>),
}

pub struct Directories {
    pub books: PathBuf,
    pub data: PathBuf,
}

struct Pin {
    page: usize,
    bookmark: Bookmark,
    thumbnail: slint::Image,
}

/// The pinned page open over the book. Kept once closed: showing it again is then immediate, just as it was
/// left.
struct OpenItem {
    page: usize,
    bookmark: Bookmark,
    magnifier: Magnifier,
}

pub struct App<M: Device> {
    pub device: M,
    view_window: Rc<MinimalSoftwareWindow>,
    ui: Kolib,
    buffer: Vec<Grey>,
    ink: Ink,
    cause: Cause,
    actions: Rc<RefCell<Vec<Action>>>,
    new_ones: Receiver<ScanMessage>,
    books: Vec<Book>,
    state: State,
    covers: Covers,
    ready: bool,
    before_card: Screen,
    opened: usize,
    shelves: Shelves,
    /// The book under the finger and since when, as long as a long press is still possible.
    press: Option<(Instant, usize)>,
    /// A long press has already been answered: lifting the finger no longer counts.
    answered: bool,
    reading: Option<Reading>,
    /// The open comic, in place of `reading`.
    comic: Option<Comic>,
    text: TextSettings,
    preferences: Preferences,
    light: Light,
    /// Brightness at the start of the left-edge gesture, while it lasts.
    gesture: Option<u8>,
    /// As shown on screen.
    battery: Option<Battery>,
    /// Where the finger landed.
    pressed_at: (f32, f32),
    /// Last gesture or last wake-up: automatic sleep counts from there.
    last_touch: Instant,
    /// Chapter of the last page shown, and pages since the last cleaning. None before the first page.
    cleaned: Option<(Option<usize>, u32)>,
    /// What the preview of the text settings shows.
    excerpt: Excerpt,
    toc_page: usize,
    /// Bookmarked pages of the open book, in order, and where they fall in this layout.
    bookmarks: Vec<(usize, Bookmark)>,
    pins: Vec<Pin>,
    open_item: Option<OpenItem>,
    search: Option<Search>,
    fonts: FontChoice,
    section: Section,
    table: Table,
    /// The page on screen has not been saved yet.
    to_save: bool,
    pub preparation: Preparation,
    directories: Directories,
    stopping: bool,
}

impl<M: Device> App<M> {
    pub fn new(device: M, directories: Directories) -> Result<Self, PlatformError> {
        let (l, h) = device.size();
        let scale = device.density() / MOCKUP_DENSITY;
        let view_window = MinimalSoftwareWindow::new(RepaintBufferType::ReusedBuffer);
        slint::platform::set_platform(Box::new(SlintPlatform(view_window.clone(), Instant::now())))
            .map_err(|e| PlatformError::Other(e.to_string()))?;
        view_window.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: scale });
        view_window.set_size(PhysicalSize::new(l, h));
        let ui = Kolib::new()?;
        let actions = Rc::new(RefCell::new(vec![]));
        macro_rules! connect {
            ($pressed_at:ident, $make:expr $(, $a:ident)?) => {{
                let file = actions.clone();
                ui.$pressed_at(move |$($a)?| file.borrow_mut().push($make));
            }};
        }
        connect!(on_go_to, Action::GoTo(e), e);
        connect!(on_back, Action::Back);
        connect!(on_read, Action::Read);
        connect!(on_resume_reading, Action::ResumeReading(i), i);
        connect!(on_leaf_to, Action::LeafTo(i), i);
        connect!(on_dismiss, Action::Close);
        connect!(on_show, Action::Show(p), p);
        connect!(on_adjust_reading, Action::AdjustReading);
        connect!(on_aim, Action::Aim(p), p);
        connect!(on_neighbour_chapter, Action::NeighbourChapter(n), n);
        connect!(on_choose_chapter, Action::ChooseChapter(i), i);
        connect!(on_leaf_toc, Action::LeafToc(n), n);
        connect!(on_add_bookmark, Action::AddBookmark);
        connect!(on_choose_bookmark, Action::ChooseBookmark(i), i);
        connect!(on_remove_bookmark, Action::RemoveBookmark(i), i);
        connect!(on_add_pin, Action::AddPin);
        connect!(on_view_pin, Action::ViewPin(i), i);
        connect!(on_toggle_pin, Action::TogglePin);
        connect!(on_zoom_by, Action::ZoomBy(n), n);
        connect!(on_rotate_pin, Action::RotatePin);
        connect!(on_go_to_pin, Action::GoToPin);
        let file = actions.clone();
        ui.on_drag_pin(move |x, y| file.borrow_mut().push(Action::DragPin(x, y)));
        connect!(on_toc_tab, Action::TocTab(m), m);
        let file = actions.clone();
        ui.on_adjust(move |r, n| {
            let r = match r {
                TextButton::Size => Setting::Size,
                TextButton::LineSpacing => Setting::LineSpacing,
                TextButton::Margin => Setting::Margin,
                TextButton::Justified => Setting::Justified,
            };
            file.borrow_mut().push(Action::Adjust(r, n));
        });
        let file = actions.clone();
        ui.on_choose_preference(move |r, n| {
            let r = match r {
                ReadingButton::Top => ReadingSetting::Top,
                ReadingButton::Bottom => ReadingSetting::Bottom,
                ReadingButton::Bar => ReadingSetting::Bar,
                ReadingButton::Cleaning => ReadingSetting::Cleaning,
                ReadingButton::Outlines => ReadingSetting::Outlines,
                ReadingButton::Zones => ReadingSetting::Zones,
                ReadingButton::TurnPage => ReadingSetting::TurnPage,
                ReadingButton::Pinch => ReadingSetting::Pinch,
                ReadingButton::Swipe => ReadingSetting::Swipe,
                ReadingButton::SleepMode => ReadingSetting::SleepDelay,
                ReadingButton::Language => ReadingSetting::Language,
            };
            file.borrow_mut().push(Action::Preferences(r, n));
        });
        let file = actions.clone();
        ui.on_light_up(move |warmth, n, finished| file.borrow_mut().push(Action::LightUp(warmth, n, finished)));
        connect!(on_choose_font, Action::ChooseFont(i), i);
        connect!(on_turn_fonts, Action::TurnFonts(n), n);
        connect!(on_view_match, Action::ViewMatch(i), i);
        connect!(on_neighbour_match, Action::NeighbourMatch(n), n);
        connect!(on_back_to_matches, Action::BackToMatches);
        connect!(on_quit_matches, Action::QuitMatches(r), r);
        connect!(on_clean, Action::Clean);
        connect!(on_quit, Action::Quit);
        let mut preferences = Preferences::load(&directories.data.join("preferences.json"));
        let language = *preferences.language.get_or_insert(device.language());
        // Before the first sentence.
        language::speak(language);
        ui.set_waiting(localized!("Looking for your books…", "Je cherche tes livres…").into());

        let (update, new_ones) = channel();
        let (source, index) = (directories.books.clone(), directories.data.join("index.json"));
        std::thread::spawn(move || {
            let books = books::walk(&source, &index, |i, n| {
                let _ = update.send(ScanMessage::Progress(i, n));
            });
            let _ = update.send(ScanMessage::Books(books));
        });

        let mut a = App {
            device,
            view_window,
            ui,
            buffer: vec![Grey(255); (l * h) as usize],
            ink: Ink::default(),
            cause: Cause::Everything,
            actions,
            new_ones,
            books: vec![],
            state: State::load(directories.data.join("state.json")),
            covers: Covers::new(&directories.books, directories.data.join("covers")),
            ready: false,
            before_card: Screen::Home,
            opened: 0,
            shelves: Shelves::new(&directories.data),
            press: None,
            answered: false,
            reading: None,
            comic: None,
            text: TextSettings::load(&directories.data.join("text.json")),
            light: Light::new(3, 0),
            gesture: None,
            battery: None,
            preferences,
            pressed_at: (0., 0.),
            last_touch: Instant::now(),
            cleaned: None,
            excerpt: Excerpt::default(),
            toc_page: 0,
            bookmarks: vec![],
            pins: vec![],
            open_item: None,
            search: None,
            fonts: FontChoice::default(),
            section: Section::default(),
            table: Table::default(),
            to_save: false,
            preparation: Preparation::default(),
            directories,
            stopping: false,
        };
        // The choice made in Kolib, otherwise the Kobo's, without touching the lights.
        match Light::load(&a.directories.data.join("light.json")) {
            Some(l) => {
                a.light = l;
                a.device.light_up(l);
            }
            None => a.light = a.device.light().unwrap_or(a.light),
        }
        a.connect_shelves();
        a.connect_games();
        a.show_light();
        a.show_preferences();
        a.fill_in();
        a.ui.show()?;
        Ok(a)
    }

    /// Sections of the home screen with their titles, then the number of recent books.
    #[cfg(test)]
    pub fn home(&self) -> (Vec<(crate::SectionKind, Vec<String>)>, usize) {
        use slint::Model;
        let sections = self.ui.get_sections();
        let titles = |p: crate::Section| (p.kind, p.books.iter().map(|l| l.title.into()).collect());
        (sections.iter().map(titles).collect(), self.ui.get_recents().row_count())
    }

    /// Pretends something else was read or added to the pile.
    #[cfg(test)]
    pub fn with_state(&mut self, f: impl FnOnce(&mut State)) {
        f(&mut self.state);
        self.fill_in();
    }

    /// The book whose title starts like this.
    #[cfg(test)]
    pub fn path(&self, title: &str) -> String {
        self.books.iter().find(|l| l.title.starts_with(title)).expect(title).path.clone()
    }

    /// Pretends nobody has touched anything for this long.
    #[cfg(test)]
    pub fn neglect(&mut self, time_spent: Duration) {
        self.last_touch = Instant::now().checked_sub(time_spent).unwrap();
    }

    #[cfg(test)]
    pub fn found(&self) -> String {
        self.ui.global::<crate::Shelf>().get_found().into()
    }

    #[cfg(test)]
    pub fn screen(&self) -> Screen {
        self.ui.get_screen()
    }

    /// Bottom tabs: the comics tab is only there when there are comics.
    #[cfg(any(test, not(target_arch = "arm")))]
    pub fn tabs(&self) -> usize {
        4 + self.books.iter().any(|l| l.comic) as usize
    }

    #[cfg(test)]
    pub fn panel(&self) -> Panel {
        self.ui.get_panel()
    }

    /// The books are read and no cover is missing on screen.
    #[cfg(any(test, not(target_arch = "arm")))]
    pub fn idle(&mut self) -> bool {
        self.ready && !self.covers.release() && self.covers.nothing_under_way()
    }

    pub fn run_loop(&mut self) {
        while !self.stopping {
            self.turn();
        }
    }

    pub fn turn(&mut self) {
        self.draw();
        // Once the page is on screen: saving must not delay it.
        self.note_down();
        self.prepare();
        // Nothing to do: only wake up for the clock, and to show quickly that charging has started.
        let delay = if !self.ready || !self.covers.nothing_under_way() {
            250
        } else if self.preparation.busy() {
            1000
        } else {
            5_000
        };
        let mut delay = Duration::from_millis(delay);
        if let Some((t, _)) = self.press {
            delay = delay.min(LONG_PRESS.saturating_sub(t.elapsed()));
        }
        if let Some(d) = self.preferences.sleep_mode.delay() {
            delay = delay.min(d.saturating_sub(self.last_touch.elapsed()));
        }
        for e in self.device.wait(delay) {
            self.last_touch = Instant::now();
            self.receive(e);
        }
        // After the pending events: a finger already lifted is not a long press.
        if let Some((_, i)) = self.press.take_if(|(t, _)| t.elapsed() >= LONG_PRESS) {
            self.view_window.dispatch_event(WindowEvent::PointerExited);
            self.answered = true;
            if self.comic.is_some() {
                self.enlarge(COMIC_ZOOM);
            } else {
                self.act_on(Action::Shelves(Gesture::Act(i as i32)));
            }
        }
        if self.preferences.sleep_mode.delay().is_some_and(|d| self.last_touch.elapsed() >= d) {
            println!("Nothing touched for {} min: going to sleep.", self.last_touch.elapsed().as_secs() / 60);
            self.sleep();
        }
        self.release();
    }

    fn px(&self, logical: f32) -> u32 {
        (logical * self.view_window.scale_factor()).round() as u32
    }

    fn receive(&mut self, e: Event) {
        let here = |x: f32, y: f32| {
            let s = self.view_window.scale_factor();
            LogicalPosition::new(x / s, y / s)
        };
        let button = PointerEventButton::Left;
        match e {
            Event::Swipe(..) if self.answered => return,
            Event::Lift(..) if std::mem::take(&mut self.answered) => return,
            Event::Swipe(x, y) if (x - self.pressed_at.0).hypot(y - self.pressed_at.1) < self.px(JITTER) as f32 => {}
            _ => self.press = None,
        }
        match e {
            Event::Press(x, y) => {
                self.cause = Cause::Press;
                self.answered = false;
                self.pressed_at = (x, y);
                self.gesture = None;
                self.view_window.dispatch_event(WindowEvent::PointerPressed { position: here(x, y), button });
                if self.comic.is_some() && self.page_only() {
                    self.press = Some((Instant::now(), self.opened));
                }
                // The button must react before the work triggered by lifting the finger.
                self.draw();
            }
            Event::Swipe(x, y) if self.gesture.is_some() || self.light_start(x, y) => {
                let start = *self.gesture.get_or_insert(self.light.brightness);
                let notches = ((self.pressed_at.1 - y) / self.view_window.scale_factor() / LIGHT_NOTCH).round() as i32;
                self.light_up(Light::new(start as i32 + notches, self.light.warmth.into()));
            }
            Event::Lift(..) if self.gesture.take().is_some() => {
                self.view_window.dispatch_event(WindowEvent::PointerExited);
                self.save_light();
            }
            Event::Swipe(x, y) => {
                self.view_window.dispatch_event(WindowEvent::PointerMoved { position: here(x, y) });
            }
            Event::Lift(x, y) if self.swipe_length(x, y).is_some() => {
                // Without lifting the finger: Slint would also take it for a tap.
                self.view_window.dispatch_event(WindowEvent::PointerExited);
                self.actions.borrow_mut().extend(self.swipe_length(x, y).map(Action::LeafTo));
            }
            Event::Pinch(ratio) => {
                self.view_window.dispatch_event(WindowEvent::PointerExited);
                self.pinch_by(ratio);
            }
            Event::Lift(x, y) => {
                // A list that opens is not a button under the finger: it has greys.
                self.cause = Cause::Detail;
                self.view_window.dispatch_event(WindowEvent::PointerReleased { position: here(x, y), button });
                self.view_window.dispatch_event(WindowEvent::PointerExited);
            }
            Event::Sleep => self.sleep(),
            Event::Quit => self.stopping = true,
        }
        let actions: Vec<_> = self.actions.borrow_mut().drain(..).collect();
        for a in actions {
            match a {
                Action::PressBook(i) => self.press = Some((Instant::now(), i as usize)),
                a => self.act_on(a),
            }
        }
    }

    fn page_only(&self) -> bool {
        self.ui.get_screen() == Screen::Reading && self.ui.get_panel() == Panel::NoOne
    }

    /// 1 if the finger has just swiped left on the page, as when turning a sheet, -1 to the right.
    fn swipe_length(&self, x: f32, y: f32) -> Option<i32> {
        let e = self.view_window.scale_factor();
        let (dx, dy) = ((x - self.pressed_at.0) / e, (y - self.pressed_at.1) / e);
        let clear_cut = dx.abs() >= SWIPE_LENGTH && dx.abs() > 1.5 * dy.abs();
        (clear_cut && self.preferences.turn_page != TurnPage::Tap && self.page_only()).then_some(if dx < 0. {
            1
        } else {
            -1
        })
    }

    /// Shows a close-up of the spot of the comic page where the finger landed.
    fn enlarge(&mut self, zoom: f32) {
        let Some(b) = &mut self.comic else { return };
        b.enlarge(self.pressed_at, zoom);
        self.ui.set_panel(Panel::Enlarged);
        self.change_magnifier(|_, _| {});
        self.cause = Cause::Everything;
    }

    /// What happens while a book opens, or why it does not open.
    fn announce(&self, text: &str) {
        self.ui.set_reading_notice(text.into());
        self.ui.set_opens(false);
    }

    fn act_on(&mut self, a: Action) {
        self.cause = Cause::Screen;
        match a {
            // Back from the reading settings: the lines around the page may have changed.
            Action::GoTo(Screen::Reading) => {
                self.ui.set_screen(Screen::Reading);
                self.show_page();
                if self.cause == Cause::Page {
                    self.cause = Cause::Screen;
                }
                return;
            }
            Action::GoTo(e) => {
                if matches!(e, Screen::Books | Screen::Comic) {
                    self.open_tab(e);
                }
                let e = self.open_games(e);
                self.announce("");
                self.ui.set_screen(e);
            }
            Action::Back => self.ui.set_screen(self.before_card),
            Action::PressBook(_) => return,
            Action::Shelves(g) if self.ui.get_screen() == Screen::Reading => {
                self.search_in_book(g);
                return;
            }
            Action::Shelves(g) => self.arrange(g),
            Action::Read => self.read(),
            Action::Play(c) => {
                self.play(c);
                return;
            }
            Action::ResumeReading(i) => {
                self.opened = i as usize;
                self.before_card = self.ui.get_screen();
                self.announce("");
                self.read();
            }
            Action::LeafTo(n) => {
                let rotated = match (&mut self.comic, &mut self.reading) {
                    (Some(b), _) => b.turn_page(n as isize),
                    (None, Some(l)) => l.turn_page(n as isize),
                    (None, None) => return,
                };
                if rotated {
                    self.to_save = true;
                    self.show_page();
                    return;
                }
                // Going past the last page: the book is read, and its details say so.
                if n < 0 {
                    return;
                }
                self.to_save = true;
                self.close();
                self.ui.set_screen(Screen::Book);
            }
            Action::Close => {
                self.close();
                self.ui.set_screen(Screen::Home);
            }
            Action::Show(p) => {
                self.show(p);
                return;
            }
            Action::AdjustReading => {
                // Closes the menu, and applies the text settings along the way if they changed.
                self.show(Panel::NoOne);
                if self.reading.is_some() || self.comic.is_some() {
                    self.ui.set_dans_livre(true);
                    self.ui.set_screen(Screen::PageSettings);
                }
                return;
            }
            Action::Aim(fraction) => {
                let pages = self.comic.as_ref().map(Comic::pages).or(self.reading.as_ref().map(|l| l.pages));
                self.go_to_page(pages.map(|n| (fraction * n.saturating_sub(1) as f32).round() as usize));
                return;
            }
            Action::NeighbourChapter(n) => {
                self.go_to_page(self.reading.as_ref().and_then(|l| l.chapter_page(n)));
                return;
            }
            Action::ChooseChapter(i) => {
                let page = self.reading.as_ref().and_then(|l| l.chapters.get(i as usize)).map(|c| c.page);
                self.ui.set_panel(Panel::NoOne);
                self.go_to_page(page);
                return;
            }
            Action::LeafToc(n) => {
                self.toc_page = self.toc_page.saturating_add_signed(n as isize);
                self.fill_toc();
                return;
            }
            Action::AddBookmark => {
                self.cause = Cause::Detail;
                self.add_bookmark();
                return;
            }
            Action::ChooseBookmark(i) => {
                let page = self.bookmarks.get(i as usize).map(|(p, _)| *p);
                self.ui.set_panel(Panel::NoOne);
                self.go_to_page(page);
                return;
            }
            Action::RemoveBookmark(i) => {
                if (i as usize) < self.bookmarks.len() {
                    self.bookmarks.remove(i as usize);
                    self.save_bookmarks();
                    self.fill_toc();
                }
                return;
            }
            Action::AddPin => {
                self.cause = Cause::Detail;
                self.add_pin();
                return;
            }
            Action::ViewPin(i) => {
                self.view_pin(i as usize);
                return;
            }
            Action::TogglePin => {
                self.cause = Cause::Detail;
                self.toggle_pin();
                return;
            }
            Action::ZoomBy(n) => {
                self.change_magnifier(|l, _| l.notch(n));
                return;
            }
            Action::RotatePin => {
                self.change_magnifier(|l, _| l.turn_page());
                self.save_rotation();
                return;
            }
            Action::DragPin(x, y) => {
                let e = self.view_window.scale_factor();
                self.change_magnifier(|l, frame| l.swipe_only(x * e, y * e, frame));
                return;
            }
            Action::GoToPin => {
                let page = self.open_item.as_ref().map(|o| o.page);
                self.ui.set_panel(Panel::NoOne);
                self.go_to_page(page);
                return;
            }
            Action::TocTab(bookmarked_pages) => {
                self.ui.set_bookmarked_pages(bookmarked_pages);
                self.open_toc();
                return;
            }
            Action::Adjust(r, n) => {
                let before = self.text.clone();
                self.text.change(r, n);
                if self.text != before {
                    self.text_changed();
                }
                return;
            }
            Action::ChooseFont(i) => {
                self.choose_font(i);
                return;
            }
            Action::TurnFonts(n) => {
                self.turn_fonts(n);
                return;
            }
            Action::ViewMatch(i) => {
                self.show_match(i as usize);
                return;
            }
            Action::NeighbourMatch(n) => {
                self.neighbour_match(n);
                return;
            }
            Action::BackToMatches => {
                self.back_to_matches();
                return;
            }
            Action::QuitMatches(come_back) => {
                self.quit_matches(come_back);
                return;
            }
            Action::Preferences(r, n) => {
                // Every stroke or every word changes: the screen is redrawn at once, not piece by piece.
                if !matches!(r, ReadingSetting::Outlines | ReadingSetting::Language) {
                    self.cause = Cause::Detail;
                }
                self.preferences.choose(r, n);
                self.preferences.save(&self.directories.data.join("preferences.json"));
                self.show_preferences();
                return;
            }
            Action::LightUp(warmth, n, finished) => {
                self.cause = Cause::Detail;
                let l = self.light;
                self.light_up(if warmth { Light::new(l.brightness.into(), n) } else { Light::new(n, l.warmth.into()) });
                // The lights follow the finger, the screen waits for it to lift: e-ink is too slow.
                if finished {
                    self.save_light();
                }
                return;
            }
            Action::Clean => {
                self.cause = Cause::Everything;
                self.view_window.request_redraw();
            }
            Action::Quit => self.stopping = true,
        }
        self.fill_in();
    }

    fn sleep(&mut self) {
        // Taken up again on waking: nothing must keep the Kobo from sleeping.
        self.preparation.stop();
        self.close_actions();
        let before = self.ui.get_screen();
        let current = self.in_progress().first().copied();
        self.ui.set_sleep_image(match current {
            Some(i) => {
                let t = self.device.size();
                self.covers.wait_for_image(&self.books[i], t)
            }
            None => slint::Image::default(),
        });
        self.clock();
        self.ui.set_screen(Screen::SleepMode);
        self.cause = Cause::Everything;
        self.draw();
        while !self.device.sleep(self.battery) {
            self.clock();
            self.cause = Cause::Screen;
            self.draw();
        }
        self.last_touch = Instant::now();
        self.ui.set_screen(before);
        self.cause = Cause::Everything;
        self.fill_in();
    }

    fn release(&mut self) {
        let mut changed = self.covers.release();
        while let Ok(n) = self.new_ones.try_recv() {
            match n {
                ScanMessage::Progress(i, n) => {
                    // One book in ten is enough: every screen update has a cost.
                    if i % 10 == 0 {
                        self.ui.set_waiting(
                            localized!("Reading your books: {i} of {n}", "Je lis tes livres : {i} sur {n}").into(),
                        );
                    }
                }
                ScanMessage::Books(l) => {
                    self.books = l;
                    self.ready = true;
                    self.ui.set_waiting("".into());
                    self.cause = Cause::Screen;
                    changed = true;
                }
            }
        }
        if changed {
            self.fill_in();
        }
        self.clock();
    }

    fn clock(&mut self) {
        self.ui.set_time(time().into());
        self.battery = self.device.battery();
        self.ui.set_battery(self.battery.map_or(-1, |b| b.charge.into()));
        self.ui.set_charging(self.battery.is_some_and(|b| b.plugged_in));
    }

    /// Indices of the started books, the last one read first.
    fn in_progress(&self) -> Vec<usize> {
        let mut v: Vec<(u64, usize)> = self
            .books
            .iter()
            .enumerate()
            .filter_map(|(i, l)| {
                let a = self.state.books.get(&l.path)?;
                (a.read_at > 0 && !a.finished).then_some((a.read_at, i))
            })
            .collect();
        v.sort_by_key(|(read_at, _)| std::cmp::Reverse(*read_at));
        v.into_iter().map(|(_, i)| i).collect()
    }

    fn card(&mut self, i: usize, size: (f32, f32)) -> BookCard {
        let t = (self.px(size.0), self.px(size.1));
        self.card_px(i, t)
    }

    fn card_px(&mut self, i: usize, size: (u32, u32)) -> BookCard {
        BookCard { cover: self.covers.image(&self.books[i], size), ..self.text_info(i) }
    }

    fn text_info(&self, i: usize) -> BookCard {
        let l = &self.books[i];
        let a = self.state.books.get(&l.path);
        let in_progress = crate::library::status(&self.state, l) == crate::library::Status::InProgress;
        BookCard {
            id: i as i32,
            title: l.title.as_str().into(),
            author: l.author.as_str().into(),
            detail: l.author.as_str().into(),
            state: match a {
                Some(a) if a.finished => localized!("Read", "Lu").into(),
                Some(a) if a.read_at > 0 => localized!("{}%", "{} %", (a.fraction * 100.).round()).into(),
                _ => localized!("Unread", "Non lu").into(),
            },
            format: match l.format {
                Format::Epub => "EPUB".into(),
                Format::Cbz => localized!("Comic", "BD").into(),
            },
            fraction: a.map_or(0., |a| if a.finished { 1. } else { a.fraction }),
            chapter: a.map(|a| a.chapter.as_str()).unwrap_or_default().into(),
            remaining: match a.and_then(|a| a.pages_left) {
                Some(n) if n > 1 => localized!("{n} pages left", "encore {n} pages").into(),
                Some(_) => localized!("almost done", "bientôt fini").into(),
                None => "".into(),
            },
            in_progress,
            read: a.is_some_and(|a| a.finished),
            unread: !a.is_some_and(|a| a.finished || a.read_at > 0),
            pile: !in_progress && self.state.pile.contains(&l.path),
            cover: Default::default(),
        }
    }

    /// Gives Slint what it needs to draw the current screen, and only that one.
    fn fill_in(&mut self) {
        self.clock();
        self.ui.set_total(self.books.len() as i32);
        self.ui.global::<crate::Shelf>().set_has_comics(self.books.iter().any(|l| l.comic));
        match self.ui.get_screen() {
            Screen::Home => self.fill_home(),
            Screen::Books | Screen::Comic => self.fill_shelves(),
            Screen::Search => self.fill_search(),
            Screen::TbrArrange => self.fill_arranging(),
            Screen::TbrAdd => self.fill_additions(),
            Screen::Book if self.opened < self.books.len() => self.fill_details(),
            Screen::About => {
                let (e, f) = (self.ink.updates, self.ink.flashes);
                let comic = self.books.iter().filter(|l| l.comic).count();
                let s = |n: usize| if n > 1 { "s" } else { "" };
                let books = self.books.len() - comic;
                let facts = [
                    (localized!("Version", "Version"), env!("CARGO_PKG_VERSION").to_owned()),
                    (localized!("Device", "Appareil"), self.device.name().to_string()),
                    (
                        localized!("Books", "Livres"),
                        localized!("{books} book{}, {comic} comics", "{books} livre{}, {comic} BD", s(books)),
                    ),
                    (localized!("Stored in", "Rangés dans"), self.directories.books.to_string_lossy().into_owned()),
                    (
                        localized!("Screen", "Écran"),
                        localized!("{e} updates, {f} full refreshes", "{e} affichages, {f} nettoyages"),
                    ),
                ];
                let facts = facts.map(|(name, value)| Fact { name: name.into(), value: value.into() });
                self.ui.set_about(ModelRc::new(VecModel::from(facts.to_vec())));
            }
            _ => {}
        }
        self.show_actions();
    }

    fn draw(&mut self) {
        slint::platform::update_timers_and_animations();
        let (l, h) = self.device.size();
        let mut zones = vec![];
        let buffer = &mut self.buffer;
        self.view_window.draw_if_needed(|r| {
            zones = r
                .render(buffer, l as usize)
                .iter()
                .map(|(o, t)| Zone { x: o.x as u32, y: o.y as u32, l: t.width, h: t.height })
                .filter(|z| z.area() > 0)
                .collect();
        });
        if zones.is_empty() && self.cause == Cause::Everything {
            zones.push(Zone { x: 0, y: 0, l, h });
        }
        let choice = self.ink.choose(&zones, self.cause, l, h);
        if !choice.is_empty() {
            self.device.show(&self.buffer, &choice);
            // With no other reason, the next change will be a detail: clock, finger lifted, cover ready.
            self.cause = Cause::Detail;
        }
    }
}

fn grey_image(grey: &[u8], l: u32, h: u32) -> slint::Image {
    let mut image = SharedPixelBuffer::<Rgb8Pixel>::new(l, h);
    for (p, g) in image.make_mut_slice().iter_mut().zip(grey) {
        *p = Rgb8Pixel::new(*g, *g, *g);
    }
    slint::Image::from_rgb8(image)
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |d| d.as_secs())
}

fn model(v: Vec<BookCard>) -> ModelRc<BookCard> {
    ModelRc::new(VecModel::from(v))
}

fn time() -> String {
    // A minute going by in the middle of a test would count as one more screen update.
    if cfg!(test) {
        return "10:30".into();
    }
    // SAFETY: `localtime_r` fills the structure it is given and keeps nothing.
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut d: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut d);
        format!("{:02}:{:02}", d.tm_hour, d.tm_min)
    }
}
