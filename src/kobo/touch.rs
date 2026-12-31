//! Finger, button and magnetic cover, read from `/dev/input`.

use super::Version;
use crate::device::Event;
use std::fs::File;
use std::io::{self, Read};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::time::{Duration, Instant};

const SYN: u16 = 0;
const KEY: u16 = 1;
const ABS: u16 = 3;
const TRACKING: u16 = 0x39;
const X: u16 = 0x35;
const Y: u16 = 0x36;
const CONTACT: u16 = 330;
const BUTTON: u16 = 116;
const SLEEP_COVER: [u16; 2] = [59, 35];
/// In pixels. Two fingers close together at the start would give an outsized ratio.
const MIN_GAP: f32 = 100.;
/// After a pinch, the remaining finger must not pass for a new tap.
const MUTED: Duration = Duration::from_secs(1);

/// Translates raw events. Kept apart, so it can be tested without a reader.
struct Translator {
    mirrored: bool,
    width: i32,
    height: i32,
    raw: (i32, i32),
    finger: i32,
    first: Option<i32>,
    second: Option<i32>,
    other: (Option<i32>, Option<i32>),
    /// Distance between the two fingers, at the start and now.
    gap: Option<(f32, f32)>,
    deaf: Option<Instant>,
    is_placed: bool,
    moved_by: bool,
    lift: bool,
}

impl Translator {
    fn new(version: Version, (l, h): (u32, u32)) -> Self {
        Translator {
            mirrored: version == Version::Two,
            width: l as i32,
            height: h as i32,
            raw: (0, 0),
            finger: 0,
            first: None,
            second: None,
            other: (None, None),
            gap: None,
            deaf: None,
            is_placed: false,
            moved_by: false,
            lift: false,
        }
    }

    /// The sensor lies sideways relative to the screen, and is mirrored on the second version.
    fn position(&self) -> (f32, f32) {
        let (mut x, y) = (self.raw.1, self.raw.0);
        if self.mirrored {
            x = self.width - 1 - x;
        }
        (x.clamp(0, self.width - 1) as f32, y.clamp(0, self.height - 1) as f32)
    }

    fn read(&mut self, kind: u16, code: u16, value: i32) -> Option<Event> {
        match (kind, code) {
            // These screens do not always signal a lifted finger with -1, hence `CONTACT` below.
            (ABS, TRACKING) if value < 0 => self.lift = true,
            (ABS, TRACKING) => {
                self.finger = value;
                if *self.first.get_or_insert(value) != value {
                    self.second.get_or_insert(value);
                }
            }
            (ABS, X) if self.second == Some(self.finger) => self.other.0 = Some(value),
            (ABS, Y) if self.second == Some(self.finger) => self.other.1 = Some(value),
            // The first finger down does everything else; the second is only for pinching.
            (ABS, X) if self.first.is_none_or(|p| p == self.finger) => {
                self.raw.0 = value;
                self.moved_by = true;
            }
            (ABS, Y) if self.first.is_none_or(|p| p == self.finger) => {
                self.raw.1 = value;
                self.moved_by = true;
            }
            (KEY, CONTACT) if value == 0 => {
                self.lift = true;
                self.deaf = None;
            }
            (KEY, BUTTON) if value == 1 => return Some(Event::Sleep),
            (KEY, c) if SLEEP_COVER.contains(&c) && value == 1 => return Some(Event::Sleep),
            (SYN, 0) => {
                let (x, y) = self.position();
                let (moved_by, lift) = (std::mem::take(&mut self.moved_by), std::mem::take(&mut self.lift));
                if let (Some(x), Some(y)) = self.other {
                    let d = ((x - self.raw.0) as f32).hypot((y - self.raw.1) as f32).max(MIN_GAP);
                    self.gap = Some((self.gap.map_or(d, |e| e.0), d));
                }
                if lift {
                    (self.first, self.second, self.other) = (None, None, (None, None));
                    if let Some((start, end)) = self.gap.take()
                        && self.is_placed
                        && !(0.83..1.2).contains(&(end / start))
                    {
                        self.is_placed = false;
                        self.deaf = Some(Instant::now());
                        return Some(Event::Pinch(end / start));
                    }
                    return std::mem::take(&mut self.is_placed).then_some(Event::Lift(x, y));
                }
                if moved_by && self.deaf.is_none_or(|t| t.elapsed() > MUTED) {
                    self.deaf = None;
                    let new = !std::mem::replace(&mut self.is_placed, true);
                    return Some(if new { Event::Press(x, y) } else { Event::Swipe(x, y) });
                }
            }
            _ => {}
        }
        None
    }
}

pub struct Inputs {
    buttons: File,
    screen: File,
    translator: Translator,
}

impl Inputs {
    pub fn open(version: Version, size: (u32, u32)) -> io::Result<Self> {
        let open = |p: &str| {
            File::options()
                .read(true)
                .custom_flags(libc::O_NONBLOCK)
                .open(p)
                .map_err(|e| io::Error::other(format!("{p}: {e}")))
        };
        Ok(Inputs {
            buttons: open("/dev/input/event0")?,
            screen: open("/dev/input/event1")?,
            translator: Translator::new(version, size),
        })
    }

