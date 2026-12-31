//! The Books and Comics tabs, the search, and the actions and details of a book.

use super::*;
use crate::language::{self, decimal, localized};
use crate::library::{self as lib, DisplayPrefs, Group, SORT_ORDERS, STATUSES, Status, View};
use crate::{Bundle as ShownBundle, Fact, Section, SectionKind, Shelf};
use slint::SharedString;

/// Covers per row, and the space around them. These measurements are also in `ui/books.slint`.
const COLUMNS: usize = 4;
const BETWEEN: f32 = 18.;
const BELOW_COVER: f32 = 56.;
const LIST_THUMBNAIL: (f32, f32) = (48., 70.);
const ARRANGED_THUMBNAIL: (f32, f32) = (40., 58.);
/// Top bar and bottom tabs, then views, list settings, and page footer.
const AROUND: f32 = 112.;
const VIEWS: f32 = 46.;
const SETTINGS: f32 = 60.;
const FOOTER: f32 = 46.;
/// Around the search results, with the keyboard or the page footer.
const SEARCH: f32 = 102.;
const KEYBOARD: f32 = 282.;
/// On the home screen, everything but the two rows of covers: current book, titles and margins.
const OUTSIDE_COVERS: f32 = 317.;
const FOUND_LINE: f32 = 84.;
/// Arranging the TBR pile: one line, and the buttons below the list.
const ARRANGED_LINE: f32 = 72.;
const BUTTONS: f32 = 74.;
/// What can go on the TBR pile, in list order. A started book does not belong there.
const ADDITIONS: [Status; 3] = [Status::Unread, Status::Read, Status::Everything];

pub(super) enum Gesture {
    View(i32),
    FilterList(i32),
    SortList(i32),
    List(bool),
    TurnPage(i32),
    Enter(i32),
    LeaveGroup,
    /// Opens the TBR tab, from the home screen or when leaving one of its two screens.
    Tbr,
    ArrangeTbr,
    AddToTbr,
    /// The book to move.
    Choose(i32),
    /// To the top, up, down, remove.
    MoveBy(i32),
    /// Puts a book on the TBR pile or takes it off.
    Tick(i32),
    Act(i32),
    CloseActions,
    OpenDetails,
    TogglePile,
    MarkRead(bool),
    SearchFor,
    TypeKey(SharedString),
    Erase,
    ClearAll,
    Keyboard(bool),
    QuitSearch,
    /// The interface changed page by itself: `act_on` has already noted the cause.
    Change,
}

#[derive(Default)]
pub(super) struct Shelves {
    view: View,
    status: Status,
    display_prefs: DisplayPrefs,
    group: Option<Group>,
    page: usize,
    /// Page of the list of authors or series, to go back to when leaving one of them.
    page_before: usize,
    /// Names of the groups on screen: what their number refers to.
    names_fr: Vec<String>,
    query: String,
    keyboard: bool,
    search_page: usize,
    before_search: Option<Screen>,
    actions: Option<usize>,
    /// The search is used to fill the TBR pile.
    for_tbr: bool,
    /// The book being moved within the TBR pile.
    range: Option<String>,
    arrange_page: usize,
    /// Separate from the Books tab: filtering here must change nothing there.
    addition: (Status, lib::SortOrder),
    addition_page: usize,
    /// Summary of the detailed book: reading it on every draw would reopen the file.
    summary: Option<(String, String)>,
}

impl Shelves {
    pub(super) fn new(data: &std::path::Path) -> Self {
        Shelves { display_prefs: DisplayPrefs::load(&data.join("display.json")), ..Default::default() }
    }
}

/// Adds what a key says. A space is only useful between two words.
pub(super) fn type_key(query: &mut String, c: &str) {
    if !(c == " " && (query.is_empty() || query.ends_with(' '))) && query.chars().count() < 60 {
        query.push_str(c);
    }
}

fn index_of<T: PartialEq>(all_of: &[T], x: &T) -> i32 {
    all_of.iter().position(|t| t == x).unwrap_or_default() as i32
}

