//! Sleep and battery.
//!
//! Sequence of steps observed in KOReader: warn the kernel, wait two seconds, and only then sleep.

use super::{lights, touch::Inputs};
use crate::device::{Battery, Event};
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

const WARN_KERNEL: &str = "/sys/power/state-extended";
const SLEEP: &str = "/sys/power/state";

pub fn battery() -> Option<Battery> {
    // The driver's words are not documented: log them on every change.
    static LAST: Mutex<String> = Mutex::new(String::new());
    let read = |name: &str| fs::read_to_string(format!("/sys/class/power_supply/mc13892_bat/{name}")).ok();
    let charge = read("capacity")?.trim().parse().ok()?;
    let state = read("status").unwrap_or_default().trim().to_owned();
    let plugged_in = matches!(state.as_str(), "Charging" | "Full");
    if let Ok(mut d) = LAST.lock()
        && *d != state
    {
        println!("Battery at {charge}%, state \"{state}\"");
        *d = state;
    }
    Some(Battery { charge, plugged_in })
}

fn write(path: &str, value: &str) -> bool {
    fs::write(path, value).inspect_err(|e| eprintln!("{path}: {e}")).is_ok()
}

/// What the kernel says right after a refusal: the driver at fault is named there.
fn kernel(lines: usize) -> String {
    const READ_ALL: libc::c_int = 3;
    let mut o = vec![0u8; 1 << 17];
    // SAFETY: writes at most the announced length of the buffer.
    let n = unsafe { libc::klogctl(READ_ALL, o.as_mut_ptr().cast(), o.len() as libc::c_int) };
    if n < 0 {
        return format!("unreadable: {}", std::io::Error::last_os_error());
    }
    let text = String::from_utf8_lossy(&o[..n as usize]).into_owned();
    let all_marks: Vec<_> = text.lines().collect();
    all_marks[all_marks.len().saturating_sub(lines)..].join("\n")
}

/// Time spent asleep since power-on: one clock counts sleep, the other does not.
fn slept() -> Duration {
    let read = |clock| {
        let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
        // SAFETY: fills the structure it is given.
        unsafe { libc::clock_gettime(clock, &mut t) };
        Duration::new(t.tv_sec as u64, t.tv_nsec as u32)
    };
    read(libc::CLOCK_BOOTTIME).saturating_sub(read(libc::CLOCK_MONOTONIC))
}

/// Lets events go by for the whole duration: `wait` stops at the first one.
fn settle(inputs: &mut Inputs, elapsed_ms: Duration) {
    let deadline = Instant::now() + elapsed_ms;
    while let rest = deadline.saturating_duration_since(Instant::now())
        && !rest.is_zero()
        && inputs.wait(rest).is_ok()
    {}
}

/// Time to see the cover before the light goes down, then the duration of the fade.
const PAUSE: Duration = Duration::from_millis(500);
const FADE: Duration = Duration::from_millis(1500);
const RUNNING: Duration = Duration::from_millis(25);

/// Turns the lights off gently. True if the person called the reader back in the meantime.
fn turn_off(inputs: &mut Inputs, lit: &[(u8, PathBuf)]) -> bool {
    let strongest = lit.iter().map(|(v, _)| *v).max().unwrap_or(0);
    let start = Instant::now();
    let mut called_back = false;
    while strongest > 0 && !called_back && start.elapsed() < FADE {
        let fraction = start.elapsed().as_secs_f32() / FADE.as_secs_f32();
        for (d, p) in lit {
            let _ = fs::write(p, lights::lower(*d, strongest, fraction).to_string());
        }
        called_back = call(inputs, RUNNING);
    }
    // Once called back, the light will rise from wherever it is.
    if !called_back {
        for (_, p) in lit {
            let _ = fs::write(p, "0");
        }
    }
    called_back
}

