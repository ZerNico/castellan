"""Reads the scouting loot (gold, elixir, dark elixir), also through the clouds.

Two steps:

- `locate(frame)` on a clear scouting frame finds the coin and drop icons near
  the top left. That fixes the rows and the UI scale for this device (notch
  or not, any resolution), so it runs once per session.
- `read(frame, layout)` then reads the digits right of each icon on every
  frame. The clouds blend white over the screen, which scales contrast but
  keeps shapes, so normalized matching of the digit shapes keeps working
  while they clear.

    python prototype/loot.py build      # cut icon and digit templates from reference frames
    python prototype/loot.py test       # check on the Pixel and Redroid frames

Prototype for the bot's Rust reader.
"""

import os
import sys
from dataclasses import dataclass
from pathlib import Path

import cv2
import numpy as np

RE = Path(os.environ.get("CASTELLAN_DATA", Path(__file__).resolve().parents[1] / "data"))
STORE = RE / "templates/loot.npz"
PIXEL = RE / "touch/device/20261221-134225"
REDROID = RE / "screens/redroid/test"

# Icons, cut from clear frames: (file, frame height, x0, y0, x1, y1).
ICONS = {
    "gold": (REDROID / "f_scout.png", 720, 32, 88, 63, 117),
    "elixir": (REDROID / "f_scout.png", 720, 32, 128, 60, 160),
    "dark": (PIXEL / "scenes_full/f_0252.png", 570, 104, 131, 131, 157),
}
# Digits, cut from clear Pixel crops (loot box at x 95, y 62 of the 1280x570 frame).
DIGIT_CROPS = [("l_0064.png", "124 436/136 319/6 186"), ("l_0172.png", "455 501/121 449/5 718"), ("l_0268.png", "197 535/468 878/3 793")]
DIGIT_ROWS = [(6, 30), (38, 62), (71, 95)]
PAD = 2


def white(im):
    hsv = cv2.cvtColor(im, cv2.COLOR_BGR2HSV)
    return (hsv[..., 2] > 215) & (hsv[..., 1] < 60)


def gray(im):
    return cv2.cvtColor(im, cv2.COLOR_BGR2GRAY).astype(np.float32)


def build():
    out = {}
    for name, (f, h, x0, y0, x1, y1) in ICONS.items():
        out["icon_" + name] = cv2.imread(str(f))[y0:y1, x0:x1]
        out["icon_" + name + "_h"] = np.array(h)
    # Digits: segment the white fill, keep glyph plus outline as the mask.
    samples, masks = {}, {}
    for crop, truth in DIGIT_CROPS:
        im = cv2.imread(str(PIXEL / "scout" / crop))
        g, fill = gray(im), white(im).astype(np.uint8)
        shape = cv2.dilate(fill, np.ones((5, 5), np.uint8))
        for (y0, y1), value in zip(DIGIT_ROWS, truth.split("/")):
            n, _, st, _ = cv2.connectedComponentsWithStats(fill[y0:y1, 36:150], 8)
            bs = sorted((x + 36, y + y0, w, hh) for x, y, w, hh, a in st[1:] if a > 10 and hh >= 8)
            run = []
            for b in bs:
                if run and b[0] - (run[-1][0] + run[-1][2]) > 16:
                    break
                run.append(b)
            digits = value.replace(" ", "")
            assert len(run) == len(digits), (crop, value, run)
            for (x, y, w, hh), d in zip(run, digits):
                samples.setdefault(d, []).append(g[y - PAD:y + hh + PAD, x - PAD:x + w + PAD])
                masks.setdefault(d, []).append(shape[y - PAD:y + hh + PAD, x - PAD:x + w + PAD].astype(np.float32))
    for d in samples:
        h = max(p.shape[0] for p in samples[d])
        w = max(p.shape[1] for p in samples[d])
        out["digit_" + d] = np.mean([cv2.resize(p, (w, h)) for p in samples[d]], axis=0)
        out["digit_" + d + "_m"] = (np.mean([cv2.resize(m, (w, h)) for m in masks[d]], axis=0) > 0.5).astype(np.float32)
    # The coin's size in the Pixel frames the digits come from, to scale digits on other screens.
    px = cv2.imread(str(PIXEL / "scenes_full/f_0252.png"))
    out["digit_coin_px"] = np.array(find_icon(px, out["icon_gold"], 720, (0.0, 0.0, 0.35, 0.45))[1])
    np.savez(STORE, **out)
    print("templates:", sorted(k for k in out if not k.endswith(("_h", "_m"))), "coin on Pixel", out["digit_coin_px"])


def load():
    z = np.load(STORE)
    return {k: z[k] for k in z.files}


def find_icon(frame, tpl, tpl_h, region):
    """Best match of an icon in a region (fractions of the frame): score,
    icon height in pixels, and box."""
    h, w = frame.shape[:2]
    x0, y0, x1, y1 = int(region[0] * w), int(region[1] * h), int(region[2] * w), int(region[3] * h)
    roi = frame[y0:y1, x0:x1]
    best = (0.0, 0, None)
    for k in np.arange(0.85, 1.2, 0.025):
        s = h / tpl_h * k
        t = cv2.resize(tpl, None, fx=s, fy=s, interpolation=cv2.INTER_AREA)
        if t.shape[0] > roi.shape[0] or t.shape[1] > roi.shape[1]:
            continue
        r = cv2.matchTemplate(roi, t, cv2.TM_CCOEFF_NORMED)
        _, v, _, (mx, my) = cv2.minMaxLoc(r)
        if v > best[0]:
            best = (float(v), t.shape[0], (x0 + mx, y0 + my, t.shape[1], t.shape[0]))
    return best


