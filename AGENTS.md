# Agents

- `pnpm check` must pass before committing. `README.md` has the layout and commands.
- Never commit game files, sprites, screenshots, recordings, datasets or models. They all live in `data/`, which git ignores.
- Keep it simple: add a crate, package, tool or abstraction only when a feature needs it.
- Screens, buttons and numbers are recognized with templates and anchors. A trained model is used only where that can't work, like finding buildings.
- No AGPL or GPL code or models.
- The API is described in `crates/server/src/api.rs`. After a change run `pnpm api`, and never edit `apps/web/src/generated` by hand.
- UI components come from ui-sdk (`@ui-sdk/react`, beta). Before using one, read its page under `apps/web/node_modules/@ui-sdk/react/docs/components/`. Colors are tokens in `apps/web/src/styles.css`.
