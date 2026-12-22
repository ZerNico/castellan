"""The no-deploy zone as a tile map.

The game outlines the zone with a red line along tile edges and tints the
ground inside it. `fit_grid` finds the tile grid from the line (starting from
detected buildings when there are any), `zone_map` decides for every tile
whether it's blocked, from the line and the tint together: the cut between
blocked and free tiles that agrees best with both. Every building blocks its
own tiles and one around them, so blocked areas are made of 3x3 squares.

    python prototype/zone.py FRAME...     # draws the map into /tmp/zone_*.png
"""

import sys
from dataclasses import dataclass

import cv2
import numpy as np
from scipy.sparse import csr_matrix
from scipy.sparse.csgraph import maximum_flow

RATIO = 0.75
ON, SMOOTH, TONE = 10, 60, 45
FREE, BLOCKED, UNKNOWN = 0, 1, 2


@dataclass
class Grid:
    """Tile (a, b)'s top corner is at x + (a - b) t / 2, y + (a + b) 0.75 t / 2."""

    x: float
    y: float
    t: float

    def screen(self, a, b):
        return self.x + (a - b) * self.t / 2, self.y + (a + b) * self.t * RATIO / 2

    def tile(self, x, y):
        u, v = (x - self.x) * 2 / self.t, (y - self.y) * 2 / (self.t * RATIO)
        return (v + u) / 2, (v - u) / 2


def hud_mask(h: int, w: int) -> np.ndarray:
    """Where the attack HUD can cover the village."""
    m = np.zeros((h, w), bool)
    m[int(0.80 * h):] = True                               # troop bar
    m[:int(0.34 * h), :int(0.24 * w)] = True               # loot box
    m[:int(0.23 * h), int(0.75 * w):] = True               # resources
    m[int(0.63 * h):, int(0.80 * w):] = True               # Next
    m[int(0.70 * h):, :int(0.15 * w)] = True               # End Battle
    m[:int(0.11 * h), int(0.43 * w):int(0.57 * w)] = True  # timer
    return m


def text_mask(frame: np.ndarray) -> np.ndarray:
    """The hint text: pure white and black strokes in the lower middle."""
    h, w = frame.shape[:2]
    white = (frame.min(2) > 235).astype(np.uint8)
    white[: int(0.5 * h)] = 0
    white[:, : int(0.2 * w)] = 0
    white[:, int(0.8 * w):] = 0
    if white.sum() < 0.004 * h * w:
        return np.zeros((h, w), bool)
    k = max(3, int(h * 0.012)) | 1
    return cv2.dilate(white, np.ones((k, k), np.uint8)) > 0


def line_score(frame: np.ndarray) -> np.ndarray:
    """How much redder each pixel is than the ground a few pixels beside it,
    on both sides across one of the two line directions."""
    f = frame.astype(np.float32)
    red = f[..., 2] - 0.5 * f[..., 1] - 0.5 * f[..., 0]
    red = cv2.GaussianBlur(red, (0, 0), 0.6)
    d = max(3, round(frame.shape[0] / 720 * 4))
    out = np.zeros(red.shape, np.float32)
    for dy, dx in ((d, int(d * 0.75)), (d, -int(d * 0.75))):
        a = np.roll(red, (dy, dx), (0, 1))
        b = np.roll(red, (-dy, -dx), (0, 1))
        out = np.maximum(out, red - np.maximum(a, b))
    return np.clip(out, 0, 40)


