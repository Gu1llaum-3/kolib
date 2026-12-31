//! Twelve Heads: beat twelve crowned heads on one's own with a deck of cards.

use crate::books::state;
use crate::random::{Random, seed};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// The rank first, from ace to king, then the suit: spade, heart, diamond, club.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Card(u8);

const SPADE: u8 = 0;
const HEART: u8 = 1;
const DIAMOND: u8 = 2;
const CLUB: u8 = 3;

/// Cards in hand, at most.
const HAND: usize = 8;
pub const HEADS: usize = 12;

impl Card {
    fn new(rank: u8, suit: u8) -> Self {
        Card(rank * 4 + suit)
    }

    /// From 0 for the ace to 12 for the king.
    pub fn rank(self) -> u8 {
        self.0 / 4
    }

    pub fn suit(self) -> u8 {
        self.0 % 4
    }

    pub fn value(self) -> u32 {
        match self.rank() {
            10 => 10,
            11 => 15,
            12 => 20,
            r => r as u32 + 1,
        }
    }

    /// Which of the twelve heads: 0 for the jack of spades, 11 for the king of clubs.
    pub fn head(self) -> usize {
        self.0 as usize - 40
    }

    pub fn queen_head(self) -> bool {
        self.rank() == 11
    }

    fn as_(self) -> bool {
        self.rank() == 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    Attack,
    Defence,
    Won,
    Lost,
}

/// What the chosen cards would do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    pub damage: u32,
    /// Life of the head after the move; negative if it falls with too much damage.
    pub rest: i32,
    /// Cards put back from the discard under the draw pile, then drawn, if their power applies.
    pub recovers: Option<usize>,
    pub draw_pile: Option<usize>,
    /// The attack it would have left, if a spade applies.
    pub attack: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TwelveHeads {
    /// The current head is the last one.
    castle: Vec<Card>,
    /// Cards are drawn from the end.
    draw_pile: Vec<Card>,
    discard: Vec<Card>,
    hand: Vec<Card>,
    /// Cards played against the current head: they leave with it.
    played_cards: Vec<Card>,
    damage: u32,
    shield: u32,
    chosen_cards: Vec<Card>,
    /// New hands still available.
    hand_swaps: u8,
    /// The original rules: no hand earned back. A game saved before there were levels was one of those.
    #[serde(default = "yes")]
    hard: bool,
    phase: Phase,
    seed: u64,
}

fn yes() -> bool {
    true
}

impl TwelveHeads {
    pub fn new(seed: u64, hard: bool) -> Self {
        let mut h = Random::new(seed);
        let mut castle = vec![];
        // The kings at the bottom, the jacks in front.
        for rank in [12, 11, 10] {
            let mut heads = [0, 1, 2, 3].map(|c| Card::new(rank, c));
            h.shuffle(&mut heads);
            castle.extend(heads);
        }
        let mut draw_pile: Vec<Card> = (0..40).map(Card).collect();
        h.shuffle(&mut draw_pile);
        let mut f = TwelveHeads {
            castle,
            draw_pile,
            discard: vec![],
            hand: vec![],
            played_cards: vec![],
            damage: 0,
            shield: 0,
            chosen_cards: vec![],
            hand_swaps: 2,
            hard,
            phase: Phase::Attack,
            seed: seed.wrapping_add(1),
        };
        f.draw_cards(HAND);
        f
    }

    pub fn random_game(hard: bool) -> Self {
        Self::new(seed(), hard)
    }

    /// None if the file is missing or inconsistent.
    pub fn load(file_path: &Path) -> Option<Self> {
        let f: Self = serde_json::from_slice(&std::fs::read(file_path).ok()?).ok()?;
        f.fits().then_some(f)
    }

    /// All fifty-two cards are there, once each, and the current head is one of them.
    fn fits(&self) -> bool {
        let mut cards: Vec<u8> = self.cards().map(|c| c.0).collect();
        // A head felled by an exact hit comes back into the game; none is lost.
        cards.sort_unstable();
        cards.iter().copied().eq(0..52)
            && self.castle.iter().all(|c| c.0 >= 40)
            && self.castle.is_empty() == (self.phase == Phase::Won)
            && self.hand.len() <= HAND
            && self.chosen_cards.iter().all(|c| self.hand.contains(c))
            && self.hand_swaps <= if self.hard { 2 } else { 4 }
    }

