# A:29 Boxxx against the LLE: kick pitch, kick decay, layer B level (bean ns4-p3gt, issue 940)

- **Checked:** 2026-12-27, `main` at `0c1d3139`, OS v1.66, release build.
- **Sources (local, never committed):** factory bank and OS update named in `AGENTS.md`; chip images built as in [native-vs-lle-full-sound](native-vs-lle-full-sound.md) section 6; `lle_census_native`, `lle_engine_run` with `NS4_LLE_FW_ROUTING=1 NS4_LLE_FX_FW_RATE=1 NS4_LLE_FX_FIR=1`; `NS4_WAVE_TABLES` set on the native side. No video or recording was used.
- **Question:** what causes the two differences [factory-bug-programs-vs-lle-w14](factory-bug-programs-vs-lle-w14.md) left open, and does the rhythm fix of [sequencer-first-position](sequencer-first-position.md) still hold?

Every number is **EMPIRICAL**: one deterministic run each. The LLE is not the instrument. Level is native minus LLE minus 9.8 dB (census median, scale **ASSUMED**).

## 1. Short answer

| Item | Named cause | State |
|---|---|---|
| Rhythm (A:29 pattern, A:17 gate one step late) | position 0 was not at time 0 | fixed on `main` (D1655 and the step law) |
| Layer B level | cutoff law of its BandPass filter | closed by `--synth-fw-cutoff` (opt-in, D1296) |
| Layer A kick pitch | **candidate, ASSUMED:** the pole reading of the native Ladder24 stage (s4.1); its ring is 4 % under the LLE's | open, not fixed |
| Layer A kick decay (new) | the native Ladder24 ring dies far slower than the LLE's | open, not fixed |

No code and no default changes.

## 2. Rhythm

Correlation of the 5 ms level envelope with the LLE over 2.85 s, key held, effects off.

| Program | note 43 | note 48 | with `--synth-fw-cutoff` | W14, before the fix |
|---|---:|---:|---|---|
| A:29 | 0.94 | 0.94 | 0.93 / 0.92 | -0.07 / -0.05 |
| A:17 | 0.89 | 0.89 | 0.90 / 0.93 | 0.41 / 0.35 |

## 3. Layer B

Layer B alone, arpeggiator off on both sides, effects off. Level gap in five 50 ms windows from the key.

| Note | Default | `--synth-fw-cutoff` | `--synth-fw-filter` |
|---|---|---|---|
| 36 | +0.5 +4.4 +4.8 +5.0 +4.6 | +0.7 +0.8 +0.9 +1.1 +0.7 | +1.0 +0.9 +1.1 +1.3 +0.9 |
| 43 | +2.1 +5.4 +4.5 +4.2 +4.1 | +0.6 +0.4 +0.1 +0.0 -0.0 | -0.7 +0.5 +0.2 +0.1 +0.1 |
| 48 | +2.3 +0.2 -1.6 -2.0 -2.6 | +0.0 -0.3 -0.7 -0.6 -0.9 | -2.1 -0.4 -0.9 -0.8 -1.1 |
| 60 | -5.4 -6.5 -6.8 -6.6 -6.7 | -1.5 -0.8 -0.8 -0.7 -0.7 | -0.7 -0.9 -1.1 -1.0 -1.0 |

The default is too loud on low notes and too quiet on high ones, which is why the level seemed to depend on the note.

## 4. Layer A, the kick

Layer A alone, arpeggiator off. Its render is the same at notes 36, 43, 48 and 60, on both sides.

### 4.1 Pitch

Spectrum peak under 70 Hz, 30 to 300 ms after the key.

| Render | Peak Hz |
|---|---:|
| LLE | 41.7 |
| native default | 40.1 |
| `--synth-fw-filter` | 43.2 |
| `--no-synth-ladder-law` | 34.5 |
| `--legacy-synth-ladder-rate` | 23.0 |

The 36 Hz of W14 does not reproduce on this `main`: the default reads 40.1 Hz. The peak moves with the ladder's cutoff law and pole, so it is the stage's ring. The default takes its pole from reading row 2 of the stage as a one-pole coefficient (`fw_ladder_law::pole_hz_of_position`), which is **ASSUMED**. That reading is the named candidate for the remaining 4 %. No constant was tuned.

### 4.2 Decay

| Both sides | Level gap, five 50 ms windows |
|---|---|
| as stored | +7.4 +10.7 +14.7 +19.7 +24.9 |
| filter off | +0.9 +1.4 +1.9 +2.2 +1.9 |

The amp envelope agrees. The excess needs the filter and grows with time: the native ring at resonance 0.85 dies far slower. `--synth-fw-adr-law`, `--synth-fw-env-law` and `--legacy-synth-resonance` move it by under 1 dB. Settled rates are the default; `--legacy-synth-settled-rates` lowers every window by about 3 dB (+4.3 +7.7 +11.9 +16.7 +21.8), with the same growth. `--legacy-synth-fw-env-law-ladder`, `--synth-fw-filter` and `--legacy-synth-filter-drive` lower it by 3 to 11 dB and leave the slope (still +19 to +22 dB in the last window). **Not identified:** which part of the ladder loop (resonance word, shaper, input drive) differs.

## 5. Not determined

| Item | State |
|---|---|
| Arpeggio position counted from power-on or from program load | The harness loads the program at power-on, so the two cannot be told apart |
| Hardware | No recording of layer A alone. The clip comparison of [boxxx-synth-level-decomposition](boxxx-synth-level-decomposition.md) is a full mix |

## 6. Reproduce

Each layer alone is a program copy with the other layers off and the arpeggiator off. `lle_census_native --ablate a,noarp` (or `b,noarp`, `a,noarp,filter`) writes it: the comma list comes with PR 1915.

```bash
export NS4_LLE_FW_ROUTING=1 NS4_LLE_FX_FW_RATE=1 NS4_LLE_FX_FIR=1 NS4_WAVE_TABLES=OS-CONTAINER
target/release/lle_census_native BK.ns4b W --ticks 24000 --only-file list.txt \
  --event 1500:on:43:100 --event 20000:off:43 --ablate a,noarp
# oracle: `run_oracle(W, DIR, lle_engine_run, row, "dry", script=[...])` of tools/lle_full_census.py, TICKS 24000
# rhythm: no --ablate, --ticks 72000, off at 70000
```

The window levels, peaks and correlations were computed by untracked scripts over the two WAVs (mean of both channels). `W` and `DIR` hold vendor-derived files and stay out of the repository.

## Implications

- Issue 940, A:29: the hats and kick now land on the LLE's grid. The kick itself still rings longer and slightly lower than in the LLE.
- Layer B waits for the same owner decision as the rest of the cutoff law.

## Follow-ups

- Probe the Ladder24 loop of the LLE with a ping at resonance 0.85 and a low cutoff, then compare `fw_ladder` with it.
- A hardware recording of Boxxx layer A alone.
