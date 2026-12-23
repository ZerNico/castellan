// The hero goes first on the side of the Builder Hall and draws the fire, the troops
// follow behind.
const [hall] = battle.find("Builder Hall", "OTTOs Outpost");
const start = battle.closest(hall ?? battle.buildings[0]);

const [hero] = battle.ready().filter((camp) => camp.hero);
if (hero) {
  battle.deploy(hero, start);
  battle.wait(1.5);
}
const troops = battle.ready();
const places = battle.spread(start, 6, troops.length);
troops.forEach((camp, i) => battle.deploy(camp, places[i]));

// Troops use their ability once they're hurt, the hero with all three charges.
const used = new Set<number>();
while (battle.fighting().length > 0) {
  for (const camp of battle.fighting()) {
    if (camp.hero) {
      if (camp.charges === 3 || (camp.charges > 0 && camp.health < 30)) battle.ability(camp);
    } else if (camp.ability === "once" && !used.has(camp.card) && camp.health < 60) {
      battle.ability(camp);
      used.add(camp.card);
    }
  }
  battle.wait(0.5);
}
