//! Follows heroes by the level above them when the model sees nothing. Skipped without `data/`.

#[path = "../../vision/tests/common/mod.rs"]
mod common;

use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

use coc_bot::attack::follow::Follow;
use coc_game::Grid;
use coc_vision::Lettering;
use coc_vision::models::fighters::{Fighter, Finds, Kind, Shown};

/// Finds nothing, like in Rage.
struct Blind(Vec<Kind>);

impl Finds for Blind {
    fn kinds(&self) -> &[Kind] {
        &self.0
    }

    fn find(&mut self, _: Shown<'_>, _: f64, _: f32) -> ort::Result<Vec<Fighter>> {
        Ok(Vec::new())
    }
}

#[test]
fn heroes_are_below_their_levels() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let picture = |name: &str| root.join("units/real").join(name);
    if !picture("1798034745-0300.png").exists() {
        return;
    }
    let before = common::read(&picture("1798034745-before.png"));
    let now = common::read(&picture("1798034745-0300.png"));
    let font = std::fs::read(root.join("assets/font/CCBackBeat-Light.ttf"));
    let signs = Lettering::new(font.unwrap()).unwrap();
    let grid = Grid {
        x: 639.986,
        y: 366.7,
        tile: 30.722,
    };
    // Their bodies on screen, and how far those are above the ground.
    let heroes = [
        ("Barbarian King", 71, (471.0, 372.0), 0.596),
        ("Archer Queen", 70, (600.0, 196.0), 0.496),
    ];
    let kinds = heroes.map(|(name, _, _, lift)| Kind {
        name: name.into(),
        lift,
    });
    let mut follow = Follow::new(grid, &before, &kinds, HashMap::new());
    let ground = heroes.map(|(_, _, (x, y), lift)| grid.tile(x, y + lift * grid.tile));
    for ((name, ..), (a, b)) in heroes.iter().zip(ground) {
        // Farther than they walk by then, like in Rage.
        follow.placed(name, (a + 3.0, b - 2.0), Duration::ZERO);
    }
    let levels = heroes.map(|(name, level, ..)| (name.to_string(), level));
    let at = Duration::from_millis(1500);
    follow.find_tags(&signs, &now, &levels.into(), at);
    let field = follow.look(&mut Blind(kinds.to_vec()), &now, at).unwrap();
    for ((name, ..), (a, b)) in heroes.iter().zip(ground) {
        let unit = field.units.iter().find(|u| u.name == *name).unwrap();
        let off = (unit.place.0 - a).hypot(unit.place.1 - b);
        assert!(off < 0.4, "{name} is {off} tiles off");
    }
}
