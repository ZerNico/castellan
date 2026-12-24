//! Touchscreens: finding one we may write to, or creating our own (uinput).

use crate::protocol::{Axis, Event, Kind};
use std::collections::BTreeMap;
use std::ffi::{CStr, CString};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::mem::{size_of, zeroed};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{OpenOptionsExt, chown};
use std::path::{Path, PathBuf};

const EV_SYN: u16 = 0;
const EV_KEY: u16 = 1;
const EV_ABS: u16 = 3;
const SYN_REPORT: u16 = 0;
const BTN_TOUCH: u16 = 0x14a;
const SLOT: u16 = 0x2f;
const TOUCH_MAJOR: u16 = 0x30;
const TOUCH_MINOR: u16 = 0x31;
const ORIENTATION: u16 = 0x34;
const POSITION_X: u16 = 0x35;
const POSITION_Y: u16 = 0x36;
const TRACKING_ID: u16 = 0x39;
const PRESSURE: u16 = 0x3a;
/// Touchpads say they move a pointer. Emulators' screens say nothing.
const PROP_POINTER: u32 = 0;
const PROP_DIRECT: u32 = 1;
/// Android's input reader runs in group `input`.
/// Android's user for adb.
const SHELL: u32 = 2000;
const GROUP_INPUT: u32 = 1004;

const READ: u32 = 2;
const WRITE: u32 = 1;
/// The kernel's `_IOC` request number.
const fn ioc(dir: u32, ty: u8, nr: u32, size: usize) -> u32 {
    dir << 30 | (size as u32) << 16 | (ty as u32) << 8 | nr
}
const UI_DEV_CREATE: u32 = ioc(0, b'U', 1, 0);
const UI_DEV_SETUP: u32 = ioc(WRITE, b'U', 3, size_of::<libc::uinput_setup>());
const UI_ABS_SETUP: u32 = ioc(WRITE, b'U', 4, size_of::<libc::uinput_abs_setup>());
const UI_SET_EVBIT: u32 = ioc(WRITE, b'U', 100, 4);
const UI_SET_KEYBIT: u32 = ioc(WRITE, b'U', 101, 4);
const UI_SET_ABSBIT: u32 = ioc(WRITE, b'U', 103, 4);
const UI_SET_PROPBIT: u32 = ioc(WRITE, b'U', 110, 4);

fn check(r: libc::c_int, what: &str) -> io::Result<()> {
    if r < 0 {
        let e = io::Error::last_os_error();
        return Err(io::Error::new(e.kind(), format!("{what}: {e}")));
    }
    Ok(())
}

fn set(f: &File, req: u32, value: u32) -> io::Result<()> {
    // SAFETY: these requests take a plain integer.
    check(
        unsafe { libc::ioctl(f.as_raw_fd(), req as _, value as libc::c_int) },
        "uinput setup",
    )
}

/// Fills `buf` with a device's answer to a variable-length query.
fn query(f: &File, nr: u32, buf: &mut [u8]) -> bool {
    let req = ioc(READ, b'E', nr, buf.len());
    // SAFETY: the kernel writes at most `buf.len()` bytes, as encoded in the request.
    unsafe { libc::ioctl(f.as_raw_fd(), req as _, buf.as_mut_ptr()) >= 0 }
}

pub struct Screen {
    file: File,
    pub path: PathBuf,
    pub name: String,
    pub created: bool,
    axes: BTreeMap<u16, Axis>,
    size: (f64, f64),
    /// Slots of fingers that are down.
    down: Vec<usize>,
    next_id: i32,
    /// A device node we had to make ourselves, removed on exit.
    node: Option<PathBuf>,
}

impl Screen {
    /// The device's own touchscreen, if there is one we're allowed to write to.
    pub fn existing(size: (f64, f64)) -> Option<Screen> {
        let mut paths: Vec<PathBuf> = fs::read_dir("/dev/input")
            .ok()?
            .flatten()
            .map(|e| e.path())
            .collect();
        paths.sort();
        paths.into_iter().find_map(|p| Self::open(&p, size))
    }

    fn open(path: &Path, size: (f64, f64)) -> Option<Screen> {
        if !path.file_name()?.to_str()?.starts_with("event") {
            return None;
        }
        let file = OpenOptions::new().read(true).write(true).open(path).ok()?;
        let bit = |bits: &[u8], n: u32| bits[n as usize / 8] >> (n % 8) & 1 == 1;
        let (mut props, mut abs, mut name) = ([0u8; 8], [0u8; 8], [0u8; 128]);
        if !query(&file, 0x09, &mut props)
            || bit(&props, PROP_POINTER)
            || !query(&file, 0x20 + u32::from(EV_ABS), &mut abs)
        {
            return None;
        }
        let mut axes = BTreeMap::new();
        for code in [
            SLOT,
            TRACKING_ID,
            POSITION_X,
            POSITION_Y,
            PRESSURE,
            TOUCH_MAJOR,
            TOUCH_MINOR,
            ORIENTATION,
        ] {
            let mut raw = [0u8; size_of::<libc::input_absinfo>()];
            if bit(&abs, u32::from(code)) && query(&file, 0x40 + u32::from(code), &mut raw) {
                let int =
                    |i: usize| i32::from_ne_bytes([raw[i], raw[i + 1], raw[i + 2], raw[i + 3]]);
                axes.insert(
                    code,
                    Axis {
                        min: int(4),
                        max: int(8),
                    },
                );
            }
        }
        if ![SLOT, TRACKING_ID, POSITION_X, POSITION_Y]
            .iter()
            .all(|c| axes.contains_key(c))
        {
            return None;
        }
        query(&file, 0x06, &mut name);
        let name = CStr::from_bytes_until_nul(&name)
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        Some(Screen {
            file,
            path: path.into(),
            name,
            created: false,
            axes,
            size,
            down: vec![],
            next_id: 1,
            node: None,
        })
    }

