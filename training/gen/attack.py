"""Training images of bases as seen while scouting and attacking, with labels.

Each image: a random village on a random scenery, trees and rocks around it,
the red line around the no-deploy zone, a random camera, the attack HUD and
hint text on top, and some of the effects of real capture (scouting haze,
blur, compression). Labels are building footprints: the screen box around
each footprint diamond, with the building type.

    python -m gen.attack --n 4000 --out data/dataset/attack
"""

import argparse
import functools
import io
import json
import math
import random
from multiprocessing import Pool
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

from . import hud, layout, models, render
from .assets import ASSETS, MAP, ROOT, _rows, building_types, characters, decorations, frame, frame_count, sprites, town_hall_counts, traps

LINE = (255, 40, 0)
LINE_ALPHA = 0.33


def classes() -> list[str]:
    """Building types in a fixed order: those a Town Hall can have, then the Builder Base's."""
    names = {n for counts in town_hall_counts().values() for n in counts} | {"Town Hall", "BB Builder Hall", "BB OTTOs Outpost"}
    return sorted((n for n in names if n in building_types()), key=lambda n: (n.startswith("BB "), n))


@functools.cache
def obstacles(builder: bool = False) -> list[tuple[str, int, str]]:
    out = []
    for r in _rows("obstacles"):
        e = r.get("ExportName", "")
        if r.get("Name") and e in sprites() and r.get("Width") and (r.get("VillageType") == "1") == builder:
            out.append((e, int(r["Width"]), r.get("ExportNameBase", "")))
    return out


def zone_tiles(village) -> set[tuple[int, int]]:
    """Tiles troops can't be placed on: every building's and wall's tiles and
    one tile around them."""
    z = set()
    for p in village:
        for x in range(p.x - 1, p.x + p.size + 1):
            for y in range(p.y - 1, p.y + p.size + 1):
                if 0 <= x < MAP and 0 <= y < MAP:
                    z.add((x, y))
    return z


def draw_line(world: Image.Image, zone: set, top, width: float) -> None:
    """The red line: tile edges between the zone and the rest, blended like the game's."""
    layer = Image.new("L", world.size, 0)
    d = ImageDraw.Draw(layer)
    edges = []
    for x, y in zone:
        if (x - 1, y) not in zone:
            edges.append(((x, y), (x, y + 1)))
        if (x + 1, y) not in zone:
            edges.append(((x + 1, y), (x + 1, y + 1)))
        if (x, y - 1) not in zone:
            edges.append(((x, y), (x + 1, y)))
        if (x, y + 1) not in zone:
            edges.append(((x, y + 1), (x + 1, y + 1)))
    w = max(1, round(width))
    for a, b in edges:
        d.line([render.to_canvas(*a, top), render.to_canvas(*b, top)], fill=255, width=w)
    alpha = layer.point(lambda v: int(v * LINE_ALPHA))
    world.alpha_composite(Image.merge("RGBA", (*Image.new("RGB", world.size, LINE).split(), alpha)))


# Real ground went from (171, 193, 78) outside the zone to (172, 172, 73) inside.
TINT = (180, 10, 35)


def draw_tint(world: Image.Image, zone: set, top, alpha: float) -> None:
    """The faint red the game lays over the whole no-deploy zone."""
    layer = Image.new("L", world.size, 0)
    d = ImageDraw.Draw(layer)
    for x, y in zone:
        d.polygon([render.to_canvas(*c, top) for c in ((x, y), (x + 1, y), (x + 1, y + 1), (x, y + 1))], fill=round(255 * alpha))
    world.alpha_composite(Image.merge("RGBA", (*Image.new("RGB", world.size, TINT).split(), layer)))


def add_camp_troops(world: Image.Image, village, top, rng) -> None:
    """Trained troops standing around the campfires at home."""
    chars = [c for c in characters() if "idle" in c]
    for p in village:
        if p.type != "Army Camp" or rng.random() < 0.4:
            continue
        kinds = rng.sample(chars, min(len(chars), rng.randint(1, 3)))
        for _ in range(rng.randint(5, 24)):
            name = rng.choice(kinds)
            a, r = rng.uniform(0, 2 * math.pi), rng.uniform(1.0, 1.9)
            x, y = render.to_canvas(p.x + 2 + r * math.cos(a), p.y + 2 + r * math.sin(a), top)
            ox, oy = sprites()[name].origin
            render.blit(world, frame(name, rng.randrange(frame_count(name))), int(x - ox), int(y - oy))


