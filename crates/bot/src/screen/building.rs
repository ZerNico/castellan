//! Selects a building of the own village, and uses its buttons and their windows.

use std::time::{Duration, Instant};

use coc_device::Error;
use coc_game::Frame;
use coc_vision::Lettering;
use coc_vision::models::detector::Found;
use coc_vision::scene::{Place, right};
use coc_vision::screens::buttons::{Covered, HOME};
use coc_vision::screens::menu;
use coc_vision::screens::windows::Window;
use humantouch::Point;
use tracing::{debug, warn};

use crate::attack::farm::{LEAST, SIDE};
use crate::known::Known;
use crate::record;
use crate::screen::Screen;
use crate::screen::view::View;

/// How long buttons and windows may take to come.
const OPENS: Duration = Duration::from_secs(4);
/// How long the button of a window that's open may take.
const SETTLES: Duration = Duration::from_millis(1500);
/// How long a building may take to be selected.
const SELECTS: Duration = Duration::from_millis(1500);
/// How often it's looked for.
const TRIES: usize = 4;
/// How far the map is moved at most, in parts of the screen.
const MOST: f64 = 0.3;
/// How to move the map if a building isn't in view, one after the other: not at all, then so
/// what's at the bottom comes out from behind the game's buttons, then the same for the top.
const ELSEWHERE: [Option<(f64, f64)>; 3] = [None, Some((0.0, -0.35)), Some((0.0, 0.7))];
/// Closer than this to the upper edge it's moved, too.
const TOP: f64 = 0.15;
/// Where nothing can be tapped, neither in the village nor of the game's buttons.
const BESIDE: Place = right(79.6, 409.6);

/// The error if something isn't there although it has to be, so an update may have changed it.
/// Whoever looks for it says nothing if it can be missing for a good reason.
pub fn missing(what: &str) -> Error {
    Error::Odd(format!("can't find {what}"))
}

