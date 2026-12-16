# Shadow Theatre · 剪影戏 · 影絵劇

An interactive read-along theatre for Gizlet handhelds, macOS, Windows and browsers. Two players interpret the same illustrated stories, gesture tracks and timestamped voices. All book assets are local.

[Open the Gizlet Store](https://gizlet.io/github.com/idy/storybook) · [Play online](https://gizlet.io/play/github.com/idy/storybook) · [Releases](https://github.com/idy/storybook/releases)

![Shadow Theatre cover](store/cover.png)

## Read

* **Journey to the Centre of the Earth** is an abridged retelling of Jules Verne's 45 chapters. Story mode follows the book. Adventure mode adds 30 decision points, a gallery and 11 alternate endings alongside the original one.
* **The Tide Bell** is a short, independent story about a duck calling a boat home. Open the bookshelf to switch books. Each book has its own progress.
* Read along with the recorded narration in Chinese, English or Japanese. Each spoken character or word lights up. Switch languages on the same line, adjust the speed between 0.75× and 1.5× or turn off the sound.
* Choose the interactive route to revisit a decision. Returning to a fork restores your clues as they were then. A completed ending remains in your gallery.

The native reader uses large captions and high-contrast button prompts. Pause to see the language, speed and playback time. Menus and the chapter directory show up to five entries at a time. The application ID stays `io.github.idy.storybook`, so existing bookmarks and endings carry over.

On a handheld, use A to start, pause or confirm, B to open the menu or go back, left/right to move through the story, up/down for options or speed, L/R for passages, X for language, Y for sound, Start for chapters and Select for the previous decision. Desktop keyboard and controller bindings come from Gizlet's input settings. The standalone browser also supports touch and [keyboard shortcuts](engine/README.md).

## Local setup

Install Git LFS before checking out the artwork. For native development use Rust 1.88 or newer, CMake, a C/C++ compiler, libclang and the libraries needed to build raylib 6.0 (X11 and OpenGL development headers on Linux). Python 3.11+ reads packaging metadata. Node.js 18+ runs the browser score tests. See the [CI jobs](.github/workflows/store-ci.yml) for platform prerequisites.

```sh
git lfs install
git clone https://github.com/idy/storybook.git
cd storybook
git lfs pull
./scripts/dev.sh test
./scripts/dev.sh run
./scripts/dev.sh run --book data/tide
```

The app reads packaged content relative to `GIZLET_APP_DIR` or the current directory. It uses `GIZLET_SAVE_DIR` for native saves, with a local `save/` fallback for development. `GIZLET_LANG` selects the initial language. The runtime font directory takes precedence over the bundled Gizlet Sans fallback.

## Build a book

The default book is in `data/default.txt`. Each book directory contains its own `book.json`, chapter scripts, optional choices and endings, puppet atlases and Ogg Vorbis sound. See the [format guide](docs/books.md) and [two-chapter example](data/tide/book.json). Changing books takes no edits to the players.

```sh
./scripts/dev.sh web
python3 -m http.server --bind 127.0.0.1 --directory dist/web 8000
# Or build a standalone single-book edition.
python3 tools/build_web.py data/tide --output dist/tide
```

[Web tests and the Gizlet player bridge](engine/README.md) use Playwright. The standalone reader also opens directly from the generated index file.

### Xiaohongshu

Run the [single-book packaging tool](xhs/README.md) manually. Install FFmpeg with libmp3lame, ffprobe and cwebp. The offline H5 edition includes the selected book's English audio, captions, effects, choices and ending tracks. The tool checks the archive limits before it writes a file. CI checks the source and data only for this platform.

```sh
python3 tools/pack_xhs.py data/verne --check
python3 tools/pack_xhs.py data/verne
# dist/xhs/verne.zip
```

## Gizlet distribution

Run `./scripts/dev.sh package` for the ARM64 handheld or pass one or more package targets from [gizlet.toml](gizlet.toml). For the handheld install Zig, the Rust Linux ARM64 target and set `GIZLET_RAYLIB_LIB` to the Runtime 1 directory containing `libraylib.so` from `bazel build --config=r36s //runtime:raylib` in [gizlet/os](https://github.com/gizlet/os). Use macOS for both Mac targets and a Visual Studio/LLVM toolchain on Windows. The hosted web package uses the JavaScript player and the Gizlet guest bridge.

```sh
./scripts/dev.sh package aarch64-apple-darwin x86_64-apple-darwin
./scripts/dev.sh package x86_64-pc-windows-msvc
./scripts/dev.sh package wasm32-unknown-emscripten
```

Each GZL contains its executable or web entry, both books, graphics, narration, effects, attribution, manifest and SHA-256 checksums. Main-branch pushes publish development builds through Gizlet's GitHub workflow. A matching version tag on main publishes a stable release. [License](LICENSE) · [Artwork, voices, sound effects and library notices](ASSETS.md).
