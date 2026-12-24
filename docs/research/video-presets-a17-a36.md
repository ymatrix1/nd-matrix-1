# Factory presets A:17, A:28, A:35, A:36: core against the LLE and the videos

- **Checked:** 2026-12-24
- **Sources:** factory backup RevK v1.66 (local); videos `_zksT69H30c` and `z0UQuhlwkWI` (local); LLE (ARM0 + SHARC, OS 1.66); core at `origin/main` `d89ca1f5e`; issues #1237, #1236, #940.
- **Question:** what differs on these presets, and is it a port error, something the LLE also lacks, or unknowable from the video?

## Method and limits

- Excerpts of 10 to 12 s per preset. Keys estimated from transcriptions of the videos; the lead and pad of A:35 are separated by register.
- Mod wheel, aftertouch and the video's gain are unknown. `z0UQuhlwkWI` is mono. The videos are lossy and may be processed.
- LLE level is arbitrary per program: only level differences between layers or between presets mean something.
- Shape gap = mean absolute difference of seven band levels (20 Hz to 16 kHz, each relative to its own total), in dB.

## Positions and times

| Preset | Bank position | Video time on screen |
|---|---|---|
| Dual Gates | A:17 | `z0UQ` 3:10 |
| Boxxx | A:28 (issue #940 says A29; there is no slot 29) | `z0UQ` 5:59 |
| M Lead Pad Split | A:35 | `_zks` 15:38 |
| Aeon Pad Whl | A:36 (issue #1237 says 15:28 to 16:28, which is A:35 on screen) | `_zks` 16:30 |

## Findings

### A:17: program LFO clock sync (fixed)

Both synth layers sync their filter LFO to the Master Clock. The default render ignored it. Envelope periods, 800 to 5000 Hz: video 0.500 / 0.250 / 1.000 s; core before 0.625 / 0.210 / 1.040 s; core after 0.500 / 1.000 / 2.000 s. The low band (100 to 400 Hz) is weakly periodic everywhere and was not used.

### Filter cutoff, unison width (port exists, opt-in)

One layer at a time, effects off, core against the LLE:

| Layer | Shape gap, default | With `--synth-fw-cutoff` |
|---|---|---|
| A:35 A (SuperSaw pad) | 6.8 | 0.1 |
| A:35 B (lead) | 1.5 | 0.3 |
| A:36 A | 11.1 | 0.3 |
| A:36 C | 2.2 | 0.3 |
| A:36 B (FM) | 11.5 | 11.4; 3.4 with `--synth-stage3 --synth-fm-unison` too |

- Unison layers render in mono by default (side/mid below -160 dB); the LLE reads -6 to -8 dB. `--synth-stage-unison` and `--synth-fm-unison` bring the core within 2 dB of it.

### Whole programs

`all` = `--synth-fw-cutoff --synth-stage-unison --synth-fm-unison --synth-stage3 --synth-oracle --synth-filter-drive` on top of the LFO fix.

| Preset | Shape gap to LLE, default to `all` | Shape gap to video, default to `all` | LLE to video |
|---|---|---|---|
| A:17 | 4.3 to 2.0 | 3.6 to 2.2 | 1.7 |
| A:35 | 1.7 to 0.5 | 6.4 to 5.9 | 3.3 |
| A:36 | 3.0 to 1.6 | 2.9 to 2.8 | 3.3 |

Level of A:36 minus A:35: video +2.7 dB, LLE +1.6 dB, core default +13.9 dB, core `all` +2.9 dB.

`--synth-fw-cutoff` alone makes the A:35 and A:36 mixes worse against the LLE (the layer balance errors stop hiding), so the switches must be judged together.

### A:28: the kick

The kick of #940 sounds on `origin/main`. Energy at 25 to 80 Hz relative to the total: video -4.0 dB, core -3.3 dB, LLE -0.2 dB (LLE without the piano). Single layers agree with the LLE in level within 2.6 dB of each other.

## Implications

- LFO sync is on by default in this change (`--legacy-synth-lfo-clock` turns it off).
- The other switches change the sound of many factory programs; a default flip needs the owner (D22).

## Follow-ups

- Evaluate the `all` set on more programs against the LLE before any flip.
- A:36 layer B: 3.4 dB of shape gap left; layer balance of A:36 still spreads about 7 dB between layers.
- A:35: the video is brighter than both the LLE and the core (centroid 940 against 634 and 560 Hz); cause unknown.
- A:28 full synth mix: 120 to 400 Hz is 15 dB below the LLE although single layers agree; cause unknown.