impl Screen {
    /// Selects a building by its name in the game. `class` is what the detector calls it.
    /// `false` if there's none, or it isn't found.
    pub async fn select(&mut self, class: &str, name: &str) -> Result<bool, Error> {
        self.home().await?;
        // Another tap would let go of it.
        if self.is_selected(name).await? {
            return Ok(true);
        }
        self.see_all().await?;
        let (w, h) = (self.width(), self.height());
        // The game's buttons can be over it, and at the upper edge taps go past it.
        let buttons = Covered::by(HOME, self.layout());
        let hard = |at: (f64, f64)| buttons.has(at) || at.1 < h * TOP;
        // Where else to look for it.
        let mut elsewhere = ELSEWHERE.into_iter();
        // The map can still move, and something else can stand in front.
        for _ in 0..TRIES + ELSEWHERE.len() {
            let Some((x, y)) = self.find_building(class).await? else {
                match elsewhere.next() {
                    Some(Some(way)) => self.drag_map(way).await?,
                    // Another one's buttons can be over it, and go away with a tap beside the
                    // village.
                    Some(None) => self.let_go().await?,
                    None => break,
                }
                continue;
            };
            if hard((x, y)) {
                let part = |at: f64, of: f64| at.clamp(of * (0.5 - MOST), of * (0.5 + MOST));
                let from = Point::new(part(x, w), part(y, h));
                self.pull(from, Point::new(w / 2.0, h / 2.0)).await?;
                self.pause(0.6, 1.0).await;
                continue;
            }
            self.tap(x, y, 0.01, 0.01).await?;
            let start = Instant::now();
            while start.elapsed() < SELECTS {
                self.pause(0.2, 0.4).await;
                if self.is_selected(name).await? {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    /// Lets go of whatever is selected.
    pub async fn let_go(&mut self) -> Result<(), Error> {
        self.tap_place(BESIDE, 0.02, 0.02).await?;
        self.pause(0.6, 1.0).await;
        Ok(())
    }

    /// Moves the village a bit, if it's in view.
    pub async fn stir(&mut self) -> Result<(), Error> {
        if self.look().await?.view == View::Home {
            let by = |screen: &mut Self| screen.random(60) as f64 / 100.0 - 0.3;
            let way = (by(self), by(self));
            self.drag_map(way).await?;
        }
        Ok(())
    }

    pub async fn is_selected(&mut self, name: &str) -> Result<bool, Error> {
        let frame = self.device.frame().await?;
        Ok(menu::is_selected(&frame, &self.known.lettering, name))
    }

    /// Taps a button of the building that's selected. It has to be there.
    pub async fn choose_button(&mut self, text: &str) -> Result<(), Error> {
        let button = |frame: &_, known: &Known| menu::button(frame, &known.lettering, text);
        let Some((x, y)) = self.until_still(OPENS, button).await? else {
            return Err(missing(&format!("the button {text}")));
        };
        self.tap(x, y, 0.04, 0.04).await?;
        self.pause(0.8, 1.3).await;
        Ok(())
    }

    /// Taps a window's button once it's open. `false` if it doesn't come.
    pub async fn use_window(&mut self, window: &Window) -> Result<bool, Error> {
        let button = |frame: &_, lettering: &_| window.button(frame, lettering);
        let found = match self.wait_for_button(button).await? {
            None => self.search_window(window).await?,
            found => found,
        };
        let Some((x, y)) = found else {
            record::keep("button", &self.device.frame().await?);
            return Ok(false);
        };
        self.tap(x, y, 0.06, 0.03).await?;
        self.pause(1.0, 1.5).await;
        Ok(true)
    }

    /// The same for a window that has to come. `false` if it has no button, because there's
    /// nothing to do in it now.
    pub async fn use_opened(&mut self, window: &Window) -> Result<bool, Error> {
        let name = window.name();
        let open = |frame: &_, known: &Known| window.is_open(frame, &known.lettering).then_some(());
        let opened = self.until(OPENS, open).await?.is_some();
        let button = |frame: &_, known: &Known| window.button(frame, &known.lettering);
        let found = match self.until_still(SETTLES, button).await? {
            None => self.search_window(window).await?,
            found => found,
        };
        let Some((x, y)) = found else {
            if !opened {
                return Err(missing(&format!("the window {name}")));
            }
            debug!("Nothing to do in {name}");
            return Ok(false);
        };
        self.pause(0.4, 1.0).await;
        self.tap(x, y, 0.06, 0.03).await?;
        self.pause(1.0, 1.5).await;
        Ok(true)
    }

    /// The last try: an update can have changed how a window looks inside.
    async fn search_window(&mut self, window: &Window) -> Result<Option<(f64, f64)>, Error> {
        let frame = self.device.frame().await?;
        let found = window.search(&frame, &self.known.lettering);
        if found.is_some() {
            record::keep("moved", &frame);
            warn!("The window {} looks different now", window.name());
        }
        Ok(found)
    }

    /// Taps a button once it shows up. `false` if it doesn't.
    pub async fn press_button(
        &mut self,
        find: impl Fn(&Frame, &Lettering) -> Option<(f64, f64)>,
    ) -> Result<bool, Error> {
        let Some((x, y)) = self.wait_for_button(find).await? else {
            record::keep("button", &self.device.frame().await?);
            return Ok(false);
        };
        self.tap(x, y, 0.06, 0.03).await?;
        self.pause(1.0, 1.5).await;
        Ok(true)
    }

    /// Where a button is once it shows up, and someone would tap it.
    pub async fn wait_for_button(
        &mut self,
        find: impl Fn(&Frame, &Lettering) -> Option<(f64, f64)>,
    ) -> Result<Option<(f64, f64)>, Error> {
        self.pause(0.4, 0.8).await;
        let found = self.until(OPENS, |frame, known| find(frame, &known.lettering));
        let found = found.await?;
        self.pause(0.4, 1.0).await;
        Ok(found)
    }

    /// Where a building of a kind is, the surest one if there are several.
    async fn find_building(&mut self, class: &str) -> Result<Option<(f64, f64)>, Error> {
        let frame = self.device.frame().await?;
        let known = &mut self.known;
        let found = known.detector.find(&frame, LEAST, SIDE);
        let found = found.map_err(|e| Error::Odd(format!("no detector: {e}")))?;
        let is_one = |one: &&Found| {
            let kind = known.kinds.get(one.class);
            kind.is_some_and(|kind| kind.name == class)
        };
        let best = found.iter().filter(is_one);
        let best = best.max_by(|a, b| a.score.total_cmp(&b.score));
        Ok(best.map(|one| {
            let [left, top, right, bottom] = one.area.map(f64::from);
            (f64::midpoint(left, right), f64::midpoint(top, bottom))
        }))
    }
}
