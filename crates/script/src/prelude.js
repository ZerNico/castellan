// Makes what `home.d.ts` and `builder.d.ts` promise from the few things the bot can do.
{
  // Their own, because a script could replace them.
  const { parse, stringify } = JSON;
  const ask = globalThis.ASK;
  delete globalThis.ASK;
  const builder = globalThis.BUILDER;
  delete globalThis.BUILDER;
  const call = (what, details = {}) => {
    const { is, wrong } = parse(ask(stringify({ what, ...details })));
    if (wrong !== undefined) throw new Error(wrong);
    return is;
  };
  const list = (at) => (Array.isArray(at) ? at : [at]);
  const place = ({ x, y }) => {
    if (!Number.isFinite(x) || !Number.isFinite(y)) throw new Error("That isn't a place");
    return { x, y };
  };

  globalThis.distance = (a, b) => Math.hypot(a.x - b.x, a.y - b.y);
  globalThis.log = (...what) =>
    void call("log", {
      text: what.map((one) => (typeof one === "string" ? one : stringify(one))).join(" "),
    });

  const edge = call("edge");
  const nearest = (places, to) =>
    places.reduce((a, b) => (distance(b, to) < distance(a, to) ? b : a), places[0]);

  const get = (what) => ({ enumerable: true, get: () => call(what) });
  const camps = (state, unit) =>
    battle.army.filter((camp) => camp.state === state && (unit === undefined || camp.unit === unit));
  const shared = {
    edge,
    wait: (seconds) => void call("wait", { seconds: Math.max(0, Number(seconds) || 0) }),
    waitUntil(what, seconds) {
      const end = battle.time + seconds;
      while (!what()) {
        if (battle.time >= end) return false;
        battle.wait(0.5);
      }
      return true;
    },
    find: (...names) => battle.buildings.filter(({ name }) => names.includes(name)),
    closest: (to) => nearest(edge, to),
    spread(around, width, count) {
      const from = nearest(edge, around);
      const near = edge.filter((one) => distance(one, from) <= width / 2);
      // Along the direction they stretch in most.
      const far = near.reduce((a, b) => (distance(b, from) > distance(a, from) ? b : a), from);
      const long = distance(far, from) || 1;
      const along = ({ x, y }) => ((x - from.x) * (far.x - from.x) + (y - from.y) * (far.y - from.y)) / long;
      near.sort((a, b) => along(a) - along(b));
      return Array.from({ length: count }, (_, i) => {
        const part = count === 1 ? 0.5 : i / (count - 1);
        return near[Math.round(part * (near.length - 1))];
      });
    },
  };
  const home = {
    deploy(unit, at, count) {
      const places = list(at).map(place);
      const all = count === undefined ? places : Array.from({ length: count }, (_, i) => places[i % places.length]);
      if (all.length) call("deploy", { unit, at: all });
    },
    cast: (spell, at) => void call("cast", { spell, at: place(at) }),
    ability: (hero) => void call("ability", { hero }),
    end: () => call("end"),
    fighting: (unit) => call("fighting").filter(({ name }) => unit === undefined || name === unit),
    left: (unit) => battle.army.find(({ name }) => name === unit)?.count ?? 0,
  };
  const away = {
    deploy: (camp, at) => void call("place", { card: camp.card, at: place(at) }),
    ability: (camp) => void call("tap", { card: camp.card }),
    ready: (unit) => camps("ready", unit),
    fighting: (unit) => camps("fighting", unit),
  };
  const asked = ["army", "buildings", "time", "damage", ...(builder ? ["village"] : ["groups", "heroes"])];
  const battle = Object.defineProperties(
    { ...shared, ...(builder ? away : home) },
    Object.fromEntries(asked.map((what) => [what, get(what)])),
  );
  globalThis.battle = Object.freeze(battle);
}
