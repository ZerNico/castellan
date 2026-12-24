//! The emulators on this computer: which there are, and starting and stopping them.
//!
//! Every brand comes with a program that lists, starts and stops its instances. What's
//! different about each is in a file of its own that makes a `Brand`. A new one needs such
//! a file and a line in `brands`.
//!
//! They're read and controlled by what their makers document, or what others found out. Only
//! `own` was tried for real so far, the rest is tested on texts. `docs/emulators.md` has
//! what's known.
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
mod processes;
mod window;

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use tokio::net::TcpStream;
use tokio::process::Command;
use tokio::time::{Instant, sleep, timeout};

use crate::{Error, Result};
use find::Places;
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
/// How long one may take to close by itself. BlueStacks needs up to 30 seconds.
const CLOSES: Duration = Duration::from_secs(60);
/// How often to look whether it's there or gone.
const ASKS: Duration = Duration::from_secs(2);
/// The port nearly all emulators want first.
const FIRST: u16 = 5555;
/// How long a port on this computer may take.
const PORT: Duration = Duration::from_millis(300);

/// What's special about a brand.
struct Brand {
    name: &'static str,
    /// Its program, which has several names if they changed, and the folders it can be in
    /// below the one it's installed in.
    programs: &'static [&'static str],
    within: &'static [&'static str],
    /// Where it's usually installed, below a drive.
    usual: &'static [&'static str],
    /// The adb it brings, from the program's folder.
    adb: &'static str,
    list: List,
    start: fn(key: &str) -> Vec<String>,
    stop: Stop,
    /// Switches adb on and sets a good screen size. It has to be off for that, because they
    /// write their settings when they close.
    set_up: &'static [Step],
}

/// How to get to know the instances.
enum List {
    /// The program tells with these arguments.
    Asks(&'static [&'static str], fn(&str) -> Vec<Found>),
    /// They're in a file. Each one that runs is a process of the program.
    Reads(
        fn(&Places, &Path) -> Option<PathBuf>,
        fn(&str) -> Vec<Found>,
    ),
}

enum Stop {
    Runs(fn(key: &str) -> Vec<String>),
    /// Its process is asked to end, and made to if it doesn't.
    Ends,
}

enum Step {
    Runs(fn(key: &str) -> Vec<String>),
    /// The file with an instance's settings, and what to make of its text, with a port that's
    /// free.
    Edits(
        fn(&Places, &Path, key: &str) -> Option<PathBuf>,
        fn(&str, key: &str, port: u16) -> Option<String>,
    ),
}

/// What the bot is tested with the most.
const WIDTH: u32 = 1280;
const HEIGHT: u32 = 720;
const DPI: u32 = 240;

/// An instance as its brand tells it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Found {
    /// What the program knows it by.
    key: String,
    title: String,
    /// Where adb can reach it.
    ports: Vec<u16>,
    running: bool,
    /// The file of its virtual machine, next to the program. It has the real port.
    machine: Option<String>,
}

/// An emulator on this computer.
#[derive(Clone)]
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
    kind: Kind,
}

#[derive(Clone)]
enum Kind {
    Own {
        start: Vec<String>,
        stop: Option<Vec<String>>,
    },
    Instance {
        brand: &'static Brand,
        program: PathBuf,
        key: String,
    },
}

/// The adb of an installed emulator, for computers without Android's tools.
pub fn adb() -> Option<PathBuf> {
    let places = Places::here();
    let programs = |brand: &'static Brand| {
        let programs = places.programs(brand.usual, brand.within, brand.programs);
        programs
            .into_iter()
            .map(|program| program.with_file_name(brand.adb))
    };
    brands().iter().flat_map(programs).find(|adb| adb.is_file())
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
            kind: Kind::Own { start, stop },
        });
    }
    let places = Places::here();
    for brand in brands() {
        all.extend(brand.emulators(&places).await);
    }
    Ok(all)
}

