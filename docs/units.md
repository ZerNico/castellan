# Finding units in a battle

Attack scripts need to know where which units are: "when the Healers are within 5 tiles of the Queen", "Rage where most Balloons are". This is how a frame turns into that.

## In the bot

`Follow` in `crates/bot/src/attack/follow.rs` follows our units through a battle. Attack scripts see it as `battle.fighting()` and `battle.groups`, through `scripted.rs`:

    let mut fighters = Fighters::open(model, cores)?;
    let mut follow = Follow::new(grid, &before, fighters.kinds(), known::walks(assets)?);
    follow.placed("Archer", tile, now);       // for every tap
    follow.at_most("Archer", 9);              // optional: what the card says was placed
    follow.glance(&frame, now);               // frames about 500 and 250 ms before each look
    follow.find_tags(&signs, &frame, &levels, now);         // heroes that fight, right before the look
    let field = follow.look(&mut fighters, &frame, now)?;   // about once a second

- `field.units`: name, side, tile and how sure. The defender's are only what this one look shows, and aren't tested much.
- `field.groups`: units within 2.5 tiles of each other, with about how many of each. In a clump that's better than counting `units`.
- `levels` are the heroes' names with their levels, which `cards::level` reads from their cards. `signs` is the lettering with the game's second font.
- Health isn't in it, because it can't be read well enough.

`Finds` in `coc_vision::fighters` is what finds units in a frame, so a better model can take its place. The names and heights of its units are in the model file. The numbers in `follow.rs` were fitted together with a model. The three-picture one does as well with the numbers of the one before. `placed` and `now` count from the same moment, and `before` is a frame before anything was placed.

In the Builder Base it's the same `Follow` with another model, see [Builder Base](#builder-base).

`examples/follow.rs` replays a recording. On three attacks it has the same units as `training/track_units.py`, 94 to 98% of them within 0.3 tiles, and the same score on labeled pictures. A look takes about 130 ms on one core of an Apple M-series processor and 90 ms on two without tags, almost all of it the model. Tags add 20 to 60 ms.

## Approaches

| Approach | For | Against |
| --- | --- | --- |
| Boxes, like the building detector (RF-DETR) | exists already | 30 Archers in a clump have nearly the same box, one of a hundred queries each. Slow without a graphics card |
| Comparing sprites, like walls and levels | no training | thousands of pictures per unit (levels, sides, movements) at every place |
| Movement (`motion.rs`) | works for every unit, very fast | doesn't know which unit or whose |
| A count map per unit, like crowd counting | counts dense clumps | about 90 maps, blurry places, no health or side |
| **Points: one map of where units are, and what is at each point** | clumps come apart down to a few pixels, small, and every further fact is one more channel | two units in nearly the same place are one |

We use points. The network is a MobileNetV3 (BSD license) with a small decoder. Its maps are a half and a quarter of the picture's size:

- `where`: a peak at the middle of each unit's body.
- `what`: which unit is there, as one of the classes.
- `more`: whose it is, its health, and how many units are in the place.

The middle of the body and not the feet, because that's what can be seen: a Balloon's shadow is almost two tiles below it and often hidden. How far the ground is below the body is known for each unit from the game's sprites and stored in the model file, so `ground = body + lift * tile`. It's what a spell has to hit.

## Input

The network takes three pictures: now, about half a second earlier, and before the battle. What moved is a unit, and what was there before isn't. The first layer sees the picture of now and how it differs from the two others, which costs about a tenth more time on one core. It leans on the picture from before the battle: without it, it finds only a third of the units. A network for one picture can be the start (`--init`), it answers the same as before until it's trained.

Training takes about 4.4 GB for all processes with the default size and batch. `--memory` is a hard limit for the graphics card.

The game shows battles so far away that a tile is 22 pixels wide on a 1280x720 screen, and an Archer 8 by 16. So the picture isn't shrunk. It's only shrunk if a tile is wider than 36 pixels, and never enlarged. The network takes any size that's a multiple of 32, so the bot can look only at the part where units can be, which costs less.

