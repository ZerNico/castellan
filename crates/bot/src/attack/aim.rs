//! Where a spell hits the most, and which defenses have someone to shoot at.

use std::collections::HashMap;
use std::time::Duration;

use coc_script::Square;

use crate::known::facts::{AllFacts, Facts};

/// Taps miss by a bit, so a spell reaches so many tiles less than it could.
const MISSES: f64 = 0.4;
/// How far apart the places are that are tried, in tiles.
const STEP: f64 = 0.25;
/// Units can't be seen for a moment, so a defense stays busy for this long.
const UNSEEN: Duration = Duration::from_secs(2);

/// How far a place is from a building's ground.
fn apart((x, y): (f64, f64), building: &Square) -> f64 {
    let half = building.size / 2.0;
    let out = |a: f64, b: f64| ((a - b).abs() - half).max(0.0);
    out(x, building.x).hypot(out(y, building.y))
}

/// Whether a spell with a radius that's cast on a place hits a building.
pub fn hits(radius: f64, place: (f64, f64), building: &Square) -> bool {
    apart(place, building) <= radius - MISSES
}

/// The place where a spell hits its target and the most `others`, the closest one to the target
/// if there are several. Only where it `can` be cast.
pub fn cover(
    radius: f64,
    target: &Square,
    others: &[Square],
    can: impl Fn((f64, f64)) -> bool,
) -> (f64, f64) {
    let middle = (target.x, target.y);
    let far = target.size / 2.0 + radius;
    let steps = (far / STEP) as i32;
    let near: Vec<&Square> = others
        .iter()
        .filter(|other| apart(middle, other) < 2.0 * far)
        .collect();
    let tried = (-steps..=steps).flat_map(|a| (-steps..=steps).map(move |b| (a, b)));
    let tried = tried.map(|(a, b)| {
        (
            middle.0 + f64::from(a) * STEP,
            middle.1 + f64::from(b) * STEP,
        )
    });
    let best = tried
        .filter(|place| hits(radius, *place, target) && can(*place))
        .map(|place| {
            let count = near.iter().filter(|other| hits(radius, place, other));
            let off = (place.0 - middle.0).hypot(place.1 - middle.1);
            (count.count(), off, place)
        })
        .max_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)));
    best.map_or(middle, |(_, _, place)| place)
}

/// Since when defenses have units in reach, by where they are.
#[derive(Debug, Default)]
pub struct Busy(HashMap<(i32, i32), (Duration, Duration)>);

impl Busy {
    fn key((x, y): (f64, f64)) -> (i32, i32) {
        ((2.0 * x).round() as i32, (2.0 * y).round() as i32)
    }

    /// Looks at the standing buildings by their names and middles, and at the units by their
    /// places and whether they fly.
    pub fn look<'a>(
        &mut self,
        buildings: impl IntoIterator<Item = (&'a str, (f64, f64))>,
        units: &[((f64, f64), bool)],
        facts: &AllFacts,
        now: Duration,
    ) {
        let reaches = |facts: &Facts, at: (f64, f64)| {
            units.iter().any(|(unit, flies)| {
                let hits = if *flies { facts.air } else { facts.ground };
                hits && (unit.0 - at.0).hypot(unit.1 - at.1) <= facts.range
            })
        };
        for (name, at) in buildings {
            if facts.get(name).is_some_and(|facts| reaches(facts, at)) {
                self.0.entry(Self::key(at)).or_insert((now, now)).1 = now;
            }
        }
        self.0
            .retain(|_, (_, seen)| now.saturating_sub(*seen) <= UNSEEN);
    }

    /// For how many seconds the building with its middle there had units in reach.
    pub fn seconds(&self, at: (f64, f64), now: Duration) -> f64 {
        let since = self.0.get(&Self::key(at)).map(|(since, _)| *since);
        since.map_or(0.0, |since| now.saturating_sub(since).as_secs_f64())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x: f64, y: f64, size: f64) -> Square {
        Square { x, y, size }
    }

    #[test]
    fn a_freeze_covers_its_target_and_the_most_others() {
        let inferno = square(10.0, 10.0, 2.0);
        // Alone, it's cast right on it.
        assert_eq!(cover(3.5, &inferno, &[inferno], |_| true), (10.0, 10.0));
        // Two to the right are more than one to the left, and all three are too far apart.
        let left = square(3.0, 10.0, 3.0);
        let right = [square(16.0, 8.0, 3.0), square(16.0, 12.0, 3.0)];
        let place = cover(3.5, &inferno, &[inferno, left, right[0], right[1]], |_| {
            true
        });
        assert!(hits(3.5, place, &inferno), "{place:?}");
        assert!(right.iter().all(|one| hits(3.5, place, one)), "{place:?}");
        // Never without the target, however many there are elsewhere.
        let far = [square(30.0, 10.0, 3.0), square(30.0, 13.0, 3.0)];
        assert_eq!(cover(3.5, &inferno, &far, |_| true), (10.0, 10.0));
        // Not where nobody can tap.
        let place = cover(3.5, &inferno, &right, |(x, _)| x <= 10.0);
        assert!(place.0 <= 10.0);
    }

    #[test]
    fn a_defense_is_busy_while_it_can_shoot() {
        let facts = |air| Facts {
            kind: "defense",
            range: 9.0,
            air,
            ground: true,
        };
        let all = AllFacts::from([
            ("Inferno".into(), facts(true)),
            ("Cannon".into(), facts(false)),
        ]);
        let base = [("Inferno", (0.0, 0.0)), ("Cannon", (1.0, 0.0))];
        let second = Duration::from_secs;
        let mut busy = Busy::default();
        let dragon = [((5.0, 0.0), true)];
        busy.look(base, &dragon, &all, second(1));
        busy.look(base, &dragon, &all, second(3));
        assert_eq!(busy.seconds((0.0, 0.0), second(3)), 2.0);
        // It doesn't shoot at what flies.
        assert_eq!(busy.seconds((1.0, 0.0), second(3)), 0.0);
        // Not seen for a moment, and then really gone.
        busy.look(base, &[], &all, second(4));
        assert_eq!(busy.seconds((0.0, 0.0), second(4)), 3.0);
        busy.look(base, &[], &all, second(6));
        assert_eq!(busy.seconds((0.0, 0.0), second(6)), 0.0);
    }
}
