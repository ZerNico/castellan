//! Attacks played by a script. It runs on a thread of its own and asks for
//! everything it wants to know or do, see `coc_script`.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use coc_device::Error;
use coc_game::Building;
use coc_script::{Answer, Battlefield, Place, Request};
use coc_vision::cards::Kind;
use coc_vision::motion::Before;
use coc_vision::{Base, gray};
use serde_json::{Value, json};
use tokio::sync::mpsc as channel;

use crate::attack::on_screen;
use crate::bar::{Bar, Slot};
use crate::battle::BATTLE;
use crate::farm::Farm;
use crate::track::Track;
use crate::view::View;

/// Longer than a script may think. Then it hangs somewhere it can't be stopped.
const SILENT: Duration = Duration::from_secs(10);
/// How old what a script gets to see may be.
const FRESH: Duration = Duration::from_secs(1);

/// The script's end of the connection.
struct Asking {
    requests: channel::UnboundedSender<Request>,
    answers: mpsc::Receiver<Answer>,
}

impl Battlefield for Asking {
    fn answer(&mut self, request: Request) -> Answer {
        let sent = self.requests.send(request).is_ok();
        let answer = sent.then(|| self.answers.recv().ok()).flatten();
        // Nobody answers any more if the bot was stopped.
        answer.unwrap_or(Answer::Over)
    }
}

/// What the script's battle looks like.
struct Fight<'a> {
    since: Instant,
    base: &'a Base,
    bar: Bar,
    /// How many of each slot are left.
    left: Vec<u32>,
    track: Option<Track>,
    damage: u32,
    standing: Vec<Building>,
    groups: Vec<(f64, f64)>,
    over: bool,
    /// When it was last watched.
    looked: Instant,
    /// Whether the script placed anything.
    placed: bool,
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
        let mut fight = Fight {
            since: Instant::now(),
            base,
            left: bar.slots.iter().map(|s| s.count.unwrap_or(1)).collect(),
            bar,
            track: Before::new(calm, &base.hud).map(|before| Track::new(before, [])),
            damage: 0,
            standing: base.buildings.clone(),
            groups: Vec::new(),
            over: false,
            looked: Instant::now(),
            placed: false,
        };
        let (requests, mut asked) = channel::unbounded_channel();
        let (answer, answers) = mpsc::channel();
        let (done, mut result) = tokio::sync::oneshot::channel();
        let script = script.to_string();
        std::thread::spawn(move || {
            let result = coc_script::run(&script, Asking { requests, answers });
            let _ = done.send(result);
        });
        // The script's end hangs up when it's done.
        loop {
            let Ok(request) = tokio::time::timeout(SILENT, asked.recv()).await else {
                // Its thread goes on, but nobody listens to it any more.
                self.screen.log("The script doesn't answer any more");
                return Ok((fight.bar, fight.placed || fight.over));
            };
            let Some(request) = request else { break };
            fight.over |= fight.since.elapsed() > BATTLE;
            let given = self.give(&mut fight, request).await?;
            let _ = answer.send(given);
        }
        if let Ok(Err(problem)) = (&mut result).await {
            self.screen.log(format!("The script stopped. {problem}"));
        }
        Ok((fight.bar, fight.placed || fight.over))
    }

    async fn give(&mut self, fight: &mut Fight<'_>, request: Request) -> Result<Answer, Error> {
        if fight.over {
            return Ok(Answer::Over);
        }
        let done = Answer::Is(Value::Null);
        match request {
            // Without this a script that only asks would never see anything new.
            Request::Buildings | Request::Groups | Request::Damage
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
            Request::Buildings => Answer::Is(fight.standing.iter().map(building).collect()),
            Request::Groups => {
                Answer::Is(fight.groups.iter().map(|(x, y)| place(*x, *y)).collect())
            }
            Request::Edge => {
                let edge = fight.base.edge().into_iter();
                let middle = |(a, b)| place(f64::from(a) + 0.5, f64::from(b) + 0.5);
                Answer::Is(edge.map(middle).collect())
            }
            Request::Time => Answer::Is(json!(fight.since.elapsed().as_secs_f64())),
            Request::Damage => Answer::Is(json!(fight.damage)),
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
                let now = fight.since.elapsed();
                if let Some(track) = &mut fight.track {
                    track.land(at.iter().map(|at| (at.x, at.y)), now);
                }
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
            fight.placed |= fight.left[slot] < before;
            return Ok(fight.left[slot] < before);
        }
        Ok(false)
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
        let frames = self.frames(3).await?;
        if let Some(track) = &mut fight.track {
            let scene = track.look(&frames, fight.base, fight.since.elapsed());
            fight.standing = scene.standing.into_iter().cloned().collect();
            fight.groups = scene.groups;
        }
        Ok(())
    }
}

impl Fight<'_> {
    /// Why not all places can be tapped, if so.
    fn out_of_reach(&self, at: &[Place]) -> Option<String> {
        let far = at.iter().find(|at| !self.base.in_reach(at.x, at.y))?;
        Some(format!("{}, {} isn't in reach", far.x, far.y))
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

fn place(x: f64, y: f64) -> Value {
    json!({ "x": x, "y": y })
}

fn building(building: &Building) -> Value {
    let half = f64::from(building.size) / 2.0;
    json!({
        "name": building.name,
        "size": building.size,
        "x": f64::from(building.a) + half,
        "y": f64::from(building.b) + half,
    })
}
