//! Follows a battle after the units are placed: casts spells, uses abilities, and
//! ends it when the rule says so.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use coc_device::Error;
use coc_game::Frame;
use coc_script::Square;
use coc_vision::scene;
use coc_vision::screens::battle;
use coc_vision::screens::cards::Kind;
use coc_vision::{Base, Loot, Outcome, Word};
use serde_json::json;
use tracing::{debug, info};

use crate::attack::aim;
use crate::attack::bar::{Bar, Slot};
use crate::attack::end::{self, Watch};
use crate::attack::farm::Farm;
use crate::attack::on_screen;
use crate::attack::support::{self, Moment};
use crate::config::{Ability, End, Goal, WARDEN};
use crate::report::{Attack, Village};
use crate::screen::Look;
use crate::screen::view::View;

/// A battle takes three minutes at most, and half a minute to start.
pub(crate) const BATTLE: Duration = Duration::from_secs(215);
/// How long its result may take after a script played until the end.
const RESULT: Duration = Duration::from_secs(20);
/// When the first spell can be cast after the last unit was placed, and the time between two.
pub(crate) const FIRST_SPELL: Duration = Duration::from_secs(2);
const EACH_SPELL: Duration = Duration::from_secs(3);
/// How long spells wait for a good moment. After that they're cast wherever they do most.
const PATIENCE: Duration = Duration::from_secs(30);
/// The same for the Grand Warden's ability.
const WARDEN_WAITS: Duration = Duration::from_secs(45);
/// How long a spell that helps units works, and Freeze. Most do it a bit longer.
const HELPS: Duration = Duration::from_secs(12);
const FREEZES: Duration = Duration::from_secs(5);
/// Below this health in percent a hero is hurt.
const HURT: f64 = 0.6;
/// When everything that's left is used, before the time is over.
const LAST: Duration = Duration::from_secs(165);
/// How long what's left has to change something, before a battle that's stuck is ended.
const GRACE: Duration = Duration::from_secs(12);
/// His ability protects everyone around him.
/// Time between two pictures to see what moves.
const APART: Duration = Duration::from_millis(250);

/// What's still to do after all troops are placed.
pub(crate) struct Support {
    /// When the last one was placed.
    pub since: Instant,
    pub bar: Bar,
    /// Where spells that help units still work, and until when.
    pub busy: Vec<((f64, f64), Duration)>,
    /// The middles of frozen defenses, and until when they are.
    pub frozen: Vec<((f64, f64), Duration)>,
    /// Which spells are still to come.
    pub order: VecDeque<usize>,
    /// When to look for a place for the next one.
    pub next: Duration,
    pub spells: Vec<Slot>,
    /// Those that didn't use their ability yet, and should at some time.
    pub heroes: Vec<Hero>,
    pub goal: Goal,
    /// Since when all that's left is used, whatever the moment.
    pub hurry: Option<Instant>,
    /// Whether units were seen the last time.
    pub anyone: bool,
}

impl Support {
    /// Nothing more to do but to watch.
    pub(crate) fn none(bar: Bar, goal: Goal) -> Self {
        Self {
            since: Instant::now(),
            bar,
            busy: Vec::new(),
            frozen: Vec::new(),
            order: VecDeque::new(),
            next: FIRST_SPELL,
            spells: Vec::new(),
            heroes: Vec::new(),
            goal,
            hurry: None,
            anyone: false,
        }
    }

    /// Whether there's nothing more to do but to watch.
    fn is_done(&self) -> bool {
        self.order.is_empty() && self.heroes.is_empty()
    }

    /// Whether there's something left that can help someone who still fights.
    fn has_more(&self, frame: &Frame) -> bool {
        let ready = |hero| {
            self.bar
                .health(frame, hero)
                .is_some_and(|health| health.ready)
        };
        let ability = self.heroes.iter().map(|hero| &hero.slot).any(ready);
        ability || self.anyone && !self.order.is_empty()
    }

    fn has_warden(&self) -> bool {
        let mut heroes = self.heroes.iter();
        heroes.any(|hero| hero.ability.protect && is_warden(&hero.slot))
    }
}

/// A hero who may still use the ability.
#[derive(Clone, Debug)]
pub(crate) struct Hero {
    pub slot: Slot,
    pub ability: Ability,
    /// Since when, once the health shows.
    pub fights: Option<Instant>,
}