def straight(score: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    """Only the parts that run straight along one of the tile directions, unlike
    tombstones and roofs: the score along lines of constant a, and of constant b."""
    n = max(9, round(score.shape[0] / 720 * 15))
    hit = np.clip(score / 12, 0, 1).astype(np.float32)
    # A pixel wide of the line is still on it.
    wide = cv2.dilate(hit, np.ones((2, 1), np.uint8))
    out = []
    for sx in (-1, 1):  # constant a runs down to the left, constant b down to the right
        best = np.zeros(score.shape, np.float32)
        for end in (0, 1):  # the pixel can be at either end of the piece
            k = np.zeros((2 * n + 1, 2 * n + 1), np.float32)
            for i in range(n + 1):
                d = i if end else -i
                k[n + round(d * RATIO), n + sx * d] = 1
            best = np.maximum(best, cv2.filter2D(wide, -1, k / k.sum()))
        out.append(np.where((best > 0.8) & (score > 6), np.minimum(score, 20), 0))
    return out[0], out[1]


def grid_from_boxes(boxes) -> Grid | None:
    """The grid that puts detected footprints on whole tiles. Their size gives
    a first guess, their distances to each other the exact one."""
    if len(boxes) < 6:
        return None
    x, y, width, n = np.array(boxes, float).T
    guess = np.median(width / n)
    cx, cy = x.mean(), y.mean()
    best = (0, None)
    for t in np.geomspace(guess * 0.93, guess * 1.07, 400):
        u, v = (x - cx) * 2 / t, (y - cy) * 2 / (t * RATIO)
        # Top corners in tiles, as angles: they agree when all are whole tiles apart.
        turn = [np.exp(2j * np.pi * (c / 2 - n / 2)).mean() for c in (v + u, v - u)]
        # Slightly smaller tiles fit as well by chance, so stay near the guess.
        score = abs(turn[0]) + abs(turn[1]) - 2 * abs(np.log(t / guess))
        if score > best[0]:
            pa, pb = (np.angle(k) / (2 * np.pi) for k in turn)
            best = score, Grid(cx + (pa - pb) * t / 2, cy + (pa + pb) * t * RATIO / 2, float(t))
    return best[1] if best[0] > 1.0 else None


def fit_grid(frame: np.ndarray, boxes=(), t_range=None) -> Grid | None:
    """The tile grid the red line lies on. `boxes` are detected footprints as
    (center x, center y, width, tiles), and narrow the search."""
    h, w = frame.shape[:2]
    rough = grid_from_boxes(boxes)
    if rough:
        t_range = (0.994 * rough.t, 1.006 * rough.t)
    score = line_score(frame)
    score[hud_mask(h, w) | text_mask(frame)] = 0
    lines = []
    for part in straight(score):
        ys, xs = np.nonzero(part)
        lines.append((xs, ys, part[ys, xs]))
    if min(len(l[0]) for l in lines) < 25:
        return rough
    if t_range is None:
        if len(boxes) >= 3:
            t = float(np.median([b[2] / b[3] for b in boxes]))
            t_range = (0.93 * t, 1.07 * t)
        else:
            t_range = (h * 0.03, h * 0.062)  # zoom levels the game shows bases at
    cx, cy = w / 2, h / 2

    def value(t):
        """Line pixels pile up at one phase per direction when t is right.
        Bins are the same size in pixels for every t, so none has an advantage."""
        bins = max(12, round(t * 1.4))
        out = []
        for (xs, ys, s), sign in zip(lines, (1, -1)):
            c = ((ys - cy) / RATIO + sign * (xs - cx)) / t
            hist = np.bincount(((c % 1) * bins).astype(int) % bins, s, bins)
            smooth = hist + 0.6 * (np.roll(hist, 1) + np.roll(hist, -1))
            k = int(smooth.argmax())
            near = [(k + d) % bins for d in (-1, 0, 1)]
            off = sum(d * hist[n] for d, n in zip((-1, 0, 1), near)) / max(1e-6, sum(hist[n] for n in near))
            # What random pixels would give by chance is worth nothing.
            out.append(((smooth[k] - 2.2 * s.sum() / bins) / s.sum(), (k + 0.5 + off) / bins))
        return out[0][0] + out[1][0], out[0][1], out[1][1]

    # The line spans up to 40 tiles, so t must be right to a fraction of a percent.
    ts = np.geomspace(*t_range, max(40, int(np.log(t_range[1] / t_range[0]) / 0.0012)))
    best = max(ts, key=lambda t: value(t)[0])
    fine = np.linspace(best * 0.998, best * 1.002, 21)
    t = max(fine, key=lambda t: value(t)[0])
    _, pa, pb = value(t)
    # Corner of the tile (0, 0): both phases zero.
    x, y = cx + (pa - pb) * t / 2, cy + (pa + pb) * t * RATIO / 2
    grid = Grid(x, y, float(t))
    if rough:
        # Both must agree on where tiles start, or the line was something else.
        a, b = grid.tile(rough.x, rough.y)
        if max(abs(a - round(a)), abs(b - round(b))) > 0.25:
            return rough
    return grid


def tile_window(grid: Grid, h: int, w: int):
    """Tile ranges that cover the screen."""
    c = [grid.tile(x, y) for x, y in ((0, 0), (w, 0), (0, h), (w, h))]
    a0, a1 = int(np.floor(min(p[0] for p in c))), int(np.ceil(max(p[0] for p in c)))
    b0, b1 = int(np.floor(min(p[1] for p in c))), int(np.ceil(max(p[1] for p in c)))
    return a0, a1, b0, b1


def zone_map(frame: np.ndarray, grid: Grid, footprints=()):
    """Every tile's state as an array [a - a0, b - b0], and (a0, b0).
    `footprints` are detected buildings as (a, b, size) in tiles."""
    h, w = frame.shape[:2]
    a0, a1, b0, b1 = tile_window(grid, h, w)
    na, nb = a1 - a0, b1 - b0
    hidden = hud_mask(h, w) | text_mask(frame)
    score = line_score(frame)
    lab = cv2.cvtColor(cv2.GaussianBlur(frame, (0, 0), 1.0), cv2.COLOR_BGR2LAB).astype(np.float32)

    A, B = np.meshgrid(np.arange(a0, a1), np.arange(b0, b1), indexing="ij")
    # Sample points inside each tile, away from its edges.
    g = (np.arange(6) + 0.5) / 6 * 0.7 + 0.15
    ga, gb = (v.ravel() for v in np.meshgrid(g, g, indexing="ij"))
    X, Y = grid.screen(A[..., None] + ga, B[..., None] + gb)
    xi, yi = np.rint(X).astype(int), np.rint(Y).astype(int)
    on = (xi >= 0) & (xi < w) & (yi >= 0) & (yi < h)
    xi, yi = xi.clip(0, w - 1), yi.clip(0, h - 1)
    on &= ~hidden[yi, xi]
    seen = on.mean(-1)
    px = np.where(on[..., None], lab[yi, xi], np.nan)
    with np.errstate(all="ignore"):
        import warnings

        with warnings.catch_warnings():
            warnings.simplefilter("ignore")
            med = np.nanmedian(px, 2)
            spread = np.nanmedian(np.abs(px - med[:, :, None]), 2).sum(-1)

    # Line strength along each tile edge: how much of it has a red pixel on it.
    def edge(pa, pb):
        k = np.linspace(0.08, 0.92, 15)
        best = np.zeros(A.shape + (15,), np.float32)
        vis = np.zeros(A.shape + (15,), bool)
        for o in (-1, 0, 1):
            ex, ey = grid.screen(A[..., None] + pa(k), B[..., None] + pb(k))
            ex, ey = np.rint(ex).astype(int), np.rint(ey).astype(int) + o
            ok = (ex >= 0) & (ex < w) & (ey >= 0) & (ey < h)
            ex, ey = ex.clip(0, w - 1), ey.clip(0, h - 1)
            ok &= ~hidden[ey, ex]
            best = np.maximum(best, np.where(ok, score[ey, ex], 0))
            vis |= ok
        n = vis.sum(-1)
        frac = np.where(n > 3, ((best > ON) & vis).sum(-1) / np.maximum(n, 1), np.nan)
        return frac

    ea = edge(lambda k: 0 * k, lambda k: k)  # between (a-1, b) and (a, b)
    eb = edge(lambda k: k, lambda k: 0 * k)  # between (a, b-1) and (a, b)

    # The tint's step in color, learned from the strong line edges themselves.
    strong_a, strong_b = np.nan_to_num(ea) > 0.75, np.nan_to_num(eb) > 0.75
    flat = (spread < np.nanpercentile(spread[seen > 0.7], 70)) & (seen > 0.7) if (seen > 0.7).any() else seen > 2
    steps = []
    for i, j in zip(*np.nonzero(strong_a)):
        if i > 0 and flat[i, j] and flat[i - 1, j]:
            steps.append(med[i, j] - med[i - 1, j])
    for i, j in zip(*np.nonzero(strong_b)):
        if j > 0 and flat[i, j] and flat[i, j - 1]:
            steps.append(med[i, j] - med[i, j - 1])
    step = None
    if len(steps) >= 6:
        v = np.array(steps)
        v = np.where((v[:, 1] < 0)[:, None], -v, v)  # inside is redder
        step = np.median(v, 0)

    # Cut: neighbors want the same state unless the line runs between them.
    n = na * nb
    idx = np.arange(n).reshape(na, nb)
    rows, cols, caps = [], [], []

    def link(p, q, c):
        rows.extend([p, q]); cols.extend([q, p]); caps.extend([c, c])

    def same(e, i, j, i2, j2):
        if np.isnan(e):
            return 25
        return int(4 + SMOOTH * max(0.0, 0.55 - e))

    for i in range(na):
        for j in range(nb):
            if i:
                link(idx[i, j], idx[i - 1, j], same(ea[i, j], i, j, i - 1, j))
            if j:
                link(idx[i, j], idx[i, j - 1], same(eb[i, j], i, j, i, j - 1))
    src, dst = n, n + 1
    want = np.zeros((na, nb))  # above 0 pulls to blocked
    # Every building blocks its tiles and one around them.
    known = np.zeros((na, nb), bool)
    for a, b, s in footprints:
        i, j = a - a0, b - b0
        known[max(0, i - 1) : max(0, i + s + 1), max(0, j - 1) : max(0, j + s + 1)] = True
    vote = np.zeros((na, nb))
    if step is None and known.any():
        # No clear line edges to learn from: compare known zone ground with the edge of the map.
        step = np.array([-9.0, 12.0, 0.0])
    if step is not None and np.hypot(*step[1:]) > 1:
        # Pairs across a strong edge vote for which side is redder.
        axis = step / (np.linalg.norm(step) ** 2)
        for i, j in zip(*np.nonzero(np.nan_to_num(ea) > 0.6)):
            if i and flat[i, j] and flat[i - 1, j]:
                d = float(np.clip((med[i, j] - med[i - 1, j]) @ axis, -1, 1))
                vote[i, j] += d
                vote[i - 1, j] -= d
        for i, j in zip(*np.nonzero(np.nan_to_num(eb) > 0.6)):
            if j and flat[i, j] and flat[i, j - 1]:
                d = float(np.clip((med[i, j] - med[i, j - 1]) @ axis, -1, 1))
                vote[i, j] += d
                vote[i, j - 1] -= d
        want += 30 * vote
        # These tiles show what blocked and free ground look like around here.
        inside, outside = np.argwhere((vote > 0.4) | (known & flat)), np.argwhere(vote < -0.4)
        if len(inside) >= 3 and len(outside) >= 3:
            def nearby(at, p, k=6):
                d = np.hypot(*(at - p).T)
                near = np.argsort(d)[:k]
                return np.median(med[tuple(at[near].T)], 0), d[near].mean()

            for i, j in np.argwhere(flat):
                (m1, d1), (m0, d0) = nearby(inside, (i, j)), nearby(outside, (i, j))
                v = (med[i, j] - (m1 + m0) / 2) @ axis * 2
                off = med[i, j] - np.where(v > 0, m1, m0)
                odd = np.linalg.norm(off - (off @ axis) * step) / np.linalg.norm(step)
                want[i, j] += TONE * np.clip(v, -1, 1) * np.exp(-min(d1, d0) / 8) * np.exp(-odd)
    want[known] += 400
    # The outermost tiles on screen are free unless something says otherwise.
    border = np.zeros((na, nb), bool)
    border[0] = border[-1] = border[:, 0] = border[:, -1] = True
    off = seen == 0
    want[border] -= 60
    for i in range(na):
        for j in range(nb):
            c = int(round(want[i, j]))
            if c > 0:
                rows.append(src); cols.append(idx[i, j]); caps.append(c)
            elif c < 0:
                rows.append(idx[i, j]); cols.append(dst); caps.append(-c)
    graph = csr_matrix((np.array(caps, np.int32), (rows, cols)), (n + 2, n + 2))
    flow = maximum_flow(graph, src, dst)
    rest = graph - flow.flow
    # Tiles still reachable from the source are blocked.
    from scipy.sparse.csgraph import breadth_first_order

    rest.data = np.maximum(rest.data, 0)
    rest.eliminate_zeros()
    reach = breadth_first_order(rest, src, return_predecessors=False)
    zone = np.zeros(n + 2, bool)
    zone[reach] = True
    zone = zone[:n].reshape(na, nb)
    # Blocked areas are unions of 3x3 squares.
    zone = cv2.morphologyEx(zone.astype(np.uint8), cv2.MORPH_OPEN, np.ones((3, 3), np.uint8)) > 0
    # An area without a line around it isn't a zone, just odd ground.
    count, part = cv2.connectedComponents(zone.astype(np.uint8), connectivity=4)
    for c in range(1, count):
        m = part == c
        rim = np.concatenate([ea[1:][m[1:] ^ m[:-1]], eb[:, 1:][m[:, 1:] ^ m[:, :-1]]])
        rim = rim[~np.isnan(rim)]
        if len(rim) and (rim > 0.5).mean() < 0.35:
            zone[m] = False
    state = np.where(zone, BLOCKED, FREE).astype(np.uint8)
    state[(seen < 0.4) & ~zone] = UNKNOWN
    state[off] = UNKNOWN
    return state, (a0, b0), {"ea": ea, "eb": eb, "step": step, "want": want}


def draw(frame, grid, state, origin, footprints=()):
    vis = frame.copy()
    over = frame.copy()
    colors = {BLOCKED: (40, 40, 255), UNKNOWN: (160, 160, 160)}
    for i in range(state.shape[0]):
        for j in range(state.shape[1]):
            c = colors.get(int(state[i, j]))
            if c is None:
                continue
            a, b = i + origin[0], j + origin[1]
            p = np.array([grid.screen(a, b), grid.screen(a + 1, b), grid.screen(a + 1, b + 1), grid.screen(a, b + 1)])
            cv2.fillPoly(over, [np.rint(p).astype(int)], c)
    vis = cv2.addWeighted(over, 0.35, vis, 0.65, 0)
    for a, b, s in footprints:
        p = np.array([grid.screen(a, b), grid.screen(a + s, b), grid.screen(a + s, b + s), grid.screen(a, b + s)])
        cv2.polylines(vis, [np.rint(p).astype(int)], True, (255, 255, 0), 1, cv2.LINE_AA)
    return vis


def snap(grid: Grid, detections, sizes):
    """Detected buildings as (type, a, b, size) on whole tiles."""
    out = []
    for name, x, y in detections:
        n = sizes[name]
        a, b = grid.tile(x, y)
        out.append((name, round(a - n / 2), round(b - n / 2), n))
    return out


if __name__ == "__main__":
    for i, f in enumerate(sys.argv[1:]):
        im = cv2.imread(f)
        grid = fit_grid(im)
        if grid is None:
            print(f, "no line found")
            continue
        state, origin, info = zone_map(im, grid)
        cv2.imwrite(f"/tmp/zone_{i}.png", draw(im, grid, state, origin))
        print(f, f"tile {grid.t:.2f} px, {int((state == BLOCKED).sum())} blocked, step {None if info['step'] is None else info['step'].round(1)}")
