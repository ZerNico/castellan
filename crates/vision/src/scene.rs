//! What everything that's recognized on a screen is made of: places, texts, numbers and
//! colors, each with a name where it's used. A `Scene` is one picture that can be asked for
//! them.
//!
//! All distances are in units: the screen is 640 of them high, whatever its size. The game
//! keeps its buttons at one of the sides or in the middle, so a place is measured from there. On
//! a screen with a notch the sides are further in, see `Layout`.
//! `examples/measure` tells the numbers for a text.

use coc_game::{Frame, Layout};

use crate::pixels::patches::filled;
use crate::pixels::plane::Plane;
use crate::text::lettering::{Lettering, Shape, UNITS, gray};
use crate::text::numbers::Field;

/// How well a text has to fit, from -1 to 1.
const FIT: f32 = 0.75;
/// How far it can be off.
const OFF: f64 = 3.0;
/// Letters darker than this are behind a window. In front they're nearly white.
const LIT: f32 = 170.0;
/// From the line letters stand on up to their middle, in parts of their size.
const RISE: f64 = 0.36;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Edge {
    Left,
    Middle,
    Right,
}

/// Somewhere on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    edge: Edge,
    x: f64,
    y: f64,
}

/// So far from the left edge and from the top.
pub const fn left(x: f64, y: f64) -> Place {
    let edge = Edge::Left;
    Place { edge, x, y }
}

/// So far to the right of the screen's middle, and from the top.
pub const fn middle(x: f64, y: f64) -> Place {
    let edge = Edge::Middle;
    Place { edge, x, y }
}

/// So far from the right edge and from the top.
pub const fn right(x: f64, y: f64) -> Place {
    let edge = Edge::Right;
    Place { edge, x, y }
}

impl Place {
    /// Further right and further down.
    pub const fn plus(self, x: f64, y: f64) -> Self {
        let x = match self.edge {
            Edge::Right => self.x - x,
            Edge::Left | Edge::Middle => self.x + x,
        };
        let y = self.y + y;
        Self { x, y, ..self }
    }

    /// As far to the side, but at another height.
    pub const fn on_line(self, y: f64) -> Self {
        Self { y, ..self }
    }

    /// Where that is on a picture, in pixels.
    pub fn on(self, frame: &Frame) -> (f64, f64) {
        self.within(frame.layout())
    }

    /// The same for a screen of a size.
    pub fn within(self, layout: Layout) -> (f64, f64) {
        let unit = layout.height as f64 / UNITS;
        let (first, last) = layout.sides();
        let x = match self.edge {
            Edge::Left => first + self.x * unit,
            Edge::Middle => layout.width as f64 / 2.0 + self.x * unit,
            Edge::Right => last - self.x * unit,
        };
        let (right, down) = layout.moved;
        (x + f64::from(right), self.y * unit + f64::from(down))
    }
}

/// How far things are looked for around their places, in units, and in which steps. Texts can be
/// a few units off anyway.
const AROUND: (i32, i32) = (20, 28);
const STEP: i32 = 4;

/// Finds something that isn't where it's known to be, because an update moved it: everything
/// `find` looks for has to be off by just as much. The nearest one counts. Also tells how far that
/// is, in units. It takes a second or so, and mustn't be used to see whether something is gone.
pub fn around<T>(frame: &Frame, find: impl Fn(&Frame) -> Option<T>) -> Option<(T, (i32, i32))> {
    let unit = frame.height as f64 / UNITS;
    let (wide, high) = (AROUND.0 / STEP, AROUND.1 / STEP);
    let all = (-wide..=wide).flat_map(|x| (-high..=high).map(move |y| (x * STEP, y * STEP)));
    let mut all: Vec<(i32, i32)> = all.collect();
    // Windows mostly move up or down.
    all.sort_by_key(|(x, y)| (2 * x.abs() + y.abs(), *x, *y));
    let mut frame = frame.clone();
    all.into_iter().find_map(|(x, y)| {
        let pixels = |units: i32| (f64::from(units) * unit).round() as i32;
        frame.moved = (pixels(x), pixels(y));
        find(&frame).map(|found| (found, (x, y)))
    })
}

/// Which part of a text is at its place.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Hold {
    Start,
    Middle,
    End,
}

/// A text that's always in the same place. The place's height is the line it stands on.
#[derive(Clone, Copy, Debug)]
pub struct Text<'a> {
    text: &'a str,
    place: Place,
    size: f64,
    hold: Hold,
    fit: f32,
    off: (f64, f64),
    in_front: bool,
}

