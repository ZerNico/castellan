use std::fmt::Write;
use std::time::Duration;

use coc_game::Frame;
use humantouch::Gesture;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::turn::Panel;
use crate::{Dialog, Error, Result, Server, Turn, dialog};

pub(crate) const FOLDER: &str = "/data/local/tmp";
/// Where the touch daemon listens.
pub(crate) const DAEMON: &str = "localabstract:touchd";
/// How long it may take to answer after a gesture.
const ANSWERS: Duration = Duration::from_secs(5);
/// Android's numbers for the Back and the Enter key.
const BACK: u32 = 4;
const ENTER: u32 = 66;
const WAKE_UP: u32 = 224;
/// A key that does nothing. It still counts as someone using the device, which waking up
/// doesn't.
const NOTHING: u32 = 0;
/// The longest time between two of those.
const AWAKE: Duration = Duration::from_secs(60);

/// One Android device or emulator.
#[derive(Clone, Debug)]
pub struct Device {
    server: Server,
    serial: String,
    pub(crate) panel: Panel,
    /// How far the game moves its buttons in, once someone found out. Every picture gets it, see
    /// `coc_game::Layout`.
    pub inset: usize,
}

impl Device {
    pub async fn open(server: Server, serial: &str) -> Result<Self> {
        let mut device = Self {
            server,
            serial: serial.into(),
            panel: Panel::default(),
            inset: 0,
        };
        let text = device.text("wm size").await?;
        let size = |name: &str| {
            let size = text.lines().find_map(|line| line.strip_prefix(name))?;
            let (w, h) = size.trim().split_once('x')?;
            Some((w.parse().ok()?, h.parse().ok()?))
        };
        let Some(built) = size("Physical size: ") else {
            return Err(Error::Odd(text));
        };
        let shown = size("Override size: ").unwrap_or(built);
        device.panel = Panel { built, shown };
        Ok(device)
    }

    pub(crate) async fn run(&self, command: &str) -> Result<Vec<u8>> {
        self.server.run(&self.serial, command).await
    }

    pub(crate) async fn text(&self, command: &str) -> Result<String> {
        let out = self.run(command).await?;
        Ok(String::from_utf8_lossy(&out).trim().to_owned())
    }

    /// How the picture is turned now.
    pub async fn frame(&self) -> Result<Frame> {
        let raw = self.run("screencap").await?;
        let frame = frame(&raw).map(|frame| frame.with_inset(self.inset));
        frame.ok_or_else(|| Error::Odd(format!("a picture of {} bytes", raw.len())))
    }

    /// Presses Android's Back key.
    pub async fn back(&self) -> Result<()> {
        self.run(&format!("input keyevent {BACK}")).await?;
        Ok(())
    }

    /// Types into the field that's open. Android can only do that with plain letters and signs.
    pub async fn write(&self, text: &str) -> Result<()> {
        let text = text.replace(' ', "%s").replace('\'', r"'\''");
        self.run(&format!("input text '{text}'")).await?;
        Ok(())
    }

    /// Presses Enter, which closes the keyboard.
    pub async fn enter(&self) -> Result<()> {
        self.run(&format!("input keyevent {ENTER}")).await?;
        Ok(())
    }

    /// Turns the screen on if it's off, and past a lock screen without a code. `false`
    /// if it's still locked: only the user can enter a code.
    pub async fn wake(&self) -> Result<bool> {
        if !self.is_locked().await? {
            return Ok(true);
        }
        self.run(&format!("input keyevent {WAKE_UP}; wm dismiss-keyguard"))
            .await?;
        tokio::time::sleep(Duration::from_secs(1)).await;
        Ok(!self.is_locked().await?)
    }

    /// Keeps the screen on until this is dropped. The user's settings stay as they are.
    pub async fn stay_awake(&self) -> Result<Awake> {
        let timeout = self
            .text("settings get system screen_off_timeout")
            .await?
            .parse();
        let timeout = Duration::from_millis(timeout.unwrap_or(30_000));
        let every = (timeout / 3).clamp(Duration::from_secs(4), AWAKE);
        let device = self.clone();
        Ok(Awake(tokio::spawn(async move {
            loop {
                tokio::time::sleep(every).await;
                // Losing the device shows elsewhere.
                let _ = device.run(&format!("input keyevent {NOTHING}")).await;
            }
        })))
    }

    /// Whether the screen is off or locked.
    async fn is_locked(&self) -> Result<bool> {
        let says = "dumpsys power | grep -c mWakefulness=Awake; \
                    dumpsys window | grep -cE '(mDreamingLockscreen|isKeyguardShowing)=true'";
        let said = self.text(says).await?;
        let mut counts = said.split_whitespace();
        let mut some = || counts.next().is_some_and(|count| count != "0");
        let (awake, locked) = (some(), some());
        Ok(!awake || locked)
    }

