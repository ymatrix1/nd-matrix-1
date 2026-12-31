# The range of the pitch LFO

- **Checked:** 2026-12-30, OS v1.66.
- **Sources (local, never committed):** the OS v1.66 update; the factory bank; `lle_engine_run` (ARM and SHARC images); `tools/lle_lfo_dest.py`. Data: [data/synth-lfo-dest-words.csv](data/synth-lfo-dest-words.csv).
- **Question:** which way does the LFO move the pitch for each wave (OQ7, pitch destination)?

## Result

| Item | Finding | Tag |
|---|---|---|
| Offset word `DM(0xC13A9)`, filter cutoff and Osc Ctrl | 1 for all five waves | VERIFIED (run) |
| Offset word, pitch, triangle | 0, and the depth word `DM(0xE02EA)` is `0x08AAAA40`, twice the other waves' `0x04555520` | VERIFIED (run) |
| Offset word, pitch, saw, saw down, square, S&H | 1 | VERIFIED (run) |
| So the pitch term | triangle `+-depth`; every other wave `0 .. depth`, never below the note | VERIFIED |

Repeat: `python tools/lle_lfo_dest.py --lle-dir DIR --ns4 target/release/ns4 --engine target/release/lle_engine_run --program "BANK/Program/Bank A/Dual Gates.ns4p" --work W --out docs/research/data/synth-lfo-dest-words.csv`.

## Audio

One plain layer (PURE oscillator of `Dual Gates`, filter off, LFO amount 0.5), note 60, pitch tracked in 50 ms windows over 2 s, semitones against the same program with amount 0. LLE and `ns4 render-patch`, one run each (EMPIRICAL). 5th and 95th percentile:

| Wave | LLE | Native before | Native now |
|---|---|---|---|
| Triangle | -7.6 / 7.5 | -7.8 / 7.3 | -7.8 / 7.3 |
| Square | -0.1 / 8.6 | -8.8 / 8.7 | 0.0 / 8.7 |
| Saw | 0.4 / 6.9 | -7.7 / 4.3 | 0.6 / 6.4 |
| Saw down | 0.2 / 7.4 | -7.5 / 7.1 | 0.5 / 7.9 |

With the census flags (`--keep-boot-ports --fx-routing firmware`) the LFO runs in the LLE: `DM(0xC00C8)` and `DM(0xC1E37)` advance with the ticks. This corrects the "no running LFO" line of [synth-lfo-output](synth-lfo-output.md). The phase of the two engines at note-on was not compared.

## In the engine

Default since D2026 (`SynthLayer::fw_lfo_pitch_unipolar`, `fw_lfo_output::pitch_wave`); `--legacy-synth-lfo-pitch-unipolar` and `--legacy-all` restore the centred swing.

## Factory bank

Default renders of the 384 programs before and after (`lle_census_native`, note 60, velocity 100): 2 of 912 WAVs differ, both of `5th Poly Arp`. `ScissorSplit Whl` stores its pitch amount on the wheel, so it does not change at rest. Against the LLE (native minus LLE, EMPIRICAL, one run):

| `5th Poly Arp`, effects on | Level | Colour | Tail | Width | Low band | Mid | High |
|---|---:|---:|---:|---:|---:|---:|---:|
| Before | 17.0 | 10.3 | -1.4 | -4.0 | -6.7 | 3.4 | -2.9 |
| After | 16.5 | 7.8 | -2.2 | 0.5 | -13.8 | 4.1 | -1.1 |

Level, colour and width move towards the LLE; the tail moves away by 0.8 dB. Levels include the census offset of about 10.7 dB.

**The "low band" figure is not a loss.** It is the signed mean of the third-octave gaps under 225 Hz, so large errors of opposite sign cancel. Dry, data in [synth-lfo-pitch-arp-low-bands.csv](data/synth-lfo-pitch-arp-low-bands.csv):

| | LLE | Native before | Native now |
|---|---:|---:|---:|
| Fundamental of the first arpeggio notes (25 ms windows) | 260, 393 Hz | 175, 393 Hz | 263, 393 Hz |
| Gap at 157 / 198 Hz | | +22.9 / +17.3 dB | -16.0 / -17.1 dB |
| Gap from 31 to 99 Hz | | -13.6 to -16.2 dB | -12.0 to -13.9 dB |
| Mean absolute gap under 225 Hz | | 15.5 dB | 13.8 dB |

Before, the square LFO swung a note down to 175 Hz, which the chip never plays; that spurious energy offset the other bands in the signed mean. What is left under 225 Hz is 12 to 17 dB of difference in bands that hold almost no energy on either side (the LLE is -26 dB or lower there, under its total).

## Not covered

- The depth table (`lfo_pitch_semitones`) is unchanged.
- Vibrato has its own path.
- No hardware recording; the 17-clip guard was not run.
