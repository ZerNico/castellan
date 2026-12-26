//! Walls that are selected while the list of upgrades is open: their level, how many there
//! are, and the buttons that select more.

use coc_game::Frame;

use crate::pixels::patches::filled;
use crate::scene::{Area, Number, Place, Scene, Text, left, middle, right, share};
use crate::text::lettering::Lettering;

/// The name of what's selected. It's lower if there are so few buttons that they fit into one
/// row.
const NAMES: [Place; 2] = [middle(-153.8, 377.8), middle(-153.8, 434.7)];
const NAME: f64 = 22.0;
/// Where the buttons can be, left of the list.
const BUTTONS: Area = Area::new(left(25.0, 400.0), right(355.0, 632.0));
/// The sizes of "More", and of "+1" and "+10".
const MORE: f64 = 12.75;
const PLUS: f64 = 18.25;
/// From a button's middle to where the price ends, and its sizes, because long ones are
/// smaller.
const PRICE: (f64, f64) = (27.5, -29.2);
const PRICES: [f64; 10] = [11.25, 11.0, 10.5, 10.0, 9.75, 9.5, 9.0, 8.5, 8.0, 7.5];
/// Around a new wall, in parts of the distance between the two buttons it's placed with: how
/// far below them it stands, half a tile, and an arrow's size. It's this many tiles away.
const BELOW: f64 = 0.8;
const TILE: (f64, f64) = (0.29, 0.2175);
const ARROW: f64 = 0.3;
const ARROW_AT: f64 = 2.7;
/// How many walls to add with one drag, and where nothing is over the village then.
const ADDS: f64 = 10.0;
const FREE: Area = Area::new(left(170.7, 76.8), right(227.6, 384.0));
/// How well a text has to fit, from -1 to 1.
const FIT: f32 = 0.75;

/// A button that selects more walls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum More {
    /// Lets one choose several, starting with the one that's selected.
    Several,
    One,
    Ten,
}

/// The level of the wall that's selected.
pub fn level(frame: &Frame, lettering: &Lettering) -> Option<u32> {
    named(frame, lettering, "Wall (Level ", ")")
}

/// How many are selected, once one can choose several. They all have the same level.
pub fn count(frame: &Frame, lettering: &Lettering, level: u32) -> Option<u32> {
    named(frame, lettering, &format!("Wall (Level {level})x "), "")
}

/// The number between these two in the name of what's selected. It's read digit by digit,
/// because as a whole 51 looks a lot like 91.
fn named(frame: &Frame, lettering: &Lettering, before: &str, after: &str) -> Option<u32> {
    let scene = Scene::new(frame, lettering);
    let whole = |number: u32| format!("{before}{number}{after}");
    NAMES.into_iter().find_map(|place| {
        let name = Text::at("", place, NAME).off(1.8, 1.8);
        // It's centered, so where it starts depends on the number.
        let [least, usual, most] = [1, 10, 100].map(|n| scene.wide(&name.says(&whole(n))));
        let start = name.says(before).starts().plus(-usual / 2.0, 0.0);
        let start = start.off(most - least, 1.8);
        let moved = scene.moved(&start, scene.look(&start));
        let after = place.plus(moved - usual / 2.0 + scene.wide(&start), 0.0);
        // What follows can look like a digit, but then the whole doesn't fit.
        (1..=3).rev().find_map(|digits| {
            let number = scene.number_of(&Number::starting(after, NAME), digits)?;
            scene.shows(&name.says(&whole(number))).then_some(number)
        })
    })
}

/// Where to tap to select more. The game writes it in gray if there are no more.
pub fn more(frame: &Frame, lettering: &Lettering, more: More) -> Option<(f64, f64)> {
    let scene = Scene::new(frame, lettering);
    let all = |text: &str, size: f64| scene.all(text, size, BUTTONS, FIT).into_iter();
    let ten = || all("+10", PLUS).next();
    let plus = match more {
        More::Several => return all("More", MORE).next().map(|found| found.at),
        More::Ten => ten(),
        More::One => {
            // It's also in the other one.
            let ten = ten().map(|found| found.at);
            let apart = |(x, y): (f64, f64)| {
                let far = 2.0 * PLUS * scene.unit;
                ten.is_none_or(|(a, b)| (x - a).abs().max((y - b).abs()) > far)
            };
            all("+1", PLUS).find(|found| apart(found.at))
        }
    };
    let green = |[r, g, b]: [u8; 3]| g > 170 && b < 70 && g > r.saturating_add(40);
    let lit = |at: (f64, f64)| share(frame, scene.place(at), PLUS / 2.0, green) > 0.1;
    plus.map(|found| found.at).filter(|at| lit(*at))
}

/// From where to where to drag to add more walls to a new one, the longest way there is. It
/// was placed with the buttons `yes` and `no`, and has arrows where there's room.
pub fn extend(frame: &Frame, yes: (f64, f64), no: (f64, f64)) -> Option<((f64, f64), (f64, f64))> {
    let apart = (yes.0 - no.0).abs();
    let wall = (f64::midpoint(yes.0, no.0), yes.1 + BELOW * apart);
    let pale = |[r, g, b]: [u8; 3]| {
        r > 150 && g > 235 && g > r.saturating_add(15) && g > b.saturating_add(60)
    };
    let is_arrow = |at| filled(frame, at, ARROW / 2.0 * apart, pale) > 0.12;
    let ((left, top), (right, bottom)) = (FREE.from.on(frame), FREE.to.on(frame));
    let ways = [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)];
    let ways = ways.into_iter().filter_map(|(right_or_left, down_or_up)| {
        let step = (right_or_left * TILE.0 * apart, down_or_up * TILE.1 * apart);
        let at = |tiles: f64| (wall.0 + step.0 * tiles, wall.1 + step.1 * tiles);
        let across = if step.0 > 0.0 { right } else { left };
        let down = if step.1 > 0.0 { bottom } else { top };
        let room = ((across - wall.0) / step.0).min((down - wall.1) / step.1);
        let tiles = room.min(ADDS);
        (tiles > ARROW_AT && is_arrow(at(ARROW_AT))).then(|| (tiles, at(1.0), at(tiles)))
    });
    let (_, from, to) = ways.max_by(|a, b| a.0.total_cmp(&b.0))?;
    Some((from, to))
}

/// Whether a button at this place says this price.
pub fn costs(frame: &Frame, lettering: &Lettering, button: (f64, f64), price: u32) -> bool {
    let scene = Scene::new(frame, lettering);
    let end = scene.place(button).plus(PRICE.0, PRICE.1);
    if price < 10_000 {
        return says(&scene, Text::at("", end, PRICES[0]).ends(), price);
    }
    let read = |size: &f64| scene.number(&Number::ending(end, *size)) == Some(price);
    PRICES.iter().any(read)
}

/// Whether a text is a number up to four digits, and not one that looks alike. They have no
/// gap there.
fn says(scene: &Scene<'_>, place: Text<'_>, number: u32) -> bool {
    let place = place.off(3.6, 3.6);
    let fit = |number: u32| scene.look(&place.says(&number.to_string())).fit;
    // Those with another first or second digit are the ones that would matter.
    let high = 10u32.pow(number.max(1).ilog10());
    let places = [high, high / 10].into_iter().filter(|place| *place > 0);
    let alike = places.flat_map(|place| {
        let without = number - number / place % 10 * place;
        (0..10).map(move |digit| without + digit * place)
    });
    let mut alike = alike.filter(|other| *other >= high && *other != number);
    let own = fit(number);
    own > FIT && alike.all(|other| fit(other) < own)
}
