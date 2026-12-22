"""Scores a detector on the hand-checked real frames in data/testset/truth.

A detection matches a true building when its type is the same and its center
lies within the true building's footprint (half the box size). Unmatched
detections are false alarms, unmatched truth is missed.

    python score.py CHECKPOINT [--threshold 0.5]
"""

import argparse
import json

from PIL import Image

from gen.assets import building_types
from detect import CLASSES, DATA, Detector

T = DATA / "testset"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("checkpoint")
    ap.add_argument("--threshold", type=float, default=0.5)
    ap.add_argument("--classes", default=str(CLASSES))
    ap.add_argument("--device", default="mps")
    ap.add_argument("--side", type=float, default=1.0)
    ap.add_argument("--only", default="", help="only frames whose truth file starts with this")
    a = ap.parse_args()
    detector = Detector(a.checkpoint, a.classes, a.device)
    sizes_of, ratio = {k: v.size for k, v in building_types().items()}, []
    tot = {"truth": 0, "hit": 0, "wrong_type": 0, "missed": 0, "false": 0}
    for tf in sorted((T / "truth").glob(f"{a.only}*.json")):
        truth = json.loads(tf.read_text())
        im = Image.open(T / truth.get("folder", "frames") / f"{truth['frame']}.png").convert("RGB")
        dets = [(name, ((b[0] + b[2]) / 2, (b[1] + b[3]) / 2), (b[2] - b[0], b[3] - b[1])) for name, _, b in detector(im, a.threshold, a.side)]
        if "grid" in truth:
            ratio += [size[0] / (sizes_of[name] * truth["grid"][2]) for name, _, size in dets]
        used = set()
        hit = wrong = 0
        misses = []
        for t in truth["buildings"]:
            tx, ty = t["center"]
            near = [i for i, (_, (x, y), (w, h)) in enumerate(dets) if i not in used and abs(x - tx) < w / 2 and abs(y - ty) < h / 2]
            same = [i for i in near if dets[i][0] == t["type"]]
            if same:
                used.add(same[0]); hit += 1
            elif near:
                used.add(near[0]); wrong += 1
                misses.append(f"{t['type']} read as {dets[near[0]][0]}")
            else:
                misses.append(t["type"])
        n = len(truth["buildings"])
        # Buildings hidden under text or bubbles count neither way.
        for t in truth.get("ignore", []):
            used |= {i for i, (_, (x, y), (w, h)) in enumerate(dets) if abs(x - t["center"][0]) < w / 2 and abs(y - t["center"][1]) < h / 2}
        for x0, y0, x1, y1 in truth.get("ignore_areas", []):
            used |= {i for i, (_, (x, y), _) in enumerate(dets) if x0 < x < x1 and y0 < y < y1}
        false = len(dets) - len(used)
        missed = n - hit - wrong
        print(f"{truth['frame']:12s} {n:3d} buildings: {hit} right, {wrong} wrong type, {missed} missed, {false} false alarms" + (f"  [{', '.join(misses)}]" if misses else ""))
        for k, v in (("truth", n), ("hit", hit), ("wrong_type", wrong), ("missed", missed), ("false", false)):
            tot[k] += v
    print(f"total: {tot['hit']}/{tot['truth']} right ({tot['hit'] / max(1, tot['truth']):.0%}), {tot['wrong_type']} wrong type, {tot['missed']} missed, {tot['false']} false alarms")
    if ratio:
        print(f"box width against the real footprint: {sorted(ratio)[len(ratio) // 2]:.3f} (median)")


if __name__ == "__main__":
    main()
