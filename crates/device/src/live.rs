//! The screen as video, and touches as they happen, for someone who watches.

use std::fmt::Write;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::device::FOLDER;
use crate::{Device, Error, Result, Turn};

/// Android's own recorder stops after three minutes at the latest.
const SECONDS: u32 = 180;
const BITS: u32 = 4_000_000;
/// A picture has no mark at its end. If nothing follows for this long, that
/// was it. A busy device sends large ones with gaps, and one that's cut in the
/// middle spoils all pictures until the next key.
const REST: Duration = Duration::from_millis(35);

/// H.264 from Android's own recorder.
pub struct Video {
    stream: TcpStream,
    splitter: Splitter,
    /// Waits for the next picture to be sure that one is whole.
    whole: bool,
}

/// One picture, or the settings for those that follow.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unit {
    /// The sequence's and the picture's parameters.
    Settings {
        sequence: Vec<u8>,
        picture: Vec<u8>,
    },
    Picture {
        data: Vec<u8>,
        key: bool,
    },
}

impl Video {
    /// The next part, or `None` when the recorder stopped. That's normal after
    /// some minutes, a new one goes on.
    pub async fn next(&mut self) -> Result<Option<Unit>> {
        let mut buffer = [0; 64 * 1024];
        loop {
            if let Some(unit) = self.splitter.next() {
                return Ok(Some(unit));
            }
            let read = self.stream.read(&mut buffer);
            let read = if self.whole || self.splitter.is_empty() {
                read.await
            } else {
                match tokio::time::timeout(REST, read).await {
                    Ok(read) => read,
                    Err(_) => {
                        self.splitter.finish();
                        continue;
                    }
                }
            };
            match read? {
                0 => return Ok(None),
                n => self.splitter.add(&buffer[..n]),
            }
        }
    }
}

/// Cuts a stream into its units, which start with 0 0 1.
#[derive(Default)]
struct Splitter {
    /// What came since the last start, without the start itself.
    rest: Vec<u8>,
    /// Up to where there's no start in `rest`.
    seen: usize,
    started: bool,
    units: std::collections::VecDeque<Unit>,
    sequence: Vec<u8>,
}

impl Splitter {
    fn add(&mut self, data: &[u8]) {
        self.rest.extend(data);
        while let Some(at) = find(&self.rest[self.seen..]) {
            let at = self.seen + at;
            let after = self.rest.split_off(at + 3);
            self.rest.truncate(at);
            self.finish();
            self.rest = after;
            self.started = true;
        }
        self.seen = self.rest.len().saturating_sub(2);
    }

    fn is_empty(&self) -> bool {
        self.rest.is_empty()
    }

    fn next(&mut self) -> Option<Unit> {
        self.units.pop_front()
    }

    /// What's there is a whole unit.
    fn finish(&mut self) {
        let mut unit = std::mem::take(&mut self.rest);
        self.seen = 0;
        // Zeros at the end belong to the next start.
        while unit.last() == Some(&0) {
            unit.pop();
        }
        if !std::mem::take(&mut self.started) || unit.is_empty() {
            return;
        }
        match unit[0] & 31 {
            7 => self.sequence = unit,
            8 => self.units.push_back(Unit::Settings {
                sequence: self.sequence.clone(),
                picture: unit,
            }),
            kind @ (1 | 5) => self.units.push_back(Unit::Picture {
                data: unit,
                key: kind == 5,
            }),
            _ => {}
        }
    }
}

fn find(data: &[u8]) -> Option<usize> {
    data.windows(3).position(|w| w == [0, 0, 1])
}

