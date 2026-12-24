# Development

You need Node 24, pnpm, Rust through rustup, and adb. `rust-toolchain.toml` picks the right version.

```sh
pnpm install
tools/touchd.sh
pnpm dev
```

## Folders

- `crates/game`: what the others share, like frames, the tile grid and buildings.
- `crates/vision`: from a frame to facts: buildings (`detector`), the tile grid, where troops can't land (`zone`), numbers, buttons (`words`), troop cards and which unit is on them (`units`), units in a battle (`fighters`).
- `crates/device`: screenshots, touches and apps on an Android device, through adb.
- `crates/bot`: searches (`farm`), plans (`plan`) and places the army (`attack`), follows the battle (`battle`) and comes home. In between it does the `chores`, like collecting and upgrades (`upgrading`). `config` has what the user can choose, like which units go first (`order`). It also visits the Builder Base (`builder`) and knows what to do when the game is interrupted (`recovery`).
- `crates/script`: runs attack scripts in TypeScript. `src/home.d.ts` and `src/builder.d.ts` are what they can use, `scripted.rs` and `builder_script.rs` in `crates/bot/src` what's behind it.
- `crates/server`: runs a bot per device, with an HTTP API, events and live video. Keeps the configs and which accounts take turns.
- `apps/web`: the UI. Its client in `src/generated` is made from the server's own description by `pnpm api`.
- `apps/desktop`: the server and a window that shows it, with Tauri.
- `crates/humantouch`: human-like taps, drags and pinches from a fitted profile.
- `crates/touchd`: runs on the Android device and plays gestures on its touchscreen. It uses the existing one where it may, and creates one otherwise.
- `crates/assets`: downloads the game's files and exports the sprites training needs.
- `crates/battle`: simulates attacks offline to test plans, see `docs/battle.md`.
- `training/`: the village generator (`gen/`), the building detector (`detect.py`, trained by `to_coco.py` and `train.py`, scored by `score.py`, made small by `export.py`), and `verify.py`, which reads levels and walls by comparing the game's own sprites. `zone.py` and `loot.py` read recorded battles.
- `tools/record-touches.sh`: records real touches from a phone to fit a `humantouch` profile.
- `data/`: everything downloaded, generated or recorded. Not in git, so tests on real screenshots are skipped without it. Set `CASTELLAN_DATA` to keep it elsewhere.

## Commands

- `pnpm dev`: the server and the UI with live reload. `pnpm build` makes one program of both, `target/release/coc-server`, which serves http://127.0.0.1:7450. To use it from a phone, set `CASTELLAN_BIND=0.0.0.0:7450` and `CASTELLAN_PASSWORD`. Without a password it only answers this computer.
- `CASTELLAN_RECORD=folder`: the server also saves every attack there, see `crates/bot/src/record.rs`.
- `pnpm check`: everything that must pass before committing.
- `cargo test --workspace`: all Rust tests.
- `tools/touchd.sh`: builds `touchd` for the four kinds of processors. Needed once before the bot can touch a device, and after changes to it.
- `cargo run --release -p coc-device --example device -- list`: devices adb knows. With a serial it also takes screenshots and taps.
- `cargo run --release -p coc-bot --bin farm -- SERIAL 3 config.json`: three attacks on a device, with chores in between. The config is optional, `{"upgrades": {"buildings": {"on": true}, "research": {"on": true}}}` turns on upgrades.
- `cargo run --release -p coc-bot --example select -- SERIAL "Clan Castle" "Clan Castle" out.png Treasury`: selects a building in the open village, taps its buttons and saves the screen.
- `cargo run --release -p coc-vision --example measure -- FONT PICTURE.png TEXT...`: where a text is on a picture and how large, to teach the bot a new window.
- `cargo run --release -p coc-bot --example bar -- SERIAL 0 12`: during an attack, reads the army and selects units 0 and 12 without placing any.

`data/` isn't in git, because it's made of the game's files and screenshots. Tests that need it are skipped without it.