## Classes

Every unit of the home village that isn't from an event: troops, super troops, siege machines, what they summon, heroes and pets. All event troops together are `Other`. The list comes from the game's tables, and so does which sprite shows which level, movement and side. The bot knows which units are in the army, so the others can be ruled out (`allowed` in `units_net.read`).

## Training pictures

`gen/battle.py` draws them: villages from the building generator, partly destroyed, with groups of up to 130 units, spells, explosions, crosshairs and health bars. Units are the game's own sprites, already with their shadow and ground point. Heroes and pets are rendered from their 3D models with several steps of each movement. Since every unit is placed by us, its place, side, health and how much of it is hidden are exact. Units of which less than a fifth is visible aren't asked for.

`gen/fight.py` draws battles the simulator plays: common armies on generated villages, with their real ways, targets, health and shots. Units stand up to about 0.3 tiles beside where the simulator has them, because there they share the same spot. The random groups of `gen/battle.py` stay for rare units and odd mixes.

Every scene is drawn three times, for the three pictures the network sees. Between the last two, units walk on or take another step, some land and some fall, buildings collapse, some defenses turn, and the screen shakes a little. The picture from before the battle has the whole base with the red line around it and no units. New things that aren't units appear too: ruins, rubble of walls, tombstones and sprung traps. A scene takes about half a second to draw and 0.9 MB.

Towers have the unit the game's tables put on them, at the height they give in 1/100 tile, checked on 9 real Archer Towers. Defenses and units shoot their own projectiles. In simulated battles units look like their level.

`real_units.py` makes them from recorded attacks. The tracker labels the real units, because it knows what was placed. What it can't explain is marked as unclear, which training ignores, unless the place looks like before the battle. Two of three pictures also get drawn groups pasted in, with every kind of unit, because the recordings mostly have the same four troops. Recordings that show a base from the label sets must not be used. 13 are left, for 2,463 pictures. Networks that learned from them weren't better, see Results.

`fit.py` compares drawn units to real ones right after they were placed, pixel by pixel.

## Side and health

A unit is only marked while it's hurt: by a green to red bar if it's the attacker's, and a purple one if it's the defender's. Heroes always have one, with their level. Unhurt troops of both sides look the same. So the side has to come from more than one picture: a unit the attacker didn't bring is the defender's, one that starts where something was placed is ours, and a bar settles it.

Health is read at the unit's point, but not well enough to use: see Results. Treat it as unknown. Comparing the bars with the game's own pictures of them was tried as well. It was close where it found a bar, but it found only 2 of 11 real ones.

## Tracking

`track_units.py`, and `follow.rs` in the bot, start from what the bot placed: which unit, where and when. A look then only has to say where each one is now. Name and side are known from the start, and the network's doubtful answers can be used, because one counts only where a unit can have got to.

Each unit has a probability to be alive. How much a look without it says depends on why it isn't seen:

- It stood and fought, and its place is now empty or still: it's likely dead.
- It was walking: it walked on, so it's looked for in a growing circle.
- Something moves there, like smoke, or others stand close: it's likely hidden.

- It's one that digs, like a Miner: it's below the ground until the next building, so it's kept for about seven seconds, and comes back for twelve. If it died, that's noticed late.

One taken for dead comes back if something sure and unexplained moves near it. Tombstones aren't used: there's one per tile at most, and none next to buildings. Neither is health, which can't be read well enough. Units that weren't placed, like the defender's and Skeletons, aren't followed yet.

On single Barbarians with a known time of death, 67 to fit the numbers and 35 held back:

| | 67 | 35 held back |
| --- | --- | --- |
| Living ones seen in a single picture | 97% | 91% |
| Living ones known to live | 97% | 95% |
| Looks in the 6 s after a death that still say alive | 15% | 14% |
| Time of death, typical error | 0.3 s | 0.3 s |
| Dead more than 2 s too early, too late | 2, 5 | 3, 1 |

