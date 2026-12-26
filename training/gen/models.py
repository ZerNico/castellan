"""Draws the game's 3D figures as sprites: the Guardians, which stand on their
building or on the Town Hall, the heroes with some of their skins, their pets
and the troops that aren't sprites already.

The models are glTF files whose JSON part is a FlatBuffers table instead (chunk
"FLA2"), with vertices and bones described in Supercell's own extension.

    python -m gen.models        # writes data/assets/models/manifest.json and the sprites
    python -m gen.models "BB Battle Machine" "BB Battle Copter"     # only these, the others stay
"""

import csv
import functools
import json
import math
import re
import struct
import sys
from dataclasses import dataclass
from multiprocessing import Pool
from pathlib import Path

import cv2
import numpy as np
from flatbuffers import flexbuffers
from PIL import Image

from .assets import ASSETS, RATIO, TILE, _rows

FOLDER = ASSETS / "models"
GUARDIANS = ("Longshot", "Smasher", "Guardian Logger")
HEROES = ("Barbarian King", "Archer Queen", "Grand Warden", "Royal Champion", "Minion Prince", "Dragon Duke")
BUILDER_HEROES = ("BB Battle Machine", "BB Battle Copter")
GUARDIAN_POSES = ("idle1", "attack1", "attack2", "jump1", "stunned1", "walk1")
HERO_POSES = ("idle1", "walk1", "fly1", "sleep1", "attack1", "fly_idle1", "fly_sleep1", "stunned1")
TURNS = 16
# Pictures of a movement. Of the others one is enough.
MOVING, STEPS = ("walk1", "fly1", "attack1", "stunned1"), 4
# Tiles per model unit, fitted to real screenshots.
GUARDIAN_UNIT, HERO_UNIT = 0.09, 0.07
EXT = "SC_odin_format"
# Which part of a skin is glass. It's left out, so what's behind it shows.
GLASS = {"ArmoredMachine": 2}
# Fields of glTF objects, numbered by name in alphabetical order.
ACCESSORS, VIEWS, ROOT_EXT, MESHES, NODES, SKINS = 0, 3, 6, 12, 13, 17


@dataclass
class Figure:
    name: str
    character: str
    shape: Path
    # Texture maps by kind: a color, m material, n bumps, e light.
    maps: dict[str, Path]
    poses: dict[str, Path]
    # Its size in the game, 1 as modeled.
    size: float = 1


def _file(path: str) -> Path | None:
    """Where the extractor puts a game file."""
    file = FOLDER / Path(path).name.replace(".sctx", ".png")
    return file if path and file.exists() else None


def figures() -> list[Figure]:
    """Every skin of the Guardians, heroes, pets and troops whose files are there."""
    animations: dict[str, list[str]] = {}
    sizes: dict[str, float] = {}
    current: list[str] = []
    for row in csv.reader(open(ASSETS / "tables/csv/animations.csv", encoding="utf-8")):
        if row[0]:
            name, column = row[0], None
            current = animations.setdefault(name, [])
        if "Scale" in row:
            column = row.index("Scale")
        elif column and row[1] == "walk" and row[column]:
            sizes[name] = int(row[column]) / 100
        current += [v for v in row if v.endswith(".glb")]
    out = []
    for r in _rows("skins"):
        character = r["Character"]
        if not character or r["Name"] in {f.name for f in out}:
            continue
        maps = {k: f for k, column in (("a", "Texture"), ("m", "MaterialMap"), ("n", "NormalMap"), ("e", "EmissionMap")) if (f := _file(r[column]))}
        poses = {}
        if character in GUARDIANS:
            stem = Path(r["Geometry"]).name.removesuffix("_geo.glb")
            poses = {p: f for p in GUARDIAN_POSES if (f := _file(f"{stem}_{p}.glb"))}
        paths = animations.get(r["Animation"], []) if character not in GUARDIANS else []
        # The Grand Warden hovers in air mode.
        for path in paths + [p.replace("_ig_", "_ig_fly_") for p in paths if "_ig_" in p]:
            p = re.search(r"_((?:fly_)?[a-z]+1)(?:_dl_opt)?\.glb$", path)
            if p and p[1] in HERO_POSES and "_rage_" not in path and p[1] not in poses and (f := _file(path)):
                poses[p[1]] = f
        model = _file(r["Geometry"])
        if model and "a" in maps and poses:
            size = 1 if character in GUARDIANS + HEROES else sizes.get(r["Animation"], 1)
            out.append(Figure(r["Name"], character, model, maps, poses, size))
    return out


