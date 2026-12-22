# Agents

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` must pass before committing. `README.md` has the layout and commands.
- Never commit game files, sprites, screenshots, recordings, datasets or models. They all live in `data/`, which git ignores.
- Keep it simple: add a crate, package, tool or abstraction only when a feature needs it.
- Screens, buttons and numbers are recognized with templates and anchors. A trained model is used only where that can't work, like finding buildings.
- No AGPL or GPL code or models.
