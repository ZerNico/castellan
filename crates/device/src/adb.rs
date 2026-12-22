//! The adb server's own protocol: a request is its length in four hex digits
//! and its text, the answer `OKAY`, or `FAIL` with a reason.

use std::net::SocketAddr;
use std::path::PathBuf;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::{Error, Result};

/// Where adb listens on every computer.
const PORT: u16 = 5037;

/// The adb server on this computer.
#[derive(Clone, Debug)]
pub struct Server {
    address: SocketAddr,
    /// The program that starts it if it isn't running.
    program: Option<PathBuf>,
}

/// A device adb knows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub serial: String,
    /// `device` if it's ready, otherwise what's missing, like `unauthorized`.
    pub state: String,
    pub model: Option<String>,
}

impl Server {
    pub fn new(program: Option<PathBuf>) -> Self {
        Self {
            address: ([127, 0, 0, 1], PORT).into(),
            program,
        }
    }

    #[cfg(test)]
    pub(crate) fn at(address: SocketAddr) -> Self {
        Self {
            address,
            program: None,
        }
    }

    async fn open(&self) -> Result<TcpStream> {
        match (TcpStream::connect(self.address).await, &self.program) {
            (Ok(stream), _) => Ok(stream),
            (Err(_), Some(program)) => {
                let mut start = tokio::process::Command::new(program);
                start.arg("start-server").output().await?;
                Ok(TcpStream::connect(self.address).await?)
            }
            (Err(e), None) => Err(e.into()),
        }
    }

    /// The devices adb is connected to.
    pub async fn devices(&self) -> Result<Vec<Listed>> {
        let mut stream = self.open().await?;
        ask(&mut stream, "host:devices-l").await?;
        let text = answer(&mut stream).await?;
        let device = |line: &str| {
            let mut words = line.split_whitespace();
            Some(Listed {
                serial: words.next()?.into(),
                state: words.next()?.into(),
                model: words
                    .find_map(|w| w.strip_prefix("model:"))
                    .map(|m| m.replace('_', " ")),
            })
        };
        Ok(text.lines().filter_map(device).collect())
    }

    /// Connects a device in the network, or an emulator, like `127.0.0.1:5555`.
    pub async fn connect(&self, address: &str) -> Result<()> {
        let mut stream = self.open().await?;
        ask(&mut stream, &format!("host:connect:{address}")).await?;
        // adb says OKAY even if it didn't work.
        let text = answer(&mut stream).await?;
        if text.contains("connected to") {
            Ok(())
        } else {
            Err(Error::Refused(text))
        }
    }

    /// A stream to a service on a device, like `exec:screencap`.
    pub(crate) async fn service(&self, serial: &str, name: &str) -> Result<TcpStream> {
        let mut stream = self.open().await?;
        ask(&mut stream, &format!("host:transport:{serial}")).await?;
        ask(&mut stream, name).await?;
        Ok(stream)
    }

    /// Everything a command on a device prints.
    pub(crate) async fn run(&self, serial: &str, command: &str) -> Result<Vec<u8>> {
        let mut stream = self.service(serial, &format!("exec:{command}")).await?;
        let mut out = Vec::new();
        stream.read_to_end(&mut out).await?;
        Ok(out)
    }

    /// Puts a program on a device.
    pub(crate) async fn push(&self, serial: &str, data: &[u8], to: &str) -> Result<()> {
        let mut stream = self.service(serial, "sync:").await?;
        let part = |id: &[u8; 4], len: usize| [&id[..], &(len as u32).to_le_bytes()].concat();
        let target = format!("{to},{}", 0o100_755);
        stream.write_all(&part(b"SEND", target.len())).await?;
        stream.write_all(target.as_bytes()).await?;
        for chunk in data.chunks(64 * 1024) {
            stream.write_all(&part(b"DATA", chunk.len())).await?;
            stream.write_all(chunk).await?;
        }
        // The length of the end is the file's time.
        stream.write_all(&part(b"DONE", 1)).await?;
        let mut head = [0; 8];
        stream.read_exact(&mut head).await?;
        if head.starts_with(b"OKAY") {
            return Ok(());
        }
        let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]);
        let mut why = Vec::new();
        stream.take(len.into()).read_to_end(&mut why).await?;
        Err(Error::Refused(String::from_utf8_lossy(&why).into()))
    }
}

async fn ask(stream: &mut TcpStream, what: &str) -> Result<()> {
    let request = format!("{:04x}{what}", what.len());
    stream.write_all(request.as_bytes()).await?;
    let mut status = [0; 4];
    stream.read_exact(&mut status).await?;
    match &status {
        b"OKAY" => Ok(()),
        b"FAIL" => Err(Error::Refused(answer(stream).await?)),
        _ => Err(Error::Odd(String::from_utf8_lossy(&status).into())),
    }
}

/// Text after its length in four hex digits.
async fn answer(stream: &mut TcpStream) -> Result<String> {
    let mut len = [0; 4];
    stream.read_exact(&mut len).await?;
    let digits = String::from_utf8_lossy(&len);
    let len = usize::from_str_radix(&digits, 16);
    let len = len.map_err(|_| Error::Odd(digits.into_owned()))?;
    let mut text = vec![0; len];
    stream.read_exact(&mut text).await?;
    Ok(String::from_utf8_lossy(&text).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;

    /// An adb server that expects these requests on one connection.
    async fn fake(turns: Vec<(&'static str, &'static str)>) -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            for (request, reply) in turns {
                let mut got = vec![0; request.len() + 4];
                stream.read_exact(&mut got).await.unwrap();
                assert_eq!(got, format!("{:04x}{request}", request.len()).as_bytes());
                stream.write_all(reply.as_bytes()).await.unwrap();
            }
        });
        Server::at(address)
    }

    #[tokio::test]
    async fn lists_devices() {
        let list = "OKAY0053localhost:5555 device product:x model:Pixel_9 device:y\n\
                    ab12 unauthorized transport_id:3\n";
        let devices = fake(vec![("host:devices-l", list)]).await.devices().await;
        let devices = devices.unwrap();
        assert_eq!(devices.len(), 2);
        assert_eq!(devices[0].model.as_deref(), Some("Pixel 9"));
        assert_eq!(
            (&*devices[1].serial, &*devices[1].state),
            ("ab12", "unauthorized")
        );
    }

    #[tokio::test]
    async fn runs_a_command_on_the_right_device() {
        let turns = vec![("host:transport:abc", "OKAY"), ("exec:id", "OKAYuid=2000")];
        let out = fake(turns).await.run("abc", "id").await.unwrap();
        assert_eq!(out, b"uid=2000");
    }

    #[tokio::test]
    async fn says_why_it_was_refused() {
        let turns = vec![("host:transport:gone", "FAIL0010device not found")];
        let error = fake(turns).await.run("gone", "id").await.unwrap_err();
        assert!(matches!(error, Error::Refused(why) if why == "device not found"));
        // Connecting fails with an OKAY.
        let turns = vec![("host:connect:1.2.3.4:5", "OKAY000ecannot connect")];
        let error = fake(turns).await.connect("1.2.3.4:5").await.unwrap_err();
        assert!(matches!(error, Error::Refused(_)));
    }
}
