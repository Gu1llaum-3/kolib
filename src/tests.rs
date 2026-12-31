//! Kolib as a whole, played with a finger on a screen of paper: see `walkthrough`.

mod games;

use super::*;
use ink::Mode;
use screenshots::{Paper, settle, tap};

/// Like a kepub: the language is only stated in the metadata, and the book imposes its style.
fn long_book(data: &std::path::Path, language: &str) -> std::path::PathBuf {
    use std::io::Write;
    let book = data.join(format!("long-{language}.epub"));
    let mut z = zip::ZipWriter::new(std::fs::File::create(&book).unwrap());
    let mut chapters = (String::new(), String::new());
    let mut files = vec![("mimetype".to_string(), "application/epub+zip".to_string())];
    // Varied: lines that are always the same would hide bad hyphenation.
    let words = "table troisième pouvoir montagne quatrième sombre patience agneau feuillage cherchaient voisine \
                extraordinaire riaient ménestrels tranquillement assiettes éblouissant"
        .split_whitespace()
        .collect::<Vec<_>>();
    for c in 0..6 {
        chapters.0 += &format!("<item id='c{c}' href='c{c}.xhtml' media-type='application/xhtml+xml'/>");
        chapters.1 += &format!("<itemref idref='c{c}'/>");
        let text: String = (0..30)
            .map(|p| {
                format!(
                    "<p><span class='koboSpan'>Paragraphe {p}. </span>{}</p>",
                    (0..60 + 12 * p).map(|i| words[i * (p + 3) % words.len()]).collect::<Vec<_>>().join(" ")
                )
            })
            .collect();
        let page = format!(
            "<html xmlns='http://www.w3.org/1999/xhtml'><head><style>p {{ text-align: justify }}</style></head><body><h1>{c}</h1>{text}</body></html>"
        );
        files.push((format!("c{c}.xhtml"), page));
    }
    // A map alone on its page, outside the table of contents: black on the left, white on the right.
    let card = image::GrayImage::from_fn(900, 600, |x, _| image::Luma([if x < 450 { 0 } else { 255 }]));
    let mut png = std::io::Cursor::new(vec![]);
    card.write_to(&mut png, image::ImageFormat::Png).unwrap();
    chapters.0 += "<item id='carte' href='carte.xhtml' media-type='application/xhtml+xml'/><item id='png' href='carte.png' media-type='image/png'/>";
    chapters.1 += "<itemref idref='carte'/>";
    files.push((
        "carte.xhtml".into(),
        "<html xmlns='http://www.w3.org/1999/xhtml'><body><div><img src='carte.png' alt=''/></div></body></html>"
            .into(),
    ));
    files.push(("META-INF/container.xml".into(), "<container xmlns='urn:oasis:names:tc:opendocument:xmlns:container' version='1.0'><rootfiles><rootfile full-path='l.opf' media-type='application/oebps-package+xml'/></rootfiles></container>".into()));
    files.push(("l.opf".into(), format!("<package xmlns='http://www.idpf.org/2007/opf' version='3.0'><metadata xmlns:dc='http://purl.org/dc/elements/1.1/'><dc:title>Long</dc:title><dc:language>{language}</dc:language></metadata><manifest><item id='nav' href='nav.xhtml' properties='nav' media-type='application/xhtml+xml'/>{}</manifest><spine>{}</spine></package>", chapters.0, chapters.1)));
    let links: String = (0..6).map(|c| format!("<li><a href='c{c}.xhtml'>Chapitre  {c}</a></li>")).collect();
    files.push(("nav.xhtml".into(), format!("<html xmlns='http://www.w3.org/1999/xhtml' xmlns:epub='http://www.idpf.org/2007/ops'><body><nav epub:type='toc'><ol>{links}</ol></nav></body></html>")));
    for (name, contents) in files {
        z.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(contents.as_bytes()).unwrap();
    }
    z.start_file("carte.png", zip::write::SimpleFileOptions::default()).unwrap();
    z.write_all(png.get_ref()).unwrap();
    z.finish().unwrap();
    book
}

/// Every page of a long book is found again by its position, including after a new layout.
/// Called by `walkthrough` rather than a separate test: crengine only supports one thread.
fn places_found_again(data: &std::path::Path) {
    let book = long_book(data, "fr");

    let open = |size| reading::Reading::open(&book, &data.join("engine"), size, 2., Default::default()).unwrap();
    let mut l = open((1080, 1440));
    assert!(l.pages > 20, "{} pages", l.pages);

    // The table of contents, then from one chapter to another.
    assert_eq!(l.chapters.len(), 6, "{:?}", l.chapters);
    assert_eq!((l.chapters[1].title.as_str(), l.chapters[0].page), ("Chapitre 1", 0));
    let start = l.chapters[2].page;
    l.page = start + 1;
    assert_eq!((l.chapter(), l.chapter_page(-1)), (Some(2), Some(start)));
    assert_eq!(l.chapter_page(1), Some(l.chapters[3].page));
    l.page = start;
    assert!(l.excerpt().paragraphs[0].starts_with('2'), "the title comes first: {:?}", l.excerpt().paragraphs[0]);
    assert_eq!(l.chapter_page(-1), Some(l.chapters[1].page));
    // For a page that is only an image, the original image; for the rest, the page.
    let last_one = l.pages - 1;
    assert_eq!((l.image_of(last_one), l.image_of(start)), (Some((900, 600)), None));
    let d = l.drawing(last_one);
    assert_eq!((d.l, d.h, d.grey[300 * 900 + 100], d.grey[300 * 900 + 800]), (900, 600, 0, 255));
    assert!(l.drawing(start).l < 1080, "a text page loses its white borders");
    assert_eq!(l.page, start, "looking at another page does not move the reading position");
    let mut page_lines = vec![];
    for p in 0..l.pages {
        l.page = p;
        page_lines.push(l.position().expect("one position per page"));
    }
    for (p, r) in page_lines.iter().enumerate() {
        l.go_to(Some(r), 0.);
        assert_eq!(l.page, p, "{r}");
    }
    l.page = start;
    assert!(l.first_words().starts_with("Paragraphe 0."), "{}", l.first_words());
    l.go_to(Some("/n/existe[9]/pas"), 0.5);
    assert!(l.page.abs_diff(l.pages / 2) <= 1, "failing that, the same proportion: {}", l.page);
    drop(l);

    // Change the size then go back: the same page, without drifting, even from a book already prepared.
    let mut l = open((1080, 1440));
    let mid_point = l.pages / 2;
    l.page = mid_point;
    let mut position = l.position();
    drop(l);
    for size in [30, 14, 25, 20] {
        let text = text::TextSettings { size, ..Default::default() };
        let mut l = reading::Reading::open(&book, &data.join("engine"), (1080, 1440), 2., text).unwrap();
        l.go_to(position.as_deref(), 0.);
        position = l.position();
        if size == 20 {
            assert_eq!(l.page, mid_point);
        } else {
            assert_ne!(l.pages, page_lines.len(), "size {size}");
        }
    }

    // The book's language decides the hyphenation: without it, French would be split like English.
    let english = long_book(data, "en");
    let pages = |book| -> Vec<_> {
        let mut l = reading::Reading::open(book, &data.join("engine"), (1080, 1440), 2., Default::default()).unwrap();
        (0..10)
            .map(|p| {
                l.page = p;
                l.draw()
            })
            .collect()
    };
    assert!(pages(&book) != pages(&english), "same hyphenation in French and English");

    // Without justification, line ends no longer align, even if the book imposes it.
    let mut l = open((1080, 1440));
    l.page = 2;
    let is_justified = l.draw();
    drop(l);
    let text = text::TextSettings { justified: false, ..Default::default() };
    let mut l = reading::Reading::open(&book, &data.join("engine"), (1080, 1440), 2., text).unwrap();
    l.page = 2;
    let right = |p: &[u8]| p.chunks(1080).filter(|r| r[985..1010].iter().any(|g| *g < 128)).count();
    let (j, g) = (right(&is_justified), right(&l.draw()));
    assert!(g * 2 < j, "ink at the right edge: {g} lines against {j}");
    drop(l);

    // Smaller page: the place stays at roughly the same proportion of the book.
    let mut small = open((800, 1000));
    let mid_point = page_lines.len() / 2;
    small.go_to(Some(&page_lines[mid_point]), 0.);
    let expected = mid_point as f32 / page_lines.len() as f32;
    assert!((small.fraction() - expected).abs() < 0.05, "{} instead of {expected}", small.fraction());
}

