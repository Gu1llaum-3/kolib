//! Sun & Moon: as many moons as suns in each line, never three in a row, and signs between the cells.

use crate::books::state;
use crate::random::{Random, seed};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const N: usize = 6;
const CELLS: usize = N * N;
/// Enough signs for them to matter, enough given cells to know where to start.
const SIGNS: usize = 9;
const DATA: usize = 8;

/// 0 nothing, then moon and sun.
const SUN: u8 = 2;

/// Two neighbouring cells, the smaller first: same, or different.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sign {
    pub a: usize,
    pub b: usize,
    pub same: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SunAndMoon {
    givens: Vec<u8>,
    signs: Vec<Sign>,
    cells: Vec<u8>,
    history: Vec<Vec<(usize, u8)>>,
}

impl SunAndMoon {
    pub fn new(seed: u64) -> Self {
        let mut h = Random::new(seed);
        loop {
            let solution = fill_in(&mut h);
            let mut signs: Vec<Sign> = (0..CELLS)
                .flat_map(|a| [(a % N + 1 < N).then_some((a, a + 1)), (a + N < CELLS).then_some((a, a + N))])
                .flatten()
                .map(|(a, b)| Sign { a, b, same: solution[a] == solution[b] })
                .collect();
            h.shuffle(&mut signs);
            signs.truncate(SIGNS);
            // Cells are removed as long as the grid can still be finished without guessing.
            let (mut givens, mut rest) = (solution, CELLS);
            let mut order: Vec<usize> = (0..CELLS).collect();
            h.shuffle(&mut order);
            for i in order {
                if rest == DATA {
                    break;
                }
                let v = std::mem::take(&mut givens[i]);
                if can_be_deduced(&givens, &signs) {
                    rest -= 1;
                } else {
                    givens[i] = v;
                }
            }
            if rest == DATA {
                return SunAndMoon { cells: givens.clone(), givens, signs, history: vec![] };
            }
        }
    }

    pub fn random_game() -> Self {
        Self::new(seed())
    }

    /// None if the file is missing or inconsistent.
    pub fn load(file_path: &Path) -> Option<Self> {
        let t: Self = serde_json::from_slice(&std::fs::read(file_path).ok()?).ok()?;
        let correct = |v: &[u8]| v.len() == CELLS && v.iter().all(|x| *x <= SUN);
        let neighbours = |s: &Sign| s.b < CELLS && (s.b == s.a + N || (s.b == s.a + 1 && s.a % N + 1 < N));
        (correct(&t.givens)
            && correct(&t.cells)
            && t.givens.iter().zip(&t.cells).all(|(d, c)| *d == 0 || d == c)
            && t.signs.iter().all(neighbours)
            && t.history.iter().flatten().all(|(i, v)| *i < CELLS && t.givens[*i] == 0 && *v <= SUN))
        .then_some(t)
    }

    pub fn save(&self, file_path: &Path) {
        if let Err(e) = state::write(file_path, self) {
            eprintln!("Sun & Moon not saved: {e}");
        }
    }

    pub fn cell(&self, i: usize) -> u8 {
        self.cells[i]
    }

    pub fn given(&self, i: usize) -> bool {
        self.givens[i] > 0
    }

    pub fn signs(&self) -> &[Sign] {
        &self.signs
    }

    pub fn filled_cells(&self) -> usize {
        self.cells.iter().filter(|c| **c > 0).count()
    }

    /// The cells breaking a rule. Those that are merely wrong are not revealed.
    pub fn breaks_rule(&self) -> [bool; CELLS] {
        let (c, mut f) = (&self.cells, [false; CELLS]);
        for line in lines() {
            for t in line.windows(3) {
                if c[t[0]] > 0 && t.iter().all(|i| c[*i] == c[t[0]]) {
                    t.iter().for_each(|i| f[*i] = true);
                }
            }
            for v in 1..=SUN {
                if line.iter().filter(|i| c[**i] == v).count() > N / 2 {
                    line.iter().filter(|i| c[**i] == v).for_each(|i| f[*i] = true);
                }
            }
        }
        for s in &self.signs {
            if c[s.a] > 0 && c[s.b] > 0 && (c[s.a] == c[s.b]) != s.same {
                (f[s.a], f[s.b]) = (true, true);
            }
        }
        f
    }

    pub fn finished(&self) -> bool {
        self.filled_cells() == CELLS && !self.breaks_rule().contains(&true)
    }

    /// Moon, sun, then nothing.
    pub fn tap(&mut self, i: usize) {
        if self.finished() || self.given(i) {
            return;
        }
        self.history.push(vec![(i, self.cells[i])]);
        self.cells[i] = (self.cells[i] + 1) % (SUN + 1);
    }

    pub fn clear_all(&mut self) {
        let placed: Vec<_> =
            (0..CELLS).filter(|i| self.cells[*i] != self.givens[*i]).map(|i| (i, self.cells[i])).collect();
        if !placed.is_empty() {
            self.history.push(placed);
            self.cells.clone_from(&self.givens);
        }
    }

    pub fn undo(&mut self) {
        for (i, v) in self.history.pop().unwrap_or_default() {
            self.cells[i] = v;
        }
    }
}

/// The six rows, then the six columns.
fn lines() -> impl Iterator<Item = [usize; N]> {
    (0..2 * N).map(|k| std::array::from_fn(|i| if k < N { k * N + i } else { i * N + k - N }))
}

