"""Training pictures like `gen.fight`, but of the Builder Base: battles the simulator plays there,
and random groups for rare troops and odd mixes.

    cargo build --release -p coc-battle
    python -m gen.builder --n 10000 --out $CASTELLAN_DATA/units/data/builder
"""

import argparse
import functools
import json
import math
import random
from multiprocessing import Pool
from pathlib import Path

from . import attack, battle, fight, layout, render, units
from .assets import MAP, ROOT, building_types, frame_count, sprites

# Scenes of one battle.
MOMENTS = fight.MOMENTS
# How many of the battles are made up instead of simulated.
MADE_UP = 0.3
TROOPS = ["BB Raged Barbarian", "BB Sneaky Archer", "BB Boxer Giant", "BB Beta Minion", "BB Bomber", "BB Baby Dragon", "BB Cannon Cart", "BB Night Witch",
          "BB Drop Ship", "BB Power PEKKA", "BB Hog Glider", "BB Electrofire Wizard"]
# How many tiles around the village don't belong to it.
EDGE = 2


@functools.cache
def read_villages() -> list[list[dict]]:
    """Real villages, as `builder.py` read them from recordings. Those are never used for scoring."""
    folder = ROOT / "loop/builder-sim"
    return [json.loads(f.read_text())["base"]["buildings"] for f in sorted(folder.glob("*/read.json"))]


def village_of(hall: int, stage: int, rng: random.Random) -> list[layout.Placed]:
    """A made-up village, or a real one with other levels, and maybe seen from another side."""
    if not read_villages() or rng.random() < 0.5:
        return layout.generate_builder(hall, stage, rng)
    turned, shift, out = rng.random() < 0.5, rng.choice([0, 0, -1, -3]), []
    for p in rng.choice(read_villages()):
        kind = building_types()[p["type"]]
        level = min(kind.levels, key=lambda v: abs(v.level - p["level"] - shift))
        x, y = (p["y"], p["x"]) if turned else (p["x"], p["y"])
        out.append(layout.Placed(p["type"], level.level, x, y, kind.size, level.export, "" if render.is_wall(p["type"]) else level.base))
    return out


def in_camp(name: str, level: int) -> int:
    """How many of a troop one card has."""
    return int(units.row_at(name, level).get("UnitsInCamp") or 1)


def scenario(hall: int, village: list[layout.Placed], rng: random.Random) -> dict:
    """An attack on one village. The other one is a battle of its own."""

    def level(name: str) -> int:
        first = units.first_level(name)
        most = first + units.level_count(name) - 1
        return max(first, min(most, round(most * hall / 10 * rng.uniform(0.5, 1.05))))

    kinds = rng.sample(TROOPS, rng.choice([1, 2, 2, 3, 4]))
    camps = sorted((rng.choice(kinds) for _ in range(rng.randint(3, 8))), key=lambda name: kinds.index(name))
    levels = {name: level(name) for name in kinds}
    hero = rng.choice(units.BUILDER_HEROES) if rng.random() < 0.9 else None
    zone = {(x, y) for p in village for x in range(p.x - 1, p.x + p.size + 1) for y in range(p.y - 1, p.y + p.size + 1)}
    middle = sum(x for x, _ in zone) / len(zone), sum(y for _, y in zone) / len(zone)

    def edge(a: float) -> tuple[float, float]:
        r = next((r / 4 for r in range(140, 0, -1) if (int(middle[0] + r / 4 * math.cos(a)), int(middle[1] + r / 4 * math.sin(a))) in zone), 10) + rng.uniform(0.6, 2)
        return min(max(middle[0] + r * math.cos(a), -2), MAP + 2), min(max(middle[1] + r * math.sin(a), -2), MAP + 2)

    plan, at, side = [], 0, rng.uniform(0, 2 * math.pi)
    # Everyone at one spot, on a few or in a line.
    spots = [side + rng.choice([0, 0.3, 0.6, 1.2]) * k for k in rng.choice([[0], [0, 1, -1], [-1, -0.5, 0, 0.5, 1]])]
    cards = [(hero, 1)] * bool(hero) + [(name, in_camp(name, levels[name])) for name in camps]
    for card, (name, count) in enumerate(cards):
        x, y = edge(spots[card % len(spots)])
        for _ in range(count):
            plan.append({"village": 1, "at": at, "do": "deploy", "card": card, "x": round(x + rng.gauss(0, 0.2), 2), "y": round(y + rng.gauss(0, 0.2), 2)})
            at += rng.randint(100, 250)
        at += rng.randint(300, 1500)
        plan += [{"village": 1, "at": at + rng.randint(1000, 8000) + 15000 * k, "do": "ability", "card": card} for k in range(4)]
    base = [{"type": p.type, "level": p.level, "x": p.x, "y": p.y, "alt": rng.random() < 0.5} for p in village]
    return {
        "base": {"villages": [{"buildings": base}]},
        "army": {"hero": hero and {"name": hero, "level": level(hero)}, "camps": [{"name": n, "level": levels[n]} for n in camps], "reinforcements": [], "healing_hut": 0},
        "plan": sorted(plan, key=lambda move: move["at"]),
    }


