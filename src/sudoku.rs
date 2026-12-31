//! Sudoku: generate a grid, play it, keep it from one time to the next.

use crate::books::state;
use crate::random::{Random, seed};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Side of the grids: the small one has blocks of two rows by three columns.
pub const SMALL: usize = 6;
pub const LARGE_SIZE: usize = 9;

/// Digits left at the start, if the grid allows it.
fn given_count(n: usize) -> usize {
    if n == SMALL { 12 } else { 32 }
}

/// A cell is 0 while empty. The notes have one bit per digit. The side is read from the number of cells.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sudoku {
    givens: Vec<u8>,
    solution: Vec<u8>,
    cells: Vec<u8>,
    notes: Vec<u16>,
    /// For each move, the cells changed and what they contained. The cell played comes first.
    history: Vec<Vec<(usize, u8, u16)>>,
    pub chosen: usize,
    /// The digits tapped are notes.
    pub pencil: bool,
}

impl Sudoku {
    pub fn new(n: usize, seed: u64) -> Self {
        let mut h = Random::new(seed);
        let mut solution = vec![0; n * n];
        fill_in(&mut solution, &mut h);
        let mut givens = solution.clone();
        let mut order: Vec<usize> = (0..n * n).collect();
        h.shuffle(&mut order);
        for i in order {
            if givens.iter().filter(|c| **c > 0).count() <= given_count(n) {
                break;
            }
            let guard = std::mem::take(&mut givens[i]);
            // What can be deduced step by step has only one solution: no need to count the others.
            if !can_be_deduced(&givens) {
                givens[i] = guard;
            }
        }
        let chosen = givens.iter().position(|c| *c == 0).unwrap_or(0);
        Sudoku {
            cells: givens.clone(),
            givens,
            solution,
            notes: vec![0; n * n],
            history: vec![],
            chosen,
            pencil: false,
        }
    }

    pub fn random_game(n: usize) -> Self {
        Self::new(n, seed())
    }

    /// None if the file is missing or inconsistent.
    pub fn load(file_path: &Path) -> Option<Self> {
        let s: Self = serde_json::from_slice(&std::fs::read(file_path).ok()?).ok()?;
        let cells = s.cells.len();
        let n = s.side();
        let sizes = [s.givens.len(), s.solution.len(), s.notes.len()] == [cells; 3] && cells == n * n;
        let digits = s.givens.iter().chain(&s.solution).chain(&s.cells).all(|c| *c as usize <= n);
        (sizes && digits && s.chosen < cells && s.history.iter().flatten().all(|p| p.0 < cells)).then_some(s)
    }

    pub fn save(&self, file_path: &Path) {
        if let Err(e) = state::write(file_path, self) {
            eprintln!("Sudoku not saved: {e}");
        }
    }

    pub fn side(&self) -> usize {
        side(&self.cells)
    }

    pub fn cell(&self, i: usize) -> (u8, u16) {
        (self.cells[i], self.notes[i])
    }

    pub fn given(&self, i: usize) -> bool {
        self.givens[i] > 0
    }

    /// The player has put here a digit already present in the row, the column or the block.
    pub fn duplicated(&self, i: usize) -> bool {
        !self.given(i) && self.cells[i] > 0 && linked(self.side(), i).any(|j| j != i && self.cells[j] == self.cells[i])
    }

    pub fn full_one(&self) -> bool {
        !self.cells.contains(&0)
    }

    pub fn finished(&self) -> bool {
        self.cells == self.solution
    }

    pub fn filled(&self) -> usize {
        self.cells.iter().filter(|c| **c > 0).count() * 100 / self.cells.len()
    }

    /// How many are left to place.
    pub fn rest(&self, digit: u8) -> usize {
        self.side().saturating_sub(self.cells.iter().filter(|c| **c == digit).count())
    }

    /// Writes in the chosen cell, or removes the same digit if it is already there.
    pub fn place_at(&mut self, digit: u8) {
        let i = self.chosen;
        let (c, n) = self.cell(i);
        if !(1..=self.side()).contains(&(digit as usize)) {
            return;
        }
        if self.pencil {
            if c == 0 {
                self.change(0, n ^ (1 << digit));
            }
        } else {
            self.change(if c == digit { 0 } else { digit }, n);
        }
    }

    pub fn erase(&mut self) {
        // The digit first: the earlier notes reappear.
        let (c, n) = self.cell(self.chosen);
        self.change(0, if c > 0 { n } else { 0 });
    }

