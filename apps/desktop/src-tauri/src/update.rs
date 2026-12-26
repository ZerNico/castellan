//! Gets a newer version from the latest release. It's only installed if it's signed with the key
//! that belongs to the one in `tauri.conf.json`.

use coc_server::updates::{Fetch, Install, Said};
use tauri::AppHandle;
use tauri::utils::config::BundleType;
use tauri::utils::platform::bundle_type;
use tauri_plugin_updater::UpdaterExt;

/// `None` if it isn't installed, or if the system's own package manager did that.
pub fn fetch(app: &AppHandle) -> Option<Fetch> {
    let kinds = [BundleType::App, BundleType::Nsis, BundleType::AppImage];
    // On a Mac every program is said to be an app.
    let loose = cfg!(target_os = "macos")
        && !std::env::current_exe().is_ok_and(|path| path.ends_with("Contents/MacOS/castellan"));
    if loose || !bundle_type().is_some_and(|kind| kinds.contains(&kind)) {
        return None;
    }
    let app = app.clone();
    Some(Box::new(move |said| Box::pin(get(app.clone(), said))))
}

async fn get(app: AppHandle, said: Said) -> Result<Install, String> {
    let wrong = |e: tauri_plugin_updater::Error| e.to_string();
    let update = app.updater().map_err(wrong)?.check().await.map_err(wrong)?;
    let update = update.ok_or("The newer version isn't ready yet, try again later")?;
    let mut bytes = 0;
    let got = |more, of: Option<u64>| {
        bytes += more as u64;
        let of = of.unwrap_or_default().max(1);
        said((bytes * 100 / of).min(100) as u8);
    };
    let file = update.download(got, || {}).await.map_err(wrong)?;
    Ok(Box::new(move || match update.install(file) {
        Ok(()) => app.restart(),
        Err(e) => e.to_string(),
    }))
}
