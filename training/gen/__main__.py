"""Renders a random village: `python -m gen --th 17 --seed 1 --out data/village.png`."""

import argparse
import random

from . import layout, render


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--th", type=int, default=17)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--out", default="data/village.png")
    ap.add_argument("--scale", type=float, default=0.8, help="screen pixels per sprite pixel")
    ap.add_argument("--size", default="2100x1206")
    ap.add_argument("--scenery", default="HomeDefault")
    args = ap.parse_args()

    rng = random.Random(args.seed)
    village = layout.generate(args.th, rng)
    sc = next((s for s in render.sceneries() if s.name == args.scenery), render.sceneries()[0])
    world, labels = render.draw(village, rng, sc, scenery_frame=rng.randrange(3))
    w, h = (int(v) for v in args.size.split("x"))
    center = render.to_canvas(22, 22, sc.top)
    render.view(world, center, args.scale, w, h).convert("RGB").save(args.out)
    print(f"{len(village)} placed, {len(labels)} labeled, wrote {args.out}")


if __name__ == "__main__":
    main()