/// Search through the engine, and change font without redoing every book. Once `places_found_again` has passed.
fn located_matches(data: &std::path::Path) {
    let (book, engine) = (long_book(data, "fr"), data.join("engine"));
    let open = |text| reading::Reading::open(&book, &engine, (1080, 1440), 2., text).unwrap();
    let mut l = open(Default::default());
    let f = l.text_search();
    // Across the tag surrounding "Paragraphe 3.".
    let t = f.search_for("PARAGRAPHE 3 table");
    assert_eq!(t.len(), 6);
    for (c, p) in t.iter().enumerate() {
        let places = f.places(*p);
        assert_ne!(places[0], places[2], "on two pieces");
        l.page = l.match_page(places);
        assert_eq!(l.chapter(), Some(c));
        let (without, with) = (l.draw(), l.draw_match(places));
        let changed: Vec<_> = (0..without.len()).filter(|i| without[*i] != with[*i]).collect();
        assert!(changed.len() > 2000 && changed.len() < 40_000, "{} pixels", changed.len());
        assert!(changed.iter().all(|i| with[*i] == 255 - without[*i]));
    }
    let pages = l.pages;
    drop(l);

    // One more font in the list does not discard prepared books; choosing another one lays the book out again.
    let cache = || {
        let f = std::fs::read_dir(engine.join("cache")).unwrap().flatten();
        let mut f: Vec<_> = f.map(|f| (f.file_name(), f.metadata().unwrap().modified().unwrap())).collect();
        f.sort();
        f
    };
    let l = open(Default::default());
    let before = cache();
    assert!(!before.is_empty());
    let added = fonts::FontFace {
        name: "Bricolage Grotesque".into(),
        files: vec![std::path::absolute("fonts/BricolageGrotesque.ttf").unwrap()],
        advanced: false,
    };
    let name = l.font_name(&added, &engine, 20., (600, 100)).unwrap();
    assert!(name.iter().filter(|g| **g < 64).count() > 500, "the name is drawn");
    drop(l);
    assert_eq!(open(Default::default()).pages, pages);
    assert_eq!(cache(), before, "the book is not laid out again");
    let mut numbers = vec![pages];
    for font_face in fonts::builtin().into_iter().skip(1).chain([added]) {
        let p = open(text::TextSettings { font_face, ..Default::default() }).pages;
        assert!(!numbers.contains(&p), "{p} pages, already seen in {numbers:?}");
        numbers.push(p);
    }
    // A font removed from the Kobo gives way to Literata.
    let font_face = fonts::FontFace { name: "Partie".into(), files: vec!["/nulle/part.ttf".into()], advanced: true };
    assert_eq!(open(text::TextSettings { font_face, ..Default::default() }).pages, pages);
}

/// Choose a font, with the preview below. Starts from the page and returns to it.
fn chosen_font(a: &mut App<Paper>, data: &std::path::Path) {
    let is_chosen = || text::TextSettings::load(&data.join("text.json")).font_face;
    tap(a, 270., 360.);
    tap(a, 355., 68.);
    tap(a, 440., 136.);
    assert_eq!(a.panel(), Panel::FontFace);
    assert_eq!(a.font_names(), ["Literata", "Figtree", "Bioterata", "OpenDyslexic"]);
    let before = a.device.image.clone();
    tap(a, 150., 341.);
    assert_eq!(is_chosen().name, "OpenDyslexic");
    assert_ne!(before[1080 * 880..], a.device.image[1080 * 880..], "the preview follows the font");
    // Tapping the page applies it to the book.
    tap(a, 270., 650.);
    assert_eq!((a.screen(), a.panel()), (Screen::Reading, Panel::NoOne));
    tap(a, 270., 360.);
    tap(a, 355., 68.);
    tap(a, 440., 136.);
    tap(a, 150., 179.);
    tap(a, 30., 127.);
    assert_eq!((a.panel(), is_chosen().name.as_str()), (Panel::Text, "Literata"));
    tap(a, 270., 650.);
}