def numbered(film: dict, story: dict) -> dict[int, int]:
    """The camp's number over each unit. Those of which one card has several have none."""
    hero, camps = story["army"]["hero"], story["army"]["camps"]
    out, taken = {}, set()
    for move in (m for m in story["plan"] if m["do"] == "deploy"):
        card = move["card"] - bool(hero)
        name = camps[card]["name"] if card >= 0 else hero["name"]
        unit = next((i for i, u in enumerate(film["units"]) if i not in taken and u["name"] == name and not u["defends"]), None)
        if unit is not None:
            taken.add(unit)
            if card >= 0 and in_camp(name, camps[card]["level"]) == 1:
                out[unit] = card + 1
    return out


@functools.cache
def wrecks() -> list[str]:
    return [k for k in sprites() if k.startswith("model:hero:") and ":stunned1:" in k]


def fallen(village: list[layout.Placed], rng: random.Random) -> list[render.Figure]:
    """Heroes that fell stay where they are, without a tag. They aren't units any more."""
    out = []
    for _ in range(rng.choice([1, 1, 2])):
        p, name = rng.choice(village), rng.choice(wrecks())
        x, y = p.x + rng.uniform(-1.5, p.size + 1.5), p.y + rng.uniform(-1.5, p.size + 1.5)
        # It has collapsed in the second half of its movement.
        half = frame_count(name) // 2
        im, ox, oy = units.picture(name, half + rng.randrange(half), units.Clip((name,), solid=True), False)
        out.append(render.Figure("unit", 1, x, y, 0, name, "", battle.tinted(battle.lit(im, rng), (60, 55, 55), rng.uniform(0, 0.45)), (ox, oy)))
    return out


def made_up(village: list[layout.Placed], standing: list[layout.Placed], rng: random.Random) -> battle.Scene:
    """Random groups. Those that come out of others and the defender's in larger numbers."""
    scene = battle.Scene(standing, village, rng)
    card = 0
    for _ in range(0 if rng.random() < 0.05 else rng.choice([1, 2, 2, 3])):
        x, y, angle = scene.spot()
        for name in rng.sample(units.classes(True), rng.choice([1, 2, 3, 4])):
            small = units.units()[name].space <= 4
            count = 1 if name in units.BUILDER_HEROES else rng.randint(1, 14 if name in ("BB Bat", "BB Drop Ship Skeleton") else 8 if small else 4)
            look, spread = battle.look_of(units.units()[name], rng), rng.choice([0.3, 0.8, 1.5, 3])
            mine = name != "BB Zappy" and (rng.random() < 0.9 or name not in ("BB Raged Barbarian", "BB Sneaky Archer"))
            for _ in range(count):
                single = mine and name in TROOPS and in_camp(name, 20) == 1
                card += single
                health = 1.0 if rng.random() < 0.5 else rng.uniform(0.03, 1)
                scene.add(rng.random(), name, look, x + rng.gauss(0, spread), y + rng.gauss(0, spread), angle, mine, health, landing=rng.random() < 0.05, anywhere=False, card=(card - 1) % 8 + 1 if single else None)
    return scene


