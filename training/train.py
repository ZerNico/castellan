"""Trains RF-DETR Small (Apache-2.0) on the COCO dataset from to_coco.py.

    python train.py DATA OUT [--epochs 30] [--resolution 640] [--batch 8]
"""

import argparse

from rfdetr import RFDETRSmall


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
    ap.add_argument("--init", help="start from this checkpoint (same classes)")
    a = ap.parse_args()
    model = RFDETRSmall(resolution=a.resolution, **({"pretrain_weights": a.init} if a.init else {}))
    model.train(dataset_dir=a.data, output_dir=a.out, epochs=a.epochs, batch_size=a.batch, grad_accum_steps=a.accum, num_workers=a.workers,
                expanded_scales=False, multi_scale=False, pad_targets_to=128,
                # The game never shows mirrored buildings, and to_coco.py already varies the zoom.
                aug_config={}, scale_jitter=False,
                lr=a.lr, lr_scheduler="cosine", early_stopping=True, early_stopping_patience=6, progress_bar="tqdm", tensorboard=False,
                checkpoint_interval=5)


if __name__ == "__main__":
    main()