def add_obstacles(village, rng, n, builder=False, edge=0):
    used = set()
    for p in village:
        used |= {(x, y) for x in range(p.x, p.x + p.size) for y in range(p.y, p.y + p.size)}
    obs = obstacles(builder)
    out = []
    for _ in range(n * 8):
        if len(out) >= n:
            break
        name, s, base = rng.choice(obs)
        x, y = rng.randrange(edge, MAP - edge - s + 1), rng.randrange(edge, MAP - edge - s + 1)
        cells = {(xx, yy) for xx in range(x, x + s) for yy in range(y, y + s)}
        if cells & used:
            continue
        used |= cells
        out.append(layout.Placed("obstacle", 1, x, y, s, name, base))
    return out


def add_tombstones(village, rng, n):
    """A field of tombstones from earlier battles, clustered in one area."""
    used = set()
    for p in village:
        used |= {(x, y) for x in range(p.x, p.x + p.size) for y in range(p.y, p.y + p.size)}
    cx, cy = rng.uniform(8, 36), rng.uniform(8, 36)
    out = []
    for _ in range(n * 4):
        if len(out) >= n:
            break
        x, y = int(rng.gauss(cx, 5)), int(rng.gauss(cy, 5))
        if not (0 <= x < MAP and 0 <= y < MAP) or (x, y) in used:
            continue
        used.add((x, y))
        out.append(layout.Placed("obstacle", 1, x, y, 1, rng.choice(["tombstone"] * 6 + ["tombstone_dark", "tombstone_hero", "tombstone_xmas"]), ""))
    return out


def add_traps(village, rng, n, builder=False):
    """Armed traps in groups between the buildings. They aren't labeled."""
    used = {(x, y) for p in village for x in range(p.x, p.x + p.size) for y in range(p.y, p.y + p.size)}
    out = []
    for _ in range(n):
        name, s = rng.choice(traps(builder))
        x, y = rng.randrange(4, MAP - 5), rng.randrange(4, MAP - 5)
        dx, dy = rng.choice([(1, 0), (0, 1)])
        for _ in range(rng.choice([1, 1, 2, 3, 5])):
            cells = {(xx, yy) for xx in range(x, x + s) for yy in range(y, y + s)}
            if not cells & used and x + s <= MAP and y + s <= MAP:
                used |= cells
                out.append(layout.Placed("trap", 1, x, y, s, name, ""))
            x, y = x + dx * s, y + dy * s
    return out


def add_decorations(village, rng, n):
    decos = decorations()
    used = set()
    for p in village:
        used |= {(x, y) for x in range(p.x, p.x + p.size) for y in range(p.y, p.y + p.size)}
    out = []
    for _ in range(n * 6):
        if len(out) >= n or not decos:
            break
        s = rng.choice([1, 1, 2])
        x, y = rng.randrange(0, MAP - s), rng.randrange(0, MAP - s)
        cells = {(xx, yy) for xx in range(x, x + s) for yy in range(y, y + s)}
        if cells & used:
            continue
        used |= cells
        out.append(layout.Placed("obstacle", 1, x, y, s, rng.choice(decos), ""))
    return out


HEROES = {"BK_rally_point": "Barbarian King", "AQ_rally_point": "Archer Queen", "MH_rally_point": "Minion Prince",
          "GW_rally_point": "Grand Warden", "RC_rally_point": "Royal Champion", "DD_rally_point": "Dragon Duke"}
BANNERS = {"BK_rally_point": 7, "AQ_rally_point": 8, "MH_rally_point": 9, "GW_rally_point": 11, "RC_rally_point": 13, "DD_rally_point": 15}


def add_banners(village, th, rng):
    """The heroes' banners. They aren't buildings, but look a bit like some."""
    used = {(x, y) for p in village for x in range(p.x, p.x + p.size) for y in range(p.y, p.y + p.size)}
    out = []
    for name, first in BANNERS.items():
        if th < first or name not in sprites() or rng.random() < 0.15:
            continue
        for _ in range(60):
            x, y = int(rng.gauss(21, 7)), int(rng.gauss(21, 7))
            cells = {(xx, yy) for xx in (x, x + 1) for yy in (y, y + 1)}
            if not cells & used and 0 <= x < MAP - 1 and 0 <= y < MAP - 1:
                used |= cells
                out.append(layout.Placed("banner", 1, x, y, 2, name, name + "_base"))
                break
    return out


