# Twelve Heads: how hard it is

Twelve Heads follows rules known to be hard. This is what was measured on 30 December 2026, what was kept, and what could still
be tried.

## How it was measured

A robot plays 6,000 games per setting. Each turn, it compares every combination in its hand, what it brings and what must be
discarded to take the hit. It does not look further than one turn. A person may do better or worse: the figures compare the
aids with each other, to within about one point. The program was a throwaway, outside the repository. The robot in the tests
(`src/twelve_heads.rs`) is simpler and wins less.

| Setting | Games won | Heads fallen |
|---|---|---|
| Original rules, two new hands | 7% | 8.9 |
| Attacks at −20% | 23% | 9.8 |
| Nine heads, three per rank | 25% | 7.4 of 9 |
| Lives at −20% | 26% | 10.1 |
| Three new hands | 28% | 10.2 |
| Hand of nine cards | 32% | 10.3 |
| One card drawn for each fallen head | 45% | 10.6 |
| Four new hands from the start | 55% | 11.1 |
| **One new hand earned back per beaten rank** | **55%** | 11.0 |
| Hand of ten cards | 64% | 11.2 |
| Six heads, two per rank | 67% | 5.6 of 6 |
| One hand per rank, and one card per head | 82% | 11.6 |

## Kept

- **Normal**: a new hand is earned after the jacks, then after the queens. As effective as four hands from the start,
  without touching the rules of the fight, and it gives a goal.
- **Hard**: the original rules. Medals only exist there.

## Other leads

- **A short game** with six heads: a good format on a reader, if a whole game feels long.
- **A card drawn for each fallen head**: if normal is still too hard. With the hand earned back, the robot wins four games out
  of five.
- **A hand of nine or ten cards**: effective, but eight cards already fill the width of the screen.
- **Lower lives or attacks**: little effect, and the numbers no longer allow finishing a head exactly.
- **Undo**: only for a move that reveals no card, otherwise one could look at the draw pile and go back.
- **Showing the next head**: not measured, the robot does not look far enough ahead to use it.
