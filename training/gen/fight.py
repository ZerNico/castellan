"""Training pictures like `gen.battle`, but of battles the simulator plays
(`crates/battle`): common armies walk, bunch up and get hurt like in real ones.

    cargo build --release -p coc-battle
    python -m gen.fight --n 10000 --out $CASTELLAN_DATA/units/train
"""

import argparse
import json
import math
import os
import random
import subprocess
import tempfile
from dataclasses import replace
from multiprocessing import Pool
from pathlib import Path

from . import battle, layout, render, units
from .assets import ROOT, building_types

PROGRAM = Path(__file__).resolve().parents[2] / "target/release/coc-battle"
# Scenes of one battle.
MOMENTS = 4
# What armies hold by Town Hall.
SPACE = (0, 20, 30, 70, 80, 135, 150, 200, 200, 220, 240, 260, 280, 300, 300, 320, 320, 320, 340, 340)
# Common armies: units with their share of the space, those in front first, and the Town Hall they need.
ARMIES = [
    (2, {"Giant": 3, "Barbarian": 2, "Archer": 2, "Goblin": 1}), (2, {"Barbarian": 1, "Archer": 1}), (2, {"Giant": 2, "Goblin": 2, "Archer": 1}),
    (3, {"Giant": 3, "Wall Breaker": 1, "Barbarian": 2, "Archer": 3}), (3, {"Barbarian": 3, "Goblin": 2, "Archer": 3}),
    (5, {"Giant": 4, "Wall Breaker": 1, "Wizard": 4, "Archer": 1}), (5, {"Balloon": 4, "Archer": 1}), (5, {"Barbarian": 2, "Wizard": 5}),
    (6, {"Giant": 4, "Wall Breaker": 1, "Healer": 2, "Wizard": 3}), (7, {"Dragon": 5, "Balloon": 1}), (7, {"Minion": 2, "Balloon": 4}), (7, {"Hog Rider": 5, "Wizard": 1}),
    (8, {"PEKKA": 3, "Wizard": 3, "Archer": 1}), (8, {"Golem": 2, "Wizard": 3, "Witch": 1, "Wall Breaker": 1}), (9, {"Golem": 2, "Valkyrie": 4, "Wizard": 1}),
    (9, {"Lava Hound": 2, "Balloon": 4, "Minion": 1}), (9, {"Golem": 2, "Witch": 4}), (9, {"Baby Dragon": 4}), (10, {"Miner": 5, "Healer": 1}), (10, {"Golem": 1, "Bowler": 4, "Healer": 1, "Wizard": 1}),
    (10, {"Miner": 2, "Hog Rider": 3, "Healer": 1}), (11, {"Electro Dragon": 5, "Balloon": 1}), (11, {"Ice Golem": 1, "PEKKA": 2, "Bowler": 3, "Wizard": 1}), (12, {"Yeti": 4, "Bowler": 2, "Healer": 1}),
    (12, {"Ice Golem": 1, "Hog Rider": 4, "Headhunter": 1}), (11, {"Super Archer": 4, "Giant": 1}), (11, {"Sneaky Goblin": 4}), (11, {"Super Barbarian": 4, "Archer": 1}), (11, {"Super Witch": 4, "Ice Golem": 1}),
    (12, {"Super Dragon": 4, "Balloon": 1}), (12, {"Inferno Dragon": 4}), (12, {"Super Bowler": 4, "Ice Golem": 1}), (12, {"Super Giant": 2, "Super Wizard": 3, "Super Wall Breaker": 1}),
    (12, {"Super Valkyrie": 4}), (12, {"Rocket Balloon": 3, "Super Minion": 2}), (12, {"Super Hog Rider": 4}), (13, {"Dragon Rider": 4, "Balloon": 1}), (14, {"Electro Titan": 3, "Healer": 1, "Archer": 1}),
    (15, {"Root Rider": 4, "Valkyrie": 2}), (16, {"Thrower": 3, "Ice Golem": 1}), (14, {"Druid": 3, "Valkyrie": 2}), (13, {"Apprentice Warden": 1, "PEKKA": 2, "Wizard": 2}), (15, {"Furnace": 3, "Golem": 1}),
]
SMALL = {"Barbarian", "Archer", "Goblin", "Wizard"}
HERO_FROM = {"Barbarian King": 7, "Archer Queen": 8, "Minion Prince": 9, "Grand Warden": 11, "Royal Champion": 13, "Dragon Duke": 15}
PETS = ("LASSI", "Mighty Yak", "Electro Owl", "Unicorn", "Frosty", "Diggy", "Poison Lizard")
SIEGE = ("Wall Wrecker", "Battle Blimp", "Stone Slammer", "Siege Barracks", "Log Launcher", "Flame Flinger", "Battle Drill")
MAGIC = ("Rage", "Rage", "Healing", "Healing", "Freeze", "Haste", "Poison", "Jump", "Invisibility", "Skeleton Spell", "Bat Spell", "Earthquake")
CASTLE = ("Archer", "Wizard", "Giant", "Balloon", "Dragon", "Baby Dragon", "Witch", "Valkyrie", "Minion", "Ice Golem", "Lava Hound", "Hog Rider", "Bowler", "Headhunter", "Electro Dragon", "Yeti")
# The simulator lets units stand on the same spot, but in recordings they're
# apart. Each gets a place of its own around it, this many tiles away.
APART = 0.3
# These come out of other units, not from the sky.
SUMMONED = ("BB Bat", "BB Drop Ship Skeleton", "BB Hog Rider")
# The simulator doesn't know them.
UNKNOWN = ("Guardian Building", "Crafting Station")


