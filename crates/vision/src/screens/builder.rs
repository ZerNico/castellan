//! The Builder Base: whether it's shown, the boat that goes there and back, and
//! the cards and results of its battles.

use coc_game::Frame;

use crate::scene::{Area, Place, Scene, Text, color, left, middle, right, share};
use crate::screens::battle::fills;
use crate::screens::bubbles::fit;
use crate::screens::buttons::{Covered, NEAR_BOAT};
use crate::text::lettering::{Lettering, UNITS};

/// The elixir's picture next to the storage. It's pink at home and purple here, which has more
/// green. Red is nearly the same, above all while more elixir flies there.
const ELIXIR: Place = right(31.1, 77.3);
/// The end of its bar, which only has that color once it's full.
const ELIXIR_END: Place = right(236.0, 71.1);
/// The rim at the bottom of the cards, in units, and how wide it is at least.
const RIM: f64 = 629.9;
const RIM_WIDE: f64 = 48.0;
/// Up to so many units of a rim can have another color.
const NOISE: f64 = 5.0;
/// How many pixels to both sides count for the color of one.
const BESIDE: usize = 3;
/// How many units are left on a card, like 4x: from its middle to where that ends, its line and
/// size. The first is for the card that's selected, which is larger. Those with only one say
/// nothing.
const LEFT: [(f64, f64, f64); 2] = [(36.0, 534.0, 15.5), (34.0, 540.5, 14.25)];
const MOST_LEFT: u32 = 12;
/// Where to tap a card, in units.
const CARD: f64 = 570.0;
/// Over a fighting hero's card are three charges for the ability. Places on their
/// outline and inside of each, from the card's middle and from the top, in units. There's no
/// line between two that are charged.
const OUTLINE: [(f64, f64); 5] = [
    (-13.3, 494.2),
    (-13.3, 499.6),
    (5.3, 490.7),
    (32.0, 491.6),
    (32.0, 497.8),
];
/// The outline is black, but shines a bit while it charges.
const DARK: u8 = 45;
/// The strip on top of a fighting troop's card: its line, and places on it from the card's
/// middle, in units. It's pink while the ability can be used, blue if the troop fights the
/// other way, and dark once it's used up.
const STRIP: (f64, [f64; 3]) = (511.1, [9.0, 18.0, 31.0]);
/// From the hero's card to the first troop's, in units.
const HERO: f64 = 101.3;
const ALONE: f64 = 4.0;
const CHARGES: [(f64, f64); 3] = [(-23.1, 500.4), (-1.8, 496.9), (18.7, 493.3)];
/// The health bars of heroes and of others: their line, and how far they reach to both
/// sides of the card's middle, in units.
const HERO_BAR: (f64, f64, f64) = (511.1, -30.0, 30.0);
const TROOP_BAR: (f64, f64, f64) = (540.4, -36.0, 37.0);
/// The same on cards that wait. In the second village those who are hurt have a bar, whose outline
/// is black.
const HURT_HERO: (f64, f64, f64) = (533.3, -32.0, 32.9);
const HURT_TROOP: (f64, f64, f64) = (558.2, -29.3, 29.3);
/// The line of the strip on a card that waits.
const WAITING_STRIP: f64 = 528.0;
/// The damage and the gold in the result, and the damage while fighting.
const TOTAL: Text<'static> = Text::at("", middle(0.0, 297.8), 36.8).off(2.0, 2.0);
const GOLD: Text<'static> = Text::at("", middle(148.2, 403.3), 14.7).off(2.0, 2.0);
const DAMAGE: Text<'static> = Text::at("", right(22.6, 489.8), 20.3).ends().off(2.0, 2.0);
/// What the clock tower's button says when its boost is ready. Next to it is one that uses up
/// a potion.
const FREE: (&str, f64) = ("Free", 14.1);
const FREES: Area = Area {
    from: middle(-270.0, 524.0),
    to: middle(270.0, 528.0),
};
/// The stars for the bonus are counted over Battle, like 6/10. How many it can take.
const STARS: f64 = 16.75;
const COUNTED: Area = Area {
    from: left(60.0, 497.0),
    to: left(105.0, 502.0),
};
const WANTED: std::ops::RangeInclusive<u32> = 3..=15;
/// How well a text has to fit, from -1 to 1.
const FIT: f32 = 0.75;
/// The boat's bubble: its size in units and how well it has to fit.
const BOAT: (f64, f64) = (29.6, 32.0);
const BOAT_FIT: f32 = 0.72;
/// How many units are left on a card, by its middle in pixels.
pub fn left_on(frame: &Frame, lettering: &Lettering, card: f64) -> u32 {
    let scene = Scene::new(frame, lettering);
    let from_middle = (card - frame.width as f64 / 2.0) / scene.unit;
    let read = |(end, line, size): (f64, f64, f64)| {
        let place = Text::at("", middle(from_middle + end, line), size);
        let counts = (1..=MOST_LEFT).map(|count| (count, format!("{count}x")));
        scene.which(place.ends().off(2.0, 2.0), counts)
    };
    LEFT.into_iter().find_map(read).unwrap_or(1)
}

