//! Text settings, the same for every book.

use crate::books::state;
use crate::fonts::FontFace;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TextSettings {
    pub font_face: FontFace,
    /// In mockup units.
    pub size: i32,
    /// In tenths of the size.
    pub line_spacing: i32,
    pub margin: i32,
    pub justified: bool,
}

impl Default for TextSettings {
    fn default() -> Self {
        TextSettings { font_face: FontFace::default(), size: 20, line_spacing: 16, margin: 4, justified: true }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setting {
    Size,
    LineSpacing,
    Margin,
    Justified,
}

impl TextSettings {
    pub fn load(file_path: &Path) -> Self {
        let loaded = std::fs::read(file_path).ok().and_then(|o| serde_json::from_slice::<TextSettings>(&o).ok());
        loaded.unwrap_or_default().clamp_to_bounds()
    }

    pub fn save(&self, file_path: &Path) {
        if let Err(e) = state::write(file_path, self) {
            eprintln!("Text settings not saved: {e}");
        }
    }

    pub fn change(&mut self, r: Setting, n: i32) {
        match r {
            Setting::Size => self.size += n,
            Setting::LineSpacing => self.line_spacing += n,
            Setting::Margin => self.margin += n,
            Setting::Justified => self.justified = !self.justified,
        }
        *self = self.clone().clamp_to_bounds();
    }

    fn clamp_to_bounds(self) -> Self {
        TextSettings {
            size: self.size.clamp(14, 34),
            line_spacing: self.line_spacing.clamp(11, 20),
            margin: self.margin.clamp(0, 9),
            ..self
        }
    }

    /// On each side of the page, in mockup units.
    pub fn side(&self) -> f32 {
        4. + 8. * self.margin as f32
    }

    /// Crengine counts as a percentage of the font's natural height: 1.6 corresponds to 110%.
    pub fn percentage(&self) -> i32 {
        self.line_spacing * 110 / 16
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_stay_in_bounds_and_are_kept() {
        let f = std::env::temp_dir().join(format!("kolib-texte-{}.json", std::process::id()));
        let mut t = TextSettings::load(&f);
        assert_eq!(t, TextSettings::default());
        for _ in 0..50 {
            t.change(Setting::Size, 1);
            t.change(Setting::Margin, -1);
        }
        t.change(Setting::Justified, 1);
        assert_eq!((t.size, t.margin, t.justified), (34, 0, false));
        t.save(&f);
        assert_eq!(TextSettings::load(&f), t);
        std::fs::write(&f, "{\"size\": 900}").unwrap();
        assert_eq!(TextSettings::load(&f), TextSettings { size: 34, ..TextSettings::default() });
        std::fs::remove_file(f).unwrap();
    }
}
