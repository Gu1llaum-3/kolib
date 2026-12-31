//! Reading preferences, text settings and the front light.

use super::*;

impl<M: Device> App<M> {
    pub(super) fn pinch_by(&mut self, ratio: f32) {
        if self.comic.is_some() {
            if self.ui.get_panel() == Panel::Enlarged {
                self.change_magnifier(|l, _| l.pinch_by(ratio));
            } else if self.page_only() && ratio > 1. {
                self.enlarge(ratio.max(1.5));
            }
            return;
        }
        if self.ui.get_panel() == Panel::Pin {
            self.change_magnifier(|l, _| l.pinch_by(ratio));
            return;
        }
        if !self.preferences.pinch || !self.page_only() {
            return;
        }
        let before = self.text.clone();
        // The square root softens it: spreading the fingers twice as far only enlarges by about half.
        let size = (before.size as f32 * ratio.sqrt()).round() as i32;
        self.text.change(Setting::Size, size - before.size);
        if self.text != before {
            self.save_text_settings();
            self.lay_out_again();
        }
    }

    pub(super) fn save_text_settings(&mut self) {
        self.text.save(&self.directories.data.join("text.json"));
        self.preparation.forget();
    }

    pub(super) fn text_changed(&mut self) {
        self.save_text_settings();
        self.show_preview();
    }

    /// The finger placed on the left edge of the page clearly moves up or down.
    pub(super) fn light_start(&self, x: f32, y: f32) -> bool {
        let e = self.view_window.scale_factor();
        let (dx, dy) = ((x - self.pressed_at.0).abs() / e, (y - self.pressed_at.1).abs() / e);
        self.preferences.swipe
            && self.pressed_at.0 / e < LIGHT_EDGE
            && dy >= LIGHT_NOTCH / 2.
            && dy > 1.5 * dx
            && self.page_only()
    }

    pub(super) fn light_up(&mut self, l: Light) {
        if l != self.light {
            self.light = l;
            self.device.light_up(l);
        }
    }

    pub(super) fn save_light(&mut self) {
        self.light.save(&self.directories.data.join("light.json"));
        self.show_light();
    }

    pub(super) fn show_light(&self) {
        let l = self.light;
        self.ui.set_light(ShownLight { brightness: l.brightness.into(), warmth: l.warmth.into() });
    }

    pub(super) fn show_preferences(&mut self) {
        let c = self.preferences;
        let language = c.language.unwrap_or_else(|| self.device.language());
        language::speak(language);
        self.ui.global::<crate::T>().set_english(language::english());
        self.ui.global::<crate::T>().set_outlines(c.outlines as i32);
        self.ui.set_preferences(ShownPreferences {
            top: c.top as i32,
            bottom: c.bottom as i32,
            bar: c.bar,
            cleaning: c.cleaning as i32,
            outlines: c.outlines as i32,
            zones: c.zones,
            turn_page: c.turn_page as i32,
            pinch: c.pinch,
            swipe: c.swipe,
            sleep_mode: c.sleep_mode as i32,
            language: language as i32,
        });
    }
}
