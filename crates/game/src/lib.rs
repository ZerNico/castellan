//! What the other crates share: frames, the tile grid, and later the game's own data.

mod base;
mod grid;

pub use base::Building;
pub use grid::Grid;

/// A picture of the screen, 3 bytes per pixel: red, green, blue.
#[derive(Clone)]
pub struct Frame {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
}

impl Frame {
    /// # Panics
    /// If there aren't 3 bytes for every pixel.
    pub fn new(width: usize, height: usize, pixels: Vec<u8>) -> Self {
        assert_eq!(pixels.len(), width * height * 3, "{width} by {height} RGB");
        Self {
            width,
            height,
            pixels,
        }
    }
}
