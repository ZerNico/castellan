//! Signs up for the ranked battles of every week.

use std::time::Duration;

use coc_device::Error;
use coc_vision::Word;
use coc_vision::screens::ranked::{self, Ranked};
use coc_vision::screens::windows::JOIN_TOURNAMENT;

use super::FAILED;
use crate::known::Known;
use crate::screen::Screen;
use crate::screen::view::View;

const OPENS: Duration = Duration::from_secs(6);
/// Tournaments last for days, and signing up is possible for hours.
const LATER: Duration = Duration::from_secs(3 * 60 * 60);

impl Screen {
    pub(super) async fn join_ranked(&mut self) -> Result<Duration, Error> {
        self.home().await?;
        let look = self.look().await?;
        if look.view != View::Home {
            return Ok(FAILED);
        }
        self.go(&look, Word::Battle).await?;
        let state = |frame: &_, known: &Known| ranked::state(frame, &known.lettering);
        let state = self.until_still(OPENS, state).await?;
        let done = match state {
            Some(Ranked::Open((x, y))) => {
                self.tap(x, y, 0.06, 0.02).await?;
                let joined = self.use_window(&JOIN_TOURNAMENT).await?;
                if joined {
                    self.log("Signed up for ranked battles");
                }
                joined
            }
            // It may be locked, or running.
            Some(Ranked::Joined) | None => true,
        };
        self.home().await?;
        Ok(if done { LATER } else { FAILED })
    }
}
