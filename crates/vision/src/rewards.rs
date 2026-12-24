//! Rewards that wait to be claimed: those for achievements in the player's profile, and those
//! of the season's challenges. A badge at home says that there are some.

use coc_game::Frame;

use crate::lettering::{Lettering, UNITS, gray};
use crate::upgrades::pixel;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Rewards {
    Achievements,
    Season,
}

/// Where everything is, in units. In the windows it's from the screen's middle.
struct Places {
    /// What opens the window, and its red badge: left, top, right and bottom.
    opens: (f64, f64),
    badge: [f64; 4],
    /// The tab with the rewards: what it says, its middle, line and size.
    tab: (&'static str, f64, f64, f64),
    /// What the buttons say, and their sizes, because some grow and shrink a bit.
    claim: (&'static str, &'static [f64]),
    /// Where its text's middle and line can be: left, top, right and bottom.
    area: [f64; 4],
}

const ACHIEVEMENTS: Places = Places {
    opens: (60.0, 72.0),
    badge: [80.0, 27.0, 104.0, 51.0],
    tab: ("My Profile", -376.0, 58.7, 13.5),
    claim: ("Claim Reward", &[12.25, 11.9, 12.6]),
    area: [345.0, 100.0, 350.0, 595.0],
};
const SEASON: Places = Places {
    opens: (187.0, 598.0),
    badge: [199.0, 560.0, 224.0, 585.0],
    tab: ("Rewards", -52.7, 48.9, 17.75),
    claim: ("Claim", &[15.75]),
    area: [-440.0, 558.0, 425.0, 564.0],
};
/// How well a text has to fit, from -1 to 1.
const FIT: f32 = 0.78;

impl Rewards {
    fn places(self) -> &'static Places {
        match self {
            Self::Achievements => &ACHIEVEMENTS,
            Self::Season => &SEASON,
        }
    }

    /// Whether it has a badge, at home.
    pub fn has_news(self, frame: &Frame) -> bool {
        let unit = frame.height as f64 / UNITS;
        let [left, top, right, bottom] = self.places().badge.map(|v| (v * unit) as usize);
        let red = |[r, g, b]: [u8; 3]| r > 190 && g < 60 && b < 80;
        let all = (top..bottom).flat_map(|y| (left..right).map(move |x| (x, y)));
        let count = all.filter(|(x, y)| red(pixel(frame, *x, *y))).count();
        count as f64 > 60.0 * unit * unit
    }

    /// Where to tap to open the window, at home.
    pub fn opens(self, frame: &Frame) -> (f64, f64) {
        let unit = frame.height as f64 / UNITS;
        let (x, y) = self.places().opens;
        (x * unit, y * unit)
    }

    /// Where to tap the tab with the rewards, if the window is open.
    pub fn tab(self, frame: &Frame, lettering: &Lettering) -> Option<(f64, f64)> {
        let unit = frame.height as f64 / UNITS;
        let (text, x, line, size) = self.places().tab;
        let middle = frame.width as f64 / 2.0 + x * unit;
        let start = middle - lettering.width(text) * size * unit / 2.0;
        let shape = lettering.draw(text, start, line * unit, size * unit, unit);
        let (fit, _, v) = shape.best(&gray(frame), (-3, -8), (3, 8));
        (fit > FIT).then(|| (middle, (line - size / 3.0) * unit + v as f64))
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
                let [r, g, b] = pixel(frame, (x - half - size) as usize, y as usize);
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