    fn cards(&self) -> impl Iterator<Item = Card> {
        [&self.castle, &self.draw_pile, &self.discard, &self.hand, &self.played_cards].into_iter().flatten().copied()
    }

    pub fn save(&self, file_path: &Path) {
        if let Err(e) = state::write(file_path, self) {
            eprintln!("Twelve Heads not saved: {e}");
        }
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn finished(&self) -> bool {
        matches!(self.phase, Phase::Won | Phase::Lost)
    }

    pub fn enemy(&self) -> Option<Card> {
        self.castle.last().copied()
    }

    pub fn fallen(&self) -> usize {
        HEADS - self.castle.len()
    }

    pub fn hand(&self) -> &[Card] {
        &self.hand
    }

    pub fn is_chosen(&self, c: Card) -> bool {
        self.chosen_cards.contains(&c)
    }

    pub fn draw_pile(&self) -> usize {
        self.draw_pile.len()
    }

    pub fn discard(&self) -> usize {
        self.discard.len()
    }

    pub fn hard(&self) -> bool {
        self.hard
    }

    /// The jacks or the queens have just fallen, and a hand was earned back.
    pub fn earned_back(&self) -> bool {
        !self.hard && matches!(self.fallen(), 4 | 8) && self.played_cards.is_empty()
    }

    pub fn hand_swaps(&self) -> u8 {
        self.hand_swaps
    }

    /// Life left, and starting life.
    pub fn life(&self) -> (u32, u32) {
        let full_one = self.enemy().map_or(0, |e| 2 * e.value());
        (full_one.saturating_sub(self.damage), full_one)
    }

    /// Attack left once the spades are counted, and starting attack.
    pub fn attack(&self) -> (u32, u32) {
        let full_one = self.enemy().map_or(0, Card::value);
        (full_one.saturating_sub(self.shield), full_one)
    }

    pub fn total(&self) -> u32 {
        self.chosen_cards.iter().map(|c| c.value()).sum()
    }

    pub fn blocked(&self, c: Card) -> bool {
        self.enemy().is_some_and(|e| e.suit() == c.suit())
    }

    /// Even giving up the whole hand, the head's blow could not be absorbed.
    pub fn too_strong(&self) -> bool {
        self.phase == Phase::Defence && self.hand.iter().map(|c| c.value()).sum::<u32>() < self.attack().0
    }

    pub fn choose(&mut self, i: usize) {
        let Some(&c) = self.hand.get(i) else { return };
        if self.finished() {
            return;
        }
        match self.chosen_cards.iter().position(|x| *x == c) {
            Some(k) => drop(self.chosen_cards.remove(k)),
            None => self.chosen_cards.push(c),
        }
    }

    /// One card, an ace with another, or cards of the same number without exceeding ten.
    fn go_together(&self) -> bool {
        let c = &self.chosen_cards;
        match c.len() {
            0 => false,
            1 => true,
            2 if c.iter().any(|x| x.as_()) => true,
            _ => !c[0].as_() && c.iter().all(|x| x.rank() == c[0].rank()) && self.total() <= 10,
        }
    }

    /// None if the chosen cards cannot be played together.
    pub fn preview(&self) -> Option<Move> {
        if self.phase != Phase::Attack || !self.go_together() {
            return None;
        }
        let total = self.total();
        let played = |suit| self.chosen_cards.iter().any(|c| c.suit() == suit && !self.blocked(*c));
        let damage = if played(CLUB) { 2 * total } else { total };
        let recovers = played(HEART).then(|| self.discard.len().min(total as usize));
        let place = HAND - (self.hand.len() - self.chosen_cards.len());
        let draw_pile =
            played(DIAMOND).then(|| place.min(total as usize).min(self.draw_pile.len() + recovers.unwrap_or(0)));
        let attack = played(SPADE).then(|| self.attack().0.saturating_sub(total));
        Some(Move { damage, rest: self.life().0 as i32 - damage as i32, recovers, draw_pile, attack })
    }

    pub fn can_confirm(&self) -> bool {
        match self.phase {
            Phase::Attack => self.preview().is_some(),
            Phase::Defence => self.total() >= self.attack().0,
            _ => false,
        }
    }

    pub fn confirm(&mut self) {
        if !self.can_confirm() {
            return;
        }
        let made_move = self.preview();
        let total = self.total();
        let chosen_cards = std::mem::take(&mut self.chosen_cards);
        self.hand.retain(|c| !chosen_cards.contains(c));
        match made_move {
            Some(made_move) => self.strike(made_move, chosen_cards, total),
            None => {
                self.discard.extend(chosen_cards);
                self.phase = Phase::Attack;
            }
        }
        self.judge();
    }

    fn strike(&mut self, made_move: Move, chosen_cards: Vec<Card>, total: u32) {
        // Hearts first: what they put under the draw pile can be drawn at once.
        if let Some(n) = made_move.recovers {
            self.random().shuffle(&mut self.discard);
            let below = self.discard.split_off(self.discard.len() - n);
            self.draw_pile.splice(0..0, below);
        }
        if let Some(n) = made_move.draw_pile {
            self.draw_cards(n);
        }
        if made_move.attack.is_some() {
            self.shield += total;
        }
        self.damage += made_move.damage;
        self.played_cards.extend(chosen_cards);
        if made_move.rest > 0 {
            self.phase = if self.attack().0 > 0 { Phase::Defence } else { Phase::Attack };
            return;
        }
        if let Some(e) = self.castle.pop() {
            // On an exact hit, the head changes sides: it is the next card drawn.
            if made_move.rest == 0 { self.draw_pile.push(e) } else { self.discard.push(e) }
        }
        self.discard.append(&mut self.played_cards);
        (self.damage, self.shield) = (0, 0);
        if self.castle.is_empty() {
            self.phase = Phase::Won;
        } else if self.earned_back() {
            self.hand_swaps += 1;
        }
    }

    /// Throw away the whole hand for eight new cards.
    pub fn change(&mut self) {
        if self.finished() || self.hand_swaps == 0 {
            return;
        }
        self.hand_swaps -= 1;
        self.chosen_cards.clear();
        self.discard.append(&mut self.hand);
        self.draw_cards(HAND);
        self.judge();
    }

    /// It is lost when one can neither play, nor absorb, nor change hands.
    fn judge(&mut self) {
        let stuck = self.too_strong() || (self.phase == Phase::Attack && self.hand.is_empty());
        if stuck && self.hand_swaps == 0 {
            self.phase = Phase::Lost;
        }
    }

    fn draw_cards(&mut self, n: usize) {
        let rest = self.draw_pile.len().saturating_sub(n);
        self.hand.extend(self.draw_pile.drain(rest..).rev());
        self.hand.sort_unstable_by_key(|c| (c.suit(), c.value()));
    }

    /// A fresh sequence for each shuffle, which depends on the game alone.
    fn random(&mut self) -> Random {
        self.seed = self.seed.wrapping_mul(0x9e37_79b9_7f4a_7c15).wrapping_add(0x5851);
        Random::new(self.seed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(rank: u8, suit: u8) -> Card {
        Card::new(rank, suit)
    }

    /// A game where the hand and the head are chosen, the rest being in the draw pile.
    fn section(enemy: Card, hand: &[Card]) -> TwelveHeads {
        let mut f = TwelveHeads::new(1, true);
        f.draw_pile.append(&mut f.hand);
        f.draw_pile.retain(|x| !hand.contains(x));
        f.hand = hand.to_vec();
        let i = f.castle.iter().position(|x| *x == enemy).unwrap();
        let last_index = f.castle.len() - 1;
        f.castle.swap(i, last_index);
        assert!(f.fits());
        f
    }

    fn played(f: &mut TwelveHeads, cards: &[Card]) {
        for x in cards {
            let i = f.hand.iter().position(|m| m == x).unwrap();
            f.choose(i);
        }
        assert!(f.can_confirm());
        f.confirm();
        assert!(f.fits());
    }

    #[test]
    fn the_four_powers() {
        // Clubs double, except against a club.
        let mut f = section(c(10, SPADE), &[c(6, CLUB), c(9, DIAMOND)]);
        played(&mut f, &[c(6, CLUB)]);
        assert_eq!((f.life(), f.phase()), ((6, 20), Phase::Defence));
        let mut f = section(c(10, CLUB), &[c(6, CLUB), c(9, DIAMOND)]);
        played(&mut f, &[c(6, CLUB)]);
        assert_eq!(f.life(), (13, 20));
        // Spades block, and it adds up.
        let mut f = section(c(11, HEART), &[c(3, SPADE), c(4, SPADE), c(9, DIAMOND), c(5, HEART)]);
        played(&mut f, &[c(3, SPADE)]);
        assert_eq!(f.attack(), (11, 15));
        played(&mut f, &[c(9, DIAMOND), c(5, HEART)]);
        assert_eq!((f.discard(), f.phase()), (2, Phase::Attack));
        played(&mut f, &[c(4, SPADE)]);
        assert_eq!(f.attack(), (6, 15));
        // Diamonds draw, without exceeding eight cards.
        let hand: Vec<Card> = (1..9).map(|r| c(r, DIAMOND)).collect();
        let mut f = section(c(10, SPADE), &hand);
        played(&mut f, &[c(5, DIAMOND)]);
        assert_eq!(f.hand().len(), 8);
        // Hearts put cards back under the draw pile.
        let mut f = section(c(10, SPADE), &[c(2, HEART), c(9, DIAMOND)]);
        let below = f.draw_pile.split_off(f.draw_pile.len() - 5);
        f.discard = below.clone();
        let before = f.draw_pile();
        played(&mut f, &[c(2, HEART)]);
        assert_eq!((f.draw_pile(), f.discard()), (before + 3, 2));
        assert!(f.draw_pile[..3].iter().all(|x| below.contains(x)), "underneath, not on top");
    }

    #[test]
    fn what_can_be_played_together() {
        let going = |cards: &[Card]| {
            let mut f = section(c(10, SPADE), cards);
            (0..cards.len()).for_each(|i| f.choose(i));
            f.preview()
        };
        assert!(going(&[c(0, SPADE), c(8, HEART)]).is_some(), "an ace with another card");
        assert!(going(&[c(0, SPADE), c(0, HEART)]).is_some(), "two aces");
        assert!(going(&[c(0, SPADE), c(0, HEART), c(0, CLUB)]).is_none());
        assert!(going(&[c(0, SPADE), c(1, HEART), c(1, CLUB)]).is_none());
        assert!(going(&[c(4, SPADE), c(4, HEART)]).is_some(), "two fives make ten");
        assert!(going(&[c(5, SPADE), c(5, HEART)]).is_none(), "two sixes make twelve");
        assert!(going(&[c(1, SPADE), c(1, HEART), c(1, DIAMOND), c(1, CLUB)]).is_some());
        assert!(going(&[c(2, SPADE), c(3, HEART)]).is_none());
        // Three threes, with diamond and club: eighteen damage, nine cards asked for.
        let made_move = going(&[c(2, HEART), c(2, DIAMOND), c(2, CLUB)]).unwrap();
        assert_eq!((made_move.damage, made_move.rest, made_move.draw_pile), (18, 2, Some(8)));
    }

    #[test]
    fn an_exact_hit_changes_sides() {
        let mut f = section(c(10, SPADE), &[c(9, CLUB), c(1, SPADE)]);
        played(&mut f, &[c(9, CLUB)]);
        assert_eq!((f.fallen(), f.draw_pile.last(), f.phase()), (1, Some(&c(10, SPADE)), Phase::Attack));
        assert_eq!(f.life().0, 20, "the next one is unharmed");
        let mut f = section(c(10, SPADE), &[c(9, CLUB), c(0, CLUB)]);
        played(&mut f, &[c(9, CLUB), c(0, CLUB)]);
        assert!(f.discard.contains(&c(10, SPADE)));
    }

    #[test]
    fn lose_swap_win() {
        let mut f = section(c(12, SPADE), &[c(3, SPADE), c(1, HEART)]);
        played(&mut f, &[c(3, SPADE)]);
        assert!(f.too_strong() && !f.finished(), "two new hands are left");
        f.change();
        assert_eq!((f.hand().len(), f.hand_swaps(), f.phase()), (8, 1, Phase::Defence));
        let mut f = section(c(12, SPADE), &[c(3, SPADE), c(1, HEART)]);
        f.hand_swaps = 0;
        played(&mut f, &[c(3, SPADE)]);
        assert_eq!(f.phase(), Phase::Lost);
        // The last head.
        let mut f = section(c(12, SPADE), &[c(9, CLUB), c(8, CLUB)]);
        let king = f.castle.pop().unwrap();
        f.discard.append(&mut f.castle);
        f.castle = vec![king];
        f.damage = 20;
        played(&mut f, &[c(9, CLUB)]);
        assert_eq!((f.phase(), f.fallen(), f.enemy()), (Phase::Won, 12, None));
    }

    /// Plays the best next move. Enough to go everywhere, not enough to play well.
    fn robot(f: &mut TwelveHeads) {
        let n = f.hand().len();
        if f.phase() == Phase::Defence {
            if f.too_strong() {
                return f.change();
            }
            // From smallest to largest, then what is in excess is taken back.
            let mut order: Vec<usize> = (0..n).collect();
            order.sort_by_key(|i| f.hand[*i].value());
            for i in &order {
                if !f.can_confirm() {
                    f.choose(*i);
                }
            }
            for i in order {
                if f.is_chosen(f.hand[i]) {
                    f.choose(i);
                    if !f.can_confirm() {
                        f.choose(i);
                    }
                }
            }
            return f.confirm();
        }
        let mut best = None;
        for m in 1u32..1 << n {
            if m.count_ones() > 4 {
                continue;
            }
            f.chosen_cards = (0..n).filter(|i| m >> i & 1 == 1).map(|i| f.hand[i]).collect();
            if let Some(k) = f.preview() {
                let following = if k.rest > 0 { k.attack.unwrap_or(f.attack().0) as i32 } else { 0 };
                let note = 2 * k.damage as i32 - k.rest.min(0).abs() * 2 - 3 * following
                    + if k.rest == 0 { 40 } else { 0 }
                    + 5 * k.draw_pile.unwrap_or(0) as i32
                    + 2 * k.recovers.unwrap_or(0) as i32
                    - f.total() as i32;
                if best.is_none_or(|(b, _)| note > b) {
                    best = Some((note, m));
                }
            }
        }
        match best {
            None => f.change(),
            Some((_, m)) => {
                f.chosen_cards = (0..n).filter(|i| m >> i & 1 == 1).map(|i| f.hand[i]).collect();
                f.confirm();
            }
        }
    }

    #[test]
    fn a_hand_earned_back_per_rank() {
        for (hard, wanted) in [(true, 2), (false, 3)] {
            let mut f = section(c(10, SPADE), &[c(9, CLUB), c(8, CLUB)]);
            f.hard = hard;
            // Only this jack is left in front of the queens and kings.
            let jack = f.castle.pop().unwrap();
            f.discard.extend(f.castle.drain(8..));
            f.castle.push(jack);
            played(&mut f, &[c(9, CLUB)]);
            assert_eq!((f.fallen(), f.hand_swaps(), f.earned_back()), (4, wanted, !hard));
        }
    }

    #[test]
    fn whole_games() {
        let (normal, hard) = (some_games(false), some_games(true));
        assert!(normal > hard, "{normal} won on normal, {hard} on hard");
        assert!(hard > 0 && normal < 300);
    }

    fn some_games(hard: bool) -> usize {
        let (mut wins, mut heads) = (0, 0);
        for g in 0..300 {
            let mut f = TwelveHeads::new(g * 7919, hard);
            let mut made_moves = 0;
            while !f.finished() {
                let before = f.clone();
                robot(&mut f);
                assert!(f.fits(), "after {before:?}");
                assert_ne!(f, before, "stuck");
                made_moves += 1;
                assert!(made_moves < 1000);
            }
            wins += (f.phase() == Phase::Won) as usize;
            heads += f.fallen();
        }
        println!("{wins} won out of 300, {} heads on average", heads as f32 / 300.);
        wins
    }

    #[test]
    fn damaged_file_is_ignored() {
        let file_path = std::env::temp_dir().join(format!("kolib-twelve_heads-{}.json", std::process::id()));
        let f = TwelveHeads::new(3, true);
        f.save(&file_path);
        assert_eq!(TwelveHeads::load(&file_path), Some(f.clone()));
        TwelveHeads { draw_pile: vec![Card(200)], ..f }.save(&file_path);
        assert_eq!(TwelveHeads::load(&file_path), None);
        std::fs::remove_file(&file_path).unwrap();
    }
}
