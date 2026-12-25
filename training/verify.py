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
    frame: int = 0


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
                best = Match(kind, level, *m[1], building.size, m[0], name, index)
    return best


def closer_level(image: np.ndarray, grid, kind: str, level: int, a: int, b: int, max_th: int = 99) -> int:
    """`level`, or the one that looks nearly as good over the whole sprite but
    clearly better where the two differ. Some levels only differ in a few pixels."""
    image = image.astype(np.float32)
    scale = round(grid.t / TILE, 3)
    allowed = {lv.level for lv in building_types()[kind].levels if lv.th <= max_th}
    best = {}
    for lv, name, index in _looks(kind):
        m = _compare(image, grid, scale, name, index, [(a, b)]) if lv in allowed else None
        if m and (lv not in best or m[0] < best[lv][0]):
            best[lv] = (m[0], name, index)
    others = [(rest, lv) for lv, (rest, *_) in best.items() if lv != level]
    if level not in best or not others or min(others)[0] > 1.12 * best[level][0]:
        return level
    other = min(others)[1]

    def laid(name, index):
        color, mask, (ox, oy), *_ = _template(name, index, scale)
        x, y = grid.screen(a, b)
        x, y = round(x - ox), round(y - oy)
        h, w = color.shape[:2]
        part = image[y - 1 : y + h + 1, x - 1 : x + w + 1]
        dx, dy = cv2.minMaxLoc(cv2.matchTemplate(part, color, cv2.TM_SQDIFF, mask=mask))[2]
        full, solid = np.zeros_like(image), np.zeros(image.shape[:2], bool)
        spot = slice(y - 1 + dy, y - 1 + dy + h), slice(x - 1 + dx, x - 1 + dx + w)
        full[spot], solid[spot] = color, mask[..., 0] > 0
        return full, solid

    (one, there), (two, too) = laid(*best[level][1:]), laid(*best[other][1:])
    where = there & too & (np.abs(one - two).max(2) > 45)
    if where.sum() < 20:
        return level
    # Something in front shouldn't decide.
    off = [np.minimum(np.abs(image - x)[where].mean(1), 90).mean() for x in (one, two)]
    return other if off[0] > 1.25 * off[1] else level


def settings(image: np.ndarray, grid, kind: str, level: int, a: int, b: int) -> dict:
    """What a building is set to, for the simulator's base: whether X-Bows shoot at
    air and Inferno Towers at many, whether those are empty, where an Air Sweeper
    points, and what stands on a Crafting Station. Only what differs from the default."""
    if kind not in ("X-Bow", "Inferno Tower", "Air Sweeper", "Crafting Station"):
        return {}
    match = best_match(image, grid, [kind], a, b, 0)
    if match is None or match.rest > 1.3:
        return {}
    if kind == "Crafting Station":
        # The same order as in the table of archetypes, by the sprites' names.
        names = {"cake_thrower": "Cake Thrower", "headhunter_tower": "Headhunter Tower", "inferno_candle": "Inferno Candle"}
        # The Headhunter Tower turns its gun, so it never fits well. The others do.
        if match.rest > 0.6:
            return {"type": "Headhunter Tower"}
        return next(({"type": n} for k, n in names.items() if match.sprite.startswith(k)), {})
    if kind == "Air Sweeper":
        # Eight ways clockwise, from the one down to the right, which is along x.
        # The name says it for some, the picture's number for the others.
        aimed = match.sprite.split(":")[0]
        way = int(aimed[3:]) // 2 if aimed.startswith("aim") else match.frame
        return {"facing": 45 * way}
    out = {"alt": True} if match.sprite.endswith(("_air", "_multi")) else {}
    # An X-Bow looks nearly the same without ammunition.
    return out | ({"empty": True} if kind == "Inferno Tower" and match.sprite.startswith("empty:") else {})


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


@functools.lru_cache(maxsize=2)
def _wall_sprites(kind: str = "Wall") -> list[tuple[int, str]]:
    have = sprites()
    out = []
    for lv in building_types()[kind].levels:
        for part in ("", "_1", "_2", "_3", "_corner", "_corner_1", "_corner_2", "_corner_3"):
            if lv.export + part in have:
                out.append((lv.level, lv.export + part))
    return out


def walls(image: np.ndarray, grid, tiles, max_th: int = 99, most: float = 0.9, kind: str = "Wall") -> dict[tuple[int, int], tuple[int, float]]:
    """Which of the given tiles hold a wall: {(a, b): (level, leftover)}."""
    image = image.astype(np.float32)
    scale = round(grid.t / TILE, 3)
    allowed = {lv.level for lv in building_types()[kind].levels if lv.th <= max_th}
    looks = [k for k in _wall_sprites(kind) if k[0] in allowed]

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



# What looks like a wall but isn't one.
GRAVES = ("tombstone", "tombstone_xmas", "tombstone_dark", "tombstone_hero")


