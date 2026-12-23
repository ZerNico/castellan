"""Training pictures from recorded attacks: real battles with drawn units added.

    cargo build --release -p coc-bot --example follow
    python real_units.py MODEL.onnx --out $COC_DATA/units/data/real RECORDING...

Real units are labeled by the tracker, which knows what was placed and follows it.
Only what the network sees too counts. Where it's unclear, any answer is fine for the
training: units the tracker knows but nobody sees, and finds it can't explain. Only
two kinds are mistakes for sure, and stay unlabeled so the network unlearns them: finds
where it looks like before the battle, and second ones on a unit that stands alone.

Drawn ones come in groups like in `gen.battle`, with every kind of unit. They stand
on real ground, among real smoke and rubble.

Recordings used for scoring must not be used here.
"""

import argparse
import json
import math
import random
import subprocess
from pathlib import Path

import cv2
import numpy as np
from PIL import Image

from gen import attack, battle, layout, render, units
from gen.assets import MAP, RATIO, ROOT, TILE
from score_units import Finder, changed, on_map

FOLLOW = Path(__file__).resolve().parents[1] / "target/release/examples/follow"
# A place on the map is told from its middle, but scenes count from the top corner.
MIDDLE = MAP / 2
# How near, in tiles, a find has to be to a tracked unit to be it.
SAME = 0.6
# How sure the network has to be of a unit the tracker knows, and of something else
# to make it unclear. Weaker finds are mostly smoke, light and parts of units.
KNOWN, UNCLEAR = 0.25, 0.3
# A unit stands alone if the tracker knows no other one this many tiles around.
ALONE = 1.3


def tracked(model: str, folder: Path) -> list[dict]:
    """Where every unit is twice a second, from the bot's own tracker."""
    run = subprocess.run([FOLLOW, model, "2", ROOT / "assets", folder], capture_output=True, text=True, check=True)
    return [json.loads(line) for line in run.stdout.splitlines()]


def screen(grid, a: float, b: float) -> tuple[float, float]:
    x, y, tile = grid
    return x + (a - b) * tile / 2, y + (a + b) * tile / 2 * RATIO


def real(found: list[tuple], known: list, grid, new: set[int]) -> list[dict]:
    """Labels of the units that are really there. Those with `visible` 0 are unclear.
    `new` are the finds that weren't there before the battle."""
    names, tile = units.classes(), grid[2]
    ours = [(name, *screen(grid, a, b)) for name, mine, a, b, _ in known if mine and name in names]
    ours = [(name, x, y - units.lifts()[name] * tile) for name, x, y in ours]
    label = lambda name, x, y, mine, visible: {"class": names.index(name), "at": [round(x, 1), round(y, 1)], "mine": mine, "health": None, "visible": visible}
    out, used = [], set()
    pairs = sorted((math.dist(f[2:4], o[1:]) / tile + 0.3 * (f[0] != o[0]), i, j) for i, f in enumerate(found) for j, o in enumerate(ours))
    taken: dict[int, int] = {}
    for far, i, j in pairs:
        if far < SAME + 0.3 and i not in used and j not in taken and found[i][1] > KNOWN:
            used.add(i)
            taken[j] = i
            out.append(label(ours[j][0], *found[i][2:4], True, 1.0))
    out += [label(name, x, y, True, 0.0) for j, (name, x, y) in enumerate(ours) if j not in taken]

    def twice(f: tuple) -> bool:
        """Whether a find is a second one on a unit that was found already."""
        near = [j for j, o in enumerate(ours) if math.dist(f[2:4], o[1:]) < ALONE * tile]
        if len(near) != 1 or near[0] not in taken:
            return False
        name, body = ours[near[0]][0], found[taken[near[0]]][2:4]
        return (f[5] > 0.5 or f[0] == name) and math.dist(f[2:4], body) < max(0.5, 0.6 * units.sizes()[name]) * tile

    for i, f in enumerate(found):
        if i not in used and i in new and f[1] > UNCLEAR and not twice(f):
            out.append(label(f[0], *f[2:4], f[5] > 0.5, 0.0))
    return out


