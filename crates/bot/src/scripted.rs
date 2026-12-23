//! Attacks played by a script, see `playing`.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use coc_device::Error;
use coc_game::{Building, Frame};
use coc_script::{Answer, Place, Request, Village};
use coc_vision::cards::Kind;
use coc_vision::fighters::Finds;
use coc_vision::motion::Before;
use coc_vision::{Base, Loot, gray};
use serde_json::{Map, Value, json};

use crate::attack::on_screen;
use crate::bar::{Bar, Slot};
use crate::battle::BATTLE;
use crate::facts::{self, AllFacts};
use crate::farm::Farm;
use crate::follow::{Field, Follow, Group, Unit};
use crate::playing::Playing;
use crate::report::{Event, Spot};
use crate::track::Track;
use crate::view::View;

/// How old what a script gets to see may be.
const FRESH: Duration = Duration::from_secs(1);
/// A hero whose card shows no health for this long has fallen.
const GONE: Duration = Duration::from_secs(3);
/// How long a battle lasts from the first unit on.
const LENGTH: Duration = Duration::from_secs(180);
/// Taps of one group follow each other after about this long.
const TAPS: Duration = Duration::from_millis(200);

/// What the script's battle looks like.
struct Fight<'a> {
    since: Instant,
    base: &'a Base,
    bar: Bar,
    /// How many of each slot are left.
    left: Vec<u32>,
    /// Which buildings still stand.
    track: Option<Track>,
    /// Where every unit is.
    follow: Option<Follow>,
    damage: u32,
    standing: Vec<Building>,
    field: Field,
    heroes: Vec<Hero>,
    over: bool,
    /// When it was last watched.
    looked: Instant,
    /// Whether the script placed anything, and when it did first.
    placed: bool,
    first: Option<Instant>,
    /// What's left to take.
    loot: Loot,
}

/// A hero that's fighting, as its card shows it.
struct Hero {
    name: String,
    /// In percent.
    health: u32,
    /// Whether it still has its ability.
    ready: bool,
    seen: Instant,
}

impl Hero {
    fn value(&self) -> Value {
        json!({ "name": self.name, "health": self.health, "ready": self.ready })
    }
}

impl Farm {
    /// Lets a script play until it's done or the battle is over. The bar is as
    /// the script left it. `false` if it did nothing at all.
    pub(crate) async fn scripted(
        &mut self,
        script: &str,
        base: &Base,
        bar: Bar,
    ) -> Result<(Bar, bool), Error> {
        let calm = self.frames(5).await?;
        let known = &self.screen.known;
        let follow = calm.last().map(|before| {
            let kinds = known.fighters.kinds();
            Follow::new(base.grid, before, kinds, known.walks.clone())
        });
        let loot = calm.last().and_then(|frame| self.loot(frame));
        let mut fight = Fight {
            since: Instant::now(),
            base,
            left: bar.slots.iter().map(|s| s.count.unwrap_or(1)).collect(),
            bar,
            track: Before::new(calm, &base.hud).map(|before| Track::new(before, [])),
            follow,
            damage: 0,
            standing: base.buildings.clone(),
            field: Field::default(),
            heroes: Vec::new(),
            over: false,
            looked: Instant::now(),
            placed: false,
            first: None,
            loot: loot.unwrap_or_default(),
        };
        let mut playing = Playing::start(script, Village::Home);
        loop {
            match playing.next().await {
                Ok(Some(request)) => {
                    fight.over |= fight.since.elapsed() > BATTLE;
                    playing.answer(self.give(&mut fight, request).await?);
                }
                Ok(None) => break,
                Err(problem) => {
                    self.screen.log(problem);
                    break;
                }
            }
        }
        self.screen.report(Event::Units(Vec::new()));
        Ok((fight.bar, fight.placed || fight.over))
    }

