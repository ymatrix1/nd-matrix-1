# Keys without a damper, and why String Res is hard to hear (issue 1977)

- **Checked:** 2026-12-28
- **Sources (local, never committed):** OS v1.66 image in the unicorn harness (`tools/arm_piano_top_keys.py`), `lle_engine_run` (dry program, note 96), factory `.npno` files of the v1.66 backup; the report of issue 1977 (user text).
- **Question:** why does a user hear no string resonance, above all on the high notes, with String Res on or off?

## 1. The top keys ring on (a port that was missing)

| Finding | Tag |
|---|---|
| Byte `0x439` of a `.npno` is the first key without a damper: 88 to 92 on grands and uprights, 97 and 98 on the Wurlitzers, 90 on one harpsichord, 109 on every other factory sound | file bytes |
| A note-off of such a key writes no release to the note's own voice records (Royal Grand 3D keys 90, 91, 96; Velvet Grand 89, 90, 95); the keys below are released | VERIFIED (`tools/arm_piano_top_keys.py`) |
| A damper or sostenuto lift writes these notes no damping word; while the pedal is down a release only writes a hold (`F16` = 1.0) | VERIFIED (same tool, 8 pedal lifts on Royal Grand 3D) |
| LLE, key 96 let go after 0.25 s: level 150 ms later -7.5 dB (White Grand), -4.7 dB (Astoria); the engine before this change -25.4 and -22.3 dB, after it -7.4 and -4.7 dB; key 84 is unchanged | EMPIRICAL (LLE) |

The engine damped every key, so the top of the piano sounded stopped. Port: `piano/top_keys.rs`, on by default, `--legacy-piano-top-dampers` restores the old sound (D1998, [spec](../specs/piano-engine.md)).

## 2. String Res on against off

`PianoLayer`, Royal Grand 3D, held keys then a strike (scratch probe, not committed; difference of the two renders, under the signal). EMPIRICAL.

| Engine | Difference | Meaning |
|---|---|---|
| Default (12 invented modal resonators) | 50 to 91 dB under | inaudible: this is the report |
| `--firmware-piano-resonance-voices` (needs the OS update file) | 25 to 40 dB under where a voice is built | quiet, audible on exposed notes |

The firmware itself is subtle here: String Res adds sample voices only when a key is struck over held keys with the pedal up, and a chord struck together builds none ([piano-resonance-voices](piano-resonance-voices.md) s7). The plugin and the standalone share this code, and the plugin's switches reach the engine (`piano_extra_params` tests). 0.1.20 to `main` changed only the opt-in voices.

## Implications

- The top keys now ring on by default.
- String Res stays close to inaudible by default. Making the firmware voices the default is not done: they need the user's OS update file, the reuse rule that stops the firmware from building on some chords is not ported, and nothing was compared with an instrument.

## Follow-ups

1. Port the walk order and reuse rule of the resonance voices, then decide their default.
2. A recording of a top key let go, and of String Res on and off.
