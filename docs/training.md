# Training

The bot has four models: for each village one for buildings and one for units in battles. They're on [Hugging Face](https://huggingface.co/castellan-bot/vision), and the bot downloads them. You only need this to make better ones.

They're trained on generated pictures. `cargo run --release -p coc-assets -- setup` exports what's needed for that, see [assets.md](assets.md). A graphics card or an Apple processor helps a lot.

From `training/`, with `uv run`:

- `python -m gen.models`: draws the 3D Guardians, heroes and pets as sprites. Once after `coc-assets setup`.
- `python -m gen --th 12 --scenery Summer`: one village as an image.
- `python -m gen.attack --n 5000 --out ../data/dataset/attack`: a labeled dataset.
- `python to_coco.py SRC OUT`, then `python train.py DATA OUT`: train the detector.
- `python score.py CHECKPOINT`: score it on the hand-checked real frames. `--only hard --side 0.7` for the Town Hall 12 to 17 bases. Takes `.pth` and `.onnx` files.
- `uv run --with "rfdetr[onnx]==1.13.2" python export.py CHECKPOINT OUT.onnx`: the small file the Rust detector runs.
- `python -m gen.battle --n 12000 --out ../data/units/data/train`: battles with every unit labeled, see `docs/units.md`.
- `python -m gen.fight --n 12000 --out ../data/units/data/fight`: the same from battles the simulator plays. Build `coc-battle` first.
- `python -m gen.builder --n 12000 --out ../data/units/data/builder`: the same for the Builder Base. Its heroes are drawn by `gen.models`, too.
- `python score_follow.py MODEL.onnx`: scores following units through labeled battles of the Builder Base. Build the example `follow` first.
- `python real_units.py MODEL.onnx --out ../data/units/data/real RECORDING...`: training pictures from recorded attacks. Needs `onnxruntime`, and `cargo build --release -p coc-bot --example follow` first.
- `python train_units.py DATA OUT.pth`: train the unit network. `python score_units.py OUT.pth` scores it on hand-labeled real frames, `export_units.py` makes the small ONNX file.
- `python fit.py ../data/loop/attack-*`: how close drawn units are to the ones in recordings.
- `python attacks.py ../data/loop/attack-*`: read attacks recorded with `CASTELLAN_RECORD` for the battle simulator's `compare`, into `data/sim`. `recording.py` does it for the older `battle-*`.
- `python probes.py ../data/loop/battle-*`: read what single troops did, after `recording.py`, for the simulator's `probes`.

To use a new model, put its size and checksum into `crates/assets/src/models.rs`.