/// Search for a word in the open book, see its page, go back to where one was reading.
fn text_matches(a: &mut App<Paper>) {
    let page = a.device.image.clone();
    tap(a, 270., 360.);
    tap(a, 455., 68.);
    assert_eq!(a.panel(), Panel::Search);
    let key_width = (540. - 16.) / 10.;
    // "le"
    tap(a, 8. + key_width * 8.5, 720. - 276. + 54. * 2.5);
    assert_eq!(a.text_matches().0, 0, "one letter is not enough");
    tap(a, 8. + key_width * 2.5, 720. - 276. + 54. * 1.5);
    let (n, visible) = a.text_matches();
    assert!(n > 0 && !visible.is_empty(), "{n} passages");
    assert!(visible[0].contains("age "), "{visible:?}");
    tap(a, 200., 140.);
    assert_eq!(a.panel(), Panel::TextMatch);
    // The list, then the match again, and back to the starting page.
    tap(a, 60., 24.);
    assert_eq!((a.panel(), a.text_matches().0), (Panel::Search, n));
    tap(a, 200., 140.);
    tap(a, 460., 24.);
    assert_eq!((a.screen(), a.panel()), (Screen::Reading, Panel::NoOne));
    assert_eq!(page, a.device.image, "the page being read");
    // The search is kept; tapping the text stays on the page of the match.
    tap(a, 270., 360.);
    tap(a, 455., 68.);
    assert_eq!(a.text_matches().0, n);
    tap(a, 200., 140.);
    tap(a, 270., 360.);
    assert_eq!((a.screen(), a.panel()), (Screen::Reading, Panel::NoOne));
}

/// Every mix of started books, TBR pile and series: never an empty section. The previous state is restored.
fn homes(a: &mut App<Paper>) {
    let mut before = Default::default();
    a.with_state(|e| before = e.clone());
    let lighthouse = before.books.keys().find(|c| c.contains("Phare")).unwrap().clone();
    let pile = before.pile.clone();
    let mut look = |course: usize, tbr: usize, next_arg: bool| {
        let mut e = before.clone();
        e.pile = pile[..tbr].to_vec();
        let mut read_count: Vec<_> = e.books.iter().map(|(c, a)| (a.read_at, c.clone())).collect();
        read_count.sort();
        for (_, c) in read_count.into_iter().rev().skip(course) {
            e.books.remove(&c);
        }
        if next_arg {
            e.books.insert(lighthouse.clone(), books::state::Progress { finished: true, ..Default::default() });
        }
        a.with_state(|x| *x = e);
        let (p, recents) = a.home();
        (p.into_iter().map(|(g, l)| (g, l.len())).collect::<Vec<_>>(), recents)
    };
    use SectionKind::{InProgress, Next, Tbr};
    assert_eq!(look(3, 0, false), (vec![(InProgress, 2)], 5));
    assert_eq!(look(2, 0, true), (vec![(InProgress, 1), (Next, 1)], 5));
    assert_eq!(look(2, 3, true), (vec![(InProgress, 1), (Tbr, 3)], 5), "the next volume gives way");
    assert_eq!(look(1, 1, false), (vec![(Tbr, 1)], 5));
    assert_eq!(look(1, 3, true), (vec![(Tbr, 3), (Next, 1)], 5));
    assert_eq!(look(1, 0, true), (vec![(Next, 1)], 5));
    assert_eq!(look(1, 0, false), (vec![], 8));
    // The TBR pile only holds the book shown in large: it does not repeat it.
    a.with_state(|e| e.pile = e.books.keys().cloned().collect());
    assert_eq!(a.home(), (vec![], 8));
    a.with_state(|e| *e = before);
    settle(a);
}