In three attacks with four kinds of troops, on 67 labeled units: 93% are found instead of 87% in single pictures, and 98% of those have the right name. A third of the tracked ones have no label nearby. Some are hidden in a clump, others are gone or somewhere else. How many live at a time can't be checked there, because nobody knows it.

The numbers in `Tuning` depend on how well the network sees. With the three-picture network they still fit: on the 35 held back, 97% of the living are known to live and 16% of the looks after a death still say alive.

### How often to look

Once a second is enough. On all three label sets together with twice a second, at the labeled moments:

| | Found | Answers that are right | Right name |
| --- | --- | --- | --- |
| Twice a second | 95, 89, 80% | 66, 81, 82% | 99, 98, 99% |
| Once a second | 96, 89, 81% | 62, 78, 80% | 98, 98, 98% |
| Every 1.5 s | 96, 92, 81% | 57, 75, 77% | 96, 98, 99% |

A death is noticed after 0.5 s instead of 0.3 s. Looking only at the base instead of the whole screen saves little: zoomed out, the map is as wide as the screen, or three quarters of it.

### Heroes

A hero always has its level and a health bar above it, also in Rage, and faint while the Archer Queen is invisible. `tags.rs` finds the level, drawn in the game's font, next to something that looks like a bar. The hero stands right below the middle of the bar, whose height is 1.25 tiles over the middle of the body. That was measured on 10 Barbarian Kings and Archer Queens. For the other heroes it's assumed.

In a recording of both alone it had no wrong hit. The King is lost after 12 s without it, because Rage tints him, and followed almost to the end with it. On the third label set all 9 Kings and all 3 Queens are found with one look per second, instead of 7 and 3. A tag is hidden when two heroes stand in the same spot, and often too faint while the Queen is invisible. Then the last place counts.

Heroes get much faster in Rage, and the King jumps over walls, so a tag is looked for farther away than the hero could walk. In three recordings of both heroes that keeps the King known in 96 of 111 looks instead of 76.

## Scoring

`score_units.py` on real pictures labeled by hand (`$CASTELLAN_DATA/units/real`): how many units are found within 0.6 tiles, how many answers are right, how many of the found ones have the right name and side, how far the counts are off, and the health of those with bars. Pictures from the generator aren't used for scoring.

There are three sets. `labels.json` has 254 units in 113 areas and was looked at while tuning. `labels2.json` has 212 in 39 areas, almost all from crowds in recordings that weren't used for anything else. `labels3.json` has 146 in 62 areas from five attacks on one goblin base: heroes, Witches with Skeletons, Bowlers, Hog Riders, Valkyries, Miners, flyers and golems. It was labeled without seeing the network's answers, and clumps nobody can count by eye are left out. Labels from recordings name the pictures from half a second earlier and before the battle. `labels_three.json` is the part of the first set that has them: 195 units in 84 areas.

`score_units.py --counts` compares with how many units the bot placed in its recordings. In a recording a unit shows up 0.3 to 0.55 s after its tap.

## Results

The fourth network, the first with three pictures, against the third, at a least score of 0.3. It has seen 20,000 drawn scenes, half of them from simulated battles, and started from the third one.

| Label set | Network | Found | Answers that are right | Right name | Counts wrong by |
| --- | --- | --- | --- | --- | --- |
| First, 195 units with three pictures | third | 93% | 83% | 90% | 43% |
| | **fourth** | 92% | 84% | 94% | 34% |
| Second, 212 in crowds | third | 88% | 83% | 91% | 40% |
| | **fourth** | 89% | 94% | 91% | 31% |
| Third, 146 with heroes and flyers | third | 94% | 73% | 99% | 43% |
| | **fourth** | 93% | 83% | 98% | 29% |

It says less well whose a unit is: 77% instead of 95% on the third set. Unhurt units of both sides look the same, so that can't be told from a picture. The tracker knows it from what was placed.

