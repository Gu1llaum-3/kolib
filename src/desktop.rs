//! The window on the computer, which imitates e-ink: delay, traces, flashes and refreshed areas.

use crate::device::{Battery, Device, Event};
use crate::ink::{Grey, Mode, Zone};
use crate::language::Language;
use crate::light::Light;
use minifb::{Key, KeyRepeat, MouseButton, MouseMode, ScaleMode, Window, WindowOptions};
use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
pub struct DeviceModel {
    pub name: &'static str,
    pub size: (u32, u32),
    pub density: f32,
}

pub const H2O2: DeviceModel = DeviceModel { name: "Aura H2O 2 (window)", size: (1080, 1440), density: 265. };
pub const LIBRA: DeviceModel = DeviceModel { name: "Libra Colour (window)", size: (1264, 1680), density: 300. };

/// A refresh in progress.
struct Wave {
    zone: Zone,
    mode: Mode,
    start: Instant,
    before: Vec<u8>,
    after: Vec<u8>,
}

/// Indicative durations, taken from the FBInk documentation. The real screen varies with temperature.
fn elapsed_ms(m: Mode) -> Duration {
    Duration::from_millis(match m {
        Mode::Fast => 260,
        Mode::Text => 400,
        Mode::Interface | Mode::Full => 450,
    })
}

fn suit(m: Mode) -> u32 {
    match m {
        Mode::Fast => 0x1f8a4c,
        Mode::Text => 0xc77700,
        Mode::Interface => 0x1f5fd0,
        Mode::Full => 0xd0242f,
    }
}

const TRACE: Duration = Duration::from_millis(900);

pub struct ViewWindow {
    device_model: DeviceModel,
    view_window: Window,
    panel: Vec<u8>,
    waves: Vec<Wave>,
    ghosting: Vec<(Zone, Mode, Instant)>,
    suits: Vec<u32>,
    to_paint: bool,
    ink: bool,
    zones: bool,
    finger: Option<(f32, f32)>,
    count: (u32, u32),
    /// Share of red, green and blue: an idea of the light, not its true tint.
    tint: [f32; 3],
    battery: Battery,
}

impl ViewWindow {
    /// Plugs or unplugs the charger, at a different charge so that the icon visibly changes.
    fn plug_in(&mut self) {
        let plugged_in = !self.battery.plugged_in;
        self.battery = Battery { charge: if plugged_in { 100 } else { 72 }, plugged_in };
    }

    pub fn open(device_model: DeviceModel) -> Result<Self, minifb::Error> {
        let (l, h) = (device_model.size.0 as usize, device_model.size.1 as usize);
        let options = WindowOptions { resize: true, scale_mode: ScaleMode::AspectRatioStretch, ..Default::default() };
        let mut view_window = Window::new("Kolib", l / 2, h / 2, options)?;
        view_window.set_target_fps(60);
        println!("E: ink effect   Z: refreshed areas   P: sleep button   C: plug in   Esc: quit");
        println!("Areas: green fast, blue interface, orange text, red full flash");
        Ok(ViewWindow {
            device_model,
            view_window,
            panel: vec![255; l * h],
            waves: vec![],
            ghosting: vec![],
            suits: vec![0xffffff; l * h],
            to_paint: true,
            ink: true,
            zones: true,
            finger: None,
            count: (0, 0),
            tint: [1.; 3],
            battery: Battery { charge: 72, plugged_in: false },
        })
    }

    fn paint(&mut self) {
        let l = self.device_model.size.0 as usize;
        let now_secs = Instant::now();
        if self.waves.is_empty() && self.ghosting.is_empty() && !self.to_paint {
            self.view_window.update();
            return;
        }
        self.to_paint = false;
        // In sending order: a more recent wave covers the previous one.
        for v in &self.waves {
            let t = (v.start.elapsed().as_secs_f32() / elapsed_ms(v.mode).as_secs_f32()).min(1.);
            let zl = v.zone.l as usize;
            for y in 0..v.zone.h as usize {
                let line = (v.zone.y as usize + y) * l + v.zone.x as usize;
                for x in 0..zl {
                    let (a, b) = (v.before[y * zl + x] as f32, v.after[y * zl + x] as f32);
                    let g = match v.mode {
                        // Flash: negative, white, then the image.
                        Mode::Full if t < 0.4 => 255. - b,
                        Mode::Full if t < 0.6 => 255.,
                        Mode::Full => b,
                        // Elsewhere, a slight trace of the previous image remains.
                        Mode::Fast => a + (b - a) * t * 0.93,
                        _ => a + (b - a) * t * 0.97,
                    };
                    self.panel[line + x] = g as u8;
                }
            }
        }
        self.waves.retain(|v| v.start.elapsed() < elapsed_ms(v.mode));
        self.ghosting.retain(|(_, _, t)| now_secs - *t < TRACE);
        for (c, g) in self.suits.iter_mut().zip(&self.panel) {
            *c = self.tint.iter().fold(0, |c, t| c << 8 | (*g as f32 * t) as u32);
        }
        if self.zones {
            for (z, m, _) in &self.ghosting {
                frame(&mut self.suits, l, *z, suit(*m));
            }
        }
        // One last image without a frame once everything is done.
        self.to_paint = !self.ghosting.is_empty() || !self.waves.is_empty();
        if let Err(e) = self.view_window.update_with_buffer(&self.suits, l, self.device_model.size.1 as usize) {
            eprintln!("Window: {e}");
        }
    }

