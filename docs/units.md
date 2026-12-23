# Finding units in a battle

Attack scripts need to know where which units are: "when the Healers are within 5 tiles of the Queen", "Rage where most Balloons are". This is how a frame turns into that. It isn't used by the bot yet.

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

Training takes about 4.4 GB for all processes with the default size and batch. `--memory` is a hard limit for the graphics card.

The game shows battles so far away that a tile is 22 pixels wide on a 1280x720 screen, and an Archer 8 by 16. So the picture isn't shrunk. It's only shrunk if a tile is wider than 36 pixels, and never enlarged. The network takes any size that's a multiple of 32, so the bot can look only at the part where units can be, which costs less.

## Classes

Every unit of the home village that isn't from an event: troops, super troops, siege machines, what they summon, heroes and pets. All event troops together are `Other`. The list comes from the game's tables, and so does which sprite shows which level, movement and side. The bot knows which units are in the army, so the others can be ruled out (`allowed` in `units_net.read`).

## Training pictures

`gen/battle.py` draws them: villages from the building generator, partly destroyed, with groups of up to 130 units, spells, explosions, crosshairs and health bars. Units are the game's own sprites, already with their shadow and ground point. Heroes and pets are rendered from their 3D models with several steps of each movement. Since every unit is placed by us, its place, side, health and how much of it is hidden are exact. Units of which less than a fifth is visible aren't asked for.

`gen/fight.py` draws battles the simulator plays: common armies on generated villages, with their real ways, targets, health and shots. Units stand up to about 0.3 tiles beside where the simulator has them, because there they share the same spot. The random groups of `gen/battle.py` stay for rare units and odd mixes.

Towers have the unit the game's tables put on them, at the height they give in 1/100 tile, checked on 9 real Archer Towers. Defenses and units shoot their own projectiles. In simulated battles units look like their level.

`fit.py` compares drawn units to real ones right after they were placed, pixel by pixel.

## Side and health

A unit is only marked while it's hurt: by a green to red bar if it's the attacker's, and a purple one if it's the defender's. Heroes always have one, with their level. Unhurt troops of both sides look the same. So the side has to come from more than one picture: a unit the attacker didn't bring is the defender's, one that starts where something was placed is ours, and a bar settles it.

Health is read at the unit's point, but not well enough to use: see Results. Treat it as unknown. Comparing the bars with the game's own pictures of them was tried as well. It was close where it found a bar, but it found only 2 of 11 real ones.

## Tracking

`track_units.py` starts from what the bot placed: which unit, where and when. A look then only has to say where each one is now. Name and side are known from the start, and the network's doubtful answers can be used, because one counts only where a unit can have got to.

Each unit has a probability to be alive. How much a look without it says depends on why it isn't seen:

- It stood and fought, and its place is now empty or still: it's likely dead.
- It was walking: it walked on, so it's looked for in a growing circle.
- Something moves there, like smoke, or others stand close: it's likely hidden.

- It's one that digs, like a Miner: it's below the ground until the next building, so it's kept for about ten seconds. If it died, that's noticed late.

One taken for dead comes back if something sure and unexplained moves near it. Tombstones aren't used: there's one per tile at most, and none next to buildings. Neither is health, which can't be read well enough. Units that weren't placed, like the defender's and Skeletons, aren't followed yet.

On single Barbarians with a known time of death, 67 to fit the numbers and 35 held back:

| | 67 | 35 held back |
| --- | --- | --- |
| Living ones seen in a single picture | 74% | 72% |
| Living ones known to live | 95% | 92% |
| Looks in the 6 s after a death that still say alive | 24% | 22% |
| Time of death, typical error | 0.5 s | 0.3 s |
| Dead more than 2 s too early, too late | 6, 4 | 7, 1 |

In three attacks with four kinds of troops, on 67 labeled units: 93% are found instead of 85% in single pictures, and 95% of those have the right name instead of 88%. A third of the tracked ones have no label nearby. Some are hidden in a clump, others are gone or somewhere else. How many live at a time can't be checked there, because nobody knows it.

Barbarians the network misses while they walk are lost, and stay at their last place until they're given up.

## Scoring

`score_units.py` on real pictures labeled by hand (`$COC_DATA/units/real`): how many units are found within 0.6 tiles, how many answers are right, how many of the found ones have the right name and side, how far the counts are off, and the health of those with bars. Pictures from the generator aren't used for scoring.

`score_units.py --counts` compares with how many units the bot placed in its recordings. In a recording a unit shows up 0.3 to 0.55 s after its tap.

## Results

The second network, stopped after 8 of 14 epochs, on 254 units in 113 areas of real pictures. It has only seen drawn ones. Thresholds were compared on the same pictures, and most of them show one unit or a small group.

| Least score | Found | Answers that are right | Right name | Right side |
| --- | --- | --- | --- | --- |
| 0.2 | 90% | 57% | 91% | 84% |
| 0.3 | 83% | 76% | 92% | 85% |
| 0.4 | 71% | 88% | 93% | 84% |

Found units are off by 0.09 tiles. Names are for a known army. Without it 87% are right at 0.3.

- **Good:** Archer, Giant, Balloon, Healer, Stone Slammer, Dragon, Goblin.
- **Bad:** Wizards (7 of 11 named right) and Barbarians (9 of 13) are taken for Archers. Of 31 Electro Dragons 19 are found at 0.3, most are missed where they overlap. Minions are often misnamed.
- **Hardly tested:** most other units have one to four labels, and super troops, pets and most heroes none.
- **Side:** all 5 defenders it found were right, but about one in six of our own units is called a defender.
- **Health:** off by 0.23, no use.
- **Counts:** wrong by about 70% on whole pictures of small troops, also with a check that something changed since before the battle. Tombstones, smoke and broken buildings become Archers, and Barbarians and Goblins in a clump are missed. Don't build on counts yet.

The file has 3.5 MB. On one core of an Apple M-series processor a battle picture takes about 95 ms without the cards at the bottom, on two 55 ms, and a part of 768 by 384 pixels 37 ms. It hasn't been timed on an old PC, which will be slower.

Drawn units that were matched to the right sprite have the game's size within 4% and are 2 to 10% brighter than the real ones, which the generator makes up for. Colors differ by 17 to 28 of 255 on average, mostly because an animation is between two of the exported pictures.
