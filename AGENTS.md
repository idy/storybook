# Storybook

Read [README.md](README.md) for the supported readers and [docs/books.md](docs/books.md) before changing the data format. Keep both players and both example books working.

* Run `./scripts/dev.sh test`, `cargo fmt --check` and `cargo clippy --locked --all-targets -- -D warnings` before committing. Rebuild affected packages with `./scripts/dev.sh package` after packaging or content changes. Use `./scripts/dev.sh run` for interactive native review.
* Keep IDs, archive layout and saves compatible. Keep story data out of the player. For new media, fetch LFS objects, validate the atlas and audio timing, and document attribution in ASSETS.md.
* Exercise 640×480, 1024×768 and wide layouts. Use gizlet-device-input and the hosted web guest bridge, honor the launcher's button mappings and locale, and save native progress under GIZLET_SAVE_DIR. Review `store/capture.sh` and `store/illustrate.cjs` when replacing listing artwork. Run `store/listing.sh` to rebuild JPEGs and leave the icon and Store-facing images in regular Git.
* Preserve the GitHub distribution route. Pushes to main create development builds. Matching version tags release stable packages. Keep `gizlet.toml` at a plain version and raise it after stable releases. Keep Xiaohongshu builds manual and restricted to one book per archive.
* Keep build instructions and controls current. Use the Gizlet developer migration guide for platform changes. Project conventions started from gizlet/skill at a4b8e6a3474ff527400b2017a8354f121d9489f1.
