//! Which units are placed first. The user can put groups and single units in
//! any order. Attack scripts don't use this, they place units themselves.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// What a unit is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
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

/// One entry of the order: a whole group, or a unit that's pulled out of its.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Entry {
    Group(Group),
    Unit(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(transparent)]
pub struct Order(pub Vec<Entry>);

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

impl Default for Order {
    fn default() -> Self {
        let groups = [
            Group::Tanks,
            Group::WallBreakers,
            Group::Sieges,
            Group::Damage,
            Group::Heroes,
            Group::Healers,
        ];
        Self(groups.map(Entry::Group).to_vec())
    }
}

impl Order {
    /// Where a unit comes in the order. Units it doesn't have come last.
    pub fn place(&self, name: Option<&str>, group: Group) -> usize {
        let unit =
            |entry: &Entry| matches!(entry, Entry::Unit(unit) if Some(unit.as_str()) == name);
        let own = self.0.iter().position(unit);
        let its = || self.0.iter().position(|e| *e == Entry::Group(group));
        own.or_else(its).unwrap_or(self.0.len())
    }

    /// Sorts units. Those in the same place stay as they are on the bar.
    pub fn sort<T>(
        &self,
        units: &mut [T],
        groups: &HashMap<String, Group>,
        name: impl Fn(&T) -> Option<&str>,
    ) {
        units.sort_by_key(|unit| {
            let name = name(unit);
            let group = name.and_then(|name| groups.get(name));
            self.place(name, group.copied().unwrap_or(Group::Damage))
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sorted(order: &Order) -> Vec<&'static str> {
        let units = [
            ("Archer", Group::Damage),
            ("Healer", Group::Healers),
            ("Goblin", Group::Damage),
            ("Giant", Group::Tanks),
            ("Archer Queen", Group::Heroes),
            ("Wall Breaker", Group::WallBreakers),
        ];
        let groups = units.map(|(name, group)| (name.to_string(), group)).into();
        let mut names = units.map(|(name, _)| name).to_vec();
        order.sort(&mut names, &groups, |name| Some(name));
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
        assert_eq!(sorted(&Order::default()), expected);
    }

    #[test]
    fn a_unit_can_leave_its_group() {
        let mut order = Order::default();
        order.0.insert(0, Entry::Unit("Goblin".into()));
        assert_eq!(sorted(&order)[..2], ["Goblin", "Giant"]);
        let json = serde_json::to_string(&order).unwrap();
        assert!(json.starts_with(r#"[{"unit":"Goblin"},{"group":"tanks"}"#));
        assert_eq!(serde_json::from_str::<Order>(&json).unwrap(), order);
        // Whoever isn't listed still gets placed.
        let only = Order(vec![Entry::Group(Group::Healers)]);
        assert_eq!(sorted(&only)[0], "Healer");
        assert_eq!(sorted(&only).len(), 6);
    }
}