def _squad(name: str, th: int, count: int, rng) -> dict:
    """At a level that fits the Town Hall roughly."""
    levels = int(units.level_count(name))
    return {"name": name, "level": max(1, min(levels, round(levels * th / 17 * rng.uniform(0.7, 1.05)))), "count": count}


def scenario(th: int, village: list[layout.Placed], rng: random.Random) -> dict:
    """A base with defenders, and an attack on it like people play."""
    attacker = max(2, min(18, th + rng.choice([-1, 0, 0, 0, 1, 2])))
    fitting = [a for need, a in ARMIES if need <= attacker <= need + 8]
    # Small troops in groups are the hardest to tell apart.
    army = rng.choice([a for a in fitting if SMALL & set(a)] if rng.random() < 0.4 else fitting)
    whole, space = sum(army.values()), SPACE[attacker] * rng.uniform(0.6, 1)
    troops = [_squad(n, attacker, max(1, round(space * share / whole / units.units()[n].space)), rng) for n, share in army.items()]
    heroes = [n for n, first in HERO_FROM.items() if attacker >= first and rng.random() < 0.6][:4]
    pets = rng.sample(PETS, len(heroes)) if attacker >= 14 else [None] * len(heroes)
    siege = [_squad(rng.choice(SIEGE), attacker, 1, rng)] if attacker >= 12 and rng.random() < 0.6 else []
    spells = [rng.choice(MAGIC) for _ in range(rng.randint(0, min(11, attacker)))] if attacker >= 5 else []

    middle = 22.0
    zone = {(x, y) for p in village for x in range(p.x - 1, p.x + p.size + 1) for y in range(p.y - 1, p.y + p.size + 1)}

    def edge(a: float) -> tuple[float, float]:
        """Just outside the base in a direction."""
        r = next((r / 4 for r in range(120, 0, -1) if (int(middle + r / 4 * math.cos(a)), int(middle + r / 4 * math.sin(a))) in zone), 10) + rng.uniform(0.6, 2)
        return min(max(middle + r * math.cos(a), -2.8), 46.8), min(max(middle + r * math.sin(a), -2.8), 46.8)

    plan, at = [], 0
    sides = [rng.uniform(0, 2 * math.pi) for _ in range(rng.choice([1, 1, 2]))]
    for side in sides:
        for s in troops + siege + [{"name": h, "count": 1} for h in heroes]:
            count = s["count"] // len(sides) if s["count"] > 1 else int(side == sides[0])
            # From one spot to a long line, forth and back like a finger.
            width, start = rng.choice([0.05, 0.15, 0.3, 0.5]), rng.uniform(-0.1, 0.1)
            for n in range(count):
                x, y = edge(side + start + width * math.sin(n * 0.9))
                plan.append({"at": at, "do": "deploy", "unit": s["name"], "x": round(x, 2), "y": round(y, 2), "count": 1})
                at += rng.randint(80, 260)
            at += rng.randint(400, 2500)
    side = sides[0]
    for n, name in enumerate(spells):
        # Ahead of the troops, further in with time.
        k = (n + 1) / (len(spells) + 1)
        x, y = edge(side + rng.gauss(0, 0.2))
        plan.append({"at": round(at * 0.5 + 45000 * k), "do": "spell", "spell": name, "x": round(x + (middle - x) * k + rng.gauss(0, 1), 2), "y": round(y + (middle - y) * k + rng.gauss(0, 1), 2)})
    plan += [{"at": at + rng.randint(8000, 40000), "do": "ability", "unit": h} for h in heroes]

    castle = []
    if th >= 3 and rng.random() < 0.6:
        room = min(50, 5 * th)
        for name in rng.sample(CASTLE, 3):
            if n := room // units.units()[name].space // rng.choice([1, 2]):
                castle.append(_squad(name, th, n, rng))
                room -= n * units.units()[name].space
    spots = [p for p in village if not render.is_wall(p.type)]
    guards = []
    for name, first in HERO_FROM.items():
        if th >= first and rng.random() < 0.7:
            p = rng.choice(spots)
            guards.append({"name": name, "level": max(1, round(units.level_count(name) * th / 18 * rng.uniform(0.5, 1))), "x": p.x + p.size + 0.5, "y": p.y + 0.5})
    base = [{"type": p.type, "level": p.level, "x": p.x, "y": p.y, "alt": rng.random() < 0.5} for p in village if p.type not in UNKNOWN and p.level > 0]
    return {
        "base": {"buildings": base, "castle": castle, "heroes": guards, "loot": {"gold": 1e5, "elixir": 1e5, "dark": 1e3}},
        "army": {"town_hall": attacker, "troops": troops, "siege": siege, "spells": [_squad(n, attacker, spells.count(n), rng) for n in dict.fromkeys(spells)],
                 "heroes": [{"name": h, "level": max(1, round(units.level_count(h) * attacker / 18 * rng.uniform(0.6, 1))), "pet": _squad(p, attacker, 1, rng) if p else None} for h, p in zip(heroes, pets)]},
        "plan": sorted(plan, key=lambda a: a["at"]),
    }


