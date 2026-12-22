//! The walking grid: half tiles, because troops fit between buildings.
//!
//! Paths come from fields that grow backwards from the target until they reach
//! the troop. Troops with the same target share a field, and it only grows when
//! one asks from further away.

use crate::tuning::{BORDER, DIAGONAL_GAPS, JUMP_WEIGHT, MAP, TARGET_WALL_TILES};

const CELL: f32 = 0.5;
/// Cells per side, with a blocked rim so that neighbors need no bounds checks.
const N: usize = ((MAP + 2.0 * BORDER) / CELL) as usize + 2;
const CELLS: usize = N * N;
/// Path cost of one straight step.
const STEP: u32 = 10;
const DIAGONAL: u32 = 14;
/// The rules count 100 for a tile, the fields 20.
const PER_TILE: f32 = STEP as f32 / CELL;
const SCALE: f32 = PER_TILE / 100.0;
const KEEP: usize = 48;
const NONE: u32 = u32::MAX;
/// Length of the ring of open cells, a power of two over any wall cost.
const RING: usize = 4096;
/// More than any single step costs.
const MAX_STEP: usize = 1024;

pub(crate) type P = [f32; 2];

pub(crate) fn dist(a: P, b: P) -> f32 {
    dist2(a, b).sqrt()
}

pub(crate) fn dist2(a: P, b: P) -> f32 {
    let (x, y) = (a[0] - b[0], a[1] - b[1]);
    x * x + y * y
}

/// A square by its center and half its side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Square {
    pub center: P,
    pub half: f32,
}

impl Square {
    /// Distance from a point to its edge, 0 inside.
    pub fn dist(&self, p: P) -> f32 {
        dist(p, self.nearest(p))
    }

    pub fn nearest(&self, p: P) -> P {
        let clamp = |i: usize| p[i].clamp(self.center[i] - self.half, self.center[i] + self.half);
        [clamp(0), clamp(1)]
    }
}

fn cell_of(p: P) -> usize {
    line_of(p[1]) * N + line_of(p[0])
}

/// Row or column of a coordinate, inside the rim.
fn line_of(v: f32) -> usize {
    ((v + BORDER) / CELL).max(0.0).min((N - 3) as f32) as usize + 1
}