The tracker finds 95, 89 and 80% on the three sets with it, and 96, 83 and 76% with the third one.

### Learning from recorded attacks

Two networks started from the fourth and also saw the pictures from recorded attacks. Neither is used. The first one learned from labels that marked even faint finds as unclear, so smoke, wings and second answers for one unit never counted as mistakes, and it made more of them. With that fixed, the second one is about as good as the fourth. With the tracker, at one look per second:

| | Found | Answers that are right | Right name |
| --- | --- | --- | --- |
| Fourth network, in use | 96, 89, 82% | 62, 78, 80% | 98, 98, 99% |
| With recorded attacks | 98, 85, 82% | 64, 79, 81% | 99, 99, 100% |

It tells better whose a unit is, 90% instead of 77% on the third set, but finds fewer in crowds. 13 recordings with mostly the same four troops aren't enough to learn more. Other bases and armies would help.

### The third network

On 254 units in 113 areas of real pictures. It has only seen drawn ones: 24,000, half of them from simulated battles. Thresholds were compared on the same pictures, and most of them show one unit or a small group.

| Least score | Found | Answers that are right | Right name | Right side |
| --- | --- | --- | --- | --- |
| 0.2 | 94% | 65% | 93% | 94% |
| 0.3 | 91% | 82% | 94% | 94% |
| 0.4 | 87% | 88% | 94% | 95% |

Found units are off by 0.09 tiles. Names are for a known army. The one before, without simulated battles, units on towers and looks by level, found 83% at 0.3, 76% of its answers were right, and 85% had the right side.

On the second set, the crowds, it finds 88% at 0.3, 83% of the answers are right, 91% have the right name and 99% the right side. The one before found 77% and named 85% right. What it gets wrong there are mostly things that stand still, like tombstones and broken walls, and two units that overlap. On the part of the first set with three pictures it finds 93%, 83% of the answers are right and 90% have the right name.

On the third set, one picture at a time:

| Least score | Found | Answers that are right | Right name | Right side |
| --- | --- | --- | --- | --- |
| 0.2 | 97% | 57% | 98% | 95% |
| 0.3 | 94% | 73% | 99% | 95% |
| 0.4 | 79% | 85% | 99% | 95% |

Names hold even without knowing the army (95% at 0.3). Of the 50 wrong answers at 0.3, 38 lie on or next to a labeled unit, mostly a second answer for the same one, and 11 on yellow walls or their rubble. Miners and the Barbarian King get low scores: at 0.4 none of 9 Miners and 2 of 9 Kings are left, so 0.3 is the better limit. Archer Queens are found but called PEKKA or Yeti in 2 of 3 cases.

- **Good:** Archer, Barbarian (16 of 19), Giant, Balloon, Healer, Stone Slammer, Dragon, Golem, Electro Dragon (26 of 31, the rest overlap).
- **Bad:** of 16 Wizards 14 are found and 9 named right. Minions, Goblins and Headhunters are misnamed at times.
- **Hardly tested:** most other units have one to four labels, and super troops, pets and most heroes none.
- **Health:** off by 0.20, no use.
- **Counts in one picture:** wrong by about 55% on whole pictures of small troops. Use the tracker.

The file has 3.5 MB. On one core of an Apple M-series processor a battle picture takes about 95 ms without the cards at the bottom, on two 55 ms, and a part of 768 by 384 pixels 37 ms. It hasn't been timed on an old PC, which will be slower.

Drawn units that were matched to the right sprite have the game's size within 4% and are 2 to 10% brighter than the real ones, which the generator makes up for. Colors differ by 17 to 28 of 255 on average, mostly because an animation is between two of the exported pictures.

## Builder Base

Scripts there have `battle.units()` and `battle.groups`, through `crates/bot/src/builder/script.rs`. `battle.fighting()` was taken: it's the cards. A unit has the `card` it came from. `battle.units(camp)` gives those of one card.

### A network of its own

