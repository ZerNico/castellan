use std::fmt::Write;
use std::time::Duration;

use coc_game::Frame;
use humantouch::Gesture;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::{Dialog, Error, Result, Server, Turn};

pub(crate) const FOLDER: &str = "/data/local/tmp";
/// Android's number for the Back key.
const BACK: u32 = 4;

/// One Android device or emulator.
#[derive(Clone, Debug)]
pub struct Device {
    server: Server,
    serial: String,
    /// The panel as it's built in, in pixels.
    panel: (u32, u32),
}

impl Device {
    pub async fn open(server: Server, serial: &str) -> Result<Self> {
        let mut device = Self {
            server,
            serial: serial.into(),
            panel: (0, 0),
        };
        let text = device.text("wm size").await?;
        // An override comes after the physical size, but touches use the panel.
        let size = text.lines().find_map(|l| l.strip_prefix("Physical size: "));
        let size = size.and_then(|s| s.trim().split_once('x'));
        let size = size.and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)));
        device.panel = size.ok_or(Error::Odd(text))?;
        Ok(device)
    }

    async fn run(&self, command: &str) -> Result<Vec<u8>> {
        self.server.run(&self.serial, command).await
    }

    async fn text(&self, command: &str) -> Result<String> {
        let out = self.run(command).await?;
        Ok(String::from_utf8_lossy(&out).trim().to_owned())
    }

    /// How the picture is turned now.
    pub async fn frame(&self) -> Result<Frame> {
        let raw = self.run("screencap").await?;
        frame(&raw).ok_or_else(|| Error::Odd(format!("a picture of {} bytes", raw.len())))
    }

    /// Presses Android's Back key.
    pub async fn back(&self) -> Result<()> {
        self.run(&format!("input keyevent {BACK}")).await?;
        Ok(())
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

    /// The message an app shows in an Android dialog, if there's one. `None`
    /// also if Android can't tell, like when a test tool is connected.
    pub async fn dialog(&self, app: &str) -> Result<Option<Dialog>> {
        // That takes two seconds, so first whether there's more than its one window.
        let windows = self.text("dumpsys window windows").await?;
        let own = format!(" {app}/");
        let count = windows
            .lines()
            .filter(|l| l.trim_start().starts_with("Window #") && l.contains(&own))
            .count();
        if count == 1 {
            return Ok(None);
        }
        let file = format!("{FOLDER}/window.xml");
        let command = format!("uiautomator dump {file} > /dev/null 2>&1; cat {file}; rm -f {file}");
        Ok(Dialog::read(&self.text(&command).await?, app))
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
        if !self.text("pidof touchd").await?.is_empty() {
            return Ok(false);
        }
        self.server
            .push(&self.serial, daemon, &format!("{FOLDER}/touchd"))
            .await?;
        // The shell may create touchscreens on phones. Elsewhere it takes root.
        let may = self.text("test -w /dev/uinput && echo yes").await? == "yes";
        let root = if may { "" } else { "su 0 " };
        let (w, h) = self.panel;
        // Android ends what a command started together with it, so it gets a session
        // of its own, and a moment to do so.
        self.run(&format!(
            "{root}sh -c 'setsid nohup {FOLDER}/touchd {w} {h} --fifo {FOLDER}/touch.fifo \
             < /dev/null > {FOLDER}/touchd.log 2>&1 & sleep 0.5'"
        ))
        .await?;
        for _ in 0..50 {
            tokio::time::sleep(Duration::from_millis(200)).await;
            let said = self.text(&format!("{root}cat {FOLDER}/touchd.log")).await?;
            if said.contains("touchd ready") {
                return Ok(said.contains("created"));
            } else if !said.is_empty() {
                return Err(Error::Odd(said));
            }
        }
        Err(Error::Odd(
            "nothing, so the touch daemon didn't start".into(),
        ))
    }

    /// What a command needs in front to reach the touch daemon.
    pub(crate) async fn touch_root(&self) -> Result<&'static str> {
        let owner = format!("stat -c %U {FOLDER}/touch.fifo");
        let root = self.text(&owner).await? == "root";
        Ok(if root { "su 0 " } else { "" })
    }

    pub(crate) async fn stream(&self, service: &str) -> Result<TcpStream> {
        self.server.service(&self.serial, service).await
    }

    pub(crate) fn panel(&self) -> (f64, f64) {
        (self.panel.0.into(), self.panel.1.into())
    }

    /// Plays a gesture and makes sure that it arrived, which takes a bit longer.
    pub async fn try_touch(&self, gesture: &Gesture) -> Result<()> {
        let lines = lines(gesture, self.turn().await?, self.panel);
        let root = self.touch_root().await?;
        let command = format!(
            "exec:{root}sh -c 'head -c {} > {FOLDER}/touch.fifo && echo arrived' 2>&1",
            lines.len()
        );
        let mut stream = self.stream(&command).await?;
        stream.write_all(lines.as_bytes()).await?;
        let mut said = String::new();
        let read = stream.read_to_string(&mut said);
        match tokio::time::timeout(Duration::from_secs(5), read).await {
            Ok(Ok(_)) if said.contains("arrived") => Ok(()),
            Ok(Err(e)) => Err(e.into()),
            Ok(Ok(_)) => Err(Error::Odd(said.trim().into())),
            Err(_) => Err(Error::Odd("the touch daemon doesn't answer".into())),
        }
    }

    /// Plays a gesture and waits until it's over. After an error nobody knows
    /// how much of it arrived, so look at the screen before the next one.
    pub async fn play(&self, gesture: &Gesture) -> Result<()> {
        let turn = self.turn().await?;
        let lines = lines(gesture, turn, self.panel);
        let root = self.touch_root().await?;
        // `head` ends the command, because an adb stream can't be half closed.
        let command = format!(
            "exec:{root}sh -c 'head -c {} > {FOLDER}/touch.fifo'",
            lines.len()
        );
        let mut stream = self.stream(&command).await?;
        stream.write_all(lines.as_bytes()).await?;
        tokio::time::sleep(Duration::from_secs_f64(gesture.duration())).await;
        Ok(())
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
fn lines(gesture: &Gesture, turn: Turn, (w, h): (u32, u32)) -> String {
    let mut out = String::new();
    for mut frame in gesture.frames() {
        let at = (frame.sample.x, frame.sample.y);
        (frame.sample.x, frame.sample.y) = turn.on_panel(at, (w.into(), h.into()));
        let _ = writeln!(out, "{frame}");
    }
    out + "end\n"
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
        let text = lines(&gesture, Turn::Quarter, (1080, 2424));
        assert!(
            text.starts_with("0 0 down 1030.0 100.0 128 9.0 8.0 7\n"),
            "{text}"
        );
        assert!(text.ends_with("end\n") && text.contains(" up 1030.0 100.0 0 "));
    }
}
