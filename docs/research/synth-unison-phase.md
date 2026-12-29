# Unison start phase: the firmware voices start in phase

- Checked date: 2026-12-23, OS v1.66.
- Sources (local, never committed): OS 1.66 images, factory program `Smooth Lead` edited with `ns4 convert` (layer A PURE square or PURE saw, filter off, vibrato off, LFO and envelope amounts 0, reverb off, Unison 0, 1, 3), `lle_engine_run` through `tools/lle_full_census.py`, `ns4 render-patch`. Earlier: [synth-wave-models](synth-wave-models.md) (key-down clears the stage phases), [synth-unison-loudness](synth-unison-loudness.md).
- Question: does a Unison note of the firmware start coherent, and does the native engine?

Tags follow `.agents/rules/provenance-in-code.md`.

## 1. Result

| Item | Finding | Tag |
|---|---|---|
| Firmware | A PURE square or saw Unison note starts above its mean level and beats from there: the voices start in phase | EMPIRICAL (LLE run) |
| Native default | The four partner voices start at `UNISON_START_PHASES` (0, 0.31, 0.57, 0.83 cycles, ASSUMED), so the note starts below its mean | VERIFIED (code) |
| Port | `--synth-unison-sync` (`SynthLayer::unison_sync`), ANALOG only, default off | |
| Stage lanes | With `--synth-stage-unison` the single-oscillator stage lanes (SHAPE SINE, SYNC and the others) read the same phases, so they also start at 0 | ASSUMED (not measured) |
| Beat rate | 1.1 to 1.2 Hz at B4 and Unison 1 in the LLE and in the native engine, flag on or off | EMPIRICAL |

## 2. Envelope against the LLE

```bash
cargo build --release -p nord-core --bin ns4
cargo build --release -p nord-tools --bin lle_engine_run
uv run --with numpy --with scipy python tools/synth_unison_phase.py --backup BK.ns4b --lle-dir DIR --work W
```

Note B4 (71), velocity 100. Level in 50 ms windows every 50 ms over the first 0.9 s, each render relative to its own Unison 0 render. `RMS` is the difference to the LLE envelope in dB. Both native columns use `--synth-unison-weights`.

| Program | First 100 ms: LLE | Native | Native with sync | RMS | RMS with sync |
|---|---:|---:|---:|---:|---:|
| square, Unison 1 | +0.8 | -2.0 | +1.9 | 3.4 | 0.47 |
| square, Unison 3 | +2.8 | -3.9 | +3.9 | 6.9 | 0.53 |
| saw, Unison 1 | +0.7 | -1.6 | +1.8 | 2.2 | 0.46 |
| saw, Unison 3 | +2.3 | -3.4 | +3.4 | 5.4 | 0.51 |

The first 100 ms still read about 1 dB high with sync. Not traced (the amplitude envelope of the two engines differs at the onset; ASSUMED).

## Not covered

- Only the first note after a load was measured. Later notes do **not** start in phase: the lane phases belong to the voice channel and are not restarted ([synth-lane-phases](synth-lane-phases.md), 2026-12-26).

- MULTI and SUPER keep their per channel phase tables ([synth-stage-unison](synth-stage-unison.md)); this flag does not touch them.
- WAVE, FM and SAMPLES unison: not measured, unchanged.
- No hardware recording.

## Implications

- `--synth-unison-sync` acts only without the OS update file: with it (the default stage Unison, D1666) the channel's lane phases replace its start phases, and a census of 135 Unison programs shows no change ([synth-unison-census](synth-unison-census.md)).

## Follow-ups

- Measure the WAVE unison onset the same way.