    /// How much of its memory is free, from 0 to 1.
    pub async fn free_memory(&self) -> Result<f64> {
        let text = self.text("cat /proc/meminfo").await?;
        free_memory(&text).ok_or(Error::Odd(text))
    }

    /// Whether an app is running.
    pub async fn is_running(&self, app: &str) -> Result<bool> {
        Ok(!self.text(&format!("pidof {app}")).await?.is_empty())
    }

    /// Starts an app the way its icon does.
    pub async fn start(&self, app: &str) -> Result<()> {
        let launcher = "cmd package resolve-activity --brief -c android.intent.category.LAUNCHER";
        let found = self.text(&format!("{launcher} {app}")).await?;
        let activity = found.lines().last().unwrap_or_default().trim();
        if !activity.starts_with(&format!("{app}/")) {
            return Err(Error::Odd(format!("can't start {app}: {found}")));
        }
        let said = self.text(&format!("am start -n {activity} 2>&1")).await?;
        if said.contains("Error") || said.contains("Exception") {
            return Err(Error::Odd(said));
        }
        Ok(())
    }

    pub async fn stop(&self, app: &str) -> Result<()> {
        self.run(&format!("am force-stop {app}")).await?;
        Ok(())
    }

    /// Whether Android itself hangs. It still answers here, but takes no touches any more.
    pub async fn hangs(&self) -> Result<bool> {
        let windows = self.text("dumpsys window windows").await?;
        Ok(windows.contains("Application Not Responding: system"))
    }

    /// The message an app shows in an Android dialog, or Android itself, if there's one. `None`
    /// also if Android can't tell, like when a test tool is connected.
    pub async fn dialog(&self, app: &str) -> Result<Option<Dialog>> {
        // That takes two seconds, so first whether there's more than its one window.
        let windows = self.text("dumpsys window windows").await?;
        let own = format!(" {app}/");
        let count = windows
            .lines()
            .filter(|l| l.trim_start().starts_with("Window #") && l.contains(&own))
            .count();
        // Android's own ones that an app doesn't respond or stopped.
        let system = ["Application Not Responding", "Application Error"];
        if count == 1 && !system.iter().any(|title| windows.contains(title)) {
            return Ok(None);
        }
        let xml = self.described().await?;
        Ok(Dialog::read(&xml, app).or_else(|| Dialog::of_system(&xml)))
    }

    /// Android's description of everything on the screen. Games are only one large area there.
    async fn described(&self) -> Result<String> {
        let file = format!("{FOLDER}/window.xml");
        let command = format!("uiautomator dump {file} > /dev/null 2>&1; cat {file}; rm -f {file}");
        self.text(&command).await
    }

    /// Where the screen says just one of these texts, in pixels. Not for games.
    pub async fn find_text(&self, texts: &[&str]) -> Result<Option<(f64, f64)>> {
        Ok(dialog::find(&self.described().await?, texts))
    }

    /// An app's version, or `None` if it isn't installed.
    pub async fn version(&self, app: &str) -> Result<Option<String>> {
        let text = self.text(&format!("dumpsys package {app}")).await?;
        let version = text
            .lines()
            .find_map(|l| l.trim().strip_prefix("versionName="));
        Ok(version.map(String::from))
    }

    /// The processor, like `arm64-v8a`, to pick the right touch daemon.
    pub async fn processor(&self) -> Result<String> {
        self.text("getprop ro.product.cpu.abi").await
    }

    pub(crate) async fn turn(&self) -> Result<Turn> {
        let text = self.text("dumpsys display").await?;
        let number = text
            .split("mCurrentOrientation=")
            .nth(1)
            .and_then(|t| t.chars().next())
            .and_then(|c| c.to_digit(10));
        number
            .and_then(|n| Turn::from_number(n as u8))
            .ok_or_else(|| Error::Odd("no orientation".into()))
    }

