"""Turns recorded attacks into input for the battle simulator, together with
what really happened, for `coc-battle compare`.

    python training/recording.py RECORDING...     # writes data/sim/RECORDING/sim.json and sim.png

Recordings themselves stay as they are. What was read into them before there was
a folder for it is still used. `attacks.py` reads the newer `attack-*`.

`sim.json` is a scenario (see docs/battle.md) plus `truth`. Times count from the
first deployed troop. Look at `sim.png`: it shows what was read over the frame.
A `fix.json` in the new folder or the recording corrects it: {"remove": [[a, b]], "add": [[type,
level, a, b]]}, with walls as type "Wall". "fell": [[a, b], ...] says which
buildings fell, in order, and "deploy": [ms, ...] when the troops landed. Tiles
are the ones of events.json.
"""

import json
import os
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import cv2
import numpy as np
from scipy.optimize import linear_sum_assignment

import loot
import verify
import zone
from gen.assets import ROOT, building_types

# The camera always looks at the same place, so this puts tile (0, 0) of the
# detected grid on the simulator's map. Good to a tile, from the map's edges.
OFFSET = (23, 22)
# What mines and collectors hold by level.
FULL = (1000, 2000, 3000, 5000, 10000, 20000)
SIDES = ((0, 1), (1, 0), (0, -1), (-1, 0))
PERCENT = (1150, 515, 1250, 565)
COUNT = (150, 584, 206, 622)
OUT = Path(os.environ.get("CASTELLAN_SIM", ROOT / "sim"))


def result(folder: Path, name: str) -> Path:
    """Where to write something about a recording."""
    out = OUT / folder.name
    out.mkdir(parents=True, exist_ok=True)
    return out / name


def known(folder: Path, name: str) -> Path:
    """Where to read it, older results are in the recording."""
    new = OUT / folder.name / name
    return new if new.exists() else folder / name


class Numbers:
    """Percent, loot and troops left on battle frames."""

    def __init__(self, frame):
        self.T = loot.load()
        self.digits = {k[6:]: (self.T[k], self.T[k + "_m"]) for k in self.T if k.startswith("digit_") and len(k) == 7}
        self.layout = loot.locate(frame, self.T)

    def number(self, g, strip, scale, least):
        v, _ = loot.read_row(g, strip, self.digits, scale, least)
        return int(v) if v else None

    def read(self, frame):
        g = loot.gray(frame)
        values, _ = loot.read(frame, self.layout, self.T)
        have = [int(values[k]) if values.get(k) else None for k in self.layout.rows]
        return have, self.number(g, PERCENT, 1.72, 0.72), self.number(g, COUNT, 1.32, 0.62)


def steady(series, rising):
    """[(t, value)] of the changes in a noisy series that only goes one way. A
    value counts once the next readings agree with it or are past it."""
    out = []
    series = [(t, v) for t, v in series if v is not None]
    for i, (t, v) in enumerate(series):
        later = [w for _, w in series[i + 1 : i + 4]]
        past = [w >= v if rising else w <= v for w in later]
        if later and not all(past):
            continue
        if not out or (v > out[-1][1] if rising else v < out[-1][1]):
            out.append((t, v))
    return out


def likeness(a, b):
    a, b = (v.astype(np.float32).ravel() for v in (a, b))
    a, b = a - a.mean(), b - b.mean()
    return float((a @ b) / (np.linalg.norm(a) * np.linalg.norm(b) + 1e-6))


def patch(frame, grid, a, b, size):
    """The middle of a building on screen."""
    x, y = grid.screen(a + size / 2, b + size / 2)
    r = grid.t * size * 0.3
    part = frame[max(0, int(y - r)) : max(0, int(y + r * 0.7)), max(0, int(x - r)) : max(0, int(x + r))]
    # Empty if it's outside of the picture.
    return cv2.GaussianBlur(part, (0, 0), 1.5) if part.size else part


def outside(spot, footprints):
    """The game also takes taps a little inside the no-deploy zone, so those
    move to its edge."""
    x, y = spot
    for a, b, n in footprints:
        gaps = [(x - a + 1, (a - 1.01, y)), (a + n + 1 - x, (a + n + 1.01, y)), (y - b + 1, (x, b - 1.01)), (b + n + 1 - y, (x, b + n + 1.01))]
        if min(g for g, _ in gaps) >= 0:
            x, y = min(gaps)[1]
    return x, y


