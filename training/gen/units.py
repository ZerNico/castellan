"""Every unit of both villages with every look it has: which sprites the
game's tables name for each level, movement and direction, at which size and
color. Used by `gen.battle`, which draws battles with them."""

import csv
import functools
import json
import math
import re
from dataclasses import dataclass, field

import cv2
import numpy as np
from PIL import Image

from . import models
from .assets import ASSETS, RATIO, TILE, _rows, frame, frame_count, sprites

# Parts of event troops that the tables don't mark as such.
OF_EVENTS = ("Lavaloon Pup", "Snake", "Elephant", "Rider", "Tiny Totem", "FireGoatMini", "FireGoatAdult")
# What units do in a battle.
ACTIONS = ("walk", "idle", "attack", "attack2", "attack3", "charge", "ability")
# Everything that isn't a class of its own: event troops and what they summon.
OTHER = "Other"
HEROES = ("Barbarian King", "Archer Queen", "Minion Prince", "Grand Warden", "Royal Champion", "Dragon Duke")
FLYING_HEROES = ("Minion Prince", "Dragon Duke", "BB Battle Copter")
BUILDER_HEROES = models.BUILDER_HEROES
# How everything from the Builder Base is called.
BUILDER = "BB "
# How sprites are named that show a unit from three sides. Mirrored they show the others.
SIDES = ("_1", "_2", "_3")
# The shadow below a unit is this dark at most, its body is solid.
SOLID = 150
# How far above the ground flying 3D figures are, in pixels.
RAISED = 32.0


@dataclass(frozen=True)
class Clip:
    """One movement of one look."""

    # By side: seen from behind, from the side and from the front. Or only one.
    sprites: tuple[str, ...]
    scale: float = 1.0
    color: tuple[float, float, float] = (1.0, 1.0, 1.0)
    # 3D figures come without the shadow below them, and flying ones have to be
    # raised by this many pixels.
    solid: bool = False
    raised: float = 0.0


@dataclass
class Unit:
    name: str
    flying: bool
    space: int
    # What each distinct look does, the lowest level first.
    looks: list[dict[str, list[Clip]]] = field(default_factory=list)


@functools.cache
def _levels(table: str) -> dict[str, list[dict[str, str]]]:
    """The rows of every thing in a table. Blank cells repeat the row above."""
    out: dict[str, list[dict[str, str]]] = {}
    for r in _rows(table):
        if r["Name"]:
            now = out.setdefault(r["Name"], [])
        now.append({**(now[-1] if now else {}), **{k: v for k, v in r.items() if v}})
    return out


@functools.cache
def animations() -> dict[str, list[dict[str, str]]]:
    """The rows of every animation. Each one brings its own column names."""
    out: dict[str, list[dict[str, str]]] = {}
    head: list[str] | None = None
    for r in csv.reader(open(ASSETS / "tables/csv/animations.csv", encoding="utf-8")):
        if r[0]:
            now, head = out.setdefault(r[0], []), None
        elif head is None:
            head = r
        elif not {"boolean", "String"} >= {v for v in r if v and v != "int"}:
            row = {k: v for k, v in zip(head, r) if k and v}
            row.setdefault("Name", now[-1]["Name"] if now else "")
            now.append(row)
    return out


def _look(animation: str, kind: str = "chr:") -> dict[str, list[Clip]]:
    """What a look does, as far as its sprites are there."""
    out: dict[str, list[Clip]] = {}
    for r in animations().get(animation, []):
        export, file = r.get("ExportName", ""), r.get("SWF", "")
        if r["Name"] not in ACTIONS or not export or not file:
            continue
        names = tuple(n for s in SIDES if (n := f"{kind}{export}{s}") in sprites()) or tuple(n for n in (f"{kind}{export}",) if n in sprites())
        color = tuple(min(int(r.get(f"ColorMul{c}") or 255), 255) / 255 for c in "RGB")
        # A few say 1 where they mean nothing is drawn.
        scale = int(r.get("Scale") or 100) / 100
        if names and scale > 0.1:
            out.setdefault(r["Name"], []).append(Clip(names, scale, color if any(color) else (1.0, 1.0, 1.0)))
    return out


