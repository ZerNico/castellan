//! Reads the game's decoded tables. Units in there: lengths are 1/100 tile,
//! times ms, speeds 1/100 tile per second, `DPS` is damage per second.

use std::collections::{BTreeSet, HashMap};

use coc_assets::Row;
use coc_assets::tables::rows;

use crate::{Error, Loot};

type Named = HashMap<String, Vec<Row>>;

/// The tables a battle needs. Load it once, then share it between battles.
pub struct GameData {
    tables: HashMap<&'static str, Named>,
    /// Where each building comes in its table.
    places: HashMap<String, usize>,
    globals: HashMap<String, Vec<f32>>,
    pub(crate) rules: Rules,
    pub(crate) cache: crate::stats::Cache,
}

/// The globals that are needed all the time.
pub(crate) struct Rules {
    /// How many targets get compared, and how many more at a penalty in tiles.
    pub targets: usize,
    pub targets_most: usize,
    pub extra_target: f32,
    pub forget_ms: i32,
    pub picked_wall_ms: i32,
    pub heal_stack: Vec<f32>,
}

/// Access to a cell. Missing cells are 0, false or "".
pub(crate) trait Cells {
    fn text(&self, key: &str) -> &str;
    fn num(&self, key: &str) -> f32 {
        self.text(key).parse().unwrap_or(0.0)
    }
    /// A length in tiles.
    fn tiles(&self, key: &str) -> f32 {
        self.num(key) / 100.0
    }
    fn ms(&self, key: &str) -> i32 {
        self.num(key) as i32
    }
    fn flag(&self, key: &str) -> bool {
        self.text(key).eq_ignore_ascii_case("true")
    }
    /// A list like `a;b;`.
    fn list(&self, key: &str) -> Vec<&str> {
        let parts = self.text(key).split(';').map(str::trim);
        parts.filter(|s| !s.is_empty()).collect()
    }
}

impl Cells for Row {
    fn text(&self, key: &str) -> &str {
        self.get(key).map_or("", |v| v.as_str())
    }
}

impl GameData {
    /// Files under `tables/logic/`.
    pub const FILES: [&'static str; 14] = [
        "buildings",
        "characters",
        "heroes",
        "pets",
        "spells",
        "traps",
        "projectiles",
        "weapons",
        "special_abilities",
        "character_items",
        "seasonal_defense_archetypes",
        "seasonal_defense_modules",
        "townhall_levels",
        "globals",
    ];

    /// `read` returns the CSV text of a table by its name.
    pub fn new(mut read: impl FnMut(&str) -> std::io::Result<Vec<u8>>) -> Result<Self, Error> {
        let mut tables = HashMap::new();
        let mut places = HashMap::new();
        for file in Self::FILES {
            let bad = |e: String| Error(format!("table {file}: {e}"));
            let text = read(file).map_err(|e| bad(e.to_string()))?;
            let rows = rows(&text).map_err(|e| bad(e.to_string()))?;
            let mut named = Named::new();
            for row in rows {
                let name = row.text("Name").to_string();
                if file == "buildings" {
                    let next = places.len();
                    places.entry(name.clone()).or_insert(next);
                }
                named.entry(name).or_default().push(row);
            }
            tables.insert(file, named);
        }
        let number = |r: &Row| {
            let key = if r.contains_key("NumberArray") {
                "NumberArray"
            } else {
                "NumberValue"
            };
            r.num(key)
        };
        let globals = tables["globals"].iter();
        let globals = globals
            .map(|(k, v)| (k.clone(), v.iter().map(number).collect()))
            .collect();
        let mut data = Self {
            tables,
            places,
            globals,
            rules: Rules {
                targets: 0,
                targets_most: 0,
                extra_target: 0.0,
                forget_ms: 0,
                picked_wall_ms: 0,
                heal_stack: Vec::new(),
            },
            cache: Default::default(),
        };
        let targets = data.global("TARGET_LIST_SIZE", 3.0) as usize;
        data.rules = Rules {
            targets,
            targets_most: (data.global("MAX_TARGET_LIST_SIZE", 6.0) as usize).max(targets),
            extra_target: data.global("EXTRA_TARGET_PATH_COST_PENALTY", 5.0),
            forget_ms: data.global("FORGET_TARGET_TIME", 6000.0) as i32,
            picked_wall_ms: data.global("SELECTED_WALL_TIME", 4000.0) as i32,
            heal_stack: data
                .global_list("HEAL_STACK_PERCENT")
                .iter()
                .map(|p| p / 100.0)
                .collect(),
        };
        Ok(data)
    }

