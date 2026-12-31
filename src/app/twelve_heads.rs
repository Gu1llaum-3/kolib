//! The Twelve Heads screen: what the head, the hand and the chosen move say.

use super::games::place_at;
use super::*;
use crate::language::{self, localized};
use crate::twelve_heads::{Card, HEADS, Move, Phase, TwelveHeads};
use crate::{Games, TwelveHeadsCard};
use slint::Model;

/// In the order of `Card::head`. Each image has three pixels per mockup unit.
const PORTRAITS: [&[u8]; HEADS] = [
    include_bytes!("../../images/twelve_heads/VP.png"),
    include_bytes!("../../images/twelve_heads/VC.png"),
    include_bytes!("../../images/twelve_heads/VK.png"),
    include_bytes!("../../images/twelve_heads/VT.png"),
    include_bytes!("../../images/twelve_heads/DP.png"),
    include_bytes!("../../images/twelve_heads/DC.png"),
    include_bytes!("../../images/twelve_heads/DK.png"),
    include_bytes!("../../images/twelve_heads/DT.png"),
    include_bytes!("../../images/twelve_heads/RP.png"),
    include_bytes!("../../images/twelve_heads/RC.png"),
    include_bytes!("../../images/twelve_heads/RK.png"),
    include_bytes!("../../images/twelve_heads/RT.png"),
];

const NAMES_FR: [&str; HEADS] = [
    "Le spadassin",
    "Le page",
    "Le laquais",
    "Le corsaire",
    "La veuve",
    "La favorite",
    "La marquise",
    "La capitaine",
    "Le vieux roi",
    "Le roi soleil",
    "Le roi marchand",
    "Le roi de guerre",
];
const NAMES: [&str; HEADS] = [
    "The Hired Blade",
    "The Page",
    "The Lackey",
    "The Corsair",
    "The Widow",
    "The Favorite",
    "The Marquise",
    "The Captain",
    "The Old King",
    "The Sun King",
    "The Merchant King",
    "The War King",
];

const RANKS: [&str; 13] = ["A", "2", "3", "4", "5", "6", "7", "8", "9", "10", "V", "D", "R"];

pub(super) enum Gesture {
    Choose(i32),
    Confirm,
    Change,
}

#[derive(Default)]
pub(super) struct Table {
    pub(super) section: Option<TwelveHeads>,
    pub(super) cards: Rc<VecModel<TwelveHeadsCard>>,
    /// The one whose portrait is on screen.
    head: Option<Card>,
    thumbnails: bool,
}

impl<M: Device> App<M> {
    fn save_twelve_heads(&self) {
        if let Some(f) = &self.table.section {
            f.save(&self.directories.data.join("twelve_heads.json"));
        }
    }

    /// False if a game had to be started: the rules are then shown.
    pub(super) fn prepare_twelve_heads(&mut self, start_reading: bool) -> bool {
        if self.table.section.is_none() {
            self.table.section = TwelveHeads::load(&self.directories.data.join("twelve_heads.json"));
        }
        let kept = self.table.section.is_some();
        if start_reading && !kept {
            self.table.section = Some(TwelveHeads::random_game(false));
            self.save_twelve_heads();
        }
        if !self.table.thumbnails {
            self.table.thumbnails = true;
            let j = self.ui.global::<Games>();
            j.set_twelve_heads_thumbnail(self.portrait(9, 88., 108., 0.));
            let three: Vec<_> = [0, 6, 11].map(|t| self.portrait(t, 38., 47., 0.)).into();
            j.set_twelve_heads_three(ModelRc::new(VecModel::from(three)));
        }
        self.show_twelve_heads();
        kept
    }

    pub(super) fn new_twelve_heads(&mut self, hard: bool) {
        self.table.section = Some(TwelveHeads::random_game(hard));
        self.save_twelve_heads();
        self.show_twelve_heads();
        self.ui.set_screen(Screen::TwelveHeads);
        self.cause = Cause::Everything;
    }

