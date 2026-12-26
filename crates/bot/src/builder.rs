//! Visits the Builder Base: collects in both of its villages and plays battles.

mod army;
pub(crate) mod battle;
pub mod landing;
pub(crate) mod script;

use std::time::{Duration, Instant};

use coc_device::Error;
use coc_game::Frame;
use coc_vision::Resource;
use coc_vision::screens::bubbles::Bubble;
use coc_vision::screens::builder;
use coc_vision::screens::upgrades::List;
use coc_vision::screens::windows::FREE_BOOST;
use humantouch::Point;
use tracing::{info, warn};

use crate::chores::Still;
use crate::chores::upgrading::Wanted;
use crate::config::Builder;
use crate::report::{Doing, Event, Village};
use crate::screen::Screen;
use crate::screen::view::View;

/// After how many battles for the Clan Games to look whether the challenge is done.
const LOOK: u32 = 3;
/// More than any star bonus takes.
const MOST: u32 = 12;

/// The two villages of the Builder Base.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    First,
    /// Not everyone has it yet.
    Second,
}

impl Screen {
    /// One visit, from home to home. `script` plays the
    /// battles instead of the bot.
    pub async fn visit_builder_base(
        &mut self,
        settings: &Builder,
        script: Option<&str>,
        still: Still<'_>,
    ) -> Result<(), Error> {
        self.home().await?;
        if !self.sail(false).await? {
            info!("Found no boat to the Builder Base");
            return self.home().await;
        }
        // Where a clock tower may be ready.
        let clocks = if settings.collect {
            self.collect_builder().await?
        } else {
            vec![Stage::First, Stage::Second]
        };
        // First, because what battles bring is lost while the storages are full.
        let upgraded = self.builder_upgrades(settings, still).await;
        let upgraded = self.goes_on("Upgrading", upgraded).await?;
        // It speeds up what was just started, too.
        if settings.boost && !clocks.is_empty() {
            self.boost(&clocks).await?;
        }
        let fought = self.builder_battles(settings, script, still).await;
        let fought = self.goes_on("A battle", fought).await?;
        // And again with what they brought.
        let more = upgraded.is_ok() && !matches!(fought, Ok(0));
        let again = if more {
            let again = self.builder_upgrades(settings, still).await;
            self.goes_on("Upgrading", again).await?
        } else {
            Ok(())
        };
        self.stored().await?;
        self.look_at_builder_works().await?;
        self.home().await?;
        match fought? {
            // Without battles nothing is repeated by trying again.
            0 => upgraded.and(again),
            _ => Ok(()),
        }
    }

    /// One part of a visit doesn't need the others. An error if nothing can go on.
    async fn goes_on<T>(
        &mut self,
        what: &str,
        done: Result<T, Error>,
    ) -> Result<Result<T, Error>, Error> {
        match done {
            Err(e @ (Error::Told(_) | Error::Lost(_))) => Err(e),
            Err(e) => {
                warn!("{what} in the Builder Base went wrong: {e}");
                self.builder_home().await?;
                Ok(Err(e))
            }
            done => Ok(done),
        }
    }

    async fn builder_upgrades(
        &mut self,
        settings: &Builder,
        still: Still<'_>,
    ) -> Result<(), Error> {
        let upgrades = &settings.upgrades;
        for (list, choice) in [
            (List::BuilderBuildings, &upgrades.buildings),
            (List::BuilderArmy, &upgrades.research),
        ] {
            let walls = list == List::BuilderBuildings && upgrades.walls.on;
            if !choice.on && !walls {
                continue;
            }
            self.upgrade(Wanted {
                list,
                choice,
                settings: upgrades,
                keep: settings.keep,
                only_walls: false,
                still,
            })
            .await?;
        }
        Ok(())
    }

    /// How many it played.
    async fn builder_battles(
        &mut self,
        settings: &Builder,
        script: Option<&str>,
        still: Still<'_>,
    ) -> Result<u32, Error> {
        let mut battles = 0;
        while still() && self.wants_battle(settings, battles).await? {
            if let Some(army) = &settings.army {
                self.set_builder_army(army).await?;
            }
            self.builder_battle(script).await?;
            battles += 1;
        }
        Ok(battles)
    }

    /// Whether to play another battle after some in this visit.
    async fn wants_battle(&mut self, settings: &Builder, battles: u32) -> Result<bool, Error> {
        if self.notes.challenge == Some(Village::Builder) {
            return Ok(battles < LOOK);
        }
        if !settings.star_bonus {
            return Ok(battles < settings.battles);
        }
        self.builder_home().await?;
        let frame = self.device.frame().await?;
        Ok(battles < MOST && builder::has_bonus(&frame, &self.known.lettering))
    }

