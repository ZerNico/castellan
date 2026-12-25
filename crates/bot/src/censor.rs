//! Blacks out names on pictures of problems before someone else sees them: the player's or the
//! opponent's, their clan's, and the chat. Only where the game always shows them. There can be
//! more in windows the bot doesn't know, so the user still looks at each picture.

use coc_assets::models;
use coc_game::Frame;
use coc_vision::scene::{Color, Place, left, share};
use coc_vision::screens::donations;
use coc_vision::text::lettering::UNITS;
use coc_vision::{Detector, Kind, Lettering, Words};

use crate::known::{Folders, HOME, kinds};
use crate::screen::view::View;

type Error = Box<dyn std::error::Error + Send + Sync>;

/// The name and the clan at the top left, as far as they reach to the right and down. In battles
/// there's loot below them.
const NAMES: Place = left(330.0, 92.0);
const OPPONENT: Place = left(330.0, 57.0);
/// The chat with its tabs, while it's open.
const CHAT: Place = left(445.0, UNITS);
/// The button that closes it, its color with and without a window in front, and half its size.
const CLOSE: Place = left(466.0, 270.0);
const ORANGE: [Color; 2] = [Color::new([243, 171, 40], 30), Color::new([97, 68, 16], 20)];
const HALF: f64 = 9.0;
/// Clans have their name on a sign at their castle, which is below and beside the building
/// itself. In units.
const CASTLE: &str = "Clan Castle";
const SIGN: (f32, f32) = (30.0, 36.0);
/// How sure the detector has to be, less than for playing. And its squares, see `Detector`.
const SURE: f32 = 0.25;
const SIDE: f64 = 0.6;

pub struct Censor {
    lettering: Lettering,
    detector: Detector,
    kinds: Vec<Kind>,
}

impl Censor {
    pub fn open(folders: &Folders) -> Result<Self, Error> {
        let font = std::fs::read(folders.assets.join("font/Supercell-Magic.ttf"))?;
        Ok(Self {
            lettering: Lettering::new(font)?,
            detector: Detector::open(&models::HOME.file(&folders.models))?,
            kinds: kinds(&folders.assets, HOME)?,
        })
    }

    pub fn hide(&mut self, frame: &mut Frame) -> Result<(), Error> {
        let found = self.detector.find(frame, SURE, SIDE)?;
        let is_castle = |class: usize| {
            let kind = self.kinds.get(class);
            kind.is_some_and(|kind| kind.name == CASTLE)
        };
        let unit = frame.height as f32 / UNITS as f32;
        let castles: Vec<_> = found
            .iter()
            .filter(|one| is_castle(one.class))
            .map(|one| {
                let [x0, y0, x1, y1] = one.area;
                let (aside, below) = (SIGN.0 * unit, SIGN.1 * unit);
                ((x0 - aside, y0), (x1 + aside, y1 + below))
            })
            .collect();
        let words = Words::new(&self.lettering, frame.height).find(frame);
        let battle = [View::Scout, View::Battle].contains(&View::of(&words));
        let names = if battle { OPPONENT } else { NAMES };
        // Giving something hides its button.
        let chat = chat_is_open(frame) || donations::is_open(frame, &self.lettering);
        let mut corner = |to: Place| {
            let (x, y) = to.on(frame);
            black(frame, (0.0, 0.0), (x as f32, y as f32));
        };
        corner(names);
        if chat {
            corner(CHAT);
        }
        for (from, to) in castles {
            black(frame, from, to);
        }
        Ok(())
    }
}

fn chat_is_open(frame: &Frame) -> bool {
    let shown = |color: fn([u8; 3]) -> bool| share(frame, CLOSE, HALF, color) > 0.5;
    shown(|pixel| ORANGE[0].is(pixel)) || shown(|pixel| ORANGE[1].is(pixel))
}

/// From one corner to another, as far as that's on the picture.
fn black(frame: &mut Frame, from: (f32, f32), to: (f32, f32)) {
    // Negative ones become 0.
    let (left, top) = (from.0 as usize, from.1 as usize);
    let right = (to.0 as usize).min(frame.width);
    let bottom = (to.1 as usize).min(frame.height);
    for y in top..bottom {
        let row = y * frame.width;
        if left < right {
            frame.pixels[(row + left) * 3..(row + right) * 3].fill(0);
        }
    }
}
