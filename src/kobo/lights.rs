//! The screen lights: white and warm, to be balanced together.
//!
//! Light names, `bl_power` and Nickel's settings observed in KOReader and Plato; the curve is Kolib's own.

use crate::light::Light;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const DIRECTORY: &str = "/sys/class/backlight";

#[derive(Clone, Copy, Debug, PartialEq)]
enum Tint {
    White,
    Warm,
}

/// The same on both versions. The 374's kernel also shows `lm3630a_led`, which KOReader takes for a red light:
/// it refuses any write.
const LIGHTS: [(&str, Tint); 2] = [("lm3630a_ledb", Tint::White), ("lm3630a_leda", Tint::Warm)];

pub fn paths() -> Vec<PathBuf> {
    LIGHTS.iter().map(|(n, _)| PathBuf::from(DIRECTORY).join(n).join("brightness")).collect()
}

/// Value from 0 to 255 for a light. The eye and these lights work in ratios: each step always adds the same amount to
/// the value, and a light giving only half of the output loses a fixed share of it. Tuned to Nickel, which sets 111 and
/// 66 for 8% and 5420 K on the 374.
fn value(t: Tint, l: Light) -> u8 {
    const FIRST: f32 = 54.;
    const NOTCH: f32 = 19.;
    const HALF: f32 = 25.;
    let warm = l.warmth as f32 / crate::light::MAX as f32;
    let (fraction, gap) = match t {
        Tint::White => (1. - warm, 0.),
        Tint::Warm => (warm, 15.),
    };
    if l.brightness == 0 || fraction <= 0. {
        return 0;
    }
    (FIRST + NOTCH * (l.brightness - 1) as f32 + gap + HALF * fraction.log2()).clamp(0., 255.) as u8
}

/// Where a light stands once the output has dropped by `fraction` (0 to 1), the strongest having started from `strongest`. Taking
/// the same amount from each keeps the tint, and the eye sees a steady fade.
pub fn lower(start_point: u8, strongest: u8, fraction: f32) -> u8 {
    start_point.saturating_sub((strongest as f32 * fraction.clamp(0., 1.)).ceil() as u8)
}

const RISE: Duration = Duration::from_millis(700);
static RISE_TO: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);

