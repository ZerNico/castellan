// Electro Dragons, or other dragons. One at each end of a wide front clears the edges, so the
// others fly to the middle instead of around the base. They follow as a line, with everyone else.
//
// Made for about 8 Electro Dragons, 8 Balloons, a Stone Slammer, 4 Rage and 3 Freeze. Set the
// Grand Warden to air in the game, a script can't.
const DRAGONS = ["Electro Dragon", "Dragon", "Dragon Rider", "Super Dragon", "Inferno Dragon"];
const FREEZE = ["Inferno Tower", "Scattershot", "Monolith", "Eagle Artillery", "Air Defense", "X-Bow"];

/** Tiles from one end of the front to the other. */
const WIDTH = 32;
/** The most seconds the first two get to clear the edges. */
const FUNNEL = 4;

const { buildings, defenses } = battle;
const [hall = buildings[0]] = battle.find("Town Hall");
const drops = battle.find("Air Defense");

// How much of the way to the Town Hall Air Sweepers blow at.
const swept = (at: Place) => {
  const on = [0.2, 0.4, 0.6].map((part) => ({ x: at.x + (hall.x - at.x) * part, y: at.y + (hall.y - at.y) * part }));
  return on.reduce((sum, one) => sum + battle.swept(one), 0) / on.length;
};

// The way in: short to the Town Hall, past Air Defenses, and with few that shoot there at once.
const cost = (at: Place) => {
  const way = distance(at, hall);
  const passed = drops.filter((one) => distance(at, one) + distance(one, hall) < way + 6);
  const shoot = defenses.filter((one) => one.air && distance(one, at) <= one.range);
  return way - 5 * passed.length + 2 * shoot.length + 4 * swept(at);
};
const ways = battle.edge.filter((_, i) => i % 4 === 0).map((at) => ({ at, cost: cost(at) }));
const start = ways.reduce((a, b) => (b.cost < a.cost ? b : a)).at;
const ends = battle.spread(start, WIDTH, 2);

const line = (name: string, part: number) => {
  const count = battle.left(name);
  if (count) battle.deploy(name, battle.spread(start, WIDTH * part, count));
  battle.wait(0);
};

// The funnel. It's done once half of what's at the edges is gone.
const dragon = DRAGONS.find((name) => battle.left(name) > 3);
if (dragon) {
  battle.deploy(dragon, ends);
  const near = () => battle.buildings.filter((one) => ends.some((end) => distance(end, one) < 6)).length;
  const before = near();
  battle.waitUntil(() => near() <= before / 2, FUNNEL);
}

// The Grand Warden protects the others early. Heroes who are hurt use their ability.
const WARDEN = "Grand Warden";
const attacked = () => battle.fighting(WARDEN).some((one) => battle.danger(one, "air") >= 2);
battle.when(attacked, () => battle.ability(WARDEN));
for (const { name, kind } of battle.army) {
  const hurt = () => battle.heroes.some((one) => one.name === name && one.ready && one.health < 45);
  if (kind === "hero") battle.when(hurt, () => battle.ability(name));
}

// The others. A wait of 0 takes no time, but lets what's above happen in between.
const follow = (name: string) => {
  if (!battle.left(name)) return;
  battle.deploy(name, start);
  battle.wait(0);
};
for (const name of DRAGONS) line(name, 0.75);
follow(WARDEN);
for (const { name, kind } of battle.army) if (kind === "siege") follow(name);
line("Balloon", 0.6);

// Rage where they meet defenses, each a bit further on than the one before.
const raged: Place[] = [];
battle.every(1, () => {
  const group = battle.groups.find((one) => battle.danger(one, "air") >= 2);
  if (!group || !battle.left("Rage")) return;
  const place = battle.ahead(group, 5);
  if (raged.some((one) => distance(one, place) < 5)) return;
  if (battle.cast("Rage", place)) raged.push(place);
});

// Freeze for the worst one that has been shooting at them for a bit, and what's around it. Those
// that shoot far only count close by.
let frozen: Building[] = [];
battle.every(1, () => {
  if (!battle.left("Freeze")) return;
  const { groups } = battle;
  const near = battle.find(...FREEZE).filter(
    (one) =>
      one.busy >= 1.5 &&
      groups.some((group) => distance(one, group) < 9) &&
      !frozen.some((other) => distance(one, other) < 1),
  );
  const [worst] = near.toSorted((a, b) => FREEZE.indexOf(a.name) - FREEZE.indexOf(b.name));
  if (!worst) return;
  const place = battle.cover("Freeze", worst);
  battle.cast("Freeze", place);
  frozen = battle.defenses.filter((one) => distance(one, place) < 3.5);
});

// The heroes, right behind them.
for (const { name, kind } of battle.army) if (kind === "hero") follow(name);
for (const { name, kind } of battle.army) if (kind === "troop") line(name, 1);
