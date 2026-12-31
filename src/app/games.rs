//! The games. Every move is saved at once: one can close whenever one likes.

use super::twelve_heads::Gesture;
use super::*;
use crate::crowns::{CROWN, Crowns};
use crate::minesweeper::{self, Minesweeper, OPEN_ITEM};
use crate::sudoku::{LARGE_SIZE, SMALL, Sudoku};
use crate::sun_and_moon::SunAndMoon;
use crate::{CrownsCell, Games, MineCell, SudokuCell, SunAndMoonCell, SunAndMoonSign};
use slint::Model;

pub enum Move {
    Cell(i32),
    Digit(i32),
    Erase,
    Notes,
    Crowns(i32),
    Dots,
    SunAndMoon(i32),
    Mine(i32),
    /// In Minesweeper, what the finger does: place a flag, or open.
    Flag(bool),
    ClearAll,
    TwelveHeads(Gesture),
    /// In the game on screen.
    Undo,
    /// The side of the grid for Sudoku, the mines for Minesweeper; for Twelve Heads, 2 if it is hard.
    NewGame(i32),
}

/// The models stay the same: replacing them would redraw the whole grid on every move.
pub(super) struct Section {
    sudoku: Option<Sudoku>,
    cells: Rc<VecModel<SudokuCell>>,
    digits_left: Rc<VecModel<i32>>,
    crowns: Option<Crowns>,
    crowns_cells: Rc<VecModel<CrownsCell>>,
    sun_and_moon: Option<SunAndMoon>,
    sun_and_moon_cells: Rc<VecModel<SunAndMoonCell>>,
    sun_and_moon_signs: Rc<VecModel<SunAndMoonSign>>,
    minesweeper: Option<Minesweeper>,
    mines_cells: Rc<VecModel<MineCell>>,
}

impl<M: Device> App<M> {
    pub(super) fn connect_games(&self) {
        let j = self.ui.global::<Games>();
        macro_rules! connect {
            ($is_placed:ident, $made_move:expr $(, $a:ident)?) => {{
                let file = self.actions.clone();
                j.$is_placed(move |$($a)?| file.borrow_mut().push(Action::Play($made_move)));
            }};
        }
        connect!(on_choose, Move::Cell(i), i);
        connect!(on_place_at, Move::Digit(c), c);
        connect!(on_erase, Move::Erase);
        connect!(on_note_down, Move::Notes);
        connect!(on_tap_crowns, Move::Crowns(i), i);
        connect!(on_pointer, Move::Dots);
        connect!(on_tap_sun_and_moon, Move::SunAndMoon(i), i);
        connect!(on_tap_mine, Move::Mine(i), i);
        connect!(on_choose_flag, Move::Flag(d), d);
        connect!(on_clear_all, Move::ClearAll);
        connect!(on_choose_card, Move::TwelveHeads(Gesture::Choose(i)), i);
        connect!(on_strike, Move::TwelveHeads(Gesture::Confirm));
        connect!(on_swap_hand, Move::TwelveHeads(Gesture::Change));
        connect!(on_undo, Move::Undo);
        connect!(on_new_game, Move::NewGame(n), n);
        j.set_cells(self.section.cells.clone().into());
        j.set_digits_left(self.section.digits_left.clone().into());
        j.set_crowns_cells(self.section.crowns_cells.clone().into());
        j.set_sun_and_moon_cells(self.section.sun_and_moon_cells.clone().into());
        j.set_sun_and_moon_signs(self.section.sun_and_moon_signs.clone().into());
        j.set_mines_cells(self.section.mines_cells.clone().into());
        j.set_twelve_heads_cards(self.table.cards.clone().into());
    }

    fn game_file(&self, name: &str) -> PathBuf {
        self.directories.data.join(name)
    }

    fn save_sudoku(&self) {
        if let Some(s) = &self.section.sudoku {
            s.save(&self.game_file("sudoku.json"));
        }
    }

