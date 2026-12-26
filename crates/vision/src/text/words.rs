//! Finds buttons by the word on them. Their pictures change with levels,
//! events and seasons, the words don't.

use coc_game::{Frame, Layout};

use crate::scene::{Area, BEYOND, Place, left, middle, right};
use crate::text::lettering::{Lettering, Shape, UNITS, gray};

/// How well a word has to fit, from -1 to 1.
const FIT: f32 = 0.75;
/// Letters darker than this are behind a window. In front they're nearly white.
const LIT: f32 = 170.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Word {
    Battle,
    Build,
    FindMatch,
    Attack,
    Next,
    EndBattle,
    Surrender,
    /// The first line of "Return Home" after a battle.
    Return,
    Settings,
    Close,
    Claim,
    Yes,
    Skip,
    Okay,
    /// Over a chest that wants to be tapped open. It blinks.
    Tap,
    /// Under what came out of a chest.
    Continue,
    /// Starts a battle in the Builder Base.
    FindNow,
    /// Empties the elixir cart.
    Collect,
    /// Over the daily rewards.
    DailyReward,
    /// Asks whether to quit the game, after going back once too often.
    ConfirmExit,
    /// While someone attacks the own village.
    LiveReplay,
    /// Below something new, over the village until it's tapped away. "Unlocked at level 12!"
    Unlocked,
}

/// How a word looks.
struct Look {
    word: Word,
    text: &'static str,
    /// A button can be larger in one window than in another.
    sizes: &'static [f64],
    /// Where its middle can be.
    area: Area,
}

const fn look(word: Word, text: &'static str, sizes: &'static [f64], area: Area) -> Look {
    Look {
        word,
        text,
        sizes,
        area,
    }
}

const LOOKS: [Look; 24] = [
    // What it is comes first, so it can be further right.
    look(
        Word::Unlocked,
        "unlocked at level",
        &[25.5],
        Area::new(middle(0.0, 440.0), middle(200.0, 468.0)),
    ),
    look(
        Word::Battle,
        "Battle",
        &[15.0],
        Area::new(left(-BEYOND, 563.2), left(227.6, 640.0)),
    ),
    look(
        Word::Build,
        "Build",
        &[15.0],
        Area::new(right(227.6, 563.2), right(-BEYOND, 640.0)),
    ),
    look(
        Word::FindMatch,
        "Find a Match",
        &[17.0],
        // Not the one for ranked battles, which are few, further to the right.
        Area::new(left(-BEYOND, 384.0), left(360.0, 608.0)),
    ),
    look(
        Word::Attack,
        "Attack!",
        &[18.0],
        Area::new(right(341.3, 512.0), right(-BEYOND, 640.0)),
    ),
    look(
        Word::Next,
        "Next",
        &[20.5],
        Area::new(right(284.4, 384.0), right(-BEYOND, 512.0)),
    ),
    look(
        Word::EndBattle,
        "End Battle",
        &[13.5],
        Area::new(left(-BEYOND, 435.2), left(227.6, 512.0)),
    ),
    look(
        Word::Surrender,
        "Surrender",
        &[13.0],
        Area::new(left(-BEYOND, 435.2), left(227.6, 512.0)),
    ),
    look(
        Word::Return,
        "Return",
        &[14.0],
        Area::new(middle(-170.7, 499.2), middle(170.7, 588.8)),
    ),
    // The same if there's a chest for it.
    look(
        Word::Return,
        "Claim Reward",
        &[14.0],
        Area::new(middle(-170.7, 499.2), middle(170.7, 588.8)),
    ),
    // The same after someone attacked the own village.
    look(
        Word::Return,
        "Return",
        &[17.0],
        Area::new(left(22.8, 544.0), left(136.5, 620.8)),
    ),
    look(
        Word::Settings,
        "Settings",
        &[13.5],
        Area::new(middle(-113.8, 0.0), right(-BEYOND, 96.0)),
    ),
    look(
        Word::Close,
        "X",
        &[14.4, 17.0, 19.0, 21.0, 23.25],
        Area::new(middle(113.8, 0.0), right(-BEYOND, 160.0)),
    ),
    look(
        Word::Claim,
        "Claim",
        &[15.5],
        Area::new(middle(-170.7, 416.0), middle(227.6, 608.0)),
    ),
    look(
        Word::Yes,
        "Yes",
        &[22.0],
        Area::new(middle(-56.9, 320.0), middle(284.4, 512.0)),
    ),
    look(
        Word::Skip,
        "Skip",
        &[14.0],
        Area::new(right(170.7, 524.8), right(-BEYOND, 620.8)),
    ),
    look(
        Word::Tap,
        "Tap!",
        &[18.0],
        Area::new(middle(-113.8, 76.8), middle(113.8, 179.2)),
    ),
    look(
        Word::Continue,
        "Continue",
        &[18.75, 18.0, 16.25],
        Area::new(middle(-170.7, 512.0), middle(170.7, 588.8)),
    ),
    look(
        Word::FindNow,
        "Find Now!",
        &[20.75],
        Area::new(middle(136.5, 352.0), middle(398.2, 480.0)),
    ),
    look(
        Word::LiveReplay,
        "Live Replay",
        &[20.5],
        Area::new(right(227.6, 460.8), right(-BEYOND, 544.0)),
    ),
    look(
        Word::ConfirmExit,
        "Confirm Exit",
        &[25.5],
        Area::new(middle(-68.3, 179.2), middle(68.3, 230.4)),
    ),
    look(
        Word::DailyReward,
        "Daily Reward!",
        &[21.25],
        Area::new(middle(-68.3, 76.8), middle(45.5, 128.0)),
    ),
    look(
        Word::Collect,
        "Collect",
        &[15.5],
        Area::new(middle(136.5, 499.2), middle(398.2, 576.0)),
    ),
    look(
        Word::Okay,
        "Okay",
        &[16.0, 18.0, 22.0],
        Area::new(middle(-227.6, 384.0), middle(227.6, 640.0)),
    ),
];

