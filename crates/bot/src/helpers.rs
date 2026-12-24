//! The helpers that speed up what runs already, each for an hour a day.

use std::time::Duration;

use coc_device::Error;
use coc_vision::windows::{APPRENTICE, LAB_ASSISTANT, SPEED_UP, Window};

use crate::due::Chore;
use crate::report::Doing;
use crate::screen::Screen;

/// What the detector and the game call their building.
const HUT: &str = "Helper Hut";
/// The hut's buttons, their windows, and who that is.
const HELPERS: [(&str, &Window, &str); 2] = [
    ("Assistant", &LAB_ASSISTANT, "The Lab Assistant"),
    ("Apprentice", &APPRENTICE, "The Builder's Apprentice"),
];
/// How long until it looks again who has slept enough.
const AGAIN: Duration = Duration::from_secs(3 * 60 * 60);

impl Screen {
    /// Puts everyone to work who is ready, at the first thing on their list.
    pub async fn send_helpers(&mut self) -> Result<(), Error> {
        if !self.due.is(Chore::Helpers) {
            return Ok(());
        }
        self.due.again(Chore::Helpers, AGAIN);
        self.doing(Doing::Upgrading);
        for (button, window, who) in HELPERS {
            if !self.select(HUT, HUT).await? {
                break;
            }
            if self.choose_button(button).await?
                && self.use_window(window).await?
                && self.use_window(&SPEED_UP).await?
            {
                self.log(format!("{who} helps"));
            }
        }
        self.home().await
    }
}