/// Gently brings each light back to its value, from wherever it is. In a separate thread: the page does not wait.
pub fn relight(wanted: Vec<(u8, PathBuf)>) {
    finish_relight();
    let strongest = wanted.iter().map(|(v, _)| *v).max().unwrap_or(0);
    if strongest == 0 {
        return;
    }
    let worker = std::thread::spawn(move || {
        let read = |p: &PathBuf| fs::read_to_string(p).ok()?.trim().parse::<u8>().ok();
        // Woken during the fade, the light starts again from where it was.
        let already = wanted.iter().filter_map(|(_, p)| read(p)).max().unwrap_or(0).min(strongest);
        let missing_one = 1. - already as f32 / strongest as f32;
        let start = Instant::now();
        loop {
            let rest = missing_one - start.elapsed().as_secs_f32() / RISE.as_secs_f32();
            for (v, p) in &wanted {
                let _ = fs::write(p, lower(*v, strongest, rest).to_string());
            }
            if rest <= 0. {
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    });
    if let Ok(mut r) = RISE_TO.lock() {
        *r = Some(worker);
    }
}

/// To be called before touching the lights or quitting: otherwise the rise in progress would overwrite the new setting,
/// or leave the screen dark.
pub fn finish_relight() {
    if let Some(worker) = RISE_TO.lock().ok().and_then(|mut r| r.take()) {
        let _ = worker.join();
    }
}

pub fn light_up(l: Light) {
    finish_relight();
    for (name, t) in LIGHTS {
        let d = PathBuf::from(DIRECTORY).join(name);
        let n = value(t, l);
        for (file_path, contents) in [("bl_power", if n > 0 { 31 } else { 0 }), ("brightness", n)] {
            if let Err(e) = fs::write(d.join(file_path), contents.to_string()) {
                eprintln!("Light {name}, {file_path}: {e}");
            }
        }
    }
}

/// For the log: what Nickel left on each light.
pub fn state() -> String {
    let read = |name: &str, f: &str| match fs::read_to_string(PathBuf::from(DIRECTORY).join(name).join(f)) {
        Ok(s) => s.trim().to_owned(),
        Err(_) => "?".into(),
    };
    let one = |n: &str| {
        format!("{n} {}/{} (bl_power {})", read(n, "brightness"), read(n, "max_brightness"), read(n, "bl_power"))
    };
    LIGHTS.iter().map(|(n, _)| one(n)).collect::<Vec<_>>().join(", ")
}

/// Nickel stores a brightness from 0 to 100 and a colour in kelvins, from 1500 (warm) to 6400.
pub fn understand(conf: &str) -> Option<Light> {
    let section = conf.split("\n[").find(|s| s.trim_start_matches('[').starts_with("PowerOptions]"))?;
    let search_for = |name: &str| {
        section.lines().filter_map(|l| l.split_once('=')).find(|(k, _)| k.trim() == name).map(|(_, v)| v.trim())
    };
    let depth: i32 = search_for("FrontLightLevel")?.parse().ok()?;
    let lit = depth > 0 && search_for("FrontLightState") != Some("false");
    let suit: i32 = search_for("ColorSetting").and_then(|c| c.parse().ok()).unwrap_or(6400);
    // Nickel rises like the fourth root: its 8% is already as bright as the fourth step.
    let root_dir = |n: f32| n.powf(0.25);
    let notch = 1. + 9. * (root_dir(depth as f32) - 1.) / (root_dir(100.) - 1.);
    let brightness = if lit { notch.round() as i32 } else { 0 };
    Some(Light::new(brightness, (6400 - suit + 245) / 490))
}

#[cfg(test)]
mod tests {
    use super::*;
    use Tint::*;

    #[test]
    fn light_balance() {
        let v = |t, a, b| value(t, Light::new(a, b));
        assert_eq!([White, Warm].map(|t| v(t, 0, 5)), [0; 2], "off");
        assert_eq!([White, Warm].map(|t| v(t, 1, 0)), [54, 0], "white only");
        assert_eq!([White, Warm].map(|t| v(t, 10, 10)), [0, 240], "warm only");
        for n in 1..10 {
            assert!(v(White, n + 1, 3) > v(White, n, 3) && v(Warm, n + 1, 3) > v(Warm, n, 3), "brighter at {n}");
            assert!(v(White, 5, n) < v(White, 5, n - 1) && v(Warm, 5, n + 1) > v(Warm, 5, n), "warmer at {n}");
        }
    }

    #[test]
    fn fades_without_changing_tint() {
        let a = |fraction| [lower(150, 150, fraction), lower(110, 150, fraction)];
        assert_eq!((a(0.), a(0.2), a(0.8), a(1.)), ([150, 110], [120, 80], [30, 0], [0, 0]));
    }

    #[test]
    fn rises_to_the_right_value() {
        let d = std::env::temp_dir().join(format!("kolib-lights-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        let (a, b) = (d.join("a"), d.join("b"));
        let read = |p: &PathBuf| fs::read_to_string(p).unwrap().parse::<u8>().unwrap();
        fs::write(&a, "0").unwrap();
        fs::write(&b, "0").unwrap();
        relight(vec![(150, a.clone()), (110, b.clone())]);
        std::thread::sleep(RISE / 2);
        assert!((1..150).contains(&read(&a)), "halfway: {}", read(&a));
        finish_relight();
        assert_eq!((read(&a), read(&b)), (150, 110));
        fs::remove_dir_all(d).unwrap();
    }

    /// Measured on the 374 on 30 December 2026: starting from Nickel's setting must give roughly its light.
    #[test]
    fn close_to_nickel() {
        let l = understand("[PowerOptions]\nColorSetting=5420\nFrontLightLevel=8\n").unwrap();
        assert_eq!(l, Light::new(4, 2));
        assert!(value(White, l).abs_diff(111) < 12 && value(Warm, l).abs_diff(66) < 12);
    }

    #[test]
    fn nickel_settings() {
        let conf = |e: &str| {
            format!("[A]\nFrontLightLevel=99\n\n[PowerOptions]\nColorSetting=2700\nFrontLightLevel=32\n{e}[B]\nx=1\n")
        };
        assert_eq!(understand(&conf("")), Some(Light::new(7, 8)));
        assert_eq!(understand(&conf("FrontLightState=false\n")), Some(Light::new(0, 8)));
        assert_eq!(understand("[PowerOptions]\r\nFrontLightLevel=1\r\n"), Some(Light::new(1, 0)));
        assert_eq!(understand("[A]\nFrontLightLevel=99\n"), None);
    }
}