    fn change(&mut self, digit: u8, notes: u16) {
        let i = self.chosen;
        if self.given(i) || self.finished() || self.cell(i) == (digit, notes) {
            return;
        }
        let mut made_move = vec![(i, self.cells[i], self.notes[i])];
        (self.cells[i], self.notes[i]) = (digit, notes);
        // The digit placed is no longer possible around it: its notes vanish, and come back if undone.
        if digit > 0 {
            for j in linked(self.side(), i).filter(|j| *j != i) {
                if self.notes[j] & 1 << digit != 0 {
                    made_move.push((j, self.cells[j], self.notes[j]));
                    self.notes[j] &= !(1 << digit);
                }
            }
        }
        self.history.push(made_move);
    }

    pub fn undo(&mut self) {
        let made_move = self.history.pop().unwrap_or_default();
        for (i, c, n) in &made_move {
            (self.cells[*i], self.notes[*i]) = (*c, *n);
        }
        if let Some((i, ..)) = made_move.first() {
            self.chosen = *i;
        }
    }
}

fn side(cells: &[u8]) -> usize {
    if cells.len() == SMALL * SMALL { SMALL } else { LARGE_SIZE }
}

/// The cells of a row, a column or a block, depending on `g`: rows first, blocks last.
/// A block has three columns and `n / 3` rows; so there are `n / 3` side by side.
fn group(n: usize, g: usize) -> impl Iterator<Item = usize> {
    let b = n / 3;
    (0..n).map(move |k| match g / n {
        0 => g * n + k,
        1 => k * n + g % n,
        _ => (g % n / b * b + k / 3) * n + g % n % b * 3 + k % 3,
    })
}

/// The row, column and block of a cell. The cell itself is included, and some cells appear twice.
fn linked(n: usize, i: usize) -> impl Iterator<Item = usize> {
    let (l, k, b) = (i / n, i % n, n / 3);
    [l, n + k, 2 * n + l / b * b + k / 3].into_iter().flat_map(move |g| group(n, g))
}

/// All the digits of a grid with this side.
fn all_of(n: usize) -> u16 {
    (2 << n) - 2
}

/// The digits still possible in an empty cell.
fn possible_ones(c: &[u8], i: usize) -> u16 {
    let n = side(c);
    all_of(n) & !linked(n, i).fold(0, |p, j| p | 1 << c[j])
}

fn fill_in(c: &mut [u8], h: &mut Random) -> bool {
    let Some(i) = (0..c.len()).filter(|i| c[*i] == 0).min_by_key(|i| possible_ones(c, *i).count_ones()) else {
        return true;
    };
    let p = possible_ones(c, i);
    let mut attempts: Vec<u8> = (1..=side(c) as u8).filter(|x| p & 1 << x != 0).collect();
    h.shuffle(&mut attempts);
    for x in attempts {
        c[i] = x;
        if fill_in(c, h) {
            return true;
        }
    }
    c[i] = 0;
    false
}

