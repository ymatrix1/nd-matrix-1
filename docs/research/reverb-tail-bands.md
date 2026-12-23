# Hall and Cathedral tail: the port against the LLE, per octave band

- **Checked:** 2026-12-23.
- **Sources (local, never committed):** OS v1.66 images, `boot_log.jsonl`, "B3 Old Forest", `lle_golden --scenario pno-key --ticks 300000` (note released at about 7.6 s), `reverb_lle_ab --ring-words --out`. Data: [data/fx-reverb-tail-bands.csv](data/fx-reverb-tail-bands.csv).
- **Question:** OQ21c, the part that needs no hardware: does the native tail decay like the firmware's in the simulator, band by band?

## 1. Short answer

Yes, wherever the tail is audible. **Nothing is ported.**

## 2. T60 in seconds, LLE / port (fit from 8.2 to 12.4 s)

Types 8 and 9 are Hall and Hall chorale, 10 and 11 Cathedral and Cathedral chorale, amount 127.

| Band | type 8 | type 9 | type 10 | type 11 |
|---|---|---|---|---|
| broad | 7.9 / 7.8 | 8.8 / 8.8 | 18.4 / 18.5 | 20.3 / 18.9 |
| 52 Hz | 9.0 / 9.0 | 9.0 / 9.1 | 20.4 / 20.6 | 23.8 / 21.4 |
| 124 Hz | 7.8 / 7.7 | 8.8 / 8.8 | 18.3 / 18.3 | 20.3 / 18.8 |
| 250 Hz | 8.1 / 8.0 | 8.7 / 8.4 | 19.5 / 19.4 | 19.0 / 17.6 |
| 500 Hz | 9.1 / 9.2 | 8.9 / 9.2 | 24.4 / 23.8 | 20.6 / 21.1 |
| 999 Hz | 7.2 / 7.4 | 6.7 / 6.8 | 13.3 / 13.6 | 11.9 / 12.1 |
| 1999 Hz | 6.4 / 9.1 | 8.2 / 9.9 | 9.7 / 10.4 | 16.6 / 15.9 |

- Broadband: within 0.1 s on types 8, 9, 10; 1.4 s on 11 (the chorale modulation starts at another phase, ASSUMED).
- The 2 kHz band differs by up to 2.7 s (type 8: 6.4 / 9.1) at -96 dBFS and below.
- Above 2.8 kHz the port's tail decays much more slowly on paper (up to 15 dB more level at 11.5 s), at -115 to -134 dBFS. Inaudible; likely the fs/4 filter banks, which the LLE's 2-frame piano routine does not have and the port's 4-frame routine has (ASSUMED).
- The fit covers 3.5 s, so T60 values above 10 s are extrapolated. They replace the rougher ones of [reverb-wet-level-lle](reverb-wet-level-lle.md), fitted over 1.6 s.

## 3. Method

Renders at type 8 with amounts 0, 38 and 127 give the harness's direct dry path `D` ([reverb-wet-level-lle](reverb-wet-level-lle.md) s3). `wet = a127 - D`; the port is fed `bus = a0 - D`. Each signal is cut into octave bands by zeroing FFT bins, levels are taken in 0.5 s windows and a line is fitted until the level has fallen 45 dB.

The table and the CSV come from `tools/reverb_tail_bands.py` (band edges, fit window and the 45 dB cutoff are its constants):

```bash
export NS4_LLE_FIR_ACCEL=1 NS4_LLE_CORE_ALIAS=pno1:pno2 NS4_LLE_STRIP_TX=pno2:c0000:fx1:2 NS4_LLE_BOOT_POOLS=1 NS4_LLE_FX_INSTALL=2600,50 NS4_LLE_FX_EDIT_UNITS=fx1
# DIR/t<type>a<amount>.wav for type 8 at amounts 0, 38, 127 and types 9, 10, 11 at 127
NS4_LLE_FX_EDIT="1BA=<type>,1BC=<amount x 65536>" lle_golden --dir <lle dir> --scenario pno-key --ticks 300000 --wav <out> --write --pins <pins>
cargo build --release -p nord-tools --bin reverb_lle_ab
uv run python tools/reverb_tail_bands.py DIR > docs/research/data/fx-reverb-tail-bands.csv
```

## 4. What only a recording closes

- Whether the instrument sends the same line lengths. The simulator and the port take them from the same ARM code. The ARM table `0xC02BB530`, once read as T60, is a size multiplier ([reverb-lle-vs-port](reverb-lle-vs-port.md) s3).
- The absolute wet level at the analog output.

## Third-party hardware recordings

Noted 2026-12-23. Two recordings posted by users on the Nord User Forum, of their own programs with factory sounds only: "Solid ground" (1) and "Too Young" (2). The audio is not in git and was not available to the author of this note: the levels are relayed values. EMPIRICAL, weak: one take each, note length estimated.

| Item | State |
|---|---|
| dB reference of the levels | unknown (not passed on) |
| Measurement window and method | unknown |
| Render commands | unknown; the columns are an emulator render with default flags and one with `--legacy-reverb-ring-words` added |

| Recording, sound | Reverb | Time after release | Hardware | Default (computed words) | `--legacy-reverb-ring-words` |
|---|---|---:|---:|---:|---:|
| 1, brass stab | Stage | 1.3 s | -58 dB | -40 dB | -78 dB |
| 1, end of pluck section | Room | 1.3 s | -71 dB | -53 dB | -89 dB |
| 2, chord | not stated | 0.6 s | -43 dB | -30 dB | -48 dB |
| 2, chord | not stated | 1.0 s | -55 dB | -35 dB | -71 dB |

- Every row puts the hardware between the two word sets, 13 to 20 dB under the default.
- Recording 2 falls 12 dB from 0.6 to 1.0 s, against 5 dB for the default and 23 dB for legacy. Two points are not a decay fit. The file is an mp3 that goes digitally silent after 1.2 s, so the late point may be affected by the codec.
- A level at one time does not separate reverb level from decay time. Neither word set is confirmed, and the default is unchanged.

## Implications

- The native Hall and Cathedral are the firmware's as far as the simulator shows. OQ21c is now a hardware question only.

## Follow-ups

- One Hall and one Cathedral note on a hardware unit, held a few seconds and released.