    fn save_crowns(&self) {
        if let Some(q) = &self.section.crowns {
            q.save(&self.game_file("crowns.json"));
        }
    }

    fn save_sun_and_moon(&self) {
        if let Some(t) = &self.section.sun_and_moon {
            t.save(&self.game_file("sun_and_moon.json"));
        }
    }

    fn save_minesweeper(&self) {
        if let Some(d) = &self.section.minesweeper {
            d.save(&self.game_file("minesweeper.json"));
        }
    }

    /// Prepares the game for the requested screen, and says which one to show: with no saved game, start with the rules.
    pub(super) fn open_games(&mut self, e: Screen) -> Screen {
        if !matches!(
            e,
            Screen::Games
                | Screen::Sudoku
                | Screen::Crowns
                | Screen::SunAndMoon
                | Screen::Minesweeper
                | Screen::TwelveHeads
        ) {
            return e;
        }
        if self.section.sudoku.is_none() {
            self.section.sudoku = Sudoku::load(&self.game_file("sudoku.json"));
        }
        if self.section.crowns.is_none() {
            self.section.crowns = Crowns::load(&self.game_file("crowns.json"));
        }
        if self.section.sun_and_moon.is_none() {
            self.section.sun_and_moon = SunAndMoon::load(&self.game_file("sun_and_moon.json"));
        }
        if self.section.minesweeper.is_none() {
            self.section.minesweeper = Minesweeper::load(&self.game_file("minesweeper.json"));
        }
        let twelve_heads = self.prepare_twelve_heads(e == Screen::TwelveHeads);
        let towards = match e {
            Screen::TwelveHeads if !twelve_heads => Screen::TwelveHeadsRules,
            Screen::Sudoku if self.section.sudoku.is_none() => {
                self.section.sudoku = Some(new_sudoku(LARGE_SIZE));
                self.save_sudoku();
                Screen::SudokuRules
            }
            Screen::Crowns if self.section.crowns.is_none() => {
                self.section.crowns = Some(drag("Crowns", Crowns::random_game));
                self.save_crowns();
                Screen::CrownsRules
            }
            Screen::SunAndMoon if self.section.sun_and_moon.is_none() => {
                self.section.sun_and_moon = Some(drag("Sun & Moon", SunAndMoon::random_game));
                self.save_sun_and_moon();
                Screen::SunAndMoonRules
            }
            Screen::Minesweeper if self.section.minesweeper.is_none() => {
                self.section.minesweeper = Some(Minesweeper::random_game(minesweeper::FEW));
                self.save_minesweeper();
                Screen::MinesweeperRules
            }
            _ => e,
        };
        self.show_sudoku();
        self.show_crowns();
        self.show_sun_and_moon();
        self.show_minesweeper();
        towards
    }

    pub(super) fn play(&mut self, c: Move) {
        self.cause = Cause::Detail;
        let c = match c {
            Move::TwelveHeads(g) => return self.play_twelve_heads(g),
            Move::NewGame(n) if matches!(self.ui.get_screen(), Screen::TwelveHeads | Screen::TwelveHeadsRules) => {
                return self.new_twelve_heads(n == 2);
            }
            c => c,
        };
        let finished = match self.ui.get_screen() {
            Screen::Crowns | Screen::CrownsRules => self.play_crowns(c),
            Screen::SunAndMoon | Screen::SunAndMoonRules => self.play_sun_and_moon(c),
            Screen::Minesweeper | Screen::MinesweeperRules => self.play_minesweeper(c),
            _ => self.play_sudoku(c),
        };
        // A whole grid disappears or arrives: without cleaning, the old one would show through.
        if finished {
            self.cause = Cause::Everything;
        }
    }

