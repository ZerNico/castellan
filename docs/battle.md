# Battle simulator

`crates/battle` plays attacks on a home village offline, and in the [Builder Base](#builder-base). It takes a base, an army and a plan, and says what gets destroyed, how many stars and how much loot that gives, how long it takes and who survives. The same input and seed always give the same battle.

    cargo run --release -p coc-battle -- example data/testset/truth/scout_013.json attack.json
    cargo run --release -p coc-battle -- run attack.json          # writes data/sim/battle.js
    cargo run --release -p coc-battle -- bench attack.json        # attacks per second on one core
    cargo run --release -p coc-battle -- list characters          # names and levels
    cargo run --release -p coc-battle -- compare data/sim/attack-*   # recorded attacks, see Calibration
    cargo run --release -p coc-battle -- probes data/loop/battle-*   # single troops one by one, the same

`crates/battle/viewer.html` plays the recording, or any file made with `--replay`.

## Library

    let data = GameData::load(Path::new("data/assets/tables/logic"))?;
    let outcome = Battle::run(&data, &base, &army, &plan, seed)?;

A script that reacts during the battle steps by itself:

    let mut battle = Battle::new(&data, &base, &army, seed)?;
    while !battle.over() {
        if battle.is_destroyed(3) { battle.act(&Action::Ability { unit: "Archer Queen".into() })?; }
        battle.step();
    }

`state`, `percent`, `stars`, `loot`, `hero_health`, `is_destroyed` and `time` say how it's going. Only `GameData::load` reads files. `GameData::new` takes the tables as text.

A scenario file has `base`, `army` and `plan`. Names are the ones of the tables, tiles go from 0 to 43, troops can also stand up to 3 tiles outside:

    { "base": { "buildings": [{ "type": "Cannon", "level": 3, "x": 20, "y": 18 }], "loot": { "gold": 50000 } },
      "army": { "troops": [{ "name": "Giant", "level": 2, "count": 5 }], "spells": [], "heroes": [] },
      "plan": [{ "at": 0, "do": "deploy", "unit": "Giant", "x": 14, "y": 19, "count": 5 },
               { "at": 9000, "do": "spell", "spell": "Rage", "x": 20, "y": 19 },
               { "at": 20000, "do": "ability", "unit": "Barbarian King" }] }

Walls, traps and buildings are all in `buildings`. `alt` is the second mode of a defense, or air for a Skeleton Trap. `mode` says what a Spell Tower casts, `facing` turns an Air Sweeper, and an `empty` defense has no ammunition. `order` is for lightning, see Attacking. `castle` and `heroes` of a base defend. A crafted defense goes by its own name, like "Cake Thrower", and `level` is that of all three modules.

`cargo run --release -p coc-battle --example audit` lets every troop and every defense fight alone and prints when and how hard each hits.

## Units in the tables

| Column | Unit | Checked against |
| --- | --- | --- |
| `Speed` | 100 is a tile per second | [wiki](https://clashofclans.fandom.com/wiki/Troop_Movement_Speed), shown speed is it divided by 12.5 |
| ranges, radii, pushes | 1/100 tile | Mortar 4 to 11 tiles, Air Sweeper pushes 1.6 at level 1 |
| `AttackSpeed` and other times | ms | Mortar 5 s, Inferno Tower stages at 1.5 and 5.25 s |
| `DPS` | per second, so a hit does `DPS` times `AttackSpeed` | Mortar and Giant hits |
| `Damage`, `DieDamage` | per hit | bombs, Balloon |
| `Permil` columns | 1/1000 of full health | Earthquake 14.5% at level 1 |
| spells' `SpeedBoost` | shown speed, negative is percent | Rage +20 |
| `ActionFrame` of traps | frames at 24 per second | Bomb about 1.5 s |

## Rules

Sure: **high** is in the tables or several sources agree, **mid** has one good source, **low** is a guess. Guesses are constants in `crates/battle/src/tuning.rs`.

Sources:

- T: the game's tables.
- W: [Clash of Clans Wiki](https://clashofclans.fandom.com), the page of the thing in question.
- M: facts from [Supercell.Magic](https://github.com/Mimi8298/Supercell.Magic), a rebuilt server for version 9.256 (2019). It has no license, was partly made by decompiling that old version, and its author warns of bugs. Someone else read it and passed on only facts, no code. Anything that rests on M alone is mid at best, because the game changed since.
- G: a [player's test](https://forum.supercell.com/showthread.php/1645675-A-GASP%C2%92s-perspective-New-troop-AI-explained) of the troop AI (2017, read as search excerpts, the forum is gone).
- R: our recording `data/touch/device/20261221-134225`.
- B: the bot's recorded attacks `data/loop/battle-*`, see Calibration.
- A: the bot's recorded attacks `data/loop/attack-*`, see Farm attacks, Experiments and "Bait 'n Switch".
- N: Supercell's patch notes: [December 2019](https://supercell.com/en/games/clashofclans/blog/news/december-update-patch-notes/), [December 2020](https://www.republicworld.com/tech/gaming/clash-of-clans-patch-notes-how-to-fix-update-not-working-issue) (a reprint), [February 2022](https://supercell.com/en/games/clashofclans/blog/release-notes/quality-of-life-bonus-update-2/), [October 2022](https://supercell.com/en/games/clashofclans/blog/release-notes/full-release-notes-2/). Also [January 2021](https://houseofclashers.com/news/en/clash-of-clans/2021/01/14/january-2021-balance-changes-super-wizard-nerf-super-archer-boost/) (a report) and the help page about [crafted defenses](https://sc-clashofclans.zendesk.com/hc/en-us/articles/49529139405595-Crafted-Defenses).
- P: single Barbarians in the bot's recordings `data/loop/battle-1222-07*`, with the number of troops that speak for a rule. Only the six recordings used for tuning count.

### Battle

| Rule | Source | Sure |
| --- | --- | --- |
| 3 minutes from the first deploy | T, W, R | high |
| Percent is destroyed buildings by all, rounded up. Walls, traps, heroes and castle troops don't count | W | high |
| Stars: 50%, Town Hall, 100%, by the rounded number. 25 of 51 buildings give a star | W | high |
| Ends at 100%, when time is up, or when only Healers and useless spells are left | W | high |
| No deploying within a tile of a standing building. Hidden Teslas don't block it | W | high, but whether the zone shrinks during the attack is low |
| Popups for rewards stop the clock. The simulator has none | R | high |
| Steps of 64 ms | M, many times in T are multiples | mid |

### Loot

| Rule | Source | Sure |
| --- | --- | --- |
| Share and cap by the defender's Town Hall, 50% of collectors (dark 75%) | T, W | high |
| Times 200, 150, 120, 110, 100, 80, 50, 25 or 5% from 4 levels above to 4 below | T, W | high |
| Storages and collectors pay with every hit, Town Hall and Clan Castle when destroyed | T, W, R, B (not the Town Hall) | high |
| Dark elixir splits 4:1 between storage and Town Hall | W | mid, it changes when they fill up |
| With only the total known, collectors count as full. On most recorded bases, which nobody plays anymore, the total fits full collectors | B | high for abandoned bases, wrong for active ones |
| Storages and the Town Hall share the rest evenly | W, B: 21 elixir per hit on a storage is exactly a third | high |
| A Clan Castle can hold loot of its own (900 to 1600 of each kind at Town Hall 3) that is part of the total | B, 2 castles destroyed | high that it does, how much is open |

`stealable` works out what a village has to offer. The league bonus and the treasury are not included.

### Choosing a target

| Rule | Source | Sure |
| --- | --- | --- |
| Buildings in the preferred class come first, others only when none is left. Town Hall and Clan Castle are resource buildings too, an awake Town Hall weapon is a defense | T, W | high |
| The nearest 3 by straight distance to the solid part make the list (`TARGET_LIST_SIZE`) | T, P: 7 troops passed over a 4th or later building with a shorter way, 2 took the 3rd | high |
| If two are equally near, the one whose middle is closer comes first | P: all 5 exact ties | mid |
| Of the list, one in range wins. Otherwise the shortest way. Every building's way is found first, around walls or through them | M, P: 115 of 120 first targets fit | high |
| Then a way through a wall counts 12 tiles more per wall, whatever its level | M says 7. A: 3 Giants in `1797983139` break a level 4 wall though an open tower is about 13 tiles further, which takes less than 14. B: `043919` fits up to 11 and 12 costs little. Against it: in `1797986129` the first of 6 Giants stands 1.5 tiles from a wall with a tower behind it and walks about 19 tiles around, which takes at least 17.5. That's also what the wall costs its path, but with 17 other attacks fit worse | mid |
| A damaged wall counts less, by its health | A, B: with it `1797991858`, `1797983139` and `043919` fit a little better, and nothing gets clearly worse | low |
| 3 more candidates at 5 extra tiles (`MAX_TARGET_LIST_SIZE`, `EXTRA_TARGET_PATH_COST_PENALTY`) | T, N (December 2020): extra targets count "if those are much easier to reach than the first 3". P: more than 2.4 tiles (1 troop) | mid |
| After losing a target 200 to 999 ms pass, heroes don't wait | M | mid |
| Troops who chase an enemy unit for 6 s without reaching it choose again (`FORGET_TARGET_TIME`). Buildings aren't forgotten | T for the 6 s, M said buildings too. A: that changes a target in 4 of 35 recordings. In `1798063348` 10 Barbarians keep walking to a Hero Hall and in `1798061187` a Giant to a Cannon, the other two say nothing | high for buildings, low for units |
| A Tesla that shows up makes everyone choose again | W | mid |
| Troops without a preference turn to defending units within 7 tiles (`CHAR_VS_CHAR_RADIUS_FOR_ATTACKER`), but their first choice is a building, and they finish a strike they began | T, W. A: in `1798068247` a dragon lands 4 tiles from the Minion Prince, who shoots at it. It hits the Elixir Collector first and then him | mid, one case |
| Flying troops ignore walls and just take the nearest | W, M | high |

### Paths and walls

| Rule | Source | Sure |
| --- | --- | --- |
| Buildings only block their solid middle, so troops walk between them. All leave half a tile around, also the Laboratory | T (`BuildingW`), M. The table makes the Laboratory solid to its edge, but in `1797986129` 6 Giants squeeze through between one and the wall next to it | high |
| Half tiles, 8 directions. A free straight line is walked straight and counts its real length | M, P: 4 troops only choose right with the real length, 13 of 15 with a wall in the way with half tiles | mid |
| Troops cut the corner at a wall's end | P: 2 troops, B: `043919` | mid |
| A wall is worth 15 to 18 tiles of detour. It costs 1000, plus up to 50 noise, plus 700 by its health, where a tile costs 100 | T for the 1000. B: along one level 1 wall in `043919`, a troop that saves 15.3 tiles walks around, 4 that save 16.0 to 17.7 break it. G: 15 to 16 | mid, but 3 troops in `072445` walked around for 17.1, 19.5 and 21.8 tiles. How health and level count is open |
| `WallMovementCost` of 256: blank is 256, Wall Breaker 128, Mighty Yak 64, Wall Wrecker 16 | T, blank from M | mid |
| Jumpers pay 16 of 256, so they still avoid walls a little | M | mid |
| Walls someone picked in the last 4 s are cheaper, so troops gather | T, M. B: by less than about 2 tiles, not the 5 of M | low |
| Troops attack the first wall on their path from their normal range, unless the target is in range over the wall | M, W | mid |
| Then they go on to the same building (`RETARGET_AFTER_DESTROYING_WALL` is false) | T | mid |
| When a wall falls, everyone at another wall looks for a new way to the same building | N (December 2019): "if any Wall is destroyed all units who are attacking Wall will retarget", T (`STICK_TO_TARGETED_BUILDING_WHEN_FORCING_RETARGET`), A: in `1798061187` two Giants leave their half broken walls within a second. They finish their hit first (N) | high |
| From their second building on troops compare 24 spots around it by the straight distance from where they stand, with up to 0.25 tiles of chance (`SPOT_CHANCE`), and walk all the way to the best | T (`USE_ATTACK_POS_RANDOM_ON_1ST_TARGET` is false), N (February 2022): "Limit the randomness in attack position selection of ground troops if the target is in close proximity". A: Giants of one group stand 0.3 to 1.5 tiles apart, in 10 cases read by eye. In `1798063348` 10 Barbarians walk past the corner of a Hero Hall to its side, which was nearer as the crow flies. With that its destructions are 2.4 instead of 9.2 s off | high, how much chance is mid |
| Flying troops do the same, for their first building too, with up to 6 tiles of chance (`AIR_SPOT_CHANCE`). One that's in range when it's chosen is shot at from right there | A: 157 stops of Electro Dragons in 6 attacks. They fly 0.8 tiles further than they'd have to on average, simulated ones 0.4 | high that they do, low how much |
| A spot inside a wall or a building counts 6 tiles further (`BLOCKED_ATTACK_POSITION_PENALTY`) | T, N (October 2022) | mid. What `MAYBE_BLOCKED_...` 4 means is open, with it at walls nothing fits better |
| Wall Breakers and siege machines take the nearest spot without chance | T (`AvoidNoiseInAttackPositionSelection`) | high |
| Walls that only touch at corners let troops through (`DIAGONAL_GAPS`) | M, not in any recording yet | low |
| Under a Jump Spell a wall is one more tile | T, M | mid |

M also makes every tile cost more the further the target still is. That's gone: with any amount of it fewer of the 15 troops with a wall in the way choose right (11 instead of 12), and `043919` doesn't need it.

The real search looks for whole tiles first and then for the half tiles in them. Ours searches half tiles directly, which can pick another way of nearly the same cost.

Wall Breakers take the nearest building within 25 tiles that has a wall on the way, and blow up the first one. Without any they take a wall with at least two neighbors, and only then buildings. (T, W, M, high)

The Wall Wrecker goes straight to the Town Hall through everything, and breaks apart there, like the Battle Blimp above it. (W, high)

### Attacking

| Rule | Source | Sure |
| --- | --- | --- |
| The first hit comes `AttackSpeed` minus `CoolDownOverride` after getting in range. Blank means the hit comes after 1.5 s at most, 0.2 s for Healers | T, M, R for the Electro Dragon, P: a Barbarian's first hit takes its whole second, 65 troops within 0.1 s for most | high, the 1.5 s limit is mid |
| `NewTargetAttackDelay` is a head start on every new target | M, fits Super Wall Breakers and Balloons | mid |
| but not with a `CoolDownOverride`: a Stone Slammer's first stone takes 1.95 s like every other | A: in `1798025481` and `1798034994` its first building falls about 2 s after it arrives | mid. Only it and the Scattershot have both |
| `Damage2` is a second circle for everything the first didn't reach, from full to the minimum between the two falloff distances | T, A: walls around its target fall with one stone | mid. The Log Launcher's has no falloff and is still missing |
| Troops measure range to the solid part, flying ones too. Who flies without range hits from above, half a tile from the middle at most | M and P for ground troops. A: Electro Dragons stop 2.30 tiles from it and 3.54 from the middle (medians of 157), simulated ones 2.28 and 3.52, and 1.72 and 2.95 with the rule before. With it the first strike of 4 dragons that land in range comes within 0.2 s | high |
| Splash does full damage to units, walls and footprints closer than the radius | M | mid |
| Shots that track always hit. Others land where the target was | T | high |
| Lightning jumps from the middle of a building to the footprint of the next, 128 ms each (`ChainAttackDelay`), and keeps what the tables say | T, A: one bolt in `1798039953` crosses storage, Cannon, Town Hall, Cannon, storage. From the edge it wouldn't reach the fourth | high |
| Of equally near ones it takes the one that comes first in an order that every base has. On the goblin map that's the buildings table, and of the same kind the lower x. A player's order never shows before the attack, so every battle draws its own | A: 95 choices in 6 player bases read from the videos never contradict each other, but neither place, level nor kind explains them. It may be the order they were built in | high that there is one |
| It jumps to a unit before a building | A: the one recorded bolt that had the choice, in `1798068247` | low |
| A chain that fans out does its lower damage to all others, it doesn't get less with each | T, N (January 2021: Super Wizard 40%) | high |
| A Bowler's boulder rolls on in a straight line and lands again every `ChainShootingDistance` | T, W. A: with it `1798034886` is 0.6 instead of 1.4 s off | high |
| Chains keep 80% per jump if the tables don't say | none | low |
| Troops walk as soon as they land | B, visible in the frames, first hits fit within 0.1 s | high |
| One troop alone lands exactly where it's put | P: 11 near ties and 5 exact ones would be random with the 0.3 tiles we had | high. Several at once are a guess |

### Defenses

| Rule | Source | Sure |
| --- | --- | --- |
| Nearest target, from the middle of the building to the unit, kept until it's dead or out of range. Half a tile more than the listed range | W, M, P: without it 27 troops live 0.7 s too long, with it 0.1 s | high. 0.5 to 0.75 fit equally |
| Damage per shot is `DPS` times `AttackSpeed` | T, P: a lone level 1 Cannon takes 5.9 health every 0.8 s, the table says 5.6 | high |
| Inferno Towers heat up on one target and start over on a new one or when frozen | T, W | high |
| Hidden Teslas show up at 6 tiles or above 50% destruction | T, W | high |
| Eagle Artillery wakes after 200 housing: troops, heroes 25, spells 5 per space, castle troops and pets nothing. It picks the heaviest group before every volley | T, W | high, the weight of a group is mid |
| Town Hall weapons wake when hit or above 50% destruction, at 17 after a second | T, W | high |
| Defenses without ammunition never shoot. Bases nobody plays anymore have dark Inferno Towers, and X-Bows and Eagle Artilleries that never turn | T (`AmmoCount`), A: 8 of 47 in 6 bases. In `1798068543` two Inferno Towers let the King pass, simulated ones killed him 45 s too early | high |
| The Ricochet Cannon hits a second target for 30% less, the Spiky Tower hits back, the Revenge Tower gets stronger with every so many fallen buildings | T | high |
| Clan Castle: one troop every 320 ms while an attacker they can hit is within 13 tiles. Nothing more once it's gone | T, W, M | mid, the wiki also says 12 |
| Defending troops jump walls, heroes stay near home | T, W | high, but 10 tiles is low |
| Air Sweeper pushes at 4 tiles per second | none | low |

### Traps

They go off for units with enough housing within the radius, after their frames. Spring Traps take the biggest, throw it out if it fits, and otherwise do damage (half to heroes, pets and siege machines) and stun it. (T, W, high. 1.5 s of stun is low.) Traps that reach over 1.5 tiles look every 0.5 s. (M, mid)

### Healing, spells and heroes

| Rule | Source | Sure |
| --- | --- | --- |
| Healers stay with the closest ground group of more than 2 housing until it's gone | W | high |
| Several Healers on one unit: 100, 100, 90, 90, 70, 40, 10, 0% | T, W | high |
| Heroes get 55% of healing and half of Rage. They and troops that prefer buildings get half the speed | T, W | high |
| Freeze stops buildings whose middle is within its radius, however large they are | A: in 40 recorded ones, up to 3.2 tiles froze, from 3.6 on nothing did, though the ground of many was 2 tiles away | high |
| A spell works 0.8 s after the tap plus `HitTimeMS`, so 1.2 s for a Freeze, which then lasts its `FreezeTimeMS` | T, A: the ice of two Freezes in `1798044273` is there from 1.1 to 6.4 s after the tap, 1.2 to 6.7 s by the tables. Rage glows from about 1.2 s | high |
| Repeated earthquakes do a third, a fifth and so on, but more and more to walls. Four break any wall | W | high, the steps for walls are low |
| Poison ramps up over 10 pulses and ends 0.5 s after leaving it. The wiki says 6 s | T | low |
| Troops a hero summons get an ability of their own (`GivenAbility`): the King's Barbarians speed and 2 to 3.2 times the damage for 20 s, the Queen's Archers are invisible for 3.5 to 6.5 s | T | high |
| Heroes use their ability by themselves right before they fall | T | high |
| Below Town Hall 6 heroes have a part of their stats | T, W | high |

## What's supported

Anything else that a used table row says ends up in the outcome's `warnings`, as "Name: Column isn't simulated". Unknown names and levels are errors. The checks in `tests/facts.rs` load and fight every unit, building, trap, spell and hero item.

| | Works | Approximated | Missing |
| --- | --- | --- | --- |
| Troops | all normal, dark and super troops with their splash, chains, bounces, death damage and spawns | Yeti (Yetimites by damage taken), Druid, Furnace, Inferno Dragon (loses its heat on a new target), Apprentice Warden | Meteor Golem merging again, squads, some event troops' charges and throws |
| Heroes | stats, healing, own abilities, auras | Grand Warden walks like the others, no air mode and no following of groups. Levels of summoned troops | |
| Equipment | Barbarian Puppet, Rage Vial, Archer Puppet, Invisibility Vial, Giant Arrow, Eternal Tome, Life Gem, Rage Gem, Healing Tome, Fireball, Heroic Torch, Seeking Shield, Royal Gem, Haste Vial, Hog Rider Puppet, Healer Puppet, Earthquake Boots, Giant Gauntlet, Vampstache, Spiky Ball, Rocket Spear, Electro Boots, Henchmen Puppet, Dark Orb, Metal Pants, Noble Iron, Snake Bracelet, Action Figure, Lavaloon Puppet | Frozen Arrow, Monolith Arrow (always its full share), Frost Charm, Blizzard Axe, Stick Horse, Dark Crown | Magic Mirror (error), Meteor Staff, Cosmic Portal, Shield Brooch |
| Pets | | all walk and fight beside their hero, Unicorn heals it | Phoenix (error), Angry Jelly's and Spirit Fox's gifts, last wishes when the hero falls, Crow's and Sneezy's commands |
| Siege machines | Wall Wrecker, Battle Blimp, Stone Slammer (checked, see below), Siege Barracks, Flame Flinger, Battle Drill, castle troops inside, self destruction | Log Launcher (one damage), Troop Launcher | |
| Spells | Lightning, Healing, Rage, Jump, Freeze, Clone, Invisibility, Poison, Earthquake, Haste, Skeleton, Bat, Overgrowth, Revive | Recall (no heroes) | Totem's totem, Ice Block's ice |
| Defenses | Cannon, Archer Tower, Mortar, Air Defense, Wizard Tower, Air Sweeper, Hidden Tesla, Bomb Tower, X-Bow, Inferno Tower, Eagle Artillery, Scattershot, Monolith, Multi-Archer Tower, Ricochet Cannon, Multi-Gear Tower, Super Wizard Tower, Spiky Tower, Revenge Tower, Spell Tower with its modes, crafted defenses, Firecracker Tower, Builder's Hut shots, geared up modes, Town Hall weapons with their death damage | Firespitter, Multi-Gear Tower (its fast mode does too little), ammunition of the Hot Candle and the Goblin Thrower | supercharges, repairing huts, guardians, the healing weapon of Town Hall 18 |
| Traps | Bomb, Giant Bomb, Air Bomb, Seeking Air Mine, Spring Trap, Skeleton Trap, Tornado Trap | Giga Bomb (doesn't throw) | |

## Rules that still rest on M

Nothing measured speaks for or against these. Everything else has another source.

- Steps of 64 ms.
- 200 to 999 ms before choosing again. Recordings only say it's under a second.
- That troops give up on an enemy unit after 6 s (the 6000 is in T).
- That a wall's health counts, that walls differ by noise, and that picked walls are cheaper.
- A blank `WallMovementCost` is 256, and jumpers pay 16.
- Passing between walls that touch at a corner.
- The wind-up limit of 1.5 s, 0.2 s for Healers, and `NewTargetAttackDelay` as a head start. A Barbarian doesn't show either.
- What splash reaches, and traps that look every 0.5 s.

## Calibration

`prototype/loop.py` recorded attacks into `data/loop/battle-*`. From `training/`, `uv run python recording.py ../data/loop/battle-*` reads one into `data/sim/<recording>/sim.json` (input plus what really happened) and draws `sim.png` to check it by eye. `attacks.py` does the same for `data/loop/attack-*`, which the bot records with `CASTELLAN_RECORD`. Neither changes a recording. `fix.json` corrects what it reads wrong. Check the walls first: one that hides behind a tree or a building leaves a gap, and gravestones and villagers look like walls. 10 of 21 recordings needed that.

On large bases more has to be read, each from what the attack shows. `hidden.py` finds Hidden Teslas and buildings behind the buttons once they come into view, `bolts.py` what lightning hit and so its order. `attacker` in `fix.json` is the attacker's Town Hall: at level 4 a hero has half its strength, and without it 12 attacks with a level 1 King were 4.0 instead of 3.3 s off. `attacks.py` uses both and reads weapon modes, where Air Sweepers look, crafted defenses and what's out of ammunition. Defending heroes are entered by eye. Buildings behind the cards never show when they fall, so they're "unseen" and don't count. Traps and castle troops are missing.

`compare` plays every attack several times. "by chance" says how far two of these battles are apart per destruction. What's near that can't get better.

`probes.py` then reads what single troops did into `probes.json`. The game marks the building a new troop picks with a crosshair, or the wall if it goes through one. Health bars show when it's hurt and dies, and what it hits. The way before the first damage comes from the troop's colors. It was checked by eye on the 120 troops for tuning: the first target is right wherever the crosshair is in view, ways are good to about 0.3 tiles, and a death or first hit is left out when a bar was hidden. Some times of troops that walk next to others are wrong.

### Single troops

9 recordings with 20 Barbarians of level 1 each, placed 7 to 9 s apart. `071821`, `072759` and `073757` were held out. Every troop is simulated on its own, without the buildings that had fallen by then. Mean errors, in brackets simulated minus real:

| | same first target | tiles walked | first hit | death, alone |
| --- | --- | --- | --- | --- |
| 120 for tuning, before | 92% | 0.37 (+0.25) | 0.19 s (-0.05) | 0.39 s (+0.09) |
| 120 for tuning, after | 96% | 0.33 (+0.15) | 0.19 s (-0.04) | 0.40 s (+0.10) |
| 60 held out, before | 86% | 0.58 (+0.34) | 2.04 s (-1.88) | 0.54 s (+0.43) |
| 60 held out, after | 95% | 0.45 (+0.21) | 2.09 s (-1.96) | 0.35 s (+0.24) |

None of the 100 troops that hit something hit a wall first, neither real nor simulated. The held-out first hits are off because of `072759`, where some are read wrong. The other two are within 0.1 and 0.3 s. With the walls as they were first read, it was 88% before.

### Whole attacks

13 attacks with 20 Barbarians on Town Halls 2 and 3. `043503` is left out, the machine stalled. `040911`, `043807`, `044202` and `044737` were held out. Before and after are the rules without and with what the single troops showed, both on the corrected bases, over 100 seeds:

| | percent | loot (% of the offer) | loot over time | length | time of a destruction | wrong buildings |
| --- | --- | --- | --- | --- | --- | --- |
| 8 for tuning, before | 2.6 | 4.5 | 2.2 | 2.1 s | 1.3 s | 0.5 |
| 8 for tuning, after | 3.3 | 5.5 | 2.4 | 2.2 s | 0.8 s | 0.6 |
| 4 held out, before | 4.3 | 3.8 | 1.6 | 4.4 s | 1.4 s | 0.9 |
| 4 held out, after | 3.8 | 4.4 | 1.7 | 4.8 s | 1.4 s | 0.8 |

So whole attacks didn't clearly get better or worse. Some constants fitted to the 8 for tuning, like 5 candidates instead of 3, were wrong for single troops, so losing a little there was to be expected. Now a troop lands exactly where it's tapped, so all seeds play nearly the same, and one building that barely stands or falls costs a whole 5 to 7%. In `043644` the last Gold Mine keeps a fifth of its loot, while many troops die within half a second of the real ones.

### Walls in recordings

One missing wall opens a whole base, so they decide everything. What was wrong:

- Walls behind a building were compared with the whole sprite, though the building covers half of it.
- Walls two deep were thrown away, because a block of 2 by 2 counted as graves. The base in `1797986918` has them.
- A single wall of another level, like at a corner, didn't count as one.
- Without a red line in the picture there were no walls at all (`1797987597`, `1797993006`).

Read like that, on one picture each, only 4 of 31 farm bases had all walls right, and 4 of 5 closed rings missed at least one. Now `verify.ring` compares only the pixels nothing in front covers, against graves and plain ground too, and fills what nobody can see if walls go on at both ends. All 37 bases were checked by eye, after the last change only those where several walls were different. One needed a correction by hand: 4 walls right behind a Clan Castle in `1798036317`.

### Where it stands

Seconds a destruction is off, everything read the same way. "Before" are the rules of 2026-12-23. None of the held-out attacks was used to choose a rule, except for reading errors that were found in some of them.

| | before | now | by chance |
| --- | --- | --- | --- |
| 6 large bases, tuning | 7.9 | 6.6 | 5.0 |
| 5 fresh large bases, untouched | 7.3 | 6.9 | 4.5 |
| 13 on the goblin map, tuning | 1.0 | 0.9 | 0.5 |
| 13 open farm attacks, tuning | 2.0 | 1.8 | 0.9 |
| 10 open farm attacks, held out | 1.4 | 1.4 | 0.8 |
| 7 walled farm attacks, tuning | 8.3 | 8.2 | 5.0 |
| 2 walled farm attacks, held out | 1.1 | 1.1 | 0.7 |
| 7 with groups or single troops, tuning | 4.4 | 2.5 | 1.5 |
| 6 with groups or single troops, held out | 4.6 | 4.4 | 4.0 |
| 8 older, tuning | 1.1 | 1.1 | 0.8 |
| 4 older, held out | 1.2 | 0.9 | 0.7 |
| 12 fresh farm attacks, looked into | 3.3 | 3.4 | 1.6 |
| 11 fresh farm attacks, untouched by rules | 3.7 | 3.8 | 2.2 |

The last two rows were recorded after the rules were frozen, with a level 1 King. The 11 were first compared once, before anything about them was looked at: 3.6 s with both. After that walls hidden behind buildings were read from the end of the videos, for all recordings alike. In the 11 untouched ones the percentage is 0.7 points off on average. In the two that didn't get everything it's 39 and 46 really, 35 and 47 simulated. So on farm attacks the new rules for ground troops neither help nor hurt.

The 5 fresh large bases (`1798086880`, `1798086994`, `1798087092`, `1798087251`, `1798087498`) were recorded with the rules frozen and compared once. The gain is smaller than on the 6 used for tuning: 3 are 0.8 to 1.3 s better, 2 are 0.2 and 0.8 s worse. Real and simulated percentages: 100 and 90, 78 and 55, 99 and 92, 100 and 100, 82 and 82. In `1798086994`, the only Town Hall 13, the simulated army is clearly too weak, and why is open.

Overall, the held-out ones got no worse, and only a little better. The tables below are from before that, with other readings.

### Farm attacks

6 Giants, 10 Barbarians, 10 Archers and 15 Goblins on Town Halls 3 and 4. Landings come from the counts on the cards, destructions from the percentage and from how each place looks. `compare` plays each 24 times, with taps shifted by up to a quarter tile and 0.15 s.

Which attacks may be used for tuning was decided before looking at any result: every second open base, and `1797986918`, `1797991858` and `1797992193` of the walled ones. Left out are `1797988344`, `1797988477`, `1797992093` and `1797991729`, whose percentages don't fit the detected buildings (the last one would have been a held-out ring), and `1797987739`, where the bot stopped early. With hidden buildings counted, `1797988477` and `1797991729` can be read after all. They aren't in the table: 5.4 and 3.6 s off per destruction, 1.8 and 6.1 s for the last one.

Four held-out attacks that didn't fit were looked into later, so they count as tuning now: `1797983139`, `1797986129`, `1797992581` and `1798036317`. That leaves the held-out ones easier than before, and only one of them has a closed ring.

Mean errors, "half" and "last" say how far off the moment is when half and all of the really destroyed number are down. "Before" already has the right walls but counts 10 tiles per wall:

| | percent | wrong buildings | time of a destruction | half | last |
| --- | --- | --- | --- | --- | --- |
| 13 open for tuning, before | 0.4 | 0.2 | 2.1 s | 1.0 s | 2.5 s |
| 13 open for tuning, now | 0.4 | 0.2 | 2.2 s | 1.0 s | 2.7 s |
| 3 walled for tuning, before | 3.0 | 0.9 | 4.2 s | 1.7 s | 5.8 s |
| 3 walled for tuning, now | 2.4 | 0.8 | 4.1 s | 1.7 s | 3.8 s |
| 4 looked into, before | 1.6 | 0.7 | 10.9 s | 8.6 s | 23.0 s |
| 4 looked into, now | 1.9 | 0.7 | 10.5 s | 8.6 s | 19.5 s |
| 10 open held out, before and now | 0.4 | 0.3 | 1.9 s | 1.3 s | 0.8 s |
| 1 walled held out, before and now | 0.0 | 0.0 | 0.7 s | 0.7 s | 0.8 s |

What mattered most was reading the walls right. With the walls as they were first read, the last building of the 13 open tuning attacks was 9.6 s off, and 16.9 s on the 3 walled ones. In `1797991858` the real army destroys 46%, the simulated one 43 on average (32 to 100), where it was 100 with the old walls.

A count per wall level (6 plus 4.5 per level) was tried and dropped. It fits `1797986129` too, but `1797983139`, held out until then, went from 3 to 11 points off: Giants break the stronger level 4 wall there and walk around the weaker level 3 one in the other.

### Challenges

An account can attack its own base: in a Global Chat group that's invite only, start a challenge and tap Attack on it. It costs nothing, three attempts each, and traps, heroes and levels of the base are known. `farm SERIAL here CONFIG` with a script plays one. Tiles are numbered differently in every battle, so a script has to count its places from the Town Hall. Until the countdown is over the boost buttons cover the lower left.

Three similar attacks with 7 Electro Dragons, 6 Balloons and 3 heroes on a base of Town Hall 13, percentages of the buildings in sight:

| | real | base alone | with its heroes | and 32 traps |
| --- | --- | --- | --- | --- |
| `1798104542` | 65 | 72 | 66 | 62 |
| `1798104740` | 62 | 74 | 66 | 62 |
| `1798105341` | 68 | 77 | 64 | 60 |
| mean error | | 10.6 | 5.8 | 5.9 |

So its heroes matter most here, and traps can't be seen to matter in three attacks. No rule was changed for them. The real battles are 40 s longer only because the bot waits that long without new damage.

The same attack twice (`1798107920` and `1798108283`, spots 0.8 tiles apart) gave 61 and 57% of what's in sight. 12 buildings fell in only one of them, and the 43 others 4.8 s apart on average. Two simulated runs are 4.7 s apart, a simulated and a real one 7.5 s, with 18 wrong buildings. That's one pair, but the game itself seems to vary about as much as the simulator does.

### Experiments

7 attacks played by `training/probe.ts`, an attack script for the bot: 15 Goblins on one spot, then 6 Giants and Barbarians one by one all around the base, everything at level 2. `1798060531`, `1798060963` and `1798061418` were held out. They need `CASTELLAN_RECORD`, no rule that ends the battle, and no limit for full storages.

Single troops do what the simulated ones do, also in the held-out ones. Real and simulated times of some buildings: 66.3 and 65.5 s, 94.1 and 101.4, 104.4 and 107.6, 123.1 and 123.2, 133.9 and 133.9 (`1798060531`), 103.6 and 103.2 (`1798060314`), 116.1 and 115.3, 126.0 and 126.1 (`1798060749`), 105.6 and 107.0 (`1798061187`, 115.7 before the rule about new ways). Giants pick the same walls to break.

The new way when a wall falls comes up in none of the held-out ones. In `1797992193` single buildings are 3.4 instead of 5.3 s off with it, in `1797991858` 7.1 instead of 5.5 s.

6 more were played by `training/groups.ts`: Barbarians, Goblins, Giants and Archers, each group on one spot away from Mortars. `1798063107`, `1798063565` and `1798063985` were held out. In `1798063565` the first 12 buildings fall within 1.3 s of the real ones, up to 155 s into the battle.

Comparing spots around a building, before and after, over 100 runs:

| | percent | wrong buildings | time of a destruction | half | last |
| --- | --- | --- | --- | --- | --- |
| `1798063780`, for tuning, before | 0.0 | 0.0 | 22.8 s | 15.3 s | 6.9 s |
| `1798063780`, for tuning, after | 0.0 | 0.0 | 18.1 s | 15.3 s | 1.4 s |
| 3 with groups, held out, before | 7.6 | 2.0 | 3.5 s | 4.7 s | 2.3 s |
| 3 with groups, held out, after | 5.8 | 1.7 | 4.0 s | 1.4 s | 1.9 s |
| 3 with single troops, held out, before | 5.5 | 1.6 | 4.3 s | 20.9 s | 17.6 s |
| 3 with single troops, held out, after | 6.4 | 1.8 | 4.9 s | 21.2 s | 72.5 s |
| 10 open farm attacks, held out, before | 0.4 | 0.2 | 1.9 s | 1.3 s | 0.9 s |
| 10 open farm attacks, held out, after | 0.9 | 0.3 | 2.0 s | 1.2 s | 1.2 s |
| 4 older, held out, before | 4.5 | 1.0 | 1.3 s | 1.4 s | 2.5 s |
| 4 older, held out, after | 3.5 | 0.8 | 1.2 s | 1.3 s | 1.4 s |

These tables are from before a fix of the reader: battles that lasted to the end were cut off at 9 s left. Read again, the 12 with single troops and groups are 3.6 instead of 5.1 points off in the percentage and 1.5 instead of 2.0 in wrong buildings, and the same 3.2 s per destruction.

The 72.5 s are one collector in `1798060963` that mostly stands. One that never falls counts as falling at the end.

So whole attacks don't clearly get better. It's in because the game does it, and because it decides what splash hits. Bombs are hidden, so a recording can have one that the simulated base doesn't, like in `1798062880` at 10 s.

### "Bait 'n Switch"

13 attacks on one goblin base with 112 walls of level 5, closed rings and larger troops. Its layout isn't in the game files we have, so it's read from the picture once. Its hall looks like level 2 but has the health of level 7: a bolt of 784 took a quarter of it. The bot's `events.jsonl` says when it cast spells and used abilities.

Which building fell when was read again by eye in all 13 recordings of this base (4 came later). The reader had given 52 of 169 moments to another building, mostly to one that fell right after, so its times were 0.5 s off. Now it's 20 of 169 and 0.13 s. Numbers written down before that are partly reading errors and aren't comparable. All attacks were looked at by now, so none is held out anymore.

All attacks get 100%, real and simulated, so only times say something:

| | time of a destruction | half | last |
| --- | --- | --- | --- |
| Wizards, Miners (2 attacks) | 0.7 s | 0.2 s | 0.5 s |
| Hog Riders, Valkyries | 0.4 s | 0.2 s | 0.1 s |
| Electro Dragons (2) | 0.5 s, 1.4 before the new order of lightning | 0.3 s | 1.1 s |
| P.E.K.K.A, Golems, Yetis, Dragons, Lava Hounds, mixed (2) | 1.1 s | 0.8 s | 0.3 s |
| King and Queen, then Electro Dragons (3) | 1.1 s | 0.3 s | 0.9 s |
| Witches and 10 Healers (2) | 1.4 s | 0.8 s | 2.4 s |
| Witches, Bowlers, Minions | 1.4 s | 2.9 s | 2.8 s |

Healers follow Witches and heroes like in the videos. How much they heal can't be seen, because hardly anyone gets hurt here.

### Large bases

6 attacks on real bases of about Town Hall 12, with 9 Electro Dragons, 2 Balloons, heroes, Stone Slammer, 4 Rage and 3 Freeze. All rules about flying troops and lightning come from their videos, so they're all tuning by now. 5 later ones confirm them only in part, see Where it stands.

The lowest corner of such a base is below the troops' cards, so 9 to 23 buildings are never seen. The percentages say how many: only with the right number all of them fit. Percentages below are of the buildings in sight.

| | percent, real and simulated (range) | time of a destruction | by chance | half | last |
| --- | --- | --- | --- | --- | --- |
| `1798068247` | 84, 82 (59 to 100) | 6.2 s | 3.7 s | +2.8 s | -23.1 s |
| `1798068414` | 95, 91 (73 to 100) | 7.2 s | 4.5 s | +1.3 s | -5.8 s |
| `1798068543` | 97, 98 (88 to 100) | 6.6 s | 5.8 s | +0.2 s | -28.2 s |
| `1798068712` | 88, 87 (66 to 100) | 7.6 s | 5.8 s | -1.7 s | +3.5 s |
| `1798068820` | 98, 95 (86 to 100) | 5.2 s | 3.6 s | +0.5 s | -2.6 s |
| `1798044273` | 95, 96 (78 to 100) | 7.2 s | 6.4 s | +2.6 s | -20.1 s |

On average 6.7 s, and 7.9 s with the rules from before on the same input. Which building fell when is hard to read behind dragons and spells, so part of that is the reader's: two ways to read it that are equally good elsewhere differ by 0.6 s here. In `1798068414` the first 18 buildings fall within about a second of the real ones.

Health of the attacking heroes, read from their cards, follows the simulated one for a minute and more, though nothing was fitted to it. Seconds at full health it adds up to, real and simulated: King 36 and 34, Queen 41 and 49, Royal Champion 16 and 15.

Real dragons still fall a bit earlier. Some traps are left on these bases (a Skeleton Trap in `1798044273` at 41 s), but a full set for the Town Hall, placed at random, makes the army too weak.

The heroes' equipment isn't on the cards, so it was looked up in the game: Barbarian Puppet 10, Rage Vial 10, Archer Puppet 11, Invisibility Vial 15, and the Royal Champion's two items 1. Before that the vial was measured as 15 from 7.2 s of being invisible, which was right, and the others were guessed as 9. A level 71 King has 8075 health and 434 damage per second in the game, as in the tables.

Seen in videos of the first 19 farm attacks: the Mortar shoots every 5 s, and its shells land 0 to 0.6 s later than simulated, part of which is the smoke that marks them. The clock jumps to 0 when a battle ends.

Open:

- Buildings behind the end of a wall. In `072132` 3 troops take one whose way is 0.4 to 0.5 tiles longer. In `040524` 3 or 4 round the end and go to the Collector, though the Barracks are a tile nearer. The building with the larger straight distance wins each time. Taking a third of that distance off the way fits the 15 troops with a wall in the way, but not `040524`, so it's not in. `1798081372` has an exact turning point: 3 Giants land behind a wall, the one at x 27.6 rounds its east end to a Mortar, those at 26.6 and 26.3 go west to an Archer Tower. By our count their ways are 13.8 and 14.3 tiles to the Mortar and 15.1 and 14.6 to the tower, so it should turn at about 26.2. Counting whole tiles without cutting corners fits all three, but then only 89 to 93% of the single troops pick the right first building instead of 96%, and the groups get worse.
- `1797986129`: all troops walk up to 19 tiles around a level 3 wall instead of breaking it to the Archer Tower right behind. A wall count of 17 explains it only in part and makes others worse. The simulated attack ends 11 s too early.
- In `1798063985` Barbarians destroy a Hero Hall 8 s earlier than simulated ones. They stand at x 7.4, just out of a Cannon's range, half of the simulated ones at 8.0, just in it.
- The reader still swaps two buildings now and then, 15 of 169 in the attacks read by eye.
- `1798036317`: one wall was missing. With it the first 12 buildings are about a second off, then a Gold Storage really falls at 41 s and mostly stands in the simulation.
- `1797992581`: ends 46 s too late. It's right for 12 s. Then a real Barbarian finishes a collector 2.5 s earlier and helps with the Army Camp, the simulated one is shot on the way, the camp stands with 39% left and everything after goes another way. So one run of an attack can be far off without a wrong rule.
- How strong a Rage is for Electro Dragons and Balloons.
- Where heroes go after their abilities.
- Which traps and castle troops a large base has, and why the last buildings fall up to 25 s too early on some.
- What a wall costs. `043919` and `072445` contradict each other by at least 2 tiles, both at level 1 walls.
- `044737`: the real troops last 11 s longer and destroy two more buildings.
- `072759`: 3 of 20 troops pick another building first. Held out, so not looked into.
- The wait after losing a target. 0 to 1 s all fit, 1 to 2 s are worse.
- Whether the Clan Castle's loot can be known before it falls.

## What to record

The bot can do these with its Barbarians, on bases it finds. One troop at a time, 8 s apart, worked well:

1. One Barbarian every tile along a long wall with a building right behind it, starting at its end. The crosshair shows where walking around turns into breaking it. On level 1, 2 and 3 walls, three walls each. Settles what a wall costs and whether its level counts, the biggest uncertainty.
2. The same spot three times in a row in a new battle. Shows whether walls have noise at all.
3. One Barbarian around a wall's end from two buildings about equally far, from 6 spots. Settles `072132` and `040524`.
4. One Barbarian next to walls that only touch at a corner. Settles `DIAGONAL_GAPS`.
5. One Barbarian next to two Builder's Huts out of reach of all defenses, at the highest frame rate. Settles `THINK_MS`.
6. (`probe.ts` and `groups.ts` do this near defenses.) Ten Barbarians on one spot at once, next to two huts and a storage out of reach of all defenses. Shows how far they spread at the first building and at later ones, and whether they pick the same.
7. All 20 on a Clan Castle with a clan, and on a storage of the same base. Shows how its loot depends on the base.
8. All 20 on one spot of a base that somebody still plays. Shows collectors that aren't full.

Nothing heavy should run beside the recording.

For the rest: friendly challenges on a test layout, with the camera still and the whole layout on screen. In order of use:

1. One Barbarian, a building behind a long straight wall that's open at one end. Move the opening until it breaks the wall instead. Three distances between the Barbarian and the wall. This settles `WALL_BASE` and `WALL_HEALTH`.
2. The same with walls of a low and a high level, and one damaged before. Shows whether health counts.
3. Walls that only touch at corners around a building. Settles `DIAGONAL_GAPS`.
4. An open building 1 to 12 tiles further away than a walled one. Settles `TARGET_WALL_TILES`.
5. One Barbarian, Archer, Giant, Balloon and Wizard each dropped right next to a storage. Settles `WINDUP_MS` for the others, at 60 frames per second.
6. A Barbarian between two huts, to see the wait before the second. Settles `THINK_MS`.
7. A slow troop passing a Cannon at 9, 9.25, 9.5 and 9.75 tiles. Settles `EXTRA_RANGE`.
8. A real attack with the loot numbers in view, on a base with all levels known. Settles how loot is split.

## Builder Base

The same engine fights there. Each village is a `Battle`, and `BuilderBattle` (`crates/battle/src/builder.rs`) takes who survives from the first to the second. What only that place has is in `battle/builder.rs` and `stats/builder.rs`. `tests/same.rs` makes sure that none of it changes attacks at home.

How units move, choose and deal with walls is taken over from the home village. Recorded battles speak for that, see [Compared with battles](#compared-with-battles).

A scenario has one or two `villages`, and moves count cards from the left: the hero is 0, then the camps, then the reinforcements. Every landing places one unit of a card, so a camp of four takes four. Levels are the ones the game shows, so a Boxer Giant begins at 3. `at` counts from the start of each village's battle:

    { "base": { "villages": [{ "buildings": [{ "type": "BB Cannon", "level": 5, "x": 20, "y": 18 }] }, { "buildings": [{ "type": "BB OTTOs Outpost", "level": 5, "x": 20, "y": 18 }] }] },
      "army": { "hero": { "name": "BB Battle Machine", "level": 20 }, "camps": [{ "name": "BB Bomber", "level": 14 }],
                "reinforcements": [{ "name": "BB Boxer Giant", "level": 14 }], "healing_hut": 2 },
      "plan": [{ "village": 1, "at": 0, "do": "deploy", "card": 0, "x": 14, "y": 19 },
               { "village": 1, "at": 9000, "do": "ability", "card": 0 }] }

`run` and `compare` take these files, too. `run` writes a second replay with `-2` in its name. `alt` is the fast mode of an Archer Tower, air for an X-Bow, a Mine or a Mega Mine, and `facing` is where a Push Trap throws.

In the app, a script for the Builder Base is tried on one of four made-up bases (`crates/bot/src/trial/builder.rs`), with an army at the highest levels its Builder Hall allows. As in the game, the script runs once for each village and the bot does what it leaves.

### Rules there

Sources besides T:

- S: Supercell's [patch notes of May 2023](https://supercell.com/en/games/clashofclans/blog/release-notes/full-patch-notes-bb2/) and their [post about abilities](https://supercell.com/en/games/clashofclans/blog/news/new-battle-copter-and-troop-abilities/).
- W: the [Clash of Clans Wiki](https://clashofclans.fandom.com/wiki/Builder_Battles), read as search excerpts only.
- K: [1337wiki](https://clash-of-clans.1337wiki.com/builder-base/), the page of the thing in question.
- C: a [guide of November 2026](https://trophycoach.com/clash-of-clans/guides/builder-base-guide).
- F: our still pictures `data/screens/builder`.
- V: recorded battles `data/loop/builder`, read as described below. Numbers are the time a recording began.

| Rule | Source | Sure |
| --- | --- | --- |
| A tap places one unit. Cards with a count like 4x take several | V: counts go down one by one in all 11 battles with such cards, 164 landings | high |
| Two minutes in each village (`ATTACK_LENGTH_VILLAGE2_SEC`) | T, W | high |
| Each village gives a star for its hall or O.T.T.O's Outpost, at 50% and at 100%. Up to 6 stars and 200% | S, W | high |
| The second village only opens at 100%. It has a clock of its own | S, W | high |
| Survivors and camps that never landed go on, fallen ones stay gone, reinforcements only come there | S, F, V | high |
| Troops get 4% of their full health back per level of the Healing Hut | T, W: 20% at level 5. V: 6 Night Witches had 5 to 10% more of their full health, whether they had 0 or 65% left. The drill's hut must be level 2 | high |
| A hero gets nothing from the hut, but uses an ability that's charged once the first village is over, and starts the second with one charge | S, W, C. V: in `1798238702` the Battle Machine has 25% and one charge. As the last building falls the charge is gone and it has 46%, one charge heals 21%. It starts the second village with 47% and a new charge | high |
| What works once doesn't come back in the second village, what works again is ready there | W, C | high |
| Rage, cloak and strong first hits begin anew when a troop lands in the second village | none | low |
| Hog Riders of a Hog Glider go on, too (`CarryOverToNextStage`) | T | mid. That they keep their health is low |
| Troops still under way when the last building falls lose nothing more | none | low |
| No landing within a tile of anything that stands, walls too | F, the red line | mid |

### Abilities

| Rule | Source | Sure |
| --- | --- | --- |
| A hero lands with one charge, gets another every 13.4 s and up to three (`CHARGE_SHARE`). After a use it's at none, and charges again once the ability began, so 13.9 s after the tap | T and W say 14 s, K about 13. V: 13.4 s from landing to the second and to the third, 13.9 to 14.0 s after a use, in 19 battles. Why it isn't 14 is open | high |
| The Battle Machine stands still for 0.4 s, heals itself and does three strong hits, from level 15 on with lightning on two or three targets | T, K | high |
| If the hero fell in the first village, the other one stands ready for the second, with full health | V: `1798237450` and `1798240866`, the Battle Copter for a fallen Battle Machine. The other way round is assumed | high |
| A hero who lives can be swapped for the other one before the second village | V: the green arrows on the card, like on the reinforcements. The simulator and the bot don't do it | high |
| The Battle Copter dives at 8 tiles per second until it's 2.5 tiles away, and drops one bomb | T | mid |
| A hero that would fall uses a charged ability and lives on with what that heals | T (`SimulatePlayerInputOnDeath`), V: 4 battles, both heroes | high |
| Baby Dragon, Power P.E.K.K.A, Night Witch and Drop Ship use theirs when they fall | T, K for the Baby Dragon. K says the Drop Ship doesn't | mid, low for the Drop Ship |
| A Boxer Giant that would fall blocks, if it still can, and fights on without health for as long as the block lasts | T, V: in `1798236529` one is at 0% at 11.1 s and gone at 18.6 s, and the block takes 7.5 s at its level. Without a hit afterwards it may live, that's a guess | high |
| `Damage` of an ability replaces the usual hit: 1400 instead of 258 for a Boxer Giant, 150 instead of 126 for a Beta Minion | T, W, K | high |
| The Baby Dragon does more, and sneezes more, while no other flying unit is within 4 tiles | T, S. K says 4.5 | high, the distance is mid |
| It sneezes a quarter circle towards its target | T | mid, where to is low |
| What shoots needs `NewTargetAttackDelay` for the first shot at a new target. At home it's a head start. Only Cannon Cart and X-Bow have it | V: a Cart's first ball hits 0.6 to 0.75 s after landing in 4 cases, 0.25 s of that is its way, and the next 1.2 s later. As a head start it would be 1.2 s | high for the Cart, mid for the X-Bow |
| Bats have it, too, and it stays a head start for them | none | low |
| A Night Witch begins to call bats 0.6 s after landing, and then every `SummonCooldown`, counted from the start of one call to the next | V: at level 18 two lone witches in `1798275892` begin 4.8 s apart, as do three in `1798242209`. The first call begins 0.5 to 0.7 s after landing | high |
| A Cannon Cart can't move as a mortar, and only its shell's splash hurts. It takes 0.8 s to change | T, S, K. K also says that changing is instant since November 2025 | high, the time is mid |
| An Electrofire Wizard changes at once, and can change again after 1.5 s | T | mid |
| Neither can change for 0.8 and 1.5 s after landing | T | mid |
| A Bomber's bouncing bomb lands three times, 4 tiles apart, again after 22 s | T, K for the 22 s. K says it explodes twice | high, how many times is low |

### Targets, defenses and traps

| Rule | Source | Sure |
| --- | --- | --- |
| Bombers take whatever is closest, walls too if they have two neighbors | S, K | mid |
| Boxer Giants, Drop Ships, Hog Gliders and Hog Riders prefer defenses, and a Guard Post isn't one | T, S | high |
| Drop Ships only let Skeletons out over a building | T (`SpawnOnAttack`), K | mid |
| A Hog Glider stops the building it hits for 5 or 6 s | T | high |
| A pause between volleys begins after the last shot | W: a Double Cannon's 220 per second only fit that, and so do the Roaster and the Multi Mortar | high |
| Shots that scatter land anywhere within `TargetPosRandomRadius` of the target | T | mid, that all of the circle is equal is low |
| Every ball of lava burns by itself, for ground troops only | T | mid |
| Air Bombs reach their target after the time it was away when they started | none | low |
| A Guard Post's Barbarian and Archer stand outside from the start, without abilities | F, K | high. That they stand up to 1.5 tiles away, fight what's within 10 and outlive their post is low |
| O.T.T.O's Outpost lets 2 to 5 Zappies out when it falls | T, S | high, where they land is low |
| Mines are for air or for ground, and push small units a tile away | T | high for the first, mid for the push |
| A Push Trap throws the closest ground troops 6 tiles within a second, until it has had its housing | T | mid, the order is low |

### Compared with public numbers

Simulated on the tables of `data/assets`. The tests in `tests/builder.rs` hold them:

| | public | simulated | off |
| --- | --- | --- | --- |
| Cannon, damage per second at level 10 | 165 (W) | 165.0 | 0% |
| Double Cannon | 220 (W) | 220.6 | 0.3% |
| Crusher | 296 (K) | 294.6 | 0.5% |
| Roaster | 143 (W) | 141.4 | 1.1% |
| Multi Mortar | 62 (K) | 62.8 | 1.3% |
| Battle Machine at level 35, a hit with one charge | 716 (K) | 720 | 0.6% |
| Boxer Giant at level 20, first and other hits | 1400, 258 (W, K) | 1400, 258 | 0% |
| Beta Minion at level 20, strong hit | 150 (W, K) | 150 | 0% |
| Cannon Cart at level 20, both modes | 288, 360 every 2.5 s (W, K) | the same | 0% |
| Bomber at level 20, bouncing bomb | 240 (K) | 240 | 0% |
| Drop Ship at level 20, bomb | 900 (K) | 900 | 0% |
| Zappies at level 10 | 5 (W) | 5 | 0% |

These only say that the tables are read right. They say nothing about whole battles.

### Compared with battles

235 recordings from 2026-12-25 and 26, by the bot against real opponents, with a Battle Machine at level 30 or a Battle Copter at 18 and troops at 11 to 18. Split by a rule that was fixed before any of them was read: battles with the same troops in the order of time, the 1st for tuning, the 2nd held out, and so on. The 44 from before keep their place. A second village goes with its first one.

A reading doesn't count if three or more buildings were never found, if the base goes on above the picture, or if the grid doesn't fit (median leftover over 0.6). That was also fixed before any error was looked at. It leaves 78 first villages for tuning and 68 held out.

Mean errors over 40 runs. "Off" is simulated minus real with its standard error, "by chance" is how far two simulated runs are apart:

| First villages | battles | off | percent | by chance | stars | time of a destruction | by chance |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Tuning | 78 | +4.2 ± 1.5 | 10.7 | 6.5 | 0.41 | 4.3 s | 2.8 s |
| Held out | 68 | -0.4 ± 1.6 | 9.8 | 7.3 | 0.48 | 5.3 s | 3.5 s |
| Fresh ones from before | 5 | -3.2 ± 5.3 | 10.5 | 7.5 | 0.42 | 4.9 s | 3.7 s |
| Recorded after everything was frozen, 10 with 8 Power P.E.K.K.A.s | 11 | +1.7 ± 3.5 | 7.8 | 5.7 | 0.43 | 6.8 s | 3.9 s |

| Held out, by army | battles | off | percent, before | now |
| --- | --- | --- | --- | --- |
| Night Witches with others | 33 | +1.7 ± 1.8 | 8.1 | 7.4 |
| Only Night Witches | 11 | -11.7 ± 4.1 | 14.3 | 13.7 |
| Power P.E.K.K.A.s and Boxer Giants | 8 | +5.4 ± 5.6 | 10.9 | 10.9 |
| Cannon Carts and Power P.E.K.K.A.s | 6 | +11.7 ± 4.4 | 13.4 | 13.4 |
| Bombers, Barbarians, Archers and others | 5 | -8.2 ± 1.9 | 8.5 | 8.5 |
| With air troops | 5 | -5.4 ± 8.2 | 12.4 | 12.4 |
| All | 68 | -0.4 ± 1.6 | 10.3 | 9.8 |

"Before" are the rules of 2026-12-25 on the same readings. So the one new rule hardly changes anything. What did was the reading. In the course of its fixes the usable battles for tuning went from 11.9 to 10.7 points, those with air troops from 12.1 to 8.8. The 12 usable ones of the 15 battles held out earlier are 12.2 points off, about as much as before (12.6).

Second villages alone, with who landed there and how hurt they were: 7.6 points off in 15 for tuning, by chance 4.1, and 10.6 in 23 held out, by chance 6.8. The held-out ones were compared twice, because reinforcements were missing in the readings the first time (20.1). No rule changed in between.

Second villages after the simulated first one are 32.4 points off in the 24 held-out battles, 28 too low. Only battles where the real army got there are in it, and a simulated one that ends at 97% counts as 0. When it gets there, it arrives like the real one: in 16 battles for tuning 3.9 units with 206% health together before healing, really 4.1 with 238 after it. So look at whole armies instead.

### Which army is better

That's what the simulator is for. 32 armies and scripts with at least two real battles play all usable held-out bases (`builder_tune`), and every pair is compared with what really happened, in percent of both villages:

| Pairs | in the right order | 90% of the draws |
| --- | --- | --- |
| all 493 | 75% | 67 to 83% |
| 221 whose real difference is over one standard error | 86% | 76 to 95% |
| 71 over two | 97% | 92 to 100% |

The rank correlation is 0.68. With the rules from before it's the same within 2%. One real battle varies by 48 points, so two say little about an army, and part of the wrong pairs is the real battles' chance. The armies were drawn again and again for the last column, because each is in many pairs.

- The best army, 5 Night Witches, 2 Power P.E.K.K.A.s and a Boxer Giant, gets 139% simulated and 140 ± 8 in 39 battles.
- Armies that are about as good can't be told apart. Among the 8 plans with at least 4 battles that aren't dragons, 10 of 27 pairs are right, no better than a guess.
- It doesn't see that scripts did worse than the bot alone: 109 ± 11 instead of 140 really, both about 140 simulated. The scripts were played at other times and by other versions of the bot, so that may not be the scripts.
- One prediction was tested. 8 Power P.E.K.K.A.s got 138% simulated, as much as the best army, but 68% in the only 2 real battles. 10 more, played after the rules were frozen, gave 136 ± 17% and reached the second village in 6. So the simulator was right, and 2 battles say very little.

### What single units say

From the battles for tuning, with the network that finds units ([units.md](units.md)):

| | real | simulated |
| --- | --- | --- |
| First target, 290 new crosshairs | | 264 the same, Boxer Giants 30 of 34 |
| Health lost in the first 20 s, 473 units | 35.5% | 36.0% |
| Lost to a Double Cannon, 19 units that only it hits | 40% | 43% |
| When the 3rd, 7th and 10th building falls | | 0.1, 0.4 and 0.8 s too early |
| Speed while walking, Night Witch and Power P.E.K.K.A. | 1.08 and 1.34 | 1.04 and 1.39 |
| Distance to a building while standing, Battle Machine, Power P.E.K.K.A., Boxer Giant, Night Witch | 1.13, 0.84, 1.06, 4.05 | 1.24, 0.79, 1.01, 3.86 |

So range, speed, damage in both directions and first targets are right, and the first ten buildings fall on time. Battles part later.

The health on the cards has sudden drops as often as simulated ones, if both are looked at equally often. Drops of 25 to 34% are a bit more common for a Power P.E.K.K.A. (0.18 per 100 s instead of 0.05), which can be traps. They're too rare to explain much.

Open:

- Walls after the first target. Melee units that stop for at least 2.5 s after a building fell stand at a wall in 39 of 157 cases, and in 28 of those the simulated one goes to a building. The other way round it's 3 of 118. A wall that counts 6 or 3 instead of 12 tiles gets 6 or 7 of them right but loses 8 or 11 others, and cheaper walls on the path do no better. In many of them the real unit breaks through to the same building. Some only seem to stand at a wall.
- Power P.E.K.K.A.s with Boxer Giants are 9.6 ± 4.9 points too strong in the 9 battles for tuning, and Cannon Carts with Power P.E.K.K.A.s 11.7 ± 4.4 in the 6 held out. Walls may be why.
- Only Night Witches are 11.7 ± 4.1 too weak in the 11 held-out battles and 2.8 ± 7.2 in the 8 for tuning. Not looked into, because they're held out.
- How fast bats bite. They're found too rarely to say.
- Traps can't be read.
- What Boxer Giants do after a block that saved them, if nothing hits them.
- Why charging takes 13.4 s and not 14, though a block takes exactly what the tables say.
- Electrofire Wizards were only among reinforcements so far. The other mode of a Cart or a Wizard and a lone Baby Dragon weren't looked at.

### Not simulated

Changing the hero or unused troops between the villages, boosts, and that an Electrofire Wizard waits 0.6 s after each target. Traps are, but recordings don't show where they are.

### Recordings

A recording is a folder with a `sim.json` that `compare` reads. It's a scenario as above, with where and when everything landed, and what really happened in each village that was attacked:

    "truth": [{ "percent": 100, "end": 61000, "destroyed": [[12400, 3], [15100, 0]] }, { "percent": 54, "end": 120000, "destroyed": [] }]

Times are ms since the first landing in that village. `destroyed` has when each building fell and its place in the village's list. `left` says that the attacker gave up, and `unseen` lists buildings that nobody saw fall. `cards` has when the last unit of each card fell, and `health` what its bar showed, as `[ms, percent]`. Each village gets a line of its own in the table of errors. The second one is only as good as the first, because it starts with who survived there. To look at it alone, make a recording with that village as the only one, and say in the army's `health` how much each card had left, in percent.

`training/builder.py` makes them from what the bot records with `CASTELLAN_RECORD`. A program of `coc-vision` reads damage and cards from the video first, with the bot's own eyes:

    cd training && python builder.py cards RECORDING     # where its cards are, for the next line
    ffmpeg -i battle.h264 -fps_mode passthrough -f rawvideo -pix_fmt rgb24 - | target/release/examples/builder_watch data/assets/font 1280 720 CARDS > watch.jsonl
    python builder.py                       # everything that's new
    python builder_probes.py tuning -v      # first targets

How it reads, and how dependable that is:

- Levels, by the game's own sprites as at home. The best one fits with a third of the error of plain ground. No level was checked in the game.
- Walls, on a picture with the night's shadow taken away, corners and holes on several. Rows in the dark are found with a brightness of their own. A single hole is closed if the spot isn't plain ground, and so is a gap below the clock, which nobody can see. Not all walls are found, above all rows of low levels far from any building. One hole opens a base, so look at `sim.png`.
- Hidden Teslas once they show. In 16 of the first 44 villages 1 to 3 buildings stay unknown, most likely Teslas nobody came near. `fix.json` can add what the search misses, once so far.
- Which building fell when: the damage says when, how the building looks says which. In three battles that weren't used to fix the reader, all 56 are right by eye, and none of the 29 that stand is wrong. In five others that were, 4 of 90 weren't right at first, and two still aren't.
- The grid, from the bot's note. If the camera moved since then, by up to 38 pixels so far, the buildings that stand still show where to.
- Cards, where they're known to be. A hero's death and health were wrong before in most battles, because from two charges on its card looked as if it wasn't placed.
- Landings, from the bot's notes. The cards show that they're right to 0.05 s, 0.3 s after the bot's own notes and 0.6 s before a script's. Places are right to about half a tile. One note can stand for up to four units: the first lands after 0.28 s, the others after 1.05, 1.3 and 1.55 s. Reinforcements whose cards weren't in view are taken from the taps.

What would help most next, as armies for `builder_drill`:

1. More battles of armies that seem about as good, at least 10 each and in turn. One battle varies by 48 points, so two armies that differ by 30 need about 20 each to tell. Without that nobody can say whether the simulator gets them right.
2. The same army with and without a script, in turn and with the same version of the bot. Shows whether scripts really do worse, which the simulator doesn't see.
3. 6 Power P.E.K.K.A.s or Boxer Giants, 10 s apart, on bases with closed rings. Shows whether they break walls more often once their first building fell.
4. One Night Witch, landed 10 s before all others, next to a storage out of reach of all defenses. Shows how fast bats bite, and settles `NewTargetAttackDelay` for them.
5. 8 Cannon Carts, each switched 3 s after landing and back 10 s later. Settles how long that takes, and whether a Cart as a mortar can move.
6. 8 Electrofire Wizards. The drill asked for them, but the game kept another army, so check the cards.
7. 8 Boxer Giants and a Battle Machine, no ability used at all. Every block then comes at the end, and shows whether a Giant lives on after it.