/// Whether there's a star bonus to battle for. Once it's collected nothing is counted until the
/// next one.
pub fn has_bonus(frame: &Frame, lettering: &Lettering) -> bool {
    let scene = Scene::new(frame, lettering);
    WANTED.into_iter().any(|stars| {
        let text = format!("/{stars}");
        let found = scene.search(&text, STARS, COUNTED, FIT);
        found.is_some_and(|found| scene.is_white(&text, STARS, found))
    })
}

/// Whether a village, or a window over it, is in the Builder Base.
pub fn shown(frame: &Frame) -> bool {
    share(frame, ELIXIR, 2.5, is_purple) > 0.45
}

/// Whether the gold and the elixir storages are full. Their bars are where the ones at home are.
pub fn full(frame: &Frame) -> [bool; 2] {
    let gold = fills(frame).first().is_some_and(|gold| *gold >= 1.0);
    [gold, is_purple(color(frame, ELIXIR_END))]
}

/// Not pink, and not gray, which everything is for a moment while it fades in.
fn is_purple([_, g, b]: [u8; 3]) -> bool {
    (0.26..0.6).contains(&(f32::from(g) / f32::from(b)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Can be placed.
    Ready,
    Fighting,
    Gone,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Card {
    pub state: State,
    pub hero: bool,
    /// Where to tap it, in pixels.
    pub at: (f64, f64),
    /// From 0 to 1.
    pub health: f64,
    /// Whether tapping it uses an ability now.
    pub usable: bool,
    /// Whether a troop's ability is used up, or it has none.
    pub spent: bool,
    /// How many times a hero's ability is charged, up to three. More make it stronger.
    pub charges: usize,
}

/// From one card to the next, in units, at least and at most.
const APART: std::ops::Range<f64> = 78.0..112.0;

/// The cards from left to right. Every one is a camp. A tap places one of
/// its units, so those with a count like 4x take several.
/// Empty if it isn't a battle: then nothing stands side by side like cards do.
pub fn cards(frame: &Frame) -> Vec<Card> {
    let unit = frame.height as f64 / UNITS;
    let kinds = (0..frame.width).map(|x| rim(smooth(frame, x, (RIM * unit) as usize)));
    let mut kinds: Vec<_> = kinds.collect();
    bridge(&mut kinds, (NOISE * unit) as usize);
    let mut out = Vec::new();
    let (mut start, mut last) = (0, None);
    for x in 0..=frame.width {
        let now = kinds.get(x).copied().flatten();
        if now == last {
            continue;
        }
        if let Some((state, hero)) = last
            && (x - start) as f64 > RIM_WIDE * unit
        {
            let middle = (start + x) as f64 / 2.0;
            out.push(card(frame, middle, state, hero));
        }
        (start, last) = (x, now);
    }
    // A veil moves over a fighting hero's card while the ability rests, so its rim
    // doesn't tell. It's left of the first troop. Without the veil its own rim shows where it is.
    let own = out
        .first()
        .filter(|card| card.hero)
        .map(|card| (1, card.at.0));
    let beside = out.iter().take(2).enumerate();
    let beside = beside.map(|(i, card)| (i, card.at.0 - HERO * unit));
    let mut places = own.into_iter().chain(beside);
    if let Some((i, middle)) = places.find(|(_, middle)| hero_fights(frame, *middle)) {
        out.splice(..i, [fighting_hero(frame, middle)]);
    }
    // A selected card has the same rim for everyone, but the hero stands apart from the troops.
    if let [first, second, ..] = &mut out[..] {
        let apart = (second.at.0 - first.at.0) / unit;
        if !first.hero && (apart - HERO).abs() < ALONE {
            first.hero = true;
            if first.state == State::Ready {
                first.health = waiting(frame, first.at.0, HURT_HERO);
                first.spent = false;
            }
        }
    }
    // One of them can be missing, if something bright is in front of it.
    let apart = |two: &[Card]| {
        let apart = (two[1].at.0 - two[0].at.0) / unit;
        APART.contains(&apart) || APART.contains(&(apart / 2.0))
    };
    let row = out.len() > 1 && out.windows(2).all(apart);
    if row { out } else { Vec::new() }
}

/// The cards of a battle whose places are known, by their middles in pixels. The first can be a
/// hero's. Those that can't be read are left out. It's surer than `cards`, which looks for them.
pub fn cards_at(frame: &Frame, middles: &[f64]) -> Vec<Card> {
    let unit = frame.height as f64 / UNITS;
    let read = |(i, &middle): (usize, &f64)| {
        if i == 0 && hero_fights(frame, middle) {
            return Some(fighting_hero(frame, middle));
        }
        let half = RIM_WIDE / 2.0 * unit;
        let colors = (middle - half) as usize..((middle + half) as usize).min(frame.width);
        let colors = colors.map(|x| frame.pixel(x, (RIM * unit) as usize));
        let (state, hero) = rim(usual(colors.collect()))?;
        Some(card(frame, middle, state, hero))
    };
    middles.iter().enumerate().filter_map(read).collect()
}

/// A card with a rim that says this.
fn card(frame: &Frame, middle: f64, state: State, hero: bool) -> Card {
    let unit = frame.height as f64 / UNITS;
    let strip = |line: f64| {
        STRIP.1.map(|right| {
            let x = (middle + right * unit) as usize;
            frame.pixel(x.min(frame.width - 1), (line * unit) as usize)
        })
    };
    let (above, strip) = (strip(WAITING_STRIP), strip(STRIP.0));
    // Without its ability a fighting one has the same rim as one that's gone, but only it
    // has a health bar. That's covered at times, and the strip as well.
    let fights = health(frame, middle, TROOP_BAR);
    let lives = fights > 0.0 || strip.iter().all(|color| is_used(*color));
    let state = match state {
        State::Gone if lives => State::Fighting,
        state => state,
    };
    Card {
        state,
        hero,
        at: (middle, CARD * unit),
        health: match state {
            State::Ready if hero => waiting(frame, middle, HURT_HERO),
            State::Ready => waiting(frame, middle, HURT_TROOP),
            _ => fights,
        },
        usable: state == State::Fighting && strip.iter().all(|color| is_usable(*color)),
        spent: match state {
            State::Ready => !hero && !above.iter().all(|color| is_usable(*color)),
            _ => strip.iter().all(|color| is_used(*color)),
        },
        charges: 0,
    }
}

fn fighting_hero(frame: &Frame, middle: f64) -> Card {
    let charges = charges(frame, middle);
    Card {
        state: State::Fighting,
        hero: true,
        at: (middle, CARD * frame.height as f64 / UNITS),
        health: health(frame, middle, HERO_BAR),
        usable: charges > 0,
        spent: false,
        charges,
    }
}

/// The usual color of a few pixels side by side, because the video's noise is in each of them. Not
/// their average: that of the dashed line around an empty place is as gray as a card that's gone.
fn smooth(frame: &Frame, x: usize, y: usize) -> [u8; 3] {
    let near = x.saturating_sub(BESIDE)..(x + BESIDE + 1).min(frame.width);
    usual(near.map(|x| frame.pixel(x, y)).collect())
}

/// The middle one of each part of some colors.
fn usual(colors: Vec<[u8; 3]>) -> [u8; 3] {
    [0, 1, 2].map(|part| {
        let mut values: Vec<u8> = colors.iter().map(|color| color[part]).collect();
        values.sort_unstable();
        values.get(values.len() / 2).copied().unwrap_or(0)
    })
}

/// Closes gaps between two pieces of the same rim, which the video's noise tears.
fn bridge(kinds: &mut [Option<(State, bool)>], most: usize) {
    let mut last: Option<usize> = None;
    for x in 0..kinds.len() {
        if kinds[x].is_none() {
            continue;
        }
        if let Some(before) = last
            && kinds[before] == kinds[x]
            && x - before <= most + 1
        {
            let kind = kinds[x];
            kinds[before..x].fill(kind);
        }
        last = Some(x);
    }
}

/// What a card's rim says, and whether it's a hero's.
fn rim(color: [u8; 3]) -> Option<(State, bool)> {
    let [r, g, b] = color.map(i32::from);
    if r > 225 && g > 225 && b > 225 {
        // The selected one.
        Some((State::Ready, false))
    } else if (b > 160 && g - r > 30) && b > g + 60 {
        Some((State::Ready, false))
    } else if b > 115 && (r - g).abs() < 30 && b > g + 50 {
        Some((State::Ready, true))
    } else if (100..160).contains(&g) && g > r + 20 && r > b + 25 {
        Some((State::Fighting, false))
    } else if (80..130).contains(&r) && g < 35 && (g - b).abs() < 5 {
        // Its ability rests.
        Some((State::Fighting, false))
    } else if (52..112).contains(&g) && (r - g).abs() < 7 && (g - b).abs() < 7 {
        Some((State::Gone, false))
    } else {
        None
    }
}

/// Whether there's the outline of the charges over a card.
fn hero_fights(frame: &Frame, middle: f64) -> bool {
    let unit = frame.height as f64 / UNITS;
    OUTLINE.iter().all(|(x, y)| {
        let (x, y) = (middle + x * unit, (y * unit) as usize);
        // It's thin, and the middle can be off by a pixel.
        x > 1.0
            && (x as usize - 1..=x as usize + 1)
                .any(|x| frame.pixel(x, y).iter().all(|v| *v < DARK))
    })
}

fn is_usable([r, g, b]: [u8; 3]) -> bool {
    b > 200 && b > g.saturating_add(60) && (r > 150 || g > 120)
}

/// The game's own dark gray, which the ground hardly ever has.
fn is_used([r, g, b]: [u8; 3]) -> bool {
    (28..40).contains(&r) && r.abs_diff(g) < 3 && g.abs_diff(b) < 3
}

/// How much of a health bar is filled.
fn health(frame: &Frame, middle: f64, (line, left, right): (f64, f64, f64)) -> f64 {
    let unit = frame.height as f64 / UNITS;
    let at = |v: f64| (middle + v * unit) as usize;
    let filled = |x: &usize| is_filled(frame.pixel(*x, (line * unit) as usize));
    let (left, right) = (at(left), at(right));
    (left..right).take_while(filled).count() as f64 / (right - left) as f64
}

/// It's green, orange or red.
fn is_filled([r, g, b]: [u8; 3]) -> bool {
    r.max(g) > b.saturating_add(60)
}

/// The health of who waits on a card. Without a bar nobody is hurt.
fn waiting(frame: &Frame, middle: f64, (line, left, right): (f64, f64, f64)) -> f64 {
    let unit = frame.height as f64 / UNITS;
    let y = (line * unit) as usize;
    let start = (middle + left * unit) as usize;
    // Next to the card's blue it can have some of that in a picture from a video.
    let is_black = |x: usize| frame.pixel(x, y)[..2].iter().all(|v| *v < 20);
    let is_filled = |x: &usize| is_filled(frame.pixel(*x, y));
    // The middle can be off by a pixel or two, and so can the filling behind the outline.
    let edges = (start.saturating_sub(5)..start + 3).filter(|x| is_black(*x));
    let Some(from) = edges.flat_map(|x| [x + 1, x + 2]).find(is_filled) else {
        return 1.0;
    };
    let wide = ((right - left) * unit).round() as usize;
    let filled = (from..from + wide).take_while(is_filled);
    (filled.count() as f64 / wide as f64).min(1.0)
}

/// Those that are full are pink, the one that's charging is blue.
fn charges(frame: &Frame, middle: f64) -> usize {
    let unit = frame.height as f64 / UNITS;
    let full = |(x, y): &&(f64, f64)| {
        let [r, _, b] = frame.pixel((middle + x * unit) as usize, (y * unit) as usize);
        r > 120 && b > 150
    };
    CHARGES.iter().take_while(full).count()
}

/// How a battle ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outcome {
    /// Up to 200, for both villages.
    pub damage: u32,
    pub gold: u32,
}

/// How much of both villages is destroyed, in percent, while fighting.
pub fn damage(frame: &Frame, lettering: &Lettering) -> Option<u32> {
    let scene = Scene::new(frame, lettering);
    let fits = (0..=200).map(|damage| {
        let text = format!("{damage}%");
        (scene.look(&DAMAGE.says(&text)).fit, damage)
    });
    let mut fits: Vec<_> = fits.filter(|(fit, _)| *fit > FIT).collect();
    // 7% fits just as well into 97%, so of those that are about as good, longer ones go
    // first.
    let top = fits.iter().map(|(fit, _)| *fit).reduce(f32::max)?;
    fits.retain(|(fit, _)| *fit > top - 0.05);
    let digits = |damage: u32| damage.to_string().len();
    let longest = fits.iter().map(|(_, damage)| digits(*damage)).max()?;
    let best = fits.iter().filter(|(_, damage)| digits(*damage) == longest);
    best.max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, damage)| *damage)
}

