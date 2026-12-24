//! Follows a battle after the units are placed: casts spells, uses abilities, and
//! ends it when the rule says so.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use coc_device::Error;
use coc_game::Frame;
use coc_vision::screens::battle;
use coc_vision::{Base, Loot, Outcome, Word};
use serde_json::json;

use crate::attack::bar::{Bar, Slot};
use crate::attack::end::{self, Watch};
use crate::attack::farm::Farm;
use crate::attack::on_screen;
use crate::attack::support;
use crate::config::{End, Goal};
use crate::report::{Attack, Village};
use crate::screen::Look;
use crate::screen::view::View;

/// A battle takes three minutes at most, and half a minute to start.
pub(crate) const BATTLE: Duration = Duration::from_secs(215);
/// How long its result may take after a script played until the end.
const RESULT: Duration = Duration::from_secs(20);
/// When the first spell is cast after the last unit was placed, and the time
/// between two.
pub(crate) const FIRST_SPELL: Duration = Duration::from_secs(4);
const EACH_SPELL: Duration = Duration::from_secs(5);
/// How long a spell that helps units works. Most do it a bit longer.
const HELPS: Duration = Duration::from_secs(12);
/// Time between two pictures to see what moves.
const APART: Duration = Duration::from_millis(250);

/// What's still to do after all troops are placed.
pub(crate) struct Support {
    /// When the last one was placed.
    pub since: Instant,
    pub bar: Bar,
    /// Where spells that help units still work, and until when.
    pub busy: Vec<((f64, f64), Duration)>,
    /// Which spells are still to come.
    pub order: VecDeque<usize>,
    /// When to look for a place for the next one.
    pub next: Duration,
    pub spells: Vec<Slot>,
    /// Those that didn't use their ability yet, and below which health in percent
    /// they should.
    pub heroes: Vec<Slot>,
    pub limit: Option<u32>,
    pub goal: Goal,
}

impl Support {
    /// Nothing more to do but to watch.
    pub(crate) fn none(bar: Bar, goal: Goal) -> Self {
        Self {
            since: Instant::now(),
            bar,
            busy: Vec::new(),
            order: VecDeque::new(),
            next: FIRST_SPELL,
            spells: Vec::new(),
            heroes: Vec::new(),
            limit: None,
            goal,
        }
    }

    /// Whether there's nothing more to do but to watch.
    fn is_done(&self) -> bool {
        self.order.is_empty() && (self.heroes.is_empty() || self.limit.is_none())
    }
}

impl Farm {
    /// Follows the battle and ends it if the rule says so, until the result.
    pub(crate) async fn see_through(
        &mut self,
        start: Instant,
        rule: &End,
        offered: Loot,
        base: &Base,
        mut support: Support,
    ) -> Result<Attack, Error> {
        let (mut watch, mut left, mut damage) = (Watch::default(), offered, 0);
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
                        outcome = self.outcome().await?.unwrap_or(outcome);
                        // A digit that can't be read makes it too small.
                        let loot = &mut outcome.loot;
                        loot.gold = loot.gold.max(seen.gold);
                        loot.elixir = loot.elixir.max(seen.elixir);
                        loot.dark_elixir = loot.dark_elixir.max(seen.dark_elixir);
                    }
                    let Outcome { damage, loot } = outcome;
                    self.screen.log(format!(
                        "Got {} gold and {} elixir, {damage}% in {seconds} s",
                        loot.gold, loot.elixir
                    ));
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
                    let (now, done) = (battle::loot(&scene), battle::damage(&scene));
                    left = now.unwrap_or(left);
                    damage = done.unwrap_or(damage);
                    if ended.is_none() {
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
                    let why = watch.over(rule, state);
                    let waited = ended.is_none_or(|at| at.elapsed() > Duration::from_secs(8));
                    if let Some(why) = why.filter(|_| waited) {
                        self.screen.log(format!("Ending the battle, {why}"));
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

    /// Lets heroes use their ability whose health is below `limit` in percent.
    /// Forgets those that used it.
    pub(crate) async fn abilities(
        &mut self,
        bar: &mut Bar,
        heroes: &mut Vec<Slot>,
        limit: Option<u32>,
        frame: &Frame,
    ) -> Result<(), Error> {
        let Some(limit) = limit else { return Ok(()) };
        heroes.retain(|hero| bar.health(frame, hero).is_none_or(|health| health.ready));
        for hero in heroes.iter() {
            let Some(health) = bar.health(frame, hero) else {
                continue;
            };
            let left = (health.left * 100.0).round() as u32;
            if left < limit {
                let name = hero.name.as_deref().unwrap_or("A hero");
                self.screen
                    .log(format!("{name} uses the ability at {left}% health"));
                bar.use_ability(&mut self.screen, hero).await?;
                if let Some(recording) = &mut self.recording {
                    recording.note("ability", json!({"unit": hero.name}));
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
        self.abilities(&mut support.bar, &mut support.heroes, support.limit, frame)
            .await?;
        let Some(spell) = support.order.front() else {
            return Ok(());
        };
        let spell = &support.spells[*spell];
        let name = spell.name.as_deref().unwrap_or("");
        // Also between spells, so units don't get lost.
        let frames = self.see(base, &support.bar).await?;
        let Some(sight) = &mut self.sight else {
            return Ok(());
        };
        let scene = sight.scene(&frames, base);
        if now < support.next {
            return Ok(());
        }
        support.busy.retain(|(_, until)| now < *until);
        let busy: Vec<(f64, f64)> = support.busy.iter().map(|(place, _)| *place).collect();
        let place = support::place(name, support.goal, &scene.groups, &scene.standing, &busy);
        let Some(place) = place else {
            // Another one may have a good place now.
            support.order.rotate_left(1);
            return Ok(());
        };
        if support.bar.pick(&mut self.screen, spell).await? {
            // Its target can be gone by now. Then there's another one the next time.
            if !support::helps(name) {
                let frame = self.screen.device.frame().await?;
                let sight = self.sight.as_ref();
                if sight.is_some_and(|sight| !sight.stands(&frame, base, place)) {
                    return Ok(());
                }
            }
            self.screen.log(format!("Casting {name}"));
            self.screen.taps(&on_screen(base, &[place])).await?;
            if let Some(recording) = &mut self.recording {
                recording.note("spell", json!({"unit": name, "on": [place]}));
            }
        }
        if support::helps(name) {
            support.busy.push((place, now + HELPS));
        }
        support.order.pop_front();
        support.next = now + EACH_SPELL;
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

    /// The result, once its numbers stopped counting up.
    async fn outcome(&mut self) -> Result<Option<Outcome>, Error> {
        let (start, mut last) = (Instant::now(), None);
        while start.elapsed() < Duration::from_secs(8) {
            let frame = self.screen.device.frame().await?;
            let now = battle::outcome(&self.screen.known.scene(&frame));
            if now.is_some() && now == last {
                return Ok(now);
            }
            last = now;
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        Ok(None)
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
