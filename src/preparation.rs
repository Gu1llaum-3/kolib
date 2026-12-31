//! Lays out books before they are asked for, in a separate program.
//!
//! A program rather than a thread: crengine can neither work on two threads nor be interrupted. This one stops at any
//! time, and a half-written cache is redone at the next opening.

use crate::reading::Reading;
use std::collections::HashSet;
use std::error::Error;
use std::path::Path;
use std::process::{Child, Command, Stdio};

pub const COMMAND_CODE: &str = "prepare";

/// The program started by `Preparation::launch`, with the same arguments.
pub fn execute(mut args: impl Iterator<Item = String>) -> Result<(), Box<dyn Error>> {
    let mut following = || args.next().ok_or("missing argument");
    let (book, directory) = (following()?, following()?);
    let size = (following()?.parse()?, following()?.parse()?);
    let scale = following()?.parse()?;
    let text = serde_json::from_str(&following()?)?;
    // The interface and touch come first. SAFETY: only affects the priority of this program.
    unsafe { libc::nice(15) };
    println!("Preparing {book}");
    Reading::open(Path::new(&book), Path::new(&directory), size, scale, text)?;
    Ok(())
}

#[derive(Default)]
pub struct Preparation {
    /// False for tests and screenshots.
    pub active: bool,
    in_progress: Option<(String, Child)>,
    /// Already tried since launch, successfully or not: an unreadable book is not retried endlessly.
    facts: HashSet<String>,
}

impl Preparation {
    pub fn busy(&self) -> bool {
        self.in_progress.is_some()
    }

    /// Prepares the first book of `wanted` that is not ready. `urgent`: it replaces the one in progress.
    pub fn follow(
        &mut self,
        wanted: &[String],
        urgent: bool,
        launch: impl FnOnce(&str, &mut Command),
    ) -> std::io::Result<()> {
        if !self.active {
            return Ok(());
        }
        if let Some((_, c)) = &mut self.in_progress
            && c.try_wait()?.is_some()
            && let Some((book, _)) = self.in_progress.take()
        {
            self.facts.insert(book);
        }
        let Some(book) = wanted.iter().find(|l| !self.facts.contains(*l)) else { return Ok(()) };
        match &self.in_progress {
            Some((l, _)) if l == book || !urgent => return Ok(()),
            _ => self.stop(),
        }
        let mut c = Command::new(std::env::current_exe()?);
        c.arg(COMMAND_CODE).stdin(Stdio::null());
        launch(book, &mut c);
        self.in_progress = Some((book.clone(), c.spawn()?));
        Ok(())
    }

    /// The text settings have changed: every book has to be laid out again.
    pub fn forget(&mut self) {
        self.stop();
        self.facts.clear();
    }

    /// Before opening `book`: finishes its preparation if it is under way, abandons that of another.
    pub fn give_way(&mut self, book: &str) {
        if self.in_progress.as_ref().is_some_and(|(l, _)| l == book)
            && let Some((_, mut c)) = self.in_progress.take()
        {
            let _ = c.wait();
        }
        self.stop();
        self.facts.insert(book.to_owned());
    }

    pub fn stop(&mut self) {
        if let Some((_, mut c)) = self.in_progress.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

impl Drop for Preparation {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wanted(l: &[&str]) -> Vec<String> {
        l.iter().map(|s| s.to_string()).collect()
    }

    fn active() -> Preparation {
        let mut p = Preparation::default();
        p.active = true;
        p
    }

    /// Without starting anything real: `sleep` stands in for a long preparation.
    fn sleeper(p: &mut Preparation, book: &str) {
        p.in_progress = Some((book.into(), Command::new("sleep").arg("30").spawn().unwrap()));
    }

    #[test]
    fn only_changes_book_when_urgent() {
        let mut p = active();
        sleeper(&mut p, "a");
        p.follow(&wanted(&["b"]), false, |_, _| panic!("\"a\" is not finished")).unwrap();
        assert_eq!(p.in_progress.as_ref().unwrap().0, "a");
        let mut launched = String::new();
        p.follow(&wanted(&["b"]), true, |l, c| {
            launched = l.into();
            *c = Command::new("true");
        })
        .unwrap();
        assert_eq!(launched, "b");
    }

    #[test]
    fn a_book_is_prepared_only_once() {
        let mut p = active();
        p.in_progress = Some(("a".into(), Command::new("true").spawn().unwrap()));
        p.give_way("a");
        assert!(!p.busy());
        p.follow(&wanted(&["a"]), true, |_, _| panic!("already done")).unwrap();
    }

    #[test]
    fn opening_another_book_stops_preparation() {
        let mut p = active();
        sleeper(&mut p, "a");
        let start = std::time::Instant::now();
        p.give_way("b");
        assert!(!p.busy() && start.elapsed().as_secs() < 5);
        assert!(!p.facts.contains("a"), "\"a\" is still to be prepared");
    }
}
