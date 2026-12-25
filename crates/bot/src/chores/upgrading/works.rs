//! Looks up what builders, the laboratory and the Pet House do, to show it to the user.

use std::time::Duration;

use coc_device::Error;
use coc_vision::Word;
use coc_vision::screens::upgrades::{self, List};

use super::OPENS;
use super::list::{free_and_total, names};
use crate::report::{Crew, Event, Work};
use crate::screen::Screen;
use crate::screen::building::missing;
use crate::screen::view::View;

const BUILDER_CREWS: [(Crew, List); 2] = [
    (Crew::BuilderBase, List::BuilderBuildings),
    (Crew::StarLaboratory, List::BuilderArmy),
];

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
        let works = self.read_works(&CREWS).await?;
        self.home().await?;
        let ends = works.iter().flat_map(|work| &work.running);
        let next = ends.map(|(_, seconds)| *seconds).min();
        self.report(Event::Works(works));
        let next = next.map_or(LATE, |next| Duration::from_secs((next + DONE).into()));
        Ok(next.clamp(SOON, LATE))
    }

    /// The same in the Builder Base, while that's open.
    pub async fn look_at_builder_works(&mut self) -> Result<(), Error> {
        self.builder_home().await?;
        let look = self.look().await?;
        if look.view != View::BuilderHome {
            return Ok(());
        }
        let works = self.read_works(&BUILDER_CREWS).await?;
        self.report(Event::Works(works));
        self.builder_home().await
    }

    /// Opens the lists of a village that's in view, and reads what everyone does.
    async fn read_works(&mut self, crews: &[(Crew, List)]) -> Result<Vec<Work>, Error> {
        let look = self.look().await?;
        self.go(&look, Word::Build).await?;
        let mut works = Vec::new();
        for &(crew, list) in crews {
            let total = |frame: &_, known: &_| free_and_total(frame, known, list);
            // The first one also waits until the list stands still. Tabs without a number are
            // locked.
            let found = if works.is_empty() {
                self.until_still(OPENS, total).await?
            } else {
                self.until(Duration::ZERO, total).await?
            };
            let Some((free, all)) = found else {
                if works.is_empty() {
                    return Err(missing("the list of builders"));
                }
                continue;
            };
            let mut running = Vec::new();
            if free < all {
                if ![List::Buildings, List::BuilderBuildings].contains(&list) {
                    self.tap_place(list.tab(), 0.05, 0.05).await?;
                    self.pause(0.6, 1.0).await;
                }
                let frame = self.device.frame().await?;
                let names = names(&self.known, list);
                running = upgrades::running(&frame, &self.known.lettering, names);
                running.truncate((all - free) as usize);
            }
            if list == List::Buildings {
                self.count_heroes(&running);
            }
            // The builders' number is in view at home, so that's looked at each time.
            if list != List::Buildings {
                let done = running.iter().map(|one| one.seconds).min();
                let busy = done.filter(|_| free == 0);
                let busy = busy.map(|seconds| Duration::from_secs(seconds.into()));
                self.notes.upgrades.set_busy(list, busy);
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
        Ok(works)
    }
}
