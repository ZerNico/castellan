// Night Witches behind a few strong troops that take the hits. Made for a Boxer Giant, two Power
// P.E.K.K.A.s and five Night Witches, and works with Night Witches alone, too.
const FRONT = ["Boxer Giant", "Power PEKKA", "Raged Barbarian"];
const BEHIND = 2; // seconds between them and the others
const WIDTH = 12; // tiles from the first to the last
const LATE = 12; // seconds after landing until everyone uses what works only once

// Where the fewest defenses reach, and of those the furthest from the hall: the outer buildings
// fall first, and everyone is still there when it gets hard.
const [hall = battle.buildings[0]] = battle.find("Builder Hall", "OTTOs Outpost");
const [start = battle.closest(hall)] = [...battle.sides].sort(
  (a, b) => a.danger - b.danger || distance(b, hall) - distance(a, hall),
);

const landed = new Map<number, number>();
const deploy = (camps: Camp[], width: number) => {
  const places = battle.spread(start, width, camps.length);
  camps.forEach((camp, i) => {
    battle.deploy(camp, places[i]);
    landed.set(camp.card, battle.time);
  });
};
deploy(
  battle.ready().filter((camp) => camp.hero || FRONT.includes(camp.unit)),
  WIDTH,
);
battle.wait(BEHIND);
deploy(battle.ready(), WIDTH);

// Heroes start over in the second village, so nothing of theirs is saved for it.
const nearlyDone = () => battle.buildings.length <= 3;
battle.every(0.5, () => {
  for (const camp of battle.fighting().filter((one) => one.usable)) {
    if (camp.hero) {
      if (camp.charges === 3 || camp.health < 40 || nearlyDone()) battle.ability(camp);
    } else if (camp.ability === "once") {
      const fights = battle.time - (landed.get(camp.card) ?? 0);
      if (fights > LATE || camp.health < 50) battle.ability(camp);
    } else if (camp.ability === "again") {
      battle.ability(camp);
    }
  }
});
