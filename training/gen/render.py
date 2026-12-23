"""Draws a village the way the game does: scenery and grass, grass patches
and shadows under buildings, then buildings and walls back to front."""

import functools
import json
import os
import random
from dataclasses import dataclass, replace
from pathlib import Path

import cv2
import numpy as np
from PIL import Image, ImageDraw

from . import units
from .assets import ASSETS, MAP, PLATFORM, RATIO, ROOT, TILE, frame, full_frames, looks, sprites
from .layout import Placed

# The grass area's origin sits at the backdrop's origin plus this, on every
# scenery (found by centering the grass in each backdrop's hole).
GRASS_OFFSET = (1882, 1165)
# Top corner of the 44 by 44 playable area, from the grass area's origin.
TOP_FROM_GRASS = (0, -886)
CACHE = ROOT / "cache"
# Every background is cropped to this window around the grass area's origin
# (left, top, right, bottom distances): the village and plenty of scenery
# around it, the same size for every scenery.
CROP = (3000, 2300, 3000, 2700)


@dataclass(frozen=True)
class Scenery:
    name: str
    backdrop: Path
    origin: tuple[int, int]
    # The Builder Base's have none, and are dark away from buildings.
    grass: tuple[Path, int, int] | None

    @property
    def top(self) -> tuple[float, float]:
        """Top corner of the playable area on the cropped background."""
        return (CROP[0] + TOP_FROM_GRASS[0], CROP[1] + TOP_FROM_GRASS[1])


@functools.cache
def sceneries() -> list[Scenery]:
    """Every scenery, the default one first. Some use the default one's grass."""
    found = {}
    for m in sorted((ASSETS / "sceneries").glob("*/manifest.json")):
        found[m.parent.name] = {e["name"]: (m.parent / e["file"], e["origin_x"], e["origin_y"]) for e in json.loads(m.read_text())["exports"]}
    default = found["HomeDefault"]
    out = []
    for name in sorted(found, key=lambda n: (n != "HomeDefault", n)):
        path, x, y = found[name]["backdrop"]
        out.append(Scenery(name, path, (x, y), found[name].get("grass", default["grass"])))
    return out


@functools.cache
def builder_sceneries() -> list[Scenery]:
    """Those of the Builder Base, the default one of its first village first."""
    out = []
    for m in sorted((ASSETS / "sceneries_builder").glob("*/manifest.json"), key=lambda m: (m.parent.name != "BBDefault", m)):
        e = json.loads(m.read_text())["exports"][0]
        out.append(Scenery(m.parent.name, m.parent / e["file"], (e["origin_x"], e["origin_y"]), None))
    return out


@functools.lru_cache(maxsize=1)
def background(sc: Scenery, k: int) -> Image.Image:
    """The scenery's backdrop frame k over its grass, cached on disk because
    decoding the big animated backdrops is slow. Not to be drawn on."""
    CACHE.mkdir(exist_ok=True)
    path = CACHE / f"bg_{sc.name}_{k}.png"
    if path.exists():
        return Image.open(path).convert("RGBA")
    Image.MAX_IMAGE_PIXELS = None
    im = Image.open(sc.backdrop)
    im.seek(k % getattr(im, "n_frames", 1))
    # Grass origin on the backdrop, then the crop window around it.
    gx0, gy0 = sc.origin[0] + GRASS_OFFSET[0], sc.origin[1] + GRASS_OFFSET[1]
    if not sc.grass:
        # Here the origin is the village's middle.
        gx0, gy0 = sc.origin[0], sc.origin[1] - TOP_FROM_GRASS[1] - round(MAP * TILE * RATIO / 2)
    box = (gx0 - CROP[0], gy0 - CROP[1], gx0 + CROP[2], gy0 + CROP[3])
    im = im.crop(box).convert("RGBA")
    out = Image.new("RGBA", im.size, (0, 0, 0, 255))
    if sc.grass:
        g, gx, gy = sc.grass
        out.alpha_composite(Image.open(g).convert("RGBA"), (CROP[0] - gx, CROP[1] - gy))
    out.alpha_composite(im)
    # Write to a temp name and rename, so parallel workers never read half a file.
    tmp = path.with_name(f"{path.stem}.{os.getpid()}.tmp.png")
    out.save(tmp)
    os.replace(tmp, path)
    return out


