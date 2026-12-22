//! touchd: plays multitouch gestures on an Android device.
//!
//!     touchd WIDTH HEIGHT [--new | --existing] [--fifo PATH]
//!
//! WIDTH and HEIGHT are the panel's pixels in its natural orientation, the
//! units of the positions it is sent. It writes to the device's own
//! touchscreen if it may, and creates one otherwise. `--new` and
//! `--existing` force one of the two.
//!
//! It reads events from stdin, or from a named pipe with `--fifo`, which it
//! creates and reopens after every writer:
//!
//!     t_us slot down|move|up x y pressure major minor orientation
//!     end
//!
//! Times count from the start of the gesture, `end` closes it and is
//! answered with `ok`. Creating a touchscreen can make Android restart the
//! open app, so start touchd first and keep it running.

#[cfg(any(target_os = "linux", target_os = "android"))]
mod device;
#[cfg_attr(not(any(target_os = "linux", target_os = "android")), allow(dead_code))]
mod protocol;

#[cfg(not(any(target_os = "linux", target_os = "android")))]
fn main() {
    eprintln!("touchd runs on Android, build it with --target aarch64-unknown-linux-musl");
    std::process::exit(1);
}

#[cfg(any(target_os = "linux", target_os = "android"))]
fn main() {
    if let Err(e) = run() {
        eprintln!("touchd: {e}");
        std::process::exit(1);
    }
}

#[cfg(any(target_os = "linux", target_os = "android"))]
fn run() -> std::io::Result<()> {
    use std::io::{Error, stdin};
    let usage = || Error::other("usage: touchd WIDTH HEIGHT [--new | --existing] [--fifo PATH]");
    let mut args = std::env::args().skip(1);
    let mut side = || {
        args.next()
            .and_then(|a| a.parse::<u32>().ok())
            .filter(|v| *v > 0)
            .map(f64::from)
    };
    let size = side().zip(side()).ok_or_else(usage)?;
    let (mut new, mut existing, mut fifo) = (false, false, None);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--new" => new = true,
            "--existing" => existing = true,
            "--fifo" => fifo = Some(args.next().ok_or_else(usage)?),
            _ => return Err(usage()),
        }
    }
    let found = if new {
        None
    } else {
        device::Screen::existing(size)
    };
    let mut screen = match found {
        Some(s) => s,
        None if existing => return Err(Error::other("no touchscreen we may write to")),
        None => device::Screen::create(size)?,
    };
    let how = if screen.created { "created" } else { "using" };
    eprintln!(
        "touchd ready: {how} {} ({})",
        screen.path.display(),
        screen.name
    );
    let Some(path) = fifo else {
        return play(&mut screen, stdin().lock());
    };
    let _ = std::fs::remove_file(&path);
    let c = std::ffi::CString::new(path.as_bytes())?;
    // SAFETY: `c` is a valid C string for the duration of the call.
    if unsafe { libc::mkfifo(c.as_ptr(), 0o600) } < 0 {
        return Err(Error::last_os_error());
    }
    loop {
        play(
            &mut screen,
            std::io::BufReader::new(std::fs::File::open(&path)?),
        )?;
    }
}

/// Plays gestures until the input ends.
#[cfg(any(target_os = "linux", target_os = "android"))]
fn play(screen: &mut device::Screen, input: impl std::io::BufRead) -> std::io::Result<()> {
    use std::io::Write;
    use std::time::{Duration, Instant};
    let mut start = None;
    for line in input.lines() {
        let line = line?;
        if line.trim() == "end" {
            screen.release()?;
            start = None;
            println!("ok");
            std::io::stdout().flush()?;
        } else if let Some(e) = protocol::parse(&line) {
            let at = *start.get_or_insert_with(Instant::now) + Duration::from_micros(e.t);
            std::thread::sleep(at.saturating_duration_since(Instant::now()));
            screen.play(&e)?;
        }
    }
    screen.release()
}