/// Words at both sides that are always there together, and how far their middles are from their
/// side without a notch, in units.
const SIDES: [((Word, f64), (Word, f64)); 2] = [
    ((Word::Battle, 75.6), (Word::Build, 74.7)),
    ((Word::EndBattle, 82.8), (Word::Next, 77.3)),
];
/// They can't be measured better than this, so it's no notch.
const NONE: f64 = 3.0;

/// How far the game moves its buttons in on this screen, see `Layout`. `None` if there's
/// nothing to tell it by.
pub fn inset(layout: Layout, words: &[Seen]) -> Option<usize> {
    let unit = layout.height as f64 / UNITS;
    let at = |word| Some(words.iter().find(|seen| seen.word == word)?.at.0 as f64);
    SIDES.iter().find_map(|((left, usual), (right, other))| {
        let first = at(*left)? / unit - usual;
        let last = (layout.width as f64 - at(*right)?) / unit - other;
        // It's the same on both sides, otherwise it's something else.
        ((first - last).abs() < 2.0 * NONE).then(|| {
            let inset = f64::midpoint(first, last);
            if inset < NONE {
                0
            } else {
                (inset * unit).round() as usize
            }
        })
    })
}

/// A word on the screen.
#[derive(Clone, Copy, Debug)]
pub struct Seen {
    pub word: Word,
    /// Its middle, in pixels.
    pub at: (i64, i64),
    pub fit: f32,
    /// Whether it's in front. Otherwise a window is open over it.
    pub lit: bool,
}

struct Drawn {
    word: Word,
    area: Area,
    /// Drawn around (0, 0).
    shape: Shape,
}

/// All words, drawn for one screen size.
pub struct Words {
    height: usize,
    all: Vec<Drawn>,
}

impl Words {
    pub fn new(lettering: &Lettering, height: usize) -> Self {
        let pixel = height as f64 / UNITS;
        let draw = |look: Look| {
            let Look {
                word,
                text,
                sizes,
                area,
            } = look;
            sizes.iter().map(move |size| {
                let size = size * pixel;
                let long: f64 = text.chars().map(|c| lettering.advance(c)).sum();
                let (x, y) = (-long * size / 2.0, size * 0.36);
                let shape = lettering.draw(text, x, y, size, pixel);
                Drawn { word, area, shape }
            })
        };
        let all = LOOKS.into_iter().flat_map(draw).collect();
        Self { height, all }
    }

    /// Every word on the screen. None on one of another height than they were drawn for, like a
    /// phone's launcher that's upright.
    pub fn find(&self, frame: &Frame) -> Vec<Seen> {
        if frame.height != self.height {
            return Vec::new();
        }
        let gray = gray(frame);
        let mut out: Vec<Seen> = Vec::new();
        for Drawn { word, area, shape } in &self.all {
            let corner = |place: Place| {
                let (x, y) = place.on(frame);
                let x = x.clamp(0.0, frame.width as f64);
                (x as i64, y as i64)
            };
            let (fit, x, y) = shape.best(&gray, corner(area.from), corner(area.to));
            if fit < FIT {
                continue;
            }
            let seen = Seen {
                word: *word,
                at: (x, y),
                fit,
                lit: shape.brightness(&gray, x, y) > LIT,
            };
            // Some words come in several sizes, and can also be on a window behind. The best
            // one in front counts.
            match out.iter_mut().find(|o| o.word == *word) {
                Some(other) if (other.lit, other.fit) >= (seen.lit, fit) => {}
                Some(other) => *other = seen,
                None => out.push(seen),
            }
        }
        out
    }
}