impl Brand {
    async fn emulators(&'static self, places: &Places) -> Vec<Emulator> {
        let mut all = Vec::new();
        // LDPlayer can be there in two versions.
        for program in places.programs(self.usual, self.within, self.programs) {
            let found = self.found(places, &program).await;
            all.extend(found.into_iter().map(|f| self.emulator(&program, f)));
        }
        all
    }

    async fn found(&self, places: &Places, program: &Path) -> Vec<Found> {
        let mut found = match self.list {
            List::Asks(arguments, parse) => {
                parse(&ask(program, arguments).await.unwrap_or_default())
            }
            List::Reads(file, parse) => {
                let text =
                    file(places, program).and_then(|file| std::fs::read_to_string(file).ok());
                let mut found = parse(&text.unwrap_or_default());
                if !found.is_empty() {
                    let all = processes::of(program).await;
                    let main = found[0].key.clone();
                    for one in &mut found {
                        one.running = !processes::playing(&all, &one.key, &main).is_empty();
                    }
                }
                found
            }
        };
        for one in &mut found {
            let machine = one
                .machine
                .as_ref()
                .and_then(|file| std::fs::read_to_string(program.parent()?.join(file)).ok());
            if let Some(port) = machine.and_then(|text| forwarded(&text)) {
                one.ports.insert(0, port);
                one.ports.dedup();
            }
        }
        found
    }

