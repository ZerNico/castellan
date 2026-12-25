//! Gets a device back that's gone: connects it again, and starts its emulator if that's one
//! this computer can start. Phones and devices elsewhere can only be waited for.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use coc_device::{Device, Emulator, Server as Adb, emulators};

use crate::store::Setup;

/// How long an emulator may take until it answers. It counts as hanging after that.
const BOOTS: Duration = Duration::from_secs(4 * 60);
/// It waits longer after each try that didn't help, up to this many times as long.
const LONGEST: u32 = 8;

pub struct Reviver {
    adb: Adb,
    serial: String,
    /// The user's own commands.
    own: PathBuf,
    /// Since when the device doesn't answer.
    gone: Option<Instant>,
    /// When its emulator was started last, and how often in a row.
    started: Option<(Instant, u32)>,
}

/// What to do about an emulator that can't be reached.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Wait,
    Start,
    Restart,
}

impl Reviver {
    pub fn new(adb: Adb, serial: &str, own: &Path) -> Self {
        Self {
            adb,
            serial: serial.into(),
            own: own.into(),
            gone: None,
            started: None,
        }
    }

    /// After something went wrong. `log` hears what it does.
    pub async fn revive(&mut self, setup: &Setup, log: impl Fn(String)) {
        if self.answers().await {
            // Then it's something else.
            (self.gone, self.started) = (None, None);
            return;
        }
        if !self.is_listed().await && self.adb.reconnect(&self.serial).await.is_ok() {
            log("Connected again".into());
            return;
        }
        let gone = *self.gone.get_or_insert_with(Instant::now);
        if !setup.options.start_emulator {
            return;
        }
        let emulator = match emulators(&self.own).await {
            Ok(all) => behind(&self.serial, all),
            Err(e) => return log(e.to_string()),
        };
        let Some(emulator) = emulator else { return };
        let started = self.started.map(|(at, times)| (at.elapsed(), times));
        let done = match step(emulator.running, emulator.can_stop, gone.elapsed(), started) {
            Step::Wait => return,
            Step::Start => {
                log(format!("Starting {} ({})", emulator.title, emulator.brand));
                emulator.start().await.map(drop)
            }
            Step::Restart => {
                log(format!(
                    "{} doesn't answer, starting it again",
                    emulator.title
                ));
                match emulator.stop().await {
                    Ok(()) => emulator.start().await.map(drop),
                    failed => failed,
                }
            }
        };
        if let Err(e) = done {
            log(e.to_string());
        }
        let times = started.map_or(0, |(_, times)| times);
        self.started = Some((Instant::now(), times + 1));
    }

    async fn answers(&self) -> bool {
        if !self.is_listed().await {
            return false;
        }
        match Device::open(self.adb.clone(), &self.serial).await {
            Ok(device) => !device.hangs().await.unwrap_or(true),
            Err(_) => false,
        }
    }

    async fn is_listed(&self) -> bool {
        let all = self.adb.devices().await.unwrap_or_default();
        let mut all = all.iter();
        all.any(|d| d.serial == self.serial && d.state == "device")
    }
}

/// Hides or shows the window of the emulator behind a device, if there's one.
pub async fn hide(own: &Path, serial: &str, hide: bool) -> Result<(), coc_device::Error> {
    match behind(serial, emulators(own).await?) {
        Some(emulator) => emulator.hide(hide).await,
        None => Ok(()),
    }
}

/// The emulator behind a device. Brands share ports, so there can be more than one. Then
/// it's the one that runs, and without that it isn't clear.
pub fn behind(serial: &str, all: Vec<Emulator>) -> Option<Emulator> {
    let mut all: Vec<Emulator> = all.into_iter().filter(|e| e.is(serial)).collect();
    if all.len() > 1 {
        all.retain(|emulator| emulator.running);
    }
    (all.len() == 1).then(|| all.remove(0))
}

/// `gone` is for how long it can't be reached, `started` when it was started last and how
/// often.
fn step(running: bool, can_stop: bool, gone: Duration, started: Option<(Duration, u32)>) -> Step {
    let patience = |times: u32| BOOTS * 2u32.saturating_pow(times.saturating_sub(1)).min(LONGEST);
    match (running, started) {
        (_, Some((since, times))) if since < patience(times) => Step::Wait,
        (false, _) => Step::Start,
        // It may just be starting.
        (true, None) if gone < BOOTS => Step::Wait,
        (true, _) if can_stop => Step::Restart,
        (true, _) => Step::Wait,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_at_once_but_restarts_with_patience() {
        let minutes = |m: u64| Duration::from_secs(m * 60);
        assert_eq!(step(false, true, minutes(0), None), Step::Start);
        assert_eq!(step(true, true, minutes(1), None), Step::Wait);
        assert_eq!(step(true, true, minutes(5), None), Step::Restart);
        assert_eq!(step(true, false, minutes(5), None), Step::Wait);
        // It gets its time to start, and more each time it didn't help.
        assert_eq!(
            step(false, true, minutes(3), Some((minutes(3), 1))),
            Step::Wait
        );
        assert_eq!(
            step(true, true, minutes(5), Some((minutes(5), 1))),
            Step::Restart
        );
        assert_eq!(
            step(false, true, minutes(9), Some((minutes(5), 2))),
            Step::Wait
        );
        assert_eq!(
            step(false, true, minutes(90), Some((minutes(33), 9))),
            Step::Start
        );
    }
}
