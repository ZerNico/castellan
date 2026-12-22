//! Android devices and emulators: what's on their screen, touches, and apps.
//! Everything goes through adb.

mod adb;
mod device;
mod live;
mod turn;

pub use adb::{Listed, Server};
pub use device::Device;
pub use live::{Hand, Move, Unit, Video};
pub use turn::Turn;

use std::fmt;

#[derive(Debug)]
pub enum Error {
    /// The connection to adb or the device broke.
    Lost(std::io::Error),
    /// adb refused, in its words.
    Refused(String),
    /// The device answered something unexpected.
    Odd(String),
}

pub type Result<T> = std::result::Result<T, Error>;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Lost(e) => write!(f, "lost the device: {e}"),
            Self::Refused(why) => write!(f, "adb: {why}"),
            Self::Odd(what) => write!(f, "the device answered {what}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Self::Lost(e)
    }
}