impl<M: Device> App<M> {
    /// Titles on screen, or names of series and authors.
    #[cfg(test)]
    pub fn displayed(&self) -> Vec<String> {
        use slint::Model;
        let r = self.ui.global::<Shelf>();
        r.get_books().iter().map(|l| l.title).chain(r.get_bundles().iter().map(|e| e.name)).map(Into::into).collect()
    }

    #[cfg(test)]
    pub fn actions(&self) -> Option<String> {
        let r = self.ui.global::<Shelf>();
        r.get_actions().then(|| r.get_chosen().title.into())
    }

    pub(super) fn connect_shelves(&self) {
        let r = self.ui.global::<Shelf>();
        macro_rules! connect {
            ($is_placed:ident, $make:expr $(, $a:ident)?) => {{
                let file = self.actions.clone();
                r.$is_placed(move |$($a)?| file.borrow_mut().push($make));
            }};
        }
        connect!(on_show_tab, Action::Shelves(Gesture::View(v)), v);
        connect!(on_filter_list, Action::Shelves(Gesture::FilterList(i)), i);
        connect!(on_sort_list, Action::Shelves(Gesture::SortList(i)), i);
        connect!(on_show_list, Action::Shelves(Gesture::List(l)), l);
        connect!(on_turn_page, Action::Shelves(Gesture::TurnPage(n)), n);
        connect!(on_enter, Action::Shelves(Gesture::Enter(i)), i);
        connect!(on_leave_group, Action::Shelves(Gesture::LeaveGroup));
        connect!(on_open_tbr, Action::Shelves(Gesture::Tbr));
        connect!(on_arrange_tbr, Action::Shelves(Gesture::ArrangeTbr));
        connect!(on_add_to_tbr, Action::Shelves(Gesture::AddToTbr));
        connect!(on_choose_book, Action::Shelves(Gesture::Choose(i)), i);
        connect!(on_move_by, Action::Shelves(Gesture::MoveBy(n)), n);
        connect!(on_tick, Action::Shelves(Gesture::Tick(i)), i);
        connect!(on_press_book, Action::PressBook(i), i);
        connect!(on_read, Action::ResumeReading(i), i);
        connect!(on_act, Action::Shelves(Gesture::Act(i)), i);
        connect!(on_close_actions, Action::Shelves(Gesture::CloseActions));
        connect!(on_open_details, Action::Shelves(Gesture::OpenDetails));
        connect!(on_toggle_pile, Action::Shelves(Gesture::TogglePile));
        connect!(on_mark_read, Action::Shelves(Gesture::MarkRead(l)), l);
        connect!(on_change_screen, Action::Shelves(Gesture::Change));
        connect!(on_search_for, Action::Shelves(Gesture::SearchFor));
        connect!(on_type_key, Action::Shelves(Gesture::TypeKey(c)), c);
        connect!(on_erase, Action::Shelves(Gesture::Erase));
        connect!(on_clear_all, Action::Shelves(Gesture::ClearAll));
        connect!(on_show_keyboard, Action::Shelves(Gesture::Keyboard(m)), m);
        let file = self.actions.clone();
        self.ui.on_whole_tbr(move || file.borrow_mut().push(Action::Shelves(Gesture::Tbr)));
        let file = self.actions.clone();
        self.ui.on_back_to_search(move || file.borrow_mut().push(Action::Shelves(Gesture::QuitSearch)));
    }

    /// Tapping a bottom tab starts over. Comics open on their series: that is how one looks for a volume.
    pub(super) fn open_tab(&mut self, e: Screen) {
        self.shelves = Shelves {
            view: if e == Screen::Comic { View::SeriesList } else { View::Books },
            display_prefs: self.shelves.display_prefs,
            ..Default::default()
        };
    }