    fn emulator(&'static self, program: &Path, found: Found) -> Emulator {
        let brand = format!("{}{}", self.name, find::version(program, self.name));
        let addresses = found.ports.iter().map(|p| format!("127.0.0.1:{p}"));
        Emulator {
            id: format!("{brand} {}", found.key),
            brand,
            title: found.title,
            running: found.running,
            can_stop: true,
            addresses: addresses.collect(),
            kind: Kind::Instance {
                brand: self,
                program: program.into(),
                key: found.key,
            },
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

    pub fn can_set_up(&self) -> bool {
        matches!(&self.kind, Kind::Instance { brand, .. } if !brand.set_up.is_empty())
    }

    /// Whether its window can be hidden. Brands with a process for each instance are the ones where
    /// it's clear whose window it is.
    pub fn can_hide(&self) -> bool {
        matches!(&self.kind, Kind::Instance { brand, .. } if matches!(brand.stop, Stop::Ends))
    }

    /// Hides or shows its window, if it runs.
    pub async fn hide(&self, hide: bool) -> Result<()> {
        let Kind::Instance { program, key, .. } = &self.kind else {
            return Ok(());
        };
        if !self.can_hide() {
            return Ok(());
        }
        let (all, main) = (processes::of(program).await, self.main().await);
        for process in processes::playing(&all, key, &main) {
            window::set(process, hide).await?;
        }
        Ok(())
    }

    /// How it is now. Its address can change with every start.
    async fn now(&self) -> Option<Self> {
        match &self.kind {
            Kind::Own { .. } => Some(Self {
                running: listens(&self.addresses[0]).await,
                ..self.clone()
            }),
            Kind::Instance {
                brand,
                program,
                key,
            } => {
                let found = brand.found(&Places::here(), program).await;
                let found = found.into_iter().find(|found| found.key == *key)?;
                Some(brand.emulator(program, found))
            }
        }
    }

    /// Waits until adb can reach it, and tells where.
    pub async fn start(&self) -> Result<String> {
        let taken = self.addresses.first().filter(|_| !self.running);
        if let Some(address) = taken
            && listens(address).await
        {
            // Several brands want the same port. The bot would play on the wrong one.
            return Err(Error::Odd(format!(
                "Another emulator already uses {address}, close it first"
            )));
        }
        let line = match &self.kind {
            Kind::Own { start, .. } => start.clone(),
            Kind::Instance {
                brand,
                program,
                key,
            } => line(program, (brand.start)(key)),
        };
        let there = async {
            loop {
                sleep(ASKS).await;
                if let Some(now) = self.now().await
                    && now.running
                    && let Some(address) = now.addresses.first()
                    && listens(address).await
                {
                    return address.clone();
                }
            }
        };
        // Some programs are done right away, others stay for as long as the emulator does.
        let ran = async {
            match run(&line).await {
                Ok(()) => std::future::pending().await,
                Err(e) => e,
            }
        };
        tokio::select! {
            address = there => Ok(address),
            e = ran => Err(e),
            () = sleep(STARTS) => {
                let hint = if self.can_set_up() { ". Stop it and use Set up" } else { "" };
                Err(Error::Odd(format!("{} started, but adb can't reach it{hint}", self.title)))
            }
        }
    }

    /// Waits until it's gone, because one that's still closing can't be started.
    pub async fn stop(&self) -> Result<()> {
        let (program, key) = match &self.kind {
            Kind::Own { stop: None, .. } => {
                return Err(Error::Odd(format!(
                    "There's no command to stop {}",
                    self.title
                )));
            }
            Kind::Own {
                stop: Some(stop), ..
            } => return run(stop).await,
            Kind::Instance {
                brand,
                program,
                key,
            } => match brand.stop {
                Stop::Runs(arguments) => {
                    run(&line(program, arguments(key))).await?;
                    return self.wait_until_gone().await;
                }
                Stop::Ends => (program, key),
            },
        };
        // On Windows only one with a window can be asked to close.
        let _ = self.hide(false).await;
        let main = self.main().await;
        for force in [false, true] {
            let all = processes::of(program).await;
            for process in processes::playing(&all, key, &main) {
                run(&processes::end(process, force)).await?;
            }
            if self.wait_until_gone().await.is_ok() {
                return Ok(());
            }
        }
        Err(self.stays())
    }

    /// Switches adb on and sets the screen size.
    pub async fn set_up(&self) -> Result<()> {
        let Kind::Instance {
            brand,
            program,
            key,
        } = &self.kind
        else {
            return Err(Error::Odd(format!("{} has no settings", self.title)));
        };
        let places = Places::here();
        let mut all = brand.found(&places, program).await;
        // Several brands want the same port, so it moves if someone else is there.
        let ports = |one: &Found| one.ports.first().copied();
        let own = all.iter().find(|one| one.key == *key).and_then(ports);
        let others = all.iter().filter(|one| one.key != *key).filter_map(ports);
        let port = free_port(own.unwrap_or(FIRST), &others.collect::<Vec<_>>()).await;
        // BlueStacks has one file for all of them, which each one writes when it closes.
        all.retain(|one| one.running && (one.key == *key || matches!(brand.stop, Stop::Ends)));
        if let Some(one) = all.first() {
            return Err(Error::Odd(format!("Stop {} first", one.title)));
        }
        for step in brand.set_up {
            match step {
                Step::Runs(arguments) => run(&line(program, arguments(key))).await?,
                Step::Edits(file, change) => {
                    let wrong =
                        || Error::Odd(format!("Can't change the settings of {}", self.title));
                    let file = file(&places, program, key).ok_or_else(wrong)?;
                    let text = std::fs::read_to_string(&file)?;
                    let changed = change(&text, key, port).ok_or_else(wrong)?;
                    std::fs::write(&file, &changed)?;
                    // Something of it can still be there and write its own.
                    sleep(ASKS).await;
                    if std::fs::read_to_string(&file)? != changed {
                        return Err(wrong());
                    }
                }
            }
        }
        Ok(())
    }

    async fn wait_until_gone(&self) -> Result<()> {
        let start = Instant::now();
        while start.elapsed() < CLOSES {
            if self.now().await.is_none_or(|now| !now.running) {
                return Ok(());
            }
            sleep(ASKS).await;
        }
        Err(self.stays())
    }

    fn stays(&self) -> Error {
        Error::Odd(format!("{} doesn't stop", self.title))
    }

    /// The first instance of the same program.
    async fn main(&self) -> String {
        let Kind::Instance { brand, program, .. } = &self.kind else {
            return String::new();
        };
        let found = brand.found(&Places::here(), program).await;
        found
            .into_iter()
            .next()
            .map_or_else(String::new, |one| one.key)
    }
}

fn line(program: &Path, rest: Vec<String>) -> Vec<String> {
    let program = program.to_string_lossy().into_owned();
    std::iter::once(program).chain(rest).collect()
}

/// The port that leads to adb inside a virtual machine, by its settings.
fn forwarded(text: &str) -> Option<u16> {
    let rule = text
        .split('<')
        .find(|tag| tag.contains("guestport=\"5555\""))?;
    let (_, port) = rule.split_once("hostport=\"")?;
    port.split('"').next()?.parse().ok()
}

/// A port nobody uses, or the wanted one if there's none.
async fn free_port(wanted: u16, others: &[u16]) -> u16 {
    let next = (0..20).map(|n| FIRST + 10 * n);
    for port in std::iter::once(wanted).chain(next) {
        if !others.contains(&port) && !listens(&format!("127.0.0.1:{port}")).await {
            return port;
        }
    }
    wanted
}

async fn listens(address: &str) -> bool {
    let open = timeout(PORT, TcpStream::connect(address)).await;
    matches!(open, Ok(Ok(_)))
}

fn command(program: &Path) -> Command {
    let mut command = Command::new(program);
    command.stdin(Stdio::null()).stderr(Stdio::null());
    // MuMu's program doesn't start with those of another one.
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("QT_") {
            command.env_remove(name);
        }
    }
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
    let output = timeout(ANSWERS, output).await.ok()?.ok()?;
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
    if let Ok(done) = timeout(STARTS, child.wait()).await {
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

    #[test]
    fn knows_its_serials() {
        let found = Found {
            key: "0".into(),
            title: "Farm".into(),
            ports: vec![16384, 5555],
            running: false,
            machine: None,
        };
        let emulator = mumu::BRAND.emulator(Path::new("m.exe"), found);
        for serial in ["127.0.0.1:16384", "localhost:5555", "emulator-5554"] {
            assert!(emulator.is(serial), "{serial}");
        }
        assert!(!emulator.is("192.168.1.5:5555") && !emulator.is("4C24"));
        assert_eq!(emulator.id, "MuMuPlayer 0");
        assert!(emulator.can_stop && emulator.can_set_up() && !emulator.running);
    }

    #[test]
    fn finds_the_port_of_a_machine() {
        let text = r#"<NAT><Forwarding name="a" proto="1" hostport="7000" guestport="80"/>
            <Forwarding name="ADB" hostip="127.0.0.1" hostport="62025" guestport="5555"/></NAT>"#;
        assert_eq!(forwarded(text), Some(62025));
        assert_eq!(forwarded("<NAT/>"), None);
    }

    #[tokio::test]
    async fn starts_none_whose_port_is_taken() {
        let other = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let found = Found {
            key: "0".into(),
            title: "Farm".into(),
            ports: vec![other.local_addr().unwrap().port()],
            running: false,
            machine: None,
        };
        let emulator = ldplayer::BRAND.emulator(Path::new("none"), found);
        let problem = emulator.start().await.unwrap_err().to_string();
        assert!(problem.contains("Another emulator"), "{problem}");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn runs_the_users_own_commands() {
        let folder = std::env::temp_dir().join(format!("coc-own-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (file, mark) = (folder.join("emulators.json"), folder.join("started"));
        // There can be real ones on this computer.
        let real = emulators(&file).await.unwrap();
        assert!(real.iter().all(|one| !one.id.starts_with("own ")));
        let device = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = device.local_addr().unwrap().to_string();
        let own = serde_json::json!([{ "address": address, "start": ["touch", mark] }]);
        std::fs::write(&file, own.to_string()).unwrap();
        let all = emulators(&file).await.unwrap();
        assert_eq!(all[0].start().await.unwrap(), address);
        assert!(mark.exists() && all[0].is(&address) && !all[0].can_stop);
        assert!(all[0].stop().await.is_err());
        std::fs::write(&file, "{").unwrap();
        assert!(emulators(&file).await.is_err());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
