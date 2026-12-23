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

The game shows battles so far away that a tile is 22 pixels wide on a 1280x720 screen, and an Archer 8 by 16. So the picture isn't shrunk. It's only shrunk if a tile is wider than 36 pixels, and never enlarged. The cards at the bottom are cut off. The network takes any size that's a multiple of 32, so the bot can look only at the part where units can be, which costs less.

## Classes

Every unit of the home village that isn't from an event: troops, super troops, siege machines, what they summon, heroes and pets. All event troops together are `Other`. The list comes from the game's tables, and so does which sprite shows which level, movement and side. The bot knows which units are in the army, so the others can be ruled out (`allowed` in `units_net.read`).

## Training pictures

`gen/battle.py` draws them: villages from the building generator, partly destroyed, with groups of up to 130 units, spells, explosions, crosshairs and health bars. Units are the game's own sprites, already with their shadow and ground point. Heroes and pets are rendered from their 3D models with several steps of each movement. Since every unit is placed by us, its place, side, health and how much of it is hidden are exact. Units of which less than a fifth is visible aren't asked for.

Places aren't from the battle simulator: it needs a plan per base and knows few of the units, while the network only sees single pictures. Random groups next to buildings, tight or loose or in a line, cover more.

`fit.py` compares drawn units to real ones right after they were placed, pixel by pixel.

## Side and health

A unit is only marked while it's hurt: by a green to red bar if it's the attacker's, and a purple one if it's the defender's. Heroes always have one, with their level. Unhurt troops of both sides look the same. So the side has to come from more than one picture: a unit the attacker didn't bring is the defender's, one that starts where something was placed is ours, and a bar settles it.

Health is read at the unit's point and is 1 without a bar. In a clump bars cover each other, so there only the average is meant.

## With tracking and cards

Not built yet, meant for the bot:

- The cards say how many of each unit are on the field at most. If there are more answers, the weakest go.
- `track.rs` knows where groups can have got to since the last look. An answer far from any is a building or a tree.
- A unit keeps its name and side over several looks. One picture in which an explosion hides it doesn't matter.

## Scoring

`score_units.py` on real pictures labeled by hand (`$COC_DATA/units/real`): how many units are found within 0.6 tiles, how many answers are right, how many of the found ones have the right name and side, how far the counts are off, and the health of those with bars. Pictures from the generator aren't used for scoring.