/// The numbers of a result, once they stopped counting up.
pub fn outcome(frame: &Frame, lettering: &Lettering) -> Option<Outcome> {
    let scene = Scene::new(frame, lettering);
    // A single 0 also fits in the middle of 76000, so it only counts if nothing else does.
    let written = |place, texts: Vec<(u32, String)>| {
        let (zero, others): (Vec<_>, Vec<_>) = texts.into_iter().partition(|(v, _)| *v == 0);
        let some = scene.which(place, others.into_iter());
        some.or_else(|| scene.which(place, zero.into_iter()))
    };
    let damages = (0..=200).map(|damage| (damage, format!("{damage}%")));
    // It's always thousands.
    let golds = (0..=999).map(|gold| (gold * 1000, (gold * 1000).to_string()));
    Some(Outcome {
        damage: written(TOTAL, damages.collect())?,
        gold: written(GOLD, golds.collect())?,
    })
}

/// Where to tap for the free boost of the selected clock tower.
pub fn free_boost(frame: &Frame, lettering: &Lettering) -> Option<(f64, f64)> {
    let scene = Scene::new(frame, lettering);
    let (x, y) = scene.search(FREE.0, FREE.1, FREES, FIT)?.at;
    Some((x, y - 7.0 * scene.unit))
}

/// Where the bubble over the boat is, in pixels, with the village zoomed out.
/// It isn't among the game's pictures that can be found by name, but it's
/// simple: pale at the top, red and white sails, a brown hull, blue water.
pub fn boat(frame: &Frame) -> Option<(f64, f64)> {
    let unit = frame.height as f64 / UNITS;
    let (wide, high) = ((BOAT.0 * unit) as i32, (BOAT.1 * unit) as i32);
    let mut places = Vec::new();
    for y in 0..high {
        for x in 0..wide {
            let (u, v) = (
                f64::from(x) / f64::from(wide),
                f64::from(y) / f64::from(high),
            );
            if let Some(color) = drawn(u, v) {
                places.push((x - wide / 2, y - high / 2, color));
            }
        }
    }
    // A few that are spread out are checked first.
    let few: Vec<_> = places.iter().copied().step_by(places.len() / 14).collect();
    let (w, h) = (frame.width as i32, frame.height as i32);
    let mut best = (BOAT_FIT, None);
    let buttons = Covered::by(NEAR_BOAT, frame.layout());
    for y in high / 2 + 1..h - high / 2 - 1 {
        for x in wide..w - wide {
            if buttons.has((f64::from(x), f64::from(y))) {
                continue;
            }
            if fit(frame, &few, x, y) < BOAT_FIT - 0.25 {
                continue;
            }
            let fit = fit(frame, &places, x, y);
            if fit > best.0 {
                best = (fit, Some((f64::from(x), f64::from(y))));
            }
        }
    }
    best.1
}

