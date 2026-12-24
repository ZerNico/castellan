//! Signs over buildings of the own village that have something to do, like "Request" over
//! the Clan Castle. They have a font of their own.

use coc_game::Frame;

use crate::scene::{Area, Place, left, right};
use crate::text::lettering::{Lettering, UNITS, gray};

/// Their size, with the village zoomed out.
const SIZE: f64 = 11.0;
/// How well a text has to fit, from -1 to 1.
const FIT: f32 = 0.78;
/// From a sign's start and line to the building below it.
const BUILDING: (f64, f64) = (15.0, 17.0);
/// Where signs aren't below the game's buttons.
const VILLAGE: Area = Area {
    from: left(130.0, 20.0),
    to: right(237.8, 520.0),
};

/// Whether there's a sign anywhere. `lettering` is their font.
pub fn shown(frame: &Frame, lettering: &Lettering, text: &str) -> bool {
    find(frame, lettering, text, VILLAGE).is_some()
}

/// Where to tap the building with a sign, if it's in an area.
pub fn find(frame: &Frame, lettering: &Lettering, text: &str, area: Area) -> Option<(f64, f64)> {
    let unit = frame.height as f64 / UNITS;
    let shape = lettering.draw(text, 0.0, 0.0, SIZE * unit, unit);
    let corner = |place: Place| {
        let (x, y) = place.on(frame);
        (x as i64, y as i64)
    };
    let (fit, u, v) = shape.best(&gray(frame), corner(area.from), corner(area.to));
    let at = |start: i64, by: f64| start as f64 + by * unit;
    (fit > FIT).then(|| (at(u, BUILDING.0), at(v, BUILDING.1)))
}
