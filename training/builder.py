"""Turns battles in the Builder Base that the bot recorded with CASTELLAN_RECORD into input for the
battle simulator, together with what really happened, for `coc-battle compare`.

    python builder.py                  # everything in data/loop/builder that's new
    python builder.py RECORDING...     # these again, too. Writes sim.json and sim.png
    python builder.py cards RECORDING  # where its cards are, for builder_watch

`crates/vision/examples/builder_watch.rs` reads damage and cards from the video first, into
`watch.jsonl` in the folder of the result. Everything is below CASTELLAN_SIM (data/loop/builder-sim),
in a folder with the recording's time. `fix.json` there corrects the base: {"remove": [[a, b]],
"add": [[type, level, a, b]]}, walls have the type "BB Wall". In a second village's it can also say
which "reinforcements" came: [[name, level]]. `heroes/*.png` are the heroes' cards.

A second village has a recording of its own right after the first one's. Both become one battle in the
first one's folder.

Levels, walls and the grid come from the first pictures, compared with the game's own sprites. What
landed when comes from the cards, what fell when from the damage and from how every building looks.
Traps can't be seen and are missing.
"""

import json
import os
import sys
from collections import Counter
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import cv2
import numpy as np
from scipy.optimize import linear_sum_assignment

import verify
import zone
from attacks import changed, draw, drops, settled, stands, suits
from fit import pictures
from gen.assets import MAP, RATIO, ROOT, TILE, building_types, sprites
from gen.render import DARK, LIT
from recording import likeness, patch, steady

OUT = Path(os.environ.get("CASTELLAN_SIM", ROOT / "loop/builder-sim"))
WALL = "BB Wall"
# The first pictures can be blurred. The buttons for boosts are gone this long after the first landing.
CALM, CLEAR = 3, 1000
# How many pictures between two looks at the buildings.
PATCHES = 2
# The hero's portrait on its card, and how far a card may be from where it was, in pixels.
PORTRAIT, SAME = (95, 600, 165, 672), 30
# How long after the note a unit lands, and how much later its card may show that.
LANDS, LATE = 270, 1300
SCRIPTED = 870
# The second village of a battle begins at most so many seconds after the first.
VILLAGE = 240
# A card's second unit is tapped this long after the first, and each further one after the last.
FOLLOWS, EARLY = (780, 250), 1000
# Hidden Teslas are looked for this often, and have to fit this well.
# Once it's found, less will do to see it again.
TESLA_EVERY, TESLA, AGAIN, SEEN = 600, 0.5, 300, 0.75
# Sparks cover it at times. A worse fit has to come twice at the same place.
SPARKS = 0.7
# Where the buttons are, and how often the look from before the battle counts, as `stands` needs.
BUTTONS, AHEAD = (170, 440, 610), 13
# Pictures that show whether there's a hole in the walls, in ms after the first landing.
SOME = (900, 2500, 4000, 6000)
# Where a wall was, its sprite fits worse than this.
BROKEN = 0.7
# A ruin fits this much worse than the building did.
RUIN = 0.8
# Buildings that hardly move, to see whether the grid is right, and those with two modes.
STILL = ("BB Gold Storage", "BB Elixir Storage", "BB Gold Mine", "BB Elixir Collector", "BB Air Bombs", "BB Star Laboratory", "BB Barracks", "BB Mega Tesla")
MODES = ("BB Archer Tower", "BB X-Bow")
# How far the camera can have moved, in pixels and size, and how badly buildings fit then.
MOVES, ZOOMS, SHIFTED = 70, (1, 0.985, 1.015, 0.97, 1.03), 0.4
# A level that fits this badly isn't believed if it's this far from what the others have.
POOR, FAR = 0.8, 2
# So many pictures in a row have to show that a card still fights.
SURE = 3
# How well walls have to fit once their brightness is evened out, which may be this much, and how
# far around the buildings to look.
DIM, LIGHT, AROUND = 0.7, (0.35, 1.25), 14
# How much the colors of a spot differ where it isn't just ground.
UNEVEN = 32
# Where the clock is, in pixels, and how many tiles of a wall it hides at most.
CLOCK, BELOW = (550, 0, 755, 82), 8
# Raised whenever `base_of` reads something in another way.
READING = 2
# The Healing Hut of the drill's account, from troops who had 8 to 10% more in the second village.
HEALING_HUT = 2


def grid_of(base: dict) -> zone.Grid:
    """The bot notes middles in tiles from the middle of the screen. Whole tiles say the rest."""
    x, y = base["middle"]
    t = base["tile"]
    boxes = [(x + (a - b) * t / 2, y + (a + b) * t * RATIO / 2, n * t, n) for _, a, b, n in base["buildings"]]
    grid = zone.grid_from_boxes(boxes)
    if grid is None:
        raise ValueError("no grid")
    return grid


def moved(image: np.ndarray, grid, found: list) -> zone.Grid | None:
    """The grid after the camera moved since the bot's note: where most of the buildings that stand still
    really are. Nothing if fewer than three agree."""
    image, most, out = image.astype(np.float32), 2, None
    for size in ZOOMS:
        middle = image.shape[1] / 2, image.shape[0] / 2
        near = zone.Grid(middle[0] + (grid.x - middle[0]) * size, middle[1] + (grid.y - middle[1]) * size, grid.t * size)
        votes = []
        for kind, a, b in found:
            if kind not in STILL:
                continue
            fits = []
            for _, name, index in verify._looks(kind):
                template = verify._template(name, index, round(near.t / TILE, 3)) if index == 0 else None
                if template is None:
                    continue
                color, mask, (ox, oy), varied, solid = template
                x, y = (round(v) for v in np.subtract(near.screen(a, b), (ox, oy)))
                left, top = max(0, x - MOVES), max(0, y - MOVES)
                part = image[top : max(0, y + MOVES + color.shape[0]), left : max(0, x + MOVES + color.shape[1])]
                if (np.array(part.shape[:2]) > color.shape[:2]).all():
                    least, _, at, _ = cv2.minMaxLoc(cv2.matchTemplate(part, color, cv2.TM_SQDIFF, mask=mask))
                    fits.append((least / (3 * solid) / (varied + 150), left + at[0] - x, top + at[1] - y))
            if fits and min(fits)[0] < 0.6:
                votes.append(min(fits)[1:])
        for one in votes:
            same = [v for v in votes if max(abs(np.subtract(v, one))) < 4]
            if len(same) > most:
                x, y = np.median(same, 0)
                most, out = len(same), zone.Grid(near.x + float(x), near.y + float(y), near.t)
    return out


