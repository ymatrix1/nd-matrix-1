# Click and cut detector

Status: v1.0

Offline tool that renders stress scenarios and names the discontinuities. It does not change the audio and never runs on the audio path.

## Detector

On each rendered channel:

| Finding | Rule |
|---|---|
| Click | `d[n] = |x[n+1] - 2 x[n] + x[n-1]|` over 0.02, and over 4 times every other `d` within 2048 frames (8 frames around `n` excluded). Jumps within 8 frames are one click |
| Cut | a level of at least 0.05 followed by 64 frames under 1e-4 |

All thresholds are ASSUMED. Frames that would clip are reported beside the findings (`MasterBus::clamped_frames`, [output-limiter](output-limiter.md)).

## Scenarios

Rendered at 48 kHz from a fresh engine each. A finding is named after the last step within 2048 frames before it, else `steady`.

| Name | What it does |
|---|---|
| `chords` | eight six-note chords, 180 ms apart |
| `pedal` | 24 notes under the sustain pedal, pedal up |
| `steal` | 140 short notes under the pedal (more than the polyphony) |
| `retrigger` | one note struck 20 times |
| `program` | program change under a held chord, new notes, change back (the sounds stay) |
| `params` | cutoff, resonance, drawbar, volume, layer fader, rotary, scene and compressor jumps under a held chord |

## Running it

| Where | Command |
|---|---|
| CI, synthetic sounds, ratchet on the counts | `cargo test --release -p nord-core --test click_stress -- --nocapture` |
| Factory bank (local) | `cargo run --release -p nord-tools --bin click_sweep -- <bank.ns4b> [--skip N] [--limit N] [--only S] [--legacy-... opt-outs]`; `NS4_WAVE_TABLES` as for `program_sweep` |

The bank does not fit in one process on a 16 GB host: run it in chunks of 8 (`--skip`, `--limit`).

## Limits

| Limit | Effect |
|---|---|
| A jump smaller than the edges of a bright wave around it | missed |
| A hard attack of the sound itself, standing 12 dB over what follows | reported |
| A flat top from clipping repeats every period | not reported; `would clip` counts it |
| Only jumps are seen: zipper noise in small steps, dropouts shorter than 64 frames | missed |
| Device underruns | not covered ([gui-audio-glitches](../research/gui-audio-glitches.md)) |

## Code

`crates/nord-core/src/click/{detect,stress}.rs`, `crates/nord-core/tests/click_stress.rs`, `crates/nord-tools/src/bin/click_sweep.rs`. Results: [click-detector](../research/click-detector.md).
