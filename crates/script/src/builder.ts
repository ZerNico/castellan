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
while (battle.fighting().length > 0) {
  for (const camp of battle.fighting().filter((one) => one.usable)) {
    const now = camp.hero ? camp.charges === 3 || camp.health < 30 : camp.health < 60;
    // Switching to the other way to fight isn't always better.
    if (now && camp.ability !== "switch") battle.ability(camp);
  }
  battle.wait(0.5);
}
