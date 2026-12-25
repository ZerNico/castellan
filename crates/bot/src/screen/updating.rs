//! Gets the game's newest version from the Play Store. Android's own apps say what's on their
//! screens, so nothing has to be recognized.

use std::time::{Duration, Instant};

use coc_device::Error;
use tracing::{debug, info};

use crate::screen::Screen;
use crate::screen::home::GAME;

/// What the button is called in the languages the Play Store is mostly used in.
const UPDATE: [&str; 15] = [
    "Update",
    "Aktualisieren",
    "Mettre à jour",
    "Actualizar",
    "Atualizar",
    "Aggiorna",
    "Bijwerken",
    "Updaten",
    "Aktualizuj",
    "Güncelle",
    "Обновить",
    "Perbarui",
    "更新",
    "アップデート",
    "업데이트",
];
/// How long the page may take to load.
const LOADS: Duration = Duration::from_secs(40);
/// How long the download and the installation may take.
const INSTALLS: Duration = Duration::from_secs(30 * 60);
/// How often to look whether it's done.
const LOOKS: Duration = Duration::from_secs(5);

impl Screen {
    /// Updates the game and leaves it closed. An error if there's no newer version, or if the
    /// Play Store can't be used.
    pub async fn update_game(&mut self) -> Result<(), Error> {
        let before = self.device.version(GAME).await?;
        info!("Updating the game");
        self.device.open_store(GAME).await?;
        let start = Instant::now();
        let (x, y) = loop {
            tokio::time::sleep(LOOKS).await;
            if let Some(button) = self.device.find_text(&UPDATE).await? {
                break button;
            }
            if start.elapsed() > LOADS {
                return Err(Error::Odd("The Play Store has no update yet".into()));
            }
            debug!("No update button yet");
        };
        self.tap(x, y, 0.03, 0.02).await?;
        let start = Instant::now();
        while start.elapsed() < INSTALLS {
            tokio::time::sleep(LOOKS).await;
            // It's gone for a moment while it's replaced.
            let now = self.device.version(GAME).await?;
            if now.is_some() && now != before {
                info!("Updated the game to {}", now.unwrap_or_default());
                self.device.stop(GAME).await?;
                return Ok(());
            }
        }
        Err(Error::Odd("The update took too long".into()))
    }
}
