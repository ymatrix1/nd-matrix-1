# B3 Bass key-down partials on the real note-on path

**Checked:** 2026-12-22
**Sources (local, never committed):** the OS v1.66 update file, `target/fw_unpacked/bank0_{CODE,SRAM}.bin`, the booted ARM harness. Tracked data: [bass-real-keys.csv](data/bass-real-keys.csv), positions only (`key,entry,wheel,window,index`). The weights and levels are not stored (D128, s2).
**Question:** what does a real B3 Bass note-on write for each key, at which level, and can the opt-in stage take it as is?

## Method

`tools/arm_bass_real_capture.py` runs the Bass object's level update `0xC00BDC2C` for a pair of drawbar positions ([organ-keydown-gain](organ-keydown-gain.md) s7), plays one key from that state and reads the DSP writes. A **partial** is a generator weight word followed by a window word. Window words are written accumulated, so a partial's weight is what it adds.

```bash
uv run --with unicorn --with capstone python tools/arm_bass_real_capture.py target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin keydown.snap --keys docs/research/data/bass-real-keys.csv
```

The run takes about 8 minutes.

## 1. Eight partials per key

Every key 24..108 writes 8 partials: 2 in window 1 (entries of the first item) and 6 in window 2 (the second item). The window index is `key - 24 + offset`, the generator wheel `key + offset'`.

| Keys 24..47, partial | Window | Wheel - key | Index - (key - 24) | Reading (ASSUMED) |
|---|---|---|---|---|
| 0, 1 | 1 | -12, 0 | 0, +12 | harmonics 1, 2 of the 16' (an octave below the key) |
| 2..7 | 2 | 0, +12, +19, +24, +28, +31 | the same | harmonics 1..6 of the 8'; partials 2 and 3 also take a level part from the 16' drawbar |

At key 48 partial 1 moves **up**: wheel - key goes from 0 to +7 and its index from +12 to +19 (the third harmonic of the 16' in place of the second). From key 61 up the partials fold down by an octave, one after another; `bass-real-keys.csv` holds every key. VERIFIED (run).

## 2. Weights, levels and gains

| Finding | Result | Tag |
|---|---|---|
| Generator weights | the 632 writes on wheels 36 and up equal `T[wheel][n]` of the stage's table ([organ-farfisa-bass](organ-farfisa-bass.md) s12) bit for bit; 48 writes of the 16' go to wheels below 36, which that table lacks | VERIFIED (run) |
| Window weight against level | weight per level unit is the same at 8/8 and 4/4 (keys 36, 60, 84, difference 0) | VERIFIED (run) |
| Level of an entry | part from the 16' position plus part from the 8' position, all 81 pairs exact | VERIFIED (run) |
| Level law | each part is `trunc(curve[p] * k)`, `curve` = `0 3 6 13 22 39 62 87 127`, `(k16, k8)` per entry = `(0.55, 0) (0.7, 0) (0.35, 0.75) (0.28, 0.6) (0, 1.1) (0, 0.84) (0, 0.53) (0, 0.35)` (float literals of `0xC00BDC2C`); all 648 levels of the 81 pairs equal the captured ones (`b3_bass_partials.rs`, `tools/organ_bass_alloc.py`) | VERIFIED |
| Partial weight | `16 * taper * level * 2^-23`; the taper is the low byte of word `8 (key - 24) + entry` at `bank0_CODE` `0x27ECDC` (OS v1.66, found by content hash in v1.68); all 680 captured weights bit exact (`the_tapers_of_the_file_give_the_captured_weights`) | VERIFIED |
| Gain words | one per window: `0xB44C9` (window 1) and `0xB44CB` (window 2). One key: a quarter of the sum of its weights in that window | VERIFIED (run, keys 36, 60, 84) |
| Chords | each gain word is the sum of the keys' gain words (36+48: `0.0288963 = 2 x 0.0144482`); `G` above 0.5 not reached in these runs | VERIFIED (run, 4 chords) |
| Chord window words | differ from the sum of the single keys in about 40 words, by up to 5.7e-5 (smallest weight 4.2e-3), some of them words no key of the chord uses | OPEN |

The stage writes `0xB44CB` in no drawbar path; here it is the gain of the whole 8' window.

## 3. What the capture does not cover

A note-on also writes voice records (`0x954E6..`, `0x9559C..`, `0xB4246..`), and they are not a fixed block per key:

| Observed (boot levels, one session) | Tag |
|---|---|
| Records for keys held together share one area of 70 words in the first range, 40 written per key-down, at starts that move with what is held | VERIFIED (run), rule OPEN |
| A key-up writes records too (release), and rewrites window and gain words | VERIFIED (run), values not decoded |
| A second key-down or a key-up can write about 180 more words (window residue above, `0xB2F25..`) | VERIFIED (run), rule OPEN |

## Implications

- The key tables of the real path are small and regular: 8 partials per key, a level table per drawbar position and two additive gains.
- The opt-in stage takes them, with the voice allocator and release records of [organ-bass-allocator](organ-bass-allocator.md) (2026-12-23). The chord residue of s2 is the periodic leakage routine (same note, s5).

## Follow-ups

None open here; see [organ-bass-allocator](organ-bass-allocator.md).
