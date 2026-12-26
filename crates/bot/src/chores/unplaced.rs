//! Places what the village owns but has nowhere, like a building that didn't fit into a new layout.
//! It's paid already, so this costs nothing.

use std::time::Duration;

use coc_device::Error;
use coc_vision::scene::{Place, middle};
use coc_vision::screens::buttons::{Covered, HOME};
use coc_vision::screens::upgrades;
use humantouch::Point;
use tracing::info;

use crate::known::Known;
use crate::report::Doing;
use crate::screen::Screen;
use crate::screen::building::missing;

/// How long its buttons may take to come.
const OPENS: Duration = Duration::from_secs(4);
/// How many to place in one go.
const MOST: usize = 5;
/// Where there's mostly open ground around a village, with the map zoomed out.
const OPEN: [Place; 8] = [
    middle(-210.0, 455.0),
    middle(210.0, 455.0),
    middle(-330.0, 290.0),
    middle(330.0, 290.0),
    middle(-200.0, 150.0),
    middle(200.0, 150.0),
    middle(-280.0, 370.0),
    middle(280.0, 370.0),
];
/// How far below its buttons something stands, in parts of the distance between them.
const BELOW: f64 = 0.95;

impl Screen {
    /// An error if something is left that has no place.
    pub(super) async fn place_items(&mut self) -> Result<(), Error> {
        for _ in 0..MOST {
            self.home().await?;
            let frame = self.device.frame().await?;
            let Some((x, y)) = upgrades::unplaced(&frame, &self.known.lettering) else {
                return Ok(());
            };
            self.doing(Doing::Upgrading);
            self.see_all().await?;
            self.tap(x, y, 0.06, 0.06).await?;
            if !self.place_item().await? {
                return Err(missing("a place for an item"));
            }
            info!("Placed an item");
            self.let_go().await?;
        }
        Ok(())
    }

    /// If there can be more of what was just placed, the game goes on with the next one. That's
    /// taken from the list again, to see what it costs.
    pub(super) async fn decline_next(&mut self) -> Result<(), Error> {
        if let Some((_, (x, y))) = upgrades::place(&self.device.frame().await?) {
            self.tap(x, y, 0.02, 0.02).await?;
            self.pause(0.4, 0.8).await;
        }
        Ok(())
    }

    /// Places what was just taken out or bought where the game suggests, or drags it to open ground.
    pub(super) async fn place_item(&mut self) -> Result<bool, Error> {
        let covered = Covered::by(HOME, self.layout());
        let open = OPEN.map(|place| place.within(self.layout()));
        let mut open = open.into_iter().filter(|at| !covered.has(*at));
        loop {
            let buttons = |frame: &_, _: &Known| {
                let fits = upgrades::place(frame).map(|found| (true, found));
                fits.or_else(|| upgrades::misplaced(frame).map(|found| (false, found)))
            };
            let Some((fits, (yes, no))) = self.until_sure(OPENS, buttons).await? else {
                return Ok(false);
            };
            if fits {
                self.pause(0.3, 0.9).await;
                self.tap(yes.0, yes.1, 0.02, 0.02).await?;
                self.pause(1.0, 1.5).await;
                self.decline_next().await?;
                return Ok(true);
            }
            let Some((x, y)) = open.next() else {
                self.tap(no.0, no.1, 0.02, 0.02).await?;
                self.pause(0.5, 0.9).await;
                return Ok(false);
            };
            let apart = (yes.0 - no.0).abs();
            let item = (f64::midpoint(yes.0, no.0), yes.1 + BELOW * apart);
            self.pull(Point::new(item.0, item.1), Point::new(x, y))
                .await?;
            self.pause(0.5, 0.9).await;
        }
    }
}
