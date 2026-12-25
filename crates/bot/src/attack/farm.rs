//! Farms: finds a base with enough loot, attacks it and comes home.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use coc_device::Error;
use coc_game::Frame;
use coc_vision::scene::{Place, middle};
use coc_vision::screens::battle;
use coc_vision::{Base, Loot, Word, base};

use crate::attack::plan;
use crate::attack::sight::Sight;
use crate::config::{Army, Config, Farming, Full, Rule, Scouted};
use crate::live::Live;
use crate::record::{self, Recording};
use crate::report::{Attack, Doing, Event};
use crate::screen::view::View;
use crate::screen::{Look, Screen};
use humantouch::math::Rng;
use tracing::{info, warn};

/// The squares the detector looks at, in screen heights. Whole bases are small
/// when zoomed out, so not the full height.
pub const SIDE: f64 = 0.6;
/// How sure the detector has to be to count at all.
pub const LEAST: f32 = 0.5;

/// From where to where to move a base to see its lower side, which starts so far down, in parts
/// of the screen's height. It has to be this much better to attack it there.
const DOWN: Place = middle(0.0, 370.0);
const UP: Place = middle(0.0, 210.0);
const LOW: f64 = 0.64;
const BETTER: f64 = 0.15;
/// How long to look at a base's other side at most. After half a minute the battle begins.
const LOOKS: Duration = Duration::from_secs(8);
/// How long to look for bases, and how often in a row none may come up.
const SEARCH: Duration = Duration::from_secs(180);
const FRUITLESS: u32 = 3;
/// How much worse it may look once it's moved back, and how often to look.
const WORSE: f64 = 0.3;
const VIEWS: usize = 3;

/// How long to try to read a base that can't be skipped.
const READS: Duration = Duration::from_secs(15);
/// How long the loot may stay unreadable.
const PATIENCE: Duration = Duration::from_secs(6);
/// So many in a row aren't bad luck any more.
const UNREAD: u32 = 3;

pub struct Farm {
    pub screen: Screen,
    /// Attack scripts by their ids.
    pub scripts: HashMap<String, String>,
    pub rng: Rng,
    /// How many searches in a row brought no base at all.
    pub(crate) fruitless: u32,
    /// Of the attack that runs, for developing.
    pub recording: Option<Recording>,
    /// Sees the battle, if there's a use for it.
    pub(crate) sight: Option<Sight>,
}

