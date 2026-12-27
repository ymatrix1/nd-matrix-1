# Held piano note: the hold decay `F+7` against the LLE

- **Checked:** 2026-12-26
- **Sources (local, never committed):** OS v1.66 images (`ns4 inspect --unpack`, `tools/ns4_dsp_images.py`, `ns4_dsp_ldr.py` / `ns4_dsp_raw.py`), factory `.npno` files of the v1.66 backup, `lle_engine_run` (tiers `sb-native` / `uop-native`), `ns4 render-patch`, `tools/arm_piano_loop_words.py`.
- **Question:** with no keyboard, does the SMP's level law of a held note (`F+7` before the loop, `F+6` inside it, [piano-sample-end](piano-sample-end.md)) show in the LLE's audio, and does the native default follow it?

## 1. Short answer

| Finding | Tag |
|---|---|
| The native default applied only `F+6`. It drifted 6.7 to 9.7 dB above the LLE over a held note | EMPIRICAL (4 notes, 2 sounds) |
| `--piano-slew-fw` (same laws, bit exact slew) follows the LLE envelope within 0.5 to 1.0 dB | EMPIRICAL (same notes) |
| With `F+7` on the engine envelope the default follows it within 0.5 to 1.0 dB, through loop entry and loop seams | EMPIRICAL (same notes) |

The absolute offset between the two sides is not part of this: every series starts at 0 (ns4-gf6r).

## 2. Runs

LLE: firmware routing, effects off, `--smp-gates 1000` (stand-in, D1575), note on at tick 1,500, held:

```bash
target/release/lle_engine_run --dir DIR --runs 1 --arm-tier sb-native --sharc-tier uop-native \
    --keep-boot-ports --volume 127 --library SOUND.npno --npno SOUND.npno --library-bind-after 200 \
    --fx-routing firmware --fx-reverb off --smp-gates 1000 --note-on 1500:60:100 --ticks 241500 --wav lle.wav
```

Native: `ns4 render-patch "<factory program of the sound>" --backup BK.ns4b --note N --velocity V --frames F`. Level: RMS in 250 ms windows every 0.5 s. Table: native minus LLE, minus its value in the first window, dB.

| Note | Held | Native before (`--legacy-piano-hold-decay`), at the end | Native now, largest | `--piano-slew-fw`, largest |
|---|---|---|---|---|
| Astoria Grand 36, v100 | 5.5 s | +6.7 | +0.4 | +0.4 |
| Astoria Grand 60, v100 | 9.5 s | +7.1 | +0.5 | +0.5 |
| Astoria Grand 84, v100 | 5.5 s | +7.1 | +1.0 | +1.0 |
| Amber Upright 60, v64 | 5.5 s | +9.5 | +0.8 | +0.8 |

Low notes can have no hold rate at all. Pearl Upright F1 (key 29, v80, 6.9 s): the old default, the new one and `--piano-slew-fw` render the same envelope, and the LLE is within 1 dB of all three. So this agrees with the hardware demo of [web-recordings-piano-fx](web-recordings-piano-fx.md) s2.

## 3. The words behind it

`tools/arm_piano_loop_words.py` strikes keys 24 36 43 48 60 63 67 72 79 84 of Astoria Grand, Velvet Grand and Amber Upright: 60 looped voices, every loop start, loop length and stream end equals the stroke record's, and every `F+6` count equals `2 * -i16` of record byte `0x38` within 1. VERIFIED (run). The loop is 25 to 50 % of those strokes.

## 4. Factory programs

`tools/lle_full_census.py run --piano-post-stage` on the 83 piano only programs (census note, held 0.33 s), native minus LLE, effects off:

| Measure | Before | With `F+7` |
|---|---|---|
| level gap, median dB | +7.4 | +6.9 |
| level gap, mean absolute dB | 7.45 | 7.14 |
| tail gap, median dB | -0.4 | -0.1 |
| largest level change of one program | | -1.4 dB (the two marimbas) |

## 5. Factory sweep and renders

`program_sweep` over the 384 factory programs, 96,000 frames, with `--legacy-piano-hold-decay` against the default (both sweep modes give the same numbers):

| Measure | Result |
|---|---|
| programs that change | 112 |
| RMS change over 1 dB / over 3 dB | 20 / 1 (all quieter) |
| largest | Clean Marimba AT -3.2, Marimba -2.7, Marimba Pad Whl -1.7 dB |
| non-finite output | 0 |
| programs that clamp | unchanged (8 default, 15 firmware mode) |

Held renders before and after are the `legacy` and `default` rows of s2.

## Implications

- A held note now decays as the SMP's does; it also dies sooner: freed below `1e-4` of the strike.
- D86 found the old default's T60 at 1.00 of four hardware clips (EMPIRICAL, lossy reverberant audio, spread 0.59 to 2.86). The firmware words and the LLE say the instrument adds this decay; the clips were not rechecked (not available).

## Follow-ups

- String Res resonance voices (opt-in) have no hold rate: their ARM rate word was not read.
- A hardware recording would confirm the whole chain ([OQ20](../OPEN-QUESTIONS.md)).