def _summoned(rows: list[dict[str, str]]) -> set[str]:
    return {r[k] for r in rows for k in ("SecondaryTroop", "SummonTroop", "EvolveToCharacter", "MergeToCharacter", "BunkerTroops") if r.get(k)}


def units() -> dict[str, Unit]:
    """The units by name. Those with the same looks are one, like a Skeleton
    from a trap and one from a Witch."""
    return _catalog()[0] | _builder()[0]


def class_of(name: str) -> str | None:
    """Which of the units something in the game's tables looks like."""
    out, owner, table = _builder() if name.startswith(BUILDER) else _catalog()
    if name in out:
        return name
    like = next((owner[r["Animation"]] for r in table.get(name, []) if r.get("Animation") in owner), None)
    # Those of events share a class.
    return like if like is None or like in out else OTHER


@functools.cache
def _catalog() -> tuple[dict[str, Unit], dict[str, str], dict[str, list[dict[str, str]]]]:
    table = {k: v for k, v in _levels("characters").items() if v[0].get("VillageType") != "1" and v[0].get("Deprecated") != "TRUE"}
    lasting = {k for k, v in table.items() if v[0].get("EnabledByCalendar") != "TRUE" and ("UpgradeCost" in v[0] or v[0].get("EnabledBySuperLicence") == "TRUE")}
    for _ in range(3):
        lasting |= {n for k in lasting for n in _summoned(table[k]) if n in table}
    for rows in _levels("spells").values():
        lasting |= {n for n in _summoned(rows) if n in table}
    # What else comes out of units and spells, unless it belongs to an event's.
    files = {k: {r.get("SWF") for v in rows for r in animations().get(v.get("Animation", ""), [])} - {None, ""} for k, rows in table.items()}
    of_events = set().union(*(files[k] for k in table if table[k][0].get("EnabledByCalendar") == "TRUE")) - set().union(*(files[k] for k in lasting))
    lasting |= {k for k, v in table.items() if v[0].get("IsSecondaryTroop") == "TRUE" and v[0].get("EnabledByCalendar") != "TRUE"}
    lasting = {k for k in lasting if not files[k] & of_events and k not in OF_EVENTS and not k.startswith(("Guardian", "Seasonal"))}
    out: dict[str, Unit] = {}
    owner: dict[str, str] = {}
    other = Unit(OTHER, False, 5)
    # Those that last come first, so event troops that look like one belong to it.
    for name in sorted(table, key=lambda n: (n not in lasting, n.startswith(("Trap ", "Spell ", "Defensive ")), list(table).index(n))):
        rows = table[name]
        looks = list(dict.fromkeys(r["Animation"] for r in rows if r.get("Animation") and r["Animation"] not in owner))
        found = [(a, look) for a in looks if (look := _look(a))]
        if not found:
            continue
        same = next((owner[r["Animation"]] for r in rows if r.get("Animation") in owner), name)
        if name.startswith(("Trap ", "Spell ")) and "Skeleton" in name and rows[0].get("IsFlying") != "TRUE":
            same = "Skeleton"
        owner |= {a: same for a, _ in found}
        if name in lasting:
            unit = out.setdefault(same, Unit(same, rows[0].get("IsFlying") == "TRUE", 50 if rows[0].get("ProductionBuilding") == "Siege Workshop" else int(rows[0].get("HousingSpace") or 1)))
        else:
            unit = other
        unit.looks += [look for _, look in found]
    for hero in HEROES:
        if looks := _hero(hero):
            out[hero] = Unit(hero, hero in FLYING_HEROES, 25, looks)
    pets = {r["Name"]: r for r in _rows("pets") if r["Name"]}
    for figure in models.figures():
        if figure.character in HEROES + models.GUARDIANS or figure.character == "Phoenix Egg":
            continue
        flying = pets.get(figure.character, {}).get("IsFlying") == "TRUE"
        look = _figure(f"model:unit:{figure.name}:", flying)
        if look and figure.character in pets:
            out[figure.character] = Unit(figure.character, flying, 50, [look])
        elif look and figure.character in table:
            other.looks.append(look)
    out[OTHER] = other
    return out, owner, table


