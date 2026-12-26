"""Training pictures of battles with every unit's place, type, side and health.

Each scene: a village like in `gen.attack`, partly destroyed, with groups of
units moving through it, the defender's troops and heroes, spells, explosions
and health bars, at the size the game shows battles in. Labels are the middle
of each unit's body, because that's what can be seen, and the point on the
ground below it.

Every scene is drawn three times: now, about half a second earlier, and before
the battle. The bot has those pictures too, and what moved or wasn't there
before is a unit.

    python -m gen.battle --n 10000 --out $CASTELLAN_DATA/units/train
"""

import argparse
import functools
import json
import math
import random
from dataclasses import dataclass
from multiprocessing import Pool
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

from . import attack, hud, layout, render, units
from .assets import MAP, RATIO, ROOT, TILE, building_types, frame, frame_count, sprites

# Tiles are at most this many pixels wide on a saved picture. More doesn't help,
# and the bot shrinks closer views the same way.
WIDEST = 36
# The most units on a picture.
MOST = 130
# So much is drawn around what the screen shows, in pixels.
EDGE = 40
# Every this many pixels it's noted which unit is in front.
STEP = 4
# Scenes in a row that show the same scenery.
CHUNK = 16
COMMON = ["Barbarian", "Archer", "Giant", "Goblin", "Wall Breaker", "Balloon", "Wizard", "Healer", "Dragon", "PEKKA", "Baby Dragon", "Miner", "Electro Dragon",
          "Yeti", "Minion", "Hog Rider", "Valkyrie", "Golem", "Witch", "Skeleton", "Lava Hound", "Bowler", "Ice Golem", "Headhunter", *units.HEROES]
# Units take on a color for a moment when they land.
LANDING = [((255, 60, 220), 0.55), ((35, 45, 90), 0.65), ((255, 255, 255), 0.4)]
# Compared to the sprites, real units are a little darker (see fit.py).
LIGHT = (0.9, 1.02)
# In the Builder Base some glow by themselves: the color, how much, and how many of them do.
GLOWS = {"BB Raged Barbarian": ((250, 85, 215), (0.35, 0.7), 0.6), "BB Baby Dragon": ((245, 80, 225), (0, 0.8), 0.5), "BB Bat": ((225, 50, 200), (0.3, 0.8), 0.3),
         "BB Beta Minion": ((60, 235, 95), (0.1, 0.45), 0.5), "BB Boxer Giant": ((255, 252, 190), (0.4, 0.9), 0.15), "BB Battle Machine": ((255, 255, 245), (0.2, 0.7), 0.06),
         "BB Bomber": ((255, 150, 60), (0.1, 0.4), 0.2)}
SPELLS = {"rage": (150, 40, 200), "heal": (255, 225, 90), "haste": (255, 90, 170), "healing": (255, 225, 90), "invisibility": (200, 200, 220), "earthquake": (120, 85, 50), "poison": (240, 110, 30), "jump": (90, 230, 90),
          "freeze": (130, 215, 255), "invisible": (200, 200, 220), "earth": (120, 85, 50), "recall": (90, 120, 255), "overgrowth": (60, 160, 50)}


@functools.cache
def effects() -> list[str]:
    """Pictures of explosions, smoke and shots that aren't larger than a building."""
    return [k for k, s in sprites().items() if k.startswith("fx:") and 12 < max(frame(k, 0).size) < 260]


def side(clip: units.Clip, angle: float, rng) -> tuple[str, bool]:
    """The sprite of a unit that looks in a direction on screen, 0 is right and
    a quarter turn is down, and whether it's mirrored."""
    n = len(clip.sprites)
    if n > 3:
        return clip.sprites[round(angle / (2 * math.pi) * n) % n], False
    if n < 3:
        return rng.choice(clip.sprites), rng.random() < 0.3
    down = math.sin(angle)
    return clip.sprites[0 if down < -0.35 else 2 if down > 0.35 else 1], math.cos(angle) < 0


def look_of(unit: units.Unit, rng) -> dict[str, list[units.Clip]]:
    return rng.choice(unit.looks)


# How much a saved picture is compressed. The labeled one a little less.
QUALITY = {"images": 88, "earlier": 80, "before": 80}


