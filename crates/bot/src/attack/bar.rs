//! The bar with the army during an attack. A big army doesn't fit on the
//! screen, so the bar is dragged to see and use all of it.

use std::time::{Duration, Instant};

use coc_device::Error;
use coc_game::Frame;
use coc_vision::gray;
use coc_vision::screens::cards::{self, Card, Health, Kind};
use humantouch::Point;
use tracing::{info, warn};

use crate::record;
use crate::screen::Screen;

/// How often to look whether a card is selected before it's tapped again.
const SHOWS: usize = 4;
/// How long the choice of siege machines may take to open.
const OPENS: Duration = Duration::from_secs(4);

/// A unit on the bar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slot {
    /// Its name in the game's tables, if its picture is known.
    pub name: Option<String>,
    pub kind: Kind,
    pub count: Option<u32>,
    /// A hero's level.
    pub level: Option<u32>,
    /// Its card's left edge when the bar isn't dragged.
    left: i32,
}

pub struct Bar {
    pub slots: Vec<Slot>,
    /// How far the bar is dragged to the left.
    pushed: i32,
    frame: Frame,
}

impl Bar {
    /// Reads the whole bar. It has to be at its start.
    pub async fn read(screen: &mut Screen) -> Result<Self, Error> {
        let mut bar = Self {
            slots: Vec::new(),
            pushed: 0,
            frame: screen.device.frame().await?,
        };
        loop {
            let width = bar.frame.width as i32;
            let cards = cards::read(&bar.frame, &screen.known.lettering);
            bar.add(&cards, screen);
            // Is there room for another card after the last one? The gaps
            // between troops, sieges, heroes and spells are wider.
            let last = cards.last().map_or(0, |card| card.left as i32);
            let next = last + (1.3 * cards::PITCH * screen.unit()) as i32;
            let more = next + (cards::WIDTH * screen.unit()) as i32 > width;
            if !more {
                return Ok(bar);
            }
            match bar.drag(screen, width * 9 / 20).await? {
                Some(pushed) if pushed < 10 => return Ok(bar),
                Some(_) => {}
                None => bar.rewind(screen).await?,
            }
        }
    }

    /// Adds the cards that are whole and weren't seen before.
    fn add(&mut self, cards: &[Card], screen: &Screen) {
        let unit = screen.unit();
        for card in cards {
            let left = card.left as i32 + self.pushed;
            let seen = self.slots.last().map_or(i32::MIN, |slot| slot.left);
            let new = f64::from(left) > f64::from(seen) + 0.5 * cards::PITCH * unit;
            let whole = card.left as f64 + cards::WIDTH * unit < self.frame.width as f64;
            if new && whole {
                let castle = card.kind == Kind::Siege && cards::is_castle(&self.frame, card.left);
                let name = screen
                    .known
                    .units
                    .name(&self.frame, card)
                    .filter(|_| !castle);
                let name = name
                    .map(|(name, _)| name)
                    .or(castle.then_some(cards::CASTLE));
                // Some sceneries' ground has the color of cards.
                if name.is_none() && card.count.is_none() {
                    continue;
                }
                let hero = card.kind == Kind::Hero;
                let level = hero.then(|| {
                    let signs = &screen.known.signs;
                    cards::level(&gray(&self.frame), signs, card.left)
                });
                self.slots.push(Slot {
                    name: name.map(String::from),
                    kind: card.kind,
                    count: card.count,
                    level: level.flatten(),
                    left,
                });
            }
        }
    }

