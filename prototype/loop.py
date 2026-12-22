"""First bot loop, a prototype on Redroid: keep the game running, clear
screens it doesn't want, collect resources, and scout bases reading their
loot. With --attack DETECTOR it farms the
first base with enough loot, otherwise it ends the search and goes home.

    python prototype/loop.py PROFILE [--cycles N] [--scouts N] [--attack DETECTOR] [--loot MIN]

Needs touchd running before the game (it starts it if missing, then restarts
the game so the game sees the touchscreen).
"""

import argparse
import json
import os
import random
import subprocess
import sys
import threading
import time
from datetime import datetime

import cv2
import numpy as np

sys.path.insert(0, os.path.dirname(__file__))
import loot  # noqa: E402
import screens  # noqa: E402
import attack  # noqa: E402
from inject import Device  # noqa: E402
from PIL import Image  # noqa: E402

from detect import Detector  # noqa: E402  (attack.py adds training/ to the path)

ADB = os.path.expanduser("~/Library/Android/sdk/platform-tools/adb")
GAME = "com.supercell.clashofclans"
ACTIVITY = GAME + "/com.supercell.titan.GameApp"
LOG = screens.RE / "loop"
REDROID = screens.REDROID
BUBBLES = {"gold": (REDROID / "f_home.png", 755, 97, 790, 130), "elixir": (REDROID / "f_home.png", 535, 282, 570, 315)}


def adb(*a, **kw):
    return subprocess.run([ADB, *a], capture_output=True, **kw)


def log(msg):
    line = f"{datetime.now():%H:%M:%S} {msg}"
    print(line, flush=True)
    with open(LOG / "loop.log", "a") as f:
        f.write(line + "\n")


def screenshot():
    """Raw RGBA screencap (fast) as a BGR image."""
    raw = adb("exec-out", "screencap").stdout
    w, h = int.from_bytes(raw[0:4], "little"), int.from_bytes(raw[4:8], "little")
    px = np.frombuffer(raw[16:16 + w * h * 4], np.uint8).reshape(h, w, 4)
    return cv2.cvtColor(px, cv2.COLOR_RGBA2BGR)


def ensure_touchd():
    if adb("shell", "su", "0", "pidof", "touchd").stdout.strip():
        return False
    log("starting touchd")
    adb("shell", "su 0 sh -c 'nohup /data/local/tmp/touchd 1280 720 --fifo /data/local/tmp/touch.fifo > /data/local/tmp/touchd.log 2>&1 &'")
    time.sleep(1.5)
    return True


def ensure_game(restart=False):
    running = adb("shell", "pidof", GAME).stdout.strip()
    if restart and running:
        adb("shell", "am", "force-stop", GAME)
        running = b""
    if not running:
        log("launching the game")
        adb("shell", "am", "start", "-n", ACTIVITY)
        time.sleep(20)


class Recorder:
    """Saves the screen several times a second during a battle, with a log of
    what was done when, to compare the simulator with real battles."""

    def __init__(self, folder, fps=5):
        self.folder = folder
        folder.mkdir(parents=True, exist_ok=True)
        self.start, self.fps, self.events, self.running = time.time(), fps, [], True
        self.thread = threading.Thread(target=self._run, daemon=True)
        self.thread.start()

    def note(self, what, **data):
        self.events.append({"t": round(time.time() - self.start, 3), "what": what, **data})

    def _run(self):
        while self.running:
            t = time.time()
            frame = screenshot()
            cv2.imwrite(str(self.folder / f"{(time.time() + t) / 2 - self.start:08.3f}.jpg"), frame, [cv2.IMWRITE_JPEG_QUALITY, 90])
            time.sleep(max(0, 1 / self.fps - (time.time() - t)))

    def stop(self):
        self.running = False
        self.thread.join()
        (self.folder / "events.json").write_text(json.dumps(self.events, indent=1))