class Scene:
    """The units of a battle."""

    def __init__(self, standing: list[layout.Placed], everything: list[layout.Placed], rng: random.Random):
        self.rng = rng
        self.standing, self.everything = [p for p in standing if not render.is_wall(p.type)], everything
        self.figures: list[render.Figure] = []
        self.facts: list[dict] = []
        # What `add` was called with for each of them.
        self.calls: list[dict] = []
        self.solid = {(x, y) for p in self.standing for x in range(p.x + 1, p.x + p.size - 1) for y in range(p.y + 1, p.y + p.size - 1)}

    def spot(self) -> tuple[float, float, float]:
        """Where a group is and which way it goes: next to a building, or just
        landed at the edge of the base."""
        rng = self.rng
        p = rng.choice(self.standing or self.everything)
        a = rng.uniform(0, 2 * math.pi)
        r = p.size / 2 + abs(rng.gauss(0.3, 1.2))
        if rng.random() < 0.25:
            r = rng.uniform(4, 14)
        x, y = p.x + p.size / 2 + r * math.cos(a), p.y + p.size / 2 + r * math.sin(a)
        dx, dy = -math.cos(a), -math.sin(a)
        return min(max(x, -2.5), MAP + 2.5), min(max(y, -2.5), MAP + 2.5), math.atan2((dx + dy) * 0.75, dx - dy)

    def add(self, who, name: str, look: dict, x: float, y: float, angle: float, mine: bool, health: float, tint=None, action: str = "", landing: bool = False, anywhere: bool = True, card: int | None = None) -> None:
        """The same `who` looks the same on another picture, but for how far its movement is. `card`
        is the number of its camp in the Builder Base."""
        rng, unit = self.rng, units.units()[name]
        if len(self.figures) >= MOST or (not anywhere and not unit.flying and (int(x), int(y)) in self.solid):
            return
        action = action or rng.choices(["walk", "attack", "idle", "any"], [0.45, 0.4, 0.1, 0.05])[0]
        if name in units.diggers() and action != "idle":
            # They only come out to fight.
            action = "attack"
        own = random.Random(who)
        clip = own.choice(look.get(action) or own.choice(list(look.values())))
        sprite, mirrored = side(clip, angle + own.gauss(0, 0.5), own)
        k = rng.randrange(frame_count(sprite))
        bx, by, solid = units.body(sprite, k)
        if not solid:
            return
        im, ox, oy = units.picture(sprite, k, clip, mirrored)
        if clip.solid:
            im = lit(im, own)
        if landing:
            im = tinted(im, *rng.choice(LANDING))
        elif tint:
            im = tinted(im, *tint)
        elif name in GLOWS and mine and own.random() < GLOWS[name][2]:
            im = tinted(im, GLOWS[name][0], rng.uniform(*GLOWS[name][1]))
        if name in units.HEROES and not mine and own.random() < 0.6:
            # Defending heroes are faint until someone comes near.
            im = im.copy()
            im.putalpha(im.getchannel("A").point(lambda v: round(v * 0.5)))
        if name == "BB Sneaky Archer" and mine and own.random() < 0.5:
            # They're cloaked at first.
            im = im.copy()
            faint = own.uniform(0.35, 0.8)
            im.putalpha(im.getchannel("A").point(lambda v: round(v * faint)))
        middle = (-bx if mirrored else bx) * clip.scale, (by - clip.raised) * clip.scale
        top = (highest(sprite, k) - clip.raised) * clip.scale
        self.figures.append(render.Figure("unit", 1, x, y, 0, sprite, "", im, (ox, oy), unit.flying))
        self.facts.append({"who": who, "unit": name, "mine": mine, "health": health, "middle": middle, "top": top, "landing": landing, "card": card})
        self.calls.append({"who": who, "name": name, "look": look, "x": x, "y": y, "angle": angle, "mine": mine, "health": health, "tint": tint, "action": action, "card": card})

    def group(self, army: list[tuple[str, int]], mine: bool, place=None) -> None:
        """Units that move together."""
        rng = self.rng
        x, y, angle = place or self.spot()
        hurt = rng.choice([0, 0.1, 0.4, 0.8])
        tint = rng.choice([((150, 40, 200), 0.3), ((255, 110, 190), 0.15), ((60, 40, 80), 0.3), ((140, 220, 255), 0.45), ((255, 240, 160), 0.2)]) if rng.random() < 0.12 else None
        # From a tight clump to a loose crowd, or a line like units are placed in.
        spread, line = rng.choice([0.35, 0.6, 1.0, 1.6, 2.6]), rng.random() < 0.3
        a = rng.uniform(0, math.pi)
        for name, count in army:
            look = look_of(units.units()[name], rng)
            # Kinds keep a little apart, because some are faster or shoot further.
            mx, my = x + rng.gauss(0, 0.8), y + rng.gauss(0, 0.8)
            for _ in range(count):
                if line:
                    r = rng.uniform(-1, 1) * max(1.5, spread * 2.5)
                    px, py = mx + r * math.cos(a) + rng.gauss(0, 0.25), my + r * math.sin(a) + rng.gauss(0, 0.25)
                else:
                    px, py = mx + rng.gauss(0, spread), my + rng.gauss(0, spread)
                health = 1.0 if rng.random() > hurt else rng.uniform(0.02, 0.98)
                self.add(rng.random(), name, look, px, py, angle, mine, health, tint, landing=rng.random() < 0.05, anywhere=False)

    def earlier(self, village: list[layout.Placed]) -> "Scene":
        """About half a second ago: those who walk were further back, some had
        just landed since, and some are gone by now."""
        rng = self.rng
        out = Scene(village, self.everything, rng)
        speed = {name: rng.uniform(0.4, 1.8) for name in {c["name"] for c in self.calls}}
        gone = rng.choice([0, 0, 0.05, 0.2])
        for call, fact in zip(self.calls, self.facts):
            if rng.random() < gone:
                out.add(**call | {"who": rng.random(), "x": call["x"] + rng.gauss(0, 0.7), "y": call["y"] + rng.gauss(0, 0.7)})
            if fact["landing"] or (call["name"] in units.diggers() and rng.random() < 0.3):
                continue
            if call["action"] == "walk":
                # From the direction on screen to the one on the map.
                across, down = math.cos(call["angle"]), math.sin(call["angle"]) / 0.75
                far = speed[call["name"]] * rng.uniform(0.7, 1.1) / math.hypot(across + down, down - across)
                call = call | {"x": call["x"] - (across + down) * far, "y": call["y"] - (down - across) * far}
            out.add(**call)
        return out


