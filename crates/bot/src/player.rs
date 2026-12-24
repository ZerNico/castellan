//! Plays one device: opens it, and then collects, upgrades and attacks in turn.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use coc_device::{Device, Server};
use coc_game::Frame;
use coc_vision::rewards::Rewards;
use coc_vision::upgrades::List;

use crate::config::{Config, Range};
use crate::due::{Chore, Due};
use crate::farm::Farm;
use crate::home::GAME;
use crate::known::{Folders, Known};
use crate::limits::{Limit, Standing, Today, strictest};
use crate::report::{Doing, Report};
use crate::rng::Rng;
use crate::screen::Screen;
use crate::upgrading::{Memory, Wanted};

type Error = Box<dyn std::error::Error + Send + Sync>;

/// How many bases to look at before going home for the chores again.
const BASES: usize = 15;
/// How often to do the chores without attacking.
const IDLE: Duration = Duration::from_secs(5 * 60);

/// How often to look for ore, which mostly comes once a day.
const EQUIPMENT: Duration = Duration::from_secs(60 * 60);
/// How many minutes until collecting again.
const VILLAGE: Range = Range { from: 5, to: 9 };

pub struct Player {
    farm: Farm,
}

/// When each village was in the Builder Base last.
pub type Visits = HashMap<String, Instant>;

