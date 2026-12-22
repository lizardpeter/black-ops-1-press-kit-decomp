# Comparison with the running original

The original launcher and press kit SWFs were run in Ruffle (0.8.0) with `tools/compare_original.mjs` and compared with the rebuilds on 2026-12-22. Ruffle is an independent Flash runtime, not Adobe's, and it cannot decode the MP4s: videos were not compared, and one byte of the served movie was changed to skip the intro. No other part of the original was modified.

## Screens

Mean absolute difference per channel, out of 255, against the Rust/WebGPU site in Chrome at 1280x720. Regions avoid the animated background.

| region | difference |
|---|---:|
| Screens panel | 0.20 |
| Screens thumbnails, first one hovered | 0.02 |
| Welcome panel | 0.60 |
| Videos panel | 1.09 |
| Videos panel, first trailer hovered | 1.71 |
| Sidebar | 1.85 |
| Wallpapers panel | 2.60 |

The rebuild deliberately converts seven embedded Adobe RGB images to sRGB; Ruffle ignores their profiles. The wallpaper preview is one of them. The causes of the smaller differences were not isolated.

Navigation, hover art, gallery loading and counter, media controls and closing a player back to its menu behaved the same.

## Sound

The output level confirms how the original really sounds:

- The reel (sound 52) fades out 3.6 s after frame 2, although the MP3 is 68 s long.
- The gunfire ambience (sound 1) starts at frame 56 at about 34% and fades to silence over 6.24 s.
- After that the menus are silent apart from button sounds. Opening Videos, where the script calls `music.start(0,999999)`, starts nothing: `music` is not defined in either movie. See B0002 in `records/bugs.tsv`.

The faithful C++ player reproduces this. The enhanced C++ player and the Rust builds loop the ambience at the original level, stopping for trailers, as the scripts intended.

Every button's hover (sound 28) and press (sound 2, or 154 for trailers) level comes from its DefineButtonSound tag.