/// Filter, sort, search, act on a book. Starts from the Books tab and returns to it, as at the start.
fn shelves(a: &mut App<Paper>, data: &std::path::Path) {
    use device::Event::{Lift, Press, Swipe};
    let state = || books::state::State::load(data.join("state.json"));
    let around_the_world = "Le Tour du monde en 80 jours";
    assert_eq!(a.displayed()[..2], [around_the_world, "Voyage au centre de la Terre"]);
    assert_eq!(a.displayed().len(), 8, "without the comics");

    // The three dots of the first book, then the details and back. It is started: no TBR pile, hence three actions.
    let (dots, action) = ((121., 338.), |n: usize| 567. + 58. * n as f32);
    tap(a, dots.0, dots.1);
    assert_eq!(a.actions().as_deref(), Some(around_the_world));
    tap(a, 200., action(0));
    assert_eq!((a.screen(), a.actions()), (Screen::Book, None));
    tap(a, 30., 70.);
    assert_eq!(a.screen(), Screen::Books);

    // A long press opens the same actions, finger still down, and does not start reading afterwards.
    let wait = |a: &mut App<Paper>| {
        std::thread::sleep(std::time::Duration::from_millis(520));
        settle(a);
    };
    a.device.to_play.extend([Press(160., 440.), Swipe(166., 444.)]);
    settle(a);
    assert_eq!(a.actions(), None);
    wait(a);
    assert_eq!(a.actions().as_deref(), Some(around_the_world));
    a.device.to_play.push_back(Lift(166., 444.));
    settle(a);
    assert_eq!((a.screen(), a.actions().is_some()), (Screen::Books, true));
    // Read, then unread again: the progress starts from zero.
    tap(a, 200., action(1));
    assert_eq!(a.actions(), None);
    let read_count = || state().books.values().filter(|a| a.finished).count();
    assert_eq!(read_count(), 1);
    tap(a, dots.0, dots.1);
    tap(a, 200., action(2));
    assert_eq!(read_count(), 0);
    // Never opened, it can go on the TBR pile. Add it to the pile, then take it off.
    let pile = state().pile.len();
    for expected in [pile + 1, pile] {
        tap(a, dots.0, dots.1);
        tap(a, 200., action(1));
        assert_eq!(state().pile.len(), expected);
    }
    // A sliding finger is not a long press, and tapping beside the panel closes it.
    a.device.to_play.extend([Press(160., 440.), Swipe(160., 520.)]);
    settle(a);
    wait(a);
    assert_eq!(a.actions(), None);
    a.device.to_play.push_back(Lift(900., 1360.));
    settle(a);
    tap(a, dots.0, dots.1);
    tap(a, 300., 120.);
    assert_eq!((a.screen(), a.actions()), (Screen::Books, None));

    // Filter: started books, then all. The open list lets nothing through underneath.
    tap(a, 40., 124.);
    tap(a, 300., 220.);
    assert_eq!(a.screen(), Screen::Books);
    tap(a, 40., 124.);
    tap(a, 80., 148. + 52. * 2.5);
    assert_eq!(a.displayed(), ["Carmilla"]);
    tap(a, 40., 124.);
    tap(a, 80., 148. + 26.);
    assert_eq!(a.displayed().len(), 8);
    // Sort by title, as a list, and find that choice again on the next launch.
    tap(a, 120., 124.);
    tap(a, 160., 148. + 52. * 2.5);
    tap(a, 495., 124.);
    assert_eq!(
        a.displayed(),
        ["Carmilla", "Le Fantôme de l’Opéra", "Frankenstein", "La Guerre des mondes", "La Machine à explorer le temps"]
    );
    tap(a, 495., 632.);
    assert_eq!(a.displayed()[0], around_the_world);
    let guard = library::DisplayPrefs::load(&data.join("display.json"));
    assert_eq!(guard, library::DisplayPrefs { list: true, sort_order: library::SortOrder::Title });

    // By author, then within a series, in volume order.
    tap(a, 110., 70.);
    assert_eq!(a.displayed()[..2], ["J. Sheridan Le Fanu", "Gaston Leroux"]);
    tap(a, 200., 94. + 30.);
    assert_eq!(a.displayed(), ["Carmilla"]);
    // Its summary overflows: it opens in full, on two pages, and each page is another screen.
    tap(a, 505., 196.);
    tap(a, 200., action(0));
    assert_eq!(a.screen(), Screen::Book);
    // Without the top bar: the time may change in between.
    let view = |a: &App<Paper>| a.device.image[1080 * 96..].to_vec();
    let mut views = vec![view(a)];
    for (x, y) in [(200., 380.), (500., 633.), (500., 633.), (30., 70.)] {
        tap(a, x, y);
        views.push(view(a));
    }
    assert!(views[0] != views[1] && views[1] != views[2], "unfolded, then page 2");
    // No line cut: white at the very bottom of the first page and at the very top of the second.
    let white_light = |v: &[u8], y: usize| v[1080 * (y - 96)..][..1080].iter().all(|g| *g == 255);
    let bottom = (1000..1218).rev().find(|y| !white_light(&views[1], *y - 1) || *y == 1000).unwrap();
    assert!(bottom < 1208 && white_light(&views[2], 213), "the last line ends at {bottom}");
    // Below the header: the smoothing of the arrow varies a little from one drawing to the next.
    let below = 1080 * (212 - 96);
    assert!(views[2] == views[3] && views[4][below..] == views[0][below..], "no page 3, then back to the details");
    tap(a, 30., 70.);
    assert_eq!((a.screen(), a.displayed()), (Screen::Books, vec!["Carmilla".into()]));
    tap(a, 30., 70.);
    tap(a, 200., 70.);
    assert_eq!(a.displayed(), ["Voyages extraordinaires"]);
    tap(a, 200., 130.);
    assert_eq!(a.displayed(), ["Voyage au centre de la Terre", "Vingt mille lieues sous les mers", around_the_world]);

    // Search, without accents, with a typo erased. "See all" puts the keyboard away.
    tap(a, 505., 70.);
    assert_eq!(a.screen(), Screen::Search);
    let key_width = |a: &mut App<Paper>, c: char| {
        let i = "1234567890azertyuiopqsdfghjklmwxcvbn".find(c).unwrap() as f32;
        tap(a, 8. + 52.4 * (i % 10. + 0.5), 438. + 6. + 54. * ((i / 10.).floor() + 0.5));
    };
    for c in "operaz".chars() {
        key_width(a, c);
    }
    assert!(a.displayed().is_empty());
    tap(a, 470., 438. + 195.);
    assert_eq!(a.displayed(), ["Le Fantôme de l’Opéra"]);
    tap(a, 490., 690.);
    tap(a, 505., 36.);
    for c in "phare".chars() {
        key_width(a, c);
    }
    assert_eq!(a.displayed(), ["Le Phare, tome 1", "Le Phare, tome 2"], "comics too");
    tap(a, 30., 36.);
    assert_eq!((a.screen(), a.displayed().len()), (Screen::Books, 3));

    // Comics have their own tab, opened on the series. A cover opens the comic.
    tap(a, 270., 690.);
    assert_eq!((a.screen(), a.displayed()), (Screen::Comic, vec!["Le Phare".into()]));
    tap(a, 200., 190.);
    assert_eq!(a.displayed(), ["Le Phare, tome 1", "Le Phare, tome 2"]);
    comic_pages(a, data);
    tap(a, 270., 690.);

    // As at the start: by date added, as covers.
    tap(a, 160., 690.);
    tap(a, 120., 124.);
    tap(a, 160., 148. + 26.);
    tap(a, 450., 124.);
    assert_eq!(a.displayed()[0], around_the_world);
}

/// Starts from the Books tab and returns to it.
fn automatic_sleep(a: &mut App<Paper>, data: &std::path::Path) {
    use std::time::Duration;
    let minutes = |n: u64| Duration::from_secs(n * 60);
    // Sleeping and waking each clean the whole screen.
    let asleep_book = |a: &mut App<Paper>, time_spent: Duration| {
        a.device.shown.clear();
        a.neglect(time_spent);
        settle(a);
        a.device.shown.iter().filter(|(_, m)| *m == Mode::Full).count() == 2
    };
    assert!(!asleep_book(a, minutes(9)));
    // A gesture restarts the count.
    a.neglect(minutes(9));
    tap(a, 200., 690.);
    assert!(!asleep_book(a, minutes(2)));
    assert!(asleep_book(a, minutes(10)));
    assert_eq!(a.screen(), Screen::Books);
    settle(a);
    assert!(!asleep_book(a, Duration::ZERO), "waking up restarts the countdown");

    // From the menu: never, then 5 minutes.
    tap(a, 490., 690.);
    tap(a, 200., 270.);
    tap(a, 400., 300. + 3.5 * 48.);
    assert_eq!(
        preferences::Preferences::load(&data.join("preferences.json")).sleep_mode,
        preferences::SleepDelay::Never
    );
    assert!(!asleep_book(a, minutes(600)));
    tap(a, 200., 270.);
    tap(a, 400., 300. + 0.5 * 48.);
    assert!(!asleep_book(a, minutes(4)) && asleep_book(a, minutes(5)));
    assert_eq!(a.screen(), Screen::Settings);
    tap(a, 200., 690.);
}

