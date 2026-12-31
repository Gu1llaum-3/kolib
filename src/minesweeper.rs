//! Minesweeper: open every cell except the mines, without ever having to guess.

use crate::books::state;
use crate::random::{Random, seed};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const N: usize = 9;
const CELLS: usize = N * N;
pub const FEW: usize = 10;
pub const MANY: usize = 16;

const HIDDEN: u8 = 0;
pub const OPEN_ITEM: u8 = 1;
const FLAG: u8 = 2;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Minesweeper {
    /// How many mines. They are only placed on the first tap, so that it goes well.
    number: usize,
    mines: Vec<usize>,
    cells: Vec<u8>,
    /// A tap places a flag instead of opening.
    pub flag: bool,
    blown_up: Option<usize>,
    seed: u64,
}

impl Minesweeper {
    pub fn new(number: usize, seed: u64) -> Self {
        let number = if number == MANY { MANY } else { FEW };
        Minesweeper { number, mines: vec![], cells: vec![HIDDEN; CELLS], flag: false, blown_up: None, seed }
    }

    pub fn random_game(number: usize) -> Self {
        Self::new(number, seed())
    }

    /// None if the file is missing or inconsistent.
    pub fn load(file_path: &Path) -> Option<Self> {
        let d: Self = serde_json::from_slice(&std::fs::read(file_path).ok()?).ok()?;
        let mines = d.mines.iter().all(|m| *m < CELLS)
            && d.mines.windows(2).all(|m| m[0] < m[1])
            && (d.mines.is_empty() || d.mines.len() == d.number);
        let cells = d.cells.len() == CELLS
            && d.cells.iter().all(|c| *c <= FLAG)
            && d.mines.iter().all(|m| d.cells[*m] != OPEN_ITEM)
            && (!d.mines.is_empty() || !d.cells.contains(&OPEN_ITEM));
        (matches!(d.number, FEW | MANY) && mines && cells && d.blown_up.is_none_or(|m| d.mines.contains(&m)))
            .then_some(d)
    }

    pub fn save(&self, file_path: &Path) {
        if let Err(e) = state::write(file_path, self) {
            eprintln!("Minesweeper not saved: {e}");
        }
    }

    pub fn number(&self) -> usize {
        self.number
    }

    pub fn cell(&self, i: usize) -> u8 {
        self.cells[i]
    }

    pub fn open_cells(&self) -> usize {
        self.cells.iter().filter(|c| **c == OPEN_ITEM).count()
    }

    /// Negative if too many flags were placed.
    pub fn to_find(&self) -> i32 {
        self.number as i32 - self.cells.iter().filter(|c| **c == FLAG).count() as i32
    }

    /// What an open cell says.
    pub fn around(&self, i: usize) -> usize {
        neighbours(i).filter(|v| self.mines.contains(v)).count()
    }

    fn flags(&self, i: usize) -> usize {
        neighbours(i).filter(|v| self.cells[*v] == FLAG).count()
    }

    /// More flags around than mines: one of them is wrong.
    pub fn breaks_rule(&self, i: usize) -> bool {
        self.cells[i] == OPEN_ITEM && self.flags(i) > self.around(i)
    }

    pub fn lost(&self) -> bool {
        self.blown_up.is_some()
    }

    pub fn won(&self) -> bool {
        !self.lost() && self.open_cells() == CELLS - self.number
    }

    pub fn finished(&self) -> bool {
        self.lost() || self.won()
    }

    pub fn tap(&mut self, i: usize) {
        if self.finished() {
            return;
        }
        match self.cells[i] {
            // A digit with all its flags opens the rest: far fewer taps, hence less waiting.
            OPEN_ITEM => {
                if self.flags(i) == self.around(i) {
                    neighbours(i).for_each(|v| self.open(v));
                }
            }
            c if self.flag => self.cells[i] = if c == FLAG { HIDDEN } else { FLAG },
            FLAG => {}
            _ => {
                if self.mines.is_empty() {
                    self.mines = place_at(self.number, i, &mut Random::new(self.seed));
                }
                self.open(i);
            }
        }
    }

    fn open(&mut self, i: usize) {
        if self.cells[i] != HIDDEN {
            return;
        }
        if self.mines.contains(&i) {
            self.blown_up = Some(i);
            return;
        }
        self.cells[i] = OPEN_ITEM;
        if self.around(i) == 0 {
            neighbours(i).for_each(|v| self.open(v));
        }
    }

    /// Only after a mine: opening a safe cell is never regretted. The mine is known, it gets a flag.
    pub fn undo(&mut self) {
        if let Some(m) = self.blown_up.take() {
            self.cells[m] = FLAG;
        }
    }
}

fn neighbours(i: usize) -> impl Iterator<Item = usize> {
    let (l, c) = (i / N, i % N);
    (l.saturating_sub(1)..(l + 2).min(N))
        .flat_map(move |m| (c.saturating_sub(1)..(c + 2).min(N)).map(move |d| m * N + d))
        .filter(move |v| *v != i)
}

/// Mines away from the first cell opened, placed so that everything can be deduced from it.
fn place_at(number: usize, start_point: usize, h: &mut Random) -> Vec<usize> {
    let mut free_cells: Vec<usize> =
        (0..CELLS).filter(|i| *i != start_point && neighbours(start_point).all(|v| v != *i)).collect();
    loop {
        h.shuffle(&mut free_cells);
        let mut mines = free_cells[..number].to_vec();
        mines.sort_unstable();
        if can_be_deduced(&mines, start_point) {
            return mines;
        }
    }
}

