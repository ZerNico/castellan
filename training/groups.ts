// An attack script for the bot that shows how groups spread around buildings, see
// Experiments in docs/battle.md. Each group lands on one spot, away from Mortars.
const mortars = battle.find("Mortar", "Wizard Tower");
const used: Place[] = [];
const near = (at: Place, others: Place[]) => Math.min(30, ...others.map((o) => distance(at, o)));
// Splash is worst, then other groups' places, then other defenses.
const worth = (at: Place) =>
  3 * Math.min(near(at, mortars), 13) + Math.min(near(at, used), 12) - 2 * battle.danger(at, "ground");
const spot = (kinds: string[]) => {
  const goals = battle.buildings.filter((b) => kinds.includes(b.kind));
  const places = (goals.length ? goals : battle.buildings).map((b) => battle.closest(b));
  places.sort((a, b) => worth(b) - worth(a));
  used.push(places[0]);
  return places[0];
};
const group = (unit: string, kinds: string[], seconds: number) => {
  if (!battle.left(unit)) return;
  const at = spot(kinds);
  log(unit, at.x, at.y, "danger", battle.danger(at, "ground"));
  battle.deploy(unit, at, battle.left(unit));
  battle.wait(seconds);
};
group("Barbarian", ["resource", "army", "other"], 40);
group("Goblin", ["resource"], 35);
group("Giant", ["defense"], 45);
group("Archer", ["resource", "army", "other"], 10);