    pub(super) fn play_twelve_heads(&mut self, g: Gesture) {
        let Some(f) = &mut self.table.section else { return };
        let before = (f.enemy(), f.finished());
        match g {
            Gesture::Choose(i) => f.choose(i.max(0) as usize),
            Gesture::Confirm => f.confirm(),
            Gesture::Change => f.change(),
        }
        // A new portrait is full of greys: without cleaning, the previous one would show through.
        if (f.enemy(), f.finished()) != before {
            self.cause = Cause::Everything;
        }
        self.save_twelve_heads();
        self.show_twelve_heads();
    }

    fn show_twelve_heads(&mut self) {
        let Some(f) = &self.table.section else { return };
        if let Some(e) = f.enemy()
            && self.table.head != Some(e)
        {
            let image = self.portrait(e.head(), 186., 228., 10.);
            self.ui.global::<Games>().set_twelve_heads_portrait(image);
            self.table.head = Some(e);
        }
        let j = self.ui.global::<Games>();
        let defence = f.phase() == Phase::Defence;
        let cards = f.hand().iter().map(|c| TwelveHeadsCard {
            rank: rank(c.rank()).into(),
            suit: c.suit().into(),
            chosen: f.is_chosen(*c),
            is_blocked: !defence && f.blocked(*c),
            effect: if defence {
                c.value().to_string().into()
            } else if f.blocked(*c) {
                localized!("blocked", "bloqué").into()
            } else {
                match c.suit() {
                    0 => localized!("shields", "pare"),
                    1 => localized!("heals", "reprend"),
                    2 => localized!("draws", "pioche"),
                    _ => localized!("doubles", "double"),
                }
                .into()
            },
        });
        let cards: Vec<_> = cards.collect();
        if self.table.cards.row_count() == cards.len() {
            for (i, c) in cards.into_iter().enumerate() {
                place_at(&self.table.cards, i, c);
            }
        } else {
            self.table.cards.set_vec(cards);
        }
        if let Some(e) = f.enemy() {
            let (suit, head) = (e.suit() as usize, e.rank() as usize - 10);
            j.set_twelve_heads_name(if language::english() { NAMES } else { NAMES_FR }[e.head()].into());
            j.set_twelve_heads_card_name(if language::english() {
                let suit = ["spades", "hearts", "diamonds", "clubs"][suit];
                format!("{} of {suit}, blocks {suit}", ["Jack", "Queen", "King"][head]).into()
            } else {
                let suit = ["pique", "cœur", "carreau", "trèfle"][suit];
                format!("{} de {suit}, bloque le {suit}", ["Valet", "Dame", "Roi"][head]).into()
            });
        }
        let ((life, full_one), (attack, strength)) = (f.life(), f.attack());
        j.set_twelve_heads_life(life as i32);
        j.set_twelve_heads_full_life(full_one as i32);
        j.set_twelve_heads_attack(attack as i32);
        j.set_twelve_heads_full_attack(strength as i32);
        j.set_twelve_heads_draw_pile(f.draw_pile() as i32);
        j.set_twelve_heads_discard(f.discard() as i32);
        j.set_twelve_heads_hand_swaps(f.hand_swaps().into());
        j.set_twelve_heads_hard(f.hard());
        j.set_twelve_heads_fallen(f.fallen() as i32);
        j.set_twelve_heads_defence(defence);
        j.set_twelve_heads_possible(f.can_confirm());
        j.set_twelve_heads_finished(f.finished());
        j.set_twelve_heads_won(f.phase() == Phase::Won);
        j.set_twelve_heads_started(true);
        j.set_twelve_heads_message(message(f).into());
    }