    fn play_sudoku(&mut self, c: Move) -> bool {
        let Some(s) = &mut self.section.sudoku else { return false };
        let before = s.finished();
        match c {
            Move::Cell(i) => s.chosen = (i.max(0) as usize).min(s.side() * s.side() - 1),
            Move::Digit(c) => s.place_at(c as u8),
            Move::Erase => s.erase(),
            Move::Notes => s.pencil = !s.pencil,
            Move::Undo => s.undo(),
            Move::NewGame(n) => *s = new_sudoku(n as usize),
            _ => return false,
        }
        let changed = s.finished() != before;
        self.save_sudoku();
        self.show_sudoku();
        if matches!(c, Move::NewGame(_)) {
            self.ui.set_screen(Screen::Sudoku);
            return true;
        }
        changed
    }

    fn play_crowns(&mut self, c: Move) -> bool {
        let Some(q) = &mut self.section.crowns else { return false };
        let before = q.finished();
        match c {
            Move::Crowns(i) => q.tap((i.max(0) as usize).min(63)),
            Move::Dots => q.dots = !q.dots,
            Move::ClearAll => q.clear_all(),
            Move::Undo => q.undo(),
            Move::NewGame(_) => *q = drag("Crowns", Crowns::random_game),
            _ => return false,
        }
        let changed = q.finished() != before;
        self.save_crowns();
        self.show_crowns();
        if matches!(c, Move::NewGame(_)) {
            self.ui.set_screen(Screen::Crowns);
            return true;
        }
        changed
    }

    fn play_sun_and_moon(&mut self, c: Move) -> bool {
        let Some(t) = &mut self.section.sun_and_moon else { return false };
        let before = t.finished();
        match c {
            Move::SunAndMoon(i) => t.tap((i.max(0) as usize).min(35)),
            Move::ClearAll => t.clear_all(),
            Move::Undo => t.undo(),
            Move::NewGame(_) => *t = drag("Sun & Moon", SunAndMoon::random_game),
            _ => return false,
        }
        let changed = t.finished() != before;
        self.save_sun_and_moon();
        self.show_sun_and_moon();
        if matches!(c, Move::NewGame(_)) {
            self.ui.set_screen(Screen::SunAndMoon);
            return true;
        }
        changed
    }

    fn play_minesweeper(&mut self, c: Move) -> bool {
        let Some(d) = &mut self.section.minesweeper else { return false };
        let before = d.finished();
        match c {
            // The first tap places the mines: the log will tell whether the Kobo does it fast enough.
            Move::Mine(i) if d.open_cells() == 0 => {
                drag("minesweeper", || d.tap((i.max(0) as usize).min(80)));
            }
            Move::Mine(i) => d.tap((i.max(0) as usize).min(80)),
            Move::Flag(b) => d.flag = b,
            Move::Undo => d.undo(),
            Move::NewGame(n) => *d = Minesweeper::random_game(n.max(0) as usize),
            _ => return false,
        }
        let changed = d.finished() != before;
        self.save_minesweeper();
        self.show_minesweeper();
        if matches!(c, Move::NewGame(_)) {
            self.ui.set_screen(Screen::Minesweeper);
            return true;
        }
        changed
    }

    fn show_sudoku(&self) {
        let j = self.ui.global::<Games>();
        let Some(s) = &self.section.sudoku else { return };
        let chosen = s.cell(s.chosen).0;
        let n = s.side();
        if self.section.cells.row_count() != n * n {
            self.section.cells.set_vec(vec![SudokuCell::default(); n * n]);
            self.section.digits_left.set_vec(vec![0; n]);
        }
        j.set_side(n as i32);
        for i in 0..n * n {
            let (c, notes) = s.cell(i);
            let cell = SudokuCell {
                digit: c.into(),
                notes: if c == 0 { notes.into() } else { 0 },
                given: s.given(i),
                chosen: i == s.chosen && !s.finished(),
                same_symbol: c > 0 && c == chosen && !s.finished(),
                doubled: s.duplicated(i),
            };
            place_at(&self.section.cells, i, cell);
        }
        for c in 1..=n {
            place_at(&self.section.digits_left, c - 1, s.rest(c as u8) as i32);
        }
        j.set_pencil(s.pencil);
        j.set_finished(s.finished());
        j.set_full_one(s.full_one());
        j.set_filled(s.filled() as i32);
        j.set_started(true);
    }

