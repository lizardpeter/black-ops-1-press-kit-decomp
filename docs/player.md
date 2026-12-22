# C++ player

Qt 6 Widgets and Multimedia (C++20 for the host, C++17 for the library). No Flash or Adobe code at run time. Two executables share one host: `presskit_player` reproduces the original, `presskit_player_enhanced` adds the fixes in `enhanced/` and working menu music.

```sh
cmake -S . -B build -DPRESSKIT_BUILD_PLAYER=ON -DCMAKE_BUILD_TYPE=Release && cmake --build build
python3 tools/fetch_payload.py --dest originals --manifest original-hashes.tsv
python3 tools/export_player_art.py originals prepared --ffdec path/to/ffdec.jar     # FFDec 26.5.0
build/faithful/presskit_player prepared
```

`export_player_art.py` rasterizes script-free copies of the movie: the 105 foreground and 221 background frames, and the settled menus and control bars again with every button in its over and down state. The player shows a button's state by drawing that button's area from the matching export, so hover and press art is the original's.

- **Controls:** play/pause and seek handle use the FLVPlayback skins shipped in the movie. As in the original, only the 75 px handle is draggable; the enhanced player also accepts clicks on the bar. Counters use the embedded Molot font.
- **Buttons:** a release only counts on the button where the press began.
- **Sound:** every cue plays with its original volume envelope on its own voice. Qt has one volume per output, so left and right (which differ by at most 4%) are averaged.
- **Machines without a sound device** play silently.

Tests: `--smoke` decodes the intro and a trailer and walks the logic. `--capture <dir>` drives a scripted tour with real mouse events and saves a picture of each screen; CI runs both.

The window opens at 1280x720 with the launcher centred. The original launcher opened as a 500x300 window and switched to fullscreen, as this player does on YES PLEASE.
