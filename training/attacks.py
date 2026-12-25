"""Turns attacks the bot recorded with CASTELLAN_RECORD into input for the battle
simulator, together with what really happened, for `coc-battle compare`.

    python training/attacks.py ../data/loop/attack-*     # writes data/sim/attack-*/sim.json and sim.png

`data/sim/armies.json` says what's on the cards, because only counts are read
from them: {"attack-1": [[kind, name, level, left], ...]}, `left` being where the
card starts. Kinds are troop, siege, hero and spell. A name that isn't in there
uses "default". "items" has the heroes' equipment, {hero: [{"name", "level"}]}:
how long a button glows says its level. `data/sim/<recording>/fix.json` corrects the base: {"remove":
[[a, b]], "add": [[type, level, a, b]]}, walls have the type "Wall". "left": true
says that the bot ended the battle while its army still fought, "skip": [unit] that
a unit never landed, and "clock": false that the base covers the clock. "until" leaves
out everything later than that many ms, because the bot can speed up the end of a
battle. "items" replaces the ones in armies.json, and "attacker"
is the attacker's Town Hall, because below 7 heroes are weaker. "crafted"
names the crafted defense, "empty": [[a, b]] defenses without ammunition, "loaded"
those that only look like it, and "hall" the Town Hall's level if they're out of sight.

Several recordings of one base can share it: "base" in `fix.json` names the one
it's read from, and the pictures are laid over each other.

Large bases reach below the troops' cards. "hidden" in the truth says how many
buildings nobody sees, "unseen" which of the known ones never show when they fall,
and its percentage is of those in sight.

Always look at `sim.png`: one wall too few opens the whole base.
"""

import csv
import json
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import cv2
import numpy as np
from scipy.optimize import linear_sum_assignment

import loot
import verify
import zone
from fit import events, pictures
from gen.assets import MAP, building_types
from recording import OFFSET, OUT, PERCENT, Numbers, likeness, outside, patch, running, steady

# The first pictures can be blurred.
CALM = 3
# How many pictures (at 15 per second) between two looks.
LOOT, PATCHES = 8, 2
# Buttons and hints cover the base from here down until this long after landing.
BUTTONS, GONE = 495, 5000
# X-Bows and Eagle Artilleries turn all the time. Without ammunition they don't,
# and look this much like at the start for most of the time until they fall.
STILL = 0.98
# On large bases some have their middle behind the cards, the heroes' abilities
# above them or the clock, and are never seen falling.
CARDS, CLOCK = 545, (575, 40, 710, 90)
# How far from where it stands a unit destroys something, with lightning that jumps on.
REACH = 10


def speeds() -> dict[str, float]:
    """Tiles per second of every unit."""
    out = {}
    for table in ("characters", "heroes"):
        with open(f"../data/assets/tables/logic/{table}.csv", encoding="utf8", errors="replace") as file:
            for row in csv.DictReader(file):
                if row["Name"] and row["Speed"].isdigit():
                    out[row["Name"]] = int(row["Speed"]) / 100
    return out


def on_top(first, other) -> tuple[float, float, float]:
    """Zoom and shift that put `first` over `other`, pictures of the same base."""
    find = cv2.ORB_create(4000)
    mask = np.zeros(first.shape[:2], np.uint8)
    mask[60:560, 170:980] = 255
    (k0, d0), (k1, d1) = (find.detectAndCompute(cv2.cvtColor(f, cv2.COLOR_BGR2GRAY), mask) for f in (first, other))
    pairs = cv2.BFMatcher(cv2.NORM_HAMMING, True).match(d0, d1)
    a, b = np.float32([k0[p.queryIdx].pt for p in pairs]), np.float32([k1[p.trainIdx].pt for p in pairs])
    m, sure = cv2.estimateAffinePartial2D(a, b, ransacReprojThreshold=2)
    if sure.sum() < 200:
        raise ValueError("the pictures don't show the same base")
    return float(m[0, 0]), float(m[0, 2]), float(m[1, 2])


