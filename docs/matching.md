# Byte-matching the original movie

`faithful/actionscript` holds the source of every script the press kit's authors wrote: 13 frame scripts, 4 background pauses, 4 component skins and 2 sets of component parameters. That is all 73 authored functions plus the code around them.

```sh
python3 tools/fetch_originals.py launcher originals
python3 tools/fetch_originals.py presskit originals
python3 tools/swf/match.py originals --out rebuilt
```

`match.py` compiles each script with `tools/swf/as2c.py`, puts the result in place of the original bytecode, reassembles both movies and compares them. It exits with an error unless every byte is equal. CI runs it on each change.

## Result

| movie | scripts | script bytes | uncompressed movie |
|---|---:|---:|---|
| launcher | 1 / 1 | 482 / 482 | identical, 56,597 bytes |
| presskit | 22 / 22 | 10,381 / 10,381 | identical, 3,147,604 bytes |

**What this does not cover.** Artwork, fonts, sounds and Adobe's bundled FLVPlayback classes are copied from the original, not rebuilt from source. The rebuilt `.swf` files are also compressed differently: no level and memory setting of current zlib reproduces the original stream, so the comparison is made on the uncompressed movie, which is what Flash executes.

Matching bytecode proves the source is equivalent, not that it is the authors' exact text. Comments, spacing and forms that compile alike (`for` or `while`, `x += 1` or `x = x + 1`) cannot be recovered.

## How Flash compiled it

Rules recovered from the bytecode and implemented in `as2c.py`:

- A literal `0`, including an argument count of zero, is a double; other integers are 32-bit.
- Consecutive pushes share one action until another action or a branch target.
- Strings enter the constant pool in order of first use, functions included.
- `cond ? a : b` emits `b` first and jumps over it.
- `-(a) / 2` negates last: `0 - (a / 2)`.
- Functions that use `this`, `_root` or parameters keep them in registers, in that order (DefineFunction2). Others use plain DefineFunction.
- `_ymouse` read as a variable becomes a GetProperty action.
- `gotoAndPlay("Label")` is GoToLabel then Play. Decompilers show it as `gotoAndStop` followed by `play`.
