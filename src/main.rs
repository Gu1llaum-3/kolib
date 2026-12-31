//! Kolib: simple reading on a Kobo.

mod app;
mod books;
mod comic_pages;
mod crowns;
#[cfg(not(target_arch = "arm"))]
mod desktop;
mod device;
mod fonts;
mod ink;
#[cfg(target_os = "linux")]
#[cfg_attr(not(target_arch = "arm"), allow(dead_code))]
mod kobo;
mod language;
mod library;
mod light;
mod magnifier;
mod minesweeper;
mod preferences;
mod preparation;
mod random;
mod reading;
#[cfg(any(test, not(target_arch = "arm")))]
mod screenshots;
mod sudoku;
mod sun_and_moon;
mod text;
mod text_search;
mod twelve_heads;

slint::include_modules!();

use app::App;
#[cfg(any(test, not(target_arch = "arm")))]
use app::Directories;
use std::error::Error;

#[cfg(target_arch = "arm")]
fn main() -> Result<(), Box<dyn Error>> {
    if std::env::args().nth(1).as_deref() == Some("check") {
        println!("{}", kobo::check()?);
        return Ok(());
    }
    if std::env::args().nth(1).as_deref() == Some(preparation::COMMAND_CODE) {
        return preparation::execute(std::env::args().skip(2));
    }
    let device = kobo::Kobo::open()?;
    let mut app = App::new(device, kobo::directories())?;
    app.preparation.active = true;
    app.run_loop();
    Ok(())
}

#[cfg(not(target_arch = "arm"))]
fn main() -> Result<(), Box<dyn Error>> {
    const HELP: &str = "kolib [screenshots DIR] [--books DIR] [--data DIR] [--model h2o2|libra]";
    let mut books = std::path::PathBuf::from("demo/books");
    let mut data = std::path::PathBuf::from("data");
    let mut device_model = desktop::H2O2;
    let mut screenshots = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut next_arg = || args.next().ok_or(HELP);
        match a.as_str() {
            "screenshots" => screenshots = Some(std::path::PathBuf::from(next_arg()?)),
            preparation::COMMAND_CODE => return preparation::execute(args),
            // Ten openings without cache, to compare two versions of the engine, then the position of every page.
            "measure" => {
                let book = std::path::PathBuf::from(next_arg()?);
                let directory = std::env::temp_dir().join(format!("kolib-measure-{}", std::process::id()));
                let (scale, mut text) = (device_model.density / 132.5, text::TextSettings::default());
                for _ in 0..10 {
                    let _ = std::fs::remove_dir_all(directory.join("cache"));
                    reading::Reading::open(&book, &directory, device_model.size, scale, text.clone())?;
                }
                let mut l = reading::Reading::open(&book, &directory, device_model.size, scale, text.clone())?;
                let start = std::time::Instant::now();
                let mut lost_pages = vec![];
                for p in 0..l.pages {
                    l.page = p;
                    let r = l.position();
                    l.go_to(r.as_deref(), 0.);
                    if l.page != p {
                        lost_pages.push((p + 1, l.page + 1));
                    }
                }
                let n = l.pages as u128;
                println!(
                    "{n} positions in {} µs each, not found again: {lost_pages:?}",
                    start.elapsed().as_micros() / n
                );
                for p in 0..l.pages {
                    if let Some((wide, tall)) = l.image_of(p) {
                        println!("Page {}, image of {wide} by {tall}.", p + 1);
                        l.drawing(p);
                    }
                }
                drop(l);
                println!("Another text size, book already prepared:");
                text.size += 2;
                let mut l = reading::Reading::open(&book, &directory, device_model.size, scale, text.clone())?;
                l.page = l.pages / 2;
                let (start, p) = (std::time::Instant::now(), l.excerpt());
                l.preview(&p, &directory, &text, 800)?;
                println!("{} chapters, preview in {} ms", l.chapters.len(), start.elapsed().as_millis());
                std::fs::remove_dir_all(directory)?;
                return Ok(());
            }
            "--books" => books = next_arg()?.into(),
            "--data" => data = next_arg()?.into(),
            "--model" => {
                device_model = match next_arg()?.as_str() {
                    "h2o2" => desktop::H2O2,
                    "libra" => desktop::LIBRA,
                    _ => return Err(HELP.into()),
                }
            }
            _ => return Err(HELP.into()),
        }
    }
    // First launch of the demo: a few books already started.
    let state = data.join("state.json");
    if books.ends_with("demo/books") && !state.exists() {
        std::fs::create_dir_all(&data)?;
        std::fs::copy("demo/state.json", &state)?;
    }
    let directories = Directories { books, data };
    match screenshots {
        Some(d) => {
            let paper = screenshots::Paper::new(device_model.size, device_model.density);
            screenshots::make(&mut App::new(paper, directories)?, &d)
        }
        None => {
            let mut app = App::new(desktop::ViewWindow::open(device_model)?, directories)?;
            app.preparation.active = true;
            app.run_loop();
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests;
