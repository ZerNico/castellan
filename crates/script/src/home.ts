// Giants open on the side of the Town Hall, everyone else follows them.
const [hall] = battle.find("Town Hall");
const start = battle.closest(hall ?? battle.buildings[0]);

const place = (unit: string, width: number) =>
  battle.deploy(unit, battle.spread(start, width, battle.left(unit)));

if (battle.left("Giant")) {
  place("Giant", 6);
  battle.wait(4);
}
for (const { name, kind, count } of battle.army) {
  if (count && kind !== "spell") place(name, 10);
}

// Spells go where most units are, one after the other.
for (const { name, kind, count } of battle.army) {
  if (kind !== "spell") continue;
  for (let i = 0; i < count; i++) {
    battle.waitUntil(() => battle.groups.length > 0, 10);
    const [group] = battle.groups;
    if (group) battle.cast(name, group);
    battle.wait(6);
  }
}
