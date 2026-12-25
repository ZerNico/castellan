//! The window to choose the army of the Builder Base: places for a hero and up to eight troops
//! at the top, and everyone who can go there below.

use coc_game::Frame;

use crate::scene::{Place, Scene, Text, color, middle, share};
use crate::screens::units::Units;
use crate::text::lettering::Lettering;

/// How many troops there's room for at most.
pub const PLACES: usize = 8;
/// Opens it from the window that starts battles.
pub const EDIT: Place = middle(-194.7, 505.8);
const TITLE: Text<'static> = Text::at("Choose Army", middle(0.0, 103.0), 25.0).off(6.0, 4.0);
/// Empties all places. Beside it are buttons that use up potions.
const TRASH: Place = middle(377.8, 344.0);
/// On its edge there's only the button's red.
const RED: Place = middle(320.0, 350.0);
/// The middles of the pictures: the first, and how far it is to the next ones.
const FIRST: (f64, f64) = (-407.1, 428.0);
const NEXT: (f64, f64) = (90.0, 90.7);
const COLUMNS: usize = 11;
/// How large they are compared to cards at home.
const SCALE: f64 = 1.02;
/// The first column has the heroes, whose pictures are different.
const HEROES: [&str; 2] = ["BB Battle Machine", "BB Battle Copter"];
/// Who can't be chosen is gray. How much of a picture has a color otherwise.
const COLORED: f64 = 0.04;
/// Where to tap, below a picture's middle.
const TAP: f64 = 12.0;

/// Someone who can still be put into the army.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    /// The name in the game's tables.
    pub name: String,
    pub hero: bool,
    /// Where to tap, in pixels.
    pub at: (f64, f64),
}

/// Where to tap to empty the army, once the window is open.
pub fn trash(frame: &Frame, lettering: &Lettering) -> Option<(f64, f64)> {
    let [r, g, b] = color(frame, RED);
    let is_red = r > 180 && g < 90 && b < 90;
    let open = is_red && Scene::new(frame, lettering).shows(&TITLE);
    open.then(|| TRASH.on(frame))
}

/// Everyone who can be chosen now. Nobody can once all places are taken.
pub fn cards(frame: &Frame, units: &Units) -> Vec<Card> {
    let has_color = |p: [u8; 3]| {
        let (most, least) = (p.iter().max(), p.iter().min());
        most.zip(least)
            .is_some_and(|(most, least)| most - least > 40)
    };
    let mut out = Vec::new();
    for (row, hero) in HEROES.into_iter().enumerate() {
        for column in 0..COLUMNS {
            let (x, y) = (
                FIRST.0 + NEXT.0 * column as f64,
                FIRST.1 + NEXT.1 * row as f64,
            );
            if share(frame, middle(x, y + TAP), 26.0, has_color) < COLORED {
                continue;
            }
            let name = if column == 0 {
                Some(hero)
            } else {
                units.builder_at(frame, middle(x, y).on(frame), SCALE)
            };
            out.extend(name.map(|name| Card {
                name: name.into(),
                hero: column == 0,
                at: middle(x, y + TAP).on(frame),
            }));
        }
    }
    out
}