@functools.cache
def hero_sprites() -> dict[str, dict[str, dict[str, list[str]]]]:
    """The heroes' sprites by hero, skin and pose, the default skin first."""
    who = {f.name: f.character for f in models.figures()}
    out: dict[str, dict[str, dict[str, list[str]]]] = {}
    for k in sprites():
        if k.startswith("model:hero:"):
            skin, pose = k.split(":")[2:4]
            out.setdefault(who[skin], {}).setdefault(skin, {}).setdefault(pose, []).append(k)
    return out


def add_heroes(banners, rng, asleep: float):
    """Heroes around their banners. Those being upgraded sleep right there."""
    out = []
    for b in banners:
        skins = hero_sprites().get(HEROES.get(b.export, ""), {})
        if b.type != "banner" or not skins or rng.random() < 0.25:
            continue
        poses = skins[next(iter(skins)) if rng.random() < 0.4 else rng.choice(list(skins))]
        sleeps = rng.random() < asleep
        kinds = [p for p in poses if ("sleep" in p) == sleeps and (p != "attack1" or rng.random() < 0.3)]
        if not kinds:
            continue
        a, r = rng.uniform(0, 2 * math.pi), rng.uniform(0.6, 1.2) if sleeps else rng.uniform(0.7, 3.2)
        x, y = b.x + 1 + r * math.cos(a), b.y + 1 + r * math.sin(a)
        out.append(layout.Placed("hero", rng.randint(1, 105), min(max(x, 0), MAP), min(max(y, 0), MAP), 0, rng.choice(poses[rng.choice(kinds)]), ""))
    return out


def hero_signs(img: Image.Image, labels, view, origin, scale, h, rng) -> None:
    """The level over each hero, with a health bar on other people's bases.
    Sleeping ones have a Z, and at home the time left."""
    d = ImageDraw.Draw(img, "RGBA")
    k = ui_scale(scale, h)
    font = ImageFont.truetype(str(hud.FONTS["magic"]), max(6, 11 * k))
    for lb in labels:
        if lb.type != "hero":
            continue
        x, y = ((lb.box[0] + lb.box[2]) / 2 - origin[0]) * scale, (lb.box[1] - origin[1]) * scale - 9 * k
        if "sleep" in lb.sprite:
            z = frame(rng.choice(["sleep_zzz", "sleep_zzz_2", "sleep_zzz_3"]), 20)
            z = z.resize((max(3, round(16 * k)), max(3, round(16 * k * z.height / z.width))), Image.LANCZOS)
            img.paste(z, (int(x - 14 * k), int(y)), z)
            if view == "home" and rng.random() < 0.8:
                bar = overlay("building_progress_bar")
                bar = bar.resize((max(4, round(62 * k)), max(3, round(62 * k * bar.height / bar.width))), Image.LANCZOS)
                img.paste(bar, (int(x - bar.width / 2), int(y - bar.height)), bar)
            continue
        if rng.random() < 0.1:
            continue
        w = d.textlength(str(lb.level), font=font) / 2 + 3 * k
        if view != "home":
            full = 1 if view == "scout" else rng.uniform(0.2, 1)
            d.rectangle((x + w, y - 3 * k, x + w + 40 * k, y + 3 * k), fill=(35, 25, 45, 210))
            d.rectangle((x + w, y - 2 * k, x + w + 40 * k * full, y + 2 * k), fill=(140, 60, 200, 255))
        d.rounded_rectangle((x - w, y - 7 * k, x + w, y + 7 * k), 3 * k, fill=(40, 35, 45, 235))
        d.text((x, y), str(lb.level), font=font, anchor="mm", fill=(255, 255, 255), stroke_width=1, stroke_fill=(20, 20, 20))


