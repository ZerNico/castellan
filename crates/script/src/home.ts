// Tanks open on the safest short way to the Town Hall and everyone else follows them. Then
// spells go where most units meet defenses, and heroes use their abilities when they're hurt.
const TANKS = ["Golem", "Lava Hound", "Ice Golem", "PEKKA", "Yeti", "Giant"];
const STRONG = ["Inferno Tower", "Scattershot", "Eagle Artillery", "Monolith", "X-Bow"];
const HELP = ["Rage", "Healing", "Haste"];

// A way that's a tile longer is as bad as one more defense.
const [hall] = battle.find("Town Hall");
const goal = hall ?? battle.buildings[0];
const cost = (side: Side) => side.danger + distance(side, goal);
const [start] = battle.sides.toSorted((a, b) => cost(a) - cost(b));

const place = (unit: string, width: number) => {
  const count = battle.left(unit);
  if (count) battle.deploy(unit, battle.spread(start, width, count));
};

for (const tank of TANKS) place(tank, 8);
battle.wait(3);
for (const { name, kind } of battle.army) if (kind === "troop") place(name, 12);
for (const { name, kind } of battle.army) if (kind === "siege" || kind === "hero") place(name, 4);

for (const { name } of battle.heroes) {
  const hurt = () => battle.heroes.some((hero) => hero.name === name && hero.health < 50);
  battle.when(hurt, () => battle.ability(name));
}

battle.every(8, () => {
  // The largest group that defenses can hit.
  const group = battle.groups.find((one) => battle.danger(one) > 0);
  const help = HELP.find((spell) => battle.left(spell));
  if (group && help) battle.cast(help, battle.ahead(group));
});

battle.every(4, () => {
  const [group] = battle.groups;
  // One close by that has been shooting for a bit, with as many others around it as possible.
  const near = battle.find(...STRONG).filter((one) => group && distance(one, group) < 8);
  const strong = near.find((one) => one.busy >= 2);
  if (strong && battle.left("Freeze")) battle.cast("Freeze", battle.cover("Freeze", strong));
});
