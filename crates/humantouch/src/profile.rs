//! A person's touch habits as a handful of distributions, and fitting them.

use crate::features::{self, is_drag, is_tap};
use crate::human::Human;
use crate::math::{self, mean, median, sd};
use crate::touch::Touch;
use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Normal {
    pub mean: f64,
    pub sd: f64,
}

impl Normal {
    pub fn fit(xs: &[f64]) -> Self {
        Self {
            mean: mean(xs),
            sd: sd(xs),
        }
    }
}

/// Peaked in the middle with heavy tails: mostly near the median, sometimes far off.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Laplace {
    pub median: f64,
    pub scale: f64,
}

impl Laplace {
    pub fn fit(xs: &[f64]) -> Self {
        let m = median(xs);
        Self {
            median: m,
            scale: mean(&xs.iter().map(|x| (x - m).abs()).collect::<Vec<_>>()),
        }
    }
}

/// A variable whose logarithm is normal.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct LogNormal {
    pub mu: f64,
    pub sigma: f64,
}

impl LogNormal {
    pub fn fit(xs: &[f64]) -> Self {
        let ls: Vec<f64> = xs.iter().filter(|x| **x > 0.0).map(|x| x.ln()).collect();
        Self {
            mu: mean(&ls),
            sigma: sd(&ls),
        }
    }
}

/// `ln y = my + slope * (ln x - mx) + noise`.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct LogLinear {
    pub mx: f64,
    pub my: f64,
    pub slope: f64,
    pub noise: f64,
}