    pub(super) fn arrange(&mut self, g: Gesture) {
        let screen = self.ui.get_screen();
        let e = &mut self.shelves;
        match g {
            Gesture::View(v) => {
                e.view = [View::Books, View::Authors, View::SeriesList, View::Tbr][v.clamp(0, 3) as usize];
                (e.page, e.status) = (0, Status::Everything);
            }
            Gesture::FilterList(i) if screen == Screen::TbrAdd => {
                (e.addition.0, e.addition_page) = (ADDITIONS[i.clamp(0, 2) as usize], 0);
            }
            Gesture::SortList(i) if screen == Screen::TbrAdd => {
                (e.addition.1, e.addition_page) = (SORT_ORDERS[i.clamp(0, 3) as usize], 0);
            }
            Gesture::FilterList(i) => (e.status, e.page) = (STATUSES[i.clamp(0, 3) as usize], 0),
            Gesture::SortList(i) => {
                (e.display_prefs.sort_order, e.page) = (SORT_ORDERS[i.clamp(0, 3) as usize], 0);
                self.save_display_prefs();
            }
            Gesture::List(l) => {
                (e.display_prefs.list, e.page) = (l, 0);
                self.save_display_prefs();
            }
            Gesture::TurnPage(n) => {
                // The buttons only act on a book that is visible.
                e.range = None;
                let p = match screen {
                    Screen::Search => &mut e.search_page,
                    Screen::TbrArrange => &mut e.arrange_page,
                    Screen::TbrAdd => &mut e.addition_page,
                    _ => &mut e.page,
                };
                *p = p.saturating_add_signed(n as isize);
            }
            Gesture::Enter(i) => {
                let Some(name) = e.names_fr.get(i as usize).cloned() else { return };
                e.group = Some(if e.view == View::Authors { Group::Author(name) } else { Group::SeriesName(name) });
                e.page_before = std::mem::take(&mut e.page);
                // A series found through a filter opens in full.
                e.status = Status::Everything;
            }
            Gesture::LeaveGroup => {
                e.group = None;
                (e.page, e.status) = (e.page_before, Status::Everything);
            }
            Gesture::Tbr => {
                self.open_tab(Screen::Books);
                self.shelves.view = View::Tbr;
                self.ui.set_screen(Screen::Books);
            }
            Gesture::ArrangeTbr => {
                (e.range, e.arrange_page) = (None, 0);
                self.ui.set_screen(Screen::TbrArrange);
            }
            Gesture::AddToTbr => {
                (e.addition, e.addition_page) = ((Status::Unread, lib::SortOrder::Addition), 0);
                self.ui.set_screen(Screen::TbrAdd);
            }
            Gesture::Choose(i) => {
                e.range = self.books.get(i as usize).map(|l| l.path.clone()).filter(|c| e.range.as_ref() != Some(c));
                self.cause = Cause::Detail;
            }
            Gesture::MoveBy(n) => self.move_by(n),
            Gesture::Tick(i) => {
                let Some(l) = self.books.get(i as usize) else { return };
                if lib::status(&self.state, l) != Status::InProgress {
                    self.state.toggle_pile(&l.path);
                }
                self.cause = Cause::Detail;
            }
            Gesture::Act(i) => e.actions = Some(i as usize).filter(|i| *i < self.books.len()),
            Gesture::CloseActions => e.actions = None,
            Gesture::OpenDetails => {
                if let Some(i) = e.actions.take() {
                    self.opened = i;
                    self.before_card = self.ui.get_screen();
                    self.announce("");
                    self.ui.set_screen(Screen::Book);
                }
            }
            Gesture::TogglePile => {
                if let Some(l) = e.actions.take().and_then(|i| self.books.get(i)) {
                    self.state.toggle_pile(&l.path);
                }
            }
            Gesture::MarkRead(read_at) => {
                if let Some(l) = e.actions.take().and_then(|i| self.books.get(i)) {
                    self.state.advance(&l.path, |a| {
                        *a = if read_at {
                            Progress { finished: true, fraction: 1., ..a.clone() }
                        } else {
                            Default::default()
                        };
                    });
                    if read_at {
                        self.state.unpile(&l.path);
                    }
                }
            }
            Gesture::SearchFor => {
                e.before_search = Some(screen);
                e.for_tbr = screen == Screen::TbrAdd;
                (e.keyboard, e.search_page) = (true, 0);
                e.query.clear();
                self.ui.set_screen(Screen::Search);
            }
            Gesture::TypeKey(c) => {
                type_key(&mut e.query, &c);
                e.search_page = 0;
                self.cause = Cause::Detail;
            }
            Gesture::Erase => {
                e.query.pop();
                e.search_page = 0;
                self.cause = Cause::Detail;
            }
            Gesture::ClearAll => {
                e.query.clear();
                (e.keyboard, e.search_page) = (true, 0);
            }
            Gesture::Keyboard(m) => (e.keyboard, e.search_page) = (m, 0),
            Gesture::Change => {}
            Gesture::QuitSearch => {
                let screen = e.before_search.take().unwrap_or(Screen::Books);
                self.ui.set_screen(screen);
            }
        }
    }