    /// A new touchscreen that reports pressure, contact size and orientation.
    pub fn create(size: (f64, f64)) -> io::Result<Screen> {
        let file = OpenOptions::new()
            .write(true)
            .custom_flags(libc::O_NONBLOCK)
            .open("/dev/uinput")
            .map_err(|e| io::Error::new(e.kind(), format!("/dev/uinput: {e}")))?;
        let side = size.0.max(size.1) as i32;
        let axes = BTreeMap::from([
            (SLOT, Axis { min: 0, max: 9 }),
            (TRACKING_ID, Axis { min: 0, max: 65535 }),
            (
                POSITION_X,
                Axis {
                    min: 0,
                    max: size.0 as i32 - 1,
                },
            ),
            (
                POSITION_Y,
                Axis {
                    min: 0,
                    max: size.1 as i32 - 1,
                },
            ),
            (PRESSURE, Axis { min: 0, max: 255 }),
            (TOUCH_MAJOR, Axis { min: 0, max: side }),
            (TOUCH_MINOR, Axis { min: 0, max: side }),
            (
                ORIENTATION,
                Axis {
                    min: -4096,
                    max: 4096,
                },
            ),
        ]);
        set(&file, UI_SET_EVBIT, u32::from(EV_KEY))?;
        set(&file, UI_SET_KEYBIT, u32::from(BTN_TOUCH))?;
        set(&file, UI_SET_EVBIT, u32::from(EV_ABS))?;
        set(&file, UI_SET_PROPBIT, PROP_DIRECT)?;
        for (&code, axis) in &axes {
            set(&file, UI_SET_ABSBIT, u32::from(code))?;
            // SAFETY: a plain C struct, all zeroes is valid. The ioctl only reads it.
            unsafe {
                let mut s: libc::uinput_abs_setup = zeroed();
                s.code = code;
                s.absinfo.minimum = axis.min;
                s.absinfo.maximum = axis.max;
                check(
                    libc::ioctl(file.as_raw_fd(), UI_ABS_SETUP as _, &s),
                    "uinput axis",
                )?;
            }
        }
        let before = nodes();
        // SAFETY: as above.
        unsafe {
            let mut s: libc::uinput_setup = zeroed();
            s.id.bustype = 6; // BUS_VIRTUAL
            for (d, b) in s.name.iter_mut().zip(b"touchd") {
                *d = *b as _;
            }
            check(
                libc::ioctl(file.as_raw_fd(), UI_DEV_SETUP as _, &s),
                "uinput device",
            )?;
            check(
                libc::ioctl(file.as_raw_fd(), UI_DEV_CREATE as _),
                "uinput create",
            )?;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
        let (path, node) = device_node(&file, &before)?;
        // Let Android's input reader open it before the first touch.
        std::thread::sleep(std::time::Duration::from_millis(300));
        Ok(Screen {
            file,
            path,
            name: "touchd".into(),
            created: true,
            axes,
            size,
            down: vec![],
            next_id: 1,
            node,
        })
    }

    fn emit(&mut self, events: &[(u16, u16, i32)]) -> io::Result<()> {
        let mut out = Vec::with_capacity(events.len() * size_of::<libc::input_event>());
        for &(ty, code, value) in events {
            // The timestamp stays zero, the kernel fills it in.
            out.resize(out.len() + size_of::<libc::timeval>(), 0);
            out.extend(ty.to_ne_bytes());
            out.extend(code.to_ne_bytes());
            out.extend(value.to_ne_bytes());
        }
        self.file.write_all(&out)
    }

    /// On the device's own screen we take the highest slots, away from the
    /// low ones the panel hands to real fingers.
    fn slot(&self, slot: usize) -> Option<i32> {
        let a = self.axes[&SLOT];
        let n = i32::try_from(slot).ok().filter(|n| *n <= a.max - a.min)?;
        Some(if self.created { a.min + n } else { a.max - n })
    }

    pub fn play(&mut self, e: &Event) -> io::Result<()> {
        let Some(slot) = self.slot(e.slot) else {
            return Ok(());
        };
        let was_down = self.down.contains(&e.slot);
        let mut ev = vec![(EV_ABS, SLOT, slot)];
        match e.kind {
            Kind::Up => {
                if !was_down {
                    return Ok(());
                }
                self.down.retain(|s| *s != e.slot);
                ev.push((EV_ABS, TRACKING_ID, -1));
                if self.down.is_empty() {
                    ev.push((EV_KEY, BTN_TOUCH, 0));
                }
            }
            Kind::Move if !was_down => return Ok(()),
            Kind::Down | Kind::Move => {
                if !was_down {
                    ev.push((EV_ABS, TRACKING_ID, self.next_id));
                    self.next_id = self.next_id % self.axes[&TRACKING_ID].max.max(1) + 1;
                    if self.down.is_empty() {
                        ev.push((EV_KEY, BTN_TOUCH, 1));
                    }
                    self.down.push(e.slot);
                }
                let (w, h) = self.size;
                // Contact sizes share the scale of the position axis.
                let unit = f64::from(self.axes[&POSITION_X].max + 1) / w;
                for (&code, axis) in &self.axes {
                    let v = match code {
                        POSITION_X => axis.scale(e.x, w),
                        POSITION_Y => axis.scale(e.y, h),
                        PRESSURE => axis.scale(e.pressure, 256.0),
                        TOUCH_MAJOR => axis.clamp(e.major * unit),
                        TOUCH_MINOR => axis.clamp(e.minor * unit),
                        ORIENTATION => axis.clamp(e.orientation),
                        _ => continue,
                    };
                    ev.push((EV_ABS, code, v));
                }
            }
        }
        ev.push((EV_SYN, SYN_REPORT, 0));
        self.emit(&ev)
    }

    /// Lifts every finger still down, so a lost connection can't leave one
    /// pressed on the screen.
    pub fn release(&mut self) -> io::Result<()> {
        for slot in self.down.clone() {
            self.play(&Event {
                t: 0,
                slot,
                kind: Kind::Up,
                x: 0.0,
                y: 0.0,
                pressure: 0.0,
                major: 0.0,
                minor: 0.0,
                orientation: 0.0,
            })?;
        }
        Ok(())
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        let _ = self.release();
        // The kernel removes a created device when its file closes.
        if let Some(n) = &self.node {
            let _ = fs::remove_file(n);
        }
    }
}

/// Whether someone who connected is root or Android's shell, which adb is.
pub fn is_trusted(stream: &std::os::unix::net::UnixStream) -> bool {
    // SAFETY: a plain C struct, all zeroes is valid.
    let mut peer: libc::ucred = unsafe { zeroed() };
    let mut size = size_of::<libc::ucred>() as libc::socklen_t;
    // SAFETY: the kernel writes at most `size` bytes to `peer`.
    let asked = unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&raw mut peer).cast(),
            &raw mut size,
        )
    };
    asked == 0 && [0, SHELL].contains(&peer.uid)
}

