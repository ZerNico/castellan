//! What's done between attacks. Each chore says whether it's wanted, and once it's done, how
//! long it can wait. One that fails is put off, so it can't keep the bot from everything else.

mod capital;
mod castle;
mod clan_games;
mod donate;
mod helpers;
mod raid;
mod ranked;
mod rewards;
mod supers;
mod unplaced;
pub(crate) mod upgrading;
mod village;

use std::fmt;
use std::time::{Duration, Instant};

use coc_device::Error;
use coc_vision::screens::rewards::Rewards;
use coc_vision::screens::upgrades::List;
use tracing::{Instrument, debug, info_span, warn};

use crate::chores::upgrading::{WALL, Wanted};
use crate::config::{Capital, Config, Give, Range};
use crate::live::Live;
use crate::player::Player;
use crate::record;
use crate::report::{Event, Village};

pub use supers::Super;

/// It's done in every round.
const EVERY_ROUND: Duration = Duration::ZERO;
/// How many minutes what hardly changes from one attack to the next can wait.
const SOMETIMES: Range = Range { from: 5, to: 9 };
/// How often to look for ore, which mostly comes once a day.
const ORE: Duration = Duration::from_secs(60 * 60);
/// How long one that failed, or found nothing, is put off.
const FAILED: Duration = Duration::from_secs(60 * 60);
/// After so many chores that fail one after the other the game is started again, but not more often
/// than this.
const IN_A_ROW: usize = 2;
const AGAIN: Duration = Duration::from_secs(30 * 60);
/// So many failures in a row are worth telling the user.
const TROUBLE: u32 = 3;
/// No chore takes so long, and battles in the Builder Base neither.
const LONG: Duration = Duration::from_secs(20 * 60);
const LONGER: Duration = Duration::from_secs(60 * 60);

/// Whether the settings are still the ones something started with. Long chores end early
/// otherwise.
pub type Still<'a> = &'a (dyn Fn() -> bool + Sync);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Chore {
    Collect,
    Gifts,
    Rewards(Rewards),
    /// Looks into the Hero Hall, because levels' rewards don't show at home.
    Journey,
    Treasury,
    /// What's owned but stands nowhere.
    Unplaced,
    Buildings,
    Research,
    Pets,
    Equipment,
    /// After everything else that costs the same.
    Walls,
    /// Looks up what's upgraded and for how long.
    Works,
    Helpers,
    SuperTroops,
    Request,
    Donate,
    ClanGames,
    Capital,
    /// Attacks in the Clan Capital's raids.
    Raid,
    /// Signs up for ranked battles and plays them.
    Ranked,
    Obstacles,
    BuilderBase,
}

/// How the log calls it, like the switch that turns it on.
impl fmt::Display for Chore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Collect => "Collecting",
            Self::Gifts => "Free gifts",
            Self::Rewards(Rewards::Achievements) => "Achievements",
            Self::Rewards(Rewards::Season) => "Season rewards",
            Self::Rewards(Rewards::Journey) | Self::Journey => "Hero Journey",
            Self::Treasury => "Treasury",
            Self::Unplaced => "Placing items",
            Self::Buildings => "Building upgrades",
            Self::Research => "Research",
            Self::Pets => "Pets",
            Self::Equipment => "Equipment",
            Self::Walls => "Walls",
            Self::Works => "Reading upgrades",
            Self::Helpers => "Helpers",
            Self::SuperTroops => "Super troops",
            Self::Request => "Requesting troops",
            Self::Donate => "Donating",
            Self::ClanGames => "Clan Games",
            Self::Capital => "Clan Capital",
            Self::Raid => "Raid",
            Self::Ranked => "Ranked battles",
            Self::Obstacles => "Obstacles",
            Self::BuilderBase => "Builder Base",
        })
    }
}

