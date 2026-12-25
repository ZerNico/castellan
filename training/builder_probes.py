"""Which target every unit picked first in recorded battles of the Builder Base, and which one the
simulator picks for the same unit on the same base. The game marks it with a crosshair: a building,
or the wall if the unit goes through one.

    python builder_probes.py [tuning|held|all] [-v]

What the crosshairs say is kept in `probes.json` next to `sim.json`, see `builder.py`.
"""

import json
import subprocess
import sys
import tempfile
from collections import Counter
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import cv2
import numpy as np

import zone
from builder import OUT, WALL
from gen.assets import ROOT, building_types

# When to look before and after a landing, in ms, and where. New crosshairs take a moment to settle,
# and the ones of the units before stay for some seconds.
BEFORE, AFTER, AREA = (-300, 60), (450, 850), (100, 70, 1180, 575)
# How well it has to fit, and how far its middle may be from a building's, in tiles.
FIT, NEAR = 0.5, 1.3
PROGRAM = Path(__file__).resolve().parents[1] / "target/release/coc-battle"


def orange(image: np.ndarray) -> np.ndarray:
    b, g, r = (image[..., k].astype(int) for k in range(3))
    return ((r > 215) & (g > 75) & (g < 175) & (b < 70)).astype(np.float32)


def shape() -> np.ndarray:
    """The crosshair: a flat ring with four ticks. It's always the same size on the screen."""
    y, x = np.mgrid[-17:18, -21:22].astype(np.float32)
    ring = abs(np.hypot(x, y / 0.75) - 12.5) < 1.2
    ticks = (abs(x) < 2) & (abs(y) > 5) & (abs(y) < 15) | (abs(y) < 1.5) & (abs(x) > 7) & (abs(x) < 19)
    return (ring | ticks).astype(np.float32)


