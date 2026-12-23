//! touchd: plays multitouch gestures on an Android device.
//!
//!     touchd WIDTH HEIGHT [--new | --existing] [--listen NAME]
//!
//! WIDTH and HEIGHT are the panel's pixels in its natural orientation, the
//! units of the positions it is sent. It writes to the device's own
//! touchscreen if it may, and creates one otherwise. `--new` and
//! `--existing` force one of the two.
//!
//! It reads events from stdin, or with `--listen` from everyone who connects to an
//! abstract socket of that name. That's what adb can reach and other apps can't, while
//! Android doesn't let a shell create pipes on phones:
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
    let usage = || Error::other("usage: touchd WIDTH HEIGHT [--new | --existing] [--listen NAME]");
    let mut args = std::env::args().skip(1);
    let mut side = || {
        args.next()
            .and_then(|a| a.parse::<u32>().ok())
            .filter(|v| *v > 0)
            .map(f64::from)
    };
    let size = side().zip(side()).ok_or_else(usage)?;
    let (mut new, mut existing, mut name) = (false, false, None);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--new" => new = true,
            "--existing" => existing = true,
            "--listen" => name = Some(args.next().ok_or_else(usage)?),
            _ => return Err(usage()),
        }
    }
    let found = if new {
        None
    } else {
        device::Screen::existing(size)
    };
    let screen = match found {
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
    let Some(name) = name else {
        return play(
            &std::sync::Mutex::new(screen),
            stdin().lock(),
            std::io::stdout(),
        );
    };
    listen(screen, &name)
}

/// Plays what everyone who connects sends.
#[cfg(any(target_os = "linux", target_os = "android"))]
fn listen(screen: device::Screen, name: &str) -> std::io::Result<()> {
    use std::os::linux::net::SocketAddrExt;
    use std::os::unix::net::{SocketAddr, UnixListener};
    let listener = UnixListener::bind_addr(&SocketAddr::from_abstract_name(name)?)?;
    let screen = std::sync::Arc::new(std::sync::Mutex::new(screen));
    eprintln!("touchd listens");
    for stream in listener.incoming() {
        let stream = stream?;
        if !device::is_trusted(&stream) {
            continue;
        }
        let screen = screen.clone();
        std::thread::spawn(move || {
            let answers = stream.try_clone()?;
            play(&screen, std::io::BufReader::new(stream), answers)
        });
    }
    Ok(())
}

/// Plays gestures until the input ends. Only one is played at a time.
#[cfg(any(target_os = "linux", target_os = "android"))]
fn play(
    screen: &std::sync::Mutex<device::Screen>,
    input: impl std::io::BufRead,
    mut answers: impl std::io::Write,
) -> std::io::Result<()> {
    use std::sync::PoisonError;
    use std::time::{Duration, Instant};
    let mut start = None;
    let mut playing: Option<std::sync::MutexGuard<device::Screen>> = None;
    for line in input.lines() {
        let line = line?;
        if line.trim() == "end" {
            if let Some(mut screen) = playing.take() {
                screen.release()?;
            }
            start = None;
            answers.write_all(b"ok\n")?;
            answers.flush()?;
        } else if let Some(e) = protocol::parse(&line) {
            let screen = playing
                .get_or_insert_with(|| screen.lock().unwrap_or_else(PoisonError::into_inner));
            let at = *start.get_or_insert_with(Instant::now) + Duration::from_micros(e.t);
            std::thread::sleep(at.saturating_duration_since(Instant::now()));
            screen.play(&e)?;
        }
    }
    match playing {
        Some(mut screen) => screen.release(),
        None => Ok(()),
    }
}
