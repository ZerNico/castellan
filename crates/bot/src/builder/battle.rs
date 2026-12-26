//! A battle in the Builder Base: two villages one after the other, with what's left of the
//! same troops.

use std::time::{Duration, Instant};

use coc_device::Error;
use coc_game::Frame;
use coc_vision::screens::builder::{self, Card, Outcome, State};
use coc_vision::{Loot, Word};
use serde_json::json;
use tracing::{info, warn};

use crate::attack::farm::{LEAST, SIDE};
use crate::builder::landing::{self, Ground, Landing};
use crate::known::Ability;
use crate::record::{self, Recording};
use crate::report::{Attack, Doing, Event, Village};
use crate::screen::Screen;
use crate::screen::view::View;

/// Both villages of a battle take six minutes at most, with the time to look
/// at them.
pub(crate) const BATTLE: Duration = Duration::from_secs(8 * 60);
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
pub(crate) const LASTS: usize = 4;
/// How long troops walk before they fight, and between two taps on the same card.
const WALKS: Duration = Duration::from_secs(4);
/// A base this far from the middle of the free part of the screen is moved there, in
/// parts of its height.
const OFF: f64 = 0.04;
/// How often to look at a base that can't be read yet.
const FADES: usize = 5;
/// How often to tap for all units of a card.
const TAPS: usize = 3;
/// Places to put units if the base can't be read, from the screen's middle in
/// parts of its height. They have to be outside of the red line, but still on
/// the map.
const PLACES: [f64; 5] = [0.56, 0.48, 0.64, 0.72, 0.4];
/// How far down that is.
const DOWN: f64 = 0.52;

/// How far the same card can be from where it was, in parts of the screen's height.
pub(crate) const SAME: f64 = 0.03;

/// What's on a card since it was placed.
#[derive(Clone, Copy)]
pub(crate) struct Camp {
    /// Its card's middle. Cards can't always be counted, the hero's flashes at times.
    pub at: f64,
    pub placed: Instant,
    pub used: Option<Instant>,
}

/// A battle in both of the opponent's villages.
struct Fight<'a> {
    script: Option<&'a str>,
    /// Which village it is, and whether the next base is a new one.
    village: u32,
    new: bool,
    /// How many cards the first village had. Those after them only come for the second one.
    own: Option<usize>,
    /// Where to land in this village, the best place last.
    spots: Vec<Landing>,
    camps: Vec<Camp>,
    /// How often camps were ready in a row.
    lasts: usize,
    /// Of the village that's attacked, for developing.
    recording: Option<Recording>,
}

impl<'a> Fight<'a> {
    fn new(script: Option<&'a str>) -> Self {
        Self {
            script,
            village: 0,
            new: true,
            own: None,
            spots: Vec::new(),
            camps: Vec::new(),
            lasts: 0,
            recording: None,
        }
    }
}

