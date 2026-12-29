# The piano reaches the LLE's SMP ring through the post stage, with no stand-in

- **Checked:** 2026-12-26, OS v1.66, stacked on #1751, release build, `uop` tier.
- **Sources (local, never committed):** OS v1.66 update file and `Nord Stage 4 Factory Restore RevK v1.66.ns4b`; image directory of [native-vs-lle-full-sound](native-vs-lle-full-sound.md) s6; `lle_census_native`, `lle_engine_run`. Earlier: [smp-gate-job](smp-gate-job.md) (the ARM gate job; its section 7, merged by #1710, reads the gate as a filter crossfade), [smp-iir-accelerator](smp-iir-accelerator.md), [golden-audio](golden-audio.md) s22, [lle-mixed-program-piano](lle-mixed-program-piano.md).
- **Question:** what re-opens the four SMP gate words, how does the piano reach the post stage, and can the LLE play it without the unity bus tap or a gate write (bean `ns4-d83b`)?

Tags per `.agents/rules/provenance-in-code.md`.

## 1. Gates

| Finding | Tag |
|---|---|
| A sound change asks a per core ARM job to write 1.0; the same job writes 0.0 about 45 ms later. A note, pedal, controller or bend writes no gate | VERIFIED (`tests/smp_gate_job.rs`, rerun: writes at ticks 418 to 442, 600, 1682) |
| Nothing has to re-open a gate for a note: closed is the playing state. The gate crossfades the layer between the filter input (1.0) and the IIR accelerator's output (0.0) | VERIFIED (s3 and [smp-gate-job](smp-gate-job.md) s7) |
| The LLE was silent because the accelerator was off, so the buffer a closed gate reads was never filled | VERIFIED (s3) |

## 2. The path

| Step | Where | Tag |
|---|---|---|
| Layer voice mix, `FLOAT BY -29`, to `0xB2033 + 2l + c` (layer `l`, side `c`) | SMP interrupt ([smp-iir-accelerator](smp-iir-accelerator.md) s2, s3) | VERIFIED there |
| IIR accelerator with the ARM's rocker row, to `0xB2053 + 2l + c` | model of D1275; the coefficient load length is ASSUMED (OQ95) | ASSUMED |
| Post stage `g x + (y - g y)`, `g` smoothed by `0.99 state + 0.01 gate` | `0x1C0918..0x1C0A70` | VERIFIED ([smp-gate-job](smp-gate-job.md) s7) |
| SMP transmit ring `0xB2000`, then the firmware FX routing | [lle-fx-routing](lle-fx-routing.md) | ring pairing and timing ASSUMED there |

What changed: `lle_engine_run` attaches the accelerator by default (`NS4_LLE_IIR_ACCEL=0` opts out) and `--smp-gates` is gone. The census plays every piano through this path (`--piano-bus-tap` gives the former configuration). To Rotary programs stay on the layer bus tap, because the firmware routing has no rotary bus. `lle_golden` and the library default are unchanged.

## 3. Ten factory programs

Note 60 velocity 100 from tick 1,500 to 9,500, 14,000 ticks, effects on, firmware routing, one run each. Held RMS of both channels in dBFS. EMPIRICAL. "Stand-in" is the former `--smp-gates 1000` with the accelerator off.

| Program | `kEq` | Neither | Stand-in | Accelerator, no stand-in |
|---|---:|---:|---:|---:|
| Astoria Grand | 0 | silent | -31.9 | -32.1 |
| Felt Upright | 0 | silent | -30.3 | -30.4 |
| Classic Wurly | 3 | silent | -34.2 | -34.4 |
| Classic Wah Clav | 2 | silent | -36.8 | -34.7 |
| Clav LFO Wah Whl | 0 | silent | -32.8 | -31.3 |
| Wah EP Ondre J | 3 | silent | -26.1 | -26.5 |
| RoomUpright Whl | 0 | silent | -35.1 | -35.3 |
| DistantGrand | 0 | silent | -38.1 | -38.5 |
| Boxxx (piano and synth) | 1 | -73.1 (no piano) | -40.2 | -34.3 |
| Church Layer 1 (organ, piano, synth) | 0 | -35.9 (no piano) | -29.2 | -29.2 |

- With the accelerator on **and** the four gate words written to 1.0 at tick 1,000, all ten renders match the stand-in renders: residual -74 to -126 dB per channel at gain 1.000. So the stand-in was this path with the filter bypassed, and the filter is the whole difference.
- `Boxxx` is about 6 dB up (best fit gain 1.98 at a lag of 9 frames). Its stored `kEq` 1 on an Electric piano is consistent with the generic row `0x10` (+6 dB up to 1 kHz) that the LLE's ARM picks ([smp-iir-accelerator](smp-iir-accelerator.md) s4, s5). Which row the instrument plays is open (OQ95); the coefficient buffer of this run was not read back.

- The same list through `tools/lle_full_census.py run` with no switch set renders all ten byte for byte as the accelerator column. It adds `Simple Tune` (piano layer B only: held -36.7 dBFS, score 1.23) and `Rotor Clav` (To Rotary, on the layer bus tap: -28.2 dBFS, score 1.50).
- `Clav LFO Wah Whl` shows native minus LLE tail +67.6 dB on this path, the figure of the 2026-12-26 census ([audio-remaining](audio-remaining.md) s5.3), so the release gap there was not an artefact of the stand-in.

Not measured in this section: two piano layers in one program, a Dyn Comp verdict, OS v1.68, hardware.

## 4. All 384 factory programs

`tools/lle_full_census.py run` with no switch set, code at `920242d5` (this branch before the later merges of `main`), 764 oracle runs, none failed. Before is the "after" run of [lle-fx-defaults](lle-fx-defaults.md) s5 ([data](data/lle-fx-defaults-census.csv)): the same stack without this change. After: [lle-piano-post-stage-census.csv](data/lle-piano-post-stage-census.csv) (names and numbers only). EMPIRICAL. Score 1 or under is inside every limit.

| Group | | Scored | 1 or under | 1 to 3 | 3 to 6 | 6 or more | Median | Silent in the LLE only |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| All | before | 377 | 93 | 212 | 62 | 10 | 1.65 | 2 |
| | after | 384 | 133 | 191 | 51 | 9 | 1.34 | 0 |
| Piano only | before | 81 | 31 | 44 | 5 | 1 | 1.17 | 2 |
| | after | 83 | 51 | 28 | 3 | 1 | 0.83 | 0 |
| Piano and another engine | before | 67 | 15 | 35 | 16 | 1 | 1.77 | 0 |
| | after | 72 | 34 | 34 | 3 | 1 | 1.10 | 0 |

- **Control:** the 229 programs without a piano have the same level, colour, tail and width gaps as before. Their scores move only because the `fw` level median went from 10.1 to 8.8 dB; rescored at 10.1 they give 47 at 1 or under and median 1.77.
- **Mixed programs are not like for like:** before, both sides were compared without the piano; now with it.
- Median absolute colour gap: piano only 3.4 to 2.7 dB, mixed 5.3 to 3.3 dB. Tail: 1.7 to 1.2 and 2.0 to 1.7 dB.
- Level is relative to a median per configuration (`piano` 6.5, `fw` 8.8 dB; the two To Rotary programs are `tap`).

29 piano programs are worse by more than 0.25 and 68 are better. Five of the worst were rendered again with the former stand-in:

| Program | Score before, after | Finding |
|---|---|---|
| Big Felt Pad Whl | 2.68, 8.57 | The piano is nearly silent in the LLE with the stand-in too (held -62.0 dBFS both). Newly compared. **Not explained** |
| Piano Soft Orch | 1.32, 3.88 | Same level with the stand-in (within 0.2 dB). Newly compared |
| Piano Room, Fan Club Piano | 1.07, 2.10 and 1.03, 1.97 | Same level with the stand-in (within 0.2 dB). The former run read the layer bus |
| Classic Wah Clav | 1.77, 4.10 | The rocker filter now applies (2.1 dB up, colour gap 3.9 to 16.4 dB). Native `--firmware-piano-timbre` does not close it (16.5 dB). The LLE's ARM plays the generic row for this Clavinet (OQ95); that this is the cause is ASSUMED |

The other 24 were not looked at.

## Reproduce

```bash
cargo build --release -p nord-tools --bin lle_census_native --bin lle_engine_run
uv run python tools/lle_full_census.py run --work W --lle-dir DIR --backup BK.ns4b --only-file LIST
NS4_LLE_DIR=DIR cargo test --release -p nord-lle --test smp_gate_job -- --nocapture
```

`LIST` holds one backup entry per line (`Program/Bank A/Astoria Grand.ns4p`). The stand-in column needs the parent commit (`--smp-gates`), or `NS4_LLE_DSP_MESSAGES` lines `1000:1:4:0x9403E:0x3F800000` for the four words with `NS4_LLE_IIR_ACCEL=0`.

## Implications

- Piano release, Wah, comp and amp can now be compared through the firmware's own signal path. The verdicts themselves are not made here.
- Piano levels of earlier census runs were measured before the rocker filter (`--smp-gates`) or at the layer bus (6 dB higher). Rerun before comparing.

## Follow-ups

- Explain `Big Felt Pad Whl` and the 24 other worse piano programs that were not looked at (CSV rescoring and cause decomposition of all 29: [lle-piano-post-stage-29](lle-piano-post-stage-29.md)).
- Settle OQ95 (row and load length): it now affects the default oracle.
- A rotary bus in the firmware routing, so To Rotary programs leave the tap.
- Layer B (`0xB2035`, gate `0x94042`), and `lle_golden`'s default.
