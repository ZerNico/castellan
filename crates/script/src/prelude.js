// Makes what `battle.d.ts` promises from the few things the bot can do.
{
  // Their own, because a script could replace them.
  const { parse, stringify } = JSON;
  const ask = globalThis.ASK;
  delete globalThis.ASK;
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

  globalThis.battle = Object.freeze({
    get army() {
      return call("army");
    },
    get buildings() {
      return call("buildings");
    },
    get groups() {
      return call("groups");
    },
    get time() {
      return call("time");
    },
    get damage() {
      return call("damage");
    },
    edge,
    deploy(unit, at, count) {
      const places = list(at).map(place);
      const all = count === undefined ? places : Array.from({ length: count }, (_, i) => places[i % places.length]);
      if (all.length) call("deploy", { unit, at: all });
    },
    cast: (spell, at) => void call("cast", { spell, at: place(at) }),
    ability: (hero) => void call("ability", { hero }),
    wait: (seconds) => void call("wait", { seconds: Math.max(0, Number(seconds) || 0) }),
    waitUntil(what, seconds) {
      const end = battle.time + seconds;
      while (!what()) {
        if (battle.time >= end) return false;
        battle.wait(0.5);
      }
      return true;
    },
    end: () => call("end"),
    find: (...names) => battle.buildings.filter(({ name }) => names.includes(name)),
    left: (unit) => battle.army.find(({ name }) => name === unit)?.count ?? 0,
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
  });
}
