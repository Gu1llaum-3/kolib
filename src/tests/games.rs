//! Every game, played through the screen.

use super::*;

/// Play a grid to the end. Starts from the menu and returns to it.
pub fn sudoku(a: &mut App<Paper>, data: &std::path::Path) {
    let file_path = data.join("sudoku.json");
    let saved = || serde_json::from_slice::<serde_json::Value>(&std::fs::read(&file_path).unwrap()).unwrap();
    let numbers = |c: &str| saved()[c].as_array().unwrap().iter().map(|n| n.as_u64().unwrap()).collect::<Vec<_>>();
    tap(a, 200., 122.);
    assert_eq!(a.screen(), Screen::Games);
    // The first time, the rules come first.
    tap(a, 200., 160.);
    assert_eq!(a.screen(), Screen::SudokuRules);
    tap(a, 400., 668.);
    assert_eq!(a.screen(), Screen::Sudoku);
    let cell = |a: &mut App<Paper>, i: usize| {
        tap(a, 27. + 54. * ((i % 9) as f32 + 0.5), 56. + 54. * ((i / 9) as f32 + 0.5));
    };
    let digit = |a: &mut App<Paper>, c: u64| tap(a, 27. + 54. * (c as f32 - 0.5), 590.);
    cell(a, 0);
    let (givens, solution) = (numbers("givens"), numbers("solution"));
    let empties: Vec<_> = (0..81).filter(|i| givens[*i] == 0).collect();
    // Choosing a cell only redraws pieces of the grid.
    a.device.shown.clear();
    cell(a, empties[1]);
    let redrawn: u32 = a.device.shown.iter().map(|(z, _)| z.area()).sum();
    assert!(redrawn < 1080 * 1440, "{redrawn} pixels: {:?}", a.device.shown);
    // A note, a digit, then undo both.
    tap(a, 430., 660.);
    digit(a, 5);
    tap(a, 430., 660.);
    assert_eq!(numbers("notes")[empties[1]], 1 << 5);
    digit(a, 5);
    assert_eq!(numbers("cells")[empties[1]], 5);
    tap(a, 100., 660.);
    tap(a, 100., 660.);
    assert_eq!((numbers("cells"), numbers("notes")), (givens.clone(), vec![0; 81]));
    // Leave, come back: the game is waiting.
    cell(a, empties[0]);
    digit(a, solution[empties[0]]);
    tap(a, 30., 27.);
    assert_eq!(a.screen(), Screen::Games);
    tap(a, 200., 160.);
    assert_eq!(a.screen(), Screen::Sudoku);
    for i in &empties[1..] {
        cell(a, *i);
        digit(a, solution[*i]);
    }
    assert_eq!(numbers("cells"), solution);
    // Finished: the grid disappears, two buttons offer another one.
    tap(a, 400., 660.);
    assert_ne!(numbers("solution"), solution, "a new grid");
    assert_eq!(a.screen(), Screen::Sudoku);
    // "?", then back to the same game, then change it.
    let grid = numbers("solution");
    tap(a, 503., 27.);
    assert_eq!(a.screen(), Screen::SudokuRules);
    tap(a, 400., 668.);
    assert_eq!((a.screen(), numbers("solution")), (Screen::Sudoku, grid.clone()));
    tap(a, 503., 27.);
    tap(a, 140., 668.);
    assert_eq!(a.screen(), Screen::Sudoku);
    // The small grid, to the end: its cells are larger, the keyboard only has six digits.
    let (givens, solution) = (numbers("givens"), numbers("solution"));
    assert_eq!((grid.len(), solution.len()), (81, 36));
    for i in (0..36).filter(|i| givens[*i] == 0) {
        tap(a, 27. + 81. * ((i % 6) as f32 + 0.5), 56. + 81. * ((i / 6) as f32 + 0.5));
        tap(a, 27. + 81. * (solution[i] as f32 - 0.5), 590.);
    }
    assert_eq!(numbers("cells"), solution);
    tap(a, 140., 660.);
    assert_eq!(numbers("cells").len(), 36);
    assert_ne!(numbers("solution"), solution, "finished: another small grid");
    tap(a, 30., 27.);
    crowns(a, data);
    sun_and_moon(a, data);
    minesweeper(a, data);
    twelve_heads(a, data);
    tap(a, 30., 70.);
    assert_eq!(a.screen(), Screen::Settings);
}

