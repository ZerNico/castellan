"""The game's screen elements around the village, built from its own sprites.

The game lays its screen out 640 units high. Elements keep their distance to
the nearest screen edge, plus a margin on phones with a notch. Sprites carry
the game's text fields, so text goes where the game writes it. `random_home`,
`random_scout` and `random_battle` make up what the screen says, `draw` shows it.
"""

import functools
import math
import random

import numpy as np
from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageFont

from .assets import ASSETS, frame, sprites

FONTS = {"magic": ASSETS / "font/Supercell-Magic.ttf", "plain": ASSETS / "font/CCBackBeat-Light.ttf"}
# What the game calls them.
FONT = {"Supercell-Magic": "magic", "CCBackBeat Light": "plain"}
HEIGHT = 640
# Text is drawn this many times larger, then shrunk to keep fractions of pixels.
FINE = 4
# Units an outline is wide, and how far it reaches down as a shadow.
OUTLINE, SHADOW = 0.9, 1.9
# Baseline below the top of a line, and lines apart, in font sizes.
BASE = {"magic": 0.81, "plain": 0.8}
LINE = 1.19
# Fields that center their text without being marked for it.
MIDDLE = {"Text"}
ATLAS = 34
# The game draws buttons and bars this much brighter than their sprites.
LIGHT = 13

EMPTY = Image.new("RGBA", (1, 1))
LEAGUES = ["skeleton", "barb", "archer", "wizard", "valkyrie", "witch", "golem", "pekka", "titan", "dragon1", "dragon2", "dragon3"]
SYLLABLES = "ka lo mi ra ben to shi zu max der von el an ni ko ro sa ti fu gor lex dra wo pi que stan ly".split()
EVENTS = ["event_hub", "news", "reengagement", "magic_items", "storage"]
BUTTON = "home:hud_button_"
BARS = "hud_resource_bars_bm"


@functools.lru_cache(maxsize=256)
def _font(name: str, size: float) -> ImageFont.FreeTypeFont:
    return ImageFont.truetype(str(FONTS[name]), max(5.0, size))


@functools.cache
def _advance(letter: str, font: str) -> float:
    """How far a letter moves the next one, in font sizes. The game takes whole
    pixels from letters 34 pixels high and scales them to every size."""
    return math.floor(_font(font, ATLAS).getlength(letter) + 0.5) / ATLAS


def _length(s: str, font: str, size: float) -> float:
    return size * sum(_advance(c, font) for c in s)


