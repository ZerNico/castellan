"""Captures varied frames on Redroid for HUD extraction and model testing:
home with random pans and zooms, then scouting through bases.

    python prototype/capture_hud.py PROFILE [--home 25] [--bases 20]
"""

import argparse
import os
import random
import sys
import time

import cv2

sys.path.insert(0, os.path.dirname(__file__))
import loop  # noqa: E402

OUT = loop.LOG.parent / "screens/redroid/capture"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("profile")
    ap.add_argument("--home", type=int, default=25)
    ap.add_argument("--bases", type=int, default=20)
    a = ap.parse_args()
    os.environ.setdefault("ANDROID_SERIAL", "localhost:5555")
    (OUT / "home").mkdir(parents=True, exist_ok=True)
    (OUT / "scout").mkdir(parents=True, exist_ok=True)
    loop.LOG.mkdir(parents=True, exist_ok=True)
    bot = loop.Bot(a.profile)
    rng = random.Random()
    bot.home()
    for i in range(a.home):
        r = rng.random()
        if r < 0.3:
            bot.dev.play("pinch", rng.randint(500, 780), rng.randint(250, 450), round(rng.uniform(0.6, 1.6), 2))
        else:
            x, y = rng.randint(350, 930), rng.randint(200, 480)
            bot.dev.play("drag", x, y, x + rng.randint(-300, 300), y + rng.randint(-200, 200))
        time.sleep(1.2)
        frame, screen, _, _ = bot.look()
        if screen == "home":
            cv2.imwrite(str(OUT / "home" / f"h{i:03d}.png"), frame)
        else:
            bot.home()
    seen = 0
    start = time.time()
    while seen < a.bases and time.time() - start < 600:
        frame, screen, hit, action = bot.look()
        if screen == "home":
            bot.button(hit, "battle_button", 70, 70)
        elif screen == "battle_menu" and "find_match" in hit:
            bot.button(hit, "find_match", 200, 60)
        elif screen == "army_attack":
            bot.button(hit, "attack_button", 160, 36)
        elif screen == "scout" and "next_button" in hit:
            v = bot.loot.feed(frame)
            if v is None:
                time.sleep(0.2)
                continue
            time.sleep(rng.uniform(0.6, 1.5))
            frame = loop.screenshot()
            cv2.imwrite(str(OUT / "scout" / f"s{seen:03d}.png"), frame)
            seen += 1
            loop.log(f"captured base {seen}")
            bot.button(hit, "next_button", 110, 45)
            bot.loot.last = None
            time.sleep(1.0)
        elif action:
            bot.act(action)
        time.sleep(0.4)
    bot.home()
    bot.dev.close()


if __name__ == "__main__":
    main()
