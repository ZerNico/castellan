//! Every constant the game's tables don't give. All are guesses or community
//! numbers, see docs/battle.md. Calibrate against recordings here.

/// Fixed time step. Many table times are multiples of 64 ms.
pub const TICK_MS: i32 = 64;
/// Buildable tiles per side, and the border around them where troops can walk.
pub const MAP: f32 = 44.0;
pub const BORDER: f32 = 3.0;

/// What entering a wall tile costs a path, where walking a tile costs 100: a
/// base (`WALL_COST_BASE` has it too), up to this much noise per wall, and a
/// part that shrinks with the wall's health. In the one recording with a broken
/// wall, troops went around for 15.3 tiles more, and through it from 16 on.
pub const WALL_BASE: f32 = 1000.0;
pub const WALL_NOISE: f32 = 50.0;
pub const WALL_HEALTH: f32 = 700.0;
/// The same for walls that someone picked in the last `SELECTED_WALL_TIME` ms,
/// so troops gather at one wall.
pub const WALL_HEALTH_PICKED: f32 = 550.0;
/// Walls cost this share of 256 of the above. `WallMovementCost` overrides it.
pub const WALL_WEIGHT: f32 = 256.0;
/// For units that jump over walls, and for everyone in a jump spell.
pub const JUMP_WEIGHT: f32 = 16.0;
/// Whether troops slip through between walls that only touch at a corner.
pub const DIAGONAL_GAPS: bool = true;
/// Choosing a target, every wall on the way there counts like this many tiles,
/// whatever its level, and less the more it's damaged. Giants walk 17 tiles to
/// get through one wall instead of two, but break one when an open tower is 13
/// tiles further. One recording speaks for 19, see docs/battle.md.
pub const TARGET_WALL_TILES: f32 = 12.0;
/// Up to so many tiles of chance when troops compare spots around a building.
/// Recorded Giants of one group stand 0.3 to 1.5 tiles apart.
pub const SPOT_CHANCE: f32 = 0.25;
/// The same for flying troops, for their first building too. Recorded Electro
/// Dragons often fly a tile further than they'd have to.
pub const AIR_SPOT_CHANCE: f32 = 6.0;
/// Flying troops with less range than this hit from above a building's middle,
/// this close to it.
pub const ABOVE: f32 = 0.5;
/// Troops wait this long before they choose again after losing a target.
pub const THINK_MS: [i32; 2] = [200, 999];

/// Attack intervals end with a cooldown. Without `CoolDownOverride` the part
/// before the hit is this long, or shorter if the interval is.
pub const WINDUP_MS: i32 = 1500;
pub const HEAL_WINDUP_MS: i32 = 200;
/// Defenses shoot this much further than their range. Without it recorded troops
/// die 0.7 s earlier than simulated ones.
pub const EXTRA_RANGE: f32 = 0.5;

/// A deployed troop stands still this long, unless `SpawnIdle` says otherwise.
/// Recorded Barbarians walk right away.
pub const DEPLOY_IDLE_MS: i32 = 0;
/// Several troops put down at once spread by up to this many tiles.
pub const DEPLOY_JITTER: f32 = 0.3;

/// Attackers without a preferred target notice defending units this close.
pub const ALERT_RADIUS: f32 = 7.0;
/// The Clan Castle opens for attackers this close.
pub const CASTLE_RADIUS: f32 = 13.0;
/// How often units look for enemy units or a better target to heal.
pub const SCAN_MS: i32 = 320;

/// Healers ignore groups of ground troops up to this much housing.
pub const HEAL_MIN_HOUSING: f32 = 2.0;

/// The frame rate that `ActionFrame` of traps counts in.
pub const TRAP_FPS: f32 = 24.0;
/// What a Spring Trap does to troops over its capacity: stun time.
pub const SPRING_STUN_MS: i32 = 1500;

/// Tiles per second for one unit of a spell's `SpeedBoost`.
pub const SPELL_SPEED_UNIT: f32 = 0.125;
/// Pulses until poison that "increases slowly" does its full damage.
pub const POISON_RAMP: f32 = 10.0;
/// Earthquakes that destroy any wall. Each does more than the one before.
pub const QUAKES_PER_WALL: u32 = 4;

/// Bounces and chains lose nothing unless the tables say so. A chain with
/// factor 1 keeps this share per jump.
pub const CHAIN_KEEP: f32 = 0.8;
/// Speed of being pushed by the Air Sweeper, tiles per second.
pub const PUSH_SPEED: f32 = 4.0;

/// How full collectors are when only the total loot is known. On recorded
/// bases that nobody plays anymore the total is exactly full collectors.
pub const COLLECTOR_FILL: f32 = 1.0;
/// The Town Hall's share of the storages' dark elixir.
pub const TOWN_HALL_DARK_SHARE: f32 = 0.2;

/// Builder Base: how far the troops of a Guard Post stand from it, and how close
/// attackers have to be for them.
pub const GUARD_SPREAD: f32 = 1.5;
pub const GUARD_RADIUS: f32 = 10.0;
/// A hero's ability charges in this share of the 14 s the tables say. 27 charges in 19
/// recordings took 13.4 s each.
pub const CHARGE_SHARE: f32 = 0.96;
/// How far Zappies land from O.T.T.O's Outpost.
pub const OUTPOST_SPREAD: f32 = 2.0;
/// From landing until a Night Witch begins to call her first bats, in recordings.
pub const FIRST_SUMMON_MS: i32 = 600;
