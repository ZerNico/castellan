# Design

How the prototype becomes the real app: a bot that farms Clash of Clans through the screen, with a web UI, for several devices and accounts at once. It runs as a desktop app or in Docker.

The mockup is `data/mockup/v5.html` (not in git, it shows real screenshots).

## What it has to do

| Step | Features |
| --- | --- |
| 1 | Setup, devices with several accounts each, configs, farming rules, dead bases, armies with heroes and spells, end conditions, collecting, playing times, recovery, alerts, history |
| 2 | Upgrades, walls, research, super troops, requesting troops |
| 3 | Builder Base, donating, Ranked, Clan Games, attack scripts |
| Later | Clan Capital, seasonal events |

Left out on purpose: waiting for troops or heroes (the game dropped both in March 2025), trophy dropping, Town Hall sniping.

## The idea

Three layers. Each knows only the one below it.

    decide    features: farming, collecting, upgrades, ...
    ------    the Game trait: what's on screen, and what to do with it
    see, act  recognize screens and bases, tap like a person
    ------    the Device trait: frames in, touches out
    device    adb, touchd, emulators and phones

**Features never touch pixels.** They get "home village, 14,500 gold, 2 free builders" and answer "attack". That's the most important rule here, for two reasons:

- A game update that moves a button is fixed in one place.
- Every feature can be tested against a fake game, without a device, in milliseconds.

## Layout

    apps/
      web/              React UI, the same for desktop and Docker
      desktop/          Tauri app with the server inside
      headless/         the server without a window, for Docker
    crates/
      server/           HTTP and WebSocket API, storage, the fleet of devices
      bot/              features, the device loop, configs, attack planning, Screen
      vision/           frame in, facts out. No I/O, no clock, no memory
      device/           adb, discovery, capture, app control, touchd
      game/             shared types and the game's own data
      battle/           attack simulator (exists)
      humantouch/       human-like gestures (exists)
      touchd/           plays them on the device (exists)
      assets/           downloads, decodes and exports game files (exists)
    training/           Python: generator, detector training, scoring
    docs/

Who uses whom:

    apps -> server -> bot -> vision, device, battle, humantouch
    vision, device, battle -> game -> assets (its table reader)

Nothing points upward, and `vision`, `device` and `battle` don't know each other.

`game` holds what they share: `Frame`, `Tile`, `Base`, `Army`, unit and building ids, attack steps, and sizes, counts, costs and ranges by level. It starts from the types and `data.rs` in `crates/battle`.

What changes in what exists:

- The camera maths in `crates/bot` moves to `vision`. Following the camera over time belongs to `Screen`. Parts nobody uses are deleted.
- `prototype/` shrinks step by step. Each file is deleted in the change that replaces it.

## Device

```rust
#[async_trait]
trait Device: Send + Sync {
    /// The newest frame taken after `since`.
    async fn frame(&self, since: Instant) -> Result<Frame>;
    async fn play(&self, gesture: &Gesture) -> Result<()>;
    async fn back(&self) -> Result<()>;
    async fn app(&self, action: AppAction) -> Result<AppState>;  // start, stop, installed, version
}
```

- `Adb` is the real one. `Recording` plays a saved battle folder, for tests.
- One capture loop per device. The bot, the recorder and the live view share its latest frame.
- Any resolution works. Frames, `vision` and gestures use frame pixels. `Adb` turns them into the panel's own orientation for `touchd`. The bot never changes the emulator's settings.
- If the connection drops, `Adb` reconnects, but `touchd` keeps running, because a new touchscreen can restart the game.
- A gesture that may or may not have arrived is an error, never sent again. The caller looks at the screen and decides.
- Discovery lists what adb sees and tries the usual ports of the known emulators.

## Vision

Pure functions from a frame to facts. Sprites and templates are loaded elsewhere and passed in as one `Sprites` struct.