/// A sleep in progress, kept when the screen must be redrawn without waking.
pub struct SleepSession {
    light: Vec<(u8, PathBuf)>,
    start: SystemTime,
    already: Duration,
    attempts: u32,
    refusals: u32,
    /// Button pressed while the light was fading.
    called_back: bool,
}

impl SleepSession {
    fn start(inputs: &mut Inputs) -> Self {
        lights::finish_relight();
        let read = |p: &PathBuf| fs::read_to_string(p).ok()?.trim().parse().ok();
        let light: Vec<_> = lights::paths().into_iter().filter_map(|p| Some((read(&p)?, p))).collect();
        // The button is still down: its last events must not count as a wake-up.
        settle(inputs, PAUSE);
        let called_back = turn_off(inputs, &light);
        // SAFETY: no arguments.
        unsafe { libc::sync() };
        println!("Sleep requested, battery {:?}", battery());
        SleepSession { light, start: SystemTime::now(), already: slept(), attempts: 0, refusals: 0, called_back }
    }

    fn finish(self, inputs: &mut Inputs) {
        println!(
            "Awake after {} s, {} of them asleep, {} attempt(s), {} refusal(s), battery {:?}",
            self.start.elapsed().unwrap_or_default().as_secs(),
            slept().saturating_sub(self.already).as_secs(),
            self.attempts,
            self.refusals,
            battery()
        );
        lights::relight(self.light);
        // Releasing the button must not ask for sleep again.
        settle(inputs, Duration::from_millis(300));
    }
}

/// Sleeps until the person presses the button or opens the cover: true. False if the charge on screen has changed,
/// in which case the sleep is still in progress.
pub fn sleep(inputs: &mut Inputs, sleep_mode: &mut Option<SleepSession>, displayed: Option<Battery>) -> bool {
    let v = sleep_mode.get_or_insert_with(|| SleepSession::start(inputs));
    // The screen's power supply refuses sleep until it has settled: still at 8 s on the 374, no longer at 13 s.
    let mut called = std::mem::take(&mut v.called_back) || call(inputs, Duration::from_secs(9));
    while !called {
        let state = battery();
        if Battery::changes_sleep_screen(displayed, state) {
            return false;
        }
        // On mains power there is nothing to save: staying awake lets one follow the charge and see the unplugging.
        if state.is_some_and(|b| b.plugged_in) {
            called = call(inputs, Duration::from_secs(5));
            continue;
        }
        v.attempts += 1;
        if write(WARN_KERNEL, "1") {
            // Pressing the button during these two seconds cancels the sleep.
            if call(inputs, Duration::from_secs(2)) {
                write(WARN_KERNEL, "0");
                break;
            }
            // Only returns on waking, or at once if the kernel refuses.
            if !write(SLEEP, "mem") {
                v.refusals += 1;
                // A lone refusal happens; on the third, keep the reason, only once per sleep.
                if v.refusals == 3 {
                    eprintln!("Third refusal, last words of the kernel:\n{}", kernel(25));
                }
            }
            write(WARN_KERNEL, "0");
        }
        std::thread::sleep(Duration::from_millis(100));
        // Woken by something other than the person: put it back to sleep. Otherwise the battery would drain in the bag.
        called = call(inputs, Duration::from_secs(3));
        if !called && v.attempts % 20 == 0 {
            eprintln!("Sleep: {} attempts, the kernel may be refusing to sleep", v.attempts);
            called = call(inputs, Duration::from_secs(60));
        }
    }
    if let Some(v) = sleep_mode.take() {
        v.finish(inputs);
    }
    true
}

fn call(inputs: &mut Inputs, elapsed_ms: Duration) -> bool {
    let deadline = Instant::now() + elapsed_ms;
    loop {
        let rest = deadline.saturating_duration_since(Instant::now());
        if rest.is_zero() {
            return false;
        }
        match inputs.wait(rest) {
            Ok(v) if v.contains(&Event::Sleep) => return true,
            Ok(_) => {}
            // Better one wake-up too many than a reader that no longer responds.
            Err(_) => return true,
        }
    }
}