def _modes(animation: str) -> list[dict[str, list[Clip]]]:
    """How a unit of the Builder Base looks at a level: before and after its ability is used, or in
    both of its modes. Some have their sprites from the home village."""
    stem = re.sub(r" \(.*\)$|_Inferno$", "", animation)
    names = [a for a in animations() if a == stem or a.startswith((stem + " (", stem + "_"))]
    return [look for a in names if (look := _look(a, "bbchr:") or _look(a))]


@functools.cache
def _builder() -> tuple[dict[str, Unit], dict[str, str], dict[str, list[dict[str, str]]]]:
    """The same as `_catalog` for the Builder Base."""
    table = {k: v for k, v in _levels("characters").items() if v[0].get("VillageType") == "1"}
    out: dict[str, Unit] = {}
    owner: dict[str, str] = {}
    for name, rows in table.items():
        looks = list(dict.fromkeys(r["Animation"] for r in rows if r.get("Animation") and r["Animation"] not in owner))
        # A bat that's enraged is a bat, and the mortar of a Cannon Cart is a Cannon Cart.
        if not looks or name == "BB MovingCannonSecondary":
            continue
        owner |= dict.fromkeys(looks, name)
        out[name] = Unit(name, rows[0].get("IsFlying") == "TRUE", int(rows[0].get("HousingSpace") or 1), list({str(look): look for a in looks for look in _modes(a)}.values()))
    for hero in BUILDER_HEROES:
        if looks := _hero(hero):
            out[hero] = Unit(hero, hero in FLYING_HEROES, 25, looks)
    return out, owner, table


def _figure(prefix: str, flying: bool) -> dict[str, list[Clip]]:
    """What a 3D figure does. Its pictures show it from eight sides."""
    look: dict[str, list[Clip]] = {}
    for pose, action in {"walk1": "walk", "fly1": "walk", "idle1": "idle", "fly_idle1": "idle", "attack1": "attack"}.items():
        if names := tuple(n for i in range(0, models.TURNS, 2) if (n := f"{prefix}{pose}:{i}") in sprites()):
            look.setdefault(action, []).append(Clip(names, solid=True, raised=RAISED if flying else 0.0))
    return look


def _hero(name: str) -> list[dict[str, list[Clip]]]:
    """The skins of a hero, the default one first. The Battle Copter is modeled as high as it flies."""
    return [look for f in models.figures() if f.character == name and (look := _figure(f"model:hero:{f.name}:", name in FLYING_HEROES and name not in BUILDER_HEROES))]


@functools.cache
def level_count(name: str) -> int:
    """How many levels a unit, hero, pet or spell has."""
    return next((len(t[name]) for t in map(_levels, ("characters", "heroes", "pets", "spells")) if name in t), 1)


@functools.cache
def first_level(name: str) -> int:
    """Where the levels the game shows begin. A Boxer Giant starts at 3."""
    row = (_levels("characters").get(name) or _levels("heroes").get(name) or [{}])[0]
    return int(row.get("VisualLevel") or 1)


def row_at(name: str, level: int) -> dict[str, str]:
    """What the game's tables say about a unit at a level."""
    rows = _levels("characters").get(name, [])
    return rows[max(0, min(level - first_level(name), len(rows) - 1))] if rows else {}


def look_at(name: str, level: int, rng) -> dict[str, list[Clip]]:
    """What a unit of the game's tables looks like at a level. Heroes wear any skin."""
    animation = row_at(name, level).get("Animation", "")
    if modes := name.startswith(BUILDER) and _modes(animation):
        return rng.choice(modes)
    look = _look(animation)
    return look or rng.choice(units()[class_of(name)].looks)


