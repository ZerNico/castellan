//! Draws gestures from a profile.

use crate::geom::{Point, Rect};
use crate::math::{Rng, progress};
use crate::profile::{LogNormal, Normal, Profile};
use crate::touch::{Gesture, Sample, Touch};

/// Aiming error as a share of the target's smaller side (one sigma). Taps on
/// small buttons land tighter than taps on big ones.
const AIM: f64 = 0.16;
/// Where a drag really ends, as a share of its length (one sigma), along and
/// across the intended line.
const DRAG_END_ALONG: f64 = 0.05;
const DRAG_END_ACROSS: f64 = 0.025;
/// How long a pull over the screen's whole height takes at least, in seconds. Much faster and what
/// is under the finger jumps from picture to picture.
const PULL_TIME: f64 = 0.95;
/// How far a stroke bends at most, as a share of its length.
const BOW: f64 = 0.12;
/// How long the sideways wobble takes to change direction, in seconds.
const WOBBLE_TIME: f64 = 0.05;

/// Makes gestures for a screen `h` pixels tall, as one person in one sitting.
///
/// A slowly drifting tempo scales every gesture and pause, so the person is
/// a little faster or slower for stretches of time instead of every action
/// being independent.
pub struct Human {
    pub profile: Profile,
    pub h: f64,
    rng: Rng,
    /// Log of the current speed factor, a slow random walk around 0.
    tempo: f64,
}

impl Human {
    pub fn new(profile: Profile, h: f64, seed: u64) -> Self {
        Self {
            profile,
            h,
            rng: Rng::new(seed),
            tempo: 0.0,
        }
    }

    /// Time stretch for the next gesture: above 1 is slower.
    fn step_tempo(&mut self) -> f64 {
        // Mean-reverting walk: stretches last a few dozen actions, within about ±15%.
        self.tempo = 0.95 * self.tempo + self.rng.gauss(0.0, 0.03);
        self.tempo.exp()
    }

    fn normal(&mut self, n: Normal, lo: f64, hi: f64) -> f64 {
        self.rng.gauss(n.mean, n.sd).clamp(lo, hi)
    }

    fn lognormal(&mut self, n: LogNormal) -> f64 {
        self.rng.gauss(n.mu, n.sigma).exp()
    }

    /// Report times from 0 to `duration` at the panel's rate.
    fn times(&mut self, duration: f64) -> Vec<f64> {
        let si = self.profile.sample_interval;
        let mut out = vec![0.0];
        let mut t = 0.0;
        while t < duration {
            t += self.rng.gauss(si.mean, si.sd * 0.3).max(0.002);
            out.push(t.min(duration));
        }
        out
    }

    /// Pressure at each of `n` reports: a ramp to the peak, then a slow sag
    /// toward the lift.
    fn pressures(&mut self, n: usize) -> Vec<f64> {
        let tp = self.profile.tap.clone();
        let p0 = self.normal(tp.start_pressure, 0.05, 0.95);
        let peak = self.normal(tp.peak_pressure, 0.15, 1.0).max(p0);
        let rise = self.normal(tp.rise, 0.05, 0.95);
        let end = self.normal(tp.end_pressure, 0.4, 1.0) * peak;
        (0..n)
            .map(|i| {
                let f = i as f64 / (n.max(2) - 1) as f64;
                let v = if f < rise {
                    p0 + (peak - p0) * (f / rise).powf(0.6)
                } else {
                    peak + (end - peak) * ((f - rise) / (1.0 - rise).max(1e-3)).powf(1.5)
                };
                (v + self.rng.gauss(0.0, 0.006)).clamp(0.02, 1.0)
            })
            .collect()
    }

    /// A finger's samples along `pos(t)` for `duration` seconds from `start`.
    fn finger(
        &mut self,
        start: f64,
        duration: f64,
        mut pos: impl FnMut(f64, &mut Rng) -> Point,
    ) -> Touch {
        let times = self.times(duration);
        let prs = self.pressures(times.len());
        let c = self.profile.contact.clone();
        let angle = self.rng.gauss(c.orientation.mean, c.orientation.sd);
        let ratio = self.normal(c.minor_ratio, 0.4, 1.0);
        // The panel reports a resting finger as perfectly still and only
        // updates the position once it has really moved.
        let still = self.profile.drag.still * self.h;
        let mut shown: Option<Point> = None;
        let samples = times
            .iter()
            .zip(prs)
            .map(|(&t, p)| {
                let raw = pos(t, &mut self.rng);
                let at = match shown {
                    Some(s) if s.dist(raw) < still => s,
                    _ => raw,
                };
                shown = Some(at);
                let major = (c.mean_major
                    + c.slope * (p - c.mean_pressure)
                    + self.rng.gauss(0.0, c.noise * 0.3))
                .max(0.02)
                    * self.h;
                Sample {
                    t: start + t,
                    x: at.x,
                    y: at.y,
                    pressure: p,
                    major,
                    minor: major * (ratio + self.rng.gauss(0.0, 0.02)).clamp(0.3, 1.0),
                    orientation: angle + self.rng.gauss(0.0, c.orientation_jitter),
                }
            })
            .collect();
        Touch {
            samples,
            palm: false,
        }
    }

