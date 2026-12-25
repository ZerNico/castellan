//! What scripts get to know about buildings, from the game's tables.

use std::collections::HashMap;

use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Facts {
    pub kind: &'static str,
    /// How many tiles it shoots, 0 if it doesn't.
    pub range: f64,
    /// Whom it shoots at. Some can be switched, then it's both.
    pub air: bool,
    pub ground: bool,
}

/// By the names in the tables.
pub type AllFacts = HashMap<String, Facts>;

/// From the rows of the table of buildings. The first level's row has all of it.
pub fn facts(rows: &[HashMap<String, String>]) -> AllFacts {
    let mut all = AllFacts::new();
    for row in rows {
        let text = |key: &str| row.get(key).map_or("", String::as_str);
        let is = |key: &str| text(key).eq_ignore_ascii_case("true");
        let kind = match text("BuildingClass") {
            "Defense" => "defense",
            "Resource" => "resource",
            "Town Hall" | "BB Builder Hall" => "hall",
            "Army" => "army",
            _ => "other",
        };
        let range = text("AttackRange").parse().unwrap_or(0.0) / 100.0;
        let air = is("AirTargets") || is("AltAirTargets");
        let ground = is("GroundTargets") || is("AltGroundTargets");
        // Spell Towers don't say.
        let unknown = !air && !ground && range > 0.0;
        all.entry(text("Name").into()).or_insert(Facts {
            kind,
            range,
            air: air || unknown,
            ground: ground || unknown,
        });
    }
    all
}

/// A building as scripts see it: its name for them, its middle and its size.
pub fn building(name: &str, (x, y): (f64, f64), size: f64, facts: Option<&Facts>) -> Value {
    let unknown = Facts {
        kind: "other",
        range: 0.0,
        air: false,
        ground: false,
    };
    let Facts {
        kind,
        range,
        air,
        ground,
    } = facts.copied().unwrap_or(unknown);
    json!({
        "name": name, "x": x, "y": y, "size": size,
        "kind": kind, "range": range, "air": air, "ground": ground,
    })
}

/// A step of one tile in a direction, given in degrees from the first side of the map.
pub fn step(degrees: f64) -> Value {
    let (y, x) = degrees.to_radians().sin_cos();
    json!({ "x": x, "y": y })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_whom_a_defense_can_hit() {
        let row = |cells: &[(&str, &str)]| {
            let cells = cells.iter();
            cells.map(|(k, v)| (k.to_string(), v.to_string())).collect()
        };
        let rows = [
            row(&[
                ("Name", "X-Bow"),
                ("BuildingClass", "Defense"),
                ("AttackRange", "1400"),
                ("GroundTargets", "TRUE"),
                ("AltAirTargets", "TRUE"),
            ]),
            row(&[("Name", "Gold Mine"), ("BuildingClass", "Resource")]),
        ];
        let all = facts(&rows);
        let bow = all["X-Bow"];
        assert_eq!(
            (bow.kind, bow.range, bow.air, bow.ground),
            ("defense", 14.0, true, true)
        );
        let mine = all["Gold Mine"];
        assert_eq!((mine.kind, mine.range, mine.air), ("resource", 0.0, false));
    }
}