def settled(image, grid, found, kinds=("Archer Tower", "Cannon", "Air Defense")):
    """The grid, moved if it clearly doesn't fit the picture. In a challenge the
    bot's is up to 12 pixels too low, and then no level can be read."""
    towers = [f for f in found if f[0] in kinds and 60 < grid.screen(*f[1:])[1] < 470][:9]
    image, middle = image.astype(np.float32), grid.tile(640, 300)

    def off(t, up, aside=0):
        there = zone.Grid(0, 0, t).screen(*middle)
        moved = zone.Grid(640 - there[0] + aside, 300 - there[1] - up, t)
        matches = [verify.best_match(image, moved, [k], a, b, 0) for k, a, b in towers]
        return float(np.median([m.rest if m else 9.0 for m in matches])), moved

    best = off(grid.t, 0) if towers else (0, grid)
    if best[0] < 0.6:
        return grid
    for size, ups in ((1, range(-16, 17, 4)), (0.99, range(-16, 17, 4)), (1.01, range(-16, 17, 4))):
        best = min([best, *(off(grid.t * size, up) for up in ups)], key=lambda o: o[0])
    size, height = best[1].t, 300 - best[1].screen(*middle)[1]
    around = ((size * s, height + up, aside) for s in (0.995, 1, 1.005) for up in (-2, 0, 2) for aside in (-2, 0, 2))
    return min([best, *(off(*one) for one in around)], key=lambda o: o[0])[1]


def base_of(folder: Path, fix: dict):
    """(grid, {(a, b): (type, level, leftover)}, {(a, b): (level, leftover)}, notes),
    kept in base.json because it takes seconds."""
    keep = OUT / folder.name / "base.json"
    if keep.exists() and keep.stat().st_mtime > Path(verify.__file__).stat().st_mtime:
        grid, buildings, walls, notes = json.loads(keep.read_text())
        return zone.Grid(*grid), {tuple(k): tuple(v) for k, v in buildings}, {tuple(k): tuple(v) for k, v in walls}, notes
    base, _ = events(folder)
    grid = zone.Grid(*base["grid"])
    image = pictures(folder, {CALM})[CALM]
    found = [(k, a, b) for k, a, b, _ in base["buildings"]]
    grid = settled(image, grid, found)
    state, origin, _ = zone.zone_map(image, grid, [(a, b, n) for _, a, b, n in base["buildings"]])
    matches = verify.levels(image, grid, found)
    hall = next((m.level for m in matches if m and m.type == "Town Hall" and m.rest < 0.6), 99)
    walls, why = verify.ring(image, grid, found, matches, state, origin, hall)
    buildings = {(a, b): (k, m.level if m else None, round(m.rest, 2) if m else 9.0) for (k, a, b), m in zip(found, matches)}
    walls = {t: (level, round(rest, 2)) for t, (level, rest) in walls.items()}
    notes = [f"{t[0]},{t[1]} {reason}" for t, reason in why.items() if reason in ("hidden", "weak")]
    keep.parent.mkdir(parents=True, exist_ok=True)
    keep.write_text(json.dumps([[float(v) for v in (grid.x, grid.y, grid.t)], list(buildings.items()), list(walls.items()), notes]))
    return grid, buildings, walls, notes


def watch(folder: Path, cards, places, grid) -> dict:
    """Everything that's read from the video, one picture at a time: counts on
    the cards, percent and loot over time, and how each place looked."""
    times = [int(t) for t in (folder / "pictures.txt").read_text().split()]
    video = cv2.VideoCapture(str(folder / "battle.h264"))
    numbers, seen = None, {"counts": [], "percent": [], "loot": [], "running": [], "looks": [], "at": []}
    for i, t in enumerate(times):
        if not video.grab():
            break
        # Counts and percent change at any time, all else can wait.
        frame = video.retrieve()[1]
        if numbers is None:
            numbers = Numbers(frame)
        gray = loot.gray(frame)
        if any(c is None or c > 0 for c in (seen["counts"][-1][1:] if seen["counts"] else [None])) and i > CALM:
            seen["counts"].append([t, *(numbers.number(gray, (left + 40, 584, left + 96, 622), 1.32, 0.62) for left in cards)])
        if i % 2 == 0:
            seen["percent"].append((t, numbers.number(gray, PERCENT, 1.72, 0.72)))
        if i % LOOT == 0:
            # Challenges have no loot.
            seen["loot"].append((t, numbers.read(frame)[0] if numbers.layout else []))
            seen["running"].append((t, frame[40:72, 575:710].copy()))
        if i % PATCHES == 0:
            seen["at"].append(t)
            seen["looks"].append([patch(frame, grid, a, b, n) for a, b, n in places])
    seen["rows"] = list(numbers.layout.rows) if numbers.layout else []
    return seen


