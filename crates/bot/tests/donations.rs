//! Requests in the clan's chat and the window to donate, on real screens. Skipped without
//! `data/`.

use std::path::Path;

use coc_bot::known;
use coc_game::Frame;
use coc_vision::Lettering;
use coc_vision::donations::{gifts, is_open, requests};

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
fn sees_what_clan_mates_ask_for() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let screens = data.join("screens/donate");
    if !screens.exists() {
        return;
    }
    let font = |name: &str| {
        let font = std::fs::read(data.join("assets/font").join(name)).unwrap();
        Lettering::new(font).unwrap()
    };
    let (lettering, signs) = (font("Supercell-Magic.ttf"), font("CCBackBeat-Light.ttf"));
    let units = known::units(&data.join("assets")).unwrap();
    let read = |name: &str| read(&screens.join(format!("{name}.png")));

    let asked = requests(&read("asked"), &lettering, &signs);
    let [request] = asked[..] else {
        panic!("{asked:?}");
    };
    let (x, y) = request.at;
    assert!(
        (x - 382.0).abs() < 5.0 && (y - 582.0).abs() < 6.0,
        "{x} {y}"
    );
    assert!(request.particular);
    // The own one has no Donate.
    for none in ["quiet", "own"] {
        assert!(
            requests(&read(none), &lettering, &signs).is_empty(),
            "{none}"
        );
    }

    let window = read("window");
    assert!(is_open(&window, &lettering));
    let found = gifts(&window, &units);
    let names: Vec<_> = found.iter().map(|gift| gift.name.unwrap()).collect();
    assert_eq!(names, ["Archer", "Bowler", "Freeze"]);
    // For gems there's nothing to give.
    let gems = read("gems");
    assert!(is_open(&gems, &lettering));
    assert!(gifts(&gems, &units).is_empty());
    assert!(!is_open(&read("asked"), &lettering));
}