fn center_of(cell: usize) -> P {
    let at = |i: usize| (i as f32 - 0.5) * CELL - BORDER;
    [at(cell % N), at(cell / N)]
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Cell {
    Free,
    Building,
    /// Index of the wall's building.
    Wall(u16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Goal {
    Building(u16),
    Spot(u16),
}

/// Who walks: how far they reach, and what walls cost them in parts of 256.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Walker {
    reach: u32,
    weight: u32,
}

impl Walker {
    pub fn new(range: f32, weight: f32) -> Self {
        Self {
            reach: (range * 100.0) as u32,
            weight: weight as u32,
        }
    }

    fn jumps(self) -> bool {
        self.weight <= JUMP_WEIGHT as u32
    }
}

struct Field {
    goal: Goal,
    walker: Walker,
    target: Square,
    range: f32,
    cost: Vec<u32>,
    /// Open cells by cost, in a ring. Costs up to `reached` are final.
    /// Each slot is a list: its first entry, and per entry cell and next one.
    slots: Vec<u32>,
    entries: Vec<(u16, u32)>,
    waiting: usize,
    reached: u32,
    highest: u32,
    used: u64,
}

impl Field {
    fn add(&mut self, cell: usize, cost: u32) {
        self.cost[cell] = cost;
        let slot = cost as usize & (RING - 1);
        self.entries.push((cell as u16, self.slots[slot]));
        self.slots[slot] = self.entries.len() as u32 - 1;
        self.waiting += 1;
        self.highest = self.highest.max(cost);
    }
}

pub(crate) struct Path {
    /// Spots to walk to, the next one last.
    pub points: Vec<P>,
    /// Tiles to walk.
    pub length: f32,
    /// How many walls to get through.
    pub walls: usize,
    /// The first wall in the way.
    pub wall: Option<u16>,
}

impl Path {
    /// What it counts when units compare targets.
    pub fn tiles(&self) -> f32 {
        self.length + self.walls as f32 * TARGET_WALL_TILES
    }
}

pub(crate) struct Map {
    cells: Vec<Cell>,
    /// Jump spells over each cell.
    jump: Vec<u8>,
    /// What walls cost by their building's index.
    prices: Vec<u32>,
    fields: Vec<Field>,
    clock: u64,
}

impl Map {
    pub fn new() -> Self {
        let rim = |c: usize| [c % N, c / N].iter().any(|v| [0, N - 1].contains(v));
        let cells = (0..CELLS).map(|c| if rim(c) { Cell::Building } else { Cell::Free });
        Self {
            cells: cells.collect(),
            jump: vec![0; CELLS],
            prices: Vec::new(),
            fields: Vec::new(),
            clock: 0,
        }
    }

    fn covered(square: Square) -> impl Iterator<Item = usize> {
        let at = |v: f32| ((v + BORDER) / CELL).round() as usize + 1;
        let [x, y] = square.center;
        let h = square.half;
        let (x0, x1, y0, y1) = (at(x - h), at(x + h), at(y - h), at(y + h));
        (y0..y1).flat_map(move |y| (x0..x1).map(move |x| y * N + x))
    }

    pub fn block(&mut self, square: Square, wall: Option<u16>) {
        for cell in Self::covered(square) {
            self.cells[cell] = wall.map_or(Cell::Building, Cell::Wall);
        }
    }

    pub fn clear(&mut self, square: Square) {
        for cell in Self::covered(square) {
            self.cells[cell] = Cell::Free;
        }
        self.repair(square, true);
    }

    /// Changes what a wall costs.
    pub fn set_wall(&mut self, id: usize, square: Square, cost: f32) {
        if self.prices.len() <= id {
            self.prices.resize(id + 1, 0);
        }
        let cost = (cost * SCALE) as u32;
        let before = std::mem::replace(&mut self.prices[id], cost);
        self.repair(square, cost < before);
    }

    /// Fields get repaired after something changed: the cells around are done
    /// again, and what gets cheaper spreads from there. If something got more
    /// expensive, fields that know it start over.
    fn repair(&mut self, square: Square, cheaper: bool) {
        if self.fields.is_empty() {
            return;
        }
        let mut near: Vec<usize> = Vec::with_capacity(64);
        for cell in Self::covered(square) {
            near.push(cell);
            near.extend(SIDES.map(|s| cell.wrapping_add(s)));
        }
        near.sort_unstable();
        near.dedup();
        let free = |c: usize| self.cells[c] == Cell::Free;
        self.fields.retain_mut(|f| {
            let known = near.iter().map(|&c| f.cost[c]).filter(|&c| c < u32::MAX);
            let Some(low) = known.min() else { return true };
            let seeds =
                Self::covered(square).any(|c| free(c) && f.target.dist(center_of(c)) <= f.range);
            if !cheaper || seeds || (f.highest - low) as usize + MAX_STEP >= RING {
                return false;
            }
            for &c in &near {
                if f.cost[c] < u32::MAX {
                    f.add(c, f.cost[c]);
                }
            }
            f.reached = f.reached.min(low);
            true
        });
    }

    pub fn set_jump(&mut self, center: P, radius: f32, on: bool) {
        for (cell, count) in self.jump.iter_mut().enumerate() {
            if dist(center_of(cell), center) <= radius {
                *count = if on {
                    *count + 1
                } else {
                    count.saturating_sub(1)
                };
            }
        }
        self.fields.clear();
    }

    pub fn spot(&self, p: P) -> Goal {
        Goal::Spot(cell_of(p) as u16)
    }

    pub fn can_jump(&self, p: P) -> bool {
        self.jump[cell_of(p)] > 0
    }

    /// Nothing in the way of a straight walk, not even a wall.
    pub fn clear_line(&self, from: P, to: P) -> bool {
        let steps = (dist(from, to) / (CELL * 0.6)).ceil() as usize;
        let start = cell_of(from);
        (0..=steps).all(|i| {
            let t = i as f32 / steps.max(1) as f32;
            let c = cell_of([
                from[0] + (to[0] - from[0]) * t,
                from[1] + (to[1] - from[1]) * t,
            ]);
            c == start || self.cells[c] == Cell::Free
        })
    }

    /// The cheapest way to a spot within `range` of `target`. Gives up when it
    /// can't be better than `limit` as a choice of target, see [`Path::tiles`].
    pub fn path(
        &mut self,
        from: P,
        goal: Goal,
        target: Square,
        range: f32,
        walker: Walker,
        limit: f32,
    ) -> Option<Path> {
        self.clock += 1;
        let clock = self.clock;
        let found = self
            .fields
            .iter()
            .position(|f| f.goal == goal && f.walker == walker);
        let i = found.unwrap_or_else(|| {
            let field = self.field(goal, target, range, walker);
            if self.fields.len() < KEEP {
                self.fields.push(field);
                return self.fields.len() - 1;
            }
            let oldest = (0..KEEP).min_by_key(|&i| self.fields[i].used).unwrap_or(0);
            self.fields[oldest] = field;
            oldest
        });
        let start = self.standing(from);
        let Self {
            cells,
            jump,
            prices,
            fields,
            ..
        } = self;
        let field = &mut fields[i];
        field.used = clock;
        // What it costs to go from one cell to the next, besides the step.
        let wall_price = |from: usize, to: usize| match cells[to] {
            // Under a jump spell a wall is like one more tile.
            Cell::Wall(_) if jump[to] > 0 => STEP,
            Cell::Wall(id) if cells[from] != cells[to] => {
                prices[usize::from(id)] * walker.weight / 256
            }
            _ => 0,
        };
        // The most a way that counts `limit` tiles can cost: all of them walked,
        // or as many walls as fit.
        let most = if limit.is_finite() {
            let walls = (limit / TARGET_WALL_TILES).floor().max(0.0);
            (limit.max(0.0) * PER_TILE + walls * MAX_STEP as f32) as u32
        } else {
            u32::MAX
        };
        while field.cost[start] > field.reached {
            let slot = field.reached as usize & (RING - 1);
            let first = field.slots[slot];
            if first == NONE {
                if field.waiting == 0 {
                    // Nothing left to improve, so all known costs are final.
                    field.reached = field.highest;
                    if field.cost[start] == u32::MAX {
                        return None;
                    }
                    break;
                }
                if field.reached >= most {
                    return None;
                }
                field.reached += 1;
                continue;
            }
            let (cell, next) = field.entries[first as usize];
            field.slots[slot] = next;
            field.waiting -= 1;
            let cell = cell as usize;
            if field.cost[cell] != field.reached {
                continue;
            }
            let here = field.reached;
            steps(cells, cell, |next, step| {
                // Most neighbors are done already, so look at that first.
                if here + step < field.cost[next] {
                    let cost = here + step + wall_price(next, cell);
                    if cost < field.cost[next] {
                        field.add(next, cost);
                    }
                }
            });
        }
        // Walk down the field.
        let mut points = Vec::new();
        let (mut length, mut walls, mut wall, mut at) = (0, 0, None, start);
        while field.cost[at] > 0 && points.len() < CELLS {
            let mut best = (u32::MAX, at, 0);
            steps(cells, at, |next, step| {
                if field.cost[next] <= field.reached {
                    let cost = field.cost[next] + step + wall_price(at, next);
                    best = best.min((cost, next, step));
                }
            });
            let (_, next, step) = best;
            if next == at || field.cost[next] >= field.cost[at] {
                break;
            }
            if let Cell::Wall(id) = cells[next]
                && cells[at] != cells[next]
                && jump[next] == 0
                && !walker.jumps()
            {
                walls += 1;
                wall = wall.or(Some(id));
            }
            length += step;
            at = next;
            points.push(center_of(at));
        }
        points.reverse();
        Some(Path {
            points,
            length: length as f32 / PER_TILE,
            walls,
            wall,
        })
    }

    /// The cell a troop is in, or the nearest free one if that's in a building.
    fn standing(&self, p: P) -> usize {
        let cell = cell_of(p);
        if self.cells[cell] != Cell::Building {
            return cell;
        }
        let (x, y) = (cell % N, cell / N);
        let near = |v: usize| v.saturating_sub(5).max(1)..(v + 6).min(N - 1);
        let cells = near(y).flat_map(|y| near(x).map(move |x| y * N + x));
        let free = cells.filter(|&c| self.cells[c] == Cell::Free);
        free.min_by(|&a, &b| dist2(center_of(a), p).total_cmp(&dist2(center_of(b), p)))
            .unwrap_or(cell)
    }

    fn field(&self, goal: Goal, target: Square, range: f32, walker: Walker) -> Field {
        let mut field = Field {
            goal,
            walker,
            target,
            range: range.max(CELL * 0.8),
            cost: vec![u32::MAX; CELLS],
            slots: vec![NONE; RING],
            entries: Vec::with_capacity(4096),
            waiting: 0,
            reached: 0,
            highest: 0,
            used: 0,
        };
        let reach = Square {
            center: target.center,
            half: target.half + range.max(CELL) + CELL,
        };
        let ([x, y], h) = (reach.center, reach.half);
        for cy in line_of(y - h)..=line_of(y + h) {
            for cx in line_of(x - h)..=line_of(x + h) {
                let c = cy * N + cx;
                // A melee troop stands right at the edge.
                if self.cells[c] == Cell::Free && target.dist(center_of(c)) <= range.max(CELL * 0.8)
                {
                    field.add(c, 0);
                }
            }
        }
        field
    }
}

const LEFT: usize = usize::MAX;
const UP: usize = 0usize.wrapping_sub(N);
const SIDES: [usize; 8] = [LEFT, 1, UP, N, UP.wrapping_add(LEFT), UP + 1, N - 1, N + 1];

/// Calls `go` with the neighbors one can walk to. Buildings block.
fn steps(cells: &[Cell], cell: usize, mut go: impl FnMut(usize, u32)) {
    let mut free = [false; 4];
    for (n, side) in SIDES[..4].iter().enumerate() {
        let next = cell.wrapping_add(*side);
        free[n] = cells[next] == Cell::Free;
        if cells[next] != Cell::Building {
            go(next, STEP);
        }
    }
    let [left, right, up, down] = free;
    for (open, side) in [up && left, up && right, down && left, down && right]
        .into_iter()
        .zip(&SIDES[4..])
    {
        let next = cell.wrapping_add(*side);
        if (open || DIAGONAL_GAPS) && cells[next] != Cell::Building {
            go(next, DIAGONAL);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tuning::{WALL_BASE, WALL_HEALTH, WALL_WEIGHT};

    const TARGET: Square = Square {
        center: [20.0, 20.0],
        half: 1.0,
    };
    const GOAL: Goal = Goal::Building(0);

    fn wall(map: &mut Map, id: u16, x: i32, y: i32) {
        let square = Square {
            center: [x as f32 + 0.5, y as f32 + 0.5],
            half: 0.5,
        };
        map.block(square, Some(id));
        map.set_wall(id.into(), square, WALL_BASE + WALL_HEALTH);
    }

    /// Walls around the target from `from` to `to`, maybe with a gap.
    fn ring(from: i32, to: i32, gap: Option<[i32; 2]>) -> Map {
        let mut map = Map::new();
        map.block(TARGET, None);
        let mut id = 0;
        for x in from..=to {
            for y in from..=to {
                let edge = [x, y].iter().any(|&v| v == from || v == to);
                if edge && Some([x, y]) != gap {
                    wall(&mut map, id, x, y);
                    id += 1;
                }
            }
        }
        map
    }

    fn go(map: &mut Map, from: P, weight: f32) -> Path {
        map.path(
            from,
            GOAL,
            TARGET,
            0.4,
            Walker::new(0.4, weight),
            f32::INFINITY,
        )
        .unwrap()
    }

    #[test]
    fn walks_around_walls_or_through() {
        let from = [10.0, 20.0];
        let mut open = Map::new();
        open.block(TARGET, None);
        let path = go(&mut open, from, WALL_WEIGHT);
        assert!(
            path.wall.is_none() && (path.length - 9.0).abs() < 0.6,
            "{}",
            path.length
        );
        let through = |gap, weight| go(&mut ring(16, 24, gap), from, weight).wall.is_some();
        assert!(through(None, WALL_WEIGHT));
        // About 6 tiles further.
        assert!(!through(Some([20, 16]), WALL_WEIGHT));
        // Wall Breakers and Yaks care less about walls.
        assert!(through(Some([20, 16]), 32.0));
    }

    /// Players measured 15 to 16 tiles for one wall, recordings 15.3 to 17.7.
    #[test]
    fn one_wall_is_worth_a_long_detour() {
        // A long wall between troop and target, open at one end.
        let detour = |half: i32| {
            let mut map = Map::new();
            map.block(TARGET, None);
            for y in -3..47 {
                if y < 20 + half {
                    wall(&mut map, (y + 3) as u16, 16, y);
                }
            }
            let path = go(&mut map, [13.0, 20.0], WALL_WEIGHT);
            (path.wall.is_some(), path.length)
        };
        let last = (1..26).map(detour).take_while(|d| !d.0).last().unwrap();
        // Straight it's 6 tiles.
        let extra = last.1 - 6.0;
        assert!((14.5..18.0).contains(&extra), "{extra}");
    }

    #[test]
    fn archers_shoot_over_walls() {
        let walker = Walker::new(3.6, WALL_WEIGHT);
        let path = ring(16, 24, None).path([10.0, 20.0], GOAL, TARGET, 3.6, walker, f32::INFINITY);
        assert!(path.unwrap().wall.is_none());
    }

    #[test]
    fn troops_fit_between_buildings() {
        let mut map = Map::new();
        // Two 3x3 buildings side by side, 2x2 solid each.
        map.block(
            Square {
                center: [10.5, 10.5],
                half: 1.0,
            },
            None,
        );
        map.block(
            Square {
                center: [13.5, 10.5],
                half: 1.0,
            },
            None,
        );
        assert!(map.clear_line([12.0, 5.0], [12.0, 15.0]));
        assert!(!map.clear_line([10.5, 5.0], [10.5, 15.0]));
    }

    #[test]
    fn breaking_a_wall_updates_paths() {
        let mut map = ring(16, 24, None);
        assert!(go(&mut map, [10.0, 20.0], WALL_WEIGHT).wall.is_some());
        map.clear(Square {
            center: [16.5, 20.5],
            half: 0.5,
        });
        assert!(go(&mut map, [10.0, 20.0], WALL_WEIGHT).wall.is_none());
    }

    #[test]
    fn repaired_fields_equal_new_ones() {
        let mut rng = 7u32;
        let mut random = |n: u32| {
            rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (rng >> 16) % n
        };
        for _ in 0..30 {
            let mut map = Map::new();
            map.block(TARGET, None);
            let mut walls = Vec::new();
            for id in 0..250u16 {
                let (x, y) = (random(44) as i32, random(44) as i32);
                let square = Square {
                    center: [x as f32 + 0.5, y as f32 + 0.5],
                    half: 0.5,
                };
                if TARGET.dist(square.center) > 1.5
                    && !walls.iter().any(|w: &(u16, Square)| w.1 == square)
                {
                    if id % 3 == 0 {
                        map.block(square, None);
                    } else {
                        wall(&mut map, id, x, y);
                    }
                    walls.push((id, square));
                }
            }
            for _ in 0..40 {
                let from = [random(44) as f32 + 0.3, random(44) as f32 + 0.3];
                let walker = Walker::new(0.4, 60.0);
                let start = map.standing(from);
                let cost = |m: &mut Map| {
                    let found = m
                        .path(from, GOAL, TARGET, 0.4, walker, f32::INFINITY)
                        .is_some();
                    found.then(|| m.fields[0].cost[start])
                };
                let repaired = cost(&mut map);
                let kept = std::mem::take(&mut map.fields);
                assert_eq!(repaired, cost(&mut map));
                map.fields = kept;
                let at = random(walls.len() as u32) as usize;
                let (id, square) = walls[at];
                if id % 3 != 0 && random(2) == 0 {
                    map.set_wall(id.into(), square, random(4000) as f32);
                } else {
                    map.clear(square);
                    walls.swap_remove(at);
                }
            }
        }
    }
}
