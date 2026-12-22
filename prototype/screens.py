"""Recognizes the game screen from fixed UI anchors, no trained model.

Each anchor is a small template cut from a real frame (1280x570 recording)
and searched for in a region around where the game puts it. The region is
generous so phones with a display cutout, which push the HUD inward, still
match.

    python prototype/screens.py build FRAMES_DIR     # cut anchor templates
    python prototype/screens.py label FRAMES_DIR     # label every frame, JSON out
"""

import os
import json
import sys
from pathlib import Path

import cv2
import numpy as np

H = 570  # height of the frames the anchors were cut from

RE = Path(os.environ.get("COC_DATA", Path(__file__).resolve().parents[1] / "data"))
STORE = RE / "templates/anchors.npz"
REDROID = RE / "screens/redroid/test"
LOOTBOX = RE / "screens/lootbox"
# name: (source frame, x0, y0, x1, y1) in 1280x570 pixels, or with an absolute
# path, in that frame's own pixels (its height is read from the file).
ANCHORS = {
    "reload_game": (REDROID / "f_inactive.png", 270, 380, 440, 420),
    "find_match": (REDROID / "f_battlemenu.png", 123, 489, 411, 580),
    "attack_button": (REDROID / "f_army_attack.png", 1013, 617, 1250, 664),
    "battle_button": ("f_0005.png", 100, 462, 198, 556),
    "build_button": ("f_0005.png", 1086, 462, 1180, 556),
    # Magnifier and "Next" only: the cost under it changes with Town Hall level.
    "next_button": (REDROID / "f_scout.png", 1064, 466, 1269, 502),
    "end_battle": ("f_0245.png", 98, 408, 210, 440),
    "surrender": ("f_0259.png", 98, 409, 212, 443),
    "return_home": ("f_0174.png", 578, 466, 705, 518),
    "close_x": ("f_0030.png", 902, 75, 940, 109),
    "overall_damage": ("f_0259.png", 1045, 393, 1170, 414),
    "war_return_home": ("f_0105.png", 98, 457, 198, 556),
    "my_army_tab": ("f_0237.png", 250, 33, 400, 60),
    "okay_button": ("f_0012.png", 593, 452, 712, 505),
    "welcome_title": ("f_0012.png", 474, 44, 806, 84),
    "pick_reward": ("f_0168.png", 470, 78, 810, 114),
    "reward_info": ("f_0224.png", 783, 78, 870, 160),
    "hoggy_bank": ("f_0043.png", 941, 6, 1114, 80),
    "multiplayer_tab": ("f_0241.png", 19, 19, 205, 70),
    "chest_skip": (LOOTBOX / "1-closed.png", 1160, 634, 1228, 668),
    # The bowl on the table, there from the start and while the box opens.
    "chest_table": (LOOTBOX / "1-closed.png", 1084, 284, 1262, 402),
    "chest_yes": (LOOTBOX / "2-skip-1s.png", 660, 412, 900, 516),
    "claim": (LOOTBOX / "6-star-bonus.png", 622, 545, 704, 583),
}
# Where to look, as fractions of width and height (x0, y0, x1, y1).
REGIONS = {
    "reload_game": (0.1, 0.45, 0.6, 0.7),
    "find_match": (0.0, 0.55, 0.45, 0.95),
    "attack_button": (0.65, 0.7, 1.0, 1.0),
    "battle_button": (0.0, 0.7, 0.3, 1.0),
    "build_button": (0.75, 0.7, 1.0, 1.0),
    "next_button": (0.7, 0.55, 1.0, 0.85),
    "end_battle": (0.0, 0.6, 0.3, 0.85),
    "surrender": (0.0, 0.6, 0.3, 0.85),
    "return_home": (0.35, 0.7, 0.65, 1.0),
    "close_x": (0.0, 0.0, 1.0, 0.6),
    "overall_damage": (0.7, 0.55, 1.0, 0.85),
    "war_return_home": (0.0, 0.7, 0.3, 1.0),
    "my_army_tab": (0.05, 0.0, 0.5, 0.25),
    "okay_button": (0.3, 0.6, 0.7, 1.0),
    "welcome_title": (0.25, 0.0, 0.75, 0.25),
    "pick_reward": (0.25, 0.0, 0.75, 0.35),
    "reward_info": (0.5, 0.0, 0.8, 0.4),
    "hoggy_bank": (0.6, 0.0, 1.0, 0.25),
    "multiplayer_tab": (0.0, 0.0, 0.3, 0.25),
    "chest_skip": (0.8, 0.8, 1.0, 1.0),
    "chest_table": (0.75, 0.3, 1.0, 0.65),
    "chest_yes": (0.45, 0.5, 0.75, 0.8),
    "claim": (0.35, 0.6, 0.7, 0.95),
}
# The UI doesn't scale exactly with screen height: a 16:9 screen draws it 5%
# larger than a 20:9 one. Searching a few scales covers that; a bot can lock
# in the device's scale after the first good match.
UI = (0.95, 1.0, 1.05, 1.1)
# Close buttons also come in a few sizes (dialogs, shop, season pass, hero panel).
SCALES = {"close_x": tuple(round(u * k, 3) for u in UI for k in (0.8, 1.0, 1.25, 1.5))}
MIN = {"close_x": 0.8}
DEFAULT_MIN = 0.75