impl Chore {
    /// In the order they're done: what brings loot, what spends it, and what speeds that up.
    /// Obstacles come after upgrades, which need builders more.
    pub(crate) const ALL: [Self; 24] = [
        Self::Collect,
        Self::Gifts,
        Self::Rewards(Rewards::Achievements),
        Self::Rewards(Rewards::Season),
        Self::Rewards(Rewards::Journey),
        Self::Journey,
        Self::Treasury,
        Self::Unplaced,
        Self::Buildings,
        Self::Research,
        Self::Pets,
        Self::Equipment,
        Self::Walls,
        Self::Works,
        Self::Helpers,
        Self::SuperTroops,
        Self::Request,
        Self::Donate,
        Self::ClanGames,
        Self::Raid,
        Self::Capital,
        Self::Ranked,
        Self::Obstacles,
        Self::BuilderBase,
    ];

    /// Whether it leaves a building selected.
    fn selects(self) -> bool {
        matches!(
            self,
            Self::Collect
                | Self::Rewards(_)
                | Self::Journey
                | Self::Treasury
                | Self::Helpers
                | Self::SuperTroops
                | Self::Request
                | Self::Obstacles
        )
    }

    fn takes_battles(self) -> bool {
        matches!(
            self,
            Self::SuperTroops | Self::ClanGames | Self::Raid | Self::Ranked | Self::BuilderBase
        )
    }

    /// The settings it depends on. Once they change it's due again.
    pub fn part(self, config: &Config) -> String {
        let Config {
            farming,
            upgrades,
            keep,
            ..
        } = config;
        match self {
            Self::Collect | Self::Gifts | Self::Rewards(_) | Self::Journey | Self::Treasury => {
                format!("{:?}", config.collect)
            }
            Self::Unplaced | Self::Buildings | Self::Research | Self::Walls => {
                format!("{upgrades:?} {keep:?}")
            }
            Self::Pets => format!("{:?} {keep:?}", config.pets),
            Self::Equipment => format!("{:?}", config.equipment),
            Self::Works => String::new(),
            Self::Helpers => config.helpers.to_string(),
            Self::SuperTroops => format!("{:?}", config.super_troops),
            Self::Request => format!("{} {}", farming.request, farming.request_text),
            Self::Donate => format!("{:?}", farming.donate),
            Self::ClanGames => format!("{} {}", farming.clan_games, config.builder.on),
            Self::Capital => format!("{:?} {keep:?} {}", config.capital, upgrades.reserved),
            Self::Raid => config.capital.raid.to_string(),
            Self::Ranked => format!("{} {:?}", farming.ranked, farming.ranked_script),
            Self::Obstacles => format!("{:?}", config.obstacles),
            Self::BuilderBase => format!("{:?}", config.builder),
        }
    }

    fn is_wanted(self, config: &Config) -> bool {
        match self {
            Self::Collect => config.collect.on,
            Self::Gifts => config.collect.gifts,
            Self::Rewards(_) | Self::Journey => config.collect.rewards,
            Self::Treasury => config.collect.treasury.is_some(),
            Self::Unplaced => config.upgrades.buildings.on && config.upgrades.new_buildings,
            Self::Buildings => config.upgrades.buildings.on || walls_are_first(config),
            Self::Walls => config.upgrades.walls.on && !walls_are_first(config),
            Self::Research => config.upgrades.research.on,
            Self::Pets => config.pets.on,
            Self::Equipment => config.equipment.on,
            Self::Works => true,
            Self::Helpers => config.helpers,
            // They're only for attacks.
            Self::SuperTroops => config.attacks() && !config.super_troops.active.is_empty(),
            Self::Request => config.farming.request,
            Self::Donate => config.farming.donate.give != Give::Nothing,
            // Most of them want attacks at home.
            Self::ClanGames => config.farming.clan_games && config.attacks(),
            Self::Capital => {
                let Capital {
                    collect,
                    contribute,
                    craft,
                    ..
                } = config.capital;
                collect || contribute || craft.is_some()
            }
            Self::Raid => config.capital.raid,
            Self::Ranked => config.farming.ranked,
            Self::Obstacles => config.obstacles.on,
            Self::BuilderBase => config.builder.on,
        }
    }
}

/// Whether the user put walls before other upgrades. Otherwise they take what's left.
fn walls_are_first(config: &Config) -> bool {
    let first = &config.upgrades.buildings.first;
    config.upgrades.walls.on && first.iter().any(|name| name == WALL)
}