/// The grid can be finished without ever guessing: a cell has only one possible digit, or a digit only one cell.
fn can_be_deduced(givens: &[u8]) -> bool {
    let mut c = givens.to_vec();
    let n = side(&c);
    loop {
        let mut forward = false;
        for i in 0..c.len() {
            if c[i] == 0 && possible_ones(&c, i).is_power_of_two() {
                c[i] = possible_ones(&c, i).trailing_zeros() as u8;
                forward = true;
            }
        }
        for g in 0..3 * n {
            for x in 1..=n as u8 {
                let mut places = group(n, g).filter(|i| c[*i] == 0 && possible_ones(&c, *i) & 1 << x != 0);
                if let (Some(i), None) = (places.next(), places.next()) {
                    c[i] = x;
                    forward = true;
                }
            }
        }
        if !forward {
            return !c.contains(&0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Number of solutions, two at most.
    fn solutions(c: &mut Vec<u8>) -> usize {
        let Some(i) = (0..c.len()).filter(|i| c[*i] == 0).min_by_key(|i| possible_ones(c, *i).count_ones()) else {
            return 1;
        };
        let mut n = 0;
        for x in (1..=9).filter(|x| possible_ones(c, i) & 1 << x != 0).collect::<Vec<_>>() {
            c[i] = x;
            n += solutions(c);
            c[i] = 0;
            if n > 1 {
                break;
            }
        }
        n
    }

    #[test]
    fn grids_are_valid_and_different() {
        for (n, rest) in [(SMALL, 12..=18), (LARGE_SIZE, 32..=38)] {
            let mut views = vec![];
            for seed in 1..40 {
                let s = Sudoku::new(n, seed * 7919);
                for g in 0..3 * n {
                    assert_eq!(group(n, g).fold(0, |p, i| p | 1 << s.solution[i]), all_of(n), "group {g}");
                }
                assert!(s.givens.iter().zip(&s.solution).all(|(d, s)| *d == 0 || d == s));
                assert_eq!(solutions(&mut s.givens.clone()), 1);
                let givens = s.givens.iter().filter(|c| **c > 0).count();
                assert!(rest.contains(&givens), "{givens} digits at the start");
                assert!(!views.contains(&s.solution));
                views.push(s.solution);
            }
        }
    }

    #[test]
    fn play_note_undo() {
        for n in [SMALL, LARGE_SIZE] {
            one_game(n);
        }
    }

    fn one_game(n: usize) {
        let mut s = Sudoku::new(n, 5);
        let i = s.chosen;
        let (correct, wrong) = (s.solution[i], s.solution[i] % n as u8 + 1);
        s.pencil = true;
        s.place_at(wrong);
        s.place_at(correct);
        assert_eq!(s.cell(i), (0, 1 << correct | 1 << wrong));
        s.pencil = false;
        s.place_at(wrong);
        assert_eq!(s.cell(i).0, wrong);
        s.erase();
        assert_eq!(s.cell(i), (0, 1 << correct | 1 << wrong), "the notes come back");
        s.place_at(correct);
        assert!(!s.duplicated(i) && !s.finished());
        // A starting cell does not change.
        let givens = s.clone();
        s.chosen = (0..n * n).find(|i| s.given(*i)).unwrap();
        s.place_at(wrong);
        s.erase();
        assert_eq!(s.cells, givens.cells);
        for _ in 0..9 {
            s.undo();
        }
        assert_eq!((&s.cells, s.chosen, s.cell(i)), (&s.givens, i, (0, 0)));
        for i in 0..n * n {
            if !s.given(i) {
                s.chosen = i;
                s.place_at(s.solution[i]);
            }
        }
        assert!(s.finished() && (1..=n as u8).all(|c| s.rest(c) == 0) && s.filled() == 100);
    }

    #[test]
    fn duplicates_and_notes_around() {
        let mut s = Sudoku::new(LARGE_SIZE, 5);
        let i = s.chosen;
        let neighbour = linked(LARGE_SIZE, i).find(|j| *j != i && !s.given(*j)).unwrap();
        let digit = linked(LARGE_SIZE, i).find(|j| s.given(*j)).map(|j| s.cells[j]).unwrap();
        s.pencil = true;
        s.chosen = neighbour;
        s.place_at(s.solution[i]);
        s.pencil = false;
        s.chosen = i;
        s.place_at(digit);
        assert!(s.duplicated(i), "crossed out, without giving the solution");
        s.place_at(s.solution[i]);
        assert_eq!(s.cell(neighbour), (0, 0), "the neighbouring note goes away");
        s.undo();
        assert_eq!((s.cell(neighbour), s.chosen), ((0, 1 << s.solution[i]), i), "and comes back");
        // Full but wrong: neither finished, nor revealed cell by cell.
        for j in 0..81 {
            if !s.given(j) && s.cells[j] != s.solution[j] {
                s.chosen = j;
                s.place_at(if j == i { digit } else { s.solution[j] });
            }
        }
        assert!(s.full_one() || s.cells[i] == 0);
        if s.cells[i] == 0 {
            s.chosen = i;
            s.place_at(digit);
        }
        assert!(s.full_one() && !s.finished());
    }

    #[test]
    fn damaged_file_is_ignored() {
        let f = std::env::temp_dir().join(format!("kolib-sudoku-{}.json", std::process::id()));
        let s = Sudoku::new(SMALL, 3);
        s.save(&f);
        assert_eq!(Sudoku::load(&f), Some(s.clone()));
        Sudoku { cells: vec![1; 80], ..s }.save(&f);
        assert_eq!(Sudoku::load(&f), None);
        std::fs::remove_file(&f).unwrap();
        assert_eq!(Sudoku::load(&f), None);
    }
}
