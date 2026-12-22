"""Converts the generator's output into the COCO layout RF-DETR reads:
OUT/{train,valid}/_annotations.coco.json plus the images.

Each image is cut into square pieces, like detect.py does: the whole height or a
bit less, so buildings keep their shape and size.

Walls are left out: at scouting zoom they're a few pixels each and there can
be hundreds, more than the detector has slots for.

    python to_coco.py SRC OUT [--valid 0.05] [--crops 2]
"""

import argparse
import json
import random
from multiprocessing import Pool
from pathlib import Path

from PIL import Image, ImageEnhance

SKIP = {"Wall", "BB Wall"}


def cut(src: Path, label: Path, out: Path, crops: int, size: int, cat: dict) -> list:
    """Saves square pieces of one image, returns their names and boxes."""
    meta = json.loads(label.read_text())
    im = Image.open(src / "images" / (label.stem + ".jpg")).convert("RGB")
    rng = random.Random(label.stem)
    w, h = im.size
    done = []
    for k in range(crops):
        side = round(h * rng.uniform(0.78, 1.0))
        x, y = rng.randint(0, w - side), rng.randint(0, h - side)
        f = size / side
        boxes = []
        for lb in meta["labels"]:
            if lb["type"] in SKIP:
                continue
            x0, y0, x1, y1 = lb["box"]
            area = (x1 - x0) * (y1 - y0)
            x0, y0, x1, y1 = max(x, x0), max(y, y0), min(x + side, x1), min(y + side, y1)
            if x1 <= x0 or y1 <= y0 or (x1 - x0) * (y1 - y0) < 0.35 * area:
                continue
            boxes.append((cat[lb["type"]], [(x0 - x) * f, (y0 - y) * f, (x1 - x) * f, (y1 - y) * f]))
        piece = im.crop((x, y, x + side, y + side)).resize((size, size), Image.BILINEAR)
        piece = ImageEnhance.Brightness(piece).enhance(rng.uniform(0.88, 1.12))
        piece = ImageEnhance.Color(piece).enhance(rng.uniform(0.85, 1.15))
        name = f"{label.stem}_{k}.jpg"
        piece.save(out / name, quality=92)
        done.append((name, boxes))
    return done


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("src")
    ap.add_argument("out")
    ap.add_argument("--valid", type=float, default=0.05)
    ap.add_argument("--crops", type=int, default=2)
    ap.add_argument("--size", type=int, default=640)
    a = ap.parse_args()
    src, out = Path(a.src).expanduser(), Path(a.out).expanduser()
    names = [n for n in json.loads((src / "classes.json").read_text()) if n not in SKIP]
    cat = {n: i for i, n in enumerate(names)}
    files = sorted((src / "labels").glob("*.json"))
    random.Random(0).shuffle(files)
    n_valid = max(1, int(len(files) * a.valid))
    for split, chunk in (("valid", files[:n_valid]), ("train", files[n_valid:])):
        d = out / split
        d.mkdir(parents=True, exist_ok=True)
        with Pool() as p:
            parts = p.starmap(cut, [(src, f, d, a.crops, a.size, cat) for f in chunk], chunksize=8)
        images, anns = [], []
        for name, boxes in (x for part in parts for x in part):
            iid = len(images)
            images.append({"id": iid, "file_name": name, "width": a.size, "height": a.size})
            for c, (x0, y0, x1, y1) in boxes:
                anns.append({"id": len(anns), "image_id": iid, "category_id": c,
                             "bbox": [x0, y0, x1 - x0, y1 - y0], "area": (x1 - x0) * (y1 - y0), "iscrowd": 0})
        coco = {"images": images, "annotations": anns, "categories": [{"id": i, "name": n, "supercategory": "building"} for i, n in enumerate(names)]}
        (d / "_annotations.coco.json").write_text(json.dumps(coco))
        print(split, len(images), "images", len(anns), "boxes")
    (out / "classes.json").write_text(json.dumps(names))


if __name__ == "__main__":
    main()
