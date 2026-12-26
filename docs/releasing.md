# Releasing

Commits on `main` follow [Conventional Commits](https://www.conventionalcommits.org). From them [Release Please](https://github.com/googleapis/release-please) keeps a pull request with the next version and its changelog. Each time it changes, the checks run on it, so merge it when they're green. The apps are built on Mondays and Thursdays to try it. If something about that changed since then, run the workflow Builds before. Merging it makes a draft release. The workflow then builds the Docker images and desktop apps, starts each image once, and publishes the release at the very end. If something fails, the draft stays: run the failed jobs again.

The desktop app updates itself from the latest release. `tools/update-feed.sh` signs its files and writes `latest.json`, which the app reads. The app only installs what's signed with the key that belongs to `pubkey` in `tauri.conf.json`. It's the secret `CASTELLAN_UPDATE_KEY`, and it needs a backup: without it everyone has to install the next version by hand.

Then write a few sentences for users at the top of the release: what's new and what they have to do.

Before the first release, on GitHub:

1. Allow Actions to create pull requests (Settings, Actions, General).
2. Set the variable `CASTELLAN_RELEASES` to `true`.
3. After the first image is there, make the package public.

New models go to Hugging Face first. `crates/assets/src/models.rs` has the commit they're loaded from, so older versions keep the ones they were made for.