/// One bit per cell.
type Set = u128;

fn cells(l: Set) -> impl Iterator<Item = usize> {
    (0..CELLS).filter(move |i| l >> i & 1 == 1)
}

/// Each digit says how many mines a set of cells hides, and so does the total number of mines. Comparing these sets
/// two by two is what one does mentally: if that is enough to the end, nobody has to guess.
fn can_be_deduced(mines: &[usize], start_point: usize) -> bool {
    let around: Vec<Set> = (0..CELLS).map(|i| neighbours(i).fold(0, |l, v| l | 1 << v)).collect();
    let mined: Set = mines.iter().fold(0, |l, m| l | 1 << m);
    let all_marks: Set = (1 << CELLS) - 1;
    let (mut open_cells, mut found): (Set, Set) = (1 << start_point, 0);
    loop {
        let unknown = all_marks & !open_cells & !found;
        if unknown & !mined == 0 {
            return true;
        }
        let mut sets: Vec<(Set, u32)> = cells(open_cells)
            .map(|i| (around[i] & unknown, (around[i] & mined & !found).count_ones()))
            .filter(|(l, _)| *l != 0)
            .collect();
        sets.push((unknown, (mined & !found).count_ones()));
        sets.sort_unstable();
        sets.dedup();
        let (mut safe_cells, mut traps): (Set, Set) = (0, 0);
        for (a, n) in &sets {
            if *n == 0 {
                safe_cells |= a;
            } else if *n == a.count_ones() {
                traps |= a;
            }
            for (b, m) in &sets {
                // All the extra mines are in what `b` has beyond `a`, which is therefore full of them.
                let extra = b & !a;
                if extra != 0 && *m >= *n && m - n == extra.count_ones() {
                    traps |= extra;
                    safe_cells |= a & !b;
                }
                if a & !b == 0 && m == n {
                    safe_cells |= extra;
                }
            }
        }
        if safe_cells | traps == 0 {
            return false;
        }
        open_cells |= safe_cells;
        found |= traps;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grids_need_no_guessing() {
        for number in [FEW, MANY] {
            for g in 0..60 {
                let start_point = (g as usize * 37) % CELLS;
                let mut d = Minesweeper::new(number, g * 7919 + 1);
                d.tap(start_point);
                assert!(!d.lost() && d.open_cells() > 1, "the first tap opens an area");
                assert_eq!(d.mines.len(), number);
                // The deduction marks no mine as safe, and the game is won without flags.
                for i in (0..CELLS).filter(|i| !d.mines.contains(i)).collect::<Vec<_>>() {
                    if d.cell(i) == HIDDEN {
                        d.tap(i);
                    }
                }
                assert!(d.won());
            }
        }
    }

    #[test]
    fn guessing_is_detected() {
        // The bottom corner, enclosed by three mines: nothing tells what it hides.
        let corner = CELLS - 1;
        let mut mines: Vec<usize> = neighbours(corner).collect();
        mines.sort_unstable();
        assert!(can_be_deduced(&mines, 0), "the mine count says the corner is safe");
        // Two cells on the edge, only one of them mined, seen by the same digits.
        let mut walled_in = vec![N * (N - 2), N * (N - 2) + 1, N * (N - 2) + 2, N * (N - 1) + 2, N * (N - 1)];
        walled_in.sort_unstable();
        assert!(!can_be_deduced(&walled_in, N - 1));
    }

    #[test]
    fn flags_mine_and_undo() {
        let mut d = Minesweeper::new(FEW, 11);
        d.tap(40);
        let mine = d.mines[0];
        let digit = neighbours(mine).find(|v| d.cell(*v) == OPEN_ITEM).or_else(|| {
            let v = neighbours(mine).find(|v| !d.mines.contains(v)).unwrap();
            d.tap(v);
            Some(v)
        });
        let digit = digit.unwrap();
        // All the flags around a digit, then the digit: the rest opens.
        d.flag = true;
        for v in neighbours(digit).filter(|v| d.mines.contains(v)).collect::<Vec<_>>() {
            d.tap(v);
            assert_eq!(d.cell(v), FLAG);
        }
        d.tap(digit);
        assert!(neighbours(digit).all(|v| d.cell(v) != HIDDEN) && !d.lost());
        // A flag protects its cell.
        d.flag = false;
        d.tap(mine);
        assert!(!d.lost());
        d.flag = true;
        d.tap(mine);
        d.flag = false;
        let before = d.to_find();
        d.tap(mine);
        assert!(d.lost() && d.finished() && !d.won());
        d.undo();
        assert!(!d.finished());
        assert_eq!((d.cell(mine), d.to_find()), (FLAG, before - 1));
    }

    #[test]
    fn damaged_file_is_ignored() {
        let file_path = std::env::temp_dir().join(format!("kolib-demineur-{}.json", std::process::id()));
        let mut d = Minesweeper::new(FEW, 3);
        d.save(&file_path);
        assert_eq!(Minesweeper::load(&file_path), Some(d.clone()));
        d.tap(0);
        d.save(&file_path);
        assert_eq!(Minesweeper::load(&file_path), Some(d.clone()));
        d.mines.pop();
        d.save(&file_path);
        assert_eq!(Minesweeper::load(&file_path), None);
        std::fs::remove_file(&file_path).unwrap();
    }
}
