//! The real reader. Only knows the Aura H2O Edition 2, in its two versions: 374 and 378.
//!
//! Formats and numbers observed in FBInk, KOReader and Plato, then rewritten here.

mod lights;
mod power;
mod screen;
mod touch;

use crate::app::Directories;
use crate::device::{Battery, Device, Event};
use crate::ink::{Grey, Mode, Zone};
use crate::language::Language;
use crate::light::Light;
use std::io;
use std::time::{Duration, Instant};

const ROOT_DIR: &str = "/mnt/onboard";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Version {
    /// 374, first version.
    One,
    /// 378, second version: different screen command, mirrored touch.
    Two,
}

/// Nickel's settings, only ever read.
fn nickel() -> Option<String> {
    std::fs::read_to_string(format!("{ROOT_DIR}/.kobo/Kobo/Kobo eReader.conf")).ok()
}

/// What Kolib knows, or is told, about the device it runs on.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Model {
    version: Version,
    density: f32,
    /// Not a device Kolib was made for: the person asked to try, see `docs/porting.md`.
    experimental: bool,
}

/// `experimental` is the content of the file of that name: the known model to imitate, then the density of the screen
/// (`374 300`). A known model ignores it.
fn model(kobo_version: &str, experimental: Option<&str>) -> io::Result<Model> {
    let refused = match version(kobo_version) {
        Ok(version) => return Ok(Model { version, density: 265., experimental: false }),
        Err(e) => e,
    };
    let Some(wish) = experimental else { return Err(refused) };
    let mut words = wish.split_whitespace();
    let version = version(words.next().unwrap_or("374"))?;
    let density = words.next().and_then(|d| d.parse().ok()).filter(|d| (100. ..=400.).contains(d)).unwrap_or(300.);
    Ok(Model { version, density, experimental: true })
}

fn this_model() -> io::Result<Model> {
    let experimental = std::fs::read_to_string(format!("{ROOT_DIR}/.adds/kolib/experimental")).ok();
    model(&std::fs::read_to_string(format!("{ROOT_DIR}/.kobo/version"))?, experimental.as_deref())
}

/// The model number ends `.kobo/version`.
fn version(contents: &str) -> io::Result<Version> {
    match contents.trim().rsplit(['-', ',']).next().map(|n| n.trim_start_matches('0')) {
        Some("374") => Ok(Version::One),
        Some("378") => Ok(Version::Two),
        other => Err(io::Error::other(format!("unsupported model: {other:?}"))),
    }
}

/// To be run before closing the Kobo software: changes nothing.
pub fn check() -> io::Result<String> {
    let m = this_model()?;
    let e = screen::Screen::open(m.version, m.experimental)?;
    touch::Inputs::open(m.version, e.size())?;
    Ok(format!("{m:?}, {e:?}"))
}

pub fn directories() -> Directories {
    Directories { books: ROOT_DIR.into(), data: format!("{ROOT_DIR}/.adds/kolib/data").into() }
}

pub struct Kobo {
    sleep_mode: Option<power::SleepSession>,
    model: Model,
    screen: screen::Screen,
    inputs: touch::Inputs,
    launch_time: Instant,
    touch_seen: bool,
}

/// With no touch recognised within this delay, Kolib gives way: a dead touchscreen must not trap the person.
/// Only as long as this program has never recognised a finger: after that, leaving the reader lying there is normal.
const SAFEGUARD: Duration = Duration::from_secs(120);

/// Remembers which program has already recognised a finger. An update therefore restores the safeguard.
fn touch_marker() -> std::path::PathBuf {
    directories().data.join("touch")
}

fn program() -> Option<String> {
    let m = std::env::current_exe().ok()?.metadata().ok()?;
    let date = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?;
    Some(format!("{} {}", m.len(), date.as_secs()))
}

impl Kobo {
    pub fn open() -> io::Result<Self> {
        println!("{}", check()?);
        let model = this_model()?;
        let screen = screen::Screen::open(model.version, model.experimental)?;
        let inputs = touch::Inputs::open(model.version, screen.size())?;
        println!("Lights: {}. Kobo's setting: {:?}", lights::state(), nickel().and_then(|c| lights::understand(&c)));
        let touch_seen = program().is_some_and(|p| std::fs::read_to_string(touch_marker()).is_ok_and(|t| t == p));
        Ok(Kobo { model, screen, inputs, launch_time: Instant::now(), touch_seen, sleep_mode: None })
    }
}

impl Drop for Kobo {
    fn drop(&mut self) {
        lights::finish_relight();
    }
}

impl Device for Kobo {
    fn name(&self) -> String {
        match self.model.version {
            _ if self.model.experimental => "Kobo (experimental)".into(),
            Version::One => "Kobo Aura H2O 2 (374)".into(),
            Version::Two => "Kobo Aura H2O 2 (378)".into(),
        }
    }
    fn size(&self) -> (u32, u32) {
        self.screen.size()
    }
    fn density(&self) -> f32 {
        self.model.density
    }

    fn show(&mut self, image: &[Grey], zones: &[(Zone, Mode)]) {
        if let Err(e) = self.screen.show(image, zones) {
            eprintln!("Screen: {e}");
        }
    }

    fn wait(&mut self, delay: Duration) -> Vec<Event> {
        let mut v = match self.inputs.wait(delay) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("Touch lost, going back to the Kobo software: {e}");
                vec![Event::Quit]
            }
        };
        if !self.touch_seen && v.iter().any(|e| matches!(e, Event::Lift(..) | Event::Pinch(_))) {
            self.touch_seen = true;
            if let Some(Err(e)) = program().map(|p| std::fs::write(touch_marker(), p)) {
                eprintln!("Touch marker not saved: {e}");
            }
        }
        if !self.touch_seen && self.launch_time.elapsed() > SAFEGUARD {
            println!("No touch since launch: going back to the Kobo software.");
            v.push(Event::Quit);
        }
        v
    }

    fn sleep(&mut self, displayed: Option<Battery>) -> bool {
        self.screen.finish();
        power::sleep(&mut self.inputs, &mut self.sleep_mode, displayed)
    }

    fn battery(&self) -> Option<Battery> {
        power::battery()
    }

    fn light_up(&mut self, l: Light) {
        lights::light_up(l);
    }

    fn light(&self) -> Option<Light> {
        nickel().and_then(|c| lights::understand(&c))
    }

    fn language(&self) -> Language {
        nickel().map_or(Language::English, |c| Language::from_nickel(&c))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_model_only_on_request() {
        let clara = "N249,3.0.35+,4.38.23852,3.0.35+,3.0.35+,00000000-0000-0000-0000-000000000376";
        let h2o = clara.replace("376", "374");
        assert!(model(clara, None).is_err() && model(clara, Some("999")).is_err());
        assert_eq!(model(clara, Some("")).unwrap(), Model { version: Version::One, density: 300., experimental: true });
        assert_eq!(
            model(clara, Some("378 227\n")).unwrap(),
            Model { version: Version::Two, density: 227., experimental: true }
        );
        assert_eq!(
            model(&h2o, Some("378")).unwrap(),
            Model { version: Version::One, density: 265., experimental: false }
        );
    }

    #[test]
    fn recognises_both_versions() {
        let line = |m: &str| format!("N867,4.1.15,4.38.23171,4.1.15,4.1.15,00000000-0000-0000-0000-000000000{m}\n");
        assert_eq!(version(&line("374")).unwrap(), Version::One);
        assert_eq!(version(&line("378")).unwrap(), Version::Two);
        assert!(version(&line("390")).is_err());
        assert!(version("").is_err());
    }
}