def play(story: dict, seed: int) -> dict:
    """The simulator's recording of a battle."""
    with tempfile.TemporaryDirectory() as folder:
        file, film = Path(folder) / "in.json", Path(folder) / "out.json"
        file.write_text(json.dumps(story))
        run = subprocess.run([PROGRAM, "run", file, "--replay", film, "--seed", str(seed)], capture_output=True, text=True, env={**os.environ, "CASTELLAN_DATA": str(ROOT)})
        if run.returncode or not film.exists():
            raise RuntimeError(run.stderr.strip()[-300:])
        return json.loads(film.read_text())


def _shooter(film: dict, village: list[layout.Placed], alive: list, shot: list) -> str | None:
    """What was shot, from who stands where the shot starts."""
    x, y = shot[2:4]
    if u := min((u for u in alive if film["units"][u[0]]["defends"] != bool(shot[6]) and math.hypot(u[1] - x, u[2] - y) < 0.3), key=lambda u: math.hypot(u[1] - x, u[2] - y), default=None):
        return units.ammo(film["units"][u[0]]["name"], film["units"][u[0]]["level"])
    p = next((p for p in village if math.hypot(p.x + p.size / 2 - x, p.y + p.size / 2 - y) < 0.3), None)
    return units.ammo(p.type, p.level) if p and not shot[6] else None


