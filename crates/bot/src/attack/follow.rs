//! Follows single units through a battle, from what was placed and what the unit
//! model finds in each frame.
//!
//! The bot knows which units it placed, where and when, so nothing has to be counted
//! in a frame. A look only says where each of them is now, and whether it's likely
//! still alive: a unit under smoke or in a clump isn't seen and still lives, one whose
//! place is in plain sight and empty doesn't. See `docs/units.md`.

use std::collections::{HashMap, VecDeque};
use std::time::Duration;

use coc_game::{Frame, Grid};
use coc_vision::models::fighters::{Fighter, Finds, Kind, Shown};
use coc_vision::pixels::changes::{Changes, Small};
use coc_vision::{Lettering, gray};

/// Everything the model isn't at least this sure of is ignored.
const LEAST: f32 = 0.1;
/// Units this many tiles apart are in one group.
const TOGETHER: f64 = 2.5;
/// How old the frames are that show whether something moves. The older one is the last look.
const EARLIER: [Duration; 2] = [Duration::from_millis(250), Duration::from_millis(500)];
/// How long frames are kept for that.
const KEPT: Duration = Duration::from_millis(900);
/// How sure the model has to be that there's a unit, and that it isn't ours, to
/// call it the defender's.
const FOE: (f32, f32) = (0.45, 0.3);
/// Where the body of a unit is that the model doesn't know, in tiles above the ground.
const LIFT: f64 = 0.3;

// The rest was fitted to recordings together with the model, by `training/track_units.py`.
// A new model needs new numbers.

/// A unit shows up this long after the tap.
const LANDS: Duration = Duration::from_millis(350);
/// How far a unit can be from where it's expected: some tiles, and its speed times this.
const SLACK: f64 = 0.7;
const FASTER: f64 = 1.1;
/// What it costs not to find a unit, compared with a doubtful match.
const ALONE: f64 = 3.5;
/// How likely it is not to see a living unit: where nothing moves or changed, one that
/// was walking, next to others, and under effects.
const EMPTY: f64 = 0.08;
const WALKING: f64 = 0.2;
const CROWDED: f64 = 0.5;
const COVERED: f64 = 0.2;
/// The same for one that digs, which is gone until the next building.
const DIGGING: f64 = 0.85;
/// How likely something else is taken for a dead unit, where something moves and where not.
const WRONG: f64 = 0.3;
const WRONG_STILL: f64 = 0.6;
/// Nothing is surer than this, so a few empty looks are enough.
const SURE: f64 = 0.9;
/// How many units live on from one look to the next.
const LIVE_ON: f64 = 0.985;
/// Below this a unit counts as dead.
const DEAD: f64 = 0.3;
/// One taken for dead can come back for this long, longer if it digs, if the model is
/// this sure of something that nothing else explains.
const BACK: Duration = Duration::from_secs(4);
const DUG: Duration = Duration::from_secs(12);
const BACK_SCORE: f32 = 0.45;
/// How sure one is that came back.
const RETURNED: f64 = 0.7;
/// Colors that differ by less haven't changed since before the battle, or don't move.
const CHANGED: f64 = 24.0;
const MOVING: f64 = 8.0;
/// Others this close hide a unit, in tiles.
const CROWD: f64 = 0.8;

/// What comes out of other units in the Builder Base. Nobody places them, so they're only what a
/// look shows, if the model is this sure that there's a unit and that it's ours.
pub(crate) const SUMMONED: [&str; 3] = ["BB Bat", "BB Drop Ship Skeleton", "BB Hog Rider"];
const OURS: (f32, f32) = (0.45, 0.5);
/// How sure the model has to be which of two heroes it is.
const TOLD: f64 = 0.2;

/// The bar over a hero is this many tiles above the middle of its body.
const TAG: f64 = 1.25;
/// Tiles a second a hero can gain from Rage, Haste or a jump over walls. A level is
/// hard to confuse, so it's looked for that far.
const BOOST: f64 = 3.75;
/// Farther than this many tiles isn't worth the time.
const FAR: f64 = 12.0;

type Place = (f64, f64);

/// How a kind of unit gets around, from the game's tables.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Walk {
    /// Tiles a second.
    pub speed: f64,
    /// Whether it walks below the ground, like Miners.
    pub digs: bool,
    pub flies: bool,
    /// How much it counts in a group: its housing space, but little for Healers, which only
    /// follow others.
    pub weight: f64,
}