    /// The clan's troops can come alone or in a siege machine. If there's one it's better, so it's
    /// chosen, the first of those the game offers. The bar has to be at its start.
    pub async fn take_siege(&mut self, screen: &mut Screen) -> Result<(), Error> {
        let castle = |slot: &&Slot| slot.name.as_deref() == Some(cards::CASTLE);
        let Some(castle) = self.slots.iter().find(castle).cloned() else {
            return Ok(());
        };
        let start = Instant::now();
        let left = loop {
            if let Some(left) = self.bring(screen, &castle).await? {
                break left;
            }
            if start.elapsed() > OPENS {
                return Ok(());
            }
        };
        let Some((x, y)) = cards::arrows(&self.frame, left) else {
            return Ok(());
        };
        screen.tap(x, y, 0.02, 0.02).await?;
        let start = Instant::now();
        while start.elapsed() < OPENS {
            screen.pause(0.3, 0.5).await;
            let (frame, up) = cards::choice(&screen.device.frame().await?);
            let offered = cards::read(&frame, &screen.known.lettering);
            let offered = offered.iter().filter(|card| card.kind == Kind::Siege);
            let (own, sieges): (Vec<Card>, Vec<Card>) =
                offered.partition(|card| cards::is_castle(&frame, card.left));
            if let (Some(siege), false) = (sieges.first(), own.is_empty()) {
                let name = screen.known.units.name(&frame, siege);
                info!(
                    "Taking a {}",
                    name.map_or("siege machine", |(name, _)| name)
                );
                let (x, y, w, h) = siege.area(frame.height);
                let y = y + h / 2.0 - up as f64;
                screen.tap(x + w / 2.0, y, 0.06, 0.06).await?;
                screen.pause(0.5, 0.9).await;
                break;
            }
        }
        self.frame = screen.device.frame().await?;
        self.again(screen).await
    }

    /// Reads the bar again, from its start.
    pub async fn again(&mut self, screen: &mut Screen) -> Result<(), Error> {
        if self.pushed > 0 {
            self.rewind(screen).await?;
        }
        *self = Self::read(screen).await?;
        Ok(())
    }

    /// Drags the bar back to its start, where its position is known.
    async fn rewind(&mut self, screen: &mut Screen) -> Result<(), Error> {
        let width = self.frame.width as i32;
        while self.drag(screen, -width).await?.is_none_or(|by| by < -10) {}
        self.pushed = 0;
        Ok(())
    }

    /// A fighting hero's health. `None` also if the card isn't in view.
    pub fn health(&self, frame: &Frame, slot: &Slot) -> Option<Health> {
        let left = usize::try_from(slot.left - self.pushed).ok()?;
        cards::health(frame, left, slot.kind)
    }

    /// Whether a hero or a siege machine surely isn't placed yet: its card is in view and can be used, but shows no
    /// health. Looks twice, because that can be missing for a moment.
    pub async fn is_waiting(&mut self, screen: &mut Screen, hero: &Slot) -> Result<bool, Error> {
        for _ in 0..2 {
            if self
                .count(screen, hero)
                .await?
                .is_some_and(|count| count == 0)
            {
                return Ok(false);
            }
            let left = hero.left - self.pushed;
            let card = (cards::WIDTH * screen.unit()) as i32;
            let in_view = left >= 0 && left + card <= self.frame.width as i32;
            if !in_view || self.health(&self.frame, hero).is_some() {
                return Ok(false);
            }
            screen.pause(0.4, 0.6).await;
        }
        Ok(true)
    }