    /// Reads `<dir>/<table>.csv`.
    pub fn load(dir: &std::path::Path) -> Result<Self, Error> {
        Self::new(|name| std::fs::read(dir.join(format!("{name}.csv"))))
    }

    /// Where a building comes in the game's table.
    pub(crate) fn place(&self, building: &str) -> usize {
        self.places.get(building).copied().unwrap_or(usize::MAX)
    }

    /// Levels count from 1.
    pub(crate) fn row(&self, table: &str, name: &str, level: u32) -> Result<&Row, Error> {
        let rows = self.tables[table].get(name);
        let rows = rows.ok_or_else(|| Error(format!("{table} has no \"{name}\"")))?;
        rows.get((level as usize).wrapping_sub(1)).ok_or_else(|| {
            Error(format!(
                "{name} has levels 1 to {}, not {level}",
                rows.len()
            ))
        })
    }

    /// The highest level a Town Hall allows.
    pub(crate) fn best_level(&self, table: &str, name: &str, town_hall: u32) -> u32 {
        let rows = self.tables[table].get(name).map_or(&[][..], |r| r);
        rows.iter()
            .take_while(|r| r.num("TownHallLevel") <= town_hall as f32)
            .count()
            .max(1) as u32
    }

    pub(crate) fn has(&self, table: &str, name: &str) -> bool {
        self.tables[table].contains_key(name)
    }

    pub(crate) fn global(&self, name: &str, default: f32) -> f32 {
        self.globals
            .get(name)
            .and_then(|v| v.first())
            .copied()
            .unwrap_or(default)
    }

    pub(crate) fn global_list(&self, name: &str) -> &[f32] {
        self.globals.get(name).map_or(&[], |v| v)
    }

    /// Names in a table, sorted.
    pub fn names(&self, table: &str) -> Vec<&str> {
        let mut names: Vec<&str> = self.tables[table].keys().map(String::as_str).collect();
        names.sort_unstable();
        names
    }

    /// What a hero wears at first.
    pub fn default_items(&self, hero: &str) -> Vec<&str> {
        let rows = self.tables["heroes"].get(hero);
        rows.map_or(Vec::new(), |rows| rows[0].list("DefaultItems"))
    }

    pub fn is_siege(&self, name: &str) -> bool {
        let rows = self.tables["characters"].get(name);
        rows.is_some_and(|rows| rows[0].text("ProductionBuilding").contains("Workshop"))
    }

    /// How many levels something has.
    pub fn levels(&self, table: &str, name: &str) -> u32 {
        self.tables[table]
            .get(name)
            .map_or(0, |rows| rows.len() as u32)
    }
}

impl GameData {
    /// What the difference in Town Hall levels makes of all loot.
    pub(crate) fn loot_factor(&self, defender: u32, attacker: u32) -> f32 {
        // The list starts four levels above the attacker and ends four below.
        let steps = self.global_list("LOOT_MULTIPLIER_BY_TH_DIFF");
        let at = (4 + attacker as i32 - defender as i32).clamp(0, steps.len().max(1) as i32 - 1);
        steps.get(at as usize).copied().unwrap_or(100.0) / 100.0
    }

    pub(crate) fn stealable(
        &self,
        stored: Loot,
        collectors: Loot,
        defender: u32,
        attacker: u32,
    ) -> Result<Loot, Error> {
        let row = self.row("townhall_levels", &defender.to_string(), 1)?;
        let factor = self.loot_factor(defender, attacker);
        let half = self.global("RESOURCE_PRODUCTION_LOOT_PERCENTAGE", 50.0) / 100.0;
        let dark = self.global("RESOURCE_PRODUCTION_LOOT_PERCENTAGE_DARK_ELIXIR", 75.0) / 100.0;
        let take = |have: f32, kind: &str| {
            let share = row.num(&format!("{kind}StorageLootPercentage")) / 100.0;
            (have * share).min(row.num(&format!("{kind}StorageLootCap")))
        };
        Ok(Loot {
            gold: ((take(stored.gold, "Resource") + collectors.gold * half) * factor).floor(),
            elixir: ((take(stored.elixir, "Resource") + collectors.elixir * half) * factor).floor(),
            dark: ((take(stored.dark, "DarkElixir") + collectors.dark * dark) * factor).floor(),
        })
    }
}