@functools.lru_cache(maxsize=6000)
def highest(name: str, k: int) -> int:
    """Where a sprite's solid part starts, from its ground point."""
    rows = np.nonzero((np.asarray(frame(name, k))[..., 3] > units.SOLID).any(1))[0]
    return int(rows[0]) - sprites()[name].origin[1]


def tinted(im: Image.Image, color, much: float) -> Image.Image:
    """In the color of a spell or of what freezes or poisons it."""
    px = np.asarray(im).astype(np.float32)
    px[..., :3] += (np.array(color) - px[..., :3]) * much
    return Image.fromarray(px.clip(0, 255).astype(np.uint8))


def lit(im: Image.Image, rng) -> Image.Image:
    """A 3D figure in another light. The game's shine more or less than ours,
    like gold that glows."""
    px = np.asarray(im).astype(np.float32)
    grey = px[..., :3].mean(2, keepdims=True)
    px[..., :3] = (grey + (px[..., :3] - grey) * rng.uniform(0.8, 1.7)) * rng.uniform(0.7, 1.5)
    return Image.fromarray(px.clip(0, 255).astype(np.uint8))


def armies(rng: random.Random) -> list[tuple[str, int]]:
    """A few kinds of units, half the time any, and otherwise the ones most
    armies are made of. Small ones come in larger numbers."""
    kinds = rng.sample(units.classes() if rng.random() < 0.5 else COMMON, rng.choice([1, 2, 3, 3, 4, 5, 6, 8]))
    out = []
    for name in kinds:
        space = units.units()[name].space
        most = 1 if name in units.HEROES or space > 45 else max(1, min(40, round(110 / space)))
        # Mostly a few, sometimes as many as an army holds.
        out.append((name, max(1, round(most * rng.random() ** 2))))
    return out


def spell(world: Image.Image, x: float, y: float, rng, color=None, radius: float | None = None) -> None:
    """A spell's light on the ground: a pale veil with bright rings at its edge,
    or a glow like of a Freeze Spell."""
    color = np.array(color or rng.choice(list(SPELLS.values())), float)
    r = (radius or rng.uniform(2.5, 5.5)) * TILE
    w, h = int(2 * r), int(2 * r * 0.75)
    ys, xs = np.mgrid[:h, :w]
    d = np.hypot((xs - w / 2) / (w / 2), (ys - h / 2) / (h / 2))
    px = np.zeros((h, w, 4), np.float32)
    if rng.random() < 0.3:
        px[..., :3] = color + (255 - color) * np.clip(1 - 2 * d, 0, 1)[..., None]
        px[..., 3] = 255 * np.clip(1 - d, 0, 1) ** 0.7 * rng.uniform(0.4, 0.95)
    else:
        pale = rng.uniform(0, 0.7)
        px[..., :3] = color + (255 - color) * pale
        rings = np.exp(-(((d - 0.97) / 0.012) ** 2)) + rng.choice([0, 0.6]) * np.exp(-(((d - 0.9) / 0.01) ** 2))
        px[..., 3] = 255 * np.clip(np.where(d < 0.97, rng.uniform(0.1, 0.45), 0) + rings * rng.uniform(0.3, 0.9), 0, 0.95)
    render.blit(world, Image.fromarray(px.clip(0, 255).astype(np.uint8)), int(x - w / 2), int(y - h / 2))


def fire(world: Image.Image, x: float, y: float, rng) -> None:
    """An explosion or smoke, from the game's own pictures or soft blobs."""
    if rng.random() < 0.6:
        name = rng.choice(effects())
        im = frame(name, rng.randrange(frame_count(name)))
        render.blit(world, im, int(x - sprites()[name].origin[0]), int(y - sprites()[name].origin[1]))
        return
    r = rng.uniform(12, 60)
    color = rng.choice([(255, 170, 60), (255, 230, 140), (250, 250, 250), (90, 85, 80), (170, 165, 160), (255, 100, 30), (150, 220, 255)])
    size = int(4 * r)
    layer = Image.new("RGBA", (size, size), (*color, 0))
    d = ImageDraw.Draw(layer)
    for _ in range(rng.randint(2, 8)):
        cx, cy, s = size / 2 + rng.gauss(0, r * 0.4), size / 2 + rng.gauss(0, r * 0.4), r * rng.uniform(0.3, 0.9)
        d.ellipse((cx - s, cy - s, cx + s, cy + s), fill=(*color, rng.randint(60, 210)))
    render.blit(world, layer.filter(ImageFilter.GaussianBlur(r * 0.2)), int(x - size / 2), int(y - size / 2))


def thumb(world: Image.Image) -> np.ndarray:
    """Every few pixels of a picture, to see later what changed."""
    return np.asarray(world)[::STEP, ::STEP, :3].astype(np.int16)


def shot(world: Image.Image, x: float, y: float, rng, angle: float | None = None) -> None:
    """An arrow, a ball or a ray."""
    d = ImageDraw.Draw(world, "RGBA")
    a, length = (rng.uniform(0, 2 * math.pi), rng.choice([10, 25, 60, 250])) if angle is None else (angle, rng.choice([8, 12, 20]))
    color = rng.choice([(255, 240, 150), (255, 150, 60), (190, 230, 255), (230, 120, 255), (90, 80, 70), (120, 200, 255)])
    d.line((x, y, x + length * math.cos(a), y + length * 0.75 * math.sin(a)), fill=(*color, rng.randint(130, 255)), width=rng.randint(2, 7))