/// A Crowns grid to the end. Starts from the list of games and returns to it.
pub fn crowns(a: &mut App<Paper>, data: &std::path::Path) {
    let file_path = data.join("crowns.json");
    let saved = || serde_json::from_slice::<serde_json::Value>(&std::fs::read(&file_path).unwrap()).unwrap();
    let numbers = |c: &str| saved()[c].as_array().unwrap().iter().map(|n| n.as_u64().unwrap()).collect::<Vec<_>>();
    tap(a, 200., 270.);
    assert_eq!(a.screen(), Screen::CrownsRules);
    tap(a, 400., 668.);
    assert_eq!(a.screen(), Screen::Crowns);
    let cell = |a: &mut App<Paper>, i: usize| {
        tap(a, 30. + 60. * ((i % 8) as f32 + 0.5), 109. + 60. * ((i / 8) as f32 + 0.5));
    };
    a.device.shown.clear();
    cell(a, 9);
    let redrawn: u32 = a.device.shown.iter().map(|(z, _)| z.area()).sum();
    assert!(redrawn < 100_000, "one cross: {redrawn} pixels, {:?}", a.device.shown);
    assert_eq!(numbers("cells")[9], 1);
    cell(a, 9);
    assert_eq!(numbers("cells")[9], 2);
    // Undo, clear everything, dots.
    tap(a, 100., 668.);
    assert_eq!(numbers("cells")[9], 1);
    tap(a, 270., 668.);
    assert_eq!(numbers("cells"), vec![0; 64]);
    tap(a, 430., 668.);
    assert_eq!(saved()["dots"], false);
    tap(a, 430., 668.);
    // Solve by trial: the first crown of each row that goes with the others.
    let zones = numbers("zones");
    fn next_arg(z: &[u64], q: &mut Vec<usize>) -> bool {
        let l = q.len();
        l == 8
            || (0..8).any(|c| {
                let going = q
                    .iter()
                    .enumerate()
                    .all(|(m, d)| *d != c && z[m * 8 + d] != z[l * 8 + c] && (m + 1 < l || d.abs_diff(c) > 1));
                going && {
                    q.push(c);
                    next_arg(z, q) || {
                        q.pop();
                        false
                    }
                }
            })
    }
    let mut crowns_placed = vec![];
    assert!(next_arg(&zones, &mut crowns_placed));
    for (l, c) in crowns_placed.iter().enumerate() {
        while numbers("cells")[l * 8 + c] != 2 {
            a.device.shown.clear();
            cell(a, l * 8 + c);
        }
    }
    assert!(a.device.shown.iter().any(|(_, m)| *m == ink::Mode::Full), "the end cleans the screen");
    tap(a, 400., 660.);
    assert_ne!(numbers("zones"), zones, "finished: a new grid");
    assert_eq!((a.screen(), numbers("cells")), (Screen::Crowns, vec![0; 64]));
    tap(a, 30., 27.);
    assert_eq!(a.screen(), Screen::Games);
}

/// A Sun & Moon grid to the end. Starts from the list of games and returns to it.
pub fn sun_and_moon(a: &mut App<Paper>, data: &std::path::Path) {
    use crate::sun_and_moon::SunAndMoon;
    fn resolve(t: &mut SunAndMoon, i: usize) -> bool {
        if t.breaks_rule().contains(&true) {
            return false;
        }
        let Some(i) = (i..36).find(|i| t.cell(*i) == 0) else { return true };
        for _ in 0..2 {
            t.tap(i);
            if resolve(t, i + 1) {
                return true;
            }
        }
        t.tap(i);
        false
    }
    let read_page = || SunAndMoon::load(&data.join("sun_and_moon.json")).expect("saved game");
    tap(a, 200., 364.);
    assert_eq!(a.screen(), Screen::SunAndMoonRules);
    tap(a, 400., 668.);
    assert_eq!(a.screen(), Screen::SunAndMoon);
    let cell = |a: &mut App<Paper>, i: usize| {
        tap(a, 27. + 81. * ((i % 6) as f32 + 0.5), 106. + 81. * ((i / 6) as f32 + 0.5));
    };
    let (givens, mut solution) = (read_page(), read_page());
    assert!(resolve(&mut solution, 0));
    let empties: Vec<usize> = (0..36).filter(|i| !givens.given(*i)).collect();
    a.device.shown.clear();
    cell(a, empties[0]);
    let redrawn: u32 = a.device.shown.iter().map(|(z, _)| z.area()).sum();
    assert!(redrawn < 150_000, "one moon: {redrawn} pixels, {:?}", a.device.shown);
    assert_eq!(read_page().cell(empties[0]), 1);
    tap(a, 100., 668.);
    assert_eq!(read_page(), givens);
    cell(a, empties[1]);
    tap(a, 400., 668.);
    assert_eq!(read_page().filled_cells(), givens.filled_cells(), "clearing everything keeps the given cells");
    for i in &empties {
        while read_page().cell(*i) != solution.cell(*i) {
            a.device.shown.clear();
            cell(a, *i);
        }
    }
    assert!(read_page().finished());
    assert!(a.device.shown.iter().any(|(_, m)| *m == ink::Mode::Full), "the end cleans the screen");
    tap(a, 270., 668.);
    assert!(a.screen() == Screen::SunAndMoon && !read_page().finished());
    tap(a, 30., 27.);
    assert_eq!(a.screen(), Screen::Games);
}

