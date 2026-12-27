# Factory presets A:17, A:28, A:35, A:36: core against the LLE and the videos

- **Checked:** 2026-12-25
- **Sources:** factory backup RevK v1.66 (local); videos `_zksT69H30c` and `z0UQuhlwkWI` (local); LLE (ARM0 + SHARC, OS 1.66); core at `origin/main` `d89ca1f5e`; issues #1237, #1236, #940.
- **Question:** what differs on these presets, and is it a port error, something the LLE also lacks, or unknowable from the video?

## Method and limits

- Excerpts of 8 to 12 s per preset. The panel was read on frames of each excerpt: sections, layers and knobs. Keys estimated from transcriptions of the videos; the lead and pad of A:35 are separated by register.
- Mod wheel, aftertouch and the video's gain are unknown. `z0UQuhlwkWI` is mono. The videos are lossy and may be processed.
- LLE level is arbitrary per program: only level differences between layers or between presets mean something.
- Shape gap = mean absolute difference of seven band levels (20 Hz to 16 kHz, each relative to its own total), in dB.

## Positions and times

| Preset | Bank position | Video time on screen |
|---|---|---|
| Dual Gates | A:17 | `z0UQ` 3:10 |
| Boxxx | A:28 (issue #940 says A29; there is no slot 29) | `z0UQ` 5:59 |
| M Lead Pad Split | A:35 | `_zks` 15:38 |
| Aeon Pad Whl | A:36 (issue #1237 says 15:28 to 16:28, which is A:35 on screen) | `_zks` 16:30; also `z0UQ` 9:04 |

## Findings

### A:17: program LFO clock sync (opt-in fix)

Both synth layers sync their filter LFO to the Master Clock. The default render ignored it. Envelope periods, 800 to 5000 Hz: video 0.500 / 0.250 / 1.000 s; core before 0.625 / 0.210 / 1.040 s; core after 0.500 / 1.000 / 2.000 s. Only the 0.5 s period clearly agrees with the video. The low band (100 to 400 Hz) is weakly periodic everywhere and was not used.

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
| A:36 | 9.7 to 3.9 | 7.0 to 4.4 | 7.2 |

The A:36 excerpt is 16:32 to 16:43. A first pass used 17:13, where the presenter has added a White Grand XL piano on top of the program; its figures against the video were wrong and are replaced here.

Level of A:36 minus A:35: LLE -6.3 dB, core default +4.8 dB, core `all` -5.8 dB. The default core is about 11 dB too loud on A:36 relative to A:35 (12 dB with the 17:13 notes). The video (+0.9 dB) cannot settle this: it disagrees with the LLE by 7 dB.

`--synth-fw-cutoff` alone makes the A:35 and A:36 mixes worse against the LLE (the layer balance errors stop hiding), so the switches must be judged together.

### A:28: the kick

The kick of #940 sounds on `origin/main`. Its period is about 0.53 s in both videos. Energy at 25 to 80 Hz relative to the total: `z0UQ` -4.0 dB, `_zks` -12 dB, core -3.3 dB, LLE -0.2 dB (LLE without the piano). The two videos differ by 8 dB, so the kick level cannot be judged from a video. Single layers agree with the LLE in level within 2.6 dB of each other.

### Second video

- A:17 LFO periods, 800 to 5000 Hz: `_zks` 6:15 and 6:23 read 0.25 / 0.50 / 1.00 / 2.00 s, matching `z0UQ` and the fixed core.

### The opt-in switches over 113 synth programs

Factory programs with synth only (no sample, piano or organ) whose two sides sound. One note (C4, velocity 100, 1.19 s held, 0.4 s tail), so mod wheel, arpeggios and other registers are not covered. Core with each switch against the LLE, on top of the LFO fix. Values are the median absolute gap in dB; level is relative to the median of the set. Better / worse count programs whose composite (level/3 + colour below 9 kHz/4 + width/10) moved by more than 0.3.

| Switches | Level | Colour | Width | Tail | Better / worse |
|---|---:|---:|---:|---:|---:|
| none | 3.9 | 5.8 | 3.5 | 2.2 | |
| `--synth-fw-cutoff` | 3.7 | 2.8 | 3.2 | 2.2 | 52 / 9 |
| `--synth-oracle` | 2.0 | 5.6 | 3.1 | 2.2 | 77 / 23 |
| `--synth-stage-unison` | 4.0 | 5.4 | 2.1 | 2.0 | 22 / 2 |
| `--synth-stage3` | 3.9 | 5.4 | 3.4 | 2.0 | 10 / 1 |
| `--synth-filter-drive` | 3.5 | 5.3 | 3.4 | 2.1 | 60 / 38 |
| `--synth-fm-unison` | 4.0 | 5.8 | 3.5 | 2.1 | 2 / 2 |
| cutoff, oracle, stage unison, stage3 | 1.9 | 2.6 | 1.7 | 2.1 | 92 / 15 |
| all six | 1.9 | 2.3 | 1.7 | 1.8 | 93 / 11 |

Largest regressions with all six: D Super Org Punch (level -1.9 to +7.0 dB), F FM Harpies (-1.0 to -7.0), F 5th Poly Arp (+4.6 to -8.9), D Rich FM Pad Whl (-0.4 to -5.7).

## Implications

- LFO sync is opt-in in this change (`--synth-lfo-clock`); the "after" and "on top of the LFO fix" figures above were measured with it on.
- The other switches change the sound of many factory programs; a default flip needs the owner (D22).
- All six together are the closest to the LLE on this set; the CPU cost of the six was not measured here.

## Follow-ups

- Before a flip: measure CPU, repeat with more notes and the mod wheel, and explain the four large regressions.
- A:36 layer B: 3.4 dB of shape gap left; layer balance of A:36 still spreads about 7 dB between layers.
- A:35: the video is brighter than both the LLE and the core (centroid 940 against 634 and 560 Hz); cause unknown.
- A:28 full synth mix: 120 to 400 Hz is 15 dB below the LLE although single layers agree; cause unknown.
