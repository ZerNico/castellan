"""Random villages that look like real ones: the Town Hall and defenses in
walled compartments in the middle, collectors, camps and huts outside."""

import math
import random
from dataclasses import dataclass, replace

import numpy as np

from .assets import MAP, building_types, town_hall_counts

# Usually left outside the walls.
OUTSIDE = {
    "Gold Mine", "Elixir Collector", "Dark Elixir Drill", "Army Camp", "Barracks", "Dark Barracks",
    "Builders Hut", "Laboratory", "Spell Factory", "Dark Spell Factory", "Siege Workshop", "Pet House",
    "Blacksmith", "Hero Hall", "Helper Hut", "BOBs Hut", "Crafting Station", "Squad Barracks",
    "Guardian Building", "Communications mast",
}


# What each of these is merged from.
MERGED = {
    "Ricochet Cannon": {"Cannon": 2}, "Multi Archer Tower": {"Archer Tower": 2}, "Multi Gear Tower": {"Cannon": 1, "Archer Tower": 1},
    "Super Wizard Tower": {"Wizard Tower": 2}, "Firecracker Tower": {"Archer Tower": 1, "Scattershot": 1},
}


@dataclass
class Placed:
    type: str
    level: int
    x: int
    y: int
    size: int
    export: str
    base: str


def _level(levels, th, rng):
    """A level the Town Hall allows: usually near the top like real players,
    sometimes any, so every level shows up in the data."""
    ok = [lv for lv in levels if lv.th <= th]
    if not ok:
        return None
    if rng.random() < 0.3:
        return rng.choice(ok)
    i = len(ok) - 1 - min(int(rng.expovariate(1.2)), len(ok) - 1)
    return ok[i]


def merge(counts: dict[str, int], rng: random.Random) -> dict[str, int]:
    """Turns old defenses into the ones they merge into. Most players have
    done all of it, some are still on their way."""
    out = dict(counts)
    done = 1.0 if rng.random() < 0.7 else rng.random()
    for name, parts in MERGED.items():
        n = sum(rng.random() < done for _ in range(counts.get(name, 0)))
        while n and any(out.get(k, 0) < n * v for k, v in parts.items()):
            n -= 1
        if name in counts:
            out[name] = n
        for k, v in parts.items():
            if n:
                out[k] -= n * v
    return out


def generate(th: int, rng: random.Random) -> list[Placed]:
    types = building_types()
    # The table counts every building but the Town Hall itself.
    counts = merge(town_hall_counts()[th], rng)
    if th >= 17:
        # The Town Hall takes in the Eagle Artillery.
        counts["Eagle Artillery"] = 0
    counts = {"Town Hall": 1, **counts}
    grid = np.zeros((MAP, MAP), dtype=np.int8)  # 0 free, 1 building, 2 wall line
    out: list[Placed] = []

    want: list[tuple[str, object]] = []
    for name, n in counts.items():
        t = types[name]
        if t.cls == "Wall" or name.startswith("BB "):
            continue
        for _ in range(n):
            lv = types["Town Hall"].levels[th - 1] if name == "Town Hall" else _level(t.levels, th, rng)
            if lv:
                want.append((name, lv))
    if th >= 11 and "Crafting Station" not in counts and "Crafting Station" in types and rng.random() < 0.7:
        want.append(("Crafting Station", types["Crafting Station"].levels[0]))
    if "Clan Castle" not in counts:
        # New players find it in ruins.
        ruin = types["Clan Castle"].levels[0]
        want.append(("Clan Castle", replace(ruin, level=0, export="alliance_castle_lvl1_broken")))
    inner = [w for w in want if w[0] not in OUTSIDE]
    outer = [w for w in want if w[0] in OUTSIDE]

    # Walled core, split into compartments 5 to 9 tiles wide.
    area = sum(types[n].size ** 2 for n, _ in inner)
    side = max(10, min(36, int(math.sqrt(area) * rng.uniform(1.3, 1.6)) + 2))
    x0 = (MAP - side) // 2 + rng.randint(-2, 2)
    y0 = (MAP - side) // 2 + rng.randint(-2, 2)

    def cuts(lo, hi):
        xs, x = [lo], lo
        while hi - x > 10:
            x += rng.randint(5, 9)
            xs.append(x)
        return xs + [hi]

    xs, ys = cuts(x0, x0 + side), cuts(y0, y0 + side)
    wall_tiles = set()
    for x in xs:
        wall_tiles |= {(x, y) for y in range(y0, y0 + side + 1)}
    for y in ys:
        wall_tiles |= {(x, y) for x in range(x0, x0 + side + 1)}
    wall_tiles = {(x, y) for x, y in wall_tiles if 0 <= x < MAP and 0 <= y < MAP}
    for x, y in wall_tiles:
        grid[y, x] = 2

    def fits(x, y, s):
        return 0 <= x and 0 <= y and x + s <= MAP and y + s <= MAP and not grid[y:y + s, x:x + s].any()

    def put(name, lv, x, y):
        s = types[name].size
        grid[y:y + s, x:x + s] = 1
        out.append(Placed(name, lv.level, x, y, s, lv.export, lv.base))

    cx, cy = x0 + side / 2, y0 + side / 2
    # Town Hall first, closest to the middle; big buildings before small ones.
    inner.sort(key=lambda w: (w[0] != "Town Hall", -types[w[0]].size))
    for name, lv in inner:
        s = types[name].size
        spread = 1.5 if name == "Town Hall" else side / 3
        for _ in range(400):
            x = int(round(rng.gauss(cx, spread) - s / 2))
            y = int(round(rng.gauss(cy, spread) - s / 2))
            if x0 < x and y0 < y and x + s <= x0 + side and y + s <= y0 + side and fits(x, y, s):
                put(name, lv, x, y)
                break
        else:
            outer.append((name, lv))

    # Everything else around the walls, nearer is likelier.
    outer.sort(key=lambda w: -types[w[0]].size)
    for name, lv in outer:
        s = types[name].size
        for _ in range(2000):
            r = side / 2 + rng.uniform(1, 9)
            a = rng.uniform(0, 2 * math.pi)
            x = int(round(cx + r * math.cos(a) * rng.uniform(0.8, 1.2) - s / 2))
            y = int(round(cy + r * math.sin(a) * rng.uniform(0.8, 1.2) - s / 2))
            if fits(x, y, s):
                put(name, lv, x, y)
                break
        else:
            spots = [(x, y) for x in range(MAP) for y in range(MAP) if fits(x, y, s)]
            if spots:
                put(name, lv, *rng.choice(spots))

    # Walls on the compartment lines, as many as the Town Hall allows. Inner
    # lines go first when there are too many.
    walls = types["Wall"]
    n_walls = counts.get("Wall", 0)
    free = [(x, y) for x, y in wall_tiles if grid[y, x] == 2]
    border = [p for p in free if p[0] in (x0, x0 + side) or p[1] in (y0, y0 + side)]
    rest = [p for p in free if p not in set(border)]
    rng.shuffle(rest)
    keep = (border + rest)[:n_walls]
    main = _level(walls.levels, th, rng)
    other = _level(walls.levels, th, rng)
    for x, y in keep:
        lv = main if rng.random() < 0.8 else other
        out.append(Placed("Wall", lv.level, x, y, 1, lv.export, ""))
    return out
