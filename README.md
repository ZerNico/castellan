# Castellan

A castellan keeps the castle while its lord is away. This one is a Clash of Clans bot that plays through the screen: it looks at pictures and answers with touches, like a person. It never reads the game's memory or talks to its servers.

![An account's settings: which bases it attacks](docs/screenshots/config.png)

> [!WARNING]
> Bots are against Supercell's terms, and accounts that use them can be banned. Human-like touches and breaks lower the risk, nothing removes it. Don't use an account you can't lose.

## What it does

- **Farms.** Searches for bases with enough loot or full collectors, attacks from the sides you choose, uses spells and heroes, and leaves when there's nothing more to get.
- **Keeps the village going.** Collects, claims rewards, takes on Clan Games challenges, plays ranked battles, donates to the clan, clears obstacles, gives Capital Gold, plays raid weekends, and upgrades buildings, heroes, walls, equipment, pets and the lab in the order you want. Plays the Builder Base, too. It never spends gems.
- **Runs your attacks.** Write them in TypeScript in the built-in editor and try them in a simulator first.
- **Plays several accounts and devices,** each account with its own settings and playing times, or several with the same. It stops when you want it to: at full storages, after so many attacks or so much loot.
- **Runs by itself:** starts emulators again when they stop or hang, goes on after a restart, and sends alerts with a picture to Discord, Telegram and ntfy. With Telegram you can also start and stop it from your phone.

![The script editor](docs/screenshots/scripts.png)

It runs on your own computer. There's no account, no telemetry and no license server. Once a day it asks GitHub for the latest version, which can be [switched off](docs/installation.md#settings-of-the-server).

## Quick start

You need an Android device or emulator with Clash of Clans in English and a screen of at least 1280 × 720.

- **Desktop:** download the app for Windows, macOS or Linux from the [latest release](https://github.com/byzeni/castellan/releases/latest).
- **Docker:** put [compose.yaml](compose.yaml) into a folder, run `CASTELLAN_PASSWORD=secret docker compose up -d` there and open <http://localhost:7450>.

The first start downloads about 190 MB: the game's files from the game's own servers, and the models that recognize buildings and units.

Then add your device under Accounts and start. [Installation](docs/installation.md) has the details, also for phones and emulators.

## Documentation

[Installation](docs/installation.md), [emulators](docs/emulators.md) and [everything else](docs/README.md).

## Contributing

See [Contributing](CONTRIBUTING.md). To report a vulnerability, follow the [security policy](SECURITY.md).

## License

Castellan is licensed under the [GNU Affero General Public License v3.0 only](LICENSE) (AGPL-3.0-only). If you pass on a changed version, or let others use one over a network, share its source with them under the same license.

It's a fan project, not affiliated with, endorsed or sponsored by Supercell. Clash of Clans and its content belong to Supercell. Nothing of it is in this repository or in the releases.
