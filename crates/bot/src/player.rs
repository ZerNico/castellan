//! Plays one device: opens it, and then collects, upgrades and attacks in turn.

use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, Instant};

use coc_device::{Device, Server};
use coc_game::Frame;
use coc_vision::upgrades::List;

use crate::config::Config;
use crate::farm::Farm;
use crate::home::GAME;
use crate::known::Known;
use crate::report::{Doing, Report};
use crate::rng::Rng;
use crate::screen::Screen;

type Error = Box<dyn std::error::Error + Send + Sync>;

/// How many bases to look at before going home for the chores again.
const BASES: usize = 15;
/// How often to do the chores without farming.
const IDLE: Duration = Duration::from_secs(5 * 60);

pub struct Player {
    farm: Farm,
    /// When which village was in the Builder Base last.
    visited: HashMap<String, Instant>,
}

impl Player {
    /// Everything it needs is under `data`: what the asset extractor made, the
    /// detector, a touch profile, and `touchd` by processor.
    pub async fn open(
        server: Server,
        serial: &str,
        data: &Path,
        report: Report,
    ) -> Result<Self, Error> {
        let device = Device::open(server, serial).await?;
        prepare_touch(&device, data).await?;
        let closed = !device.is_running(GAME).await?;
        if closed {
            device.start(GAME).await?;
        }
        // On a phone it turns the screen, and everything goes by its size.
        for _ in 0..30 {
            let frame = device.frame().await?;
            if frame.width > frame.height {
                break;
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        let known = Known::load(data, device.frame().await?.height)?;
        let profile = serde_json::from_slice(&std::fs::read(data.join("touch/profile.json"))?)?;
        let seed = std::time::UNIX_EPOCH.elapsed()?.as_nanos() as u64;
        let mut screen = Screen::new(device, known, profile, seed, report).await?;
        if closed {
            screen.loaded().await?;
        }
        Ok(Self {
            farm: Farm {
                screen,
                rng: Rng::new(seed),
                army: None,
                recording: None,
            },
            visited: HashMap::new(),
        })
    }

    /// See `Screen::accounts` and `Screen::switch_to`.
    pub async fn accounts(&mut self) -> Result<Vec<Frame>, Error> {
        Ok(self.farm.screen.accounts().await?)
    }

    pub async fn switch_to(&mut self, account: &Frame) -> Result<(), Error> {
        self.farm.screen.wake().await?;
        // Each village has its own.
        self.farm.army = None;
        Ok(self.farm.screen.switch_to(account).await?)
    }

    /// Shows the village, whatever the game shows now.
    pub async fn come_home(&mut self) -> Result<(), Error> {
        self.farm.screen.wake().await?;
        Ok(self.farm.screen.home().await?)
    }

    /// Closes the game, so the village isn't online.
    pub async fn close(&mut self) -> Result<(), Error> {
        Ok(self.farm.screen.device.stop(GAME).await?)
    }

    /// Collects, upgrades and researches, as far as the config says so.
    pub async fn chores(&mut self, config: &Config) -> Result<(), Error> {
        let screen = &mut self.farm.screen;
        screen.wake().await?;
        screen.home().await?;
        screen.stored().await?;
        if config.collect.on {
            screen.collect().await?;
        }
        for (list, on) in [
            (List::Buildings, config.upgrades.buildings.on),
            (List::Army, config.upgrades.research.on),
        ] {
            if on {
                screen.upgrade(&config.upgrades, list).await?;
            }
        }
        // After upgrades, which need builders more.
        if config.obstacles.on {
            screen.clear_obstacles().await?;
        }
        Ok(())
    }

    /// Visits the Builder Base if it's time. `village` tells accounts apart.
    pub async fn builder(&mut self, config: &Config, village: &str) -> Result<(), Error> {
        let settings = &config.builder;
        let every = Duration::from_secs(u64::from(settings.every) * 60 * 60);
        let last = self.visited.get(village);
        if !settings.on || last.is_some_and(|last| last.elapsed() < every) {
            return Ok(());
        }
        // Also if something goes wrong, so it doesn't start over right away.
        self.visited.insert(village.into(), Instant::now());
        Ok(self.farm.screen.visit_builder_base(settings).await?)
    }

    /// One search and its attack, and a rest. Without farming it's a longer
    /// one, until there's something to do again.
    pub async fn attack(&mut self, config: &Config) -> Result<(), Error> {
        let farming = &config.farming;
        if !farming.on {
            self.farm.screen.doing(Doing::Resting);
            tokio::time::sleep(IDLE).await;
            return Ok(());
        }
        if self.farm.once(farming, BASES).await?.is_none() {
            self.farm.screen.log("Nothing worth attacking");
        }
        let (from, to) = (farming.rest.from, farming.rest.to.max(farming.rest.from));
        self.farm.screen.doing(Doing::Resting);
        self.farm.screen.pause(from.into(), to.into()).await;
        Ok(())
    }
}

/// Makes sure the touch daemon runs on a device.
pub async fn prepare_touch(device: &Device, data: &Path) -> Result<(), Error> {
    let touchd = data.join("touchd").join(device.processor().await?);
    let touchd = std::fs::read(&touchd).map_err(|e| format!("{}: {e}", touchd.display()))?;
    device.prepare_touch(&touchd).await?;
    Ok(())
}
