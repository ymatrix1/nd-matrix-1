# When the first arpeggio note plays after a key press

- **Checked:** 2026-12-25 (`main` @ `c1a761a2`, OS v1.66, release build)
- **Sources (local, never committed):** OS v1.66 update file, LLE images built as in [native-vs-lle-full-sound](native-vs-lle-full-sound.md) section 6. Sections 2 to 4: the test programs are the firmware's own stored default program (`arm_store.py store`) with Synth A on (Analog saw, filter off, effects off), Arp Up, RANGE 0. Section 5: `Nord Stage 4 Program Banks Rev H` (384 `.ns4p`).
- **Question:** [synth-census-1224-causes](synth-census-1224-causes.md) section 3 left open whether the arpeggio gaps are only start phase. When does the first step sound, in the LLE and natively?

Every number is **EMPIRICAL**: one deterministic run each, onsets read from the audio (about 1 ms resolution; the detector reads the LLE 1 ms early and the native 3 ms late). Nothing here is compared with hardware.

## 1. Short answer

1. With KB Sync off the LLE plays on a grid that runs whether or not keys are held.
2. The native default stops its step clock while no key is held, so a first press always waits one full step and the later ones take up the leftover.
3. `--synth-arp-step-law` keeps the clock running and lands on the LLE's grid.
4. New: a first key up to 10 ms **after** a grid step still plays that step at once. Ported under the same switch.
5. KB Sync with Master Clock **on**: the LLE does not restart on the key, native does. Not changed (section 4).

## 2. Two presses, KB Sync off

Key down, up, down. Onsets in ms.

| Clock, step | Keys (down, up, down) | LLE | Native default | Step law with this change |
|---|---|---|---|---|
| Master Clock, 62.5 ms | 96, 242, 379 | 124, 188, 380, 438 | 161, 221, 421, 484 | 128, 188, 380, 438 |
| own rate, 125 ms | 62, 208, 333 | 126, 378, 505 | 191, 440, 566 | 129, 379, 505 |
| own rate, 125 ms | 96, 242, 379 | 126, 379, 505 | 225, 486, 612 | 129, 380, 505 |

## 3. Late first key

One key, `late` ms after a grid step.

| Late (ms) | LLE, 62.5 ms step | LLE, 125 ms steps (Master Clock and own rate) |
|---:|---|---|
| 2, 5, 10 | at once | at once |
| 11, 12, 13, 14, 15, 20, 30, 45 | next step | next step |

11 to 14 ms were run with Master Clock on only. The later steps stay on the grid and the late note ends with the normal gate. With a chord sent in one tick the LLE's late step plays the first key alone; the native one sees the whole chord if the events share a frame.

## 4. KB Sync on

| Clock | LLE | Native |
|---|---|---|
| own rate | restarts on the key (64, 95, 334, 380 ms for keys at 62, 96, 333, 379) | the same |
| Master Clock | stays on the grid (key at 96 ms, first note at 124 ms) | restarts on the key |

The second row may be a limit of the harness, which feeds the clock position back to the ARM ([arp-step-law](arp-step-law.md) section 4), so no change follows from it.

## 5. Factory programs

The 18 synth-only programs with a sounding arpeggiator, key 60 held from 62.5 ms, 833 ms, effects off. `SW` is the switch set of [synth-census-1224-causes](synth-census-1224-causes.md). Timing is the correlation of the 10 ms level envelopes with the LLE (1 = same rhythm).

| Median of 18 | default | step law | `SW` | `SW` + step law |
|---|---:|---:|---:|---:|
| Timing correlation | 0.38 | 0.72 | 0.51 | 0.78 |
| Colour gap (dB) | 7.5 | 8.5 | 5.5 | 6.1 |

| Program | Timing, default | Timing, step law |
|---|---:|---:|
| 16th Note Bass | 0.28 | 0.92 |
| Gravity Pattern | 0.31 | 0.81 |
| 5th Poly Arp | 0.41 | 0.86 |
| FM Harpies | 0.46 | 0.89 |
| Unity Whl | 0.55 | 0.91 |

- The late key rule changes none of these 18 renders (byte-identical with it off): the gain is the step law that already existed.
- Colour does not get better, so the switch closes the rhythm, not the timbre.
- ZigZag Arp J3 (0.28 to -0.07), Moving Chords (0.02 to -0.01) and Synth Engine (0.14 to 0.19) stay apart. All run at their own rate. Moving Chords and Synth Engine start on the same step but at another position of their Pattern, which a free-running pattern would do; not verified.

## 6. Reproduce

```bash
target/release/lle_engine_run --dir WORLD --wav OUT.wav --runs 1 --ticks 9000 --keep-boot-ports --volume 127 \
  --note-on 4620:60:100 --fx-reverb off --fx-routing firmware --master-clock --sharc-tier uop
target/release/lle_census_native BK.ns4b OUT --ticks 9000 --event 4620:on:60:100 --synth-arp-step-law
```

A tick is 1/24 ms; `WORLD` holds the program in its EEPROM (`tools/make_program_eeprom.py`).

## Implications

- 46 of the 48 arpeggiator layers of the factory programs have KB Sync off ([arp-step-law](arp-step-law.md)), so the start time of nearly all of them differs under the default.
- Most of the rhythm gap of the arpeggio programs is start phase; the timbre gap is not.

## Follow-ups

- Pattern position at key-on for own rate programs; ZigZag Arp J3.
- The late window in Poly mode, Gate mode and with a Pattern.
- A hardware recording of repeated presses against the Master Clock, for section 4 and before a default flip.