/// The input devices' nodes there are now.
fn nodes() -> Vec<PathBuf> {
    let nodes = fs::read_dir("/dev/input").into_iter().flatten().flatten();
    nodes.map(|e| e.path()).collect()
}

/// The created device's node, and whether we had to make it: in a container
/// with its own /dev (Redroid) the kernel's node never shows up. `before` are the
/// nodes from before it was created.
fn device_node(file: &File, before: &[PathBuf]) -> io::Result<(PathBuf, Option<PathBuf>)> {
    let mut sys = [0u8; 64];
    let req = ioc(READ, b'U', 44, sys.len());
    // SAFETY: the kernel writes at most the 64 bytes encoded in the request.
    check(
        unsafe { libc::ioctl(file.as_raw_fd(), req as _, sys.as_mut_ptr()) },
        "uinput name",
    )?;
    let sys = CStr::from_bytes_until_nul(&sys)
        .map_err(io::Error::other)?
        .to_string_lossy()
        .into_owned();
    let dir = Path::new("/sys/devices/virtual/input").join(sys);
    let Ok(entries) = fs::read_dir(&dir) else {
        return Ok((PathBuf::from("/dev/input"), None)); // not allowed to look, Android made the node
    };
    let Some(event) = entries
        .flatten()
        .map(|e| e.file_name())
        .find(|n| n.to_string_lossy().starts_with("event"))
    else {
        return Err(io::Error::other("the new touchscreen has no event device"));
    };
    let path = Path::new("/dev/input").join(&event);
    if before.contains(&path) {
        // Left behind by a touchd that was killed. Android only notices new ones.
        fs::remove_file(&path)?;
    } else if path.exists() {
        return Ok((path, None));
    }
    let dev = fs::read_to_string(dir.join(&event).join("dev"))?;
    let (major, minor) = dev
        .trim()
        .split_once(':')
        .ok_or_else(|| io::Error::other("bad device number"))?;
    let num = |s: &str| s.parse::<u32>().map_err(io::Error::other);
    fs::create_dir_all("/dev/input")?;
    let c = CString::new(path.to_string_lossy().as_bytes())?;
    // SAFETY: `c` is a valid C string for the duration of the call.
    check(
        unsafe {
            libc::mknod(
                c.as_ptr(),
                libc::S_IFCHR | 0o660,
                libc::makedev(num(major)?, num(minor)?),
            )
        },
        "mknod",
    )?;
    chown(&path, Some(0), Some(GROUP_INPUT))?;
    Ok((path.clone(), Some(path)))
}