impl LogLinear {
    pub fn fit(pairs: &[(f64, f64)]) -> Self {
        let lx: Vec<f64> = pairs.iter().map(|p| p.0.ln()).collect();
        let ly: Vec<f64> = pairs.iter().map(|p| p.1.ln()).collect();
        let (mx, my) = (mean(&lx), mean(&ly));
        let sxx: f64 = lx.iter().map(|x| (x - mx).powi(2)).sum();
        let sxy: f64 = lx.iter().zip(&ly).map(|(x, y)| (x - mx) * (y - my)).sum();
        let slope = if sxx > 0.0 { sxy / sxx } else { 0.0 };
        let res: Vec<f64> = lx
            .iter()
            .zip(&ly)
            .map(|(x, y)| y - (my + slope * (x - mx)))
            .collect();
        Self {
            mx,
            my,
            slope,
            noise: sd(&res),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TapProfile {
    /// Seconds the finger stays down.
    pub hold: LogNormal,
    pub start_pressure: Normal,
    pub peak_pressure: Normal,
    /// When the pressure peaks, as a share of the hold.
    pub rise: Normal,
    /// Pressure at lift relative to the peak.
    pub end_pressure: Normal,
}

/// The contact patch, which grows as the finger presses harder.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Contact {
    /// `major = mean_major + slope * (pressure - mean_pressure) + noise`.
    pub mean_pressure: f64,
    pub mean_major: f64,
    pub slope: f64,
    pub noise: f64,
    /// Minor axis as a share of the major axis.
    pub minor_ratio: Normal,
    /// Finger angle, per touch.
    pub orientation: Normal,
    /// How much the angle wobbles within one touch.
    pub orientation_jitter: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DragProfile {
    /// Seconds moving, from the drag length (screen heights).
    pub duration: LogLinear,
    /// Seconds from landing until the finger starts moving.
    pub dwell: LogNormal,
    /// Stroke curve parameters, see [`crate::math::progress`].
    pub mu: Normal,
    pub sigma: Normal,
    /// Largest sideways offset as a share of the length.
    pub bow: Laplace,
    /// Where along the path the bend is largest (0 start, 1 end).
    pub bow_at: Normal,
    /// Sideways wobble size as a share of the length.
    pub wobble: f64,
    /// A small early hook: sideways offset in the first part of the path, as
    /// a share of the length (random sign), so drags don't leave the start
    /// perfectly straight.
    pub hook: f64,
    /// Smallest move the panel reports, in screen heights: below it a finger
    /// shows as standing still.
    pub still: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PinchProfile {
    /// Seconds between the first and second finger landing.
    pub second_finger: LogNormal,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Profile {
    /// Seconds between panel reports while a finger is down.
    pub sample_interval: Normal,
    pub tap: TapProfile,
    pub contact: Contact,
    pub drag: DragProfile,
    pub pinch: PinchProfile,
    /// Seconds between one touch lifting and the next landing.
    pub gap: LogNormal,
    /// The same within a burst of quick taps, like deploying troops.
    pub burst_gap: LogNormal,
    /// How many touches of each kind the profile was fitted on.
    pub fitted_on: (usize, usize, usize),
}

/// How far a finger must move before the panel reports a new position: the
/// share of reports that repeat the last position is matched by a threshold
/// below which steps are dropped. Approximated by a low percentile of the
/// real steps.
fn still_threshold(touches: &[&Touch]) -> f64 {
    let mut steps: Vec<f64> = touches
        .iter()
        .flat_map(|t| {
            t.samples
                .windows(2)
                .map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y))
        })
        .filter(|d| *d > 0.0)
        .collect();
    steps.sort_by(f64::total_cmp);
    steps.get(steps.len() / 20).copied().unwrap_or(0.0)
}

/// Pairs of touches that overlap in time (pinches), and the rest.
pub fn split_pinches(touches: &[Touch]) -> (Vec<(&Touch, &Touch)>, Vec<&Touch>) {
    let mut used = vec![false; touches.len()];
    let mut pairs = Vec::new();
    for i in 0..touches.len() {
        for j in i + 1..(i + 4).min(touches.len()) {
            if !used[i] && !used[j] && touches[j].start() < touches[i].end() {
                pairs.push((&touches[i], &touches[j]));
                used[i] = true;
                used[j] = true;
                break;
            }
        }
    }
    let rest = touches
        .iter()
        .zip(&used)
        .filter(|(_, u)| !**u)
        .map(|(t, _)| t)
        .collect();
    (pairs, rest)
}

/// Made up, but close to real ones.
impl Default for Profile {
    fn default() -> Self {
        let known = serde_json::from_str(include_str!("profile.json"));
        known.expect("a test reads it, too")
    }
}

impl Profile {
    /// Fits a profile to touches in screen heights (see [`crate::getevent`]),
    /// sorted by start time.
    ///
    /// Some features come out of generation shifted, like the dwell before a
    /// drag moves, which the slow start of a stroke lengthens. A short
    /// calibration generates drags and moves those parameters until the
    /// generated medians match the recorded ones.
    pub fn fit(touches: &[Touch]) -> Profile {
        let mut p = Self::fit_raw(touches);
        let rec = |name: &str, r: &Report| r.rows.iter().find(|x| x.0 == name).map(|x| (x.1, x.2));
        for _ in 0..6 {
            let r = p.compare(touches, 11);
            if let Some((want, got)) = rec("drag dwell ms", &r) {
                p.drag.dwell.mu += (want / got.max(1e-6)).ln();
            }
            if let Some((want, got)) = rec("drag wobble", &r) {
                p.drag.wobble *= (want / got.max(1e-9)).clamp(0.3, 3.0);
            }
            if let Some((want, got)) = rec("drag start heading", &r) {
                p.drag.hook *= (want / got.max(1e-3)).clamp(0.3, 3.0);
            }
            if let Some((want, got)) = rec("tap peak at", &r) {
                p.tap.rise.mean = (p.tap.rise.mean + (want - got)).clamp(0.05, 0.95);
            }
        }
        p
    }

    fn fit_raw(touches: &[Touch]) -> Profile {
        let (pairs, single) = split_pinches(touches);
        let single: Vec<&Touch> = single
            .into_iter()
            .filter(|t| !t.palm && t.samples.len() >= 3)
            .collect();
        let taps: Vec<_> = single
            .iter()
            .filter(|t| is_tap(t))
            .map(|t| features::tap(t))
            .collect();
        let drags: Vec<_> = single
            .iter()
            .filter(|t| is_drag(t))
            .map(|t| features::drag(t))
            .collect();

        let mut intervals = Vec::new();
        let mut contacts = Vec::new();
        let mut orient_jitter = Vec::new();
        for t in single.iter().filter(|t| is_tap(t) || is_drag(t)) {
            for w in t.samples.windows(2) {
                let dt = w[1].t - w[0].t;
                if dt > 0.0 && dt < 0.05 {
                    intervals.push(dt);
                }
            }
            contacts.extend(
                t.samples
                    .iter()
                    .filter(|s| s.major > 0.0)
                    .map(|s| (s.pressure, s.major, s.minor)),
            );
            let o: Vec<f64> = t.samples.iter().map(|s| s.orientation).collect();
            if o.len() > 2 {
                orient_jitter.push(sd(&o));
            }
        }
        let ps: Vec<f64> = contacts.iter().map(|c| c.0).collect();
        let ms: Vec<f64> = contacts.iter().map(|c| c.1).collect();
        let (mp, mm) = (mean(&ps), mean(&ms));
        let sxx: f64 = ps.iter().map(|p| (p - mp).powi(2)).sum();
        let sxy: f64 = contacts.iter().map(|c| (c.0 - mp) * (c.1 - mm)).sum();
        let slope = sxy / sxx.max(1e-12);
        let resid: Vec<f64> = contacts
            .iter()
            .map(|c| c.1 - (mm + slope * (c.0 - mp)))
            .collect();
        let ratio: Vec<f64> = contacts.iter().map(|c| c.2 / c.1).collect();

        let col =
            |f: &dyn Fn(&features::TapFeatures) -> f64| taps.iter().map(f).collect::<Vec<f64>>();
        let dcol =
            |f: &dyn Fn(&features::DragFeatures) -> f64| drags.iter().map(f).collect::<Vec<f64>>();
        let gaps: Vec<f64> = touches
            .windows(2)
            .map(|w| w[1].start() - w[0].end())
            .filter(|g| *g > 0.03 && *g < 10.0)
            .collect();
        // Gaps between consecutive taps in quick succession.
        let burst: Vec<f64> = touches
            .windows(2)
            .filter(|w| is_tap(&w[0]) && is_tap(&w[1]))
            .map(|w| w[1].start() - w[0].end())
            .filter(|g| *g > 0.0 && *g < 0.3)
            .collect();
        let second: Vec<f64> = pairs
            .iter()
            .map(|(a, b)| (b.start() - a.start()).max(0.004))
            .collect();

        Profile {
            sample_interval: Normal {
                mean: median(&intervals),
                sd: sd(&intervals),
            },
            tap: TapProfile {
                hold: LogNormal::fit(&col(&|f| f.hold)),
                start_pressure: Normal::fit(&col(&|f| f.start_pressure)),
                peak_pressure: Normal::fit(&col(&|f| f.peak_pressure)),
                rise: Normal::fit(&col(&|f| f.rise)),
                end_pressure: Normal::fit(&col(&|f| f.end_pressure)),
            },
            contact: Contact {
                mean_pressure: mp,
                mean_major: mm,
                slope,
                noise: sd(&resid),
                minor_ratio: Normal::fit(&ratio),
                orientation: Normal::fit(&col(&|f| f.orientation)),
                orientation_jitter: median(&orient_jitter),
            },
            drag: DragProfile {
                duration: LogLinear::fit(
                    &drags
                        .iter()
                        .map(|d| (d.length, d.duration))
                        .collect::<Vec<_>>(),
                ),
                dwell: LogNormal::fit(&dcol(&|d| d.dwell.max(0.004))),
                mu: Normal::fit(&dcol(&|d| d.mu)),
                sigma: Normal::fit(&dcol(&|d| d.sigma)),
                bow: Laplace::fit(&dcol(&|d| d.bow)),
                bow_at: Normal::fit(&dcol(&|d| d.bow_at)),
                wobble: median(&dcol(&|d| d.wobble)),
                hook: 0.01,
                still: still_threshold(&single),
            },
            pinch: PinchProfile {
                second_finger: LogNormal::fit(&second),
            },
            gap: LogNormal::fit(&gaps),
            burst_gap: LogNormal::fit(&burst),
            fitted_on: (taps.len(), drags.len(), pairs.len()),
        }
    }
}

/// How generated gestures compare with recorded ones, feature by feature.
pub struct Report {
    /// (feature, recorded median, generated median, KS distance)
    pub rows: Vec<(&'static str, f64, f64, f64)>,
}

impl Report {
    /// The largest KS distance: 0 means the distributions match, 1 that they don't overlap.
    pub fn worst(&self) -> f64 {
        self.rows.iter().map(|r| r.3).fold(0.0, f64::max)
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        writeln!(
            f,
            "{:<20}{:>12}{:>12}{:>8}",
            "feature", "recorded", "generated", "KS"
        )?;
        for (name, r, g, ks) in &self.rows {
            writeln!(f, "{name:<20}{r:>12.3}{g:>12.3}{ks:>8.2}")?;
        }
        Ok(())
    }
}

impl Profile {
    /// Generates as many taps and drags as `touches` holds (drags with the
    /// same lengths) and compares their features.
    pub fn compare(&self, touches: &[Touch], seed: u64) -> Report {
        let (_, single) = split_pinches(touches);
        let ok = |t: &&&Touch| !t.palm && t.samples.len() >= 3;
        let taps: Vec<_> = single
            .iter()
            .filter(ok)
            .filter(|t| is_tap(t))
            .map(|t| features::tap(t))
            .collect();
        let drags: Vec<_> = single
            .iter()
            .filter(ok)
            .filter(|t| is_drag(t))
            .map(|t| features::drag(t))
            .collect();
        let mut h = Human::new(self.clone(), 1.0, seed);
        let mut r = math::Rng::new(seed ^ 1);
        let target = crate::geom::Rect::around(crate::geom::Point::new(0.5, 0.5), 0.0);
        let gt: Vec<_> = (0..taps.len().max(300))
            .map(|_| features::tap(&h.tap(target).fingers[0]))
            .collect();
        let gd: Vec<_> = drags
            .iter()
            .map(|d| {
                let a = r.range(0.0, std::f64::consts::TAU);
                let from = crate::geom::Point::new(0.5, 0.5);
                features::drag(
                    &h.drag(
                        from,
                        crate::geom::Point::new(0.5 + d.length * a.cos(), 0.5 + d.length * a.sin()),
                    )
                    .fingers[0],
                )
            })
            .collect();
        let row = |name, r: Vec<f64>, g: Vec<f64>| (name, median(&r), median(&g), math::ks(&r, &g));
        let t = |f: fn(&features::TapFeatures) -> f64| {
            (
                taps.iter().map(f).collect::<Vec<_>>(),
                gt.iter().map(f).collect::<Vec<_>>(),
            )
        };
        let d = |f: fn(&features::DragFeatures) -> f64| {
            (
                drags.iter().map(f).collect::<Vec<_>>(),
                gd.iter().map(f).collect::<Vec<_>>(),
            )
        };
        let mut rows = Vec::new();
        for (name, (a, b)) in [
            ("tap hold ms", t(|f| f.hold * 1e3)),
            ("tap start pressure", t(|f| f.start_pressure)),
            ("tap peak pressure", t(|f| f.peak_pressure)),
            ("tap peak at", t(|f| f.rise)),
            ("tap contact", t(|f| f.major)),
            ("drag ms", d(|f| f.duration * 1e3)),
            ("drag dwell ms", d(|f| f.dwell * 1e3)),
            ("drag bow", d(|f| f.bow)),
            ("drag curve mu", d(|f| f.mu)),
            ("drag curve sigma", d(|f| f.sigma)),
            ("drag bend at", d(|f| f.bow_at)),
            ("drag start heading", d(|f| f.start_heading)),
            ("drag repeats", d(|f| f.repeats)),
            ("drag speed peaks", d(|f| f.speed_peaks)),
            ("drag wobble", d(|f| f.wobble * 1e3)),
        ] {
            rows.push(row(name, a, b));
        }
        Report { rows }
    }
}