def covered(shape, grid, matches) -> list[tuple[tuple[int, int, int], np.ndarray]]:
    """Per building its (a, b, size) and the pixels it draws over."""
    scale = round(grid.t / TILE, 3)
    out = []
    for m in matches:
        if m is None:
            continue
        # Without a good match it still hides something, so take the sprite anyway.
        t = _template(m.sprite, 0, scale)
        if t is None:
            continue
        _, mask, (ox, oy), *_ = t
        x, y = grid.screen(m.a, m.b)
        x, y = round(x - ox), round(y - oy)
        full = np.zeros(shape[:2], bool)
        h, w = mask.shape[:2]
        x0, y0, x1, y1 = max(0, x), max(0, y), min(shape[1], x + w), min(shape[0], y + h)
        if x1 > x0 and y1 > y0:
            full[y0:y1, x0:x1] = mask[y0 - y : y1 - y, x0 - x : x1 - x, 0] > 0
        # Edges are blended, a pixel around counts as covered too.
        out.append(((m.a, m.b, m.size), cv2.dilate(full.astype(np.uint8), np.ones((3, 3), np.uint8)) > 0))
    return out


def seen_part(image: np.ndarray, grid, names, tile, covers) -> tuple[float, str, float, float]:
    """How well sprites fit a tile by the pixels that nothing in front covers,
    without the worst quarter, because villagers and decorations aren't known.
    (leftover, best sprite, visible share, leftover of just flat ground)."""
    a, b = tile
    scale = round(grid.t / TILE, 3)
    x, y = grid.screen(a, b)
    behind = [full for (a1, b1, n), full in covers if a < a1 + n and b < b1 + n]
    best = (9.0, "", 0.0, 9.0)
    for name in names:
        t = _template(name, 0, scale)
        if t is None:
            continue
        color, mask, (ox, oy), varied, solid = t
        h, w = color.shape[:2]
        for dy in (-1, 0, 1):
            for dx in (-1, 0, 1):
                x0, y0 = round(x - ox) + dx, round(y - oy) + dy
                if x0 < 0 or y0 < 0 or x0 + w > image.shape[1] or y0 + h > image.shape[0]:
                    continue
                use = mask[..., 0] > 0
                for full in behind:
                    use = use & ~full[y0 : y0 + h, x0 : x0 + w]
                n = int(use.sum())
                if n < 12:
                    continue
                real, most = image[y0 : y0 + h, x0 : x0 + w][use], int(0.75 * n)
                trimmed = lambda off: float(np.partition((off**2).mean(1), most)[: most + 1].mean()) / (varied + 150)
                rest = trimmed(real - color[use])
                if rest < best[0]:
                    best = rest, name, n / solid, trimmed(real - np.median(real, 0))
    return best