impl Player {
    /// Does everything that's wanted and due, as the settings are when each one starts. For a
    /// visit while nobody plays that's only what doesn't take battles.
    pub async fn chores(&mut self, live: &Live, visit: bool) -> Result<(), Error> {
        let screen = self.screen();
        screen.wake().await?;
        // The user can have been there in the meantime.
        screen.forget_zoom();
        screen.home().await?;
        screen.stored().await?;
        for chore in Chore::ALL {
            let Some(config) = live.now() else { break };
            self.farm.scripts = live.scripts();
            self.screen().notes.follow(&config);
            if visit && chore.takes_battles() {
                continue;
            }
            if !chore.is_wanted(&config) || !self.screen().notes.is_due(chore) {
                continue;
            }
            // Other settings can change meanwhile.
            let part = chore.part(&config);
            let still = || live.now().is_some_and(|now| chore.part(&now) == part);
            let before = self.screen().taps;
            let span = info_span!("chore", %chore);
            self.run(chore, &config, &still).instrument(span).await?;
            // Its buttons would be in front of whatever is tapped next.
            if chore.selects() && self.screen().taps != before {
                self.screen().let_go().await?;
            }
        }
        Ok(())
    }

    /// Does one, and puts it off for as long as it can wait. An error if nothing can go on.
    async fn run(&mut self, chore: Chore, config: &Config, still: Still<'_>) -> Result<(), Error> {
        // Before it runs, so one that ends the whole round doesn't come first again.
        let failed = self.screen().notes.fail(chore);
        let taps = self.screen().taps;
        let limit = if chore == Chore::BuilderBase {
            LONGER
        } else {
            LONG
        };
        debug!("Starting");
        let done = tokio::time::timeout(limit, self.chore(chore, config, still)).await;
        let done = done.unwrap_or_else(|_| Err(Error::Odd("it took too long".into())));
        let wait = match done {
            Ok(wait) => {
                debug!("Done, due again in {} s", wait.as_secs());
                self.screen().notes.worked(chore);
                // One with nothing to do says nothing about the game.
                if self.screen().taps != taps {
                    self.screen().notes.failing.clear();
                }
                // It may have stopped for that.
                if still() { wait } else { EVERY_ROUND }
            }
            // The game says something, or the device is gone.
            Err(e @ (Error::Told(_) | Error::Lost(_))) => return Err(e),
            Err(e) => {
                let frame = self.screen().device.frame().await?;
                record::keep(&format!("{chore:?}").to_lowercase(), &frame);
                // If it's more than this chore, there's no way home either.
                self.screen().home().await?;
                // Once is nothing, but by now an update may have changed something.
                if self.screen().notes.failed(chore) == TROUBLE {
                    let text = format!("{chore} failed {TROUBLE} times: {e}");
                    self.screen().report(Event::Trouble(text));
                }
                self.screen().notes.failing.push(chore);
                if self.restarts().await? {
                    warn!("{chore} failed: {e}");
                    return Ok(());
                }
                let hours = failed.as_secs() / 3600;
                warn!("{chore} failed, trying again in {hours} h: {e}");
                failed
            }
        };
        self.screen().notes.put_off(chore, wait);
        Ok(())
    }

    /// If several fail one after the other it's most likely the game itself. Starts that again,
    /// and lets them try once more. `false` if there's no reason to, or it was just done.
    async fn restarts(&mut self) -> Result<bool, Error> {
        let just = self.restarted.is_some_and(|at| at.elapsed() < AGAIN);
        if self.screen().notes.failing.len() < IN_A_ROW || just {
            return Ok(false);
        }
        warn!("Starting the game again, {IN_A_ROW} chores failed in a row");
        self.restarted = Some(Instant::now());
        self.screen().restart().await?;
        self.screen().home().await?;
        let notes = &mut self.screen().notes;
        for chore in std::mem::take(&mut notes.failing) {
            notes.hurry(chore);
        }
        Ok(true)
    }

