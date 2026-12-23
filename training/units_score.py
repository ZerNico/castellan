"""Scores a unit network on real battle pictures, labeled by hand.

    python units_score.py MODEL [--labels $COC_DATA/units/real/labels.json] [--sheet OUT.png]

A label file is a list of {image, tile, area, army, units}: `area` is the part
of the picture where every unit is labeled, `army` what the attacker brought,
and a unit is [name, x, y, mine, health or null] at the middle of its body.
A unit counts as found if an answer is within 0.6 tiles, whatever it's called.
"""

import argparse
import json
import time
from collections import Counter
from pathlib import Path

import cv2
import numpy as np
from scipy.optimize import linear_sum_assignment

from gen.assets import ROOT

NEAR = 0.6


class Finder:
    """A checkpoint or an exported model, on one or more processor cores."""

    def __init__(self, model: str, cores: int = 1):
        self.session = None
        if model.endswith(".onnx"):
            import onnxruntime

            options = onnxruntime.SessionOptions()
            options.intra_op_num_threads = cores
            self.session = onnxruntime.InferenceSession(model, options, providers=["CPUExecutionProvider"])
            self.classes = json.loads(self.session.get_modelmeta().custom_metadata_map["classes"])
        else:
            import torch

            from units_net import load

            torch.set_num_threads(cores)
            self.net, self.classes = load(model)
        self.names = [c["name"] for c in self.classes]
        self.took: list[float] = []

    def __call__(self, image: np.ndarray, tile: float, threshold: float, army: list[str] | None = None) -> list[tuple]:
        """[(name, score, x, y, class score, mine, health)] on an RGB picture."""
        from units_net import prepared, read

        x, small = prepared(image, tile)
        start = time.time()
        if self.session:
            maps = self.session.run(None, {"image": x})
        else:
            import torch

            with torch.inference_mode():
                maps = [m.numpy() for m in self.net(torch.from_numpy(x))]
        self.took.append(time.time() - start)
        allowed = np.array([n in army for n in self.names]) if army else None
        found = read(maps[0][0], maps[1][0], maps[2][0], threshold, allowed)
        return [(self.names[c], score, x / small, y / small, sure, mine, health) for score, x, y, c, sure, mine, health in found]


def pairs(found: list[tuple], truth: list, tile: float) -> list[tuple[int, int]]:
    """Which answer belongs to which unit, each only once."""
    if not found or not truth:
        return []
    far = np.array([[np.hypot(f[2] - t[1], f[3] - t[2]) / tile for t in truth] for f in found])
    # The right name decides between two that are as close.
    cost = np.where(far < NEAR, far + np.array([[0.2 * (f[0] != t[0]) for t in truth] for f in found]), 10)
    return [(i, j) for i, j in zip(*linear_sum_assignment(cost)) if cost[i, j] < 5]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("model")
    ap.add_argument("--labels", default=str(ROOT / "units/real/labels.json"))
    ap.add_argument("--thresholds", type=float, nargs="+", default=[0.2, 0.3, 0.4])
    ap.add_argument("--cores", type=int, default=1)
    ap.add_argument("--any", action="store_true", help="don't tell the network which units are in the army")
    ap.add_argument("--sheet")
    a = ap.parse_args()
    find = Finder(a.model, a.cores)
    labels = json.loads(Path(a.labels).read_text())
    images = {x["image"]: cv2.cvtColor(cv2.imread(str(Path(a.labels).parent / x["image"])), cv2.COLOR_BGR2RGB) for x in labels}
    for threshold in a.thresholds:
        n = Counter()
        by_name: dict[str, Counter] = {}
        off, health, counts, cells = [], [], [], []
        for x in labels:
            im, (x0, y0, x1, y1) = images[x["image"]], x["area"]
            found = [f for f in find(im, x["tile"], threshold, None if a.any else x["army"]) if x0 <= f[2] <= x1 and y0 <= f[3] <= y1]
            same = pairs(found, x["units"], x["tile"])
            n["found"] += len(same)
            n["answers"] += len(found)
            n["units"] += len(x["units"])
            for t in x["units"]:
                by_name.setdefault(t[0], Counter())["units"] += 1
            for i, j in same:
                f, t = found[i], x["units"][j]
                n["named"] += f[0] == t[0]
                n["sided"] += (f[5] > 0.5) == t[3]
                by_name[t[0]].update(found=1, named=f[0] == t[0])
                off.append(np.hypot(f[2] - t[1], f[3] - t[2]) / x["tile"])
                if t[4] is not None:
                    health.append(abs(f[6] - t[4]))
            for name in {t[0] for t in x["units"]} | {f[0] for f in found}:
                counts.append(abs(sum(f[0] == name for f in found) - sum(t[0] == name for t in x["units"])))
            if a.sheet and threshold == a.thresholds[len(a.thresholds) // 2]:
                cells.append(drawn(im, x, found))
        p, r = n["found"] / max(1, n["answers"]), n["found"] / max(1, n["units"])
        print(f"over {threshold}: right {p:.0%}, found {r:.0%}, F1 {2 * p * r / max(1e-9, p + r):.2f}, named right {n['named'] / max(1, n['found']):.0%}, whose {n['sided'] / max(1, n['found']):.0%}, "
              f"off by {np.median(off or [0]):.2f} tiles, counts wrong by {np.sum(counts) / max(1, n['units']):.0%}, health off by {np.mean(health or [0]):.2f} ({len(health)} with bars)")
        print("   " + ", ".join(f"{k} {v['named']}/{v['found']}/{v['units']}" for k, v in sorted(by_name.items(), key=lambda kv: -kv[1]["units"])))
        if cells:
            sheet(cells, a.sheet)
    print(f"{1000 * np.median(find.took):.0f} ms on {a.cores} core(s)")


def drawn(im: np.ndarray, x: dict, found: list[tuple]) -> np.ndarray:
    """The labeled area with what was found: a ring for each label, a name for each answer."""
    x0, y0, x1, y1 = x["area"]
    f = max(1, min(4, 480 / (x1 - x0)))
    out = cv2.resize(cv2.cvtColor(im[y0:y1, x0:x1], cv2.COLOR_RGB2BGR), None, fx=f, fy=f, interpolation=cv2.INTER_CUBIC)
    for t in x["units"]:
        cv2.circle(out, (int((t[1] - x0) * f), int((t[2] - y0) * f)), 9, (255, 255, 255), 1, cv2.LINE_AA)
    for name, _, fx, fy, _, mine, health in found:
        at = int((fx - x0) * f), int((fy - y0) * f)
        cv2.circle(out, at, 3, (0, 255, 255) if mine > 0.5 else (0, 0, 255), -1)
        for color, w in (((0, 0, 0), 3), ((255, 255, 255), 1)):
            cv2.putText(out, name + (f" {health:.0%}" if health < 0.93 else ""), (at[0] + 5, at[1] + 4), 0, 0.42, color, w, cv2.LINE_AA)
    return out


def sheet(cells: list[np.ndarray], path: str, columns: int = 4) -> None:
    rows = []
    for i in range(0, len(cells), columns):
        row = cells[i : i + columns]
        h = max(c.shape[0] for c in row)
        rows.append(np.hstack([cv2.copyMakeBorder(c[:, :900], 2, h - c.shape[0] + 2, 2, 2, cv2.BORDER_CONSTANT) for c in row]))
    w = max(r.shape[1] for r in rows)
    cv2.imwrite(path, np.vstack([cv2.copyMakeBorder(r, 0, 0, 0, w - r.shape[1], cv2.BORDER_CONSTANT) for r in rows]))


if __name__ == "__main__":
    main()
