//! What the Books and Comics tabs show: filters, sorting, grouping and search. No interface, so it can be tested.

use crate::books::{
    Book,
    state::{self, State},
};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::path::Path;

/// In tab order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Books,
    Authors,
    SeriesList,
    Tbr,
}

/// In the order of the "filter" list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Everything,
    Unread,
    InProgress,
    Read,
}

pub const STATUSES: [Status; 4] = [Status::Everything, Status::Unread, Status::InProgress, Status::Read];

/// In the order of the "sort" list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SortOrder {
    #[default]
    Addition,
    Reading,
    Title,
    Author,
}

pub const SORT_ORDERS: [SortOrder; 4] = [SortOrder::Addition, SortOrder::Reading, SortOrder::Title, SortOrder::Author];

/// What is kept from one launch to the next. Not the filter: a book would seem to have vanished.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DisplayPrefs {
    pub list: bool,
    pub sort_order: SortOrder,
}

impl DisplayPrefs {
    pub fn load(file_path: &Path) -> Self {
        std::fs::read(file_path).ok().and_then(|o| serde_json::from_slice(&o).ok()).unwrap_or_default()
    }

    pub fn save(&self, file_path: &Path) {
        if let Err(e) = state::write(file_path, self) {
            eprintln!("Book display not saved: {e}");
        }
    }
}

/// An author or a series, once opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Group {
    Author(String),
    SeriesName(String),
}

/// An author or a series in its list. The first volume comes first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bundle {
    pub name: String,
    pub books: Vec<usize>,
    /// A standalone comic, listed among the series so that it is not lost there.
    pub standalone: bool,
}

/// Without accents, capitals or punctuation: "epopee" finds "L’Épopée".
pub fn flatten_text(s: &str) -> String {
    simplify(s.chars(), |_, _| {})
}

/// Same, with the index of the original character for each byte of the result.
pub fn flatten_with_positions(s: &[char]) -> (String, Vec<usize>) {
    let mut places = vec![];
    let o = simplify(s.iter().copied(), |index, length| places.resize(length, index));
    (o, places)
}

/// `note_down` receives the index of each character and the length of the result once that character is added.
fn simplify(s: impl Iterator<Item = char>, mut note_down: impl FnMut(usize, usize)) -> String {
    let mut o = String::new();
    for (index, c) in s.enumerate().flat_map(|(i, c)| c.to_lowercase().map(move |c| (i, c))) {
        let simple = match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => "a",
            'ç' => "c",
            'è' | 'é' | 'ê' | 'ë' => "e",
            'ì' | 'í' | 'î' | 'ï' => "i",
            'ñ' => "n",
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' => "o",
            'ù' | 'ú' | 'û' | 'ü' => "u",
            'ý' | 'ÿ' => "y",
            'œ' => "oe",
            'æ' => "ae",
            // An accent written separately, as macOS does in file names.
            '\u{300}'..='\u{36f}' => "",
            // Invisible in the middle of a word: soft hyphen, zero-width space.
            '\u{ad}' | '\u{200b}'..='\u{200d}' | '\u{2060}' | '\u{feff}' => "",
            c if c.is_alphanumeric() => {
                o.push(c);
                note_down(index, o.len());
                continue;
            }
            _ => " ",
        };
        if simple != " " || !(o.is_empty() || o.ends_with(' ')) {
            o.push_str(simple);
            note_down(index, o.len());
        }
    }
    o.truncate(o.trim_end().len());
    o
}

/// A title is sorted without its article, as in a bookshop.
fn title_key(title: &str) -> String {
    let t = flatten_text(title);
    for a in ["le ", "la ", "les ", "l ", "un ", "une ", "the "] {
        if let Some(rest) = t.strip_prefix(a).filter(|r| !r.is_empty()) {
            return rest.into();
        }
    }
    t
}

/// By surname, taken to be the last word. Unknown authors at the end.
fn author_key(author: &str) -> (bool, String, String) {
    let a = flatten_text(author);
    (a.is_empty(), a.rsplit(' ').next().unwrap_or_default().into(), a)
}

fn volume_key(l: &Book) -> (i64, String) {
    (l.volume.map_or(i64::MAX, |t| (t * 100.) as i64), flatten_text(&l.title))
}

pub fn status(state: &State, l: &Book) -> Status {
    match state.books.get(&l.path) {
        Some(a) if a.finished => Status::Read,
        Some(a) if a.read_at > 0 => Status::InProgress,
        _ => Status::Unread,
    }
}

