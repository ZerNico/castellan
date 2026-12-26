"""Scores following units through Builder Base battles, on the moments that are labeled by hand.

    cargo build --release -p coc-bot --example follow
    python score_follow.py MODEL.onnx [--every 1000]

It replays every labeled recording from its start with the bot's own code, so nothing of the labels
is used but the moments to look at. A unit counts as found if one that's followed is within a tile.
The model alone is scored by `score_units.py`.
"""

import argparse
import json
import math
import subprocess
from collections import Counter
from pathlib import Path

import numpy as np
import onnx
from scipy.optimize import linear_sum_assignment

from gen.assets import ASSETS, RATIO, ROOT

PROGRAM = Path(__file__).resolve().parents[1] / "target/release/examples/follow"
# How sure the tracker has to be that a unit lives, and how many tiles it may be off.
SURE, NEAR = 0.5, 1.0


def looks(model: str, folder: Path, every: int, pictures: list[int], end: float) -> list[dict]:
    """Where everyone is at every look until the last labeled moment."""
    run = subprocess.Popen([PROGRAM, model, "1", ASSETS, folder, str(every), *map(str, pictures)], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
    out = []
    for line in run.stdout:
        out.append(json.loads(line))
        if out[-1]["at"] >= end:
            break
    run.kill()
    run.wait()
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("model")
    ap.add_argument("--labels", default=str(ROOT / "units/builder/labels.json"))
    ap.add_argument("--every", type=int, default=1000, help="ms between two looks")
    a = ap.parse_args()
    known = json.loads({p.key: p.value for p in onnx.load(a.model).metadata_props}["classes"])
    lifts = {c["name"]: c["lift"] for c in known}
    by_recording: dict[str, list] = {}
    for x in json.loads(Path(a.labels).read_text()):
        recording, picture = x["image"].removesuffix(".png").split("-")
        by_recording.setdefault(recording, []).append((int(picture), x))
    total, took, off = {k: Counter() for k in ("placed", "summoned")}, [], []
    by_name: dict[str, Counter] = {}
    for recording, marked in by_recording.items():
        folder = ROOT / "loop/builder" / f"builder-{recording}"
        times = [float(t) for t in (folder / "pictures.txt").read_text().split()]
        base = json.loads(folder.joinpath("events.jsonl").read_text().splitlines()[0])["is"]
        (gx, gy), tile = base["middle"], base["tile"]
        pictures = sorted({n for n, _ in marked})
        seen = looks(a.model, folder, a.every, pictures, times[pictures[-1]])
        took += [look["ms"] for look in seen]
        for n, x in marked:
            look = min(seen, key=lambda s: abs(s["at"] - times[n]), default=None)
            x0, y0, x1, y1 = x["area"]
            for kind, count in total.items():
                there = []
                for name, ours, u, v, sure, card in look["units"] if look else []:
                    at = gx + (u - v) * tile / 2, gy + (u + v) * tile * RATIO / 2 - lifts[name] * tile
                    if ours and (card is None) == (kind == "summoned") and (sure > SURE or card is None) and x0 <= at[0] <= x1 and y0 <= at[1] <= y1:
                        there.append((name, *at))
                summoned = lambda name: name in ("BB Bat", "BB Drop Ship Skeleton", "BB Hog Rider")
                truth = [t for t in x["units"] if t[3] and summoned(t[0]) == (kind == "summoned")]
                count.update(units=len(truth), answers=len(there))
                for t in truth:
                    by_name.setdefault(t[0], Counter())["units"] += 1
                if not there or not truth:
                    continue
                far = np.array([[math.dist(f[1:], t[1:3]) / tile for t in truth] for f in there])
                cost = np.where(far < NEAR, far + np.array([[0.2 * (f[0] != t[0]) for t in truth] for f in there]), 10)
                for i, j in zip(*linear_sum_assignment(cost)):
                    if cost[i, j] < 5:
                        right = there[i][0] == truth[j][0]
                        count.update(found=1, named=right)
                        by_name[truth[j][0]].update(found=1, named=right)
                        off.append(far[i, j])
    for kind, c in total.items():
        print(f"{kind}: found {c['found'] / max(1, c['units']):.0%} of {c['units']}, right {c['found'] / max(1, c['answers']):.0%} of {c['answers']}, named right {c['named'] / max(1, c['found']):.0%}")
    print("   " + ", ".join(f"{k} {v['named']}/{v['found']}/{v['units']}" for k, v in sorted(by_name.items(), key=lambda kv: -kv[1]["units"])))
    print(f"off by {np.median(off or [0]):.2f} tiles, {np.median(took or [0]):.0f} ms a look, 95% below {np.percentile(took or [0], 95):.0f}, {len(took)} looks")


if __name__ == "__main__":
    main()