class Table:
    """A FlatBuffers table: fields by number."""

    def __init__(self, data: bytes, at: int):
        self.data, self.at = data, at
        v = at - struct.unpack_from("<i", data, at)[0]
        offsets = struct.unpack_from(f"<{struct.unpack_from('<H', data, v)[0] // 2 - 2}H", data, v + 4)
        self.fields = {i: at + o for i, o in enumerate(offsets) if o}

    def value(self, i: int, kind: str, default=0):
        return struct.unpack_from("<" + kind, self.data, self.fields[i])[0] if i in self.fields else default

    def _vector(self, i: int) -> tuple[int, int]:
        at = self.fields[i] + struct.unpack_from("<I", self.data, self.fields[i])[0]
        return at + 4, struct.unpack_from("<I", self.data, at)[0]

    def tables(self, i: int) -> list["Table"]:
        if i not in self.fields:
            return []
        at, n = self._vector(i)
        return [Table(self.data, at + 4 * k + struct.unpack_from("<I", self.data, at + 4 * k)[0]) for k in range(n)]

    def array(self, i: int, kind: str, default=None):
        if i not in self.fields:
            return default
        at, n = self._vector(i)
        return list(struct.unpack_from(f"<{n}{kind}", self.data, at))

    def blob(self, i: int) -> bytes:
        if i not in self.fields:
            return b""
        at, n = self._vector(i)
        return bytes(self.data[at : at + n])

    def extension(self, i: int) -> dict:
        raw = self.blob(i)
        return (flexbuffers.Loads(raw).get(EXT) if raw else None) or {}


class Model:
    def __init__(self, path: Path):
        raw, at, chunks = path.read_bytes(), 12, {}
        while at < len(raw):
            n, kind = struct.unpack_from("<I4s", raw, at)
            chunks[kind] = raw[at + 8 : at + 8 + n]
            at += 8 + n
        head = chunks[b"FLA2"]
        self.data = chunks.get(b"BIN\0", b"")
        self.root = Table(head, struct.unpack_from("<I", head, 0)[0])
        self.nodes = self.root.tables(NODES)
        self.names = [n.blob(6).decode() for n in self.nodes]
        self.extension = self.root.extension(ROOT_EXT)
        self.accessors, self.views = self.root.tables(ACCESSORS), self.root.tables(VIEWS)

    def numbers(self, accessor: int, kind: str, count: int) -> np.ndarray:
        a = self.accessors[accessor]
        return np.frombuffer(self.data, kind, count, self.views[a.value(0, "i")].value(2, "I") + a.value(1, "I"))


