"""The network that finds units in a battle, and how its answers are read.

It sees three pictures: now, about half a second ago, and before the battle.
What moved or is new stands out, even in a crowd. It's a small backbone (MobileNetV3, BSD licensed) with maps instead of boxes:
one says where units are, at half the picture's size so clumps come apart.
Others, at a quarter, say for each place which unit it is, whose, how healthy,
and how many there are.
"""

import json
from pathlib import Path

import cv2
import numpy as np
import torch
import torch.nn.functional as F
from torch import nn
from torchvision.models import MobileNet_V3_Large_Weights, mobilenet_v3_large

MEAN, SPREAD = np.array([0.485, 0.456, 0.406], np.float32), np.array([0.229, 0.224, 0.225], np.float32)
# Tiles are shown to the network at most this wide, in pixels. Never enlarged.
WIDEST = 36
# Pictures have to be a multiple of this.
STRIDE = 32


def block(a: int, b: int) -> nn.Sequential:
    """A cheap 3x3 convolution: each channel by itself, then all of them mixed."""
    return nn.Sequential(nn.Conv2d(a, a, 3, 1, 1, groups=a, bias=False), nn.BatchNorm2d(a), nn.Conv2d(a, b, 1, bias=False), nn.BatchNorm2d(b), nn.Hardswish())


def widened(weight: torch.Tensor) -> torch.Tensor:
    """The first layer of a network for one picture, for three. At first it
    doesn't care about the two others, so it answers the same."""
    return torch.cat([weight, torch.zeros_like(weight), torch.zeros_like(weight)], 1) if weight.shape[1] == 3 else weight


class UnitNet(nn.Module):
    # Where the backbone's features of each size end, and their channels.
    LEVELS = ((3, 24), (6, 40), (12, 112), (15, 160))

    def __init__(self, classes: int, width: int = 56, pretrained: bool = True):
        super().__init__()
        full = mobilenet_v3_large(weights=MobileNet_V3_Large_Weights.IMAGENET1K_V2 if pretrained else None)
        see = full.features[0][0]
        full.features[0][0] = nn.Conv2d(9, see.out_channels, 3, 2, 1, bias=False)
        full.features[0][0].weight = nn.Parameter(widened(see.weight.detach()))
        self.body = nn.ModuleList()
        start = 0
        for end, _ in self.LEVELS:
            self.body.append(full.features[start : end + 1])
            start = end + 1
        self.side = nn.ModuleList(nn.Conv2d(c, width, 1) for _, c in self.LEVELS)
        self.join = nn.ModuleList(nn.Sequential(block(width, width), block(width, width)) for _ in self.LEVELS[:-1])
        self.where = nn.Sequential(block(width, width), nn.Conv2d(width, 4, 1), nn.PixelShuffle(2))
        self.what = nn.Sequential(block(width, 144), block(144, 144), nn.Conv2d(144, classes, 1))
        # Whose, health, and how many, as the logarithm.
        self.more = nn.Sequential(block(width, width), nn.Conv2d(width, 3, 1))
        nn.init.constant_(self.where[1].bias, -4.6)
        nn.init.constant_(self.more[1].bias, 0)

    def forward(self, x):
        now, earlier, before = x.split(3, 1)
        # What changed says more than the other pictures themselves.
        x = torch.cat([now, now - earlier, now - before], 1)
        found = []
        for part in self.body:
            x = part(x)
            found.append(x)
        x = self.side[-1](found[-1])
        for i in range(len(self.join) - 1, -1, -1):
            x = self.join[i](self.side[i](found[i]) + F.interpolate(x, scale_factor=2.0, mode="nearest"))
        return self.where(x), self.what(x), self.more(x)


def opened(checkpoint: str) -> dict:
    """What a training saved, also of a network for one picture."""
    saved = torch.load(checkpoint, map_location="cpu", weights_only=True)
    saved["model"]["body.0.0.0.weight"] = widened(saved["model"]["body.0.0.0.weight"])
    return saved


def load(checkpoint: str, device="cpu") -> tuple[UnitNet, list[dict]]:
    saved = opened(checkpoint)
    net = UnitNet(len(saved["classes"]), pretrained=False)
    net.load_state_dict(saved["model"])
    return net.to(device).eval(), saved["classes"]