/// A unit on the map.
#[derive(Clone, Debug, PartialEq)]
pub struct Unit {
    /// Its name in the game's tables. The model's `Other` stands for troops of events.
    pub name: String,
    /// Whether it's the attacker's. The defender's are only what this look shows.
    pub ours: bool,
    /// Where it stands, in tiles.
    pub place: Place,
    /// How likely it's there and alive.
    pub sure: f64,
    /// Which card of the Builder Base it came from.
    pub card: Option<usize>,
}

/// Our units that are close to each other.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub place: Place,
    /// About how many of each unit, most first. Better than counting `units` in a clump.
    pub counts: Vec<(String, f64)>,
}

/// What a battle looks like at the moment.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Field {
    pub units: Vec<Unit>,
    /// The largest first.
    pub groups: Vec<Group>,
}

#[derive(Clone, Debug)]
struct Track {
    name: String,
    card: Option<usize>,
    /// Whether it's the only one of its card.
    alone: bool,
    /// What else it can be, until a look tells.
    or: Option<String>,
    place: Place,
    seen: Duration,
    alive: f64,
    dead: bool,
    /// Whether its card says that it's dead, which is surer than what's seen.
    told: bool,
    /// Whether the tag above it just told where it is.
    tagged: bool,
    /// Where it was seen the last times, the newest last.
    way: VecDeque<Place>,
}

impl Track {
    fn see(&mut self, place: Place, now: Duration) {
        self.place = place;
        self.seen = now;
        self.way.push_back(place);
        if self.way.len() > 4 {
            self.way.pop_front();
        }
    }

    /// Whether it was in one place when it was last seen, like units that fight.
    fn stands(&self) -> bool {
        self.way.len() > 3 && apart(self.way[3], self.way[1]) < 0.5
    }
}

/// A frame, also in small to see what changed.
struct Picture {
    frame: Frame,
    small: Small,
}

impl Picture {
    fn new(frame: &Frame) -> Self {
        Self {
            frame: frame.clone(),
            small: Small::new(frame),
        }
    }
}

/// A unit that lands.
struct Landing {
    at: Duration,
    name: String,
    place: Place,
    card: Option<usize>,
    alone: bool,
    or: Option<String>,
}

pub struct Follow {
    grid: Grid,
    /// The model's units.
    kinds: Vec<Kind>,
    walks: HashMap<String, Walk>,
    before: Picture,
    recent: VecDeque<(Duration, Picture)>,
    waiting: Vec<Landing>,
    tracks: Vec<Track>,
}

/// How a unit gets around, or what's usual if the tables don't say.
pub(crate) fn walk(walks: &HashMap<String, Walk>, name: &str) -> Walk {
    walks.get(name).copied().unwrap_or(Walk {
        speed: 2.0,
        digs: false,
        flies: false,
        weight: 5.0,
    })
}

impl Follow {
    /// `before` is the base before anything was placed.
    pub fn new(grid: Grid, before: &Frame, kinds: &[Kind], walks: HashMap<String, Walk>) -> Self {
        Self {
            grid,
            kinds: kinds.to_vec(),
            walks,
            before: Picture::new(before),
            recent: VecDeque::new(),
            waiting: Vec::new(),
            tracks: Vec::new(),
        }
    }

    /// A unit was put on a tile. Times count from any moment, but always the same one.
    pub fn placed(&mut self, name: &str, place: Place, now: Duration) {
        self.waiting.push(Landing {
            at: now + LANDS,
            name: name.into(),
            place,
            card: None,
            alone: false,
            or: None,
        });
    }

    /// All units of a card of the Builder Base were put on a tile. The card of a hero doesn't
    /// tell which one it is, so there can be two `names`.
    pub fn placed_card(
        &mut self,
        card: usize,
        names: &[&str],
        count: u32,
        place: Place,
        now: Duration,
    ) {
        let Some((name, other)) = names.split_first() else {
            return;
        };
        for _ in 0..count {
            self.waiting.push(Landing {
                at: now + LANDS,
                name: (*name).into(),
                place,
                card: Some(card),
                alone: count == 1,
                or: other.first().map(|name| (*name).into()),
            });
        }
    }

