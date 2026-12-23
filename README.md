# coc-bot

A Clash of Clans bot that plays through the screen: it reads frames, finds buildings, and answers with human-like touches.

## Layout

- `crates/game`: what the others share, like frames, the tile grid and buildings.
- `crates/vision`: from a frame to facts: buildings (`detector`), the tile grid, where troops can't land (`zone`), numbers, buttons (`words`), troop cards and which unit is on them (`units`).
- `crates/device`: screenshots, touches and apps on an Android device, through adb.
- `crates/bot`: farms (`farm`): searches, plans the attack (`plan`), plays it and comes home. Collects, upgrades, builds and researches in between (`chores`). `config` has what the user can choose, like which units go first (`order`). It also visits the Builder Base (`builder`) and knows what to do when the game is interrupted (`recovery`).
- `crates/server`: runs a bot per device, with an HTTP API, events and live video. Keeps the configs and which accounts take turns.
- `apps/web`: the UI. Its client in `src/generated` is made from the server's own description by `pnpm api`.
- `crates/humantouch`: human-like taps, drags and pinches from a fitted profile.
- `crates/touchd`: runs on the Android device and plays gestures on its touchscreen. It uses the existing one where it may, and creates one otherwise.
- `crates/assets`: downloads the game's files and exports the sprites training needs.
- `crates/battle`: simulates attacks offline to test plans, see `docs/battle.md`.
- `training/`: the village generator (`gen/`), the building detector (`detect.py`, trained by `to_coco.py` and `train.py`, scored by `score.py`, made small by `export.py`), and `verify.py`, which reads levels and walls by comparing the game's own sprites. `zone.py` and `loot.py` read recorded battles.
- `tools/record-touches.sh`: records real touches from a phone to fit a `humantouch` profile.
- `data/`: everything downloaded, generated or recorded. Not in git, so tests on real screenshots are skipped without it. Set `COC_DATA` to keep it elsewhere.

## Commands

- `pnpm dev`: the server and the UI with live reload. `pnpm build` makes one program of both, `target/release/coc-server`, which serves http://127.0.0.1:7450. To use it from a phone, set `COC_BIND=0.0.0.0:7450` and `COC_PASSWORD`. Without a password it only answers this computer.
- `pnpm check`: everything that must pass before committing.
- `cargo test --workspace`: all Rust tests.
- `cargo build --release -p touchd --target aarch64-unknown-linux-musl`: `touchd` for ARM devices (`x86_64-unknown-linux-musl` for Intel ones).
- `cargo run --release -p coc-device --example device -- list`: devices adb knows. With a serial it also takes screenshots and taps.
- `cargo run --release -p coc-bot --bin farm -- SERIAL 3 config.json`: three attacks on a device, with chores in between. The config is optional, `{"upgrades": {"buildings": {"on": true}, "research": {"on": true}}}` turns on upgrades. Needs `touchd` running on the device.
- `cargo run --release -p coc-bot --example bar -- SERIAL 0 12`: during an attack, reads the army and selects units 0 and 12 without placing any.

From `training/`, with `uv run`:

- `python -m gen.models`: draws the 3D Guardians, heroes and pets as sprites. Once after `coc-assets setup`.
- `python -m gen --th 12 --scenery Summer`: one village as an image.
- `python -m gen.attack --n 5000 --out ../data/dataset/attack`: a labeled dataset.
- `python to_coco.py SRC OUT`, then `python train.py DATA OUT`: train the detector.
- `python score.py CHECKPOINT`: score it on the hand-checked real frames. `--only hard --side 0.7` for the Town Hall 12 to 17 bases. Takes `.pth` and `.onnx` files.
- `uv run --with "rfdetr[onnx]==1.13.2" python export.py CHECKPOINT OUT.onnx`: the small file the Rust detector runs.
- `python -m gen.battle --n 12000 --out ../data/units/data/train`: battles with every unit labeled, see `docs/units.md`.
- `python -m gen.fight --n 12000 --out ../data/units/data/fight`: the same from battles the simulator plays. Build `coc-battle` first.
- `python train_units.py DATA OUT.pth`: train the unit network. `python score_units.py OUT.pth` scores it on hand-labeled real frames, `export_units.py` makes the small ONNX file.
- `python fit.py ../data/loop/attack-*`: how close drawn units are to the ones in recordings.
- `python recording.py ../data/loop/battle-*`: read recorded attacks for the battle simulator's `compare`.
- `python probes.py ../data/loop/battle-*`: read what single troops did, after `recording.py`, for the simulator's `probes`.