def daylight(image: np.ndarray, grid, placed) -> np.ndarray:
    """The picture as bright as at day. It's dark away from buildings, and walls are, too."""
    h, w = image.shape[:2]
    f = 4
    light = np.zeros((h // f, w // f), np.float32)
    for a, b, n in placed:
        x, y = grid.screen(a + n / 2, b + n / 2)
        r = (n / 2 + 1.6) * grid.t / f
        cv2.ellipse(light, (int(x / f), int(y / f)), (int(r), int(r * RATIO)), 0, 0, 360, 1.0, -1)
    lit = cv2.GaussianBlur(light, (0, 0), 0.9 * grid.t / f)[..., None]
    shade = cv2.resize(np.float32(DARK) * (1 - lit) + np.float32(LIT) * lit, (w, h))[..., ::-1]
    return np.clip(image / shade, 0, 255).astype(np.float32)


def piece(tile: tuple[int, int], walls, level: int) -> str:
    """How the game draws a wall, see `_wall_piece` in gen/render.py."""
    a, b = tile
    back_a, front_a, back_b, front_b = (t in walls for t in ((a - 1, b), (a + 1, b), (a, b - 1), (a, b + 1)))
    side = "_3" if back_a and back_b else "_1" if back_a else "_2" if back_b else ""
    a_line, b_line = back_a and front_a and not (back_b or front_b), back_b and front_b and not (back_a or front_a)
    alone = not (back_a or front_a or back_b or front_b)
    name = f"secondVillage_wall_lvl{level}" + ("" if alone or a_line or b_line else "_corner") + ("" if alone else side)
    return name if name in sprites() else f"secondVillage_wall_lvl{level}"


def posts(images: list[np.ndarray], grid, walls: dict, used: set, matches) -> dict:
    """Walls at corners and where three meet. The next ones are drawn over them, so only what's left
    of them can be compared. One that's missing opens the base, because troops fit through. Something
    can stand in front of it, so the best of some pictures counts."""
    out, covers = {}, verify.covered(images[0].shape, grid, matches)
    while True:
        level = {t: v[0] for t, v in (walls | out).items()}
        more = {}
        for t in {(a + i, b + j) for a, b in level for i, j in ((0, 1), (1, 0), (0, -1), (-1, 0))} - set(level) - used:
            a, b = t
            if sum(n in level for n in ((a + 1, b), (a - 1, b), (a, b + 1), (a, b - 1))) < 2:
                continue
            every = set(level) | {t}
            front = [n for n in ((a + 1, b), (a, b + 1), (a + 1, b + 1)) if n in level]
            over = [verify.Match(WALL, level[n], *n, 1, 0.0, piece(n, every, level[n])) for n in front]
            hidden = covers + verify.covered(images[0].shape, grid, over)
            looks = {piece(t, every, one): one for one in {*level.values()}}
            rest, name, _, ground = min(verify.seen_part(image, grid, looks, t, hidden) for image in images)
            # Real ones are below 0.42 and others above 0.5, in 12 bases.
            if rest < 0.45 and (rest < 0.12 or rest < ground):
                more[t] = (looks[name], rest)
        if not more:
            return out
        out |= more


def dim_walls(image: np.ndarray, grid, walls: dict, used: set) -> dict:
    """Walls of other levels or away from the light, which `ring` misses. Here every piece may have a
    brightness of its own. In 5 bases 0.3% of the tiles without a wall fit better than `DIM`, and half
    of all walls do, so some in a row are surely walls."""
    image, scale = image.astype(np.float32), round(grid.t / TILE, 3)
    reach = lambda k: range(min(t[k] for t in used) - AROUND, max(t[k] for t in used) + AROUND + 1)
    tiles = [(a, b) for a in reach(0) for b in reach(1) if (a, b) not in used and (a, b) not in walls]
    corners, best = np.array([grid.screen(*t) for t in tiles]), {}
    for level, name in verify._wall_sprites(WALL):
        template = verify._template(name, 0, scale)
        if template is None:
            continue
        color, mask, origin, varied, solid = template
        # The best light makes the picture's sum with the sprite the sprite's with itself.
        own = float((color * color * mask).sum())
        both = cv2.matchTemplate(image, color * mask, cv2.TM_CCORR)
        light = np.clip(both / own, *LIGHT)
        rest = (cv2.matchTemplate(image * image, mask, cv2.TM_CCORR) / light**2 - 2 * both / light + own) / (3 * solid) / (varied + 150)
        # A pixel to each side counts, too.
        rest = cv2.erode(rest, cv2.getStructuringElement(cv2.MORPH_CROSS, (3, 3)))
        for t, (x, y) in zip(tiles, np.round(corners - origin).astype(int)):
            if 0 < y < rest.shape[0] - 1 and 0 < x < rest.shape[1] - 1 and rest[y, x] < best.get(t, (DIM, 0))[0]:
                best[t] = (float(rest[y, x]), level)
    out, left = {}, set(best)
    while left:
        group, todo = set(), [left.pop()]
        while todo:
            a, b = todo.pop()
            group.add((a, b))
            joined = {(a + i, b + j) for i, j in ((0, 1), (1, 0), (0, -1), (-1, 0))} & left
            left -= joined
            todo += joined
        joins = any((a + i, b + j) in walls for a, b in group for i, j in ((0, 1), (1, 0), (0, -1), (-1, 0)))
        if len(group) >= (2 if joins else 4):
            out |= {t: (best[t][1], round(best[t][0], 2)) for t in group}
    return out


def holes(images: list[np.ndarray], grid, walls: dict, used: set) -> dict:
    """Single tiles without a wall in a line or at a corner, where the pictures don't show plain ground.
    Junctions look unlike all sprites and buildings hide some, but ground is always nearly even. In 65
    of these, all below 29 were ground by eye and nearly all above 32 weren't."""
    out = {}
    for a, b in {(a + i, b + j) for a, b in walls for i, j in ((0, 1), (1, 0), (0, -1), (-1, 0))} - set(walls) - used:
        has = lambda i, j: (a + i, b + j) in walls
        line = has(-1, 0) and has(1, 0) or has(0, -1) and has(0, 1)
        corner = any(has(i, 0) and has(2 * i, 0) and has(0, j) and has(0, 2 * j) and not has(i, j) for i in (1, -1) for j in (1, -1))
        if not (line or corner):
            continue
        (x, y), t, looks = grid.screen(a + 0.5, b + 0.5), grid.t, []
        for image in images:
            part = image[max(0, int(y - 0.62 * t)) : int(y + 0.12 * t), max(0, int(x - 0.3 * t)) : int(x + 0.3 * t) + 1]
            looks.append(cv2.GaussianBlur(part.astype(np.float32), (3, 3), 0).reshape(-1, 3).std(0).mean() if part.size > 30 else 0)
        if np.median(looks) > UNEVEN:
            levels = [walls[n][0] for n in ((a + 1, b), (a - 1, b), (a, b + 1), (a, b - 1)) if n in walls]
            out[a, b] = (max(levels, key=levels.count), 9.0)
    # Several side by side are a corridor between two rows.
    alone = lambda a, b: not any(n in out for n in ((a + 1, b), (a - 1, b), (a, b + 1), (a, b - 1)))
    return {t: v for t, v in out.items() if alone(*t)}


def below_clock(grid, walls: dict, used: set) -> dict:
    """Walls that the clock hides all the time. If two of them end there, they're joined on the
    shortest way below it, the one with the fewest turns."""
    left, top, right, bottom = CLOCK
    sides = ((0, 1), (1, 0), (0, -1), (-1, 0))

    def hidden(t) -> bool:
        x, y = grid.screen(t[0] + 0.5, t[1] + 0.3)
        return left < x < right and top < y < bottom and t not in used and t not in walls

    ends = [t for t in walls if sum((t[0] + i, t[1] + j) in walls for i, j in sides) < 2 and any(hidden((t[0] + i, t[1] + j)) for i, j in sides)]
    best = None
    for end in ends:
        # Who came from where: the turns so far and the way.
        todo, seen = [(0, [end], None)], {}
        while todo:
            turns, way, last = todo.pop(0)
            for side in sides:
                t = way[-1][0] + side[0], way[-1][1] + side[1]
                now = turns + (last not in (None, side))
                if t in ends and t != end and len(way) > 1:
                    best = min(best or (99, 99, []), (len(way), now, way[1:]))
                elif hidden(t) and t not in way and len(way) <= BELOW and now <= seen.get((t, side), 9):
                    seen[t, side] = now
                    todo.append((now, [*way, t], side))
    levels = [walls[t][0] for t in ends]
    return {t: (max(levels, key=levels.count), 9.0) for t in best[2]} if best else {}


def base_of(folder: Path, noted: dict, first: int, stamps: list[int], out: Path):
    """(grid, {(a, b): (type, level, leftover)}, {(a, b): (level, leftover)}, which are in their other
    mode, notes), kept in
    base.json because it takes seconds."""
    keep = out / "base.json"
    kept = json.loads(keep.read_text()) if keep.exists() else [None]
    if kept[0] == READING:
        _, grid, buildings, walls, alts, notes = kept
        return zone.Grid(*grid), {tuple(k): tuple(v) for k, v in buildings}, {tuple(k): tuple(v) for k, v in walls}, [tuple(t) for t in alts], notes
    grid = grid_of(noted)
    later = int(np.searchsorted(stamps, first + CLEAR))
    seen = pictures(folder, {CALM, later})
    early, clear = seen[CALM], seen[later]
    kinds, found = building_types(), []
    for name, a, b, _ in noted["buildings"]:
        n = kinds["BB " + name].size
        x, y = noted["middle"][0] + (a - b) * noted["tile"] / 2, noted["middle"][1] + (a + b) * noted["tile"] * RATIO / 2
        a, b = grid.tile(x, y)
        found.append(("BB " + name, round(a - n / 2), round(b - n / 2)))
    grid = settled(early, grid, found, STILL)
    sizes = [(a, b, kinds[k].size) for k, a, b in found]

    def fits(grid) -> tuple:
        both = [verify.levels(image, grid, found) for image in (early, clear)]
        matches = [min((m for m in two if m), key=lambda m: m.rest, default=None) for two in zip(*both)]
        return float(np.median([m.rest if m else 9.0 for m in matches])), grid, matches

    best = fits(grid)
    if best[0] > SHIFTED and (other := moved(early, grid, found)):
        best = min(best, fits(other), key=lambda one: one[0])
    _, grid, matches = best
    state, origin, _ = zone.zone_map(early, grid, sizes)
    # The hall allows at least what stands there.
    needs = {(k, lv.level): lv.th for k in kinds if k.startswith("BB ") for lv in kinds[k].levels}
    hall = next((m.level for m in matches if m and m.type == "BB Builder Hall" and m.rest < 0.6), 10)
    hall = max([hall, *(needs.get((m.type, m.level), 0) for m in matches if m and m.rest < 0.4)])
    day = daylight(clear, grid, sizes)
    walls, why = verify.ring(day, grid, found, matches, state, origin, hall, WALL)
    buildings, alts = {}, []
    for (k, a, b), m in zip(found, matches):
        level = m.level if m else None
        if m and m.rest < 9:
            level = verify.closer_level(early, grid, k, level, a, b, hall)
        buildings[a, b] = (k, level, round(m.rest, 2) if m else 9.0)
        if m and k in MODES and "_air" in m.sprite:
            alts.append((a, b))
    walls = {t: (level, round(rest, 2)) for t, (level, rest) in walls.items()}
    # Villagers and gravestones look a bit like a single wall.
    beside = lambda a, b: any((a + i, b + j) in walls for i in (-1, 0, 1) for j in (-1, 0, 1) if i or j)
    walls = {t: v for t, v in walls.items() if beside(*t) or v[1] < 0.2}
    used = {(a + i, b + j) for a, b, n in sizes for i in range(n) for j in range(n)}
    more = posts([day], grid, walls, used, matches)
    walls |= {t: (level, round(rest, 2)) for t, (level, rest) in more.items()}
    why |= dict.fromkeys(more, "post")
    notes = [f"{t[0]},{t[1]} {why[t]}" for t in walls if t in why]
    keep.write_text(json.dumps([READING, [float(v) for v in (grid.x, grid.y, grid.t)], list(buildings.items()), list(walls.items()), alts, notes]))
    return grid, buildings, walls, alts, notes


def usual_levels(buildings: dict) -> list[str]:
    """Moving parts and troops in front spoil some levels. Those get the middle one of the base's
    other buildings that have as many. Changes `buildings` and tells what it changed."""
    most = {k: max(lv.level for lv in building_types()[k].levels) for k, *_ in buildings.values()}
    told = []
    for t, (kind, level, rest) in list(buildings.items()):
        same = sorted(lv for k, lv, r in buildings.values() if r < 0.6 and lv and most[k] == most[kind])
        if rest >= POOR and len(same) > 3 and abs((level or 0) - same[len(same) // 2]) > FAR:
            buildings[t] = (kind, same[len(same) // 2], rest)
            told.append(f"{kind[3:]} {t} level {level} taken as {buildings[t][1]}")
    return told


def teslas(folder: Path, grid, buildings: dict, walls: dict, stamps: list[int], span: tuple[int, int]) -> dict:
    """Hidden Teslas that showed up during the battle, {(a, b): (type, level, leftover)}."""
    kind, scale = "BB Hidden Tesla", round(grid.t / TILE, 3)
    size, kinds = building_types()[kind].size, building_types()
    taken = {(a + i, b + j) for (a, b), v in buildings.items() for i in range(kinds[v[0]].size) for j in range(kinds[v[0]].size)} | set(walls)
    corners = [grid.screen(a + i, b + i) for a, b in taken for i in (-2, 3)] + [grid.screen(a + i, b - i) for a, b in taken for i in (-2, 3)]
    (left, top), (right, bottom) = np.maximum(np.min(corners, 0), 0).astype(int), np.max(corners, 0).astype(int)
    looks = [k for k in verify._looks(kind) if k[2] == 0]
    found, twice = {}, Counter()
    for image in pictures(folder, {int(np.searchsorted(stamps, t)) for t in range(*span, TESLA_EVERY)}).values():
        part = image[top:bottom, left:right].astype(np.float32)
        for level, name, index in looks:
            color, mask, (ox, oy), varied, solid = verify._template(name, index, scale)
            here = set()
            rest = cv2.matchTemplate(part, color, cv2.TM_SQDIFF, mask=mask) / (3 * solid) / (varied + 150)
            for y, x in np.argwhere(rest < SPARKS):
                a, b = grid.tile(x + left + ox, y + top + oy)
                t = round(a), round(b)
                if max(abs(a - t[0]), abs(b - t[1])) < 0.15 and not any((t[0] + i, t[1] + j) in taken for i in range(size) for j in range(size)):
                    found[t] = min(found.get(t, (9.0, 0)), (float(rest[y, x]), level))
                    here.add((t, level))
            twice.update(here)
    out = {}
    for t, (rest, level) in sorted(found.items(), key=lambda f: f[1]):
        if (rest < TESLA or twice[t, level] > 1) and all(max(abs(t[0] - a), abs(t[1] - b)) >= size for a, b in out):
            out[t] = (kind, level, round(rest, 2))
    return out


def last_seen(folder: Path, grid, spots, stamps: list[int], span: tuple[int, int]) -> dict:
    """When each of some Hidden Teslas was seen the last time."""
    last = {}
    for k, image in pictures(folder, {int(np.searchsorted(stamps, t)) for t in range(*span, AGAIN)}).items() if spots else ():
        for t in spots:
            match = verify.best_match(image, grid, ["BB Hidden Tesla"], *t, 0)
            if match and match.rest < SEEN:
                last[t] = max(last.get(t, 0), stamps[k])
    return last


def standing(folder: Path, grid, buildings: dict, stamps: list[int], start: int, end: int) -> list[float]:
    """How much each building still looks like itself at the end, from 0 for a ruin to 1. Its own
    sprite says that better than how much a place changed, because troops and smoke cover many."""
    when = [int(np.searchsorted(stamps, t)) for t in (start - 300, start + CLEAR, end - 1500, end - 900, end - 300)]
    seen = pictures(folder, {CALM, *when})
    early, late = [seen[k] for k in (CALM, *when[:2]) if k in seen], [seen[k] for k in when[2:] if k in seen]
    out = []
    for (a, b), (kind, level, _) in buildings.items():
        rest = lambda image: verify.best_match(image, grid, [kind], a, b, 0)
        first = [m.rest for m in map(rest, early) if m]
        last = [m.rest for m in map(rest, late) if m]
        if not first or not last or kind == "BB Hidden Tesla":
            out.append(0.5)
            continue
        low = min(first)
        out.append(float(np.clip((RUIN + low - np.median(last)) / RUIN, 0, 1)))
    return out


def hero_of(image: np.ndarray) -> str:
    """Which hero is on the first card."""
    left, top, right, bottom = PORTRAIT
    crop = image[top:bottom, left:right]
    known = {f.stem: cv2.imread(str(f)) for f in (OUT / "heroes").glob("*.png")}
    return max(known, key=lambda name: likeness(crop, known[name]))


def card_series(watch: list[dict], stamps: list[int], cards: list[float]) -> list[list]:
    """Per card what it showed in every picture: (ms, state, count, health, charges)."""
    out = [[] for _ in cards]
    for t, row in zip(stamps, watch):
        for (x, state, _, health, _, charges), count in zip(row["cards"], row["counts"]):
            near = min(range(len(cards)), key=lambda i: abs(cards[i] - x))
            if abs(cards[near] - x) < SAME:
                out[near].append((t, state, count, health, charges))
    return out


def with_more(cards: list, taps: list[dict]) -> list:
    """Reinforcements can be out of view when the cards are noted. The taps say where theirs are."""
    out = [list(card) for card in cards]
    for x in sorted(tap["is"]["card"] for tap in taps):
        if all(abs(card[0] - x) > SAME for card in out):
            out.append([x, False, None])
    return out


def card_places(folder: Path) -> list[float]:
    lines = [json.loads(line) for line in (folder / "events.jsonl").read_text().splitlines() if line]
    army = next(e["is"] for e in lines if e["what"] == "army")
    # The first scripts went on to the second village in the same recording, with other cards.
    taps = [e for e in lines if e["what"] == "place"] if army["village"] == 2 else []
    return [card[0] for card in with_more(army["cards"], taps)]


def late_notes(taps: list[dict], series: list, places: list[float]) -> None:
    """Scripts note a landing only after they looked at the card, which is `SCRIPTED` later than the
    bot's own notes. Moves those to when it was tapped. In 33 recordings cards change 0.3 s after
    the bot's notes and 0.6 s before the scripts'."""
    ahead = []
    for tap in taps:
        seen = series[min(range(len(places)), key=lambda i: abs(places[i] - tap["is"]["card"]))]
        fights = [state == "fighting" for _, state, *_ in seen]
        change = next((seen[i][0] for i in range(len(seen)) if seen[i][2] is None and all(fights[i : i + 3])), None)
        if change is not None and abs(change - tap["at"]) < 2000:
            ahead.append(change - tap["at"])
    if ahead and np.median(ahead) < 0:
        for tap in taps:
            tap["at"] -= SCRIPTED


def every_tap(taps: list[dict], series: list, places: list[float]) -> list[dict]:
    """One note stands for all units of a card since the bot places them at once. The cards of 30
    battles show when the others land. If fewer are noted than the card had, one came before."""
    out = []
    for n, tap in enumerate(taps):
        units = tap["is"].get("units", 1)
        if units > 1:
            seen = [c for t, _, c, *_ in series[min(range(len(places)), key=lambda i: abs(places[i] - tap["is"]["card"]))] if c and t < tap["at"] - 1500]
            if seen and max(set(seen), key=seen.count) == units + 1 and n:
                out.append({"at": tap["at"] - EARLY, "is": tap["is"] | {"at": taps[n - 1]["is"]["at"], "units": 2}})
        out += [{"at": tap["at"] + (k and FOLLOWS[0] + FOLLOWS[1] * (k - 1)), "is": tap["is"]} for k in range(units)]
    return out


def landings(series: list, taps: list[dict], hero: bool) -> list[tuple[int, list[float]]]:
    """When and where the units of a card landed: the count or the card's look says when, the taps
    say where. A tap that placed nobody is left out."""
    if any(tap["is"].get("units", 1) > 1 for tap in taps):
        return [(tap["at"] + LANDS, tap["is"]["at"]) for tap in taps]
    counts = [(t, n) for t, _, n, _, _ in series if n is not None]
    start = [n for t, n in counts if t < taps[0]["at"]]
    if start and not hero:
        whole = max(set(start), key=start.count)
        when = drops(counts, whole)
    else:
        # Not ready anymore, and in the next pictures neither.
        ready = [state == "ready" for _, state, *_ in series]
        i = next((i for i in range(len(series)) if series[i][0] > taps[0]["at"] - 100 and not any(ready[i : i + 4])), None)
        when = [] if i is None else [series[i][0]]
        if hero:
            # Its card changes while it's selected, and there's only one tap.
            when = [taps[0]["at"] + LANDS]
    if not when and not start:
        when = [taps[0]["at"] + LANDS]
    out, left = [], list(taps)
    for t in when:
        # The last tap before that, or right after: notes are written after the tap.
        fits = [tap for tap in left if t - LATE < tap["at"] < t + 200]
        if fits:
            tap = fits[0]
            left = [other for other in left if other["at"] > tap["at"]]
            # The tap says when better, because a count can be covered for a moment.
            out.append((tap["at"] + LANDS, tap["is"]["at"]))
    # The cards can't always be read. In the end all of them are placed.
    if start and not hero and counts[-1][1] == 0 and len(out) < whole:
        used = [at for _, at in out]
        rest = [tap for tap in taps if tap["is"]["at"] not in used or tap["at"] > (out[-1][0] if out else 0)]
        out += [(tap["at"] + LANDS, tap["is"]["at"]) for tap in rest[len(out) - whole :]]
    return sorted(out, key=lambda land: land[0])


def outside(spot: tuple[float, float], solid: list) -> tuple[float, float]:
    """The closest place to a tap where troops can land, a tile away from everything. The game takes
    taps a little inside the line, too."""
    boxes = np.array([(a - 1.01, b - 1.01, a + n + 1.01, b + n + 1.01) for a, b, n in solid])
    free = lambda x, y: not ((x > boxes[:, 0]) & (y > boxes[:, 1]) & (x < boxes[:, 2]) & (y < boxes[:, 3])).any()
    if free(*spot):
        return spot
    steps = np.arange(-6, 6.01, 0.1)
    tries = sorted(((i * i + j * j, spot[0] + i, spot[1] + j) for i in steps for j in steps))
    return next(((x, y) for _, x, y in tries if free(x, y)), spot)


def village(folder: Path) -> tuple[dict, str]:
    """One village: its base, what landed and what happened. The number of the village is in it."""
    cv2.setNumThreads(1)
    out = OUT / folder.name.removeprefix("builder-")
    lines = [json.loads(line) for line in (folder / "events.jsonl").read_text().splitlines() if line]
    noted, army = lines[0]["is"], next(e["is"] for e in lines if e["what"] == "army")
    stamps = [int(t) for t in (folder / "pictures.txt").read_text().split()]
    watch = [json.loads(line) for line in (out / "watch.jsonl").read_text().splitlines()]
    stamps = stamps[: len(watch)]
    fix = json.loads((out / "fix.json").read_text()) if (out / "fix.json").exists() else {}
    # The first scripts went on to the second village without a new recording. That part has no base.
    done = 100 * army["village"]
    over = next((t for t, row in zip(stamps, watch) if (row["damage"] or 0) >= done), None)
    if over is not None:
        lines = [e for e in lines if e["at"] < over + 500]
        watch = [row for t, row in zip(stamps, watch) if t < over + 1500]
        stamps = stamps[: len(watch)]
    taps = [e for e in lines if e["what"] == "place"]
    army["cards"] = with_more(army["cards"], taps)
    middles = [card[0] for card in army["cards"]]
    late_notes(taps, card_series(watch, stamps, middles), middles)
    taps = every_tap(taps, card_series(watch, stamps, middles), middles)
    grid, buildings, walls, alts, notes = base_of(folder, noted, taps[0]["at"], stamps, out)
    notes = notes + usual_levels(buildings)
    for a, b in fix.get("remove", []):
        buildings.pop((a, b), None)
        walls.pop((a, b), None)
    for kind, level, a, b in fix.get("add", []):
        if kind == WALL:
            walls[a, b] = (level, 0.0)
        else:
            buildings[a, b] = (kind, level, 0.0)

    # Who landed when and where.
    places = [card[0] for card in army["cards"]]
    series = card_series(watch, stamps, places)
    for one in series:
        early = [n for t, _, n, _, _ in one if n is not None and t < taps[0]["at"] - 500]
        if early and early[-1] < max(set(early), key=early.count) and early[-1] < max(early):
            raise ValueError("units landed before the first noted one")
    card_at = lambda x: min(range(len(places)), key=lambda i: abs(places[i] - x))
    lands = []
    for n, (_, hero, _) in enumerate(army["cards"]):
        mine = [e for e in taps if card_at(e["is"]["card"]) == n]
        if mine:
            here = landings(series[n], mine, hero)
            lands += [(t, n, at) for t, at in here]
            if len(here) != len(mine):
                notes.append(f"card {n}: {len(mine)} taps, {len(here)} landed")
    lands.sort(key=lambda land: land[0])
    zero = lands[0][0]

    # Buildings hide walls behind them, but not once they're ruins.
    kinds = building_types()
    last = max(t for t, row in zip(stamps, watch) if row["damage"] is not None)
    solid = [(*t, kinds[v[0]].size) for t, v in buildings.items()]
    taken = {(a + i, b + j) for a, b, n in solid for i in range(n) for j in range(n)}
    ends = []
    dim = dim_walls(pictures(folder, {CALM})[CALM], grid, walls, taken)
    if dim:
        walls |= dim
        notes.append(f"{len(dim)} walls in another light")
    if walls:
        some = pictures(folder, {CALM, *(int(np.searchsorted(stamps, zero + t)) for t in SOME)}).values()
        some = [daylight(image, grid, solid) for image in some]
        walls |= posts(some, grid, walls, taken, [])
        ends = pictures(folder, {int(np.searchsorted(stamps, last - early)) for early in (1800, 1000, 300)}).values()
        ends = [daylight(image, grid, solid) for image in ends]
        seen_late = verify.more_walls(ends, grid, walls, taken | {tuple(t) for t in fix.get("remove", [])}, WALL)
        walls |= seen_late
        # What was broken by the end shows at the start.
        walls |= posts(ends + some, grid, walls, taken, [])
        if seen_late:
            notes.append(f"{len(seen_late)} walls seen at the end")

    if walls:
        filled = holes(list(pictures(folder, {CALM, *(int(np.searchsorted(stamps, zero + t)) for t in SOME)}).values()), grid, walls, taken)
        walls |= filled
        filled |= below_clock(grid, walls, taken)
        walls |= filled
        if filled:
            notes.append(f"{len(filled)} holes filled")

    # What fell when.
    before = 100 * (army["village"] - 1)
    percent = [(t, row["damage"] - before) for t, row in zip(stamps, watch) if row["damage"] is not None and before <= row["damage"] <= done]
    percent = steady([p for p in percent if p[0] >= zero - 300], True)
    count = len(buildings)
    steps = [(zero, 0)] + [p for p in percent if p[1] > 0]
    fits = lambda total: all(any(-(-100 * n // total) == p for n in range(total + 1)) for _, p in steps)
    total = next((n for n in range(count, count + 8) if fits(n)), count) if len(steps) > 4 else count
    if total != count:
        end = max(t for t, row in zip(stamps, watch) if row["damage"] is not None)
        showed = list(teslas(folder, grid, buildings, walls, stamps, (zero, end)).items())[: total - count]
        buildings |= dict(showed)
        count += len(showed)
        notes.append(", ".join(f"Hidden Tesla {t} level {v[1]} leftover {v[2]}" for t, v in showed) or "no Tesla showed")
    if total != count:
        notes.append(f"{total - count} of {total} buildings are hidden")
    fallen = lambda p: next((n for n in range(total + 1) if -(-100 * n // total) == p), round(p * total / 100))
    odd = [p for _, p in steps if -(-100 * fallen(p) // total) != p]
    if odd:
        notes.append(f"{odd}% fit no whole building out of {total}")
    marks = [t for (_, p), (t, q) in zip(steps, steps[1:]) for _ in range(fallen(q) - fallen(p))]

    # It ends with the last unit or the last building. Cards sometimes can't be read for a moment.
    alive = [t for t, row in zip(stamps, watch) if any(c[1] != "gone" for c in row["cards"]) and len(row["cards"]) >= len(places) - 1]
    seen_last = max(t for t, row in zip(stamps, watch) if row["damage"] is not None)
    end = steps[-1][0] if steps[-1][1] == 100 else min(max(alive, default=seen_last), seen_last)
    end = max(end, steps[-1][0])

    spots = [(a, b, kinds[v[0]].size) for (a, b), v in buildings.items()] + [(a, b, 1) for a, b in walls]
    image = pictures(folder, {CALM})[CALM]
    spots = [p if patch(image, grid, *p).size and min(grid.screen(p[0], p[1])) > 5 else None for p in spots]
    watched = [i for i, p in enumerate(spots) if p]
    video, looks, at = cv2.VideoCapture(str(folder / "battle.h264")), [], []
    for i, t in enumerate(stamps):
        if not video.grab() or t > seen_last:
            break
        # Buttons and the countdown are gone once it began.
        if i % PATCHES == 0 and t >= zero + 500:
            frame = video.retrieve()[1]
            at.append(t)
            looks.append([patch(frame, grid, *spots[k]) for k in watched])
    # How it looked before anyone landed, where no button covers it. The first ones fall soon.
    untouched = [patch(image, grid, *spots[k]) for k in watched]
    covered = [BUTTONS[0] < x < BUTTONS[2] and y > BUTTONS[1] for x, y in (grid.screen(spots[k][0] + spots[k][2] / 2, spots[k][1] + spots[k][2] / 2) for k in watched)]
    ahead = [looks[0][k] if hidden else calm for k, (hidden, calm) in enumerate(zip(covered, untouched))]
    looks = [ahead] * AHEAD + looks
    at = [zero - 40 * (AHEAD - k) for k in range(AHEAD)] + at
    times = np.array(at)
    sight = np.full((count, len(at)), 1.5)
    for k, i in enumerate(watched):
        if i < count:
            sight[i] = stands(looks, times, k)
    # A Tesla's place is empty at first, so its look says nothing.
    hidden = [t for t, v in buildings.items() if v[0] == "BB Hidden Tesla"]
    teslas_seen = last_seen(folder, grid, hidden, stamps, (zero, seen_last))
    for i, t in enumerate(buildings):
        if t in teslas_seen:
            sight[i] = np.where(times <= teslas_seen[t], 1.5, -1.5)
    cost = suits(sight, times, marks, total)
    stood = standing(folder, grid, buildings, stamps, zero, min(end + 300, seen_last))
    cost[:, :count] += 6 * (np.array(stood) - 0.5)
    rows, columns = linear_sum_assignment(cost)
    destroyed = [(marks[i], int(j)) for i, j in zip(rows, columns) if j < count]
    ids = list(buildings)
    unsure = [f"{buildings[ids[j]][0][3:]} {ids[j]} at {(marks[i] - zero) / 1000:.1f}" for i, j in zip(rows, columns) if j < count and cost[i, j] > 0]
    if unsure:
        notes.append("unsure: " + ", ".join(unsure))
    broken = [(t, i) for k, i in enumerate(watched) if i >= count for like, t in [changed(looks[::3], at[::3], k)] if like < 0.5]
    # Smoke and troops change how a place looks, too. A broken wall is gone at the end.
    if broken:
        gone_walls = set()
        for t in {i for _, i in broken}:
            tile = list(walls)[t - count]
            fits = [verify.seen_part(image, grid, [piece(tile, walls, walls[tile][0])], tile, verify.covered(image.shape, grid, []))[0] for image in ends]
            if min(fits) > BROKEN:
                gone_walls.add(t)
        broken = [(t, i) for t, i in broken if i in gone_walls]

    # When all of a card's units were gone. With a count it can't be seen.
    gone = []
    for n in range(len(places)):
        fights = [series[n][k][0] for k in range(SURE - 1, len(series[n])) if all(series[n][k - back][1] == "fighting" for back in range(SURE))]
        single = series[n] and all(c is None for _, _, c, *_ in series[n][:20])
        last = max(fights, default=None) if single else None
        gone.append(None if last is None or last > end - 400 else last - zero)

    # The health on the cards, twice a second. Not of those with a count, theirs has no bar.
    health = []
    for n in range(len(places)):
        seen, landed = {}, min((t for t, card, _ in lands if card == n), default=None)
        if landed is not None and all(c is None for _, _, c, *_ in series[n][:20]):
            for t, state, _, left, _ in series[n]:
                if landed + 1000 < t <= (end if gone[n] is None else zero + gone[n]) and state == "fighting":
                    seen.setdefault((t - zero) // 500, []).append((t - zero, left))
        # A bar that's hidden for a moment looks empty.
        steps_ = [(v[0][0], max(h for _, h in v)) for v in seen.values()]
        health.append([p for k, p in enumerate(steps_) if p[1] > 0 or all(q[1] == 0 for q in steps_[k : k + 4])])

    # Where on the map a base is doesn't matter, as long as there's room around it.
    solid = [(*t, kinds[v[0]].size) for t, v in buildings.items()] + [(*t, 1) for t in walls]
    shift = [round(MAP / 2 - (min(s[k] for s in solid) + max(s[k] + s[2] for s in solid)) / 2) for k in (0, 1)]
    placed = [{"type": k, "level": max(1, level or 1), "x": a + shift[0], "y": b + shift[1]} for (a, b), (k, level, _) in buildings.items()]
    for one, t in zip(placed, buildings):
        if t in alts:
            one["alt"] = True
    placed += [{"type": WALL, "level": level, "x": a + shift[0], "y": b + shift[1]} for (a, b), (level, _) in walls.items()]
    plan, number = [], army["village"]
    for t, n, spot in lands:
        a, b = outside(grid.tile(*spot), solid)
        x, y = (min(max(v + s, -2.9), MAP + 2.9) for v, s in zip((a, b), shift))
        plan.append({"village": number, "at": t - zero, "do": "deploy", "card": n, "x": round(x, 2), "y": round(y, 2)})
    for e in lines:
        if e["what"] == "ability":
            plan.append({"village": number, "at": max(0, e["at"] - zero), "do": "ability", "card": card_at(e["is"]["card"])})
    read = [[level for row in watch[:5] for card, level in zip(row["cards"], row["levels"]) if level and card_at(card[0]) == n] for n in range(len(places))]
    levels = [max(set(seen), key=seen.count) if seen else None for seen in read]
    names = ["BB " + hero_of(image) if is_hero else name for _, is_hero, name in army["cards"]]
    # A card that can't be read is like the one that looks most like it.
    look = lambda n: image[620:665, round(places[n]) - 20 : round(places[n]) + 34]
    for wanted in (names, levels):
        for n in range(len(wanted)):
            if wanted[n] is None:
                wanted[n] = wanted[max((k for k in range(len(wanted)) if wanted[k] is not None and k != n), key=lambda k: likeness(look(n), look(k)))]
    # All troops of a kind have the same level.
    for name in set(names):
        same = [n for n in range(len(names)) if names[n] == name]
        usual = max((levels[n] for n in same), key=[levels[n] for n in same].count)
        for n in same:
            levels[n] = usual
    truth = {
        # Of the buildings that are known, the simulator has no others.
        "percent": -(-100 * len(destroyed) // count) if total > count else steps[-1][1],
        "hidden": total - count,
        "end": end - zero,
        "destroyed": [[t - zero, j] for t, j in destroyed],
        "cards": gone,
        "health": health,
        "walls": sorted([t - zero, i] for t, i in broken),
    }
    since = lambda t: (t - zero) / 1000
    draw(out / "sim.png", image, grid, buildings, walls, destroyed, {i - count for _, i in broken}, [(grid.tile(*s), str(n)) for _, n, s in lands], since)
    read = {
        "number": number,
        "base": {"buildings": placed},
        "cards": [{"name": name, "level": level} for name, level in zip(names, levels)],
        "plan": sorted(plan, key=lambda move: move["at"]),
        "truth": truth,
        "zero": zero,
        "grid": [float(v) for v in (grid.x, grid.y, grid.t)],
        "shift": shift,
    }
    poor = [f"{k[3:]} {t} level {level} leftover {rest}" for t, (k, level, rest) in buildings.items() if rest > 0.8]
    told = f"{folder.name}, {number}: {count} buildings, {len(walls)} walls ({len(broken)} broken), {truth['percent']}%, ends {since(end):.1f}"
    return read, "\n  ".join([told, *poor, *(n for n in notes if "hidden" not in n or "of" in n)])


def save(villages: list[tuple[Path, dict]]) -> None:
    """One battle: both villages, or the only one that was reached."""
    folder, first = villages[0]
    cards = first["cards"]
    has_hero = bool(cards and cards[0]["name"] in ("BB Battle Machine", "BB Battle Copter"))
    if len(villages) > 1:
        # The camps are the same ones in the same order, and the first pictures show them best. The
        # hero can be the other one.
        later = villages[1][1]["cards"]
        later[has_hero : len(cards)] = cards[has_hero:]
        for n in range(len(cards), len(later)):
            if later[n]["name"] in ("BB Battle Machine", "BB Battle Copter"):
                later[n] = cards[-1]
        # A kind that's on no other card can't be told by its picture.
        fix = OUT / villages[1][0].name.removeprefix("builder-") / "fix.json"
        for n, (name, level) in enumerate(json.loads(fix.read_text()).get("reinforcements", []) if fix.exists() else []):
            if len(cards) + n < len(later):
                later[len(cards) + n] = {"name": name, "level": level}
    army = {"hero": cards[0] if has_hero else None, "camps": cards[has_hero:], "reinforcements": [], "healing_hut": HEALING_HUT}
    if len(villages) > 1:
        army["reinforcements"] = villages[1][1]["cards"][len(cards) :]
    result = {
        "base": {"villages": [v["base"] for _, v in villages]},
        "army": army,
        "plan": [move for _, v in villages for move in v["plan"]],
        "truth": [v["truth"] for _, v in villages],
        **{k: [v[k] for _, v in villages] for k in ("zero", "grid", "shift")},
    }
    name = folder.name.removeprefix("builder-")
    (OUT / name / "sim.json").write_text(json.dumps(result))
    if len(villages) > 1:
        # The second one alone, too, with whoever landed there. The first says too much about it.
        second = villages[1][1]
        landed = sorted({move["card"] for move in second["plan"] if move["do"] == "deploy"})
        named = [second["cards"][n] for n in landed]
        hero = bool(landed) and landed[0] == 0 and has_hero
        plan = [move | {"village": 1, "card": landed.index(move["card"])} for move in second["plan"] if move["card"] in landed]
        truth = second["truth"] | {k: [second["truth"][k][n] for n in landed] for k in ("cards", "health")}
        alone = {
            "base": {"villages": [second["base"]]},
            "army": {"hero": named[0] if hero else None, "camps": named[hero:], "reinforcements": [], "healing_hut": 0, "health": [next((max(1, round(h)) for _, h in second["truth"]["health"][n]), 100) for n in landed]},
            "plan": plan,
            "truth": [truth],
            **{k: [second[k]] for k in ("zero", "grid", "shift")},
        }
        (OUT / f"{name}-2").mkdir(exist_ok=True)
        (OUT / f"{name}-2" / "sim.json").write_text(json.dumps(alone))


def tried(folder: Path, again: bool):
    """What `village` says. It's kept in read.json, until something it's made from changes, or it's
    asked for by its name."""
    out = OUT / folder.name.removeprefix("builder-")
    keep, needs = out / "read.json", [out / "watch.jsonl", out / "fix.json"]
    if not again and keep.exists() and keep.stat().st_mtime > max(f.stat().st_mtime for f in needs if f.exists()):
        return folder, json.loads(keep.read_text()), None
    try:
        read, told = village(folder)
    except (ValueError, IndexError, KeyError, StopIteration) as e:
        for old in ("read.json", "sim.json", "probes.json"):
            (out / old).unlink(missing_ok=True)
        return folder, None, f"{folder.name}: can't be read, {type(e).__name__} {e}"
    keep.write_text(json.dumps(read))
    return folder, read, told


if __name__ == "__main__":
    if sys.argv[1:2] == ["cards"]:
        print(*card_places(Path(sys.argv[2])))
        sys.exit()
    named = [Path(a) for a in sys.argv[1:]]
    ready = lambda f: (OUT / f.name.removeprefix("builder-") / "watch.jsonl").exists()
    folders = [f for f in (ROOT / "loop/builder").glob("builder-*") if ready(f)]
    names = {f.name for f in named}
    # Not more at a time, a live bot shares the computer.
    with ProcessPoolExecutor(3) as pool:
        battle = []
        for folder, read, told in pool.map(tried, sorted(folders), (f.name in names for f in sorted(folders))):
            if told:
                print(told, flush=True)
            began = int(folder.name.removeprefix("builder-"))
            late = battle and began - int(battle[-1][0].name.removeprefix("builder-")) > VILLAGE
            if read is None or read["number"] == 1 or late:
                battle = []
            if read is not None and (read["number"] == 1 or battle):
                battle.append((folder, read))
                save(battle)