/// Someone's fingers on the screen.
pub struct Hand {
    stream: TcpStream,
    turn: Turn,
    panel: (f64, f64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Down,
    Move,
    Up,
}

impl Hand {
    /// Touches a place, in parts of the picture's width and height, right away.
    /// `last` is for when no other finger is down after it.
    pub async fn touch(
        &mut self,
        finger: u8,
        what: Move,
        at: (f64, f64),
        last: bool,
    ) -> Result<()> {
        let line = line(finger, what, at, self.turn, self.panel);
        self.stream.write_all(line.as_bytes()).await?;
        if last {
            self.stream.write_all(b"end\n").await?;
        }
        Ok(())
    }
}

fn line(finger: u8, what: Move, at: (f64, f64), turn: Turn, panel: (f64, f64)) -> String {
    let (w, h) = turn.picture(panel);
    let inside = |v: f64, size: f64| v.clamp(0.0, 1.0) * (size - 1.0);
    let (x, y) = turn.on_panel((inside(at.0, w), inside(at.1, h)), panel);
    let what = match what {
        Move::Down => "down",
        Move::Move => "move",
        Move::Up => "up",
    };
    let size = panel.0.min(panel.1) / 12.0;
    let mut line = String::new();
    // Time 0 is over already, so it's played as soon as it arrives.
    let _ = writeln!(
        line,
        "0 {finger} {what} {x:.1} {y:.1} 128 {size:.1} {size:.1} 0"
    );
    line
}

impl Device {
    /// Starts recording for someone who watches. It stops when this is dropped.
    pub async fn video(&self) -> Result<Video> {
        self.record(false).await
    }

    /// The same to keep it: every picture is whole, but arrives with the next one.
    pub async fn recording(&self) -> Result<Video> {
        self.record(true).await
    }

    async fn record(&self, whole: bool) -> Result<Video> {
        let command = format!(
            "exec:screenrecord --output-format=h264 --bit-rate {BITS} --time-limit {SECONDS} -"
        );
        Ok(Video {
            stream: self.stream(&command).await?,
            splitter: Splitter::default(),
            whole,
        })
    }

    /// Someone's hand. Needs the touch daemon.
    pub async fn hand(&self) -> Result<Hand> {
        let turn = self.turn().await?;
        let root = self.touch_root().await?;
        let command = format!("exec:{root}sh -c 'cat > {FOLDER}/touch.fifo'");
        Ok(Hand {
            stream: self.stream(&command).await?,
            turn,
            panel: self.panel(),
        })
    }

    /// How large the picture is, in pixels.
    pub async fn size(&self) -> Result<(u32, u32)> {
        let (w, h) = self.turn().await?.picture(self.panel());
        if w < 1.0 || h < 1.0 {
            return Err(Error::Odd("no screen".into()));
        }
        Ok((w as u32, h as u32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cuts_the_stream_however_it_arrives() {
        let stream = [
            &[0, 0, 0, 1, 0x67, 1, 2][..],
            &[0, 0, 0, 1, 0x68, 3],
            &[0, 0, 0, 1, 0x65, 4, 0, 0, 3, 5],
            &[0, 0, 0, 1, 0x41, 6],
        ]
        .concat();
        let expected = [
            Unit::Settings {
                sequence: vec![0x67, 1, 2],
                picture: vec![0x68, 3],
            },
            Unit::Picture {
                data: vec![0x65, 4, 0, 0, 3, 5],
                key: true,
            },
            Unit::Picture {
                data: vec![0x41, 6],
                key: false,
            },
        ];
        for size in 1..=stream.len() {
            let mut splitter = Splitter::default();
            stream.chunks(size).for_each(|part| splitter.add(part));
            splitter.finish();
            let units: Vec<_> = std::iter::from_fn(|| splitter.next()).collect();
            assert_eq!(units, expected, "in parts of {size}");
        }
    }

    #[test]
    fn touches_land_on_the_panel() {
        let panel = (1080.0, 2424.0);
        let text = line(1, Move::Down, (0.0, 0.0), Turn::Quarter, panel);
        assert_eq!(text, "0 1 down 1080.0 0.0 128 90.0 90.0 0\n");
        // Outside is the edge.
        let text = line(0, Move::Move, (2.0, -1.0), Turn::None, panel);
        assert_eq!(text, "0 0 move 1079.0 0.0 128 90.0 90.0 0\n");
    }
}