    /// The chosen book stays chosen: one presses several times in a row to move it far.
    fn move_by(&mut self, n: i32) {
        let mut tbr: Vec<String> =
            lib::tbr(&self.books, &self.state).into_iter().map(|i| self.books[i].path.clone()).collect();
        let Some(i) = tbr.iter().position(|c| Some(c) == self.shelves.range.as_ref()) else { return };
        let book = tbr.remove(i);
        if n == 3 {
            self.shelves.range = None;
            self.state.unpile(&book);
            if tbr.is_empty() {
                self.ui.set_screen(Screen::Books);
            }
            return;
        }
        let j = match n {
            0 => 0,
            1 => i.saturating_sub(1),
            _ => (i + 1).min(tbr.len()),
        };
        tbr.insert(j, book);
        self.state.reorder(tbr);
        let per_page = self.arranged_lines();
        self.shelves.arrange_page = j / per_page;
        if i / per_page == j / per_page {
            self.cause = Cause::Detail;
        }
    }

    fn arranged_lines(&self) -> usize {
        (((self.mockup_size().1 - AROUND - VIEWS - BUTTONS - FOOTER) / ARRANGED_LINE) as usize).max(1)
    }

    fn save_display_prefs(&self) {
        self.shelves.display_prefs.save(&self.directories.data.join("display.json"));
    }

    /// Closes the actions panel: another screen, sleep or reading must not find it again.
    pub(super) fn close_actions(&mut self) {
        self.shelves.actions = None;
        self.ui.global::<Shelf>().set_actions(false);
    }

    pub(super) fn show_actions(&mut self) {
        let chosen = self.shelves.actions.map(|i| self.card(i, LIST_THUMBNAIL));
        let r = self.ui.global::<Shelf>();
        r.set_actions(chosen.is_some());
        r.set_actions_details(self.ui.get_screen() != Screen::Book);
        if let Some(f) = chosen {
            r.set_chosen(f);
        }
    }

    fn mockup_size(&self) -> (f32, f32) {
        let ((l, h), e) = (self.device.size(), self.view_window.scale_factor());
        (l as f32 / e, h as f32 / e)
    }

    /// Cover size in a grid, in mockup units, rounded to whole pixels.
    fn grid_cover(&self, place: f32) -> (f32, f32) {
        let e = self.view_window.scale_factor();
        let width = (self.mockup_size().0 - 48. - BETWEEN * (COLUMNS as f32 - 1.)) / COLUMNS as f32;
        let height = (width * 1.48).min((place + 12.) / 2. - BELOW_COVER);
        ((width * e).floor() / e, (height * e).floor() / e)
    }

