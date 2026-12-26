//! Plays one device: opens it, and then collects, upgrades and attacks in turn.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use coc_device::{Device, Server, Wide};
use coc_game::Frame;
use coc_vision::Loot;
use coc_vision::screens::battle;

use crate::attack::farm::Farm;
use crate::check;
use crate::chores::{Chore, Still};
use crate::config::limits::{Limit, Standing, Today, strictest};
use crate::config::{Builder, Config, Range};
use crate::known::{Folders, Known};
use crate::live::Live;
use crate::notes::Notes;
use crate::report::{Doing, Report};
use crate::screen::Screen;
use crate::screen::home::GAME;
use humantouch::math::Rng;

type Error = Box<dyn std::error::Error + Send + Sync>;

/// How many bases to look at before going home for the chores again.
const BASES: usize = 15;
/// How often to do the chores without attacking, in seconds: from, to.
const IDLE: (f64, f64) = (240.0, 420.0);

pub struct Player {
    pub(crate) farm: Farm,
    /// Chores that failed in a row, and when the game was started again for that.
    pub(crate) failing: Vec<Chore>,
    pub(crate) restarted: Option<Instant>,
    /// While the screen is shown wider than it is.
    _wide: Option<Wide>,
}

impl Player {
    pub async fn open(
        server: Server,
        serial: &str,
        folders: &Folders,
        report: Report,
    ) -> Result<Self, Error> {
        let mut device = Device::open(server, serial).await?;
        if !device.wake().await? {
            return Err("The device is locked with a code".into());
        }
        let wide = device.widen().await?;
        if wide.is_some() {
            // It has to begin with the new size.
            device.stop(GAME).await?;
        }
        check::size(&device.frame().await?)?;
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
            match screen.loaded().await {
                // It's still there in the first round, which knows what to do about it.
                Err(coc_device::Error::Told(_)) => {}
                loaded => loaded?,
            }
        }
        Ok(Self {
            farm: Farm {
                screen,
                rng: Rng::new(seed),
                fruitless: 0,
                recording: None,
                sight: None,
                scripts: HashMap::new(),
            },
            failing: Vec::new(),
            restarted: None,
            _wide: wide,
        })
    }

    /// What it sees and taps.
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

    pub async fn switch_to(&mut self, account: &Frame, tapped: &mut bool) -> Result<bool, Error> {
        self.farm.screen.wake().await?;
        Ok(self.farm.screen.switch_to(account, tapped).await?)
    }

    /// See `Screen::name`.
    pub async fn name(&mut self) -> Result<Option<Frame>, Error> {
        self.farm.screen.wake().await?;
        Ok(self.farm.screen.name().await?)
    }

    /// Trades what's remembered about the village that's open for `notes`.
    pub fn swap_notes(&mut self, notes: &mut Notes) {
        std::mem::swap(&mut self.farm.screen.notes, notes);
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

    /// Visits the Builder Base, and lets a script play there if the user has one.
    pub async fn visit_builder_base(
        &mut self,
        settings: &Builder,
        still: Still<'_>,
    ) -> Result<(), coc_device::Error> {
        let Farm {
            screen, scripts, ..
        } = &mut self.farm;
        let script = settings.script.as_ref().and_then(|id| scripts.get(id));
        let done = screen
            .visit_builder_base(settings, script.map(String::as_str), still)
            .await;
        screen.known.leave_builder_base();
        done
    }

    /// See `Farm::attack_in_view`.
    pub async fn attack_in_view(&mut self, config: &Config) -> Result<(), Error> {
        let nothing = Loot {
            gold: 0,
            elixir: 0,
            dark_elixir: None,
        };
        let farming = &config.farming;
        let rule = farming.rules.first().ok_or("There's no rule")?;
        let attack = self.farm.attack_in_view(farming, rule, nothing).await?;
        if attack.is_none() {
            return Err("Can't attack what's in view".into());
        }
        Ok(())
    }

    /// Looks after the village once, also after what's upgraded.
    pub async fn visit(&mut self, live: &Live) -> Result<(), Error> {
        self.farm.screen.notes.hurry(Chore::Works);
        Ok(self.chores(live, true).await?)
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
            stars: battle::star_bonus(&screen.device.frame().await?),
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

    /// Waits at home until it's time for the chores again, unless there's something to do in
    /// the Builder Base.
    pub async fn idle(&mut self) {
        if self.farm.screen.notes.stays_in_builder_base() {
            return;
        }
        self.farm.screen.doing(Doing::Resting);
        let half = self.farm.rng.range(IDLE.0, IDLE.1) / 2.0;
        tokio::time::sleep(Duration::from_secs_f64(half)).await;
        // The game disconnects who does nothing for some minutes. It's fine if that didn't work,
        // the next round comes home from anywhere.
        let _ = self.farm.screen.stir().await;
        tokio::time::sleep(Duration::from_secs_f64(half)).await;
    }

    /// Whether a challenge wants battles in the Builder Base, whatever else there is.
    pub fn is_busy(&self) -> bool {
        self.farm.screen.notes.stays_in_builder_base()
    }

    /// One search and its attack.
    pub async fn attack(&mut self, live: &Live) -> Result<(), Error> {
        self.farm.once(live, BASES).await?;
        Ok(())
    }

    /// Waits after an attack, some seconds.
    pub async fn rest(&mut self, range: Range) {
        let (from, to) = (range.from, range.to.max(range.from));
        self.farm.screen.doing(Doing::Resting);
        self.farm.screen.pause(from.into(), to.into()).await;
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