def projectile(world: Image.Image, kind: str, a, b, rng) -> None:
    """What a defense or unit shoots, somewhere on its way."""
    k = rng.random()
    dx, dy = b[0] - a[0], b[1] - a[1]
    _, _, _, curved, high = units.flying(kind, 0, random.Random(0))
    start, arc = high * TILE * RATIO, 0.35 * math.hypot(dx, dy) if curved else 0
    # Its height falls from the start to the target's middle, over a curve if it's thrown.
    up = lambda k: start * (1 - k) + 12 * k + 4 * arc * k * (1 - k)
    slope = (up(min(1, k + 0.02)) - up(max(0, k - 0.02))) / 0.04
    im, ox, oy, _, _ = units.flying(kind, math.atan2(dy - slope, dx), rng)
    render.blit(world, im, round(a[0] + dx * k - ox), round(a[1] + dy * k - up(k) - oy))
    if k > 0.8 and rng.random() < 0.5:
        fire(world, b[0], b[1] - 15, rng)


def guessed(scene: Scene, rng) -> list[tuple[str, float, float, float, float]]:
    """Shots of defenses at units near them, and of units at buildings."""
    out = []
    for p in rng.sample(scene.standing, min(len(scene.standing), 25)) if scene.figures else []:
        kind = units.ammo(p.type, p.level)
        f = rng.choice(scene.figures)
        x, y = p.x + p.size / 2, p.y + p.size / 2
        if kind and math.dist((f.x, f.y), (x, y)) < 11:
            out.append((kind, x, y, f.x, f.y))
    for f, fact in zip(scene.figures, scene.facts):
        kind = units.ammo(fact["unit"]) if rng.random() < 0.3 else None
        p = rng.choice(scene.standing) if scene.standing else None
        if kind and p and math.dist((f.x, f.y), (p.x + p.size / 2, p.y + p.size / 2)) < 7:
            out.append((kind, f.x, f.y, p.x + p.size / 2, p.y + p.size / 2))
    return out


def target(world: Image.Image, p: layout.Placed, top, rng) -> None:
    """The crosshair on a building a new unit picked."""
    x, y = render.to_canvas(p.x + p.size / 2, p.y + p.size / 2, top)
    r, c = p.size * TILE * rng.uniform(0.3, 0.45), (*rng.choice([(255, 90, 30), (240, 60, 20), (255, 140, 40)]), rng.randint(150, 255))
    d = ImageDraw.Draw(world, "RGBA")
    d.ellipse((x - r, y - r * 0.75, x + r, y + r * 0.75), outline=c, width=5)
    if rng.random() < 0.6:
        for dx, dy in ((1, 0), (-1, 0), (0, 0.75), (0, -0.75)):
            d.line((x + dx * r * 0.7, y + dy * r * 0.7, x + dx * r * 1.3, y + dy * r * 1.3), fill=(255, 170, 60, 255), width=7)


def bar(world: Image.Image, x: float, y: float, fact: dict, rng) -> None:
    """The health bar over a unit, with the level next to it for heroes."""
    if fact["unit"] in units.BUILDER_HEROES or fact["card"]:
        return tag(world, x, y - fact["top"], fact, rng)
    if fact["unit"] in units.HEROES:
        d = ImageDraw.Draw(world, "RGBA")
        y -= 14
        full = (95, 215, 50) if fact["health"] > 0.5 else (240, 160, 40) if fact["health"] > 0.25 else (225, 40, 30)
        d.rectangle((x - 22, y - 6, x + 54, y + 6), fill=(20, 20, 20, 235))
        d.rectangle((x - 19, y - 4, x - 19 + 70 * fact["health"], y + 4), fill=full if fact["mine"] else (140, 60, 200))
        d.rounded_rectangle((x - 46, y - 11, x - 18, y + 11), 5, fill=(45, 38, 50, 245))
        font = ImageFont.truetype(str(hud.FONTS["magic"]), 16)
        d.text((x - 32, y), str(rng.randint(1, 105)), font=font, anchor="mm", fill="white", stroke_width=2, stroke_fill=(20, 20, 20))
        return
    if fact["health"] == 1:
        return
    name = "bar:health_bar" if fact["mine"] else rng.choice(["bar:health_bar_enemy", "bar:health_bar_enemy", "bar:health_bar_clan"])
    im = frame(name, round(fact["health"] * (frame_count(name) - 1)))
    ox, oy = sprites()[name].origin
    render.blit(world, im, round(x - ox), round(y - 10 - oy))


# The colors of the camps in the Builder Base, by their number. Nobody saw the last two.
CAMPS = [(45, 185, 200), (50, 130, 205), (45, 75, 195), (95, 50, 185), (145, 50, 190), (190, 50, 160), (200, 50, 80), (210, 95, 45)]
# How far a hero's bar is over the ground there, and a camp's over its unit, in tiles. Measured on real frames.
HERO_TAG, CAMP_TAG = 1.78, 0.48


