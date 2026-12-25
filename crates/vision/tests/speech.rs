//! Someone from the game explains something on real screens. Skipped without `data/`.

mod common;

use coc_vision::screens::speech::answer;

#[test]
fn only_an_introduction_wants_an_answer() {
    let screens = common::root().join("data/screens");
    let Ok(folders) = std::fs::read_dir(&screens) else {
        return;
    };
    let folders = folders.flatten().map(|folder| folder.path());
    // Those are pictures of something else.
    let folders = folders.filter(|folder| !folder.ends_with("play"));
    let files = folders.filter_map(|folder| std::fs::read_dir(folder).ok());
    let mut found = Vec::new();
    for file in files.flatten().flatten().map(|file| file.path()) {
        if file.extension().is_none_or(|kind| kind != "png") {
            continue;
        }
        if let Some((x, y)) = answer(&common::read(&file)) {
            let name = file.file_stem().unwrap().to_string_lossy();
            found.push((name.into_owned(), (x as u32 / 20, y as u32 / 20)));
        }
    }
    // The pictures of whole introductions have more of them.
    found.retain(|(name, _): &(String, _)| !name.starts_with("rk"));
    found.sort();
    // With a button, and with nothing but the bubble.
    let expected = [
        ("18-villager", (23, 20)),
        ("19-daily-reward", (23, 20)),
        ("22-settings-villager", (36, 26)),
        ("claim-rewards", (23, 22)),
    ];
    assert_eq!(found, expected.map(|(name, at)| (name.to_string(), at)));
}