| Module | Gives | From the prototype |
| --- | --- | --- |
| `screens` | which screen, where its buttons are | `screens.py` |
| `numbers` | loot, counts, percent, timers | `loot.py`, `recording.py` |
| `cards` | troops, heroes and spells in the visible part of the bar | `loop.py` |
| `detector` | buildings with boxes, through ONNX Runtime | `detect.py` |
| `grid`, `zone` | tile grid, where troops can land | `zone.py` |
| `levels` | building levels, how full collectors are | `verify.py`, `data/dev/fill.py` |
| `camera` | zoom and position at home | `crates/bot` |

They come together in `base::read(frame) -> Base`, which is all the planner needs. Tiles are absolute map tiles everywhere, so `base::read` also finds where the map starts. The prototype only assumes that.

Reading percent and troop counts *during* a battle is new. The prototype does it afterwards, for one screen size.

No OpenCV, because it makes installing and building hard. That's real work: besides template matching, `zone.py` needs blurs, line filters, LAB colors and a graph cut. It's ported first, so we know early whether this holds.

The detector is shared by all devices, and a limit on parallel runs keeps ten devices from freezing the PC.

## Bot

### The Game trait

```rust
#[async_trait]
trait Game: Send {
    /// Waits for a steady picture that fits what's expected, or until the deadline.
    async fn look(&mut self, expect: Expect, deadline: Duration) -> Result<View>;
    async fn act(&mut self, action: Action) -> Result<()>;
    /// The battle that's about to start or running.
    async fn battle(&mut self) -> Result<Box<dyn Battlefield + '_>>;
}

enum View {
    Home(Home), Searching, Scout(Scout), Result(BattleResult), Army(..), BuilderBase(..), ..
}
```

`Screen` implements it with a device, `vision` and `humantouch`. It also keeps what needs memory: where the loot box is, whether two frames agree, the camera. `FakeGame` is a small state machine for tests.

Handled here once, so no feature has to think about it: popups, "reload game", maintenance, someone else playing, unknown screens, the way home.

**What's right depends on what's expected.** Clouds while searching look like an unknown screen, and pressing back there would end the search. So recovery knows three situations: at home, searching, in battle. In a battle only the battle itself answers popups, like the choice of a reward.

**Money is guarded here too.** Confirming a cost needs the currency and the amount the feature expects. If the button shows something else, nothing is tapped. There is no gem variant of `Currency`, so no feature can spend gems, not even by mistake.

### Features

One folder each:

    bot/src/features/
      home/      farming/  collect/  upgrades/ ...
      builder/   battles/  collect/ ...
      clan/      ...
      mod.rs     the list of all features

    farming/     mod.rs, settings.rs, rules.rs, search.rs, attack.rs, end.rs, tests.rs

```rust
#[async_trait]
trait Feature: Send {
    /// What it would like to do, how urgent that is, and not before when.
    fn wish(&self, now: &Context) -> Option<Wish>;
    /// One bounded piece of work, like one search and its attack.
    async fn run(&mut self, game: &mut dyn Game, context: &mut Context) -> Result<()>;
}
```

`Context` has the feature's settings, already worked out for this Town Hall, the wall clock, and the `Village`: what the bot knows about the account, like resources, builders, buildings and army. The village is saved after every change, so neither a stop nor a restart loses anything.

The loop asks every enabled feature for a wish, runs the most urgent one, and asks again. If all wishes are later, it sleeps or switches accounts.

Features never call each other. If two need the same thing, it moves to `Village` or `Game`.

Adding a feature: a folder, one line in the list, and its settings page appears in the UI by itself.

### Attacks

```rust
#[async_trait]
trait Battlefield: Send {
    /// Only what the screen can show. Anything unreadable is None.
    fn state(&self) -> &BattleState;      // time, percent, loot, what's left in the bar
    async fn deploy(&mut self, unit: UnitId, at: &[Tile]) -> Result<()>;
    async fn spell(&mut self, spell: UnitId, at: Tile) -> Result<()>;
    async fn ability(&mut self, hero: UnitId) -> Result<()>;
    async fn wait(&mut self, time: Duration) -> Result<()>;
    async fn end(&mut self) -> Result<()>;
}
```