@functools.cache
def _posts() -> dict[str, tuple[str, int, float]]:
    """Who stands on a building, by its sprite: animation, how many, and how high in tiles."""
    rows = [r for v in _levels("buildings").values() for r in v if r.get("DefenderCharacter")]
    return {r["ExportName"]: (r["DefenderCharacter"], int(r.get("DefenderCount") or 1), int(r["DefenderZ"]) / 100) for r in rows}


def on_top(export: str, size: int, rng) -> list[tuple[Image.Image, float, float]]:
    """The units on a tower: picture and where it goes, from the building's top corner."""
    if export not in _posts():
        return []
    animation, count, high = _posts()[export]
    look = _look(animation)
    turn, out = rng.uniform(0, 6.28), []
    for i in range(count if look else 0):
        clip = rng.choice(look.get("attack" if rng.random() < 0.4 else "idle") or next(iter(look.values())))
        name = rng.choice(clip.sprites)
        im, ox, oy = picture(name, rng.randrange(frame_count(name)), clip, rng.random() < 0.5)
        # Several stand in a circle.
        r = 0.45 * TILE if count > 1 else 0
        a = turn + i * 6.28 / count
        # The middle of the building is half its size below its top corner.
        out.append((im, r * math.cos(a) - ox, (size / 2 - high + r / TILE * math.sin(a)) * TILE * RATIO - oy))
    return sorted(out, key=lambda o: o[2] + o[0].height)


@functools.cache
def _projectiles() -> dict[str, dict[str, str]]:
    return {r["Name"]: r for r in _rows("projectiles") if r["Name"]}


def ammo(name: str, level: int = 1) -> str | None:
    """What a building or unit of the game's tables shoots. Many hit by hand."""
    rows = _levels("buildings").get(name) or _levels("characters").get(name) or _levels("heroes").get(name) or []
    kind = rows[min(level, len(rows)) - 1].get("Projectile", "").split(";")[0] if rows else ""
    return kind if f"shot:{_projectiles().get(kind, {}).get('ExportName')}" in sprites() else None


def flying(kind: str, angle: float, rng) -> tuple[Image.Image, float, float, bool, float]:
    """A projectile on its way in a direction on screen: picture, its middle, whether
    it flies in a curve, and how high it starts, in tiles."""
    row = _projectiles()[kind]
    name = f"shot:{row['ExportName']}"
    clip = Clip((name,), max(0.1, int(row.get("Scale") or 100) / 100))
    im, ox, oy = picture(name, rng.randrange(frame_count(name)), clip, False)
    if row.get("UseRotate") == "TRUE":
        # Pictures point down. Turned around their ground point.
        r = int(max(ox, oy, im.width - ox, im.height - oy)) + 2
        whole = Image.new("RGBA", (2 * r, 2 * r))
        whole.paste(im, (round(r - ox), round(r - oy)))
        im, ox, oy = whole.rotate(90 - math.degrees(angle), Image.BICUBIC), r, r
    return im, ox, oy, row.get("IsBallistic") == "TRUE", int(row.get("StartHeight") or 0) / 100


def diggers() -> frozenset[str]:
    """Units that walk below the ground and only come out to fight."""
    return frozenset(k for k in units() if _levels("characters").get(k, [{}])[0].get("IsUnderground") == "TRUE")


def classes(builder: bool = False) -> list[str]:
    """What a unit can be in one of the villages, in a fixed order."""
    return list((_builder() if builder else _catalog())[0])


@functools.lru_cache(maxsize=6000)
def body(name: str, index: int) -> tuple[float, float, int]:
    """The middle of a sprite's solid part from its ground point, and how many
    pixels are solid."""
    a = np.asarray(frame(name, index))[..., 3] > SOLID
    n = int(a.sum())
    if not n:
        return 0.0, 0.0, 0
    ys, xs = np.nonzero(a)
    ox, oy = sprites()[name].origin
    return float((xs.min() + xs.max()) / 2 - ox), float((ys.min() + ys.max()) / 2 - oy), n


