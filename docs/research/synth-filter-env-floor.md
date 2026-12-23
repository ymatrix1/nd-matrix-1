# The filter envelope has no 0.5 floor on the full machine

- **Checked:** 2026-12-23, OS v1.66.
- **Sources (local, never committed):** `lle_engine_run --probe pno2:0xC2925` (the cutoff coefficient `R`), one LP24 program (cutoff knob 59, Filter Env Amt 0.65, filter velocity on, key 56, velocity 100), and a copy with only the filter decay knob changed.
- **Question:** the ORG core 2 oracle stops every decay record at 0.5 ([synth-env-law](synth-env-law.md)). Does the filter envelope of a played note stop there?

## Findings

Envelope = semitones of `R` above its end value `R_end` = 0.014196 (the same at ticks 25500 and 49500), over the value right after the key (`R` = 0.748886, 68.6 semitones). The knob law gives 0.015049 for cutoff knob 59, one semitone above `R_end`; that semitone (key 56 with keyboard tracking on, presumably) is not traced.

`R` at 0 / 21 / 42 / 104 / 188 ms, knob 37: 0.748886, 0.13435, 0.054673, 0.019022, 0.014753. `R` at 0 / 104 / 250 / 500 ms / 1 s, knob 60: 0.748886, 0.136847, 0.044450, 0.020216, 0.014691.

| Time after the key | 0 | 21 ms | 42 ms | 104 ms | 188 ms | 250 ms | 500 ms | 1 s |
|---|---|---|---|---|---|---|---|---|
| Decay knob 37 (188 ms shown) | 1.00 | 0.57 | 0.34 | 0.074 | 0.010 | | | |
| Decay knob 60 | 1.00 | | | 0.57 | | 0.29 | 0.089 | 0.009 |

Command (one run per tick count `N`; the key is at tick 1500, 1 tick = 1/24000 s):

```text
NS4_LLE_FIR_ACCEL=1 cargo run --release -p nord-tools --bin lle_engine_run -- --dir <world> --wav out.wav \
  --runs 1 --ticks N --keep-boot-ports --volume 127 --note-on 1500:56:100 --note-off 60000:56 \
  --fx-reverb off --fx-routing firmware --master-clock --probe pno2:0xC2925:1
```

`<world>` holds the chip images and an EEPROM with the program (`build_world` of `tools/lle_full_census.py`). The probe prints `R` as the last word read.

- **No floor (VERIFIED, run):** `R` returns to the base cutoff on both settings. A 0.5 floor would hold it 34 semitones higher.
- **Time (VERIFIED, run):** knob 37 is near an exponential, 40 dB down (0.010) at 188 ms. The settled rate table gives 188 ms for that knob (test `filter_envelope_is_40_db_down_at_the_displayed_decay_time`). The default (stale) table gives 120 ms.
- `--synth-fw-adr-law` held the filter at the floor, so its filter never closed. It now takes the oracle attack only.

## Implications

- `--synth-fw-adr-law` and `--synth-settled-rates` now have the same decay records.
- The sweep in [synth-adr-sustain-consumer](synth-adr-sustain-consumer.md) named the filter floor as the open cause of the `Wooden Queen` and `Daft Lead` jumps.

## Follow-ups

- Why the ORG oracle keeps 0.5: its records are the image default, and the full machine writes `DM(0xC0DCE)` while running. Which record a voice's filter chain reads is not traced.
- Factory sweep and hardware comparison not re-run.