The real battle implements it first. The simulator follows when attack scripts need it, limited to the same `BattleState`, so a script can't rely on something it won't see in a real battle. Farming doesn't wait for that.

A big army doesn't fit on the bar. Before the first troop is placed, `Bar` drags it to the end and reads every card. It keeps each unit's place and brings it into view before tapping. How far the bar moved is measured by lining up two frames, because it rolls on after a drag. A tap only counts if the card then has the selected one's white frame.

Units get their names from the game's tables, by comparing the card with the game's own picture of each unit. Nothing about single units is written in the code, so new ones only need the assets to be downloaded again.

The order units are placed in is a setting of farming: a list of groups (tanks, wall breakers, sieges, damage, heroes, healers), and single units can be pulled out of their group. A unit's group follows from its stats in the game's tables. Attack scripts ignore the order and place units themselves.

End conditions are a pure function over the history of `BattleState`, tested against recorded battles.

### Farming

A base is attacked by the first rule it fits. A rule has the least loot, from how many sides troops come, and when to leave early: after a time without new loot or damage, or at some damage. The bot reads the loot that's left and the damage all through the battle, and the result once its numbers stand still. What can't be read never ends a battle.

A dead base is one with full elixir collectors: nobody has emptied them. The bot compares each collector with the game's own pictures of every level from empty to full. It does that only if the loot is enough, because reading the whole base takes a second or two.

The Town Hall's level is read the same way. With a skin the assets don't have it stays unknown, and then no rule with a limit fits.

An army can't belong to a rule, because it's chosen before the search. It belongs to the config instead: one of the armies saved in the game, by its place in the list. Names can be anything, so they aren't read. The bot loads it once, on the screen before the first search.

Once all units are placed, spells follow one by one. The bot follows the units from where they landed: whatever moves now but didn't before the battle, isn't a standing defense, and is close enough to where units were a second ago. Heavy hits shake the camera, so every picture is lined up with a calm one first. Spells that help go to the largest group, a bit ahead towards the nearest buildings that still stand. Those that harm go on the strongest standing defense that can hit a group. Without a good place it waits. Spells that need a plan, like Jump or Clone, are left for attack scripts. Heroes use their abilities below a health the user can set, which the bot reads from the bar on their card.

Movement doesn't tell which unit it is, or whose. Attack scripts will need to know, so the detector has to learn units, trained on generated battles like it was for buildings.

### Upgrades

Builders and the laboratory have a list each on the right of the screen, with the same rows and the same window to confirm. The bot takes what the user put first, then whatever the game lists first, and skips what's never wanted. Before it confirms, the window has to show the same name, price and resource. Gems are never spent.

New buildings are in the same list. The game finds a free place and the bot taps the check. Walls are left to the player, because they'd stand anywhere.

### Obstacles

They look different in every season, so the bot doesn't look for trees and stones, but for anything that stands on open ground. It taps it and reads what the game says. Only if name, price and resource are those of an ordinary obstacle in the game's tables, it's removed. Those from events cost something else and are left, because they never come back.

### Builder Base

The boat's bubble is found by its colors, and dragging the map leads from one of its two villages into the other. A battle has one opponent and no loot to choose by. Every card is a whole camp, placed with one tap, and its rim tells whether it's ready, fighting or gone. So the bot places units at the map's side, and if the card stays blue it tries another place. The hero's ability charges again, so it's used every few seconds.

The units all start in one spot. The detector finds the opponent's buildings, and `landing.rs` looks around the base for the place with the fewest defenses in range and a short way to the hall. If that's too close, it tries further out. A base it can't read is attacked from fixed places.

A visit also starts the clock tower's free boost and, last, upgrades. The lists are the home village's, the windows that confirm are others: they don't always say what is upgraded, so the title, the price and its resource have to fit.

### Alerts