def moments(film: dict, village: list[layout.Placed], rng: random.Random, n: int, cards: dict[int, int] | None = None, least: int = 3) -> list[battle.Moment]:
    """A few moments with at least some units in them, spread over the battle, each with
    how it looked about half a second before. `cards` has the camps' numbers by unit."""
    frames = film["frames"]
    good = [i for i, f in enumerate(frames) if i > 4 and len(f["units"]) >= least]
    if not good:
        return []
    chosen = [good[int((k + rng.random()) / n * len(good))] for k in range(n)]
    # Two or three frames are 0.4 or 0.6 seconds.
    pairs = [(i, i - rng.choice([2, 3])) for i in sorted(chosen)]
    wanted = {i for pair in pairs for i in pair}
    born: dict[int, int] = {}
    health: dict[int, float] = {}
    own = [(rng.gauss(0, APART), rng.gauss(0, APART)) for _ in film["units"]]
    looks: dict[tuple[str, int, bool], dict] = {}
    places = {(round(b["x"]), round(b["y"])): i for i, b in enumerate(film["buildings"])}
    types, seed, out = building_types(), rng.random(), {}

    def seen(i: int) -> battle.Moment:
        f = frames[i]
        standing, ruins, hurt = [], [], {}
        for p in village:
            h = health.get(places.get((p.x, p.y), -1), 100)
            if h > 0:
                standing.append(p)
                if h < 100 and not render.is_wall(p.type):
                    hurt[p.x, p.y] = h / 100
            elif h == 0 and not render.is_wall(p.type):
                level = next((v for v in types[p.type].levels if v.level == p.level), types[p.type].levels[0])
                ruins.append(layout.Placed("ruin", 1, p.x, p.y, p.size, level.ruin, ""))
        before = {u[0]: u for u in frames[i - 2]["units"]}
        now = [s for s in film["shots"] if s[0] <= f["t"] <= s[1]]
        fighters = []
        shots = [(kind, *s[2:6]) for s in now if (kind := _shooter(film, village, f["units"], s))]
        for u, x, y, h, after in f["units"]:
            about = film["units"][u]
            name = units.class_of(about["name"])
            if not name or h <= 0:
                continue
            was = before.get(u, (u, x, y))
            dx, dy = x - was[1], y - was[2]
            moving = math.hypot(dx, dy) > 0.06
            if moving and name in units.diggers():
                continue
            if not moving:
                # The game turns units to the middle of what they fight.
                aim = after or min(((p.x + p.size / 2, p.y + p.size / 2) for p in standing), key=lambda t: math.hypot(t[0] - x, t[1] - y), default=(22, 22))
                dx, dy = aim[0] - x, aim[1] - y
            who = f"{seed} {u}"
            # Standing defenders wait for someone.
            action = "walk" if moving else "idle" if about["defends"] and random.Random(who).random() < 0.5 else "attack"
            look = looks.setdefault((about["name"], about["level"], about["defends"]), units.look_at(about["name"], about["level"], rng))
            fighters.append({"who": who, "name": name, "look": look, "x": x + own[u][0], "y": y + own[u][1], "angle": math.atan2((dx + dy) * 0.75, dx - dy), "mine": not about["defends"],
                             "health": h / 100, "action": action, "landing": not about["defends"] and name not in SUMMONED and f["t"] - born[u] < 500, "card": (cards or {}).get(u)})
        spells = [(s["name"], s["x"], s["y"], s["radius"]) for s in film["spells"] if s["from"] <= f["t"] <= s["to"]]
        return battle.Moment(standing, ruins, hurt, fighters, spells, shots)

    for i, f in enumerate(frames):
        for u in f["units"]:
            born.setdefault(u[0], f["t"])
        health.update({b: h for b, h in f["buildings"]})
        if i in wanted:
            out[i] = seen(i)
    return [replace(out[i], earlier=out[before]) for i, before in pairs]


def work(args) -> tuple[int, str]:
    i, seed, out = args
    if (out / "labels" / f"{i * MOMENTS:06d}.json").exists():
        # Done before it was stopped.
        return 0, ""
    rng = random.Random(seed * 100003 + i)
    th = rng.choice([2, 3, 3, 4, 4, 5, 5, 6, 7, 8, 9, 10, 11, 12, 12, 13, 13, 14, 15, 16, 17, 18])
    village = layout.generate(th, rng)
    try:
        film = play(scenario(th, village, rng), i)
    except RuntimeError as e:
        return 0, str(e)
    n = 0
    for k, moment in enumerate(moments(film, village, rng, MOMENTS)):
        number = i * MOMENTS + k
        n += battle.save(out, number, *battle.sample(number, seed, th, village, moment))
    return n, ""


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--n", type=int, default=100, help="scenes")
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--out", default=str(ROOT / "units/train"))
    ap.add_argument("--jobs", type=int, default=2)
    a = ap.parse_args()
    out = Path(a.out).expanduser()
    battle.prepare(out)
    with Pool(a.jobs) as p:
        done = list(p.imap_unordered(work, [(i, a.seed, out) for i in range(a.n // MOMENTS)], chunksize=battle.CHUNK // MOMENTS))
    failed = [e for _, e in done if e]
    print(f"{a.n} scenes, {sum(n for n, _ in done)} units, in {out}. {len(failed)} battles failed: {sorted(set(failed))[:5]}")


if __name__ == "__main__":
    main()
