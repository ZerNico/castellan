//! Touch gestures, in screen pixels.

use crate::camera::Camera;
use crate::geom::Vec2;
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Gesture {
    Tap {
        at: Vec2,
    },
    /// One finger from `from` to `to`, moving the village with it.
    Drag {
        from: Vec2,
        to: Vec2,
        ms: f64,
    },
    /// Two fingers around `center`. `scale` above 1 zooms in.
    Pinch {
        center: Vec2,
        scale: f64,
        ms: f64,
    },
}

impl Gesture {
    /// The same gesture on a screen `s` times larger.
    pub fn scaled(self, s: f64) -> Gesture {
        match self {
            Gesture::Tap { at } => Gesture::Tap { at: at * s },
            Gesture::Drag { from, to, ms } => Gesture::Drag {
                from: from * s,
                to: to * s,
                ms,
            },
            Gesture::Pinch { center, scale, ms } => Gesture::Pinch {
                center: center * s,
                scale,
                ms,
            },
        }
    }

    /// What the gesture does to a camera, ignoring the game's limits and fling.
    pub fn moved(self, cam: Camera) -> Camera {
        match self {
            Gesture::Tap { .. } => cam,
            Gesture::Drag { from, to, .. } => cam.dragged(to - from),
            Gesture::Pinch { center, scale, .. } => cam.pinched(center, scale),
        }
    }
}
