# Master Clock tap tempo: what the firmware does with the taps

- **Checked:** 2026-12-26
- **Sources (local, never committed):** OS v1.66 ARM images booted with the panel models (`tools/arm_screens.py`); manual p.40; [arm-edit-params](arm-edit-params.csv).
- **Question:** how do taps become a tempo? The engine used the last interval, from the second tap, and allowed 300 BPM.

## Findings

`tools/arm_tap_tempo.py` taps the MASTER CLOCK key at chosen times of the 24 kHz tick counter and reads the tempo the screen draws.

| Intervals (ticks) | Drawn | Reading | Tag |
|---|---|---|---|
| 7200, 7200, 7200 | on the fourth tap, 200 | three taps draw nothing new, four make a tempo | VERIFIED |
| 3600, 3600, 3600 (400 BPM) | 240 | at most 240 | VERIFIED |
| 12000, 12000, 14400 | 112 or 113 (mean 112.5; last alone would be 100) | the mean of the intervals | VERIFIED |
| 14400, 12000, 12000 | 112 (mean 112.5; last alone 120) | the same | VERIFIED |
| 14400, 14400, 14400, 7200 | 114 on the fifth tap | the mean of the last four | VERIFIED |
| 14400 x 7, then 8000 x 3 | 112 or 113, 129, 150 on the last three taps (a mean of seven would give 107 first) | the mean of the last four | VERIFIED |

| Item | State |
|---|---|
| Lower limit 30 | The range of `Edt_Com_kMasterClockRate`. A slow series is drawn too late by the harness to be checked by the tool |
| Gap that restarts a series | Not traced; the engine keeps 2 s (`ASSUMED`). Exploratory runs averaged a 2.5 s and a 4 s gap into a running series (after 4 s: 44, 45, 46, 48 BPM, the mean of the last four), so 2 s is probably too short. Longer gaps gave mixed results in the harness |

## Reproduce

```bash
uv run --with unicorn python -I tools/arm_tap_tempo.py target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin
```

## Implications

- The engine's pedal tap now takes four taps, averages the last four intervals and stops at 240. The panel tap follows the same window and limit.
- `--legacy-tap-tempo` restores the older rules (D1617).
- No render changes: taps are live input, and `render_hash` is byte identical.

## Follow-ups

1. Trace the restart timeout.
2. The dial range: the firmware's dial stopped at 30 and 240 in an exploratory run, against 30..300 in the GUI.
3. KB Sync `Soft` and the external MIDI clock smoothing are in the research table of the "needs hardware" items.
