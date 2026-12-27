# Organ accuracy against the LLE: scanner, key click, lower drawbars, Farfisa

- **Checked:** 2026-12-26
- **Sources (local, never committed):** factory bank v1.66, OS v1.66 update file (`NS4_WAVE_TABLES`), `lle_census_native` and `lle_engine_run` (ARM and SHARC, chips PNO, ORG, FX), `main` with #1616; method of [organ-b3-scanner-only](organ-b3-scanner-only.md) section 3 and [organ-census-2026-12-26](organ-census-2026-12-26.md) section 1. Derived numbers only.
- **Question:** which of the organ gaps listed for package W4 (scanner depth, key click level, lower drawbar levels, Farfisa) hold against the firmware, and which can change the default?

All figures are EMPIRICAL (runs; the scoring scripts are not tracked).

## 1. Short answer

| Item | Result | Change |
|---|---|---|
| Scanner | firmware sections close most of the vibrato / chorus gap | default with an OS update file (D1827, section 7) |
| Key click | the native burst is far above the firmware's transient | none: D136 keeps it opt-out (section 3) |
| Lower 4' and 2 2/3' | default and processor path agree within 3.2 dB | none |
| LLE and drawbars | it does follow a stored registration, but not reliably enough to judge balance | corrects the earlier note |
| Farfisa | the opt-in stage is within 0.1 dB and 2.0 dB colour | none |

## 2. Scanner: 20 B3 programs, C4, organ only, effects off

Median third-octave colour gap against the LLE, dB.

| Rotary | native scanner | `--b3-scanner-only on` | `--b3-processor on --b3-scanner on` |
|---|---:|---:|---:|
| off | 3.82 | 0.31 | 0.87 |
| as programmed | 7.87 | 4.61 | 4.59 |

The chord figures of [organ-b3-scanner-only](organ-b3-scanner-only.md) section 3 (rotary off 2.60 to 1.39 dB) were not re-run.

CPU, `ns4 bench --scenario organ-b3-vibrato` against `organ-b3-scanner-only`, p50 per 128 frame block, median of 5 runs on a shared host: 0.79 and 0.84 ms (budget 0.8 ms).

With the switch on by default (section 7), 14 of 384 factory programs change (notes 48, 64, 67, 72, 2.5 s): RMS -0.06 to +4.25 dB, no sample at full scale, no NaN.

## 3. Key click: the same programs, rotary off

Peak 5 ms level in a band within 20 ms of the onset, over the held level of the whole signal (80 to 160 ms), median of 20 programs, dB.

| Band | LLE | click on (default) | `--organ-key-click off` | processor path |
|---|---:|---:|---:|---:|
| 1 to 2 kHz | -13.9 | +0.1 | -17.9 | -17.6 |
| 2.5 to 4 kHz | -30.8 | -0.9 | -46.7 | -38.6 |
| 2 to 8 kHz | -24.8 | +4.2 | -29.6 | -28.3 |

Median per program distance to the LLE: click on 13.6 / 30.5 / 28.5 dB, off 2.8 / 17.3 / 6.1 dB, processor 3.8 / 5.8 / 1.5 dB.

The firmware sets up no noise source ([organ-bleed-click](organ-bleed-click.md) section 4), and the LLE and one hardware recording ([organ-forum-b3-c2-hardware](organ-forum-b3-c2-hardware.md) section 6) both reject the burst at onsets. The default stays: [D345](../decisions/D345-b3-above-2-khz-the-native-key-click-is-the-assumed-part-of.md) records a hardware clip whose 1.5 to 3 kHz level gets further away without the burst, and D136 keeps such a flag opt-in. For the owner: `--organ-key-click off` is the closer onset; listen on `B3 Chords n Solo` before any flip.

## 4. Lower drawbars (`006650000`)

`B3 Reggae` with the registration stored, vibrato and percussion off, partials against the 8', dB.

| Note | 4': default / processor | 2 2/3': default / processor |
|---|---|---|
| 43 | +2.0 / +1.2 | +2.8 / +1.0 |
| 47 | +1.1 / +0.4 | +4.7 / +2.5 |
| 50 | +2.9 / +0.5 | +0.6 / -1.5 |
| 60 | -1.9 / -4.0 | -6.7 / -9.9 |

Both paths take the same ARM-checked drawbar weights, so this shows that the native tail and tone generator add little, not that the weights are right. The 10 to 13 dB of the recording are not explained; a registration changed by hand or the room stay possible.

## 5. The LLE and the stored drawbars

