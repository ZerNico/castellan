//! Touches, gestures and the frames an injector plays.

use serde::{Deserialize, Serialize};
use std::fmt;

/// One report from the panel for one finger.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sample {
    /// Seconds since the gesture started.
    pub t: f64,
    pub x: f64,
    pub y: f64,
    /// 0..1.
    pub pressure: f64,
    /// Contact ellipse axes, same unit as x and y.
    pub major: f64,
    pub minor: f64,
    /// Panel orientation units (-4096..4096 on many panels).
    pub orientation: f64,
}

/// One finger from landing to lift.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Touch {
    pub samples: Vec<Sample>,
    /// The panel flagged it as a palm.
    #[serde(default)]
    pub palm: bool,
}

impl Touch {
    pub fn start(&self) -> f64 {
        self.samples.first().map_or(0.0, |s| s.t)
    }

    pub fn end(&self) -> f64 {
        self.samples.last().map_or(0.0, |s| s.t)
    }

    pub fn duration(&self) -> f64 {
        self.end() - self.start()
    }

    /// Straight-line distance from landing to lift.
    pub fn net(&self) -> f64 {
        match (self.samples.first(), self.samples.last()) {
            (Some(a), Some(b)) => (b.x - a.x).hypot(b.y - a.y),
            _ => 0.0,
        }
    }
}

/// One or more fingers that together make a gesture.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Gesture {
    pub fingers: Vec<Touch>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameKind {
    Down,
    Move,
    Up,
}

/// One event for an injector: finger `slot` lands, moves or lifts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub t: f64,
    pub slot: usize,
    pub kind: FrameKind,
    pub sample: Sample,
}

/// The panel reports the lift a few milliseconds after the last sample.
const LIFT_DELAY: f64 = 0.008;

impl Gesture {
    pub fn duration(&self) -> f64 {
        self.fingers.iter().map(Touch::end).fold(0.0, f64::max) + LIFT_DELAY
    }

    /// All fingers' samples merged in time order, with landing and lift
    /// events. Each finger gets the lowest slot free when it lands, like a
    /// panel assigns them, so a long burst of taps keeps reusing slot 0.
    pub fn frames(&self) -> Vec<Frame> {
        let mut order: Vec<usize> = (0..self.fingers.len()).collect();
        order.sort_by(|&a, &b| self.fingers[a].start().total_cmp(&self.fingers[b].start()));
        let mut busy_until: Vec<f64> = Vec::new();
        let mut slots = vec![0; self.fingers.len()];
        for i in order {
            let f = &self.fingers[i];
            let slot = busy_until
                .iter()
                .position(|&end| end < f.start())
                .unwrap_or(busy_until.len());
            if slot == busy_until.len() {
                busy_until.push(0.0);
            }
            busy_until[slot] = f.end() + LIFT_DELAY;
            slots[i] = slot;
        }
        let mut out = Vec::new();
        for (i, f) in self.fingers.iter().enumerate() {
            let slot = slots[i];
            for (i, s) in f.samples.iter().enumerate() {
                let kind = if i == 0 {
                    FrameKind::Down
                } else {
                    FrameKind::Move
                };
                out.push(Frame {
                    t: s.t,
                    slot,
                    kind,
                    sample: *s,
                });
            }
            if let Some(last) = f.samples.last() {
                let up = Sample {
                    t: last.t + LIFT_DELAY,
                    pressure: 0.0,
                    major: 0.0,
                    minor: 0.0,
                    ..*last
                };
                out.push(Frame {
                    t: up.t,
                    slot,
                    kind: FrameKind::Up,
                    sample: up,
                });
            }
        }
        out.sort_by(|a, b| a.t.total_cmp(&b.t).then(a.slot.cmp(&b.slot)));
        out
    }
}

/// The line format the `touchd` injector reads:
/// `t_us slot down|move|up x y pressure(0..255) major minor orientation`.
impl fmt::Display for Frame {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let kind = match self.kind {
            FrameKind::Down => "down",
            FrameKind::Move => "move",
            FrameKind::Up => "up",
        };
        let s = &self.sample;
        write!(
            f,
            "{} {} {} {:.1} {:.1} {} {:.1} {:.1} {}",
            (self.t * 1e6).round() as i64,
            self.slot,
            kind,
            s.x,
            s.y,
            (s.pressure * 255.0).round() as i64,
            s.major,
            s.minor,
            s.orientation.round() as i64
        )
    }
}
