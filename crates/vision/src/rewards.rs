//! Rewards that wait to be claimed: those for achievements in the player's profile, those of
//! the season's challenges, and those of the heroes' journey. Something at home says that
//! there are some.

use coc_game::Frame;

use crate::label::Label;
use crate::lettering::{Lettering, UNITS, gray};
use crate::plane::Plane;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Rewards {
    Achievements,
    Season,
    /// For heroes' levels and challenges, in the Hero Hall.
    Journey,
}

/// Where everything is, in units. In the windows it's from the screen's middle.
struct Places {
    news: News,
    /// The tab with the rewards.
    tab: Label,
    /// What the buttons say, and their sizes, because some grow and shrink a bit.
    claim: (&'static str, &'static [f64]),
    /// Where its text's middle and line can be: left, top, right and bottom.
    area: [f64; 4],
}

/// What tells at home that there are some.
enum News {
    /// A red badge: left, top, right and bottom. With where to tap to open the window.
    Badge([f64; 4], (f64, f64)),
    /// A panel that comes for a while, with what it says and its button.
    Panel(Text, Text),
}

/// A text at the right edge: what it says, from the edge to its middle, its line and size.
type Text = (&'static str, f64, f64, f64);

const ACHIEVEMENTS: Places = Places {
    news: News::Badge([80.0, 27.0, 104.0, 51.0], (60.0, 72.0)),
    tab: Label::at("My Profile", -376.0, 58.7, 13.5).off(7.0),
    claim: ("Claim Reward", &[12.25, 11.9, 12.6]),
    area: [345.0, 100.0, 350.0, 595.0],
};
const SEASON: Places = Places {
    news: News::Badge([199.0, 560.0, 224.0, 585.0], (187.0, 598.0)),
    tab: Label::at("Rewards", -52.7, 48.9, 17.75).off(7.0),
    claim: ("Claim", &[15.75]),
    area: [-440.0, 558.0, 425.0, 564.0],
};
const JOURNEY: Places = Places {
    news: News::Panel(
        ("Completed!", 179.0, 408.9, 12.5),
        ("Claim!", 179.1, 462.2, 15.25),
    ),
    tab: Label::at("Journey", 162.1, 98.7, 13.25),
    claim: ("Claim!", &[13.25]),
    area: [-480.0, 175.0, 500.0, 260.0],
};
/// How well a text has to fit, from -1 to 1.
const FIT: f32 = 0.78;

impl Rewards {
    fn places(self) -> &'static Places {
        match self {
            Self::Achievements => &ACHIEVEMENTS,
            Self::Season => &SEASON,
            Self::Journey => &JOURNEY,
        }
    }

    /// Where to tap at home if there's something to claim.
    pub fn news(self, frame: &Frame, lettering: &Lettering) -> Option<(f64, f64)> {
        let unit = frame.height as f64 / UNITS;
        match &self.places().news {
            News::Badge(badge, (x, y)) => {
                let [left, top, right, bottom] = badge.map(|v| (v * unit) as usize);
                let red = |[r, g, b]: [u8; 3]| r > 190 && g < 60 && b < 80;
                let all = (top..bottom).flat_map(|y| (left..right).map(move |x| (x, y)));
                let count = all.filter(|(x, y)| red(frame.pixel(*x, *y))).count();
                (count as f64 > 60.0 * unit * unit).then_some((x * unit, y * unit))
            }
            News::Panel(done, button) => {
                let gray = gray(frame);
                at_the_right(&gray, lettering, *done)?;
                at_the_right(&gray, lettering, *button)
            }
        }
    }

    /// Where to tap the tab with the rewards, if the window is open.
    pub fn tab(self, frame: &Frame, lettering: &Lettering) -> Option<(f64, f64)> {
        self.places().tab.find(&gray(frame), lettering)
    }

    /// Where to tap to claim those in view. Gray ones don't fit into the storages.
    pub fn claims(self, frame: &Frame, lettering: &Lettering) -> Vec<(f64, f64)> {
        let (unit, gray) = (frame.height as f64 / UNITS, gray(frame));
        let Places { claim, area, .. } = self.places();
        let [left, top, right, bottom] = area.map(|v| v * unit);
        let middle = frame.width as f64 / 2.0;
        let mut out: Vec<(f64, f64)> = Vec::new();
        for size in claim.1 {
            let (half, size) = (lettering.width(claim.0) * size / 2.0 * unit, size * unit);
            let shape = lettering.draw(claim.0, 0.0, 0.0, size, unit);
            let from = ((middle + left - half) as i64, top as i64);
            let to = ((middle + right - half) as i64, bottom as i64);
            for (_, u, v) in shape.places(&gray, from, to, FIT, |_, _| true) {
                let (x, y) = (u as f64 + half, v as f64 - size / 3.0);
                // Beside the text there's only the button.
                let [r, g, b] = frame.pixel((x - half - size) as usize, y as usize);
                let green = g > r.saturating_add(30) && g > b.saturating_add(60);
                // Several fit at every button.
                let known = |(a, b): &(f64, f64)| (x - a).abs() < size && (y - b).abs() < size;
                if green && !out.iter().any(known) {
                    out.push((x, y));
                }
            }
        }
        out.sort_by(|a, b| {
            (a.1, a.0)
                .partial_cmp(&(b.1, b.0))
                .expect("they're numbers")
        });
        out
    }
}

/// Where a text's middle is, unless it's behind a window.
fn at_the_right(gray: &Plane, lettering: &Lettering, text: Text) -> Option<(f64, f64)> {
    let (text, right, line, size) = text;
    let unit = gray.height as f64 / UNITS;
    let middle = gray.width as f64 - right * unit;
    let start = middle - lettering.width(text) * size * unit / 2.0;
    let shape = lettering.draw(text, start, line * unit, size * unit, unit);
    let (fit, u, v) = shape.best(gray, (-4, -4), (4, 4));
    let lit = shape.brightness(gray, u, v) > 170.0;
    (fit > FIT && lit).then_some((middle, (line - size / 3.0) * unit))
}