impl Farm {
    /// One search and its attack, from home to home. `None` if nothing good came within `bases`,
    /// or the user wants something else by now.
    pub async fn once(&mut self, live: &Live, bases: usize) -> Result<Option<Attack>, Error> {
        let Some(mut config) = live.now().filter(Config::attacks) else {
            return Ok(None);
        };
        self.screen.doing(Doing::Searching);
        self.screen.set_army(&config.farming.army).await?;
        self.screen.home().await?;
        self.screen.zoom_out().await?;
        let fills = Full::of(&battle::fills(&self.screen.device.frame().await?));
        let (mut seen, mut last) = (0, None);
        // Since when the loot can't be read.
        let mut unread = None;
        // How many in a row couldn't be read at all.
        let mut lost = 0;
        // What a base was chosen for, until it's attacked or skipped.
        let mut chosen: Option<(Rule, Loot)> = None;
        let start = Instant::now();
        while start.elapsed() < SEARCH {
            let look = self.screen.look().await?;
            match look.view {
                View::Home => self.screen.go(&look, Word::Battle).await?,
                View::BattleMenu => self.screen.go(&look, Word::FindMatch).await?,
                View::Army => match &config.farming.army {
                    Army::Recipe { place }
                        if self.screen.notes.army.as_ref() != Some(&config.farming.army) =>
                    {
                        // Also if it isn't there, so it isn't looked for again.
                        let found = self
                            .screen
                            .load_army(place.saturating_sub(1) as usize)
                            .await?;
                        self.screen.notes.army = Some(config.farming.army.clone());
                        if found {
                            info!("Loaded saved army {place}");
                        } else {
                            warn!("There's no saved army {place}, using the one that's set");
                        }
                    }
                    _ => self.screen.go(&look, Word::Attack).await?,
                },
                View::Scout => {
                    // Two pictures have to agree, clouds can hide a digit.
                    let loot = self.screen.loot(&look.frame);
                    if loot.is_none() || loot != last {
                        last = loot;
                        let since = *unread.get_or_insert_with(Instant::now);
                        if since.elapsed() > PATIENCE && self.screen.find_loot(&look.frame) {
                            unread = None;
                        } else if since.elapsed() > PATIENCE {
                            lost += 1;
                            if lost == UNREAD {
                                record::keep("loot", &look.frame);
                                return Err(Error::Odd("the loot can't be read".into()));
                            }
                            warn!("Can't read the loot, next base");
                            self.screen.go(&look, Word::Next).await?;
                            (unread, last) = (None, None);
                        }
                        continue;
                    }
                    let Some(loot) = loot else { continue };
                    (unread, lost) = (None, 0);
                    // Another army needs another search.
                    let army = &config.farming.army;
                    let goes_on = |now: &Config| now.attacks() && now.farming.army == *army;
                    let Some(now) = live.now().filter(goes_on) else {
                        info!("Ending the search, the settings changed");
                        self.screen.go(&look, Word::EndBattle).await?;
                        self.screen.home().await?;
                        return Ok(None);
                    };
                    config = now;
                    let settings = &config.farming;
                    let full = if settings.only_what_fits {
                        fills
                    } else {
                        Full::default()
                    };
                    seen += 1;
                    let since = Instant::now();
                    let Loot { gold, elixir, .. } = loot;
                    let dark = loot.dark_elixir.map(|dark| format!(", {dark} dark"));
                    let dark = dark.unwrap_or_default();
                    info!("Base {seen}: {gold} gold, {elixir} elixir{dark}");
                    let any = settings
                        .any_after
                        .is_some_and(|n| self.screen.notes.skipped >= n);
                    let rules: Vec<Rule> = if any {
                        settings.rules.iter().map(Rule::for_any).collect()
                    } else {
                        settings.rules.clone()
                    };
                    let rules: Vec<&Rule> = rules
                        .iter()
                        .filter(|rule| rule.may_fit(&loot, full))
                        .collect();
                    // Reading the whole base takes longer, so only if it's worth it.
                    if !rules.is_empty()
                        && let Some((base, scouted)) = self.read_base().await?
                        && let Some(rule) =
                            rules.iter().find(|rule| rule.fits(&scouted, &loot, full))
                        && let Some(base) = {
                            chosen = Some(((*rule).clone(), loot));
                            self.choose_view(rule, base, since).await?
                        }
                        && let Some(attack) = self.attack(settings, rule, loot, &base).await?
                    {
                        self.screen.notes.skipped = 0;
                        self.screen.report(Event::Attacked(attack));
                        self.screen.home().await?;
                        return Ok(Some(attack));
                    }
                    // The time to look at it may have run out.
                    if chosen.is_some() && self.screen.look().await?.view != View::Scout {
                        continue;
                    }
                    chosen = None;
                    self.screen.notes.skipped += 1;
                    if seen == bases {
                        info!("Nothing worth attacking");
                        self.screen.go(&look, Word::EndBattle).await?;
                        self.screen.home().await?;
                        return Ok(None);
                    }
                    self.screen.pause(0.4, 1.5).await;
                    self.screen.go(&look, Word::Next).await?;
                    last = None;
                }
                // It began by itself, so there's nothing left to choose.
                View::Battle if seen > 0 => {
                    let settings = &config.farming;
                    if let Some((rule, loot)) = chosen.take() {
                        warn!("The battle began while looking at the base");
                        let attack = self.attack_in_view(settings, &rule, loot).await?;
                        if attack.is_some() {
                            return Ok(attack);
                        }
                    }
                    self.screen.go(&look, Word::EndBattle).await?;
                    self.screen.home().await?;
                    return Ok(None);
                }
                // Clouds. While it searches there's a button to go back, in a corner.
                View::Unknown | View::Battle => {
                    tokio::time::sleep(Duration::from_millis(200)).await
                }
                View::Result if self.is_searching(&look) => {
                    tokio::time::sleep(Duration::from_millis(200)).await
                }
                _ => self.screen.clear(&look).await?,
            }
        }
        // If nothing came up at all, it's not about the bases.
        if seen == 0 {
            record::keep("search", &self.screen.device.frame().await?);
            self.fruitless += 1;
            if self.fruitless >= FRUITLESS {
                self.fruitless = 0;
                return Err(Error::Odd("no base came up".into()));
            }
            // In high leagues that's just how it is at times.
            warn!("No base came up");
        } else {
            info!("Nothing worth attacking");
        }
        self.screen.home().await?;
        Ok(None)
    }

