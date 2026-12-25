# Alerts

Under General, Castellan can write to you when a bot is stuck, when a limit is reached, and once a day how it went. You can connect as many places as you like, and all of them get everything. Connecting sends a test first.

From Telegram and your own Discord bot you can also control the bots, once you switch that on. Only you can: the bot answers nobody else.

## Discord channel

The simple way, only for alerts.

1. In your server open the channel's settings, then *Integrations* and *Webhooks*.
2. Create a webhook and copy its URL.

## Discord bot

A bot of your own. It writes to you directly, and you can control Castellan with it.

1. Open the [Discord developer portal](https://discord.com/developers/applications) and create an application.
2. Under *Bot*, choose *Reset Token* and copy the token. It doesn't need any of the intents.
3. Bots can only write to people on the same server. Under *Installation*, open the install link and invite it to a server you're on. If you skip this, Castellan gives you a link.
4. Your user ID: turn on *Developer Mode* in Discord's settings under *Advanced*, then right click your name and copy the ID.

If the commands don't show up when you type `/`, restart Discord.

## Telegram

1. Write `/newbot` to [@BotFather](https://t.me/BotFather) and copy the token it gives you.
2. Write anything to your new bot, otherwise it can't write to you.
3. Your chat ID: [@userinfobot](https://t.me/userinfobot) tells it. For a group it starts with a minus. Groups only get alerts, because anyone there could control the bots.

## ntfy

Choose a topic nobody can guess, subscribe to it in the [ntfy](https://ntfy.sh) app, and use its address, like `https://ntfy.sh/my-secret-topic`.

## Commands

| | |
| --- | --- |
| `/status` | What all bots do, with their numbers |
| `/picture` | What the device shows |
| `/start`, `/stop` | Starts or stops a bot |
| `/pause` | Pauses a bot after its attack, `/start` lets it go on |
| `/next` | Plays an account next |

With several devices or accounts, add the number from `/status`, like `/stop 2`.
