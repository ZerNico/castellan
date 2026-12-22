"""The red line: where troops can't be placed, and where to place them.

The game draws an orange-red outline around the base (and any buildings away
from it) during the attack. Everything it encloses is off limits. `zone()`
finds that area from the line's color; `deploy_spots()` picks places just
outside it on one side, spread along the edge the way a player taps them.

    python prototype/redline.py FRAME...     # draw zone and spots into /tmp/redline_*.png
"""

import math
import random
import sys

import cv2
import numpy as np


def line_mask(frame):
    """Pixels of the red line: orange-red, unlike grass (green) and rocks (grey)."""
    b, g, r = (frame[..., i].astype(np.int16) for i in range(3))
    return (((r - g) > 30) & ((g - b) > 40) & (r > 150)).astype(np.uint8)


def hud_mask(h, w):
    """Screen areas covered by the attack HUD, never tapped."""
    m = np.zeros((h, w), np.uint8)
    m[int(0.80 * h):, :] = 1                              # troop bar
    m[:int(0.34 * h), :int(0.24 * w)] = 1                 # loot box
    m[:int(0.2 * h), int(0.72 * w):] = 1                  # resources
    m[int(0.58 * h):, int(0.82 * w):] = 1                 # Next / damage
    m[int(0.58 * h):, :int(0.18 * w)] = 1                 # End Battle
    m[:int(0.12 * h), int(0.4 * w):int(0.6 * w)] = 1      # timer
    return m


def zone(frame):
    """Off-limits area as a mask, or None if no line is visible."""
    h, w = frame.shape[:2]
    line = line_mask(frame)
    # Bridge small gaps where buildings or text sit on the line.
    k = max(3, int(h / 120)) | 1
    closed = cv2.morphologyEx(line, cv2.MORPH_CLOSE, cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (k, k)))
    # Areas enclosed by the line: holes in its contours.
    contours, hier = cv2.findContours(closed, cv2.RETR_CCOMP, cv2.CHAIN_APPROX_SIMPLE)
    if hier is None:
        return None
    out = np.zeros((h, w), np.uint8)
    min_area = (h * 0.03) ** 2  # a decoration's own outline is far smaller than a building's zone
    for c, (_, _, _, parent) in zip(contours, hier[0]):
        if cv2.contourArea(c) >= min_area:
            cv2.drawContours(out, [c], -1, 1, cv2.FILLED)
    return out if out.any() else None


SIDES = {"top": (0, -1), "right": (1, 0), "bottom": (0, 1), "left": (-1, 0),
         "top-left": (-1, -0.75), "top-right": (1, -0.75), "bottom-left": (-1, 0.75), "bottom-right": (1, 0.75)}


def deploy_spots(frame, n, side=None, rng=random, margin=None):
    """`n` places just outside the zone on one side, spread along its edge,
    with uneven spacing and distance like a player's taps. Returns (spots, side)."""
    h, w = frame.shape[:2]
    z = zone(frame)
    if z is None:
        return [], None
    margin = margin or int(h * rng.uniform(0.022, 0.04))
    ring = cv2.dilate(z, cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (2 * margin + 1, 2 * margin + 1)))
    edge, _ = cv2.findContours(ring, cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_NONE)
    pts = np.vstack([c.reshape(-1, 2) for c in edge])
    blocked = hud_mask(h, w)
    ok = np.array([0 <= x < w and 0 <= y < h and not blocked[y, x] for x, y in pts])
    pts = pts[ok]
    if len(pts) == 0:
        return [], None
    cx, cy = np.argwhere(z)[:, ::-1].mean(axis=0)
    # Sides whose edge is visible and clear of the HUD.
    def side_pts(s):
        dx, dy = SIDES[s]
        dirs = np.arctan2(pts[:, 1] - cy, pts[:, 0] - cx)
        want = math.atan2(dy, dx)
        d = np.abs((dirs - want + math.pi) % (2 * math.pi) - math.pi)
        return pts[d < 0.45]
    sides = [s for s in SIDES if len(side_pts(s)) > 10]
    if not sides:
        return [], None
    side = side if side in sides else rng.choice(sides)
    cand = side_pts(side)
    # A stretch of the edge around a random point on that side.
    order = np.argsort(np.arctan2(cand[:, 1] - cy, cand[:, 0] - cx))
    cand = cand[order]
    mid = rng.randrange(len(cand))
    span = max(4, int(len(cand) * rng.uniform(0.35, 0.7)))
    seg = cand[max(0, mid - span // 2):mid + span // 2 + 1]
    out = []
    for i in range(n):
        p = seg[min(len(seg) - 1, int(rng.betavariate(1.3, 1.3) * len(seg)))]
        # Out from the zone a little more or less, and a little along the edge.
        vx, vy = p[0] - cx, p[1] - cy
        d = math.hypot(vx, vy) or 1
        push = rng.uniform(0, 0.012 * h)
        x = p[0] + vx / d * push + rng.gauss(0, 0.004 * h)
        y = p[1] + vy / d * push + rng.gauss(0, 0.004 * h)
        xi, yi = int(round(x)), int(round(y))
        if 0 <= xi < w and 0 <= yi < h and not z[yi, xi] and not blocked[yi, xi]:
            out.append((x, y))
    return out, side


if __name__ == "__main__":
    for i, f in enumerate(sys.argv[1:]):
        im = cv2.imread(f)
        z = zone(im)
        vis = im.copy()
        if z is not None:
            vis[z > 0] = (vis[z > 0] * 0.5 + np.array([0, 0, 200]) * 0.5).astype(np.uint8)
        spots, side = deploy_spots(im, 20, rng=random.Random(i))
        for x, y in spots:
            cv2.circle(vis, (int(x), int(y)), 5, (255, 255, 0), 2)
        cv2.imwrite(f"/tmp/redline_{i}.png", vis)
        print(f, "zone px", 0 if z is None else int(z.sum()), "side", side, "spots", len(spots))
