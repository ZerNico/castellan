# Releasing

Commits on `main` follow [Conventional Commits](https://www.conventionalcommits.org). From them [Release Please](https://github.com/googleapis/release-please) keeps a pull request with the next version and its changelog. Merging it makes a draft release. The workflow then builds the Docker images and desktop apps, starts each image once, and publishes the release at the very end. If something fails, the draft stays: run the failed jobs again.

Before the first release, on GitHub:

1. Allow Actions to create pull requests (Settings, Actions, General).
2. Set the variable `CASTELLAN_RELEASES` to `true`.
3. After the first image is there, make the package public.

New models go to Hugging Face first. `crates/assets/src/models.rs` has the commit they're loaded from, so older versions keep the ones they were made for.
