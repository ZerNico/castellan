//! Raid weekends of the Clan Capital: the way to an enemy's district, the army for it, and where
//! troops can land there.

use coc_game::{Frame, Grid};

use crate::pixels::motion::Before;
use crate::scene::{Place, Scene, Text, color, left, middle, right};
use crate::screens::capital::DISTRICTS;
use crate::text::lettering::{Lettering, UNITS};

/// At the bottom right of the own capital, before and after the clan's raid began.
const START: Text<'static> = Text::at("Start", right(74.0, 592.0), 16.75).in_front();
const MAP: Text<'static> = Text::at("Map", right(74.8, 607.1), 17.25).in_front();
/// How many attacks are left, over that button.
const LEFT: Text<'static> = Text::at("", right(84.5, 500.4), 17.75)
    .off(6.0, 3.0)
    .in_front();
const MOST: u32 = 6;
/// The title of an enemy's capital.
const ENEMY: Text<'static> = Text::at("Attacking Raid", middle(1.0, 51.6), 16.75).in_front();

/// How much of a district is destroyed is written over its name, from there and how large.
const SHARE: ((f64, f64), f64) = ((-24.0, -24.1), 13.9);
const ATTACK: Text<'static> = Text::at("Attack", middle(102.9, 573.3), 13.0).in_front();

/// The window with the army. Its button is gray until the army is full.
const NOW: Text<'static> = Text::at("Attack Now?", middle(0.2, 104.0), 25.25).in_front();
const NOW_ATTACK: Place = middle(369.9, 366.0);
const NOW_GREEN: Place = middle(311.1, 386.7);
const NOW_EDIT: Place = middle(369.5, 435.0);
/// The window to change it, with cards in columns and two rows.
const CHANGE: Text<'static> =
    Text::at("Change Capital Army", middle(-10.7, 41.8), 18.75).in_front();
const SAVE: Place = middle(183.0, 270.0);
const CARDS: ((f64, f64), usize) = ((-377.8, 124.4), 7);
const CARD_ROWS: [f64; 2] = [413.3, 542.2];

/// How well a percentage has to fit.
const SURE: f32 = 0.8;
/// How much worse a longer one may fit than a shorter one.
const WORSE: f32 = 0.05;

/// The end of a battle.
const DONE: Text<'static> = Text::at("Map", middle(-0.7, 557.3), 14.5).in_front();
const DAMAGE: Text<'static> = Text::at("", middle(320.0, 207.1), 27.75)
    .starts()
    .off(4.0, 4.0)
    .in_front();

/// How much the edges of squares fall for each step aside.
const SLOPE: f64 = 0.7555;
/// The outline of the landing zone is between these lines, and at least so long, in units.
const LINES: (f64, f64) = (62.0, 512.0);
const LONG: f64 = 55.0;
/// What's shown over the map between these lines: the loot to the left, the damage to the right.
/// Each is so wide and starts or ends at a line.
const LOOT: (f64, f64) = (130.0, 110.0);
const OVERALL: (f64, f64) = (150.0, 420.0);
/// A group that fights together, and how far from it another spell is of use, in units.
const FIGHT: f64 = 45.0;
const APART: f64 = 70.0;
/// So many groups are looked at.
const GROUPS: usize = 5;

/// Where the clan's raid is, in the own capital.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Raid {
    /// Someone has to start it.
    Closed,
    /// It runs, with so many attacks left for this player.
    Open(u32),
}

/// The state and where to tap for it. `None` if that isn't in view.
pub fn state(frame: &Frame, lettering: &Lettering) -> Option<(Raid, (f64, f64))> {
    let scene = Scene::new(frame, lettering);
    if let Some(found) = scene.find(&START) {
        return Some((Raid::Closed, found.at));
    }
    let found = scene.find(&MAP)?;
    let counts = (0..=MOST).map(|count| (count, count.to_string()));
    Some((Raid::Open(scene.which(LEFT, counts).unwrap_or(0)), found.at))
}

