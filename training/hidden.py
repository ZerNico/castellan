"""Finds what a base only shows during the attack: buildings behind the buttons
at the bottom, and Hidden Teslas once they come up. For `attacks.py`, which adds
them to the base if this ran before:

    python training/hidden.py ../data/loop/attack-*      # writes data/sim/attack-*/hidden.json
    python training/attacks.py ../data/loop/attack-*

Needs the building detector and takes about 10 s for each attack. hidden.json has
[[type, level, a, b, from]], tiles like in base.json and `from` in ms like in
pictures.txt.
"""

import json
import sys
from collections import defaultdict
from pathlib import Path

import cv2
import numpy as np
from PIL import Image

import verify
import zone
from attacks import OUT, events
from detect import DATA, Detector
from gen.assets import MAP, building_types

# Every so many pictures get looked at, about one per second.
EVERY = 15
# The cards cover everything below, and half a building is easy to misread.
CARDS = 572
SURE = 0.9


def find(folder: Path, detector) -> list:
    keep = OUT / folder.name / "base.json"
    (x, y, t), known, _, _ = json.loads(keep.read_text())
    grid, kinds = zone.Grid(x, y, t), building_types()
    size = {k: v.size for k, v in kinds.items()}
    tiles = lambda a, b, n: {(a + i, b + j) for i in range(n) for j in range(n)}
    used = set().union(*(tiles(*at, size[v[0]]) for at, v in known))
    hall = next((v[1] for _, v in known if v[0] == "Town Hall" and v[2] < 0.6), 99)
    times = [int(v) for v in (folder / "pictures.txt").read_text().split()]
    # Results after the battle cover the base.
    start, last = events(folder)[1][0]["at"], json.loads((OUT / folder.name / "sim.json").read_text())
    last = last["zero"] + last["truth"]["end"]
    video, seen, looks = cv2.VideoCapture(str(folder / "battle.h264")), defaultdict(list), {}
    for i, now in enumerate(times):
        if now > last or not video.grab():
            break
        if i % EVERY or now < start:
            continue
        frame = video.retrieve()[1]
        for kind, sure, (x0, y0, x1, y1) in detector(Image.fromarray(frame[..., ::-1]), 0.4):
            if kind not in size or (y0 + y1) / 2 > CARDS:
                continue
            ((_, a, b, n),) = zone.snap(grid, [(kind, (x0 + x1) / 2, (y0 + y1) / 2)], size)
            if tiles(a, b, n) & used:
                continue
            seen[kind, a, b].append((sure, now))
            if len(looks.setdefault((kind, a, b), [])) < 5 and sure > SURE:
                looks[kind, a, b].append(frame)
    found = []
    # What's seen most often is right, others on the same tiles are mistakes.
    for (kind, a, b), hits in sorted(seen.items(), key=lambda s: -len(s[1])):
        n = size[kind]
        good = [now for sure, now in hits if sure > SURE]
        if len(good) < 2 or tiles(a, b, n) & used:
            continue
        # A decoration outside of the village can look like a building.
        span = [[*(v[0] for v, _ in known), a, *(v[0] + size[k[0]] for v, k in known), a + n], [*(v[1] for v, _ in known), b, *(v[1] + size[k[0]] for v, k in known), b + n]]
        if any(max(s) - min(s) > MAP for s in span):
            continue
        used |= tiles(a, b, n)
        fits = [m for m in (verify.best_match(f, grid, [kind], a, b, 0, hall) for f in looks[kind, a, b]) if m]
        best = min(fits, key=lambda m: m.rest) if fits else None
        found.append([kind, best.level if best else None, a, b, min(good)])
    # They shoot and light up, so a single level is often misread. Nobody has very
    # different ones.
    levels = sorted(f[1] for f in found if f[0] == "Hidden Tesla" and f[1])
    for f in found:
        if f[0] == "Hidden Tesla" and levels:
            f[1] = levels[len(levels) // 2]
    return found


if __name__ == "__main__":
    cv2.setNumThreads(2)
    detector = Detector(str(DATA / "models/detector.pth"), device="cpu")
    for folder in map(Path, sys.argv[1:]):
        found = find(folder, detector)
        (OUT / folder.name / "hidden.json").write_text(json.dumps(found))
        print(folder.name, ", ".join(f"{k} {level} at {a},{b}" for k, level, a, b, _ in found) or "nothing hidden")
