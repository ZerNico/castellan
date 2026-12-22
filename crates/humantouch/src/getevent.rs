//! Reads `getevent -lt` logs of a multitouch panel into touches.
//!
//! Record with `adb exec-out getevent -lt /dev/input/eventN > events.txt` and
//! keep `getevent -lp /dev/input/eventN` plus `wm size` for the axis ranges.

use crate::touch::{Sample, Touch};
use std::collections::HashMap;

/// How panel coordinates map to the screen the gestures are for.
#[derive(Clone, Copy, Debug)]
pub struct Panel {
    /// Panel resolution in its natural orientation, from `wm size`.
    pub width: f64,
    pub height: f64,
    /// Axis maxima from `getevent -lp`.
    pub max_x: f64,
    pub max_y: f64,
    pub max_pressure: f64,
    /// Quarter turns from the panel's natural orientation to the screen's
    /// (1 for a phone held in landscape with the top to the left).
    pub rotation: u8,
}

impl Panel {
    /// Reads the ranges from a text holding `getevent -lp` and `wm size` output.
    pub fn from_info(info: &str) -> Option<Panel> {
        let max = |name: &str| -> Option<f64> {
            let line = info.lines().find(|l| l.contains(name))?;
            let i = line.find("max ")?;
            line[i + 4..]
                .split(|c: char| !c.is_ascii_digit())
                .next()?
                .parse()
                .ok()
        };
        let size = info.lines().find(|l| l.contains("Physical size:"))?;
        let (w, h) = size.split(':').nth(1)?.trim().split_once('x')?;
        Some(Panel {
            width: w.parse().ok()?,
            height: h.parse().ok()?,
            max_x: max("ABS_MT_POSITION_X")?,
            max_y: max("ABS_MT_POSITION_Y")?,
            max_pressure: max("ABS_MT_PRESSURE").unwrap_or(255.0),
            rotation: 1,
        })
    }

    /// Panel units to screen heights in the rotated screen.
    fn map(&self, x: f64, y: f64) -> (f64, f64) {
        let px = x * self.width / (self.max_x + 1.0);
        let py = y * self.height / (self.max_y + 1.0);
        match self.rotation % 4 {
            0 => (px / self.height, py / self.height),
            1 => (py / self.width, (self.width - px) / self.width),
            2 => (
                (self.width - px) / self.height,
                (self.height - py) / self.height,
            ),
            _ => ((self.height - py) / self.width, px / self.width),
        }
    }

    /// Screen height in panel pixels, for contact sizes.
    fn screen_h(&self) -> f64 {
        if self.rotation % 2 == 1 {
            self.width
        } else {
            self.height
        }
    }
}

