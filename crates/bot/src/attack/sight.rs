//! What the bot sees of a battle: where its units are and which buildings stand. Its own
//! attacks and scripts both look through this.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use coc_device::Error;
use coc_game::Frame;
use coc_vision::Base;
use coc_vision::models::fighters::Finds;
use coc_vision::pixels::motion::Before;
use coc_vision::screens::cards::{CASTLE, Kind};

use crate::attack::bar::{Bar, Slot};
use crate::attack::farm::Farm;
use crate::attack::follow::{Field, Follow, Unit};
use crate::attack::track::{Scene, Track};
use crate::known::Known;
use crate::report::{Event, Spot};

/// Taps of one group follow each other after about this long.
const TAPS: Duration = Duration::from_millis(200);

pub struct Sight {
    since: Instant,
    /// Sees what moves and which buildings stand, not which unit is where.
    track: Option<Track>,
    /// Follows every unit with a model, which takes more time.
    follow: Option<Follow>,
    pub field: Field,
}

impl Sight {
    /// `calm` are some pictures from before anything was placed. Without `units` it's only
    /// movement that tells where units are.
    pub fn new(known: &Known, base: &Base, calm: Vec<Frame>, units: bool) -> Self {
        let before = calm.last().filter(|_| units);
        let follow = before.map(|before| {
            let kinds = known.fighters.kinds();
            Follow::new(base.grid, before, kinds, known.walks.clone())
        });
        Self {
            since: Instant::now(),
            track: Before::new(calm, &base.hud).map(|before| Track::new(before, [])),
            follow,
            field: Field::default(),
        }
    }

    pub fn finds_units(&self) -> bool {
        self.follow.is_some()
    }

    /// Units were just put on places, one after the other.
    pub fn placed(&mut self, slot: &Slot, places: &[(f64, f64)]) {
        let now = self.since.elapsed();
        if let Some(track) = &mut self.track {
            track.land(places.iter().copied(), now);
        }
        // Who comes out of the castle isn't known.
        let name = slot.name.as_ref().filter(|name| *name != CASTLE);
        if let (Some(follow), Some(name)) = (&mut self.follow, name) {
            for (place, later) in places.iter().zip((0..places.len() as u32).rev()) {
                follow.placed(name, *place, now.saturating_sub(TAPS * later));
            }
        }
    }

    /// A card tells how many of a unit were placed at most, some taps may have missed.
    pub fn at_most(&mut self, unit: &str, most: usize) {
        if let Some(follow) = &mut self.follow {
            follow.at_most(unit, most);
        }
    }

    /// Finds the units in a frame.
    fn find(&mut self, known: &mut Known, bar: &Bar, frame: &Frame, now: Duration) -> Finding {
        let Some(follow) = &mut self.follow else {
            return Ok(());
        };
        let heroes = bar.slots.iter().filter(|slot| slot.kind == Kind::Hero);
        let mut levels = HashMap::new();
        for hero in heroes.filter(|hero| bar.health(frame, hero).is_some()) {
            let Some(name) = &hero.name else { continue };
            follow.lives(name);
            levels.extend(hero.level.map(|level| (name.clone(), level)));
        }
        follow.find_tags(&known.signs, frame, &levels, now);
        self.field = follow.look(&mut known.fighters, frame, now)?;
        Ok(())
    }

    /// The buildings that stand and what moves, from three frames a short time apart.
    pub fn scene<'a>(&mut self, frames: &[Frame], base: &'a Base) -> Scene<'a> {
        let now = self.since.elapsed();
        let all = || Scene {
            groups: Vec::new(),
            standing: base.buildings.iter().collect(),
        };
        let track = self.track.as_mut();
        let mut scene = track.map_or_else(all, |track| track.look(frames, base, now));
        if self.follow.is_some() {
            scene.groups = self.field.groups.iter().map(|group| group.place).collect();
        }
        scene
    }

    /// See `Track::stands`.
    pub fn stands(&self, frame: &Frame, base: &Base, place: (f64, f64)) -> bool {
        let track = self.track.as_ref();
        track.is_none_or(|track| track.stands(frame, base, place))
    }

    /// Where units are on a screen of this size.
    fn spots(&self, base: &Base, (width, height): (usize, usize)) -> Vec<Spot> {
        let spot = |unit: &Unit| {
            let (x, y) = base.grid.screen(unit.place.0, unit.place.1);
            Spot {
                name: unit.name.clone(),
                ours: unit.ours,
                x: x / width as f64,
                y: y / height as f64,
            }
        };
        self.field.units.iter().map(spot).collect()
    }
}

type Finding = Result<(), Box<dyn std::error::Error + Send + Sync>>;

impl Farm {
    /// Takes some pictures and finds the units in the last one. The others show what moves,
    /// half a second is best.
    pub(crate) async fn see(&mut self, base: &Base, bar: &Bar) -> Result<Vec<Frame>, Error> {
        let mut frames: Vec<Frame> = Vec::new();
        let mut now = Duration::ZERO;
        for _ in 0..3 {
            if let (Some(sight), Some(frame)) = (&mut self.sight, frames.last())
                && let Some(follow) = &mut sight.follow
            {
                follow.glance(frame, now);
            }
            now = self
                .sight
                .as_ref()
                .map_or(now, |sight| sight.since.elapsed());
            frames.extend(self.screen.frames(1).await?);
        }
        if let (Some(sight), Some(frame)) = (&mut self.sight, frames.last())
            && sight.finds_units()
        {
            let found = sight.find(&mut self.screen.known, bar, frame, now);
            found.map_err(|e| Error::Odd(format!("can't find units: {e}")))?;
            let spots = sight.spots(base, (frame.width, frame.height));
            self.screen.report(Event::Units(spots));
        }
        Ok(frames)
    }

    /// The battle is over, or nobody looks any more.
    pub(crate) fn stop_seeing(&mut self) {
        self.sight = None;
        self.screen.report(Event::Units(Vec::new()));
    }

    /// Units were put on places.
    pub(crate) fn placed(&mut self, slot: &Slot, places: &[(f64, f64)]) {
        self.note("place", slot, places);
        if let Some(sight) = &mut self.sight {
            sight.placed(slot, places);
        }
    }
}