impl<'a> Text<'a> {
    /// With its middle at a place.
    pub const fn at(text: &'a str, place: Place, size: f64) -> Self {
        Self {
            text,
            place,
            size,
            hold: Hold::Middle,
            fit: FIT,
            off: (OFF, OFF),
            in_front: false,
        }
    }

    /// It starts at the place, whatever it says.
    pub const fn starts(self) -> Self {
        let hold = Hold::Start;
        Self { hold, ..self }
    }

    /// It ends at the place, whatever it says.
    pub const fn ends(self) -> Self {
        let hold = Hold::End;
        Self { hold, ..self }
    }

    /// How far it can be off to both sides, and up and down.
    pub const fn off(self, x: f64, y: f64) -> Self {
        let off = (x, y);
        Self { off, ..self }
    }

    /// How well it has to fit, if other texts are alike.
    pub const fn fit(self, fit: f32) -> Self {
        Self { fit, ..self }
    }

    /// It doesn't count while a window is over it.
    pub const fn in_front(self) -> Self {
        let in_front = true;
        Self { in_front, ..self }
    }

    /// Further right and further down.
    pub const fn plus(self, x: f64, y: f64) -> Self {
        let place = self.place.plus(x, y);
        Self { place, ..self }
    }

    pub const fn text(&self) -> &'a str {
        self.text
    }

    pub const fn size(&self) -> f64 {
        self.size
    }

    /// Where it is.
    pub const fn place(&self) -> Place {
        self.place
    }

    /// Another text in the same place.
    pub const fn says<'b>(self, text: &'b str) -> Text<'b> {
        Text {
            text,
            place: self.place,
            size: self.size,
            hold: self.hold,
            fit: self.fit,
            off: self.off,
            in_front: self.in_front,
        }
    }
}

/// A number that's always in the same place. The place's height is the line it stands on.
#[derive(Clone, Copy, Debug)]
pub struct Number {
    place: Place,
    size: f64,
    hold: Hold,
}

impl Number {
    pub const fn starting(place: Place, size: f64) -> Self {
        let hold = Hold::Start;
        Self { place, size, hold }
    }

    pub const fn ending(place: Place, size: f64) -> Self {
        let hold = Hold::End;
        Self { place, size, hold }
    }

    pub const fn plus(self, x: f64, y: f64) -> Self {
        let place = self.place.plus(x, y);
        Self { place, ..self }
    }
}

/// A color, and how much each part of it can be off.
#[derive(Clone, Copy, Debug)]
pub struct Color {
    rgb: [u8; 3],
    shade: u8,
}

impl Color {
    pub const fn new(rgb: [u8; 3], shade: u8) -> Self {
        Self { rgb, shade }
    }

    pub fn is(self, pixel: [u8; 3]) -> bool {
        let near = |(a, b): (u8, u8)| a.abs_diff(b) < self.shade;
        pixel.into_iter().zip(self.rgb).all(near)
    }
}

/// Where a text's middle can be if it moves, and between which lines.
#[derive(Clone, Copy, Debug)]
pub struct Area {
    pub from: Place,
    pub to: Place,
}

/// So far beyond a side is the end of the screen, also with a notch.
pub const BEYOND: f64 = 300.0;

impl Area {
    pub const fn new(from: Place, to: Place) -> Self {
        Self { from, to }
    }
}

/// What's written on a scene.
#[derive(Clone, Copy, Debug)]
pub struct Found {
    /// The middle of its letters, in pixels.
    pub at: (f64, f64),
    /// From -1 to 1.
    pub fit: f32,
}

/// Two places in pixels.
type Corners = ((i64, i64), (i64, i64));

/// One picture of the game, and the font it's written in.
pub struct Scene<'a> {
    pub frame: &'a Frame,
    pub gray: Plane,
    font: &'a Lettering,
    /// Pixels per unit.
    pub unit: f64,
}

impl<'a> Scene<'a> {
    pub fn new(frame: &'a Frame, font: &'a Lettering) -> Self {
        Self {
            frame,
            gray: gray(frame),
            font,
            unit: frame.height as f64 / UNITS,
        }
    }

    /// Where a text is, if it's in its place.
    pub fn find(&self, text: &Text<'_>) -> Option<Found> {
        let found = self.look(text);
        (found.fit > text.fit).then_some(found)
    }

    pub fn shows(&self, text: &Text<'_>) -> bool {
        self.find(text).is_some()
    }

