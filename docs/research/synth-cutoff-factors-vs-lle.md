# The full emulation applies no per-type or per-wave cutoff factor

- **Checked:** 2026-12-23, OS v1.66.
- **Sources (local, never committed):** `lle_engine_run` main output and `ns4 render-patch` of one synth layer program with only the listed fields changed: filter envelope amount 0, keyboard tracking 0, drive 0, Unison off, amp decay Hold, key 36, velocity 100.
- **Program and commands (local, not in git):** a one layer PURE square program (analog category 0, wave 3 unless a row says otherwise), saved per case with `ns4 convert`. `<world>` holds the chip images and an EEPROM with the program (`build_world` of `tools/lle_full_census.py`):

```bash
NS4_LLE_FIR_ACCEL=1 cargo run --release -p nord-tools --bin lle_engine_run -- --dir <world> --wav lle.wav \
  --runs 1 --ticks 8000 --keep-boot-ports --volume 127 --note-on 1500:36:100 --note-off 60000:36 \
  --fx-reverb off --fx-routing firmware --master-clock
cargo run --release -p nord-core --bin ns4 -- render-patch program.ns4p --wav native.wav \
  --note 36 --velocity 100 --frames 14400 --hold 14400   # plus the switches of the column
```

- **Program settings:** one layer, C. Osc PURE (category 0) wave 3, Osc Ctrl and Osc Env amount 0, Osc Env 0.5 ms / 1050 ms / 3 ms, coarse and fine pitch 0, level knob value 0.76, pan centre, Unison off (0), LFO off (rate 0.03 Hz, amount 0), vibrato mode off, glide 0, arpeggiator off, amp Attack knob 0, Decay knob 127 (Hold), Release knob 31, amp velocity setting 0, filter on, filter velocity on, filter env knobs attack 0, decay 37, release 18 with amount 0.
- **Measurement:** channels averaged. The window starts 20 ms after the first sample above 0.2 of the file's peak and is 100 ms long, Hann, FFT of 2^18 points. The program transposes key 36 up one semitone, so harmonic `k` is the largest bin within 1 % of `k * 69.30 Hz`: `k` = 1, 3, .. 71 in sections 1 and 3, `k` = 1 .. 72 in section 2. A difference is (filtered minus filter off) native minus the same in the emulation, over the harmonics below 5 kHz that the emulation has above -40 dB of filter off and whose filter-off level is within 50 dB (section 2: 40 dB) of its maximum. The row levels of section 3 are the RMS of the same window.

- **Corrected 2026-12-23:** the first version searched multiples of 65.41 Hz and read between the harmonics. All figures are re-measured from the same audio; the main conclusions hold with smaller errors, and the Ladder24 one changed.
- **Question:** the default engine multiplies the cutoff by fitted per-wave and per-type factors (audit G07, [synth-fast-engine-audit](synth-fast-engine-audit.md)). Does the chip?

Each figure is the harmonics below 5 kHz (0.1 s Hann window) minus the same program with the filter off, native minus emulation, in dB rms. Harmonics the emulation has more than 40 dB down are left out.

## 1. Filter types (odd harmonics of a PURE square; cutoff knobs 59, 75, 91, resonance 0 and 0.5)

| Filter | default | `--synth-filter-law 1.0` | with `--synth-knob-words` too |
|---|---|---|---|
| LP12 | 1.3 to 3.0 | 0.1 to 1.0 | 0.1 to 0.2 |
| LP24 | 3.5 to 7.1 | 0.0 to 1.7 | 0.0 to 0.3 |
| HighPass | 1.0 to 4.3 | 0.0 to 0.7 | 0.0 to 0.2 |
| BandPass | 1.7 to 3.5 | 0.1 to 1.1 | 0.1 to 1.1 |

The one BandPass value above 0.5 dB is cutoff knob 91, resonance 0.

Ladder24, same cases, with `--synth-knob-words --synth-filter-law 1.0 --synth-filter-drive` (the chip runs its Ladder24 drive stage at Drive 0): resonance 0, 0.2 to 0.8; resonance 0.5, 5.3 to 5.4, a level offset of -5.3 to -5.4 dB at every cutoff. Default: 4.2 to 12.1.

## 2. Waves (LP24, resonance 0, cutoff knobs 59 and 75, the program saved with each analog category)

| Category, wave | default | `--synth-filter-law 1.0 --synth-knob-words` | harmonics |
|---|---|---|---|
| 0, 2 (saw) | 3.9 / 5.0 | 0.1 / 0.1 | 17 / 44 |
| 1, 0 | 0.1 / 1.1 | 0.0 / 0.1 | 17 / 44 |
| 3, 0 | 6.8 / 1.8 | 0.0 / 0.0 | 5 / 5 |
| 5, 0 | 12.9 / 10.8 | 0.0 / 0.1 | 17 / 33 |
| 6, 0 | 12.7 / 11.4 | 0.1 / 0.1 | 17 / 39 |

Categories 0 (wave 0), 2 and 4 had one or two harmonics to compare and are not listed; none differs by more than 0.4 dB.

## 3. Levels: filter gain and oscillator rows (bean `ns4-85lr`)

