# Finding units in a battle

Attack scripts need to know where which units are: "when the Healers are within 5 tiles of the Queen", "Rage where most Balloons are". This is how a frame turns into that.

## In the bot

`Follow` in `crates/bot/src/follow.rs` follows our units through a battle. Attack scripts see it as `battle.fighting()` and `battle.groups`, through `scripted.rs`:

    let mut fighters = Fighters::open(model, cores)?;
    let mut follow = Follow::new(grid, &before, fighters.kinds(), known::walks(assets)?);
    follow.placed("Archer", tile, now);       // for every tap
    follow.at_most("Archer", 9);              // optional: what the card says was placed
    follow.glance(&frame, now);               // optional: a frame about 250 ms before each look
    let field = follow.look(&mut fighters, &frame, now)?;   // about every 500 ms

- `field.units`: name, side, tile and how sure. The defender's are only what this one look shows, and aren't tested much.
- `field.groups`: units within 2.5 tiles of each other, with about how many of each. In a clump that's better than counting `units`.
- Health isn't in it, because it can't be read well enough.

`Finds` in `coc_vision::fighters` is what finds units in a frame, so a better model can take its place. The names and heights of its units are in the model file. The numbers in `follow.rs` were fitted together with the model, so a new one needs new numbers. `placed` and `now` count from the same moment, and `before` is a frame before anything was placed.

`examples/follow.rs` replays a recording. On three attacks it has the same units as `training/track_units.py`, 94 to 98% of them within 0.3 tiles, and the same score on labeled pictures. A look takes 124 ms on one core of an Apple M-series processor and 90 ms on two, almost all of it the model.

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

The network in training code takes three pictures: now, about half a second earlier, and before the battle. The bot has all three. What moved is a unit, and what was there before isn't. The first layer sees the picture of now and how it differs from the two others, which costs about a tenth more time. A network for one picture can be the start (`--init`): it answers the same as before until it's trained. **The three-picture network isn't trained yet.** The model the bot can use today takes one picture, and `Fighters` in `crates/vision` has to hand over three once there is a new one.

Training takes about 4.4 GB for all processes with the default size and batch. `--memory` is a hard limit for the graphics card.

The game shows battles so far away that a tile is 22 pixels wide on a 1280x720 screen, and an Archer 8 by 16. So the picture isn't shrunk. It's only shrunk if a tile is wider than 36 pixels, and never enlarged. The network takes any size that's a multiple of 32, so the bot can look only at the part where units can be, which costs less.

## Classes

Every unit of the home village that isn't from an event: troops, super troops, siege machines, what they summon, heroes and pets. All event troops together are `Other`. The list comes from the game's tables, and so does which sprite shows which level, movement and side. The bot knows which units are in the army, so the others can be ruled out (`allowed` in `units_net.read`).

## Training pictures

`gen/battle.py` draws them: villages from the building generator, partly destroyed, with groups of up to 130 units, spells, explosions, crosshairs and health bars. Units are the game's own sprites, already with their shadow and ground point. Heroes and pets are rendered from their 3D models with several steps of each movement. Since every unit is placed by us, its place, side, health and how much of it is hidden are exact. Units of which less than a fifth is visible aren't asked for.

`gen/fight.py` draws battles the simulator plays: common armies on generated villages, with their real ways, targets, health and shots. Units stand up to about 0.3 tiles beside where the simulator has them, because there they share the same spot. The random groups of `gen/battle.py` stay for rare units and odd mixes.

Every scene is drawn three times, for the three pictures the network sees. Between the last two, units walk on or take another step, some land and some fall, buildings collapse, some defenses turn, and the screen shakes a little. The picture from before the battle has the whole base with the red line around it and no units. New things that aren't units appear too: ruins, rubble of walls, tombstones and sprung traps. A scene takes about half a second to draw and 0.9 MB.

Towers have the unit the game's tables put on them, at the height they give in 1/100 tile, checked on 9 real Archer Towers. Defenses and units shoot their own projectiles. In simulated battles units look like their level.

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

The numbers in `Tuning` depend on how well the network sees. After a new training they have to be fitted again.

## Scoring

`score_units.py` on real pictures labeled by hand (`$COC_DATA/units/real`): how many units are found within 0.6 tiles, how many answers are right, how many of the found ones have the right name and side, how far the counts are off, and the health of those with bars. Pictures from the generator aren't used for scoring.

There are three sets. `labels.json` has 254 units in 113 areas and was looked at while tuning. `labels2.json` has 212 in 39 areas, almost all from crowds in recordings that weren't used for anything else. `labels3.json` has 146 in 62 areas from five attacks on one goblin base: heroes, Witches with Skeletons, Bowlers, Hog Riders, Valkyries, Miners, flyers and golems. It was labeled without seeing the network's answers, and clumps nobody can count by eye are left out. Labels from recordings name the pictures from half a second earlier and before the battle. `labels_three.json` is the part of the first set that has them: 195 units in 84 areas.

`score_units.py --counts` compares with how many units the bot placed in its recordings. In a recording a unit shows up 0.3 to 0.55 s after its tap.

## Results

The third network, on 254 units in 113 areas of real pictures. It has only seen drawn ones: 24,000, half of them from simulated battles. Thresholds were compared on the same pictures, and most of them show one unit or a small group.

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

The three-picture network has to beat these numbers.

- **Good:** Archer, Barbarian (16 of 19), Giant, Balloon, Healer, Stone Slammer, Dragon, Golem, Electro Dragon (26 of 31, the rest overlap).
- **Bad:** of 16 Wizards 14 are found and 9 named right. Minions, Goblins and Headhunters are misnamed at times.
- **Hardly tested:** most other units have one to four labels, and super troops, pets and most heroes none.
- **Health:** off by 0.20, no use.
- **Counts in one picture:** wrong by about 55% on whole pictures of small troops. Use the tracker.

The file has 3.5 MB. On one core of an Apple M-series processor a battle picture takes about 95 ms without the cards at the bottom, on two 55 ms, and a part of 768 by 384 pixels 37 ms. It hasn't been timed on an old PC, which will be slower.

Drawn units that were matched to the right sprite have the game's size within 4% and are 2 to 10% brighter than the real ones, which the generator makes up for. Colors differ by 17 to 28 of 255 on average, mostly because an animation is between two of the exported pictures.
