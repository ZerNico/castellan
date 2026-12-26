//! Which instances run, for brands without a command that tells.

use std::path::Path;

use super::{ask, words};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Process {
    pub id: u32,
    /// The command it was started with. Windows keeps it to itself if the process belongs
    /// to an administrator.
    line: String,
}

/// Those of a program.
pub async fn of(program: &Path) -> Vec<Process> {
    let Some(name) = program.file_name().and_then(|name| name.to_str()) else {
        return Vec::new();
    };
    if cfg!(windows) {
        let script = format!(
            "Get-CimInstance Win32_Process -Filter \"Name='{name}'\" | \
             ForEach-Object {{ \"$($_.ProcessId) $($_.CommandLine)\" }}"
        );
        let arguments = ["-NoProfile", "-NonInteractive", "-Command", &script];
        let text = ask(Path::new("powershell.exe"), &arguments).await;
        return parse(&text.unwrap_or_default());
    }
    let text = ask(Path::new("/bin/ps"), &["-axo", "pid=,command="]).await;
    let mut all = parse(&text.unwrap_or_default());
    let program = program.to_string_lossy();
    all.retain(|process| process.line.starts_with(&*program));
    all
}

/// A number and a command in each line.
fn parse(text: &str) -> Vec<Process> {
    let lines = text.lines().map(str::trim);
    let process = |line: &str| {
        let (id, line) = line.split_once(' ').unwrap_or((line, ""));
        Some(Process {
            id: id.parse().ok()?,
            line: line.trim().into(),
        })
    };
    lines.filter_map(process).collect()
}

/// Those that show an instance. Without a name in its command it's the main one.
pub fn playing<'a>(all: &'a [Process], key: &str, main: &str) -> Vec<&'a Process> {
    let shows = |process: &&Process| {
        let mut words = process.line.split_whitespace();
        let named = words.find(|word| word.trim_matches('"') == "--instance");
        let name = named.and_then(|_| words.next());
        name.map_or(main, |name| name.trim_matches('"')) == key
    };
    all.iter().filter(shows).collect()
}

/// The command that ends one.
pub fn end(process: &Process, force: bool) -> Vec<String> {
    let id = process.id;
    words(&match (cfg!(windows), force) {
        (true, false) => format!("taskkill /PID {id}"),
        (true, true) => format!("taskkill /F /T /PID {id}"),
        (false, false) => format!("kill {id}"),
        (false, true) => format!("kill -9 {id}"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_who_shows_what() {
        let text = " 12 \"C:\\Program Files\\BlueStacks_nxt\\HD-Player.exe\" --instance Pie64_1\r\n\
                    40 \"C:\\Program Files\\BlueStacks_nxt\\HD-Player.exe\" --instance \"Rvc64\" --hidden\r\n\
                    7 \r\n\r\n";
        let all = parse(text);
        let ids = |key| {
            let all = playing(&all, key, "Pie64");
            all.iter().map(|process| process.id).collect::<Vec<_>>()
        };
        assert_eq!(
            (ids("Pie64_1"), ids("Rvc64"), ids("Pie64")),
            (vec![12], vec![40], vec![7])
        );
        assert!(ids("Nougat64").is_empty());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn finds_and_ends_one() {
        let sleeps = Path::new("/bin/sleep");
        let mut child = tokio::process::Command::new(sleeps)
            .arg("61.7")
            .spawn()
            .unwrap();
        // Linux lists a new process for a moment before its command is known.
        let mut all = Vec::new();
        for _ in 0..50 {
            all = of(sleeps).await;
            all.retain(|process| process.line.ends_with("61.7"));
            if !all.is_empty() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        assert_eq!(
            all.iter().map(|p| Some(p.id)).collect::<Vec<_>>(),
            [child.id()]
        );
        super::super::run(&end(&all[0], false)).await.unwrap();
        assert!(!child.wait().await.unwrap().success());
    }
}
