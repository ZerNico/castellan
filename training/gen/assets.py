"""Game data and sprites, exported by crates/assets (see docs/assets.md). Every
export has an origin: for buildings it is the top corner of the footprint.
"""

import csv
import functools
import json
import os
from dataclasses import dataclass, field
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(os.environ.get("CASTELLAN_DATA", Path(__file__).resolve().parents[2] / "data"))
ASSETS = ROOT / "assets"
CSV = ASSETS / "tables/logic"

# One tile is this many sprite pixels wide, and 0.75 of that tall.
TILE = 55.4
RATIO = 0.75
MAP = 44

# Exported sprite folders, each with a manifest.json.
EXPORTS = [ASSETS / "buildings", ASSETS / "buildings2", ASSETS / "building_bases"]


@dataclass
class Sprite:
    path: Path
    origin: tuple[int, int]
    frames: int
    # Where the game writes text: name, area, size, align, ... (see docs/assets.md).
    texts: list[dict] = field(default_factory=list)
    # Image pixels per unit.
    scale: int = 1


@dataclass
class Level:
    level: int
    export: str
    base: str
    th: int
    # What's left of it when destroyed.
    ruin: str = ""
    # Its other mode, for the Multi Gear Tower.
    other: str = ""


@dataclass
class BuildingType:
    name: str
    cls: str
    size: int
    levels: list[Level] = field(default_factory=list)


@functools.cache
def sprites() -> dict[str, Sprite]:
    """Every export by name. State variants are
    named "<state>:<export>", e.g. "fill0.99:gold_storage_lvl16"."""
    out = {}
    dirs = [(d, "") for d in EXPORTS]
    # Characters and decorations, as distractors: "chr:<export>", "deco:<export>".
    dirs += [(v, "chr:") for v in sorted((ASSETS / "characters").glob("*/"))]
    dirs += [(v, "bbchr:") for v in sorted((ASSETS / "characters_builder").glob("*/"))]
    dirs += [(v, "fx:") for v in sorted((ASSETS / "effects").glob("*/"))]
    dirs += [(ASSETS / "health_bars", "bar:"), (ASSETS / "projectiles", "shot:")]
    dirs += [(v, "deco:") for v in sorted((ASSETS / "decos").glob("*/"))]
    dirs += [(ASSETS / "models", "model:")]
    dirs += [(v, v.name + ":") for v in sorted((ASSETS / "states").glob("*/"))]
    # Ground patches that belong to one scenery: "bases/<scenery>:<export>".
    dirs += [(v, f"bases/{v.parent.name}:") for v in sorted(ASSETS.glob("sceneries*/*/bases"))]
    dirs += [(v, f"hud/{v.relative_to(ASSETS / 'hud')}:") for v in sorted((ASSETS / "hud").glob("**/"))]
    for d, prefix in dirs:
        m = d / "manifest.json"
        if not m.exists():
            continue
        for e in json.load(open(m))["exports"]:
            name = prefix + e["name"]
            if d.name == "building_bases" and name in out:
                # A few buildings are called like the ground below them.
                name = "ground:" + name
            out[name] = Sprite(d / e["file"], (e["origin_x"], e["origin_y"]), e["frames"], e.get("texts", []), e.get("scale", 1))
    return out


# Skins named after the building, not one of its levels.
SKINS = {"worker_building_lvl1": ["worker_building_cny", "worker_building_halloween", "worker_building_masterbuilder"]}


# Other exports that show the same building in another mode or skin: a level
# export's name plus one of these suffixes.
MODE_SUFFIXES = ["_multi", "_air", "_up", "_down", "_boost", "_broken", "_upgrade", "_upgrade_multi", "_upgrade_air",
                 "_halloween", "_cny", "_invisibility", "_poison", "_rage", "_earthquake", "_archer", "_barbarian", "_wizard", "_default",
                 "_idle", "_t1", "_t2", "_t3", "_t4", "_lvl1_v2", "_deco"]


# What stands on the crafting platform changes with the season.
PLATFORM = "seasonal_defense_platform_hidden"
CRAFTED = [f"{name}_lvl{i}" for i in range(1, 5) for name in (
    "hook", "sun_beam_tower", "fire_spinner", "crusher_mortar", "hero_booster", "bomb_spawner",
    "inferno_candle_tower", "headhunter_tower", "cake_thrower")]


BUILDER_TRAPS = ("push", "adv", "BigAdv")


@functools.cache
def traps(builder: bool = False) -> list[tuple[str, int]]:
    """Armed traps as (sprite, tiles). Players see their own, and other
    people's on shared layouts."""
    have = sprites()
    out = {}
    size = 1
    for r in _rows("traps"):
        size = int(r.get("Width") or size)
        name = r.get("ExportName", "")
        if name in have and name.startswith(BUILDER_TRAPS) == builder:
            out[name] = size
    return list(out.items())


@functools.cache
def other_modes() -> dict[str, str]:
    return {lv.export: lv.other for t in building_types().values() for lv in t.levels if lv.other}


