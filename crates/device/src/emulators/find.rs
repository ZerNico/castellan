//! Where programs are installed.

use std::path::{Path, PathBuf};

pub struct Places {
    drives: Vec<PathBuf>,
    /// The folders of all programs in Windows' list of apps.
    listed: Vec<PathBuf>,
}

impl Places {
    pub fn here() -> Self {
        let letters = ('C'..='Z').map(|d| format!("{d}:\\").into());
        let one = vec![PathBuf::from("/")];
        Self {
            drives: if cfg!(windows) {
                letters.collect()
            } else {
                one
            },
            listed: listed(),
        }
    }

    #[cfg(test)]
    pub fn at(drive: &Path, listed: Vec<PathBuf>) -> Self {
        let drives = vec![drive.into()];
        Self { drives, listed }
    }

    /// Every place a program is at.
    pub fn programs(&self, usual: &[&str], within: &[&str], names: &[&str]) -> Vec<PathBuf> {
        let drives = self.drives.iter();
        let usual = drives.flat_map(|drive| usual.iter().map(move |folder| drive.join(folder)));
        let mut all: Vec<PathBuf> = Vec::new();
        for folder in self.listed.iter().cloned().chain(usual) {
            for part in within {
                let mut programs = names.iter().map(|name| folder.join(part).join(name));
                let program = programs.find(|program| program.is_file());
                all.extend(program.filter(|program| !all.contains(program)));
            }
        }
        all
    }

    /// A file below any of the drives.
    pub fn file(&self, file: &str) -> Option<PathBuf> {
        let mut files = self.drives.iter().map(|drive| drive.join(file));
        files.find(|file| file.is_file())
    }
}

/// A folder a program keeps in Windows' registry.
#[cfg(windows)]
pub fn registered(key: &str, value: &str) -> Option<PathBuf> {
    use winreg::{RegKey, enums::HKEY_LOCAL_MACHINE};
    let key = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(key).ok()?;
    key.get_value::<String, _>(value).ok().map(PathBuf::from)
}

#[cfg(not(windows))]
pub fn registered(_: &str, _: &str) -> Option<PathBuf> {
    None
}

/// The version at the end of a folder's name, like " 9" of `LDPlayer9`. Empty if there's
/// none.
pub fn version(program: &Path, name: &str) -> String {
    let folders = program.iter().rev().skip(1);
    let version = folders.filter_map(|folder| folder.to_str()?.strip_prefix(name));
    let version = version.map(|rest| rest.trim_matches(['-', ' ']));
    let mut version = version.filter(|rest| rest.starts_with(|c: char| c.is_ascii_digit()));
    version.next().map_or(String::new(), |v| format!(" {v}"))
}

#[cfg(windows)]
fn listed() -> Vec<PathBuf> {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

    const APPS: [&str; 2] = [
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
    ];
    let roots = [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER].map(RegKey::predef);
    let mut out = Vec::new();
    for apps in roots
        .iter()
        .flat_map(|root| APPS.iter().filter_map(|apps| root.open_subkey(apps).ok()))
    {
        for app in apps.enum_keys().flatten() {
            let Ok(app) = apps.open_subkey(app) else {
                continue;
            };
            let text = |name| app.get_value::<String, _>(name).ok();
            // Not all of them say where they are, but all have a program to remove them.
            let folder = text("InstallLocation").filter(|folder| !folder.trim().is_empty());
            let program = || {
                let line = text("DisplayIcon").or_else(|| text("UninstallString"))?;
                let file = line
                    .trim_start_matches('"')
                    .split(['"', ','])
                    .next()?
                    .trim();
                Some(Path::new(file).parent()?.to_path_buf())
            };
            let folder = folder.map(|folder| folder.trim_matches('"').into());
            out.extend(folder.or_else(program));
        }
    }
    out
}

#[cfg(not(windows))]
fn listed() -> Vec<PathBuf> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_programs_in_usual_and_listed_folders() {
        let root = std::env::temp_dir().join(format!("coc-find-{}", std::process::id()));
        let (usual, other) = (
            root.join("LDPlayer/LDPlayer9"),
            root.join("Games/LDPlayer14"),
        );
        for folder in [&usual, &other] {
            std::fs::create_dir_all(folder).unwrap();
            std::fs::write(folder.join("ldconsole.exe"), "").unwrap();
        }
        let places = Places::at(&root, vec![other.clone(), usual.clone()]);
        let found = places.programs(
            &["LDPlayer/LDPlayer9"],
            &[""],
            &["new.exe", "ldconsole.exe"],
        );
        let found: Vec<_> = found.iter().map(|p| version(p, "LDPlayer")).collect();
        assert_eq!(found, [" 14", " 9"]);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_version_is_a_number() {
        let of = |path: &str, name| version(Path::new(path), name);
        assert_eq!(of("x/MuMuPlayer-12.0/shell/m.exe", "MuMuPlayer"), " 12.0");
        assert_eq!(of("x/MuMuPlayer/nx_main/m.exe", "MuMuPlayer"), "");
        assert_eq!(of("x/BlueStacks_nxt/p.exe", "BlueStacks"), "");
    }
}
