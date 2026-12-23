//! Keeps this computer from going to sleep while a bot plays. The screen may turn off.

/// For as long as it exists.
pub struct NoSleep {
    #[cfg(unix)]
    _program: Option<tokio::process::Child>,
}

impl NoSleep {
    #[cfg(target_os = "macos")]
    pub fn new() -> Self {
        // It ends with this program, however that ends.
        let me = std::process::id().to_string();
        Self::program("caffeinate", &["-i", "-w", &me])
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    pub fn new() -> Self {
        let why = ["--what=idle", "--who=Castellan", "--why=A bot plays"];
        Self::program(
            "systemd-inhibit",
            &[&why[..], &["sleep", "infinity"]].concat(),
        )
    }

    /// Where it isn't installed, like in a container, there's nothing to keep awake.
    #[cfg(unix)]
    fn program(name: &str, arguments: &[&str]) -> Self {
        use std::process::Stdio;
        let mut command = tokio::process::Command::new(name);
        command.args(arguments).kill_on_drop(true);
        command.stdin(Stdio::null()).stdout(Stdio::null());
        let program = command.stderr(Stdio::null()).spawn().ok();
        Self { _program: program }
    }

    #[cfg(windows)]
    pub fn new() -> Self {
        windows::keep(true);
        Self {}
    }
}

impl Default for NoSleep {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(windows)]
impl Drop for NoSleep {
    fn drop(&mut self) {
        windows::keep(false);
    }
}

#[cfg(windows)]
mod windows {
    use std::sync::Mutex;
    use std::sync::mpsc::{Sender, channel};

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetThreadExecutionState(flags: u32) -> u32;
    }
    const CONTINUOUS: u32 = 0x8000_0000;
    const SYSTEM: u32 = 0x0000_0001;

    /// Windows remembers it for the thread that asked, so that has to be the same one
    /// each time, and it has to go on.
    static ASKS: Mutex<Option<Sender<bool>>> = Mutex::new(None);

    pub fn keep(awake: bool) {
        let mut asks = ASKS.lock().unwrap_or_else(|e| e.into_inner());
        let asks = asks.get_or_insert_with(|| {
            let (send, receive) = channel();
            std::thread::spawn(move || {
                let mut bots = 0u32;
                for awake in receive {
                    bots = if awake {
                        bots + 1
                    } else {
                        bots.saturating_sub(1)
                    };
                    let system = if bots > 0 { SYSTEM } else { 0 };
                    // SAFETY: it only takes flags.
                    unsafe { SetThreadExecutionState(CONTINUOUS | system) };
                }
            });
            send
        });
        let _ = asks.send(awake);
    }
}
