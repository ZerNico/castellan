# Design

How the bot is built and why. What's in which folder and how to run it is in [development.md](development.md).

It farms Clash of Clans through the screen: it looks at pictures and answers with touches, like a person. It never reads the game's memory or talks to its servers.

## The idea

Three layers. Each knows only the ones below it.

    decide    crates/bot: farming, chores, the Builder Base, attack scripts
    see       crates/vision: from a frame to facts
    touch     crates/device: frames in, touches out, through adb

`Screen` in `crates/bot` holds the last two together: it looks until the picture is steady, and taps like a person (`crates/humantouch`). `Player` is one device with everything it needs. The server has one for each device and decides whose turn it is.

    apps/web, apps/desktop -> server -> bot -> vision, device, script, humantouch -> game

- `vision` has no I/O, no clock and no memory. It takes a frame and says what's on it, so every screen the bot knows is a test with a saved picture.
- Pixels stay in `vision`, taps in `Screen`, adb in `device`.
- `game` has only what the others share: frames, the tile grid and buildings.
- `battle` is a simulator of attacks, at home and in the Builder Base, see `docs/battle.md`. The bot doesn't need it to play.

## Seeing

- **Text** is recognized with the game's own font. The bot draws a word or number the way the game does and compares. That works in every place and season, because only the letters count.
- **Pictures** like bubbles, troop cards and building levels are compared with the game's own, which are downloaded, never copied from screenshots.
- **Buildings** are found by a trained model (`training/`), because there are too many levels, skins and overlaps to compare. It was trained on generated villages. The Builder Base has a model of its own: one for both was slightly worse at home.
- Everything is measured in units: the screen is 640 units high, whatever its size. The game has to be in English.
- Buttons are found by their words anywhere in a part of the screen. Windows are read at known places, which is fast and sure. If something the bot waits for doesn't show up, it looks around its place (`scene::around`): everything in the window has to be off by just as much. So an update that moves a window mostly doesn't stop it, and the log says how far it moved. If the parts of a window moved apart, its title and its button are each looked for in a larger area (`Window::search`). Only the Forge has to be exactly where it's known, because its buttons can ask for gems.
- A number is only read if nothing next to it looks like another digit. So a covered digit means "not read" and not a smaller number. What a price is paid with is told by many pixels, and any sign of gems makes it gems. Only the question whether to skip a chest is ever answered with "Yes".
- A chore that fails is put off for an hour, and twice as long each time in a row, up to eight hours. It's put off before it runs, so one that ends the whole round doesn't come first again. After three problems in a row over at least five minutes there's an alert.
- A chore tells "nothing to do" from "can't find it". The first is only in the log file. The second is an error (`missing`), and after three in a row there's an alert, because an update may have changed something.
- Pictures of problems and the log are kept in `app/problems`, the last 40 pictures and up to 10 MB of log. That's what's needed to fix something after an update.
- Everything is logged with `tracing`. `error` means the bot can't go on, `warn` that something didn't work, `info` is what it does, and `debug` everything else, like each tap. The file has all of it with the device, account and chore, the app and the console only what's `info` or more (`server/src/log.rs`).
- **Report a problem** in the app packs the log and pictures into one file (`problems.rs`). Names at the top left, the chat and the sign at the Clan Castle are blacked out (`bot/src/censor.rs`), and account names in the log are replaced. There can be names elsewhere, so the user sees every picture first and can leave it out. Nothing is ever sent.
- On tablets, whose screens are less wide than 16:9, the game has another layout: everything is smaller, and every window by another factor. So the bot lets Android show 16:9 with black bars while it plays (`wide.rs` in `crates/device`). A small script on the device sets the screen back when it hasn't heard from the bot for a minute.
- On a screen with a notch the game moves its buttons in, by the same amount on both sides. The bot measures that once, by "Battle" and "Build" at home, whose distance from the edge is known (`words::inset`). Every picture carries it from then on (`Layout`), and everything that counts from the left or the right follows.
- Where the game's buttons cover the village is one table (`screens/buttons.rs`), for the own village, attacks and the Builder Base. Whatever taps the ground asks it.
- What's recognized on a screen is made of a few parts with names (`scene.rs`): a `Place` counts from the left, the middle or the right, because that's where the game keeps its buttons. A `Text`, a `Number` or a `Color` belongs to such a place. A `Scene` is one picture, which is asked for them.

      /// The title of the window to donate.
      const TITLE: Text<'static> = Text::at("Donation Resource", left(595.5, 84.4), 17.75).in_front();
      ...
      Scene::new(frame, lettering).shows(&TITLE)

