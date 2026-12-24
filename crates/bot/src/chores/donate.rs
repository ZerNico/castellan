//! Gives clan mates what they ask for in the chat.

use std::collections::BTreeMap;

use coc_device::Error;
use coc_vision::donations::{self, Request};

use crate::config::{Donate, Give};
use crate::report::Doing;
use crate::screen::Screen;

/// The chat's button at home, and the one that closes it, in units.
const CHAT: (f64, f64) = (60.0, 320.0);
const CLOSE: (f64, f64) = (466.0, 291.0);
/// The edge beside the window with the units, which closes it.
const BESIDE: (f64, f64) = (7.0, 300.0);
/// More than fits in any castle.
const MOST: usize = 60;

impl Screen {
    /// Fulfills the requests in the chat as far as the user wants.
    pub(super) async fn donate(&mut self, donate: &Donate) -> Result<(), Error> {
        self.home().await?;
        self.doing(Doing::Donating);
        self.tap_at(CHAT, 0.05).await?;
        self.pause(1.5, 2.2).await;
        // Those that stay, because the bot can't give all of it.
        let mut done = 0;
        loop {
            let requests = self.requests().await?;
            let Some(request) = requests.get(done) else {
                break;
            };
            if request.particular || donate.give == Give::Only {
                self.give(*request, donate).await?;
            }
            if self.requests().await?.len() >= requests.len() {
                done += 1;
            }
        }
        self.tap_at(CLOSE, 0.02).await?;
        self.pause(0.8, 1.3).await;
        self.home().await
    }

    async fn requests(&mut self) -> Result<Vec<Request>, Error> {
        let frame = self.device.frame().await?;
        let known = &self.known;
        Ok(donations::requests(&frame, &known.lettering, &known.signs))
    }

    /// Gives one unit after another until there's nothing left that's wanted.
    async fn give(&mut self, request: Request, donate: &Donate) -> Result<(), Error> {
        let (x, y) = request.at;
        self.tap(x, y, 0.06, 0.02).await?;
        self.pause(1.2, 1.8).await;
        let mut given: BTreeMap<String, u32> = BTreeMap::new();
        for _ in 0..MOST {
            let frame = self.device.frame().await?;
            // The game asks something, or there's no room left.
            if !donations::is_open(&frame, &self.known.lettering) {
                break;
            }
            let gifts = donations::gifts(&frame, &self.known.units);
            let Some(gift) = gifts
                .into_iter()
                .filter(|gift| donate.gives(gift.name))
                .min_by_key(|gift| donate.rank(gift.name))
            else {
                break;
            };
            let (name, (x, y)) = (gift.name.unwrap_or("Unknown").to_string(), gift.at);
            self.tap(x, y, 0.05, 0.05).await?;
            *given.entry(name).or_default() += 1;
            self.pause(0.5, 0.9).await;
        }
        if !given.is_empty() {
            let all = given.iter().map(|(name, count)| format!("{count} {name}"));
            self.log(format!("Donated {}", all.collect::<Vec<_>>().join(", ")));
        }
        let frame = self.device.frame().await?;
        if donations::is_open(&frame, &self.known.lettering) {
            self.tap_at(BESIDE, 0.005).await?;
            self.pause(0.6, 1.0).await;
        }
        Ok(())
    }

    /// Taps a place at the screen's left, in units.
    async fn tap_at(&mut self, (x, y): (f64, f64), size: f64) -> Result<(), Error> {
        let unit = self.unit();
        self.tap(x * unit, y * unit, size, size).await
    }
}