def tag(world: Image.Image, x: float, y: float, fact: dict, rng) -> None:
    """What's over heroes and camps in the Builder Base: the hero's level or the camp's number, the
    health, and what's left of the ability. `x` and `y` are on the ground."""
    d = ImageDraw.Draw(world, "RGBA")
    x += rng.gauss(0, 2)
    green, health = (120, 215, 40) if fact["health"] > 0.6 else (190, 185, 40) if fact["health"] > 0.35 else (215, 120, 30) if fact["health"] > 0.15 else (220, 40, 30), fact["health"]
    dark, black, pink, blue = (35, 35, 35, 230), (10, 10, 10, 255), (205, 75, 240), (75, 180, 240)
    if fact["unit"] in units.BUILDER_HEROES:
        y -= HERO_TAG * TILE
        ready, left = rng.randint(0, 3), x - 28
        for i, (wide, high) in enumerate(((16, 8), (18, 11), (23, 15))):
            d.rectangle((left + 5, y - 5 - high, left + 5 + wide, y - 5), fill=(*(pink if i < ready else (45, 60, 65)), 255 if i < ready else 170), outline=black, width=2)
            if i == ready:
                d.rectangle((left + 7, y - 3 - high, left + 7 + (wide - 4) * rng.random(), y - 7), fill=blue)
            left += wide
        d.rectangle((x - 30, y - 6, x + 30, y + 6), fill=dark, outline=black, width=2)
        d.rectangle((x - 28, y - 4, x - 28 + 56 * health, y + 4), fill=green)
        d.rounded_rectangle((x - 58, y - 12, x - 31, y + 12), 5, fill=(45, 38, 50, 245))
        d.text((x - 44, y), str(rng.randint(1, 35)), font=ImageFont.truetype(str(hud.FONTS["plain"]), 22), anchor="mm", fill="white", stroke_width=2, stroke_fill=(20, 20, 20))
        return
    y -= (units.tops()[fact["unit"]] + CAMP_TAG) * TILE
    ability, power = rng.choice([pink, pink, blue, None]), rng.random()
    d.rectangle((x - 12, y - 22, x + 41, y - 6), fill=dark, outline=black, width=2)
    if ability:
        d.rectangle((x - 10, y - 20, x - 10 + 49 * (1 if ability == pink else power), y - 8), fill=ability)
    d.rounded_rectangle((x - 44, y - 7, x + 44, y + 7), 5, fill=dark, outline=black, width=2)
    d.rounded_rectangle((x - 42, y - 5, x - 42 + 84 * health, y + 5), 4, fill=green)
    d.rounded_rectangle((x - 43, y - 30, x - 11, y - 6), 5, fill=(*CAMPS[(fact["card"] - 1) % len(CAMPS)], 255), outline=black, width=2)
    d.text((x - 27, y - 18), str(fact["card"]), font=ImageFont.truetype(str(hud.FONTS["magic"]), 21), anchor="mm", fill="white", stroke_width=2, stroke_fill=(20, 20, 20))


def building_bars(img: Image.Image, labels, hurt: dict, top, origin, scale: float) -> None:
    """Bars over damaged buildings, as healthy as the simulator says."""
    corners = {tuple(round(v) for v in render.to_canvas(*k, top)): v for k, v in hurt.items()}
    n = frame_count("bar:health_bar_enemy")
    for lb in labels:
        health = corners.get(tuple(round(v) for v in lb.footprint[0]))
        if health is None:
            continue
        im = frame("bar:health_bar_enemy", round(health * (n - 1)))
        im = im.resize((max(2, round(im.width * scale)), max(2, round(im.height * scale))), Image.LANCZOS)
        img.paste(im, (int(((lb.box[0] + lb.box[2]) / 2 - origin[0]) * scale - im.width / 2), int((lb.box[1] - origin[1]) * scale - im.height)), im)


@dataclass
class Moment:
    """What a simulated battle looks like at some time, see `gen.fight`."""

    standing: list[layout.Placed]
    ruins: list[layout.Placed]
    # How healthy damaged buildings are, by their corner.
    hurt: dict[tuple[int, int], float]
    # What `Scene.add` needs of each unit.
    fighters: list[dict]
    # Name, x, y and radius.
    spells: list[tuple[str, float, float, float]]
    # What flies, from and to.
    shots: list[tuple[str, float, float, float, float]]
    # What it looked like about half a second before.
    earlier: "Moment | None" = None


def made_up(whole: list[layout.Placed], village: list[layout.Placed], rng) -> Scene:
    """Random groups, for rare units and odd mixes."""
    scene = Scene(village, whole, rng)
    # Now and then nobody is there, so buildings and trees don't become units.
    for _ in range(0 if rng.random() < 0.04 else rng.choice([1, 1, 2, 2, 3, 4])):
        army = armies(rng)
        for _ in range(rng.choice([1, 1, 2])):
            scene.group(army, True)
    if rng.random() < 0.4:
        # The attacker's heroes, often in the middle of the others.
        for hero in rng.sample(units.HEROES, rng.randint(1, 4)):
            f = rng.choice(scene.figures) if scene.figures and rng.random() < 0.6 else None
            scene.group([(hero, 1)], True, f and (f.x, f.y, rng.uniform(0, 6.28)))
    if rng.random() < 0.45:
        castle = next((p for p in village if p.type == "Clan Castle"), None)
        place = (castle.x + 1.5 + rng.gauss(0, 2), castle.y + 1.5 + rng.gauss(0, 2), rng.uniform(0, 6.28)) if castle and rng.random() < 0.6 else None
        scene.group([(n, min(c, 12)) for n, c in armies(rng)[:4]], False, place)
    if rng.random() < 0.5:
        # Defending heroes, each at its own place.
        for hero in rng.sample(units.HEROES, rng.randint(1, 4)):
            scene.group([(hero, 1)], False)
    return scene


