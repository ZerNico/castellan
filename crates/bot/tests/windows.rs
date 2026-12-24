//! Windows that come by themselves, on real screens. Skipped without `data/`.

use std::path::Path;

use coc_bot::view::View;
use coc_game::Frame;
use coc_vision::{Lettering, Words, daily};

fn read(path: &Path) -> Frame {
    let file = std::io::BufReader::new(std::fs::File::open(path).unwrap());
    let mut reader = png::Decoder::new(file).read_info().unwrap();
    let mut data = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut data).unwrap();
    let channels = info.color_type.samples();
    let pixels = data.chunks_exact(channels).flat_map(|p| [p[0], p[1], p[2]]);
    Frame::new(info.width as usize, info.height as usize, pixels.collect())
}

#[test]
fn knows_windows_that_come_by_themselves() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let screens = data.join("screens");
    if !screens.exists() {
        return;
    }
    let font = std::fs::read(data.join("assets/font/Supercell-Magic.ttf")).unwrap();
    let words = Words::new(&Lettering::new(font).unwrap(), 720);
    let frame = read(&screens.join("home/daily-reward.png"));
    assert_eq!(View::seen(&frame, &words.find(&frame)), View::DailyReward);
    let (x, y) = daily::claim(&frame).unwrap();
    assert!(
        (x - 656.0).abs() < 5.0 && (y - 301.0).abs() < 5.0,
        "{x} {y}"
    );
    let quit = read(&screens.join("home/confirm-exit.png"));
    assert_eq!(View::seen(&quit, &words.find(&quit)), View::Quit);
    let attacked = read(&screens.join("home/under-attack.png"));
    let view = View::seen(&attacked, &words.find(&attacked));
    assert_eq!(view, View::Attacked);
    let over = read(&screens.join("home/attack-over.png"));
    assert_eq!(View::seen(&over, &words.find(&over)), View::Result);
    let home = read(&screens.join("home/loot-cart.png"));
    assert_eq!(View::seen(&home, &words.find(&home)), View::Home);
    assert_eq!(daily::claim(&home), None);
    // It has buttons to claim something, but also an X.
    let season = read(&screens.join("profile/season-one.png"));
    assert_eq!(View::seen(&season, &words.find(&season)), View::Popup);
}
