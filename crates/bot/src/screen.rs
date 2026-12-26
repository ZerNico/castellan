//! Plays the game on a device: looks until the picture is steady, and taps
//! what was found on it.

mod accounts;
mod army;
pub mod building;
pub mod home;
pub mod recovery;
mod updating;
pub mod view;
mod waiting;

use std::time::{Duration, Instant};

use coc_device::{Awake, Device, Error};
use coc_game::{Frame, Layout};
use coc_vision::pixels::resize::preview;
use coc_vision::scene::{self, Place};
use coc_vision::screens::battle;
use coc_vision::text::lettering::UNITS;
use coc_vision::text::words;
use coc_vision::{Loot, Seen, Word, Words};
use humantouch::{Human, Point, Profile, Rect};
use tracing::{debug, info, warn};

use crate::known::Known;
use crate::notes::Notes;
use crate::report::{Doing, Event, Report};
use crate::screen::home::GAME;
use crate::screen::view::View;

/// How often to look while waiting.
const LOOK: Duration = Duration::from_millis(150);
/// Waiting for something that doesn't respond helps mostly, but not if it says so again this soon
/// and more often than that.
const WAITS: Duration = Duration::from_secs(120);
const PATIENT: u32 = 3;
/// How long the screen may be unknown before asking Android what it shows, and
/// how long until the next time.
const UNKNOWN: Duration = Duration::from_secs(5);
/// How often it reports what the screen shows.
const SHOWS: Duration = Duration::from_secs(4);
/// How wide that picture is.
pub const PREVIEW: usize = 640;

pub struct Screen {
    pub device: Device,
    pub known: Known,
    words: Words,
    human: Human,
    size: (usize, usize),
    report: Report,
    /// Since when nothing on the screen is known, and when it was last asked
    /// whether there's a message.
    unknown: Option<(Instant, Instant)>,
    /// While the game is open.
    pub awake: Option<Awake>,
    /// About the village that's open.
    pub notes: Notes,
    /// How many taps there were, to tell whether something was touched.
    pub taps: u64,
    /// Whether the village is zoomed out, and nothing else was shown since.
    zoomed_out: bool,
    /// What it saw last.
    seen: Option<View>,
    /// When the last picture was reported.
    shown: Option<Instant>,
    /// When Android said the last time that something doesn't respond, and how often in a row.
    waited: Option<(Instant, u32)>,
    /// How far an update of the game moved the loot of a base, in pixels.
    loot_moved: (i32, i32),
    /// The same for the window that was found last away from its place.
    window_moved: (i32, i32),
}

/// One steady look at the screen.
pub struct Look {
    pub view: View,
    pub words: Vec<Seen>,
    pub frame: Frame,
}

impl Screen {
    pub async fn new(
        device: Device,
        known: Known,
        profile: Profile,
        seed: u64,
        report: Report,
    ) -> Result<Self, Error> {
        let frame = device.frame().await?;
        let words = Words::new(&known.lettering, frame.height);
        Ok(Self {
            device,
            known,
            words,
            human: Human::new(profile, frame.height as f64, seed),
            size: (frame.width, frame.height),
            report,
            unknown: None,
            waited: None,
            loot_moved: (0, 0),
            window_moved: (0, 0),
            notes: Notes::default(),
            taps: 0,
            zoomed_out: false,
            seen: None,
            shown: None,
            awake: None,
        })
    }

    pub fn doing(&self, what: Doing) {
        (self.report)(Event::Doing(what));
    }

    pub fn report(&self, event: Event) {
        (self.report)(event);
    }

    /// The screen's height in pixels.
    pub fn height(&self) -> f64 {
        self.size.1 as f64
    }

    pub fn width(&self) -> f64 {
        self.size.0 as f64
    }

    /// How large it is, and where the game's buttons are.
    pub fn layout(&self) -> Layout {
        let (width, height) = self.size;
        Layout {
            width,
            height,
            inset: self.device.inset,
            moved: (0, 0),
        }
    }

    /// How many pixels a unit of the game's screen has.
    pub fn unit(&self) -> f64 {
        self.height() / UNITS
    }

