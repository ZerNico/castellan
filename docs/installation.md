# Installation

## The device

Any Android device adb can reach, with Clash of Clans in English and a screen of at least 1280 × 720. Tablets show the game with black bars while the bot plays.

- **Emulators:** see [Emulators](emulators.md).
- **Phones:** turn on USB debugging in the developer options and plug it in, or use wireless debugging and its address. Allow the computer when the phone asks.

*Add a device* under Accounts goes through everything it needs. If the game is missing, it opens the Play Store or takes a file: an APK, XAPK or APKM. Castellan only installs one that Supercell signed.

## Desktop app

Get it from the [latest release](https://github.com/byzeni/castellan/releases/latest). It isn't signed by a registered developer, so the system asks once:

- **macOS** (Apple processors): after the first try, choose *Open Anyway* in System Settings under Privacy & Security.
- **Windows:** *More info*, then *Run anyway*.

Newer versions show up at the top. *Update* there downloads one, checks its signature, lets running attacks finish and starts the app again. The bots play on by themselves. The `.deb` has to be downloaded again.

It needs adb. Without the Android platform tools installed it uses the one of your emulator if it finds it, otherwise get [Google's](https://developer.android.com/tools/releases/platform-tools).

## Docker

```sh
CASTELLAN_PASSWORD=secret docker compose up -d
```

Then open <http://localhost:7450>. The image has adb. An emulator on the same computer is at `host.docker.internal:5555`, a phone at its own address. Everything is kept in the volume `data`.

To update, run `docker compose pull && docker compose up -d`.

Docker can't start emulators on the computer it runs on. For Android in another container or on another machine there are [your own commands](emulators.md#your-own-commands).

## From source

```sh
pnpm install
tools/touchd.sh
pnpm build
target/release/castellan-server
```

[Development](development.md) has more.

## Settings of the server

| Variable | |
| --- | --- |
| `CASTELLAN_BIND` | Where it listens, `127.0.0.1:7450` by default. With `0.0.0.0:7450` others can reach it |
| `CASTELLAN_PASSWORD` | To log in. Has to be set if others can reach it |
| `CASTELLAN_DATA` | Downloaded files, `data` by default |
| `CASTELLAN_SETTINGS` | Accounts, their settings, scripts, past attacks and which devices play, `app` in `CASTELLAN_DATA` by default |
| `CASTELLAN_UPDATES` | `off` never asks GitHub whether there's a newer version |
| `CASTELLAN_RECORD` | A folder to save every attack in, about 30 MB each |

It speaks plain HTTP. To reach it from outside your network, use a VPN or a proxy with HTTPS.

## Touches like yours

Touches are drawn from a profile of how a person taps and swipes. To use your own, record a phone with `tools/record-touches.sh`, fit it as described in [humantouch](../crates/humantouch/README.md), and put it into the settings folder as `touch.json`.