fn guard(state: &State, l: &Book, wanted: Status) -> bool {
    wanted == Status::Everything || status(state, l) == wanted
}

fn reading(state: &State, l: &Book) -> u64 {
    state.books.get(&l.path).map_or(0, |a| a.read_at)
}

/// The books of a tab or a group, before any filter.
pub fn base(books: &[Book], comic: bool, group: Option<&Group>) -> Vec<usize> {
    let same_items = |wanted: &str, l: &Book, name: Option<&str>| {
        l.comic == comic && name.map(flatten_text).as_deref() == Some(wanted)
    };
    let choose = |f: &dyn Fn(&Book) -> bool| (0..books.len()).filter(|i| f(&books[*i])).collect();
    match group {
        None => choose(&|l| l.comic == comic),
        Some(Group::Author(a)) => {
            let a = flatten_text(a);
            choose(&|l| same_items(&a, l, Some(&l.author)))
        }
        Some(Group::SeriesName(s)) => {
            let s = flatten_text(s);
            choose(&|l| same_items(&s, l, l.series_name.as_deref()))
        }
    }
}

/// The TBR pile, books and comics, in the chosen order. A started book is no longer there, but its place awaits it.
pub fn tbr(books: &[Book], state: &State) -> Vec<usize> {
    state
        .pile
        .iter()
        .filter_map(|c| books.iter().position(|l| l.path == *c))
        .filter(|i| status(state, &books[*i]) != Status::InProgress)
        .collect()
}

/// Filters and sorts. A series reads in volume order.
pub fn choose(
    books: &[Book],
    state: &State,
    base: &[usize],
    wanted: Status,
    sort_order: SortOrder,
    group: Option<&Group>,
) -> Vec<usize> {
    let mut v: Vec<usize> = base.iter().copied().filter(|i| guard(state, &books[*i], wanted)).collect();
    match group {
        Some(Group::SeriesName(_)) => v.sort_by_cached_key(|i| volume_key(&books[*i])),
        _ => match sort_order {
            SortOrder::Addition => v.sort_by_key(|i| Reverse(books[*i].added)),
            SortOrder::Reading => v.sort_by_key(|i| Reverse(reading(state, &books[*i]))),
            SortOrder::Title => v.sort_by_cached_key(|i| title_key(&books[*i].title)),
            SortOrder::Author => v.sort_by_cached_key(|i| (author_key(&books[*i].author), title_key(&books[*i].title))),
        },
    }
    v
}

fn grouper<'a>(books: &'a [Book], base: &[usize], name: impl Fn(&'a Book) -> Option<&'a str>) -> Vec<Bundle> {
    let mut groups: BTreeMap<String, Bundle> = BTreeMap::new();
    for i in base {
        if let Some(n) = name(&books[*i]) {
            groups
                .entry(flatten_text(n))
                .or_insert_with(|| Bundle { name: n.into(), books: vec![], standalone: false })
                .books
                .push(*i);
        }
    }
    groups.into_values().collect()
}

pub fn authors(books: &[Book], base: &[usize]) -> Vec<Bundle> {
    let mut v = grouper(books, base, |l| Some(&l.author));
    v.sort_by_cached_key(|e| author_key(&e.name));
    v
}

/// The volume after the last finished one of a series, and the latter's number. The most recently read series wins.
/// None if that volume is started or on the TBR pile, as the home screen already shows it, or if one is missing between.
pub fn next_volume(books: &[Book], state: &State) -> Option<(usize, f32)> {
    let state_of = |i: usize| state.books.get(&books[i].path);
    // Grouping hundreds of books is pointless as long as no volume is finished.
    if !(0..books.len()).any(|i| books[i].volume.is_some() && state_of(i).is_some_and(|a| a.finished)) {
        return None;
    }
    [false, true]
        .into_iter()
        .flat_map(|comic| {
            let base = base(books, comic, None);
            series_list(books, state, &base, false, Status::Everything, SortOrder::Title)
        })
        .filter_map(|s| {
            let finished =
                *s.books.iter().rfind(|i| books[**i].volume.is_some() && state_of(**i).is_some_and(|a| a.finished))?;
            let t = books[finished].volume?;
            let i = *s.books.iter().find(|i| books[**i].volume.is_some_and(|n| n > t))?;
            let free = state_of(i).is_none_or(|a| a.read_at == 0) && !state.pile.contains(&books[i].path);
            (free && books[i].volume? - t <= 1.).then_some((state_of(finished)?.read_at, i, t))
        })
        .max_by_key(|(read_at, ..)| *read_at)
        .map(|(_, i, t)| (i, t))
}

