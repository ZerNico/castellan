// Night Witches behind something that draws the fire: the hero, and others from FRONT if there
// are any. Made for six to eight Night Witches, or half of them with P.E.K.K.A.s.
const BEHIND = 2.5; // seconds between the front and the witches
const WIDTH = 5; // tiles from the first witch to the last

// Of the calmer half of the sides, the one closest to the hall.
const [hall = battle.buildings[0]] = battle.find("Builder Hall", "OTTOs Outpost");
const calm = battle.sides.slice(0, Math.ceil(battle.sides.length / 2));
const [start = battle.closest(hall)] = calm.sort((a, b) => distance(a, hall) - distance(b, hall));

const deploy = (camps: Camp[], width: number) => {
  const places = battle.spread(start, width, camps.length);
  camps.forEach((camp, i) => battle.deploy(camp, places[i]));
};
const FRONT = ["Power PEKKA", "Raged Barbarian"];
const isFront = (camp: Camp) => camp.hero || FRONT.includes(camp.unit);
deploy(battle.ready().filter(isFront), WIDTH);
battle.wait(BEHIND);
deploy(battle.ready(), WIDTH);

// What works only once isn't back in the second village, and happens anyway when a troop falls.
// Heroes start over there, so nothing of theirs is saved for it.
const nearlyDone = () => battle.buildings.length <= 3;
battle.every(0.5, () => {
  for (const camp of battle.fighting().filter((one) => one.usable)) {
    const hurt = camp.health < 40;
    if (camp.hero && (camp.charges === 3 || hurt || nearlyDone())) battle.ability(camp);
    if (camp.ability === "once" && battle.village === 2 && camp.health < 70) battle.ability(camp);
    if (camp.ability === "again") battle.ability(camp);
  }
});
