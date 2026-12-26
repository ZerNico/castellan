// Makes what `home.d.ts` and `builder.d.ts` promise from the few things the bot can do.
// Its value is what has to run after the script.
{
  // Their own, because a script could replace them.
  const { parse, stringify } = JSON;
  const ask = globalThis.ASK;
  delete globalThis.ASK;
  const builder = globalThis.BUILDER;
  delete globalThis.BUILDER;
  let ended = false;
  const call = (what, details = {}) => {
    const { is, wrong, over } = parse(ask(stringify({ what, ...details })));
    ended ||= over === true;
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

  const middle = (places) => ({
    x: places.reduce((sum, { x }) => sum + x, 0) / places.length,
    y: places.reduce((sum, { y }) => sum + y, 0) / places.length,
  });

  // The edge in eight parts, each with the place in its middle.
  const SIDES = 8;
  const NEAR = 8;
  const sides = () => {
    const { buildings } = battle;
    if (!buildings.length) return [];
    const from = middle(buildings);
    const defenses = buildings.filter(({ kind }) => kind === "defense");
    const loot = buildings.filter(({ kind }) => kind === "resource");
    const best = Array.from({ length: SIDES });
    for (const { x, y } of edge) {
      const turn = ((Math.atan2(y - from.y, x - from.x) / (2 * Math.PI) + 1) % 1) * SIDES;
      const side = Math.round(turn) % SIDES;
      const off = Math.abs(turn - Math.round(turn));
      if (!best[side] || off < best[side].off) best[side] = { x, y, off };
    }
    return best
      .filter(Boolean)
      .map(({ x, y }) => ({
        x,
        y,
        danger: defenses.filter((one) => distance(one, { x, y }) <= one.range).length,
        loot: loot.filter((one) => distance(one, { x, y }) < NEAR).length,
      }))
      .sort((a, b) => a.danger - b.danger || b.loot - a.loot);
  };

  // What `when` and `every` asked for. It's looked at while the script waits.
  const rules = [];
  let checking = false;
  const stop = (rule) => {
    const at = rules.indexOf(rule);
    if (at >= 0) rules.splice(at, 1);
  };
  const add = (rule) => {
    rules.push(rule);
    return () => stop(rule);
  };
  const follow = (rule) => {
    if (rule.what ? !rule.what() : battle.time < rule.next) return;
    if (rule.what) stop(rule);
    try {
      rule.then();
    } finally {
      if (!ended) rule.next = battle.time + rule.seconds;
    }
  };
  const check = () => {
    checking = true;
    try {
      for (const rule of [...rules]) {
        // Another one can have stopped it.
        if (!rules.includes(rule)) continue;
        try {
          follow(rule);
        } catch (problem) {
          if (ended) throw problem;
          // The others go on. One that always goes wrong is only told about once.
          if (!rule.wrong) {
            const { message = String(problem), stack = "" } = problem ?? {};
            call("problem", { text: String(message), stack: String(stack) });
          }
          rule.wrong = true;
        }
      }
    } finally {
      checking = false;
    }
  };
  /** Looks whether it's time for a rule, between two things the script does. */
  const react = () => {
    if (rules.length && !checking) check();
  };

  const get = (what) => ({ enumerable: true, get: () => call(what) });
  const camps = (state, unit) =>
    battle.army.filter((camp) => camp.state === state && (unit === undefined || camp.unit === unit));
  const shared = {
    edge,
    wait(seconds) {
      const long = Math.max(0, Number(seconds) || 0);
      if (!long) return react();
      const end = battle.time + long;
      if (!rules.length || checking) return void call("wait", { seconds: end - battle.time });
      check();
      for (let rest = end - battle.time; rest > 0; rest = end - battle.time) {
        call("wait", { seconds: Math.min(rest, 0.5) });
        check();
      }
    },
    when: (what, then) => add({ what, then }),
    every: (seconds, then) => add({ seconds, then, next: 0 }),
    waitUntil(what, seconds) {
      const end = battle.time + seconds;
      while (!what()) {
        const rest = end - battle.time;
        if (rest <= 0) return false;
        battle.wait(Math.min(rest, 0.5));
      }
      return true;
    },
    find: (...names) => battle.buildings.filter(({ name }) => names.includes(name)),
    closest: (to) => nearest(edge, to),
    danger: (at, to) =>
      battle.defenses.filter((one) => distance(one, at) <= one.range && (to === undefined || one[to])).length,
    ahead(from, tiles = 3) {
      const next = battle.buildings.toSorted((a, b) => distance(a, from) - distance(b, from)).slice(0, 3);
      if (!next.length) return place(from);
      const to = middle(next);
      const part = Math.min(1, tiles / (distance(from, to) || 1));
      return { x: from.x + (to.x - from.x) * part, y: from.y + (to.y - from.y) * part };
    },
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
  // An Air Sweeper blows this far to each side.
  const BLOWS = Math.cos((60 * Math.PI) / 180);
  // This many land before the next look at the rules.
  const PART = 5;
  const MOST = 500;
  const units = (unit) => call("units").filter(({ name }) => unit === undefined || name === unit);
  const home = {
    swept: (at) =>
      battle.find("Air Sweeper").filter((one) => {
        const far = distance(one, at);
        const { facing } = one;
        const ahead = facing && (at.x - one.x) * facing.x + (at.y - one.y) * facing.y;
        return far <= one.range && (!facing || ahead >= BLOWS * far);
      }).length,
    deploy(unit, at, count) {
      const places = list(at).map(place);
      if (count !== undefined && !(count >= 0)) throw new Error("That isn't a count");
      if (!places.length) return 0;
      const length = Math.min(Math.floor(count ?? places.length), MOST);
      const all = Array.from({ length }, (_, i) => places[i % places.length]);
      let landed = 0;
      while (all.length) {
        const some = all.splice(0, rules.length && !checking ? PART : MOST);
        landed += call("deploy", { unit, at: some });
        react();
        if (all.length && !home.left(unit)) break;
      }
      return landed;
    },
    cast: (spell, at) => call("cast", { spell, at: place(at) }),
    cover(spell, target, others = battle.defenses) {
      const square = (one) => ({ ...place(one), size: one.size ?? 0 });
      return call("cover", { spell, target: square(target), others: others.map(square) });
    },
    ability: (hero) => call("ability", { hero }),
    end: () => call("end"),
    units,
    // Its name before version 0.4.
    fighting: units,
    left: (unit) => battle.army.reduce((sum, { name, count }) => sum + (name === unit ? count : 0), 0),
  };
  const away = {
    deploy(camp, at) {
      const landed = call("place", { card: camp.card, at: place(at) });
      react();
      return landed;
    },
    ability: (camp) => call("tap", { card: camp.card }),
    ready: (unit) => camps("ready", unit),
    fighting: (unit) => camps("fighting", unit),
    units: (of) =>
      call("units").filter(({ name, card }) => of === undefined || (typeof of === "object" ? card === of.card : name === of)),
  };
  const asked = ["army", "buildings", "time", "damage", "groups", ...(builder ? ["village"] : ["heroes", "loot"])];
  const made = {
    defenses: () => battle.buildings.filter(({ kind }) => kind === "defense"),
    sides,
    timeLeft: () => call("time_left"),
  };
  if (!builder) {
    const halls = call("buildings").filter(({ kind }) => kind === "hall").length;
    made.stars = () => {
      const { damage, buildings } = battle;
      const hall = halls > 0 && !buildings.some(({ kind }) => kind === "hall");
      return Number(damage >= 50) + Number(hall || damage === 100) + Number(damage === 100);
    };
  }
  const battle = Object.defineProperties(
    { ...shared, ...(builder ? away : home) },
    Object.fromEntries([
      ...asked.map((what) => [what, get(what)]),
      ...Object.entries(made).map(([what, make]) => [what, { enumerable: true, get: make }]),
    ]),
  );
  globalThis.battle = Object.freeze(battle);

  // Rules go on as long as someone fights. After the last one fell they can still send others, and
  // everyone can be out of sight for a moment.
  const ALONE = 5;
  const finish = () => {
    let fought = battle.time;
    while (rules.length && battle.time - fought < ALONE) {
      battle.wait(1);
      const fights = builder ? battle.fighting().length : battle.heroes.length;
      if (fights || battle.units().length) fought = battle.time;
    }
  };
  // oxlint-disable-next-line no-unused-expressions
  finish;
}