    /// Closes everything that's over the Builder Base.
    pub async fn builder_home(&mut self) -> Result<(), Error> {
        for turn in 1..=20 {
            let look = self.look().await?;
            match look.view {
                View::BuilderHome => return Ok(()),
                // It may just be fading in.
                View::Unknown if turn % 5 > 0 => {
                    tokio::time::sleep(Duration::from_millis(500)).await;
                }
                View::Home => break,
                _ => self.clear(&look).await?,
            }
        }
        Err(Error::Odd("not in the Builder Base any more".into()))
    }

    /// Starts the clock tower's free boost, if it's ready in one of these.
    async fn boost(&mut self, clocks: &[Stage]) -> Result<(), Error> {
        self.builder_home().await?;
        self.zoom_out().await?;
        let mut found = None;
        if clocks.contains(&Stage::First) {
            found = self.clock().await?;
        }
        let away = found.is_none() && clocks.contains(&Stage::Second);
        if away {
            self.go_to(Stage::Second).await?;
            found = self.clock().await?;
        }
        if let Some((x, y)) = found {
            self.tap(x, y, 0.03, 0.03).await?;
            self.pause(0.8, 1.3).await;
            let frame = self.device.frame().await?;
            if let Some((x, y)) = builder::free_boost(&frame, &self.known.lettering) {
                self.tap(x, y, 0.06, 0.05).await?;
                if self.use_opened(&FREE_BOOST).await? {
                    info!("Started the clock tower's boost");
                }
            }
            self.builder_home().await?;
        }
        if away {
            self.go_to(Stage::First).await?;
        }
        Ok(())
    }

    /// The bubble over a clock tower that's ready.
    async fn clock(&mut self) -> Result<Option<(f64, f64)>, Error> {
        let bubbles = self.known.bubbles.find(&self.device.frame().await?);
        let clock = bubbles.iter().find(|b| b.resource == Resource::ClockTower);
        Ok(clock.map(|b| (b.at.0 as f64, b.at.1 as f64)))
    }

    /// Takes the boat to the other side. `back` if it goes home. `false` if
    /// there's no boat.
    pub async fn sail(&mut self, back: bool) -> Result<bool, Error> {
        self.zoom_out().await?;
        // Where to drag until it's in view: it's at the bottom left at home. In
        // the Builder Base it's at the top right, and the second village lies
        // further to the left and above.
        let drags: &[(f64, f64)] = if back {
            &[
                (-0.35, 0.3),
                (-0.1, 0.2),
                (-0.7, -0.42),
                (-0.35, 0.14),
                (-0.7, -0.42),
                (-0.35, 0.3),
            ]
        } else {
            &[(0.35, -0.3), (0.2, 0.2)]
        };
        let (mut left, mut again) = (drags.iter(), true);
        // Whether the boat was just tapped, and nothing came of it.
        let mut failed = false;
        let (here, there) = if back {
            (View::BuilderHome, View::Home)
        } else {
            (View::Home, View::BuilderHome)
        };
        for _ in 0..24 {
            // Nothing is tapped or dragged on any other page.
            let look = self.look().await?;
            if look.view == there {
                self.tell_village(back).await?;
                return Ok(true);
            }
            if look.view != here {
                if look.view != View::Unknown {
                    self.clear(&look).await?;
                }
                continue;
            }
            // One that can't be tapped here may be somewhere better.
            let boat = match failed {
                true => None,
                false => self.still_place(builder::boat).await?,
            };
            failed = false;
            if let Some((x, y)) = boat {
                self.tap(x, y, 0.02, 0.02).await?;
                if self.arrived(back).await? {
                    self.tell_village(back).await?;
                    return Ok(true);
                }
                failed = true;
            } else if let Some(by) = left.next() {
                self.drag_map(*by).await?;
            } else if again {
                // Sometimes a pinch does nothing, and then the boat is too large.
                self.zoom_out().await?;
                (left, again) = (drags.iter(), false);
            } else {
                break;
            }
        }
        Ok(false)
    }

    /// Tells which village it is now, and what it has.
    async fn tell_village(&mut self, home: bool) -> Result<(), Error> {
        let village = if home {
            Village::Home
        } else {
            Village::Builder
        };
        self.report(Event::Arrived(village));
        self.forget_zoom();
        self.stored().await?;
        Ok(())
    }