    /// How well a text fits its place, and where it does best.
    pub fn look(&self, text: &Text<'_>) -> Found {
        let (size, wide) = (text.size * self.unit, self.width(text.text, text.size));
        let (start, line) = (self.start(text), text.place.on(self.frame).1);
        let shape = self.font.draw(text.text, start, line, size, self.unit);
        let (aside, off) = (
            (text.off.0 * self.unit) as i64,
            (text.off.1 * self.unit) as i64,
        );
        let (fit, u, v) = shape.best(&self.gray, (-aside, -off), (aside, off));
        let hidden = text.in_front && !self.is_lit(&shape, (u, v));
        Found {
            at: (start + wide / 2.0 + u as f64, line - RISE * size + v as f64),
            fit: if hidden { -1.0 } else { fit },
        }
    }

    /// Every place in an area where a text fits, the best first. One text fits at many places
    /// close together, and only counts once.
    pub fn all(&self, text: &str, size: f64, area: Area, fit: f32) -> Vec<Found> {
        let (shape, half, corners) = self.drawn(text, size, area);
        let (from, to) = corners;
        let mut places = shape.places(&self.gray, from, to, fit, |_, _| true);
        places.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut out: Vec<Found> = Vec::new();
        let high = size * self.unit;
        for (fit, u, v) in places {
            let (x, y) = (u as f64 + half, v as f64 - RISE * high);
            let same = |f: &Found| (f.at.0 - x).abs() < high && (f.at.1 - y).abs() < high;
            if !out.iter().any(same) {
                out.push(Found { at: (x, y), fit });
            }
        }
        out
    }

    /// Where in an area a text fits best.
    pub fn search(&self, text: &str, size: f64, area: Area, fit: f32) -> Option<Found> {
        let (shape, half, (from, to)) = self.drawn(text, size, area);
        let (best, u, v) = shape.best(&self.gray, from, to);
        let at = (u as f64 + half, v as f64 - RISE * size * self.unit);
        (best > fit).then_some(Found { at, fit: best })
    }

    /// A text to move around in an area, half its width, and the corners it's moved between.
    fn drawn(&self, text: &str, size: f64, area: Area) -> (Shape, f64, Corners) {
        let half = self.width(text, size) / 2.0;
        let shape = self.font.draw(text, 0.0, 0.0, size * self.unit, self.unit);
        let corner = |place: Place| {
            let (x, line) = place.on(self.frame);
            ((x - half) as i64, line as i64)
        };
        (shape, half, (corner(area.from), corner(area.to)))
    }

    /// Which of several texts is in a place, each with what it stands for.
    pub fn which<T>(&self, place: Text<'_>, texts: impl Iterator<Item = (T, String)>) -> Option<T> {
        let fits = texts.map(|(value, text)| (self.look(&place.says(&text)).fit, value));
        let (fit, value) = fits.max_by(|a, b| a.0.total_cmp(&b.0))?;
        (fit > place.fit).then_some(value)
    }

    /// The number in its place.
    pub fn number(&self, number: &Number) -> Option<u32> {
        self.font.number(&self.gray, self.field(number))
    }

    /// The same if it has so many digits.
    pub fn number_of(&self, number: &Number, digits: usize) -> Option<u32> {
        self.font.number_of(&self.gray, self.field(number), digits)
    }

    fn field(&self, number: &Number) -> Field {
        let (x, line) = number.place.on(self.frame);
        Field {
            x: x / self.unit,
            baseline: line / self.unit,
            size: number.size,
            from_right: number.hold == Hold::End,
        }
    }

    /// The place of a pixel, to go on from there.
    pub fn place(&self, (x, y): (f64, f64)) -> Place {
        let layout = self.frame.layout();
        let ((first, _), (right, down)) = (layout.sides(), layout.moved);
        let (x, y) = (x - first - f64::from(right), y - f64::from(down));
        left(x / self.unit, y / self.unit)
    }

    /// Whether letters are white and in front, not dimmed by a window.
    pub fn is_white(&self, text: &str, size: f64, found: Found) -> bool {
        let shape = self.font.draw(text, 0.0, 0.0, size * self.unit, self.unit);
        let u = found.at.0 - self.width(text, size) / 2.0;
        let v = found.at.1 + RISE * size * self.unit;
        self.is_lit(&shape, (u.round() as i64, v.round() as i64))
    }

    /// How wide a text is, in units.
    pub fn wide(&self, text: &Text<'_>) -> f64 {
        self.font.width(text.text) * text.size
    }

