//! Farms: finds a base with enough loot, attacks it and comes home.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use coc_device::Error;
use coc_vision::screens::battle;
use coc_vision::{Base, Loot, Word, base};

use crate::attack::sight::Sight;
use crate::config::{Farming, Full, Rule, Scouted};
use crate::record::Recording;
use crate::report::{Attack, Doing, Event};
use crate::screen::Screen;
use crate::screen::view::View;
use humantouch::math::Rng;

/// The squares the detector looks at, in screen heights. Whole bases are small
/// when zoomed out, so not the full height.
pub const SIDE: f64 = 0.6;
/// How sure the detector has to be to count at all.
pub const LEAST: f32 = 0.5;

/// How long the loot may stay unreadable.
const PATIENCE: Duration = Duration::from_secs(6);

pub struct Farm {
    pub screen: Screen,
    /// Attack scripts by their ids.
    pub scripts: HashMap<String, String>,
    pub rng: Rng,
    /// Of the attack that runs, for developing.
    pub recording: Option<Recording>,
    /// Sees the battle, if there's a use for it.
    pub(crate) sight: Option<Sight>,
}

impl Farm {
    /// One search and its attack, from home to home. `None` if nothing good came within `bases`.
    pub async fn once(
        &mut self,
        settings: &Farming,
        bases: usize,
    ) -> Result<Option<Attack>, Error> {
        self.screen.doing(Doing::Searching);
        self.screen.home().await?;
        self.screen.zoom_out().await?;
        let full = if settings.only_what_fits {
            Full::of(&battle::fills(&self.screen.device.frame().await?))
        } else {
            Full::default()
        };
        let (mut seen, mut last) = (0, None);
        // Since when the loot can't be read.
        let mut unread = None;
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(180) {
            let look = self.screen.look().await?;
            match look.view {
                View::Home => self.screen.go(&look, Word::Battle).await?,
                View::BattleMenu => self.screen.go(&look, Word::FindMatch).await?,
                View::Army => match settings
                    .army
                    .filter(|_| settings.army != self.screen.notes.army)
                {
                    Some(army) => {
                        // Also if it isn't there, so it isn't looked for again.
                        self.screen.notes.army = Some(army);
                        let place = army.saturating_sub(1) as usize;
                        let found = self.screen.load_army(place).await?;
                        self.screen.log(if found {
                            format!("Loaded saved army {army}")
                        } else {
                            format!("There's no saved army {army}, using the one that's set")
                        });
                    }
                    None => self.screen.go(&look, Word::Attack).await?,
                },
                View::Scout => {
                    // Two pictures have to agree, clouds can hide a digit.
                    let loot = battle::loot(&self.screen.known.scene(&look.frame));
                    if loot.is_none() || loot != last {
                        last = loot;
                        let since = *unread.get_or_insert_with(Instant::now);
                        if since.elapsed() > PATIENCE {
                            self.screen.log("Can't read the loot, next base");
                            self.screen.go(&look, Word::Next).await?;
                            (unread, last) = (None, None);
                        }
                        continue;
                    }
                    let Some(loot) = loot else { continue };
                    unread = None;
                    seen += 1;
                    let Loot { gold, elixir, .. } = loot;
                    let dark = loot.dark_elixir.map(|dark| format!(", {dark} dark"));
                    let dark = dark.unwrap_or_default();
                    self.screen
                        .log(format!("Base {seen}: {gold} gold, {elixir} elixir{dark}"));
                    let rules: Vec<&Rule> = settings
                        .rules
                        .iter()
                        .filter(|rule| rule.fits(&loot, full))
                        .collect();
                    // Reading the whole base takes longer, so only if it's worth it.
                    if !rules.is_empty()
                        && let Some((base, scouted)) = self.read_base().await?
                        && let Some(rule) = rules.iter().find(|rule| rule.fits_base(&scouted))
                        && let Some(attack) = self.attack(settings, rule, loot, &base).await?
                    {
                        self.screen.report(Event::Attacked(attack));
                        self.screen.home().await?;
                        return Ok(Some(attack));
                    }
                    if seen == bases {
                        self.screen.go(&look, Word::EndBattle).await?;
                        self.screen.home().await?;
                        return Ok(None);
                    }
                    self.screen.pause(0.4, 1.5).await;
                    self.screen.go(&look, Word::Next).await?;
                    last = None;
                }
                // Clouds.
                View::Unknown | View::Battle => {
                    tokio::time::sleep(Duration::from_millis(200)).await
                }
                _ => self.screen.clear(&look).await?,
            }
        }
        self.screen.home().await?;
        Ok(None)
    }

    /// Attacks the base that's in view already, like one of the goblins', with the first
    /// rule. `None` if that doesn't work.
    pub async fn attack_in_view(&mut self, settings: &Farming) -> Result<Option<Attack>, Error> {
        let Some(rule) = settings.rules.first() else {
            return Ok(None);
        };
        self.screen.zoom_out().await?;
        let Some((base, _)) = self.read_base().await? else {
            return Ok(None);
        };
        let nothing = Loot {
            gold: 0,
            elixir: 0,
            dark_elixir: None,
        };
        let attack = self.attack(settings, rule, nothing, &base).await?;
        if attack.is_some() {
            self.screen.home().await?;
        }
        Ok(attack)
    }

    /// The base in view, and what rules want to know about it.
    async fn read_base(&mut self) -> Result<Option<(Base, Scouted)>, Error> {
        let frame = self.screen.device.frame().await?;
        let known = &mut self.screen.known;
        let found = known.detector.find(&frame, LEAST, SIDE);
        let found = found.map_err(|e| Error::Odd(format!("no detector: {e}")))?;
        let Some(base) = base::read(&frame, &found, &known.kinds) else {
            self.screen.log("Can't read this base");
            return Ok(None);
        };
        let collectors = known.collectors.read(&frame, &base.grid, &base.buildings);
        let halls = known.halls.read(&frame, &base.grid, &base.buildings);
        let mut scouted = Scouted {
            collectors: collectors.iter().map(|reading| reading.fill).collect(),
            town_hall: halls.first().map(|reading| reading.level),
        };
        scouted.collectors.sort_by(|a, b| b.cmp(a));
        let hall = scouted
            .town_hall
            .map_or("?".into(), |level| level.to_string());
        let fills = scouted.collectors.iter().map(|fill| format!("{fill}%"));
        let fills = fills.collect::<Vec<_>>().join(", ");
        self.screen
            .log(format!("Town Hall {hall}, collectors {fills}"));
        Ok(Some((base, scouted)))
    }
}
