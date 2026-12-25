//! Names are gone from pictures of problems, and the rest stays. Skipped without `data/`.

#[path = "../../vision/tests/common/mod.rs"]
mod common;

use coc_bot::censor::Censor;
use coc_bot::known::Folders;

#[test]
fn blacks_out_names_and_the_chat() {
    let data = common::root().join("data");
    if !data.join("screens/donate").exists() {
        return;
    }
    let mut censor = Censor::open(&Folders::within(&data)).unwrap();
    // Whether something is black, in units from the left and from the top.
    let mut check = |file: &str, places: &[((f64, f64), bool)]| {
        let mut frame = common::read(&data.join(format!("screens/{file}.png")));
        censor.hide(&mut frame).unwrap();
        let unit = frame.height as f64 / 640.0;
        for ((x, y), black) in places {
            let pixel = frame.pixel((x * unit) as usize, (y * unit) as usize);
            assert_eq!(pixel == [0; 3], *black, "{file} at {x}, {y}");
        }
    };
    let (name, clan, loot) = ((70.0, 27.0), (70.0, 46.0), (70.0, 88.0));
    // The clan's name is at its castle, too.
    let sign = (500.0, 384.0);
    let start = [
        (name, true),
        (clan, true),
        (loot, false),
        (sign, true),
        ((500.0, 250.0), false),
    ];
    check("battle/start", &start);
    let (home, middle) = ((130.0, 80.0), (700.0, 300.0));
    check("hud_home_16x9", &[(home, true), (middle, false)]);
    let (message, last) = ((60.0, 340.0), (430.0, 630.0));
    for chat in ["asked", "quiet", "window"] {
        let places = [(message, true), (last, true), (middle, false)];
        check(&format!("donate/{chat}"), &places);
    }
    // Nothing else is taken for the chat.
    for other in ["upgrades/list-top", "home/shop-free", "home/heroes"] {
        check(other, &[(message, false)]);
    }
}
