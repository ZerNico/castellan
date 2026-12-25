//! Where units are in a battle, told by what moves, and which buildings still
//! stand. Works for every unit there is, because it doesn't know any.

use coc_game::{Building, Frame, Grid};

/// How different a color has to be to have moved, from 0 to 255.
const MOVED: u8 = 30;
/// What moved this much before the battle doesn't count: shiny walls, water.
const RESTLESS: u8 = 24;
/// How far around that nothing counts either, in screen heights.
const AROUND: f64 = 0.006;
/// The part of a circle that has to move to be a group of units.
const GROUP: f32 = 0.02;
/// How much of a building has to look like before, and which part of it counts: without so many
/// tiles at each side. A defense that turns keeps its base, but there's nothing left in rubble.
const STANDS: f64 = 0.25;
/// The same for what's above its ground.
const ABOVE: f64 = 0.13;
/// See `STANDS`.
const RIM: f64 = 0.8;

/// Heavy hits shake the camera, by this much of the screen's height at most.
const SHAKES: f64 = 0.007;

/// The base before the first unit was placed.
pub struct Before {
    frame: Frame,
    /// Where movement doesn't tell anything.
    ignored: Vec<bool>,
}

impl Before {
    /// `frames` are a short time apart, at least three. `hud` marks pixels that
    /// aren't the map.
    pub fn new(frames: Vec<Frame>, hud: &[bool]) -> Option<Self> {
        let (w, h) = frames.first().map(|f| (f.width, f.height))?;
        let mut restless = vec![false; w * h];
        for three in frames.windows(3) {
            let moved = moved(&three[0], &three[1], &three[2])?;
            for (all, one) in restless.iter_mut().zip(moved) {
                *all |= one > RESTLESS;
            }
        }
        let reach = (AROUND * h as f64).ceil() as usize;
        let mut ignored = grown(&restless, w, h, reach);
        for (ignored, hud) in ignored.iter_mut().zip(hud) {
            *ignored |= hud;
        }
        let frame = frames.into_iter().last()?;
        Some(Self { frame, ignored })
    }

    /// Undoes the camera's shaking, so the frame lines up with the one before
    /// the battle.
    pub fn steady(&self, frame: &Frame) -> Frame {
        let (w, h) = (self.frame.width as i32, self.frame.height as i32);
        if (frame.width as i32, frame.height as i32) != (w, h) {
            return frame.clone();
        }
        let reach = (SHAKES * f64::from(h)).ceil() as i32;
        // A place every few pixels is enough, without the HUD, which stays.
        let places: Vec<(i32, i32)> = (reach..h - reach)
            .step_by(11)
            .flat_map(|y| (reach..w - reach).step_by(13).map(move |x| (x, y)))
            .filter(|(x, y)| !self.ignored[(y * w + x) as usize])
            .collect();
        let differ = |dx: i32, dy: i32| {
            let one = |(x, y): &(i32, i32)| {
                let a = self.frame.pixels[(y * w + x) as usize * 3 + 1];
                let b = frame.pixels[((y + dy) * w + x + dx) as usize * 3 + 1];
                // Units and rubble shouldn't count more than others.
                u32::from(a.abs_diff(b)).min(40)
            };
            places.iter().map(one).sum::<u32>()
        };
        let shifts = (-reach..=reach).flat_map(|dx| (-reach..=reach).map(move |dy| (dx, dy)));
        let (dx, dy) = shifts
            .min_by_key(|(dx, dy)| (differ(*dx, *dy), dx.abs() + dy.abs()))
            .unwrap_or_default();
        if (dx, dy) == (0, 0) {
            return frame.clone();
        }
        let mut pixels = Vec::with_capacity(frame.pixels.len());
        for y in 0..h {
            let from = (y + dy).clamp(0, h - 1);
            for x in 0..w {
                let at = (from * w + (x + dx).clamp(0, w - 1)) as usize * 3;
                pixels.extend_from_slice(&frame.pixels[at..at + 3]);
            }
        }
        Frame::new(frame.width, frame.height, pixels)
    }

    /// What moves in the middle one of three frames, a quarter of a second or
    /// so apart.
    ///
    /// What moves on `still` buildings doesn't count, like a turning cannon.
    pub fn motion(&self, frames: [&Frame; 3], grid: &Grid, still: &[Building]) -> Option<Motion> {
        let (w, h) = (self.frame.width, self.frame.height);
        if (frames[0].width, frames[0].height) != (w, h) {
            return None;
        }
        let mut moved = moved(frames[0], frames[1], frames[2])?;
        for building in still {
            let size = f64::from(building.size);
            let (a, b) = (f64::from(building.a), f64::from(building.b));
            let (x, y) = grid.screen(a + size / 2.0, b + size / 2.0);
            // Its tiles, and as much above them, because it's tall.
            let (wide, high) = (
                size * grid.tile * 0.45,
                size * grid.tile * Grid::RATIO * 0.45,
            );
            let within = |v: f64, end: usize| v.clamp(0.0, end as f64) as usize;
            for y in within(y - 2.0 * high, h)..within(y + high, h) {
                moved[y * w..][within(x - wide, w)..within(x + wide, w)].fill(0);
            }
        }
        // Sums of everything above and to the left, so any area is quick to count.
        let mut sums = vec![0u32; (w + 1) * (h + 1)];
        for y in 0..h {
            let mut row = 0;
            for x in 0..w {
                let at = y * w + x;
                row += u32::from(moved[at] > MOVED && !self.ignored[at]);
                sums[(y + 1) * (w + 1) + x + 1] = sums[y * (w + 1) + x + 1] + row;
            }
        }
        Some(Motion { w, h, sums })
    }