/// A mine, then a Minesweeper grid to the end. Starts from the list of games and returns to it.
pub fn minesweeper(a: &mut App<Paper>, data: &std::path::Path) {
    use crate::minesweeper::{Minesweeper, OPEN_ITEM};
    let saved = || Minesweeper::load(&data.join("minesweeper.json")).expect("saved game");
    let mines = || {
        let v: serde_json::Value =
            serde_json::from_slice(&std::fs::read(data.join("minesweeper.json")).unwrap()).unwrap();
        v["mines"].as_array().unwrap().iter().map(|m| m.as_u64().unwrap() as usize).collect::<Vec<_>>()
    };
    tap(a, 200., 468.);
    assert_eq!(a.screen(), Screen::MinesweeperRules);
    tap(a, 400., 668.);
    assert_eq!(a.screen(), Screen::Minesweeper);
    let cell = |a: &mut App<Paper>, i: usize| {
        tap(a, 27. + 54. * ((i % 9) as f32 + 0.5), 106. + 54. * ((i / 9) as f32 + 0.5));
    };
    cell(a, 40);
    assert!(saved().open_cells() > 8 && !saved().finished());
    let placed = mines();
    // A flag protects the mine, then it is removed and the mine is tapped.
    tap(a, 400., 668.);
    cell(a, placed[0]);
    tap(a, 100., 668.);
    cell(a, placed[0]);
    assert_eq!((saved().to_find(), saved().lost()), (9, false));
    tap(a, 400., 668.);
    cell(a, placed[0]);
    tap(a, 100., 668.);
    cell(a, placed[0]);
    assert!(saved().lost());
    // "Undo" gives the game back, with a flag on the mine.
    tap(a, 100., 668.);
    assert_eq!((a.screen(), saved().finished(), saved().to_find()), (Screen::Minesweeper, false, 9));
    for i in (0..81).filter(|i| !placed.contains(i)) {
        if saved().cell(i) != OPEN_ITEM {
            cell(a, i);
        }
    }
    assert!(saved().won());
    tap(a, 400., 668.);
    assert_eq!((a.screen(), saved().number(), saved().open_cells()), (Screen::Minesweeper, 16, 0));
    tap(a, 503., 27.);
    tap(a, 100., 668.);
    assert_eq!((a.screen(), saved().number()), (Screen::Minesweeper, 10));
    tap(a, 30., 27.);
    assert_eq!(a.screen(), Screen::Games);
}

/// A game of Twelve Heads to the end. Starts from the list of games and returns to it.
pub fn twelve_heads(a: &mut App<Paper>, data: &std::path::Path) {
    use crate::twelve_heads::{Phase, TwelveHeads};
    let read_page = || TwelveHeads::load(&data.join("twelve_heads.json")).expect("saved game");
    tap(a, 200., 572.);
    assert_eq!(a.screen(), Screen::TwelveHeadsRules);
    tap(a, 400., 668.);
    assert_eq!(a.screen(), Screen::TwelveHeads);
    let card = |a: &mut App<Paper>, n: usize, i: usize| {
        tap(a, (540. - n as f32 * 62. + 4.) / 2. + i as f32 * 62. + 29., 500.);
    };
    // Choosing a card redraws neither the portrait nor the others.
    a.device.shown.clear();
    card(a, 8, 7);
    let redrawn: u32 = a.device.shown.iter().map(|(z, _)| z.area()).sum();
    assert!(redrawn < 600_000, "one card: {redrawn} pixels, {:?}", a.device.shown);
    assert!(read_page().is_chosen(read_page().hand()[7]));
    card(a, 8, 7);
    // With no card chosen, "Attack" does nothing.
    let mut f = read_page();
    tap(a, 400., 668.);
    assert_eq!(read_page(), f);
    let mut cleanings = 0;
    while !f.finished() {
        let (n, head) = (f.hand().len(), f.fallen());
        a.device.shown.clear();
        if f.too_strong() || n == 0 {
            tap(a, 140., 668.);
            f.change();
        } else {
            // The strongest to attack, what it takes to absorb.
            let mut order: Vec<usize> = (0..n).collect();
            order.sort_by_key(|i| std::cmp::Reverse(f.hand()[*i].value()));
            for i in order {
                if !f.can_confirm() {
                    card(a, n, i);
                    f.choose(i);
                }
            }
            tap(a, 400., 668.);
            f.confirm();
        }
        // The finger on the screen and the rules alone reach the same point, apart from the shuffling.
        assert_eq!(read_page(), f);
        let cleaned = a.device.shown.iter().any(|(_, m)| *m == ink::Mode::Full);
        assert!(cleaned || (f.fallen() == head && !f.finished()), "a new head cleans the screen");
        cleanings += cleaned as usize;
    }
    assert!(cleanings > 0 && matches!(f.phase(), Phase::Lost | Phase::Won));
    // The two levels from the end and from the rules, then a game left midway and found again.
    assert!(!f.hard(), "the first game is on normal");
    tap(a, 400., 668.);
    assert!(!read_page().finished() && read_page().fallen() == 0 && read_page().hard());
    for (x, hard) in [(100., false), (270., true)] {
        tap(a, 503., 27.);
        tap(a, x, 668.);
        assert_eq!((a.screen(), read_page().hard()), (Screen::TwelveHeads, hard));
    }
    card(a, 8, 2);
    let f = read_page();
    tap(a, 30., 27.);
    tap(a, 200., 572.);
    assert_eq!((a.screen(), read_page()), (Screen::TwelveHeads, f));
    tap(a, 30., 27.);
    assert_eq!(a.screen(), Screen::Games);
}
