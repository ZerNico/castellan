//! The line protocol and the mapping onto a touchscreen's own value ranges.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Down,
    Move,
    Up,
}

/// One finger report. Positions and contact sizes are in the pixels given on
/// the command line, pressure is 0 to 255, orientation -4096 to 4096.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    /// Microseconds since the gesture started.
    pub t: u64,
    pub slot: usize,
    pub kind: Kind,
    pub x: f64,
    pub y: f64,
    pub pressure: f64,
    pub major: f64,
    pub minor: f64,
    pub orientation: f64,
}

/// Parses `t_us slot down|move|up x y pressure major minor orientation`.
pub fn parse(line: &str) -> Option<Event> {
    let f: Vec<&str> = line.split_whitespace().collect();
    if f.len() != 9 {
        return None;
    }
    let num = |i: usize| f[i].parse::<f64>().ok().filter(|v| v.is_finite());
    Some(Event {
        t: f[0].parse().ok()?,
        slot: f[1].parse().ok()?,
        kind: match f[2] {
            "down" => Kind::Down,
            "move" => Kind::Move,
            "up" => Kind::Up,
            _ => return None,
        },
        x: num(3)?,
        y: num(4)?,
        pressure: num(5)?,
        major: num(6)?,
        minor: num(7)?,
        orientation: num(8)?,
    })
}

/// Value range of one touchscreen axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Axis {
    pub min: i32,
    pub max: i32,
}

impl Axis {
    /// Maps `v` from a range `size` long, starting at 0, onto the axis.
    pub fn scale(&self, v: f64, size: f64) -> i32 {
        let span = f64::from(self.max) - f64::from(self.min) + 1.0;
        let out = f64::from(self.min) + (v / size * span).round();
        out.clamp(f64::from(self.min), f64::from(self.max)) as i32
    }

    pub fn clamp(&self, v: f64) -> i32 {
        (v.round()).clamp(f64::from(self.min), f64::from(self.max)) as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_what_humantouch_prints() {
        let e = parse("8400 1 move 640.5 360.0 150 79.5 62.9 -306").unwrap();
        assert_eq!((e.t, e.slot, e.kind), (8400, 1, Kind::Move));
        assert_eq!((e.x, e.pressure, e.orientation), (640.5, 150.0, -306.0));
    }

    #[test]
    fn rejects_broken_lines() {
        for l in [
            "",
            "end",
            "1 0 down 1 2 3 4 5",
            "1 0 hover 1 2 3 4 5 6",
            "1 0 down x 2 3 4 5 6",
            "1 0 down NaN 2 3 4 5 6",
        ] {
            assert_eq!(parse(l), None, "{l}");
        }
    }

    #[test]
    fn scales_onto_finer_panels_and_stays_in_range() {
        // A Pixel 9 reports positions in tenths of a pixel.
        let x = Axis { min: 0, max: 10799 };
        assert_eq!(x.scale(540.0, 1080.0), 5400);
        assert_eq!(x.scale(1080.0, 1080.0), 10799);
        assert_eq!(x.scale(-5.0, 1080.0), 0);
        assert_eq!(Axis { min: 0, max: 719 }.scale(360.0, 720.0), 360);
        assert_eq!(
            Axis {
                min: -4096,
                max: 4096
            }
            .clamp(-9000.0),
            -4096
        );
    }
}
