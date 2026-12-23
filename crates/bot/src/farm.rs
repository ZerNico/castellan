//! Farms: finds a base with enough loot, attacks it and comes home.

use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

use coc_device::Error;
use coc_game::Frame;
use coc_vision::cards::Kind;
use coc_vision::motion::Before;
use coc_vision::{Base, Loot, Outcome, Word, base, gray};

use serde_json::json;

use crate::bar::{Bar, Slot};
use crate::config::{End, Farming, Goal, Rule, Scouted};
use crate::end::Watch;
use crate::order;
use crate::plan;
use crate::record::Recording;
use crate::report::{Attack, Doing, Event, Village};
use crate::rng::Rng;
use crate::screen::{Look, Screen};
use crate::support;
use crate::track::Track;
use crate::view::View;

/// The squares the detector looks at, in screen heights. Whole bases are small
/// when zoomed out, so not the full height.
pub const SIDE: f64 = 0.6;
/// How sure the detector has to be to count at all.
pub const LEAST: f32 = 0.5;
/// A battle takes three minutes at most, and half a minute to start.
const BATTLE: Duration = Duration::from_secs(215);

/// How long the loot may stay unreadable.
const PATIENCE: Duration = Duration::from_secs(6);

/// When the first spell is cast after the last unit was placed, and the time
/// between two.
const FIRST_SPELL: Duration = Duration::from_secs(4);
const EACH_SPELL: Duration = Duration::from_secs(5);
/// How long a spell that helps units works. Most do it a bit longer.
const HELPS: Duration = Duration::from_secs(12);
/// How many places to try on every side.
const PROBES: usize = 5;
/// Time between two pictures to see what moves.
const APART: Duration = Duration::from_millis(250);

/// What's still to do after all troops are placed.
struct Support {
    /// When the last one was placed.
    since: Instant,
    bar: Bar,
    /// Follows the units. `None` if there's nothing to cast.
    track: Option<Track>,
    /// Where spells that help units still work, and until when.
    busy: Vec<((f64, f64), Duration)>,
    /// Which spells are still to come.
    order: VecDeque<usize>,
    /// When to look for a place for the next one.
    next: Duration,
    spells: Vec<Slot>,
    /// Those that didn't use their ability yet, and below which health in percent
    /// they should.
    heroes: Vec<Slot>,
    limit: Option<u32>,
    goal: Goal,
}

impl Support {
    /// Nothing more to do but to watch.
    fn none(bar: Bar, goal: Goal) -> Self {
        Self {
            since: Instant::now(),
            bar,
            track: None,
            busy: Vec::new(),
            order: VecDeque::new(),
            next: FIRST_SPELL,
            spells: Vec::new(),
            heroes: Vec::new(),
            limit: None,
            goal,
        }
    }
}