Level of the filtered note over the filter-off note, native minus emulation, mean dB over the harmonics of section 1:

| Filter | `--synth-filter-law 1.0 --synth-knob-words` | plus `--synth-filter-gain` |
|---|---|---|
| LP12 | -0.1 to +0.1 | +4.5 to +4.6 |
| LP24 | -0.2 to 0.0 | +5.1 to +5.2 |
| HighPass | -0.2 to 0.0 | +3.4 to +3.6 |
| BandPass | 0.0 to +1.1 | 0.0 to +1.1 |

Filter off, RMS of 0.1 s relative to the saw (category 0, wave 2), native minus emulation in dB, one row per analog category and wave:

| | 0,0 | 1,0 | 2,0 | 3,0 | 4,0 | 5,0 | 6,0 |
|---|---:|---:|---:|---:|---:|---:|---:|
| default | +7.9 | +8.0 | +11.0 | +3.5 | +1.9 | +4.8 | +2.9 |
| `--synth-p coupled` (`--synth-oracle` gave the same here, Unison off) | -0.1 | -0.0 | +3.1 | +3.0 | +1.9 | +0.3 | +3.9 |

The saw itself is 9.1 dB louder natively than the emulation on every variant (a global scale, not compared further).

- **Filter gain (EMPIRICAL, run; LP12, LP24, HighPass, BandPass only):** with the chip cutoff words no per-type gain is missing at the main output, and `--synth-filter-gain` adds one. D201 ([synth-filter-gain-by-type](synth-filter-gain-by-type.md)) read +4.65, +5.26 and +3.62 dB for LP12, LP24 and HighPass at the ORG core 2 stage against the native filter of that date. This run does not show that gap on the current engine; why the two differ is not traced. Ladder24 is not covered.
- **Rows (EMPIRICAL, one note, one wave per category):** `--synth-p coupled` is much closer than the default on four of the seven (0,0, 1,0, 2,0, 5,0); 3,0 and 4,0 change by 0.5 dB at most, and 6,0 is 1 dB worse. 2,0, 3,0 and 6,0 stay 3 to 4 dB high.
- **Clips:** `--synth-oracle` (the coupled rows plus `--synth-unison-weights`) fails the D22 bar on the committed hardware clips (bean `ns4-85lr`). The two renders match only with Unison off, and that verdict is not one on `--synth-p coupled` alone. This comparison is with the emulation only.

## 4. Ladder24 level against resonance (cutoff knob 75)

Emulation minus native (`--synth-knob-words --synth-filter-law 1.0 --synth-filter-drive`), filtered over filter off, over the harmonics of section 1 (EMPIRICAL, run):

| Resonance knob (0..127) | 0 | 16 | 32 | 48 | 64 | 79 | 95 | 127 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Mean gap, dB | -0.5 | +2.1 | +3.3 | +3.9 | +5.3 | +5.9 | +4.5 | -0.2 |
| Spread over harmonics, dB (std) | 0.5 | 0.3 | 0.3 | 0.3 | 0.4 | 0.8 | 3.2 | 3.5 |

Up to knob 64 the gap is flat over the harmonics: a level the chip keeps and the native ladder loses. From knob 79 up the resonance peaks differ too, so one number no longer describes it (the peak is lower in the emulation).

Where the chip applies the gain is not found. The stage `0x12549D` (listing `0x24A93A..0x24AA40`) reads only its row words and the feedback gain, as in the bit-exact model, and a message diff between resonance settings shows one changed word, `DM(0xE032F)` (resonance minus 0.5), read by a block mixer at pc `0x12617F`. No switch is added: a gain fitted to this table would not be a firmware law.

**Found later the same day:** the gain is `DM(0xC2954)`, from a table the stage reads ([synth-ladder-makeup](synth-ladder-makeup.md)).

## Findings

- **No factor (EMPIRICAL, run):** one unit of 1.0 on the chip's knob word matches LP12, LP24, HighPass and BandPass on every wave measured. The default factors make the cutoff differ from the emulation, by 10.8 to 12.9 dB rms on categories 5 and 6.
- The switches already exist: `--synth-filter-law 1.0` (which also takes the chip's resonance position) and `--synth-knob-words`. No engine change.
- **Ladder24 (EMPIRICAL, run):** the response shape matches. At resonance 0.5 the chip is 5.3 dB louder than the native ladder at every cutoff, so it makes up passband level that the native one loses; the law is not identified. An earlier statement here that the chip's resonance peak is much stronger came from the wrong harmonic frequencies and is withdrawn.
- Hardware clips disagree: D121 ([synth-filter-links](synth-filter-links.md) s5) scores one factor of 1.015 worse on 12 committed clips (3.36 against 2.18 for the fitted factors). That is not explained here.

## Implications

- For a firmware-true default: `--synth-filter-law 1.0 --synth-knob-words` on the four filter types above.

## Follow-ups

- The Ladder24 level against resonance (section 4): find the word that scales the ladder input in the voice code, then port it.
- Envelope amount: compared in [synth-filter-env-amount-vs-lle](synth-filter-env-amount-vs-lle.md). Envelope times, keyboard tracking and harmonics above 5 kHz are not compared.