@dataclass
class Layout:
    # Per resource: the strip (x0, y0, x1, y1) where its digits are.
    rows: dict
    # Digit template scale on this screen.
    scale: float


def locate(frame, T, min_score=0.8):
    """Finds the loot rows on a clear scouting frame, or None."""
    rows = {}
    coin_h = None
    for name in ("gold", "elixir", "dark"):
        v, ih, box = find_icon(frame, T["icon_" + name], int(T["icon_" + name + "_h"]), (0.0, 0.05, 0.3, 0.5))
        if v < min_score:
            continue
        x, y, w, hh = box
        rows[name] = (x + w + 1, int(y - 0.15 * hh), int(x + w + 6.5 * hh), int(y + 1.15 * hh))
        if name == "gold":
            coin_h = ih
    # Gold and elixir are on every base; dark elixir only on some.
    if "gold" not in rows or "elixir" not in rows:
        return None
    return Layout(rows, coin_h / float(T["digit_coin_px"]))


def read_row(g, strip, digits, scale, min_score):
    x0, y0, x1, y1 = strip
    region = g[max(0, y0):y1, max(0, x0):x1]
    hits = []
    for d, (t, m) in digits.items():
        ts = cv2.resize(t, None, fx=scale, fy=scale, interpolation=cv2.INTER_LINEAR)
        ms = (cv2.resize(m, None, fx=scale, fy=scale, interpolation=cv2.INTER_NEAREST) > 0.5).astype(np.float32)
        if region.shape[0] < ts.shape[0] or region.shape[1] < ts.shape[1]:
            continue
        r = np.nan_to_num(cv2.matchTemplate(region, ts, cv2.TM_CCOEFF_NORMED, mask=ms), nan=0.0, posinf=0.0, neginf=0.0)
        for x, s in enumerate(r.max(axis=0)):
            hits.append((float(s), x, d, ts.shape[1]))
    hits.sort(reverse=True)
    pad = PAD * scale
    taken = []
    for s, x, d, w in hits:
        if s < min_score:
            break
        if all(x + w - 2 * pad <= tx or x >= tx + tw - 2 * pad for tx, tw, _, _ in taken):
            taken.append((x, w, d, s))
    taken.sort()
    out, last = [], None
    for x, w, d, s in taken:
        if last is not None and x - last > 16 * scale:
            break
        out.append((x, w, d, s))
        last = x + w
    out = grouped(out, scale)
    return "".join(d for _, _, d, _ in out), min((s for *_, s in out), default=0.0)


def grouped(glyphs, scale):
    """Keeps the longest prefix that is laid out like a number: groups of three
    digits from the right, split by a space wider than the others. Drops
    scenery read as extra digits at the end."""
    for end in range(len(glyphs), 0, -1):
        gs = glyphs[:end]
        gaps = [b[0] - a[0] - a[1] for a, b in zip(gs, gs[1:])]
        wide = [g for i, g in enumerate(gaps) if (end - 1 - i) % 3 == 0]
        close = [g for i, g in enumerate(gaps) if (end - 1 - i) % 3]
        if min(wide, default=99) > max(close, default=-99) + scale and max(close, default=0) < 3 * scale:
            return gs
    return []


def read(frame, layout, T, min_score=0.6):
    """{resource: digits} and the weakest digit score."""
    g = gray(frame)
    digits = {k[6:]: (T[k], T[k + "_m"]) for k in T if k.startswith("digit_") and len(k) == 7}
    vals, worst = {}, 1.0
    for name, strip in layout.rows.items():
        v, s = read_row(g, strip, digits, layout.scale, min_score)
        vals[name] = v
        worst = min(worst, s)
    return vals, worst


def count(frame, left, T):
    """How many troops the card starting at `left` has, or None."""
    k = frame.shape[0] / 720
    strip = [round(v) for v in (left + 40 * k, 584 * k, left + 96 * k, 622 * k)]
    digits = {n[6:]: (T[n], T[n + "_m"]) for n in T if n.startswith("digit_") and len(n) == 7}
    v, _ = read_row(gray(frame), strip, digits, 1.32 * k, 0.62)
    return int(v) if v else None


class Reader:
    """Reads loot frame by frame and accepts a value once two frames agree."""

    def __init__(self):
        self.T = load()
        self.layout = None
        self.last = None

    def feed(self, frame):
        if self.layout is None:
            self.layout = locate(frame, self.T)
            if self.layout is None:
                return None
        vals, _ = read(frame, self.layout, self.T)
        if not all(vals.values()):
            self.last = None
            return None
        same = vals == self.last
        self.last = vals
        return {k: int(v) for k, v in vals.items()} if same else None


def test():
    T = load()
    for f in ["f_scout.png", "f_scout_fade2.png", "f_scout_fade3.png"]:
        im = cv2.imread(str(REDROID / f))
        lay = locate(cv2.imread(str(REDROID / "f_scout.png")), T)
        print("redroid", f, read(im, lay, T), "scale", round(lay.scale, 3))
    for i in (252, 253, 160, 207, 245):
        im = cv2.imread(str(PIXEL / f"scenes_full/f_{i:04d}.png"))
        lay = locate(cv2.imread(str(PIXEL / "scenes_full/f_0252.png")), T)
        print("pixel", i, read(im, lay, T))


if __name__ == "__main__":
    {"build": build, "test": test}[sys.argv[1]]()