def detect(folders):
    """Buildings on the first frame without hint text, because the text hides
    some while scouting, and on the last one. Kept in det.json."""
    todo = [f for f in folders if not known(f, "det.json").exists()]
    if not todo:
        return
    from PIL import Image

    from detect import DATA, Detector

    find = Detector(str(DATA / "models/det6_epoch2.pth"), device="cpu")
    for folder in todo:
        start = next(e["t"] for e in json.loads((folder / "events.json").read_text()) if e["what"] == "deploy")
        fight = [f for f in sorted(folder.glob("[0-9]*.jpg")) if float(f.stem) > start]
        first = next(f for f in fight if not zone.text_mask(cv2.imread(str(f))).any())
        last = next((f for f in fight if float(f.stem) > start + 2 and not running(cv2.imread(str(f)), float(f.stem) - start)), fight[-1])
        last = fight[max(0, fight.index(last) - 1)]
        out = [[f.name, find(Image.open(f).convert("RGB"), 0.4)] for f in (first, last)]
        result(folder, "det.json").write_text(json.dumps(out))


def running(frame, since):
    """Whether the clock still runs, `since` seconds after the first troop. It
    jumps to 0s when a battle ends, which is narrower than anything over 9s. It
    blinks red at the end, so only the red counts."""
    across = np.nonzero((frame[40:72, 575:710, 2] > 225).sum(0) > 2)[0]
    return len(across) > 0 and (since > 170 or across[-1] - across[0] > 45)


