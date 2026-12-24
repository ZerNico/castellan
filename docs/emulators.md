# Emulators

Castellan finds these on its computer, starts and stops them, and starts them again if they hang:

| | adb | Set up |
| --- | --- | --- |
| BlueStacks 5 | off at first | yes |
| BlueStacks Air (macOS) | off at first | yes |
| LDPlayer 9 and 14 | off for some | yes |
| MuMu Player 12 and later | on | size only |
| MuMuPlayer Pro (macOS) | on | size only |
| MEmu | on | size only |
| Nox | on | by hand |

*Add a device* under Accounts sets one up: it switches adb on and the screen to 1280 × 720 with 240 dpi. The emulator has to be off for that, so a running one is closed after asking. For BlueStacks all of its instances have to be off, because they share one file.

**Only BlueStacks Air has been tried on a real installation yet.** For the others it's what their makers and other projects write. If something doesn't work, please open an issue.

## Memory

The game takes about 2.5 GB in a large village and more over time, until Android ends it. Give a device 4 GB at least, better 6, and a container's host some swap. Castellan opens the game again between two attacks when less than 6% are left.

## Two emulators at once

BlueStacks, LDPlayer 9, LDPlayer 14 and MuMu all want port 5555 for their first instance, and the one that starts first gets it. Setting up BlueStacks moves it to a free port. Castellan doesn't start one whose port is taken, because it would play on the wrong one. For the other brands, use second instances.

## Your own commands

For everything else, like Android in a container or on another machine, put an `emulators.json` into the settings folder:

```json
[
  {
    "address": "192.168.1.5:5555",
    "start": ["ssh", "root@192.168.1.5", "docker start android"],
    "stop": ["ssh", "root@192.168.1.5", "docker stop android"]
  }
]
```

`stop` is optional. The file can only be changed on the computer itself, so nobody can run programs through the web page.

## Adding a brand

Each one is a file in `crates/device/src/emulators` that makes a `Brand`, and a line in `brands`. It says where the program is, how to list, start and stop instances, and what setting up does. The parsing is tested on saved output.

What to know about them:

- Ask for the port instead of calculating it. MuMu on Macs and BlueStacks can change theirs with every start.
- They write their settings when they close. Wait until one is really gone, write, then read again.
- A stop command returns before the instance is gone, and a start during that is ignored.
- BlueStacks lets adb write to its own virtual touchscreen, so touches need no root there.
- BlueStacks has no command to stop an instance. Its window is closed, and its process ended if that takes longer than a minute.
- adb says it connected even if it didn't, and keeps devices that are gone as `offline`.

Not known yet: whether BlueStacks asks before closing, what MEmu and Nox print for instances that are off in every version, and a command for Nox's screen size.

Sources: the makers' own guides for [LDPlayer](https://www.ldplayer.net/support/ldplayer-ldconsole-command-line-developer-usage-guide.html), [MuMu](https://mumu.163.com/help/20240726/35047_1170006.html), [MuMu on Macs](https://www.mumuplayer.com/help/mac/developer-support-function.html), [MEmu](https://www.memuplay.com/blog/pt/manual-de-referencia-do-comando-memu-memuc.html) and [BlueStacks](https://support.bluestacks.com/hc/en-us/articles/23925869130381-How-to-enable-Android-Debug-Bridge-on-BlueStacks-5), and what other projects report about them.
