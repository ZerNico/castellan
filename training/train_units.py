"""Trains the unit network on the pictures `gen.battle` makes.

    python train_units.py DATA OUT.pth [--epochs 12] [--init OTHER.pth]
"""

import argparse
import json
import time
from pathlib import Path

import torch

from units_net import Battles, UnitNet, loss, opened


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("data", nargs="+")
    ap.add_argument("out")
    ap.add_argument("--epochs", type=int, default=12)
    ap.add_argument("--batch", type=int, default=8)
    ap.add_argument("--lr", type=float, default=1.5e-3)
    ap.add_argument("--workers", type=int, default=2)
    ap.add_argument("--device", default="mps")
    ap.add_argument("--init", help="start from this checkpoint")
    ap.add_argument("--size", type=int, default=384, help="pixels of the pieces of pictures, a multiple of 32")
    ap.add_argument("--memory", type=float, default=4.0, help="GB the graphics card may use at most")
    ap.add_argument("--threads", type=int, help="processor cores to use without a graphics card")
    ap.add_argument("--steps", type=int, help="stop after this many, to try things out")
    a = ap.parse_args()
    if a.threads:
        torch.set_num_threads(a.threads)
    classes = json.loads((Path(a.data[0]) / "classes.json").read_text())
    if a.device == "mps":
        # It would take whatever is free otherwise, and the computer needs the rest.
        torch.mps.set_per_process_memory_fraction(a.memory * 1e9 / torch.mps.recommended_max_memory())
    net = UnitNet(len(classes))
    if a.init:
        saved = opened(a.init)
        # Parts that were built differently start anew, and what tells units apart if they're others.
        own, others = net.state_dict(), [c["name"] for c in saved["classes"]] != [c["name"] for c in classes]
        same = {k: v for k, v in saved["model"].items() if k in own and own[k].shape == v.shape and not (others and k.startswith("what.2."))}
        net.load_state_dict(same, strict=False)
        print(f"{len(same)} of {len(own)} parts from {a.init}")
    net = net.to(a.device)
    data = torch.utils.data.ConcatDataset([Battles(d, (a.size, a.size)) for d in a.data])
    loader = torch.utils.data.DataLoader(data, a.batch, shuffle=True, num_workers=a.workers, drop_last=True, persistent_workers=a.workers > 0)
    body = [p for n, p in net.named_parameters() if n.startswith("body")]
    rest = [p for n, p in net.named_parameters() if not n.startswith("body")]
    steps = a.steps or a.epochs * len(loader)
    opt = torch.optim.AdamW([{"params": body, "lr": a.lr * 0.4}, {"params": rest}], lr=a.lr, weight_decay=0.02)
    plan = torch.optim.lr_scheduler.OneCycleLR(opt, [a.lr * 0.4, a.lr], total_steps=steps + 1, pct_start=0.08)
    step, start = 0, time.time()
    seen = torch.zeros(5)
    while step < steps:
        net.train()
        for batch in loader:
            batch = [b.to(a.device) for b in batch]
            value, parts = loss(net(batch[0]), batch)
            opt.zero_grad()
            value.backward()
            torch.nn.utils.clip_grad_norm_(net.parameters(), 5)
            opt.step()
            plan.step()
            step += 1
            seen = seen * 0.98 + parts.cpu() * 0.02
            if a.device == "mps" and step % 20 == 0:
                # Otherwise it keeps gigabytes it doesn't use.
                torch.mps.empty_cache()
            if step % 50 == 0 or step == steps:
                names = ("where", "what", "whose", "health", "many")
                fair = seen / (1 - 0.98**step)
                print(f"{step}/{steps} {(time.time() - start) / 60:.1f} min  " + "  ".join(f"{n} {v:.3f}" for n, v in zip(names, fair.tolist())), flush=True)
            if step >= steps:
                break
        torch.save({"model": {k: v.cpu() for k, v in net.state_dict().items()}, "classes": classes}, a.out)


if __name__ == "__main__":
    main()
