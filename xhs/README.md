# Single-book mini-tool

The [browser reader](../engine/README.md) supplies the stage and branching logic. The mini-tool contains a single English edition with its own narration, timing data, choices, endings and effects. Only local assets are loaded. This is a manual package, with no CI upload or publishing step.

## Build

Use Python 3.9+, FFmpeg with ffprobe and libmp3lame, and libwebp's cwebp. Run `git lfs pull` in a fresh clone. From the repository root:

```sh
python3 tools/pack_xhs.py data/verne --check
python3 tools/pack_xhs.py data/verne
python3 tools/pack_xhs.py data/tide --output-dir dist/xhs
```

`--check` transcodes and verifies in memory without saving a ZIP. Normal output is `dist/xhs/<book-id>.zip`. Specify the directory containing `book.json` to select a different book. The packager follows its media and chapter references. It rejects missing assets, unresolved LFS pointers and paths that leave the book.

The default profile uses 24 kbps mono MP3 and WebP at 62% of source width and height with quality 64. These settings leave room for all the endings and sound effects in the Verne edition. Keep the narration clear when adjusting `--scale`, `--quality` or `--bitrate`. Recheck the resulting package's size and audible timing after changes. Source files remain intact.

## Runtime

The [resource rules](https://miniapp-sandbox.xiaohongshu.com/minitool/guide/docs/capability-resource-loading) require local paths and external scripts. The [container reference](https://miniapp-sandbox.xiaohongshu.com/minitool/doc) describes media support. `platform.js` uses the injected mini-tool APIs to leave space for the system buttons and [store reader progress](https://miniapp-sandbox.xiaohongshu.com/minitool/guide/docs/platform-api-storage). When the SDK is unavailable or denies access, progress lasts only for the current session. The mini-tool has no WebAssembly, external links, CDN or browser storage fallback.

## Verify

```sh
python3 -B tests/xhs/test_pack.py
unzip -t dist/xhs/verne.zip
unzip -q dist/xhs/verne.zip -d dist/xhs/verne
node tests/web/score.cjs dist/xhs/verne/books.js
node tests/web/play.cjs dist/xhs/verne xhs
node tests/web/media.cjs dist/xhs/verne
node tests/xhs/simulator.cjs dist/xhs/verne.zip
```

Use a fresh extraction directory each time. The browser tests use Playwright as described in the engine guide. The last test exercises the exact ZIP in the official PC simulator. Set `XHS_SIMULATOR` to an installed `node_modules/@skillbuilder/miniapp-simulator` directory with jszip installed alongside the scoped packages. It runs locally with iPhone and Nexus profiles and can save screenshots in an existing directory set by `SHOTS`.

The [ZIP checklist](https://miniapp-sandbox.xiaohongshu.com/minitool/guide/docs/h5-zip) covers the compressed and expanded file limits, package validation, preview and device tests. On the creator platform use the current submission instructions and verify this same ZIP on iOS and Android. Listen to the first chapter, the cave fork and an ending. Check the choices, moving highlights, pause while hidden, progress after reopening, and resizing. Desktop simulation cannot establish either device's real frame rate or audio behavior.
