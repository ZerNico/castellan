/// Where the map's tiles are on screen. Tile (a, b)'s top corner is at
/// `x + (a - b) * tile / 2`, `y + (a + b) * tile * RATIO / 2`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub x: f64,
    pub y: f64,
    /// A tile's width in pixels.
    pub tile: f64,
}

impl Grid {
    /// How high a tile is for its width.
    pub const RATIO: f64 = 0.75;

    /// The pixel at a place on the map, given in tiles.
    pub fn screen(&self, a: f64, b: f64) -> (f64, f64) {
        let half = self.tile / 2.0;
        (
            self.x + (a - b) * half,
            self.y + (a + b) * half * Self::RATIO,
        )
    }

    /// The place on the map at a pixel, in tiles.
    pub fn tile(&self, x: f64, y: f64) -> (f64, f64) {
        let u = (x - self.x) * 2.0 / self.tile;
        let v = (y - self.y) * 2.0 / (self.tile * Self::RATIO);
        (f64::midpoint(v, u), f64::midpoint(v, -u))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_and_back() {
        let grid = Grid {
            x: 640.0,
            y: 40.0,
            tile: 21.5,
        };
        let (x, y) = grid.screen(12.25, 30.5);
        let (a, b) = grid.tile(x, y);
        assert!((a - 12.25).abs() < 1e-9 && (b - 30.5).abs() < 1e-9);
    }
}