/// Starts from the Books tab and returns to it, in French.
fn in_english(a: &mut App<Paper>, data: &std::path::Path) {
    let language = || preferences::Preferences::load(&data.join("preferences.json")).language;
    tap(a, 490., 690.);
    let menu = a.device.image.clone();
    tap(a, 200., 338.);
    tap(a, 400., 368. + 1.5 * 48.);
    assert_eq!(language(), Some(language::Language::English));
    // The whole menu changes, without restarting Kolib.
    for (top, bottom) in [(180, 280), (320, 420), (440, 560), (960, 1040), (1330, 1420)] {
        assert_ne!(
            menu[top * 1080..bottom * 1080],
            a.device.image[top * 1080..bottom * 1080],
            "lines {top} to {bottom}"
        );
    }
    tap(a, 200., 690.);
    tap(a, 505., 70.);
    // The keyboard is in QWERTY: the start of the second row gives "q", then "w".
    tap(a, 34., 720. - 276. + 54. * 1.5);
    assert_eq!(a.found(), "No books found");
    tap(a, 30., 36.);
    tap(a, 490., 690.);
    tap(a, 200., 338.);
    tap(a, 400., 368. + 0.5 * 48.);
    assert_eq!(language(), Some(language::Language::French));
    // Letter smoothing varies a little from one drawing to the next, a changed word goes from black to white.
    let lines = 180 * 1080..1420 * 1080;
    let gap = menu[lines.clone()].iter().zip(&a.device.image[lines]).map(|(m, i)| m.abs_diff(*i)).max();
    assert!(gap < Some(100), "everything comes back: {gap:?}");
    tap(a, 200., 690.);
}

/// Read a comic: starts from its series and ends on the home screen; the previous state is restored.
fn comic_pages(a: &mut App<Paper>, data: &std::path::Path) {
    use device::Event::{Lift, Pinch, Press, Swipe};
    let state = || books::state::State::load(data.join("state.json"));
    let mut before = Default::default();
    a.with_state(|e| before = e.clone());
    let volume = a.path("Le Phare, tome 1");
    a.with_state(|e| drop(e.books.remove(&volume)));
    let play = |a: &mut App<Paper>, e: &[device::Event]| {
        a.device.to_play.extend(e.iter().copied());
        settle(a);
    };
    tap(a, 80., 220.);
    assert_eq!((a.screen(), a.panel()), (Screen::Reading, Panel::NoOne));
    let first = a.device.image.clone();
    a.device.shown.clear();
    tap(a, 500., 360.);
    assert!(a.device.shown.iter().any(|(_, m)| *m == Mode::Full), "a comic page clears the previous one");
    let second = a.device.image.clone();
    assert_ne!(second, first);
    assert_eq!(state().books[&volume].pages_left, Some(1));

    // A long press enlarges without turning the page; dragging moves it; "Full page" finds it unchanged.
    screenshots::press_down(a, 440., 560.);
    assert_eq!(a.panel(), Panel::Enlarged);
    let enlarged_view = a.device.image.clone();
    assert_ne!(enlarged_view, second);
    play(a, &[Press(400., 400.), Swipe(800., 800.), Lift(800., 800.)]);
    assert_eq!(a.panel(), Panel::Enlarged);
    assert_ne!(a.device.image, enlarged_view);
    tap(a, 60., 690.);
    assert_eq!((a.panel(), a.device.image == second), (Panel::NoOne, true));

    // Pinching enlarges too, and bringing the fingers together returns to the page.
    play(a, &[Press(500., 500.), Pinch(2.)]);
    assert_eq!(a.panel(), Panel::Enlarged);
    play(a, &[Press(500., 500.), Pinch(0.2)]);
    assert_eq!((a.panel(), a.device.image == second), (Panel::NoOne, true));

    // The menu, its settings, and back to the same page.
    tap(a, 270., 360.);
    assert_eq!(a.panel(), Panel::Menu);
    tap(a, 455., 68.);
    assert_eq!(a.screen(), Screen::PageSettings);
    tap(a, 40., 36.);
    assert_eq!((a.screen(), a.panel()), (Screen::Reading, Panel::NoOne));
    tap(a, 270., 360.);
    tap(a, 60., 68.);
    assert_eq!(a.screen(), Screen::Home);

    // Resumed on the same page, then the end: the comic is read, and its details open.
    tap(a, 270., 690.);
    tap(a, 200., 190.);
    tap(a, 80., 220.);
    assert!(a.device.image == second, "the same page");
    tap(a, 500., 360.);
    assert!(state().books[&volume].finished);
    tap(a, 500., 360.);
    assert_eq!(a.screen(), Screen::Book);
    a.with_state(|e| *e = before);
}