    /// Attacks the base that's in view already, like one of the goblins'. `None` if that doesn't
    /// work.
    pub async fn attack_in_view(
        &mut self,
        settings: &Farming,
        rule: &Rule,
        loot: Loot,
    ) -> Result<Option<Attack>, Error> {
        // It can't be skipped, so clouds or a message get some time to go away.
        let start = Instant::now();
        let base = loop {
            self.screen.zoom_out().await?;
            if let Some((base, _)) = self.read_base().await? {
                break base;
            }
            if start.elapsed() > READS {
                return Ok(None);
            }
            self.screen.pause(0.8, 1.4).await;
        };
        let attack = self.attack(settings, rule, loot, &base).await?;
        if let Some(attack) = attack {
            self.screen.report(Event::Attacked(attack));
            self.screen.home().await?;
        }
        Ok(attack)
    }

    /// Whether the way back that's shown is the one of a search, not of a battle that's over.
    fn is_searching(&self, look: &Look) -> bool {
        let mut words = look.words.iter();
        let back = words.find(|seen| seen.word == Word::Return);
        back.is_some_and(|seen| (seen.at.0 as f64) < 0.3 * self.screen.height())
    }

    /// The base in view.
    async fn read_view(&mut self) -> Result<Option<(Base, Frame)>, Error> {
        let frame = self.screen.device.frame().await?;
        let known = &mut self.screen.known;
        let found = known.detector.find(&frame, LEAST, SIDE);
        let found = found.map_err(|e| Error::Odd(format!("no detector: {e}")))?;
        Ok(base::read(&frame, &found, &known.kinds).map(|base| (base, frame)))
    }

    /// The lower side of a large base is behind the cards. Looks at that, too, and stays there if
    /// it's better to attack. `None` if the base can't be read any more.
    async fn choose_view(
        &mut self,
        rule: &Rule,
        base: Base,
        since: Instant,
    ) -> Result<Option<Base>, Error> {
        let bottom = base.buildings.iter().map(|building| {
            let half = f64::from(building.size) / 2.0;
            let middle = (f64::from(building.a) + half, f64::from(building.b) + half);
            base.grid.screen(middle.0, middle.1).1
        });
        let bottom = bottom.fold(0.0, f64::max);
        // A script counts on the usual view.
        let late = |after: Duration| since.elapsed() > after;
        if rule.script.is_some() || bottom < LOW * self.screen.height() || late(LOOKS) {
            return Ok(Some(base));
        }
        let sides = rule.sides as usize;
        let worth =
            |farm: &Self, base: &Base| plan::best(base, rule.goal, sides, &farm.screen.known.reach);
        let usual = worth(self, &base);
        self.screen.pull_places(DOWN, UP).await?;
        self.screen.pause(0.6, 0.9).await;
        if let Some((lower, _)) = self.read_view().await?
            && worth(self, &lower) > usual + BETTER
        {
            info!("Attacking the lower side");
            return Ok(Some(lower));
        }
        self.screen.pull_places(UP, DOWN).await?;
        // It has to look about as good as before. If not, it's still moving, or can't be read.
        for _ in 0..VIEWS {
            self.screen.pause(0.6, 0.9).await;
            if late(LOOKS * 2) {
                break;
            }
            let Some((base, frame)) = self.read_view().await? else {
                continue;
            };
            if worth(self, &base) > usual - WORSE {
                return Ok(Some(base));
            }
            record::keep("view", &frame);
        }
        warn!("Can't read this base any more");
        Ok(None)
    }

    /// The base in view, and what rules want to know about it.
    async fn read_base(&mut self) -> Result<Option<(Base, Scouted)>, Error> {
        let Some((base, frame)) = self.read_view().await? else {
            warn!("Can't read this base");
            return Ok(None);
        };
        let known = &mut self.screen.known;
        let collectors = known.collectors.read(&frame, &base.grid, &base.buildings);
        let halls = known.halls.read(&frame, &base.grid, &base.buildings);
        let mut scouted = Scouted {
            collectors: collectors.iter().map(|reading| reading.state).collect(),
            town_hall: halls.first().map(|reading| reading.level),
        };
        scouted.collectors.sort_by(|a, b| b.cmp(a));
        let hall = scouted
            .town_hall
            .map_or("unknown".into(), |level| level.to_string());
        let fills = scouted.collectors.iter().map(|fill| format!("{fill}%"));
        let fills = fills.collect::<Vec<_>>().join(", ");
        info!("Town Hall {hall}, collectors {fills}");
        Ok(Some((base, scouted)))
    }
}
