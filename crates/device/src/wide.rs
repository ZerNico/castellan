//! Shows a screen that isn't wide enough as 16:9, with black bars, for as long as a bot plays.
//! On tablets the game has another layout, where everything is smaller and elsewhere.

use std::time::Duration;

use crate::device::FOLDER;
use crate::{Device, Result};

/// How much wider than high a screen is at least for the game's usual layout. 16:9 has it, 16:10
/// doesn't.
const WIDER: f64 = 1.75;
/// Smaller ones are drawn larger than they are, because texts couldn't be read.
const LEAST: u32 = 1280;
/// How often the device hears that the bot is still there, and after how many seconds without
/// that it goes back by itself.
const EVERY: Duration = Duration::from_secs(15);
const GONE: u32 = 60;

/// The size to show a panel with instead, the way it's built in. `None` if it's wide enough.
fn instead((w, h): (u32, u32)) -> Option<(u32, u32)> {
    let (long, short) = (w.max(h), w.min(h));
    if f64::from(long) >= WIDER * f64::from(short) {
        return None;
    }
    let long = long.max(LEAST);
    let short = long * 9 / 16;
    Some(if w > h { (long, short) } else { (short, long) })
}

/// The screen goes back to how it was once this is dropped.
pub struct Wide {
    device: Device,
    alive: tokio::task::JoinHandle<()>,
}

impl Device {
    /// Makes the picture wide enough for the game, if it isn't. `None` if there's nothing to do.
    /// The game should be closed meanwhile.
    pub async fn widen(&mut self) -> Result<Option<Wide>> {
        let Some((w, h)) = instead(self.panel.built) else {
            return Ok(None);
        };
        // Something on the device sets it back, because the bot can end at any time.
        let file = format!("{FOLDER}/castellan-wide");
        self.run(&format!(
            "[ -f {file}.pid ] && kill $(cat {file}.pid); touch {file}; wm size {w}x{h}; \
             setsid nohup sh -c 'echo $$ > {file}.pid; while sleep 5; do \
             seen=$(stat -c %Y {file}) || break; \
             [ $(($(date +%s) - seen)) -lt {GONE} ] || break; done; \
             wm size reset; rm -f {file} {file}.pid' < /dev/null > /dev/null 2>&1 & sleep 1"
        ))
        .await?;
        self.panel.shown = (w, h);
        let device = self.clone();
        let alive = tokio::spawn(async move {
            loop {
                tokio::time::sleep(EVERY).await;
                // Losing the device shows elsewhere.
                let _ = device.run(&format!("touch {file}")).await;
            }
        });
        let device = self.clone();
        Ok(Some(Wide { device, alive }))
    }
}

impl Drop for Wide {
    fn drop(&mut self) {
        self.alive.abort();
        // Without this it takes a minute.
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            let device = self.device.clone();
            runtime.spawn(async move {
                let _ = device.run(&format!("rm -f {FOLDER}/castellan-wide")).await;
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_tablets_are_shown_differently() {
        assert_eq!(instead((1280, 720)), None);
        assert_eq!(instead((1080, 2424)), None);
        assert_eq!(instead((1366, 768)), None);
        assert_eq!(instead((1920, 1200)), Some((1920, 1080)));
        assert_eq!(instead((1600, 2560)), Some((1440, 2560)));
        assert_eq!(instead((960, 720)), Some((1280, 720)));
    }
}