    async fn give(&mut self, fight: &mut Fight<'_>, request: Request) -> Result<Answer, Error> {
        if fight.over {
            return Ok(Answer::Over);
        }
        let done = Answer::Is(Value::Null);
        match request {
            // Without this a script that only asks would never see anything new.
            Request::Buildings
            | Request::Groups
            | Request::Fighting
            | Request::Heroes
            | Request::Loot
            | Request::Damage
                if fight.looked.elapsed() > FRESH =>
            {
                self.watch(fight).await?;
            }
            // Nothing is tapped after the battle.
            Request::Deploy { .. } | Request::Cast { .. } | Request::Ability { .. } => {
                let view = self.screen.look().await?.view;
                fight.over = is_over(view);
            }
            _ => {}
        }
        if fight.over {
            return Ok(Answer::Over);
        }
        Ok(match request {
            Request::Army => Answer::Is(fight.army()),
            Request::Buildings => {
                let facts = &self.screen.known.facts;
                let standing = fight.standing.iter();
                Answer::Is(standing.map(|b| building(b, facts)).collect())
            }
            Request::Groups => Answer::Is(fight.field.groups.iter().map(group).collect()),
            Request::Fighting => {
                let ours = fight.field.units.iter().filter(|unit| unit.ours);
                Answer::Is(ours.map(fighter).collect())
            }
            Request::Heroes => Answer::Is(fight.heroes.iter().map(Hero::value).collect()),
            Request::Edge => {
                let edge = fight.base.edge().into_iter();
                let middle = |(a, b)| place(f64::from(a) + 0.5, f64::from(b) + 0.5);
                Answer::Is(edge.map(middle).collect())
            }
            Request::Time => Answer::Is(json!(fight.since.elapsed().as_secs_f64())),
            Request::TimeLeft => {
                let fought = fight.first.map_or(Duration::ZERO, |first| first.elapsed());
                Answer::Is(json!(LENGTH.saturating_sub(fought).as_secs()))
            }
            Request::Damage => Answer::Is(json!(fight.damage)),
            Request::Loot => Answer::Is(json!({
                "gold": fight.loot.gold,
                "elixir": fight.loot.elixir,
                "darkElixir": fight.loot.dark_elixir.unwrap_or(0),
            })),
            Request::Deploy { unit, at } => {
                if let Some(why) = fight.out_of_reach(&at) {
                    return Ok(Answer::Wrong(why));
                }
                let slot = match fight.slot(&unit, at.len() as u32, |kind| kind != Kind::Spell) {
                    Ok(slot) => slot,
                    Err(why) => return Ok(Answer::Wrong(why)),
                };
                if !self.put(fight, slot, &at, "place").await? {
                    return Ok(Answer::Wrong(format!("{unit} can't land there")));
                }
                fight.landed(&unit, &at);
                // The others walk on while many are placed.
                self.see(fight, 3).await?;
                done
            }
            Request::Cast { spell, at } => {
                if let Some(why) = fight.out_of_reach(&[at]) {
                    return Ok(Answer::Wrong(why));
                }
                match fight.slot(&spell, 1, |kind| kind == Kind::Spell) {
                    Ok(slot) => {
                        if !self.put(fight, slot, &[at], "spell").await? {
                            return Ok(Answer::Wrong(format!("{spell} can't be cast there")));
                        }
                    }
                    Err(why) => return Ok(Answer::Wrong(why)),
                }
                done
            }
            Request::Ability { hero } => {
                let is = |s: &&Slot| s.kind == Kind::Hero && s.name.as_deref() == Some(&*hero);
                let Some(slot) = fight.bar.slots.iter().find(is).cloned() else {
                    return Ok(Answer::Wrong(format!("There's no {hero}")));
                };
                fight.bar.use_ability(&mut self.screen, &slot).await?;
                self.note("ability", &slot, &[]);
                // Its card takes a moment to change.
                for one in fight.heroes.iter_mut().filter(|one| one.name == hero) {
                    one.ready = false;
                }
                done
            }
            Request::Wait { seconds } => {
                let end = Instant::now() + Duration::from_secs_f64(seconds.clamp(0.0, 200.0));
                loop {
                    self.watch(fight).await?;
                    if fight.over {
                        return Ok(Answer::Over);
                    }
                    let rest = end.saturating_duration_since(Instant::now());
                    if rest.is_zero() {
                        break done;
                    }
                    tokio::time::sleep(rest.min(Duration::from_millis(200))).await;
                }
            }
            Request::End => {
                let look = self.screen.look().await?;
                self.end(&look).await?;
                fight.over = true;
                Answer::Over
            }
            Request::Log { text } => {
                self.screen.log(format!("Script: {text}"));
                done
            }
            Request::Village | Request::Place { .. } | Request::Tap { .. } => {
                Answer::Wrong("Only in the Builder Base".into())
            }
        })
    }

