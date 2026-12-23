"""Scores a unit network on real battle pictures, labeled by hand.

    python score_units.py MODEL [--labels $CASTELLAN_DATA/units/real/labels.json] [--sheet OUT.png]

A label file is a list of {image, tile, area, army, units}: `area` is the part
of the picture where every unit is labeled, `army` what the attacker brought,
and a unit is [name, x, y, mine, health or null] at the middle of its body. The
name can be "?" if nobody can tell. `earlier` and `before` are pictures from half
a second earlier and before the battle, if there are any.
A unit counts as found if an answer is within 0.6 tiles, whatever it's called.

    python score_units.py MODEL --counts RECORDING...

compares how many of each unit are found on the whole map with how many were
placed, after each of the first groups of recorded attacks. That's only the most
there can be, because some fall within seconds.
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
# How different colors are at most where nothing changed.
SAME = 22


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
        self.sizes = np.array([c["size"] for c in self.classes])
        self.took: list[float] = []

    def __call__(self, image: np.ndarray, tile: float, threshold: float, army: list[str] | None = None, earlier: np.ndarray | None = None, before: np.ndarray | None = None) -> list[tuple]:
        """[(name, score, x, y, class score, mine, health)] on an RGB picture."""
        from units_net import prepared, read

        x, small = prepared(image, tile, earlier, before)
        start = time.time()
        if self.session:
            # Older models see only one picture.
            maps = self.session.run(None, {"image": x[:, : self.session.get_inputs()[0].shape[1]]})
        else:
            import torch

            with torch.inference_mode():
                maps = [m.numpy() for m in self.net(torch.from_numpy(x))]
        self.took.append(time.time() - start)
        allowed = np.array([n in army for n in self.names]) if army else None
        found = read(maps[0][0], maps[1][0], maps[2][0], threshold, 0.25 * tile * small * self.sizes, allowed)
        return [(self.names[c], score, x / small, y / small, sure, mine, health) for score, x, y, c, sure, mine, health in found]


def on_map(found: list[tuple], w: int, h: int) -> list[tuple]:
    """Without what's in the corners the game covers with numbers and buttons."""
    corner = lambda x, y: y > 0.79 * h or (x < 0.2 * w and y < 0.3 * h) or (x > 0.76 * w and y < 0.2 * h) or (x < 0.14 * w and y > 0.7 * h)
    return [f for f in found if not corner(f[2], f[3])]


def changed(found: list[tuple], now: np.ndarray, before: np.ndarray, tile: float) -> list[tuple]:
    """Without answers where it looks like before the battle: trees, tombstones,
    the Archer on a tower. The camera doesn't move, but shakes a little."""
    r = max(3, round(tile * 0.22))
    out = []
    for f in found:
        x, y = round(f[2]), round(f[3])
        part = now[max(0, y - r) : y + r + 1, max(0, x - r) : x + r + 1].astype(np.float32)
        around = cv2.copyMakeBorder(before[max(0, y - r - 2) : y + r + 3, max(0, x - r - 2) : x + r + 3], 2, 2, 2, 2, cv2.BORDER_REPLICATE).astype(np.float32)
        apart = cv2.matchTemplate(around, part, cv2.TM_SQDIFF).min() / part.size
        if apart > SAME**2:
            out.append(f)
    return out