def read(folder: Path) -> str:
    cv2.setNumThreads(1)
    events = json.loads((folder / "events.json").read_text())
    fix = json.loads(known(folder, "fix.json").read_text()) if known(folder, "fix.json").exists() else {}
    base = next(e for e in events if e["what"] == "base")
    grid, origin, state = zone.Grid(*base["grid"]), base["origin"], np.array(base["zone"])
    scout = cv2.imread(str(folder / "scout.png"))
    frames = [(float(f.stem), cv2.imread(str(f))) for f in sorted(folder.glob("[0-9]*.jpg"))]

    notes = []
    times = [t for t, _ in frames]
    if max(b - a for a, b in zip(times, times[1:])) > 2.4:
        # The game stands still as well then, so no time can be trusted.
        result(folder, "sim.json").unlink(missing_ok=True)
        return f"{folder.name}: skipped, the machine stalled"

    # Numbers over time. Loot vanishes from the screen when the battle ends.
    numbers = Numbers(scout)
    if not known(folder, "numbers.json").exists():
        result(folder, "numbers.json").write_text(json.dumps([(t, *numbers.read(f)) for t, f in frames]))
    seen = json.loads(known(folder, "numbers.json").read_text())
    end = max(t for t, have, _, _ in seen if all(v is not None for v in have))
    first = events[1]["t"] + 2
    end = min([end] + [t for t, f in frames if t > first and not running(f, t - first + 2)])
    seen = [s for s in seen if s[0] <= end]
    fighting = [(t, f) for t, f in frames if t <= end]
    left = steady([(t, n if n is not None and n <= 20 else None) for t, _, _, n in seen], False)
    percent = steady([(t, p if p is not None and p <= 100 else None) for t, _, p, _ in seen if t > events[1]["t"] + 1], True)
    amounts = [steady([(t, have[i]) for t, have, _, _ in seen], False) for i in range(len(numbers.layout.rows))]

    # Buildings and walls, from the scouting frame and the first one without hint text.
    (name, late), (_, after) = json.loads(known(folder, "det.json").read_text())
    clear = cv2.imread(str(folder / name))
    found = [(k, a, b) for k, a, b, _ in base["buildings"]]
    kinds = {k: t.size for k, t in building_types().items()}
    near = lambda p, q: abs(p[1] + kinds[p[0]] / 2 - q[1] - kinds[q[0]] / 2) < 1.6 and abs(p[2] + kinds[p[0]] / 2 - q[2] - kinds[q[0]] / 2) < 1.6
    for k, a, b, _ in zone.snap(grid, [(k, (x0 + x1) / 2, (y0 + y1) / 2) for k, p, (x0, y0, x1, y1) in late if p > 0.6 and k in kinds], kinds):
        if not any(near((k, a, b), f) for f in found):
            found.append((k, a, b))
            notes.append(f"found later: {k} {a},{b}")
    looks = [verify.levels(im, grid, found) for im in (scout, clear)]
    best = [min((m for m in ms if m), key=lambda m: m.rest, default=None) for ms in zip(*looks)]
    buildings = {(a, b): (k, m.level if m else None, round(m.rest, 2) if m else None) for (k, a, b), m in zip(found, best)}
    removed = {tuple(t) for t in fix.get("remove", [])}
    added = {(a, b): (k, level, 0.0) for k, level, a, b in fix.get("add", [])}
    # A Clan Castle in ruins isn't a target and doesn't count.
    buildings = {k: v for k, v in buildings.items() if k not in removed and not (v[1] == 0 and v[2] < 0.6)}
    buildings |= {k: v for k, v in added.items() if v[0] != "Wall"}
    size = {k: building_types()[v[0]].size for k, v in buildings.items()}
    hall = next((v[1] for v in buildings.values() if v[0] == "Town Hall"), 99)
    used = {(a + i, b + j) for (a, b), s in size.items() for i in range(s) for j in range(s)}
    text = zone.text_mask(scout)

    def hinted(a, b):
        """The hint text hides whether the tile is in the zone."""
        x, y = (int(v) for v in grid.screen(a + 0.5, b + 0.5))
        return 0 < x < text.shape[1] and 0 < y < text.shape[0] and text[y, x]

    inside = cv2.dilate((state == zone.BLOCKED).astype(np.uint8), np.ones((3, 3), np.uint8)) > 0
    a0, b0 = min(t[0] for t in used) - 12, min(t[1] for t in used) - 12
    a1, b1 = max(t[0] for t in used) + 12, max(t[1] for t in used) + 12
    tiles = [(a, b) for a in range(a0, a1) for b in range(b0, b1) if (a, b) not in used and (inside[a - origin[0], b - origin[1]] or hinted(a, b))]
    hud = zone.hud_mask(*scout.shape[:2])

    def on_screen(a, b):
        x, y = (round(v) for v in grid.screen(a + 0.5, b + 0.5))
        return 0 <= x < hud.shape[1] and 0 <= y < hud.shape[0] and not hud[y, x]

    tiles = [t for t in tiles if on_screen(*t)]
    walls = {}

    def next_to_walls():
        return [t for t in tiles if t not in walls and any((t[0] + i, t[1] + j) in walls for i, j in SIDES)]

    # The second round goes along the found ones, for levels that are rare here.
    for look in (tiles, None, None):
        for im in (scout, clear):
            for t, (level, rest) in verify.walls(im, grid, look or next_to_walls(), hall).items():
                if t not in walls or rest < walls[t][1]:
                    walls[t] = (level, rest)
    # Weaker matches count where they join walls: without dead ends, only the
    # pieces between two walls are left.
    weak = {}
    for im in (scout, clear):
        for t, (level, rest) in verify.walls(im, grid, tiles, hall, 1.25).items():
            if t not in walls and (t not in weak or rest < weak[t][1]):
                weak[t] = (level, rest)
    both = weak.keys() | walls.keys()
    blocks = [{(a, b), (a + 1, b), (a, b + 1), (a + 1, b + 1)} for a, b in both]
    thick = set().union(*(b for b in blocks if b <= both))
    weak = {t: v for t, v in weak.items() if t not in thick}
    while dead := [t for t in weak if sum((t[0] + i, t[1] + j) in weak.keys() | walls.keys() for i, j in SIDES) < 2]:
        weak = {t: v for t, v in weak.items() if t not in dead}
    walls |= weak
    walls = {t: v for t, v in walls.items() if t not in removed} | {t: (v[1], 0.0) for t, v in added.items() if v[0] == "Wall"}
    # Gone at the end: walls whose place looks different than before.
    last = fighting[-1][1]
    broken = [t for t in walls if likeness(patch(clear, grid, *t, 1), patch(last, grid, *t, 1)) < 0.5]

    # Destroyed: looks different at the end. When: from where on it looks more
    # like the end than like the start. The percentage says the exact moment.
    count = len(buildings)
    steps = [p for p in percent if p[1] > 0]
    fell, destroyed = [], []
    final = np.median([f for _, f in fighting[-5:]], 0).astype(np.uint8)
    for k, s in size.items():
        first = clear if patch(np.dstack([text.astype(np.uint8) * 255] * 3), grid, *k, s).any() else scout
        old, new = patch(first, grid, *k, s), patch(final, grid, *k, s)
        views = [patch(f, grid, *k, s) for _, f in fighting]
        gone = [likeness(v, new) > likeness(v, old) for v in views]
        # The best split into before and after.
        score = np.cumsum([0] + [-1 if g else 1 for g in gone])
        fell.append((likeness(old, new), fighting[min(int(score.argmax()), len(fighting) - 1)][0], k))
    # What the detector still finds at the end stands.
    stands = [(k, *grid.tile((x0 + x1) / 2, (y0 + y1) / 2)) for k, p, (x0, y0, x1, y1) in after]
    fell = [
        (like + 1.5 * any(k == buildings[t][0] and abs(t[0] + size[t] / 2 - a) < 1 and abs(t[1] + size[t] / 2 - b) < 1 for k, a, b in stands), at, t)
        for like, at, t in fell
    ]
    # Each step goes to the building that changed most right then.
    marks = [t for i, (t, p) in enumerate(steps) for _ in range(round(p * count / 100) - round((steps[i - 1][1] if i else 0) * count / 100))]
    cost = np.array([[like + 0.4 * max(0, abs(t - mark - 0.7) - 0.5) for like, t, _ in fell] for mark in marks]).reshape(len(marks), len(fell))
    for i, j in zip(*linear_sum_assignment(cost)):
        destroyed.append((marks[i], fell[j][2]))
        others = np.delete(cost[i], [n for n, f in enumerate(fell) if f[2] in {k for _, k in destroyed}])
        if cost[i, j] > 0.9 or len(others) and others.min() < cost[i, j] + 0.1:
            notes.append(f"check: {buildings[fell[j][2]][0]} at {marks[i]:.1f}, cost {cost[i, j]:.2f}, next {others.min():.2f}")
    if "fell" in fix:
        destroyed = list(zip(marks, map(tuple, fix["fell"])))
    odd = [p for _, p in steps if min(abs(p - 100 * n / count) for n in range(count + 1)) > 0.99]
    if odd:
        notes.append(f"{odd}% fit no whole building out of {count}")

    # When each troop landed: from the count, which skips values when two land between frames.
    spots = [tuple(s) for e in events if e["what"] == "deploy" for s in e["tiles"]]
    lands, before = [], (left[0][0], left[0][1])
    for t, n in left[1:]:
        for k in range(before[1] - n):
            lands.append(t if before[1] - n == 1 else before[0] + (t - before[0]) * (k + 1) / (before[1] - n))
        before = (t, n)
    if "deploy" in fix:
        lands = [ms / 1000 for ms in fix["deploy"]]
    spots = [outside(s, [(*k, n) for k, n in size.items()] + [(*t, 1) for t in walls]) for s in spots]
    if len(lands) != len(spots):
        notes.append(f"{len(lands)} troops landed, {len(spots)} spots tapped")
    zero = lands[0]

    def ms(t):
        return round((t - zero) * 1000)

    ids = {k: i for i, k in enumerate(buildings)}
    placed = [{"type": v[0], "level": max(1, v[1] or 1), "x": a + OFFSET[0], "y": b + OFFSET[1]} for (a, b), v in buildings.items()]
    placed += [{"type": "Wall", "level": v[0], "x": a + OFFSET[0], "y": b + OFFSET[1]} for (a, b), v in sorted(walls.items())]
    kinds = list(numbers.layout.rows)
    # The Clan Castle pays a share of its treasury on top, all at once.
    for t, k in destroyed:
        if buildings[k][0] == "Clan Castle":
            paid = {n: sum(a[1] - b[1] for a, b in zip(s, s[1:]) if abs(b[0] - t) < 0.7) for n, s in zip(kinds, amounts)}
            placed[ids[k]]["loot"] = paid
    out = {
        "base": {"buildings": placed, "loot": {k: s[0][1] for k, s in zip(kinds, amounts)}},
        "army": {"town_hall": 2, "troops": [{"name": "Barbarian", "level": 1, "count": len(spots)}]},
        "plan": [{"at": max(0, ms(t)), "do": "deploy", "unit": "Barbarian", "x": round(a + OFFSET[0], 2), "y": round(b + OFFSET[1], 2)} for t, (a, b) in zip(lands, spots)],
        "truth": {
            "percent": percent[-1][1] if percent else 0,
            "end": ms(end),
            "taken": {k: [[ms(t), s[0][1] - v] for t, v in s] for k, s in zip(kinds, amounts)},
            "destroyed": [[ms(t), ids[k]] for t, k in destroyed],
            "walls_broken": [[a + OFFSET[0], b + OFFSET[1]] for a, b in broken],
        },
    }
    result(folder, "sim.json").write_text(json.dumps(out))

    im = cv2.resize(clear, None, fx=1.5, fy=1.5, interpolation=cv2.INTER_CUBIC)

    def outline(a, b, s, color):
        p = np.array([grid.screen(a + i, b + j) for i, j in ((0, 0), (s, 0), (s, s), (0, s))]) * 1.5
        cv2.polylines(im, [np.rint(p).astype(int)], True, color, 1, cv2.LINE_AA)
        return p[0]

    for (a, b), (level, _) in walls.items():
        outline(a, b, 1, (0, 0, 255) if (a, b) in broken else (255, 0, 255))
    when = {k: ms(t) / 1000 for t, k in destroyed}
    for (a, b), (k, level, rest) in buildings.items():
        x, y = outline(a, b, size[a, b], (0, 0, 255) if (a, b) in when else (255, 255, 0))
        text = f"{level} {when[a, b]:.1f}s" if (a, b) in when else str(level)
        y += size[a, b] * grid.t * 0.75
        for color, w in (((0, 0, 0), 3), ((255, 255, 255), 1)):
            cv2.putText(im, text, (int(x) - 14, int(y)), 0, 0.5, color, w, cv2.LINE_AA)
    for i, (a, b) in enumerate(spots):
        x, y = (v * 1.5 for v in grid.screen(a, b))
        cv2.putText(im, str(i), (int(x), int(y)), 0, 0.4, (0, 255, 255), 1, cv2.LINE_AA)
    cv2.imwrite(str(result(folder, "sim.png")), im[90:900, 300:1600])

    for name, k, i in (("Gold Mine", "gold", 0), ("Elixir Collector", "elixir", 1)):
        # Town Hall 2 attacks, so each level more pays 10 or 20% more.
        full = sum(FULL[max(1, v[1] or 1) - 1] for v in buildings.values() if v[0] == name) * {1: 0.8, 2: 1.0, 3: 1.1, 4: 1.2}.get(hall, 1.5) / 2
        if full > amounts[i][0][1] + 5:
            notes.append(f"full {name}s would hold {full:.0f} {k}, only {amounts[i][0][1]} are there")
    unsure = [f"{k} {a},{b} level {level} rest {rest}" for (a, b), (k, level, rest) in buildings.items() if rest is None or rest > 0.6]
    gone = ", ".join(f"{buildings[k][0]} {ms(t) / 1000:.1f}" for t, k in destroyed)
    return "\n  ".join([f"{folder.name}: {count} buildings, {len(walls)} walls ({len(broken)} broken), {out['truth']['percent']}%, ends {ms(end) / 1000:.1f}", f"destroyed: {gone}", *[f"unsure: {u}" for u in unsure], *notes])


if __name__ == "__main__":
    ready = [Path(f) for f in sys.argv[1:] if (Path(f) / "result.png").exists() and (Path(f) / "events.json").exists()]
    detect(ready)
    with ProcessPoolExecutor(3) as pool:
        for line in pool.map(read, ready):
            print(line)