    /// Looks until two pictures in a row show the same view, because screens
    /// fade in and out. After a while the last one has to do. If the game shows
    /// a message instead, like after losing its connection, or isn't there any more,
    /// that's the error.
    pub async fn look(&mut self) -> Result<Look, Error> {
        let look = self.steady().await?;
        let at_home = [View::Home, View::BuilderHome, View::Popup, View::Unknown];
        self.zoomed_out &= at_home.contains(&look.view);
        if self.seen != Some(look.view) {
            debug!("Seeing {:?}", look.view);
            self.seen = Some(look.view);
        }
        if self.shown.is_none_or(|at| at.elapsed() > SHOWS) {
            self.shown = Some(Instant::now());
            self.report(Event::Screen(preview(&look.frame, PREVIEW)));
        }
        if look.view != View::Unknown {
            self.unknown = None;
            return Ok(look);
        }
        let now = Instant::now();
        let (since, asked) = self.unknown.unwrap_or((now, now));
        let ask = since.elapsed() > UNKNOWN && (asked == since || asked.elapsed() > UNKNOWN);
        self.unknown = Some((since, if ask { now } else { asked }));
        if ask {
            if let Err(e) = self.still_open().await {
                self.unknown = None;
                return Err(e);
            }
            if let Some(dialog) = self.device.dialog(GAME).await? {
                self.unknown = None;
                let Some((says, (x, y))) = recovery::answer(&dialog) else {
                    return Err(Error::Told(dialog));
                };
                info!("{says} to \"{}\"", dialog.title);
                if says != "Never" {
                    let before = self.waited.filter(|(at, _)| at.elapsed() < WAITS);
                    let times = before.map_or(1, |(_, times)| times + 1);
                    self.waited = Some((Instant::now(), times));
                    if times > PATIENT {
                        return Err(Error::Odd("Android doesn't respond".into()));
                    }
                }
                self.tap(x, y, 0.03, 0.02).await?;
                self.pause(0.8, 1.2).await;
                return self.steady().await;
            }
        }
        Ok(look)
    }

    /// An error if the game isn't running any more. Android ends it when memory runs out.
    pub async fn still_open(&self) -> Result<(), Error> {
        if self.device.is_running(GAME).await? {
            return Ok(());
        }
        Err(Error::Odd("The game closed by itself".into()))
    }

    /// What a base offers, or what's left of it.
    pub fn loot(&self, frame: &Frame) -> Option<Loot> {
        let read = |frame: &Frame| battle::loot(&self.known.scene(frame));
        read(frame).or_else(|| {
            let moved = (self.loot_moved != (0, 0)).then_some(self.loot_moved)?;
            read(&frame.clone().with_moved(moved))
        })
    }

    /// Looks for the loot around its place, after it couldn't be read for a while.
    pub fn find_loot(&mut self, frame: &Frame) -> bool {
        let read = |frame: &Frame| Some((battle::loot(&self.known.scene(frame))?, frame.moved));
        let Some(((_, moved), (x, y))) = scene::around(frame, read) else {
            return false;
        };
        self.loot_moved = moved;
        warn!("Found the loot {x}, {y} from its usual place");
        true
    }

    /// What a single picture shows. It can be wrong while something moves, `look` isn't.
    pub fn view(&self, frame: &Frame) -> View {
        View::seen(frame, &self.words.find(frame))
    }

    async fn steady(&mut self) -> Result<Look, Error> {
        let start = Instant::now();
        let mut last = None;
        loop {
            let mut frame = self.device.frame().await?;
            let words = self.words.find(&frame);
            // Every picture has it from then on.
            if let Some(inset) = words::inset(frame.layout(), &words) {
                self.device.inset = inset;
                frame.inset = inset;
            }
            let view = View::seen(&frame, &words);
            if last == Some(view) || start.elapsed() > Duration::from_secs(3) {
                return Ok(Look { view, words, frame });
            }
            last = Some(view);
            tokio::time::sleep(LOOK).await;
        }
    }