class Bot:
    def __init__(self, profile):
        self.dev = Device(profile)
        self.anchors = screens.load()
        self.loot = loot.Reader()
        self.bubbles = {k: cv2.imread(str(f))[y0:y1, x0:x1] for k, (f, x0, y0, x1, y1) in BUBBLES.items()}
        self.rng = random.Random()
        self.unknown_since = None

    def look(self):
        """The screen, once two looks a moment apart agree (screens can be mid-fade)."""
        last = None
        for _ in range(12):
            frame = screenshot()
            screen, hit, action = screens.classify(frame, self.anchors)
            if last == screen:
                return frame, screen, hit, action
            last = screen
            time.sleep(0.25)
        return frame, screen, hit, action

    def pause(self, lo=0.4, hi=2.5):
        time.sleep(self.rng.uniform(lo, hi))

    def tap(self, x, y, w=None, h=None):
        if w is None:
            self.dev.play("tap", round(x), round(y))
        else:
            self.dev.play("tap", round(x), round(y), round(w), round(h))

    def button(self, hit, name, w=60, h=40):
        """Taps an anchor found at its center, as a button of about w by h."""
        x, y = hit[name]
        self.tap(x - w / 2, y - h / 2, w, h)

    def act(self, action):
        if action[0] == "tap":
            x, y = action[1]
            self.tap(x - 20, y - 15, 40, 30)
        elif action[0] == "back":
            adb("shell", "input", "keyevent", "4")

    def collect(self, frame):
        """Taps every full collector's bubble on screen. Returns how many."""
        h = frame.shape[0]
        found = []
        for name, tpl in self.bubbles.items():
            best = None
            # Bubbles shrink and grow with the village zoom.
            for k in np.arange(0.45, 1.2, 0.05):
                t = cv2.resize(tpl, None, fx=h / 720 * k, fy=h / 720 * k, interpolation=cv2.INTER_AREA)
                r = cv2.matchTemplate(frame, t, cv2.TM_CCOEFF_NORMED)
                if best is None or r.max() > best[0].max():
                    best = (r, t.shape[:2])
            r, (th, tw) = best
            ys, xs = np.where(r > 0.8)
            for y, x in sorted(zip(ys, xs), key=lambda p: -r[p]):
                c = (x + tw // 2, y + th // 2)
                # Skip the HUD's own resource icons along the top right.
                if c[0] > frame.shape[1] * 0.7 and c[1] < h * 0.25:
                    continue
                if all(abs(c[0] - f[0]) > tw or abs(c[1] - f[1]) > th for f, _ in found):
                    found.append((c, name))
        for (x, y), name in found:
            log(f"collect {name} at {x},{y}")
            self.tap(x - 12, y - 12, 24, 24)
            self.pause(0.3, 0.9)
        return len(found)

    def scout(self, bases, detector=None, min_loot=0, probe=False):
        """From home: search, read `bases` bases' loot, end the search. Returns
        the readings. With a detector, attacks the first base with enough loot."""
        seen = []
        # The search keeps the zoom from home, so whole bases are in view.
        h, w = screenshot().shape[:2]
        self.dev.play("pinch", w // 2, round(h * 0.45), 0.4)
        time.sleep(1.5)
        start = time.time()
        while time.time() - start < 120:
            frame, screen, hit, action = self.look()
            if screen == "home":
                self.button(hit, "battle_button", 70, 70)
            elif screen == "battle_menu":
                if "find_match" in hit:
                    self.button(hit, "find_match", 200, 60)
                else:
                    adb("shell", "input", "keyevent", "4")
            elif screen == "army_attack":
                self.button(hit, "attack_button", 160, 36)
            elif screen in ("scout", "unknown"):
                v = self.loot.feed(frame)
                if v is None:
                    time.sleep(0.1)
                    continue
                if seen and v == seen[-1]:
                    time.sleep(0.2)
                    continue
                seen.append(v)
                log(f"base {len(seen)}: " + ", ".join(f"{k} {n:,}" for k, n in v.items()))
                cv2.imwrite(str(LOG / f"base-{datetime.now():%H%M%S}.png"), frame)
                self.pause(0.8, 2.5)
                if detector and v.get("gold", 0) + v.get("elixir", 0) >= min_loot and self.attack(detector, probe=probe):
                    return seen
                frame, screen, hit, _ = self.look()
                if len(seen) < bases and "next_button" in hit:
                    self.button(hit, "next_button", 110, 45)
                    self.loot.last = None
                else:
                    self.button(hit, "end_battle", 80, 24) if "end_battle" in hit else adb("shell", "input", "keyevent", "4")
                    return seen
            elif action:
                log(f"{screen}: {action}")
                self.act(action)
            else:
                log(f"waiting on {screen}")
            self.pause(0.3, 1.0)
        log("scouting timed out")
        return seen

    def troop_cards(self, frame):
        """(left edge, troops left) of each card in the troop bar that still has
        troops. Those have a blue top, used-up ones are grey."""
        h, w = frame.shape[:2]
        y = int(h * 0.845)
        row = cv2.cvtColor(frame[y : y + max(2, h // 200)], cv2.COLOR_BGR2HSV).astype(int).mean(0)
        blue = (abs(row[:, 0] - 106) < 9) & (row[:, 1] > 120) & (row[:, 2] > 120)
        lefts, start = [], None
        for x in range(w + 1):
            on = x < w and blue[x]
            if on and start is None:
                start = x
            elif not on and start is not None:
                # The count's outline splits a card's top, so skip what belongs to the last card.
                if x - start > h * 0.03 and not (lefts and start - lefts[-1] < h * 0.12):
                    lefts.append(start)
                start = None
        return [(x, loot.count(frame, x, self.loot.T)) for x in lefts]

    def pick(self, card, h):
        """Selects a troop card."""
        self.tap(card[0] + h * 0.02, h * 0.875, h * 0.08, h * 0.08)
        self.pause(0.3, 0.8)

    def attack(self, detector, probe=False):
        """On a scouted base: plan, deploy, watch the battle, go home. A probe
        places troops one by one, each with time to act on its own."""
        t = time.time()
        stamp = f"{datetime.now():%m%d-%H%M%S}"
        for attempt in range(3):
            frame = screenshot()
            found = detector(Image.fromarray(cv2.cvtColor(frame, cv2.COLOR_BGR2RGB)), 0.5, 0.6)
            base = attack.read_base(frame, found)
            cards = self.troop_cards(frame)
            troops = [n or 1 for _, n in cards]
            waves = (attack.probe if probe else attack.plan)(base, sum(troops), self.rng) if base else []
            if not waves and base and base.buildings and attempt == 2:
                log("still no red line, attacking around the buildings")
                base = attack.around(base)
                waves = (attack.probe if probe else attack.plan)(base, sum(troops), self.rng)
            if waves and cards:
                break
            log(f"no plan: {len(found)} found, base {bool(base)}, waves {len(waves)}, cards {len(cards)}")
            cv2.imwrite(str(LOG / f"noplan-{stamp}-{attempt}.png"), frame)
            # The game doesn't always draw the red line, so look again.
            time.sleep(1)
        else:
            return False
        folder = LOG / f"battle-{stamp}"
        rec = Recorder(folder)
        cv2.imwrite(str(folder / "scout.png"), frame)
        cv2.imwrite(str(folder / "plan.png"), attack.draw(base, waves))
        g = base.grid
        rec.note("base", grid=[float(g.x), float(g.y), float(g.t)], buildings=[[b.type, b.a, b.b, b.size] for b in base.buildings], origin=list(base.origin), zone=base.state.tolist())
        log(f"{len(base.buildings)} buildings, planned in {time.time() - t:.1f} s, troops {troops}")
        h = frame.shape[0]
        left, picked = list(troops), None
        for i, wave in enumerate(waves):
            # Every wave gets its share of each troop, front troops first as in the bar.
            shares, at = [], 0
            rest = sum(len(w) for w in waves[i:])
            for k, n in enumerate(left):
                shares.append(min(n, len(wave) - sum(shares)) if k == len(left) - 1 else round(n * len(wave) / rest))
            for k, n in enumerate(shares):
                part, at = wave[at : at + n], at + n
                if not part:
                    continue
                if picked != k:
                    self.pick(cards[k], h)
                    picked = k
                left[k] -= len(part)
                spots = [round(v, 1) for p in part for v in p]
                rec.note("deploy", card=k, spots=spots, tiles=[[round(float(v), 2) for v in g.tile(*p)] for p in part])
                self.dev.play("taps", *spots)
                time.sleep(0.25 * len(part))
            self.pause(7, 9) if probe else self.pause(0.6, 1.8)
        # Anything left over goes to the best spots again.
        for card in [] if probe else self.troop_cards(screenshot()):
            log(f"{card[1]} troops left, tapping the first wave's spots again")
            self.pick(card, h)
            self.dev.play("taps", *[round(v, 1) for p in waves[0][: card[1] or 8] for v in p])
            self.pause(0.6, 1.5)
        start = time.time()
        while time.time() - start < 200:
            frame, screen, hit, action = self.look()
            if screen in ("result", "home"):
                rec.note(screen)
                rec.stop()
            if screen == "result":
                cv2.imwrite(str(folder / "result.png"), frame)
                log(f"battle over after {time.time() - start:.0f} s")
                self.pause(1.5, 4)
                self.act(action)
                return True
            if screen == "home":
                return True
            time.sleep(0.8)
        rec.stop()
        return False

    def home(self, timeout=60):
        """Gets to the home village, clearing whatever is on top."""
        start = time.time()
        while time.time() - start < timeout:
            frame, screen, hit, action = self.look()
            if screen == "home":
                self.unknown_since = None
                return frame
            if screen == "unknown":
                self.unknown_since = self.unknown_since or time.time()
                if time.time() - self.unknown_since > 3:
                    path = LOG / f"unknown-{datetime.now():%H%M%S}.png"
                    cv2.imwrite(str(path), frame)
                    log(f"unknown screen for 3 s, saved {path.name}, pressing back")
                    adb("shell", "input", "keyevent", "4")
                    self.unknown_since = None
                time.sleep(0.4)
                continue
            self.unknown_since = None
            if "close_x" in hit and screen in ("army", "army_attack"):
                self.button(hit, "close_x", 24, 24)
            elif screen in ("battle_menu", "army", "army_attack"):
                adb("shell", "input", "keyevent", "4")
            elif screen == "scout":
                self.button(hit, "end_battle", 80, 24)
            elif action:
                log(f"{screen}: {action}")
                self.act(action)
            else:
                log(f"waiting on {screen}")
            self.pause(0.4, 1.2)
        raise RuntimeError("couldn't get home")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("profile")
    ap.add_argument("--cycles", type=int, default=2)
    ap.add_argument("--scouts", type=int, default=3)
    ap.add_argument("--attack", help="detector checkpoint")
    ap.add_argument("--probe", action="store_true", help="place troops one by one, to calibrate the simulator")
    ap.add_argument("--loot", type=int, default=20000, help="least gold plus elixir to attack")
    a = ap.parse_args()
    LOG.mkdir(parents=True, exist_ok=True)
    os.environ.setdefault("ANDROID_SERIAL", "localhost:5555")
    fresh = ensure_touchd()
    ensure_game(restart=fresh)
    detector = Detector(a.attack, device="cpu") if a.attack else None
    bot = Bot(a.profile)
    for c in range(a.cycles):
        log(f"cycle {c + 1}")
        frame = bot.home()
        bot.collect(frame)
        bot.pause(1, 3)
        bot.scout(a.scouts, detector, a.loot, a.probe)
        bot.home()
        bot.pause(3, 8)
    log("done")
    bot.dev.close()


if __name__ == "__main__":
    main()