    /// At the exact size of the screen, in mockup units. `radius`: the corners left white, below a rounded frame.
    fn portrait(&self, head: usize, l: f32, h: f32, radius: f32) -> slint::Image {
        let start = Instant::now();
        let e = self.view_window.scale_factor();
        let (l, h, r) = ((l * e).round() as u32, (h * e).round() as u32, radius * e);
        let Ok(image) = image::load_from_memory(PORTRAITS[head]) else { return slint::Image::default() };
        let mut grey = image::imageops::resize(&image.to_luma8(), l, h, image::imageops::FilterType::Triangle);
        for (x, y, p) in grey.enumerate_pixels_mut() {
            let outside = |v: u32, n: u32| (r - v as f32 - 0.5).max(v as f32 + 0.5 - n as f32 + r).max(0.);
            if outside(x, l).hypot(outside(y, h)) > r {
                p.0 = [255];
            }
        }
        eprintln!("Twelve Heads portrait ready in {} ms", start.elapsed().as_millis());
        grey_image(grey.as_raw(), l, h)
    }
}

/// The initial of the heads changes with the language.
fn rank(r: u8) -> &'static str {
    match r {
        10.. if language::english() => ["J", "Q", "K"][r as usize - 10],
        r => RANKS[r as usize],
    }
}

/// What the move would do, before playing it: nothing to work out in one's head.
fn message(f: &TwelveHeads) -> String {
    let Some(e) = f.enemy() else { return String::new() };
    let (pronoun_fr, object_fr) = if e.queen_head() { ("Elle", "elle") } else { ("Il", "il") };
    let (she, her) = if e.queen_head() { ("She", "she") } else { ("He", "he") };
    let (total, attack) = (f.total(), f.attack().0);
    if f.phase() == Phase::Defence {
        return if f.too_strong() {
            localized!(
                "{she} strikes for {attack}, too hard for your hand. Swap your hand.",
                "{pronoun_fr} frappe à {attack}, trop fort pour ta main. Change de main."
            )
        } else if total == 0 {
            localized!(
                "{she} strikes for {attack}. Discard cards to take the hit.",
                "{pronoun_fr} frappe à {attack}. Défausse des cartes pour encaisser."
            )
        } else if total < attack {
            localized!(
                "{total} of {attack}. You need {} more.",
                "{total} sur {attack}. Il en faut encore {}.",
                attack - total
            )
        } else {
            localized!("{total} for {attack}: you take the hit.", "{total} pour {attack} : tu encaisses.")
        };
    }
    if f.hand().is_empty() {
        return localized!("Your hand is empty. Swap your hand.", "Ta main est vide. Change de main.");
    }
    if total == 0 && f.earned_back() {
        let (ranks_fr, ranks) = if f.fallen() == 4 { ("valets", "jacks") } else { ("dames", "queens") };
        return localized!(
            "The {ranks} are done for: you earn another new hand.",
            "Tu en as fini avec les {ranks_fr} : tu regagnes une nouvelle main."
        );
    }
    if total == 0 {
        return localized!(
            "Pick a card, or several that go together.",
            "Choisis une carte, ou plusieurs qui vont ensemble."
        );
    }
    let Some(Move { damage, rest, recovers, draw_pile, attack }) = f.preview() else {
        return localized!("These cards don’t go together.", "Ces cartes ne vont pas ensemble.");
    };
    let s = if damage > 1 { "s" } else { "" };
    let mut m = localized!("{damage} damage", "{damage} dégât{s}");
    if let Some(n) = recovers {
        m += &localized!(", recover {n}", ", reprend {n}");
    }
    if let Some(n) = draw_pile {
        m += &localized!(", draw {n}", ", pioche {n}");
    }
    if let Some(n) = attack.filter(|_| rest > 0) {
        m += &localized!(", attack down to {n}", ", attaque à {n}");
    }
    m + &match rest {
        0 => localized!(". Exact: {her} joins your side.", ". Au point près : {object_fr} passe dans ton camp."),
        r if r < 0 => localized!(". {she} falls.", ". {pronoun_fr} tombe."),
        r => localized!(". {she} has {r} left.", ". Il lui reste {r}."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_head_has_its_portrait() {
        for p in PORTRAITS {
            let i = image::load_from_memory(p).unwrap();
            assert_eq!((i.width(), i.height()), (558, 684));
        }
    }
}