    /// Taps places with a unit or spell. `false` if nothing landed.
    async fn put(
        &mut self,
        fight: &mut Fight<'_>,
        slot: usize,
        at: &[Place],
        what: &str,
    ) -> Result<bool, Error> {
        let unit = fight.bar.slots[slot].clone();
        if fight.bar.pick(&mut self.screen, &unit).await? {
            let at: Vec<(f64, f64)> = at.iter().map(|at| (at.x, at.y)).collect();
            self.screen.taps(&on_screen(fight.base, &at)).await?;
            self.note(what, &unit, &at);
            // What didn't land is still there. The number takes a moment to change.
            let before = fight.left[slot];
            fight.left[slot] = before.saturating_sub(at.len() as u32);
            for _ in 0..3 {
                self.screen.pause(0.3, 0.5).await;
                let count = fight.bar.count(&mut self.screen, &unit).await?;
                // Heroes and sieges have none.
                let Some(count) = count.filter(|_| unit.count.is_some()) else {
                    break;
                };
                fight.left[slot] = count;
                if count < before {
                    break;
                }
            }
            if fight.left[slot] < before {
                fight.placed = true;
                fight.first.get_or_insert_with(Instant::now);
            }
            return Ok(fight.left[slot] < before);
        }
        Ok(false)
    }

    fn loot(&self, frame: &Frame) -> Option<Loot> {
        self.screen.known.lettering.loot(&gray(frame))
    }

    /// Looks what changed: the damage, where units are, and whether it's over.
    async fn watch(&mut self, fight: &mut Fight<'_>) -> Result<(), Error> {
        let look = self.screen.look().await?;
        fight.looked = Instant::now();
        fight.over = is_over(look.view);
        if fight.over {
            return Ok(());
        }
        let read = self.screen.known.lettering.damage(&gray(&look.frame));
        fight.damage = read.unwrap_or(fight.damage);
        fight.loot = self.loot(&look.frame).unwrap_or(fight.loot);
        let (frames, now) = self.see(fight, 3).await?;
        if let Some(track) = &mut fight.track {
            let scene = track.look(&frames, fight.base, now);
            fight.standing = scene.standing.into_iter().cloned().collect();
        }
        Ok(())
    }

    /// Takes some pictures and finds the units in the last one, which was taken at the
    /// time it returns. The others show what moves, half a second is best.
    async fn see(
        &mut self,
        fight: &mut Fight<'_>,
        count: usize,
    ) -> Result<(Vec<Frame>, Duration), Error> {
        let mut frames = Vec::new();
        let mut now = Duration::ZERO;
        for _ in 0..count {
            if let (Some(follow), Some(frame)) = (&mut fight.follow, frames.last()) {
                follow.glance(frame, now);
            }
            now = fight.since.elapsed();
            frames.extend(self.frames(1).await?);
        }
        if let Some(frame) = frames.last() {
            fight.see_heroes(frame);
        }
        let levels = fight.levels();
        if let (Some(follow), Some(frame)) = (&mut fight.follow, frames.last()) {
            let known = &mut self.screen.known;
            follow.find_tags(&known.signs, frame, &levels, now);
            let field = follow.look(&mut known.fighters, frame, now);
            fight.field = field.map_err(|e| Error::Odd(format!("can't find units: {e}")))?;
            let spots = fight.spots((frame.width, frame.height));
            self.screen.report(Event::Units(spots));
        }
        Ok((frames, now))
    }
}

