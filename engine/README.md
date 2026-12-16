# Browser reader

Run these commands from the checkout root with Python 3.9+ after fetching the Git LFS assets.

```sh
python3 tools/build_web.py data/verne data/tide --output dist/web
python3 -m http.server --bind 127.0.0.1 --directory dist/web 8000
```

Open [the reader](http://127.0.0.1:8000/). The ordinary build also works by opening `dist/web/index.html` from disk. `?book=tide&lang=ja` selects an edition. An explicit fragment such as `#ch19-2` opens the second passage of chapter 19 in the linear edition. Use `--mp3` on devices without Ogg Vorbis support. MP3 conversion needs FFmpeg with libmp3lame. The default build keeps the checked-in Ogg files.

Use one or more book directories. With no argument the script reads the book id from `data/default.txt`. Its output directory is a disposable build. Only the referenced files under the selected book roots are collected.

## Reader

- Choose **Story** for linear playback or **Adventure** to make choices. Each book has separate positions for these two modes. The ending gallery survives a restart.
- Select **Chapters**, or the current title next to it for individual passages. In Adventure, jumping forward stops at the first outstanding decision. Going back past a decision restores the earlier clues.
- Pausing, changing language at the same scene and scrubbing use the narration timeline. Word boundaries and highlight positions are measured in the current spoken language. The controls also let you change speed, mute and stop after one chapter.
- **Last choice** restores a checkpoint including the inventory before the choice. A gallery replay leaves the main bookmark alone.
- Keyboard controls in the standalone browser build are Space or Enter to play, left and right arrows for scenes, up and down for speed, Q and E for passages, M for chapters, L for language, V for mute, F for fullscreen and Backspace to revisit a choice. In a choice or menu use arrows and Enter.

## Files

- `score.js` owns reading progress, flags, branching and replay. It has no browser dependency.
- `stage.js` draws the book's atlas parts in painter order. It interpolates transforms in stage coordinates, scales source rectangles for reduced-resolution atlases and draws the scene effects.
- `reader.js` drives the UI, narration, timed effects, captions and transitions. The page uses classic local scripts and does not fetch book data at runtime.
- `web.js` supplies browser storage, links and keyboard controls. `gizlet.js` uses the player bridge for mapped input, activity and saves. [Xiaohongshu](../xhs/README.md) supplies its own platform adapter.
- `index.html`, `style.css` and `frame.svg` form the theatre and reading controls. The build script embeds the decorative frame and edition metadata.

## Gizlet web package

```sh
python3 tools/build_web.py data/verne data/tide --gizlet --output dist/gizlet-web
```

The hosted entry imports the player's `/sdk/input/1.js`. For local testing point `GIZLET_INPUT_SDK` at the matching `gizlet/device-input/web/src` directory. The test serves the SDK on localhost and runs both standalone and sandboxed iframe cases. The frame waits for the host's storage before loading a book.

## Checks

```sh
node tests/web/score.cjs data/verne data/tide
node tests/web/play.cjs dist/web
node tests/web/media.cjs dist/web
node tests/web/play.cjs dist/gizlet-web gizlet
```

The score test only needs Node.js 18+ and also accepts `dist/web/books.js` or the one from an unpacked mini-tool. It replays the route fixtures in `tests/routes/`, including both secret choices at the same fork. The media test loads all images, draws each scene and compares audio durations with the timing tables. The interactive browser test expects Verne as the first book. Run `npm ci --prefix tests/web` and `tests/web/node_modules/.bin/playwright install chromium` for browser tests. They also support `PLAYWRIGHT` set to the absolute path of playwright-core plus `CHROME_BIN` set to a local Chrome executable.