It has the same shape as the one for the home village and started from it, but only knows the 18 units from there: 12 troops, both heroes, and what others bring: Bats, the Skeletons of a Drop Ship, Hog Riders and the Zappies of O.T.T.O's Outpost. An enraged Bat is a Bat, and a Cannon Cart is one in both modes.

One network for both villages was not trained, so this isn't a measurement. The reasons: the bot always knows which village it's in, the file has only 3 MB and is loaded only there, no unit has to be told from one that can't be there, and the home village's scores can't change.

### Pictures

`gen/builder.py` draws 70% battles the simulator plays and 30% random groups, on made-up and real bases of both villages, with the light of the night. The real bases come from the recordings for the simulator, none of which is used for scoring. What's different from home:

- Troops that are alone on their card have a tag with its number, health and ability, heroes one with their level. Those with several on a card only have a small bar once they're hurt.
- Some glow: Raged Barbarians after landing, a lone Baby Dragon, enraged Bats, Beta Minions with their long shots, a Boxer Giant that blocks.
- Who falls rises as a white figure, and lava burns on the ground.

Right after landing, drawn units fit real ones at 0.92 to 1.0 of their size and about 95% of their brightness.

### Results

`$CASTELLAN_DATA/units/builder/labels.json` has 223 units in 115 areas of 31 recorded battles, labeled before any network was trained. None of these battles was used for drawing or tuning. There are 39 Night Witches, 37 Battle Machines, 21 Raged Barbarians, 19 Sneaky Archers, 14 Bats, 14 Power P.E.K.K.A.s, 13 Cannon Carts, 12 Baby Dragons, 12 Beta Minions, 9 Battle Copters, 9 Hog Gliders, 8 Boxer Giants, 7 Drop Ships, 6 Bombers, 2 Zappies and 1 Hog Rider. 12 of them are the defender's.

Areas with clumps or fire where nobody can count by eye are left out or cut smaller, so real crowds are harder than these numbers say. It only has bases, levels and skins that one account met.

The network, one picture at a time, trained on 12,000 drawn scenes:

| Least score | Found | Answers that are right | Right name | Right side |
| --- | --- | --- | --- | --- |
| 0.2 | 97% | 60% | 98% | 99% |
| 0.3 | 94% | 76% | 99% | 99% |
| 0.4 | 91% | 87% | 99% | 99% |

Found units are off by 0.10 tiles. Without knowing the army 98% have the right name at 0.3. Most wrong answers seen in other recordings are Bats in smoke and dark corners, and Battle Machines that fell.

A second network also saw fallen heroes and 7,000 new scenes. It found 96% at 0.3 and 75% of its answers were right, and followed 92%. That's no better, so the first is used. Both were compared on the same labels, so the choice is slightly in its favor.

Following, one look per second, replayed from the start of each battle. Zappies and other defenders aren't in it:

| | Units | Found | Answers that are right | Right name |
| --- | --- | --- | --- | --- |
| Placed ones | 196 | 94% | 83% | 99% |
| Summoned ones | 15 | 53% | 42% | 100% |

A look takes 119 ms on one core of an Apple M-series processor, 95% take less than 131. The numbers in `follow.rs` are the ones from home and weren't fitted again. The first run found 56%: cards were read wrongly. That showed on this set, but was looked into and fixed on other recordings, where 93% of what the network surely sees is followed.

- **Good:** both heroes, Night Witch, Power P.E.K.K.A, Hog Glider, Drop Ship, Boxer Giant, Baby Dragon.
- **Weaker:** Beta Minions, 8 of 12 are followed.
- **Bad:** Bats and other summoned units. They aren't followed, only what one look shows is known. Don't count them.
- **Not tested:** Electrofire Wizards and Skeletons have no label at all, Hog Riders one.
- **Not known:** how many of a card with several still live. Times of death weren't measured.

### Cards

A card with one unit says whether it lives, and the tracker believes it. One with several turns gray as soon as they're placed, so there only the pictures tell. The hero's card doesn't say which one it is, so the first look decides that.