def destroy(village, rng):
    """A battle eats into the base from one side: (what stands, ruins)."""
    a = rng.uniform(0, 2 * math.pi)
    side = lambda p: (p.x + p.size / 2) * math.cos(a) + (p.y + p.size / 2) * math.sin(a) + rng.gauss(0, 3)
    order = sorted(village, key=side)
    gone = set(map(id, order[: int(len(order) * rng.choice([0, 0.1, 0.25, 0.5, 0.8]) * rng.random())]))
    types = building_types()
    left, ruins = [], []
    for p in village:
        if id(p) not in gone:
            left.append(p)
        elif not render.is_wall(p.type):
            level = next((v for v in types[p.type].levels if v.level == p.level), types[p.type].levels[0])
            # The ground patch stays, even where nothing else does.
            ruins.append(layout.Placed("ruin", 1, p.x, p.y, p.size, level.ruin, ""))
    return left, ruins


def health_bars(img: Image.Image, labels, origin, scale, h, rng) -> None:
    """Bars over damaged buildings, smoke where they're being hit."""
    d = ImageDraw.Draw(img, "RGBA")
    k = h / 720
    for lb in labels:
        if render.is_wall(lb.type) or lb.type not in building_types() or rng.random() < 0.8:
            continue
        x = ((lb.box[0] + lb.box[2]) / 2 - origin[0]) * scale
        y = (lb.box[1] - origin[1]) * scale - rng.uniform(0, 4) * k
        w = rng.uniform(11, 14) * k
        d.rectangle((x - w, y - 2 * k, x + w, y + 2 * k), fill=(35, 25, 45, 255))
        d.rectangle((x - w + 1, y - 2 * k + 1, x - w + 1 + (2 * w - 2) * rng.random(), y + 2 * k - 1), fill=(150, 40, 215, 255))
        if rng.random() < 0.4:
            size = (lb.box[2] - lb.box[0]) * scale
            for _ in range(rng.randint(2, 6)):
                r = size * rng.uniform(0.08, 0.25)
                sx, sy = x + rng.gauss(0, size * 0.2), y + size * rng.uniform(0.2, 0.8)
                shade = rng.choice([30, 60, 200, 235])
                d.ellipse((sx - r, sy - r * 0.8, sx + r, sy + r * 0.8), fill=(shade, shade, int(shade * 0.9), rng.randint(40, 150)))


def add_characters(world: Image.Image, village, top, rng, n, builder=False):
    """Troops, heroes and builders standing or walking around."""
    chars = characters(builder)
    for _ in range(n):
        name = rng.choice(chars)
        f = frame(name, rng.randrange(frame_count(name)))
        if rng.random() < 0.5:
            f = f.transpose(Image.FLIP_LEFT_RIGHT)
        if rng.random() < 0.6 and village:
            p = rng.choice(village)
            tx, ty = p.x + rng.uniform(-1.5, p.size + 1.5), p.y + rng.uniform(-1.5, p.size + 1.5)
        else:
            tx, ty = rng.uniform(0, MAP), rng.uniform(0, MAP)
        x, y = render.to_canvas(tx, ty, top)
        ox, oy = sprites()[name].origin
        render.blit(world, f, int(x - ox), int(y - oy))


OVERLAYS = ASSETS / "overlays"
BUBBLES = {"Gold Mine": "gold", "Elixir Collector": "elixir", "Dark Elixir Drill": "dark_elixir",
           "BB Gold Mine": "gold2", "BB Elixir Collector": "elixir2", "BB Gem Mine": "gem"}
DEFENSE_CLASSES = {"Defense"}


def overlay(name: str) -> Image.Image:
    """An overlay sprite by export name (png or webp), first frame."""
    path = next(OVERLAYS.glob(name + ".*"))
    return Image.open(path).convert("RGBA")


# What the game asks for over idle buildings.
PROMPTS = {"Barracks": "Train", "Clan Castle": "Request", "Army Camp": "Train", "Laboratory": "Research", "Town Hall": "Upgrade", "Blacksmith": "Upgrade"}