/// Whether it's an enemy's capital with its districts.
pub fn is_enemy(frame: &Frame, lettering: &Lettering) -> bool {
    Scene::new(frame, lettering).shows(&ENEMY)
}

/// A district that can be attacked.
#[derive(Clone, Debug, PartialEq)]
pub struct District {
    pub name: &'static str,
    /// How much of it is destroyed already, in percent.
    pub share: u32,
    /// Where to tap it.
    pub at: (f64, f64),
}

/// Those that aren't locked or destroyed, the furthest along first.
pub fn districts(frame: &Frame, lettering: &Lettering) -> Vec<District> {
    use crate::screens::capital::{district, name_of};
    let scene = Scene::new(frame, lettering);
    let one = |name: &'static str| {
        let ((aside, up), size) = SHARE;
        let place = name_of(&scene, name)?.plus(aside, up);
        let share = share(&scene, Text::at("", place, size).ends().off(5.0, 3.0))?;
        let at = district(frame, lettering, name)?;
        (share < 100).then_some(District { name, share, at })
    };
    let mut all: Vec<District> = DISTRICTS.into_iter().filter_map(one).collect();
    all.sort_by_key(|district| std::cmp::Reverse(district.share));
    all
}

/// A part of a hundred, by where it ends or starts.
fn share(scene: &Scene<'_>, place: Text<'_>) -> Option<u32> {
    let best = |some: std::ops::Range<u32>| {
        let fits = some.map(|share| (scene.look(&place.says(&format!("{share}%"))).fit, share));
        fits.max_by(|a, b| a.0.total_cmp(&b.0))
    };
    // The end of a longer one also fits a shorter one, but one digit too many is worse.
    let mut found = best(0..10)?;
    for longer in [best(10..100)?, best(100..101)?] {
        if longer.0 > found.0 - WORSE {
            found = longer;
        }
    }
    (found.0 > SURE).then_some(found.1)
}

/// Where to tap to attack the district that's chosen.
pub fn attack(frame: &Frame, lettering: &Lettering) -> Option<(f64, f64)> {
    Some(Scene::new(frame, lettering).find(&ATTACK)?.at)
}

/// The window with the army.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ready {
    /// Where to tap to attack.
    Attack((f64, f64)),
    /// There's room left. Where to tap to change that.
    Edit((f64, f64)),
}

pub fn ready(frame: &Frame, lettering: &Lettering) -> Option<Ready> {
    if !Scene::new(frame, lettering).shows(&NOW) {
        return None;
    }
    let [r, g, b] = color(frame, NOW_GREEN);
    Some(if g > r.saturating_add(40) && g > b.saturating_add(40) {
        Ready::Attack(NOW_ATTACK.on(frame))
    } else {
        Ready::Edit(NOW_EDIT.on(frame))
    })
}

/// The window to change the army.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Change {
    /// Where to tap for a unit there's still room for.
    pub unit: Option<(f64, f64)>,
    pub save: (f64, f64),
}

/// `None` if that isn't open.
pub fn change(frame: &Frame, lettering: &Lettering) -> Option<Change> {
    let scene = Scene::new(frame, lettering);
    if !scene.shows(&CHANGE) {
        return None;
    }
    // All others are gray.
    let is_lit = |place: Place| {
        let points = (0..75).map(|i| {
            let (x, y) = (f64::from(i % 15), f64::from(i / 15));
            color(frame, place.plus(-40.0 + 4.6 * x, -10.0 + 5.5 * y))
        });
        points.filter(|[r, _, b]| r.abs_diff(*b) > 40).count() > 20
    };
    let ((first, next), count) = CARDS;
    let mut places = (0..count)
        .flat_map(|column| CARD_ROWS.map(|line| middle(first + next * column as f64, line)));
    let unit = places.find(|place| is_lit(*place));
    Some(Change {
        unit: unit.map(|place| place.on(frame)),
        save: SAVE.on(frame),
    })
}

