# The Unison stereo ratio on the full machine is tan(pi/8)

- **Checked:** 2026-12-27, OS v1.66, release build.
- **Sources (local, never committed):** OS v1.66 update images and factory programs; `lle_engine_run` (firmware routing, every effect off, one held note, 40,000 ticks). Committed numbers: [synth-unison-pan-lle.csv](data/synth-unison-pan-lle.csv).
- **Question:** the engine pans a Unison voice with 0.43 in its weaker channel, fitted from a video ([synth-unison-level](synth-unison-level.md)). The ARM writes the lane weights 0.92388 / 0.38268, a ratio of 0.41421 ([synth-unison-loudness](synth-unison-loudness.md)). What comes out of the machine?

## Method

`tools/synth_unison_pan_lle.py` edits `Smooth Lead` to one synth layer with the wanted oscillator, Unison 1 and everything else that moves the sound off. It picks the two voices (+-2 cents) out of each output channel at a few harmonics and divides the weaker channel by the stronger.

```bash
python tools/synth_unison_pan_lle.py --runner target/release/lle_engine_run \
    --ns4 target/release/ns4 --lle-dir LLE_DIR --template "FACTORY/Program/Bank A/Smooth Lead.ns4p" \
    --work target/unison_pan --out docs/research/data/synth-unison-pan-lle.csv
cargo test -p nord-core --lib the_unison_pan_equals_the_full_machine_reading
```

## Results

| Oscillator | Weaker over stronger channel | Tag |
|---|---|---|
| PURE sine, triangle, saw, square | 0.4142 to 0.4150 | VERIFIED (run) |
| Categories 1 and 2, SHAPE triangle and pulse, sub | 0.4142 to 0.4151 | VERIFIED (run) |
| Wave (category 0, wave 0), harmonic 2 | 0.4143 | VERIFIED (run) |
| Wave, harmonics 1 and 3 | 0.459 to 0.765 | not read: other content shares those bins |
| MULTI (category 5), SUPER (category 6) | the reading does not apply, see below | |

The voice 2 cents below the pitch is on the right and the one above on the left, as in the engine.

## SUPER and MULTI

The tool reads the two voices 2 cents off the pitch. SUPER and MULTI have no such pair, so its 1.000 reading (SUPER 0 and MULTI 0, Unison 1) does not show equal channels. An earlier version of this file said it did, and had the two category names swapped.

Width (side over mid, dB, floor -30) on one note, checked 2026-12-28, OS v1.66, the `Smooth Lead` patch of the tool with Unison 0 to 3, C4, effects off, one run each. Native is `ns4 render-patch` with `NS4_WAVE_TABLES` set (the default, [D1666](../decisions/D1666-stage-unison-default.md)) and unset. EMPIRICAL.

| Wave | Unison 0, 1, 2, 3: LLE | Native, OS file | Native, no file |
|---|---|---|---|
| MULTI 0 | -30, -30, -12.9, -6.1 | -30, -30, -11.8, -8.6 | -30 at all four |
| MULTI 2 | -30, -30, -13.9, -8.0 | -30, -30, -13.6, -8.1 | -30 at all four |
| SUPER 0 | -30, -16.0, -9.6, -4.8 | -30, -15.7, -8.9, -3.9 | -30 at all four |
| SUPER 2 | -30, -13.8, -6.6, -3.2 | -30, -13.8, -6.7, -3.2 | -30 at all four |

So SUPER is stereo from Unison 1 and MULTI from Unison 2, and the default engine follows. Without the OS file it is mono, not panned. All 11 waves of both categories at all four settings are in [data/synth-stage-unison-sweep.csv](data/synth-stage-unison-sweep.csv). The engine's 0.43 reaches a `SuperSaw` only where no firmware wave stage plays it (legacy switches).

## Limits

- Unison 1 only; settings 2 and 3 use the same lane weights (ARM words) and were not rendered.
- One wave of the wavetable bank, one key per oscillator.
- Not compared with hardware beyond the earlier video reading of 0.43 to 0.45.

## Implications

- The Analog (except SUPER and MULTI) and Wavetable unison with the firmware weights now use `tan(pi/8)`.
- SUPER and MULTI have no partner voices and no such ratio: Unison changes the lane weights of the wave stage ([synth-stage-unison](synth-stage-unison.md)). The default with the OS update file already plays that.

## Follow-ups

- Samples: no firmware pan is known for the default sample unison.