/// `standalones` adds the standalone books. A series stays whole if a single one of its volumes passes the filter.
pub fn series_list(
    books: &[Book],
    state: &State,
    base: &[usize],
    standalones: bool,
    wanted: Status,
    sort_order: SortOrder,
) -> Vec<Bundle> {
    let mut v = grouper(books, base, |l| l.series_name.as_deref());
    for e in &mut v {
        e.books.sort_by_cached_key(|i| volume_key(&books[*i]));
    }
    if standalones {
        v.extend(base.iter().filter(|i| books[**i].series_name.is_none()).map(|i| Bundle {
            name: books[*i].title.clone(),
            books: vec![*i],
            standalone: true,
        }));
    }
    v.retain(|e| e.books.iter().any(|i| guard(state, &books[*i], wanted)));
    let latest =
        |e: &Bundle, f: &dyn Fn(&Book) -> u64| Reverse(e.books.iter().map(|i| f(&books[*i])).max().unwrap_or_default());
    match sort_order {
        SortOrder::Addition => v.sort_by_key(|e| latest(e, &|l| l.added)),
        SortOrder::Reading => v.sort_by_key(|e| latest(e, &|l| reading(state, l))),
        SortOrder::Title => v.sort_by_cached_key(|e| title_key(&e.name)),
        SortOrder::Author => v.sort_by_cached_key(|e| (author_key(&books[e.books[0]].author), title_key(&e.name))),
    }
    v
}

