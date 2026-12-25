//! Looks up what builders, the laboratory and the Pet House do, to show it to the user.

use std::time::Duration;

use coc_device::Error;
use coc_vision::Word;
use coc_vision::screens::upgrades::{self, List};

use super::OPENS;
use super::list::names;
use crate::known::Known;
use crate::report::{Crew, Event, Work};
use crate::screen::Screen;
use crate::screen::building::missing;
use crate::screen::view::View;

/// How long until it looks again: once something is done, but not too often.
const SOON: Duration = Duration::from_secs(10 * 60);
const LATE: Duration = Duration::from_secs(60 * 60);
/// After something is done, the game needs a moment.
const DONE: u32 = 30;

const CREWS: [(Crew, List); 3] = [
    (Crew::Builders, List::Buildings),
    (Crew::Laboratory, List::Army),
    (Crew::PetHouse, List::Pets),
];

impl Screen {
    /// Tells what's upgraded, and how long it can wait until it looks again.
    pub async fn look_at_works(&mut self) -> Result<Duration, Error> {
        self.home().await?;
        let look = self.look().await?;
        if look.view != View::Home {
            return Ok(SOON);
        }
        self.go(&look, Word::Build).await?;
        let mut works = Vec::new();
        for (crew, list) in CREWS {
            let total =
                |frame: &_, known: &Known| upgrades::free_and_total(frame, &known.lettering, list);
            // The first one also waits until the list is open. Tabs without a number are locked.
            let wait = if works.is_empty() {
                OPENS
            } else {
                Duration::ZERO
            };
            let Some((free, all)) = self.until(wait, total).await? else {
                if works.is_empty() {
                    return Err(missing("the list of builders"));
                }
                continue;
            };
            let mut running = Vec::new();
            if free < all {
                if list != List::Buildings {
                    self.tap_place(list.tab(), 0.05, 0.05).await?;
                    self.pause(0.6, 1.0).await;
                }
                let frame = self.device.frame().await?;
                let names = names(&self.known, list);
                running = upgrades::running(&frame, &self.known.lettering, names);
                running.truncate((all - free) as usize);
            }
            works.push(Work {
                crew,
                free,
                all,
                running: running
                    .into_iter()
                    .map(|one| (one.name, one.seconds))
                    .collect(),
                saving: self.notes.upgrades.saving(list),
            });
        }
        self.home().await?;
        let ends = works.iter().flat_map(|work| &work.running);
        let next = ends.map(|(_, seconds)| *seconds).min();
        self.report(Event::Works(works));
        let next = next.map_or(LATE, |next| Duration::from_secs((next + DONE).into()));
        Ok(next.clamp(SOON, LATE))
    }
}