    /// Where something is that moves with the map, once that doesn't roll any more.
    pub(crate) async fn still_place(
        &mut self,
        place: fn(&Frame) -> Option<(f64, f64)>,
    ) -> Result<Option<(f64, f64)>, Error> {
        let mut last: Option<(f64, f64)> = None;
        for _ in 0..8 {
            let now = place(&self.device.frame().await?);
            let (Some(now), before) = (now, last) else {
                return Ok(None);
            };
            if before.is_some_and(|b| (b.0 - now.0).hypot(b.1 - now.1) < 2.0) {
                return Ok(Some(now));
            }
            last = Some(now);
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
        Ok(None)
    }

    async fn arrived(&mut self, back: bool) -> Result<bool, Error> {
        let there = if back { View::Home } else { View::BuilderHome };
        let (start, mut left) = (Instant::now(), false);
        // It takes a moment to leave, and then some seconds to load.
        while start.elapsed() < Duration::from_secs(if left { 25 } else { 6 }) {
            tokio::time::sleep(Duration::from_millis(500)).await;
            let view = self.look().await?.view;
            if view == there {
                self.pause(0.8, 1.6).await;
                return Ok(true);
            }
            left |= view == View::Unknown;
        }
        Ok(false)
    }

    /// Moves the view from one village to the other. The second lies to the left and above, and
    /// one drag is enough.
    async fn go_to(&mut self, stage: Stage) -> Result<(), Error> {
        let way = if stage == Stage::Second { 1.0 } else { -1.0 };
        self.drag_map((0.85 * way, 0.45 * way)).await
    }

    /// Drags the map, in parts of the screen's height.
    pub(crate) async fn drag_map(&mut self, (right, down): (f64, f64)) -> Result<(), Error> {
        // Nobody puts the finger down on the same spot each time, or goes exactly as far.
        let mut about = |most: f64| (self.random(201) as f64 / 100.0 - 1.0) * most;
        let (off, far) = ((about(0.08), about(0.05)), 1.0 + about(0.06));
        let (x, y) = (
            self.width() / 2.0 + off.0 * self.height(),
            (0.47 + off.1) * self.height(),
        );
        let (dx, dy) = (
            far * right * self.height() / 2.0,
            far * down * self.height() / 2.0,
        );
        self.pull(Point::new(x - dx, y - dy), Point::new(x + dx, y + dy))
            .await?;
        self.pause(0.5, 0.9).await;
        Ok(())
    }

    /// Taps every bubble in both villages, and empties the elixir cart. Where a clock tower is
    /// ready.
    async fn collect_builder(&mut self) -> Result<Vec<Stage>, Error> {
        self.doing(Doing::Collecting);
        self.zoom_out().await?;
        // So the cart at the shore is in view.
        self.drag_map((-0.35, 0.35)).await?;
        let (mut count, mut clocks) = (0, Vec::new());
        for stage in [Stage::First, Stage::Second] {
            if stage == Stage::Second {
                self.go_to(stage).await?;
            }
            if self.clock().await?.is_some() {
                clocks.push(stage);
            }
            count += self.tap_bubbles().await?;
        }
        self.go_to(Stage::First).await?;
        if count > 0 {
            info!("Collected from {count} in the Builder Base");
        }
        Ok(clocks)
    }

    async fn tap_bubbles(&mut self) -> Result<usize, Error> {
        let frame = self.device.frame().await?;
        let found = to_collect(self.known.bubbles.find(&frame), builder::full(&frame));
        for bubble in &found {
            let (x, y) = bubble.at;
            self.tap(x as f64, y as f64, 0.03, 0.03).await?;
            self.pause(0.4, 0.8).await;
            // The cart has the same bubble, but opens a window.
            if bubble.resource == Resource::BuilderElixir {
                let look = self.look().await?;
                if look.view != View::BuilderHome {
                    self.clear(&look).await?;
                }
            }
        }
        Ok(found.len())
    }
}

/// The bubbles that are worth a tap. A red one says that the storages are full, but the cart's is also
/// red once the cart itself is, and then it stays that way until someone empties it.
pub fn to_collect(mut found: Vec<Bubble>, [_, elixir]: [bool; 2]) -> Vec<Bubble> {
    found.retain(|bubble| match bubble.resource {
        Resource::ClockTower => false,
        Resource::BuilderElixir => !bubble.full || !elixir,
        _ => !bubble.full,
    });
    found
}
