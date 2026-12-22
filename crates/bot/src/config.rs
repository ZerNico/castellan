//! What the user can choose. Everything has a default, and a file only needs
//! what's different.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::order::Order;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub farming: Farming,
    pub collect: Collect,
    pub upgrades: Upgrades,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Farming {
    /// The least gold and elixir together to attack for.
    pub least_loot: u32,
    /// Which units go first.
    pub order: Order,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Collect {
    pub on: bool,
}

/// Spends what can't be taken back, so all of it is off until the user wants it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Upgrades {
    pub buildings: Choice,
    /// Whether buildings that aren't there yet are placed, too. The game picks
    /// the place. Walls are left to the player.
    pub new_buildings: bool,
    /// Whether the Town Hall may be upgraded, which makes stronger bases come up.
    pub town_hall: bool,
    /// Troops, spells and sieges.
    pub research: Choice,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Choice {
    pub on: bool,
    /// Go first, in this order. The rest follows as the game lists it, which
    /// starts with what it suggests.
    pub first: Vec<String>,
    /// Are never upgraded.
    pub never: Vec<String>,
}

impl Default for Farming {
    fn default() -> Self {
        Self {
            least_loot: 6000,
            order: Order::default(),
        }
    }
}

impl Default for Collect {
    fn default() -> Self {
        Self { on: true }
    }
}

impl Default for Upgrades {
    fn default() -> Self {
        Self {
            buildings: Choice::default(),
            new_buildings: true,
            town_hall: false,
            research: Choice::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_only_needs_whats_different() {
        let some = r#"{"upgrades": {"research": {"on": true}}, "farming": {"order": [{"unit": "Golem"}]}}"#;
        let config: Config = serde_json::from_str(some).unwrap();
        assert!(config.upgrades.research.on && config.collect.on);
        assert!(!config.upgrades.buildings.on && !config.upgrades.town_hall);
        assert_eq!(config.farming.least_loot, 6000);
        assert_eq!(config.farming.order.0.len(), 1);
        // A typo shouldn't be ignored.
        assert!(serde_json::from_str::<Config>(r#"{"upgrade": {}}"#).is_err());
    }
}
