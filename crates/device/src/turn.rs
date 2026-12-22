/// How the picture is turned against the way the panel is built in. The touch
/// daemon works with the panel, everything else with the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    None,
    Quarter,
    Half,
    ThreeQuarters,
}

impl Turn {
    /// From Android's number for it.
    pub fn from_number(n: u8) -> Option<Self> {
        Some(match n {
            0 => Self::None,
            1 => Self::Quarter,
            2 => Self::Half,
            3 => Self::ThreeQuarters,
            _ => return None,
        })
    }

    /// The size of the picture on a panel.
    pub fn picture(self, (w, h): (f64, f64)) -> (f64, f64) {
        match self {
            Self::None | Self::Half => (w, h),
            Self::Quarter | Self::ThreeQuarters => (h, w),
        }
    }

    /// A place in the picture as a place on the panel, whose size is `panel`.
    pub fn on_panel(self, (x, y): (f64, f64), (w, h): (f64, f64)) -> (f64, f64) {
        match self {
            Self::None => (x, y),
            Self::Quarter => (w - y, x),
            Self::Half => (w - x, h - y),
            Self::ThreeQuarters => (y, h - x),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corners_of_a_phone_held_sideways() {
        // A panel of 1080 by 2424 shows a picture of 2424 by 1080.
        let panel = (1080.0, 2424.0);
        let at = |turn: Turn, x, y| turn.on_panel((x, y), panel);
        // Turned to the left, the picture's top left is the panel's top right.
        assert_eq!(at(Turn::Quarter, 0.0, 0.0), (1080.0, 0.0));
        assert_eq!(at(Turn::Quarter, 2424.0, 1080.0), (0.0, 2424.0));
        assert_eq!(at(Turn::ThreeQuarters, 0.0, 0.0), (0.0, 2424.0));
        assert_eq!(at(Turn::ThreeQuarters, 2424.0, 1080.0), (1080.0, 0.0));
        assert_eq!(at(Turn::Half, 1.0, 2.0), (1079.0, 2422.0));
    }
}
