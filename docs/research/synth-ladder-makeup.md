# Ladder24 output gain against resonance

- **Checked:** 2026-12-24, OS v1.66.
- **Sources (local, never committed):** `lle_engine_run` with `--probe` and `--wwatch` on PNO core 2, `sharc-disasm`, `ns4 render-patch`; the program and measurement of [synth-cutoff-factors-vs-lle](synth-cutoff-factors-vs-lle.md), cutoff knob 75.
- **Question:** section 4 of that note found the chip louder than the native ladder with resonance, and did not find where the level comes from.

## Findings

| Fact | Evidence |
|---|---|
| `DM(0xC2954)` is 1.000, 1.160, 1.297, 1.465, 1.564, 1.842, 1.987, 1.843, 1.443, 1.259 at resonance knobs 0, 8, 16, 32, 48, 64, 80, 96, 112, 127 (VERIFIED, run) | `--probe pno2:0xC2950:8` and `0xC2980:16`, one run per knob |
| It does not move with the cutoff (knobs 59, 75, 91, 115) and reads 1.0 on LP12, LP24, HighPass, BandPass (VERIFIED, run) | same |
| The Ladder24 stage writes it (store at pc `0x125556`) | `--wwatch pno2:0xC2954:2` |
| It is a 129 word table at `DM(0xB0E11)` indexed by the resonance position `128 knob / 127`, linear interpolation: the ten values above within 0.002 (VERIFIED, run) | search of a DM snapshot |
| The drive stage multiplies it into its output, after the saturator (the factor joins the level word in the register that multiplies the table result, `0x24FA04..0x24FA60`) | disassembly |

## Port

Under the opt-in `--synth-filter-drive`, Ladder24 only, filter on: the drive output is multiplied by the gain at the layer's resonance (`synth/fw_ladder_makeup.rs`, a fit of the table, max error 0.0018; the table itself is firmware data and is not copied).

Emulation minus native, filtered over filter off, mean dB over the harmonics of section 4:

| Resonance knob | 0 | 16 | 32 | 48 | 64 | 79 | 95 | 127 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| before | -0.5 | +2.1 | +3.3 | +3.9 | +5.3 | +5.9 | +4.5 | -0.2 |
| after | -0.5 | -0.1 | -0.0 | +0.0 | +0.0 | -0.1 | -0.9 | -2.2 |
| spread (std) after | 0.5 | 0.3 | 0.3 | 0.3 | 0.4 | 0.8 | 3.2 | 3.5 |

At knobs 95 and 127 the fundamental follows within 0.7 dB, but the resonance peak has another shape (the spread): the native ladder's peak differs there, which this gain does not change.

Commands: `ns4 render-patch program.ns4p --wav native.wav --note 36 --velocity 100 --frames 14400 --hold 14400 --synth-knob-words --synth-filter-law 1.0 --synth-filter-drive`; the emulation as in that note.

## Implications

- With `--synth-filter-law 1.0 --synth-knob-words --synth-filter-drive`, Ladder24 follows the emulation up to resonance knob 79.

## Follow-ups

- The peak shape above knob 79.
- One program, one note, one velocity; no hardware recording.
