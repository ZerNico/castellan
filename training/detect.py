"""Finds buildings in a screenshot of any size.

The screen is cut into overlapping squares as high as the screen, so buildings
keep their shape and stay large enough. A building cut off at a square's edge
is taken from the neighboring one.
"""

import json
import os
from pathlib import Path

import numpy as np
from PIL import Image

DATA = Path(os.environ.get("CASTELLAN_DATA", Path(__file__).resolve().parents[1] / "data"))
CLASSES = DATA / "dataset/attack_coco/classes.json"


class Detector:
    def __init__(self, checkpoint: str, classes=CLASSES, device: str = "mps", size: int = 640):
        self.names = json.loads(Path(classes).read_text())
        self.size = size
        self.session = None
        if str(checkpoint).endswith(".onnx"):
            import onnxruntime

            self.session = onnxruntime.InferenceSession(str(checkpoint), providers=["CPUExecutionProvider"])
        else:
            from rfdetr import RFDETRSmall

            self.model = RFDETRSmall(pretrain_weights=str(checkpoint), num_classes=len(self.names), resolution=size, device=device)

    def _run(self, piece: Image.Image, threshold: float):
        """(box, class, score) of everything in one square piece."""
        if self.session is None:
            # Training resizes with smoothing, so this must match.
            r = self.model.predict(piece, threshold=threshold, antialias=True)
            return zip(r.xyxy.tolist(), r.class_id.tolist(), r.confidence.tolist())
        x = (np.asarray(piece, np.float32) / 255 - (0.485, 0.456, 0.406)) / (0.229, 0.224, 0.225)
        boxes, logits = self.session.run(None, {self.session.get_inputs()[0].name: x.transpose(2, 0, 1)[None].astype(np.float32)})
        scores = 1 / (1 + np.exp(-logits[0, :, : len(self.names)]))
        out = []
        for i, c in np.argwhere(scores > threshold):
            cx, cy, w, h = boxes[0, i] * self.size
            out.append(((cx - w / 2, cy - h / 2, cx + w / 2, cy + h / 2), int(c), float(scores[i, c])))
        return out

    def __call__(self, image: Image.Image, threshold: float = 0.5, side: float = 1.0, overlap: float = 0.4) -> list[tuple]:
        """[(type, score, (x0, y0, x1, y1))], best first. `side` is the square's size in screen heights.
        They overlap by more than the largest building, so each is whole in one of them."""
        w, h = image.size
        s = min(round(h * side), w, h)

        def starts(length):
            n = 1 if length <= s else 1 + -(-(length - s) // round(s * (1 - overlap)))
            return [round(i * (length - s) / max(1, n - 1)) for i in range(n)]

        found = []
        for y in starts(h):
            for x in starts(w):
                piece = image.crop((x, y, x + s, y + s)).resize((self.size, self.size), Image.BILINEAR)
                f = s / self.size
                for (x0, y0, x1, y1), c, p in self._run(piece, threshold):
                    b = (x + x0 * f, y + y0 * f, x + x1 * f, y + y1 * f)
                    m = 3 * h / 720
                    cut = (b[0] < x + m and x > 0) or (b[1] < y + m and y > 0) or (b[2] > x + s - m and x + s < w) or (b[3] > y + s - m and y + s < h)
                    found.append((cut, -p, self.names[c], b))
        # Whole ones first, then the surest. Two buildings can't share a place.
        out = []
        for cut, p, name, b in sorted(found):
            cx, cy, bw, bh = (b[0] + b[2]) / 2, (b[1] + b[3]) / 2, b[2] - b[0], b[3] - b[1]
            for _, _, o in out:
                ow, oh = o[2] - o[0], o[3] - o[1]
                near = 0.6 if cut else 0.35
                if abs(cx - (o[0] + o[2]) / 2) < near * max(bw, ow) and abs(cy - (o[1] + o[3]) / 2) < near * max(bh, oh):
                    break
            else:
                out.append((name, -p, b))
        return sorted(out, key=lambda d: -d[1])
