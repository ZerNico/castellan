//! Android devices and emulators: what's on their screen, touches, and apps.
//! Everything goes through adb.

mod adb;
mod awake;
mod device;
mod dialog;
mod emulators;
mod live;
mod package;
mod turn;
mod wide;

pub use adb::{Listed, Server, program};
pub use awake::NoSleep;
pub use device::{Awake, Device};
pub use dialog::Dialog;
pub use emulators::{Emulator, emulators};
pub use live::{Hand, Move, Unit, Video};
pub use package::Signer;
pub use turn::Turn;
pub use wide::Wide;

use std::fmt;

#[derive(Debug)]
pub enum Error {
    /// The connection to adb or the device broke.
    Lost(std::io::Error),
    /// adb refused, in its words.
    Refused(String),
    /// The device answered something unexpected.
    Odd(String),
    /// The app shows a message instead of going on.
    Told(Dialog),
}

pub type Result<T> = std::result::Result<T, Error>;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Lost(e) => write!(f, "lost the device: {e}"),
            Self::Refused(why) => write!(f, "adb: {why}"),
            Self::Odd(what) => write!(f, "{what}"),
            Self::Told(dialog) => write!(f, "{dialog}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Self::Lost(e)
    }
}