@functools.lru_cache(maxsize=512)
def _line(s: str, font: str, size: float, fx: int, outline: int, shadow: int) -> tuple[Image.Image, Image.Image, int, int]:
    """Masks of a line's letters and their outline, and where its start on the
    baseline is in them. Sizes are in fine pixels, `fx` shifts them by some."""
    f = _font(font, size)
    pad = FINE * (2 + (outline + shadow) // FINE)
    up = FINE * math.ceil(size * 1.1 / FINE) + pad
    w, h = FINE * math.ceil(_length(s, font, size) / FINE) + 2 * pad + FINE, up + FINE * math.ceil(size * 0.45 / FINE) + pad
    face, edge = Image.new("L", (w, h)), Image.new("L", (w, h))
    x = pad + fx
    for c in s:
        ImageDraw.Draw(face).text((x, up), c, font=f, fill=255, anchor="ls")
        ImageDraw.Draw(edge).text((x, up), c, font=f, fill=255, anchor="ls", stroke_width=outline)
        x += _advance(c, font) * size
    full = edge
    for dy in range(1, shadow + 1):
        full = ImageChops.lighter(full, ImageChops.offset(edge, 0, dy))
    small = (w // FINE, h // FINE)
    # The game's letters are a little soft.
    face, full = (m.resize(small, Image.BOX).filter(ImageFilter.GaussianBlur(0.3)) for m in (face, full))
    return face, full, pad // FINE, up // FINE


def _brighter(im: Image.Image, by: int) -> Image.Image:
    return im.point([min(255, v + by) for v in range(256)] * 3 + list(range(256)))


class Layer:
    """A transparent layer over the screen, addressed in the game's units."""

    def __init__(self, size: tuple[int, int]):
        self.k = size[1] / HEIGHT
        self.w = size[0] / self.k
        self.img = Image.new("RGBA", size, (0, 0, 0, 0))

    def paste(self, im: Image.Image, x: float, y: float, scale: float = 1, stretch: float = 1) -> None:
        """An image with its top left corner at (x, y), to a fraction of a pixel."""
        fx, fy = self.k * scale * stretch, self.k * scale
        x, y = x * self.k, y * self.k
        x0, y0 = math.floor(x) - 1, math.floor(y) - 1
        x1, y1 = math.ceil(x + im.width * fx) + 1, math.ceil(y + im.height * fy) + 1
        px, py = math.ceil(3 / fx) + 1, math.ceil(3 / fy) + 1
        big = Image.new("RGBA", (im.width + 2 * px, im.height + 2 * py))
        big.paste(im, (px, py))
        box = (px + (x0 - x) / fx, py + (y0 - y) / fy, px + (x1 - x) / fx, py + (y1 - y) / fy)
        im = big.resize((x1 - x0, y1 - y0), Image.HAMMING, box=box)
        self.over(im, x0, y0)

    def over(self, im: Image.Image, x: int, y: int) -> None:
        """An image at a pixel, cut off at the screen's edge."""
        l, t = max(0, -x), max(0, -y)
        r, b = min(im.width, self.img.width - x), min(im.height, self.img.height - y)
        if r > l and b > t:
            self.img.alpha_composite(im.crop((l, t, r, b)), (x + l, y + t))

    def put(self, key: str, x: float, y: float, index: int = 0, scale: float = 1, crop: tuple | None = None, light: int = 0, im: Image.Image | None = None, look: dict = {}, **texts: str) -> None:
        """A sprite with its origin at (x, y), and what its text fields say. `im`
        replaces its image, `look` changes the text's. `crop` keeps only a part of it: left, top, right, bottom
        from the origin."""
        s = sprites()["hud/" + key]
        im, (ox, oy) = im or frame("hud/" + key, index), s.origin
        if crop:
            l, t = max(0, round(crop[0] * s.scale + ox)), max(0, round(crop[1] * s.scale + oy))
            im = im.crop((l, t, min(im.width, round(crop[2] * s.scale + ox)), min(im.height, round(crop[3] * s.scale + oy))))
            ox, oy = ox - l, oy - t
        if light:
            im = _brighter(im, light)
        f = scale / s.scale
        self.paste(im, x - ox * f, y - oy * f, f)
        for t in s.texts:
            if t["name"] in texts:
                self.write(texts.pop(t["name"]), t, x, y, scale, **look)

    def write(self, s: str, field: dict, x: float, y: float, scale: float = 1, **more) -> None:
        """Text in a sprite's text field."""
        x0, y0, x1, y1 = (v * scale for v in field["area"])
        size, border = field["size"] * scale, 2 * scale
        # Fields without an outline of their own get the default one, and no border.
        at = {"left": x0 + border, "center": (x0 + x1) / 2, "right": x1 - border} if field["outline"] else {"left": x0 + 0.4, "center": (x0 + x1) / 2 + 1, "right": x1 - 0.1}
        lines = [s] if field["centered"] else self.wrap(s, FONT[field["font"]], size, x1 - x0 - 2 * border)
        top = y + y0 + border
        if field["centered"] or field["name"] in MIDDLE:
            top = y + (y0 + y1 - (LINE * (len(lines) - 1) + 0.97) * size) / 2
        look = {"color": tuple(field["color"]), "outline": tuple(field["outline_color"]), "font": FONT[field["font"]], **more}
        for i, line in enumerate(lines):
            self.text(line, x + at[field["align"]], top + i * LINE * size, size, field["align"], **look)

    def wrap(self, s: str, font: str, size: float, width: float) -> list[str]:
        lines = [""]
        for w in s.split(" "):
            longer = f"{lines[-1]} {w}".strip()
            if lines[-1] and _length(longer, font, size) > width:
                lines.append(w)
            else:
                lines[-1] = longer
        return lines

    def text(self, s: str, x: float, y: float, size: float, align: str = "left", color=(255, 255, 255), outline=(0, 0, 0), font: str = "magic") -> None:
        """A line of text with its top at y: letters, an outline and a shadow below."""
        f = self.k * FINE
        size = round(size * f, 2)
        x = x * f - {"left": 0, "center": 0.5, "right": 1}[align] * _length(s, font, size)
        y = y * f + BASE[font] * size
        # Lines stand on whole pixels.
        px, py = math.floor(x / FINE), round(y / FINE)
        face, edge, ox, oy = _line(s, font, size, round(x - px * FINE), round(OUTLINE * f), round(SHADOW * f))
        for mask, c in ((edge, outline), (face, color)):
            im = Image.new("RGBA", mask.size, (*c, 255))
            im.putalpha(mask)
            self.over(im, px - ox, py - oy)

    def badge(self, s: str, x: float, y: float) -> None:
        """A red notification count."""
        self.put("badge:event_tray_notification", x, y, scale=1.05, light=LIGHT)
        field = {"name": "entry_number", "font": "Supercell-Magic", "size": 10, "area": (-11.5, -8.15, 11.5, 6.85), "align": "center", "centered": True, "outline": True, "color": (255, 255, 255), "outline_color": (102, 0, 51)}
        self.write(s, field, x + 0.2, y + 0.5, 1.1)

    def fit(self, key: str, x: float, y: float, scale: float = 1, index: int = 0, **texts: str) -> None:
        """A sprite centered on what's visible of it."""
        s, im = sprites()["hud/" + key], frame("hud/" + key, index)
        f = scale / s.scale
        self.put(key, x + (s.origin[0] - im.width / 2) * f, y + (s.origin[1] - im.height / 2) * f, index, scale, **texts)


@functools.cache
def icons() -> dict[str, list[str]]:
    """Icons for the troop bar by the kind of card they go on, without the
    Builder Base's heroes."""
    out = {"unit": [], "siege": [], "hero": [], "spell": []}
    for k in sprites():
        if k.startswith("hud/icons:") and not k.endswith(("warmachine", "battlecopter")):
            kind = next((v for v in ("spell", "siege", "hero") if v in k), "unit")
            out[kind].append(k)
    return out


def number(n: float) -> str:
    return f"{int(n):,}".replace(",", " ")


def _name(rng: random.Random) -> str:
    s = "".join(rng.choice(SYLLABLES) for _ in range(rng.randint(2, 4)))
    s = rng.choice([s, s.capitalize(), s.upper()])
    return s + (str(rng.randrange(1, 9999)) if rng.random() < 0.35 else "")


def _filled(empty: str, full: str, index: int, left: float, right: float) -> Image.Image:
    """An empty bar that's full between two places, from its origin."""
    im, s = frame("hud/" + empty, index).copy(), sprites()["hud/" + full]
    dx, dy = (a - b for a, b in zip(sprites()["hud/" + empty].origin, s.origin))
    l, r = (max(0, round(v * s.scale + s.origin[0])) for v in (left, right))
    if r > l:
        part = frame("hud/" + full, index)
        im.paste(part.crop((l, 0, r, part.height)), (l + dx, dy))
    return im


def _bars(o: Layer, c: dict, right: float) -> None:
    """Resource bars, one row per entry of c["bars"]: (text, fill level)."""
    dark = int(c["dark"])
    field = next(t for t in sprites()["hud/bars_empty:" + BARS].texts if t["name"] == "text")
    for i, (text, fill) in enumerate(c["bars"]):
        mid = 35.2 + 43.9 * i + (i > 2)
        if i > 2 + dark:
            o.put(f"shields/{c['shield']}:{BARS}", right, 44.6 * dark, light=LIGHT)
        else:
            # Bars fill up from the right.
            left = -28 - (219 if i < 2 else 160) * fill if i < 2 + dark else 0
            im = _filled("bars_empty:" + BARS, "bars_full:" + BARS, dark, left, 0)
            o.put("bars_empty:" + BARS, right, 0, im=im, crop=(-260, mid - 22, 10, mid + 22), light=LIGHT)
        o.write(text, {**field, "area": (-250, mid - 9.5, -53.8, mid + 9.5)}, right, 0)


def _random_bars(th: int, rng: random.Random, home: bool) -> dict:
    top = 10 ** rng.uniform(3, 4 + th / 5)
    dark = th >= 7
    bars = [number(top * rng.random()), number(top * rng.random())]
    if dark:
        bars.append(number(top / 100 * rng.random()))
    shield = rng.choice(["none", "shield", "guard"])
    if home:
        bars += [number(rng.randrange(5, 9000)), "None" if shield == "none" else rng.choice(["1d 23h", "11h 4m", "38m 12s"])]
    return {"dark": dark, "bars": [(b, rng.random()) for b in bars], "shield": shield}


def random_home(th: int, rng: random.Random) -> dict:
    badge = lambda p: rng.choice(["!", str(rng.randint(1, 30))]) if rng.random() < p else ""
    workers = rng.randint(2, 6)
    neutral = "_neutral" if rng.random() < 0.2 else ""
    return {
        **_random_bars(th, rng, True),
        "th": th,
        "level": str(rng.randrange(1, 260)),
        "name": _name(rng),
        "clan": _name(rng) if rng.random() < 0.6 else "",
        "league": rng.choice([None, *LEAGUES]),
        "tier": str(rng.randint(1, 33)),
        "chat": rng.randrange(4),
        "war": th >= 6 and rng.random() < 0.5,
        "neutral": neutral,
        "stars": rng.random() < 0.7,
        "bonus": rng.random() < 0.3,
        "battle": rng.choice([0, 0, 0, 1, 3, 5]),
        "pass": rng.choice([None, 0, 0, 1]),
        "events": rng.sample(EVENTS, rng.choice([0, 1, 2, 2, 3, 3])),
        "event_badges": [badge(0.3) for _ in EVENTS],
        "shop": rng.randrange(3),
        "workers": (f"{rng.randint(0, workers)}/{workers}", f"{rng.randint(0, 1)}/1") if rng.random() < 0.6 else (f"{rng.randint(0, workers)}/{workers}",),
        "items": rng.random() < 0.4,
        "badges": {k: badge(0.4) for k in ("profile", "chat", "battle", "pass", "shop", "build")},
        "new": [k for k in ("profile", "chat", "battle") if rng.random() < 0.15],
        "arrows": {k: rng.random() for k in ("pass", "build") if rng.random() < 0.1},
    }


@functools.cache
def _tray(events: int) -> Image.Image:
    """The tray for events. The game draws its last field, with the arrow, 9 units wider."""
    im = frame("hud/home:hud_expandable_left", events)
    u = sprites()["hud/home:hud_expandable_left"].scale
    end = im.getbbox()[2]
    cut = end - 42 * u
    out = Image.new("RGBA", (im.width + 9 * u, im.height))
    out.paste(im.crop((0, 0, cut, im.height)))
    out.paste(im.crop((cut, 0, cut + 1, im.height)).resize((9 * u, im.height)), (cut, 0))
    out.paste(im.crop((cut, 0, end, im.height)), (cut + 9 * u, 0))
    return out


def _league(o: Layer, c: dict, x: float, y: float, scale: float) -> None:
    key = f"leagues:icon_2025_league_small_{c['league']}_level"
    o.put(key, x, y, scale=scale, light=LIGHT)
    o.put(key, x, y + 1.6, scale=scale, im=EMPTY, level=c["tier"])


@functools.cache
def _star() -> Image.Image:
    """The star with the player's level: what the button without it lacks."""
    im, plain = frame("hud/" + BUTTON + "profile", 0), Image.new("RGBA", (1, 1))
    s, p = sprites()["hud/" + BUTTON + "profile"], sprites()["hud/profile:hud_button_profile"]
    plain = Image.new("RGBA", im.size)
    plain.paste(frame("hud/profile:hud_button_profile", 0), (s.origin[0] - p.origin[0], s.origin[1] - p.origin[1]))
    px = np.array(im)
    px[(np.abs(px.astype(int) - np.asarray(plain)).max(2) < 3)] = 0
    return Image.fromarray(px)


@functools.cache
def _counters(button: str, single: bool) -> Image.Image:
    """The build button with its builders, and the lab's helper next to them."""
    im, right = (frame(f"hud/builders/{k}:{button}", single) for k in (0, 2))
    if single:
        return im
    (ax, ay), (bx, by) = (sprites()[f"hud/builders/{k}:{button}"].origin for k in (0, 2))
    out = Image.new("RGBA", (im.width + 20, max(im.height, right.height - by + ay)))
    out.paste(im)
    out.paste(right.crop((bx, 0, right.width, right.height)), (ax, ay - by))
    return out


def _home(o: Layer, c: dict, left: float, right: float) -> None:
    x, y = left + 55.8, 76.8
    star = sprites()["hud/" + BUTTON + "profile"]
    # The picture lies between the button and the star with the player's level.
    o.put(BUTTON + "profile", x, y, TID_HUD_PLAYER_NAME=c["name"], TID_HUD_TOWNHALL_LEVEL=c["clan"], light=LIGHT)
    hall = _brighter(frame(f"hud/halls:th_lvl{min(c['th'], 19)}_icon", 0), LIGHT)
    o.paste(hall, x - 30.15, y - 41.3, 70 / hall.height, stretch=hall.height / hall.width)
    o.paste(_brighter(_star(), LIGHT), x - star.origin[0] / star.scale, y - star.origin[1] / star.scale, 1 / star.scale)
    o.write(c["level"], next(t for t in star.texts if t["name"] == "level"), x + 1.2, y + 1.8)

    o.put(BUTTON + "leaderboard", left + 50.2, 172, 2 if c["league"] else 0, light=LIGHT)
    if c["league"]:
        _league(o, c, left + 50.2, 170.1, 1)
    o.put(BUTTON + "clan", left + 61.1, 320.65, c["chat"], light=LIGHT)
    if c["war"]:
        o.put(BUTTON + "cwl", left + 61.6, 419, 4, light=LIGHT)

    battle = BUTTON + "battle" + ("_star_bonus" if c["bonus"] else "") + c["neutral"]
    # Below its first stars a player has no counter over the button.
    o.put(battle, left + 75, 571, c["battle"], crop=None if c["stars"] else (-80, -60, 80, 80), TID_BUTTON_BATTLE="Battle", light=LIGHT)
    build, single = "hud_button_build" + c["neutral"], len(c["workers"]) == 1
    o.put("builders/0:" + build, right - 74.4, 570.1, single, TID_BUTTON_BUILD="Build", im=_counters(build, single), light=LIGHT)
    for f, s in zip([t for t in sprites()["hud/" + BUTTON + "build"].texts if t["name"] == "amount"][2 * single :], c["workers"]):
        o.write(s, f, right - 74.4, 570.1)

    if c["pass"] is not None:
        o.put(BUTTON + "season_pass", left + 189.9, 598.3, c["pass"], light=LIGHT)
    n = len(c["events"])
    if n:
        o.put("home:hud_expandable_left", left + 339.5, 601.5, n, im=_tray(n), light=LIGHT)
    for i, e in enumerate(c["events"]):
        o.put("home:hud_icon_" + e, left + 280.2 + 69.8 * i, 595.6, light=LIGHT)
        if c["event_badges"][i]:
            o.badge(c["event_badges"][i], left + 300.6 + 69.8 * i, 575)
    o.put(BUTTON + "shop", right - 59.7, 320.6, c["shop"], TID_HUD_SHOP_BUTTON_FREE="Free!" if c["shop"] else "Shop", light=LIGHT)
    if c["items"]:
        o.put(BUTTON + "magic_items", right - 190.5, 597.7, light=LIGHT)

    at = {"profile": (left + 93.3, 39.4), "chat": (left + 93.5, 288.4), "battle": (left + 122.2, 523.7), "pass": (left + 212.2, 572.7), "shop": (right - 27.8, 288.4), "build": (right - 27.1, 522.7)}
    for k, (x, y) in at.items():
        if c["badges"][k] and (k != "pass" or c["pass"] is not None):
            o.badge(c["badges"][k], x, y)
    for k in c["new"]:
        x, y = {"profile": (left + 100.2, 110.1), "chat": (left + 121.2, 319.1), "battle": (left + 149.2, 509.1)}[k]
        o.put("home:hud_notification_new", x, y, TID_NEW="New", light=LIGHT)
    # The tutorial's arrows bob towards what they point at.
    arrow = _brighter(frame("hud/battle:tutorial_arrow", 0), LIGHT)
    for k, t in c["arrows"].items():
        w, h = arrow.width * 0.33, arrow.height * 0.295
        if k == "build":
            o.paste(arrow.rotate(90, expand=True), right - 101.6 - h - 20 * t, 542.3 - w / 2, 0.33, stretch=0.295 / 0.33)
        elif c["pass"] is not None:
            o.paste(arrow, left + 197.5 - w / 2, 573.7 - h - 20 * t, 0.295, stretch=0.33 / 0.295)


def random_scout(th: int, rng: random.Random) -> dict:
    searching = rng.random() < 0.75
    top = 10 ** rng.uniform(3, 4 + th / 7)
    loot = [number(top * rng.uniform(0.2, 1)) for _ in range(2)] + ([number(top / 100 * rng.random())] if th >= 7 else [])
    kinds = ["unit"] * rng.randint(1, 7) + ["siege"] * rng.randint(0, 1) + ["hero"] * rng.randint(0, 4) + ["spell"] * rng.randint(0, 3)
    boosts = ["Boost Army", "Boost Heroes"] if th >= 7 and rng.random() < 0.5 else []
    return {
        **_random_bars(th, rng, False),
        "name": _name(rng),
        "clan": _name(rng) if rng.random() < 0.6 else "",
        "league": rng.choice(LEAGUES) if th >= 5 and rng.random() < 0.8 else None,
        "tier": str(rng.randint(1, 33)),
        "loot": loot,
        "title": "Battle starts in:" if searching else "Battle ends in:",
        "time": f"{rng.randint(1, 30)}s" if searching else f"{rng.randint(0, 2)}m {rng.randint(1, 59)}s",
        "end": "End Battle" if searching or rng.random() < 0.5 else "Surrender",
        "boosts": boosts,
        "next": rng.choice([10, 50, 75, 110, 250, 580, 750, 1000, 1200]) if searching else None,
        "hint": rng.random() < 0.4 if searching else False,
        "cards": [{"kind": k, "icon": rng.choice(icons()[k]), "count": "" if k in ("siege", "hero") else f"x{rng.randint(1, 60)}", "level": str(rng.randint(1, 13)), "empty": k == "siege" and rng.random() < 0.5} for k in kinds],
        "start": rng.uniform(88, 145),
    }


def random_battle(th: int, rng: random.Random) -> dict:
    """The scout view once troops are out."""
    c = random_scout(th, rng)
    damage = rng.randint(0, 100)
    # A hall and 50% are worth a star each, everything another.
    stars = 3 if damage == 100 else rng.randint(int(damage >= 50), 1 + (damage >= 50)) if damage > 8 else 0
    for card in c["cards"]:
        tappable = _live(card["icon"]) is not None
        if rng.random() > damage / 100 + 0.15:
            continue
        card["used"] = not tappable or rng.random() < damage / 100
        if tappable and (card["kind"] == "hero" or not card["used"]):
            card["health"] = 0 if card["used"] else rng.randint(1, 10)
        if card["count"]:
            card["count"] = "x0"
    ready = [card for card in c["cards"] if not card.get("used") and "health" not in card]
    if ready:
        rng.choice(ready)["selected"] = True
    return {**c, "title": "Battle ends in:", "time": f"{rng.randint(0, 2)}m {rng.randint(1, 59)}s", "end": "End Battle" if damage >= 50 or rng.random() < 0.2 else "Surrender",
        "boosts": [], "next": None, "hint": False, "damage": damage, "stars": stars, "rewards": rng.random() < 0.5}


def random_builder(hall: int, rng: random.Random, fighting: bool) -> dict:
    """Before and in a battle of the Builder Base. Every card is a whole camp."""
    c = random_battle(hall, rng) if fighting else {**random_scout(hall, rng), "next": None, "hint": False}
    cards = [{"kind": "hero", "icon": "hud/icons:icon_hero_" + rng.choice(["warmachine", "battlecopter"])}] if hall >= 5 else []
    cards += [{"kind": "unit", "icon": rng.choice(icons()["unit"])} for _ in range(rng.randint(2, 8))]
    for card in cards:
        card |= {"count": "", "level": str(rng.randint(1, 20)), "used": fighting and rng.random() < 0.5}
    return {**c, "cards": cards, "start": rng.uniform(65, 100), "damage": c.get("damage", 0) + rng.choice([0, 100]), "rival": _name(rng),
        "title": "Battle ends in:" if fighting else "Battle starts in:", "boosts": c["boosts"] if not fighting else []}


def _grey(im: Image.Image) -> Image.Image:
    """What a used card looks like."""
    grey = im.convert("L").point(lambda v: v * 0.44 + 7)
    return Image.merge("RGBA", (grey, grey, grey, im.getchannel("A")))


@functools.cache
def _live(icon: str) -> str | None:
    """The picture of a hero or siege machine that's on the field."""
    name = icon.split("icon_", 1)[1].lower()
    for k in sprites():
        if k.startswith("hud/health0/") and k.split("icon_", 1)[1].lower().rsplit("_ability", 1)[0] == name:
            return k.split("/", 2)[2]
    return None


@functools.lru_cache(maxsize=256)
def _card(kind: str, icon: str, used: bool, health: int | None) -> tuple[Image.Image, tuple[int, int], int]:
    """A card with its picture, its origin and pixels per unit. `health` in
    tenths makes it a taller one of a hero or siege machine on the field."""
    key = f"hud/cards/{kind}{'' if health is None else '_ability'}:{kind}_slot"
    im, (ox, oy), u = frame(key, 0), sprites()[key].origin, sprites()[key].scale
    f, top = 0.455, -4.8 if kind == "siege" else 10
    if health is not None:
        icon = f"hud/health{health}/{_live(icon)}"
        f, top = (0.43, -6.8) if kind == "siege" else (0.455, -13.1)
    pic, p = frame(icon, 0), sprites()[icon]
    # A few troops have larger pictures than the rest.
    f = min(f, 78 * u / pic.width, 122 * u / pic.height)
    pic = pic.resize((round(pic.width * f), round(pic.height * f)), Image.HAMMING)
    layer = Image.new("RGBA", im.size)
    layer.paste(pic, (round(ox + 0.4 * u - p.origin[0] * f), round(oy + top * u - p.origin[1] * f)))
    # Pictures end at the card's inner border.
    mask = Image.new("L", im.size, 0)
    ImageDraw.Draw(mask).rounded_rectangle((ox - 37.5 * u, 2 * u, ox + 37.5 * u, im.height - 8 * u), radius=5 * u, fill=255)
    layer.putalpha(ImageChops.multiply(layer.getchannel("A"), mask))
    im = Image.alpha_composite(im, layer)
    return _grey(im) if used else im, (ox, oy), u


# Room before a group of cards.
GAPS = {"unit": 0, "siege": 15.5, "hero": 3.5, "spell": 9.7}


def _cards(o: Layer, c: dict, left: float) -> None:
    x = left + c["start"] + 39
    kind = None
    for i in range(max(len(c["cards"]), 11)):
        if x + 45 > o.w:
            break
        if i >= len(c["cards"]):
            o.put("empty_slot:unit_empty", x, 580)
            x += 86.3
            continue
        card = c["cards"][i]
        if kind and card["kind"] != kind:
            x += GAPS["siege" if kind == "unit" else card["kind"]]
        kind = card["kind"]
        used = card.get("used", False)
        im, (ox, oy), u = _card(kind, card["icon"], used, card.get("health"))
        f, y = (1.09, 578.1) if card.get("selected") else (1, 580)
        o.paste(im, x - ox * f / u, y - oy * f / u, f / u)
        if card.get("empty"):
            # A siege machine without troops.
            o.text("!", x + 0.3, y - 32, 44, "center")
        look = {"color": (119, 119, 119)} if used else {}
        badge = frame("hud/cards/level:unit_slot", 0)
        o.put("cards/level:unit_slot", x, y, scale=f, im=_grey(badge) if used else badge, look=look, text=card["count"], level=card["level"])
        if card.get("selected"):
            o.put("selected:unit_highlight", x, y, scale=f)
        x += 86.3


def _damage(o: Layer, c: dict, x: float, y: float) -> None:
    """The box with the stars, how much is destroyed, and rewards for it."""
    name = "overall_damage_progress"
    full, s = frame("hud/damage_full:" + name, 0), sprites()["hud/damage_full:" + name]
    im = frame("hud/damage_empty:" + name, 0).copy()
    l, r, t, b = (round(v * s.scale + s.origin[i // 2]) for i, v in enumerate((-186, -20.5, -206, -198)))
    width = round((r - l) * c["damage"] / 100)
    if width:
        im.paste(full.crop((l, t, r, b)).resize((width, b - t)), (l, t))
    o.put("damage_empty:" + name, x, y, im=im, TID_OVERALL_DAMAGE="Overall Damage", damage_text=f"{c['damage']}%")
    for i in range(3):
        o.put("stars:star_icon", x - 172.2 + 29 * i, y - 161.05, 22 if i < c["stars"] else 0)
    for at in (30, 70, 100) if c["rewards"] else ():
        fine = 8
        mark = Image.new("RGBA", (20 * fine, 16 * fine))
        d = ImageDraw.Draw(mark)
        if at <= c["damage"]:
            shape, color = [(3, 7), (5.5, 5), (8, 8), (14, 2), (17, 4), (8.5, 13.5)], (125, 200, 30)
        else:
            shape, color = [(3, 2.5), (17, 2.5), (10, 11.5)], (255, 190, 20) if at == 100 else (240, 240, 240)
        shape = [(px * fine, py * fine) for px, py in shape]
        d.line([*shape, *shape[:2]], fill=(0, 0, 0, 255), width=round(1.6 * fine), joint="curve")
        d.polygon(shape, fill=(*color, 255))
        o.paste(mark, x - 184.7 + 1.647 * at - 10, y - 220.5, 1 / fine)


def _scout(o: Layer, c: dict, left: float, right: float) -> None:
    # The strip behind the troop cards spans the screen.
    strip = frame("hud/strip:attack_menu", 0)
    u = sprites()["hud/strip:attack_menu"].scale
    o.paste(strip, -1, 640.0 - strip.height / u, 1 / u, stretch=(o.w + 2) * u / strip.width)
    _cards(o, c, left)

    if c["league"]:
        _league(o, c, left + 32, 34, 0.88)
    loot = dict(zip(("loot_gold", "loot_elixir", "loot_dark_elixir"), c["loot"]))
    o.put(("loot_dark" if len(c["loot"]) > 2 else "loot") + ":ui_top_left_visit", left, -0.3, TID_AVAILABLE_LOOT="Available Loot:", name=c["name"], alliance=c["clan"], **loot, light=LIGHT)
    mid = o.w / 2
    o.put("battle:attack_time", mid, 0, time_title=c["title"], time=c["time"])

    o.put("battle:end_battle_item", left, 640, Text=c["end"], light=LIGHT)
    for i, s in enumerate(c["boosts"]):
        o.put("battle:maxed_troops_item", left + 141.4 + 194.2 * i, 640, light=LIGHT)
        o.put("battle:maxed_troops_item", left + 139.4 + 194.2 * i, 640, im=EMPTY, Text=s)
        o.put("battle:potion_of_" + ("heroic" if s.endswith("Heroes") else "strenght"), left + 307.3 + 194.2 * i, 479.9, scale=0.3, light=LIGHT)
    if c["next"] is not None:
        o.put("battle:attack_menu", right - 511.6, 640, TID_NEXT_MATCH="Next", cost=str(c["next"]), light=LIGHT)
    if c["hint"]:
        o.put("battle:hud_hint", mid + 1.1, 640.9, text="Tap or press and hold to deploy troops")
    if "damage" in c:
        _damage(o, c, right, 640)


def _builder(o: Layer, c: dict, left: float, right: float) -> None:
    strip = frame("hud/strip:attack_menu", 0)
    u = sprites()["hud/strip:attack_menu"].scale
    o.paste(strip, -1, 640.0 - strip.height / u, 1 / u, stretch=(o.w + 2) * u / strip.width)
    _cards(o, c, left)
    for side, title, name, x in (("left", "Defender", c["name"], left + 60), ("right", "Attacker", c["rival"], right - 60)):
        o.text(title, x, 13, 14, side, color=(255, 230, 140))
        o.text(name, x, 32, 19, side)
        o.text(c["clan"], x, 52, 17, side, color=(230, 230, 230))
    o.put("battle:attack_time", o.w / 2, 0, time_title=c["title"], time=c["time"])
    o.put("battle:end_battle_item", left, 640, Text=c["end"], light=LIGHT)
    for i, s in enumerate(c["boosts"]):
        o.put("battle:maxed_troops_item", left + 141.4 + 194.2 * i, 640, light=LIGHT)
        o.put("battle:maxed_troops_item", left + 139.4 + 194.2 * i, 640, im=EMPTY, Text=s)
    if c["title"] == "Battle ends in:":
        o.text("Overall Damage", right - 86, 446, 16, "center")
        o.text(f"{c['damage']}%", right - 22, 467, 25, "right")
        for i in range(3):
            o.put("stars:star_icon", right - 172.2 + 29 * i, 640 - 161.05, 22 if i < c.get("stars", 0) else 0)


def draw(img: Image.Image, view: str, content: dict, inset: float = 0) -> tuple[Image.Image, np.ndarray]:
    """The screen with its HUD ("home", "scout", "battle" or "builder"), and where it hides
    the village. `inset` is the margin phones leave for the notch, in units."""
    o = Layer(img.size)
    left, right = inset, o.w - inset
    if view != "builder":
        _bars(o, content, right + (-0.7 if view == "home" else 0.7))
    {"home": _home, "builder": _builder}.get(view, _scout)(o, content, left, right)
    out = img.convert("RGBA")
    out.alpha_composite(o.img)
    return out.convert("RGB"), np.asarray(o.img.getchannel("A")) > 160