[organ-forum-b3-c2-hardware](organ-forum-b3-c2-hardware.md) section 8 reads that `lle_engine_run` ignores the B3 registration. With factory programs stored through `ns4 store-program --drawbars`:

| Program | Three registrations | Reading |
|---|---|---|
| `B3 Reggae` | different WAVs | the LLE follows the stored drawbars |
| `B3 Jazz Split` | identical WAVs, layer A or B edited | identical in the **native** core too: the edited fields are not what sounds at note 60 |

So there is no general defect. It is still not used for balance here: on `B3 Reggae` with `006650000` it puts the 4' 15 to 22 dB under the 8' (section 4 settings) where both native paths, on ARM-checked weights, have it between 4.0 dB under and 2.9 dB over. The LLE figures: -17.9, -15.4, -18.3 and -21.8 dB at notes 43, 47, 50 and 60. Not explained.

## 6. Farfisa (bean `ns4-lvc1`)

Rotary off, level in DAC terms / colour, dB.

| Program | default | `--tone-source farfisawheels --farfisa-processor on --farfisa-vibrato on --organ-level chain` |
|---|---|---|
| Tiny Transistor | +7.8 / 21.6 | -0.0 / 2.0 |
| Farfisa II | +7.0 / 17.1 | -0.1 / 2.0 |

The residual is closed on the opt-in path. It stays opt-in: it changes the tone source and the level law of two factory programs and depends on the organ level law.

## Implications

- With the OS update file the default B3 with vibrato or chorus is much closer to the firmware (D1827). The order of the scanner in the chain stays ASSUMED.
- The largest remaining default-path organ gap on single notes with the rotary off is the key transient.

## Follow-ups

0. Settle the scanner / tail order against the LLE, and bring the vibrato scenario under 0.8 ms bit exact (D1827).
1. Owner: listen to the key click off on the clips of D345.
2. Why the LLE's 4' and 2 2/3' sit far under the native paths with a stored registration.
3. How OS v1.66 loads a `0x00C9` organ preset (vibrato type); not traced, the preset is not available here.

## 7. The default flip over the whole bank (D1827)

All 384 factory programs, `ns4 render-patch` with `NS4_WAVE_TABLES` set, notes 48, 64, 67, 72 (50 ms apart, velocity 90), released at 2.6 s; `--b3-scanner-only off` (before) against no flag (after), `main` of 2026-12-27. 370 renders are identical. No error, no NaN, no sample at full scale. EMPIRICAL (run).

| Program | RMS before, dBFS | RMS after | Change | Peak before | Peak after |
|---|---:|---:|---:|---:|---:|
| `NS4 Palette` | -28.3 | -28.4 | -0.03 | 0.46 | 0.46 |
| `B3 Synth Layer` | -24.4 | -24.1 | +0.31 | 0.31 | 0.32 |
| `Vibra-Spin Whl` | -30.6 | -30.0 | +0.61 | 0.36 | 0.33 |
| `Solo n Walk B3` | -14.6 | -14.0 | +0.63 | 0.67 | 0.72 |
| `B3 Reggae` | -28.2 | -27.4 | +0.80 | 0.23 | 0.27 |
| `B3 Dual Samba` | -26.1 | -25.2 | +0.83 | 0.25 | 0.28 |
| `Church Layer 1` | -26.8 | -25.8 | +0.98 | 0.54 | 0.54 |
| `B3 Praise Bass` | -22.2 | -20.6 | +1.60 | 0.34 | 0.43 |
| `B3 Meditation II` | -26.6 | -24.8 | +1.83 | 0.23 | 0.28 |
| `B3 Old Forest` | -24.3 | -22.0 | +2.30 | 0.59 | 0.61 |
| `B3 Praise Split` | -28.8 | -26.2 | +2.65 | 0.23 | 0.29 |
| `The Gospel II` | -27.1 | -23.6 | +3.50 | 0.28 | 0.37 |
| `B3 Squabble` | -33.1 | -29.0 | +4.15 | 0.17 | 0.22 |
| `B3 Chords n Solo` | -28.6 | -24.3 | +4.25 | 0.31 | 0.34 |

One program before and after (files stay out of git, D20):

```bash
export NS4_WAVE_TABLES=<OS update file>
printf '%s' '{"events":[{"midi":60,"onset_s":0.1,"offset_s":2.6,"velocity":90}],"pedal":[]}' > ev.json
ns4 render-patch "Program/Bank A/The Gospel II.ns4p" --backup <bank.ns4b> --events ev.json --wav before.wav --b3-scanner-only off
ns4 render-patch "Program/Bank A/The Gospel II.ns4p" --backup <bank.ns4b> --events ev.json --wav after.wav
```
