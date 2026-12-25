// Electro Dragons
//
// 1. Finds the best place to attack from.
// 2. Two dragons clear both ends of the front first. That's the funnel: the others then fly to the
//    middle of the base instead of around it.
// 3. All others follow in a line.
// 4. Spells and hero abilities are used when they're needed.
//
// Made for about 8 Electro Dragons, 8 Balloons, a Stone Slammer, 4 Rage and 3 Freeze. Other dragons
// work, too. Set the Grand Warden to air in the game, a script can't.

// What you may want to change.

const DRAGONS = ["Electro Dragon", "Dragon", "Dragon Rider", "Super Dragon", "Inferno Dragon"];
/** What Freeze is for, the worst first. */
const FREEZE_TARGETS = [
  "Inferno Tower",
  "Scattershot",
  "Monolith",
  "Eagle Artillery",
  "Air Defense",
  "X-Bow",
];
/** Tiles from one end of the front to the other. */
const FRONT_WIDTH = 32;
/** The most seconds to wait for the funnel. */
const FUNNEL_SECONDS = 4;
/** Heroes use their ability below this health in percent. */
const HERO_HEALTH = 45;

// 1. Where to attack from.

// Looked up once, because the base doesn't change before the first unit lands.
const { buildings, defenses } = battle;
const townHall = battle.find("Town Hall")[0] ?? buildings[0];
const airDefenses = battle.find("Air Defense");

/** How strongly Air Sweepers blow at units on their way to the Town Hall, on average. */
function windOnTheWay(from: Place): number {
  const parts = [0.2, 0.4, 0.6];
  let wind = 0;
  for (const part of parts) {
    wind += battle.swept({
      x: from.x + (townHall.x - from.x) * part,
      y: from.y + (townHall.y - from.y) * part,
    });
  }
  return wind / parts.length;
}

/** How bad a place is to attack from. */
function badness(from: Place): number {
  const way = distance(from, townHall);
  // Air Defenses close to the way get destroyed early, which is good.
  const airDefensesOnTheWay = airDefenses.filter(
    (airDefense) => distance(from, airDefense) + distance(airDefense, townHall) < way + 6,
  );
  const shootRightAway = defenses.filter(
    (defense) => defense.air && distance(defense, from) <= defense.range,
  );
  return (
    way - 5 * airDefensesOnTheWay.length + 2 * shootRightAway.length + 4 * windOnTheWay(from)
  );
}

function findStart(): Place {
  let best = battle.edge[0];
  let least = Infinity;
  // Every fourth place is close enough.
  for (let i = 0; i < battle.edge.length; i += 4) {
    const bad = badness(battle.edge[i]);
    if (bad < least) {
      best = battle.edge[i];
      least = bad;
    }
  }
  return best;
}

const start = findStart();

// Placing takes a moment. After each unit, `battle.wait(0)` lets the bot look whether a spell or an
// ability is needed. It doesn't wait itself.

/** Places all of a unit next to each other, over a part of the front. */
function placeInLine(unit: string, part: number) {
  const count = battle.left(unit);
  if (count > 0) battle.deploy(unit, battle.spread(start, FRONT_WIDTH * part, count));
  battle.wait(0);
}

/** Places one in the middle of the front. */
function placeInMiddle(unit: string) {
  if (battle.left(unit) === 0) return;
  battle.deploy(unit, start);
  battle.wait(0);
}

// 2. The funnel.

const funnelDragon = DRAGONS.find((dragon) => battle.left(dragon) > 3);
if (funnelDragon) {
  const ends = battle.spread(start, FRONT_WIDTH, 2);
  const countAtEnds = () =>
    battle.buildings.filter((building) => ends.some((end) => distance(end, building) < 6)).length;

  battle.deploy(funnelDragon, ends);
  const before = countAtEnds();
  battle.waitUntil(() => countAtEnds() <= before / 2, FUNNEL_SECONDS);
}

// 4. Abilities and spells. They come before the other units, because from here on the bot looks for
//    a good moment all the time.

// The Grand Warden protects the others as soon as they're attacked.
battle.when(
  () => battle.fighting("Grand Warden").some((warden) => battle.danger(warden, "air") >= 2),
  () => battle.ability("Grand Warden"),
);

// Heroes use their ability before they fall.
for (const { name, kind } of battle.army) {
  if (kind !== "hero") continue;
  battle.when(
    () =>
      battle.heroes.some((hero) => hero.name === name && hero.ready && hero.health < HERO_HEALTH),
    () => battle.ability(name),
  );
}

// 3. All others.

for (const dragon of DRAGONS) placeInLine(dragon, 0.75);
placeInMiddle("Grand Warden");
for (const { name, kind } of battle.army) if (kind === "siege") placeInMiddle(name);
placeInLine("Balloon", 0.6);

// Rage a bit ahead of units that are attacked, but not twice in the same place.
const raged: Place[] = [];
battle.every(1, () => {
  if (battle.left("Rage") === 0) return;
  const attacked = battle.groups.find((group) => battle.danger(group, "air") >= 2);
  if (!attacked) return;

  const ahead = battle.ahead(attacked, 5);
  if (raged.some((place) => distance(place, ahead) < 5)) return;
  if (battle.cast("Rage", ahead)) raged.push(ahead);
});

// Freeze for a defense that has been shooting at units for a moment, together with as many others
// as possible.
let frozen: Building[] = [];
battle.every(1, () => {
  if (battle.left("Freeze") === 0) return;
  const { groups } = battle;
  const shooting = battle.find(...FREEZE_TARGETS).filter((defense) => {
    const isClose = groups.some((group) => distance(defense, group) < 9);
    const isFrozen = frozen.some((other) => distance(defense, other) < 1);
    return defense.busy >= 1.5 && isClose && !isFrozen;
  });
  // The worst one comes first in the list above.
  const rank = (defense: Building) => FREEZE_TARGETS.indexOf(defense.name);
  const [worst] = shooting.toSorted((a, b) => rank(a) - rank(b));
  if (!worst) return;

  const place = battle.cover("Freeze", worst);
  battle.cast("Freeze", place);
  frozen = battle.defenses.filter((defense) => distance(defense, place) < 3.5);
});

// Heroes and whoever is left go last, behind the others.
for (const { name, kind } of battle.army) if (kind === "hero") placeInMiddle(name);
for (const { name, kind } of battle.army) if (kind === "troop") placeInLine(name, 1);
