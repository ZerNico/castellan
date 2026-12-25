# Development

You need Node 24, pnpm, Rust through rustup, and adb. `rust-toolchain.toml` picks the right version.

```sh
pnpm install
tools/touchd.sh
pnpm dev
```

## Folders

Every crate has a reason to be one of its own:

| Crate | What it does | Why it's separate |
|---|---|---|
| `game` | frames, the tile grid, buildings | `vision` and `device` both need them, and mustn't know each other |
| `vision` | from a frame to facts | has no I/O and no clock, so every screen is a test with a picture |
| `device` | screenshots, touches and apps, through adb | the only one that talks to Android |
| `humantouch` | human-like taps and drags from a fitted profile | knows nothing about the game, and could be used without it |
| `touchd` | plays gestures on the touchscreen | a program of its own that runs on the Android device |
| `bot` | decides and plays | puts the others together for one device |
| `script` | runs attack scripts in TypeScript | keeps the engine they run in away from everything else |
| `battle` | simulates attacks, see [battle.md](battle.md) | the bot plays without it, only trying a script needs it |
| `assets` | downloads the game's files and exports what's needed | also a tool for training |
| `server` | a bot per device, with an API, events and live video | the program people start |

In `crates/bot/src`:

- `player.rs`: one device with everything it needs. `notes.rs` is what it remembers about a village.
- `screen/`: sees and taps: finds the way home (`home`), waits for something (`waiting`), selects buildings, switches accounts, knows what to do when the game is interrupted (`recovery`).
- `attack/`: searches (`farm`), plans (`plan`), follows the battle (`battle`) and ends it (`end`). `scripted` is what's behind a script.
- `builder/`: the Builder Base. `chores/`: everything between attacks, with `upgrading/`.
- `config/`: what the user can choose. `known/`: what the bot knows from the game's files.

In `crates/vision/src`:

- `screens/`: every screen, window and button the bot knows, built from the parts in `scene.rs`.
- `base/`: a village that can be attacked: its grid, and where troops can't land. `models/`: finds buildings and units.
- `text/`: letters and numbers in the game's fonts. `pixels/`: colors, groups of pixels, and what moves.

Besides the crates:

- `apps/web`: the UI. Its client in `src/generated` is made from the server's own description by `pnpm api`.
- `apps/desktop`: the server and a window that shows it, with Tauri.
- `training/`: the village generator (`gen/`), the building detector (`detect.py`, trained by `to_coco.py` and `train.py`, scored by `score.py`, made small by `export.py`), and `verify.py`, which reads levels and walls by comparing the game's own sprites. `zone.py` and `loot.py` read recorded battles. `builder.py` and `builder_probes.py` read those of the Builder Base.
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
- `cargo run --release -p coc-bot --example see -- PICTURE.png`: everything the bot recognizes on a picture.
- `cargo run --release -p coc-bot --example bar -- SERIAL 0 12`: during an attack, reads the army and selects units 0 and 12 without placing any.

`data/` isn't in git, because it's made of the game's files and screenshots. Tests that need it are skipped without it.
