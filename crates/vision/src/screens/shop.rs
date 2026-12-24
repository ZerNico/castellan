//! What the shop gives away for free, and its cards of new buildings.

use coc_game::Frame;

use crate::scene::{Area, Scene, Text, left, right};
use crate::screens::upgrades::Offer;
use crate::text::lettering::{Lettering, UNITS, gray};
use crate::text::numbers::Field;
use crate::text::numbers::spaced;

/// How well a text has to fit, from -1 to 1.
const FIT: f32 = 0.8;
/// What the shop's button at home says if something in it is free, and from there to its middle.
const BUTTON: Text<'static> = Text::at("Free!", right(60.2, 350.2), 15.0).fit(FIT);
const OPENS: f64 = -22.6;
/// Where a card's price can be, and its sizes.
const PRICES: Area = Area {
    from: left(30.0, 550.0),
    to: right(30.0, 604.0),
};
const SIZES: [f64; 2] = [21.0, 22.0];
/// From the price up to the card's picture.
const PICTURE: f64 = 122.3;
/// The line and size of a building's name and price, how far the card goes on to the
/// right of where the name starts, and the line of its picture's middle.
const NAME: (f64, f64) = (259.6, 16.75);
const COST: (f64, f64) = (530.7, 23.25);
const CARD: f64 = 170.0;
const BUILDING: f64 = 400.0;

/// Where to tap to open the shop, if its button says that something is free.
pub fn gift(frame: &Frame, lettering: &Lettering) -> Option<(f64, f64)> {
    let scene = Scene::new(frame, lettering);
    let (x, y) = scene.find(&BUTTON)?.at;
    Some((x, y + OPENS * scene.unit))
}

/// Where to tap to take something in the open shop. Only what says "FREE" where
/// everything else has its price.
pub fn free(frame: &Frame, lettering: &Lettering) -> Option<(f64, f64)> {
    let scene = Scene::new(frame, lettering);
    let found = SIZES.map(|size| scene.search("FREE", size, PRICES, FIT));
    let best = found.into_iter().flatten();
    let (x, y) = best.max_by(|a, b| a.fit.total_cmp(&b.fit))?.at;
    Some((x, y - PICTURE * scene.unit))
}

/// Where to tap to place a new building. The first of its kind opens the shop, which
/// points at its card.
pub fn building(frame: &Frame, lettering: &Lettering, offer: &Offer) -> Option<(f64, f64)> {
    let unit = frame.height as f64 / UNITS;
    let gray = gray(frame);
    let find = |text: &str, (line, size): (f64, f64), from: f64, to: f64| {
        let shape = lettering.draw(text, 0.0, line * unit, size * unit, unit);
        let last = to - lettering.width(text) * size * unit;
        let (fit, x, _) = shape.best(&gray, (from as i64, -3), (last as i64, 3));
        (fit > FIT).then_some(x as f64)
    };
    let left = find(&offer.name, NAME, 0.0, frame.width as f64)?;
    let price = spaced(offer.price);
    let right = (left + CARD * unit).min(frame.width as f64);
    let x = find(&price, COST, left, right)?;
    // Read, not compared, because 300 looks a lot like 800.
    let field = Field {
        x: x / unit + lettering.width(&price) * COST.1,
        baseline: COST.0,
        size: COST.1,
        from_right: true,
    };
    let same = lettering.number(&gray, field) == Some(offer.price);
    same.then_some((left + CARD / 2.0 * unit, BUILDING * unit))
}
