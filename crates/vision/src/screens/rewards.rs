//! Rewards that wait to be claimed: those for achievements in the player's profile, those of
//! the season's challenges, and those of the heroes' journey. Something at home says that
//! there are some.

use coc_game::Frame;

use crate::scene::{Area, Place, Scene, Text, left, middle, right, share};
use crate::text::lettering::Lettering;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Rewards {
    Achievements,
    Season,
    /// For heroes' levels and challenges, in the Hero Hall.
    Journey,
}

/// Where everything is.
struct Places {
    news: News,
    /// The tab with the rewards.
    tab: Text<'static>,
    /// What the buttons say, and their sizes, because some grow and shrink a bit.
    claim: (&'static str, &'static [f64]),
    /// Where they can be.
    area: Area,
}

/// What tells at home that there are some.
enum News {
    /// A red badge, and where to tap to open the window.
    Badge { badge: Place, opens: Place },
    /// A panel that comes for a while, with what it says and its button.
    Panel {
        says: Text<'static>,
        button: Text<'static>,
    },
}

/// A text that only counts in front.
const fn text(text: &'static str, place: Place, size: f64) -> Text<'static> {
    Text::at(text, place, size).fit(FIT).in_front()
}

const ACHIEVEMENTS: Places = Places {
    news: News::Badge {
        badge: left(92.0, 39.0),
        opens: left(60.0, 72.0),
    },
    tab: text("My Profile", middle(-376.0, 58.7), 13.5).off(3.0, 7.0),
    claim: ("Claim Reward", &[12.25, 11.9, 12.6]),
    area: Area {
        from: middle(345.0, 100.0),
        to: middle(350.0, 595.0),
    },
};
const SEASON: Places = Places {
    news: News::Badge {
        badge: left(211.5, 572.5),
        opens: left(187.0, 598.0),
    },
    tab: text("Rewards", middle(-52.7, 48.9), 17.75).off(3.0, 7.0),
    claim: ("Claim", &[15.75]),
    area: Area {
        from: middle(-440.0, 558.0),
        to: middle(425.0, 564.0),
    },
};
const JOURNEY: Places = Places {
    news: News::Panel {
        says: text("Completed!", right(179.0, 408.9), 12.5),
        button: text("Claim!", right(179.1, 462.2), 15.25),
    },
    tab: text("Journey", middle(162.1, 98.7), 13.25),
    claim: ("Claim!", &[13.25]),
    area: Area {
        from: middle(-480.0, 175.0),
        to: middle(500.0, 260.0),
    },
};
/// Half a badge's size.
const BADGE: f64 = 12.0;
/// How well a text has to fit, from -1 to 1.
const FIT: f32 = 0.78;

fn is_badge([r, g, b]: [u8; 3]) -> bool {
    r > 190 && g < 60 && b < 80
}

/// The button of a reward that can be claimed. Those that don't fit into the storages are gray.
fn is_button([r, g, b]: [u8; 3]) -> bool {
    g > r.saturating_add(30) && g > b.saturating_add(60)
}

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
        match &self.places().news {
            News::Badge { badge, opens } => {
                (share(frame, *badge, BADGE, is_badge) > 0.1).then(|| opens.on(frame))
            }
            News::Panel { says, button } => {
                let scene = Scene::new(frame, lettering);
                scene.find(says)?;
                scene.find(button).map(|found| found.at)
            }
        }
    }

    /// Where to tap the tab with the rewards, if the window is open.
    pub fn tab(self, frame: &Frame, lettering: &Lettering) -> Option<(f64, f64)> {
        let scene = Scene::new(frame, lettering);
        scene.find(&self.places().tab).map(|found| found.at)
    }

    /// Where to tap to claim those in view.
    pub fn claims(self, frame: &Frame, lettering: &Lettering) -> Vec<(f64, f64)> {
        let scene = Scene::new(frame, lettering);
        let Places { claim, area, .. } = self.places();
        let (text, sizes) = claim;
        let mut out: Vec<(f64, f64)> = Vec::new();
        for size in *sizes {
            let high = size * scene.unit;
            let half = lettering.width(text) * high / 2.0;
            for (x, y) in scene.all(text, *size, *area, FIT).iter().map(|f| f.at) {
                // Beside the text there's only the button.
                let button = is_button(frame.pixel((x - half - high) as usize, y as usize));
                // Several sizes can fit at the same one.
                let known = |(a, b): &(f64, f64)| (x - a).abs() < high && (y - b).abs() < high;
                if button && !out.iter().any(known) {
                    out.push((x, y));
                }
            }
        }
        out.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.total_cmp(&b.0)));
        out
    }
}
