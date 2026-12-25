//! Buildings' menus, windows, signs and storages on real screens. Skipped without `data/`.

mod common;

use coc_game::Frame;
use coc_vision::Lettering;
use coc_vision::screens::windows::{
    APPRENTICE, LAB_ASSISTANT, ORE_FULL, REQUEST, SPEED_UP, STORAGE_FULL, TREASURY, Window,
    request_says,
};
use coc_vision::screens::{battle, menu};
use coc_vision::text::signs;

/// `None` without `data/`.
fn font(file: &str) -> Option<Lettering> {
    let font = std::fs::read(common::root().join("data/assets/font").join(file)).ok()?;
    Lettering::new(font).ok()
}

/// All pictures of a folder by their names, if it's there.
fn pictures(folder: &str) -> Vec<(String, Frame)> {
    let folder = common::root().join("data/screens").join(folder);
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let mut all: Vec<_> = files
        .filter_map(|file| {
            let name = file.path().file_stem()?.to_str()?.to_string();
            Some((name, common::read(&file.path())))
        })
        .collect();
    all.sort_by(|a, b| a.0.cmp(&b.0));
    all
}

#[test]
fn reads_what_a_request_says() {
    let Some(signs) = font("CCBackBeat-Light.ttf") else {
        return;
    };
    let (old, new) = (
        "irgendwie irgendwo irgendwas",
        "Any troops, please! 50% & more",
    );
    for (name, frame) in pictures("request") {
        // While it's typed the keyboard moves the field away.
        let says = [old, new].map(|text| request_says(&frame, &signs, text));
        assert_eq!(says, [name == "old", name == "typed"], "{name}");
    }
}

#[test]
fn only_the_right_window_has_a_button() {
    let Some(lettering) = font("Supercell-Magic.ttf") else {
        return;
    };
    let windows: [(&str, &Window, (f64, f64)); 7] = [
        ("treasury", &TREASURY, (651.0, 523.0)),
        ("request", &REQUEST, (783.0, 498.0)),
        ("lab-assistant", &LAB_ASSISTANT, (1078.0, 297.0)),
        ("apprentice", &APPRENTICE, (1078.0, 297.0)),
        ("speed-up", &SPEED_UP, (674.0, 569.0)),
        ("storage-full", &STORAGE_FULL, (640.0, 537.0)),
        ("ore-full", &ORE_FULL, (498.0, 462.0)),
    ];
    let mut all = pictures("menus");
    all.extend(pictures("home"));
    for (name, _, _) in windows {
        assert!(all.iter().any(|(picture, _)| picture == name), "no {name}");
    }
    for (picture, frame) in all {
        for (name, window, (x, y)) in windows {
            let found = window.button(&frame, &lettering);
            assert_eq!(found.is_some(), picture == name, "{name} on {picture}");
            if let Some((a, b)) = found {
                assert!(
                    (a - x).abs() < 15.0 && (b - y).abs() < 15.0,
                    "{name} {a} {b}"
                );
            }
        }
    }
}

#[test]
fn knows_whats_selected_and_its_buttons() {
    let Some(lettering) = font("Supercell-Magic.ttf") else {
        return;
    };
    let buildings = [
        ("castle", "Clan Castle", "Request"),
        ("helpers", "Helper Hut", "Apprentice"),
        ("laboratory", "Laboratory", "Research"),
        ("blacksmith", "Blacksmith", "Equipment"),
    ];
    for (picture, frame) in pictures("menus") {
        for (own, name, button) in buildings {
            let own = picture == own;
            assert_eq!(
                menu::is_selected(&frame, &lettering, name),
                own,
                "{name} on {picture}"
            );
            if own {
                assert!(
                    menu::button(&frame, &lettering, button).is_some(),
                    "{button}"
                );
            }
        }
    }
}

#[test]
fn helpers_sleep_after_work() {
    let Some(signs) = font("CCBackBeat-Light.ttf") else {
        return;
    };
    for (folder, asleep) in [("helpers", true), ("menus", false)] {
        for (picture, frame) in pictures(folder) {
            assert_eq!(menu::is_asleep(&frame, &signs), asleep, "{picture}");
        }
    }
}

#[test]
fn reads_signs() {
    let Some(lettering) = font("CCBackBeat-Light.ttf") else {
        return;
    };
    for (picture, frame) in pictures("menus") {
        let shown = |text| signs::shown(&frame, &lettering, text);
        if ["helpers", "laboratory"].contains(&&*picture) {
            assert!(shown("Request") && !shown("Boost"), "{picture}");
        }
        if ["treasury", "castle", "equipment"].contains(&&*picture) {
            assert!(!shown("Request"), "{picture}");
        }
    }
}

#[test]
fn reads_how_full_storages_are() {
    for (gold, frame) in pictures("stored") {
        let fills = battle::fills(&frame);
        let gold = gold.parse::<f64>().unwrap() / 250_000.0;
        assert!((fills[0] - gold).abs() < 0.02, "{gold} {fills:?}");
        assert!(fills[1] > 0.98 && fills.len() == 2, "{fills:?}");
    }
}
