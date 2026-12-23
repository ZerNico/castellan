"""Follows units through a battle, from what was placed and what the unit network
finds in each picture.

The bot knows which units it placed, where and when, so nothing has to be counted
in a picture. A look only says where each of them is now, and whether it's likely
still alive. That's a probability: a unit under smoke or in a clump isn't seen and
still lives, one whose place is in plain sight and empty doesn't. Tombstones prove
too little: there's one per tile at most, and none next to buildings.
"""

import math
from dataclasses import dataclass, field

import numpy as np
from scipy.optimize import linear_sum_assignment

RATIO = 0.75


@dataclass
class Tuning:
    """Fitted to 67 single Barbarians with a known time of death, and to labeled
    pictures of two attacks. They depend on how well the network sees."""

    # A unit shows up this long after the tap, in ms.
    lands: float = 350
    # How far it can be from where it's expected, in tiles, on top of its speed.
    slack: float = 0.7
    faster: float = 1.1
    # What not finding a unit costs, compared with a doubtful match.
    alone: float = 3.5
    # How likely a living unit isn't found: where nothing moves or nothing changed,
    # next to others, and under effects. Units always move a little.
    empty: float = 0.08
    # One that was walking has only walked on, so an empty place says little.
    walking: float = 0.2
    crowded: float = 0.5
    covered: float = 0.2
    # One that digs is gone until the next building, so an empty place says next to
    # nothing. It comes back for longer, too.
    digging: float = 0.85
    dug: float = 12000
    # How likely an answer near a dead unit is wrong, where something moves and where nothing does.
    wrong: float = 0.3
    wrong_still: float = 0.6
    # Nothing is surer than this, so a few empty looks are enough.
    sure: float = 0.9
    # Units that die per second, at any time.
    dying: float = 0.03
    # Below this it's dead.
    dead: float = 0.3
    # One taken for dead comes back for this long, in ms, if something this sure
    # and moving is where it can be and nothing else explains it.
    back: float = 4000
    back_score: float = 0.45
    # Colors that differ by less haven't changed.
    changed: float = 24
    moving: float = 8
    crowd: float = 0.8


@dataclass
class Track:
    kind: str
    place: tuple[float, float]
    born: float
    seen: float
    alive: float = 1.0
    # When it was seen last, once it's taken for dead.
    died: float | None = None
    way: list[tuple[float, float, float]] = field(default_factory=list)

    @property
    def stands(self) -> bool:
        """Whether it was in one place when it was last seen, like units that fight."""
        return len(self.way) > 3 and math.dist(self.way[-1][1:], self.way[-3][1:]) < 0.5


