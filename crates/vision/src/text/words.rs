//! Finds buttons by the word on them. Their pictures change with levels,
//! events and seasons, the words don't.

use coc_game::{Frame, Layout};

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
}

/// How a word looks.
struct Look {
    word: Word,
    text: &'static str,
    /// A button can be larger in one window than in another.
    sizes: &'static [f64],
    /// Where on the screen its middle can be, as parts of it: left, top, right and bottom.
    area: [f64; 4],
}

const fn look(word: Word, text: &'static str, sizes: &'static [f64], area: [f64; 4]) -> Look {
    Look {
        word,
        text,
        sizes,
        area,
    }
}

const LOOKS: [Look; 22] = [
    look(Word::Battle, "Battle", &[15.0], [0.0, 0.88, 0.2, 1.0]),
    look(Word::Build, "Build", &[15.0], [0.8, 0.88, 1.0, 1.0]),
    look(
        Word::FindMatch,
        "Find a Match",
        &[17.0],
        [0.0, 0.6, 0.5, 0.95],
    ),
    look(Word::Attack, "Attack!", &[18.0], [0.7, 0.8, 1.0, 1.0]),
    look(Word::Next, "Next", &[20.5], [0.75, 0.6, 1.0, 0.8]),
    look(
        Word::EndBattle,
        "End Battle",
        &[13.5],
        [0.0, 0.68, 0.2, 0.8],
    ),
    look(Word::Surrender, "Surrender", &[13.0], [0.0, 0.68, 0.2, 0.8]),
    look(Word::Return, "Return", &[14.0], [0.35, 0.78, 0.65, 0.92]),
    // The same after someone attacked the own village.
    look(Word::Return, "Return", &[17.0], [0.02, 0.85, 0.12, 0.97]),
    look(Word::Settings, "Settings", &[13.5], [0.4, 0.0, 1.0, 0.15]),
    look(
        Word::Close,
        "X",
        &[14.4, 17.0, 19.0, 21.0, 23.25],
        [0.6, 0.0, 1.0, 0.25],
    ),
    look(Word::Claim, "Claim", &[15.5], [0.35, 0.65, 0.7, 0.95]),
    look(Word::Yes, "Yes", &[22.0], [0.45, 0.5, 0.75, 0.8]),
    look(Word::Skip, "Skip", &[14.0], [0.85, 0.82, 1.0, 0.97]),
    look(Word::Tap, "Tap!", &[18.0], [0.4, 0.12, 0.6, 0.28]),
    look(
        Word::Continue,
        "Continue",
        &[18.75, 18.0, 16.25],
        [0.35, 0.8, 0.65, 0.92],
    ),
    look(
        Word::FindNow,
        "Find Now!",
        &[20.75],
        [0.62, 0.55, 0.85, 0.75],
    ),
    look(
        Word::LiveReplay,
        "Live Replay",
        &[20.5],
        [0.8, 0.72, 1.0, 0.85],
    ),
    look(
        Word::ConfirmExit,
        "Confirm Exit",
        &[25.5],
        [0.44, 0.28, 0.56, 0.36],
    ),
    look(
        Word::DailyReward,
        "Daily Reward!",
        &[21.25],
        [0.44, 0.12, 0.54, 0.2],
    ),
    look(Word::Collect, "Collect", &[15.5], [0.62, 0.78, 0.85, 0.9]),
    look(
        Word::Okay,
        "Okay",
        &[16.0, 18.0, 22.0],
        [0.3, 0.6, 0.7, 1.0],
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
    area: [f64; 4],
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

    /// Every word on the screen.
    ///
    /// # Panics
    /// If the frame has another height than the words were drawn for.
    pub fn find(&self, frame: &Frame) -> Vec<Seen> {
        assert_eq!(frame.height, self.height, "words for another screen");
        let gray = gray(frame);
        let mut out: Vec<Seen> = Vec::new();
        for Drawn { word, area, shape } in &self.all {
            let at = |x: f64, y: f64| {
                let (w, h) = (frame.width as f64, frame.height as f64);
                ((x * w) as i64, (y * h) as i64)
            };
            // Those at the sides are further in with a notch.
            let inset = frame.inset as f64 / frame.width as f64;
            let [x0, y0, x1, y1] = *area;
            let (fit, x, y) = shape.best(
                &gray,
                at((x0 - inset).max(0.0), y0),
                at((x1 + inset).min(1.0), y1),
            );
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