Discord, Telegram or ntfy. The bot writes when it has been stuck for 5 minutes, when it plays again, when it crashed, and a summary once a day if the user wants one. Trying again for a moment doesn't count as playing, only an attack does. Connecting sends a test first. The address or token is in a file of its own that only the user can read, and the API never sends it back.

### Devices and accounts

One task per device:

    pick the account  ->  pick a feature  ->  run it  ->  repeat

- An account belongs to one device. A device has an ordered list of accounts and a rule for when to switch.
- Playing times and switching belong to this loop, not to a feature, because they decide which account plays at all.
- Switching happens in the game: profile, the switch button in Settings, tap the account. Tried by hand on Redroid with three accounts, it takes about 10 seconds and no code.
- Accounts are recognized by the picture of their card in the game's list. Names can be in any language and aren't in the game's font, so they aren't read. A card has to be alike and clearly more so than any other, otherwise nothing is tapped. Scrolling a longer list is still missing.
- Accounts that were found are switched off at first. If a device has accounts and none is on, the bot refuses to play, instead of playing whichever village is open.
- Names aren't unique, but Settings shows the player tag (`#...`). Later the bot reads it once and checks it after every switch.
- An account that wasn't played for long starts with offers, rewards and introductions, and may ask for the player's age. The bot closes what it knows. It never enters an age or places a building to get past an introduction, it asks the user.
- Adding accounts works in two ways, both from the setup and from Devices:
  - **Already signed in:** the bot opens the game's account list, shows what it finds with name and Town Hall, and the user ticks the ones it may play.
  - **Sign in through the bot, optional:** the user types the email, the bot enters it in the game and asks for the 6-digit code Supercell sends. Neither the code nor the email is stored.
- A village that isn't connected to a Supercell ID can be lost by switching. The bot sees that in the settings ("Disconnected") and refuses to switch until it's connected.
- `Game` checks for a stop between gestures. A running attack is either finished or left alone, as the user picks.

## Configs

A config has settings for every feature, for both villages. Accounts point to one.

```rust
pub struct Config { version: u32, home: Home, builder: Builder, clan: Clan, bot: BotSettings }

pub struct Collect {
    pub on: bool,
    pub loot_cart: bool,
    pub treasury_below: Auto<Percent>,
}
```

- `Auto<T>` is either a value or "auto", worked out from the Town Hall. One config then fits a small and a large village.
- The file holds what the user set, even if it equals today's default. Everything else follows the default, so better defaults reach existing configs. "Reset" removes a value.
- A config is one JSON file, so sharing it is sending a file. It holds no accounts, addresses or tokens.
- If one feature's part can't be read, only that feature is switched off, its text is kept, and the UI says so. The rest keeps working.
- Farming rules, conditions and end conditions are Rust enums. A new condition is a new variant plus its check.

The config has a menu with groups, and a page for each feature. A new one adds a line to `apps/web/src/config/sections.tsx`. A phone shows the menu first and then the page. Only what the bot really does is in there.

**Later, with many more settings, the UI can draw the pages from a description** next to each struct. Until then they're written by hand from the shared controls:

```rust
page("Collect", [
    switch("loot_cart", "Loot cart"),
    auto("treasury_below", "Treasury when below", "%").more(),
])
```

A test goes through the full default config and checks that every field is described exactly once, with a field kind that fits its value. About ten kinds cover all pages. Rules and armies have their own editors, because a list of fields would be bad UX there.

No macro for this. A plain list is easier to read and to change.

## Server and UI

Stack: axum, React, TanStack Router and Query, Tailwind and ui-sdk.

- **The API is typed from Rust to the browser.** Every route is registered together with its description (`utoipa`). From that, `pnpm api` generates the client, with ready-made queries. A field renamed in Rust stops the web app from compiling.
- **Plain HTTP** for everything someone does, and one event stream from the server for everything that changes.
- **One WebSocket, only for the live video**, because touches go up on it. Nothing else uses it.
- **The video is off until someone asks for it**, and off again when the page isn't visible. It's Android's own recorder, so there's nothing to install, and the server only wraps it as MP4 without converting it.
- **The picture can be touched at any time**, also while the bot plays. There's no mode for it: whoever wants the bot out of the way stops it, and Start goes on from whatever the screen shows.
- Without a password the server only answers this computer. With one there's a login, and either way only the server's own page may use the API.
- Changes to settings are saved at once, there's no Save button. Bots follow them from their next round on.