- To teach the bot a new screen: save a picture of it, let `examples/measure` find where its texts are, give them names in a module of their own, or in the table of `windows.rs` if it's just a title and a button. Then add the picture to a test, with one that looks alike and isn't it. `examples/see` tells everything the bot recognizes on a picture.
- **What's on screen** follows from the words on it (`View`). A look only counts when two pictures in a row agree.

## Acting

**Nothing is tapped unless it was seen.** Every tap goes to something that was just recognized, or to a place on the map. After it the bot looks again.

**Money is guarded.** Before an upgrade is confirmed, the window has to show the same price and resource as the list. Gems are never spent.

**If something unknown is on the screen**, the bot closes windows it knows, goes back, and starts the game again at last. The game's own messages, like a lost connection or a maintenance break, are Android dialogs, so Android tells their exact text (`recovery`). The bot starts the game again, waits as long as it takes, or stops if only the user can help. If the game wants a newer version, the bot gets it from the Play Store if the user allows that. Otherwise it says so once and looks again every hour.

**Someone from the game explains something** now and then, and holds up everything else. All of them talk in the same white bubble with golden corners (`speech.rs`). The bot taps its button, or the bubble if it has none.

## Farming

A base is attacked by the first rule it fits. A rule has the least loot, from how many sides troops come, and when to leave early: after a time without new loot or damage, or at some damage. The bot reads the loot that's left and the damage all through the battle, and the result once its numbers stand still. What can't be read never ends a battle.

What a rule goes for decides where troops land: loot close to an edge, dark elixir, or the Town Hall for stars. Defenses that reach a place push away. Units are placed by what they're for, tanks first, heroes who fight up close with them, and healers last, unless the user wants some before all others. Every card is picked once and its units go to all sides, because picking takes longer than placing.

A dead base is one with full elixir collectors: nobody has emptied them. The bot compares each collector with the game's own pictures of every level from empty to full. It does that only if the loot is enough, because reading the whole base takes a second or two.

The Town Hall's level is read the same way. With a skin the assets don't have it stays unknown, and then no rule with a limit fits.

An army can't belong to a rule, because it's chosen before the search. It belongs to the account's settings instead: the one that's set in the game, one of the armies saved there by its place in the list, or one that's put together in the bot.

The last one uses the game's own links to share armies, `h0-1u10x0-5x1s2x2` for two heroes, 10 Barbarians, 5 Archers and 2 Rage. The numbers are in the game's tables. A link opens a list to save the army as a recipe, so the bot takes the first empty place, uses it, and deletes it again, which it only does if the last recipe still has the name the game gave it. The game leaves out what doesn't fit. All rows of the list look the same, so the bot scrolls by less than one of them when it counts (`screen/army.rs`).

Once all units are placed, spells follow one by one, each when someone needs it (`support.rs`). Healing waits until strong defenses can hit a group or a hero there lost much health, Rage and Haste until there are defenses or many buildings to get through, Freeze for a strong defense. After half a minute they're cast anyway, because a spell that's left is worth nothing. A model finds every unit and the bot follows each one from where it was placed (`sight.rs`, [units.md](units.md)). It looks after every kind that's placed, because later it isn't clear any more who is who. A group counts by housing space, except for Healers, which only follow others. On eight recordings, spells would have had 92% of the army in them that the best place has. With movement alone, which is what's left when the setting is off, it was 53%: whatever moves now but didn't before the battle, isn't a standing defense, and is close enough to where units were a second ago. Heavy hits shake the camera, so every picture is lined up with a calm one first. Spells that help go to the largest group, a bit ahead towards the nearest buildings that still stand. Those that harm go on the strongest standing defense that can hit a group. Without a good place it waits. A Freeze lands where it still hits its target and the most other defenses, by the radius in the game's tables (`aim.rs`). The middle of a building has to be within that radius, recordings show. A building stands as long as a quarter of its ground looks like before the battle, and a bit of what's above it: a defense that turns keeps its base, rubble hardly anything. The model that finds buildings would know better, but takes seconds. On 12 recordings, 5% of the defenses it still saw are missed that way, and under 1% of those that are gone still count. Spells that need a plan, like Jump or Clone, are left for attack scripts. Heroes use their abilities below a health the user can set, which the bot reads from the bar on their card. The Grand Warden's protects everyone around him, so he uses it once enough defenses can hit him, however healthy he is. Before a rule ends a battle because nothing happens any more, the spells and abilities that are left get their chance.