impl Fight<'_> {
    /// Why not all places can be tapped, if so.
    fn out_of_reach(&self, at: &[Place]) -> Option<String> {
        let far = at.iter().find(|at| !self.base.in_reach(at.x, at.y))?;
        Some(format!("{}, {} isn't in reach", far.x, far.y))
    }

    /// The levels of the heroes that fight, by their names.
    fn levels(&self) -> HashMap<String, u32> {
        let slots = self.bar.slots.iter();
        let fights = |name: &String| self.heroes.iter().any(|hero| hero.name == *name);
        let levels = slots.filter_map(|slot| Some((slot.name.clone()?, slot.level?)));
        levels.filter(|(name, _)| fights(name)).collect()
    }

    /// Reads the heroes' cards. One can be out of view for a moment.
    fn see_heroes(&mut self, frame: &Frame) {
        for slot in self.bar.slots.iter().filter(|s| s.kind == Kind::Hero) {
            let (Some(name), Some(health)) = (&slot.name, self.bar.health(frame, slot)) else {
                continue;
            };
            if let Some(follow) = &mut self.follow {
                follow.lives(name);
            }
            self.heroes.retain(|hero| hero.name != *name);
            self.heroes.push(Hero {
                name: name.clone(),
                health: (health.left * 100.0).round() as u32,
                ready: health.ready,
                seen: Instant::now(),
            });
        }
        self.heroes.retain(|hero| hero.seen.elapsed() < GONE);
    }

    /// Where units are on a screen of this size.
    fn spots(&self, (width, height): (usize, usize)) -> Vec<Spot> {
        let units = self.field.units.iter();
        let spot = |unit: &Unit| {
            let (x, y) = self.base.grid.screen(unit.place.0, unit.place.1);
            Spot {
                name: unit.name.clone(),
                ours: unit.ours,
                x: x / width as f64,
                y: y / height as f64,
            }
        };
        units.map(spot).collect()
    }

    /// Units were put on places. Some may have missed, which their card tells.
    fn landed(&mut self, unit: &str, at: &[Place]) {
        let now = self.since.elapsed();
        let places = at.iter().map(|at| (at.x, at.y));
        if let Some(track) = &mut self.track {
            track.land(places.clone(), now);
        }
        let Some(follow) = &mut self.follow else {
            return;
        };
        for (place, later) in places.zip((0..at.len() as u32).rev()) {
            follow.placed(unit, place, now.saturating_sub(TAPS * later));
        }
        let cards = self.bar.slots.iter().zip(&self.left);
        let cards = cards.filter(|(slot, _)| slot.name.as_deref() == Some(unit));
        let placed = cards.map(|(slot, left)| slot.count.unwrap_or(1).saturating_sub(*left));
        follow.at_most(unit, placed.sum::<u32>() as usize);
    }

    fn army(&self) -> Value {
        let units = self.bar.slots.iter().zip(&self.left);
        let known = units.filter_map(|(slot, left)| {
            let kind = match slot.kind {
                Kind::Troop => "troop",
                Kind::Siege => "siege",
                Kind::Hero => "hero",
                Kind::Spell => "spell",
            };
            Some(json!({ "name": slot.name.as_ref()?, "kind": kind, "count": left }))
        });
        known.collect()
    }

    /// Which slot has enough of a unit, or why there's none.
    fn slot(&self, name: &str, count: u32, fits: impl Fn(Kind) -> bool) -> Result<usize, String> {
        let slots = self.bar.slots.iter();
        let at = slots
            .clone()
            .position(|s| fits(s.kind) && s.name.as_deref() == Some(name));
        let at = at.ok_or_else(|| {
            let names = slots.filter_map(|s| s.name.as_deref());
            let names: Vec<&str> = names.collect();
            format!("There's no {name}, only {}", names.join(", "))
        })?;
        match self.left[at] {
            left if left < count => Err(format!("Only {left} {name} left, not {count}")),
            _ => Ok(at),
        }
    }
}

/// Explosions can hide what's on the screen, so an unknown view isn't the end.
fn is_over(view: View) -> bool {
    !matches!(view, View::Scout | View::Battle | View::Unknown)
}

pub(crate) fn place(x: f64, y: f64) -> Value {
    json!({ "x": x, "y": y })
}

pub(crate) fn fighter(unit: &Unit) -> Value {
    let (x, y) = unit.place;
    json!({ "name": unit.name, "x": x, "y": y, "sure": unit.sure })
}

pub(crate) fn group(group: &Group) -> Value {
    let (x, y) = group.place;
    let counts: Map<String, Value> = group
        .counts
        .iter()
        .map(|(name, count)| (name.clone(), json!(count)))
        .collect();
    json!({ "x": x, "y": y, "counts": counts })
}

fn building(building: &Building, facts: &AllFacts) -> Value {
    let half = f64::from(building.size) / 2.0;
    let middle = (f64::from(building.a) + half, f64::from(building.b) + half);
    let known = facts.get(&building.name);
    facts::building(&building.name, middle, f64::from(building.size), known)
}
