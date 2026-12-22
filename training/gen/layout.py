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


OUTSIDE_BUILDER = {
    "BB Gold Mine", "BB Elixir Collector", "BB Gold Storage", "BB Elixir Storage", "BB Gem Mine", "BB Army Camp",
    "BB Reinforcement Camp", "BB Star Laboratory", "BB Barracks", "BB Clock Tower", "BB Healing Hut", "BB BOB Control",
    "BB Builders Hut", "BB Battle Machine Altar", "BB Battle Copter Altar",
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
    level = lambda: _level(types["Wall"].levels, th, rng)
    return arrange(want, "Town Hall", OUTSIDE, "Wall", counts.get("Wall", 0), level, rng)


def generate_builder(hall: int, stage: int, rng: random.Random) -> list[Placed]:
    """One of the two villages of a Builder Base. Players decide what stands in which."""
    types = building_types()
    counts = {k: v for k, v in town_hall_counts()[hall].items() if k.startswith("BB ")}
    middle = "BB OTTOs Outpost" if stage == 2 else "BB Builder Hall"
    halls = types[middle].levels
    want: list[tuple[str, object]] = [(middle, halls[min(hall, len(halls)) - 1])]
    for name, n in counts.items():
        if name not in types or types[name].cls == "Wall":
            continue
        # With a second village about half is in the other one.
        half = hall >= 6 and n > 1 or stage == 2
        for _ in range(n):
            lv = _level(types[name].levels, hall, rng)
            if lv and rng.random() < (0.6 if half else 0.95):
                want.append((name, lv))
    walls = types["BB Wall"].levels
    level = lambda: _level(walls, hall, rng) or walls[0]
    return arrange(want, middle, OUTSIDE_BUILDER, "BB Wall", min(100, counts.get("BB Wall", 0)), level, rng, 4)


def arrange(want, middle: str, outside: set[str], wall: str, n_walls: int, wall_level, rng: random.Random, edge: int = 0) -> list[Placed]:
    """Places buildings and walls. `edge` is how many tiles along the map's border don't belong to it."""
    types = building_types()
    grid = np.zeros((MAP, MAP), dtype=np.int8)  # 0 free, 1 building, 2 wall line
    out: list[Placed] = []
    inner = [w for w in want if w[0] not in outside]
    outer = [w for w in want if w[0] in outside]

    # Walled core, split into compartments 5 to 9 tiles wide.
    area = sum(types[n].size ** 2 for n, _ in inner)
    side = max(10, min(36 - 3 * edge, int(math.sqrt(area) * rng.uniform(1.15 if edge else 1.3, 1.45 if edge else 1.6)) + 2))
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
        return edge <= x and edge <= y and x + s <= MAP - edge and y + s <= MAP - edge and not grid[y:y + s, x:x + s].any()

    def put(name, lv, x, y):
        s = types[name].size
        grid[y:y + s, x:x + s] = 1
        out.append(Placed(name, lv.level, x, y, s, lv.export, lv.base))

    cx, cy = x0 + side / 2, y0 + side / 2
    # The hall first, closest to the middle; big buildings before small ones.
    inner.sort(key=lambda w: (w[0] != middle, -types[w[0]].size))
    for name, lv in inner:
        s = types[name].size
        spread = 1.5 if name == middle else side / 3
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

    # Walls on the compartment lines, as many as the hall allows. Inner
    # lines go first when there are too many.
    free = [(x, y) for x, y in wall_tiles if grid[y, x] == 2]
    border = [p for p in free if p[0] in (x0, x0 + side) or p[1] in (y0, y0 + side)]
    rest = [p for p in free if p not in set(border)]
    rng.shuffle(rest)
    keep = (border + rest)[:n_walls]
    main, other = wall_level(), wall_level()
    for x, y in keep:
        lv = main if rng.random() < 0.8 else other
        out.append(Placed(wall, lv.level, x, y, 1, lv.export, ""))
    return out
