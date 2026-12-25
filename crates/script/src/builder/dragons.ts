// Baby Dragons far apart, because each one alone does double damage. Beta Minions first take out
// what shoots into the air and stands outside: their first shots reach further.
// Made for five or six Baby Dragons and two or three Beta Minions.
const APART = 3.5; // tiles between two dragons
const SNIPE = 4; // seconds the minions have for that

// Where the fewest defenses reach into the air.
const byDanger = (a: Place, b: Place) => battle.danger(a, "air") - battle.danger(b, "air");
const [start = battle.edge[0]] = [...battle.sides].sort(byDanger);

const minions = battle.ready("Beta Minion");
if (minions.length > 0) {
  const [target = start] = battle.defenses
    .filter((one) => one.air)
    .sort((a, b) => distance(a, start) - distance(b, start));
  const from = battle.closest(target);
  minions.forEach((camp) => battle.deploy(camp, from));
  battle.wait(SNIPE);
}
const dragons = battle.ready().filter((camp) => !camp.hero);
const places = battle.spread(start, APART * (dragons.length - 1), dragons.length);
dragons.forEach((camp, i) => battle.deploy(camp, places[i]));

// The hero follows once they draw the fire.
battle.wait(2);
for (const hero of battle.ready()) battle.deploy(hero, start);

// What works only once isn't back in the second village. Heroes start over there, so nothing of
// theirs is saved for it.
const nearlyDone = () => battle.buildings.length <= 3;
battle.every(0.5, () => {
  for (const camp of battle.fighting().filter((one) => one.usable)) {
    const [hurt, dying] = [camp.health < 40, camp.health < 20];
    if (camp.hero && (camp.charges === 3 || hurt || nearlyDone())) battle.ability(camp);
    if (camp.ability === "once" && (battle.village === 2 ? hurt : dying)) battle.ability(camp);
    if (camp.ability === "again") battle.ability(camp);
  }
});