    /// Waits like a person does between two actions, some seconds.
    pub async fn pause(&mut self, from: f64, to: f64) {
        let pause = self.human.pause(from, to);
        tokio::time::sleep(Duration::from_secs_f64(pause)).await;
    }

    /// Some pictures, far enough apart to see what moves.
    pub(crate) async fn frames(&mut self, count: usize) -> Result<Vec<Frame>, Error> {
        const APART: Duration = Duration::from_millis(250);
        let mut out = Vec::new();
        while out.len() < count {
            let start = Instant::now();
            out.push(self.device.frame().await?);
            tokio::time::sleep(APART.saturating_sub(start.elapsed())).await;
        }
        Ok(out)
    }

    /// Any number below `end`, each as likely as the others.
    pub fn random(&mut self, end: usize) -> usize {
        self.human.below(end)
    }

    /// Taps somewhere in an area around a place, in parts of the screen's height.
    pub async fn tap(&mut self, x: f64, y: f64, w: f64, h: f64) -> Result<(), Error> {
        debug!("Tapping {x:.0}, {y:.0}");
        self.taps += 1;
        let (w, h) = (w * self.height(), h * self.height());
        let area = Rect {
            x: x - w / 2.0,
            y: y - h / 2.0,
            w,
            h,
        };
        let gesture = self.human.tap(area);
        self.device.play(&gesture).await
    }

    /// Taps where something always is.
    pub async fn tap_place(&mut self, place: Place, w: f64, h: f64) -> Result<(), Error> {
        let (x, y) = place.within(self.layout());
        self.tap(x, y, w, h).await
    }

    /// Taps a word that was seen. `false` if it wasn't.
    pub async fn press(&mut self, look: &Look, word: Word) -> Result<bool, Error> {
        let Some(seen) = look.words.iter().find(|s| s.word == word && s.lit) else {
            return Ok(false);
        };
        let (x, y) = seen.at;
        self.tap(x as f64, y as f64, 0.07, 0.03).await?;
        Ok(true)
    }

    /// Taps places one after the other, quickly, like for placing troops.
    pub async fn taps(&mut self, places: &[(f64, f64)]) -> Result<(), Error> {
        let size = 0.004 * self.height();
        let place = |&(x, y): &(f64, f64)| Rect::around(Point::new(x, y), size);
        let areas: Vec<Rect> = places.iter().map(place).collect();
        let gesture = self.human.taps(&areas);
        self.device.play(&gesture).await
    }

    /// Drags slowly, so a list doesn't roll on.
    pub async fn pull(&mut self, from: Point, to: Point) -> Result<(), Error> {
        let gesture = self.human.pull(from, to);
        let time = gesture.fingers.first().map_or(0.0, |finger| finger.end());
        debug!(
            "Dragging {:.0}, {:.0} to {:.0}, {:.0} in {time:.2} s",
            from.x, from.y, to.x, to.y
        );
        self.device.play(&gesture).await
    }

    /// The same between two places.
    pub async fn pull_places(&mut self, from: Place, to: Place) -> Result<(), Error> {
        let layout = self.layout();
        let point = |place: Place| {
            let (x, y) = place.within(layout);
            Point::new(x, y)
        };
        self.pull(point(from), point(to)).await
    }

    /// After something that can have changed it.
    pub fn forget_zoom(&mut self) {
        self.zoomed_out = false;
    }

    /// Zooms out as far as the game goes, unless the village still is.
    pub async fn see_all(&mut self) -> Result<(), Error> {
        if self.zoomed_out {
            return Ok(());
        }
        self.zoom_out().await?;
        self.zoomed_out = true;
        Ok(())
    }

    /// Zooms out as far as the game goes.
    pub async fn zoom_out(&mut self) -> Result<(), Error> {
        debug!("Zooming out");
        let center = Point::new(self.size.0 as f64 / 2.0, self.height() * 0.45);
        let gesture = self.human.pinch(center, 0.4);
        self.device.play(&gesture).await?;
        tokio::time::sleep(Duration::from_millis(1200)).await;
        Ok(())
    }
}
