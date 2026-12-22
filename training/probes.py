"""Reads what single troops did in a recording where they were placed one at a
time, for `coc-battle probes`.

    python training/recording.py RECORDING...     # first, for the base
    python training/probes.py RECORDING...        # writes probes.json into each

The game shows almost everything: a crosshair on the building a new troop picks,
a bar over a troop once it's hurt, and a purple one over buildings and walls
once they're hit. Before the first damage a troop is found by its colors.
Times count from the first deployed troop like in sim.json, places are on the
simulator's map.
"""

import json
import sys
from collections import Counter
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import cv2
import numpy as np

sys.path[:0] = [str(Path(__file__).parent), str(Path(__file__).resolve().parents[1] / "prototype")]
import zone  # noqa: E402
from gen.assets import building_types  # noqa: E402
from recording import OFFSET, steady  # noqa: E402

# A bar is a black frame of this size, and hangs this far over a troop's feet.
BAR = (25, 4)
FEET = 22
# Pixels a Barbarian gets on in a second at most, with some room.
SPEED = 45


def bars(frame):
    """(x, y, kind, fill, sure) of all health bars, x and y of the middle. The
    unsure ones only count where a bar is expected."""
    w, h = BAR
    # Bars sit between pixels, so their frame is only darker than the rest.
    dark = np.clip((135 - frame.max(2).astype(np.float32)) / 65, 0, 1)
    flat = {"anchor": (0, 0), "borderType": cv2.BORDER_CONSTANT}
    line = cv2.filter2D(dark, -1, np.ones((1, w), np.float32) / w, **flat)
    side = cv2.filter2D(dark, -1, np.ones((h, 1), np.float32) / h, **flat)
    score = np.zeros_like(dark)
    score[: -h + 1] = np.maximum(line[: -h + 1], line[h - 1 :]) + 0.5 * np.minimum(line[: -h + 1], line[h - 1 :])
    score[:, : -w + 1] += np.minimum(side[:, : -w + 1], side[:, w - 1 :])
    score[:, -w + 1 :] = 0
    peak = cv2.dilate(score, np.ones((7, 13), np.uint8))
    found = []
    for y, x in zip(*np.nonzero((score == peak) & (score > 1.1))):
        if y > 575 or y < 80 or x + w > frame.shape[1]:
            continue
        # Both rows inside, the better one of each column.
        inner = frame[y + 1 : y + h - 1, x + 1 : x + w - 1].astype(int)
        best = (inner.max(2) - inner.min(2)).argmax(0)
        b, g, r = inner[best, np.arange(w - 2)].T
        lit = (np.maximum(np.maximum(r, g), b) > 135) & (np.maximum(np.maximum(r, g), b) - np.minimum(np.minimum(r, g), b) > 70)
        fill = int(np.nonzero(lit)[0].max(initial=-1)) + 1
        # It fills from the left, and the empty part is dark.
        sure = score[y, x] > 1.35 and lit[:3].sum() > 1 and lit[:fill].mean() > 0.7
        sure = sure and (fill > w - 6 or np.maximum(np.maximum(r, g), b)[fill + 1 :].mean() < 125)
        if fill < 2:
            continue
        b, g, r = (np.median(v[:fill][lit[:fill]]) for v in (b, g, r))
        purple = b > g + 60 and b > r
        if not purple and (b > 130 or max(r, g) < 150):
            sure = False
        found.append((int(x) + w // 2, int(y) + 2, "building" if purple else "troop", round(fill / (w - 2), 2), bool(sure)))
    return found


def body(frame, back):
    """How much each place looks like a Barbarian's feet, in pixels of skin and
    hair above it that weren't there before."""
    f = frame.astype(np.int16)
    b, g, r = f[..., 0], f[..., 1], f[..., 2]
    skin = (r > 175) & (r - g > 30) & (r - g < 120) & (abs(g - b) < 35)
    hair = (r > 200) & (g > 130) & (g < 215) & (b < 90) & (r - g > 25)
    if not (skin | hair).any():
        return np.zeros(b.shape, np.float32)
    new = np.abs(f - back).max(2) > 35
    s = cv2.boxFilter((skin & new).astype(np.float32), -1, (11, 13), normalize=False, anchor=(5, 12))
    top = cv2.boxFilter((hair & new).astype(np.float32), -1, (9, 7), normalize=False, anchor=(4, 6))
    top = np.roll(top, 9, 0)
    return np.minimum(s, 50) + np.minimum(top, 20)


def crosshair(frames, back, spots):
    """The building with the new crosshair: orange arms to both sides of its
    middle, or up to 22 pixels above it on high buildings."""
    total = np.zeros(len(spots))
    for frame in frames:
        f = frame.astype(np.int16)
        b, g, r = f[..., 0], f[..., 1], f[..., 2]
        orange = ((r > 220) & (g > 110) & (g < 200) & (b < 110) & (np.abs(f - back).max(2) > 30)).astype(np.float32)
        arm = cv2.blur(orange, (13, 5))
        both = np.minimum(np.roll(arm, 15, 1), np.roll(arm, -15, 1))
        for i, (x, y) in enumerate(spots):
            total[i] += both[max(0, round(y) - 24) : round(y) + 6, round(x) - 4 : round(x) + 5].max(initial=0)
    total /= max(1, len(frames))
    second, best = np.argsort(total)[-2:]
    clear = total[best] > 0.15 and total[best] > 1.5 * total[second]
    return (int(best) if clear else None), float(total[best])


def track(frames, back, start):
    """The likeliest way of a troop: places it looks like, never too fast."""
    state = [(0.0, start, None)]
    layers = []
    last = first = frames[0][0]
    for t, frame in frames:
        far = SPEED * (t - first) + 30
        x0, y0 = (int(max(0, v - far)) for v in start)
        part = slice(y0, int(min(580, start[1] + far))), slice(x0, int(start[0] + far))
        view = body(frame[part], back[part])
        spots = []
        for _ in range(8):
            _, high, _, (x, y) = cv2.minMaxLoc(view)
            if high < 14:
                break
            spots.append((high / 40, (x + x0, y + y0)))
            cv2.rectangle(view, (x - 5, y - 7), (x + 5, y + 7), 0, -1)
        reach = SPEED * (t - last) + 5
        new = []
        for score, p in spots:
            best = None
            for k, (s, q, _) in enumerate(state):
                far = np.hypot(p[0] - q[0], (p[1] - q[1]) / 0.75)
                if far <= reach and (best is None or s > best[0]):
                    best = (s - 0.01 * far, k)
            if best:
                new.append((best[0] + score, p, best[1]))
        # Hidden behind something: stay.
        new += [(s - 0.05, q, k) for k, (s, q, _) in enumerate(state)]
        new = sorted(new, key=lambda n: -n[0])[:40]
        layers.append((t, new))
        state, last = new, t
    k = 0
    way = []
    for t, layer in reversed(layers):
        s, p, back_to = layer[k]
        way.append((t, p))
        k = back_to
    return way[::-1]


def read(folder: Path) -> str:
    cv2.setNumThreads(1)
    events = json.loads((folder / "events.json").read_text())
    sim = json.loads((folder / "sim.json").read_text())
    grid = zone.Grid(*events[0]["grid"])
    taps = [e for e in events if e["what"] == "deploy"]
    frames = [(float(f.stem), cv2.imread(str(f))) for f in sorted(folder.glob("[0-9]*.jpg"))]
    numbers = json.loads((folder / "numbers.json").read_text())
    left = steady([(t, n if n is not None and n <= 20 else None) for t, _, _, n in numbers], False)
    # A count is seen up to a frame late.
    times = [t for t, _ in frames]
    lands = [t - (t - max(u for u in times if u < t)) / 2 for t, _ in left[1:]]
    if len(lands) != len(taps):
        return f"{folder.name}: {len(lands)} landed, {len(taps)} tapped"
    zero = left[1][0]
    end = zero + sim["truth"]["end"] / 1000

    things = []
    kinds = {k: v.size for k, v in building_types().items()}
    for b in sim["base"]["buildings"]:
        n = kinds.get(b["type"], 1)
        things.append((*grid.screen(b["x"] - OFFSET[0] + n / 2, b["y"] - OFFSET[1] + n / 2), b["type"] == "Wall"))
    houses = [i for i, t in enumerate(things) if not t[2]]
    seen = [(t, bars(f)) for t, f in frames if t <= end + 0.3]
    # Some buildings and stones look like a bar all the time.
    always = Counter((x, y) for _, found in seen for x, y, *_ in found)
    always = [p for p, n in always.items() if n > len(seen) / 6]
    seen = [(t, [f for f in found if not any(abs(f[0] - x) < 3 and abs(f[1] - y) < 3 for x, y in always)]) for t, found in seen]

    def tile(p):
        a, b = grid.tile(*p)
        return round(a + OFFSET[0], 2), round(b + OFFSET[1], 2)

    out, notes = [], []
    for i, (tap, land) in enumerate(zip(taps, lands)):
        before = [f for t, f in frames if land - 3 < t < tap["t"]][-12:]
        back = np.median(before or [frames[0][1]], 0).astype(np.int16)
        spot = tap["spots"][:2]
        spot = spot if not isinstance(spot[0], list) else spot[0]
        after = [(t, f) for t, f in frames if land - 0.15 <= t <= min(end, land + 20)]
        target, sure = crosshair([f for t, f in after if 0.45 < t - land < 2.0], back, [things[k][:2] for k in houses])
        target = houses[target] if target is not None else None
        # Its own bar: the first one new and close to where it can be.
        old = [s for t, s in seen if land - 0.5 < t < land]
        way = track(after, back, spot)
        where = dict(way)
        mine, health, lost = [], [], None

        def close(t, x, y):
            """Right over where it was or is, so an unsure bar is enough."""
            p = mine[-1][1] if mine else where.get(t, spot)
            return abs(x - p[0]) < 6 and abs(y + FEET - p[1]) < 6

        for t, found in seen:
            if t < land or t > after[-1][0] or lost and t - lost > 0.7:
                continue
            guess = mine[-1][1] if mine else where.get(t, spot)
            wide = 14 + SPEED * (t - (mine[-1][0] if mine else t))
            near = [(np.hypot(x - guess[0], y + FEET - guess[1]), x, y + FEET, fill) for x, y, k, fill, plain in found if k == "troop" and (plain or close(t, x, y))]
            near = [n for n in near if n[0] < wide]
            if near:
                _, x, y, fill = min(near)
                mine.append((t, (x, y)))
                health.append((round((t - zero) * 1000), round(fill, 2)))
                lost = None
            elif mine and lost is None:
                lost = t
        if mine:
            # The sprite tracker only counts until the bar shows.
            way = [w for w in way if w[0] < mine[0][0]] + mine
        died = None
        if mine and mine[-1][0] < end - 0.5 and mine[-1][0] < after[-1][0] - 0.5:
            died = mine[-1][0] + 0.1
        # What it hit first: a purple bar that wasn't there, over something close.
        hit = None
        showing = {(x // 4, y // 4) for s in old[-2:] for x, y, k, _, _ in s if k == "building"}
        place = dict(way)
        for t, found in seen:
            if t < land + 0.3 or died and t > died + 0.3 or hit:
                continue
            here = place.get(t) or way[-1][1]
            for x, y, k, _, plain in found:
                if not plain or k != "building" or any(abs(x // 4 - a) <= 1 and abs(y // 4 - b) <= 1 for a, b in showing):
                    continue
                over = [
                    (np.hypot(tx - here[0], (ty - here[1]) / 0.75), n)
                    for n, (tx, ty, wall) in enumerate(things)
                    if abs(tx - x) < 5 and (8 < ty - y < 30 if wall else 12 < ty - y < 75)
                ]
                over = [o for o in over if o[0] < 75]
                if over:
                    hit = (t, min(over)[1])
                    break
        # Only bars that start nearly full and end nearly empty were followed well.
        if health and health[0][1] < 0.55:
            health, died = [], None
        elif health and health[-1][1] > 0.5:
            died = None
        # Tiles walked to the first hit, without the shaking of the sprite.
        steps = [tile(p) for t, p in way if hit and land <= t <= hit[0]]
        bends = cv2.approxPolyDP(np.array(steps, np.float32)[:, None], 0.35, False)[:, 0] if len(steps) > 1 else []
        walked = sum(float(np.hypot(*(b - a))) for a, b in zip(bends, bends[1:]))
        # Alone if no other troop's bar shows until it dies. One that nobody
        # shot at has none, but 7 s after landing that's rare.
        own = {t: p for t, p in mine}
        until = died or land + 8
        crowd = 0
        for t, found in seen:
            if land < t < until:
                here = own.get(t) or place.get(t) or spot
                crowd += any(k == "troop" and plain and np.hypot(x - here[0], y + FEET - here[1]) > 30 for x, y, k, _, plain in found)
        out.append(
            {
                "at": round((land - zero) * 1000),
                "spot": tile(spot),
                "target": target,
                "sure": round(sure, 2),
                "hit": [round((hit[0] - 0.1 - zero) * 1000), hit[1]] if hit else None,
                "hurt": health[0][0] - 100 if health else None,
                "died": round((died - zero) * 1000) if died else None,
                "alone": crowd < 3,
                "walked": round(walked, 2) if walked else None,
                "path": [[round((t - zero) * 1000), *tile(p)] for t, p in way],
                "health": health,
            }
        )
    (folder / "probes.json").write_text(json.dumps(out))
    names = [b["type"] for b in sim["base"]["buildings"]]
    for i, p in enumerate(out):
        at = lambda v: "-" if v is None else f"{(v - p['at']) / 1000:.1f}"
        hit = p["hit"]
        notes.append(
            f"{i:2} {'' if p['alone'] else 'with others'} picks {names[p['target']] if p['target'] is not None else '?'} ({p['sure']})"
            f", hits {names[hit[1]] if hit else '-'}{'' if not hit or hit[1] == p['target'] else ' (other)'} at {at(hit and hit[0])}, hurt {at(p['hurt'])}, died {at(p['died'])}, walked {p['walked']}"
        )
    return "\n  ".join([folder.name, *notes])


if __name__ == "__main__":
    with ProcessPoolExecutor(6) as pool:
        for line in pool.map(read, map(Path, sys.argv[1:])):
            print(line)
