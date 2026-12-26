//! The helpers that speed up what runs already, each for an hour a day.

use std::time::Duration;

use coc_device::Error;
use coc_vision::screens::menu;
use coc_vision::screens::upgrades::List;
use coc_vision::screens::windows::{APPRENTICE, LAB_ASSISTANT, SPEED_UP, Window};
use tracing::{debug, info};

use super::Chore;
use crate::known::Known;
use crate::report::Doing;
use crate::screen::Screen;

/// What the detector and the game call their building.
const HUT: &str = "Helper Hut";
/// The hut's buttons, their windows, who that is, and what they speed up.
const HELPERS: [(&str, &Window, &str, List); 2] = [
    ("Assistant", &LAB_ASSISTANT, "The Lab Assistant", List::Army),
    (
        "Apprentice",
        &APPRENTICE,
        "The Builder's Apprentice",
        List::Buildings,
    ),
];
/// How long the hut's buttons may take to come.
const OPENS: Duration = Duration::from_secs(4);
/// The same while the village has no hut, or it wasn't seen.
const NONE: Duration = Duration::from_secs(3 * 60 * 60);
/// How long until it looks again who has slept enough.
const SLEEPS: Duration = Duration::from_secs(3 * 60 * 60);

impl Screen {
    /// Puts everyone to work who is ready, at the first thing on their list.
    pub(super) async fn send_helpers(&mut self) -> Result<Duration, Error> {
        self.doing(Doing::Helpers);
        for (button, window, who, list) in HELPERS {
            if !self.select(HUT, HUT).await? {
                info!("Found no {HUT}");
                self.home().await?;
                return Ok(NONE);
            }
            // Whoever has worked today has no button.
            let ready = |frame: &_, known: &Known| {
                let ready = menu::button(frame, &known.lettering, button).is_some();
                (ready || menu::is_asleep(frame, &known.signs)).then_some(ready)
            };
            if self.until_still(OPENS, ready).await? == Some(false) {
                debug!("{who} has worked today");
                continue;
            }
            self.choose_button(button).await?;
            if self.use_opened(window).await? && self.use_opened(&SPEED_UP).await? {
                info!("{who} helps");
                // That's done sooner now.
                self.notes.upgrades.set_busy(list, None);
                self.notes.hurry(Chore::Works);
            }
        }
        self.home().await?;
        Ok(SLEEPS)
    }
}