/// Every finger contact in the log, in screen heights, sorted by start.
pub fn parse(log: &str, panel: &Panel) -> Vec<Touch> {
    let mut state: HashMap<i64, HashMap<String, i64>> = HashMap::new();
    let mut open: HashMap<i64, Touch> = HashMap::new();
    let mut done = Vec::new();
    let mut slot = 0i64;
    let mut dirty: Vec<i64> = Vec::new();
    let size = panel.height / (panel.max_y + 1.0) / panel.screen_h();
    for line in log.lines() {
        let Some(rest) = line.trim_start().strip_prefix('[') else {
            continue;
        };
        let Some((t, rest)) = rest.split_once(']') else {
            continue;
        };
        let Ok(t) = t.trim().parse::<f64>() else {
            continue;
        };
        let parts: Vec<&str> = rest.split_whitespace().collect();
        if parts.len() < 3 {
            continue;
        }
        let (typ, code, val) = (parts[0], parts[1], parts[2]);
        if typ == "EV_ABS" {
            if code == "ABS_MT_TOOL_TYPE" {
                if val == "MT_TOOL_PALM"
                    && let Some(tch) = open.get_mut(&slot)
                {
                    tch.palm = true;
                }
                continue;
            }
            let Ok(raw) = i64::from_str_radix(val, 16) else {
                continue;
            };
            let v = if raw >= 1 << 31 { raw - (1 << 32) } else { raw };
            match code {
                "ABS_MT_SLOT" => slot = v,
                "ABS_MT_TRACKING_ID" => {
                    if v < 0 || v == 0xFFFF_FFFF {
                        if let Some(tch) = open.remove(&slot) {
                            done.push(tch);
                        }
                    } else {
                        open.insert(slot, Touch::default());
                    }
                }
                _ => {
                    state.entry(slot).or_default().insert(code.to_string(), v);
                }
            }
            if !dirty.contains(&slot) {
                dirty.push(slot);
            }
        } else if typ == "EV_SYN" && code == "SYN_REPORT" {
            for s in dirty.drain(..) {
                let (Some(tch), Some(st)) = (open.get_mut(&s), state.get(&s)) else {
                    continue;
                };
                let (Some(&x), Some(&y)) =
                    (st.get("ABS_MT_POSITION_X"), st.get("ABS_MT_POSITION_Y"))
                else {
                    continue;
                };
                let (sx, sy) = panel.map(x as f64, y as f64);
                let g = |k: &str| *st.get(k).unwrap_or(&0) as f64;
                tch.samples.push(Sample {
                    t,
                    x: sx,
                    y: sy,
                    pressure: g("ABS_MT_PRESSURE") / panel.max_pressure,
                    major: g("ABS_MT_TOUCH_MAJOR") * size,
                    minor: g("ABS_MT_TOUCH_MINOR") * size,
                    orientation: g("ABS_MT_ORIENTATION"),
                });
            }
        }
    }
    done.extend(open.into_values());
    done.retain(|t| !t.samples.is_empty());
    done.sort_by(|a, b| a.start().total_cmp(&b.start()));
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    const INFO: &str = "Physical size: 1080x2424\n  ABS_MT_POSITION_X : value 0, min 0, max 10799\n  ABS_MT_POSITION_Y : value 0, min 0, max 24239\n  ABS_MT_PRESSURE : value 0, min 0, max 255\n";

    #[test]
    fn reads_a_two_finger_log() {
        let log = "\
[ 1.000000] EV_ABS ABS_MT_SLOT 00000000
[ 1.000000] EV_ABS ABS_MT_TRACKING_ID 00000001
[ 1.000000] EV_ABS ABS_MT_POSITION_X 00001518
[ 1.000000] EV_ABS ABS_MT_POSITION_Y 00002f5e
[ 1.000000] EV_ABS ABS_MT_PRESSURE 00000080
[ 1.000000] EV_SYN SYN_REPORT 00000000
[ 1.010000] EV_ABS ABS_MT_SLOT 00000001
[ 1.010000] EV_ABS ABS_MT_TRACKING_ID 00000002
[ 1.010000] EV_ABS ABS_MT_POSITION_X 00000100
[ 1.010000] EV_ABS ABS_MT_POSITION_Y 00000100
[ 1.010000] EV_SYN SYN_REPORT 00000000
[ 1.020000] EV_ABS ABS_MT_SLOT 00000000
[ 1.020000] EV_ABS ABS_MT_PRESSURE 00000090
[ 1.020000] EV_SYN SYN_REPORT 00000000
[ 1.030000] EV_ABS ABS_MT_TRACKING_ID ffffffff
[ 1.030000] EV_ABS ABS_MT_SLOT 00000001
[ 1.030000] EV_ABS ABS_MT_TRACKING_ID ffffffff
[ 1.030000] EV_SYN SYN_REPORT 00000000
";
        let panel = Panel::from_info(INFO).unwrap();
        let t = parse(log, &panel);
        assert_eq!(t.len(), 2);
        assert_eq!(t[0].samples.len(), 2);
        assert!((t[0].samples[1].pressure - 0x90 as f64 / 255.0).abs() < 1e-9);
        // Middle of the panel's x lands mid-height on the landscape screen.
        assert!((t[0].samples[0].y - 0.5).abs() < 0.01);
    }
}
