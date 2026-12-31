//! Reading an EPUB or a CBZ: both are zip archives.

use super::Format;
use std::error::Error;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;
use zip::ZipArchive;

type Res<T> = Result<T, Box<dyn Error>>;
type Zip = ZipArchive<BufReader<File>>;

/// A heavier cover would run the reader out of memory (512 MB in all).
const LIMIT: u64 = 32 * 1024 * 1024;

#[derive(Default)]
pub struct Info {
    pub title: Option<String>,
    pub author: Option<String>,
    pub series_name: Option<String>,
    pub volume: Option<f32>,
    pub comic: bool,
    pub cover: Option<String>,
}

fn open(p: &Path) -> Res<Zip> {
    Ok(ZipArchive::new(BufReader::new(File::open(p)?))?)
}

fn extract(z: &mut Zip, entry_name: &str) -> Res<Vec<u8>> {
    let f = z.by_name(entry_name)?;
    if f.size() > LIMIT {
        return Err("fichier trop gros".into());
    }
    let mut bytes = vec![];
    // The announced size may lie: the read is bounded too.
    f.take(LIMIT).read_to_end(&mut bytes)?;
    Ok(bytes)
}

pub fn read(p: &Path, entry_name: &str) -> Res<Vec<u8>> {
    extract(&mut open(p)?, entry_name)
}

pub fn info(p: &Path, format: Format) -> Res<Info> {
    let mut z = open(p)?;
    match format {
        Format::Epub => epub(&mut z),
        Format::Cbz => {
            let pages = images(&z);
            let mut info = comic_info(&mut z).unwrap_or_default();
            info.cover = pages.into_iter().next();
            Ok(info)
        }
    }
}

/// The pages of a comic, in reading order.
pub fn comic_pages(p: &Path) -> Res<Vec<String>> {
    Ok(images(&open(p)?))
}

fn images(z: &Zip) -> Vec<String> {
    let mut names_fr: Vec<String> =
        z.file_names().flatten().filter(|n| is_image(n) && !n.starts_with("__MACOSX")).map(Into::into).collect();
    names_fr.sort_by_cached_key(|n| natural_key(n));
    names_fr
}

/// Numbers count for their value: page 2 comes before page 10, even without leading zeros.
fn natural_key(entry_name: &str) -> Vec<(String, u64)> {
    let mut pieces = vec![];
    let mut rest = entry_name;
    while !rest.is_empty() {
        let words = rest.find(|c: char| c.is_ascii_digit()).unwrap_or(rest.len());
        let (text, following) = rest.split_at(words);
        let digits = following.find(|c: char| !c.is_ascii_digit()).unwrap_or(following.len());
        let (number, following) = following.split_at(digits);
        pieces.push((text.to_lowercase(), number.parse().unwrap_or(0)));
        rest = following;
    }
    pieces
}

/// The information file ComicRack and similar tools slip into the archive, when it is there.
fn comicinfo(z: &mut Zip) -> Option<String> {
    let entry_name = z.file_names().flatten().find(|n| n.to_lowercase().ends_with("comicinfo.xml"))?.to_string();
    Some(String::from_utf8_lossy(&extract(z, &entry_name).ok()?).into_owned())
}

fn comic_info(z: &mut Zip) -> Option<Info> {
    let text = comicinfo(z)?;
    let doc = roxmltree::Document::parse(text.trim_start_matches('\u{feff}')).ok()?;
    Some(Info {
        title: contents(&doc, "Title"),
        author: contents(&doc, "Writer").map(|a| author_name(&a)),
        series_name: contents(&doc, "Series"),
        volume: contents(&doc, "Number").and_then(|n| number(&n)),
        ..Default::default()
    })
}

/// The text of the first tag with this name, whitespace collapsed.
fn contents(doc: &roxmltree::Document, tag: &str) -> Option<String> {
    let n = doc.descendants().find(|n| n.tag_name().name() == tag)?;
    collapse_spaces(&n.descendants().filter(|d| d.is_text()).filter_map(|d| d.text()).collect::<String>())
}

fn collapse_spaces(s: &str) -> Option<String> {
    Some(s.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|t| !t.is_empty())
}

fn number(s: &str) -> Option<f32> {
    s.trim().replace(',', ".").parse().ok().filter(|n: &f32| n.is_finite())
}

/// "Dick, Philip K." and "Philip K. Dick" are the same person.
fn author_name(a: &str) -> String {
    match a.split_once(',') {
        Some((entry_name, first_name))
            if !first_name.contains(',')
                && !first_name.trim().is_empty()
                && !first_name.trim().to_lowercase().starts_with("jr") =>
        {
            format!("{} {}", first_name.trim(), entry_name.trim())
        }
        _ => a.into(),
    }
}

