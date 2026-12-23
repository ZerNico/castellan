// Tanks open on the side of the Town Hall and everyone else follows them. Then spells go
// where most units meet defenses, and heroes use their abilities close to the Town Hall.
const TANKS = ["Golem", "Lava Hound", "Ice Golem", "PEKKA", "Yeti", "Giant"];
const DEFENSES = ["Inferno Tower", "Scattershot", "Eagle Artillery", "X-Bow", "Wizard Tower"];
const SIMPLE = ["Archer Tower", "Cannon", "Mortar", "Air Defense", "Hidden Tesla", "Bomb Tower"];
const HELP = ["Rage", "Healing", "Haste"];

const [hall] = battle.find("Town Hall");
const goal: Place = hall ?? battle.buildings[0];
const start = battle.closest(goal);

const place = (unit: string, width: number) => {
  const count = battle.left(unit);
  if (count) battle.deploy(unit, battle.spread(start, width, count));
};

for (const tank of TANKS) place(tank, 8);
battle.wait(3);
for (const { name, kind } of battle.army) if (kind === "troop") place(name, 12);
for (const { name, kind } of battle.army) if (kind === "siege" || kind === "hero") place(name, 4);

const heroes = new Set(battle.army.filter(({ kind }) => kind === "hero").map(({ name }) => name));
let next = 0;
battle.waitUntil(() => battle.fighting().length > 0, 5);

// The bot takes over once this is done or nobody is left.
while (battle.fighting().length) {
  for (const { name, x, y } of battle.fighting()) {
    if (!heroes.has(name)) continue;
    if (distance({ x, y }, goal) < 7 || battle.time > 60) {
      heroes.delete(name);
      battle.ability(name);
    }
  }

  // The largest group that's close to a defense.
  const standing = battle.find(...DEFENSES, ...SIMPLE);
  const fight = battle.groups
    .map((group) => ({ group, near: standing.filter((one) => distance(one, group) < 8) }))
    .find(({ near }) => near.length);
  if (fight && battle.time > next) {
    const { group, near } = fight;
    const help = HELP.find((spell) => battle.left(spell));
    const [worst] = near.filter(({ name }) => DEFENSES.includes(name));
    if (worst && battle.left("Freeze")) {
      battle.cast("Freeze", worst);
      next = battle.time + 4;
    } else if (help) {
      // Units walk on while it works, so it goes a bit ahead of them.
      battle.cast(help, { x: (2 * group.x + near[0].x) / 3, y: (2 * group.y + near[0].y) / 3 });
      next = battle.time + 8;
    }
  }
  battle.wait(1);
}