    fn show_crowns(&self) {
        let j = self.ui.global::<Games>();
        let Some(q) = &self.section.crowns else { return };
        for i in 0..64 {
            let (right, bottom) = q.edges(i);
            let ruled_out = q.ruled_out(i);
            let cell = CrownsCell {
                state: q.cell(i).into(),
                dot: q.dots && q.cell(i) == 0 && ruled_out && !q.finished(),
                in_conflict: q.cell(i) == CROWN && ruled_out,
                right,
                bottom,
            };
            place_at(&self.section.crowns_cells, i, cell);
        }
        j.set_dots(q.dots);
        j.set_crowns_placed(q.placed() as i32);
        j.set_crowns_finished(q.finished());
        j.set_crowns_started(true);
    }

    fn show_sun_and_moon(&self) {
        let j = self.ui.global::<Games>();
        let Some(t) = &self.section.sun_and_moon else { return };
        let mistakes = t.breaks_rule();
        for (i, in_conflict) in mistakes.into_iter().enumerate() {
            let cell = SunAndMoonCell { symbol: t.cell(i).into(), given: t.given(i), in_conflict };
            place_at(&self.section.sun_and_moon_cells, i, cell);
        }
        let signs = t.signs().iter().map(|s| SunAndMoonSign { cell: s.a as i32, below: s.b != s.a + 1, same: s.same });
        let signs: Vec<_> = signs.collect();
        if self.section.sun_and_moon_signs.iter().ne(signs.iter().cloned()) {
            self.section.sun_and_moon_signs.set_vec(signs);
        }
        j.set_sun_and_moon_filled(t.filled_cells() as i32);
        j.set_sun_and_moon_finished(t.finished());
        j.set_sun_and_moon_started(true);
    }

    fn show_minesweeper(&self) {
        let j = self.ui.global::<Games>();
        let Some(d) = &self.section.minesweeper else { return };
        for i in 0..minesweeper::N * minesweeper::N {
            let number = if d.cell(i) == OPEN_ITEM { d.around(i) as i32 } else { 0 };
            place_at(
                &self.section.mines_cells,
                i,
                MineCell { state: d.cell(i).into(), number, in_conflict: d.breaks_rule(i) },
            );
        }
        j.set_mines(d.number() as i32);
        j.set_mines_to_find(d.to_find());
        j.set_mines_open(d.open_cells() as i32);
        j.set_mines_flag(d.flag);
        j.set_mines_lost(d.lost());
        j.set_mines_finished(d.finished());
        j.set_mines_started(true);
    }
}

fn new_sudoku(side: usize) -> Sudoku {
    let side = if side == SMALL { SMALL } else { LARGE_SIZE };
    drag(&format!("sudoku {side} × {side}"), || Sudoku::random_game(side))
}

/// The log will tell whether the Kobo generates a grid fast enough.
fn drag<T>(name: &str, random_game: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let grid = random_game();
    eprintln!("{name} grid generated in {} ms", start.elapsed().as_millis());
    grid
}

pub(super) fn place_at<T: Clone + PartialEq + 'static>(m: &VecModel<T>, i: usize, v: T) {
    if m.row_data(i).is_some_and(|a| a != v) {
        m.set_row_data(i, v);
    }
}

impl Default for Section {
    fn default() -> Self {
        Section {
            sudoku: None,
            cells: Rc::new(VecModel::from(vec![SudokuCell::default(); 81])),
            digits_left: Rc::new(VecModel::from(vec![9; 9])),
            crowns: None,
            crowns_cells: Rc::new(VecModel::from(vec![CrownsCell::default(); 64])),
            sun_and_moon: None,
            sun_and_moon_cells: Rc::new(VecModel::from(vec![SunAndMoonCell::default(); 36])),
            sun_and_moon_signs: Rc::default(),
            minesweeper: None,
            mines_cells: Rc::new(VecModel::from(vec![MineCell::default(); 81])),
        }
    }
}