/// See the TBR pile, arrange it, fill it. Starts from the Books tab and returns to it; the previous state is restored.
fn reading_pile(a: &mut App<Paper>, data: &std::path::Path) {
    let mut before = Default::default();
    a.with_state(|e| before = e.clone());
    let state = || books::state::State::load(data.join("state.json"));
    let [frank, war, opera_key, carmilla] = ["Frankenstein", "La Guerre", "Le Fantôme", "Carmilla"].map(|m| a.path(m));
    a.with_state(|e| {
        e.pile = vec![frank.clone(), carmilla.clone(), war.clone(), opera_key.clone()];
        e.books.retain(|c, _| *c == carmilla);
    });
    let titles = ["Frankenstein", "La Guerre des mondes", "Le Fantôme de l’Opéra"];
    tap(a, 293., 70.);
    assert_eq!((a.screen(), a.displayed()), (Screen::Books, titles.map(String::from).to_vec()), "without Carmilla");

    // Arrange: with nothing chosen the buttons do not exist, then the chosen book moves several times in a row.
    for (x, list) in [(495., true), (450., false)] {
        tap(a, x, 124.);
        assert_eq!((a.displayed().len(), library::DisplayPrefs::load(&data.join("display.json")).list), (3, list));
    }
    tap(a, 225., 124.);
    assert_eq!((a.screen(), a.displayed().len()), (Screen::TbrArrange, 3));
    let button = |n: usize| (67. + 135. * n as f32, 570.);
    tap(a, button(3).0, button(3).1);
    assert_eq!(a.displayed().len(), 3);
    tap(a, 200., 130.);
    for _ in 0..3 {
        tap(a, button(2).0, button(2).1);
    }
    assert_eq!(a.displayed(), [titles[1], titles[2], titles[0]]);
    tap(a, button(1).0, button(1).1);
    assert_eq!(state().pile, [&war, &carmilla, &frank, &opera_key].map(Clone::clone), "Carmilla keeps its place");
    tap(a, button(0).0, button(0).1);
    tap(a, button(3).0, button(3).1);
    assert_eq!(a.displayed(), [titles[1], titles[2]]);
    tap(a, 490., 70.);
    assert_eq!((a.screen(), a.displayed().len()), (Screen::Books, 2));

    // Add: the unread ones, without the started book. Tapping a cover ticks it, then unticks it.
    tap(a, 351., 124.);
    assert_eq!(a.screen(), Screen::TbrAdd);
    assert!(!a.displayed().contains(&"Carmilla".into()));
    let place = a.displayed().iter().position(|t| t == titles[0]).unwrap();
    let (x, y) = (78. + 127. * (place % 4) as f32, 220. + 218. * (place / 4) as f32);
    for expected in [true, false] {
        tap(a, x, y);
        assert_eq!((a.screen(), state().pile.contains(&frank)), (Screen::TbrAdd, expected));
    }
    // Through the search. A started book does not respond there.
    tap(a, 401., 70.);
    assert_eq!(a.screen(), Screen::Search);
    let write = |a: &mut App<Paper>, word: &str| {
        for c in word.chars() {
            let i = "1234567890azertyuiopqsdfghjklmwxcvbn".find(c).unwrap() as f32;
            tap(a, 8. + 52.4 * (i % 10. + 0.5), 438. + 6. + 54. * ((i / 10.).floor() + 0.5));
        }
    };
    write(a, "frank");
    tap(a, 200., 144.);
    assert_eq!((a.screen(), state().pile.last()), (Screen::Search, Some(&frank)));
    tap(a, 490., 36.);
    write(a, "carm");
    let pile = state().pile;
    tap(a, 200., 144.);
    assert_eq!((a.screen(), a.displayed(), state().pile), (Screen::Search, vec!["Carmilla".into()], pile));
    tap(a, 30., 36.);
    assert_eq!(a.screen(), Screen::TbrAdd);
    tap(a, 490., 70.);
    assert_eq!(a.displayed(), [titles[1], titles[2], titles[0]]);

    // Marked as read, a book leaves the TBR pile. Once empty, it offers to add books.
    tap(a, 121., 338.);
    tap(a, 200., 625. + 58.);
    assert!(!state().pile.contains(&war));
    a.with_state(|e| e.pile.clear());
    settle(a);
    assert!(a.displayed().is_empty());
    tap(a, 100., 236.);
    assert_eq!(a.screen(), Screen::TbrAdd);
    a.with_state(|e| *e = before);
    tap(a, 160., 690.);
    assert_eq!((a.screen(), a.displayed().len()), (Screen::Books, 8));
}

