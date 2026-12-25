//! Numbers of a running battle, of its result, and of the village's storages.

use coc_game::Frame;

use crate::scene::{Color, Number, Place, Scene, Text, color, left, middle, right};

/// The loot of a scouted base: gold, elixir and dark elixir, normally and when an event
/// multiplies it, which makes the numbers yellow, too.
const OFFERED: [[Number; 3]; 2] = [
    [
        loot_at(60.4, 92.8),
        loot_at(59.4, 128.8),
        loot_at(58.8, 164.5),
    ],
    [
        loot_at(59.3, 98.0),
        loot_at(58.6, 134.1),
        loot_at(58.6, 169.7),
    ],
];
/// How much further right, and lower or higher, the dark elixir can be.
const DARK_OFF: (f64, f64) = (1.4, 2.7);

const fn loot_at(x: f64, line: f64) -> Number {
    Number::starting(left(x, line), 14.0)
}

/// The damage in a battle, before its percent sign.
const DAMAGE: (Place, f64) = (right(18.7, 488.9), 20.3);
/// The damage in the result.
const TOTAL: Text<'static> = Text::at("", middle(0.0, 112.2), 17.5).off(2.0, 2.0);
/// The loot in the result: the line of the gold, and how far below it the next ones are. They're
/// closer together if there are more troops below them.
const GAINED: Number = Number::ending(middle(21.8, 0.0), 19.0);
const LINES: [(f64, f64); 2] = [(323.1, 47.1), (303.5, 42.7)];
/// The battle's speed.
const SPEED: Text<'static> = Text::at("1x", right(45.8, 371.0), 22.5);

/// A storage at home: its number, and its bar.
struct Storage {
    number: Number,
    /// The left end of the bar, which is filled from the right, and its color there once it's
    /// full.
    end: (f64, f64),
    full: Color,
}

const fn storage(line: f64, end: (f64, f64), full: [u8; 3]) -> Storage {
    Storage {
        number: Number::ending(right(57.4, line), 14.1),
        end,
        full: Color::new(full, 14),
    }
}

const GOLD: Storage = storage(40.0, (238.0, 24.0), [242, 217, 101]);
const ELIXIR: Storage = storage(83.6, (238.0, 71.1), [217, 118, 217]);
const DARK_ELIXIR: Storage = storage(127.1, (185.0, 113.8), [118, 101, 126]);
/// Where bars are filled from, from the right, and how much further than those ends they
/// go.
const EMPTY: f64 = 29.6;
const BEYOND: f64 = 7.7;
/// The picture of dark elixir. Villages without it have gems there.
const DARK_DROP: Place = right(31.0, 121.0);

/// The loot a scouted base offers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Loot {
    pub gold: u32,
    pub elixir: u32,
    /// `None` if the base has none.
    pub dark_elixir: Option<u32>,
}

/// How a battle ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub damage: u32,
    pub loot: Loot,
}

/// What a village has. Small ones have no dark elixir.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stored {
    pub gold: u32,
    pub elixir: u32,
    pub dark_elixir: Option<u32>,
}

/// The loot of a scouted base, once the clouds are thin enough.
pub fn loot(scene: &Scene<'_>) -> Option<Loot> {
    OFFERED.iter().find_map(|[gold, elixir, dark]| {
        Some(Loot {
            gold: scene.number(gold)?,
            elixir: scene.number(elixir)?,
            dark_elixir: dark_loot(scene, *dark),
        })
    })
}

/// The dark elixir, which is a little higher or lower on some screens. At the wrong place a
/// single digit can still fit, so the longest one counts.
fn dark_loot(scene: &Scene<'_>, usual: Number) -> Option<u32> {
    let (right, down) = DARK_OFF;
    let places = [usual.plus(right, -down), usual.plus(right, down), usual];
    let read = places.iter().filter_map(|place| scene.number(place));
    read.max_by_key(|n| n.checked_ilog10())
}

/// How much of the base is destroyed, in percent, while attacking.
pub fn damage(scene: &Scene<'_>) -> Option<u32> {
    let (place, size) = DAMAGE;
    let sign = scene.wide(&Text::at("%", place, size));
    let number = Number::ending(place.plus(-sign, 0.0), size);
    scene.number(&number).filter(|damage| *damage <= 100)
}

/// Where to tap to play faster, while it runs at the usual speed. The game offers that in a
/// battle's last minute.
pub fn faster(scene: &Scene<'_>) -> Option<(f64, f64)> {
    let usual = scene.find(&SPEED)?;
    (usual.fit > scene.look(&SPEED.says("4x")).fit).then_some(usual.at)
}

/// The numbers of a result, once they stopped counting up.
pub fn outcome(scene: &Scene<'_>) -> Option<Outcome> {
    let damages = (0..=100).map(|damage| (damage, format!("{damage}%")));
    let loot = |(line, next): (f64, f64)| {
        let row = |row: f64| scene.number(&GAINED.plus(0.0, line + row * next));
        Some(Loot {
            gold: row(0.0)?,
            elixir: row(1.0)?,
            dark_elixir: row(2.0),
        })
    };
    Some(Outcome {
        damage: scene.which(TOTAL, damages)?,
        loot: LINES.into_iter().find_map(loot)?,
    })
}

/// What's in the storages, at home.
pub fn stored(scene: &Scene<'_>) -> Option<Stored> {
    let dark = has_dark_elixir(scene.frame).then_some(DARK_ELIXIR);
    Some(Stored {
        gold: scene.number(&GOLD.number)?,
        elixir: scene.number(&ELIXIR.number)?,
        dark_elixir: dark.and_then(|dark| scene.number(&dark.number)),
    })
}

/// Whether all storages are full, at home.
pub fn full(frame: &Frame) -> bool {
    fills(frame).iter().all(|fill| *fill >= 1.0)
}

/// The middles of the five stars over the button to battle at home, and the line they're on.
const STARS: [f64; 5] = [30.2, 51.8, 74.0, 96.2, 118.4];
const STARS_LINE: f64 = 493.5;

/// How many stars of the star bonus are won, at home. They're white, and the others dark. `None`
/// if something's in front.
pub fn star_bonus(frame: &Frame) -> Option<u32> {
    let mut won = 0;
    for (i, x) in STARS.into_iter().enumerate() {
        let part = color(frame, left(x, STARS_LINE));
        if part.iter().all(|v| *v > 225) && won == i {
            won += 1;
        } else if part.iter().any(|v| *v > 150) {
            return None;
        }
    }
    Some(won as u32)
}

/// How full each storage is at home, from 0 to 1: gold, elixir, and dark elixir if there's
/// some.
pub fn fills(frame: &Frame) -> Vec<f64> {
    let fill = |storage: Storage| {
        let (full, top) = storage.end;
        let mut steps = (0..=(full - EMPTY) as usize).map(|step| full - step as f64);
        // A number can be over the end, but not over all of the bar's color.
        let end = steps.find(|x| storage.full.is(color(frame, right(*x, top))));
        match end {
            Some(x) if x < full => (x - EMPTY) / (full + BEYOND - EMPTY),
            Some(_) => 1.0,
            None => 0.0,
        }
    };
    let dark = has_dark_elixir(frame).then_some(DARK_ELIXIR);
    [GOLD, ELIXIR].into_iter().chain(dark).map(fill).collect()
}

fn has_dark_elixir(frame: &Frame) -> bool {
    color(frame, DARK_DROP).iter().all(|v| *v < 130)
}
