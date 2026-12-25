//! Follows our units through a battle: from where they landed, only to where
//! they can have got since. Other things that move aren't taken for units.

use std::collections::HashMap;
use std::time::Duration;

use coc_game::{Building, Frame};
use coc_vision::Base;
use coc_vision::pixels::motion::Before;

use crate::attack::plan;
use crate::attack::support::GROUP;

/// The fastest units walk this many tiles a second.
const SPEED: f64 = 4.0;
/// How far a group's middle can jump, because units join or fall, in tiles.
const JUMP: f64 = 3.0;
/// How long a group is remembered when nothing moves there, like frozen units.
const REMEMBERED: Duration = Duration::from_secs(6);
/// How many groups are told apart.
const MOST: usize = 5;
/// A building is gone when it looks like that so often. Units can walk in front of it.
const GONE: u32 = 2;

pub struct Track {
    before: Before,
    /// Where units were, on the map, and when they were seen last.
    known: Vec<((f64, f64), Duration)>,
    /// How many looks in a row each building was gone, by where it is.
    gone: HashMap<(i32, i32), u32>,
}

/// What a battle looks like at the moment.
pub struct Scene<'a> {
    /// Where units are now, on the map, the largest group first.
    pub groups: Vec<(f64, f64)>,
    pub standing: Vec<&'a Building>,
}

impl Track {
    /// `landed` are the places units were put on, at the time 0.
    pub fn new(before: Before, landed: impl IntoIterator<Item = (f64, f64)>) -> Self {
        let known = landed.into_iter().map(|place| (place, Duration::ZERO));
        Self {
            before,
            known: known.collect(),
            gone: HashMap::new(),
        }
    }

    /// More units landed.
    pub fn land(&mut self, places: impl IntoIterator<Item = (f64, f64)>, now: Duration) {
        self.known
            .extend(places.into_iter().map(|place| (place, now)));
    }

    /// Looks at three frames a short time apart. Has to be called every second
    /// or so, otherwise units can be anywhere.
    pub fn look<'a>(&mut self, frames: &[Frame], base: &'a Base, now: Duration) -> Scene<'a> {
        let [first, second, third] = frames else {
            return Scene {
                groups: Vec::new(),
                standing: base.buildings.iter().collect(),
            };
        };
        let [first, second, third] = [first, second, third].map(|f| self.before.steady(f));
        let grid = &base.grid;
        let standing: Vec<&Building> = base
            .buildings
            .iter()
            .filter(|b| {
                let gone = self.gone.entry((b.a, b.b)).or_default();
                *gone = match self.before.stands(&third, grid, b) {
                    true => 0,
                    false => *gone + 1,
                };
                *gone < GONE
            })
            .collect();
        // Defenses turn and fire.
        let defenses = standing.iter().filter(|b| plan::danger(&b.name) > 0.0);
        let still: Vec<Building> = defenses.map(|b| (*b).clone()).collect();
        let motion = self.before.motion([&first, &second, &third], grid, &still);
        let found = motion.map(|motion| motion.groups(GROUP * grid.tile, MOST));
        let found = found.unwrap_or_default().into_iter();
        let found = found.map(|(x, y)| grid.tile(x, y)).collect();
        Scene {
            groups: self.follow(found, now),
            standing,
        }
    }

    /// Whether the building in the middle of which a place is still stands. `true` if there was
    /// none.
    pub fn stands(&self, frame: &Frame, base: &Base, place: (f64, f64)) -> bool {
        let half = |b: &Building| f64::from(b.size) / 2.0;
        let is = |b: &&Building| {
            let middle = (f64::from(b.a) + half(b), f64::from(b.b) + half(b));
            (middle.0 - place.0).hypot(middle.1 - place.1) < 0.5
        };
        let frame = self.before.steady(frame);
        let building = base.buildings.iter().find(is);
        building.is_none_or(|building| self.before.stands(&frame, &base.grid, building))
    }

    /// Keeps the groups that can be units that were known.
    fn follow(&mut self, mut found: Vec<(f64, f64)>, now: Duration) -> Vec<(f64, f64)> {
        let apart = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).hypot(a.1 - b.1);
        found.retain(|place| {
            self.known.iter().any(|(known, seen)| {
                let reach = JUMP + SPEED * now.saturating_sub(*seen).as_secs_f64();
                apart(*known, *place) < reach
            })
        });
        self.known.retain(|(known, seen)| {
            now.saturating_sub(*seen) < REMEMBERED
                && !found.iter().any(|place| apart(*known, *place) < GROUP)
        });
        self.known.extend(found.iter().map(|place| (*place, now)));
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_units_but_nothing_that_appears_elsewhere() {
        let frame = Frame::new(4, 4, vec![0; 48]);
        let before = Before::new(vec![frame; 3], &[false; 16]).unwrap();
        let mut track = Track::new(before, [(0.0, 0.0)]);
        let second = Duration::from_secs;
        let far = (20.0, 20.0);
        assert_eq!(track.follow(vec![far, (4.0, 0.0)], second(1)), [(4.0, 0.0)]);
        assert_eq!(track.follow(vec![far, (8.0, 1.0)], second(2)), [(8.0, 1.0)]);
        // Not seen for a moment.
        assert!(track.follow(vec![far], second(3)).is_empty());
        assert_eq!(track.follow(vec![(10.0, 2.0)], second(4)), [(10.0, 2.0)]);
        // All gone, so nothing can come back.
        assert!(track.follow(vec![], second(12)).is_empty());
        assert!(track.follow(vec![(10.0, 2.0)], second(13)).is_empty());
    }
}
