"""Trains RF-DETR Small (Apache-2.0) on the COCO dataset from to_coco.py.

    python train.py DATA OUT [--epochs 30] [--resolution 640] [--batch 8]
"""

import argparse
import json
from pathlib import Path

import torch
from rfdetr import RFDETRSmall


def grow(checkpoint: str, names: list[str], out: Path) -> str:
    """The checkpoint with rows for more classes, so it keeps what it knows. New
    ones start like their namesake of the home village, or like the average."""
    saved = torch.load(checkpoint, map_location="cpu", weights_only=False)
    old = list(saved["args"]["class_names"])
    if old == names:
        return checkpoint
    assert names[: len(old)] == old, "classes may only be added at the end"
    for key, value in saved["model"].items():
        if "class_embed" in key:
            known = value[: len(old)]
            new = [known[old.index(n)] if (n := name.removeprefix("BB ")) in old else known.mean(0) for name in names[len(old) :]]
            saved["model"][key] = torch.cat([known, torch.stack(new), value[len(old) :]])
    saved["args"]["class_names"] = names
    path = out / "init.pth"
    out.mkdir(parents=True, exist_ok=True)
    torch.save({k: v for k, v in saved.items() if k in ("model", "args", "model_name", "model_config", "rfdetr_version")}, path)
    return str(path)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("data")
    ap.add_argument("out")
    ap.add_argument("--epochs", type=int, default=30)
    ap.add_argument("--resolution", type=int, default=640)
    ap.add_argument("--batch", type=int, default=8)
    ap.add_argument("--workers", type=int, default=3)
    ap.add_argument("--accum", type=int, default=2)
    ap.add_argument("--lr", type=float, default=2e-4)
    ap.add_argument("--init", help="start from this checkpoint, which may know fewer classes")
    ap.add_argument("--resume", action="store_true", help="go on after the last finished epoch in OUT")
    a = ap.parse_args()
    names = json.loads((Path(a.data) / "classes.json").read_text())
    start = {"pretrain_weights": grow(a.init, names, Path(a.out)), "num_classes": len(names)} if a.init else {}
    model = RFDETRSmall(resolution=a.resolution, **start)
    more = {"resume": str(Path(a.out) / "last.ckpt")} if a.resume else {}
    model.train(**more, dataset_dir=a.data, output_dir=a.out, epochs=a.epochs, batch_size=a.batch, grad_accum_steps=a.accum, num_workers=a.workers,
                expanded_scales=False, multi_scale=False, pad_targets_to=128,
                # The game never shows mirrored buildings, and to_coco.py already varies the zoom.
                aug_config={}, scale_jitter=False,
                lr=a.lr, lr_scheduler="cosine", early_stopping=True, early_stopping_patience=6, progress_bar="tqdm", tensorboard=False,
                checkpoint_interval=5)


if __name__ == "__main__":
    main()