    /// Whether a building looks like before the battle.
    pub fn stands(&self, now: &Frame, grid: &Grid, building: &Building) -> bool {
        let half = f64::from(building.size) / 2.0;
        let middle = (f64::from(building.a) + half, f64::from(building.b) + half);
        let (x, y) = grid.screen(middle.0, middle.1);
        let part = half - RIM.min(half / 2.0);
        let (wide, high) = (part * grid.tile, part * grid.tile * Grid::RATIO);
        let on_ground = |px: f64, py: f64| {
            let (a, b) = grid.tile(px, py);
            (a - middle.0).abs().max((b - middle.1).abs()) <= part
        };
        let low = self.same(now, (x - wide, y - high), (x + wide, y + high), on_ground);
        // Rubble with the building's colors is flat.
        let (wide, high) = (0.55 * half * grid.tile, 1.1 * half * grid.tile);
        low >= STANDS && self.same(now, (x - wide, y - high), (x + wide, y), |_, _| true) >= ABOVE
    }

    /// Which part of the pixels between two corners looks like before.
    fn same(
        &self,
        now: &Frame,
        from: (f64, f64),
        to: (f64, f64),
        counts: impl Fn(f64, f64) -> bool,
    ) -> f64 {
        let (w, h) = (self.frame.width as i32, self.frame.height as i32);
        let (mut same, mut all) = (0, 0);
        for y in (from.1 as i32).max(0)..(to.1 as i32).min(h) {
            for x in (from.0 as i32).max(0)..(to.0 as i32).min(w) {
                if !counts(f64::from(x), f64::from(y)) {
                    continue;
                }
                let at = (y * w + x) as usize * 3;
                let mut colors = self.frame.pixels[at..at + 3]
                    .iter()
                    .zip(&now.pixels[at..at + 3]);
                same += u32::from(colors.all(|(a, b)| a.abs_diff(*b) < MOVED));
                all += 1;
            }
        }
        f64::from(same) / f64::from(all.max(1))
    }
}

pub struct Motion {
    w: usize,
    h: usize,
    sums: Vec<u32>,
}

impl Motion {
    /// Up to `most` groups of units, the largest first, as places in pixels.
    /// Each one is within `radius`, and they don't overlap.
    pub fn groups(&self, radius: f64, most: usize) -> Vec<(f64, f64)> {
        // Tiles are flatter than wide, and so is a circle on the ground.
        let (rx, ry) = (radius, radius * Grid::RATIO);
        let step = (radius / 6.0).max(1.0) as usize;
        let mut spots: Vec<(f32, f64, f64)> = Vec::new();
        for y in (0..self.h).step_by(step) {
            for x in (0..self.w).step_by(step) {
                let (x, y) = (x as f64, y as f64);
                // The middle counts twice, so it's centered on the units.
                let share = self.share(x, y, rx, ry) + self.share(x, y, rx / 2.0, ry / 2.0) / 4.0;
                if share > GROUP {
                    spots.push((share, x, y));
                }
            }
        }
        spots.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut out: Vec<(f64, f64)> = Vec::new();
        for (_, x, y) in spots {
            let apart = |&(ox, oy): &(f64, f64)| ((x - ox) / rx).hypot((y - oy) / ry) > 2.0;
            if out.len() < most && out.iter().all(apart) {
                out.push((x, y));
            }
        }
        out
    }

    /// The part of an area around a place that moves.
    fn share(&self, x: f64, y: f64, rx: f64, ry: f64) -> f32 {
        let within = |v: f64, end: usize| v.round().clamp(0.0, end as f64) as usize;
        let (left, right) = (within(x - rx, self.w), within(x + rx, self.w));
        let (top, bottom) = (within(y - ry, self.h), within(y + ry, self.h));
        let sum = |x: usize, y: usize| self.sums[y * (self.w + 1) + x];
        let count = sum(right, bottom) + sum(left, top) - sum(left, bottom) - sum(right, top);
        count as f32 / (4.0 * rx * ry) as f32
    }
}