    /// Uses the ability of a hero that's fighting. `false` if its card didn't come into view.
    pub async fn use_ability(&mut self, screen: &mut Screen, slot: &Slot) -> Result<bool, Error> {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(10) {
            if self.tap(screen, slot).await? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Taps a unit's card. `false` if it wasn't in view yet, but may be now.
    async fn tap(&mut self, screen: &mut Screen, slot: &Slot) -> Result<bool, Error> {
        let Some(left) = self.bring(screen, slot).await? else {
            return Ok(false);
        };
        let shown = Card {
            left,
            kind: slot.kind,
            count: slot.count,
        };
        let (x, y, w, h) = shown.area(self.frame.height);
        screen.tap(x + w / 2.0, y + h / 2.0, 0.06, 0.06).await?;
        Ok(true)
    }

    /// The left edge of a unit's card. `None` if it wasn't in view yet, but may be now.
    async fn bring(&mut self, screen: &mut Screen, slot: &Slot) -> Result<Option<usize>, Error> {
        let card = (cards::WIDTH * screen.unit()) as i32;
        let width = self.frame.width as i32;
        // Tapping a bar that's still rolling would only stop it.
        while self.follow(screen).await?.abs() > 2 {}
        let left = slot.left - self.pushed;
        if left < 0 || left + card > width {
            if self.drag(screen, left - width / 2).await?.is_none() {
                self.rewind(screen).await?;
            }
            return Ok(None);
        }
        Ok(usize::try_from(left).ok())
    }

    fn is_picked(&self, slot: &Slot) -> bool {
        let left = usize::try_from(slot.left - self.pushed);
        left.is_ok_and(|left| cards::selected(&self.frame, left))
    }

    /// Selects a unit, after dragging it into view. `false` if that isn't
    /// possible, like when it's used up.
    pub async fn pick(&mut self, screen: &mut Screen, slot: &Slot) -> Result<bool, Error> {
        let start = Instant::now();
        // It can still be from the last time.
        self.follow(screen).await?;
        while start.elapsed() < Duration::from_secs(8) {
            if self.is_picked(slot) {
                return Ok(true);
            }
            if !self.tap(screen, slot).await? {
                continue;
            }
            // Until it shows it takes a moment, and another tap wouldn't help.
            for _ in 0..SHOWS {
                screen.pause(0.15, 0.3).await;
                self.follow(screen).await?;
                if self.is_picked(slot) {
                    return Ok(true);
                }
            }
        }
        screen.still_open().await?;
        let name = slot.name.as_deref().unwrap_or("a unit");
        warn!("Can't select {name}");
        record::keep("card", &self.frame);
        Ok(false)
    }

    /// How many of a unit are left now. `None` if its card isn't whole in view.
    pub async fn count(&mut self, screen: &mut Screen, slot: &Slot) -> Result<Option<u32>, Error> {
        self.follow(screen).await?;
        let left = slot.left - self.pushed;
        let card = (cards::WIDTH * screen.unit()) as i32;
        if left < 0 || left + card > self.frame.width as i32 {
            return Ok(None);
        }
        let near = (0.3 * cards::PITCH * screen.unit()) as i32;
        let cards = cards::read(&self.frame, &screen.known.lettering);
        let own = cards.iter().find(|c| (c.left as i32 - left).abs() < near);
        // Cards that are used up are grey, and not among them.
        Ok(own.map_or(Some(0), |card| card.count))
    }

    /// Looks how far the bar moved since the last frame, in pixels.
    async fn follow(&mut self, screen: &mut Screen) -> Result<i32, Error> {
        let frame = screen.device.frame().await?;
        // If too many cards changed to tell, it's because units were placed,
        // and the bar doesn't move while that happens.
        let pushed = cards::pushed(&self.frame, &frame).unwrap_or(0);
        self.pushed += pushed;
        self.frame = frame;
        Ok(pushed)
    }

    /// Drags the bar to the left, or to the right if `by` is negative, but not
    /// further than one drag goes. How far it really went, in pixels, or `None`
    /// if it went too fast to follow.
    async fn drag(&mut self, screen: &mut Screen, by: i32) -> Result<Option<i32>, Error> {
        let (w, h) = (self.frame.width as f64, self.frame.height as f64);
        let by = f64::from(by).clamp(-0.45 * w, 0.45 * w);
        // Very short ones would be taps.
        let by = if by.abs() < 0.1 * w {
            0.1 * w * by.signum()
        } else {
            by
        };
        let y = 0.92 * h;
        let from = Point::new(w / 2.0 + by / 2.0, y);
        let to = Point::new(w / 2.0 - by / 2.0, y);
        screen.pull(from, to).await?;
        // The touch arrives a little later, and the bar can roll on, or spring
        // back from its end. Every frame is compared with the one before.
        // A busy computer only gets a few pictures a second.
        let (start, mut all, mut looks) = (Instant::now(), 0, 0);
        while start.elapsed() < Duration::from_secs(5) || looks < 15 {
            looks += 1;
            let frame = screen.device.frame().await?;
            let pushed = cards::pushed(&self.frame, &frame);
            self.frame = frame;
            let Some(pushed) = pushed else {
                return Ok(None);
            };
            self.pushed += pushed;
            all += pushed;
            let slow = f64::from(pushed).abs() < 0.004 * w;
            let late = start.elapsed() > Duration::from_millis(1200);
            if slow && (late || f64::from(all).abs() > 0.05 * w) {
                return Ok(Some(all));
            }
        }
        Err(Error::Odd("a bar that doesn't stop".into()))
    }
}