Troops from the clan have a card of their own on the bar if no siege machine brings them. Then the bot opens the choice behind its arrows and takes the first machine that's offered (`Bar::take_siege`). The game remembers that for the next attacks. Without a machine the castle is placed like one.

### Attack scripts

A rule can name a script, and then it plays the attack instead of the bot. It's TypeScript, runs in QuickJS and sees only what's in `shared.d.ts` and `home.d.ts` in `crates/script/src`: the base, the army, the damage and where which units are. No files, no network, and a limit for memory and for thinking.

- A script is plain code from top to bottom, without `await`. It runs on a thread of its own and waits there while the bot does what it asked for.
- The editor runs TypeScript in the browser, so it finds mistakes while writing and suggests what's in the types, with the names from the game's tables. Mistakes while playing go to the log with their line, and the script's rules and the battle go on.
- What isn't possible in the battle is no mistake. Taps miss, places are blocked and units fall all the time, so `deploy`, `cast` and `ability` tell how it went instead of ending the attack.
- What can be calculated from the few things the bot tells is in `prelude.js`, so it's the same in the game, the simulator and the Builder Base. Whether a defense shoots can't be seen, so `busy` tells for how long units it can hit have been in its reach. `when` and `every` are looked at while the script waits and between units it places, there's only one thread. What they give back stops them, so an attack with several phases needs no other way to say so.
- It can be tried without the game: `trial.rs` plays it in the [battle simulator](battle.md) on one of seven made-up bases. Taps and looks take as long there as they do for the bot, so a script that's too slow shows it. The app lists everything the script did, and what wasn't possible. The bases defend themselves with heroes and castle troops, too.
- A new one starts as an example, or as a ready attack: Electro Dragons (`dragons.ts`) at home, and those in `builder/` for the Builder Base. The numbers for Electro Dragons are tuned in the simulator on 35 layouts of real bases.
- An Air Sweeper has eight directions, and the game's files have a picture of each. The bot compares only the barrel with them (`looks.rs`), because walls often cover the rest.
- Movement doesn't tell which unit it is. A second model finds units in the picture, and the bot follows each one from where it was placed, see [units.md](units.md).

## Chores

Every chore is in `chores/mod.rs`: whether it's wanted, in which order they're done, and how long each can wait after that. Collecting waits a few minutes, others hours, so there's little time between two attacks. One that fails is logged and put off for an hour, and the bot goes on. Once the user changes something, those it's about are due again.

What the bot knows about a village, like when a chore is due or what the game refused, are its notes (`notes.rs`). They outlive errors and other accounts' turns.

### Upgrades

Builders, the laboratory, the Blacksmith and the Pet House have a list each on the right of the screen, with nearly the same rows. The bot takes what the user put first, then whatever the game lists first, and skips what's never wanted (`upgrading/wish.rs`). A list is read to its end once and remembered for half an hour (`upgrading/list.rs`). Before it confirms, the window has to show the same name, price and resource. Gems are never spent, and the user can say how much of the rest always stays.

If something the user put first is too expensive yet, the bot saves for it: whatever comes after it leaves the resource it costs, walls too. Once that storage is full it stops waiting, because the price may never fit.

New buildings are in the same list. The game finds a free place and the bot taps the check. From a new wall it drags along one of the arrows, which adds a whole row. New walls stand anywhere then, so they're only placed if the Town Hall may be upgraded: the game wants all new buildings before that, walls too. What the game refuses isn't tried again for an hour.

Walls take what's left, the lowest ones first. The game can select several, and the bot reads how many it are before it confirms them. The list only shows one resource for them, so what there's more of pays, if the wall has a button for it.

Equipment costs ore, which nothing else needs. The cheapest is the furthest behind and goes first. What no hero wears is left out, unless the user names it.

### Buildings with a menu

The treasury, troop requests and the helpers are behind a building's buttons. The detector finds the building in the own village, the bot moves the map if the game's buttons are over it, and goes on only if the name below the village is the right one (`building.rs`). The windows after that are a table: a title, a button and where both are (`windows.rs` in `crates/vision`). `examples/measure` tells the numbers for a new one.

A request can have a text. The bot types it with Android's own command, not on the keyboard that's shown, because that's a different one on every emulator. It only sends the request once the field really says that, so the clan never gets an old text.