@functools.lru_cache(maxsize=1500)
def picture(name: str, index: int, clip: Clip, mirrored: bool) -> tuple[Image.Image, float, float]:
    """A unit's picture in the game's size and color, and its ground point on it."""
    im = frame(name, index)
    ox, oy = sprites()[name].origin
    if clip.solid:
        im, ox, oy = _shadowed(im, ox, oy + clip.raised)
    if clip.color != (1.0, 1.0, 1.0):
        px = np.asarray(im).astype(np.float32)
        px[..., :3] *= clip.color
        im = Image.fromarray(px.clip(0, 255).astype(np.uint8))
    if mirrored:
        im, ox = im.transpose(Image.FLIP_LEFT_RIGHT), im.width - ox
    if clip.scale != 1:
        size = max(1, round(im.width * clip.scale)), max(1, round(im.height * clip.scale))
        px = np.asarray(im).astype(np.float32)
        px[..., :3] *= px[..., 3:] / 255
        px = cv2.resize(px, size, interpolation=cv2.INTER_AREA if clip.scale < 1 else cv2.INTER_LINEAR)
        px[..., :3] /= np.maximum(px[..., 3:] / 255, 1e-3)
        im, ox, oy = Image.fromarray(px.clip(0, 255).astype(np.uint8)), ox * clip.scale, oy * clip.scale
    return im, ox, oy


def _shadowed(im: Image.Image, ox: float, oy: float) -> tuple[Image.Image, float, float]:
    """A figure with the soft spot on the ground that sprites already have."""
    r = 24
    left, right, below = max(0, r - int(ox)), max(0, int(ox) + r - im.width), max(0, int(oy) + r - im.height)
    out = np.zeros((im.height + below, im.width + left + right, 4), np.float32)
    ys, xs = np.mgrid[: out.shape[0], : out.shape[1]]
    out[..., 3] = 95 * np.clip(1.5 - 1.5 * np.hypot(xs - ox - left, (ys - oy) / 0.75) / r, 0, 1)
    ground = Image.fromarray(out.astype(np.uint8))
    ground.alpha_composite(im, (left, 0))
    return ground, ox + left, oy


@functools.cache
def lifts() -> dict[str, float]:
    """How far above its ground point the middle of a unit's body is, in tiles."""
    out = {}
    for unit in units().values():
        heights = []
        for look in unit.looks[:: max(1, len(unit.looks) // 4)]:
            for clip in (look.get("walk") or next(iter(look.values())))[:1]:
                heights += [(clip.raised - body(n, 0)[1]) * clip.scale for n in clip.sprites[:3] if body(n, 0)[2]]
        out[unit.name] = round(float(np.median(heights or [0])) / TILE, 3)
    return out


@functools.cache
def tops() -> dict[str, float]:
    """How high above the ground what's drawn of a unit ends, in tiles."""
    out = {}
    for unit in units().values():
        clip = (unit.looks[-1].get("idle") or next(iter(unit.looks[-1].values())))[0]
        rows = np.nonzero((np.asarray(frame(clip.sprites[-1], 0))[..., 3] > SOLID).any(1))[0]
        high = sprites()[clip.sprites[-1]].origin[1] - (int(rows[0]) if len(rows) else 0)
        out[unit.name] = round((high + clip.raised) * clip.scale / TILE, 3)
    return out


@functools.cache
def sizes() -> dict[str, float]:
    """How large a unit's body is in tiles, as the side of a square."""
    out = {}
    for unit in units().values():
        areas = []
        for look in unit.looks[:: max(1, len(unit.looks) // 4)]:
            for clip in (look.get("walk") or next(iter(look.values())))[:1]:
                areas += [body(n, 0)[2] ** 0.5 * clip.scale for n in clip.sprites[:3]]
        out[unit.name] = round(float(np.median(areas or [20])) / TILE, 3)
    return out


if __name__ == "__main__":
    for u in units().values():
        clips = [c for look in u.looks for v in look.values() for c in v]
        pictures = sum(frame_count(n) for c in set(clips) for n in c.sprites)
        print(f"{u.name:24} {'air' if u.flying else '   '} {len(u.looks):3} looks {len(set(clips)):4} clips {pictures:5} pictures, body {lifts()[u.name]:.2f} tiles up")
    print(json.dumps(classes()))