def sample(i: int, seed: int, hall: int, stage: int, whole: list[layout.Placed], moment: battle.Moment | None):
    """The three pictures of a scene and what's on the one of now, like `battle.sample`."""
    rng = random.Random(seed * 100003 + i)
    # Neighbors share a scenery, because opening one takes longest.
    same = random.Random(seed * 7919 + i // battle.CHUNK)
    scenes = render.builder_sceneries()
    own = {s.name: s for s in scenes}
    scenery, season = own[same.choice(["BBDefault", "BB_Stage2"])] if same.random() < 0.75 else same.choice(scenes), same.randrange(3)
    village, ruins = (moment.standing, moment.ruins) if moment else attack.destroy(whole, rng)
    around = attack.add_obstacles(village + ruins, rng, rng.randrange(0, 35), builder=True, edge=EDGE)
    around += attack.add_tombstones(village + ruins + around, rng, rng.choice([0, 0, 0, 10]))
    if rng.random() < 0.3:
        around += attack.add_decorations(whole + around, rng, rng.randrange(2, 12))
    fresh = attack.add_tombstones(whole + around, rng, rng.choice([0, 2, 6, 15]))
    if rng.random() < 0.3:
        fresh += attack.add_traps(whole + around + fresh, rng, rng.randrange(1, 6), builder=True)
    if rng.random() < 0.4:
        fresh += fallen(whole, rng)
    scene = battle.played(moment, whole, rng) if moment else made_up(whole, village, rng)

    w, h = rng.choice([(1280, 720), (1280, 720), (1280, 720), (1600, 720), (1520, 720)])
    # Zoomed out a tile is 24 to 27 pixels wide, at times up to 36.
    scale = rng.choices([rng.uniform(0.42, 0.5), rng.uniform(0.5, 0.68)], [0.75, 0.25])[0]
    left, upper, right, lower = render.visible(scenery.name)
    scale = max(scale, w / (right - left), h / (lower - upper))
    middle = MAP / 2 + rng.uniform(-4, 4), MAP / 2 + rng.uniform(-4, 4)
    if scene.figures and rng.random() < 0.4:
        f = rng.choice(scene.figures)
        middle = f.x + rng.gauss(0, 4), f.y + rng.gauss(0, 4)
    cx, cy = render.to_canvas(*middle, scenery.top)
    cx, cy = min(max(cx, left + w / 2 / scale), right - w / 2 / scale), min(max(cy, upper + h / 2 / scale), lower - h / 2 / scale)
    camera = battle.Camera(scenery, season, (cx, cy), scale, (w, h), rng.uniform(0.85, 1.0), rng.random() < 0.5, rng.uniform(*battle.LIGHT), rng.choice([0, rng.uniform(0, 95)]) if w / h > 1.9 else 0, hall, rng.random())

    near = [(f.x, f.y) for f in scene.figures] or [(22, 22)]
    burning = [("Lava", *(v + rng.gauss(0, 1.5) for v in rng.choice(near)), 2.5) for _ in range(rng.choice([0, 0, 1, 2]))]
    rubble, shaken = battle.rubble, battle.shaken
    images = {}
    images["images"], meta = battle.shoot(camera, scene, village, ruins + rubble(whole, village) + around + fresh, moment.spells if moment else burning, moment, rng)
    # The last ones are heroes, who fell before that.
    fresh = fresh[rng.randint(0, 2) :] if len(fresh) > 4 else fresh
    if moment:
        then = moment.earlier
        images["earlier"], _ = battle.shoot(camera, battle.played(then, whole, rng), then.standing, then.ruins + rubble(whole, then.standing) + around + fresh, then.spells, then, rng, shaken(rng))
    else:
        images["earlier"], _ = battle.shoot(camera, scene.earlier(village), village, ruins + rubble(whole, village) + around + fresh, burning, None, rng, shaken(rng))
    images["before"], _ = battle.shoot(camera, battle.Scene(whole, whole, rng), whole, around, [], None, rng, shaken(rng), calm=True)
    return images, meta | {"stage": stage}


def work(args) -> tuple[int, str]:
    i, seed, out = args
    if (out / "labels" / f"{i * MOMENTS + MOMENTS - 1:06d}.json").exists():
        # Done before it was stopped.
        return 0, ""
    rng = random.Random(seed * 100003 + i)
    stage = rng.choice([1, 2])
    # Most opponents are far along.
    hall = rng.randint(6 if stage == 2 else 3, 10) if rng.random() < 0.35 else rng.randint(8, 10)
    village = village_of(hall, stage, rng)
    if rng.random() < MADE_UP:
        chosen = [None] * MOMENTS
    else:
        story = scenario(hall, village, rng)
        try:
            film = fight.play(story, i)
        except RuntimeError as e:
            return 0, str(e)
        chosen = fight.moments(film, village, rng, MOMENTS, numbered(film, story), least=1)
    return sum(battle.save(out, i * MOMENTS + k, *sample(i * MOMENTS + k, seed, hall, stage, village, moment)) for k, moment in enumerate(chosen)), ""


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--n", type=int, default=100, help="scenes")
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--start", type=int, default=0, help="the first one, to add more")
    ap.add_argument("--out", default=str(ROOT / "units/data/builder"))
    ap.add_argument("--jobs", type=int, default=2)
    a = ap.parse_args()
    out = Path(a.out).expanduser()
    battle.prepare(out, builder=True)
    with Pool(a.jobs) as p:
        done = list(p.imap_unordered(work, [(i, a.seed, out) for i in range(a.start // MOMENTS, (a.start + a.n) // MOMENTS)], chunksize=battle.CHUNK // MOMENTS))
    failed = [e for _, e in done if e]
    print(f"{a.n} scenes, {sum(n for n, _ in done)} units, in {out}. {len(failed)} battles failed: {sorted(set(failed))[:5]}")


if __name__ == "__main__":
    main()
