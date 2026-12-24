"""Finds what lightning hit and when, and so the order in which it takes equally
near buildings. In every base that's always the same, but nothing shows it before
the attack. For `attacks.py`, which uses both if this ran before:

    python training/attacks.py ../data/loop/attack-*
    python training/bolts.py ../data/loop/attack-*       # writes data/sim/attack-*/bolts.json
    python training/attacks.py ../data/loop/attack-*

A building that's hit glows blue, and 0.13 s later the next one does. bolts.json
has under "order" the tiles of all buildings that were chosen or passed over, first
ones first, and under "hits" [ms, x, y] like in sim.json, "shift" away from base.json.
Attacks without an Electro Dragon get none.
"""

import json
import sys
from math import dist, hypot
from pathlib import Path

import cv2
import numpy as np

import zone
from attacks import OUT
from gen.assets import building_types

# Share of a building that glows, and what a new glow must stay under before.
GLOWS, DARK = 0.35, 0.21
# Seconds between two jumps, how far one goes from a building's middle, and how
# many buildings a bolt hits.
JUMP, REACH, DEPTH = 0.133, 3.05, 5


def hits(folder: Path, sim: dict, places) -> list[tuple[float, int]]:
    """When which building was hit, in seconds after the first landing."""
    grid, (a0, b0) = zone.Grid(*sim["grid"]), sim["shift"]
    boxes = []
    for x, y, n in places:
        cx, cy = grid.screen(x + n / 2 - a0, y + n / 2 - b0)
        w = grid.t * 0.55 * n / 3
        boxes.append([int(cx - w), int(cy - 0.75 * w), int(cx + w), int(cy + 0.75 * w)])
    boxes = np.array(boxes)
    video, out, lit = cv2.VideoCapture(str(folder / "battle.h264")), [], np.ones(len(places), bool)
    for at in map(int, (folder / "pictures.txt").read_text().split()):
        if at > sim["zero"] + sim["truth"]["end"] or not video.grab():
            break
        if at < sim["zero"]:
            continue
        blue, green, red = np.moveaxis(video.retrieve()[1].astype(np.int16), 2, 0)
        glow = (blue > 215) & (red > 55) & (red < 200) & (blue - red > 55) & (blue - green > 35)
        total = cv2.integral(glow.astype(np.uint8))
        h, w = glow.shape
        x0, y0, x1, y1 = (np.clip(boxes[:, k], 0, w if k % 2 == 0 else h) for k in range(4))
        area = np.maximum((x1 - x0) * (y1 - y0), 1)
        share = (total[y1, x1] - total[y0, x1] - total[y1, x0] + total[y0, x0]) / area
        out += [((at - sim["zero"]) / 1000, int(i)) for i in np.flatnonzero((share > GLOWS) & ~lit)]
        lit = (share > GLOWS) | (lit & (share > DARK))
    return out


def read(folder: Path) -> dict:
    file = OUT / folder.name / "sim.json"
    sim = json.loads(file.read_text())
    kinds = building_types()
    built = [b for b in sim["base"]["buildings"] if b["type"] != "Wall"]
    places = [(b["x"], b["y"], kinds[b["type"]].size if b["type"] in kinds else 3) for b in built]
    fell = {i: t / 1000 for t, i in sim["truth"]["destroyed"]}
    middle = lambda i: (places[i][0] + places[i][2] / 2, places[i][1] + places[i][2] / 2)

    def gap(i, j):
        (x, y), (a, b, n) = middle(i), places[j]
        return hypot(max(a - x, 0, x - a - n), max(b - y, 0, y - b - n))

    found, used, wins, sure = hits(folder, sim, places), set(), {}, []
    for n, (at, first) in enumerate(found):
        if n in used:
            continue
        chain = [(at, first)]
        while len(chain) < DEPTH:
            before, last = chain[-1]
            late = lambda t: abs(t - before - JUMP) < 0.045
            nexts = [m for m, (t, i) in enumerate(found) if m not in used and late(t) and i not in [c[1] for c in chain] and gap(last, i) <= REACH]
            if len(nexts) != 1:
                break
            used.add(nexts[0])
            chain.append(found[nexts[0]])
        # Two could be by chance.
        if len(chain) < 3:
            continue
        sure += [[round(t * 1000), *places[i][:2]] for t, i in chain]
        for k in range(1, len(chain)):
            (_, last), (t, took) = chain[k - 1], chain[k]
            past = {c[1] for c in chain[:k]}
            open_ = [i for i in range(len(places)) if i not in past and fell.get(i, 1e9) > t - 0.05]
            if min(gap(last, i) for i in open_) == gap(last, took):
                for i in open_:
                    if i != took and gap(last, i) == gap(last, took):
                        wins[took, i] = wins.get((took, i), 0) + 1

    # First ones first. If a misread hit contradicts, the more frequent one counts.
    before = {(a, b) for (a, b), n in wins.items() if n > wins.get((b, a), 0)}
    left, out = sorted({i for pair in before for i in pair}), []
    while left:
        best = min(left, key=lambda i: sum((j, i) in before for j in left))
        left.remove(best)
        out.append(list(places[best][:2]))
    return {"order": out, "hits": sorted(sure), "shift": sim["shift"]}


if __name__ == "__main__":
    for arg in sys.argv[1:]:
        folder = Path(arg)
        sim = OUT / folder.name / "sim.json"
        if not sim.exists() or '"Electro Dragon"' not in sim.read_text():
            continue
        found = read(folder)
        (OUT / folder.name / "bolts.json").write_text(json.dumps(found))
        print(folder.name, len(found["hits"]), "hits,", len(found["order"]), "buildings in order", flush=True)
