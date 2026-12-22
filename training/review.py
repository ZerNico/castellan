"""Makes review sheets for checking a detector's output by eye: the frame cut
into tiles, each building's footprint drawn and numbered, plus a legend.
Writes REVIEW_DIR/<frame>_tile<N>.png and <frame>.json (the detections).

    python review.py CHECKPOINT REVIEW_DIR FRAME... [--threshold 0.3]
"""

import argparse
import json
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

from detect import CLASSES, DATA, Detector

FONT = DATA / "assets/font/Supercell-Magic.ttf"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("checkpoint")
    ap.add_argument("out")
    ap.add_argument("frames", nargs="+")
    ap.add_argument("--threshold", type=float, default=0.3)
    ap.add_argument("--tiles", default="2x2")
    ap.add_argument("--classes", default=str(CLASSES))
    a = ap.parse_args()
    find = Detector(a.checkpoint, a.classes, "cpu")
    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    tx, ty = (int(v) for v in a.tiles.split("x"))
    font = ImageFont.truetype(str(FONT), 15)
    for f in a.frames:
        im = Image.open(f).convert("RGB")
        dets = sorted(find(im, a.threshold), key=lambda d: (d[2][1] + d[2][3], d[2][0] + d[2][2]))
        rows = [{"n": i + 1, "type": name, "score": round(s, 2), "box": [round(v, 1) for v in b]} for i, (name, s, b) in enumerate(dets)]
        stem = Path(f).stem
        (out / f"{stem}.json").write_text(json.dumps(rows, indent=1))
        W, H = im.size
        for i in range(tx * ty):
            cx, cy = i % tx, i // tx
            box = (cx * W // tx - 40, cy * H // ty - 40, (cx + 1) * W // tx + 40, (cy + 1) * H // ty + 40)
            tile = im.crop(box).resize(((box[2] - box[0]) * 2, (box[3] - box[1]) * 2), Image.LANCZOS)
            d = ImageDraw.Draw(tile)
            for r in rows:
                x0, y0, x1, y1 = r["box"]
                mx, my = (x0 + x1) / 2, (y0 + y1) / 2
                if not (box[0] <= mx < box[2] and box[1] <= my < box[3]):
                    continue
                p = lambda x, y: ((x - box[0]) * 2, (y - box[1]) * 2)
                d.polygon([p(mx, y0), p(x1, my), p(mx, y1), p(x0, my)], outline=(0, 255, 255), width=2)
                tx_, ty_ = p(mx, my)
                d.text((tx_ - 8, ty_ - 9), str(r["n"]), font=font, fill=(255, 255, 0), stroke_width=2, stroke_fill=(0, 0, 0))
            tile.save(out / f"{stem}_tile{i}.png")
        print(stem, len(rows), "detections")


if __name__ == "__main__":
    main()
