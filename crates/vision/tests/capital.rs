//! The Clan Capital and the way there.

mod common;

use coc_vision::screens::capital::{self, Shown};
use coc_vision::{Lettering, Resource};

#[test]
fn reads_the_capital() {
    let screens = common::root().join("data/screens/capital");
    if !screens.exists() {
        return;
    }
    let font = std::fs::read(common::root().join("data/assets/font/Supercell-Magic.ttf"));
    let font = Lettering::new(font.unwrap()).unwrap();
    let read = |file: &str| common::read(&screens.join(format!("{file}.png")));
    let near = |found: Option<(f64, f64)>, (x, y): (f64, f64), what: &str| {
        let off = found.map(|at| (at.0 - x).hypot(at.1 - y));
        println!("{what} {found:?}");
        assert!(off.is_some_and(|off| off < 14.0), "{what} {found:?}");
    };
    let home = read("home-forge-ready");
    near(capital::airship(&home), (412.0, 600.0), "airship");
    near(capital::forge(&home), (499.0, 606.0), "forge");
    assert_eq!(capital::airship(&read("home")).map(|_| ()), None);
    near(
        capital::collect(&read("gold-tapped"), &font),
        (232.0, 405.0),
        "collect",
    );
    let empty = read("forge-collected");
    assert!(capital::is_forge(&empty, &font) && capital::collect(&empty, &font).is_none());

    near(capital::craft(&empty, &font), (744.0, 421.0), "craft");
    assert!(capital::craft(&home, &font).is_none());
    assert!(capital::crafting(&empty, &font).is_none());
    let crafting = capital::crafting(&read("forge-craft"), &font).unwrap();
    assert_eq!(crafting.resource, Resource::Gold);
    assert_eq!(crafting.price, Some(3_000_000));
    near(Some(crafting.start), (645.0, 518.0), "start");

    let map = read("ship2");
    assert_eq!(capital::shown(&map, &font), Some(Shown::Map));
    for (name, at) in [
        ("Capital Peak", (608.0, 302.0)),
        ("Wizard Valley", (614.0, 515.0)),
        ("Balloon Lagoon", (470.0, 648.0)),
    ] {
        near(capital::district(&map, &font, name), at, name);
    }
    assert!(capital::district(&map, &font, "Goblin Mines").is_none());
    let peak = read("peak");
    assert_eq!(capital::shown(&peak, &font), Some(Shown::District));
    assert_eq!(capital::gold(&map, &font), Some(33531));
    assert_eq!(capital::gold(&peak, &font), Some(33531));
    assert!(capital::rows(&peak, &font).is_none());
    assert!(capital::rows(&read("list-peak"), &font).is_some());
    near(
        capital::upgrade(&read("walls1"), &font),
        (640.0, 625.0),
        "upgrade",
    );
    near(
        capital::upgrade(&read("list-peak"), &font),
        (709.0, 625.0),
        "upgrade",
    );
    assert!(capital::upgrade(&peak, &font).is_none());
    near(
        capital::contribute(&read("walls2"), &font),
        (935.0, 635.0),
        "contribute",
    );
    // It needs something else first.
    assert!(capital::contribute(&read("hall2"), &font).is_none());
    assert_eq!(capital::shown(&home, &font), None);
}
