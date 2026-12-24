//! Where troops can't land, as a map of tiles.
//!
//! The game outlines the zone with a red line and tints the ground inside it.
//! Every tile is decided from both together: the cut between blocked and free
//! tiles that agrees best with all of them. Every building blocks its own tiles
//! and one around them, so blocked areas are made of 3 by 3 squares.

use coc_game::{Frame, Grid};

use crate::base::line;
use crate::pixels::cut::Graph;
use crate::pixels::lab::lab;
use crate::pixels::plane::{Plane, median};

/// A pixel this red is on the line.
const ON: f32 = 10.0;
/// What it costs to change between neighbors without any line between them.
const SMOOTH: f32 = 60.0;
/// How much a tile's color counts.
const TONE: f32 = 45.0;
/// The tint's change in color (lightness, green to red, blue to yellow) when
/// the base doesn't show it clearly itself.
const TINT: [f32; 3] = [-9.0, 12.0, 0.0];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    Free,
    Blocked,
    /// Behind the HUD or off the screen.
    Unknown,
}

pub struct Zone {
    /// The tile `ground` starts at.
    pub origin: (i32, i32),
    /// Tiles along both sides.
    pub size: (usize, usize),
    /// Tile (a, b) is at `(a - origin.0) * size.1 + b - origin.1`.
    pub ground: Vec<Ground>,
}

impl Zone {
    pub fn at(&self, a: i32, b: i32) -> Ground {
        let (i, j) = (a - self.origin.0, b - self.origin.1);
        let inside = |v: i32, n: usize| usize::try_from(v).ok().filter(|v| *v < n);
        match (inside(i, self.size.0), inside(j, self.size.1)) {
            (Some(i), Some(j)) => self.ground[i * self.size.1 + j],
            _ => Ground::Unknown,
        }
    }
}

type Color = [f32; 3];

fn minus(a: Color, b: Color) -> Color {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: Color, b: Color) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn length(a: Color) -> f32 {
    dot(a, a).sqrt()
}

fn middle(colors: &[Color]) -> Option<Color> {
    let one = |c: usize| median(&mut colors.iter().map(|v| v[c]).collect::<Vec<_>>());
    Some([one(0)?, one(1)?, one(2)?])
}

/// The ground on a tile as far as it's in view.
#[derive(Clone, Copy, Default)]
struct Tile {
    /// How much of it is.
    seen: f32,
    color: Color,
    /// How much its colors differ.
    spread: f32,
    /// Whether it's plain ground, so its color means something.
    flat: bool,
}

struct Tiles<'a> {
    grid: Grid,
    frame: (usize, usize),
    hidden: &'a [bool],
    origin: (i32, i32),
    size: (usize, usize),
}

impl Tiles<'_> {
    /// The pixel at a place on the map, if it shows the ground.
    fn pixel(&self, a: f64, b: f64, down: i64) -> Option<usize> {
        let (x, y) = self.grid.screen(a, b);
        let x = x.round_ties_even() as i64;
        let y = y.round_ties_even() as i64 + down;
        let (w, h) = self.frame;
        let inside = x >= 0 && x < w as i64 && y >= 0 && y < h as i64;
        let at = inside.then(|| y as usize * w + x as usize)?;
        (!self.hidden[at]).then_some(at)
    }

    fn place(&self, tile: usize) -> (f64, f64) {
        let (i, j) = (tile / self.size.1, tile % self.size.1);
        let a = self.origin.0 + i as i32;
        let b = self.origin.1 + j as i32;
        (f64::from(a), f64::from(b))
    }

    fn look(&self, lab: &[Color], tile: usize) -> Tile {
        // Points inside the tile, away from its edges.
        let at = |i: i32| (f64::from(i) + 0.5) / 6.0 * 0.7 + 0.15;
        let (a, b) = self.place(tile);
        let points = (0..36).filter_map(|i| self.pixel(a + at(i / 6), b + at(i % 6), 0));
        let colors: Vec<Color> = points.map(|p| lab[p]).collect();
        let Some(color) = middle(&colors) else {
            return Tile::default();
        };
        let off: Vec<Color> = colors
            .iter()
            .map(|c| minus(*c, color).map(f32::abs))
            .collect();
        Tile {
            seen: colors.len() as f32 / 36.0,
            color,
            spread: middle(&off).map_or(0.0, |s| s.iter().sum()),
            flat: false,
        }
    }

    /// How much of a tile's edge is red: the one towards the tile before it
    /// along `a`, or along `b`. `None` if it's out of view.
    fn edge(&self, red: &Plane, tile: usize, along_a: bool) -> Option<f32> {
        let (a, b) = self.place(tile);
        let (mut seen, mut on) = (0, 0);
        for i in 0..15 {
            let k = 0.08 + 0.84 * f64::from(i) / 14.0;
            let (a, b) = if along_a { (a, b + k) } else { (a + k, b) };
            let pixels = [-1, 0, 1].map(|down| self.pixel(a, b, down));
            seen += i32::from(pixels.iter().any(Option::is_some));
            on += i32::from(pixels.iter().flatten().any(|p| red.values[*p] > ON));
        }
        (seen > 3).then(|| on as f32 / seen as f32)
    }
}

