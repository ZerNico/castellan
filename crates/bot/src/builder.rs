//! Visits the Builder Base: collects in both of its villages and plays battles.

use std::time::{Duration, Instant};

use coc_device::Error;
use coc_game::Frame;
use coc_vision::builder::{self, Card, Outcome, State};
use coc_vision::upgrades::List;
use coc_vision::{Loot, Resource, Word};
use humantouch::Point;

use crate::config::Builder;
use crate::farm::{LEAST, SIDE};
use crate::known::Ability;
use crate::landing::{self, Landing};
use crate::record;
use crate::report::{Attack, Doing, Event, Village};
use crate::screen::Screen;
use crate::view::View;

/// Both villages of a battle take six minutes at most, with the time to look
/// at them.
const BATTLE: Duration = Duration::from_secs(8 * 60);
/// How many charges make a hero's ability strongest, and below which health it's used
/// with less.
const CHARGED: usize = 3;
const DYING: f64 = 0.3;
/// An ability that works once is used below this health, or after this long.
const HURT: f64 = 0.5;
const LATE: Duration = Duration::from_secs(15);
/// How long an opponent may take to be found.
const LOADS: Duration = Duration::from_secs(25);
/// How many looks in a row have to show new units before looking for a place for them.
const LASTS: usize = 4;
/// How long troops walk before they fight, and between two taps on the same card.
const WALKS: Duration = Duration::from_secs(4);
/// A base this far from the middle of the free part of the screen is moved there, in
/// parts of its height.
const OFF: f64 = 0.04;
/// How often to look at a base that can't be read yet.
const FADES: usize = 5;
/// Places to put units if the base can't be read, from the screen's middle in
/// parts of its height. They have to be outside of the red line, but still on
/// the map.
const PLACES: [f64; 5] = [0.56, 0.48, 0.64, 0.72, 0.4];
/// How far down that is.
const DOWN: f64 = 0.52;

/// What's on a card since it was placed.
#[derive(Clone, Copy)]
struct Camp {
    /// Its card's middle. Cards can't always be counted, the hero's flashes at times.
    at: f64,
    placed: Instant,
    used: Option<Instant>,
}