    pub fn wait(&mut self, delay: Duration) -> io::Result<Vec<Event>> {
        let end = Instant::now() + delay;
        loop {
            let rest = end.saturating_duration_since(Instant::now()).as_millis().min(i32::MAX as u128) as i32;
            let mut fds = [&self.buttons, &self.screen].map(|f| libc::pollfd {
                fd: f.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            });
            // SAFETY: two valid descriptors, open as long as `self` lives.
            let n = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as _, rest) };
            if n < 0 {
                let e = io::Error::last_os_error();
                if e.kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                return Err(e);
            }
            if fds.iter().any(|f| f.revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL) != 0) {
                return Err(io::Error::other("input closed"));
            }
            let mut v = self.read()?;
            // A sliding finger sends dozens of points: only the last one matters.
            v.dedup_by(|b, a| {
                let doubled = matches!((&a, &b), (Event::Swipe(..), Event::Swipe(..)));
                if doubled {
                    *a = *b;
                }
                doubled
            });
            if !v.is_empty() || Instant::now() >= end {
                return Ok(v);
            }
        }
    }

    fn read(&mut self) -> io::Result<Vec<Event>> {
        // `struct input_event`: a date made of two long integers, then type, code and value.
        const DATE: usize = 2 * size_of::<libc::c_long>();
        const SIZE: usize = DATE + 8;
        let mut v = vec![];
        for f in [&self.buttons, &self.screen] {
            let mut f = f;
            let mut bytes = [0u8; SIZE * 64];
            loop {
                let n = match f.read(&mut bytes) {
                    Ok(n) => n,
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                    Err(e) => return Err(e),
                };
                for e in bytes[..n].chunks_exact(SIZE) {
                    let u = |i: usize| u16::from_ne_bytes([e[DATE + i], e[DATE + i + 1]]);
                    let value = i32::from_ne_bytes([e[DATE + 4], e[DATE + 5], e[DATE + 6], e[DATE + 7]]);
                    v.extend(self.translator.read(u(0), u(2), value));
                }
                if n < bytes.len() {
                    break;
                }
            }
        }
        Ok(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(t: &mut Translator, e: &[(u16, u16, i32)]) -> Vec<Event> {
        e.iter().filter_map(|(g, c, v)| t.read(*g, *c, *v)).collect()
    }

    #[test]
    fn single_tap() {
        let following = [(ABS, TRACKING, 0), (ABS, X, 100), (ABS, Y, 200), (SYN, 0, 0), (KEY, CONTACT, 0), (SYN, 0, 0)];
        let mut one = Translator::new(Version::One, (1080, 1440));
        assert_eq!(play(&mut one, &following), [Event::Press(200., 100.), Event::Lift(200., 100.)]);
        let mut two = Translator::new(Version::Two, (1080, 1440));
        assert_eq!(play(&mut two, &following), [Event::Press(879., 100.), Event::Lift(879., 100.)]);
    }

    #[test]
    fn second_finger_ignored() {
        let mut t = Translator::new(Version::One, (1080, 1440));
        let v = play(
            &mut t,
            &[
                (ABS, TRACKING, 0),
                (ABS, X, 10),
                (ABS, Y, 20),
                (SYN, 0, 0),
                (ABS, TRACKING, 1),
                (ABS, X, 900),
                (ABS, Y, 900),
                (SYN, 0, 0),
                (ABS, TRACKING, -1),
                (SYN, 0, 0),
            ],
        );
        assert_eq!(v, [Event::Press(20., 10.), Event::Lift(20., 10.)]);
    }

    #[test]
    fn pinch_replaces_tap() {
        let mut t = Translator::new(Version::One, (1080, 1440));
        let two = |a: i32, b: i32| {
            [
                (ABS, TRACKING, 0),
                (ABS, X, a),
                (ABS, Y, 500),
                (ABS, TRACKING, 1),
                (ABS, X, b),
                (ABS, Y, 500),
                (SYN, 0, 0),
            ]
        };
        assert_eq!(play(&mut t, &two(600, 800)), [Event::Press(500., 600.)]);
        play(&mut t, &two(500, 900));
        // One finger lifts before the other, which still moves a little.
        let end = [(ABS, TRACKING, -1), (SYN, 0, 0), (ABS, TRACKING, 1), (ABS, X, 890), (ABS, Y, 500), (SYN, 0, 0)];
        assert_eq!(play(&mut t, &end), [Event::Pinch(2.)]);
        assert_eq!(play(&mut t, &[(KEY, CONTACT, 0), (SYN, 0, 0)]), []);
        let following = [(ABS, TRACKING, 0), (ABS, X, 100), (ABS, Y, 200), (SYN, 0, 0), (KEY, CONTACT, 0), (SYN, 0, 0)];
        assert_eq!(play(&mut t, &following), [Event::Press(200., 100.), Event::Lift(200., 100.)]);
    }

    #[test]
    fn sleep_button() {
        let mut t = Translator::new(Version::One, (1080, 1440));
        assert_eq!(play(&mut t, &[(KEY, BUTTON, 1), (KEY, BUTTON, 0)]), [Event::Sleep]);
    }
}