pub fn summary(p: &Path, format: Format) -> Res<Option<String>> {
    let mut z = open(p)?;
    let (text, tag) = match format {
        Format::Epub => (opf(&mut z)?.1, "description"),
        Format::Cbz => (comicinfo(&mut z).ok_or("no metadata")?, "Summary"),
    };
    let doc = roxmltree::Document::parse_with_options(text.trim_start_matches('\u{feff}'), options())?;
    let raw = doc
        .descendants()
        .find(|n| n.tag_name().name() == tag)
        .map(|n| n.descendants().filter(|d| d.is_text()).filter_map(|d| d.text()).collect::<String>());
    Ok(raw.map(|b| strip_tags(&b)).filter(|b| !b.is_empty()))
}

/// A summary is often HTML: only keep its words and paragraphs.
fn strip_tags(s: &str) -> String {
    let mut text = String::new();
    for (i, tip) in s.split('<').enumerate() {
        let (tag, following) = match tip.split_once('>') {
            Some(b) if i > 0 => b,
            // A "<" written as is.
            _ => ("", tip),
        };
        let b = tag.trim_start_matches('/').to_lowercase();
        if ["p", "br", "div", "li", "h"]
            .iter()
            .any(|n| b.strip_prefix(n).is_some_and(|r| !r.starts_with(|c: char| c.is_alphabetic())))
        {
            text.push('\n');
        }
        text.push_str(following);
    }
    for (code, c) in [
        ("&nbsp;", " "),
        ("&#160;", " "),
        ("&#39;", "’"),
        ("&quot;", "\""),
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&amp;", "&"),
    ] {
        text = text.replace(code, c);
    }
    text.lines().filter_map(collapse_spaces).collect::<Vec<_>>().join("\n")
}

fn is_image(entry_name: &str) -> bool {
    let n = entry_name.to_lowercase();
    [".jpg", ".jpeg", ".png", ".webp", ".gif"].iter().any(|e| n.ends_with(e))
}

/// Some EPUBs carry a DOCTYPE, which roxmltree refuses without this option.
fn options<'a>() -> roxmltree::ParsingOptions<'a> {
    roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() }
}

/// The path and text of the file describing the book.
fn opf(z: &mut Zip) -> Res<(String, String)> {
    let container = String::from_utf8(extract(z, "META-INF/container.xml")?)?;
    let doc = roxmltree::Document::parse(container.trim_start_matches('\u{feff}'))?;
    let opf = doc
        .descendants()
        .find(|n| n.tag_name().name() == "rootfile")
        .and_then(|n| n.attribute("full-path"))
        .ok_or("no OPF file")?
        .to_string();
    let text = String::from_utf8_lossy(&extract(z, &opf)?).into_owned();
    Ok((opf, text))
}

/// The series and volume, written the Calibre way or the EPUB 3 way.
fn series_name(doc: &roxmltree::Document) -> (Option<String>, Option<f32>) {
    let meta_tags = || doc.descendants().filter(|n| n.tag_name().name() == "meta");
    let calibre =
        |entry_name: &str| meta_tags().find(|n| n.attribute("name") == Some(entry_name))?.attribute("content");
    if let Some(s) = calibre("calibre:series").and_then(collapse_spaces) {
        return (Some(s), calibre("calibre:series_index").and_then(number));
    }
    let Some(n) = meta_tags().find(|n| n.attribute("property") == Some("belongs-to-collection")) else {
        return (None, None);
    };
    let volume = n.attribute("id").and_then(|id| {
        meta_tags()
            .find(|m| {
                m.attribute("property") == Some("group-position")
                    && m.attribute("refines").and_then(|r| r.strip_prefix('#')) == Some(id)
            })?
            .text()
            .and_then(number)
    });
    (n.text().and_then(collapse_spaces), volume)
}

/// Fixed pages: nearly always a comic or a manga.
fn fixed_pages(doc: &roxmltree::Document) -> bool {
    doc.descendants().filter(|n| n.tag_name().name() == "meta").any(|n| {
        let is_east = |entry_name: &str, value: &str| {
            n.attribute("name") == Some(entry_name) && n.attribute("content").is_some_and(|c| c.trim() == value)
        };
        is_east("fixed-layout", "true")
            || is_east("book-type", "comic")
            || (n.attribute("property") == Some("rendition:layout")
                && n.text().is_some_and(|t| t.trim() == "pre-paginated"))
    })
}