pub struct Farm {
    pub screen: Screen,
    /// Attack scripts by their ids.
    pub scripts: HashMap<String, String>,
    pub rng: Rng,
    /// The saved army that was loaded last, counted from 1.
    pub army: Option<u32>,
    /// Of the attack that runs, for developing.
    pub recording: Option<Recording>,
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
        let (mut seen, mut last) = (0, None);
        // Since when the loot can't be read.
        let mut unread = None;
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(180) {
            let look = self.screen.look().await?;
            match look.view {
                View::Home => self.screen.go(&look, Word::Battle).await?,
                View::BattleMenu => self.screen.go(&look, Word::FindMatch).await?,
                View::Army => match settings.army.filter(|_| settings.army != self.army) {
                    Some(army) => {
                        // Also if it isn't there, so it isn't looked for again.
                        self.army = Some(army);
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
                    let loot = self.screen.known.lettering.loot(&gray(&look.frame));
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
                        .filter(|rule| rule.fits(&loot))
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

    /// Plans and plays an attack on the base in view, until its result shows.
    /// `None` if there's no way to attack it.
    async fn attack(
        &mut self,
        settings: &Farming,
        rule: &Rule,
        offered: Loot,
        base: &Base,
    ) -> Result<Option<Attack>, Error> {
        self.screen.doing(Doing::Attacking);
        let start = Instant::now();
        let mut bar = Bar::read(&mut self.screen).await?;
        let script = rule.script.as_ref();
        if let Some(script) = script.and_then(|id| self.scripts.get(id)).cloned() {
            self.screen.log("Attacking with a script");
            self.recording = Recording::start(&self.screen.device, base).await;
            let bar = self.scripted(&script, base, bar).await?;
            let support = Support::none(bar, rule.goal);
            let done = self
                .see_through(start, &rule.end, offered, base, support)
                .await;
            self.recording = None;
            return done.map(Some);
        }
        let (spells, units): (Vec<Slot>, Vec<Slot>) = bar
            .slots
            .iter()
            .cloned()
            .partition(|slot| slot.kind == Kind::Spell);
        let mut units = units;
        let groups = &self.screen.known.groups;
        order::sort(&mut units, &settings.first, groups, |slot| {
            slot.name.as_deref()
        });
        let count = |slot: &Slot| slot.count.unwrap_or(1) as usize;
        let mut left: Vec<usize> = units.iter().map(count).collect();
        let troops = left.iter().sum();
        let known = &self.screen.known;
        let mut waves = plan::plan(
            base,
            rule.goal,
            troops,
            rule.sides as usize,
            &[],
            &known.reach,
            &mut self.rng,
        );
        self.screen.log(format!(
            "Attacking {} buildings with {troops} units",
            base.buildings.len()
        ));
        if troops == 0 || waves.is_empty() {
            return Ok(None);
        }
        self.recording = Recording::start(&self.screen.device, base).await;
        let named: Vec<(&str, u32)> = spells
            .iter()
            .map(|slot| (slot.name.as_deref().unwrap_or(""), slot.count.unwrap_or(1)))
            .collect();
        let order = support::order(&named);
        let mut before = None;
        if settings.spells && !order.is_empty() {
            let frames = self.frames(5).await?;
            before = Before::new(frames, &base.hud);
        }
        self.probe(base, rule.goal, &mut bar, &units, &mut left, &mut waves)
            .await?;
        let limit = settings.ability_health;
        let mut heroes: Vec<Slot> = Vec::new();
        // Which units go where. Every card is only picked once, for all sides.
        let mut parts: Vec<Vec<&[(f64, f64)]>> = vec![Vec::new(); units.len()];
        for (i, wave) in waves.iter().enumerate() {
            let shares = share(&mut left, wave.len(), waves[i..].iter().map(Vec::len).sum());
            let mut rest = &wave[..];
            for (parts, count) in parts.iter_mut().zip(shares) {
                let (part, after) = rest.split_at(count);
                rest = after;
                if !part.is_empty() {
                    parts.push(part);
                }
            }
        }
        for (slot, parts) in units.iter().zip(parts) {
            if parts.is_empty() || !bar.pick(&mut self.screen, slot).await? {
                continue;
            }
            for part in parts {
                self.screen.taps(&on_screen(base, part)).await?;
                self.note("place", slot, part);
            }
            // The first heroes already fight while the others are placed.
            if !heroes.is_empty() {
                let frame = self.screen.device.frame().await?;
                self.abilities(&mut bar, &mut heroes, limit, &frame).await?;
            }
            if slot.kind == Kind::Hero {
                heroes.push(slot.clone());
            }
        }
        self.screen.pause(0.6, 1.8).await;
        // Some may not have landed. They get another try at the first places.
        // Not heroes, a tap on one that's fighting uses its ability.
        bar.again(&mut self.screen).await?;
        for slot in bar.slots.clone() {
            if slot.kind != Kind::Troop {
                continue;
            }
            let count = slot.count.unwrap_or(5) as usize;
            self.screen.log(format!("Placing {count} that are left"));
            if !bar.pick(&mut self.screen, &slot).await? {
                continue;
            }
            let places: Vec<_> = waves[0].iter().copied().cycle().take(count).collect();
            self.screen.taps(&on_screen(base, &places)).await?;
            self.note("place", &slot, &places);
        }
        let support = Support {
            since: Instant::now(),
            bar,
            track: before.map(|before| Track::new(before, waves.iter().flatten().copied())),
            busy: Vec::new(),
            order: order.into(),
            next: FIRST_SPELL,
            spells,
            heroes,
            limit,
            goal: rule.goal,
        };
        let done = self
            .see_through(start, &rule.end, offered, base, support)
            .await;
        self.recording = None;
        done.map(Some)
    }

    /// Places one unit of the largest group on every side, and moves those sides
    /// where it can't land: the red line is easy to misread between walls.
    async fn probe(
        &mut self,
        base: &Base,
        goal: Goal,
        bar: &mut Bar,
        units: &[Slot],
        left: &mut [usize],
        waves: &mut [Vec<(f64, f64)>],
    ) -> Result<(), Error> {
        let troops = (0..units.len()).filter(|i| units[*i].kind == Kind::Troop);
        let Some(unit) = troops.max_by_key(|i| left[*i]) else {
            return Ok(());
        };
        let slot = &units[unit];
        if left[unit] < 2 * waves.len() || !bar.pick(&mut self.screen, slot).await? {
            return Ok(());
        }
        let mut avoid = Vec::new();
        for i in 0..waves.len() {
            for _ in 0..PROBES {
                let Some(place) = waves[i].first().copied() else {
                    break;
                };
                self.screen.taps(&on_screen(base, &[place])).await?;
                self.note("place", slot, &[place]);
                self.screen.pause(0.5, 0.8).await;
                let now = bar.count(&mut self.screen, slot).await?;
                // If it can't be read, it's as good as any other.
                if now.is_none_or(|now| (now as usize) < left[unit]) {
                    left[unit] -= 1;
                    waves[i].remove(0);
                    break;
                }
                self.screen.log("Can't land there, trying another place");
                avoid.push(place);
                let others = waves.iter().enumerate().filter(|(other, _)| *other != i);
                let others = others.filter_map(|(_, wave)| wave.first().copied());
                let taken: Vec<_> = avoid.iter().copied().chain(others).collect();
                let reach = &self.screen.known.reach;
                let count = waves[i].len();
                let next = plan::plan(base, goal, count, 1, &taken, reach, &mut self.rng);
                let Some(next) = next.into_iter().next() else {
                    break;
                };
                waves[i] = next;
            }
        }
        Ok(())
    }

    /// Follows the battle and ends it if the rule says so, until the result.
    async fn see_through(
        &mut self,
        start: Instant,
        end: &End,
        offered: Loot,
        base: &Base,
        mut support: Support,
    ) -> Result<Attack, Error> {
        let (mut watch, mut left, mut damage) = (Watch::default(), offered, 0);
        // When it was last told to end.
        let mut ended: Option<Instant> = None;
        while start.elapsed() < BATTLE {
            let look = self.screen.look().await?;
            let gray = gray(&look.frame);
            let lettering = &self.screen.known.lettering;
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
                    let (now, done) = (lettering.loot(&gray), lettering.damage(&gray));
                    left = now.unwrap_or(left);
                    damage = done.unwrap_or(damage);
                    if ended.is_none() {
                        self.help(&mut support, base, &look.frame).await?;
                    }
                    let why = watch.over(end, start.elapsed(), now, done);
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
    async fn abilities(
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

    /// Notes down where units were placed.
    pub(crate) fn note(&mut self, what: &str, slot: &Slot, on: &[(f64, f64)]) {
        if let Some(recording) = &mut self.recording {
            let details = json!({"unit": slot.name, "on": on});
            recording.note(what, details);
        }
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
        let (Some(track), Some(spell)) = (&mut support.track, support.order.front()) else {
            return Ok(());
        };
        let spell = &support.spells[*spell];
        let name = spell.name.as_deref().unwrap_or("");
        let frames = self.frames(3).await?;
        // Also between spells, so units don't get lost.
        let scene = track.look(&frames, base, support.since.elapsed());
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
        self.screen.log(format!("Casting {name}"));
        if support.bar.pick(&mut self.screen, spell).await? {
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
            let now = self.screen.known.lettering.outcome(&gray(&frame));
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

pub(crate) fn on_screen(base: &Base, places: &[(f64, f64)]) -> Vec<(f64, f64)> {
    places
        .iter()
        .map(|(a, b)| base.grid.screen(*a, *b))
        .collect()
}

/// How many of each troop go with a wave of `now` places when `all` are still
/// to come. Takes them from `left`.
fn share(left: &mut [usize], now: usize, all: usize) -> Vec<usize> {
    let mut rest = now;
    let last = left.len() - 1;
    let mut out = Vec::new();
    for (i, have) in left.iter_mut().enumerate() {
        let part = (*have * now + all / 2) / all.max(1);
        let count = if i == last { rest } else { part }.min(*have).min(rest);
        *have -= count;
        rest -= count;
        out.push(count);
    }
    // Rounding can leave a few places. Whoever is left takes them.
    for (have, count) in left.iter_mut().zip(&mut out) {
        let more = rest.min(*have);
        *have -= more;
        *count += more;
        rest -= more;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waves_share_all_troops() {
        for first in 0..=41 {
            let mut left = vec![10, 6, 10, 15];
            let one = share(&mut left, first, 41);
            let two = share(&mut left, 41 - first, 41 - first);
            assert_eq!(one.iter().sum::<usize>(), first);
            assert_eq!(two.iter().sum::<usize>(), 41 - first);
            assert_eq!(left, [0; 4]);
        }
        // Halves are about even.
        assert_eq!(share(&mut [10, 6, 10, 15], 20, 41), [5, 3, 5, 7]);
    }
}