def played(moment: Moment, whole: list[layout.Placed], rng) -> Scene:
    """The units of a simulated battle."""
    scene = Scene(moment.standing, whole, rng)
    for fighter in moment.fighters:
        scene.add(**fighter)
    return scene


def sample(i: int, seed: int, th: int | None = None, whole: list[layout.Placed] | None = None, moment: Moment | None = None) -> tuple[dict[str, Image.Image], dict]:
    """The pictures of a scene by the folder they belong in, and what's on the one of now."""
    rng = random.Random(seed * 100003 + i)
    scs = render.sceneries()
    # Neighbors share a scenery, because opening one takes longest.
    same = random.Random(seed * 7919 + i // CHUNK)
    sc, season = scs[0] if same.random() < 0.45 else same.choice(scs), same.randrange(3)
    th = th or rng.randint(2, 18)
    whole = whole or layout.generate(th, rng)
    village, ruins = (moment.standing, moment.ruins) if moment else attack.destroy(whole, rng)
    around = attack.add_banners(village + ruins, th, rng)
    around += attack.add_obstacles(whole + around, rng, rng.randrange(5, 60))
    # Fields of tombstones look a lot like small troops.
    for _ in range(rng.choice([0, 1, 1, 2, 3])):
        around += attack.add_tombstones(whole + around, rng, rng.randrange(8, 70))
    if rng.random() < 0.6:
        around += attack.add_decorations(whole + around, rng, rng.randrange(2, 60))
    # What came during the battle: tombstones of units that fell and traps that
    # went off. New things that aren't units.
    fresh = attack.add_tombstones(whole + around, rng, rng.choice([0, 3, 10, 30]))
    if rng.random() < 0.2:
        (around if rng.random() < 0.5 else fresh).extend(attack.add_traps(whole + around + fresh, rng, rng.randrange(3, 20)))
    rng.shuffle(fresh)
    scene = played(moment, whole, rng) if moment else made_up(whole, village, rng)

    w, h = rng.choice([(1280, 720), (1280, 720), (1280, 720), (1600, 720), (1520, 720)])
    # The game starts battles zoomed out as far as it goes, which depends on the screen.
    scale = rng.choices([rng.uniform(0.38, 0.48), rng.uniform(0.48, 0.75), rng.uniform(0.8, 1.2)], [0.75, 0.18, 0.07])[0]
    left, upper, right, lower = render.visible(sc.name)
    scale = max(scale, w / (right - left), h / (lower - upper))
    if scene.figures and scale > 0.55 or rng.random() < 0.15:
        # Close up, look at the units.
        f = rng.choice(scene.figures) if scene.figures else rng.choice(whole)
        middle = f.x + rng.gauss(0, 3), f.y + rng.gauss(0, 3)
    else:
        middle = 22 + rng.uniform(-3, 3), 22 + rng.uniform(-3, 3)
    cx, cy = render.to_canvas(*middle, sc.top)
    cx = min(max(cx, left + w / 2 / scale), right - w / 2 / scale)
    cy = min(max(cy, upper + h / 2 / scale), lower - h / 2 / scale)

    camera = Camera(sc, season, (cx, cy), scale, (w, h), rng.uniform(0.85, 1.0), rng.random() < 0.3, rng.uniform(*LIGHT), rng.choice([0, rng.uniform(0, 95)]) if w / h > 1.9 else 0, th, rng.random())
    if moment:
        spells = moment.spells
    else:
        near = [(f.x, f.y) for f in scene.figures] or [(22, 22)]
        spells = [(rng.choice(list(SPELLS)), *(v + rng.gauss(0, 1.5) for v in rng.choice(near)), rng.uniform(2.5, 5.5)) for _ in range(rng.choice([0, 0, 0, 1, 1, 2, 4]))]
    images = {}
    images["images"], meta = shoot(camera, scene, village, ruins + rubble(whole, village) + around + fresh, spells, moment, rng)
    # The random numbers come after those of the picture above, so it doesn't depend on them.
    if rng.random() < 0.5:
        fresh = fresh[rng.randint(0, 3) :]
    if moment:
        then = moment.earlier
        images["earlier"], _ = shoot(camera, played(then, whole, rng), then.standing, then.ruins + rubble(whole, then.standing) + around + fresh, then.spells, then, rng, shaken(rng))
    else:
        # Now and then a building fell since.
        stood = village
        if ruins and rng.random() < 0.3:
            fell = rng.choice(ruins)
            stood, ruins = village + [p for p in whole if (p.x, p.y) == (fell.x, fell.y)], [r for r in ruins if r is not fell]
        images["earlier"], _ = shoot(camera, scene.earlier(stood), stood, ruins + rubble(whole, stood) + around + fresh, [s for s in spells if rng.random() < 0.85], None, rng, shaken(rng))
    images["before"], _ = shoot(camera, Scene(whole, whole, rng), whole, around, [], None, rng, shaken(rng), calm=True)
    return images, meta


@dataclass
class Camera:
    """What's the same on every picture of a battle."""

    scenery: render.Scenery
    season: int
    # On the scenery's background, in its pixels.
    middle: tuple[float, float]
    scale: float
    size: tuple[int, int]
    patches: float
    winter: bool
    light: float
    notch: float
    th: int
    seed: float

    @property
    def builder(self) -> bool:
        return self.scenery.grass is None


def rubble(whole: list[layout.Placed], standing: list[layout.Placed]) -> list[layout.Placed]:
    """What's left of the walls that broke."""
    left = {(p.x, p.y) for p in standing}
    levels = {(k, v.level): v.ruin for k in ("Wall", "BB Wall") for v in building_types()[k].levels}
    return [layout.Placed("ruin", 1, p.x, p.y, 1, levels[p.type, p.level], "") for p in whole if render.is_wall(p.type) and (p.x, p.y) not in left]


def shaken(rng) -> tuple[float, float]:
    """The game shakes the screen a little when something falls, in screen pixels."""
    return (rng.gauss(0, 1), rng.gauss(0, 1)) if rng.random() < 0.5 else (0, 0)


def flames(world: Image.Image, x: float, y: float, rng, radius: float) -> None:
    """The burning ground of a Lava Launcher: many small flames."""
    d, r = ImageDraw.Draw(world, "RGBA"), radius * TILE
    for _ in range(round(28 * radius**2)):
        a, far, s = rng.uniform(0, 2 * math.pi), r * rng.random() ** 0.6, rng.uniform(2, 6)
        cx, cy = x + far * math.cos(a), y + far * math.sin(a) * 0.75
        d.ellipse((cx - s, cy - s * 0.8, cx + s, cy + s * 0.8), fill=(*rng.choice([(255, 150, 30), (255, 200, 60), (225, 90, 20), (130, 60, 25)]), rng.randint(140, 255)))


def snow(img: Image.Image, rng) -> None:
    """Flakes that fall over the Builder Base in winter."""
    d = ImageDraw.Draw(img, "RGBA")
    for _ in range(rng.randint(20, 120)):
        x, y, s = rng.uniform(0, img.width), rng.uniform(0, img.height), rng.choice([0.6, 1, 1, 1.6, 2.5])
        d.ellipse((x - s, y - s, x + s, y + s), fill=(255, 255, 255, rng.randint(60, 200)))


def ghost(world: Image.Image, x: float, y: float, name: str, rng) -> None:
    """Who falls in the Builder Base rises as a white figure for a moment."""
    clip = rng.choice(rng.choice(units.units()[name].looks).get("idle") or [None])
    if clip:
        im, ox, oy = units.picture(clip.sprites[-1], 0, clip, False)
        im = tinted(im, (235, 240, 245), rng.uniform(0.75, 0.95))
        im.putalpha(im.getchannel("A").point(lambda v, much=rng.uniform(0.4, 0.95): round(v * much)))
        render.blit(world, im, round(x - ox), round(y - oy - rng.uniform(0, 0.8) * TILE))


def shoot(camera: Camera, scene: Scene, village, around, spells, moment: Moment | None, rng, shake=(0, 0), calm: bool = False) -> tuple[Image.Image, dict]:
    """A picture of a scene, and which units are on it. `calm` is before the battle."""
    sc, scale, (w, h) = camera.scenery, camera.scale, camera.size
    cx, cy = (v + s / scale for v, s in zip(camera.middle, shake))
    # Only what the screen shows is drawn, and a bit around it.
    size = render.background(sc, camera.season).size
    area = [max(0, int(cx - w / 2 / scale) - EDGE) // STEP * STEP, max(0, int(cy - h / 2 / scale) - EDGE) // STEP * STEP]
    area += [min(size[0], int(cx + w / 2 / scale) + EDGE), min(size[1], int(cy + h / 2 / scale) + EDGE)]
    top, size = (sc.top[0] - area[0], sc.top[1] - area[1]), (area[2] - area[0], area[3] - area[1])
    cx, cy = cx - area[0], cy - area[1]

    spots = [render.to_canvas(f.x, f.y, top) for f in scene.figures] or [render.to_canvas(22, 22, top)]
    near = lambda: tuple(v + rng.gauss(0, 60) for v in rng.choice(spots))
    front = np.zeros((size[1] // STEP + 1, size[0] // STEP + 1), np.uint16)
    own = [0] * len(scene.figures)
    number = {id(f): i for i, f in enumerate(scene.figures)}
    # What looks the same on every picture of this battle.
    fixed = lambda *what: random.Random(f"{camera.seed} {what}")
    line = fixed("line")

    def ground(world):
        # Until the first unit lands the game shows where none can, and sometimes later.
        if line.random() < (0.85 if calm else 0.2):
            zone = attack.zone_tiles(village)
            attack.draw_tint(world, zone, top, line.uniform(0.08, 0.16))
            attack.draw_line(world, zone, top, line.uniform(1.6, 2.6) / scale)
        for name, x, y, radius in spells:
            if name.startswith("Lava"):
                flames(world, *render.to_canvas(x, y, top), rng, radius)
                continue
            spell(world, *render.to_canvas(x, y, top), fixed("spell", name, x, y), SPELLS.get(name.split()[0].lower()), radius)

    def dice(p):
        # Some defenses turn and shoot, so they look different each time.
        busy = fixed("busy", p.x, p.y).random() < 0.4 and not calm
        return fixed(p.type, p.x, p.y, rng.random() if busy else 0)

    def drawn(p, im, x, y):
        alpha = np.asarray(im.getchannel("A"))
        # Faint figures count like solid ones, but shadows don't.
        a = alpha[-y % STEP :: STEP, -x % STEP :: STEP] > units.SOLID / 255 * alpha.max()
        x0, y0 = -(-x // STEP), -(-y // STEP)
        cut = front[max(0, y0) : y0 + a.shape[0], max(0, x0) : x0 + a.shape[1]]
        a = a[max(0, -y0) :, max(0, -x0) :][: cut.shape[0], : cut.shape[1]]
        n = number.get(id(p))
        cut[a] = 0 if n is None else n + 1
        if n is not None:
            own[n] = int(a.sum())

    world, labels = render.draw(village + around + scene.figures, rng, sc, camera.season, camera.patches, ground, winter=camera.winter, drawn=drawn, area=tuple(area), dice=dice)
    clear = thumb(world)
    if not calm:
        for _ in range(rng.choice([0, 0, 1, 2, 4]) if camera.builder and scene.figures else 0):
            ghost(world, *near(), rng.choice([n for n in units.classes(True) if not units.units()[n].flying and n not in units.BUILDER_HEROES]), rng)
        for p in rng.sample(scene.standing, min(len(scene.standing), rng.choice([0, 0, 1, 2]))):
            target(world, p, top, rng)
        for kind, ax, ay, bx, by in moment.shots if moment else guessed(scene, rng):
            projectile(world, kind, render.to_canvas(ax, ay, top), render.to_canvas(bx, by, top), rng)
        if not moment and rng.random() < 0.15:
            # Some of a spell's light lies over the units.
            spell(world, *near(), rng)
        for _ in range(rng.choice([0, 0, 1, 2] if moment else [0, 1, 2, 4, 8, 14])):
            (fire if rng.random() < 0.6 else shot)(world, *near(), rng)
    for f, fact in zip(scene.figures, scene.facts):
        x, y = render.to_canvas(f.x, f.y, top)
        if fact["landing"]:
            # A ring spreads where a unit landed.
            r = rng.uniform(0.3, 0.9) * TILE
            ImageDraw.Draw(world, "RGBA").ellipse((x - r, y - r * 0.75, x + r, y + r * 0.75), outline=(255, 255, 255, rng.randint(60, 220)), width=3)
        bar(world, x, y + fact["top"], fact, random.Random(fact["who"]))

    # What lies under explosions and bars can't be seen.
    covered = np.abs(thumb(world) - clear).max(2) > 70
    front[: covered.shape[0], : covered.shape[1]][covered] = 0

    img = render.view(world, (cx, cy), scale, w, h).convert("RGB")
    ox, oy = cx - w / 2 / scale, cy - h / 2 / scale
    if moment:
        building_bars(img, labels, moment.hurt, top, (ox, oy), scale)
    elif not calm:
        attack.health_bars(img, labels, (ox, oy), scale, h, fixed("bars"))
    attack.clan_signs(img, labels, (ox, oy), scale, h, fixed("signs"))
    if camera.winter and camera.builder:
        snow(img, rng)
    if camera.builder:
        view = "builder", hud.random_builder(camera.th, fixed("numbers", calm), True)
    else:
        view = "battle", hud.random_battle(camera.th, fixed("numbers", calm))
    img, hidden = hud.draw(img, *view, camera.notch)
    img = attack.captured(img.point(lambda v: v * camera.light), rng)

    seen = np.bincount(front.ravel(), minlength=len(own) + 1)[1:]
    small = min(1.0, WIDEST / (TILE * scale))
    out = []
    for f, fact, n, all_of_it in zip(scene.figures, scene.facts, seen, own):
        gx, gy = render.to_canvas(f.x, f.y, top)
        x, y = (gx + fact["middle"][0] - ox) * scale, (gy + fact["middle"][1] - oy) * scale
        if not (0 <= x < w and 0 <= y < h) or hidden[int(y), int(x)]:
            continue
        out.append({"class": units.classes(camera.builder).index(fact["unit"]), "at": [round(x * small, 1), round(y * small, 1)],
                    "ground": [round((gx - ox) * scale * small, 1), round((gy - oy) * scale * small, 1)],
                    "mine": fact["mine"], "health": round(fact["health"], 2), "visible": round(float(n / max(1, all_of_it)), 2)})
    if small < 1:
        img = img.resize((round(w * small), round(h * small)), Image.BILINEAR, reducing_gap=2)
    return img, {"scenery": sc.name, "th": camera.th, "tile": round(TILE * scale * small, 2), "units": out}


def prepare(out: Path, builder: bool = False) -> None:
    """The folder of a dataset, with what each class is."""
    for d in (*QUALITY, "labels"):
        (out / d).mkdir(parents=True, exist_ok=True)
    (out / "classes.json").write_text(json.dumps([{"name": n, "lift": units.lifts()[n], "size": units.sizes()[n], "flying": units.units()[n].flying} for n in units.classes(builder)]))


def save(out: Path, i: int, images: dict[str, Image.Image], meta: dict) -> int:
    for folder, img in images.items():
        img.save(out / folder / f"{i:06d}.jpg", quality=QUALITY[folder])
    (out / "labels" / f"{i:06d}.json").write_text(json.dumps(meta))
    return len(meta["units"])


def work(args) -> int:
    i, seed, out = args
    return save(out, i, *sample(i, seed))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--n", type=int, default=100)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--start", type=int, default=0)
    ap.add_argument("--out", default=str(ROOT / "units/train"))
    ap.add_argument("--jobs", type=int, default=4)
    a = ap.parse_args()
    out = Path(a.out).expanduser()
    prepare(out)
    with Pool(a.jobs) as p:
        n = sum(p.imap_unordered(work, [(i, a.seed, out) for i in range(a.start, a.start + a.n)], chunksize=CHUNK))
    print(f"{a.n} scenes, {n} units, in {out}")


if __name__ == "__main__":
    main()