/// The ways to fill a line: three of each, never three in a row. A bit set to 1 is a sun.
fn fillings() -> impl Iterator<Item = [u8; N]> {
    (0u8..1 << N)
        .filter(|m| m.count_ones() as usize == N / 2)
        .map(|m| std::array::from_fn(|i| 1 + (m >> i & 1)))
        .filter(|l: &[u8; N]| l.windows(3).all(|t| t[0] != t[1] || t[1] != t[2]))
}

fn fill_in(h: &mut Random) -> Vec<u8> {
    let mut choice: Vec<_> = fillings().collect();
    loop {
        let mut g = vec![];
        for _ in 0..N {
            h.shuffle(&mut choice);
            g.extend(choice[0]);
        }
        if (0..N).all(|c| choice.iter().any(|l| (0..N).all(|i| l[i] == g[i * N + c]))) {
            return g;
        }
    }
}

/// One line at a time: what all the ways to fill it have in common is certain. If that is enough to the end, the
/// solution is unique and nobody has to guess.
fn can_be_deduced(givens: &[u8], signs: &[Sign]) -> bool {
    let mut g = givens.to_vec();
    let choice: Vec<_> = fillings().collect();
    loop {
        let before = g.clone();
        for line in lines() {
            let place = |i: usize| line.iter().position(|x| *x == i);
            let dedans: Vec<_> = signs.iter().filter_map(|s| Some((place(s.a)?, place(s.b)?, s.same))).collect();
            let mut possible_ones = choice.iter().filter(|l| {
                (0..N).all(|i| g[line[i]] == 0 || g[line[i]] == l[i])
                    && dedans.iter().all(|(a, b, p)| (l[*a] == l[*b]) == *p)
            });
            let Some(first) = possible_ones.next() else { return false };
            let mut common = *first;
            for l in possible_ones {
                (0..N).filter(|i| common[*i] != l[*i]).collect::<Vec<_>>().into_iter().for_each(|i| common[i] = 0);
            }
            (0..N).filter(|i| common[*i] > 0).for_each(|i| g[line[i]] = common[i]);
        }
        if g == before {
            return !g.contains(&0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All the solutions, by trial, sharing nothing with the generator.
    fn solutions(t: &SunAndMoon) -> Vec<Vec<u8>> {
        fn following(t: &mut SunAndMoon, i: usize, found: &mut Vec<Vec<u8>>) {
            if t.breaks_rule().contains(&true) {
                return;
            }
            match (i..CELLS).find(|i| t.cells[*i] == 0) {
                None => found.push(t.cells.clone()),
                Some(i) => {
                    for v in 1..=SUN {
                        t.cells[i] = v;
                        following(t, i + 1, found);
                    }
                    t.cells[i] = 0;
                }
            }
        }
        let (mut t, mut s) = (t.clone(), vec![]);
        following(&mut t, 0, &mut s);
        s
    }

    #[test]
    fn only_one_solution() {
        for g in 0..40 {
            let t = SunAndMoon::new(g * 104_729 + 1);
            assert_eq!((t.filled_cells(), t.signs.len()), (DATA, SIGNS));
            assert_eq!(solutions(&t).len(), 1);
        }
        assert_ne!(SunAndMoon::new(1), SunAndMoon::new(4));
    }

    #[test]
    fn play_clear_undo() {
        let mut t = SunAndMoon::new(5);
        let solution = solutions(&t).remove(0);
        let given = (0..CELLS).find(|i| t.given(*i)).unwrap();
        let givens = t.clone();
        t.tap(given);
        assert_eq!(t, givens, "a given cell does not change");
        for (i, v) in solution.iter().enumerate() {
            while t.cells[i] != *v {
                assert!(!t.finished());
                t.tap(i);
            }
        }
        assert!(t.finished());
        t.clear_all();
        assert_eq!(t.cells, t.givens);
        t.undo();
        assert!(t.finished());
        t.undo();
        assert!(!t.finished());
    }

    #[test]
    fn mistakes_show() {
        let empty = SunAndMoon { givens: vec![0; CELLS], cells: vec![0; CELLS], signs: vec![], history: vec![] };
        let mistakes = |cells: &[(usize, u8)], signs: Vec<Sign>| {
            let mut t = SunAndMoon { signs, ..empty.clone() };
            cells.iter().for_each(|(i, v)| t.cells[*i] = *v);
            let f = t.breaks_rule();
            (0..CELLS).filter(|i| f[*i]).collect::<Vec<_>>()
        };
        assert_eq!(mistakes(&[(1, 1), (2, 1), (3, 1)], vec![]), [1, 2, 3]);
        assert_eq!(mistakes(&[(4, 1), (5, 1), (6, 1)], vec![]), [0; 0], "the line stops at the edge");
        assert_eq!(mistakes(&[(0, 2), (6, 2), (18, 2), (30, 2)], vec![]), [0, 6, 18, 30]);
        let sign = |same| vec![Sign { a: 0, b: 1, same }];
        assert_eq!(mistakes(&[(0, 1), (1, 2)], sign(true)), [0, 1]);
        assert_eq!(mistakes(&[(0, 1), (1, 2)], sign(false)), [0; 0]);
        assert_eq!(mistakes(&[(0, 1)], sign(true)), [0; 0]);
    }

    #[test]
    fn damaged_file_is_ignored() {
        let file_path = std::env::temp_dir().join(format!("kolib-sun_and_moon-{}.json", std::process::id()));
        let t = SunAndMoon::new(3);
        t.save(&file_path);
        assert_eq!(SunAndMoon::load(&file_path), Some(t.clone()));
        SunAndMoon { signs: vec![Sign { a: 5, b: 6, same: true }], ..t }.save(&file_path);
        assert_eq!(SunAndMoon::load(&file_path), None);
        std::fs::remove_file(&file_path).unwrap();
    }
}
