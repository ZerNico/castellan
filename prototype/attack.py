"""Plans a farming attack on a scouted base: which edge to attack and where to
put each troop.

Loot buildings near the edge pull, defenses that reach there push away. Troops
go on tiles the zone map knows to be free, right outside the no-deploy zone,
spread along the edge the way a player taps them.

    python prototype/attack.py CHECKPOINT FRAME...   # draws plans into /tmp/plan_*.png
"""

import math
import random
import sys
from dataclasses import dataclass, replace
from pathlib import Path

import cv2
import numpy as np

sys.path[:0] = [str(Path(__file__).parent), str(Path(__file__).resolve().parents[1] / "training")]
import verify  # noqa: E402
import zone  # noqa: E402
from gen.assets import _rows, building_types  # noqa: E402

LOOT = {"Gold Mine": 1.0, "Elixir Collector": 1.0, "Dark Elixir Drill": 1.6, "Gold Storage": 1.4, "Elixir Storage": 1.4,
        "Dark Elixir Storage": 2.0, "Town Hall": 0.8, "Clan Castle": 0.2}
DANGER = {"Cannon": 1.0, "Archer Tower": 1.0, "Mortar": 1.3, "Wizard Tower": 2.0, "Hidden Tesla": 1.6, "Bomb Tower": 1.6,
          "X-Bow": 2.0, "Inferno Tower": 2.5, "Eagle Artillery": 1.0, "Scattershot": 3.0, "Monolith": 3.0}


@dataclass
class Building:
    type: str
    a: int
    b: int
    size: int

    @property
    def center(self):
        return self.a + self.size / 2, self.b + self.size / 2


@dataclass
class Base:
    frame: np.ndarray
    grid: zone.Grid
    buildings: list[Building]
    state: np.ndarray
    origin: tuple[int, int]


def ranges() -> dict[str, float]:
    """How far each defense shoots, in tiles."""
    out = {}
    for r in _rows("buildings"):
        if r.get("Name") and r.get("AttackRange"):
            out[r["Name"]] = int(r["AttackRange"]) / 100
    return out


def read_base(frame: np.ndarray, detections) -> Base | None:
    """`detections` as (type, score, box) from training/detect.py."""
    types = building_types()
    # The hint text hides what's under it, so only near certain finds count there.
    text = zone.text_mask(frame)

    def certain(b):
        part = text[max(0, int(b[1])) : int(b[3]) + 1, max(0, int(b[0])) : int(b[2]) + 1]
        return 0.9 if part.size and part.mean() > 0.3 else 0.6

    sure = [(n, b) for n, s, b in detections if n in types and s > certain(b)]
    boxes = [((b[0] + b[2]) / 2, (b[1] + b[3]) / 2, b[2] - b[0], types[n].size) for n, b in sure]
    grid = zone.fit_grid(frame, boxes)
    if grid is None:
        return None
    buildings = [Building(n, a, b, s) for n, a, b, s in zone.snap(grid, [(n, x, y) for (n, _), (x, y, _, _) in zip(sure, boxes)], {k: t.size for k, t in types.items()})]
    state, origin, _ = zone.zone_map(frame, grid, [(b.a, b.b, b.size) for b in buildings])
    return Base(frame, grid, buildings, state, origin)


def around(base: Base, margin: int = 2, reach: int = 8) -> Base:
    """The base with one block around all buildings and walls as its zone, for
    when the game shows no red line. Wastes a few tiles, but troops can land
    outside it."""
    a0, b0 = base.origin
    lo = [min(getattr(b, k) for b in base.buildings) for k in "ab"]
    hi = [max(getattr(b, k) + b.size for b in base.buildings) for k in "ab"]
    zoned = np.zeros(base.state.shape, np.uint8)

    def fill(a, b, c, d):
        zoned[max(0, a - a0) : max(0, c - a0), max(0, b - b0) : max(0, d - b0)] = 1

    fill(lo[0] - margin, lo[1] - margin, hi[0] + margin, hi[1] + margin)
    # Walls can stand further out. They block one tile around them, too.
    near = [(a, b) for a in range(lo[0] - reach, hi[0] + reach) for b in range(lo[1] - reach, hi[1] + reach)
            if not all(l <= v < h for v, l, h in ((a, lo[0], hi[0]), (b, lo[1], hi[1])))]
    for a, b in verify.walls(base.frame, base.grid, near):
        fill(a - 1, b - 1, a + 2, b + 2)
    state = np.where(base.state == zone.BLOCKED, zone.FREE, base.state)
    state[zoned > 0] = zone.BLOCKED
    return replace(base, state=state)