    /// Makes sure the touch daemon runs, and says whether it created a touchscreen.
    /// Then the open app has to start again to notice it.
    pub async fn prepare_touch(&self, daemon: &[u8]) -> Result<bool> {
        if self.stream(DAEMON).await.is_ok() {
            return Ok(false);
        }
        // The shell may create touchscreens on phones. Elsewhere it takes root, and without that
        // the device's own screen has to do, which emulators allow.
        let may = "test -w /dev/uinput && echo yes || su 0 true 2> /dev/null || echo yes";
        let may = self.text(may).await? == "yes";
        let root = if may { "" } else { "su 0 " };
        // One of another version doesn't answer, and can't be replaced while it runs.
        self.run(&format!("{root}pkill touchd")).await?;
        self.server
            .push(&self.serial, daemon, &format!("{FOLDER}/touchd"))
            .await?;
        let (w, h) = self.panel.built;
        // Android ends what a command started together with it, so it gets a session
        // of its own, and a moment to do so.
        self.run(&format!(
            "{root}sh -c 'setsid nohup {FOLDER}/touchd {w} {h} --listen touchd \
             < /dev/null > {FOLDER}/touchd.log 2>&1 & sleep 0.5'"
        ))
        .await?;
        for _ in 0..50 {
            if self.stream(DAEMON).await.is_ok() {
                let said = self.text(&format!("{root}cat {FOLDER}/touchd.log")).await?;
                return Ok(said.contains("created"));
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        let said = self.text(&format!("{root}cat {FOLDER}/touchd.log")).await?;
        Err(Error::Odd(format!("no touch daemon: {said}")))
    }

    pub(crate) async fn stream(&self, service: &str) -> Result<TcpStream> {
        self.server.service(&self.serial, service).await
    }

    /// Plays a gesture and waits until it's over. After an error nobody knows
    /// how much of it arrived, so look at the screen before the next one.
    pub async fn play(&self, gesture: &Gesture) -> Result<()> {
        let lines = lines(gesture, self.turn().await?, self.panel);
        let mut stream = self.stream(DAEMON).await?;
        stream.write_all(lines.as_bytes()).await?;
        let mut said = [0; 2];
        let limit = Duration::from_secs_f64(gesture.duration()) + ANSWERS;
        match tokio::time::timeout(limit, stream.read_exact(&mut said)).await {
            Ok(Ok(_)) if said == *b"ok" => Ok(()),
            Ok(Err(e)) => Err(e.into()),
            _ => Err(Error::Odd("the touch daemon doesn't answer".into())),
        }
    }
}

/// See `Device::stay_awake`.
pub struct Awake(tokio::task::JoinHandle<()>);

impl Drop for Awake {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Android's raw picture: width, height, format and color space as four byte
/// numbers, then red, green, blue and alpha.
fn frame(raw: &[u8]) -> Option<Frame> {
    let number = |at: usize| Some(u32::from_le_bytes(raw.get(at..at + 4)?.try_into().ok()?));
    let (w, h) = (number(0)? as usize, number(4)? as usize);
    let pixels = raw.get(16..)?;
    if w == 0 || h == 0 || pixels.len() != w * h * 4 {
        return None;
    }
    let pixels = pixels.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]);
    Some(Frame::new(w, h, pixels.collect()))
}

/// A gesture in the touch daemon's words. The finger's own direction stays as
/// it is: it was measured against the panel, too.
fn lines(gesture: &Gesture, turn: Turn, panel: Panel) -> String {
    let mut out = String::new();
    for mut frame in gesture.frames() {
        let at = (frame.sample.x, frame.sample.y);
        (frame.sample.x, frame.sample.y) = panel.place(turn, at);
        let _ = writeln!(out, "{frame}");
    }
    out + "end\n"
}

fn free_memory(text: &str) -> Option<f64> {
    let value = |name: &str| {
        let line = text.lines().find_map(|line| line.strip_prefix(name))?;
        line.split_whitespace().next()?.parse::<f64>().ok()
    };
    Some(value("MemAvailable:")? / value("MemTotal:")?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use humantouch::{Sample, Touch};

    #[test]
    fn reads_a_raw_picture() {
        let mut raw = [2u32, 1, 1, 0].map(u32::to_le_bytes).concat();
        raw.extend([10, 20, 30, 255, 40, 50, 60, 255]);
        let frame = frame(&raw).unwrap();
        assert_eq!((frame.width, frame.height), (2, 1));
        assert_eq!(frame.pixels, [10, 20, 30, 40, 50, 60]);
        assert!(super::frame(&raw[..20]).is_none());
    }

    #[test]
    fn turns_gestures_onto_the_panel() {
        let sample = Sample {
            t: 0.0,
            x: 100.0,
            y: 50.0,
            pressure: 0.5,
            major: 9.0,
            minor: 8.0,
            orientation: 7.0,
        };
        let finger = Touch {
            samples: vec![sample],
            palm: false,
        };
        let gesture = Gesture {
            fingers: vec![finger],
        };
        let panel = Panel {
            built: (1080, 2424),
            shown: (1080, 2424),
        };
        let text = lines(&gesture, Turn::Quarter, panel);
        assert!(
            text.starts_with("0 0 down 1030.0 100.0 128 9.0 8.0 7\n"),
            "{text}"
        );
        assert!(text.ends_with("end\n") && text.contains(" up 1030.0 100.0 0 "));
    }

    #[test]
    fn reads_the_free_memory() {
        let text = "MemTotal:  4000000 kB\nMemFree:  90000 kB\nMemAvailable:  200000 kB";
        assert_eq!(free_memory(text), Some(0.05));
        assert_eq!(free_memory("MemTotal: 1 kB"), None);
    }
}
