# The filter envelope on LP and HP layers sweeps 127 semitones in the emulation, not 8 octaves

- **Checked:** 2026-12-24, OS v1.66.
- **Sources (local, never committed):** `lle_engine_run` main output and `ns4 render-patch` of one synth layer program with only the listed fields changed.
- **Question:** the default applies an 8 octave envelope amount law to LP12, LP24, HighPass and BandPass layers (Ladder24 already uses 127 semitones, D1302). Which one does the chip follow?

## Method

Program, commands and level measure as in [synth-cutoff-factors-vs-lle](synth-cutoff-factors-vs-lle.md) (PURE square, key 36 sounding at 69.30 Hz, 100 ms Hann window, odd harmonics below 5 kHz, filter off subtracted). Changed here: cutoff knob 28, resonance 0, drive 0, keyboard tracking 0, filter envelope attack 0 and decay knob 127, velocity 100. Filter velocity is off except in the velocity row.

A difference is (filtered minus filter off) native minus the same in the emulation: rms dB over harmonics the emulation has above -40 dB. Two windows, 20 ms and 150 ms after onset.

## Result (EMPIRICAL, run; window 20 ms)

Native switches: `--synth-filter-law 1.0 --synth-knob-words`, with and without `--synth-fw-env-law`.

| Filter | Env Amt | 8 octaves, dB | `--synth-fw-env-law`, dB |
|---|---:|---:|---:|
| LP12 | 0 / 0.25 / 0.5 / 0.7 | 0.0 / 7.2 / 10.0 / 4.7 | 0.0 / 0.1 / 0.1 / 0.1 |
| LP24 | 0 / 0.25 / 0.5 / 0.7 | 0.1 / 11.4 / 20.0 / 9.4 | 0.1 / 0.0 / 0.2 / 0.3 |
| HighPass | 0 / 0.25 / 0.5 / 0.7 | 0.1 / 2.7 / 11.8 / 29.8 | 0.1 / 0.1 / 0.1 / 4.6 |
| BandPass | 0 / 0.25 / 0.5 / 0.7 | 0.0 / 7.1 / 9.0 / 12.5 | 0.0 / 0.2 / 1.2 / 2.8 |
| LP12 / LP24 / HighPass / BandPass, filter velocity on | 0.5 | 9.9 / 17.8 / 6.1 / 9.2 | 0.2 / 0.1 / 0.0 / 0.5 |

The 150 ms window differs by 0.3 dB at most. Adding `--synth-settled-rates` changes none of these figures (the envelope is at its peak).

## The three cases above 0.5 dB

| Case | Difference over the harmonics |
|---|---|
| HighPass, 0.7 | about -6 dB from 0.5 to 2 kHz, -4.5 dB near 4.6 kHz; the emulation is already 37 to 113 dB down there |
| BandPass, 0.5 | +1.2 dB, flat |
| BandPass, 0.7 | +2.4 to +3.3 dB, nearly flat |

All three are at the highest corners. The cause is not traced. ASSUMED candidate: the native stage runs at the host rate and the chip at 2 F.

## Implications

- `--synth-fw-env-law` is the chip's law on all four types for the cases above. No engine change.
- `--synth-filter-law` without `--synth-fw-env-law` keeps the 8 octave sweep on the factor free cutoff, which is 2.7 to 29.8 dB rms from the emulation on these programs. The two belong in the same default.
- No default changes here (D22).

## Not covered

- Envelope times (attack, decay, release): only the held peak is compared.
- Negative amounts, keyboard tracking, harmonics above 5 kHz.
- Waves other than the PURE square. The cutoff per wave is in [synth-cutoff-factors-vs-lle](synth-cutoff-factors-vs-lle.md) section 2, one wave per analog category; the other waves of a category are not compared.
- The committed hardware clips.

## Over the factory bank (2026-12-30)

`main` at `ce3f48a8c`, OS v1.66, `NS4_WAVE_TABLES` set, oracle `NS4_LLE_FW_ROUTING=1 NS4_LLE_FX_FW_RATE=1 NS4_LLE_FX_FIR=1`, note 60, velocity 100. Set: the 199 programs that `--synth-fw-cutoff` changes (it contains the law, so every program the law can change is in it). `--synth-fw-env-law` alone changes 147. EMPIRICAL, one run each. Data: [synth-env-law-bank-1230.csv](data/synth-env-law-bank-1230.csv).

| | Default | `--synth-fw-env-law` |
|---|---:|---:|
| Median score (147 changed) | 1.43 | 1.37 |
| Score 1 or under | 42 | 51 |
| Score 3 or over | 11 | 10 |

25 closer and 17 further by the rule of [synth-fw-cutoff](synth-fw-cutoff.md) s6 (effects-on columns of the CSV, summed excess over the census limits in limit units, a change of more than 0.1). The worst, `ScissorSplit Whl` (colour 11.6 to 15.6 dB), is closer with `--synth-fw-cutoff` ([synth-fw-cutoff](synth-fw-cutoff.md) s5): the fitted cutoff factors stay on top of the longer sweep ([synth-env-law-census](synth-env-law-census.md) s4).

So the law is ported, and it does not become the default alone: [D2026](../decisions/D2026-standing-approval-for-firmware-proven-sound-changes.md) keeps a change that makes programs worse opt-in, and it fails the clip guard (D223). Its way in is `--synth-fw-cutoff`.
