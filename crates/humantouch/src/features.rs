//! Measurements of single touches, used to fit a profile and to check that
//! generated gestures look like recorded ones.

use crate::math::progress;
use crate::touch::Touch;

/// A tap is a short touch that barely moves (in screen heights and seconds).
pub fn is_tap(t: &Touch) -> bool {
    t.net() < 0.025 && t.duration() < 0.4
}

pub fn is_drag(t: &Touch) -> bool {
    t.net() >= 0.05
}

#[derive(Clone, Copy, Debug)]
pub struct TapFeatures {
    pub hold: f64,
    pub start_pressure: f64,
    pub peak_pressure: f64,
    /// When the peak comes, as a share of the hold.
    pub rise: f64,
    /// Pressure at lift relative to the peak.
    pub end_pressure: f64,
    pub major: f64,
    pub orientation: f64,
}

pub fn tap(t: &Touch) -> TapFeatures {
    let s = &t.samples;
    let (i_peak, peak) =
        s.iter().enumerate().fold(
            (0, 0.0),
            |b, (i, x)| if x.pressure > b.1 { (i, x.pressure) } else { b },
        );
    let hold = t.duration();
    TapFeatures {
        hold,
        start_pressure: s[0].pressure,
        peak_pressure: peak,
        rise: (s[i_peak].t - s[0].t) / hold.max(1e-3),
        end_pressure: s[s.len() - 1].pressure / peak.max(1e-6),
        major: s.iter().map(|x| x.major).fold(0.0, f64::max),
        orientation: s[i_peak].orientation,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DragFeatures {
    pub length: f64,
    /// Time moving, from leaving the start to the lift.
    pub duration: f64,
    /// Time from landing until the finger starts moving.
    pub dwell: f64,
    /// Fitted stroke curve (see [`progress`]).
    pub mu: f64,
    pub sigma: f64,
    /// Largest sideways offset, signed, as a share of the length.
    pub bow: f64,
    /// Where along the path the bend is largest (0 start, 1 end).
    pub bow_at: f64,
    /// Degrees between the first 15% of the path and the straight line.
    pub start_heading: f64,
    /// Share of reports that repeat the previous position.
    pub repeats: f64,
    /// Speed peaks while moving: 1 for one smooth push, more for corrections.
    pub speed_peaks: f64,
    /// Sideways wobble around a smooth path, as a share of the length (RMS
    /// of the offset minus its running average).
    pub wobble: f64,
}

/// Speed between reports, smoothed over three.
fn speeds(s: &[crate::touch::Sample]) -> Vec<f64> {
    let raw: Vec<f64> = s
        .windows(2)
        .map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y) / (w[1].t - w[0].t).max(1e-4))
        .collect();
    (0..raw.len())
        .map(|i| {
            let lo = i.saturating_sub(1);
            let hi = (i + 2).min(raw.len());
            raw[lo..hi].iter().sum::<f64>() / (hi - lo) as f64
        })
        .collect()
}

/// Local maxima that stand out by at least 15% of the top speed.
fn count_peaks(v: &[f64]) -> f64 {
    let top = v.iter().cloned().fold(0.0, f64::max);
    if top <= 0.0 {
        return 0.0;
    }
    let (mut n, mut low, mut rising) = (0, 0.0f64, false);
    let mut last_peak = 0.0f64;
    for w in v.windows(2) {
        if w[1] > w[0] {
            rising = true;
        } else if rising && w[1] < w[0] {
            if w[0] - low > 0.15 * top
                && (n == 0 || last_peak - low > 0.15 * top || w[0] > last_peak)
            {
                n += 1;
                last_peak = w[0];
            }
            rising = false;
            low = w[1];
        }
        low = low.min(w[1]);
    }
    n.max(1) as f64
}

/// Grid of stroke curve parameters searched when fitting a drag.
const MU: (f64, f64, usize) = (-4.0, 2.0, 61);
const SIGMA: (f64, f64, usize) = (0.2, 4.0, 39);

fn grid((lo, hi, n): (f64, f64, usize)) -> impl Iterator<Item = f64> {
    (0..n).map(move |i| lo + (hi - lo) * i as f64 / (n - 1) as f64)
}

pub fn drag(t: &Touch) -> DragFeatures {
    let s = &t.samples;
    let (a, b) = (s[0], s[s.len() - 1]);
    let length = (b.x - a.x).hypot(b.y - a.y);
    let (ux, uy) = ((b.x - a.x) / length, (b.y - a.y) / length);
    let moved = s
        .iter()
        .find(|p| (p.x - a.x).hypot(p.y - a.y) > 0.01)
        .map_or(b.t, |p| p.t);
    let duration = (b.t - moved).max(1e-3);
    let along: Vec<(f64, f64)> = s
        .iter()
        .filter(|p| p.t >= moved)
        .map(|p| {
            (
                (p.t - moved) / duration,
                ((p.x - a.x) * ux + (p.y - a.y) * uy) / length,
            )
        })
        .collect();
    let mut best = (f64::MAX, 0.0, 1.0);
    for mu in grid(MU) {
        for sigma in grid(SIGMA) {
            let err: f64 = along
                .iter()
                .map(|&(tau, d)| (progress(tau, mu, sigma) - d).powi(2))
                .sum();
            if err < best.0 {
                best = (err, mu, sigma);
            }
        }
    }
    let bow = s
        .iter()
        .map(|p| ((p.x - a.x) * -uy + (p.y - a.y) * ux) / length)
        .fold(0.0, |m: f64, v| if v.abs() > m.abs() { v } else { m });
    let moving: Vec<crate::touch::Sample> = s.iter().filter(|p| p.t >= moved).copied().collect();
    let speed_peaks = count_peaks(&speeds(&moving));
    let side: Vec<f64> = s
        .iter()
        .map(|p| ((p.x - a.x) * -uy + (p.y - a.y) * ux) / length)
        .collect();
    let k = 4;
    let wobble = if side.len() > 2 * k {
        let d: Vec<f64> = (k..side.len() - k)
            .map(|i| side[i] - side[i - k..=i + k].iter().sum::<f64>() / (2 * k + 1) as f64)
            .collect();
        (d.iter().map(|x| x * x).sum::<f64>() / d.len() as f64).sqrt()
    } else {
        0.0
    };
    let along: Vec<f64> = s
        .iter()
        .map(|p| ((p.x - a.x) * ux + (p.y - a.y) * uy) / length)
        .collect();
    let i_bow = (0..side.len())
        .max_by(|&i, &j| side[i].abs().total_cmp(&side[j].abs()))
        .unwrap_or(0);
    let early: Vec<&crate::touch::Sample> = s
        .iter()
        .zip(&along)
        .filter(|(_, al)| **al <= 0.15)
        .map(|(p, _)| p)
        .collect();
    let start_heading = match (early.first(), early.last()) {
        (Some(p), Some(q)) if (q.x - p.x).hypot(q.y - p.y) > 0.0 => {
            let d = (q.y - p.y).atan2(q.x - p.x) - uy.atan2(ux);
            (d + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI
        }
        _ => 0.0,
    }
    .abs()
    .to_degrees();
    let repeats = s
        .windows(2)
        .filter(|w| w[0].x == w[1].x && w[0].y == w[1].y)
        .count() as f64
        / s.len() as f64;
    DragFeatures {
        length,
        duration,
        dwell: moved - a.t,
        mu: best.1,
        sigma: best.2,
        bow,
        bow_at: along[i_bow],
        start_heading,
        repeats,
        speed_peaks,
        wobble,
    }
}