impl Screen {
    /// Plays one battle, both villages of it. If a script plays, the bot only does what it
    /// leaves.
    pub(crate) async fn builder_battle(&mut self, script: Option<&str>) -> Result<(), Error> {
        self.doing(Doing::Attacking);
        let start = Instant::now();
        let (mut fought, mut told) = (false, false);
        let mut fight = Fight::new(script);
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
                    self.tell_outcome(start.elapsed()).await?;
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
                    self.fight(&mut fight, &look.frame, &cards).await?;
                }
                // It looks like that while it fades in.
                View::Home => tokio::time::sleep(Duration::from_millis(400)).await,
                _ => self.clear(&look).await?,
            }
        }
        Err(Error::Odd("a Builder Base battle that doesn't end".into()))
    }

    /// Reads the result and reports it.
    async fn tell_outcome(&mut self, time: Duration) -> Result<(), Error> {
        // The numbers count up.
        self.pause(2.5, 4.0).await;
        let frame = self.device.frame().await?;
        let seconds = time.as_secs() as u32;
        let Some(Outcome { damage, gold }) = builder::outcome(&frame, &self.known.lettering) else {
            warn!("Can't read the result");
            return Ok(());
        };
        info!("Got {gold} builder gold, {damage}% in {seconds} s");
        let gained = Loot {
            gold,
            elixir: 0,
            dark_elixir: None,
        };
        self.report(Event::Attacked(Attack {
            village: Village::Builder,
            offered: None,
            gained,
            damage,
            seconds,
        }));
        Ok(())
    }

    /// Does what's next in a battle: places camps while they're ready, and uses their
    /// abilities afterwards.
    async fn fight(
        &mut self,
        fight: &mut Fight<'_>,
        frame: &Frame,
        cards: &[Card],
    ) -> Result<(), Error> {
        const SHORT: Duration = Duration::from_millis(300);
        if count(cards, State::Ready) == 0 {
            // The second village is another base.
            fight.spots.clear();
            (fight.lasts, fight.new) = (0, true);
            self.use_abilities(frame, cards, fight).await?;
            tokio::time::sleep(SHORT).await;
            return Ok(());
        }
        if fight.spots.is_empty() {
            fight.lasts += 1;
            if fight.lasts < LASTS && !fight.camps.is_empty() {
                tokio::time::sleep(SHORT).await;
                return Ok(());
            }
            let ground = self.look_at_base().await?;
            // A script can go on until the second village shows.
            let new = std::mem::take(&mut fight.new)
                || fight.village == 1 && are_back(cards, &fight.camps, SAME * self.height());
            fight.village += u32::from(new);
            let own = *fight.own.get_or_insert(cards.len());
            if let (Some(ground), true) = (&ground, new) {
                let device = &self.device;
                fight.recording = Recording::of("builder", device, ground.told()).await;
                self.note_army(fight, frame, cards);
            }
            if let (Some(script), Some(ground), true) = (fight.script, &ground, new) {
                info!("Attacking with a script");
                let recording = &mut fight.recording;
                let placed = self
                    .play_builder(script, ground, (fight.village, own), recording)
                    .await?;
                if !placed.is_empty() {
                    (fight.camps, fight.lasts) = (placed, 0);
                    return Ok(());
                }
            }
            fight.spots = match ground {
                Some(ground) => ground.spots(),
                None => self.anywhere(),
            };
            fight.spots.reverse();
        }
        let Some(spot) = fight.spots.last().cloned() else {
            return Ok(());
        };
        if self.place_camps(cards, &spot, &mut fight.recording).await? {
            // What a script placed before is fighting already.
            let near = SAME * self.height();
            let ready = |at: f64| {
                let mut ready = cards.iter().filter(|card| card.state == State::Ready);
                ready.any(|card| (card.at.0 - at).abs() < near)
            };
            fight.camps.retain(|camp| !ready(camp.at));
            let ready = cards.iter().filter(|card| card.state == State::Ready);
            fight.camps.extend(ready.map(|card| Camp {
                at: card.at.0,
                placed: Instant::now(),
                used: None,
            }));
        } else {
            fight.spots.pop();
        }
        Ok(())
    }

    /// How many units are left on a card, by its middle.
    pub(crate) async fn left_on(&mut self, card: f64) -> Result<u32, Error> {
        let frame = self.device.frame().await?;
        Ok(builder::left_on(&frame, &self.known.lettering, card))
    }

    /// Places all that's left on the card that's selected, where one of them landed.
    pub(crate) async fn place_rest(&mut self, card: f64, at: (f64, f64)) -> Result<(), Error> {
        // A tap can do nothing.
        for _ in 0..TAPS {
            let left = self.left_on(card).await?;
            let is_there = |one: &Card| (one.at.0 - card).abs() < SAME * self.height();
            let cards = builder::cards(&self.device.frame().await?);
            let ready = cards.iter().find(|one| is_there(one));
            if ready.is_none_or(|one| one.state != State::Ready) {
                break;
            }
            self.taps(&vec![at; left as usize]).await?;
            self.pause(0.15, 0.25).await;
        }
        Ok(())
    }

    /// Notes who is on which card, by where that is.
    fn note_army(&self, fight: &mut Fight<'_>, frame: &Frame, cards: &[Card]) {
        let Some(recording) = &mut fight.recording else {
            return;
        };
        let name = |card: &Card| self.known.units.builder_name(frame, card.at.0);
        let army: Vec<_> = cards
            .iter()
            .map(|card| json!([card.at.0, card.hero, name(card)]))
            .collect();
        recording.note("army", json!({ "village": fight.village, "cards": army }));
    }

    /// Taps the cards whose ability helps now.
    async fn use_abilities(
        &mut self,
        frame: &Frame,
        cards: &[Card],
        fight: &mut Fight<'_>,
    ) -> Result<(), Error> {
        for card in cards {
            let same = |camp: &&mut Camp| (camp.at - card.at.0).abs() < SAME * frame.height as f64;
            let Some(camp) = fight.camps.iter_mut().find(same) else {
                continue;
            };
            let since = camp.used.unwrap_or(camp.placed).elapsed();
            if card.state != State::Fighting || !card.usable {
                continue;
            }
            let ability = if card.hero {
                None
            } else {
                let name = self.known.units.builder_name(frame, card.at.0);
                name.and_then(|name| self.known.abilities.get(name))
            };
            let charges = card.hero.then_some(card.charges);
            if helps(charges, ability.copied(), card.health, since) {
                self.tap(card.at.0, card.at.1, 0.06, 0.06).await?;
                self.pause(0.1, 0.3).await;
                camp.used = Some(Instant::now());
                if let Some(recording) = &mut fight.recording {
                    recording.note("ability", json!({ "card": card.at.0 }));
                }
            }
        }
        Ok(())
    }

    /// Zooms out and reads the base in view. Moves it to the middle first, so all of its
    /// sides can be used. `None` if it can't be read.
    async fn look_at_base(&mut self) -> Result<Option<Ground>, Error> {
        self.zoom_out().await?;
        let mut moved = false;
        // It fades in.
        for look in 1..=FADES {
            self.pause(0.8, 1.4).await;
            let frame = self.device.frame().await?;
            let found = self.known.find_in_builder_base(&frame, LEAST, SIDE);
            let (found, kinds) = found.map_err(|e| Error::Odd(format!("no detector: {e}")))?;
            let off = landing::off(&found, kinds, frame.layout());
            let ground = Ground::new(&found, kinds, frame.layout());
            if let Some((right, down)) = off.filter(|_| !moved) {
                moved = true;
                if right.hypot(down) > OFF {
                    self.drag_map((-2.0 * right, -2.0 * down)).await?;
                    continue;
                }
            }
            if ground.is_some() {
                return Ok(ground);
            }
            if look == FADES {
                record::keep("unread", &frame);
            }
        }
        warn!("Can't read this base");
        Ok(None)
    }

    /// Places to land on a base that can't be read.
    fn anywhere(&mut self) -> Vec<Landing> {
        let (w, h) = (self.width(), self.height());
        let side = if self.random(2) == 0 { -1.0 } else { 1.0 };
        let at = |side: f64| PLACES.map(|far| vec![(w / 2.0 + side * far * h, DOWN * h)]);
        [at(side), at(-side)].concat()
    }

    /// Places all that's ready, one after the other on each place of a landing. The
    /// first card, which is the hero's, goes in the middle and draws the fire.
    /// `false` if it can't be placed there.
    async fn place_camps(
        &mut self,
        cards: &[Card],
        landing: &Landing,
        recording: &mut Option<Recording>,
    ) -> Result<bool, Error> {
        let ready: Vec<Card> = cards
            .iter()
            .filter(|c| c.state == State::Ready)
            .copied()
            .collect();
        for (i, card) in ready.iter().enumerate() {
            self.tap(card.at.0, card.at.1, 0.06, 0.06).await?;
            self.pause(0.15, 0.4).await;
            let units = self.left_on(card.at.0).await?;
            let (x, y) = landing[i % landing.len()];
            self.tap(x, y, 0.04, 0.04).await?;
            if let Some(recording) = recording {
                recording.note(
                    "place",
                    json!({ "card": card.at.0, "at": [x, y], "units": units }),
                );
            }
            self.pause(0.2, 0.5).await;
            if i == 0 {
                let now = builder::cards(&self.device.frame().await?);
                let landed = units > 1 && self.left_on(card.at.0).await? < units;
                if count(&now, State::Ready) >= ready.len() && !landed {
                    return Ok(false);
                }
                if card.hero {
                    self.pause(1.0, 1.8).await;
                }
            }
            if units > 1 {
                self.place_rest(card.at.0, (x, y)).await?;
            }
        }
        Ok(true)
    }
}

