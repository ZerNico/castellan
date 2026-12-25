// Cannon Carts clear both sides, then Power P.E.K.K.A.s go through the middle with the hero.
// Made for four to six Power P.E.K.K.A.s and two to four Cannon Carts.
const SIDES = 12; // tiles from the first cart to the last
const MIDDLE = 5; // the same for the P.E.K.K.A.s
const OPEN = 6; // seconds the carts have for the buildings outside

const [hall = battle.buildings[0]] = battle.find("Builder Hall", "OTTOs Outpost");
const start = battle.closest(hall);
const deploy = (camps: Camp[], width: number) => {
  const places = battle.spread(start, width, camps.length);
  camps.forEach((camp, i) => battle.deploy(camp, places[i]));
};

const carts = battle.ready("Cannon Cart");
if (carts.length > 0) {
  deploy(carts, SIDES);
  battle.wait(OPEN);
}
deploy(battle.ready(), MIDDLE);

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

// Once nothing is close any more, carts shoot further as mortars.
battle.when(
  () => battle.time > 25,
  () => {
    for (const cart of battle.fighting("Cannon Cart")) if (cart.usable) battle.ability(cart);
  },
);
