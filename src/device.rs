//! What Kolib asks of the device. The Kobo, the window and the screenshots each provide it in their own way.

use crate::ink::{Grey, Mode, Zone};
use crate::language::Language;
use crate::light::Light;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Press(f32, f32),
    Swipe(f32, f32),
    Lift(f32, f32),
    /// Two fingers spread or brought together, in place of `Lift`. Final distance over starting distance.
    Pinch(f32),
    Sleep,
    Quit,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Battery {
    /// As a percentage.
    pub charge: u8,
    /// On mains power.
    pub plugged_in: bool,
}

impl Battery {
    /// Is it worth redrawing the sleep screen? It only shows the battery when plugged in.
    pub fn changes_sleep_screen(before: Option<Self>, after: Option<Self>) -> bool {
        let view = |b: Option<Self>| b.filter(|b| b.plugged_in);
        view(before) != view(after)
    }
}

pub trait Device {
    fn name(&self) -> String;
    /// In pixels, screen upright.
    fn size(&self) -> (u32, u32);
    /// Dots per inch.
    fn density(&self) -> f32;
    /// `image` is the whole screen, `zones` what has changed.
    fn show(&mut self, image: &[Grey], zones: &[(Zone, Mode)]);
    /// Waits for a touch or a key, at most `delay`. The processor sleeps meanwhile.
    fn wait(&mut self, delay: Duration) -> Vec<Event>;
    /// Puts the device to sleep. True when the person wakes it. False if the charge is no longer the one on screen
    /// (`displayed`): redraw it, then call again.
    fn sleep(&mut self, displayed: Option<Battery>) -> bool;
    fn battery(&self) -> Option<Battery>;
    fn light_up(&mut self, l: Light);
    /// The light from before Kolib, if known.
    fn light(&self) -> Option<Light> {
        None
    }
    /// The language to start in, until the person chooses one.
    fn language(&self) -> Language {
        Language::English
    }
}