    /// The home screen: the last book read in large, one or two sections, then the latest additions. A section without
    /// books is not shown, and "Up next" only comes if there is room left.
    pub(super) fn fill_home(&mut self) {
        let (wide, tall) = self.mockup_size();
        let e = self.view_window.scale_factor();
        let round_shape = |x: f32| (x * e).floor() / e;
        let place = tall - AROUND - OUTSIDE_COVERS;
        // Two covers must fit in one half, with a little air.
        let large = round_shape((place * 0.564).min(((wide - 48. - 24.) / 2. - 10.) * 0.75));
        let size = |h: f32| (h / 1.5, h);

        let in_progress = self.in_progress();
        self.ui.set_has_current(!in_progress.is_empty());
        if let Some(i) = in_progress.first() {
            let f = self.card(*i, (127., 190.));
            self.ui.set_current(f);
        }
        let others: Vec<usize> = in_progress.iter().skip(1).take(2).copied().collect();
        let tbr = lib::tbr(&self.books, &self.state);
        let count = tbr.len() as i32;
        let next_volume =
            if others.is_empty() || tbr.is_empty() { lib::next_volume(&self.books, &self.state) } else { None };
        let mut sections = vec![];
        if !others.is_empty() {
            sections.push((SectionKind::InProgress, others, String::new()));
        }
        if !tbr.is_empty() {
            sections.push((SectionKind::Tbr, tbr, String::new()));
        }
        if let Some((i, t)) = next_volume {
            sections.push((
                SectionKind::Next,
                vec![i],
                localized!("You finished volume {}.", "Tu as fini le tome {}.", number_label(t)),
            ));
        }

        let alone = sections.len() == 1;
        let views: Vec<_> = sections
            .into_iter()
            .map(|(kind, books, note)| {
                // Set back, the covers of the TBR pile get smaller and smaller.
                let heights = if kind == SectionKind::Tbr && !alone && books.len() > 1 {
                    vec![1., 0.88, 0.76]
                } else {
                    vec![1.; 4]
                };
                // A single book across the full width: its summary fills the line.
                let summary = if alone && books.len() == 1 && kind != SectionKind::InProgress {
                    self.summary(books[0]).split_whitespace().collect::<Vec<_>>().join(" ")
                } else {
                    String::new()
                };
                let cards = books.iter().zip(heights).map(|(i, k)| self.card(*i, size(large * k))).collect();
                Section { kind, books: model(cards), count, note: note.into(), summary: summary.into() }
            })
            .collect();
        let (small, number) = if views.is_empty() {
            // Two rows of four.
            (round_shape(((tall - AROUND - 268.) / 2.).min((wide - 48. - 54.) / 4. * 1.5)), 8)
        } else {
            (round_shape(place - large), 5)
        };
        let recents: Vec<_> = (0..self.books.len().min(number)).map(|i| self.card(i, size(small))).collect();
        self.ui.set_cover_height(large);
        self.ui.set_recents_height(small);
        self.ui.set_sections(ModelRc::new(VecModel::from(views)));
        self.ui.set_recents(model(recents));
    }

    /// Read from the book's file, then kept until another one is asked for.
    fn summary(&mut self, i: usize) -> &str {
        let l = &self.books[i];
        if self.shelves.summary.as_ref().is_none_or(|(c, _)| *c != l.path) {
            let text = books::summary(&self.directories.books, l).unwrap_or_default();
            self.shelves.summary = Some((l.path.clone(), text));
        }
        self.shelves.summary.as_ref().map(|(_, t)| t.as_str()).unwrap_or_default()
    }

    /// The part of `v` visible on this page. Brings the page back within bounds.
    fn page_of<T: Clone>(v: &[T], page: &mut usize, per_page: usize) -> (Vec<T>, Vec<T>, usize) {
        let pages = v.len().div_ceil(per_page).max(1);
        *page = (*page).min(pages - 1);
        let take_up = |p: usize| v.iter().skip(p * per_page).take(per_page).cloned().collect();
        (take_up(*page), take_up(*page + 1), pages)
    }