### Rewards

A red badge or a panel at home says that achievements, the season or a hero's challenge give something. The Hero Hall's journey also has rewards that show nowhere else, so the bot looks there twice a day. `rewards.rs` knows where each window has its buttons, and only taps those. If a reward doesn't fit into the storages the game asks whether to sell the rest for gems. The user can allow that, otherwise it waits. Ore above the limit would be lost, so it always waits.

### Clan Games

The list of events leads to them while they run. The bot starts the challenge with the most points that attacks fulfill anyway, like destroying buildings or looting gold. While one for the Builder Base runs, the bot stays there and battles until it's done, instead of attacking at home. The game's tables say what each one wants, and its title on the screen tells which one it is (`clan_games.rs`). Which reward to take in the end is up to the user.

### Donating

The bot looks into the clan's chat every few minutes. Donate shows which requests it can help with, and the window behind it has what was asked for in color and all else in gray. The user's list says which of those it may give. If someone asks for nothing in particular it only gives what the user named for that. A card's foot is blue or purple if it costs elixir or dark elixir, and green for gems, so the bot never sees one for gems (`donations.rs`). It looks again after every unit, and stops as soon as something is over the window.

### Items without a place

A building or decoration that's owned but stands nowhere is shown at home as "Unplaced Items". The bot takes it out, and if the game suggests a place that's taken, drags it to open ground (`unplaced.rs`). It's paid already, so it costs nothing.

### Super troops

The user names up to two that stay active, and how much dark elixir always stays. Their building has a sign while none is active and a timer afterwards, so without a sign the bot taps where the building stands in every village, and goes on only if the list opened. It pays with dark elixir only: name, price and the drop have to fit on the troop's page, and the price again in the window that asks once more. It looks once an hour whether one has run out.

### Obstacles

They look different in every season, so the bot doesn't look for trees and stones, but for anything that stands on open ground. It taps it and reads what the game says. Only if name, price and resource are those of an ordinary obstacle in the game's tables, it's removed. Those from events cost something else and are left, because they never come back.

## Builder Base

The boat's bubble is found by its colors, and dragging the map leads from one of its two villages into the other. A battle has one opponent and no loot to choose by. Every card is a camp. A tap places one unit of it, so cards with a count like 4x take several. Its rim tells whether it's ready, fighting or gone. The bot zooms out, moves the base to the middle so every side can be used, and lands where the fewest defenses reach, with the hero in front. If a card stays blue it tries another place.

A tap on a fighting card uses the ability. The game's tables say what each one does: some work once, some again after a while, and some change how the troop fights, which is left to scripts. The bot uses those that work once when the troop is hurt or after a while, because survivors would waste them. A hero's ability gets stronger with up to three charges, which are on its card, so it waits for all three unless the hero is about to die.

Scripts can play these battles, too, with commands of their own for cards and abilities (`builder.d.ts`). The base, units, time and rules are the same as at home (`shared.d.ts`). A script runs once for each village and starts anew: the second base is another one, so places and targets from the first are worth nothing. What matters from it is on the cards: who's hurt, who used the ability and who's new. It can be tried on made-up bases like those for home (`trial/builder.rs`). It sees every camp's health and charges from the cards, and which buildings still stand from the detector, which looks again every few seconds. What a script leaves, the bot does.

The units start in three places next to each other. The detector finds the opponent's buildings, and `landing.rs` looks around the base for where the weakest defenses are in range. How far it is to the hall doesn't count: whoever starts where it's calm lives longer. If that's too close, it tries further out. A base it can't read is attacked from fixed places.

A visit also starts the clock tower's free boost, and upgrades before the battles and again after them. The lists are the home village's, the windows that confirm are others: they don't always say what is upgraded, so the title, the price and its resource have to fit.

## Devices and accounts

One task per device:

    whose turn is it -> switch if needed -> chores -> Builder Base -> search and attack -> repeat

