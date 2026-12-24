# Agents

Castellan is a Clash of Clans bot that plays through the screen. `docs/design.md` says how it's built and why, `docs/development.md` has the folders and commands.

## Local development

- `pnpm check` must pass before committing. Single tests: `cargo test --release -p coc-bot NAME`.
- Commits are Conventional Commits, because the changelog is made from them.
- The API is described in `crates/server/src/api.rs`. After a change run `pnpm api`, and never edit `apps/web/src/generated` by hand.

## Boundaries

- Never commit game files, sprites, screenshots of the game, recordings, datasets or models. They all live in `data/`, which git ignores.
- No code from other bots, also not translated. No models or libraries under the GPL or AGPL either.
- Never spend gems. Nothing is tapped that wasn't recognized, and a price is read again right before it's paid.
- `vision` has no I/O, clock or memory. Taps go through `Screen`, adb only through `device`.
- What's recognized on a screen is built from `Place`, `Text`, `Number` and `Color` in `crates/vision/src/scene.rs`, each with a name that says what it is. No bare numbers. `cargo run --release -p coc-bot --example see PICTURE.png` tells what the bot sees.
- What the bot waits for goes through `Screen::until` or `until_still` (`crates/bot/src/screen/waiting.rs`), not through a loop of its own.
- Screens, buttons and numbers are recognized with templates and anchors. A trained model is used only where that can't work, like finding buildings.
- Attack scripts get no files, network or processes. Commands of the user's own are read from a file and never come through the API.

## Style

- Keep it simple: add a crate, package, tool or abstraction only when a feature needs it.
- Comments and docs are short, in plain words. Labels in the UI are, too, without explanations below them.
- UI components come from ui-sdk (`@ui-sdk/react`, beta). Before using one, read its page under `apps/web/node_modules/@ui-sdk/react/docs/components/`. Colors are tokens in `apps/web/src/styles.css`.
