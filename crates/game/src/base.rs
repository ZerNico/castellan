/// A building on the map.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Building {
    /// What the game's tables call it, like `Gold Mine`.
    pub name: String,
    /// The tile of its top corner.
    pub a: i32,
    pub b: i32,
    /// Tiles along each side.
    pub size: i32,
}

impl Building {
    pub fn middle(&self) -> (f64, f64) {
        let half = f64::from(self.size) / 2.0;
        (f64::from(self.a) + half, f64::from(self.b) + half)
    }

    /// Tiles from a place on the map to the building's edge.
    pub fn distance(&self, a: f64, b: f64) -> f64 {
        let off = |v: f64, from: i32| {
            let (from, to) = (f64::from(from), f64::from(from + self.size));
            (from - v).max(v - to).max(0.0)
        };
        off(a, self.a).hypot(off(b, self.b))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distance_counts_from_the_edge() {
        let mine = Building {
            name: "Gold Mine".into(),
            a: 10,
            b: 20,
            size: 3,
        };
        assert!(mine.distance(11.0, 22.9).abs() < 1e-9);
        assert!((mine.distance(16.0, 27.0) - 5.0).abs() < 1e-9);
    }
}