    /// What a card of the Builder Base says: whether its unit lives. One with several is gray as
    /// soon as they're placed, so it says nothing.
    pub fn card(&mut self, card: usize, lives: bool) {
        let own = |t: &&mut Track| t.card == Some(card) && t.alone;
        for track in self.tracks.iter_mut().filter(own) {
            // A card can be misread for a moment, so it's never gone for good.
            track.alive = if lives { SURE } else { 0.0 };
            track.dead = !lives;
            track.told = !lives;
        }
    }

    /// Its card says that only `most` of a unit were placed so far, because taps can
    /// miss. The ones that were never seen are the first to go.
    pub fn at_most(&mut self, name: &str, most: usize) {
        let known = self.tracks.iter().filter(|t| t.name == name).count();
        let waiting = self.waiting.iter().filter(|w| w.name == name).count();
        for _ in most..known + waiting {
            let of = self
                .tracks
                .iter()
                .enumerate()
                .filter(|(_, t)| t.name == name);
            let least = of.min_by(|(_, a), (_, b)| {
                let by = |t: &Track| (t.way.len().min(2), t.alive);
                by(a)
                    .partial_cmp(&by(b))
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            if let Some(i) = least.map(|(i, _)| i) {
                self.tracks.remove(i);
            } else if let Some(i) = self.waiting.iter().rposition(|w| w.name == name) {
                self.waiting.remove(i);
            }
        }
    }

    /// Its card says that a hero is alive, however long it wasn't seen.
    pub fn lives(&mut self, hero: &str) {
        for track in self.tracks.iter_mut().filter(|t| t.name == hero) {
            track.alive = SURE;
            track.dead = false;
        }
    }

    /// Finds heroes by the level above them, for the look at the same frame. That works
    /// in Rage too, when the model takes them for something else. `heroes` are the names
    /// and levels of those that fight, `signs` is the font of the levels.
    pub fn find_tags(
        &mut self,
        signs: &Lettering,
        frame: &Frame,
        heroes: &HashMap<String, u32>,
        now: Duration,
    ) {
        self.land(now);
        let gray = gray(frame);
        let mut all = Vec::new();
        for (i, track) in self.tracks.iter().enumerate() {
            let name = &track.name;
            let Some(level) = heroes.get(name) else {
                continue;
            };
            let since = now.saturating_sub(track.seen).as_secs_f64();
            let reach = (self.reach(track, now) + BOOST * since).min(FAR);
            let (x, y) = self.body(track.place, name);
            let (x, y) = (x, y - TAG * self.grid.tile);
            // Tiles are less high than wide.
            let far = (reach * self.grid.tile, reach * self.grid.tile * Grid::RATIO);
            let (from, to) = ((x - far.0, y - far.1), (x + far.0, y + far.1));
            for tag in signs.tags(&gray, *level, from, to) {
                let place = self.standing(tag.x, tag.y + TAG * self.grid.tile, name);
                let away = apart(place, track.place);
                if away < reach {
                    all.push((tag, away, i, place));
                }
            }
        }
        // Similar levels fit each other's tags a little. Two heroes with the same one
        // are told apart by where they were.
        all.sort_by(|a, b| b.0.fit.total_cmp(&a.0.fit).then(a.1.total_cmp(&b.1)));
        let mut taken: Vec<(f64, f64)> = Vec::new();
        for (tag, _, i, place) in all {
            let same = |t: &(f64, f64)| (t.0 - tag.x).hypot(t.1 - tag.y) < self.grid.tile / 3.0;
            let track = &mut self.tracks[i];
            if track.tagged || taken.iter().any(same) {
                continue;
            }
            taken.push((tag.x, tag.y));
            track.see(place, now);
            track.tagged = true;
            track.alive = SURE;
            track.dead = false;
        }
    }

    /// Remembers a frame between two looks, so the next one can tell what moves.
    pub fn glance(&mut self, frame: &Frame, now: Duration) {
        self.recent.push_back((now, Picture::new(frame)));
        let old = |then: Duration| now.saturating_sub(then) > KEPT;
        while self.recent.front().is_some_and(|(then, _)| old(*then)) {
            self.recent.pop_front();
        }
    }

    /// Where everyone is now. Meant for about twice a second.
    pub fn look(
        &mut self,
        finder: &mut dyn Finds,
        frame: &Frame,
        now: Duration,
    ) -> Result<Field, Box<dyn std::error::Error + Send + Sync>> {
        self.glance(frame, now);
        let (_, last) = self.recent.back().ok_or("no frame")?;
        let [short, long] = EARLIER.map(|ago| {
            let gap = |then: Duration| now.saturating_sub(ago).abs_diff(then);
            let nearest = self.recent.iter().min_by_key(|(then, _)| gap(*then));
            nearest.map_or(last, |(_, picture)| picture)
        });
        let shown = Shown {
            now: frame,
            earlier: &long.frame,
            before: &self.before.frame,
        };
        let found = finder.find(shown, self.grid.tile, LEAST)?;
        let since = Changes::between(&last.small, &self.before.small);
        let [a, b] = [short, long].map(|then| Changes::between(&last.small, &then.small));
        let moving = a.most(&b);
        let explained = self.follow(&found, now, &|x, y| (since.at(x, y), moving.at(x, y)));
        let foes = found.iter().zip(&explained).filter(|(f, explained)| {
            !**explained && f.score > FOE.0 && f.ours < FOE.1 && since.at(f.x, f.y) > CHANGED
        });
        let foes = foes.filter_map(|(f, _)| self.other(f, false));
        let summoned = found.iter().zip(&explained).filter(|(f, explained)| {
            !**explained && f.score > OURS.0 && f.ours > OURS.1 && since.at(f.x, f.y) > CHANGED
        });
        let summoned = summoned.filter_map(|(f, _)| self.other(f, true));
        let summoned = summoned.filter(|unit| SUMMONED.contains(&&*unit.name));
        Ok(self.field(foes.chain(summoned).collect()))
    }

    fn kind(&self, name: &str) -> Option<usize> {
        self.kinds.iter().position(|k| k.name == name)
    }

    fn lift(&self, name: &str) -> f64 {
        self.kind(name).map_or(LIFT, |k| self.kinds[k].lift)
    }

    fn walk(&self, name: &str) -> Walk {
        walk(&self.walks, name)
    }

    /// Where the body of a unit at a place is on screen.
    fn body(&self, place: Place, name: &str) -> (f64, f64) {
        let (x, y) = self.grid.screen(place.0, place.1);
        (x, y - self.lift(name) * self.grid.tile)
    }

    /// Where a unit stands whose body is at a place on screen.
    fn ground(&self, found: &Fighter, name: &str) -> Place {
        self.standing(found.x, found.y, name)
    }

    /// The same from the middle of its body.
    fn standing(&self, x: f64, y: f64, name: &str) -> Place {
        self.grid.tile(x, y + self.lift(name) * self.grid.tile)
    }

    /// How likely something is this unit, of all there are. Comparing only those of the
    /// army finds more, but then tombstones pass for units.
    fn likely(&self, found: &Fighter, name: &str) -> f64 {
        let kind = self.kind(name);
        kind.map_or(0.5, |k| f64::from(found.kinds[k]))
    }

    /// How far a unit can have got since it was seen.
    fn reach(&self, track: &Track, now: Duration) -> f64 {
        let since = now.saturating_sub(track.seen).as_secs_f64();
        SLACK + self.walk(&track.name).speed * FASTER * since
    }

    /// Units that were placed and must have landed by now.
    fn land(&mut self, now: Duration) {
        let (landed, waiting) = std::mem::take(&mut self.waiting)
            .into_iter()
            .partition(|w| w.at <= now);
        self.waiting = waiting;
        for landing in landed {
            let place = landing.place;
            self.tracks.push(Track {
                name: landing.name,
                card: landing.card,
                alone: landing.alone,
                or: landing.or,
                place,
                seen: landing.at,
                alive: 1.0,
                dead: false,
                told: false,
                tagged: false,
                way: VecDeque::from([place]),
            });
        }
    }

    /// Moves every track to where its unit was found, and says which finds that
    /// explains. `looks` tells how much a place on screen has changed since before the
    /// battle, and how much it moves.
    fn follow(
        &mut self,
        found: &[Fighter],
        now: Duration,
        looks: &dyn Fn(f64, f64) -> (f64, f64),
    ) -> Vec<bool> {
        self.land(now);
        self.tell_heroes(found, now);
        let living: Vec<usize> = (0..self.tracks.len())
            .filter(|i| !self.tracks[*i].dead)
            .collect();

        let costs = living.iter().enumerate().map(|(row, i)| {
            let track = &self.tracks[*i];
            // Only what looks like the hero below its tag is left to explain.
            let reach = if track.tagged {
                1.0
            } else {
                self.reach(track, now)
            };
            let to = found.iter().map(|f| {
                let far = apart(self.ground(f, &track.name), track.place) / reach;
                if far >= 1.0 {
                    return IMPOSSIBLE;
                }
                let doubt = |v: f64| -v.max(0.02).ln();
                let same = f64::from(u8::from(looks(f.x, f.y).0 < CHANGED));
                2.0 * far * far
                    + doubt(f64::from(f.score))
                    + doubt(self.likely(f, &track.name))
                    + same
            });
            let alone = (0..living.len()).map(|k| if k == row { ALONE } else { IMPOSSIBLE });
            to.chain(alone).collect()
        });
        let matched = assign(&costs.collect::<Vec<Vec<f64>>>());

        let mut explained = vec![false; found.len()];
        let mut near = Vec::new();
        for (i, to) in living.iter().zip(&matched) {
            let Some(f) = found.get(*to) else {
                continue;
            };
            explained[*to] = true;
            let place = self.ground(f, &self.tracks[*i].name);
            near.push(place);
            // A doubtful find says less.
            let hit = 0.75 * (f64::from(f.score) / 0.3).min(1.0);
            let still = looks(f.x, f.y).1 < MOVING;
            let wrong = if still { WRONG_STILL } else { WRONG }.min(hit);
            let track = &mut self.tracks[*i];
            if !track.tagged {
                track.alive = given(track.alive, hit, wrong).min(SURE);
                track.see(place, now);
            }
        }
        self.bring_back(found, now, looks, &mut explained);
        for (i, to) in living.iter().zip(&matched) {
            if std::mem::take(&mut self.tracks[*i].tagged) {
                continue;
            }
            let track = &self.tracks[*i];
            let mut alive = (track.alive * LIVE_ON).min(SURE);
            if *to >= found.len() {
                let (x, y) = self.body(track.place, &track.name);
                let (changed, moves) = looks(x, y);
                let unseen = if near.iter().any(|p| apart(*p, track.place) < CROWD) {
                    CROWDED
                } else if self.walk(&track.name).digs {
                    DIGGING
                } else if !track.stands() {
                    WALKING
                } else if changed < CHANGED || moves < MOVING {
                    EMPTY
                } else {
                    COVERED
                };
                alive = given(alive, unseen, 1.0);
            }
            self.tracks[*i].alive = alive;
            self.tracks[*i].dead = alive < DEAD;
        }
        explained
    }

    /// Decides which hero landed, by what the model takes it for.
    fn tell_heroes(&mut self, found: &[Fighter], now: Duration) {
        for i in 0..self.tracks.len() {
            let track = &self.tracks[i];
            let Some(or) = &track.or else { continue };
            let reach = self.reach(track, now);
            let looks_like = |name: &str| {
                let near = found
                    .iter()
                    .filter(|f| apart(self.ground(f, name), track.place) < reach);
                near.map(|f| f64::from(f.score) * self.likely(f, name))
                    .fold(0.0, f64::max)
            };
            let (first, second) = (looks_like(&track.name), looks_like(or));
            if first.max(second) < TOLD {
                continue;
            }
            let track = &mut self.tracks[i];
            if let Some(or) = track.or.take().filter(|_| second > first) {
                track.name = or;
            }
        }
    }

    /// Units taken for dead that show up after all.
    fn bring_back(
        &mut self,
        found: &[Fighter],
        now: Duration,
        looks: &dyn Fn(f64, f64) -> (f64, f64),
        explained: &mut [bool],
    ) {
        for i in 0..self.tracks.len() {
            let track = &self.tracks[i];
            let digs = self.walk(&track.name).digs;
            let gone = now.saturating_sub(track.seen);
            if !track.dead || track.told || gone >= if digs { DUG } else { BACK } {
                continue;
            }
            let reach = self.reach(track, now);
            let place = found.iter().enumerate().find_map(|(j, f)| {
                let (changed, moves) = looks(f.x, f.y);
                let clear = f.score >= BACK_SCORE && moves >= MOVING && changed >= CHANGED;
                let place = self.ground(f, &track.name);
                let fits = apart(place, track.place) < reach && self.likely(f, &track.name) >= 0.4;
                (!explained[j] && clear && fits).then_some((j, place))
            });
            if let Some((j, place)) = place {
                explained[j] = true;
                let track = &mut self.tracks[i];
                track.see(place, now);
                track.alive = RETURNED;
                track.dead = false;
            }
        }
    }

    /// A unit that nobody placed, of any kind.
    fn other(&self, found: &Fighter, ours: bool) -> Option<Unit> {
        let kinds = found.kinds.iter().enumerate();
        let (kind, _) = kinds.max_by(|a, b| a.1.total_cmp(b.1))?;
        let name = self.kinds[kind].name.clone();
        Some(Unit {
            place: self.ground(found, &name),
            name,
            ours,
            sure: f64::from(found.score * if ours { found.ours } else { 1.0 - found.ours }),
            card: None,
        })
    }

    fn field(&self, others: Vec<Unit>) -> Field {
        let living = self.tracks.iter().filter(|t| !t.dead);
        let ours = living.map(|t| Unit {
            name: t.name.clone(),
            ours: true,
            place: t.place,
            sure: t.alive,
            card: t.card,
        });
        let mut units: Vec<Unit> = ours.collect();
        let groups = groups(&units, &|name| self.walk(name).weight);
        units.extend(others);
        Field { units, groups }
    }
}

fn apart(a: Place, b: Place) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// How likely something is after a sign that comes with `yes` if it's so and `no` if not.
fn given(before: f64, yes: f64, no: f64) -> f64 {
    before * yes / (before * yes + (1.0 - before) * no)
}

/// Units that hang together, each within reach of another.
/// The one that matters most first. `weight` tells how much a unit does.
pub(crate) fn groups(units: &[Unit], weight: &dyn Fn(&str) -> f64) -> Vec<Group> {
    let mut left: Vec<&Unit> = units.iter().collect();
    let mut all = Vec::new();
    while let Some(first) = left.pop() {
        let mut group = vec![first];
        let mut next = 0;
        while let Some(from) = group.get(next).map(|t| t.place) {
            next += 1;
            let (near, far) = left
                .into_iter()
                .partition(|t| apart(t.place, from) < TOGETHER);
            left = far;
            group.extend::<Vec<&Unit>>(near);
        }
        let sum: f64 = group.iter().map(|t| t.sure).sum();
        let middle = |of: fn(&Unit) -> f64| {
            let all = group.iter().map(|t| of(t) * t.sure);
            all.sum::<f64>() / sum
        };
        let place = (middle(|t| t.place.0), middle(|t| t.place.1));
        let mut counts: Vec<(String, f64)> = Vec::new();
        for unit in &group {
            match counts.iter_mut().find(|(name, _)| *name == unit.name) {
                Some((_, count)) => *count += unit.sure,
                None => counts.push((unit.name.clone(), unit.sure)),
            }
        }
        counts.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        let all_of_it: f64 = counts.iter().map(|(name, n)| n * weight(name)).sum();
        all.push((all_of_it, Group { place, counts }));
    }
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    all.into_iter().map(|(_, group)| group).collect()
}

/// Costs of what can't be.
const IMPOSSIBLE: f64 = 1e6;

/// Gives every row a column of its own so that the costs are lowest together. There have
/// to be at least as many columns as rows. The Hungarian method, a row at a time.
fn assign(costs: &[Vec<f64>]) -> Vec<usize> {
    let Some(columns) = costs.first().map(Vec::len) else {
        return Vec::new();
    };
    let (mut of_row, mut of_column) = (vec![0.0; costs.len()], vec![0.0; columns]);
    // Which row has a column.
    let mut taken: Vec<Option<usize>> = vec![None; columns];
    for start in 0..costs.len() {
        let mut least = vec![f64::INFINITY; columns];
        let mut from: Vec<Option<usize>> = vec![None; columns];
        let mut done = vec![false; columns];
        let (mut row, mut last) = (start, None);
        let free = loop {
            for column in (0..columns).filter(|c| !done[*c]) {
                let cost = costs[row][column] - of_row[row] - of_column[column];
                if cost < least[column] {
                    least[column] = cost;
                    from[column] = last;
                }
            }
            let open = (0..columns).filter(|c| !done[*c]);
            let Some(next) = open.min_by(|a, b| least[*a].total_cmp(&least[*b])) else {
                break None;
            };
            let step = least[next];
            of_row[start] += step;
            for column in 0..columns {
                if done[column] {
                    of_column[column] -= step;
                    if let Some(row) = taken[column] {
                        of_row[row] += step;
                    }
                } else {
                    least[column] -= step;
                }
            }
            done[next] = true;
            last = Some(next);
            match taken[next] {
                Some(other) => row = other,
                None => break last,
            }
        };
        // Everyone on the way there moves on by one.
        let mut column = free;
        while let Some(at) = column {
            let before = from[at];
            taken[at] = before.map_or(Some(start), |b| taken[b]);
            column = before;
        }
    }
    let mut out = vec![usize::MAX; costs.len()];
    for (column, row) in taken.iter().enumerate() {
        if let Some(row) = row {
            out[*row] = column;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const GRID: Grid = Grid {
        x: 640.0,
        y: 360.0,
        tile: 22.0,
    };

    fn seconds(s: f64) -> Duration {
        Duration::from_secs_f64(s)
    }

    fn follow() -> Follow {
        let kind = |name: &str| Kind {
            name: name.into(),
            lift: 0.3,
        };
        let walk = |digs| Walk {
            speed: 2.0,
            digs,
            flies: false,
            weight: 5.0,
        };
        let walks = [("Archer", false), ("Giant", false), ("Miner", true)];
        let kinds = walks.map(|(name, _)| kind(name));
        let walks = walks.map(|(name, digs)| (name.to_string(), walk(digs)));
        let frame = Frame::new(16, 16, vec![0; 768]);
        Follow::new(GRID, &frame, &kinds, walks.into())
    }

    /// One unit in plain sight.
    fn seen(follow: &Follow, name: &str, place: Place) -> Fighter {
        let (x, y) = follow.body(place, name);
        let kind = follow.kind(name).unwrap();
        Fighter {
            x,
            y,
            score: 0.7,
            kinds: (0..3).map(|k| if k == kind { 0.9 } else { 0.05 }).collect(),
            ours: 0.9,
        }
    }

    const BUSY: (f64, f64) = (60.0, 60.0);

    /// Looks every half second, from the first time to the last.
    fn watch(follow: &mut Follow, from: f64, to: f64, found: &[Fighter], looks: (f64, f64)) {
        let steps = ((to - from) * 2.0).round() as usize;
        for i in 0..=steps {
            follow.follow(found, seconds(from + i as f64 / 2.0), &|_, _| looks);
        }
    }

    fn alive(follow: &Follow) -> usize {
        follow.field(Vec::new()).units.len()
    }

    #[test]
    fn a_unit_that_fought_and_left_an_empty_place_is_dead() {
        let mut f = follow();
        f.placed("Archer", (0.0, 0.0), seconds(0.0));
        let there = [seen(&f, "Archer", (0.0, 0.0))];
        watch(&mut f, 0.5, 5.0, &there, BUSY);
        assert_eq!(alive(&f), 1);
        watch(&mut f, 5.5, 6.5, &[], (0.0, 0.0));
        assert_eq!(alive(&f), 0);
    }

    #[test]
    fn a_hero_lives_as_long_as_its_card_says() {
        let mut f = follow();
        f.placed("Giant", (0.0, 0.0), seconds(0.0));
        let there = [seen(&f, "Giant", (0.0, 0.0))];
        watch(&mut f, 0.5, 5.0, &there, BUSY);
        for i in 0..8 {
            f.lives("Giant");
            let now = 5.5 + f64::from(i) / 2.0;
            watch(&mut f, now, now, &[], (0.0, 0.0));
        }
        assert_eq!(alive(&f), 1);
        // It's found again where it can have walked to.
        let far = [seen(&f, "Giant", (6.0, 0.0))];
        watch(&mut f, 9.5, 9.5, &far, BUSY);
        assert!(f.field(Vec::new()).units[0].place.0 > 5.0);
    }

    #[test]
    fn a_unit_next_to_others_is_only_hidden_for_a_while() {
        let mut f = follow();
        f.placed("Archer", (0.0, 0.0), seconds(0.0));
        f.placed("Archer", (0.5, 0.0), seconds(0.0));
        let both = [(0.0, 0.0), (0.5, 0.0)].map(|p| seen(&f, "Archer", p));
        watch(&mut f, 0.5, 5.0, &both, BUSY);
        watch(&mut f, 5.5, 6.0, &both[..1], BUSY);
        assert_eq!(alive(&f), 2);
        let field = f.field(Vec::new());
        assert_eq!(field.groups.len(), 1);
        let (name, count) = &field.groups[0].counts[0];
        assert!(name == "Archer" && (1.3..2.0).contains(count), "{count}");
    }

    #[test]
    fn a_miner_digs_and_comes_out_elsewhere() {
        for (name, back) in [("Miner", 1), ("Archer", 0)] {
            let mut f = follow();
            f.placed(name, (0.0, 0.0), seconds(0.0));
            let there = [seen(&f, name, (0.0, 0.0))];
            watch(&mut f, 0.5, 5.0, &there, BUSY);
            watch(&mut f, 5.5, 10.0, &[], (0.0, 0.0));
            let far = [seen(&f, name, (9.0, 0.0))];
            watch(&mut f, 10.5, 11.0, &far, BUSY);
            assert_eq!(alive(&f), back, "{name}");
        }
    }

    #[test]
    fn the_name_decides_between_two_that_cross() {
        let mut f = follow();
        f.placed("Archer", (0.0, 0.0), seconds(0.0));
        f.placed("Giant", (1.0, 0.0), seconds(0.0));
        let start = [
            seen(&f, "Archer", (0.0, 0.0)),
            seen(&f, "Giant", (1.0, 0.0)),
        ];
        watch(&mut f, 0.5, 2.0, &start, BUSY);
        let crossed = [
            seen(&f, "Archer", (1.0, 0.0)),
            seen(&f, "Giant", (0.0, 0.0)),
        ];
        watch(&mut f, 2.5, 3.0, &crossed, BUSY);
        let units = f.field(Vec::new()).units;
        let archer = units.iter().find(|u| u.name == "Archer").unwrap();
        assert!(apart(archer.place, (1.0, 0.0)) < 0.1);
    }

    #[test]
    fn the_card_corrects_taps_that_missed() {
        let mut f = follow();
        for i in 0..4 {
            f.placed("Archer", (f64::from(i) * 3.0, 0.0), seconds(0.0));
        }
        let two = [(0.0, 0.0), (9.0, 0.0)].map(|p| seen(&f, "Archer", p));
        watch(&mut f, 0.5, 0.5, &two, BUSY);
        f.at_most("Archer", 2);
        let places: Vec<_> = f.tracks.iter().map(|t| t.place.0.round()).collect();
        assert_eq!(places, [0.0, 9.0]);
    }

    #[test]
    fn a_card_tells_which_hero_landed_and_how_long_it_lives() {
        let mut f = follow();
        f.placed_card(0, &["Archer", "Giant"], 1, (0.0, 0.0), seconds(0.0));
        let there = [seen(&f, "Giant", (0.5, 0.0))];
        watch(&mut f, 0.5, 3.0, &there, BUSY);
        let units = f.field(Vec::new()).units;
        assert_eq!((units[0].name.as_str(), units[0].card), ("Giant", Some(0)));
        for i in 0..8 {
            f.card(0, true);
            let now = 3.5 + f64::from(i) / 2.0;
            watch(&mut f, now, now, &[], (0.0, 0.0));
        }
        assert_eq!(alive(&f), 1);
        f.card(0, false);
        watch(&mut f, 7.5, 8.0, &there, BUSY);
        assert_eq!(alive(&f), 0);
        f.card(0, true);
        watch(&mut f, 8.5, 8.5, &there, BUSY);
        assert_eq!(alive(&f), 1);
    }

    #[test]
    fn a_card_with_several_says_nothing() {
        let mut f = follow();
        f.placed_card(3, &["Archer"], 3, (0.0, 0.0), seconds(0.0));
        let start = [0.0, 1.5, 3.0].map(|a| seen(&f, "Archer", (a, 0.0)));
        watch(&mut f, 0.5, 5.0, &start, BUSY);
        f.card(3, false);
        assert_eq!(alive(&f), 3);
        watch(&mut f, 5.5, 7.5, &start[..1], (0.0, 0.0));
        assert_eq!(alive(&f), 1);
    }

    #[test]
    fn assigns_what_is_cheapest_together() {
        let costs = [
            vec![1.0, 2.0, 9.0, 9.0],
            vec![1.0, 5.0, 9.0, 9.0],
            vec![9.0, 1.0, 1.5, 9.0],
        ];
        assert_eq!(assign(&costs), [1, 0, 2]);
        assert!(assign(&[]).is_empty());
    }
}
