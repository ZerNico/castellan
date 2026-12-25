/// How large a screen is, and where the game keeps its buttons on it, in pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Layout {
    pub width: usize,
    pub height: usize,
    /// How far the game moves everything at the left and the right side in, so nothing is
    /// behind a notch. It's the same on both sides, and what's in the middle stays there.
    pub inset: usize,
    /// How far everything is from where it's known to be, to the right and down. Updates of the
    /// game sometimes move a window.
    pub moved: (i32, i32),
}

impl Layout {
    /// Where the left and the right side are for the game.
    pub fn sides(self) -> (f64, f64) {
        (self.inset as f64, (self.width - self.inset) as f64)
    }
}
