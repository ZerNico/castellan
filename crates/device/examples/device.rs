//! Tries a device out:
//!
//!     device list
//!     device SERIAL info | shot FILE.png | tap PROFILE X Y | pinch PROFILE ZOOM

use std::time::Instant;

use coc_device::{Device, Server};
use humantouch::{Human, Point, Profile, Rect};

const GAME: &str = "com.supercell.clashofclans";

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let server = Server::new(None);
    let ["list"] = args[..] else {
        let device = Device::open(server, args[0]).await?;
        return play(&device, &args[1..]).await;
    };
    for device in server.devices().await? {
        println!("{device:?}");
    }
    Ok(())
}

async fn play(device: &Device, args: &[&str]) -> Result<(), Box<dyn std::error::Error>> {
    let start = Instant::now();
    let human = |profile: &str| -> Result<Human, Box<dyn std::error::Error>> {
        let profile: Profile = serde_json::from_str(&std::fs::read_to_string(profile)?)?;
        let seed = std::time::UNIX_EPOCH.elapsed()?.as_nanos() as u64;
        Ok(Human::new(profile, 720.0, seed))
    };
    match args {
        ["info"] => {
            println!("processor {}", device.processor().await?);
            println!("game {:?}", device.version(GAME).await?);
            println!("running {}", device.is_running(GAME).await?);
        }
        ["shot", file] => {
            let frame = device.frame().await?;
            println!("{} by {}", frame.width, frame.height);
            println!("picture after {} ms", start.elapsed().as_millis());
            let out = std::fs::File::create(file)?;
            let mut png = png::Encoder::new(out, frame.width as u32, frame.height as u32);
            png.set_color(png::ColorType::Rgb);
            png.write_header()?.write_image_data(&frame.pixels)?;
        }
        ["tap", profile, x, y] => {
            let at = Point::new(x.parse()?, y.parse()?);
            device
                .play(&human(profile)?.tap(Rect::around(at, 20.0)))
                .await?;
        }
        ["pinch", profile, zoom] => {
            let gesture = human(profile)?.pinch(Point::new(640.0, 330.0), zoom.parse()?);
            device.play(&gesture).await?;
        }
        _ => return Err("see the top of examples/device.rs".into()),
    }
    println!("{} ms", start.elapsed().as_millis());
    Ok(())
}
