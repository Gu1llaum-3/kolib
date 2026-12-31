//! Crowns: one crown per row, per column and per region, with no two touching.

use crate::books::state;
use crate::random::{Random, seed};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const N: usize = 8;
const CELLS: usize = N * N;
/// Region size: too small they give away the answer, too large they say nothing.
const ZONE: std::ops::RangeInclusive<usize> = 2..=16;

pub const CROSS: u8 = 1;
pub const CROWN: u8 = 2;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Crowns {
    zones: Vec<u8>,
    cells: Vec<u8>,
    /// For each move, the cells changed and what they contained.
    history: Vec<Vec<(usize, u8)>>,
    /// Show with a dot the cells that the crowns rule out.
    pub dots: bool,
}

impl Crowns {
    pub fn new(seed: u64) -> Self {
        let mut h = Random::new(seed);
        let zones = loop {
            if let Some(z) = generate_zones(&mut h) {
                break z;
            }
        };
        Crowns { zones, cells: vec![0; CELLS], history: vec![], dots: true }
    }

    pub fn random_game() -> Self {
        Self::new(seed())
    }

    /// None if the file is missing or inconsistent.
    pub fn load(file_path: &Path) -> Option<Self> {
        let q: Self = serde_json::from_slice(&std::fs::read(file_path).ok()?).ok()?;
        let correct = |v: &[u8], max: u8| v.len() == CELLS && v.iter().all(|x| *x <= max);
        let history = q.history.iter().flatten().all(|(i, v)| *i < CELLS && *v <= CROWN);
        (correct(&q.zones, N as u8 - 1) && correct(&q.cells, CROWN) && history).then_some(q)
    }

    pub fn save(&self, file_path: &Path) {
        if let Err(e) = state::write(file_path, self) {
            eprintln!("Crowns not saved: {e}");
        }
    }

    pub fn cell(&self, i: usize) -> u8 {
        self.cells[i]
    }

    /// The cell belongs to a different region from its right neighbour, from the one below.
    pub fn edges(&self, i: usize) -> (bool, bool) {
        let z = &self.zones;
        (i % N + 1 < N && z[i] != z[i + 1], i + N < CELLS && z[i] != z[i + N])
    }

    fn crowns_placed(&self) -> impl Iterator<Item = usize> {
        (0..CELLS).filter(|i| self.cells[*i] == CROWN)
    }

    pub fn placed(&self) -> usize {
        self.crowns_placed().count()
    }

    /// A crown placed elsewhere prevents placing one here.
    pub fn ruled_out(&self, i: usize) -> bool {
        self.crowns_placed().any(|r| r != i && conflict(&self.zones, r, i))
    }

    /// As the grid has only one solution, eight crowns without conflict give it.
    pub fn finished(&self) -> bool {
        self.placed() == N && !self.crowns_placed().any(|r| self.ruled_out(r))
    }

    /// Cross, crown, then nothing. A cell already marked with a dot does not need a cross.
    pub fn tap(&mut self, i: usize) {
        if self.finished() {
            return;
        }
        let v = match self.cells[i] {
            0 if self.dots && self.ruled_out(i) => CROWN,
            0 => CROSS,
            CROSS => CROWN,
            _ => 0,
        };
        self.history.push(vec![(i, self.cells[i])]);
        self.cells[i] = v;
    }

    pub fn clear_all(&mut self) {
        let made_move: Vec<_> = (0..CELLS).filter(|i| self.cells[*i] > 0).map(|i| (i, self.cells[i])).collect();
        if !made_move.is_empty() {
            self.history.push(made_move);
            self.cells.fill(0);
        }
    }

    pub fn undo(&mut self) {
        for (i, v) in self.history.pop().unwrap_or_default() {
            self.cells[i] = v;
        }
    }
}

fn conflict(z: &[u8], a: usize, b: usize) -> bool {
    let (l, c) = ((a / N).abs_diff(b / N), (a % N).abs_diff(b % N));
    l == 0 || c == 0 || z[a] == z[b] || (l == 1 && c == 1)
}

fn neighbours(i: usize) -> impl Iterator<Item = usize> {
    let (l, c) = (i / N, i % N);
    [(l > 0).then(|| i - N), (l + 1 < N).then(|| i + N), (c > 0).then(|| i - 1), (c + 1 < N).then(|| i + 1)]
        .into_iter()
        .flatten()
}

/// Eight regions growing around eight crowns, then adjusted as long as another solution exists.
fn generate_zones(h: &mut Random) -> Option<Vec<u8>> {
    let mut crowns_placed: Vec<usize> = (0..N).collect();
    while {
        h.shuffle(&mut crowns_placed);
        crowns_placed.windows(2).any(|p| p[0].abs_diff(p[1]) < 2)
    } {}
    let mut z = vec![u8::MAX; CELLS];
    for (l, c) in crowns_placed.iter().enumerate() {
        z[l * N + c] = l as u8;
    }
    loop {
        // The region first, then its cell: otherwise the large ones always grow faster.
        let k = h.up_to(N) as u8;
        let edge: Vec<usize> = (0..CELLS).filter(|i| z[*i] == u8::MAX && neighbours(*i).any(|j| z[j] == k)).collect();
        if !z.contains(&u8::MAX) {
            break;
        }
        if edge.is_empty() {
            continue;
        }
        let i = edge[h.up_to(edge.len())];
        z[i] = k;
    }
    for _ in 0..60 {
        let Some(other) = other_solution(&z, &crowns_placed) else {
            let good = (0..N as u8).all(|k| ZONE.contains(&z.iter().filter(|x| **x == k).count()));
            return (good && can_be_deduced(&z)).then_some(z);
        };
        // Giving the neighbouring region a cell of the other solution makes the latter wrong.
        let mut attempts: Vec<(usize, u8)> = (0..N)
            .filter(|l| other[*l] != crowns_placed[*l])
            .map(|l| l * N + other[l])
            .flat_map(|i| neighbours(i).map(move |j| (i, j)))
            .map(|(i, j)| (i, z[j]))
            .filter(|(i, k)| z[*i] != *k)
            .collect();
        h.shuffle(&mut attempts);
        let changed = attempts.into_iter().any(|(i, k)| {
            let size = |k: u8| z.iter().filter(|x| **x == k).count();
            if size(z[i]) <= *ZONE.start() || size(k) >= *ZONE.end() {
                return false;
            }
            let before = std::mem::replace(&mut z[i], k);
            let fits = in_one_piece(&z, before);
            if !fits {
                z[i] = before;
            }
            fits
        });
        if !changed {
            return None;
        }
    }
    None
}