/// The tiles that cover the screen: the first one, and how many each way.
fn window(grid: &Grid, w: usize, h: usize) -> ((i32, i32), (usize, usize)) {
    let (w, h) = (w as f64, h as f64);
    let corners = [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)].map(|(x, y)| grid.tile(x, y));
    let low = |v: [f64; 4]| v.into_iter().fold(f64::INFINITY, f64::min).floor() as i32;
    let high = |v: [f64; 4]| v.into_iter().fold(f64::NEG_INFINITY, f64::max).ceil() as i32;
    let (a, b) = (corners.map(|c| c.0), corners.map(|c| c.1));
    let origin = (low(a), low(b));
    let size = ((high(a) - origin.0) as usize, (high(b) - origin.1) as usize);
    (origin, size)
}

/// The value below which `part` of the sorted values are.
fn share(mut values: Vec<f32>, part: f32) -> Option<f32> {
    values.sort_by(f32::total_cmp);
    let at = part * (values.len().checked_sub(1)?) as f32;
    let (low, high) = (values[at.floor() as usize], values[at.ceil() as usize]);
    Some(low + (high - low) * at.fract())
}

/// The map of tiles on screen. `buildings` are (a, b, tiles per side).
pub fn read(frame: &Frame, hidden: &[bool], grid: &Grid, buildings: &[(i32, i32, i32)]) -> Zone {
    let (origin, size) = window(grid, frame.width, frame.height);
    let (na, nb) = size;
    let count = na * nb;
    let map = Tiles {
        grid: *grid,
        frame: (frame.width, frame.height),
        hidden,
        origin,
        size,
    };
    let red = line::redness(frame);
    let colors = lab(frame);
    let mut tiles: Vec<Tile> = (0..count).map(|t| map.look(&colors, t)).collect();
    let clear = tiles.iter().filter(|t| t.seen > 0.7);
    if let Some(most) = share(clear.map(|t| t.spread).collect(), 0.7) {
        for tile in &mut tiles {
            tile.flat = tile.seen > 0.7 && tile.spread < most;
        }
    }

    // Every pair of neighbors: the tile before, the tile, and the edge between them.
    let pairs: Vec<(usize, usize, Option<f32>)> = (0..count)
        .flat_map(|t| {
            let a = (t >= nb).then(|| (t - nb, t, map.edge(&red, t, true)));
            let b = (t % nb > 0).then(|| (t - 1, t, map.edge(&red, t, false)));
            [a, b].into_iter().flatten()
        })
        .collect();

    // Every building blocks its tiles and one around them.
    let mut known = vec![false; count];
    for &(a, b, n) in buildings {
        for a in a - 1..=a + n {
            for b in b - 1..=b + n {
                let (i, j) = (a - origin.0, b - origin.1);
                if (0..na as i32).contains(&i) && (0..nb as i32).contains(&j) {
                    known[i as usize * nb + j as usize] = true;
                }
            }
        }
    }

    let want = wishes(&tiles, &pairs, &known, nb);
    let mut graph = Graph::new(count);
    for &(before, tile, edge) in &pairs {
        // Neighbors are the same unless the line runs between them.
        let cost = edge.map_or(25, |e| (4.0 + SMOOTH * (0.55 - e).max(0.0)) as i32);
        graph.link(before, tile, cost);
    }
    for (tile, want) in want.iter().enumerate() {
        let (i, j) = (tile / nb, tile % nb);
        // The outermost tiles are free unless something says otherwise.
        let rim = i == 0 || j == 0 || i == na - 1 || j == nb - 1;
        let want = want - if rim { 60.0 } else { 0.0 };
        graph.pull(tile, want.round_ties_even() as i32);
    }
    let mut blocked = squares(&graph.cut(), size);
    drop_unlined(&mut blocked, &pairs, size);

    let ground = blocked.iter().zip(&tiles).map(|(blocked, tile)| {
        if tile.seen == 0.0 || (tile.seen < 0.4 && !blocked) {
            Ground::Unknown
        } else if *blocked {
            Ground::Blocked
        } else {
            Ground::Free
        }
    });
    Zone {
        origin,
        size,
        ground: ground.collect(),
    }
}