def hidden(f: render.Figure, village: list[layout.Placed]) -> bool:
    """Whether a building in front would cover it. Nobody knows which pixels are the building's."""
    return any(-2.5 < f.x - p.x < p.size and -2.5 < f.y - p.y < p.size for p in village if not render.is_wall(p.type))


def pasted(im: np.ndarray, scene: battle.Scene, grid, light: float) -> tuple[np.ndarray, list[dict], np.ndarray]:
    """A picture with drawn units on it, their labels, and how much of each pixel they cover."""
    h, w = im.shape[:2]
    scale = grid[2] / TILE
    layer = Image.new("RGBA", (math.ceil(w / scale), math.ceil(h / scale)))
    top = grid[0] / scale, grid[1] / scale - MAP * TILE * RATIO / 2
    front, own = np.zeros((layer.height // battle.STEP + 1, layer.width // battle.STEP + 1), np.uint16), []
    order = sorted(range(len(scene.figures)), key=lambda i: (scene.figures[i].flying, scene.figures[i].x + scene.figures[i].y))
    for i in order:
        f = scene.figures[i]
        cx, cy = render.to_canvas(f.x, f.y, top)
        x, y = round(cx - f.feet[0]), round(cy - f.feet[1])
        render.blit(layer, f.image, x, y)
        alpha = np.asarray(f.image.getchannel("A"))[:: battle.STEP, :: battle.STEP]
        solid = np.argwhere(alpha > units.SOLID / 255 * max(1, alpha.max())) + (y // battle.STEP, x // battle.STEP)
        solid = solid[((solid >= 0) & (solid < front.shape)).all(1)]
        front[solid[:, 0], solid[:, 1]] = i + 1
        own.append((i, len(solid)))
    for f, fact in zip(scene.figures, scene.facts):
        x, y = render.to_canvas(f.x, f.y, top)
        battle.bar(layer, x, y + fact["top"], fact, random.Random(fact["who"]))
    px = np.asarray(layer).astype(np.float32)
    px[..., :3] *= px[..., 3:] / 255 * light
    px = cv2.resize(px, (w, h), interpolation=cv2.INTER_AREA)
    cover = px[..., 3:] / 255
    seen = np.bincount(front.ravel(), minlength=len(scene.figures) + 1)[1:]
    labels = []
    for i, all_of_it in own:
        f, fact = scene.figures[i], scene.facts[i]
        x, y = render.to_canvas(f.x, f.y, top)
        x, y = (x + fact["middle"][0]) * scale, (y + fact["middle"][1]) * scale
        if 0 <= x < w and 0 <= y < h:
            labels.append({"class": units.classes().index(fact["unit"]), "at": [round(x, 1), round(y, 1)], "mine": fact["mine"], "health": round(fact["health"], 2), "visible": round(float(seen[i] / max(1, all_of_it)), 2)})
    return (im * (1 - cover) + px[..., :3]).clip(0, 255).astype(np.uint8), labels, cover[..., 0]


def added(base: dict, rng: random.Random, shape) -> tuple[battle.Scene, battle.Scene]:
    """Drawn groups on a real base, now and half a second earlier."""
    village = [layout.Placed(kind, 1, round(a + MIDDLE), round(b + MIDDLE), size, "", "") for kind, a, b, size in base["buildings"]]
    scene = battle.made_up(village, village, rng)
    h, w = shape
    for i in reversed(range(len(scene.figures))):
        f = scene.figures[i]
        x, y = screen(base["grid"], f.x - MIDDLE, f.y - MIDDLE)
        if (not f.flying and hidden(f, village)) or not on_map([(None, 0, x, y)], w, h):
            del scene.figures[i], scene.facts[i], scene.calls[i]
    return scene, scene.earlier(village)


def moments(folder: Path, looks: list[dict]) -> list[tuple[dict, np.ndarray, np.ndarray, np.ndarray]]:
    """The looks with their pictures: now, half a second earlier and before the battle. One after the other, whole videos don't fit in memory."""
    times = [float(t) for t in (folder / "pictures.txt").read_text().split()]
    events = [json.loads(line) for line in (folder / "events.jsonl").read_text().splitlines() if line]
    first = next(e for e in events if e["what"] == "place")
    calm = max((i for i, t in enumerate(times) if t < first["at"] - 250 * len(first["is"]["on"]) - 700), default=0)
    nearest = lambda t: min(range(len(times)), key=lambda i: abs(times[i] - t))
    wanted = {nearest(q["at"]): q for q in looks}
    video, recent, before = cv2.VideoCapture(str(folder / "battle.h264")), {}, None
    for i in range(len(times)):
        ok, im = video.read()
        if not ok:
            return
        recent = {k: v for k, v in recent.items() if times[i] - times[k] < 700} | {i: cv2.cvtColor(im, cv2.COLOR_BGR2RGB)}
        if i == calm:
            before = recent[i]
        if i in wanted and before is not None:
            yield wanted[i], recent[i], recent[min(recent, key=lambda k: abs(times[i] - 500 - times[k]))], before


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("model")
    ap.add_argument("recordings", nargs="+")
    ap.add_argument("--out", default=str(ROOT / "units/real_train"))
    ap.add_argument("--every", type=int, default=2, help="use only every so many looks")
    ap.add_argument("--copies", type=int, default=3, help="pictures of each look, all but one with drawn units")
    ap.add_argument("--seed", type=int, default=1)
    a = ap.parse_args()
    out = Path(a.out).expanduser()
    battle.prepare(out)
    find, n, count = Finder(a.model, 2), 0, {"real": 0, "unclear": 0, "drawn": 0}
    for folder in map(Path, a.recordings):
        base = json.loads((folder / "events.jsonl").read_text().splitlines()[0])["is"]
        tile = base["grid"][2]
        looks = tracked(a.model, folder)
        army = sorted({u[0] for q in looks for u in q["units"] if u[1]})
        for look, *pictures in moments(folder, looks[:: a.every]):
            h, w = pictures[0].shape[:2]
            now, earlier, before = pictures
            found = on_map(find(now, tile, 0.1, None, earlier, before), w, h)
            new = {id(f) for f in changed(found, now, before, tile)}
            there = real(found, look["units"], base["grid"], {i for i, f in enumerate(found) if id(f) in new})
            for copy in range(a.copies):
                rng = random.Random(f"{a.seed} {folder.name} {look['at']} {copy}")
                images, labels, light = list(pictures), [dict(u) for u in there], rng.uniform(*battle.LIGHT)
                if copy:
                    scene, then = added(base, rng, (h, w))
                    images[0], drawn, cover = pasted(now, scene, base["grid"], light)
                    images[1], _, _ = pasted(earlier, then, base["grid"], light)
                    for u in labels:
                        x, y = map(int, u["at"])
                        if cover[max(0, y - 4) : y + 5, max(0, x - 4) : x + 5].mean() > 0.4:
                            u["visible"] = 0.0
                    count["drawn"] += len(drawn)
                    labels += drawn
                else:
                    count["real"] += sum(u["visible"] > 0 for u in there)
                    count["unclear"] += sum(u["visible"] == 0 for u in there)
                small = min(1.0, battle.WIDEST / tile)
                if small < 1:
                    images = [cv2.resize(im, None, fx=small, fy=small, interpolation=cv2.INTER_AREA) for im in images]
                    for u in labels:
                        u["at"] = [round(v * small, 1) for v in u["at"]]
                battle.save(out, n, {k: Image.fromarray(im) for k, im in zip(battle.QUALITY, images)}, {"recording": folder.name, "tile": round(tile * small, 2), "units": labels})
                n += 1
        print(f"{folder.name}: {len(looks[:: a.every])} looks, {n} pictures so far, {count}, army {army}", flush=True)


if __name__ == "__main__":
    main()