def drops(series, start: int) -> list[int]:
    """When a card's count went down, once per unit."""
    series = [(t, n) for t, n in series if n is not None and n <= start]
    # A 10 can look like a 1 for a while. Counts never rise, so take the falling
    # series that most readings agree with, and leave out the others.
    values = sorted({n for _, n in series} | {start}, reverse=True)
    agree, came = np.zeros(len(values)), []
    for _, n in series:
        best = np.maximum.accumulate(agree)
        came.append([int(np.argmax(agree[: k + 1])) for k in range(len(values))])
        agree = best + [v == n for v in values]
    k, clean = int(np.argmax(agree)), []
    for (t, n), back in zip(reversed(series), reversed(came)):
        if values[k] == n:
            clean.append((t, n))
        k = back[k]
    out, before = [], (series[0][0], start)
    for t, n in reversed(clean):
        # Several between two pictures share the time evenly.
        for k in range(before[1] - n):
            out.append(t if before[1] - n == 1 else before[0] + (t - before[0]) * (k + 1) // (before[1] - n))
        before = (t, n)
    return out


def changed(looks, at, k) -> tuple[float, int]:
    """How alike place `k` is before and after, and when it changed for good."""
    first, last = (np.median([row[k] for row in rows], 0) for rows in (looks[1:4], looks[-5:]))
    gone = [likeness(row[k], last) > likeness(row[k], first) for row in looks]
    score = np.cumsum([0] + [-1 if g else 1 for g in gone])
    return likeness(first, last), at[min(int(score.argmax()), len(at) - 1)]


def stands(looks, at, k, shows=0) -> np.ndarray:
    """How much place `k` looks like it still stands in each picture, from -2 to
    2: like at the start, and not like the ruins at the end. Dragons and spells
    cover things for a while, so one look alone says little. What only `shows`
    later stands until then."""
    later = int(np.searchsorted(at, shows))
    if not looks[1][k].size or later > len(looks) - 30:
        return np.full(len(looks), 1.5)
    if later > 1:
        return np.concatenate([np.full(later, 1.5), stands(looks[later:], at[later:], k)])
    first, last = (np.median([row[k] for row in rows], 0) for rows in (looks[1:13], looks[-12:]))
    before, after = (np.array([likeness(row[k], look) for row in looks]) for look in (first, last))
    seen = np.clip((before - 0.5) * 4, -1, 1) + np.clip((before - after) * 3, -1, 1)
    # Everything stands at the start, also what's hard to see.
    early = max(6, int((at - at[0] < min(5000, (at[-1] - at[0]) / 5)).sum()))
    return np.clip(seen - min(2.0, float(np.median(seen[:early]))) + 1.5, -2, 2)


def suits(sight, times, marks, total: int) -> np.ndarray:
    """How badly each building suits each moment something fell, [moment, building]. `sight` is what
    `stands` says about every building. A hidden one takes a moment when nothing in sight falls."""
    count = len(sight)
    # Ruins look more or less like the building did, so everything is measured
    # between how it was and how it ends, 1 is standing and 0 fallen.
    fallen_look = np.minimum(np.median(sight[:, -12:], 1), 1.15)[:, None]
    up = np.clip((sight - fallen_look) / (1.5 - fallen_look), -0.3, 1.2)
    cost = np.zeros((len(marks), total))
    for n, mark in enumerate(marks):
        after, near = times >= mark - 60, abs(times - mark)
        around = lambda look, far: (look * (near < far)).sum(1) / max(1, (near < far).sum())
        scaled = np.where(after, 2 * up - 1, 0).mean(1) + around(np.where(after, 4 * up - 2, 2 - 4 * up), 700)
        # What never falls only shows in the plain look.
        plain = np.where(after, 2 * sight, 0).mean(1) + around(np.where(after, sight, -sight), 1500)
        cost[n, :count] = scaled + plain / 2
    return cost


def read(folder: Path) -> str:
    cv2.setNumThreads(1)
    out = OUT / folder.name
    out.mkdir(parents=True, exist_ok=True)
    fix = json.loads((out / "fix.json").read_text()) if (out / "fix.json").exists() else {}
    armies = json.loads((OUT / "armies.json").read_text())
    cards = armies.get(folder.name, armies["default"])
    noted, done = events(folder)
    mine = zone.Grid(*noted["grid"])
    image = pictures(folder, {CALM})[CALM]
    if "base" in fix:
        other = folder.parent / fix["base"]
        their_fix = OUT / other.name / "fix.json"
        # Only what's about the base, not in which order it fell.
        theirs = json.loads(their_fix.read_text()) if their_fix.exists() else {}
        fix |= {k: v for k, v in theirs.items() if k in ("remove", "add")}
        grid, buildings, walls, notes = base_of(other, fix)
        zoom, dx, dy = on_top(pictures(other, {CALM})[CALM], image)
        grid = zone.Grid(grid.x * zoom + dx, grid.y * zoom + dy, grid.t * zoom)
    else:
        grid, buildings, walls, notes = base_of(folder, fix)
    removed = {tuple(t) for t in fix.get("remove", [])}
    added = {(a, b): (k, level) for k, level, a, b in fix.get("add", [])}
    # A Clan Castle in ruins isn't a target and doesn't count.
    buildings = {t: v for t, v in buildings.items() if t not in removed and not (v[1] == 0 and v[2] < 0.6)}
    buildings |= {t: (*v, 0.0) for t, v in added.items() if v[0] != "Wall"}
    # The best match of a whole sprite says little about levels that look alike.
    most = next((v[1] for v in buildings.values() if v[0] == "Town Hall" and v[2] < 0.6), 99)
    for t, (k, level, rest) in buildings.items():
        if level and rest < 9 and t not in added:
            better = verify.closer_level(image, grid, k, level, *t, most)
            if better != level:
                notes.append(f"{k} {t} level {better} instead of {level}")
                buildings[t] = (k, better, rest)
    # What `hidden.py` saw later on, like Teslas.
    late_ones = json.loads((out / "hidden.json").read_text()) if (out / "hidden.json").exists() else []
    shows = {(a, b): t for _, _, a, b, t in late_ones}
    buildings |= {(a, b): (k, level, 0.0) for k, level, a, b, _ in late_ones if (a, b) not in removed}
    walls = {t: v for t, v in walls.items() if t not in removed and t not in shows} | {t: (v[1], 0.0) for t, v in added.items() if v[0] == "Wall"}
    # Villagers and towers can look a bit like a weak wall. The limits are from
    # looking at 52 doubtful ones.
    def is_wall(a, b, level, rest):
        beside = [walls[t][0] for t in ((a + i, b + j) for i in (-1, 0, 1) for j in (-1, 0, 1) if i or j) if t in walls]
        if not beside:
            return rest < 0.4
        weaker = min(beside) - level
        return rest < (0.55 if weaker <= 0 else 0.36 if weaker == 1 else 0.3)

    wrong = [t for t, (level, rest) in walls.items() if not is_wall(*t, level, rest)]
    walls = {t: v for t, v in walls.items() if t not in wrong}
    notes += [f"{a},{b} no wall" for a, b in wrong]
    kinds = building_types()
    places = [(a, b, kinds[v[0]].size) for (a, b), v in buildings.items()] + [(a, b, 1) for a, b in walls]
    # Places at the rim of the picture can't be watched.
    places = [p if patch(image, grid, *p).size and min(grid.screen(p[0], p[1])) > 20 else None for p in places]
    watched = [i for i, p in enumerate(places) if p]
    seen = watch(folder, [c[3] for c in cards], [places[i] for i in watched], grid)

    # When what landed. Notes are written after a whole group was tapped, so the
    # counts say it better. Heroes and sieges have none, they land as late after
    # their note as the last of a group.
    lands, late = {}, []
    over = max((t for t, p in seen["percent"] if p is not None), default=0)
    # Buildings hide walls behind them, but not once they're ruins. One missing
    # tile opens a ring, so look again at the end where walls could go on.
    stamps = [int(t) for t in (folder / "pictures.txt").read_text().split()]
    ends = pictures(folder, {int(np.searchsorted(stamps, over - before)) for before in (3000, 2000, 1000)}).values()
    taken = {(a + i, b + j) for (a, b), v in buildings.items() for i in range(kinds[v[0]].size) for j in range(kinds[v[0]].size)}
    for t, v in verify.more_walls(list(ends), grid, walls, taken | removed).items():
        walls[t] = v
        notes.append(f"{t[0]},{t[1]} wall seen at the end")
    for n, (kind, name, _, _) in enumerate(cards):
        if kind in ("troop", "spell"):
            series = [(row[0], row[n + 1]) for row in seen["counts"] if row[0] <= over]
            values = [v for _, v in series[:12] if v]
            lands[name] = drops(series, max(set(values), key=lambda v: (values.count(v), -v))) if values else []
    plan = []
    for e in done:
        if e["unit"] in fix.get("skip", []):
            continue
        name, spots = e["unit"], e.get("on") or [None]
        counted = lands.get(name, [])
        if e["what"] == "place" and counted:
            # The bot tries places with one unit first, and some don't take it.
            if len(spots) == 1 and counted[0] > e["at"] + 900:
                notes.append(f"{name} at {e['at']} didn't land")
                continue
            here, lands[name] = counted[: len(spots)], counted[len(spots) :]
            if len(here) == len(spots):
                late.append(here[-1] - e["at"])
            else:
                notes.append(f"{name} at {e['at']}: {len(here)} landed, {len(spots)} tapped")
        else:
            here = [t for t in counted if abs(t - e["at"] - 300) < 700][:1] if e["what"] == "spell" else []
        # Without a count it's as late after the note as the others.
        plan += [(t, e["what"], name, spot) for t, spot in zip(here + [None] * len(spots), spots)]
        plan[len(plan) - len(spots) :] = [(e["at"], w + "?", u, s) if t is None else (t, w, u, s) for t, w, u, s in plan[len(plan) - len(spots) :]]
    late = [t for t in late if 0 <= t < 700]
    delay = int(np.median(late)) if late else 230
    plan = sorted(((t + delay, w[:-1], u, s) if w.endswith("?") else (t, w, u, s) for t, w, u, s in plan), key=lambda p: p[0])
    zero = plan[0][0]

    # The end: the clock jumps to 0, or everything is destroyed.
    since = lambda t: (t - zero) / 1000
    still = [(t, since(t) > 2 and not clock_runs(clock, since(t))) for t, clock in seen["running"]]
    # Lightning darkens the picture for a moment, so it has to last 2 s.
    stops = [t for i, (t, stopped) in enumerate(still) if stopped and all(s for _, s in still[i : i + 4])]
    # Goblin maps have no clock. There it's over when the percentage is gone.
    timed = len(stops) < 0.7 * len(seen["running"]) and fix.get("clock", True)
    end = stops[0] if stops and timed else max(t for t, p in seen["percent"] if p is not None)
    if "until" in fix:
        end = min(end, zero + fix["until"])
    # Before the battle the price of the next base stands there. It says 0% first.
    begins = next((t for t, p in seen["percent"] if p == 0 and t > zero - 500), zero)
    percent = steady([(t, p if p is not None and p <= 100 else None) for t, p in seen["percent"] if begins <= t <= end], True)
    if percent and percent[-1][1] == 100:
        end = percent[-1][0]
    amounts = [steady([(t, have[i]) for t, have in seen["loot"] if t <= end], False) for i in range(len(seen["rows"]))]

    # What fell when. The percentage says the moment, the look says which.
    count = len(buildings)
    upto = sum(t <= end for t in seen["at"])
    looks, at = seen["looks"][:upto], seen["at"][:upto]
    # Only walls need this. Every third look is enough for them.
    changes = {i: changed(looks[::3], at[::3], k) for k, i in enumerate(watched) if i >= count}
    steps = [(zero, 0)] + [p for p in percent if p[1] > 0]
    # Some buildings can be hidden below the troops' cards. The percentages say how
    # many there are: only with the right number all of them fit.
    fits = lambda total: all(any(-(-100 * n // total) == p for n in range(total + 1)) for _, p in steps)
    total = next((n for n in range(count, count + count // 3 + 1) if fits(n)), count) if len(steps) > 10 else count
    if total > count:
        notes.append(f"{total - count} of {total} buildings are hidden")
    fallen = lambda p: next((n for n in range(total + 1) if -(-100 * n // total) == p), round(p * total / 100))
    marks = [t for (_, p), (t, q) in zip(steps, steps[1:]) for _ in range(fallen(q) - fallen(p))]
    odd = [p for _, p in steps if -(-100 * fallen(p) // total) != p]
    if odd:
        notes.append(f"{odd}% fit no whole building out of {total}")

    # Each moment gets the building that looks best as standing until then and as
    # ruins from then on, compared with standing to the end, and what happens
    # right around it counts most. Against 13 attacks read by eye 15 of 169
    # are wrong, and times are 0.13 s off.
    times, paces = np.array(at), speeds()
    low = [grid.screen(a + n / 2, b + n / 2)[1] + 0.21 * grid.t * n for a, b, n in ((*t, kinds[v[0]].size) for t, v in buildings.items())]
    covered = [zero + GONE if y > BUTTONS else 0 for y in low]
    sight = np.full((count, upto), 1.5)
    for k, i in enumerate(watched):
        if i < count:
            sight[i] = stands(looks, times, k, max(covered[i], shows.get(list(buildings)[i], 0)))
    cost = suits(sight, times, marks, total)
    # Who gets hit by lightning still stands, and often falls from it.
    bolts = json.loads((out / "bolts.json").read_text()) if (out / "bolts.json").exists() else {"order": [], "hits": []}
    ids = list(buildings)
    if bolts["hits"]:
        a0, b0 = bolts["shift"]
        for at, x, y in bolts["hits"]:
            if (x - a0, y - b0) in buildings:
                late = np.array(marks) - zero - at
                cost[:, ids.index((x - a0, y - b0))] += np.where(late < -200, 1.5, np.where(late < 350, -0.7, 0))
    # Nothing falls where nobody can be yet. Spells and abilities change that.
    first = next((t for t, what, *_ in plan if what in ("spell", "ability")), end)
    landed = [(t, grid.tile(*mine.screen(*spot)), paces.get(unit, 4)) for t, what, unit, spot in plan if what not in ("spell", "ability")]
    for n, mark in enumerate(marks):
        for j, (a, b) in enumerate(buildings) if mark < first else ():
            half = kinds[buildings[a, b][0]].size / 2
            if all(np.hypot(x - a - half, y - b - half) > pace * (mark - t) / 1000 + REACH for t, (x, y), pace in landed if t < mark):
                cost[n, j] += 5
    # What nobody sees is like a hidden one.
    middles = [grid.screen(a + kinds[v[0]].size / 2, b + kinds[v[0]].size / 2) for (a, b), v in buildings.items()]
    clock = lambda x, y: CLOCK[0] < x < CLOCK[2] and CLOCK[1] < y < CLOCK[3]
    unseen = [j for j, at in enumerate(middles) if at[1] > CARDS or clock(*at)] if total > count else []
    cost[:, unseen] = 0
    # If all others are in sight, what's behind the clock gets what's left over.
    if timed and total == count:
        cost[:, [j for j, at in enumerate(middles) if clock(*at)]] = 0
    rows, columns = linear_sum_assignment(cost)
    destroyed = [(marks[i], int(j)) for i, j in zip(rows, columns) if j < count and j not in unseen]
    for i, j in zip(rows, columns):
        if j < count and j not in unseen and cost[i, j] > 0:
            notes.append(f"unsure: {buildings[ids[j]][0]} {ids[j]} at {since(marks[i]):.1f}")
    if "fell" in fix:
        destroyed = [(t, ids.index(tuple(k))) for t, k in zip(marks, fix["fell"])]
    fell, still = {j: t for t, j in destroyed}, {}
    for k, i in enumerate(watched):
        if i < count and buildings[ids[i]][0] in ("X-Bow", "Eagle Artillery") and looks[1][k].size:
            until = max(30, int(np.searchsorted(times, fell.get(i, end))))
            first = np.median([row[k] for row in looks[1:7]], 0)
            still[ids[i]] = float(np.median([likeness(row[k], first) for row in looks[:until]]))
    broken = [(changes[i][1], i) for i in range(count, len(places)) if i in changes and changes[i][0] < 0.5]

    solid = [(*t, kinds[v[0]].size) for t, v in buildings.items()] + [(*t, 1) for t in walls]

    # The usual place on the map is only good to a tile or two.
    shift = []
    for axis in (0, 1):
        spans = [(t[axis] + OFFSET[axis], t[axis] + OFFSET[axis] + t[2]) for t in solid]
        low, high = min(v for v, _ in spans), max(v for _, v in spans)
        if high - low > MAP:
            # A wall can be misread outside of the map, buildings can't.
            low, high = min(v for v, _ in spans[:count]), max(v for _, v in spans[:count])
        shift.append(OFFSET[axis] - min(low, 0) - max(high - MAP, 0))
    to_map = lambda a, b: (round(a + shift[0], 2), round(b + shift[1], 2))
    placed = [{"type": k, "level": max(1, level or 1), **dict(zip("xy", to_map(*t)))} for t, (k, level, _) in buildings.items()]
    exact = image.astype(np.float32)
    hall = fix.get("hall") or next((p["level"] for p in placed if p["type"] == "Town Hall"), 1)
    for p, (at, (k, level, _)) in zip(placed, buildings.items()):
        p |= verify.settings(exact, grid, k, level, *at)
        if list(at) in fix.get("empty", []) or (still.get(at, 0) > STILL and list(at) not in fix.get("loaded", [])):
            p["empty"] = True
        if k == "Crafting Station":
            p["type"] = fix.get("crafted", p["type"])
        if k == "Crafting Station" and p["type"] != k:
            # Its modules' levels can't be seen. Each Town Hall from 11 on allows one more.
            p["level"] = min(10, max(1, hall - 10))
    inside = lambda t: all(0 <= v < MAP for v in to_map(*t))
    placed += [{"type": "Wall", "level": level, **dict(zip("xy", to_map(*t)))} for t, (level, _) in walls.items() if inside(t)]
    for p in placed:
        p["x"], p["y"] = int(p["x"]), int(p["y"])
    # Lightning takes buildings in the table's order on goblin maps. In other
    # bases it's what `bolts.py` saw.
    if not timed and fix.get("clock", True):
        table = list(kinds)
        ranks = {(p["x"], p["y"]): (table.index(p["type"]) + p["x"] / 100) / len(table) for p in placed[:count] if p["type"] in kinds}
    else:
        saw = bolts["order"]
        ranks = {tuple(at): (n + 0.5) / len(saw) for n, at in enumerate(saw)}
    for p in placed[:count]:
        if (p["x"], p["y"]) in ranks:
            p["order"] = round(ranks[p["x"], p["y"]], 4)
    actions = []
    for t, what, unit, spot in plan:
        ms = max(0, t - zero)
        if what == "ability":
            actions.append({"at": ms, "do": "ability", "unit": unit})
            continue
        # The bot's grid can be a little off, but it's where it tapped on screen.
        a, b = grid.tile(*mine.screen(*spot))
        if what == "spell":
            actions.append({"at": ms, "do": "spell", "spell": unit, **dict(zip("xy", to_map(a, b)))})
        else:
            a, b = outside((a, b), solid)
            # Who's put outside of the map lands at its rim.
            at = [min(max(v, -2.9), MAP + 2.9) for v in to_map(a, b)]
            actions.append({"at": ms, "do": "deploy", "unit": unit, **dict(zip("xy", at))})
    used = lambda name: sum(name == a.get("unit", a.get("spell")) and a["do"] != "ability" for a in actions)
    army = {"troops": [], "spells": [], "heroes": [], "siege": []}
    if "attacker" in fix:
        army["town_hall"] = fix["attacker"]
    for kind, name, level, *_ in cards:
        if kind == "hero" and used(name):
            items = (fix.get("items") or armies.get("items", {})).get(name)
            army["heroes"].append({"name": name, "level": level} | ({"items": items} if items else {}))
        elif used(name):
            army[{"troop": "troops", "spell": "spells", "siege": "siege"}[kind]].append({"name": name, "level": level, "count": used(name)})
    first = lambda s: s[0][1] if s else 0
    truth = {
        # Of the buildings in sight, because the simulator knows no others.
        "percent": -(-100 * len(destroyed) // (count - len(unseen))) if total > count else percent[-1][1] if percent else 0,
        "hidden": total - count,
        "unseen": unseen,
        "end": end - zero,
        "left": fix.get("left", False) or end == zero + fix.get("until", -1),
        "taken": {k: [[t - zero, first(s) - v] for t, v in s] for k, s in zip(seen["rows"], amounts)},
        "destroyed": [[t - zero, j] for t, j in destroyed],
        "walls": sorted([t - zero, i] for t, i in broken),
    }
    result = {"base": {"buildings": placed, "loot": {k: first(s) for k, s in zip(seen["rows"], amounts)}}, "army": army, "plan": actions, "truth": truth}
    if "heroes" in fix:
        # Read by eye: name, level and the tile in base.json's numbers.
        result["base"]["heroes"] = [{"name": n, "level": level, **dict(zip("xy", to_map(a, b)))} for n, level, a, b in fix["heroes"]]
    if "castle" in fix:
        result["base"]["castle"] = [{"name": n, "level": level, "count": c} for n, level, c in fix["castle"]]
    # Where things are in the video, to compare it by eye.
    result |= {"zero": zero, "grid": [float(v) for v in (grid.x, grid.y, grid.t)], "shift": shift}
    (out / "sim.json").write_text(json.dumps(result))
    draw(out / "sim.png", image, grid, buildings, walls, destroyed, {ids_ - count for _, ids_ in broken}, [(grid.tile(*mine.screen(*s)), u) for _, w, u, s in plan if s], since)
    fallen_names = ", ".join(f"{buildings[ids[j]][0]} {since(t):.1f}" for t, j in destroyed)
    odd_levels = [f"{k} {t} level {level} leftover {rest}" for t, (k, level, rest) in buildings.items() if rest > 0.8]
    return "\n  ".join([f"{folder.name}: {count} buildings, {len(walls)} walls ({len(broken)} broken), {truth['percent']}%, ends {since(end):.1f}, delay {delay}", fallen_names, *odd_levels, *notes])


def clock_runs(crop, since) -> bool:
    """`recording.running` on the part of the picture with the clock."""
    frame = np.zeros((72, 710, 3), np.uint8)
    frame[40:72, 575:710] = crop
    return running(frame, since)


def draw(file, image, grid, buildings, walls, destroyed, broken, taps, since):
    s = 2
    im = cv2.resize(image, None, fx=s, fy=s, interpolation=cv2.INTER_CUBIC)

    def outline(a, b, n, color):
        p = np.array([grid.screen(a + i, b + j) for i, j in ((0, 0), (n, 0), (n, n), (0, n))]) * s
        cv2.polylines(im, [np.rint(p).astype(int)], True, color, 1, cv2.LINE_AA)

    def write(text, x, y, color=(255, 255, 255)):
        for c, w in (((0, 0, 0), 3), (color, 1)):
            cv2.putText(im, text, (int(x), int(y)), 0, 0.5, c, w, cv2.LINE_AA)

    for i, t in enumerate(walls):
        outline(*t, 1, (0, 0, 255) if i in broken else (255, 0, 255))
    when = {j: since(t) for t, j in destroyed}
    for j, ((a, b), (k, level, _)) in enumerate(buildings.items()):
        n = building_types()[k].size
        outline(a, b, n, (0, 0, 255) if j in when else (255, 255, 0))
        x, y = grid.screen(a + n / 2, b + n / 2)
        write(f"{level} {when[j]:.1f}s" if j in when else str(level), x * s - 20, y * s + 8)
    for (a, b), unit in taps:
        x, y = grid.screen(a, b)
        write(unit[:2], x * s, y * s, (0, 255, 255))
    cv2.imwrite(str(file), im[100:1160])


if __name__ == "__main__":
    # Two at a time, the simulator shares the computer with other things.
    with ProcessPoolExecutor(2) as pool:
        for line in pool.map(read, [Path(a) for a in sys.argv[1:] if a != "-v"]):
            print(line, flush=True)
