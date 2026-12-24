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

/// The panel, the way it's built in, in pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Panel {
    pub built: (u32, u32),
    /// The size of the picture it shows. If that has another shape there are black bars around it.
    pub shown: (u32, u32),
}

impl Panel {
    /// The size of the picture as it's turned now.
    pub fn picture(self, turn: Turn) -> (f64, f64) {
        turn.picture((self.shown.0.into(), self.shown.1.into()))
    }

    /// Where a place in the picture is on the panel.
    pub fn place(self, turn: Turn, at: (f64, f64)) -> (f64, f64) {
        let (w, h) = (f64::from(self.shown.0), f64::from(self.shown.1));
        let (x, y) = turn.on_panel(at, (w, h));
        let (wide, high) = (f64::from(self.built.0), f64::from(self.built.1));
        let scale = (wide / w).min(high / h);
        let bars = ((wide - w * scale) / 2.0, (high - h * scale) / 2.0);
        (bars.0 + x * scale, bars.1 + y * scale)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn touches_skip_black_bars() {
        let tablet = Panel {
            built: (1200, 1920),
            shown: (1080, 1920),
        };
        // Held sideways the bars are above and below.
        assert_eq!(tablet.picture(Turn::Quarter), (1920.0, 1080.0));
        assert_eq!(tablet.place(Turn::Quarter, (0.0, 0.0)), (1140.0, 0.0));
        assert_eq!(
            tablet.place(Turn::Quarter, (1920.0, 1080.0)),
            (60.0, 1920.0)
        );
        let small = Panel {
            built: (960, 720),
            shown: (1280, 720),
        };
        assert_eq!(small.place(Turn::None, (640.0, 360.0)), (480.0, 360.0));
        assert_eq!(small.place(Turn::None, (0.0, 0.0)), (0.0, 90.0));
    }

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
