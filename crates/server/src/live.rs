//! Watching a device and touching it, over one WebSocket. It only records
//! while someone watches.
//!
//! Down go a `Picture` as text whenever the video's settings change, followed
//! by an MP4 header and one MP4 fragment per picture. Up come `Touch`es.

use std::time::{Duration, Instant};

use axum::extract::ws::{Message, WebSocket};
use coc_device::{Device, Hand, Move, Unit};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::mp4;

/// After how long without a picture to record anew. Something always moves in the game, so the
/// recorder is stuck.
const STUCK: Duration = Duration::from_secs(5);

type Error = Box<dyn std::error::Error + Send + Sync>;

/// What the video that follows is like.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, ToSchema)]
pub struct Picture {
    /// Its type for a browser's `MediaSource`.
    pub codec: String,
    pub width: u16,
    pub height: u16,
}

/// A finger on the picture. Places are parts of its width and height.
#[derive(Clone, Debug, PartialEq, Deserialize, ToSchema)]
pub struct Touch {
    /// Which finger, from 0 to 9.
    #[schema(maximum = 9)]
    pub finger: u8,
    pub what: Phase,
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Down,
    Move,
    Up,
}

/// Runs until the viewer leaves or the device is gone.
pub async fn show(mut socket: WebSocket, device: Device) -> Result<(), Error> {
    let size = device.size().await?;
    let size = (u16::try_from(size.0)?, u16::try_from(size.1)?);
    let mut hand: Option<Hand> = None;
    let mut fingers = Vec::new();
    let (start, mut last, mut number) = (Instant::now(), 0, 0);
    let mut settings = None;
    loop {
        let recording = Instant::now();
        let mut video = device.video().await?;
        // Pictures make no sense before the first key.
        let mut going = false;
        let mut heard = recording;
        loop {
            tokio::select! {
                () = tokio::time::sleep_until((heard + STUCK).into()) => break,
                unit = video.next() => match unit.inspect(|_| heard = Instant::now())? {
                    None => break,
                    Some(Unit::Settings { sequence, picture }) => {
                        let new = Some((sequence, picture));
                        if new != settings {
                            settings = new;
                            let (sequence, picture) = settings.as_ref().expect("just set");
                            let codec = mp4::codec(sequence).ok_or("odd video")?;
                            let codec = format!("video/mp4; codecs=\"{codec}\"");
                            let (width, height) = size;
                            let about = Picture { codec, width, height };
                            let about = serde_json::to_string(&about)?;
                            socket.send(Message::text(about)).await?;
                            let header = mp4::start(sequence, picture, size);
                            socket.send(Message::binary(header)).await?;
                        }
                    }
                    Some(Unit::Picture { data, key }) => {
                        going |= key;
                        if going && settings.is_some() {
                            // The recorder doesn't say when a picture was.
                            let now = start.elapsed().as_millis() as u64;
                            last = now.max(last + 1);
                            number += 1;
                            let picture = mp4::picture(number, last, &data, key);
                            socket.send(Message::binary(picture)).await?;
                        }
                    }
                },
                message = socket.recv() => match message {
                    None | Some(Ok(Message::Close(_))) => return Ok(()),
                    Some(Ok(Message::Text(text))) => {
                        let touch: Touch = serde_json::from_str(&text)?;
                        let hand = match &mut hand {
                            Some(hand) => hand,
                            none => none.insert(device.hand().await?),
                        };
                        pass_on(hand, &mut fingers, &touch).await?;
                    }
                    Some(message) => drop(message?),
                },
            }
        }
        // It should go on for minutes. If it can't, it isn't asked nonstop.
        if recording.elapsed() < Duration::from_secs(2) {
            return Err("the device doesn't record".into());
        }
    }
}

async fn pass_on(hand: &mut Hand, down: &mut Vec<u8>, touch: &Touch) -> Result<(), Error> {
    if touch.finger > 9 || !touch.x.is_finite() || !touch.y.is_finite() {
        return Err("odd touch".into());
    }
    let known = down.contains(&touch.finger);
    let what = match touch.what {
        Phase::Down if !known => {
            down.push(touch.finger);
            Move::Down
        }
        Phase::Down | Phase::Move if known => Move::Move,
        Phase::Up if known => {
            down.retain(|finger| *finger != touch.finger);
            Move::Up
        }
        _ => return Ok(()),
    };
    let place = (touch.x, touch.y);
    Ok(hand
        .touch(touch.finger, what, place, down.is_empty())
        .await?)
}