| What | Stored as |
| --- | --- |
| Configs | one JSON file each |
| Devices, accounts, alert targets | JSON, tokens readable only by the user |
| Attacks | `attacks.jsonl`, one line each, the last 1,000 at hand. SQLite once the UI filters more |
| Recorded attacks | folders, the oldest are deleted past a size limit |

UI: React, Tailwind and ui-sdk, tabs on top on wide screens and at the bottom on phones.

    web/src/
      live/  attacks/  config/  devices/  setup/     one folder per page
      ui/                                           shared parts and tokens
      generated/                                    types from Rust

## First start and updates

Nothing from Supercell is in the repo or the installer. On first start the app downloads:

- **from the game's server:** tables, sprites, font and HUD parts it recognizes things with
- **from our releases:** the detector
- **from Google:** `adb`, if its terms don't let us ship it

They have versions of their own. When the game updates, the app gets the new game files, and we publish a new detector without a new app. If the game is newer than the detector knows, the UI says so.

## Testing

| Level | What | Needs |
| --- | --- | --- |
| Unit | rules, end conditions, planner, settings, scheduling | nothing |
| Feature | a feature against `FakeGame`, with virtual time | nothing |
| Recognition | saved frames against checked answers, with a minimum score | `data/` |
| Battle | recorded battles: end conditions, numbers, simulator | `data/` |
| Live | a checklist on Redroid and a phone before a release | a device |

The first two run on every change and in CI. Recognition and battle tests are skipped with a clear message when `data/` is missing, because screenshots don't go into git.

While porting, the Python prototype is the reference. Numbers and screens must be equal. Boxes, tiles and the zone get a tolerance, because resizing never gives identical pixels in two libraries.

## Rules that keep it maintainable

- Dependencies only go down, as above.
- One feature, one folder. Features don't import each other.
- Pixels stay in `vision`, taps in `Screen`, adb in `device`.
- Every number someone might want to change is a setting or a named constant with its reason.
- A file over about 500 lines gets split.
- Errors say what the bot was doing and keep the screenshot. An unknown screen is saved, not guessed.
- New crate, trait or abstraction only when a second user needs it. `Device`, `Game` and `Battlefield` qualify, because each has a real and a test or simulated version.

## Order of work

Each step ends with something that works, and removes the prototype code it replaces.

1. **Prove the risky parts**, each as a small test:
   - screens recognized with templates made from downloaded HUD parts, not cut screenshots
   - the detector and the zone map in Rust, close to Python
   - touch and capture on BlueStacks and a phone without root
   - reading names in the account list and the player tag. Switching itself works by hand
   - finding the newest game version, which is a fixed value today
2. **`game`, `device`, `vision`.** Same facts as the prototype on all saved frames.
3. **`bot` with farming and collecting**, started from the command line, with two accounts taking turns. Replaces `loop.py`.
4. **Server and UI:** Live, Attacks, Devices, Config.
5. **Rest of the first version:** heroes and spells, dead bases, end conditions, playing times, alerts, setup.
6. **Desktop app and Docker image.**

## Risks

| Risk | Plan |
| --- | --- |
| Screen templates come from screenshots today, which we can't ship | Step 1. The generator already rebuilds the HUD from game files closely |
| BlueStacks is untested, and most people on Windows use it or something like it | Step 1 |
| Reading the player tag wrong | Step 1. If in doubt, the bot stops |
| Dead base detection is untested on active bases | Record bases of active players before it becomes the default |
| Accounts can be banned | Say so in the setup. Human-like touches and breaks lower the risk, nothing removes it |
