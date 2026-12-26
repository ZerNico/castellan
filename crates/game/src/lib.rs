//! What the other crates share: frames, the tile grid, and later the game's own data.

use std::fmt;

mod base;
mod grid;
mod layout;

pub use base::Building;
pub use grid::Grid;
pub use layout::Layout;

/// What the game's tables put before the names of everything in the Builder Base.
pub const BUILDER: &str = "BB ";
/// The heroes there. Only one of them fights at a time.
pub const BUILDER_HEROES: [&str; 2] = ["BB Battle Machine", "BB Battle Copter"];

/// A picture of the screen, 3 bytes per pixel: red, green, blue.
#[derive(Clone)]
pub struct Frame {
    pub width: usize,
    pub height: usize,
    /// See `Layout`. 0 until it's known.
    pub inset: usize,
    /// See `Layout`.
    pub moved: (i32, i32),
    pub pixels: Vec<u8>,
}

/// Without its pixels, there are too many.
impl fmt::Debug for Frame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Frame({} x {})", self.width, self.height)
    }
}

impl Frame {
    /// # Panics
    /// If there aren't 3 bytes for every pixel.
    pub fn new(width: usize, height: usize, pixels: Vec<u8>) -> Self {
        assert_eq!(pixels.len(), width * height * 3, "{width} by {height} RGB");
        Self {
            width,
            height,
            inset: 0,
            moved: (0, 0),
            pixels,
        }
    }

    pub fn with_inset(self, inset: usize) -> Self {
        Self { inset, ..self }
    }

    pub fn with_moved(self, moved: (i32, i32)) -> Self {
        Self { moved, ..self }
    }

    pub fn layout(&self) -> Layout {
        Layout {
            width: self.width,
            height: self.height,
            inset: self.inset,
            moved: self.moved,
        }
    }

    /// Black outside of the picture.
    pub fn pixel(&self, x: usize, y: usize) -> [u8; 3] {
        if x >= self.width || y >= self.height {
            return [0; 3];
        }
        let at = (y * self.width + x) * 3;
        [0, 1, 2].map(|i| self.pixels[at + i])
    }
}
