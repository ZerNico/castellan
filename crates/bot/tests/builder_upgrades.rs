//! Upgrades in the Builder Base and its clock tower. Skipped without `data/`.

use std::path::Path;

use coc_bot::known;
use coc_game::Frame;
use coc_vision::upgrades::{self, List, Offer};
use coc_vision::windows::FREE_BOOST;
use coc_vision::{Lettering, Resource, builder};

fn read(path: &Path) -> Frame {
    let file = std::io::BufReader::new(std::fs::File::open(path).unwrap());
    let mut reader = png::Decoder::new(file).read_info().unwrap();
    let mut data = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut data).unwrap();
    let pixels = data.chunks_exact(info.color_type.samples());
    let pixels = pixels.flat_map(|p| [p[0], p[1], p[2]]).collect();
    Frame::new(info.width as usize, info.height as usize, pixels)
}

#[test]
fn reads_the_builder_bases_upgrades() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let (assets, screens) = (data.join("assets"), data.join("screens/builder/upgrades"));
    if !screens.exists() {
        eprintln!("skipped: no {}", screens.display());
        return;
    }
    let font = std::fs::read(assets.join("font/Supercell-Magic.ttf")).unwrap();
    let lettering = Lettering::new(font).unwrap();
    let open = |file: &str| read(&screens.join(format!("{file}.png")));
    let offers = |file: &str, list: List| {
        let frame = open(file);
        let names = known::upgrades(&assets, list).unwrap();
        let read = upgrades::read(&frame, &lettering, &names);
        (upgrades::free(&frame, &lettering, list), read)
    };
    let short = |offers: &[Offer]| {
        let short = offers.iter().map(|o| (o.name.clone(), o.price, o.resource));
        short.collect::<Vec<_>>()
    };
    let row = |name: &str, price, resource| (name.to_string(), price, resource);

    let (free, buildings) = offers("list", List::BuilderBuildings);
    assert_eq!(free, Some(2));
    // B.O.T.O's Shack isn't read, but it costs gems anyway.
    let wanted = [
        row("Battle Copter", 2_900_000, Resource::Elixir),
        row("Lava Launcher", 4_600_000, Resource::Gold),
        row("Healing Hut", 2_500_000, Resource::Elixir),
        row("Gem Mine", 1_000_000, Resource::Elixir),
        row("Double Cannon", 4_200_000, Resource::Gold),
        row("Cannon", 3_300_000, Resource::Gold),
        row("Double Cannon", 3_200_000, Resource::Gold),
        row("Guard Post", 3_200_000, Resource::Gold),
    ];
    assert_eq!(short(&buildings), wanted);
    let (free, army) = offers("lab", List::BuilderArmy);
    assert_eq!(free, Some(1));
    let wanted = [
        row("Drop Ship", 2_400_000, Resource::Elixir),
        row("Sneaky Archer", 2_100_000, Resource::Elixir),
        row("Raged Barbarian", 2_000_000, Resource::Elixir),
        row("Baby Dragon", 1_600_000, Resource::Elixir),
        row("Beta Minion", 1_500_000, Resource::Elixir),
    ];
    assert_eq!(short(&army), wanted);

    // Every window only confirms what was tapped.
    let all: Vec<&Offer> = buildings.iter().chain(&army).collect();
    for (file, name, x, y) in [
        ("confirm-gem-mine", "Gem Mine", 640.0, 628.0),
        ("confirm-cannon", "Cannon", 640.0, 628.0),
        ("confirm-copter", "Battle Copter", 980.0, 636.0),
        ("confirm-minion", "Beta Minion", 950.0, 623.0),
    ] {
        let frame = open(file);
        for offer in &all {
            let found = upgrades::confirm_builder(&frame, &lettering, offer);
            assert_eq!(
                found.is_some(),
                offer.name == name,
                "{file}: {}",
                offer.name
            );
            if let Some((fx, fy)) = found {
                assert!((fx - x).abs() < 60.0 && (fy - y).abs() < 12.0, "{file}");
            }
        }
    }

    // The clock over the tower, and the button for its free boost.
    let bubbles = known::bubbles(&assets, 720).unwrap();
    let clocks = |file: &str| {
        let frame = read(&data.join("screens/builder").join(format!("{file}.png")));
        let found = bubbles.find(&frame);
        let clocks = found.iter().filter(|b| b.resource == Resource::ClockTower);
        clocks.map(|b| b.at).collect::<Vec<_>>()
    };
    for (file, x, y) in [("village", 753, 430), ("zoomed-out", 672, 430)] {
        let found = clocks(file);
        let near = |at: &(usize, usize)| at.0.abs_diff(x) < 6 && at.1.abs_diff(y) < 6;
        assert!(found.len() == 1 && near(&found[0]), "{file}: {found:?}");
    }
    assert!(clocks("upgrades/clock-tapped").is_empty());
    let (x, y) = builder::free_boost(&open("clock-tapped"), &lettering).unwrap();
    assert!(
        (x - 710.0).abs() < 5.0 && (520.0..610.0).contains(&y),
        "{x} {y}"
    );
    let (x, y) = FREE_BOOST
        .button(&open("boost-window"), &lettering)
        .unwrap();
    assert!(
        (x - 641.0).abs() < 8.0 && (y - 481.0).abs() < 10.0,
        "{x} {y}"
    );
    for file in ["clock-tapped", "confirm-cannon", "village"] {
        let found = FREE_BOOST.button(&open(file), &lettering);
        assert_eq!(found, None, "{file}");
    }
    for file in ["clock", "after-close", "village"] {
        assert_eq!(builder::free_boost(&open(file), &lettering), None, "{file}");
    }
}
