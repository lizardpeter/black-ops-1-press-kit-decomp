# Call of Duty: Black Ops press kit, decompiled

A reconstruction of the 2010 press kit CD-ROM: its Flash launcher and menus, rebuilt as native code that needs no Flash.

**[Open it in your browser](https://lizardpeter.github.io/black-ops-1-press-kit-decomp/)** (needs WebGPU)

**The original scripts are fully matched:** all 23 of them, with 73 functions, compile from readable source to the exact original bytecode ([docs/matching.md](docs/matching.md)). The native versions were compared on screen and by audio level with the original movies running in a Flash emulator: see [docs/original-comparison.md](docs/original-comparison.md).

## What is here

| directory | contents |
|---|---|
| `enhanced-rust/` | **Main target.** Rust and wgpu, for browsers (WebAssembly/WebGPU) and desktop. Drawn from the original vector and bitmap data at any resolution. Adds working menu music and removes the original's flashing menu transitions. |
| `faithful/actionscript/` | The matching source of the original movie, with a compiler that proves it. |
| `faithful/` | C++17 logic and a Qt 6 player that reproduce the original, bugs included. |
| `enhanced/` | The same C++ player with opt-in fixes. |

## Building

- Web and Rust desktop: [enhanced-rust/README.md](enhanced-rust/README.md)
- C++ players: [docs/player.md](docs/player.md)

Original media is not in this repository. The tools download it from the project's public storage and verify every file.

## Layout

`analysis/` generated from the originals · `records/` function identities and the bug ledger · `docs/` technical notes · `tools/` extraction and test pipelines · [STATUS.md](STATUS.md) generated progress

The Adobe projector and its bundled video components are out of scope ([docs/application-scope.md](docs/application-scope.md)).

This is an independent reconstruction. The original media belongs to its respective rights holders.