    /// Where a finger aiming at `target` lands: around the center, spread by
    /// the target's size, and always inside it.
    fn aim(&mut self, target: Rect) -> Point {
        let c = target.center();
        let sd = AIM * target.w.min(target.h);
        let p = Point::new(c.x + self.rng.gauss(0.0, sd), c.y + self.rng.gauss(0.0, sd));
        let m = 0.1;
        Point::new(
            p.x.clamp(target.x + target.w * m, target.x + target.w * (1.0 - m)),
            p.y.clamp(target.y + target.h * m, target.y + target.h * (1.0 - m)),
        )
    }

    /// A tap on `target`. Pass a [`Rect`] for a button, or a [`Point`] for a
    /// spot about a fingertip wide.
    pub fn tap(&mut self, target: impl Into<Rect>) -> Gesture {
        let k = self.step_tempo();
        let hold = (self.lognormal(self.profile.tap.hold) * k).min(0.35);
        let at = self.aim(target.into());
        Gesture {
            fingers: vec![self.finger(0.0, hold, |_, _| at)],
        }
    }

    /// The finger rests on `target` for `seconds`, like holding a button.
    pub fn hold(&mut self, target: impl Into<Rect>, seconds: f64) -> Gesture {
        let at = self.aim(target.into());
        Gesture {
            fingers: vec![self.finger(0.0, seconds, |_, _| at)],
        }
    }

    /// Quick taps one after another, like deploying troops. Gaps between them
    /// come from the profile's bursts, not its ordinary pauses.
    pub fn taps(&mut self, targets: &[Rect]) -> Gesture {
        let k = self.step_tempo();
        let mut fingers = Vec::new();
        let mut t = 0.0;
        for &target in targets {
            let hold = (self.lognormal(self.profile.tap.hold) * k).min(0.35);
            let at = self.aim(target);
            let f = self.finger(t, hold, |_, _| at);
            t = f.end() + (self.lognormal(self.profile.burst_gap) * k).clamp(0.02, 0.3);
            fingers.push(f);
        }
        Gesture { fingers }
    }

    fn stroke(&mut self, start: f64, a: Point, b: Point, k: f64) -> Touch {
        let d = &self.profile.drag;
        let (mu, sigma) = (d.mu, d.sigma);
        let mu = self.rng.gauss(mu.mean, mu.sd);
        let sigma = self.normal(sigma, 0.2, 4.0);
        let time = self.time(a.dist(b), k);
        self.shaped(start, a, b, time, (mu, sigma))
    }

    /// How long a finger rests before a stroke of that length, and how long it then moves.
    fn time(&mut self, length: f64, k: f64) -> (f64, f64) {
        let d = &self.profile.drag;
        let (dwell, dl) = (d.dwell, d.duration);
        let length = (length / self.h).max(1e-3);
        let noise = self.rng.gauss(0.0, dl.noise);
        let duration =
            ((dl.my + dl.slope * (length.ln() - dl.mx) + noise).exp() * k).clamp(0.06, 3.0);
        ((self.lognormal(dwell) * k).min(0.25), duration)
    }