    pub(super) fn fill_shelves(&mut self) {
        let comic = self.ui.get_screen() == Screen::Comic;
        if self.shelves.view == View::Tbr {
            return self.fill_tbr();
        }
        let e = &self.shelves;
        let (view, status, DisplayPrefs { list, sort_order }) = (e.view, e.status, e.display_prefs);
        let group = e.group.clone();
        let with_settings = group.is_some() || view == View::Books || comic;
        let place = self.mockup_size().1 - AROUND - VIEWS - FOOTER - if with_settings { SETTINGS } else { 0. };
        let base = lib::base(&self.books, comic, group.as_ref());
        let counts = STATUSES.map(|s| {
            base.iter().filter(|i| s == Status::Everything || lib::status(&self.state, &self.books[**i]) == s).count()
                as i32
        });
        let cover = self.grid_cover(place);
        let per_page = match (view, list) {
            (View::Authors, _) if group.is_none() => (place / 60.) as usize,
            (View::SeriesList, _) if group.is_none() && !comic => (place / 85.) as usize,
            (_, true) => (place / 85.) as usize,
            _ => COLUMNS * ((place + 12.) / (cover.1 + BELOW_COVER)) as usize,
        }
        .max(1);

        let (mut cards, mut bundles) = (vec![], vec![]);
        let pages;
        let mut page = self.shelves.page;
        if group.is_some() || view == View::Books {
            let chosen_items = lib::choose(&self.books, &self.state, &base, status, sort_order, group.as_ref());
            let size = if list { LIST_THUMBNAIL } else { cover };
            let (here, after, n) = Self::page_of(&chosen_items, &mut page, per_page);
            pages = n;
            let as_series = matches!(group, Some(Group::SeriesName(_)));
            for i in here {
                let mut f = self.card(i, size);
                if let Some(t) = self.books[i].volume.filter(|_| as_series) {
                    f.detail = localized!("Volume {}", "Tome {}", number_label(t)).into();
                }
                cards.push(f);
            }
            self.prefetch(&after, size);
        } else {
            let all_of = match view {
                View::Authors => lib::authors(&self.books, &base),
                _ if comic => lib::series_list(&self.books, &self.state, &base, true, status, sort_order),
                _ => {
                    lib::series_list(&self.books, &self.state, &base, false, Status::Everything, lib::SortOrder::Title)
                }
            };
            let size = if comic && !list { (cover.0 - 8., cover.1 - 18.) } else { LIST_THUMBNAIL };
            let (here, after, n) = Self::page_of(&all_of, &mut page, per_page);
            pages = n;
            for (n, e) in here.iter().enumerate() {
                bundles.push(self.bundle(n, e, (view == View::SeriesList).then_some(size)));
            }
            self.shelves.names_fr = here.into_iter().map(|e| e.name).collect();
            if view == View::SeriesList {
                self.prefetch(&after.iter().map(|e| e.books[0]).collect::<Vec<_>>(), size);
            }
        }
        self.shelves.page = page;
        let r = self.ui.global::<Shelf>();
        r.set_books(model(cards));
        r.set_bundles(ModelRc::new(VecModel::from(bundles)));
        r.set_view(view as i32);
        r.set_group(match &group {
            Some(Group::Author(a)) if a.is_empty() => localized!("Unknown author", "Auteur inconnu").into(),
            Some(Group::Author(n) | Group::SeriesName(n)) => n.as_str().into(),
            None => "".into(),
        });
        r.set_sortable(!matches!(group, Some(Group::SeriesName(_))));
        r.set_list(list);
        r.set_status(index_of(&STATUSES, &status));
        r.set_sort_order(index_of(&SORT_ORDERS, &sort_order));
        r.set_counts(ModelRc::new(VecModel::from(counts.to_vec())));
        r.set_page(page as i32);
        r.set_pages(pages as i32);
        r.set_view_width(cover.0);
        r.set_view_height(cover.1);
    }

    /// Puts a page of these books in the interface, and returns the page number.
    fn place_at(&mut self, books: &[usize], mut page: usize, per_page: usize, size: (f32, f32)) -> usize {
        let (here, after, pages) = Self::page_of(books, &mut page, per_page);
        let cards: Vec<_> = here.into_iter().map(|i| self.card(i, size)).collect();
        self.prefetch(&after, size);
        let r = self.ui.global::<Shelf>();
        r.set_books(model(cards));
        r.set_first((page * per_page) as i32);
        r.set_page(page as i32);
        r.set_pages(pages as i32);
        r.set_tbr_count(lib::tbr(&self.books, &self.state).len() as i32);
        page
    }

    /// A page of covers below a line of settings: the TBR tab and the screen for adding books to it.
    fn place_grid(&mut self, books: &[usize], page: usize) -> usize {
        let place = self.mockup_size().1 - AROUND - VIEWS - FOOTER - SETTINGS;
        let cover = self.grid_cover(place);
        let per_page = COLUMNS * (((place + 12.) / (cover.1 + BELOW_COVER)) as usize).max(1);
        let page = self.place_at(books, page, per_page, cover);
        let r = self.ui.global::<Shelf>();
        r.set_view_width(cover.0);
        r.set_view_height(cover.1);
        page
    }