def _matrix(move, turn, size) -> np.ndarray:
    x, y, z, w = np.asarray(turn, float) / max(1e-9, np.linalg.norm(turn))
    m = np.eye(4)
    m[:3, :3] = [[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                 [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                 [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]]
    m[:3, :3] *= np.asarray(size)
    m[:3, 3] = move
    return m


# What a bone has for every frame, by flag: turn, place, one size, three sizes.
MOVES = ((2, 4), (4, 3), (8, 1), (16, 3))


def _moved(m: Model, packed: dict, at: float) -> dict[int, dict[int, np.ndarray]]:
    """How bones differ at a moment from 0 to 1, by bone and flag. A bone's data are runs: a number of
    frames and all of their numbers, or below 0 for how many frames it stays as it was."""
    out, start = {}, 0
    for i, node in enumerate(packed["nodes"]):
        size, frames = node.get("dataSize", 0), node.get("frameCount", 0)
        # With three sizes there isn't the one for all.
        has = [(flag, n) for flag, n in MOVES if node.get("flags", 0) & flag and not (flag == 8 and node["flags"] & 16)]
        wide = sum(n for _, n in has)
        if wide and size:
            data = m.numbers(packed["dataAccessor"], "<i2", start + size)[start:]
            wanted, here, k = min(int(at * frames), frames - 1), 0, 0
            parts = np.zeros(wide)
            while k < size and here <= wanted:
                run = int(data[k])
                if run > 0:
                    parts = data[k + 1 :][: run * wide].reshape(-1, wide)[min(wanted - here, run - 1)] / 32767
                here, k = here + abs(run), k + 1 + max(run, 0) * wide
            k = 0
            for flag, n in has:
                out.setdefault(i, {})[flag], k = parts[k : k + n], k + n
        start += size
    return out


def pose(path: Path, at: float = 0) -> dict[str, np.ndarray]:
    """Where every bone is in an animation, from 0 at its start to 1 at its end."""
    m = Model(path)
    local = [[n.array(10, "f", [0, 0, 0]), n.array(7, "f", [0, 0, 0, 1]), n.array(8, "f", [1, 1, 1])] for n in m.nodes]
    packed = m.extension.get("animation", {}).get("packed")
    if packed:
        n = len(packed["nodes"])
        places = m.numbers(packed["nodeAccessor"], "<f4", n * 8).reshape(n, 8)
        turns = m.numbers(packed["uintAccessor"], "<i2", n * 4).reshape(n, 4)
        moved = _moved(m, packed, at) if at else {}
        for i, (node, f, t) in enumerate(zip(packed["nodes"], places, turns)):
            new = moved.get(i, {})
            size = f[3:6] + new.get(8, new.get(16, 0)) * f[7]
            local[node["nodeIndex"]] = [f[:3] + new.get(4, 0) * f[6], new.get(2, t / 32767), size]
    world: list[np.ndarray] = []
    for node, parts in zip(m.nodes, local):
        parent = node.extension(2).get("parent")
        world.append(_matrix(*parts) if parent is None else world[parent] @ _matrix(*parts))
    return dict(zip(m.names, world))


def shape(path: Path, bones: dict[str, np.ndarray], glass: int | None = None) -> tuple[tuple, np.ndarray]:
    """Posed vertices (place, normal, tangent, texture place) and the triangles between them."""
    m = Model(path)
    skin = m.root.tables(SKINS)[0]
    joints = skin.array(3, "i")
    rest = m.numbers(skin.value(2, "i"), "<f4", len(joints) * 16).reshape(-1, 4, 4).transpose(0, 2, 1)
    move = np.array([bones.get(m.names[j], np.eye(4)) @ r for j, r in zip(joints, rest)])
    first, second = m.extension["meshDataInfos"][0]["vertexDescriptors"][:2]
    n = (second["offset"] - first["offset"]) // first["stride"]
    a, b = (np.frombuffer(m.data, np.uint8, n * d["stride"], d["offset"]).reshape(n, -1) for d in (first, second))
    at = a[:, :12].copy().view("<f4")
    # Three weights in one number. The first bone gets the rest.
    packed = a[:, 16:20].copy().view("<u4")[:, 0]
    w = np.stack([(packed >> 21) / 2047 / 2, (packed >> 10 & 2047) / 2047 / 2, (packed & 1023) / 1023 / 4], 1)
    w = np.c_[1 - w.sum(1), w]
    mix = np.einsum("nk,nkij->nij", w, move[a[:, 12:16]])
    part = {v["name"]: b[:, v["offset"] : v["offset"] + 4].copy() for v in second["attributes"]}
    normal, uv = part["a_normal"].view("i1") / 127, part["a_uv0"].view("<i2") / 32767
    # Without tangents there are no bumps to turn.
    tangent = part["a_tangent"].view("i1") / 127 if "a_tangent" in part else np.tile([1.0, 0, 0, 1], (n, 1))
    # Corners are the only 16 bit numbers.
    corners = [m.numbers(i, "<u2", c.value(3, "I")) for i, c in enumerate(m.accessors) if c.value(2, "H") == 5123 and i != glass]
    turn = mix[:, :3, :3]
    tangent[:, :3] = np.einsum("nij,nj->ni", turn, tangent[:, :3])
    vertices = np.einsum("nij,nj->ni", turn, at) + mix[:, :3, 3], np.einsum("nij,nj->ni", turn, normal[:, :3]), tangent, uv
    return vertices, np.concatenate(corners).reshape(-1, 3)


# What a figure without a material or bump map gets: nothing hidden, rough, no metal, flat.
PLAIN = {"a": (1, 1, 1, 1), "m": (1, 0.8, 0, 0), "n": (0.5, 0.5, 0.5, 0.5), "e": (0, 0, 0, 1)}


def textures(figure: Figure) -> dict[str, np.ndarray]:
    """The figure's texture maps as RGBA from 0 to 1."""
    out = {k: np.full((1, 1, 4), v, np.float32) for k, v in PLAIN.items()}
    for k, file in figure.maps.items():
        im = cv2.imread(str(file), cv2.IMREAD_UNCHANGED)
        out[k] = cv2.cvtColor(im, cv2.COLOR_BGRA2RGBA).astype(np.float32) / 255
    return out


@functools.cache
def _light(name: str, times: float) -> np.ndarray:
    """Light from every side as seen on a ball. Alpha is its brightness."""
    im = cv2.cvtColor(cv2.imread(str(FOLDER / f"{name}.png"), cv2.IMREAD_UNCHANGED), cv2.COLOR_BGRA2RGBA).astype(np.float32) / 255
    return im[..., :3] * im[..., 3:] * times


# The reflections come in five sizes below each other, from sharp to blurred: top row and size.
BALLS = ((0, 64), (68, 32), (104, 16), (124, 8), (136, 4))


def _ball(light: np.ndarray, normal: np.ndarray, top: int, size: int) -> np.ndarray:
    """Light from where the normals point, between the four nearest pixels."""
    part = light[top : top + size, :size]
    x, y = ((v * 0.96 + 1) / 2 * size - 0.5 for v in (normal[:, 0], -normal[:, 1]))
    x, y = (np.clip(v, 0, size - 1.001) for v in (x, y))
    i, j = x.astype(int), y.astype(int)
    fx, fy = (x - i)[:, None], (y - j)[:, None]
    return (part[j, i] * (1 - fx) + part[j, i + 1] * fx) * (1 - fy) + (part[j + 1, i] * (1 - fx) + part[j + 1, i + 1] * fx) * fy


def shade(maps: dict[str, np.ndarray], uv: np.ndarray, normal: np.ndarray, tangent: np.ndarray) -> np.ndarray:
    """Colors from 0 to 1 of points with a normal and tangent seen from the camera."""
    n = maps["a"].shape[0]
    tx, ty = (uv * n).astype(int).T % n

    def at(k):
        m = maps[k]
        return m[ty * m.shape[0] // n, tx * m.shape[1] // n]

    normal = normal / np.maximum(np.linalg.norm(normal, axis=1, keepdims=True), 1e-6)
    side = np.cross(normal, tangent[:, :3]) * np.sign(tangent[:, 3:])
    bump = at("n")
    bx, by = bump[:, :1] * 2 - 1, (bump[:, 3:] * 2 - 1)
    normal = tangent[:, :3] * bx + side * by + normal * np.sqrt(np.clip(1 - bx * bx - by * by, 0, 1))
    normal /= np.maximum(np.linalg.norm(normal, axis=1, keepdims=True), 1e-6)
    gamma = 2.2
    color = at("a")[:, :3] ** gamma
    hidden, rough, metal = at("m")[:, :1], at("m")[:, 1:2], at("m")[:, 3:]
    soft = _ball(_light("irradiance_game", 2), normal, 0, 64)
    # Half of what the game's table says fits real screenshots best.
    sharp = _light("env_game", 8)
    step = np.clip(rough * (len(BALLS) - 1), 0, len(BALLS) - 1.001)
    all_sizes = np.stack([_ball(sharp, normal, *b) for b in BALLS])
    low = step[:, 0].astype(int)
    pick = np.arange(len(low))
    mirror = all_sizes[low, pick] * (1 - step % 1) + all_sizes[low + 1, pick] * (step % 1)
    base = 0.04 * (1 - metal) + color * metal
    edge = base + (np.maximum(1 - rough, base) - base) * np.clip(1 - normal[:, 2:], 0, 1) ** 5
    out = (color * (1 - metal) * soft + edge * mirror) * hidden + at("e")[:, :3] ** gamma
    return np.clip(out, 0, 1) ** (1 / gamma)


def points(vertices, corners: np.ndarray, turn: float, scale: float, smooth: int = 2):
    """What the game's camera sees: for every pixel whether there's anything,
    its texture place, normal and tangent, and where the feet are."""
    q = scale * smooth
    tilt = math.asin(RATIO)
    c, s = math.cos(turn), math.sin(turn)
    up, away = math.cos(tilt), RATIO
    # To the camera's right, up and toward it.
    camera = np.array([[c, 0, s], [s * away, up, -c * away], [-s * up, away, c * up]])
    at, normal, tangent, uv = vertices
    seen = at @ camera.T
    values = np.c_[uv, normal @ camera.T, tangent[:, :3] @ camera.T, tangent[:, 3:]]
    sx, sy, sz = seen[:, 0] * q, -seen[:, 1] * q, seen[:, 2]
    x0, y0 = int(sx.min()) - 2 * smooth, int(sy.min()) - 2 * smooth
    w, h = int(sx.max()) + 2 * smooth - x0, int(sy.max()) + 2 * smooth - y0
    w, h = w + -w % smooth, h + -h % smooth
    depth = np.full((h, w), -np.inf)
    out = np.zeros((h, w, values.shape[1]), np.float32)
    for t in corners:
        x, y = sx[t] - x0, sy[t] - y0
        area = (x[1] - x[0]) * (y[2] - y[0]) - (x[2] - x[0]) * (y[1] - y[0])
        if abs(area) < 1e-6:
            continue
        left, right, top, bottom = int(x.min()), int(x.max()) + 1, int(y.min()), int(y.max()) + 1
        px, py = np.meshgrid(np.arange(left, right) + 0.5, np.arange(top, bottom) + 0.5)
        b1 = ((px - x[0]) * (y[2] - y[0]) - (x[2] - x[0]) * (py - y[0])) / area
        b2 = ((x[1] - x[0]) * (py - y[0]) - (px - x[0]) * (y[1] - y[0])) / area
        part = np.stack([1 - b1 - b2, b1, b2], -1)
        z = part @ sz[t]
        near = depth[top:bottom, left:right]
        ok = (part >= -1e-6).all(-1) & (z > near)
        near[ok] = z[ok]
        out[top:bottom, left:right][ok] = part[ok] @ values[t]
    return depth > -np.inf, out, (-x0 / smooth, -y0 / smooth)


def draw(vertices, corners: np.ndarray, maps: dict, turn: float, scale: float, smooth: int = 2) -> tuple[np.ndarray, tuple[float, float]]:
    """The figure from the game's camera as RGBA, and where its feet are on it."""
    solid, v, feet = points(vertices, corners, turn, scale, smooth)
    out = np.zeros((*solid.shape, 4), np.float32)
    p = v[solid]
    out[solid] = np.c_[shade(maps, p[:, :2], p[:, 2:5], p[:, 5:9]), np.ones(len(p))]
    small = cv2.resize(out, (solid.shape[1] // smooth, solid.shape[0] // smooth), interpolation=cv2.INTER_AREA)
    small[..., :3] /= np.maximum(small[..., 3:], 1e-3)
    return (small.clip(0, 1) * 255).round().astype(np.uint8), feet


def _together(pictures: list[tuple[np.ndarray, tuple[float, float]]]) -> tuple[list[Image.Image], int, int]:
    """Pictures of different sizes on the same one, with the feet in one place."""
    x, y = (max(round(feet[i]) for _, feet in pictures) for i in (0, 1))
    w = max(im.shape[1] + x - round(feet[0]) for im, feet in pictures)
    h = max(im.shape[0] + y - round(feet[1]) for im, feet in pictures)
    out = []
    for im, feet in pictures:
        out.append(Image.new("RGBA", (w, h)))
        out[-1].paste(Image.fromarray(im), (x - round(feet[0]), y - round(feet[1])))
    return out, x, y


def _export(figure: Figure) -> list[dict]:
    maps = textures(figure)
    guardian = figure.character in GUARDIANS
    kind = "guardian" if guardian else "hero" if figure.character in HEROES + BUILDER_HEROES else "unit"
    unit = (GUARDIAN_UNIT if guardian else HERO_UNIT) * figure.size * TILE
    out = []
    for action, file in figure.poses.items():
        steps = STEPS if action in MOVING and not guardian else 1
        shapes = [shape(figure.shape, pose(file, i / steps), GLASS.get(figure.name)) for i in range(steps)]
        for i in range(0, TURNS, 1 if guardian else 2):
            pictures, x, y = _together([draw(*s, maps, 2 * math.pi * i / TURNS, unit) for s in shapes])
            name = f"{kind}:{figure.name}:{action}:{i}"
            path = "sprite_" + name.replace(":", "_") + ".png"
            pictures[0].save(FOLDER / path, save_all=True, append_images=pictures[1:], duration=100)
            out.append({"name": name, "file": path, "frames": steps, "origin_x": x, "origin_y": y})
    return out


def main():
    only, kept = sys.argv[1:], []
    wanted = [f for f in figures() if not only or f.character in only]
    with Pool(4) as pool:
        exports = sum(pool.imap(_export, wanted), [])
    if only:
        new = {e["name"] for e in exports}
        kept = [e for e in json.loads((FOLDER / "manifest.json").read_text())["exports"] if e["name"] not in new]
    exports = kept + exports
    (FOLDER / "manifest.json").write_text(json.dumps({"exports": exports}, indent=1))
    print(len(exports), "sprites")


if __name__ == "__main__":
    main()
