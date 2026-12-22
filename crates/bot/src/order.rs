//! Which units are placed first: what the user wants, and then by what they're
//! for. Attack scripts don't use this, they place units themselves.

use std::collections::HashMap;

/// What a unit is for, in the order they're placed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    /// Take a lot of damage and do little.
    Tanks,
    WallBreakers,
    Sieges,
    /// Everyone else.
    Damage,
    Heroes,
    /// Heal others.
    Healers,
}

/// Tanks have many hitpoints for the damage they do and the space they need.
const TANK: (f64, f64) = (20.0, 80.0);

/// A troop's first level in the game's tables.
pub struct Troop<'a> {
    pub hitpoints: f64,
    pub damage: f64,
    pub space: f64,
    /// The kind of building it prefers.
    pub target: &'a str,
}

impl Group {
    pub fn of_troop(troop: &Troop) -> Self {
        if troop.damage < 0.0 {
            Self::Healers
        } else if troop.target == "Wall" {
            Self::WallBreakers
        } else if troop.hitpoints >= TANK.0 * troop.damage
            && troop.hitpoints >= TANK.1 * troop.space
        {
            Self::Tanks
        } else {
            Self::Damage
        }
    }
}

/// Sorts units: those the user wants `first`, in that order, and then by their
/// groups. Those in the same place stay as they are on the bar.
pub fn sort<T>(
    units: &mut [T],
    first: &[String],
    groups: &HashMap<String, Group>,
    name: impl Fn(&T) -> Option<&str>,
) {
    units.sort_by_key(|unit| {
        let name = name(unit);
        let own = first.iter().position(|unit| Some(unit.as_str()) == name);
        let group = name.and_then(|name| groups.get(name)).copied();
        (own.unwrap_or(first.len()), group.unwrap_or(Group::Damage))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sorted(first: &[&str]) -> Vec<&'static str> {
        let units = [
            ("Archer", Group::Damage),
            ("Healer", Group::Healers),
            ("Goblin", Group::Damage),
            ("Giant", Group::Tanks),
            ("Archer Queen", Group::Heroes),
            ("Wall Breaker", Group::WallBreakers),
        ];
        let groups = units.map(|(name, group)| (name.to_string(), group)).into();
        let first: Vec<String> = first.iter().map(|name| name.to_string()).collect();
        let mut names = units.map(|(name, _)| name).to_vec();
        sort(&mut names, &first, &groups, |name| Some(name));
        names
    }

    #[test]
    fn tanks_go_first_and_healers_last() {
        let expected = [
            "Giant",
            "Wall Breaker",
            "Archer",
            "Goblin",
            "Archer Queen",
            "Healer",
        ];
        assert_eq!(sorted(&[]), expected);
    }

    #[test]
    fn the_users_come_before_all_others() {
        let names = sorted(&["Healer", "Dragon", "Goblin"]);
        assert_eq!(names[..3], ["Healer", "Goblin", "Giant"]);
        assert_eq!(names.len(), 6);
    }
}