    /// How far to the right of its place a text was found, in units.
    pub fn moved(&self, text: &Text<'_>, found: Found) -> f64 {
        (found.at.0 - self.start(text) - self.width(text.text, text.size) / 2.0) / self.unit
    }

    /// Where a text that was found starts, on the line it stands on.
    pub fn origin(&self, text: &Text<'_>, found: Found) -> Place {
        let x = found.at.0 - self.width(text.text, text.size) / 2.0;
        self.place((x, found.at.1 + RISE * text.size * self.unit))
    }

    /// Where a text starts, in pixels.
    fn start(&self, text: &Text<'_>) -> f64 {
        let (x, _) = text.place.on(self.frame);
        let wide = self.width(text.text, text.size);
        match text.hold {
            Hold::Start => x,
            Hold::Middle => x - wide / 2.0,
            Hold::End => x - wide,
        }
    }

    /// How wide a text of a size is, in pixels.
    fn width(&self, text: &str, size: f64) -> f64 {
        self.font.width(text) * size * self.unit
    }

    /// How much around the middle of a text's place is white, up to `half` to both sides, in
    /// square units.
    pub fn count_white(&self, text: &Text<'_>, half: f64) -> f64 {
        let (x, line) = text.place.on(self.frame);
        let (half, high) = (half * self.unit, 0.8 * text.size * self.unit);
        let rows = (line - high) as usize..line as usize;
        let columns = (x - half) as usize..(x + half) as usize;
        let all = rows.flat_map(|y| columns.clone().map(move |x| (x, y)));
        let white = all.filter(|(x, y)| self.frame.pixel(*x, *y).iter().all(|v| *v > 225));
        white.count() as f64 / (self.unit * self.unit)
    }

    /// How much of an area has such a color, in square units.
    pub fn count(&self, area: Area, is: fn([u8; 3]) -> bool) -> f64 {
        let ((x0, y0), (x1, y1)) = (area.from.on(self.frame), area.to.on(self.frame));
        let columns = x0 as usize..x1 as usize;
        let all = (y0 as usize..y1 as usize).flat_map(|y| columns.clone().map(move |x| (x, y)));
        let count = all.filter(|(x, y)| is(self.frame.pixel(*x, *y))).count();
        count as f64 / (self.unit * self.unit)
    }

    fn is_lit(&self, shape: &Shape, (u, v): (i64, i64)) -> bool {
        shape.brightness(&self.gray, u, v) > LIT
    }
}

/// The color at a place.
pub fn color(frame: &Frame, place: Place) -> [u8; 3] {
    let (x, y) = place.on(frame);
    frame.pixel(x as usize, y as usize)
}

/// How much of a square around a place has such a color, from 0 to 1. `half` is from its middle
/// to its sides.
pub fn share(frame: &Frame, place: Place, half: f64, is: fn([u8; 3]) -> bool) -> f64 {
    let unit = frame.height as f64 / UNITS;
    filled(frame, place.on(frame), half * unit, is)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_keeps_its_distance_from_its_edge() {
        // Twice as high as 640, and once wide and once wider.
        let on = |place: Place, width| {
            place.within(Layout {
                width,
                height: 1280,
                inset: 0,
                moved: (0, 0),
            })
        };
        assert_eq!(on(left(10.0, 20.0), 2000), (20.0, 40.0));
        assert_eq!(on(left(10.0, 20.0), 3000), (20.0, 40.0));
        assert_eq!(on(middle(-10.0, 0.0), 2000), (980.0, 0.0));
        assert_eq!(on(right(10.0, 0.0), 3000), (2980.0, 0.0));
        // To the right is always to the right.
        assert_eq!(on(right(10.0, 0.0).plus(5.0, 1.0), 2000), (1990.0, 2.0));
        assert_eq!(on(left(10.0, 0.0).plus(5.0, 1.0), 2000), (30.0, 2.0));
    }

    #[test]
    fn a_notch_moves_only_the_sides() {
        let layout = Layout {
            width: 3000,
            height: 1280,
            inset: 100,
            moved: (0, 0),
        };
        assert_eq!(left(10.0, 0.0).within(layout), (120.0, 0.0));
        assert_eq!(right(10.0, 0.0).within(layout), (2880.0, 0.0));
        assert_eq!(middle(10.0, 0.0).within(layout), (1520.0, 0.0));
    }

    #[test]
    fn a_color_can_be_a_little_off() {
        let blue = Color::new([64, 121, 184], 12);
        assert!(blue.is([70, 121, 175]));
        assert!(!blue.is([64, 121, 200]));
    }
}