    fn fill_tbr(&mut self) {
        let tbr = lib::tbr(&self.books, &self.state);
        let list = self.shelves.display_prefs.list;
        self.shelves.page = if list {
            let place = self.mockup_size().1 - AROUND - VIEWS - FOOTER - SETTINGS;
            self.place_at(&tbr, self.shelves.page, ((place / 85.) as usize).max(1), LIST_THUMBNAIL)
        } else {
            self.place_grid(&tbr, self.shelves.page)
        };
        let r = self.ui.global::<Shelf>();
        r.set_bundles(Default::default());
        r.set_view(View::Tbr as i32);
        r.set_group("".into());
        r.set_list(list);
    }

    pub(super) fn fill_arranging(&mut self) {
        let tbr = lib::tbr(&self.books, &self.state);
        self.shelves.arrange_page =
            self.place_at(&tbr, self.shelves.arrange_page, self.arranged_lines(), ARRANGED_THUMBNAIL);
        let range = self.shelves.range.as_ref();
        let index_of = tbr.iter().position(|i| Some(&self.books[*i].path) == range);
        self.ui.global::<Shelf>().set_moved_index(index_of.map_or(-1, |r| r as i32));
    }

    pub(super) fn fill_additions(&mut self) {
        let (status, sort_order) = self.shelves.addition;
        let base: Vec<usize> =
            (0..self.books.len()).filter(|i| lib::status(&self.state, &self.books[*i]) != Status::InProgress).collect();
        let choose = |s| lib::choose(&self.books, &self.state, &base, s, sort_order, None);
        let counts = ADDITIONS.map(|s| choose(s).len() as i32);
        let chosen_items = choose(status);
        self.shelves.addition_page = self.place_grid(&chosen_items, self.shelves.addition_page);
        let r = self.ui.global::<Shelf>();
        r.set_status(index_of(&ADDITIONS, &status));
        r.set_sort_order(index_of(&SORT_ORDERS, &sort_order));
        r.set_counts(ModelRc::new(VecModel::from(counts.to_vec())));
    }

    /// Prepares the covers of the next page: turning the page finds them ready.
    fn prefetch(&mut self, books: &[usize], size: (f32, f32)) {
        let t = (self.px(size.0), self.px(size.1));
        for i in books {
            self.covers.prefetch(&self.books[*i], t);
        }
    }

    fn bundle(&mut self, n: usize, e: &lib::Bundle, image: Option<(f32, f32)>) -> ShownBundle {
        let number = e.books.len();
        let first = self.text_info(e.books[0]);
        let read_count = e.books.iter().filter(|i| lib::status(&self.state, &self.books[**i]) == Status::Read).count();
        let s = if number > 1 { "s" } else { "" };
        let count = match (e.standalone, image.is_some(), read_count) {
            (true, ..) => first.state.to_string(),
            (_, false, _) => localized!("{number} book{s}", "{number} livre{s}"),
            (_, _, 0) => localized!("{number} volume{s}", "{number} tome{s}"),
            (_, _, 1) => localized!("{number} volume{s}, 1 read", "{number} tome{s}, 1 lu"),
            _ => localized!("{number} volumes, {read_count} read", "{number} tomes, {read_count} lus"),
        };
        ShownBundle {
            id: if e.standalone { e.books[0] as i32 } else { n as i32 },
            name: if e.name.is_empty() {
                localized!("Unknown author", "Auteur inconnu").into()
            } else {
                e.name.as_str().into()
            },
            detail: first.author,
            count: count.into(),
            number: number as i32,
            standalone: e.standalone,
            cover: image.map(|t| self.card(e.books[0], t).cover).unwrap_or_default(),
        }
    }