@functools.cache
def looks(export: str) -> list[str]:
    """Every sprite a building at this level can look like: its own export,
    its state variants, and its mode or skin exports."""
    have = sprites()
    if export == PLATFORM:
        return [export] + [k for k in CRAFTED if k in have]
    out = [export] + [k for k in have if ":" in k and k.split(":", 1)[1] == export]
    for suf in MODE_SUFFIXES:
        if export + suf in have:
            out.append(export + suf)
    out += [k for k in SKINS.get(export, []) if k in have]
    # Some levels are only named with one of their modes, like the Spell Tower's.
    for suf in MODE_SUFFIXES:
        if export.endswith(suf):
            out += [k for m in MODE_SUFFIXES if (k := export.removesuffix(suf) + m) in have and k not in out]
    if other := other_modes().get(export):
        out += [k for k in have if k.split(":")[-1] == other]
    # Town Hall 17+ exports carry a weapon suffix instead of a plain name.
    stem = export.rsplit("_", 1)[0] if export.endswith(("_default", "_t1", "_t5")) else None
    if stem:
        out += [k for k in have if k.startswith(stem + "_") and not k.endswith(("_opening", "_closing", "_destroyed", "_covered", "_base")) and k not in out and ":" not in k and k.count("_") == export.count("_")]
    # Some buildings have nothing left to draw in the "empty" state.
    return [k for k in out if k == export or max(_frames(have[k].path).shape[1:3]) > 20]


# Unpacked sprites. Opening an animation takes longer than everything else about a picture.
UNPACKED = ROOT / "cache/sprites"


@functools.lru_cache(maxsize=4096)
def _frames(path: Path) -> np.ndarray:
    """All frames of a sprite. They're read from the disk only where they're used."""
    kept = UNPACKED / f"{path.parent.relative_to(ASSETS)}/{path.stem}.{int(path.stat().st_mtime)}.npy"
    if not kept.exists():
        im = Image.open(path)
        frames = []
        for i in range(getattr(im, "n_frames", 1)):
            im.seek(i)
            frames.append(np.asarray(im.convert("RGBA")))
        kept.parent.mkdir(parents=True, exist_ok=True)
        # Under another name first, so nobody reads half a file.
        part = kept.with_suffix(f".{os.getpid()}.tmp")
        with open(part, "wb") as f:
            np.save(f, np.stack(frames))
        os.replace(part, kept)
    return np.load(kept, mmap_mode="r")


@functools.lru_cache(maxsize=2048)
def frame(name: str, index: int) -> Image.Image:
    """One frame of an export as RGBA. Index wraps around the animation."""
    frames = _frames(sprites()[name].path)
    return Image.fromarray(np.array(frames[index % len(frames)]))


def frame_count(name: str) -> int:
    return max(sprites()[name].frames, 1)


@functools.cache
def full_frames(name: str) -> list[int]:
    """The frames that show the whole sprite. Some animations fade out at the end."""
    shown = [sum(frame(name, i).getchannel("A").histogram()[41:]) for i in range(frame_count(name))]
    return [i for i, n in enumerate(shown) if n >= max(shown) / 2]


def _rows(name: str) -> list[dict[str, str]]:
    rows = list(csv.reader(open(CSV / f"{name}.csv", encoding="utf-8")))
    head = rows[0]
    return [dict(zip(head, r)) for r in rows[2:]]


@functools.cache
def building_types() -> dict[str, BuildingType]:
    """Buildings that have sprites, with every level. Blank cells repeat the
    previous level's value, like the game reads them."""
    have = sprites()
    out: dict[str, BuildingType] = {}
    cur: dict[str, str] = {}
    for r in _rows("buildings"):
        if r["Name"]:
            cur = dict(r)
        else:
            for k, v in r.items():
                if v:
                    cur[k] = v
        name = cur["Name"]
        if not cur.get("Width") or not cur.get("ExportName"):
            continue
        t = out.setdefault(name, BuildingType(name, cur["BuildingClass"], int(cur["Width"])))
        th = int(cur["TownHallLevel"] or 0)
        if cur["ExportName"] in have:
            t.levels.append(Level(int(cur["BuildingLevel"]), cur["ExportName"], cur.get("ExportNameBase", ""), th, cur.get("ExportNameDamaged", ""), cur.get("AlternateExportName", "")))
    return {k: v for k, v in out.items() if v.levels}


@functools.cache
def town_hall_counts() -> dict[int, dict[str, int]]:
    """How many of each building a Town Hall level allows. Blank cells repeat
    the previous level's count."""
    types = building_types()
    out: dict[int, dict[str, int]] = {}
    prev: dict[str, int] = {}
    for r in _rows("townhall_levels"):
        th = int(r["Name"])
        counts = dict(prev)
        for k, v in r.items():
            if k in types and v:
                counts[k] = int(v)
        out[th] = counts
        prev = counts
    return out


@functools.cache
def characters(builder: bool = False) -> list[str]:
    """Troops, heroes and builders walking or idling (any animation)."""
    keep = ("run", "walk", "idle", "attack", "cheer", "fly", "worker")
    return [k for k in sprites() if k.startswith("bbchr:" if builder else "chr:") and any(w in k for w in keep)]


@functools.cache
def decorations() -> list[str]:
    skip = ("_base", "_icon", "_shadow")
    return [k for k in sprites() if k.startswith("deco:") and not k.endswith(skip) and "icon" not in k and "reward_path" not in k]
