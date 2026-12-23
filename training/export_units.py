"""Turns a trained unit network into the small file the bot would ship with.
What each class is called, how far above the ground its body is in tiles, and
whether it flies is inside the file.

    uv run --with onnx --with onnxscript --with onnxruntime python export_units.py CHECKPOINT OUT.onnx
"""

import json
import sys
import tempfile
from pathlib import Path

import onnx
import torch

from export import shrink
from units_net import load


def main():
    net, classes = load(sys.argv[1])
    height, width = torch.export.Dim("height", min=4, max=64), torch.export.Dim("width", min=4, max=96)
    with tempfile.TemporaryDirectory() as folder:
        path = Path(folder) / "units.onnx"
        torch.onnx.export(net, (torch.zeros(1, 9, 576, 1280),), str(path), input_names=["image"], output_names=["where", "what", "more"],
                          dynamic_shapes={"x": {2: 32 * height, 3: 32 * width}}, dynamo=True, external_data=False)
        model = shrink(onnx.load(path))
    # The exporter notes where in the code each step came from, with paths of this computer.
    for part in [*model.graph.node, *model.graph.value_info, *model.graph.initializer, *model.graph.input, *model.graph.output]:
        del part.metadata_props[:]
        part.doc_string = ""
    onnx.helper.set_model_props(model, {"classes": json.dumps(classes)})
    onnx.save(model, sys.argv[2])
    print(f"{Path(sys.argv[2]).stat().st_size / 1e6:.1f} MB")


if __name__ == "__main__":
    main()