fn epub(z: &mut Zip) -> Res<Info> {
    let (opf, text) = opf(z)?;
    let doc = roxmltree::Document::parse_with_options(text.trim_start_matches('\u{feff}'), options())?;
    let elements: Vec<_> = doc.descendants().filter(|n| n.tag_name().name() == "item").collect();
    let image = |n: &roxmltree::Node| n.attribute("media-type").is_some_and(|t| t.starts_with("image/"));
    // EPUB 3, then EPUB 2, then an image named "cover".
    let found = elements
        .iter()
        .find(|n| n.attribute("properties").is_some_and(|p| p.split_whitespace().any(|m| m == "cover-image")))
        .or_else(|| {
            let id = doc
                .descendants()
                .find(|n| n.tag_name().name() == "meta" && n.attribute("name") == Some("cover"))?
                .attribute("content")?;
            elements.iter().find(|n| n.attribute("id") == Some(id) && image(n))
        })
        .or_else(|| {
            elements.iter().find(|n| {
                image(n)
                    && ["id", "href"]
                        .iter()
                        .any(|a| n.attribute(*a).is_some_and(|v| v.to_lowercase().contains("cover")))
            })
        });
    let cover = found.and_then(|n| n.attribute("href")).map(|h| resolve(&opf, h));
    let (series_name, volume) = series_name(&doc);
    Ok(Info {
        title: contents(&doc, "title"),
        author: contents(&doc, "creator").map(|a| author_name(&a)),
        series_name,
        volume,
        comic: fixed_pages(&doc),
        cover: cover.filter(|c| z.index_for_name(c).is_some()),
    })
}

/// Path within the archive of a link written in `base`.
fn resolve(base: &str, link: &str) -> String {
    let mut parts: Vec<&str> = base.split('/').collect();
    parts.pop();
    let link = decoder(link);
    for p in link.split('/') {
        match p {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            p => parts.push(p),
        }
    }
    parts.join("/")
}

/// `%20` becomes a space.
fn decoder(s: &str) -> String {
    let o = s.as_bytes();
    let mut output = Vec::with_capacity(o.len());
    let mut i = 0;
    while i < o.len() {
        let hex = |c: u8| (c as char).to_digit(16).map(|v| v as u8);
        if o[i] == b'%'
            && i + 2 < o.len()
            && let (Some(a), Some(b)) = (hex(o[i + 1]), hex(o[i + 2]))
        {
            output.push(a * 16 + b);
            i += 3;
        } else {
            output.push(o[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&output).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metadata_of() {
        let doc = |m: &str| format!("<package><metadata>{m}</metadata></package>");
        let read = |m: &str| {
            let t = doc(m);
            let d = roxmltree::Document::parse(&t).unwrap();
            (series_name(&d), fixed_pages(&d))
        };
        let calibre =
            "<meta name='calibre:series' content='L’Épopée'/><meta name='calibre:series_index' content='1.5'/>";
        assert_eq!(read(calibre), ((Some("L’Épopée".into()), Some(1.5)), false));
        let epub3 = "<meta property='belongs-to-collection' id='c'>Brume</meta><meta refines='#x' property='group-position'>9</meta><meta refines='#c' property='group-position'>2</meta><meta property='rendition:layout'>pre-paginated</meta>";
        assert_eq!(read(epub3), ((Some("Brume".into()), Some(2.)), true));
        assert_eq!(read("<meta name='calibre:series' content=''/>"), ((None, None), false));
        assert_eq!(author_name("Dick, Philip K."), "Philip K. Dick");
        assert_eq!(author_name("Un, Deux, Trois"), "Un, Deux, Trois");
        assert_eq!(
            strip_tags("<div><p>Un <b>mot</b>&nbsp;&amp; 3 &lt; 4</p>\n<p>Deux</p></div>"),
            "Un mot & 3 < 4\nDeux"
        );
    }

    #[test]
    fn pages_in_order() {
        let mut names_fr = ["T1/p10.jpg", "T1/P2.jpg", "T1/p1.jpg", "T1/p010b.jpg", "T1/couv.jpg"];
        names_fr.sort_by_cached_key(|n| natural_key(n));
        assert_eq!(names_fr, ["T1/couv.jpg", "T1/p1.jpg", "T1/P2.jpg", "T1/p10.jpg", "T1/p010b.jpg"]);
    }

    #[test]
    fn links() {
        assert_eq!(resolve("OEBPS/content.opf", "images/a%20b.jpg"), "OEBPS/images/a b.jpg");
        assert_eq!(resolve("OEBPS/x/content.opf", "../c.jpg"), "OEBPS/c.jpg");
        assert_eq!(resolve("content.opf", "./100%.jpg"), "100%.jpg");
    }
}
