// Much like the bot attacks by itself, to change it: everyone lands on three places where the fewest
// defenses are close. Strong with a Boxer Giant, two Power P.E.K.K.A.s and five Night Witches.
const APART = 0.6; // how far the places at both sides are turned from the middle one, in radians
const CLOSE = 10; // tiles from which on a defense doesn't matter
const LATE = 15; // seconds after landing until everyone uses what works only once

const { buildings, defenses, edge } = battle;
const middle = {
  x: buildings.reduce((sum, one) => sum + one.x, 0) / buildings.length,
  y: buildings.reduce((sum, one) => sum + one.y, 0) / buildings.length,
};
const angle = ({ x, y }: Place) => Math.atan2(y - middle.y, x - middle.x);
const danger = (at: Place) =>
  defenses.reduce((sum, one) => sum + Math.max(0, 1 - distance(one, at) / CLOSE), 0);
const dangers = edge.map(danger);
const start = edge[dangers.indexOf(Math.min(...dangers))];

/** The place of the edge that's turned from the start. */
const turned = (by: number) => {
  const off = (at: Place) => Math.abs(Math.sin((angle(at) - angle(start) - by) / 2));
  return edge.reduce((best, at) => (off(at) < off(best) ? at : best));
};
const places = [start, turned(APART), turned(-APART)];

// The hero is the first of them and draws the fire.
const landed = new Map<number, number>();
battle.ready().forEach((camp, i) => {
  battle.deploy(camp, places[i % places.length]);
  landed.set(camp.card, battle.time);
  if (camp.hero) battle.wait(1);
});

battle.every(0.5, () => {
  for (const camp of battle.fighting().filter((one) => one.usable)) {
    const fights = battle.time - (landed.get(camp.card) ?? 0);
    if (camp.hero ? camp.charges === 3 || camp.health < 30 : camp.ability === "again") {
      battle.ability(camp);
    } else if (camp.ability === "once" && (camp.health < 50 || fights > LATE)) {
      battle.ability(camp);
    }
  }
});
