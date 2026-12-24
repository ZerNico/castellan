//! Looks whether a device can be played, step by step, and tells what's missing.

use std::time::Duration;

use coc_device::{Device, Server};
use coc_game::Frame;
use humantouch::{Gesture, Sample, Touch};
use serde::Serialize;
use utoipa::ToSchema;

use crate::known::Folders;
use crate::player::{Player, prepare_touch};
use crate::report::Report;
use crate::screen::home::GAME;

/// The screen's least height in pixels. Texts can't be read on smaller ones.
const HEIGHT: usize = 700;
/// How much wider than high it is at least. 16:9 is fine. On tablets with 16:10 or 4:3 the game
/// draws everything smaller and in other places.
const WIDER: f64 = 1.75;

/// How large the screen is, or why it can't be played on.
pub fn size(frame: &Frame) -> Result<String, String> {
    let (long, short) = (frame.width.max(frame.height), frame.width.min(frame.height));
    let size = format!("{long} × {short}");
    if short < HEIGHT {
        return Err(format!("{size} is too small, 1280 × 720 is enough"));
    }
    if (long as f64) < WIDER * short as f64 {
        return Err(format!("{size} isn't wide enough, set it to 1280 × 720"));
    }
    Ok(size)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    /// The game is installed.
    Game,
    /// There's a picture, and it's large enough.
    Screen,
    /// The bot can touch.
    Touch,
    /// It sees the village.
    Village,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, ToSchema)]
pub struct Checked {
    pub step: Step,
    pub fine: bool,
    /// What was found, or what's missing.
    pub text: String,
}

/// All steps up to the first one that isn't fine. Opens the game.
pub async fn check(
    server: Server,
    serial: &str,
    folders: &Folders,
    report: Report,
) -> Vec<Checked> {
    let mut out = Vec::new();
    for step in [Step::Game, Step::Screen, Step::Touch] {
        let found = one(&server, serial, step).await;
        out.push(checked(step, found));
        if out.last().is_some_and(|last| !last.fine) {
            return out;
        }
    }
    let village = async {
        let mut player = Player::open(server, serial, folders, report).await?;
        player.come_home().await
    };
    let limit = Duration::from_secs(150);
    let found = match tokio::time::timeout(limit, village).await {
        Ok(Ok(())) => Ok("In view".into()),
        Ok(Err(e)) => Err(e.to_string()),
        Err(_) => Err("Not found, set the game to English and open your village".into()),
    };
    out.push(checked(Step::Village, found));
    out
}

fn checked(step: Step, found: Result<String, String>) -> Checked {
    Checked {
        step,
        fine: found.is_ok(),
        text: found.unwrap_or_else(|missing| missing),
    }
}

async fn one(server: &Server, serial: &str, step: Step) -> Result<String, String> {
    let device = Device::open(server.clone(), serial).await;
    let device = device.map_err(|e| e.to_string())?;
    match step {
        Step::Game => match device.version(GAME).await {
            Ok(Some(version)) => Ok(format!("Version {version}")),
            Ok(None) => Err("Install Clash of Clans first".into()),
            Err(e) => Err(e.to_string()),
        },
        Step::Screen => {
            if !device.wake().await.map_err(|e| e.to_string())? {
                return Err("Locked, turn off the code of its lock screen".into());
            }
            let frame = device.frame().await.map_err(|e| e.to_string())?;
            size(&frame)
        }
        Step::Touch => {
            let touch = async {
                prepare_touch(&device).await?;
                device.play(&nothing()).await?;
                Ok::<_, Box<dyn std::error::Error + Send + Sync>>(())
            };
            match touch.await {
                Ok(()) => Ok("Works".into()),
                Err(e) => Err(format!("Doesn't work: {e}")),
            }
        }
        Step::Village => unreachable!("it takes a player"),
    }
}

/// A touch of the corner, where there's nothing to tap.
fn nothing() -> Gesture {
    let sample = |t| Sample {
        t,
        x: 1.0,
        y: 1.0,
        pressure: 0.4,
        major: 5.0,
        minor: 5.0,
        orientation: 0.0,
    };
    Gesture {
        fingers: vec![Touch {
            samples: vec![sample(0.0), sample(0.03)],
            palm: false,
        }],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_wide_screens_are_played_on() {
        let fits = |width, height| {
            let frame = Frame::new(width, height, vec![0; width * height * 3]);
            size(&frame).is_ok()
        };
        assert!(fits(1280, 720) && fits(1366, 768) && fits(1600, 720));
        // A phone that isn't turned yet.
        assert!(fits(1080, 2424));
        assert!(!fits(1152, 720) && !fits(960, 720) && !fits(960, 540));
    }
}