/// How much each pixel differs from both the frame before and the one after.
fn moved(before: &Frame, now: &Frame, after: &Frame) -> Option<Vec<u8>> {
    if before.pixels.len() != now.pixels.len() || after.pixels.len() != now.pixels.len() {
        return None;
    }
    let differ = |a: &[u8], b: &[u8]| {
        let pairs = a.iter().zip(b);
        pairs.map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0)
    };
    let pixels = now.pixels.chunks_exact(3);
    let others = before
        .pixels
        .chunks_exact(3)
        .zip(after.pixels.chunks_exact(3));
    let each = pixels.zip(others);
    Some(
        each.map(|(n, (b, a))| differ(n, b).min(differ(n, a)))
            .collect(),
    )
}

/// Marks everything within `reach` of what's marked.
fn grown(marked: &[bool], w: usize, h: usize, reach: usize) -> Vec<bool> {
    let mut wide = vec![false; w * h];
    for y in 0..h {
        for x in 0..w {
            if marked[y * w + x] {
                let row = &mut wide[y * w..(y + 1) * w];
                row[x.saturating_sub(reach)..(x + reach + 1).min(w)].fill(true);
            }
        }
    }
    let mut out = wide.clone();
    for y in 0..h {
        for near in y.saturating_sub(reach)..(y + reach + 1).min(h) {
            for x in 0..w {
                out[y * w + x] |= wide[near * w + x];
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A gray field with white squares of 20 pixels.
    fn field(squares: &[(usize, usize)]) -> Frame {
        let mut frame = Frame::new(400, 300, vec![100; 400 * 300 * 3]);
        for (left, top) in squares {
            for y in *top..top + 20 {
                let at = (y * 400 + left) * 3;
                frame.pixels[at..at + 60].fill(255);
            }
        }
        frame
    }

    #[test]
    fn a_shaking_camera_isnt_movement() {
        // Something to line up everywhere, moved by a few pixels.
        let ground = |dx: usize, dy: usize| {
            let pixel = |i: usize| {
                let (x, y) = (i % 400 + dx, i / 400 + dy);
                [((x / 5 * 37 + y / 4 * 91) % 200) as u8; 3]
            };
            Frame::new(400, 300, (0..400 * 300).flat_map(pixel).collect())
        };
        let calm = ground(10, 10);
        let before = Before::new(vec![calm.clone(); 3], &vec![false; 400 * 300]).unwrap();
        let steady = before.steady(&ground(12, 9));
        // The edges can't be known.
        let inside =
            |frame: &Frame| frame.pixels[(150 * 400 + 20) * 3..(150 * 400 + 380) * 3].to_vec();
        assert_eq!(inside(&steady), inside(&calm));
        assert!(before.steady(&calm).pixels == calm.pixels);
    }

    #[test]
    fn finds_what_moves_now_but_didnt_before() {
        // The one at the bottom right moves all the time.
        let calm = [300, 330, 300].map(|x| field(&[(x, 250)]));
        let before = Before::new(calm.to_vec(), &vec![false; 400 * 300]).unwrap();
        let grid = Grid {
            x: 0.0,
            y: 0.0,
            tile: 10.0,
        };
        let steps = [(60, 300), (85, 330), (110, 300)];
        let battle = steps.map(|(x, other)| field(&[(x, 80), (x, 105), (other, 250), (200, 20)]));
        let motion = before
            .motion([&battle[0], &battle[1], &battle[2]], &grid, &[])
            .unwrap();
        let groups = motion.groups(40.0, 3);
        assert_eq!(groups.len(), 1, "{groups:?}");
        let (x, y) = groups[0];
        assert!(
            (x - 95.0).abs() < 12.0 && (y - 102.0).abs() < 12.0,
            "{x} {y}"
        );
    }

    #[test]
    fn a_turned_defense_stands_but_rubble_doesnt() {
        let grid = Grid {
            x: 200.0,
            y: 100.0,
            tile: 20.0,
        };
        let cannon = Building {
            name: "Cannon".into(),
            a: 2,
            b: 2,
            size: 3,
        };
        // The building's middle is at 200, 152. This paints a box around it.
        let painted = |boxes: &[(usize, usize, u8)]| {
            let mut frame = Frame::new(400, 300, vec![100; 400 * 300 * 3]);
            for (wide, high, color) in boxes {
                for y in 152 - high..152 + high {
                    let at = (y * 400 + 200 - wide) * 3;
                    frame.pixels[at..at + wide * 6].fill(*color);
                }
            }
            frame
        };
        let calm = painted(&[(30, 22, 200), (6, 4, 20)]);
        let before = Before::new(vec![calm.clone(); 3], &vec![false; 400 * 300]).unwrap();
        let stands = |frame: &Frame| before.stands(frame, &grid, &cannon);
        assert!(stands(&calm));
        assert!(stands(&painted(&[(30, 22, 200), (4, 6, 20)])));
        assert!(!stands(&painted(&[(10, 6, 60)])));
    }
}