/// How much was destroyed in all once the battle is over, in percent, and where to tap to go on.
pub fn done(frame: &Frame, lettering: &Lettering) -> Option<(Option<u32>, (f64, f64))> {
    let scene = Scene::new(frame, lettering);
    let found = scene.find(&DONE)?;
    Some((share(&scene, DAMAGE), found.at))
}

/// Where troops can land: a line along the side of the landing zone that faces the district.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Front {
    pub from: (f64, f64),
    pub to: (f64, f64),
    /// One unit towards the district, in pixels.
    pub ahead: (f64, f64),
}

impl Front {
    /// So many places spread over it, and so far behind it, in units.
    pub fn places(&self, count: usize, behind: f64) -> Vec<(f64, f64)> {
        let place = |i: usize| {
            let part = (i as f64 + 0.5) / count as f64;
            let along = |a: f64, b: f64| a + (b - a) * part;
            let x = along(self.from.0, self.to.0) - behind * self.ahead.0;
            let y = along(self.from.1, self.to.1) - behind * self.ahead.1;
            (x, y)
        };
        (0..count).map(place).collect()
    }
}

/// What covers the map in a battle, for each pixel.
pub fn hud(frame: &Frame) -> Vec<bool> {
    let unit = frame.height as f64 / UNITS;
    let (w, h) = (frame.width as f64 / unit, frame.height);
    let covers = |x: f64, y: f64| {
        let loot = x < LOOT.0 && y < LOOT.1;
        let overall = x > w - OVERALL.0 && y > OVERALL.1;
        !(LINES.0..LINES.1).contains(&y) || loot || overall
    };
    let rows = (0..h).map(|y| y as f64 / unit);
    rows.flat_map(|y| (0..frame.width).map(move |x| covers(x as f64 / unit, y)))
        .collect()
}

/// Where most of the fight is, told by what moves in three frames. Not where there are spells
/// already, because those move, too.
pub fn fight(
    before: &Before,
    [first, second, third]: [&Frame; 3],
    spells: &[(f64, f64)],
) -> Option<(f64, f64)> {
    let unit = second.height as f64 / UNITS;
    let steady = [first, second, third].map(|frame| before.steady(frame));
    // Without buildings it doesn't matter where the tiles are.
    let grid = Grid {
        x: 0.0,
        y: 0.0,
        tile: unit,
    };
    let motion = before.motion([&steady[0], &steady[1], &steady[2]], &grid, &[])?;
    let groups = motion.groups(FIGHT * unit, GROUPS).into_iter();
    let free = |(x, y): &(f64, f64)| {
        let far = |(ox, oy): &(f64, f64)| (x - ox).hypot((y - oy) / Grid::RATIO) > APART * unit;
        spells.iter().all(far)
    };
    groups.into_iter().find(free)
}

/// The best place to land before a battle. Landing zones have a thin white outline along the
/// ground's squares, and are lighter than what's around them. There are more of them once parts of
/// a district are destroyed. The best side has the most to attack in front of it.
pub fn front(frame: &Frame) -> Option<Front> {
    let unit = frame.height as f64 / UNITS;
    let (_, top) = left(0.0, LINES.0).on(frame);
    let (_, bottom) = left(0.0, LINES.1).on(frame);
    let near = (3.5 * unit) as usize;
    let least = |x: usize, y: usize| frame.pixel(x, y).into_iter().min().unwrap_or(0);
    let is_line = |x: usize, y: usize| {
        least(x, y) > 200 && least(x, y - near) < 170 && least(x, y + near) < 170
    };
    let line: Vec<(f64, f64)> = (top as usize..bottom as usize)
        .flat_map(|y| (0..frame.width).map(move |x| (x, y)))
        .filter(|(x, y)| is_line(*x, *y))
        .map(|(x, y)| (x as f64, y as f64))
        .collect();
    // They fall to the right or rise, and what's ahead can be on either side.
    let sides = [SLOPE, -SLOPE].into_iter().flat_map(|slope| {
        let long = 1.0_f64.hypot(slope);
        let segments = segments(&line, slope, unit).into_iter();
        segments.flat_map(move |(from, to)| {
            [-1.0, 1.0].map(|up| Front {
                from,
                to,
                ahead: (-slope * up / long * unit, up / long * unit),
            })
        })
    });
    let fronts = sides.filter(|front| is_lighter_behind(frame, front) && !is_striped(frame, front));
    let all = fronts.map(|front| (targets(frame, &front), front));
    all.max_by_key(|(count, _)| *count).map(|(_, front)| front)
}