    pub(super) fn fill_search(&mut self) {
        let found = lib::search_for(&self.books, &self.shelves.query);
        let keyboard = self.shelves.keyboard;
        let place = self.mockup_size().1 - SEARCH - if keyboard { KEYBOARD } else { FOOTER + 4. };
        let mut page = self.shelves.search_page;
        let (here, after, pages) = Self::page_of(&found, &mut page, ((place / FOUND_LINE) as usize).max(1));
        self.shelves.search_page = page;
        let cards: Vec<_> = here.into_iter().map(|i| self.card(i, LIST_THUMBNAIL)).collect();
        if !keyboard {
            self.prefetch(&after, LIST_THUMBNAIL);
        }
        let r = self.ui.global::<Shelf>();
        r.set_books(model(cards));
        r.set_page(page as i32);
        r.set_pages(pages as i32);
        r.set_keyboard(keyboard);
        r.set_for_tbr(self.shelves.for_tbr);
        r.set_tbr_count(lib::tbr(&self.books, &self.state).len() as i32);
        r.set_query(self.shelves.query.as_str().into());
        r.set_found(match found.len() {
            _ if self.shelves.query.trim().is_empty() => "".into(),
            0 => localized!("No books found", "Aucun livre trouvé").into(),
            1 => localized!("1 book found", "1 livre trouvé").into(),
            n => localized!("{n} books found", "{n} livres trouvés").into(),
        });
    }

    pub(super) fn fill_details(&mut self) {
        let f = self.card(self.opened, (146., 219.));
        self.ui.set_book(f);
        let summary = self.summary(self.opened).into();
        let l = &self.books[self.opened];
        let mut facts = vec![];
        let mut done = |name: String, value: String| facts.push(Fact { name: name.into(), value: value.into() });
        if let Some(s) = &l.series_name {
            done(
                localized!("Series", "Série"),
                l.volume.map_or(s.clone(), |t| localized!("{s}, volume {}", "{s}, tome {}", number_label(t))),
            );
        }
        done(localized!("Added", "Ajouté"), day(l.added));
        if let Some(a) = self.state.books.get(&l.path).filter(|a| a.read_at > 0) {
            done(localized!("Last read", "Dernière lecture"), day(a.read_at));
        }
        let format = match l.format {
            Format::Epub => "EPUB",
            Format::Cbz => "CBZ",
        };
        done(localized!("File", "Fichier"), format!("{format}, {}", weight(l.bytes)));
        let r = self.ui.global::<Shelf>();
        r.set_facts(ModelRc::new(VecModel::from(facts)));
        r.set_summary(summary);
    }
}

fn number_label(t: f32) -> String {
    decimal(t.to_string())
}

fn weight(bytes: u64) -> String {
    match bytes as f64 / 1e6 {
        megabytes if megabytes >= 10. => localized!("{megabytes:.0} MB", "{megabytes:.0} Mo"),
        megabytes if megabytes >= 0.1 => decimal(localized!("{megabytes:.1} MB", "{megabytes:.1} Mo")),
        _ => localized!("{} KB", "{} Ko", bytes.div_ceil(1000)),
    }
}

fn day(seconds: u64) -> String {
    const MONTH: [&str; 12] = [
        "janvier",
        "février",
        "mars",
        "avril",
        "mai",
        "juin",
        "juillet",
        "août",
        "septembre",
        "octobre",
        "novembre",
        "décembre",
    ];
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let date = |s: u64| {
        // SAFETY: `localtime_r` fills the structure it is given and keeps nothing.
        unsafe {
            let mut d: libc::tm = std::mem::zeroed();
            libc::localtime_r(&(s as _), &mut d);
            (d.tm_year, d.tm_mon, d.tm_mday)
        }
    };
    let (d, now_secs) = (date(seconds), now_secs());
    if d == date(now_secs) {
        localized!("today", "aujourd’hui")
    } else if d == date(now_secs.saturating_sub(86_400)) {
        localized!("yesterday", "hier")
    } else {
        let (month, year) = (d.1.clamp(0, 11) as usize, d.0 + 1900);
        if language::english() {
            return format!("{} {}, {year}", MONTHS[month], d.2);
        }
        let n = if d.2 == 1 { "1er".into() } else { d.2.to_string() };
        format!("le {n} {} {year}", MONTH[month])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn details_in_french() {
        language::set(language::Language::French);
        assert_eq!([number_label(2.), number_label(1.5)], ["2", "1,5"]);
        assert_eq!([weight(1_240_000), weight(52_000_000), weight(26_300)], ["1,2 Mo", "52 Mo", "27 Ko"]);
        assert_eq!(day(now_secs()), "aujourd’hui");
        assert_eq!(day(1_765_540_800), "le 12 décembre 2025");
    }
}
