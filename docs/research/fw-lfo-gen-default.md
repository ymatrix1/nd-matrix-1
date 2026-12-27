# Firmware LFO generator on against off, over the factory bank

- **Checked:** 2026-12-26, OS v1.66, this branch with PR 1595 and `main` merged.
- **Sources (local, never committed):** factory bank; chip images built as in [native-vs-lle-full-sound](native-vs-lle-full-sound.md) section 6; `program_sweep`; `lle_census_native`; `lle_engine_run` (dry variant); `lle_census_audio.compare`.
- **Question:** [D1286](../decisions/D1286-synth-firmware-lfo-generator-opt-in.md) left `--synth-fw-lfo-gen` opt-in. Does it move the engine towards the LLE?
- **Data (numbers and program names only):** [short note](data/fw-lfo-gen-vs-lle-short.csv), [long note](data/fw-lfo-gen-vs-lle-long.csv).

Every number is **EMPIRICAL**: one note (60, velocity 100), one deterministic run each, effects off. The LLE is not the instrument.

## 1. Result

98 of 384 factory programs render differently with the generator. All 98 were compared with the LLE, twice: the census note (held 0.33 s) and a long note (`lle_census_native --ticks 38000`, note off at tick 34000, about 1.5 s; the oracle and the metric windows set to the same ticks).

Gaps are native minus LLE in dB, level minus the median of the default state. `excess` is the sum over level, colour, tail and width of how far each gap is past its census limit, in units of that limit. "Better" and "worse" count programs whose excess moves by more than 0.3; "severe" by more than 1.

| Note | Judged | Excess off to on | Better | Worse | Severe | Colour median off to on | Colour closer / further by 0.5 dB |
|---|---:|---|---:|---:|---:|---|---|
| short | 98 | 151.3 to 133.4 | 20 | 8 | 2 | 5.15 to 4.54 | 36 / 9 |
| long | 97 | 138.0 to 127.6 | 13 | 4 | 0 | 3.92 to 3.79 | 16 / 5 |

`Bank F/EP Steps` is silent on one side with the long note and is not judged there. Tail is mixed on the long note (15 closer, 20 further by 0.5 dB); level does not move (7 / 7).

## 2. Where it gets worse

| Note | Programs (excess change) |
|---|---|
| short | E `PineScape Synth` +2.0, C `Winter Breeze Db` +1.2; six more under +0.7 |
| long | F `Patch Fields`, C `Winter Breeze Db`, E `Square Shape Pad`, F `Time Warp Saw`, all under +0.6 |

Causes not looked at. These are whole programs, so another layer can be part of the gap.

## 3. Factory sweep

`program_sweep`, 384 programs, default off against on: 98 differ, no NaN or infinity, no silent program, 6 programs with clipped samples both ways. With `--legacy-synth-fw-lfo-gen` the sweep equals the previous default on 384 of 384.

## 4. `--synth-p oracle-rows` on the same programs (short note, not flipped)

Excess 151.3 to 132.3, better 24, worse 10, severe 2. Level median 3.42 to 2.69 dB, colour median 5.15 to 4.80. It stays opt-in: the fitted rows are set on hardware clips, which `oracle-rows` made worse (note in PR 1485), and bean `ns4-k7qd` leaves it to the owner.

## Implications

Default on ([D1678a](../decisions/D1678a-firmware-lfo-generator-by-default.md)). The smoother rate and the second lane of each generator stay ASSUMED ([synth-engine](../specs/synth-engine.md) s5.1).

## Follow-ups

- The programs of section 2.
- No hardware clip was scored.