def edge_tiles(base: Base) -> list[tuple[int, int]]:
    """Free tiles one or two steps outside the main zone where a finger can tap."""
    h, w = base.frame.shape[:2]
    blocked = base.state == zone.BLOCKED
    # Reachable from the outside only: pockets inside the base are no good.
    free = (base.state != zone.BLOCKED).astype(np.uint8)
    _, part = cv2.connectedComponents(np.pad(free, 1, constant_values=1), connectivity=4)
    outside = part[1:-1, 1:-1] == part[0, 0]
    near = cv2.dilate(blocked.astype(np.uint8), np.ones((3, 3), np.uint8)) > 0
    hidden = zone.hud_mask(h, w)
    out = []
    for i, j in np.argwhere(near & outside & (base.state == zone.FREE)):
        a, b = i + base.origin[0], j + base.origin[1]
        x, y = base.grid.screen(a + 0.5, b + 0.5)
        m = int(0.02 * h)
        if m < x < w - m and m < y < h - m and not hidden[int(y) - m : int(y) + m, int(x) - m : int(x) + m].any():
            out.append((int(a), int(b)))
    return out


def score(base: Base, tile, reach: dict[str, float]) -> float:
    """Loot close to the tile minus the defenses that cover it."""
    x, y = tile[0] + 0.5, tile[1] + 0.5
    total = 0.0
    for b in base.buildings:
        # Distance to the building's edge.
        dx = max(b.a - x, 0, x - b.a - b.size)
        dy = max(b.b - y, 0, y - b.b - b.size)
        d = math.hypot(dx, dy)
        total += LOOT.get(b.type, 0) * math.exp(-d / 4)
        if b.type in DANGER:
            total -= 0.35 * DANGER[b.type] * max(0.0, 1 - d / (reach.get(b.type, 9) + 1))
    return total


def plan(base: Base, troops: int, rng: random.Random, groups: int = 2) -> list[list[tuple[float, float]]]:
    """Screen positions for `troops` single taps, in `groups` waves on the best edges."""
    tiles = edge_tiles(base)
    if not tiles:
        return []
    reach = ranges()
    value = {t: score(base, t, reach) for t in tiles}
    out = []
    left = troops
    taken: list[tuple[int, int]] = []
    for g in range(groups):
        n = left if g == groups - 1 else round(troops / groups * rng.uniform(0.85, 1.15))
        n = min(n, left)
        left -= n
        # Later waves start elsewhere, so not everything stands in one splash.
        options = [t for t in tiles if all(math.dist(t, u) > 7 for u in taken)] or tiles
        top = sorted(options, key=lambda t: -value[t])[: max(3, len(options) // 25)]
        start = rng.choice(top)
        taken.append(start)
        near = sorted((t for t in tiles if math.dist(t, start) <= 4.5), key=lambda t: math.dist(t, start))
        # Along the edge from one end to the other and back, like a finger moving.
        (ca, cb) = np.mean(near, 0)
        d = np.array(near, float) - (ca, cb)
        axis = np.linalg.svd(d, full_matrices=False)[2][0] if len(near) > 2 else np.array([1.0, 0.0])
        order = sorted(near, key=lambda t: (t[0] - ca) * axis[0] + (t[1] - cb) * axis[1])
        wave = []
        at = rng.random() * 0.3
        step = rng.uniform(1.2, 2.0) / max(1, n) * rng.choice([-1, 1])
        for _ in range(n):
            at += step * rng.uniform(0.5, 1.5)
            pos = abs((at % 2) - 1)  # back and forth between 0 and 1
            t = order[min(len(order) - 1, int(pos * len(order)))]
            # Anywhere in the tile but its rim.
            wave.append(base.grid.screen(t[0] + rng.uniform(0.2, 0.8), t[1] + rng.uniform(0.2, 0.8)))
        out.append(wave)
    return out


def probe(base: Base, troops: int, rng: random.Random) -> list[list[tuple[float, float]]]:
    """Single troops far apart from each other, to watch what each one does.
    For calibrating the simulator, not for loot."""
    left = edge_tiles(base)
    spots: list[tuple[int, int]] = []
    while left and len(spots) < troops:
        far = max(left, key=lambda t: min((math.dist(t, s) for s in spots), default=rng.random()))
        spots.append(far)
        left.remove(far)
    return [[base.grid.screen(a + 0.5, b + 0.5)] for a, b in spots]


def draw(base: Base, waves) -> np.ndarray:
    vis = zone.draw(base.frame, base.grid, base.state, base.origin, [(b.a, b.b, b.size) for b in base.buildings])
    for wave, color in zip(waves, ((255, 255, 0), (255, 0, 255), (0, 255, 255))):
        for x, y in wave:
            cv2.circle(vis, (round(x), round(y)), 5, color, 2, cv2.LINE_AA)
    return vis


if __name__ == "__main__":
    from PIL import Image

    from detect import Detector

    find = Detector(sys.argv[1], device="cpu")
    for i, f in enumerate(sys.argv[2:]):
        base = read_base(cv2.imread(f), find(Image.open(f).convert("RGB")))
        if base is None:
            print(f, "couldn't read the base")
            continue
        waves = plan(base, 20, random.Random(i))
        cv2.imwrite(f"/tmp/plan_{i}.png", draw(base, waves))
        print(f, len(base.buildings), "buildings", [len(w) for w in waves])
