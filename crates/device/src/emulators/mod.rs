//! The emulators on this computer: which there are, and starting and stopping them.
//!
//! Every brand comes with a program that lists, starts and stops its instances. What's
//! different about each is in a file of its own that makes a `Brand`. A new one needs such
//! a file and a line in `brands`.
//!
//! They're read and controlled by what their makers document, or what others found out. Only
//! `own` was tried for real so far, the rest is tested on texts.
//!
//! For everything else that can be started, like a container, there's a file with
//! commands, see `own`.

mod bluestacks;
mod find;
mod ldplayer;
mod memu;
mod mumu;
mod mumu_mac;
mod nox;
mod own;

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use tokio::net::TcpStream;
use tokio::process::Command;

use crate::{Error, Result};
use own::Own;

/// Those for this system. Linux has none, there it's containers.
fn brands() -> &'static [Brand] {
    const WINDOWS: &[Brand] = &[
        ldplayer::BRAND,
        bluestacks::BRAND,
        mumu::BRAND,
        memu::BRAND,
        nox::BRAND,
    ];
    const MAC: &[Brand] = &[bluestacks::MAC, mumu_mac::BRAND];
    match std::env::consts::OS {
        "windows" => WINDOWS,
        "macos" => MAC,
        _ => &[],
    }
}

/// How long a program may take to answer, and to start or stop an instance.
const ANSWERS: Duration = Duration::from_secs(20);
const STARTS: Duration = Duration::from_secs(180);
/// How often to look whether one that starts can be reached.
const ASKS: Duration = Duration::from_secs(2);
/// How long a port on this computer may take.
const PORT: Duration = Duration::from_millis(300);

/// What's special about a brand.
struct Brand {
    name: &'static str,
    /// Its program, and the folders it can be in below the one it's installed in.
    program: &'static str,
    within: &'static [&'static str],
    /// Where it's usually installed, below a drive.
    usual: &'static [&'static str],
    list: List,
    start: fn(key: &str) -> Vec<String>,
    /// `None` if there's no way to stop just one.
    stop: Option<fn(key: &str) -> Vec<String>>,
}

/// How to get to know the instances.
enum List {
    /// The program tells with these arguments.
    Asks(&'static [&'static str], fn(&str) -> Vec<Found>),
    /// They're in a file, below a drive.
    Reads(&'static str, fn(&str) -> Vec<Found>),
}

/// An instance as its brand tells it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Found {
    /// What the program knows it by.
    key: String,
    title: String,
    /// Where adb can reach it.
    ports: Vec<u16>,
    /// `None` if the brand doesn't tell.
    running: Option<bool>,
}

/// An emulator on this computer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Emulator {
    /// Stays the same as long as it's there.
    pub id: String,
    pub brand: String,
    /// What the user called it.
    pub title: String,
    pub running: bool,
    pub can_stop: bool,
    /// Where adb can reach it.
    addresses: Vec<String>,
    start: Vec<String>,
    stop: Option<Vec<String>>,
}

/// All emulators. `own` is the file with the user's commands.
pub async fn emulators(own: &Path) -> Result<Vec<Emulator>> {
    let mut all = Vec::new();
    for Own {
        address,
        start,
        stop,
    } in own::read(own)?
    {
        all.push(Emulator {
            id: format!("own {address}"),
            brand: "Own command".into(),
            title: address.clone(),
            running: listens(&address).await,
            can_stop: stop.is_some(),
            addresses: vec![address],
            start,
            stop,
        });
    }
    let places = find::Places::here();
    for brand in brands() {
        all.extend(brand.emulators(&places).await);
    }
    Ok(all)
}

impl Brand {
    async fn emulators(&self, places: &find::Places) -> Vec<Emulator> {
        let mut all = Vec::new();
        // LDPlayer can be there in two versions.
        for program in places.programs(self.usual, self.within, self.program) {
            let found = match self.list {
                List::Asks(arguments, parse) => ask(&program, arguments).await.map(|t| parse(&t)),
                List::Reads(file, parse) => places.read(file).map(|text| parse(&text)),
            };
            let version = find::version(&program, self.name);
            let brand = format!("{}{version}", self.name);
            for instance in found.unwrap_or_default() {
                all.push(self.emulator(&brand, &program, instance).await);
            }
        }
        all
    }

