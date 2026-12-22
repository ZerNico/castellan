"""Turns a trained checkpoint into the small file the bot ships with.

Weights are stored in 8 bits with a scale per row or filter, and widened again
when the file is loaded. So it's a quarter of the size, but still calculates in
full precision and gives the same results on every processor. Models that also
calculate in 8 bits are a little faster, but old Intel processors get them wrong.

    uv run --with "rfdetr[onnx]==1.13.2" python export.py CHECKPOINT OUT.onnx
"""

import argparse
import json
import tempfile
from pathlib import Path

import numpy as np
import onnx
from onnx import TensorProto, helper, numpy_helper

from detect import CLASSES

# Which input of an operation is a matrix worth 8 bits, and along which axis
# each part gets its own scale.
MATRICES = {"MatMul": (1, -1), "Gemm": (1, 0), "Conv": (1, 0)}
# Smaller ones aren't worth the trouble.
LEAST = 1024


def shrink(model: onnx.ModelProto) -> onnx.ModelProto:
    graph = model.graph
    axes = {}
    for node in graph.node:
        if node.op_type in MATRICES:
            at, axis = MATRICES[node.op_type]
            axes[node.input[at]] = axis
    for weight in [w for w in graph.initializer if w.data_type == TensorProto.FLOAT and np.prod(w.dims) >= LEAST]:
        name, values = weight.name, numpy_helper.to_array(weight)
        if name in axes and values.ndim >= 2:
            axis = axes[name] % values.ndim
            rest = tuple(i for i in range(values.ndim) if i != axis)
            scale = np.maximum(np.abs(values).max(rest, keepdims=True), 1e-12) / 127
            small = np.clip(np.round(values / scale), -127, 127).astype(np.int8)
            graph.initializer.append(numpy_helper.from_array(scale.reshape(-1).astype(np.float32), name + "_scale"))
            widen = helper.make_node("DequantizeLinear", [name + "_small", name + "_scale"], [name], axis=axis)
        else:
            small = values.astype(np.float16)
            widen = helper.make_node("Cast", [name + "_small"], [name], to=TensorProto.FLOAT)
        weight.CopyFrom(numpy_helper.from_array(small, name + "_small"))
        graph.node.insert(0, widen)
    onnx.checker.check_model(model)
    return model


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("checkpoint")
    ap.add_argument("out")
    ap.add_argument("--size", type=int, default=640)
    ap.add_argument("--classes", default=str(CLASSES))
    a = ap.parse_args()
    from rfdetr import RFDETRSmall

    names = json.loads(Path(a.classes).read_text())
    model = RFDETRSmall(pretrain_weights=a.checkpoint, num_classes=len(names), resolution=a.size, device="cpu")
    with tempfile.TemporaryDirectory() as folder:
        full = Path(model.export(output_dir=folder, shape=(a.size, a.size), verbose=False) or next(Path(folder).glob("*.onnx")))
        small = shrink(onnx.load(full))
        print(f"{full.stat().st_size / 1e6:.0f} MB")
    onnx.save(small, a.out)
    print(f"{Path(a.out).stat().st_size / 1e6:.0f} MB, {a.out}")


if __name__ == "__main__":
    main()