@functools.cache
def prompt(text: str) -> Image.Image:
    """A dark see-through label with a dashed border."""
    im = Image.new("RGBA", (146, 48), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    d.rounded_rectangle((2, 2, 143, 45), radius=9, fill=(0, 0, 0, 45))
    for x in range(8, 136, 12):
        d.line((x, 3, x + 7, 3), fill=(0, 0, 0, 255), width=3)
        d.line((x, 44, x + 7, 44), fill=(0, 0, 0, 255), width=3)
    for y in range(8, 38, 12):
        d.line((3, y, 3, y + 7), fill=(0, 0, 0, 255), width=3)
        d.line((142, y, 142, y + 7), fill=(0, 0, 0, 255), width=3)
    d.text((73, 23), text, font=ImageFont.truetype(str(hud.FONTS["plain"]), 26), anchor="mm", fill="white", stroke_width=2, stroke_fill="black")
    return im


def ui_scale(scale, h):
    """UI over buildings shrinks less than the village when zooming out:
    measured on Redroid, a collect bubble is 35 px wide at 720 px and zoom 1.12."""
    return (h / 720) * (scale / (1.12 * h / 720)) ** 0.65


def overlays(img: Image.Image, labels, placed, origin, scale, h, rng) -> None:
    """What the game draws over buildings at home: collect bubbles on full
    collectors, Zzz over idle defenses and builders, progress bars over
    upgrading buildings, now and then a "!" notification."""
    sx0, sy0 = origin
    k = ui_scale(scale, h)
    types = building_types()

    def put(sprite: Image.Image, lb, width, lift=0.2):
        f = width * k / sprite.width
        sp = sprite.resize((max(4, round(sprite.width * f)), max(4, round(sprite.height * f))), Image.LANCZOS)
        x0, y0, x1, y1 = lb.box
        cx, top = ((x0 + x1) / 2 - sx0) * scale, (y0 - sy0) * scale + (y1 - y0) * scale * lift
        img.paste(sp, (int(cx - sp.width / 2), int(top - sp.height)), sp)

    for lb in labels:
        kind = BUBBLES.get(lb.type)
        if kind and rng.random() < 0.45:
            full = "_full" if rng.random() < 0.25 else ""
            put(overlay(f"building_resources_{kind}{full}"), lb, 35)
            continue
        t = types.get(lb.type)
        if "upgrade" in lb.sprite and rng.random() < 0.8:
            put(overlay("building_progress_bar"), lb, 70, 0.05)
        elif t and (t.cls == "Defense" or lb.type == "Builders Hut") and rng.random() < 0.35:
            z = frame(rng.choice(["sleep_zzz", "sleep_zzz_2", "sleep_zzz_3"]), 20)
            put(z, lb, 22, 0.3)
        elif lb.type in PROMPTS and rng.random() < 0.25:
            put(prompt(PROMPTS[lb.type]), lb, 73, 0.1)
        elif rng.random() < 0.01:
            put(overlay(rng.choice(["building_generic_notification", "building_upgrade_available"])), lb, 32)


def clan_signs(img: Image.Image, labels, origin, scale, h, rng) -> None:
    """The clan's badge and name over its castle."""
    d = ImageDraw.Draw(img)
    for lb in labels:
        if lb.type != "Clan Castle" or lb.level == 0 or rng.random() < 0.35:
            continue
        k = ui_scale(scale, h)
        cx = ((lb.box[0] + lb.box[2]) / 2 - origin[0]) * scale
        cy = (lb.box[1] * 0.6 + lb.box[3] * 0.4 - origin[1]) * scale
        badge = frame("hud/leagues:icon_2025_league_small_" + rng.choice(hud.LEAGUES), 0)
        f = 34 * k / badge.height
        badge = badge.resize((max(2, round(badge.width * f)), max(2, round(badge.height * f))), Image.LANCZOS)
        if rng.random() < 0.8:
            img.paste(badge, (int(cx - badge.width / 2), int(cy - badge.height / 2)), badge)
        font = ImageFont.truetype(str(hud.FONTS["magic"]), max(7, 11 * k))
        words = hud._name(rng) + (" " + hud._name(rng) if rng.random() < 0.5 else "")
        d.text((cx, cy + 20 * k), words, font=font, anchor="mm", fill=(255, 250, 215), stroke_width=1, stroke_fill=(20, 20, 20))


def boost_glow(world: Image.Image, village, top, rng) -> None:
    """Green light circling boosted buildings."""
    boosted = [p for p in village if p.type in ("Gold Mine", "Elixir Collector", "Dark Elixir Drill", "Barracks", "Laboratory")]
    layer = Image.new("RGBA", world.size, (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    for p in boosted:
        x, y = render.to_canvas(p.x + p.size / 2, p.y + p.size / 2, top)
        for _ in range(rng.randint(1, 3)):
            r, a = p.size * render.TILE * rng.uniform(0.42, 0.6), rng.uniform(0, 360)
            d.arc((x - r, y - r * 0.75, x + r, y + r * 0.75), a, a + rng.uniform(40, 160), fill=(190, 255, 60, rng.randint(90, 190)), width=rng.randint(3, 8))
    box = layer.getbbox()
    if box:
        part = layer.crop(box).filter(ImageFilter.GaussianBlur(2))
        world.alpha_composite(part, box[:2])


def haze(img: Image.Image, rng) -> Image.Image:
    """The white veil of the scouting clouds, partly cleared."""
    a = rng.uniform(0.15, 0.6)
    white = Image.new("RGB", img.size, (245, 245, 245))
    return Image.blend(img, white, a)


def sample(i: int, seed: int, high: bool = False) -> tuple[Image.Image, dict]:
    rng = random.Random(seed * 100003 + i)
    # A battle shows the scouted base with troops out, without the red zone.
    view = rng.choices(["scout", "battle", "home"], [0.45, 0.2, 0.35])[0]
    base = view != "home"
    scs = render.sceneries()
    # Most players keep the default scenery.
    sc = scs[0] if rng.random() < 0.35 else rng.choice(scs)
    # Low Town Halls get extra weight: their small buildings are the hardest.
    th = rng.randint(1, 6) if rng.random() < 0.4 else rng.randint(1, 19)
    if high:
        # The rarest buildings only exist at the top.
        th = rng.choice([11, 12, 13, 14, 15, 16, 16, 17, 17, 17, 18, 18, 18, 19, 19, 19, 19])
    village = layout.generate(th, rng)
    zone = zone_tiles(village)
    ruins = []
    if view == "battle":
        village, ruins = destroy(village, rng)
    obs = ruins + add_banners(village + ruins, th, rng)
    obs += add_obstacles(village + obs, rng, rng.randrange(10, 45))
    if rng.random() < 0.4:
        obs += add_tombstones(village + obs, rng, rng.randrange(8, 45))
    if rng.random() < (0.5 if view == "home" else 0.15):
        obs += add_traps(village + obs, rng, rng.randrange(3, 30))
    if rng.random() < 0.6:
        obs += add_decorations(village + obs, rng, rng.randrange(2, 25))
    obs += add_heroes(obs, rng, {"home": 0.3, "scout": 0.15, "battle": 0.1}[view])
    w, h = rng.choice([(1280, 720), (1280, 720), (1600, 720), (1520, 720)])
    # Scouting shows the base zoomed out; at home the player zooms anywhere.
    scale = (rng.uniform(0.38, 0.72) if base else rng.uniform(0.32, 1.4)) * h / 720
    # The game never shows past the scenery's edge.
    left, upper, right, lower = render.visible(sc.name)
    scale = max(scale, w / (right - left), h / (lower - upper))
    line_width, tint = rng.uniform(1.6, 2.6) / scale, rng.uniform(0.05, 0.16)

    def ground(img):
        if view == "scout":
            draw_tint(img, zone, sc.top, tint)
            draw_line(img, zone, sc.top, line_width)

    patch = rng.uniform(0.85, 1.0)  # real frames match full strength
    world, labels = render.draw(village + obs, rng, sc, rng.randrange(3), patch, ground, winter=rng.random() < 0.3)
    if rng.random() < 0.15:
        boost_glow(world, village, sc.top, rng)
    if view == "home":
        add_camp_troops(world, village, sc.top, rng)
    add_characters(world, village, sc.top, rng, {"home": rng.randrange(0, 12), "scout": rng.randrange(0, 4), "battle": rng.randrange(4, 25)}[view])
    spread = 7 if base else 14
    cx, cy = render.to_canvas(22 + rng.uniform(-spread, spread), 22 + rng.uniform(-spread, spread), sc.top)
    cx = min(max(cx, left + w / 2 / scale), right - w / 2 / scale)
    cy = min(max(cy, upper + h / 2 / scale), lower - h / 2 / scale)
    img = render.view(world, (cx, cy), scale, w, h).convert("RGB")
    if view == "home":
        overlays(img, labels, village, (cx - w / 2 / scale, cy - h / 2 / scale), scale, h, rng)
    if view == "battle":
        health_bars(img, labels, (cx - w / 2 / scale, cy - h / 2 / scale), scale, h, rng)
    hero_signs(img, labels, view, (cx - w / 2 / scale, cy - h / 2 / scale), scale, h, rng)
    clan_signs(img, labels, (cx - w / 2 / scale, cy - h / 2 / scale), scale, h, rng)
    if view == "scout" and rng.random() < 0.15:
        img = haze(img, rng)
    # Wide phone screens keep the HUD away from the notch.
    inset = rng.choice([0, rng.uniform(0, 95)]) if w / h > 1.9 else 0
    img, hidden = hud.draw(img, view, getattr(hud, "random_" + view)(th, rng), inset)
    sx0, sy0 = cx - w / 2 / scale, cy - h / 2 / scale
    out = visible_labels(labels, (sx0, sy0), scale, (w, h), hidden, base)
    meta = {"view": view, "scenery": sc.name, "th": th, "size": [w, h], "scale": scale, "tile": render.TILE * scale, "labels": out}
    return captured(img, rng), meta, masks(village, zone, sc.top, (sx0, sy0), scale, (w, h))


def captured(img: Image.Image, rng) -> Image.Image:
    """What a capture does to the picture: some blur and compression."""
    if rng.random() < 0.3:
        img = img.filter(ImageFilter.GaussianBlur(rng.uniform(0.3, 0.9)))
    buf = io.BytesIO()
    img.save(buf, "JPEG", quality=rng.randrange(60, 95))
    return Image.open(buf).convert("RGB")


def visible_labels(labels, origin, scale, size, hidden, base: bool) -> list[dict]:
    """Footprint boxes on screen, for buildings mostly in view."""
    names = classes()
    (sx0, sy0), (w, h) = origin, size
    out = []
    for lb in labels:
        if lb.type not in names:
            continue
        pts = [((x - sx0) * scale, (y - sy0) * scale) for x, y in lb.footprint]
        x0, x1 = min(p[0] for p in pts), max(p[0] for p in pts)
        y0, y1 = min(p[1] for p in pts), max(p[1] for p in pts)
        cx0, cx1, cy0, cy1 = max(0, x0), min(w, x1), max(0, y0), min(h * (0.8 if base else 1.0), y1)
        if cx1 <= cx0 or cy1 <= cy0 or (cx1 - cx0) * (cy1 - cy0) < 0.4 * (x1 - x0) * (y1 - y0):
            continue
        # Nobody can see what's under a button.
        if hidden[int(cy0) : int(cy1) + 1, int(cx0) : int(cx1) + 1].mean() > 0.55:
            continue
        out.append({"type": lb.type, "level": lb.level, "class": names.index(lb.type), "box": [round(v, 1) for v in (x0, y0, x1, y1)],
                    "footprint": [[round(a, 1), round(b, 1)] for a, b in pts]})
    return out


def sample_builder(i: int, seed: int) -> tuple[Image.Image, dict, Image.Image]:
    """One of the villages of a Builder Base: before and in a battle, or the player's own."""
    rng = random.Random(seed * 100003 + i)
    view = rng.choices(["scout", "battle", "home"], [0.35, 0.45, 0.2])[0]
    base = view != "home"
    stage = rng.choice([1, 2])
    scs = render.builder_sceneries()
    own = next(s for s in scs if s.name == ("BB_Stage2" if stage == 2 else "BBDefault"))
    sc = own if rng.random() < 0.6 else rng.choice(scs)
    # Most opponents are far along.
    hall = rng.randint(6 if stage == 2 else 1, 10) if rng.random() < 0.5 else rng.randint(8, 10)
    village = layout.generate_builder(hall, stage, rng)
    zone = zone_tiles(village)
    ruins = []
    if view == "battle":
        village, ruins = destroy(village, rng)
    obs = ruins + add_obstacles(village + ruins, rng, rng.randrange(0, 25), builder=True, edge=2)
    if rng.random() < 0.3:
        obs += add_tombstones(village + obs, rng, rng.randrange(3, 20))
    if rng.random() < (0.8 if view == "home" else 0.2):
        obs += add_traps(village + obs, rng, rng.randrange(2, 12), builder=True)
    if rng.random() < 0.4:
        obs += add_decorations(village + obs, rng, rng.randrange(2, 12))
    w, h = rng.choice([(1280, 720), (1280, 720), (1600, 720), (1520, 720)])
    # In battle the game shows it at 0.64.
    scale = (rng.uniform(0.55, 0.8) if base else rng.uniform(0.45, 1.2)) * h / 720
    left, upper, right, lower = render.visible(sc.name)
    scale = max(scale, w / (right - left), h / (lower - upper))
    line_width = rng.uniform(1.6, 2.6) / scale

    def ground(img):
        if view == "scout":
            draw_line(img, zone, sc.top, line_width)

    world, labels = render.draw(village + obs, rng, sc, rng.randrange(3), rng.uniform(0.85, 1.0), ground)
    add_characters(world, village, sc.top, rng, {"home": rng.randrange(0, 12), "scout": rng.randrange(0, 4), "battle": rng.randrange(4, 25)}[view], builder=True)
    cx, cy = render.to_canvas(22 + rng.uniform(-4, 4), 22 + rng.uniform(-4, 4), sc.top)
    cx = min(max(cx, left + w / 2 / scale), right - w / 2 / scale)
    cy = min(max(cy, upper + h / 2 / scale), lower - h / 2 / scale)
    origin = (cx - w / 2 / scale, cy - h / 2 / scale)
    img = render.view(world, (cx, cy), scale, w, h).convert("RGB")
    if view == "home":
        overlays(img, labels, village, origin, scale, h, rng)
    if view == "battle":
        health_bars(img, labels, origin, scale, h, rng)
    inset = rng.choice([0, rng.uniform(0, 95)]) if w / h > 1.9 else 0
    content = hud.random_home(hall, rng) if view == "home" else hud.random_builder(hall, rng, view == "battle")
    img, hidden = hud.draw(img, "home" if view == "home" else "builder", content, inset)
    out = visible_labels(labels, origin, scale, (w, h), hidden, base)
    meta = {"view": "builder_" + view, "scenery": sc.name, "th": hall, "size": [w, h], "scale": scale, "tile": render.TILE * scale, "labels": out}
    return captured(img, rng), meta, masks(village, zone, sc.top, origin, scale, (w, h))


def masks(village, zone, top, origin, scale, size) -> Image.Image:
    """Per pixel: red = no-deploy zone, green = building or wall footprint."""
    w, h = size

    def diamond(x, y, s):
        pts = [render.to_canvas(x, y, top), render.to_canvas(x + s, y, top), render.to_canvas(x + s, y + s, top), render.to_canvas(x, y + s, top)]
        return [((px - origin[0]) * scale, (py - origin[1]) * scale) for px, py in pts]

    z = Image.new("L", (w, h), 0)
    dz = ImageDraw.Draw(z)
    for x, y in zone:
        dz.polygon(diamond(x, y, 1), fill=255)
    f = Image.new("L", (w, h), 0)
    df = ImageDraw.Draw(f)
    for p in village:
        df.polygon(diamond(p.x, p.y, p.size), fill=255)
    return Image.merge("RGB", (z, f, Image.new("L", (w, h), 0)))


def work(args):
    i, seed, out, kind = args
    img, meta, m = sample_builder(i, seed) if kind == "builder" else sample(i, seed, kind == "high")
    img.save(out / "images" / f"{i:06d}.jpg", quality=95)
    m.save(out / "masks" / f"{i:06d}.png")
    (out / "labels" / f"{i:06d}.json").write_text(json.dumps(meta))
    return len(meta["labels"])


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--n", type=int, default=100)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--start", type=int, default=0)
    ap.add_argument("--out", default=str(ROOT / "dataset/attack"))
    ap.add_argument("--kind", default="all", choices=["all", "high", "builder"], help="any Town Hall, 11 and up, or Builder Bases")
    ap.add_argument("--jobs", type=int, default=10)
    a = ap.parse_args()
    out = Path(a.out).expanduser()
    (out / "images").mkdir(parents=True, exist_ok=True)
    (out / "labels").mkdir(parents=True, exist_ok=True)
    (out / "masks").mkdir(parents=True, exist_ok=True)
    (out / "classes.json").write_text(json.dumps(classes()))
    with Pool(a.jobs) as p:
        n = sum(p.imap_unordered(work, [(i, a.seed, out, a.kind) for i in range(a.start, a.start + a.n)], chunksize=4))
    print(f"{a.n} images, {n} labels, in {out}")


if __name__ == "__main__":
    main()
