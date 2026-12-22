# Enhanced Rust

Rust 1.100.0 workspace, independent of the C++ builds.

- `crates/core`: application state, timeline, hit regions, button and sound behaviour. No platform code.
- `crates/renderer`: wgpu renderer for the original vector meshes, bitmaps, text and blur.
- `crates/web` with `web/`: the browser host.
- `crates/app`: the desktop host. Uses `ffmpeg`, `ffprobe` and `ffplay` from `PATH` for media.

## Assets

`.github/workflows/webgpu-test-build.yml` is the reference recipe: it fetches the two verified SWFs, runs `tools/prepare_compact_assets.py`, and adds the 44 original media files. The finished asset directory holds `art/` and `payload/`, and also ships inside every site build as `assets/`.

## Run

```sh
cargo run --release -p presskit-app -- path/to/assets     # desktop
sh tools/build_web.sh                                     # web: needs wasm-bindgen-cli 0.2.130
python3 tools/serve_web.py                                # serves web/ on http://127.0.0.1:8080
```

`file://` does not work for the web build.

## Test

```sh
cargo test --workspace
node --test web/*.test.mjs
xvfb-run -a -s "-screen 0 3840x2300x24" node tools/browser_test.mjs screenshots   # whole site in real Chrome
```

`browser_test.mjs` first proves that the browser can show WebGPU at all, then walks every screen, video, screenshot, wallpaper and sound, and compares the visible pixels with the GPU's output. Every push to `main` that touches this directory runs all of it, including comparison of all 105 menu frames with the original artwork, and deploys to GitHub Pages only if everything passes.

## Differences from the original

- Menu music loops, as the original scripts intended (bug B0002).
- Menus switch without the original's flashing blank frames.
- Clicking anywhere on the seek bar jumps there, and the bar fills with progress.
- Gallery Next waits for the current image without losing count.
- Embedded Adobe RGB images are colour-managed.
- Quitting in a browser leaves fullscreen and offers to reopen.

## Shaders

Sources are in `shaders/*.slang`; the checked-in WGSL is generated with Slang 2026.22.1 by `tools/compile_shaders.py`, except `filter.wgsl`, which is hand-written with a matching Slang source.

Format history and validation notes: [docs/enhanced-rust-log.md](../docs/enhanced-rust-log.md).
