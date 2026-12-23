"""How close drawn units are to the game's. Takes moments of a recorded attack
right after units landed, when their places are known, draws the same units over
the picture from before, and compares the pixels.

    python fit.py RECORDING... [--sheet OUT.png] [--unit NAME]

For each unit it tries every look, movement, side and picture near the place,
and says which fits best, how far off its ground point is, which size and
brightness would fit even better, and how different the colors are on average,
from 0 to 255. "noise" is how much the same place differs between two pictures
without units, so nothing can be closer than that.
"""

import argparse
import json
from collections import defaultdict
from pathlib import Path

import cv2
import numpy as np

from gen.assets import RATIO, TILE, frame_count
from gen.units import picture, units


def pictures(folder: Path, wanted: set[int]) -> dict[int, np.ndarray]:
    """Some pictures of a recording by number. A whole one takes gigabytes."""
    video = cv2.VideoCapture(str(folder / "battle.h264"))
    out = {}
    for k in range(max(wanted, default=-1) + 1):
        if not video.grab():
            break
        if k in wanted:
            out[k] = video.retrieve()[1]
    return out


def events(folder: Path) -> tuple[dict, list[dict]]:
    lines = [json.loads(line) for line in (folder / "events.jsonl").read_text().splitlines() if line]
    return lines[0]["is"], [{"at": e["at"], "what": e["what"], **e["is"]} for e in lines[1:] if isinstance(e["is"], dict)]


def screen(grid, a, b):
    x, y, tile = grid
    return x + (a - b) * tile / 2, y + (a + b) * tile * RATIO / 2


def drawn(name, k, clip, mirrored, scale, dx=0.0, dy=0.0):
    """A unit at screen size with colors times alpha, and its ground point.
    `dx` and `dy` shift it by a part of a pixel."""
    im, ox, oy = picture(name, k, clip, mirrored)
    px = np.asarray(im).astype(np.float32)
    px[..., :3] = px[..., 2::-1] * px[..., 3:] / 255
    w, h = int(im.width * scale) + 3, int(im.height * scale) + 3
    # The game shrinks sprites on the graphics card, between the four nearest pixels.
    m = np.array([[scale, 0, 1 + dx + scale / 2 - 0.5], [0, scale, 1 + dy + scale / 2 - 0.5]], np.float32)
    return cv2.warpAffine(px, m, (w, h), flags=cv2.INTER_LINEAR), ox * scale + 1 + dx, oy * scale + 1 + dy


def fit(real, calm, unit, at, scale, reach):
    """The best (error, x, y, look, action, sprite, picture, mirrored) near a place."""
    best = (1e9,)
    seen = set()
    for n, look in enumerate(unit.looks):
        for action, clips in look.items():
            for clip in clips:
                for name in clip.sprites:
                    for k in range(frame_count(name)):
                        for mirrored in (False, True):
                            key = (name, k, mirrored, clip)
                            if key in seen:
                                continue
                            seen.add(key)
                            px, ox, oy = drawn(name, k, clip, mirrored, scale)
                            h, w = px.shape[:2]
                            x0, y0 = round(at[0] - ox - reach), round(at[1] - oy - reach)
                            n_x = 2 * reach + 1
                            if x0 < 0 or y0 < 0 or x0 + w + n_x > real.shape[1] or y0 + h + n_x > real.shape[0]:
                                continue
                            r, c = (v[y0 : y0 + h + n_x - 1, x0 : x0 + w + n_x - 1] for v in (real, calm))
                            a = px[..., 3:] / 255
                            solid = float(a.sum())
                            # The sum of (sprite + (1 - a) calm - real)^2 a for every shift at once.
                            d = c - r
                            f = lambda image, kernel: cv2.matchTemplate(image, kernel.astype(np.float32), cv2.TM_CCORR)
                            a3 = np.repeat(a, 3, 2)
                            rgb = px[..., :3]
                            cost = f(d * d, a3) + f(c * c, a3**3) + (rgb * rgb * a3).sum() + 2 * f(d, rgb * a3) - 2 * f(d * c, a3 * a3) - 2 * f(c, rgb * a3 * a3)
                            y, x = np.unravel_index(cost.argmin(), cost.shape)
                            err = float(np.sqrt(max(cost[y, x], 0) / solid / 3))
                            if err < best[0]:
                                best = (err, x0 + x + ox, y0 + y + oy, n, action, clip, name, k, mirrored)
    return best