- A message of the game, like a lost connection, says how long to wait or that only the user can help (`recovery.rs`). Questions, like whether to rate the game, are answered.
- If a device is gone, the bot connects it again. If that doesn't help and it's an emulator on the same computer, it's started, and stopped first if it hangs. It gets longer to start each time that didn't help (`revive.rs`). Phones and devices elsewhere can only be waited for.
- The installed game says which version of its files it brings. If that's newer than the tables and pictures the bot has, it gets them from the game's server (`content.rs`). They're prepared in a folder of their own and only used once everything in them could be loaded. Until then, and if it doesn't work, the bot plays with the old ones. New buildings still need a new detector.
- `crates/device/src/emulators` has a file for each brand: where its program is, how it lists its instances, and the commands to start and stop one. LDPlayer, BlueStacks, MuMu, MEmu and Nox on Windows, BlueStacks Air and MuMuPlayer Pro on Macs. Brands share ports, so what's behind a device is the one that runs.
- Anything else, like a container on a server, can have commands in `emulators.json` next to the settings. The bot only reads it: whoever can use the web page shouldn't be able to run programs.
- The computer doesn't go to sleep while a bot plays.
- An account belongs to one device. A device without accounts the game can switch between, so without Supercell ID, has a single one: the village that's open.
- Accounts take turns (`turns.rs`). A turn ends between two attacks, once its time is over or there's nothing to attack for, and whoever has waited longest is next. That's saved in `turns.json`, so a restart doesn't begin with the same one again.
- One that isn't signed in any more is skipped for an hour, one that failed three times in a row for half an hour. A ban only sends that account away. The page says why someone doesn't play.
- Once the game was closed, nobody knows which village is open. The bot looks at the name at the top left, as a picture and letter by letter (`vision/src/screens/name.rs`). If it's the right one it goes on, otherwise it switches. Where it can't switch it leaves another village alone, sends an alert and looks again every hour. Start means the village that's open then. A name that can't be told for sure never stops it.
- After the chores the bot looks at the account's limits. A limit holds if everything in it is reached, like full storages, busy builders or a number of attacks since midnight. Then the bot only looks after the village, pauses for some time or until tomorrow, or stops. If several hold, the strictest counts. During an account's pause the others play, and without one the game is closed. A pause ends early if its limit is changed.
- The user can choose who plays next. The bot finishes its round and switches, whatever kept that account from playing. While it waits it notices that, and changed settings, within seconds.
- What builders, the laboratory and the Pet House do is looked up when something is started or done, and once an hour at least (`chores/upgrading/works.rs`). It's kept in `upgrades.json`.
- Breaks now and then close the game, so they're for the whole device, after a random time and for a random time. So are regular restarts.
- While nobody plays, the game can be opened for a moment once an upgrade is done, if the user wants that. Then the bot only does the chores and closes it again.
- The airship to the Clan Capital and the Forge are found by the boat's bubble: they stand at the same shore in every scenery. Capital Gold goes to the first upgrade in a district's list, which is what the clan has begun, and then to the next ones (`chores/capital.rs`). Builders can craft more of it, if the price could be read and is there: otherwise the game would ask for gems.
- Ranked battles: the bot signs up every week and plays one of the few attacks in each round until they're used up, with the army that's set for them in the game (`chores/ranked.rs`). They're played like the first attack rule that's on, or by a script of their own. A battle there never ends early for its loot, because only stars and damage count. Their button says the same as the usual one, so that is only looked for on the left card.
- Raid weekends: the bot starts the clan's raid if nobody did, and goes on with the district that's furthest along (`chores/raid.rs`). It doesn't know the buildings there. It lands where the game outlines a landing zone in white, at the side with the most in front of it. The player's own raid army is used, and only filled up, because the game wants a full one. Spells follow one by one to where most of the fight is, which only movement tells there.
- Which devices play is kept in `playing.json`, so they go on after a restart of the server or the computer.
- Accounts are recognized by the picture of their card in the game's list. Names can be in any language and aren't in the game's font, so they aren't read. A card has to be alike and clearly more so than any other, otherwise nothing is tapped. Lists longer than the screen aren't scrolled yet.
- An account that's found on another device, too, is recognized by the same picture, also on a screen of another size. It can move there with its id, so its settings, name and past attacks come along. The user can also say which one it is.
- Accounts that were found are switched off at first. If a device has no account that's on, the bot refuses to play, instead of playing whichever village is open. A single one takes over from the open village, with its settings.
- The bot never enters an age, places a building to get past an introduction, or signs in by itself.
- A village that isn't connected to a Supercell ID can be lost by switching, so connect it first.
- A check goes through a device step by step, and stops at the first thing that's missing: the game, the screen's size, touches, the village.

## Alerts