/// A single test: Slint only accepts one device per program.
#[test]
fn walkthrough() {
    let data = std::env::temp_dir().join(format!("kolib-walkthrough-{}", std::process::id()));
    std::fs::create_dir_all(&data).unwrap();
    std::fs::copy("demo/state.json", data.join("state.json")).unwrap();
    // In French, where sentences are longer. `in_english` looks at the other language.
    std::fs::write(data.join("preferences.json"), "{\"language\":\"French\"}").unwrap();
    // Reliable dates: git does not keep those of files, and the order of additions depends on them.
    let books = data.join("books");
    std::fs::create_dir_all(&books).unwrap();
    let order =
        ["80 jours", "centre", "Phare, tome 1", "Frank", "Carmilla", "Guerre", "Machine", "Opéra", "mille", "tome 2"];
    for f in std::fs::read_dir("demo/books").unwrap().flatten() {
        let name = f.file_name().to_string_lossy().into_owned();
        let Some(day) = order.iter().position(|o| name.contains(o)) else { continue };
        std::fs::copy(f.path(), books.join(&name)).unwrap();
        let date = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_798_600_000 - 86_400 * day as u64);
        std::fs::File::options().write(true).open(books.join(&name)).unwrap().set_modified(date).unwrap();
    }
    let directories = Directories { books, data: data.clone() };
    let mut a = App::new(Paper::new((1080, 1440), 265.), directories).unwrap();
    settle(&mut a);
    assert_eq!(a.device.shown[0].1, Mode::Full, "the first screen clears the Kobo's");

    // The home screen: the current book is not repeated under "Reading". The TBR pile and recent books lead to their list.
    homes(&mut a);
    let (sections, recents) = a.home();
    let [(SectionKind::InProgress, others), (SectionKind::Tbr, tbr)] = &sections[..] else { panic!("{sections:?}") };
    assert_eq!(others, &["Carmilla", "Le Phare, tome 1"]);
    assert_eq!((tbr.len(), tbr[0].as_str(), recents), (3, "Frankenstein", 5));
    tap(&mut a, 480., 276.);
    assert_eq!((a.screen(), &a.displayed()), (Screen::Books, tbr));
    tap(&mut a, 60., 690.);
    tap(&mut a, 480., 48. + 262. + 164. + 22.);
    assert_eq!((a.screen(), a.displayed().len()), (Screen::Books, 8));
    tap(&mut a, 60., 690.);
    // "Reading" already shows everything: its title leads nowhere.
    tap(&mut a, 100., 276.);
    assert_eq!(a.screen(), Screen::Home);

    // The menu: "About" and the reading settings lead back to it.
    tap(&mut a, 490., 690.);
    tap(&mut a, 200., 470.);
    assert_eq!(a.screen(), Screen::About);
    tap(&mut a, 30., 70.);
    tap(&mut a, 200., 202.);
    assert_eq!(a.screen(), Screen::PageSettings);
    tap(&mut a, 60., 32.);
    assert_eq!(a.screen(), Screen::Settings);
    tap(&mut a, 60., 690.);

    // Tapping a tab: first the tab alone, in fast mode, then the screen without a flash.
    a.device.shown.clear();
    tap(&mut a, 200., 690.);
    assert_eq!(a.screen(), Screen::Books);
    let (z, m) = a.device.shown[0];
    assert_eq!(m, Mode::Fast);
    assert!(z.l <= 270 && z.y >= 1312, "only the tab changes: {z:?}");
    assert_eq!(a.device.shown[1].1, Mode::Interface);

    // The light also opens outside a book, and nothing has touched the lights so far.
    assert_eq!(a.device.light, None);
    tap(&mut a, 425., 24.);
    tap(&mut a, 478., 52. + 70.);
    assert_eq!(a.device.light, Some(light::Light { brightness: 4, warmth: 0 }));
    tap(&mut a, 40., 500.);
    assert_eq!(a.screen(), Screen::Books);

    shelves(&mut a, &data);
    reading_pile(&mut a, &data);

    // Tapping a cover opens the book: the page is sent in text mode.
    a.device.shown.clear();
    tap(&mut a, 80., 220.);
    assert_eq!(a.screen(), Screen::Reading);
    assert!(a.device.shown.iter().any(|(_, m)| matches!(m, Mode::Text | Mode::Full)));
    let fraction = |f: fn(&u8) -> bool| a.device.image.iter().filter(|g| f(g)).count() * 100 / a.device.image.len();
    assert!(fraction(|g| *g == 255) > 60, "the background is white");
    assert!(a.device.image.iter().filter(|g| **g < 64).count() > 2000, "and the page holds text");
    // The middle opens the menu, which closes when the page is tapped; "Home" leaves the book.
    tap(&mut a, 270., 360.);
    assert_eq!(a.panel(), Panel::Menu);
    tap(&mut a, 270., 360.);
    assert_eq!((a.screen(), a.panel()), (Screen::Reading, Panel::NoOne));
    tap(&mut a, 270., 360.);
    tap(&mut a, 60., 68.);
    assert_eq!(a.screen(), Screen::Home);
    places_found_again(&data);
    located_matches(&data);

    // Resuming from the home screen returns to it, and going past the last page finishes the book.
    tap(&mut a, 60., 690.);
    assert_eq!(a.screen(), Screen::Home);
    tap(&mut a, 200., 215.);
    assert_eq!(a.screen(), Screen::Reading);

    // The light follows the finger on the left edge, without turning the page or opening the menu, and is kept.
    use light::Light;
    let givens = a.device.light.unwrap();
    a.device.shown.clear();
    {
        use device::Event::{Lift, Press, Swipe};
        a.device.to_play.extend([Press(40., 900.), Swipe(44., 850.), Swipe(44., 724.), Lift(44., 724.)]);
    }
    settle(&mut a);
    assert_eq!((a.screen(), a.panel()), (Screen::Reading, Panel::NoOne));
    let wanted_page = Light { brightness: givens.brightness + 2, ..givens };
    assert_eq!(a.device.light, Some(wanted_page));
    assert_eq!(Light::load(&data.join("light.json")), Some(wanted_page));
    assert!(a.device.shown.is_empty(), "the screen does not move");
    // From the menu: the plus button, then the slider all the way.
    tap(&mut a, 270., 360.);
    tap(&mut a, 305., 68.);
    assert_eq!(a.panel(), Panel::Light);
    tap(&mut a, 478., 114. + 70.);
    assert_eq!(a.device.light.unwrap().brightness, wanted_page.brightness + 1);
    tap(&mut a, 425., 114. + 180.);
    assert_eq!(a.device.light.unwrap().warmth, 10);
    tap(&mut a, 270., 600.);
    assert_eq!(a.panel(), Panel::NoOne);

    // Swiping right goes back: at the start of the book, nothing moves, and above all no menu or details.
    let swipe_only = |a: &mut App<Paper>, de: f32, towards: f32| {
        use device::Event::{Lift, Press, Swipe};
        a.device.to_play.extend([Press(de, 900.), Swipe(towards, 900.), Lift(towards, 900.)]);
        settle(a);
    };
    swipe_only(&mut a, 420., 640.);
    assert_eq!((a.screen(), a.panel()), (Screen::Reading, Panel::NoOne));

    // Pinching enlarges, without touching the page below.
    let size = || text::TextSettings::load(&data.join("text.json")).size;
    a.device.to_play.extend([device::Event::Press(900., 900.), device::Event::Pinch(1.44)]);
    settle(&mut a);
    assert_eq!((a.screen(), a.panel(), size()), (Screen::Reading, Panel::NoOne, 24));
    a.device.to_play.extend([device::Event::Press(900., 900.), device::Event::Pinch(0.6944)]);
    settle(&mut a);
    assert_eq!(size(), 20);

    // Enlarge the text: the preview changes without touching the book, laid out again when leaving the panel.
    tap(&mut a, 270., 360.);
    tap(&mut a, 355., 68.);
    assert_eq!(a.panel(), Panel::Text);
    let before = a.device.image.clone();
    tap(&mut a, 485., 195.);
    assert_ne!(before[1080 * 812..], a.device.image[1080 * 812..], "the preview follows the size");
    tap(&mut a, 270., 600.);
    assert_eq!((a.screen(), a.panel()), (Screen::Reading, Panel::NoOne));
    assert_eq!(text::TextSettings::load(&data.join("text.json")).size, 21);

    chosen_font(&mut a, &data);
    text_matches(&mut a);

    // The table of contents covers the page and closes with its cross.
    tap(&mut a, 270., 360.);
    tap(&mut a, 405., 68.);
    assert_eq!(a.panel(), Panel::Toc);
    tap(&mut a, 495., 37.);
    assert_eq!(a.panel(), Panel::NoOne);

    // Bookmark the page from the menu, find it in its tab, then remove the bookmark.
    let bookmarks = || books::state::State::load(data.join("state.json")).bookmarks;
    let corner = |a: &App<Paper>| (0..60).filter(|y| a.device.image[y * 1080 + 1012] == 0).count();
    assert_eq!(corner(&a), 0);
    tap(&mut a, 270., 360.);
    tap(&mut a, 505., 68.);
    assert_eq!(a.panel(), Panel::Menu);
    let kept: Vec<_> = bookmarks().into_values().flatten().collect();
    assert_eq!(kept.len(), 1);
    assert!(kept[0].position.is_some() && !kept[0].text.is_empty(), "{kept:?}");
    tap(&mut a, 270., 360.);
    assert!(corner(&a) > 40, "the bookmark shows in the page corner");
    tap(&mut a, 270., 360.);
    tap(&mut a, 405., 68.);
    tap(&mut a, 200., 97.);
    tap(&mut a, 100., 180.);
    assert_eq!((a.screen(), a.panel()), (Screen::Reading, Panel::NoOne));
    assert!(corner(&a) > 40, "tapping the line goes back to the marked page");
    tap(&mut a, 270., 360.);
    tap(&mut a, 405., 68.);
    tap(&mut a, 200., 97.);
    tap(&mut a, 491., 180.);
    assert_eq!(a.panel(), Panel::Toc);
    assert!(bookmarks().is_empty());
    tap(&mut a, 495., 37.);
    assert_eq!(corner(&a), 0);

    // Pin the page, open it on top, enlarge it, rotate it, remove it then put it back.
    let pins = || books::state::State::load(data.join("state.json")).pins.into_values().flatten().count();
    let strip = 720. - 136. - 42.;
    tap(&mut a, 270., 360.);
    tap(&mut a, 60., strip);
    assert_eq!((a.panel(), pins()), (Panel::Menu, 1));
    tap(&mut a, 60., strip);
    assert_eq!(a.panel(), Panel::Pin);
    let before = a.device.image.clone();
    tap(&mut a, 180., 629.);
    assert_ne!(before, a.device.image, "agrandie");
    let before = a.device.image.clone();
    a.device.to_play.extend({
        use device::Event::{Lift, Press, Swipe};
        [Press(400., 600.), Swipe(700., 800.), Lift(700., 800.)]
    });
    settle(&mut a);
    assert_eq!(a.panel(), Panel::Pin);
    assert_ne!(before, a.device.image, "pulled");
    tap(&mut a, 540. - 20. - 81., 87.);
    let direction = || {
        let e = books::state::State::load(data.join("state.json")).pins;
        e.into_values().flatten().map(|m| m.quarter_turns).collect::<Vec<_>>()
    };
    assert_eq!(direction(), [1], "the direction is kept");
    let add_pin = (540. - 20. - 131., 87.);
    tap(&mut a, add_pin.0, add_pin.1);
    assert_eq!(pins(), 0);
    tap(&mut a, add_pin.0, add_pin.1);
    assert_eq!(direction(), [1], "even when pinning again");
    tap(&mut a, 540. - 20. - 31., 87.);
    assert_eq!((a.screen(), a.panel()), (Screen::Reading, Panel::NoOne));

    // The time and battery only appear with the menu. At 72%, 24 black pixels in a row out of the battery's 34.
    let line = |a: &App<Paper>| a.device.image[2 * 20 * 1080..][..1080].to_vec();
    assert!(line(&a)[..960].iter().all(|g| *g == 255), "nothing above the page");
    tap(&mut a, 270., 360.);
    let pile = line(&a)[860..960].split(|g| *g >= 64).map(<[u8]>::len).max();
    assert!((23..=25).contains(&pile.unwrap()), "{pile:?}");
    tap(&mut a, 270., 360.);

    // Swiping left goes forward, here past the last page.
    swipe_only(&mut a, 640., 420.);
    assert_eq!(a.screen(), Screen::Book);
    let state = books::state::State::load(data.join("state.json"));
    assert_eq!(state.books.values().filter(|a| a.finished).count(), 1);
    tap(&mut a, 200., 690.);

    // The reading settings are kept, and change where to tap.
    tap(&mut a, 480., 690.);
    games::sudoku(&mut a, &data);
    tap(&mut a, 200., 210.);
    assert_eq!(a.screen(), Screen::PageSettings);
    tap(&mut a, 400., 195.);
    tap(&mut a, 400., 220. + 48. * 2.5);
    tap(&mut a, 490., 687.);
    assert_eq!(a.screen(), Screen::GestureSettings);
    tap(&mut a, 24. + 47., 260.);
    tap(&mut a, 540. - 24. - 47., 260.);
    let c = preferences::Preferences::load(&data.join("preferences.json"));
    assert_eq!((c.top, c.bottom, c.zones), (preferences::PageLine::Nothing, preferences::PageLine::Book, 3));
    tap(&mut a, 60., 32.);
    assert_eq!(a.screen(), Screen::Settings);
    tap(&mut a, 60., 690.);
    tap(&mut a, 80., 130.);
    assert_eq!(a.screen(), Screen::Reading);
    // In three rows, the left edge at mid-height opens the menu instead of going back.
    tap(&mut a, 40., 360.);
    assert_eq!(a.panel(), Panel::Menu);

    // The same settings from the book: the bar disappears, and we return to the page.
    let black_at_bottom = |a: &App<Paper>| a.device.image[1080 * 1433..].iter().filter(|g| **g < 200).count();
    tap(&mut a, 40., 360.);
    assert!(black_at_bottom(&a) > 1000);
    tap(&mut a, 40., 360.);
    tap(&mut a, 255., 68.);
    assert_eq!((a.screen(), a.panel()), (Screen::PageSettings, Panel::NoOne));
    tap(&mut a, 200., 310.);
    tap(&mut a, 490., 687.);
    assert_eq!(a.screen(), Screen::GestureSettings);
    tap(&mut a, 60., 32.);
    assert_eq!((a.screen(), a.panel()), (Screen::Reading, Panel::NoOne));
    assert_eq!(black_at_bottom(&a), 0);
    tap(&mut a, 40., 360.);
    tap(&mut a, 60., 68.);
    tap(&mut a, 200., 690.);

    // Sleep shows a complete cover, waking cleans, and the previous screen is back.
    a.device.shown.clear();
    a.device.to_play.push_back(device::Event::Sleep);
    settle(&mut a);
    assert_eq!(a.screen(), Screen::Books);
    assert_eq!(a.device.shown.iter().filter(|(_, m)| *m == Mode::Full).count(), 2);
    assert_eq!(a.device.shown.len(), 2);

    // Plugged in during sleep, it shows it, follows the charge, then clears it once unplugged.
    a.device.shown.clear();
    let b = |charge, plugged_in| device::Battery { charge, plugged_in };
    a.device.asleep.extend([b(71, false), b(71, true), b(72, true), b(72, false)]);
    a.device.to_play.push_back(device::Event::Sleep);
    // 71% without power changes nothing on screen: the sleep stops there, the rest awaits the next one.
    settle(&mut a);
    assert_eq!((a.device.shown.len(), a.device.asleep.len()), (2, 3), "{:?}", a.device.shown);
    a.device.shown.clear();
    a.device.to_play.push_back(device::Event::Sleep);
    settle(&mut a);
    assert_eq!((a.device.shown.len(), a.device.asleep.len()), (5, 0), "{:?}", a.device.shown);
    assert!(a.device.shown[1..4].iter().all(|(z, _)| z.h < 200), "only the bottom of the screen changes");

    automatic_sleep(&mut a, &data);
    in_english(&mut a, &data);

    // At rest, nothing more is sent to the screen.
    a.device.shown.clear();
    for _ in 0..20 {
        a.turn();
    }
    assert!(a.device.shown.len() <= 1, "at most the time: {:?}", a.device.shown);
    std::fs::remove_dir_all(data).unwrap();
}
