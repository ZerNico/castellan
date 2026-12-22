"""Checks detected buildings against the game's own sprites.

A detection says "a cannon, about here". This compares the cannon's sprites of
every level with the pixels at the nearest tiles, which confirms the type and
gives the exact tile and level.
"""

import functools
from dataclasses import dataclass

import cv2
import numpy as np

from gen.assets import CRAFTED, TILE, building_types, frame, full_frames, looks, sprites

# Sprites of the same building in another mode, like an X-Bow aiming at air.
MODES = ("_air", "_multi", "_t1", "_t2", "_t3", "_t4", "_t5", "_default", "_up", "_down")
STATES = ("fill0.3", "fill0.65", "fill0.99", *(f"aim{k}" for k in range(2, 16, 2)), "empty", "closed")


@dataclass
class Match:
    type: str
    level: int  # 0 is a ruin
    a: int
    b: int
    size: int
    # Left over difference: 0 is a perfect match, 1 is no better than one flat color.
    rest: float
    sprite: str


@functools.lru_cache(maxsize=64)
def _looks(kind: str) -> list[tuple[int, str, int]]:
    """(level, sprite, frame) of everything a building type can look like."""
    out = []
    have = sprites()
    for lv in building_types()[kind].levels:
        names = [lv.export] + [lv.export + m for m in MODES] + [f"{s}:{lv.export}" for s in STATES]
        if lv.other:
            names += [lv.other] + [f"{s}:{lv.other}" for s in STATES]
        # Levels named with one of their modes, like the Spell Tower's, have the others too.
        if kind == "Spell Tower":
            names += [n for n in looks(lv.export) if ":" not in n]
        names = [n for n in dict.fromkeys(names) if n in have]
        for name in names:
            shown = full_frames(name)
            out += [(lv.level, name, i) for i in shown[:: max(1, len(shown) // 4)]]
    if kind == "Crafting Station":
        out += [(1, name, 0) for name in CRAFTED if name in have]
    if kind == "Clan Castle":
        out.append((0, "alliance_castle_lvl1_broken", 0))
    return out


@functools.lru_cache(maxsize=8192)
def _template(name: str, index: int, scale: float):
    """Sprite at screen scale: colors (BGR), solid mask, origin, how varied its colors are."""
    sp = np.asarray(frame(name, index)).astype(np.float32)
    alpha = sp[..., 3:] / 255
    size = max(4, round(sp.shape[1] * scale)), max(4, round(sp.shape[0] * scale))
    small = cv2.resize(np.concatenate([sp[..., :3] * alpha, alpha], 2), size, interpolation=cv2.INTER_AREA)
    mask = (small[..., 3] > 0.92).astype(np.float32)
    if mask.sum() < 25:
        return None
    color = (small[..., :3] / np.maximum(small[..., 3:], 1e-3))[..., ::-1].astype(np.float32)
    solid = color[mask > 0]
    ox, oy = sprites()[name].origin
    return color, np.dstack([mask] * 3), (ox * scale, oy * scale), float(((solid - solid.mean(0)) ** 2).mean()), int(mask.sum())


def _compare(image: np.ndarray, grid, scale: float, name: str, index: int, spots) -> tuple[float, tuple[int, int]] | None:
    """Smallest leftover of a sprite over the given top tiles."""
    t = _template(name, index, scale)
    if t is None:
        return None
    color, mask, (ox, oy), varied, solid = t
    h, w = image.shape[:2]
    th, tw = color.shape[:2]
    best = None
    for a, b in spots:
        x, y = grid.screen(a, b)
        x, y = round(x - ox), round(y - oy)
        if x < 1 or y < 1 or x + tw + 1 > w or y + th + 1 > h:
            continue
        diff = cv2.matchTemplate(image[y - 1 : y + th + 1, x - 1 : x + tw + 1], color, cv2.TM_SQDIFF, mask=mask)
        rest = float(diff.min()) / (3 * solid) / (varied + 150)
        if best is None or rest < best[0]:
            best = rest, (a, b)
    return best


def best_match(image: np.ndarray, grid, kinds, a: int, b: int, reach: int = 1, max_th: int = 99) -> Match | None:
    """The best fitting sprite among the building types `kinds` with its top
    tile within `reach` tiles of (a, b). `image` is BGR floats. Levels above
    what Town Hall `max_th` allows are left out."""
    if image.dtype != np.float32:
        image = image.astype(np.float32)
    scale = round(grid.t / TILE, 3)
    best = None
    for kind in kinds:
        building = building_types()[kind]
        allowed = {lv.level for lv in building.levels if lv.th <= max_th} | {0}
        # One look per level finds the likely ones, all their states decide.
        options = [k for k in _looks(kind) if k[0] in allowed]
        first = {}
        for level, name, index in options:
            first.setdefault((level, name.split(":")[-1]), (name, index))
        rough = []
        for (level, _), (name, index) in first.items():
            m = _compare(image, grid, scale, name, index, [(a, b)])
            if m:
                rough.append((m[0], level))
        rough.sort()
        likely = {level for _, level in rough[:4]}
        spots = [(a + i, b + j) for i in range(-reach, reach + 1) for j in range(-reach, reach + 1)]
        for level, name, index in options:
            if level not in likely:
                continue
            m = _compare(image, grid, scale, name, index, spots if index == 0 and ":" not in name else [(a, b)])
            if m and (best is None or m[0] < best.rest):
                best = Match(kind, level, *m[1], building.size, m[0], name)
    return best


def levels(image: np.ndarray, grid, buildings) -> list[Match | None]:
    """The level of every building, given as (type, a, b). The Town Hall comes
    first, because it limits the others."""
    image = image.astype(np.float32)
    max_th = 99
    for kind, a, b in buildings:
        if kind == "Town Hall":
            m = best_match(image, grid, [kind], a, b)
            if m and m.rest < 0.6:
                max_th = m.level
    return [best_match(image, grid, [kind], a, b, 0, max_th) for kind, a, b in buildings]


@functools.lru_cache(maxsize=1)
def _wall_sprites() -> list[tuple[int, str]]:
    have = sprites()
    out = []
    for lv in building_types()["Wall"].levels:
        for part in ("", "_1", "_2", "_3", "_corner", "_corner_1", "_corner_2", "_corner_3"):
            if lv.export + part in have:
                out.append((lv.level, lv.export + part))
    return out


def walls(image: np.ndarray, grid, tiles, max_th: int = 99, most: float = 0.9) -> dict[tuple[int, int], tuple[int, float]]:
    """Which of the given tiles hold a wall: {(a, b): (level, leftover)}."""
    image = image.astype(np.float32)
    scale = round(grid.t / TILE, 3)
    allowed = {lv.level for lv in building_types()["Wall"].levels if lv.th <= max_th}
    looks = [k for k in _wall_sprites() if k[0] in allowed]

    def score(level_looks, a, b):
        found = [(m[0], level) for level, name in level_looks if (m := _compare(image, grid, scale, name, 0, [(a, b)]))]
        return min(found, default=(9.0, 0))

    # Bases use a few wall levels. Find them on a sample of tiles first.
    rough = {t: score(looks, *t) for t in list(tiles)[:: max(1, len(tiles) // 150)]}
    used = [level for rest, level in rough.values() if rest < 0.7]
    likely = {level for level in used if used.count(level) >= max(1, len(used) // 12)}
    few = [k for k in looks if k[0] in likely]
    out = {}
    for t in tiles if few else ():
        rest, level = score(few, *t)
        # Walls score up to 0.8, anything else above 1.
        if rest < most:
            out[t] = (level, rest)
    return out
