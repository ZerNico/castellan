//! The loot cart, which comes after someone attacked the village. It stands in the
//! same place in every village, with a sign over it.

use coc_game::Frame;

use crate::scene::{Scene, Text, middle};
use crate::text::lettering::Lettering;

/// The sign over it, with the village zoomed out. The village is always in the middle.
const SIGN: Text<'static> = Text::at("Collect", middle(-448.9, 201.8), 11.0)
    .starts()
    .off(10.0, 10.0)
    .fit(0.68);
/// From the sign's start to the cart.
const CART: (f64, f64) = (22.0, 22.0);

/// Where to tap the cart. `signs` is the font of signs over buildings.
pub fn cart(frame: &Frame, signs: &Lettering) -> Option<(f64, f64)> {
    let scene = Scene::new(frame, signs);
    let found = scene.find(&SIGN)?;
    Some(scene.origin(&SIGN, found).plus(CART.0, CART.1).on(frame))
}