    fn title(&mut self) {
        let (n, f) = self.count;
        self.view_window.set_title(&format!("Kolib: {n} screen updates, {f} flashes"));
    }

    fn mouse(&self) -> Option<(f32, f32)> {
        let (l, h) = (self.device_model.size.0 as f32, self.device_model.size.1 as f32);
        let (fl, fh) = self.view_window.get_size();
        let (x, y) = self.view_window.get_unscaled_mouse_pos(MouseMode::Pass)?;
        // Same computation as the image, centred without distortion.
        let e = (fl as f32 / l).min(fh as f32 / h);
        let (px, py) = ((x - (fl as f32 - l * e) / 2.) / e, (y - (fh as f32 - h * e) / 2.) / e);
        (px >= 0. && py >= 0. && px < l && py < h).then_some((px, py))
    }

    fn keys_down(&mut self) -> Vec<Event> {
        let mut v = vec![];
        for k in self.view_window.get_keys_pressed(KeyRepeat::No) {
            match k {
                Key::Escape => v.push(Event::Quit),
                Key::P => v.push(Event::Sleep),
                Key::C => self.plug_in(),
                // No second finger on a mouse: the arrow keys stand in for it.
                Key::Up => v.push(Event::Pinch(1.25)),
                Key::Down => v.push(Event::Pinch(0.8)),
                Key::E => self.ink = !self.ink,
                Key::Z => {
                    self.zones = !self.zones;
                    self.to_paint = true;
                }
                _ => {}
            }
        }
        if !self.view_window.is_open() {
            v.push(Event::Quit);
        }
        v
    }
}

fn frame(image: &mut [u32], l: usize, z: Zone, c: u32) {
    let (x0, y0) = (z.x as usize, z.y as usize);
    let (x1, y1) = (x0 + z.l as usize, y0 + z.h as usize);
    for y in y0..y1 {
        for x in x0..x1 {
            if x < x0 + 6 || y < y0 + 6 || x + 6 >= x1 || y + 6 >= y1 {
                image[y * l + x] = c;
            }
        }
    }
}

impl Device for ViewWindow {
    fn name(&self) -> String {
        self.device_model.name.into()
    }
    fn size(&self) -> (u32, u32) {
        self.device_model.size
    }
    fn density(&self) -> f32 {
        self.device_model.density
    }

    fn show(&mut self, image: &[Grey], zones: &[(Zone, Mode)]) {
        let l = self.device_model.size.0 as usize;
        for &(zone, mode) in zones {
            self.count.0 += 1;
            self.count.1 += (mode == Mode::Full) as u32;
            let mut v = Wave { zone, mode, start: Instant::now(), before: vec![], after: vec![] };
            for y in zone.y as usize..(zone.y + zone.h) as usize {
                let line = y * l + zone.x as usize..y * l + (zone.x + zone.l) as usize;
                v.before.extend_from_slice(&self.panel[line.clone()]);
                v.after.extend(image[line.clone()].iter().map(|g| g.0));
                if !self.ink {
                    self.panel[line.clone()].copy_from_slice(&v.after[v.after.len() - line.len()..]);
                }
            }
            if self.ink {
                self.waves.push(v);
            }
            self.ghosting.push((zone, mode, Instant::now()));
        }
        self.to_paint = true;
        self.title();
    }

    fn light_up(&mut self, l: Light) {
        let (n, c) = (0.7 + 0.03 * l.brightness as f32, if l.brightness == 0 { 0. } else { l.warmth as f32 });
        self.tint = [n, n * (1. - 0.02 * c), n * (1. - 0.05 * c)];
        self.to_paint = true;
        println!("Light: {l:?}");
    }

    fn language(&self) -> Language {
        Language::from_locale(&std::env::var("LANG").unwrap_or_default())
    }

    fn wait(&mut self, delay: Duration) -> Vec<Event> {
        let start = Instant::now();
        loop {
            self.paint();
            let mut v = self.keys_down();
            let is_down = self.view_window.get_mouse_down(MouseButton::Left);
            match (self.finger, is_down, self.mouse()) {
                (None, true, Some(p)) => {
                    self.finger = Some(p);
                    v.push(Event::Press(p.0, p.1));
                }
                (Some(p), false, here) => {
                    self.finger = None;
                    let (x, y) = here.unwrap_or(p);
                    v.push(Event::Lift(x, y));
                }
                (Some(p), true, Some(here)) if p != here => {
                    self.finger = Some(here);
                    v.push(Event::Swipe(here.0, here.1));
                }
                _ => {}
            }
            if !v.is_empty() || start.elapsed() >= delay {
                return v;
            }
        }
    }

    fn sleep(&mut self, displayed: Option<Battery>) -> bool {
        println!("Asleep. P to wake up.");
        while self.view_window.is_open() {
            self.paint();
            if self.view_window.is_key_pressed(Key::P, KeyRepeat::No) {
                break;
            }
            if self.view_window.is_key_pressed(Key::C, KeyRepeat::No) {
                self.plug_in();
            }
            if Battery::changes_sleep_screen(displayed, Some(self.battery)) {
                return false;
            }
        }
        self.view_window.update();
        true
    }

    fn battery(&self) -> Option<Battery> {
        Some(self.battery)
    }
}