/// The colors at places so far ahead of a front, in units. Only those on the screen.
fn colors(frame: &Frame, front: &Front, ahead: f64) -> Vec<[i32; 3]> {
    const POINTS: usize = 40;
    let (w, h) = (frame.width as f64, frame.height as f64);
    let places = front.places(POINTS, -ahead).into_iter();
    let seen = places.filter(|(x, y)| (0.0..w).contains(x) && (0.0..h).contains(y));
    seen.map(|(x, y)| frame.pixel(x as usize, y as usize).map(i32::from))
        .collect()
}

fn is_lighter_behind(frame: &Frame, front: &Front) -> bool {
    let light = |ahead: f64| {
        let colors = colors(frame, front, ahead).into_iter();
        let mut all: Vec<i32> = colors.map(|[r, g, b]| r + 2 * g + b).collect();
        all.sort_unstable();
        all.get(all.len() / 2).copied().unwrap_or(0)
    };
    // Water is light, too, but nobody can land there.
    let behind = colors(frame, front, -7.0);
    let ground = behind.iter().filter(|[_, g, b]| g > b).count();
    // Trees and stones don't change what most of it looks like.
    light(-7.0) > light(7.0) + 40 && ground * 4 > behind.len() * 3
}

/// How much in front of it isn't grass, trees or water.
fn targets(frame: &Frame, front: &Front) -> usize {
    let depths = (1..=11).map(|step| f64::from(step) * 8.0);
    let is_target = |[r, g, b]: &[i32; 3]| r > g && r > b;
    let count = |ahead| {
        colors(frame, front, ahead)
            .iter()
            .filter(|c| is_target(c))
            .count()
    };
    depths.map(count).sum()
}

/// Straight parts of a line with a slope, from left to right. Small gaps don't matter, there are
/// trees in front of it.
fn segments(line: &[(f64, f64)], slope: f64, unit: f64) -> Vec<((f64, f64), (f64, f64))> {
    let bin = |(x, y): &(f64, f64)| ((y - slope * x) / (1.5 * unit)).round() as i64;
    let mut bins: std::collections::BTreeMap<i64, Vec<(f64, f64)>> = Default::default();
    for point in line {
        bins.entry(bin(point)).or_default().push(*point);
    }
    let mut out = Vec::new();
    for at in bins.keys() {
        // It can be on the edge between two.
        let near = [*at, at + 1].into_iter().filter_map(|at| bins.get(&at));
        let mut points: Vec<(f64, f64)> = near.flatten().copied().collect();
        points.sort_by(|a, b| a.0.total_cmp(&b.0));
        for run in points.chunk_by(|a, b| b.0 - a.0 < 14.0 * unit) {
            let (from, to) = (run[0], run[run.len() - 1]);
            // Its pixels are close together, unlike flowers that happen to be in a line.
            let wide = to.0 - from.0;
            if wide > LONG * unit && run.len() as f64 > 0.5 * wide {
                out.push((from, to));
            }
        }
    }
    out
}

/// Whether it's the end of the map, which has orange stripes.
fn is_striped(frame: &Frame, front: &Front) -> bool {
    let colors = colors(frame, front, 8.0);
    let is_orange = |[r, g, b]: &&[i32; 3]| *r > 150 && r - b > 70 && *r > g + 15;
    colors.iter().filter(is_orange).count() * 5 > colors.len()
}