pub(crate) fn is_warden(hero: &Slot) -> bool {
    hero.name.as_deref() == Some(WARDEN)
}

/// What a battle showed last.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Seen {
    pub damage: u32,
    /// What was left to take.
    pub left: Loot,
}

impl Farm {
    /// Follows the battle and ends it if the rule says so, until the result.
    pub(crate) async fn see_through(
        &mut self,
        start: Instant,
        rule: &End,
        (offered, seen): (Loot, Seen),
        base: &Base,
        mut support: Support,
    ) -> Result<Attack, Error> {
        let Seen {
            mut damage,
            mut left,
        } = seen;
        let mut watch = Watch::default();
        // Why it should have ended the last time.
        let mut reason = None;
        // When it was last told to end.
        let mut ended: Option<Instant> = None;
        let end = (start + BATTLE).max(Instant::now() + RESULT);
        while Instant::now() < end {
            let look = self.screen.look().await?;
            match look.view {
                View::Result | View::Home => {
                    let seconds = start.elapsed().as_secs() as u32;
                    // If the result can't be read, it's what was seen last.
                    let taken = |before: u32, after: u32| before.saturating_sub(after);
                    let mut outcome = Outcome {
                        damage,
                        loot: Loot {
                            gold: taken(offered.gold, left.gold),
                            elixir: taken(offered.elixir, left.elixir),
                            dark_elixir: offered
                                .dark_elixir
                                .map(|dark| taken(dark, left.dark_elixir.unwrap_or(0))),
                        },
                    };
                    if look.view == View::Result {
                        let seen = outcome.loot;
                        outcome = self.outcome(damage).await?.unwrap_or(outcome);
                        // A digit that can't be read makes it too small.
                        let loot = &mut outcome.loot;
                        loot.gold = loot.gold.max(seen.gold);
                        loot.elixir = loot.elixir.max(seen.elixir);
                        loot.dark_elixir = loot.dark_elixir.max(seen.dark_elixir);
                    }
                    let Outcome { damage, loot } = outcome;
                    info!(
                        "Got {} gold and {} elixir, {damage}% in {seconds} s",
                        loot.gold, loot.elixir
                    );
                    self.screen.pause(0.5, 2.0).await;
                    return Ok(Attack {
                        village: Village::Home,
                        offered: Some(offered),
                        gained: loot,
                        damage,
                        seconds,
                    });
                }
                View::Battle => {
                    let scene = self.screen.known.scene(&look.frame);
                    let (now, done) = (self.screen.loot(&look.frame), battle::damage(&scene));
                    left = now.unwrap_or(left);
                    damage = done.unwrap_or(damage);
                    if ended.is_none() {
                        if start.elapsed() > LAST {
                            support.hurry.get_or_insert_with(Instant::now);
                        }
                        let faster = battle::faster(&scene).filter(|_| support.is_done());
                        self.help(&mut support, base, &look.frame).await?;
                        if let Some((x, y)) = faster {
                            self.screen.tap(x, y, 0.05, 0.05).await?;
                        }
                    }
                    // Without a star the button says Surrender.
                    let star = look.words.iter().any(|seen| seen.word == Word::EndBattle);
                    let state = end::Look {
                        time: start.elapsed(),
                        loot: now,
                        damage: done,
                        star,
                    };
                    // One picture can be misread, so two have to agree.
                    let now = watch.over(rule, state);
                    let mut why = now.filter(|_| now == reason);
                    reason = now;
                    if ended.is_none() && why.is_some_and(end::is_stuck) {
                        if support.hurry.is_none() && support.has_more(&look.frame) {
                            info!("Using the spells and abilities that are left");
                            support.hurry = Some(Instant::now());
                        }
                        let waits = support.hurry.is_some_and(|since| since.elapsed() < GRACE);
                        why = why.filter(|_| !waits);
                    }
                    let waited = ended.is_none_or(|at| at.elapsed() > Duration::from_secs(8));
                    if let Some(why) = why.filter(|_| waited) {
                        info!("Ending the battle, {why}");
                        self.end(&look).await?;
                        ended = Some(Instant::now());
                    }
                }
                _ => {}
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        Err(Error::Odd("a battle that doesn't end".into()))
    }

    /// Lets heroes use their ability if it's time, or all who still have it. Forgets those that
    /// used it.
    pub(crate) async fn abilities(
        &mut self,
        bar: &mut Bar,
        heroes: &mut Vec<Hero>,
        all: bool,
        frame: &Frame,
    ) -> Result<(), Error> {
        let is_ready = |hero: &Hero| {
            bar.health(frame, &hero.slot)
                .is_none_or(|health| health.ready)
        };
        heroes.retain(is_ready);
        for hero in heroes.iter_mut() {
            let Some(health) = bar.health(frame, &hero.slot) else {
                continue;
            };
            let fights = hero
                .fights
                .get_or_insert_with(Instant::now)
                .elapsed()
                .as_secs();
            let left = (health.left * 100.0).round() as u32;
            let Ability { below, after, .. } = hero.ability;
            if all
                || below.is_some_and(|below| left < below)
                || after.is_some_and(|after| fights >= after.into())
            {
                let name = hero.slot.name.as_deref().unwrap_or("A hero");
                info!("{name} uses the ability after {fights} s, at {left}% health");
                bar.use_ability(&mut self.screen, &hero.slot).await?;
                if let Some(recording) = &mut self.recording {
                    recording.note("ability", json!({"unit": hero.slot.name}));
                }
            }
        }
        Ok(())
    }

    /// Casts the next spell or uses the abilities, if it's time.
    async fn help(
        &mut self,
        support: &mut Support,
        base: &Base,
        frame: &Frame,
    ) -> Result<(), Error> {
        let now = support.since.elapsed();
        // Everyone who's healthy, too, once it's the last chance.
        let all = support.hurry.is_some();
        self.abilities(&mut support.bar, &mut support.heroes, all, frame)
            .await?;
        if support.order.is_empty() && !support.has_warden() {
            return Ok(());
        }
        // Also between spells, so units don't get lost.
        let frames = self.see(base, &support.bar).await?;
        let Some(sight) = &mut self.sight else {
            return Ok(());
        };
        let scene = sight.scene(&frames, base);
        support.anyone = !scene.groups.is_empty();
        let hurt = frames.last().map_or_else(Vec::new, |frame| {
            let weak = |hero: &&Slot| {
                let health = support.bar.health(frame, hero);
                health.is_some_and(|health| health.left < HURT)
            };
            let heroes = support
                .bar
                .slots
                .iter()
                .filter(|slot| slot.kind == Kind::Hero);
            let names: Vec<_> = heroes
                .filter(weak)
                .filter_map(|hero| hero.name.clone())
                .collect();
            let units = sight.field.units.iter();
            let weak = units.filter(|unit| unit.ours && names.contains(&unit.name));
            weak.map(|unit| unit.place).collect()
        });
        if support.has_warden() {
            // Where he is, or the largest group, which he mostly follows.
            let units = &mut sight.field.units.iter();
            let warden = units.find(|unit| unit.ours && unit.name == WARDEN);
            let place = warden
                .map(|unit| unit.place)
                .or(scene.groups.first().copied());
            let threat = place.map_or(0.0, |place| support::threat(place, &scene.standing));
            if threat >= support::PROTECTS || now > WARDEN_WAITS && threat > 0.0 {
                self.protect(support, frame).await?;
            }
        }
        let Some(spell) = support.order.front() else {
            return Ok(());
        };
        let spell = &support.spells[*spell];
        let name = spell.name.as_deref().unwrap_or("");
        if now < support.next {
            return Ok(());
        }
        support.busy.retain(|(_, until)| now < *until);
        support.frozen.retain(|(_, until)| now < *until);
        let frozen: Vec<(f64, f64)> = support.frozen.iter().map(|(place, _)| *place).collect();
        let busy: Vec<(f64, f64)> = support.busy.iter().map(|(place, _)| *place).collect();
        let moment = Moment {
            late: now > PATIENCE || support.hurry.is_some(),
            hurt: &hurt,
            frozen: &frozen,
        };
        let (groups, standing) = (&scene.groups, &scene.standing);
        let place = support::place(name, support.goal, groups, standing, &busy, moment);
        let Some(place) = place else {
            // Another one may have a good place now.
            support.order.rotate_left(1);
            return Ok(());
        };
        // It lasts long enough for others around its target, too.
        let radius = self.screen.known.spells.get(name).copied();
        let ice = radius.filter(|_| name == "Freeze").map(|radius| {
            let others = support::defenses(standing, &frozen);
            let target = others.iter().find(|one| (one.x, one.y) == place);
            let target = target.copied().unwrap_or(Square {
                x: place.0,
                y: place.1,
                size: 0.0,
            });
            let at = aim::cover(radius, &target, &others, |(x, y)| base.in_reach(x, y));
            let hit = others.into_iter().filter(|one| aim::hits(radius, at, one));
            (at, hit.map(|one| (one.x, one.y)).collect::<Vec<_>>())
        });
        let at = ice.as_ref().map_or(place, |(at, _)| *at);
        if support.bar.pick(&mut self.screen, spell).await? {
            // Its target can be gone by now. Then there's another one the next time.
            if !support::helps(name) {
                let frame = self.screen.device.frame().await?;
                let sight = self.sight.as_ref();
                if sight.is_some_and(|sight| !sight.stands(&frame, base, place)) {
                    return Ok(());
                }
            }
            debug!("Casting {name}");
            self.screen.taps(&on_screen(base, &[at])).await?;
            if let Some(recording) = &mut self.recording {
                recording.note("spell", json!({"unit": name, "on": [at]}));
            }
        }
        if support::helps(name) {
            support.busy.push((place, now + HELPS));
        }
        let hit = ice.into_iter().flat_map(|(_, hit)| hit);
        support
            .frozen
            .extend(hit.map(|place| (place, now + FREEZES)));
        support.order.pop_front();
        support.next = now + EACH_SPELL;
        Ok(())
    }

    /// The Grand Warden uses his ability for the others, however healthy he is.
    async fn protect(&mut self, support: &mut Support, frame: &Frame) -> Result<(), Error> {
        let mut heroes = support.heroes.iter().map(|hero| &hero.slot);
        let Some(warden) = heroes.find(|hero| is_warden(hero)).cloned() else {
            return Ok(());
        };
        if support
            .bar
            .health(frame, &warden)
            .is_none_or(|health| !health.ready)
        {
            return Ok(());
        }
        info!("{WARDEN} protects the others");
        support.bar.use_ability(&mut self.screen, &warden).await?;
        support.heroes.retain(|hero| !is_warden(&hero.slot));
        if let Some(recording) = &mut self.recording {
            recording.note("ability", json!({"unit": WARDEN}));
        }
        Ok(())
    }

    /// Some pictures, far enough apart to see what moves.
    pub(crate) async fn frames(&mut self, count: usize) -> Result<Vec<Frame>, Error> {
        let mut out = Vec::new();
        while out.len() < count {
            let start = Instant::now();
            out.push(self.screen.device.frame().await?);
            tokio::time::sleep(APART.saturating_sub(start.elapsed())).await;
        }
        Ok(out)
    }

    /// The result, once its numbers stopped counting up. They start at 0, but there was at least
    /// so much damage.
    async fn outcome(&mut self, least: u32) -> Result<Option<Outcome>, Error> {
        let (start, mut last) = (Instant::now(), None);
        while start.elapsed() < Duration::from_secs(8) {
            let frame = self.screen.device.frame().await?;
            let now = battle::outcome(&self.screen.known.scene(&frame));
            if now == last && now.as_ref().is_some_and(|now| now.damage >= least) {
                return Ok(now);
            }
            last = now;
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        // An update of the game can have moved it.
        let frame = self.screen.device.frame().await?;
        let known = &self.screen.known;
        let found = scene::around(&frame, |frame| battle::outcome(&known.scene(frame)));
        let found = found.map(|(outcome, _)| outcome);
        Ok(found.filter(|outcome| outcome.damage >= least))
    }

    /// Leaves a running battle, which the game wants to have confirmed.
    pub(crate) async fn end(&mut self, look: &Look) -> Result<(), Error> {
        if !self.screen.press(look, Word::EndBattle).await? {
            self.screen.press(look, Word::Surrender).await?;
        }
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(4) {
            self.screen.pause(0.4, 0.8).await;
            let look = self.screen.look().await?;
            if look.view == View::Result || self.screen.press(&look, Word::Okay).await? {
                break;
            }
        }
        Ok(())
    }
}