/// Each word typed must be in the title, the author or the series. Titles starting that way come first.
pub fn search_for(books: &[Book], query: &str) -> Vec<usize> {
    let r = flatten_text(query);
    if r.is_empty() {
        return vec![];
    }
    let mut v: Vec<(bool, String, usize)> = books
        .iter()
        .enumerate()
        .filter_map(|(i, l)| {
            let everything =
                flatten_text(&format!("{} {} {}", l.title, l.author, l.series_name.as_deref().unwrap_or_default()));
            let title = title_key(&l.title);
            r.split(' ').all(|m| everything.contains(m)).then(|| (!title.starts_with(&r), title, i))
        })
        .collect();
    v.sort();
    v.into_iter().map(|(_, _, i)| i).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::books::{Format, state::Progress};

    fn book(title: &str, author: &str, series_name: Option<(&str, f32)>, added: u64, comic: bool) -> Book {
        Book {
            path: title.into(),
            title: title.into(),
            author: author.into(),
            series_name: series_name.map(|s| s.0.into()),
            volume: series_name.map(|s| s.1),
            comic,
            format: Format::Epub,
            added,
            bytes: 0,
            cover: None,
        }
    }

    fn radius() -> (Vec<Book>, State) {
        let l = vec![
            book("L’Aube", "Anne Martin", Some(("L’Épopée", 2.)), 50, false),
            book("Fables", "Anne Martin", Some(("L'Epopee", 1.)), 40, false),
            book("Le Coq", "Luc Bernard", None, 60, false),
            book("Brindille", "Anne Martin", Some(("L’Épopée", 3.)), 30, false),
            book("Sans nom", "", None, 10, false),
            book("Brume, tome 10", "", Some(("Brume", 10.)), 20, true),
            book("Brume, tome 2", "", Some(("Brume", 2.)), 70, true),
            book("Seule", "", None, 45, true),
        ];
        let mut e = State::default();
        e.books.insert("Fables".into(), Progress { finished: true, read_at: 5, fraction: 1., ..Default::default() });
        e.books.insert("L’Aube".into(), Progress { read_at: 9, fraction: 0.2, ..Default::default() });
        e.pile = vec!["Seule".into(), "Brindille".into(), "Disparu".into()];
        (l, e)
    }

    #[test]
    fn filters_and_sorts() {
        let (l, e) = radius();
        let b = base(&l, false, None);
        let v = |s, t| choose(&l, &e, &b, s, t, None);
        assert_eq!(v(Status::Everything, SortOrder::Addition), [2, 0, 1, 3, 4]);
        assert_eq!(v(Status::Everything, SortOrder::Reading)[..2], [0, 1]);
        assert_eq!(v(Status::Everything, SortOrder::Title), [0, 3, 2, 1, 4], "\"L’Aube\" is filed under A");
        assert_eq!(v(Status::Everything, SortOrder::Author), [2, 0, 3, 1, 4], "by surname, unknown at the end");
        assert_eq!(
            (v(Status::Read, SortOrder::Addition), v(Status::InProgress, SortOrder::Addition)),
            (vec![1], vec![0])
        );
        assert_eq!(v(Status::Unread, SortOrder::Addition), [2, 3, 4]);
    }

    #[test]
    fn groups_books() {
        let (l, e) = radius();
        let b = base(&l, false, None);
        let names_fr = |v: &[Bundle]| v.iter().map(|e| (e.name.clone(), e.books.len())).collect::<Vec<_>>();
        let a = authors(&l, &b);
        assert_eq!(names_fr(&a), [("Luc Bernard".into(), 1), ("Anne Martin".into(), 3), (String::new(), 1)]);
        // Two ways of writing the same series make only one, in volume order.
        let s = series_list(&l, &e, &b, false, Status::Everything, SortOrder::Title);
        assert_eq!((s.len(), &s[0].books[..]), (1, &[1, 0, 3][..]));
        let g = Group::SeriesName(s[0].name.clone());
        let b = base(&l, false, Some(&g));
        assert_eq!(choose(&l, &e, &b, Status::Everything, SortOrder::Addition, Some(&g)), [1, 0, 3]);
        let b = base(&l, false, Some(&Group::Author(String::new())));
        assert_eq!(b, [4], "without the comics");

        // Standalone comics stay visible, and volume 10 comes after 2.
        let b = base(&l, true, None);
        let s = series_list(&l, &e, &b, true, Status::Everything, SortOrder::Addition);
        assert_eq!(names_fr(&s), [("Brume".into(), 2), ("Seule".into(), 1)]);
        assert_eq!((&s[0].books[..], s[0].standalone, s[1].standalone), (&[6, 5][..], false, true));

        // The pile mixes books and comics, in the chosen order, without the books that have vanished.
        assert_eq!(tbr(&l, &e), [7, 3]);
    }

    #[test]
    fn a_started_book_leaves_the_tbr_and_keeps_its_place() {
        let (l, mut e) = radius();
        e.pile = ["Seule", "L’Aube", "Fables", "Disparu", "Brindille"].map(Into::into).to_vec();
        assert_eq!(tbr(&l, &e), [7, 1, 3], "\"L’Aube\" is started, \"Fables\" is finished but to be read again");
        e.reorder(["Brindille", "Seule", "Fables"].map(Into::into).to_vec());
        assert_eq!(e.pile, ["Brindille", "L’Aube", "Seule", "Disparu", "Fables"]);
        e.books.remove("L’Aube");
        assert_eq!(tbr(&l, &e), [3, 0, 7, 1]);
    }

    #[test]
    fn offers_the_next_volume() {
        let (l, mut e) = radius();
        let finished = |read_at| Progress { finished: true, read_at, fraction: 1., ..Default::default() };
        assert_eq!(next_volume(&l, &e), None, "volume 2 is started");
        e.books.insert("L’Aube".into(), finished(9));
        assert_eq!(next_volume(&l, &e), None, "volume 3 is in the pile");
        e.pile.clear();
        assert_eq!(next_volume(&l, &e), Some((3, 2.)));
        e.books.insert("Brume, tome 2".into(), finished(20));
        assert_eq!(next_volume(&l, &e), Some((3, 2.)), "from volume 2 to 10, some are missing");
        let mut l = l;
        l[5].volume = Some(3.);
        assert_eq!(next_volume(&l, &e), Some((5, 2.)), "the series read last, comics included");
        e.books.insert("Brume, tome 10".into(), finished(30));
        assert_eq!(next_volume(&l, &e), Some((3, 2.)), "a finished series has no next volume");
        assert_eq!(next_volume(&l, &State::default()), None);
    }

    #[test]
    fn searches_without_accents() {
        let (l, _) = radius();
        assert_eq!(flatten_text("  L’Œuvre, d’e\u{301}té !"), "l oeuvre d ete");
        assert_eq!(search_for(&l, "epopee"), [0, 3, 1]);
        assert_eq!(search_for(&l, "mart fab"), [1]);
        assert_eq!(search_for(&l, "l'aube"), [0]);
        assert_eq!(search_for(&l, "br"), [3, 5, 6], "titles starting this way, then by title");
        assert!(search_for(&l, " ’ ").is_empty() && search_for(&l, "zzz").is_empty());
    }
}
