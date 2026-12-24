//! What the shop gives away for free, and its cards of new buildings.

use coc_game::Frame;

use crate::scene::{Area, Number, Scene, Text, left, right};
use crate::screens::upgrades::Offer;
use crate::text::lettering::Lettering;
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
/// A building's card has its name, below that its picture, and its price at the bottom. Where
/// they can be: all across the screen, on lines that are always the same.
const NAMES: Area = Area::new(left(0.0, 257.0), right(0.0, 262.2));
const NAME: f64 = 16.75;
const BUILDING: f64 = 400.0;
const COST: (f64, f64) = (530.7, 23.25);
/// How far the card goes on to the right of where the name starts.
const CARD: f64 = 170.0;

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
    let scene = Scene::new(frame, lettering);
    let name = Text::at(&offer.name, NAMES.from, NAME);
    let start = scene.origin(&name, scene.search(&offer.name, NAME, NAMES, FIT)?);
    let on = |x: f64, line: f64| start.on_line(line).plus(x, 0.0);
    // The price is somewhere on the card.
    let (line, size) = COST;
    let price = spaced(offer.price);
    let half = scene.wide(&Text::at(&price, start, size)) / 2.0;
    let area = Area::new(on(half, line - 2.7), on(CARD - half, line + 2.7));
    let found = scene.search(&price, size, area, FIT)?;
    // Read, not compared, because 300 looks a lot like 800.
    let end = scene.place(found.at).on_line(line).plus(half, 0.0);
    let same = scene.number(&Number::ending(end, size)) == Some(offer.price);
    same.then(|| on(CARD / 2.0, BUILDING).on(frame))
}