    /// A stroke that takes this `time`, and whose speed over it follows `mu` and `sigma`.
    fn shaped(
        &mut self,
        start: f64,
        a: Point,
        b: Point,
        (dwell, duration): (f64, f64),
        (mu, sigma): (f64, f64),
    ) -> Touch {
        let d = self.profile.drag.clone();
        let bow = self.rng.laplace(d.bow.median, d.bow.scale).clamp(-BOW, BOW);
        // The bend peaks late (where the profile says) and the path leaves the
        // start almost straight: shape s^q (1 - s), scaled to peak at 1.
        let at = self.normal(d.bow_at, 0.3, 0.7);
        let q = at / (1.0 - at);
        let peak = q.powf(q) / (q + 1.0).powf(q + 1.0);
        // Slow sideways wobble (Ornstein-Uhlenbeck), not per-sample jitter.
        let wobble = d.wobble * a.dist(b);
        let hook = d.hook * self.rng.gauss(0.0, 1.0);
        let mut z = 0.0;
        let mut last_t = 0.0;
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let len = a.dist(b).max(1e-9);
        self.finger(start, dwell + duration, move |t, r| {
            let s = progress((t - dwell) / duration, mu, sigma);
            let dt = t - last_t;
            last_t = t;
            if s > 0.0 {
                let decay = (-dt / WOBBLE_TIME).exp();
                z = z * decay + r.gauss(0.0, wobble * (1.0 - decay * decay).sqrt());
            }
            // The early hook peaks around a fifth of the way and fades out.
            let early = s * (1.0 - s).powi(4) / 0.0819;
            let off = bow * s.powf(q) * (1.0 - s) / peak + hook * early + z / len;
            Point::new(a.x + dx * s - dy * off, a.y + dy * s + dx * off)
        })
    }

    /// A drag from `from` toward `to`. Like a real flick it doesn't end
    /// exactly there: it over- or undershoots a little, more on long drags.
    pub fn drag(&mut self, from: Point, to: Point) -> Gesture {
        let (dx, dy) = (to.x - from.x, to.y - from.y);
        let along = self.rng.gauss(0.0, DRAG_END_ALONG);
        let across = self.rng.gauss(0.0, DRAG_END_ACROSS);
        let end = Point::new(
            to.x + dx * along - dy * across,
            to.y + dy * along + dx * across,
        );
        self.drag_exact(from, end)
    }

    /// A drag that ends exactly on `to`, for when the end point matters
    /// (dragging a building onto a tile).
    pub fn drag_exact(&mut self, from: Point, to: Point) -> Gesture {
        let k = self.step_tempo();
        Gesture {
            fingers: vec![self.stroke(0.0, from, to, k)],
        }
    }

    /// A drag that slows down and rests before it lets go, for lists that would roll on. After a
    /// fifth of a second they stay where they are. With less, one drag goes twice as far as the
    /// next.
    pub fn pull(&mut self, from: Point, to: Point) -> Gesture {
        let k = self.step_tempo();
        // It's fastest a bit before the middle.
        let (mu, sigma) = (self.rng.range(-0.95, -0.8), self.rng.range(0.36, 0.44));
        let length = from.dist(to);
        let slower = self.rng.range(1.2, 1.7);
        let (dwell, duration) = self.time(length, k * slower);
        let least = (0.2 + (PULL_TIME - 0.2) * length / self.h) * k * self.rng.range(0.9, 1.15);
        let time = (dwell, duration.clamp(least, 1.6 * least));
        let mut finger = self.shaped(0.0, from, to, time, (mu, sigma));
        // Only its end is told again. With anything in between, even the pressure, the game keeps
        // the last speed.
        if let Some(last) = finger.samples.last().copied() {
            let t = last.t + self.rng.range(0.22, 0.34);
            finger.samples.push(Sample { t, ..last });
        }
        Gesture {
            fingers: vec![finger],
        }
    }

    /// Two fingers around `center`. `zoom` above 1 moves them apart (zoom in),
    /// below 1 together; the finger distance changes by that factor. One hand does it, so both
    /// move at the same time. If one is done long before the other, the game takes it for a drag.
    pub fn pinch(&mut self, center: Point, zoom: f64) -> Gesture {
        let k = self.step_tempo();
        let a = std::f64::consts::FRAC_PI_4 + self.rng.range(-0.6, 0.6);
        let start = self.h
            * if zoom >= 1.0 {
                self.rng.range(0.08, 0.14)
            } else {
                self.rng.range(0.2, 0.3)
            };
        let end = start * zoom;
        let (c, s) = (a.cos(), a.sin());
        let delay = (self.lognormal(self.profile.pinch.second_finger) * k).min(0.12);
        let p = |r: f64, sign: f64| Point::new(center.x + sign * c * r, center.y + sign * s * r);
        let (dwell, duration) = self.time((start - end).abs(), k);
        let duration = duration.clamp(0.3, 0.9);
        let speed = (self.rng.range(-1.35, -1.15), self.rng.range(0.4, 0.5));
        let second = (dwell, duration * self.rng.range(0.94, 1.06));
        // The first one waits for the second.
        let first = (delay + dwell, duration);
        let f1 = self.shaped(0.0, p(start, -1.0), p(end, -1.0), first, speed);
        let f2 = self.shaped(delay, p(start, 1.0), p(end, 1.0), second, speed);
        Gesture {
            fingers: vec![f1, f2],
        }
    }