    /// Does one, and tells how long it can wait after that.
    async fn chore(
        &mut self,
        chore: Chore,
        config: &Config,
        still: Still<'_>,
    ) -> Result<Duration, Error> {
        let sometimes = self.minutes(SOMETIMES);
        match chore {
            Chore::Collect => self.screen().collect().await?,
            Chore::Gifts => {
                self.screen().take_gifts().await?;
            }
            Chore::Rewards(rewards) => {
                let sell = config.collect.sell_extras;
                return self.screen().claim_news(rewards, sell).await;
            }
            Chore::Journey => {
                let sell = config.collect.sell_extras;
                return self.screen().claim_journey(sell).await;
            }
            Chore::Treasury => {
                let below = config.collect.treasury.unwrap_or(0);
                return self.screen().collect_treasury(below).await;
            }
            Chore::Unplaced => {
                self.screen().place_items().await?;
                return Ok(EVERY_ROUND);
            }
            Chore::Buildings => return self.start(List::Buildings, config, still).await,
            Chore::Research => return self.start(List::Army, config, still).await,
            Chore::Pets => return self.start(List::Pets, config, still).await,
            Chore::Equipment => return self.start(List::Equipment, config, still).await,
            Chore::Walls => return self.start_walls(config, still).await,
            Chore::Works => return self.screen().look_at_works().await,
            Chore::Helpers => return self.screen().send_helpers().await,
            Chore::SuperTroops => {
                return self.screen().activate_supers(&config.super_troops).await;
            }
            Chore::Request => {
                let text = &config.farming.request_text;
                return self.screen().request_troops(text).await;
            }
            Chore::Donate => self.screen().donate(&config.farming.donate).await?,
            Chore::ClanGames => return self.screen().take_challenge(config.builder.on).await,
            Chore::Capital => {
                let (capital, upgrades) = (&config.capital, &config.upgrades);
                let screen = self.screen();
                return screen.visit_capital(capital, upgrades, config.keep).await;
            }
            Chore::Raid => return self.screen().raid().await,
            Chore::Ranked => return self.play_ranked(&config.farming).await,
            Chore::Obstacles => {
                self.screen()
                    .clear_obstacles(config.upgrades.reserved)
                    .await?
            }
            Chore::BuilderBase => {
                self.visit_builder_base(&config.builder, still).await?;
                if self.screen().notes.challenge == Some(Village::Builder) {
                    return Ok(EVERY_ROUND);
                }
                return Ok(Duration::from_secs(
                    u64::from(config.builder.every) * 60 * 60,
                ));
            }
        }
        Ok(sometimes)
    }

    /// Starts upgrades from a list of the home village.
    async fn start(
        &mut self,
        list: List,
        config: &Config,
        still: Still<'_>,
    ) -> Result<Duration, Error> {
        let (choice, wait) = match list {
            List::Army => (&config.upgrades.research, EVERY_ROUND),
            List::Pets => (&config.pets, EVERY_ROUND),
            List::Equipment => (&config.equipment, ORE),
            _ => (&config.upgrades.buildings, EVERY_ROUND),
        };
        let mut settings = config.upgrades.clone();
        settings.walls.on = walls_are_first(config);
        let wanted = Wanted {
            list,
            choice,
            settings: &settings,
            keep: config.keep,
            only_walls: false,
            still,
        };
        self.screen().upgrade(wanted).await?;
        Ok(wait)
    }

    async fn start_walls(&mut self, config: &Config, still: Still<'_>) -> Result<Duration, Error> {
        let wanted = Wanted {
            list: List::Buildings,
            choice: &config.upgrades.buildings,
            settings: &config.upgrades,
            keep: config.keep,
            only_walls: true,
            still,
        };
        self.screen().upgrade(wanted).await?;
        Ok(EVERY_ROUND)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_that_spends_is_wanted_at_first() {
        let config = Config::default();
        let wanted: Vec<Chore> = Chore::ALL
            .into_iter()
            .filter(|chore| chore.is_wanted(&config))
            .collect();
        let expected = [
            Chore::Collect,
            Chore::Gifts,
            Chore::Rewards(Rewards::Achievements),
            Chore::Rewards(Rewards::Season),
            Chore::Rewards(Rewards::Journey),
            Chore::Journey,
            Chore::Works,
        ];
        assert_eq!(wanted, expected);
    }
}