impl Screen {
    /// One visit, from home to home. Does nothing if there's no boat.
    pub async fn visit_builder_base(&mut self, settings: &Builder) -> Result<(), Error> {
        self.home().await?;
        if !self.sail(false).await? {
            self.log("There's no boat to the Builder Base");
            return Ok(());
        }
        if settings.collect {
            self.collect_builder().await?;
        }
        if settings.boost {
            self.boost().await?;
        }
        for _ in 0..settings.battles {
            self.builder_battle().await?;
        }
        // Last, with what the battles brought.
        for (list, on) in [
            (List::BuilderBuildings, settings.upgrades.buildings.on),
            (List::BuilderArmy, settings.upgrades.research.on),
        ] {
            if on {
                self.upgrade(&settings.upgrades, list).await?;
            }
        }
        self.known.leave_builder_base();
        self.home().await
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

    /// Starts the clock tower's free boost, if it's ready.
    async fn boost(&mut self) -> Result<(), Error> {
        self.builder_home().await?;
        self.zoom_out().await?;
        // It can stand in the second village, too.
        let mut away = false;
        let mut found = self.clock().await?;
        if found.is_none() {
            away = true;
            for _ in 0..2 {
                self.drag_map((0.7, 0.42)).await?;
            }
            found = self.clock().await?;
        }
        if let Some((x, y)) = found {
            self.tap(x, y, 0.03, 0.03).await?;
            self.pause(0.8, 1.3).await;
            let frame = self.device.frame().await?;
            if let Some((x, y)) = builder::free_boost(&frame, &self.known.lettering) {
                self.tap(x, y, 0.06, 0.05).await?;
                self.pause(1.0, 1.6).await;
                let frame = self.device.frame().await?;
                if let Some((x, y)) = builder::confirm_boost(&frame, &self.known.lettering) {
                    self.tap(x, y, 0.1, 0.05).await?;
                    self.pause(1.0, 1.6).await;
                    self.log("Started the clock tower's boost");
                }
            }
            self.builder_home().await?;
        }
        if away {
            for _ in 0..2 {
                self.drag_map((-0.7, -0.42)).await?;
            }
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
        let here = if back { View::BuilderHome } else { View::Home };
        for _ in 0..24 {
            // Nothing is tapped or dragged on any other page.
            let look = self.look().await?;
            if look.view != here {
                if look.view != View::Unknown {
                    self.clear(&look).await?;
                }
                continue;
            }
            if let Some((x, y)) = self.still_boat().await? {
                self.tap(x, y, 0.02, 0.02).await?;
                if self.arrived(back).await? {
                    return Ok(true);
                }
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

    /// Where the boat is, once the map doesn't roll any more.
    async fn still_boat(&mut self) -> Result<Option<(f64, f64)>, Error> {
        let mut last: Option<(f64, f64)> = None;
        for _ in 0..8 {
            let now = builder::boat(&self.device.frame().await?);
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

    /// Drags the map, in parts of the screen's height.
    async fn drag_map(&mut self, (right, down): (f64, f64)) -> Result<(), Error> {
        let (x, y) = (self.width() / 2.0, 0.47 * self.height());
        let (dx, dy) = (right * self.height() / 2.0, down * self.height() / 2.0);
        self.pull(Point::new(x - dx, y - dy), Point::new(x + dx, y + dy))
            .await?;
        self.pause(0.5, 0.9).await;
        Ok(())
    }

    /// Taps every bubble in both villages, and empties the elixir cart.
    async fn collect_builder(&mut self) -> Result<(), Error> {
        self.doing(Doing::Collecting);
        self.zoom_out().await?;
        // So the cart at the shore is in view.
        self.drag_map((-0.35, 0.35)).await?;
        let mut count = self.tap_bubbles().await?;
        // The second village, which not everyone has yet.
        for _ in 0..2 {
            self.drag_map((0.7, 0.42)).await?;
        }
        count += self.tap_bubbles().await?;
        for _ in 0..2 {
            self.drag_map((-0.7, -0.42)).await?;
        }
        if count > 0 {
            self.log(format!("Collected from {count} in the Builder Base"));
        }
        Ok(())
    }

    async fn tap_bubbles(&mut self) -> Result<usize, Error> {
        let frame = self.device.frame().await?;
        let mut found = self.known.bubbles.find(&frame);
        found.retain(|bubble| !bubble.full && bubble.resource != Resource::ClockTower);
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

    /// Plays one battle, both villages of it.
    async fn builder_battle(&mut self) -> Result<(), Error> {
        self.doing(Doing::Attacking);
        let start = Instant::now();
        let (mut fought, mut told) = (false, false);
        // Where to land in this village, the best place last.
        let mut spots: Vec<Landing> = Vec::new();
        let mut camps: Vec<Camp> = Vec::new();
        let mut lasts = 0;
        let mut known = Instant::now();
        while start.elapsed() < BATTLE {
            let look = self.look().await?;
            if look.view != View::Unknown || !builder::cards(&look.frame).is_empty() {
                known = Instant::now();
            }
            match look.view {
                View::BuilderHome if fought => return Ok(()),
                View::BuilderHome => self.go(&look, Word::Battle).await?,
                View::BuilderMenu => {
                    self.go(&look, Word::FindNow).await?;
                    fought = true;
                }
                // Still the same one.
                View::Result if told => self.go(&look, Word::Return).await?,
                View::Result => {
                    told = true;
                    // The numbers count up.
                    self.pause(2.5, 4.0).await;
                    let frame = self.device.frame().await?;
                    let seconds = start.elapsed().as_secs() as u32;
                    match builder::outcome(&frame, &self.known.lettering) {
                        Some(Outcome { damage, gold }) => {
                            self.log(format!("Got {gold} gold, {damage}% in {seconds} s"));
                            self.report(Event::Attacked(Attack {
                                village: Village::Builder,
                                offered: None,
                                gained: Loot {
                                    gold,
                                    elixir: 0,
                                    dark_elixir: None,
                                },
                                damage,
                                seconds,
                            }));
                        }
                        None => self.log("Can't read the result"),
                    }
                    self.go(&look, Word::Return).await?;
                }
                View::Battle | View::Unknown => {
                    let cards = builder::cards(&look.frame);
                    if cards.is_empty() {
                        // Loading, but not forever.
                        if known.elapsed() > LOADS {
                            self.clear(&look).await?;
                            known = Instant::now();
                        }
                        tokio::time::sleep(Duration::from_millis(400)).await;
                        continue;
                    }
                    let ready = count(&cards, State::Ready);
                    if ready == 0 {
                        // The second village is another base.
                        spots.clear();
                        lasts = 0;
                        self.use_abilities(&look.frame, &cards, &mut camps).await?;
                        tokio::time::sleep(Duration::from_millis(300)).await;
                        continue;
                    }
                    if spots.is_empty() {
                        lasts += 1;
                        if lasts < LASTS && !camps.is_empty() {
                            tokio::time::sleep(Duration::from_millis(300)).await;
                            continue;
                        }
                        spots = self.landing().await?;
                    }
                    if let Some(spot) = spots.last().cloned() {
                        if self.place_camps(&cards, &spot).await? {
                            let camp = |card: &Card| Camp {
                                at: card.at.0,
                                placed: Instant::now(),
                                used: None,
                            };
                            camps = cards.iter().map(camp).collect();
                        } else {
                            spots.pop();
                        }
                    }
                }
                // It looks like that while it fades in.
                View::Home => tokio::time::sleep(Duration::from_millis(400)).await,
                _ => self.clear(&look).await?,
            }
        }
        Err(Error::Odd("a Builder Base battle that doesn't end".into()))
    }

    /// Taps the cards whose ability helps now.
    async fn use_abilities(
        &mut self,
        frame: &Frame,
        cards: &[Card],
        camps: &mut [Camp],
    ) -> Result<(), Error> {
        for card in cards {
            let same = |camp: &&mut Camp| (camp.at - card.at.0).abs() < 0.03 * frame.height as f64;
            let Some(camp) = camps.iter_mut().find(same) else {
                continue;
            };
            let since = camp.used.unwrap_or(camp.placed).elapsed();
            if card.state != State::Fighting || since < WALKS {
                continue;
            }
            let now = if card.hero {
                card.charges == CHARGED || (card.charges > 0 && card.health < DYING)
            } else {
                let name = self.known.units.builder_name(frame, card.at.0);
                match name.and_then(|name| self.known.abilities.get(name)) {
                    Some(Ability::Once) => {
                        camp.used.is_none() && (card.health < HURT || since > LATE)
                    }
                    Some(Ability::Again(rest)) => camp.used.is_none() || since > *rest,
                    // What's better depends on the base, so it's up to scripts.
                    Some(Ability::Switch) | None => false,
                }
            };
            if now {
                self.tap(card.at.0, card.at.1, 0.06, 0.06).await?;
                self.pause(0.1, 0.3).await;
                camp.used = Some(Instant::now());
            }
        }
        Ok(())
    }

    /// Where to put the units on the base in view, the best place last. Moves it to the
    /// middle first, so all of its sides can be used.
    async fn landing(&mut self) -> Result<Vec<Landing>, Error> {
        let size = (self.width(), self.height());
        let mut spots = Vec::new();
        self.zoom_out().await?;
        let mut moved = false;
        // It fades in.
        for look in 1..=FADES {
            self.pause(0.8, 1.4).await;
            let frame = self.device.frame().await?;
            let found = self.known.find_in_builder_base(&frame, LEAST, SIDE);
            let (found, kinds) = found.map_err(|e| Error::Odd(format!("no detector: {e}")))?;
            let off = landing::off(&found, kinds, size);
            spots = landing::spots(&found, kinds, size);
            if let Some((right, down)) = off.filter(|_| !moved) {
                moved = true;
                if right.hypot(down) > OFF {
                    self.drag_map((-2.0 * right, -2.0 * down)).await?;
                    continue;
                }
            }
            if !spots.is_empty() {
                break;
            }
            if look == FADES {
                record::keep("unread", &frame);
            }
        }
        let (w, h) = (self.width(), self.height());
        if spots.is_empty() {
            self.log("Can't read this base");
            let side = if self.random(2) == 0 { -1.0 } else { 1.0 };
            let at = |side: f64| PLACES.map(|far| vec![(w / 2.0 + side * far * h, DOWN * h)]);
            spots = [at(side), at(-side)].concat();
        }
        spots.reverse();
        Ok(spots)
    }

    /// Places all that's ready, one after the other on each place of a landing. The
    /// first card, which is the hero's, goes in the middle and draws the fire.
    /// `false` if it can't be placed there.
    async fn place_camps(&mut self, cards: &[Card], landing: &Landing) -> Result<bool, Error> {
        let ready: Vec<Card> = cards
            .iter()
            .filter(|c| c.state == State::Ready)
            .copied()
            .collect();
        for (i, card) in ready.iter().enumerate() {
            self.tap(card.at.0, card.at.1, 0.06, 0.06).await?;
            self.pause(0.15, 0.4).await;
            let (x, y) = landing[i % landing.len()];
            self.tap(x, y, 0.04, 0.04).await?;
            self.pause(0.2, 0.5).await;
            if i == 0 {
                let now = builder::cards(&self.device.frame().await?);
                if count(&now, State::Ready) >= ready.len() {
                    return Ok(false);
                }
                if card.hero {
                    self.pause(1.0, 1.8).await;
                }
            }
        }
        Ok(true)
    }
}

fn count(cards: &[Card], state: State) -> usize {
    cards.iter().filter(|card| card.state == state).count()
}