class Tracker:
    """`grid` is where the map is on screen (x, y, tile), `speeds` how many tiles
    a second each kind of unit walks and `lifts` how far its body is above the ground.
    `diggers` walk below the ground, like Miners."""

    def __init__(self, grid, army: list[str], speeds: dict[str, float], lifts: dict[str, float], tuning: Tuning | None = None, diggers: frozenset[str] = frozenset()):
        self.grid, self.army, self.speeds, self.lifts = grid, army, speeds, lifts
        self.t = tuning or Tuning()
        self.diggers = diggers
        self.tracks: list[Track] = []
        self.waiting: list[tuple[float, str, tuple[float, float]]] = []

    def placed(self, now: float, kind: str, place: tuple[float, float]) -> None:
        self.waiting.append((now + self.t.lands, kind, place))

    def screen(self, place, kind) -> tuple[float, float]:
        """Where the body of a unit at a place on the map is."""
        x, y, tile = self.grid
        return x + (place[0] - place[1]) * tile / 2, y + (place[0] + place[1]) * tile * RATIO / 2 - self.lifts[kind] * tile

    def tile(self, x: float, y: float, kind: str) -> tuple[float, float]:
        gx, gy, tile = self.grid
        u, v = (x - gx) * 2 / tile, (y + self.lifts[kind] * tile - gy) * 2 / (tile * RATIO)
        return (v + u) / 2, (v - u) / 2

    def look(self, now: float, found: list, same: np.ndarray, still: np.ndarray, step: int = 4) -> None:
        """`found` are the network's answers: x, y, score, and how likely each unit of the
        army is. `same` and `still` say how different the picture is from before the battle,
        and from half a second ago, every `step` pixels."""
        t = self.t
        for born, kind, place in [w for w in self.waiting if w[0] <= now]:
            self.tracks.append(Track(kind, place, born, born, way=[(born, *place)]))
        self.waiting = [w for w in self.waiting if w[0] > now]
        living = [k for k in self.tracks if k.died is None]

        def at(picture, x, y):
            return float(picture[min(max(int(y / step), 0), picture.shape[0] - 1), min(max(int(x / step), 0), picture.shape[1] - 1)])

        cost = np.full((len(living), len(found) + len(living)), 1e6)
        spots = {kind: [self.tile(f[0], f[1], kind) for f in found] for kind in {k.kind for k in living}}
        for i, k in enumerate(living):
            cost[i, len(found) + i] = t.alone
            reach = t.slack + self.speeds[k.kind] * t.faster * max(0.0, now - k.seen) / 1000
            for j, f in enumerate(found):
                far = math.dist(spots[k.kind][j], k.place)
                if far < reach:
                    likely = f[3][self.army.index(k.kind)]
                    cost[i, j] = 2 * (far / reach) ** 2 - math.log(max(f[2], 0.02)) - math.log(max(likely, 0.02)) + (1.0 if at(same, f[0], f[1]) < t.changed else 0)
        matched = {i: j for i, j in zip(*linear_sum_assignment(cost)) if j < len(found)}
        for i, j in matched.items():
            k, f = living[i], found[j]
            k.place, k.seen = spots[k.kind][j], now
            quiet = at(still, f[0], f[1]) < t.moving
            wrong = t.wrong_still if quiet else t.wrong
            # A doubtful answer says less.
            hit = 0.75 * min(1.0, f[2] / 0.3)
            wrong = min(wrong, hit)
            k.alive = min(t.sure, k.alive * hit / (k.alive * hit + (1 - k.alive) * wrong))
            k.way.append((now, *k.place))
        used = set(matched.values())
        for k in [k for k in self.tracks if k.died is not None and now - k.died < (t.dug if k.kind in self.diggers else t.back)]:
            reach = t.slack + self.speeds[k.kind] * t.faster * (now - k.seen) / 1000
            for j, f in enumerate(found):
                x, y = f[:2]
                if j in used or f[2] < t.back_score or at(still, x, y) < t.moving or at(same, x, y) < t.changed or f[3][self.army.index(k.kind)] < 0.4:
                    continue
                place = self.tile(x, y, k.kind)
                if math.dist(place, k.place) < reach:
                    used.add(j)
                    k.place, k.seen, k.died, k.alive = place, now, None, 0.7
                    k.way.append((now, *place))
                    break
        near = [living[i].place for i in matched]
        for i, k in enumerate(living):
            k.alive = min(t.sure, k.alive * math.exp(-t.dying * 0.5))
            if i in matched:
                continue
            x, y = self.screen(k.place, k.kind)
            if any(math.dist(p, k.place) < t.crowd for p in near):
                miss = t.crowded
            elif k.kind in self.diggers:
                miss = t.digging
            elif not k.stands:
                miss = t.walking
            elif at(same, x, y) < t.changed or at(still, x, y) < t.moving:
                miss = t.empty
            else:
                miss = t.covered
            k.alive = k.alive * miss / (k.alive * miss + 1 - k.alive)
            if k.alive < t.dead:
                k.died = k.seen

    def count(self, kind: str | None = None) -> float:
        """How many likely live."""
        return sum(k.alive for k in self.tracks if k.died is None and kind in (None, k.kind))