def crosshairs(name: str) -> dict:
    """For each landing, by its place in the plan: the middles of the crosshairs around it, right
    before and once a new one has settled, as [x, y] on the screen."""
    keep = OUT / name / "probes.json"
    if keep.exists() and keep.stat().st_mtime > (OUT / name / "read.json").stat().st_mtime:
        return {int(n): v for n, v in json.loads(keep.read_text()).items()}
    read = json.loads((OUT / name / "read.json").read_text())
    folder = ROOT / "loop/builder" / f"builder-{name}"
    stamps = [int(t) for t in (folder / "pictures.txt").read_text().split()]
    lands = {n: read["zero"] + m["at"] for n, m in enumerate(read["plan"]) if m["do"] == "deploy"}
    video, seen, mark = cv2.VideoCapture(str(folder / "battle.h264")), {n: [[], []] for n in lands}, shape()
    left, top, right, bottom = AREA
    for t in stamps:
        if not video.grab() or t > max(lands.values()) + AFTER[1]:
            break
        now = [(n, k) for n, at in lands.items() for k, (a, b) in enumerate((BEFORE, AFTER)) if at + a <= t <= at + b]
        if now:
            lit = cv2.dilate(orange(video.retrieve()[1][top:bottom, left:right]), np.ones((2, 2), np.uint8))
            fit = cv2.matchTemplate(lit, mark, cv2.TM_CCOEFF_NORMED)
            peaks = (fit > FIT) & (fit >= cv2.dilate(fit, np.ones((15, 15), np.uint8)))
            for y, x in np.argwhere(peaks):
                for n, k in now:
                    seen[n][k].append([int(x) + left + mark.shape[1] // 2, int(y) + top + mark.shape[0] // 2])
    keep.write_text(json.dumps(seen))
    return seen


def picked(scenario: dict) -> tuple[float, float] | None:
    """The middle of what a single unit is after once it landed."""
    with tempfile.TemporaryDirectory() as folder:
        file, film = Path(folder) / "one.json", Path(folder) / "one.js"
        file.write_text(json.dumps(scenario))
        subprocess.run([PROGRAM, "run", file, "--replay", film], cwd=PROGRAM.parents[2], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=True)
        replay = json.loads(film.read_text().split("=", 1)[1].rstrip().rstrip(";"))
    for frame in replay["frames"]:
        for unit, _, _, _, to in frame["units"]:
            if not replay["units"][unit]["defends"] and to and frame["t"] >= 300:
                return tuple(to)
    return None


def one(name: str) -> list:
    """[unit, real target, simulated target, what's wrong] for each landing that can be read."""
    cv2.setNumThreads(1)
    read, sizes = json.loads((OUT / name / "read.json").read_text()), building_types()
    grid, (dx, dy) = zone.Grid(*read["grid"]), read["shift"]
    things = read["base"]["buildings"]
    fell = {j: t for t, j in read["truth"]["destroyed"]}
    count = sum(b["type"] != WALL for b in things)
    broken = {i: t for t, i in read["truth"]["walls"]}
    middle = lambda b: (b["x"] + sizes[b["type"]].size / 2, b["y"] + sizes[b["type"]].size / 2)
    out = []
    for n, (before, after) in crosshairs(name).items():
        move = read["plan"][n]
        card = read["cards"][move["card"]]
        stands = [k for k in range(len(things)) if (fell if k < count else broken).get(k, 1 << 40) > move["at"] + 300]
        far = lambda k, at: max(abs(middle(things[k])[0] - at[0]), abs(middle(things[k])[1] - at[1]))

        def on(marks) -> Counter:
            found = Counter()
            for x, y in marks:
                a, b = grid.tile(x, y)
                k = min(stands, key=lambda k: far(k, (a + dx, b + dy)))
                found[k] += far(k, (a + dx, b + dy)) < (NEAR if k < count else 0.8)
            return +found

        # Without a new one, it's one of those that are there.
        new = [k for k, times in on(after).items() if times > 1 and k not in on(before)]
        real = new or [k for k, times in on(after).items() if times > 1]
        # A Tesla that's still hidden in the simulation can't be picked there.
        if not real or len(new) > 1 or any(things[k]["type"] == "BB Hidden Tesla" for k in real):
            continue
        hero = card["name"] in ("BB Battle Machine", "BB Battle Copter")
        army = {"hero": card, "camps": []} if hero else {"hero": None, "camps": [card]}
        scenario = {"base": {"villages": [{"buildings": [things[k] for k in stands]}]}, "army": army, "plan": [{"at": 0, "do": "deploy", "card": 0, "x": move["x"], "y": move["y"]}]}
        to = picked(scenario)
        chosen = min(stands, key=lambda k: far(k, to)) if to else None
        told = lambda k: None if k is None else (things[k]["type"][3:], things[k]["x"], things[k]["y"])
        out.append((name, card["name"][3:], round(move["at"] / 1000, 1), (move["x"], move["y"]), chosen in real, [told(k) for k in real], told(chosen), bool(new)))
    return out


if __name__ == "__main__":
    half = next((a for a in sys.argv[1:] if a != "-v"), "all")
    split = dict(line.split() for line in (OUT / "split.txt").read_text().splitlines())
    names = [f.parent.name for f in sorted(OUT.glob("*/read.json")) if half in ("all", split.get(f.parent.name))]
    with ProcessPoolExecutor(3) as pool:
        found = [p for some in pool.map(one, names) for p in some]
    right, all_ = Counter(), Counter()
    for name, unit, at, spot, same, real, chosen, new in found:
        all_[unit] += 1
        right[unit] += same
        if not same and "-v" in sys.argv:
            print(f"{name} {at:5} s {unit:18} at {spot} real {real} simulated {chosen}{'' if new else ' (not a new crosshair)'}")
    for unit, n in sorted(all_.items()):
        print(f"{unit:18} {right[unit]:3} of {n:3} pick the same")
    print(f"{'all':18} {sum(right.values()):3} of {sum(all_.values()):3}, {100 * sum(right.values()) / max(1, sum(all_.values())):.0f}%")
    # An old crosshair can still be the one of the unit before.
    fresh = [p[4] for p in found if p[7]]
    print(f"{'new crosshairs':18} {sum(fresh):3} of {len(fresh):3}, {100 * sum(fresh) / max(1, len(fresh)):.0f}%")