@functools.cache
def visible(name: str) -> tuple[int, int, int, int]:
    """The part of a scenery's background that's painted all over: left, top,
    right, bottom. Beyond it some have nothing, and the game never shows that."""
    sc = next(s for s in sceneries() + builder_sceneries() if s.name == name)
    step = 20
    im = background(sc, 0).convert("RGB")
    void = np.asarray(im.resize((im.width // step, im.height // step), Image.BOX)).max(2) < 3
    x, y = int(sc.top[0] // step), int((sc.top[1] + MAP * TILE * RATIO / 2) // step)
    box = [x - 1, y - 1, x + 1, y + 1]
    # Grow each side until it would take in void.
    grow = [True] * 4
    while any(grow):
        for i, (dx, dy) in enumerate(((-1, 0), (0, -1), (1, 0), (0, 1))):
            if not grow[i]:
                continue
            new = box.copy()
            new[i] += dx + dy
            if new[0] < 0 or new[1] < 0 or new[2] > void.shape[1] or new[3] > void.shape[0] or void[new[1] : new[3], new[0] : new[2]].mean() > 0.002:
                grow[i] = False
            else:
                box = new
    return tuple(v * step for v in box)


def to_canvas(tx: float, ty: float, top: tuple[float, float] = (2885.0, 385.0)) -> tuple[float, float]:
    return top[0] + (tx - ty) * TILE / 2, top[1] + (tx + ty) * TILE * RATIO / 2


def blit(dst: Image.Image, src: Image.Image, x: int, y: int) -> None:
    """Alpha composite that tolerates sprites hanging off the canvas."""
    l, t = max(0, -x), max(0, -y)
    r, b = min(src.width, dst.width - x), min(src.height, dst.height - y)
    if r > l and b > t:
        dst.alpha_composite(src.crop((l, t, r, b)), (x + l, y + t))


@dataclass
class Label:
    type: str
    level: int
    # Footprint corners (top, right, bottom, left) and the visible sprite box, canvas pixels.
    footprint: list[tuple[float, float]]
    box: tuple[int, int, int, int]
    # The export drawn, with its state prefix (like "fill0.99:").
    sprite: str = ""


@dataclass
class Figure(Placed):
    """Something with a picture of its own, like a unit in a battle. `x` and `y`
    is the point on the ground its `feet` on the picture are at."""

    image: Image.Image | None = None
    feet: tuple[float, float] = (0, 0)
    # Above all buildings.
    flying: bool = False


def is_wall(name: str) -> bool:
    return name in ("Wall", "BB Wall")


# What's left of the ground's colors in the dark, and in the light of buildings.
# Measured on real frames.
DARK, LIT = (0.6, 0.61, 0.7), (0.97, 0.94, 0.92)


def night(img: Image.Image, buildings: list[Placed], top, rng: random.Random) -> None:
    """The Builder Base lies in the dark, and buildings light up what's around them."""
    f = 16
    light = Image.new("L", (img.width // f, img.height // f), 0)
    d = ImageDraw.Draw(light)
    for p in buildings:
        if p.type not in ("obstacle", "trap", "banner", "hero"):
            x, y = to_canvas(p.x + p.size / 2, p.y + p.size / 2, top)
            r = (p.size / 2 + rng.uniform(1.0, 2.2)) * TILE / f
            d.ellipse((x / f - r, y / f - r * RATIO, x / f + r, y / f + r * RATIO), fill=255)
    lit = cv2.GaussianBlur(np.asarray(light, np.float32) / 255, (0, 0), TILE * 0.9 / f)
    # Further out it gets even darker.
    v, u = np.mgrid[0 : light.height, 0 : light.width] * f / TILE
    away = np.hypot(u - top[0] / TILE, (v - top[1] / TILE) / RATIO - MAP / 2)
    fade = 1 - np.clip((away - 14) / 60, 0, 0.3)
    by = rng.uniform(0.92, 1.08)
    shade = [((dark * fade) * (1 - lit) + bright * lit) * by for dark, bright in zip(DARK, LIT)]
    shade = cv2.resize(np.dstack(shade).astype(np.float32), img.size, interpolation=cv2.INTER_LINEAR)
    px = np.asarray(img).copy()
    px[..., :3] = np.clip(px[..., :3] * shade, 0, 255)
    img.paste(Image.fromarray(px))


def _wall_piece(p: Placed, walls: set[tuple[int, int]]) -> str:
    """Each piece draws the joins to its neighbors behind it. The middle of a
    straight run is a plain segment, ends and corners get a post, and a wall
    on its own is the capped pillar."""
    back_x, front_x = (p.x - 1, p.y) in walls, (p.x + 1, p.y) in walls
    back_y, front_y = (p.x, p.y - 1) in walls, (p.x, p.y + 1) in walls
    suffix = "_3" if back_x and back_y else "_1" if back_x else "_2" if back_y else ""
    if not (back_x or front_x or back_y or front_y):
        name = p.export
    elif (back_x and front_x and not (back_y or front_y)) or (back_y and front_y and not (back_x or front_x)):
        name = p.export + suffix
    else:
        name = p.export + "_corner" + suffix
    return name if name in sprites() else p.export


# How high a Guardian stands over the middle of its building, in tiles.
GUARDIAN = {"guardian_house_lvl1": 0.58, "town_hall_lvl18_t1": 1.23}


def guardians() -> list[str]:
    return [k for k in sprites() if k.startswith("model:guardian:")]


def shadow(img: Image.Image, x: float, y: float, rng: random.Random) -> None:
    """The soft dark spot under a figure."""
    r = TILE * rng.uniform(0.35, 0.55)
    size = round(r * 3)
    a = np.hypot(*np.meshgrid(np.linspace(-1.5, 1.5, size), np.linspace(-1.5, 1.5, round(size * RATIO))))
    dark = np.zeros((*a.shape, 4), np.uint8)
    dark[..., 3] = 95 * np.clip(1.4 - a, 0, 1)
    blit(img, Image.fromarray(dark), round(x - size / 2), round(y - size * RATIO / 2))


TREES = ("env_square_tree", "env_square_bush", "env_pinetree", "env_pine", "env_small_pine", "env_big_pine", "env_treetrunk", "env_fallen_tree", "env_tree")


@functools.lru_cache(maxsize=256)
def snowy(name: str, seed: int) -> Image.Image:
    """A tree with snow on its upper parts, like in December."""
    im = frame(name, 0).copy()
    rng = np.random.default_rng(seed)
    px = np.asarray(im).astype(np.float32)
    h, w = px.shape[:2]
    solid = px[..., 3] > 128
    top = np.where(solid.any(0), solid.argmax(0), h)
    bumps = cv2.resize(rng.random((max(2, h // 14), max(2, w // 14))).astype(np.float32), (w, h), interpolation=cv2.INTER_CUBIC)
    depth = np.arange(h)[:, None] - top[None]
    if "pine" in name:  # on the branches
        cover = bumps > 0.55
    else:
        cover = depth < h * (0.18 + 0.3 * bumps)
    cover = cv2.GaussianBlur((cover & solid).astype(np.float32), (0, 0), 0.8)[..., None]
    light = 0.75 + 0.35 * px[..., :3].mean(-1, keepdims=True) / max(1.0, px[solid][:, :3].mean())
    px[..., :3] = px[..., :3] * (1 - cover) + np.clip(np.array([226, 238, 250]) * light, 0, 255) * cover
    return Image.fromarray(px.astype(np.uint8))


def draw(village: list[Placed], rng: random.Random, scenery: Scenery | None = None, scenery_frame: int = 0,
         patch_alpha: float = 1.0, ground=None, winter: bool = False, drawn=None, area=None, dice=None) -> tuple[Image.Image, list[Label]]:
    """`patch_alpha` fades the grass patches under buildings. `ground(img)`
    draws on the ground, under all sprites. In `winter` snow lies on trees.
    `area` draws only that part of the background, left, top, right, bottom.
    `drawn(p, picture, x, y)` hears of everything that stands on the ground, back to front.
    `dice(p)` are the random numbers something is drawn with, so it can look the same on another picture."""
    sc = scenery or sceneries()[0]
    img = background(sc, scenery_frame)
    area = area or (0, 0, *img.size)
    img, top = img.crop(area), (sc.top[0] - area[0], sc.top[1] - area[1])
    walls = {(p.x, p.y) for p in village if is_wall(p.type)}
    buildings = [p for p in village if not is_wall(p.type) and not isinstance(p, Figure)]
    standing, own = False, rng

    def put(name: str, p: Placed, index: int, alpha: float = 1.0) -> tuple[int, int, int, int] | None:
        if name not in sprites():
            return None
        f = frame(name, index)
        if winter and name.startswith(TREES):
            f = snowy(name, own.randrange(3))
        if alpha < 1:
            f = f.copy()
            f.putalpha(f.getchannel("A").point(lambda v: int(v * alpha)))
        ox, oy = sprites()[name].origin
        cx, cy = to_canvas(p.x, p.y, top)
        x, y = int(round(cx - ox)), int(round(cy - oy))
        blit(img, f, x, y)
        if drawn and standing:
            drawn(p, f, x, y)
        bb = f.getchannel("A").point(lambda v: 255 if v > 40 else 0).getbbox()
        return None if bb is None else (x + bb[0], y + bb[1], x + bb[2], y + bb[3])

    # Sceneries bring their own patches. The default ones hold several looks,
    # frame 0 is the home village's plain grass, 2 the Builder Base's.
    for p in buildings:
        if p.type in ("trap", "banner", "hero"):
            continue
        kind = "obstacle_base" if p.type == "obstacle" else "base"
        name = f"{kind}_{p.size}x{p.size}"
        own = f"bases/{sc.name}:{name}"
        if own in sprites():
            put(own, p, 0, patch_alpha)
        elif p.type != "obstacle":
            put(name, p, 0 if sc.grass else 2, patch_alpha)
    if ground:
        ground(img)
    if not sc.grass:
        night(img, buildings, top, rng)
    for p in buildings:
        if p.base:
            ground_name = "ground:" + p.base
            put(ground_name if ground_name in sprites() else p.base, p, 0)

    labels = []
    standing = True
    for p in sorted(village, key=lambda p: (isinstance(p, Figure) and p.flying, p.x + p.y + p.size, p.x)):
        if isinstance(p, Figure):
            cx, cy = to_canvas(p.x, p.y, top)
            x, y = round(cx - p.feet[0]), round(cy - p.feet[1])
            blit(img, p.image, x, y)
            if drawn:
                drawn(p, p.image, x, y)
            continue
        own = dice(p) if dice else rng
        if is_wall(p.type):
            name = _wall_piece(p, walls)
        elif p.type in ("obstacle", "trap", "banner", "ruin", "hero"):
            name = p.export
        else:
            # A random state: fill, aim, loaded or empty, mode or skin.
            options = looks(p.export)
            # The crafting platform is rarely empty.
            plain = 0.08 if p.export == PLATFORM else 0.25
            name = options[0] if own.random() < plain else own.choice(options)
        if p.type == "hero":
            # Heroes in the air have their shadow below them.
            shadow(img, *to_canvas(p.x, p.y, top), own)
            if "fly" in name:
                p = replace(p, x=p.x - 0.7, y=p.y - 0.7)
        box = put(name, p, own.choice(full_frames(name)) if name in sprites() else 0)
        for f, dx, dy in units.on_top(p.export, p.size, own) if p.type not in ("obstacle", "trap", "banner", "ruin", "hero") else []:
            cx, cy = to_canvas(p.x, p.y, top)
            blit(img, f, round(cx + dx), round(cy + dy))
            if drawn:
                drawn(p, f, round(cx + dx), round(cy + dy))
        if name in GUARDIAN and guardians() and own.random() < 0.9:
            # Waiting ones look to the lower left.
            waiting = [k for k in guardians() if k.endswith(":idle1:2")]
            who = own.choice(waiting if waiting and own.random() < 0.6 else guardians())
            f = frame(who, 0)
            # They're a little see-through until someone attacks.
            solid = own.choice([1.0, own.uniform(0.7, 1.0)])
            if solid < 1:
                f = f.copy()
                f.putalpha(f.getchannel("A").point(lambda v: int(v * solid)))
            x, y = to_canvas(p.x + p.size / 2, p.y + p.size / 2, top)
            blit(img, f, round(x - sprites()[who].origin[0]), round(y - GUARDIAN[name] * TILE - sprites()[who].origin[1]))
        if box:
            s = p.size
            fp = [to_canvas(p.x, p.y, top), to_canvas(p.x + s, p.y, top), to_canvas(p.x + s, p.y + s, top), to_canvas(p.x, p.y + s, top)]
            labels.append(Label(p.type, p.level, fp, box, name))
    return img, labels


def view(world: Image.Image, center: tuple[float, float], scale: float, w: int, h: int) -> Image.Image:
    """A screen of w by h pixels showing the world around `center` (canvas
    pixels) at `scale` screen pixels per sprite pixel."""
    sw, sh = w / scale, h / scale
    x0, y0 = center[0] - sw / 2, center[1] - sh / 2
    return world.transform((w, h), Image.AFFINE, (1 / scale, 0, x0, 0, 1 / scale, y0), Image.BICUBIC, fillcolor=(0, 0, 0, 255))