def closer(real, calm, best, scale):
    """Tries parts of pixels, sizes and brightness around the best fit."""
    _, gx, gy, n, action, clip, name, k, mirrored = best
    out = (1e9,)
    for size in (0.88, 0.92, 0.96, 1.0, 1.04, 1.08, 1.12):
        for sx in np.arange(-1, 1.01, 0.25):
            for sy in np.arange(-1, 1.01, 0.25):
                x, y = gx + sx, gy + sy
                px, ox, oy = drawn(name, k, clip, mirrored, scale * size)
                x0, y0 = int(np.floor(x - ox)), int(np.floor(y - oy))
                px, ox, oy = drawn(name, k, clip, mirrored, scale * size, x - ox - x0, y - oy - y0)
                h, w = px.shape[:2]
                r, c = (v[y0 : y0 + h, x0 : x0 + w] for v in (real, calm))
                if r.shape[:2] != (h, w):
                    continue
                a = px[..., 3:] / 255
                made = px[..., :3] + (1 - a) * c
                body = a[..., 0] > 0.9
                err = float(np.abs(made - r)[a[..., 0] > 0.15].mean())
                if err < out[0]:
                    # How much brighter the real one is, by color.
                    gain = [float((made[body][:, i] * r[body][:, i]).sum() / max(1, (made[body][:, i] ** 2).sum())) for i in (2, 1, 0)]
                    out = (err, size, x, y, gain, made, r, c)
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("recordings", nargs="+")
    ap.add_argument("--sheet")
    ap.add_argument("--unit")
    ap.add_argument("--from", type=float, default=0, dest="start", help="ms, skips what was placed before")
    ap.add_argument("--after", type=float, default=480, help="ms after the last tap. Units show up 300 to 550 ms after it")
    a = ap.parse_args()
    rows, sums = [], defaultdict(list)
    for folder in map(Path, a.recordings):
        times = [float(t) for t in (folder / "pictures.txt").read_text().split()]
        base, happened = events(folder)
        grid, scale = base["grid"], base["grid"][2] / TILE
        moments = []
        for e in happened:
            if e["what"] != "place" or e["unit"] not in units() or a.unit not in (None, e["unit"]) or e["at"] < a.start:
                continue
            k = min(range(len(times)), key=lambda i: abs(times[i] - e["at"] - a.after))
            before = [i for i in range(len(times)) if times[i] < e["at"] - 250 * len(e["on"]) - 600][-1]
            moments.append((e, (k, before, max(0, before - 5))))
        frames = pictures(folder, {i for _, three in moments for i in three})
        for e, three in moments:
            if not all(i in frames for i in three):
                continue
            real, calm, calmer = (frames[i].astype(np.float32) for i in three)
            for a_, b_ in e["on"][-1:]:
                at = screen(grid, a_, b_)
                best = fit(real, calm, units()[e["unit"]], at, scale, round(grid[2] * 0.7))
                if len(best) == 1:
                    continue
                err, size, x, y, gain, made, r, c = closer(real, calm, best, scale)
                h, w = r.shape[:2]
                y0, x0 = int(y - h / 2), int(x - w / 2)
                noise = float(np.abs(calm - calmer)[y0 : y0 + h, x0 : x0 + w].mean())
                print(f"{folder.name} {e['unit']:12} look {best[3]:2} {best[6][4:]:24} {best[7]} {'mirrored' if best[8] else '        '} off {(x - at[0]) / grid[2]:+.2f} {(y - at[1]) / grid[2]:+.2f} tiles, size {size:.2f}, brightness {' '.join(f'{g:.2f}' for g in gain)}, differs {err:.1f}, noise {noise:.1f}", flush=True)
                sums[e["unit"]].append((err, size, *gain))
                rows.append((err, np.hstack([c, r, made])))
    for name, v in sums.items():
        v = np.median(np.array(sorted(v)[: max(1, len(v) // 2)]), 0)
        print(f"{name:14} best half: differs {v[0]:.1f}, size {v[1]:.2f}, brightness {v[2]:.2f} {v[3]:.2f} {v[4]:.2f}")
    if a.sheet and rows:
        big = [cv2.resize(im.clip(0, 255).astype(np.uint8), None, fx=5, fy=5, interpolation=cv2.INTER_NEAREST) for _, im in sorted(rows, key=lambda r: r[0])[:12]]
        w, h = max(b.shape[1] for b in big), max(b.shape[0] for b in big)
        cells = [cv2.copyMakeBorder(b, 2, h - b.shape[0] + 2, 2, w - b.shape[1] + 2, cv2.BORDER_CONSTANT) for b in big]
        cells += [np.zeros_like(cells[0])] * (-len(cells) % 3)
        cv2.imwrite(a.sheet, np.vstack([np.hstack(cells[i : i + 3]) for i in range(0, len(cells), 3)]))


if __name__ == "__main__":
    main()
