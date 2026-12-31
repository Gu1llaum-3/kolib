//! The wanted light. Each device translates it for its own lights.

use crate::books::state;
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const MAX: u8 = 10;

/// Two steps from 0 to `MAX`. At 0 brightness, everything is off.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Light {
    pub brightness: u8,
    pub warmth: u8,
}

impl Light {
    pub fn new(brightness: i32, warmth: i32) -> Self {
        let notch = |n: i32| n.clamp(0, MAX as i32) as u8;
        Light { brightness: notch(brightness), warmth: notch(warmth) }
    }

    /// None if the person has not set anything in Kolib yet.
    pub fn load(file_path: &Path) -> Option<Self> {
        let l = serde_json::from_slice::<Light>(&std::fs::read(file_path).ok()?).ok()?;
        Some(Light::new(l.brightness.into(), l.warmth.into()))
    }

    pub fn save(&self, file_path: &Path) {
        if let Err(e) = state::write(file_path, self) {
            eprintln!("Light not saved: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_stays_in_bounds_and_is_kept() {
        let f = std::env::temp_dir().join(format!("kolib-lumiere-{}.json", std::process::id()));
        assert_eq!(Light::load(&f), None);
        let l = Light::new(-3, 40);
        assert_eq!((l.brightness, l.warmth), (0, 10));
        l.save(&f);
        assert_eq!(Light::load(&f), Some(l));
        std::fs::write(&f, "{\"brightness\": 200, \"warmth\": 1}").unwrap();
        assert_eq!(Light::load(&f), Some(Light::new(10, 1)));
        std::fs::remove_file(f).unwrap();
    }
}