def build(folder):
    out = {}
    for name, (f, x0, y0, x1, y1) in ANCHORS.items():
        im = cv2.imread(str(Path(folder) / f))
        out[name] = im[y0:y1, x0:x1]
        out[name + "@h"] = np.array(im.shape[0])
    np.savez(STORE, **out)
    print("anchors:", ", ".join(out))


def load():
    z = np.load(STORE)
    return {k: (z[k], int(z[k + "@h"])) for k in z.files if not k.endswith("@h")}


def find(frame, tpl, region, scales=(1.0,), src_h=H):
    """Best match score and center (in frame pixels) of an anchor cut from a
    frame `src_h` pixels tall."""
    h, w = frame.shape[:2]
    x0, y0, x1, y1 = int(region[0] * w), int(region[1] * h), int(region[2] * w), int(region[3] * h)
    roi = frame[y0:y1, x0:x1]
    best = (0.0, None)
    for k in scales:
        s = h / src_h * k
        t = cv2.resize(tpl, None, fx=s, fy=s, interpolation=cv2.INTER_AREA if s < 1 else cv2.INTER_LINEAR) if s != 1 else tpl
        if roi.shape[0] < t.shape[0] or roi.shape[1] < t.shape[1]:
            continue
        r = cv2.matchTemplate(roi, t, cv2.TM_CCOEFF_NORMED)
        _, v, _, (mx, my) = cv2.minMaxLoc(r)
        if v > best[0]:
            best = (float(v), (x0 + mx + t.shape[1] // 2, y0 + my + t.shape[0] // 2))
    return best


def classify(frame, anchors):
    """Screen name, the anchors that matched, and what to do to get past it:
    ("tap", (x, y)), ("back",) for Android's back key, or None to wait or
    let the bot decide."""
    hit = {}
    for name, (tpl, src_h) in anchors.items():
        v, at = find(frame, tpl, REGIONS[name], SCALES.get(name, UI), src_h)
        if v >= MIN.get(name, DEFAULT_MIN):
            hit[name] = at
    h, w = frame.shape[:2]
    # Specific screens first, then any dialog with a close button.
    # A chest opens after four taps, one for each rolling pin below it. Skip only
    # shows up much later, asks once, and still gives what's in it.
    if "chest_yes" in hit:
        return "chest", hit, ("tap", hit["chest_yes"])
    if "claim" in hit:
        return "star_bonus", hit, ("tap", hit["claim"])
    if "chest_table" in hit:
        return "chest", hit, ("tap", (int(w * 0.49), int(h * 0.5)))
    if "chest_skip" in hit:
        return "chest", hit, ("tap", hit["chest_skip"])
    if "reload_game" in hit:
        return "inactive", hit, ("tap", hit["reload_game"])
    if "attack_button" in hit:
        return "army_attack", hit, None
    if "my_army_tab" in hit:
        return "army", hit, None
    if "welcome_title" in hit and "okay_button" in hit:
        return "welcome_back", hit, ("tap", hit["okay_button"])
    if "hoggy_bank" in hit:
        # The season pass's own X is often scrolled away, back always works.
        return "season_pass", hit, ("back",)
    if "close_x" in hit:
        return "popup", hit, ("tap", hit["close_x"])
    if "multiplayer_tab" in hit or "find_match" in hit:
        return "battle_menu", hit, None
    if "return_home" in hit:
        return "result", hit, ("tap", hit["return_home"])
    if "war_return_home" in hit:
        return "clan_war", hit, ("tap", hit["war_return_home"])
    if "overall_damage" in hit or "surrender" in hit:
        return ("battle_pick_reward" if "pick_reward" in hit else "battle"), hit, None
    if "reward_info" in hit and len(hit) == 1:
        # A reward being unwrapped on its own screen, any tap moves on.
        return "reward_reveal", hit, ("tap", (w // 2, int(h * 0.8)))
    # End Battle shows through the clouds before Next does.
    if "end_battle" in hit:
        return "scout", hit, None
    if "battle_button" in hit and "build_button" in hit:
        return "home", hit, None
    return "unknown", hit, None


def label(folder):
    anchors = load()
    out = []
    for f in sorted(Path(folder).glob("f_*.png")):
        screen, hit, action = classify(cv2.imread(str(f)), anchors)
        out.append({"frame": f.name, "screen": screen, "anchors": sorted(hit), "action": action})
    json.dump(out, sys.stdout)


if __name__ == "__main__":
    {"build": build, "label": label}[sys.argv[1]](sys.argv[2])