Discord, Telegram and ntfy, as many as the user likes, and all of them get every alert. The bot writes when it has been stuck for 5 minutes, when it plays again, when it crashed, and a summary once a day if the user wants one. Trying again for a moment doesn't count as playing, only an attack does. Problems and limits come with a picture of the screen. Connecting sends a test first. The address or token is in a file of its own that only the user can read, and the API never sends it back.

From Telegram and a Discord bot of their own, users can also ask how it's going and start or stop bots, if they switch that on. Everyone else gets no say. What to do is in `remote.rs`, and how it gets there in `telegram.rs` and `discord.rs`. Telegram is asked for news, and Discord sends commands over a socket that stays open, so nothing has to reach this computer from outside. What was written while the server was off doesn't count. Two that listen with the same token would take each other's messages, so each bot listens once for everyone who may use it.

## Settings

Every account has settings for both villages, a `Config`. Without a name they're its own, and go with it. With a name several accounts can share them, and they stay until they're deleted. Going back to its own starts with a copy. A device only has what counts for everyone on it.

- Every setting has a default in `crates/bot/src/config.rs`, and a file only needs what's different. A typo is an error, not ignored.
- It's a file that can be passed on. It holds no accounts, addresses or tokens.
- What older versions saved is brought up to date by `crates/server/src/older.rs` when the server starts. Before 0.3 devices had a config, and the file from then is kept as `settings-before-0.3.json`.
- Changes are saved at once, there's no Save button. Only the parts that changed are sent, so two open pages don't undo each other. Bots follow them at once, or once an attack is over.

A backup has all accounts and settings in one file, but no alerts, because those are secrets.

Nothing on a page moves when a status changes: a status always has its line, and what comes and goes has a place of its own. In the web app a new setting goes on the page it belongs to. A page has cards, a card with a switch only shows its details while it's on, and the menu says in a word or two what's set. Only what the bot really does is in there.

## Server and web app

- **The API is typed from Rust to the browser.** Every route is registered with its description (`utoipa`), and `pnpm api` makes the client from it. A field renamed in Rust stops the web app from compiling.
- **Plain HTTP** for everything someone does, and one stream of events for everything that changes. Only visible pages listen to it.
- **One WebSocket, only for the live video**, because touches go up on it. The video is off until someone asks for it. It's Android's own recorder, and the server only wraps it as MP4.
- **The picture can be touched at any time**, also while the bot plays. Whoever wants the bot out of the way stops it, and Start goes on from whatever the screen shows.
- Without a password the server only answers this computer. With one there's a login, and either way only the server's own page may use the API.

| What | Stored as |
| --- | --- |
| Devices, accounts, their settings, and scripts | `settings.json` |
| Attacks | `attacks.jsonl`, one line each, the last 1,000 at hand |
| Alert targets, the key for logins | files only the user can read |

## What's needed to run

Nothing from Supercell is in the repo or the app. On the first start the server downloads the game's files it needs from the game's own servers and draws the pictures (`coc_assets::playing`). That's a download of about 125 MB, of which 50 MB stay. A page shows how far it is.

The four trained models come from Hugging Face the same way, 67 MB, each checked against the checksum in `crates/assets/src/models.rs`. Everything else is inside the program: the web app, the touch profile and `touchd` for every kind of processor.

`touchd` runs on the device and plays gestures on its touchscreen. It uses the existing one where it may, and creates one otherwise, which takes root in containers but not on phones. BlueStacks lets it use its own without root. It listens on an abstract socket, which adb reaches directly, and answers every gesture. A pipe would be simpler, but Android doesn't let a shell create one on phones. While the bot plays, it regularly sends a key that does nothing, so a phone's screen stays on without changing its settings.

## Testing

| What | Needs |
| --- | --- |
| Rules, plans, settings, turns, scripts | nothing |
| Recognition: saved pictures against checked answers | `data/` |
| The whole thing | a device |

Tests on real pictures are skipped without `data/`, because screenshots don't go into git. When something goes wrong on a device, its picture becomes a test first.

## Rules that keep it maintainable

- Dependencies only go down, as above.
- Every number someone might want to change is a setting or a named constant with its reason.
- Errors say what the bot was doing.
- New crate, trait or abstraction only when a second user needs it.

## Risks

| Risk | What we do |
| --- | --- |
| Accounts can be banned | Human-like touches and breaks lower the risk, nothing removes it |
| A game update changes a screen | Words and pictures come from the game itself, and what isn't recognized isn't tapped |
| Untested so far | Real phones, BlueStacks, Town Halls above 13 as attacker |