fn in_one_piece(z: &[u8], k: u8) -> bool {
    let mut views = [false; CELLS];
    let mut pile: Vec<usize> = z.iter().position(|x| *x == k).into_iter().collect();
    while let Some(i) = pile.pop() {
        if !std::mem::replace(&mut views[i], true) {
            pile.extend(neighbours(i).filter(|j| z[*j] == k && !views[*j]));
        }
    }
    (0..CELLS).all(|i| z[i] != k || views[i])
}

/// The column of the crown of each row, in a solution that is not `known`.
fn other_solution(z: &[u8], known: &[usize]) -> Option<Vec<usize>> {
    fn following(z: &[u8], known: &[usize], q: &mut Vec<usize>, columns: u8, zones: u8) -> bool {
        let l = q.len();
        if l == N {
            return q != known;
        }
        for c in 0..N {
            let (bc, bz) = (1 << c, 1 << z[l * N + c]);
            if columns & bc != 0 || zones & bz != 0 || q.last().is_some_and(|p| p.abs_diff(c) < 2) {
                continue;
            }
            q.push(c);
            if following(z, known, q, columns | bc, zones | bz) {
                return true;
            }
            q.pop();
        }
        false
    }
    let mut q = vec![];
    following(z, known, &mut q, 0, 0).then_some(q)
}

/// The grid can be finished without guessing, with a single idea: a cell that would block every place still possible in
/// a row, a column or a region cannot hold a crown. One bit per cell: many are tried.
fn can_be_deduced(z: &[u8]) -> bool {
    let mask = |f: &dyn Fn(usize) -> bool| (0..CELLS).filter(|i| f(*i)).fold(0u64, |m, i| m | 1 << i);
    let blocked_cells: Vec<u64> = (0..CELLS).map(|i| mask(&|j| j != i && conflict(z, i, j))).collect();
    let units: Vec<u64> =
        (0..N).flat_map(|k| [mask(&|i| i / N == k), mask(&|i| i % N == k), mask(&|i| z[i] == k as u8)]).collect();
    let mut possible = u64::MAX;
    loop {
        let before = possible;
        for u in &units {
            let mut places = possible & u;
            if places == 0 {
                return false;
            }
            let mut all_marks = u64::MAX;
            while places != 0 {
                all_marks &= blocked_cells[places.trailing_zeros() as usize];
                places &= places - 1;
            }
            possible &= !all_marks;
        }
        if possible == before {
            return possible.count_ones() as usize == N;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solution(q: &Crowns) -> Vec<usize> {
        let s = other_solution(&q.zones, &[]).unwrap();
        assert_eq!(other_solution(&q.zones, &s), None, "only one solution");
        s.iter().enumerate().map(|(l, c)| l * N + c).collect()
    }

    #[test]
    fn grids_are_valid_and_different() {
        let mut views = vec![];
        for g in 1..40 {
            let q = Crowns::new(g * 7919);
            solution(&q);
            assert!((0..N as u8).all(|k| in_one_piece(&q.zones, k)));
            assert!((0..N as u8).all(|k| ZONE.contains(&q.zones.iter().filter(|z| **z == k).count())));
            assert!(!views.contains(&q.zones));
            views.push(q.zones);
        }
    }

    #[test]
    fn play_clear_undo() {
        let mut q = Crowns::new(5);
        let s = solution(&q);
        q.tap(s[0]);
        assert_eq!(q.cell(s[0]), CROSS);
        q.tap(s[0]);
        assert_eq!((q.cell(s[0]), q.placed()), (CROWN, 1));
        // A cell under a dot goes straight to the crown, and the two are in conflict.
        let blocked = (0..CELLS).find(|i| q.ruled_out(*i)).unwrap();
        q.tap(blocked);
        assert!(q.cell(blocked) == CROWN && q.ruled_out(blocked) && q.ruled_out(s[0]));
        q.clear_all();
        assert_eq!(q.placed(), 0);
        q.undo();
        assert_eq!(q.placed(), 2);
        q.undo();
        assert_eq!(q.cell(blocked), 0);
        for i in &s[1..] {
            while q.cell(*i) != CROWN {
                q.tap(*i);
            }
        }
        assert!(q.finished());
        q.tap(s[3]);
        assert!(q.finished(), "a finished grid no longer changes");
    }

    #[test]
    fn damaged_file_is_ignored() {
        let f = std::env::temp_dir().join(format!("kolib-crowns-{}.json", std::process::id()));
        let q = Crowns::new(3);
        q.save(&f);
        assert_eq!(Crowns::load(&f), Some(q.clone()));
        Crowns { zones: vec![9; CELLS], ..q }.save(&f);
        assert_eq!(Crowns::load(&f), None);
        std::fs::remove_file(&f).unwrap();
        assert_eq!(Crowns::load(&f), None);
    }
}