/// Parts of column names that only matter for looks, prices or menus.
const LOOKS: [&str; 34] = [
    "Effect",
    "SWF",
    "Export",
    "Icon",
    "Picture",
    "TID",
    "Animation",
    "Preview",
    "StatBar",
    "Skin",
    "InfoScreen",
    "BuildTime",
    "BuildResource",
    "BuildCost",
    "Upgrade",
    "Training",
    "Strength",
    "ClipName",
    "Celebrate",
    "Sleep",
    "Banner",
    "HeroFlag",
    "ColorMul",
    "Mul",
    "RedAdd",
    "GreenAdd",
    "BlueAdd",
    "Highlight",
    "TownHallLevel",
    "Tomb",
    "Offset",
    "Diamond",
    "Blacksmith",
    "OverrideInfo",
];

/// Columns that are known and either don't matter in an attack or are used
/// through something else.
const HARMLESS: &str = "Name GlobalID Level VisualLevel TroopLevel BuildingLevel ProductionBuilding \
 LaboratoryLevel BarrackLevel SpellForgeLevel Deprecated DisableProduction DisableDonate \
 EnabledByCalendar EnabledBySuperLicence UnlockByTH VillageType UnitsInCamp DeathShowTimeMS Gender \
 CapitalHallLevel Icon RegenTime BoostCost FreeBoost StartingHomeCount Locked DestructionXP BaseGfx \
 UnitProduction ProducesUnitsOfType UpgradesUnitType HousingSpaceAlt HousingSpaceSiege HintPriority \
 ProducesResource ResourcePer100Hours ResourceIconLimit AmmoResource AmmoCost AmmoCount AnimateTurret \
 DefenderCharacter DefenderCount DefenderZ AltDefenderZ GearUpBuilding GearUpLevelRequirement \
 GearUpResource GearUpCost GearUpTime ForgesSpells ForgesMiniSpells HeroTavern Blacksmith IsHeroBarrack \
 HeroType MergeRequirement AreEdgesUnpassableByVillagers WallCornerPieces UseCustomCornerPiecesInEnds \
 UseCustomCornerPiecesInTurns UseCustomCornerPiecesInTJunctions AmountCanBeUpgraded ShopBuildingClass \
 RandomHitPosition IsSecondaryTroop JumpHeightPercent JumpHeightPercentage SmoothJump Scale GrowthScale \
 MovementOffsetAmount MovementOffsetSpeed ScaleByTH ItemSlotCount MigrationGearLevel DefaultItems \
 RequiredHeroTavernLevel RequiredBlacksmithLevel RequiredCharacterLevel LevelGrantedByTavernLevel Rarity \
 Claimable AllowedCharacters TargetInfoString RandomRadius RandomRadiusAffectsOnlyGfx HideImmunityVFX \
 MiniLevels ActionFrame AnimationActionFrame DirectionCount Visible FadeTimeMS EnabledBy IsPlaceholder \
 InfoTID AbilitySummonTroop OnlyShowRageBoost MaxStoredWarGold MaxStoredWarElixir MaxStoredWarDarkElixir \
 MaxStoredCommonOre MaxStoredRareOre MaxStoredEpicOre MaxStoredSourElixir PercentageStoredGold \
 PercentageStoredElixir PercentageStoredDarkElixir SnapToGrid SpellsBoostedByParent Priority \
 AvoidNoiseInAttackPositionSelection FriendlyGroupWeight AvoidNoise PatrolRadius NoClipping \
 AlertRadius ForceRetaliation MaxSearchRadiusForDefender LeashLength SpawnDelay DefenseBonus \
 SpawnWhenDamagedEffect CustomDefenderIcon AimRotateStep PrepareSpeed ActivateFromGameSystem \
 DefensiveTroop HousesGuardians DefaultProjectileVariant AbilityExtraPowerMaxLevel ArmySlotType \
 SummonPattern SpawnPattern SecondaryTroopPattern CantBeEjected AttackEffectShared TurnSpeed NeedsAim \
 HasAltMode DisableDefaultEquipment TargetGroupsRange TargetGroupsMinWeight ScaleDeployEffects \
 InheritSpecialAbilities CopySpawnnedTroopLevelFromAvatar CopyOwnerUpgradeLevel PreferredTargetNoTargeting";

/// Columns of `row` that say something the simulator doesn't know about.
pub(crate) fn unknown(row: &Row, known: &str) -> BTreeSet<String> {
    let blank = |v: &str| matches!(v, "" | "0" | "-1") || v.eq_ignore_ascii_case("false");
    let listed = |k: &str| {
        let has = |s: &str| s.split_whitespace().any(|w| w == k);
        has(known) || has(HARMLESS) || LOOKS.iter().any(|part| k.contains(part))
    };
    let cells = row.iter().filter(|(k, v)| !blank(v) && !listed(k));
    cells.map(|(k, _)| k.clone()).collect()
}
