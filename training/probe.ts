// An attack script for the bot that shows how single troops choose and how a group
// spreads, see Experiments in docs/battle.md.
const around = (n: number, shift: number) => {
  const edge = battle.edge;
  return Array.from({ length: n }, (_, i) => edge[Math.floor(((i + shift) / n) * edge.length) % edge.length]);
};
const one = (unit: string, places: Place[], pause: number) => {
  for (const at of places) {
    if (battle.left(unit) < 1) return;
    try {
      battle.deploy(unit, at, 1);
    } catch (e) {
      log("no place", unit, at.x, at.y);
    }
    battle.wait(pause);
  }
};
// The group first, while everything stands: all on one spot at the safest collector.
const loot = battle.buildings.filter((b) => b.kind === "resource");
loot.sort((a, b) => battle.danger(a, "ground") - battle.danger(b, "ground"));
if (loot.length) {
  battle.deploy("Goblin", battle.closest(loot[0]), battle.left("Goblin"));
  battle.wait(25);
}
one("Giant", around(6, 0.5), 9);
one("Barbarian", around(10, 0.25), 5);
one("Archer", around(10, 0.75), 2);
