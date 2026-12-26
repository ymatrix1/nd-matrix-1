# The SMP post stage gates: an ARM job opens them on a sound change and closes them again

- **Checked:** 2026-12-26, OS v1.66, `main` at `5a650d32`, release build.
- **Sources (local, never committed):** OS v1.66 update file and factory backup; an `NS4_LLE_DIR` image directory ([native-vs-lle-full-sound](native-vs-lle-full-sound.md) s6); ARM listing (capstone, scratch only).
- **Question:** what opens the gate words `0x9403E`, `0x94042`, `0x94046`, `0x9404A` again after the settle job of [golden-audio](golden-audio.md) s22 (OQ50, `ns4-d83b`, `ns4-87q2`)?

Tags per `.agents/rules/provenance-in-code.md`.

## 1. Short answer

| # | Finding | Tag |
|---|---|---|
| 1 | The "settle job" is one state of a per piano core **gate job** (object at `[core + 0x390]`, four of them). Any sound change asks it to open the gate (`0xC00B0308`); it writes `1.0` at once and `0.0` about 45 ms later | VERIFIED (test, listing) |
| 2 | A piano select therefore opens the layer's gate with **no stand-in**. A piano bound after the boot's own job has run (ticks 418 to 442) is audible; the harness binds at tick 200, before it, so the boot job closes the gate the select had opened | VERIFIED (test); EMPIRICAL (engine runs, s3) |
| 3 | A MIDI note does not open or close any gate | VERIFIED (test) |
| 4 | So a note played more than about 45 ms after the last sound change meets a closed gate. **Why the instrument still sounds is not found.** `--smp-gates` stays the stand-in | open |

## 2. The job

`0xC00B0308` (request): if the job is applying (state 1 or 3) it calls the apply method; if it is idle (state 2) and not held it arms the timer at `[job + 0x18]` with 30 units and writes `1.0` through `0xC021C0A4(layer, 1.0)`.

| Step | Tick (bind at 600) | What | Tag |
|---|---:|---|---|
| Boot | 418, 426, 434, 442 | `0.0` to `0x9403E`, `0x94042`, `0x94046`, `0x9404A`, one job per core 0 to 3 (timer armed by the constructor at ticks 51 to 75, 15 units) | VERIFIED |
| Select | 600 | `1.0` to `0x9403E`, 30 unit timer armed | VERIFIED |
| +722 ticks | 1322 | timer expires: DSP write `DM(0x94213) = 0x94213`, state 3, 15 unit timer | VERIFIED |
| +1082 ticks | 1682 | `0.0` to `0x9403E`, state 2 | VERIFIED |

A timer unit is about 24 census ticks, and a tick is about 1/24,000 s ([lle-layer-level-parity](lle-layer-level-parity.md)), so 45 units are about 45 ms (ASSUMED from those two facts, not measured on a clock).

The program and piano handlers bracket a load with the job's **hold** byte: `0xC011EFF8` and `0xC011FABC` store 1 to `[job + 0x10]` (inline, so the hold method `0xC00ABF48` is never called), then `0xC00B0308`, and `0xC011F030` clears it and sends the same `0x94213` word. While held, the expiry does not write `0.0`. The enable byte `[job + 8]` is a constant 1 (constructor `0xC00C125C`), so no board stub turns the close off.

The SMP does not change the `0x94213` word or the gates on its own (probe `smp:0x94213:4`, `smp:0x9403E:10`): EMPIRICAL, one run each.

## 3. Engine runs

`lle_engine_run`, firmware routing, Boxxx piano layer alone, effects off, 4,000 ticks, note 60 velocity 100, note off 1,100 ticks later, probe `smp:0xB2000:40` (SMP transmit ring), no `--smp-gates`. EMPIRICAL (one run per row).

| `--library-bind-after` | Note tick | Extra write at tick 1,000 | Ring peak |
|---:|---:|---|---:|
| 200 | 1,500 | none | 0.000000 |
| 200 | 500 | none | 0.002823 |
| 600 | 700 | none | 0.064757 |
| 1,000 | 1,100 | none | 0.064711 |
| 600 | 2,000 | none | 0.000041 |
| 200 | 1,500 | `0x9403E = 1.0` | 0.136262 |
| 200 | 1,500 | `0x94040 = 1.0` (the gate's ramp state, [piano-bus-convention](piano-bus-convention.md) s2b) | 0.000001 |
| 200 | 1,500 | `0x94042`, `0x94046` or `0x9404A` `= 1.0`, one at a time | 0.000000 |

Layer A needs `0x9403E` alone. The peaks of the rows without a write are lower because the job closes the gate during the held note.

## 4. Mixed programs on current main (`ns4-87q2`)

`lle_layer_parity.py run --mixed-piano` on `Boxxx` (24,000 ticks, note off 16,000): the dry LLE level of the whole program differs from the power sum of its solo layers by -0.01 dB (piano -37.4 dB). So piano and synth do run in one LLE with the stand-in of #1575; without it the ring peak is 0 (row 1 above). EMPIRICAL.

## 5. Piano level without the bus tap, three families (2026-12-26, bean ns4-d83b)

From [data/piano-only-post-stage-1225.csv](data/piano-only-post-stage-1225.csv) ([lle-mixed-program-piano](lle-mixed-program-piano.md) s7: firmware routing with the `--smp-gates` stand-in, no `SMP_BUS_TAP`, note 60, one run each; not re-run here). `gap` is native minus LLE wet level; `relative` subtracts the run's median dry gap, because the absolute LLE scale is unknown. EMPIRICAL.

| Family | Program | Native dBFS | LLE dBFS | Gap dB | Relative dB |
|---|---|---:|---:|---:|---:|
| Grand | Astoria Grand | -19.0 | -32.4 | 13.4 | -2.2 |
| Upright | Felt Upright | -16.6 | -30.6 | 14.0 | -1.6 |
| Electric | Classic Wurly | -18.9 | -33.1 | 14.2 | -1.4 |

The three agree within 1 dB of each other. [piano-level-decomposition](piano-level-decomposition.md) finds the default native level within 3.4 dB of six hardware clips (grands and uprights), so on these three the LLE's level relative to its own run is consistent with that; it says nothing about the absolute scale (`ns4-gf6r`).

## Reproduce

```bash
NS4_LLE_DIR=DIR cargo test --release -p nord-lle --test smp_gate_job -- --nocapture
```

`DIR` is the image directory of [native-vs-lle-full-sound](native-vs-lle-full-sound.md) s6. The test serves a synthetic piano file.

## Implications

- The gate is not a missing recall event: the firmware opens it on every sound change and closes it itself. A harness change cannot make a held note sound by replaying a select.
- `--library-bind-after` below about 450 loses the select's own gate write to the boot job.

## Follow-ups

- Find what lets a note through a closed gate on the instrument: a writer of the gates from a path the harness does not run (the panel keybed, OQ52), or an SMP output that does not pass this post stage (`ns4-d83b`).
- What the SMP does with `DM(0x94213)`.