/// Whether an ability that's ready helps now. `charges` are a hero's, `since` is how long
/// ago the unit was placed or used it.
pub(crate) fn helps(
    charges: Option<usize>,
    ability: Option<Ability>,
    health: f64,
    since: Duration,
) -> bool {
    since >= WALKS
        && match (charges, ability) {
            (Some(charges), _) => charges == CHARGED || health < DYING,
            (_, Some(Ability::Once)) => health < HURT || since > LATE,
            (_, Some(Ability::Again)) => true,
            // What's better depends on the base, so it's up to scripts.
            (_, Some(Ability::Switch) | None) => false,
        }
}

fn count(cards: &[Card], state: State) -> usize {
    cards.iter().filter(|card| card.state == state).count()
}

/// Whether something that was placed can be placed again, which means that it's the next village.
/// What was never placed can still be ready in the first one.
fn are_back(cards: &[Card], camps: &[Camp], near: f64) -> bool {
    let placed = |card: &Card| camps.iter().any(|camp| (camp.at - card.at.0).abs() < near);
    let mut ready = cards.iter().filter(|card| card.state == State::Ready);
    ready.any(placed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placed_cards_that_are_ready_again_are_of_the_next_village() {
        let card = |x: f64, state| Card {
            state,
            hero: false,
            at: (x, 650.0),
            health: 1.0,
            usable: false,
            spent: false,
            charges: 0,
        };
        let camps = [129.0, 243.0].map(|at| Camp {
            at,
            placed: Instant::now(),
            used: None,
        });
        // The third was never placed.
        let first = [
            card(129.5, State::Fighting),
            card(243.0, State::Gone),
            card(344.5, State::Ready),
        ];
        assert!(!are_back(&first, &camps, 21.6));
        let second = [card(129.0, State::Gone), card(243.5, State::Ready)];
        assert!(are_back(&second, &camps, 21.6));
    }
}