def ring(image: np.ndarray, grid, buildings, matches, state: np.ndarray, origin: tuple[int, int], max_th: int = 99, kind: str = "Wall") -> tuple[dict, dict]:
    """The walls of a base, {(a, b): (level, leftover)}, and why tiles that
    aren't clear were counted or not. `buildings` are (type, a, b) on whole
    tiles, `matches` what `levels` says about them, `state` and `origin` come
    from `zone.zone_map`.

    One missing wall opens a base, so those behind buildings matter: their
    visible part decides, and if there's none, the walls beside them."""
    image = image.astype(np.float32)
    kinds = building_types()
    used = {(a + i, b + j) for k, a, b in buildings for i in range(kinds[k].size) for j in range(kinds[k].size)}
    # The red line is easy to misread below graves, so look a tile further.
    zone = (state == 1).astype(np.uint8)
    known = zone.any()
    if not known:
        # Without a line, everywhere around the buildings.
        for a, b in used:
            zone[max(0, a - origin[0] - 6) : a - origin[0] + 7, max(0, b - origin[1] - 6) : b - origin[1] + 7] = 1
    near = cv2.dilate(zone, np.ones((3, 3), np.uint8))
    tiles = [(int(i) + origin[0], int(j) + origin[1]) for i, j in np.argwhere(near)]
    tiles = [t for t in tiles if t not in used]
    rough = walls(image, grid, tiles, max_th, 9.0, kind)
    first = {t: v for t, v in rough.items() if v[1] < 0.7}
    if not first:
        return {}, {}
    have = [v[0] for v in first.values()]
    levels_used = {lv for lv in have if have.count(lv) >= max(2, len(have) // 20)} or set(have)
    every = {name: level for level, name in _wall_sprites(kind) if level <= max(lv.level for lv in kinds[kind].levels if lv.th <= max_th)}
    looks = {name: level for name, level in every.items() if level in levels_used}
    graves = [g for g in GRAVES if g in sprites()]
    covers = covered(image.shape, grid, matches)
    out, why, open_, tried = {}, {}, {}, set()

    def look(t, looks):
        """(leftover, level, visible share, what else it could be: a grave or ground)"""
        rest, name, share, flat = seen_part(image, grid, looks, t, covers)
        grave = seen_part(image, grid, graves, t, covers)[0]
        return rest, looks.get(name, 0), share, min(0.8 * grave, 0.85 * flat)

    for t in tiles:
        a, b = t
        x, y = grid.screen(a + 0.5, b + 0.3)
        x, y, r = round(x), round(y), round(grid.t / 3)
        behind = [full[max(0, y - r) : y + r, max(0, x - r) : x + r] for (a1, b1, n), full in covers if a < a1 + n and b < b1 + n]
        if rough.get(t, (0, 9.0))[1] > 2 and not any(part.any() for part in behind):
            open_[t] = (9.0, 0, 1.0, 0.0)  # Clearly nothing, unless it's another level.
            continue
        rest, level, share, other = look(t, looks)
        if share >= 0.4 and rest < min(0.45, other):
            out[t] = (level, rest)
        else:
            open_[t] = (rest, level, share, other)
    usual = max(levels_used, key=have.count)
    sides = ((0, 1), (1, 0), (0, -1), (-1, 0))

    def between(t, reach):
        """Between two walls in a line, over at most `reach` tiles that nobody can see."""
        for i, j in ((1, 0), (0, 1)):
            ends = []
            for way in (1, -1):
                for n in range(1, reach + 1):
                    p = (t[0] + way * n * i, t[1] + way * n * j)
                    if p in out:
                        ends.append(n)
                        break
                    if p not in open_ or open_[p][2] >= 0.4:
                        break
            if len(ends) == 2 and sum(ends) <= reach + 1:
                return True
        return False

    while True:
        more = {}
        for t in list(open_):
            joins = sum((t[0] + i, t[1] + j) in out for i, j in sides)
            if joins and t not in tried:
                # A single wall of another level, like at a corner.
                tried.add(t)
                open_[t] = min(open_[t], look(t, every))
            rest, level, share, other = open_[t]
            if share < 0.4 and (between(t, 3) or joins >= 2):
                more[t] = (level if rest < 0.6 else usual, rest, "hidden")
            elif joins and rest < min(0.45, other) or joins >= 2 and rest < min(0.9, other):
                more[t] = (level, rest, "weak")
        if not more:
            break
        for t, (level, rest, reason) in more.items():
            out[t], why[t] = (level, rest), reason
            del open_[t]
    # Rocks look like walls too, but they don't block any ground.
    left = set(out)
    while left:
        group, todo = set(), [left.pop()]
        while todo:
            a, b = todo.pop()
            group.add((a, b))
            joined = {(a + i, b + j) for i in (-1, 0, 1) for j in (-1, 0, 1)} & left
            left -= joined
            todo += joined
        if known and sum(int(zone[a - origin[0], b - origin[1]]) for a, b in group) * 2 < len(group) or not known and len(group) < 3:
            for t in group:
                del out[t]
                why[t] = "rock"
    for t, (rest, _, _, other) in open_.items():
        joins = sum((t[0] + i, t[1] + j) in out for i, j in sides)
        if joins >= 2 and rest < 1.2:
            why[t] = "no"
    return out, why


def more_walls(images: list[np.ndarray], grid, known: dict, skip: set, kind: str = "Wall") -> dict[tuple[int, int], tuple[int, float]]:
    """Walls that go on from the `known` ones, seen in most of the pictures. For
    pictures from the end of a battle, when nothing stands in front anymore."""
    levels_used = {level for level, _ in known.values()}
    looks = {name: level for level, name in _wall_sprites(kind) if level in levels_used}
    graves = [g for g in GRAVES if g in sprites()]
    images = [image.astype(np.float32) for image in images]
    out, tried, last = {}, set(known) | skip, set(known)
    line = lambda a, b: any(all(t in known or t in out for t in pair) for pair in (((a - 1, b), (a + 1, b)), ((a, b - 1), (a, b + 1))))
    while last:
        next_to = {(a + i, b + j) for a, b in last for i, j in ((0, 1), (1, 0), (0, -1), (-1, 0))} - tried
        tried |= next_to
        last = set()
        for t in next_to:
            seen = []
            for image in images:
                rest, name, _, flat = seen_part(image, grid, looks, t, [])
                # Between two walls in a line it's likely one, like at a junction.
                most, ground = (0.75, 1.1) if line(*t) else (0.35, 0.85)
                if rest < min(most, 0.8 * seen_part(image, grid, graves, t, [])[0], ground * flat):
                    seen.append((rest, looks[name]))
            if len(seen) * 2 > len(images):
                rest, level = min(seen)
                out[t] = (level, round(rest, 2))
                last.add(t)
    return out
