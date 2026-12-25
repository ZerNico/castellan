// The strong ones go first and take the hits, everyone else shoots over their heads.
// Made for five Power P.E.K.K.A.s and three Cannon Carts. Boxer Giants can lead as well.
const FRONT = ["Power PEKKA", "Boxer Giant"];
const BEHIND = 3; // seconds between them and the others
const WIDTH = 6; // tiles from the first to the last

// Of the calmer half of the sides, the one closest to the hall.
const [hall = battle.buildings[0]] = battle.find("Builder Hall", "OTTOs Outpost");
const calm = battle.sides.slice(0, Math.ceil(battle.sides.length / 2));
const [start = battle.closest(hall)] = calm.sort((a, b) => distance(a, hall) - distance(b, hall));

const deploy = (camps: Camp[]) => {
  const places = battle.spread(start, WIDTH, camps.length);
  camps.forEach((camp, i) => battle.deploy(camp, places[i]));
};
deploy(battle.ready().filter((camp) => camp.hero || FRONT.includes(camp.unit)));
battle.wait(BEHIND);
deploy(battle.ready());

// What works only once isn't back in the second village, and happens anyway when a troop falls.
// Heroes start over there, so nothing of theirs is saved for it.
const nearlyDone = () => battle.buildings.length <= 3;
battle.every(0.5, () => {
  for (const camp of battle.fighting().filter((one) => one.usable)) {
    const hurt = camp.health < 40;
    if (camp.hero && (camp.charges === 3 || hurt || nearlyDone())) battle.ability(camp);
    // Deep in the base the explosion hits the most.
    if (camp.ability === "once" && battle.village === 2 && camp.health < 60) battle.ability(camp);
    if (camp.ability === "again") battle.ability(camp);
  }
});