/// The colors of the boat's bubble in areas: left, top, right and bottom in
/// parts of its size without the tip. Where it's outline or looks different at
/// times there's none.
const DRAWN: [([f64; 4], [f32; 3]); 9] = [
    // Pale on both sides of the sails.
    ([0.1, 0.1, 0.2, 0.3], [200.0, 202.0, 168.0]),
    ([0.8, 0.1, 0.9, 0.4], [206.0, 210.0, 174.0]),
    ([0.3, 0.0, 0.6, 0.3], [208.0, 150.0, 135.0]),
    // The hull, darker to the right.
    ([0.1, 0.5, 0.5, 0.6], [154.0, 102.0, 66.0]),
    ([0.5, 0.4, 0.9, 0.6], [92.0, 78.0, 60.0]),
    ([0.2, 0.3, 0.7, 0.4], [118.0, 79.0, 77.0]),
    // Water, and what's left of it next to the tip.
    ([0.1, 0.7, 0.9, 0.8], [135.0, 218.0, 239.0]),
    ([0.4, 0.8, 0.6, 0.9], [134.0, 215.0, 239.0]),
    ([0.1, 0.8, 0.3, 0.9], [66.0, 82.0, 86.0]),
];

fn drawn(u: f64, v: f64) -> Option<[f32; 3]> {
    let within = |[left, top, right, bottom]: &[f64; 4]| {
        (*left..*right).contains(&u) && (*top..*bottom).contains(&v)
    };
    let area = DRAWN.iter().find(|(area, _)| within(area));
    area.map(|(_, color)| *color)
}
