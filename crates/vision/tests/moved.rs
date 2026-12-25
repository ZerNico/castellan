//! Windows are also found where an update of the game moved them, and nothing else is.

mod common;

use coc_game::Frame;
use coc_vision::scene::around;
use coc_vision::screens::raid::{self, Ready};
use coc_vision::screens::windows::{
    APPRENTICE, CONFIRM_ATTACK, DELETE_RECIPE, FREE_BOOST, JOIN_TOURNAMENT, LAB_ASSISTANT,
    NEW_RAID, ORE_FULL, REQUEST, SPEED_UP, START_RAID, STORAGE_FULL, TREASURY, UPGRADE_WALLS,
    Window,
};
use coc_vision::screens::{battle, capital, shop};
use coc_vision::{Lettering, Scene};

type Place = (f64, f64);
type Finder = Box<dyn Fn(&Frame, &Lettering) -> Option<Place> + Sync>;

fn all() -> Vec<(&'static str, Finder)> {
    let windows: [(&str, &'static Window); 14] = [
        ("treasury", &TREASURY),
        ("request", &REQUEST),
        ("delete recipe", &DELETE_RECIPE),
        ("confirm attack", &CONFIRM_ATTACK),
        ("start raid", &START_RAID),
        ("new raid", &NEW_RAID),
        ("tournament", &JOIN_TOURNAMENT),
        ("lab assistant", &LAB_ASSISTANT),
        ("apprentice", &APPRENTICE),
        ("speed up", &SPEED_UP),
        ("storage full", &STORAGE_FULL),
        ("ore full", &ORE_FULL),
        ("free boost", &FREE_BOOST),
        ("upgrade walls", &UPGRADE_WALLS),
    ];
    let windows = windows.map(|(name, window)| -> (&str, Finder) {
        (name, Box::new(|frame, font| window.button(frame, font)))
    });
    let mut all = Vec::from(windows);
    all.push(("raid", Box::new(|f, l| Some(raid::state(f, l)?.1))));
    all.push(("raid attack", Box::new(raid::attack)));
    all.push((
        "raid ready",
        Box::new(|f, l| match raid::ready(f, l)? {
            Ready::Attack(at) | Ready::Edit(at) => Some(at),
        }),
    ));
    all.push(("raid army", Box::new(|f, l| Some(raid::change(f, l)?.save))));
    all.push(("raid done", Box::new(|f, l| Some(raid::done(f, l)?.1))));
    all.push(("contribute", Box::new(capital::contribute)));
    all.push(("shop", Box::new(shop::free)));
    all
}

/// Everything on the screen, further right and down.
fn moved(frame: &Frame, (right, down): (i32, i32)) -> Frame {
    let (w, h) = (frame.width as i32, frame.height as i32);
    let from = |x: i32, y: i32| ((x - right).clamp(0, w - 1), (y - down).clamp(0, h - 1));
    let pixels = (0..h).flat_map(|y| (0..w).map(move |x| (x, y)));
    let pixels = pixels.flat_map(|(x, y)| {
        let (x, y) = from(x, y);
        frame.pixel(x as usize, y as usize)
    });
    Frame::new(frame.width, frame.height, pixels.collect())
}

#[test]
fn finds_what_an_update_moved() {
    let root = common::root().join("data");
    let Ok(font) = std::fs::read(root.join("assets/font/Supercell-Magic.ttf")) else {
        eprintln!("skipped: no font");
        return;
    };
    let font = Lettering::new(font).unwrap();
    let folders = ["menus", "home", "capital"].map(|name| root.join("screens").join(name));
    let files = folders
        .iter()
        .filter_map(|folder| std::fs::read_dir(folder).ok());
    let files = files.flatten().map(|file| file.unwrap().path());
    let mut files: Vec<_> = files
        .filter(|p| p.extension().is_some_and(|e| e == "png"))
        .collect();
    files.sort();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let wrong = std::sync::Mutex::new(Vec::new());
    let counts = std::sync::Mutex::new((0, 0, 0.0_f64, 0));
    std::thread::scope(|scope| {
        for _ in 0..6 {
            scope.spawn(|| {
                let finders = all();
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(file) = files.get(i) else { break };
                    let name = file.file_stem().unwrap().to_string_lossy().into_owned();
                    let frame = common::read(file);
                    let by = (7, if i.is_multiple_of(2) { 22 } else { -22 });
                    let other = moved(&frame, by);
                    for (n, (finder, find)) in finders.iter().enumerate() {
                        let usual = find(&frame, &font);
                        // Looking for what isn't there takes longest, so only some of it.
                        if usual.is_none() && !(i + n).is_multiple_of(12) {
                            continue;
                        }
                        let start = std::time::Instant::now();
                        let found = around(&other, |frame| find(frame, &font)).map(|f| f.0);
                        let took = start.elapsed().as_secs_f64();
                        let mut counts = counts.lock().unwrap();
                        counts.0 += u32::from(usual.is_some());
                        counts.1 += u32::from(find(&other, &font).is_some());
                        counts.2 = counts.2.max(took);
                        let right = match (usual, found) {
                            (Some(a), Some(b)) => {
                                (a.0 + f64::from(by.0) - b.0).abs() < 8.0
                                    && (a.1 + f64::from(by.1) - b.1).abs() < 8.0
                            }
                            (None, None) => true,
                            _ => false,
                        };
                        if right && usual.is_some() {
                            counts.3 += 1;
                        }
                        if !right {
                            wrong
                                .lock()
                                .unwrap()
                                .push(format!("{name} {finder}: {usual:?} {found:?}"));
                        }
                    }
                }
            });
        }
    });
    println!(
        "{} pictures, (there, found without looking around, longest s, found): {:?}",
        files.len(),
        counts.lock().unwrap()
    );
    let wrong = wrong.into_inner().unwrap();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn reads_numbers_an_update_moved() {
    let root = common::root().join("data");
    let Ok(font) = std::fs::read(root.join("assets/font/Supercell-Magic.ttf")) else {
        eprintln!("skipped: no font");
        return;
    };
    let font = Lettering::new(font).unwrap();
    let open = |name: &str| common::read(&root.join(format!("screens/battle/{name}.png")));
    let outcome = |frame: &Frame| battle::outcome(&Scene::new(frame, &font));
    let loot = |frame: &Frame| battle::loot(&Scene::new(frame, &font));
    for by in [(0, 25), (9, -20)] {
        let result = open("result-pairs");
        let found = around(&moved(&result, by), outcome).map(|found| found.0);
        assert!(
            found.is_some() && found == outcome(&result),
            "{by:?} {found:?}"
        );
        let base = open("pairs");
        let found = around(&moved(&base, by), loot).map(|found| found.0);
        assert!(found.is_some() && found == loot(&base), "{by:?} {found:?}");
    }
}

#[test]
fn a_window_is_found_if_its_parts_move_apart() {
    let (font, screens) = (
        common::root().join("data/assets/font"),
        common::root().join("data"),
    );
    let Ok(font) = std::fs::read(font.join("Supercell-Magic.ttf")) else {
        return;
    };
    let font = Lettering::new(font).unwrap();
    let windows = [
        ("menus/treasury", &TREASURY),
        ("menus/request", &REQUEST),
        ("menus/lab-assistant", &LAB_ASSISTANT),
        ("home/storage-full", &STORAGE_FULL),
        ("home/ore-full", &ORE_FULL),
    ];
    for (file, window) in windows {
        let frame = common::read(&screens.join(format!("screens/{file}.png")));
        let usual = window.button(&frame, &font).unwrap();
        // The upper part goes up and the lower one down, as if the window was higher now.
        let half = frame.height / 3 * frame.width * 3;
        let (up, down) = (moved(&frame, (0, -30)), moved(&frame, (0, 50)));
        let pixels = [&up.pixels[..half], &down.pixels[half..]].concat();
        let apart = Frame::new(frame.width, frame.height, pixels);
        assert_eq!(window.button(&apart, &font), None, "{file}");
        let (x, y) = window
            .search(&apart, &font)
            .unwrap_or_else(|| panic!("{file}"));
        let off = (x - usual.0, y - usual.1 - 50.0);
        assert!(off.0.abs() < 4.0 && off.1.abs() < 4.0, "{file} {off:?}");
        // And it isn't found on any other one.
        for (_, other) in windows.iter().filter(|(name, _)| *name != file) {
            assert_eq!(other.search(&frame, &font), None, "{file}");
        }
    }
}