    async fn emulator(&self, brand: &str, program: &Path, found: Found) -> Emulator {
        let Found {
            key,
            title,
            ports,
            running,
        } = found;
        let whole = |rest: Vec<String>| {
            let program = program.to_string_lossy().into_owned();
            std::iter::once(program).chain(rest).collect::<Vec<_>>()
        };
        let addresses: Vec<String> = ports.iter().map(|p| format!("127.0.0.1:{p}")).collect();
        let running = match (running, addresses.first()) {
            (Some(running), _) => running,
            (None, Some(address)) => listens(address).await,
            (None, None) => false,
        };
        Emulator {
            id: format!("{brand} {key}"),
            brand: brand.into(),
            title,
            running,
            can_stop: self.stop.is_some(),
            addresses,
            start: whole((self.start)(&key)),
            stop: self.stop.map(|stop| whole(stop(&key))),
        }
    }
}

impl Emulator {
    /// Whether it's behind one of adb's serials. adb names those it finds itself after the
    /// port before.
    pub fn is(&self, serial: &str) -> bool {
        let serial = match serial.strip_prefix("emulator-").map(str::parse::<u16>) {
            Some(Ok(number)) => format!("127.0.0.1:{}", u32::from(number) + 1),
            _ => serial.replace("localhost:", "127.0.0.1:"),
        };
        let same = |address: &String| address.replace("localhost:", "127.0.0.1:") == serial;
        self.addresses.iter().any(same)
    }

    /// Where adb usually reaches it.
    pub fn address(&self) -> Option<&str> {
        self.addresses.first().map(String::as_str)
    }

    /// Some programs are done right away, others stay for as long as the emulator does.
    pub async fn start(&self) -> Result<()> {
        let there = async {
            loop {
                tokio::time::sleep(ASKS).await;
                if let Some(address) = self.address()
                    && listens(address).await
                {
                    return;
                }
            }
        };
        tokio::select! {
            done = run(&self.start) => done,
            () = there => Ok(()),
        }
    }

    pub async fn stop(&self) -> Result<()> {
        match &self.stop {
            Some(stop) => run(stop).await,
            None => Err(Error::Odd(format!(
                "{} can't be stopped from here",
                self.id
            ))),
        }
    }
}

async fn listens(address: &str) -> bool {
    let open = tokio::time::timeout(PORT, TcpStream::connect(address)).await;
    matches!(open, Ok(Ok(_)))
}

fn command(program: &Path) -> Command {
    let mut command = Command::new(program);
    command.stdin(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        // Without a window of its own.
        const NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(NO_WINDOW);
    }
    command
}

/// What a program prints. `None` if it can't be run or doesn't answer.
async fn ask(program: &Path, arguments: &[&str]) -> Option<String> {
    let mut command = command(program);
    let output = command.args(arguments).kill_on_drop(true).output();
    let output = tokio::time::timeout(ANSWERS, output).await.ok()?.ok()?;
    Some(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Waits until a program is done, but not forever.
async fn run(line: &[String]) -> Result<()> {
    let [program, rest @ ..] = line else {
        return Err(Error::Odd("there's no command to run".into()));
    };
    let failed = |e| Error::Odd(format!("can't run {program}: {e}"));
    let mut command = command(&PathBuf::from(program));
    let child = command.args(rest).stdout(Stdio::null()).spawn();
    let mut child = child.map_err(failed)?;
    if let Ok(done) = tokio::time::timeout(STARTS, child.wait()).await {
        // Its code says little, some fail although it worked.
        done.map_err(failed)?;
    }
    Ok(())
}

fn words(text: &str) -> Vec<String> {
    text.split(' ').map(String::from).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn knows_its_serials() {
        let found = Found {
            key: "0".into(),
            title: "Farm".into(),
            ports: vec![16384, 5555],
            running: Some(false),
        };
        let emulator = mumu::BRAND
            .emulator("MuMu", Path::new("m.exe"), found)
            .await;
        for serial in ["127.0.0.1:16384", "localhost:5555", "emulator-5554"] {
            assert!(emulator.is(serial), "{serial}");
        }
        assert!(!emulator.is("192.168.1.5:5555") && !emulator.is("4C24"));
        assert_eq!(emulator.id, "MuMu 0");
        assert_eq!(emulator.start, ["m.exe", "control", "-v", "0", "launch"]);
        assert!(emulator.can_stop && !emulator.running);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn runs_the_users_own_commands() {
        let folder = std::env::temp_dir().join(format!("coc-own-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (file, mark) = (folder.join("emulators.json"), folder.join("started"));
        assert!(emulators(&file).await.unwrap().is_empty());
        let own = serde_json::json!([{ "address": "box:5555", "start": ["touch", mark] }]);
        std::fs::write(&file, own.to_string()).unwrap();
        let all = emulators(&file).await.unwrap();
        all[0].start().await.unwrap();
        assert!(mark.exists() && all[0].is("box:5555") && !all[0].can_stop);
        assert!(all[0].stop().await.is_err());
        std::fs::write(&file, "{").unwrap();
        assert!(emulators(&file).await.is_err());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
