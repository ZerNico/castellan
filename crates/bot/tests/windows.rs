//! Windows that come by themselves, on real screens. Skipped without `data/`.

#[path = "../../vision/tests/common/mod.rs"]
mod common;

use std::path::Path;

use coc_bot::screen::view::View;
use coc_vision::screens::daily;
use coc_vision::{Lettering, Words};

#[test]
fn knows_windows_that_come_by_themselves() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let screens = data.join("screens");
    if !screens.exists() {
        return;
    }
    let font = std::fs::read(data.join("assets/font/Supercell-Magic.ttf")).unwrap();
    let words = Words::new(&Lettering::new(font).unwrap(), 720);
    let frame = common::read(&screens.join("home/daily-reward.png"));
    assert_eq!(View::seen(&frame, &words.find(&frame)), View::DailyReward);
    let (x, y) = daily::claim(&frame).unwrap();
    assert!(
        (x - 656.0).abs() < 5.0 && (y - 301.0).abs() < 5.0,
        "{x} {y}"
    );
    let quit = common::read(&screens.join("home/confirm-exit.png"));
    assert_eq!(View::seen(&quit, &words.find(&quit)), View::Quit);
    let attacked = common::read(&screens.join("home/under-attack.png"));
    let view = View::seen(&attacked, &words.find(&attacked));
    assert_eq!(view, View::Attacked);
    for over in ["attack-over", "result-claim"] {
        let over = common::read(&screens.join(format!("home/{over}.png")));
        assert_eq!(View::seen(&over, &words.find(&over)), View::Result);
    }
    let home = common::read(&screens.join("home/loot-cart.png"));
    assert_eq!(View::seen(&home, &words.find(&home)), View::Home);
    assert_eq!(daily::claim(&home), None);
    // It has buttons to claim something, but also an X.
    let season = common::read(&screens.join("profile/season-one.png"));
    assert_eq!(View::seen(&season, &words.find(&season)), View::Popup);
}