    /// Any number below `end`, each as likely as the others.
    pub fn below(&mut self, end: usize) -> usize {
        self.rng.below(end)
    }

    /// Seconds to wait before the next action, within [lo, hi], at the
    /// current tempo.
    pub fn pause(&mut self, lo: f64, hi: f64) -> f64 {
        let k = self.tempo.exp();
        (self.lognormal(self.profile.gap) * k).clamp(lo, hi)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn human() -> Human {
        let p: Profile = Profile::default();
        Human::new(p, 720.0, 1)
    }

    #[test]
    fn taps_land_inside_their_target_and_tighter_on_small_ones() {
        let mut h = human();
        let spread = |h: &mut Human, r: Rect| {
            let xs: Vec<f64> = (0..400).map(|_| h.tap(r).fingers[0].samples[0].x).collect();
            assert!(xs.iter().all(|x| *x >= r.x && *x <= r.x + r.w));
            crate::math::sd(&xs)
        };
        let small = spread(&mut h, Rect::new(100.0, 100.0, 30.0, 30.0));
        let big = spread(&mut h, Rect::new(100.0, 100.0, 200.0, 200.0));
        assert!(big > 3.0 * small, "small {small} big {big}");
    }

    #[test]
    fn drags_end_near_the_target_and_exact_drags_on_it() {
        let mut h = human();
        let (a, b) = (Point::new(300.0, 400.0), Point::new(900.0, 300.0));
        let ends: Vec<Point> = (0..300)
            .map(|_| {
                let s = &h.drag(a, b).fingers[0].samples;
                let l = s.last().unwrap();
                Point::new(l.x, l.y)
            })
            .collect();
        let len = a.dist(b);
        let mean_err = ends.iter().map(|e| e.dist(b)).sum::<f64>() / ends.len() as f64;
        assert!(
            mean_err > 0.01 * len && mean_err < 0.1 * len,
            "mean end error {mean_err}"
        );
        let s = &h.drag_exact(a, b).fingers[0].samples;
        assert!(Point::new(s.last().unwrap().x, s.last().unwrap().y).dist(b) < 3.0);
    }

    #[test]
    fn bursts_are_quicker_than_separate_taps() {
        let mut h = human();
        let targets: Vec<Rect> = (0..10)
            .map(|i| Rect::around(Point::new(100.0 + 50.0 * i as f64, 600.0), 40.0))
            .collect();
        let g = h.taps(&targets);
        assert_eq!(g.fingers.len(), 10);
        let gaps: Vec<f64> = g
            .fingers
            .windows(2)
            .map(|w| w[1].start() - w[0].end())
            .collect();
        assert!(gaps.iter().all(|g| *g >= 0.02 && *g <= 0.3));
        let typical_pause = (0..50).map(|_| h.pause(0.0, 60.0)).sum::<f64>() / 50.0;
        assert!(crate::math::mean(&gaps) < typical_pause / 2.0);
    }

    #[test]
    fn pinch_changes_finger_distance_by_the_zoom() {
        let mut h = human();
        for zoom in [0.5, 2.0] {
            let g = h.pinch(Point::new(640.0, 360.0), zoom);
            let d = |i: usize| {
                let (a, b) = (&g.fingers[0].samples, &g.fingers[1].samples);
                let (p, q) = (
                    if i == 0 { a[0] } else { *a.last().unwrap() },
                    if i == 0 { b[0] } else { *b.last().unwrap() },
                );
                (q.x - p.x).hypot(q.y - p.y)
            };
            let ratio = d(1) / d(0);
            assert!(
                (ratio / zoom - 1.0).abs() < 0.05,
                "zoom {zoom} gave {ratio}"
            );
            let ends = [0, 1].map(|i: usize| g.fingers[i].end());
            assert!(
                (ends[0] - ends[1]).abs() < 0.1,
                "one is done early: {ends:?}"
            );
        }
    }

    #[test]
    fn tempo_drifts_slowly() {
        let mut h = human();
        let holds: Vec<f64> = (0..400).map(|_| h.step_tempo()).collect();
        // Neighbours are close, but the factor does wander.
        let jumps = holds
            .windows(2)
            .map(|w| (w[1] / w[0]).ln().abs())
            .fold(0.0, f64::max);
        let range = holds.iter().cloned().fold(0.0, f64::max)
            / holds.iter().cloned().fold(f64::MAX, f64::min);
        assert!(jumps < 0.15 && range > 1.1, "jumps {jumps} range {range}");
    }
}