def counts(find: Finder, folders: list[str], thresholds: list[float], groups: int = 4) -> None:
    """Units found against units placed, summed over recordings."""
    placed: Counter = Counter()
    found = {t: Counter() for t in thresholds}
    wrong = {t: 0 for t in thresholds}
    for folder in map(Path, folders):
        lines = [json.loads(line) for line in (folder / "events.jsonl").read_text().splitlines() if line]
        base, happened = lines[0]["is"], [e for e in lines[1:] if e["what"] == "place"][:groups]
        times = [float(t) for t in (folder / "pictures.txt").read_text().split()]
        army: Counter = Counter()
        want = {}
        for e in happened:
            army[e["is"]["unit"]] += len(e["is"]["on"])
            want[min(range(len(times)), key=lambda i: abs(times[i] - e["at"] - 650))] = dict(army)
        # The last one before anything was placed.
        calm = max([i for i, t in enumerate(times) if t < happened[0]["at"] - 1200], default=0)
        half = {max([i for i in range(k) if times[i] < times[k] - 400], default=0): k for k in want}
        earlier = {}
        video = cv2.VideoCapture(str(folder / "battle.h264"))
        for k in range(max(want, default=-1) + 1):
            if not video.grab():
                break
            if k == calm:
                before = cv2.cvtColor(video.retrieve()[1], cv2.COLOR_BGR2RGB)
            if k in half:
                earlier[half[k]] = cv2.cvtColor(video.retrieve()[1], cv2.COLOR_BGR2RGB)
            if k not in want:
                continue
            im = cv2.cvtColor(video.retrieve()[1], cv2.COLOR_BGR2RGB)
            placed.update(want[k])
            for t in thresholds:
                answers = on_map(find(im, base["grid"][2], t, list(want[k]), earlier.get(k), before), im.shape[1], im.shape[0])
                now = Counter(f[0] for f in changed(answers, im, before, base["grid"][2]))
                found[t].update(now)
                wrong[t] += sum(abs(now[n] - c) for n, c in want[k].items())
    print("placed " + ", ".join(f"{k} {v}" for k, v in placed.items()))
    for t in thresholds:
        print(f"over {t}: " + ", ".join(f"{k} {found[t][k]}" for k in placed) + f", wrong by {wrong[t] / max(1, sum(placed.values())):.0%}")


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
    ap.add_argument("--counts", nargs="+", help="recordings to compare with what was placed")
    a = ap.parse_args()
    find = Finder(a.model, a.cores)
    if a.counts:
        return counts(find, a.counts, a.thresholds)
    labels = json.loads(Path(a.labels).read_text())
    images = {x[k]: cv2.cvtColor(cv2.imread(str(Path(a.labels).parent / x[k])), cv2.COLOR_BGR2RGB) for x in labels for k in ("image", "earlier", "before") if k in x}
    for threshold in a.thresholds:
        n = Counter()
        by_name: dict[str, Counter] = {}
        off, health, missed, cells = [], [], [], []
        for x in labels:
            im, (x0, y0, x1, y1) = images[x["image"]], x["area"]
            found = [f for f in find(im, x["tile"], threshold, None if a.any else x["army"], images.get(x.get("earlier")), images.get(x.get("before"))) if x0 <= f[2] <= x1 and y0 <= f[3] <= y1]
            same = pairs(found, x["units"], x["tile"])
            n["found"] += len(same)
            n["answers"] += len(found)
            n["units"] += len(x["units"])
            for t in x["units"]:
                by_name.setdefault(t[0], Counter())["units"] += 1
            for i, j in same:
                f, t = found[i], x["units"][j]
                n["named"] += t[0] in ("?", f[0])
                n["sided"] += (f[5] > 0.5) == t[3]
                n["foes"] += not t[3]
                n["foes seen"] += not t[3] and f[5] <= 0.5
                by_name[t[0]].update(found=1, named=t[0] in ("?", f[0]))
                off.append(np.hypot(f[2] - t[1], f[3] - t[2]) / x["tile"])
                if t[4] is not None:
                    health.append(abs(f[6] - t[4]))
            for name in {t[0] for t in x["units"]} | {f[0] for f in found}:
                missed.append(abs(sum(f[0] == name for f in found) - sum(t[0] == name for t in x["units"])))
            if a.sheet and threshold == a.thresholds[len(a.thresholds) // 2]:
                cells.append(drawn(im, x, found))
        p, r = n["found"] / max(1, n["answers"]), n["found"] / max(1, n["units"])
        print(f"over {threshold}: right {p:.0%}, found {r:.0%}, F1 {2 * p * r / max(1e-9, p + r):.2f}, named right {n['named'] / max(1, n['found']):.0%}, whose {n['sided'] / max(1, n['found']):.0%} (defenders {n['foes seen']}/{n['foes']}), "
              f"off by {np.median(off or [0]):.2f} tiles, counts wrong by {np.sum(missed) / max(1, n['units']):.0%}, health off by {np.median(health or [0]):.2f} ({len(health)} with bars)")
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


def sheet(cells: list[np.ndarray], path: str, width: int = 2000) -> None:
    """All areas in one picture, similar heights next to each other."""
    rows: list[list[np.ndarray]] = [[]]
    for c in sorted(cells, key=lambda c: -c.shape[0]):
        if sum(o.shape[1] + 4 for o in rows[-1]) + c.shape[1] > width:
            rows.append([])
        rows[-1].append(c[:, :width])
    out = []
    for row in rows:
        h = max(c.shape[0] for c in row)
        line = np.hstack([cv2.copyMakeBorder(c, 2, h - c.shape[0] + 2, 0, 4, cv2.BORDER_CONSTANT) for c in row])[:, :width]
        out.append(cv2.copyMakeBorder(line, 0, 0, 0, width - line.shape[1], cv2.BORDER_CONSTANT))
    cv2.imwrite(path, np.vstack(out))


if __name__ == "__main__":
    main()