impl Player {
    pub async fn open(
        server: Server,
        serial: &str,
        folders: &Folders,
        report: Report,
    ) -> Result<Self, Error> {
        let device = Device::open(server, serial).await?;
        if !device.wake().await? {
            return Err("The device is locked with a code".into());
        }
        prepare_touch(&device).await?;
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
        let known = Known::load(folders, device.frame().await?.height)?;
        let profile = folders.touch_profile()?;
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
                sight: None,
                scripts: HashMap::new(),
            },
        })
    }

    /// For examples that only need the screen.
    pub fn screen(&mut self) -> &mut Screen {
        &mut self.farm.screen
    }

    /// Attack scripts by their ids, for rules that name one.
    pub fn set_scripts(&mut self, scripts: HashMap<String, String>) {
        self.farm.scripts = scripts;
    }

    /// See `Screen::accounts` and `Screen::switch_to`.
    pub async fn accounts(&mut self) -> Result<Vec<Frame>, Error> {
        Ok(self.farm.screen.accounts().await?)
    }

    pub async fn switch_to(&mut self, account: &Frame) -> Result<(), Error> {
        self.farm.screen.wake().await?;
        // Each village has its own.
        self.farm.army = None;
        self.farm.screen.upgrades = Memory::default();
        self.farm.screen.due = Due::default();
        Ok(self.farm.screen.switch_to(account).await?)
    }

    /// Shows the village, whatever the game shows now.
    pub async fn come_home(&mut self) -> Result<(), Error> {
        self.farm.screen.wake().await?;
        Ok(self.farm.screen.home().await?)
    }

    /// Closes the game, so the village isn't online.
    pub async fn close(&mut self) -> Result<(), Error> {
        self.farm.screen.awake = None;
        Ok(self.farm.screen.device.stop(GAME).await?)
    }

    /// Collects, upgrades and researches, as far as the config says so.
    pub async fn chores(&mut self, config: &Config) -> Result<(), Error> {
        let again = self.minutes(VILLAGE);
        let screen = &mut self.farm.screen;
        screen.wake().await?;
        screen.home().await?;
        screen.stored().await?;
        let village = screen.due.is(Chore::Village);
        if village && config.collect.on {
            screen.collect().await?;
        }
        if village && config.collect.gifts {
            screen.take_gifts().await?;
        }
        if config.collect.rewards {
            screen.claim(Rewards::Achievements).await?;
            screen.claim(Rewards::Season).await?;
        }
        if let Some(below) = config.collect.treasury {
            screen.collect_treasury(below).await?;
        }
        let equipment = screen.due.is(Chore::Equipment);
        for (list, choice, due) in [
            (List::Buildings, &config.upgrades.buildings, true),
            (List::Army, &config.upgrades.research, true),
            (List::Pets, &config.pets, true),
            (List::Equipment, &config.equipment, equipment),
        ] {
            if due {
                let (settings, keep) = (&config.upgrades, config.keep);
                screen
                    .upgrade(Wanted {
                        list,
                        choice,
                        settings,
                        keep,
                    })
                    .await?;
            }
        }
        if equipment {
            screen.due.again(Chore::Equipment, EQUIPMENT);
        }
        // After upgrades, which they speed up.
        if config.helpers {
            screen.send_helpers().await?;
        }
        screen.activate_supers(&config.super_troops).await?;
        if config.farming.request {
            screen.request_troops().await?;
        }
        // After upgrades, which need builders more.
        if village && config.obstacles.on {
            screen.clear_obstacles().await?;
        }
        if village {
            screen.due.again(Chore::Village, again);
        }
        Ok(())
    }

    /// Visits the Builder Base if it's time. `village` tells accounts apart.
    pub async fn builder(
        &mut self,
        config: &Config,
        village: &str,
        visits: &mut Visits,
    ) -> Result<(), Error> {
        let settings = &config.builder;
        let every = Duration::from_secs(u64::from(settings.every) * 60 * 60);
        let last = visits.get(village);
        if !settings.on || last.is_some_and(|last| last.elapsed() < every) {
            return Ok(());
        }
        // Also if something goes wrong, so it doesn't start over right away.
        visits.insert(village.into(), Instant::now());
        let script = settings.script.as_ref();
        let script = script.and_then(|id| self.farm.scripts.get(id));
        let script = script.map(String::as_str);
        Ok(self
            .farm
            .screen
            .visit_builder_base(settings, script)
            .await?)
    }

    /// See `Farm::attack_in_view`.
    pub async fn attack_in_view(&mut self, config: &Config) -> Result<(), Error> {
        let attack = self.farm.attack_in_view(&config.farming).await?;
        if attack.is_none() {
            return Err("Can't attack what's in view".into());
        }
        Ok(())
    }

    /// The strictest limit that's reached, and why.
    pub async fn limit<'a>(
        &mut self,
        config: &'a Config,
        today: Today,
    ) -> Result<Option<(&'a Limit, String)>, Error> {
        if !config.limits.iter().any(|limit| limit.on) {
            return Ok(None);
        }
        let screen = &mut self.farm.screen;
        let full = screen.is_full().await?;
        let now = Standing {
            full,
            stored: screen.stored().await?,
            free_builders: screen.free_builders().await?,
            today,
        };
        Ok(strictest(&config.limits, &now))
    }

    /// Any time from the least to the most minutes.
    pub fn minutes(&mut self, range: Range) -> Duration {
        let minute = |minutes: u32| f64::from(minutes) * 60.0;
        let (from, to) = (range.from, range.to.max(range.from));
        Duration::from_secs_f64(self.farm.rng.range(minute(from), minute(to)))
    }

    /// Waits at home until it's time for the chores again.
    pub async fn idle(&mut self) {
        self.farm.screen.doing(Doing::Resting);
        tokio::time::sleep(IDLE).await;
    }

    /// One search and its attack, and a rest.
    pub async fn attack(&mut self, config: &Config) -> Result<(), Error> {
        let farming = &config.farming;
        if !farming.on {
            self.idle().await;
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

/// `touchd` for every kind of processor, made by `tools/touchd.sh`.
#[derive(rust_embed::RustEmbed)]
#[folder = "../touchd/dist"]
#[allow_missing = true]
struct Touchd;

/// Makes sure the touch daemon runs on a device. If that creates a touchscreen, an
/// open game is closed, because it wouldn't notice.
pub async fn prepare_touch(device: &Device) -> Result<(), Error> {
    let processor = device.processor().await?;
    let touchd = Touchd::get(&format!("touchd-{processor}"));
    let touchd = touchd.ok_or_else(|| format!("This build can't touch {processor} devices"))?;
    if device.prepare_touch(&touchd.data).await? {
        device.stop(GAME).await?;
    }
    Ok(())
}