def prepared(image: np.ndarray, tile: float, earlier: np.ndarray | None = None, before: np.ndarray | None = None) -> tuple[np.ndarray, float]:
    """RGB pictures as input, and how much they were shrunk. Without the others
    nothing seems to have changed."""
    small = min(1.0, WIDEST / tile)
    h, w = (int(v * small) for v in image.shape[:2])
    out = []
    for im in (image, image if earlier is None else earlier, image if before is None else before):
        if small < 1:
            im = cv2.resize(im, (w, h), interpolation=cv2.INTER_AREA)
        x = (im.astype(np.float32) / 255 - MEAN) / SPREAD
        out.append(np.pad(x, ((0, -h % STRIDE), (0, -w % STRIDE), (0, 0))))
    return np.dstack(out).transpose(2, 0, 1)[None], small


def read(where, what, more, threshold: float, near: np.ndarray, allowed: np.ndarray | None = None) -> list[tuple]:
    """[(score, x, y, class, class score, mine, health)] in input pixels, from one
    picture's maps. `near` is how close two units of a class can be told apart,
    in input pixels. `allowed` says which classes can be there at all."""
    p = 1 / (1 + np.exp(-where[0]))
    top = cv2.dilate(p, np.ones((3, 3), np.uint8))
    ys, xs = np.nonzero((p == top) & (p > threshold))
    out = []
    for y, x in zip(ys, xs):
        # Between the pixels, from how high the neighbors are.
        around = p[max(0, y - 1) : y + 2, max(0, x - 1) : x + 2]
        gy, gx = np.mgrid[max(0, y - 1) : max(0, y - 1) + around.shape[0], max(0, x - 1) : max(0, x - 1) + around.shape[1]]
        cy, cx = (gy * around).sum() / around.sum(), (gx * around).sum() / around.sum()
        i, j = min(y // 2, what.shape[1] - 1), min(x // 2, what.shape[2] - 1)
        logits = what[:, i, j].copy()
        if allowed is not None:
            logits[~allowed] = -1e9
        sure = np.exp(logits - logits.max())
        sure /= sure.sum()
        c = int(sure.argmax())
        out.append((float(p[y, x]), float(cx * 2 + 1), float(cy * 2 + 1), c, float(sure[c]), float(1 / (1 + np.exp(-more[0, i, j]))), float(1 / (1 + np.exp(-more[1, i, j])))))
    kept: list[tuple] = []
    for f in sorted(out, reverse=True):
        # A large unit can have several peaks.
        if all(f[3] != o[3] or np.hypot(f[1] - o[1], f[2] - o[2]) > near[f[3]] for o in kept):
            kept.append(f)
    return kept


class Battles(torch.utils.data.Dataset):
    """Pieces of the pictures `gen.battle` makes, in other sizes and colors."""

    def __init__(self, folder: str, size: tuple[int, int] = (448, 448), vary: bool = True):
        self.images = sorted((Path(folder) / "images").glob("*.jpg"))
        self.size, self.vary = size, vary
        self.sizes = [c["size"] for c in json.loads((Path(folder) / "classes.json").read_text())]

    def __len__(self):
        return len(self.images)

    def __getitem__(self, i):
        cv2.setNumThreads(1)
        path = self.images[i]
        rng = np.random.default_rng(None if self.vary else i)
        meta = json.loads((path.parents[1] / "labels" / f"{path.stem}.json").read_text())
        im, earlier, before = (cv2.cvtColor(cv2.imread(str(path.parents[1] / d / path.name)), cv2.COLOR_BGR2RGB) for d in ("images", "earlier", "before"))
        if self.vary and rng.random() < 0.05:
            # The first look at a battle has none from earlier.
            earlier = im
        units = meta["units"]
        h, w = self.size
        zoom = float(np.clip(rng.uniform(0.85, 1.2), 20 / meta["tile"], 40 / meta["tile"])) if self.vary else 1.0
        iw, ih = im.shape[1] * zoom, im.shape[0] * zoom
        # Mostly around a unit.
        if units and rng.random() < 0.85:
            u = units[rng.integers(len(units))]["at"]
            cx, cy = u[0] * zoom + rng.uniform(-0.45, 0.45) * w, u[1] * zoom + rng.uniform(-0.45, 0.45) * h
        else:
            cx, cy = rng.uniform(0, iw), rng.uniform(0, ih)
        x0, y0 = np.clip(cx - w / 2, 0, max(0, iw - w)), np.clip(cy - h / 2, 0, max(0, ih - h))
        flip = self.vary and rng.random() < 0.5
        m = np.array([[zoom, 0, -x0], [0, zoom, -y0]], np.float32)
        if flip:
            m = np.array([[-zoom, 0, w - 1 + x0], [0, zoom, -y0]], np.float32)
        x = np.dstack([cv2.warpAffine(v, m, (w, h), flags=cv2.INTER_LINEAR) for v in (im, earlier, before)]).astype(np.float32) / 255
        if self.vary:
            # The same on all three, because they come from the same screen.
            x = x * np.tile(rng.uniform(0.93, 1.07, 3), 3).astype(np.float32) * rng.uniform(0.85, 1.12)
            if rng.random() < 0.3:
                x = (x - x.mean()) * rng.uniform(0.8, 1.2) + x.mean()
            if rng.random() < 0.3:
                x = x + rng.normal(0, rng.uniform(0.005, 0.025), x.shape).astype(np.float32)
        x = (np.clip(x, 0, 1).astype(np.float32) - np.tile(MEAN, 3)) / np.tile(SPREAD, 3)

        heat, weight = np.zeros((h // 2, w // 2), np.float32), np.ones((h // 2, w // 2), np.float32)
        many = np.zeros((h // 4, w // 4), np.float32)
        kind = np.full((h // 4, w // 4), -1, np.int64)
        more, known = np.zeros((2, h // 4, w // 4), np.float32), np.zeros((h // 4, w // 4), np.float32)
        # The best seen ones last, so they win a shared place.
        for u in sorted(units, key=lambda u: u["visible"]):
            ux, uy = (m @ np.array([u["at"][0], u["at"][1], 1])).tolist()
            if not (0 <= ux < w and 0 <= uy < h):
                continue
            px, py = int(ux / 2), int(uy / 2)
            # The middle of a large unit can't be told as exactly.
            soft = min(max(1.1, 0.08 * self.sizes[u["class"]] * meta["tile"] * zoom), 3)
            r = int(4 * soft)
            ys, xs = slice(max(0, py - r), py + r + 1), slice(max(0, px - r), px + r + 1)
            if u["visible"] < 0.2:
                # Nobody can tell, so any answer is fine.
                weight[ys, xs] = 0
                continue
            gy, gx = np.mgrid[ys.start : min(ys.stop, h // 2), xs.start : min(xs.stop, w // 2)]
            heat[ys, xs] = np.maximum(heat[ys, xs], np.exp(-((gx - px) ** 2 + (gy - py) ** 2) / (2 * soft**2)))
            qx, qy = int(ux / 4), int(uy / 4)
            many[qy, qx] += 1
            for dy, dx in ((-1, 0), (1, 0), (0, -1), (0, 1), (0, 0)):
                yy, xx = qy + dy, qx + dx
                if 0 <= yy < h // 4 and 0 <= xx < w // 4 and ((dy, dx) == (0, 0) or known[yy, xx] < 1):
                    kind[yy, xx], known[yy, xx] = u["class"], 1 if (dy, dx) == (0, 0) else 0.3
                    # Nobody knows the health of real units.
                    more[:, yy, xx] = u["mine"], -1 if u["health"] is None else u["health"]
        weight[heat == 1] = 1
        return x.transpose(2, 0, 1), heat, weight, many, kind, more, known


def loss(out, batch):
    where, what, more = out
    _, heat, weight, many, kind, facts, known = batch
    p = where[:, 0]
    good, bad = F.logsigmoid(p), F.logsigmoid(-p)
    s = p.sigmoid()
    n = (heat == 1).sum().clamp(min=1)
    # Like CenterNet: pixels near a unit count less as mistakes.
    a = -(torch.where(heat == 1, (1 - s) ** 2 * good, (1 - heat) ** 4 * s**2 * bad) * weight).sum() / n
    total = known.sum().clamp(min=1)
    b = (F.cross_entropy(what, kind.clamp(min=0), reduction="none", label_smoothing=0.02) * known).sum() / total
    c = (F.binary_cross_entropy_with_logits(more[:, 0], facts[:, 0], reduction="none") * known).sum() / total
    health = known * (facts[:, 1] >= 0)
    d = (F.binary_cross_entropy_with_logits(more[:, 1], facts[:, 1].clamp(min=0), reduction="none") * health).sum() / health.sum().clamp(min=1)
    e = F.poisson_nll_loss(more[:, 2] - 5, many, log_input=True, reduction="sum") / n
    return a + 0.7 * b + 0.3 * c + 0.4 * d + 0.1 * e, torch.stack([a, b, c, d, e]).detach()