/// How much every tile looks blocked (above 0) or free (below).
fn wishes(
    tiles: &[Tile],
    pairs: &[(usize, usize, Option<f32>)],
    known: &[bool],
    nb: usize,
) -> Vec<f32> {
    let mut want = vec![0.0; tiles.len()];
    let lined = |least: f32| {
        pairs.iter().filter(move |(before, tile, edge)| {
            edge.is_some_and(|e| e > least) && tiles[*before].flat && tiles[*tile].flat
        })
    };
    // The tint's step in color, learned from the clearest parts of the line.
    let steps: Vec<Color> = lined(0.75)
        .map(|(before, tile, _)| minus(tiles[*tile].color, tiles[*before].color))
        // Inside is redder.
        .map(|s| if s[1] < 0.0 { s.map(|v| -v) } else { s })
        .collect();
    let step = if steps.len() >= 6 {
        middle(&steps)
    } else {
        known.contains(&true).then_some(TINT)
    };
    if let Some(step) = step.filter(|s| s[1].hypot(s[2]) > 1.0) {
        let axis = step.map(|v| v / dot(step, step));
        // Tiles on both sides of the line say which side is redder.
        let mut vote = vec![0.0; tiles.len()];
        for (before, tile, _) in lined(0.6) {
            let d = dot(minus(tiles[*tile].color, tiles[*before].color), axis).clamp(-1.0, 1.0);
            vote[*tile] += d;
            vote[*before] -= d;
        }
        for (want, vote) in want.iter_mut().zip(&vote) {
            *want += 30.0 * vote;
        }
        // These show what blocked and free ground look like around here.
        let all = 0..tiles.len();
        let inside: Vec<usize> = all
            .clone()
            .filter(|&t| vote[t] > 0.4 || (known[t] && tiles[t].flat))
            .collect();
        let outside: Vec<usize> = all.clone().filter(|&t| vote[t] < -0.4).collect();
        if inside.len() >= 3 && outside.len() >= 3 {
            for t in all.filter(|&t| tiles[t].flat) {
                let (blocked, d1) = around(&inside, tiles, t, nb);
                let (free, d0) = around(&outside, tiles, t, nb);
                let color = tiles[t].color;
                let half = [0, 1, 2].map(|c| f32::midpoint(blocked[c], free[c]));
                let v = dot(minus(color, half), axis) * 2.0;
                let off = minus(color, if v > 0.0 { blocked } else { free });
                // What isn't explained by the tint makes it doubtful.
                let along = dot(off, axis);
                let odd = length(minus(off, step.map(|s| along * s))) / length(step);
                want[t] += TONE * v.clamp(-1.0, 1.0) * (-d1.min(d0) / 8.0).exp() * (-odd).exp();
            }
        }
    }
    for (want, known) in want.iter_mut().zip(known) {
        *want += if *known { 400.0 } else { 0.0 };
    }
    want
}

/// The usual color of the six tiles closest to `tile`, and how far they are.
fn around(from: &[usize], tiles: &[Tile], tile: usize, nb: usize) -> (Color, f32) {
    let far = |t: usize| {
        let a = (t / nb) as f32 - (tile / nb) as f32;
        a.hypot((t % nb) as f32 - (tile % nb) as f32)
    };
    let mut near: Vec<(f32, usize)> = from.iter().map(|&t| (far(t), t)).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.truncate(6);
    let colors: Vec<Color> = near.iter().map(|(_, t)| tiles[*t].color).collect();
    let mean = near.iter().map(|(d, _)| d).sum::<f32>() / near.len() as f32;
    (middle(&colors).unwrap_or_default(), mean)
}

/// Only what's covered by whole 3 by 3 squares.
fn squares(blocked: &[bool], (na, nb): (usize, usize)) -> Vec<bool> {
    // Beyond the rim everything counts as blocked.
    let block = |i: usize, j: usize| {
        let rows = i.saturating_sub(1)..(i + 2).min(na);
        rows.flat_map(move |i| (j.saturating_sub(1)..(j + 2).min(nb)).map(move |j| i * nb + j))
    };
    let mut out = vec![false; na * nb];
    for i in 0..na {
        for j in 0..nb {
            if block(i, j).all(|t| blocked[t]) {
                block(i, j).for_each(|t| out[t] = true);
            }
        }
    }
    out
}

/// An area without a line around it isn't a zone, just odd ground.
fn drop_unlined(
    blocked: &mut [bool],
    pairs: &[(usize, usize, Option<f32>)],
    (na, nb): (usize, usize),
) {
    let mut part = vec![0; blocked.len()];
    let mut parts = 0;
    for start in 0..blocked.len() {
        if !blocked[start] || part[start] != 0 {
            continue;
        }
        parts += 1;
        part[start] = parts;
        let mut open = vec![start];
        while let Some(t) = open.pop() {
            let (i, j) = (t / nb, t % nb);
            let next = [
                (i > 0).then(|| t - nb),
                (i + 1 < na).then(|| t + nb),
                (j > 0).then(|| t - 1),
                (j + 1 < nb).then(|| t + 1),
            ];
            for t in next.into_iter().flatten() {
                if blocked[t] && part[t] == 0 {
                    part[t] = parts;
                    open.push(t);
                }
            }
        }
    }
    let mut rim = vec![(0, 0); parts + 1];
    for (before, tile, edge) in pairs {
        if let Some(edge) = edge.filter(|_| part[*before] != part[*tile]) {
            for p in [part[*before], part[*tile]] {
                rim[p].0 += 1;
                rim[p].1 += i32::from(edge > 0.5);
            }
        }
    }
    for (blocked, part) in blocked.iter_mut().zip(part) {
        let (all, lined) = rim[part];
        if all > 0 && (lined as f32) < 0.35 * all as f32 {
            *blocked = false;
        }
    }
}
