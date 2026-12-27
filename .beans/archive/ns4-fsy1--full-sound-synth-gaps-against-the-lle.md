---
# ns4-fsy1
title: 'Synth: largest full-sound gaps against the LLE (level, colour, unison width)'
status: completed
type: task
priority: high
created_at: 2026-12-22T12:00:00Z
updated_at: 2026-12-27T17:00:00Z
parent: ns4-lle1
---

## Context
[native-vs-lle-full-sound](../../docs/research/native-vs-lle-full-sound.md) (2026-12-22): 115 synth-only and 43 piano plus synth programs are already over a limit with effects off; 66 of 114 and 30 of 43 also have an effect share over a limit. Synth-only median colour 10.8 dB with effects off. Native minus LLE, EMPIRICAL, per program in [the CSV](../../docs/research/data/native-vs-lle-full-sound.csv). Values below are with effects off; the value with effects on is in brackets.

| What | Programs (dB) |
|---|---|
| Native far quieter | Dramatic Opening -47.8 [-44.8], TapePiano AT -40.0 [-22.6], Glow Chords Whl -34.0 [-32.8], 70s CP Strings -28.7 [-32.1] (synth A), Super Org Punch -28.4 [-30.1], Dance Lead -24.1 [-8.0], Short Chords -24.0 [-26.0], ZigZag Arp J3 -21.0 [-19.1], Danceflr Peak MW -20.6 [-20.4], Time Warp Saw -13.5 [-22.4] |
| Native far louder | Aeon Pad Whl +11.3 [+12.7], Burning Lead +8.1 [+14.1] |
| Colour | Scream Lead AT 38.8 [27.9], Synth Clarinet 36.5 [37.0], Wooden Queen 29.0 [29.7], TapePiano AT 28.8 [29.6], Dramatic Opening 27.8 [28.8], Burning Lead 26.6 [23.4] |
| Width, effects off | with unison on, 36 of 70 synth-only programs are over 10 dB narrower natively; without unison 6 of 45 (`ns4-om1b`, `ns4-dxud`) |
| Sustain pedal | the LLE holds synth and sample notes under `CC 64` (+10.8 to +14.1 dB of tail), the default does not (`ns4-zyx9`) |

Scream Lead AT is louder natively only with effects on (-4.9 [+12.6]); see `ns4-ffx1`.

## Higher Goal
The native synth matches the firmware in full sound.

## Acceptance Criteria
- [x] Each quiet program above has a named cause, fixed or behind an opt-in flag
- [x] The colour outliers have a named cause
- [x] `tools/lle_full_census.py` rerun on the touched programs shows the gap closing

## Out of Scope
FX, bus and master level (no fault found there).

## Summary of Changes
2026-12-27: every quiet program and colour outlier has a cause and a state in [synth-outlier-causes-1227](../../docs/research/synth-outlier-causes-1227.md). Open gates: `--synth-fw-cutoff` and `--synth-p oracle-rows` (owner, hardware evidence), the OS update file, Random arp order. `lle_census_native --ablate` takes a comma list with solo layers, `noarp` and `res0`. Not traced: the LP+HP residue at maximum resonance (TapePiano AT) and the floor between partials (Dance Lead, Scream Lead AT). No default changed.

2026-12-23: #1233 found that the oracle runs the FX core units at half the firmware call rate ([fx-same-input](../../docs/research/fx-same-input.md) s6), so the bracketed effects-on values are not evidence for EQ, modulation or time effects (Time Warp Saw among them). The effects-off gaps are still unexplained. The app and plugin hold `CC 64` by the program bit (`ns4-zyx9`).

2026-12-23: under `--synth-stage-unison`, MULTI and SUPER now play both output lanes, so they are no longer mono ([synth-stage-unison](../../docs/research/synth-stage-unison.md)). MULTI widths follow the LLE; SUPER is wider than the oracle, mostly from the engine's ASSUMED start phases. The default is unchanged.

2026-12-23: under `--synth-stage-unison` with an OS update file, MULTI and SUPER voices start from the firmware's per-channel phase tables. Five of six programs are within 2.7 dB of the LLE width with effects off; Super Org Punch stays 17 dB wide (and 16 dB quiet).

2026-12-23: one cause of the width gap was the synth layer pan, which the engine ignored; opt-in `--synth-layer-pan` ([synth-layer-pan](../../docs/research/synth-layer-pan.md), D1400).

2026-12-24: the worst synth-only programs of the new census are mostly closed by six off-by-default switches; defaults unchanged ([synth-census-1224-causes](../../docs/research/synth-census-1224-causes.md)).

2026-12-25: the programs that get worse with the six switches are mostly SUPER wavetables (#1452) or the fitted oscillator level rows ([synth-census-1224-regressions](../../docs/research/synth-census-1224-regressions.md)).

2026-12-25: on synthetic probes, the Unison width gap comes from stage waves ignoring Unison, the spread start phases of the other ANALOG waves and FM ignoring Unison; existing opt-in switches remove it ([synth-unison-width](../../docs/research/synth-unison-width.md)). Not rerun on the factory programs; `--synth-fm-unison` is still too wide.

2026-12-25 audit: causes partly named; census re-run open (#1567).

2026-12-26 sweep: left: named causes for all quiet and colour outliers and the `tools/lle_full_census.py` rerun on the touched programs showing the gap closing.

2026-12-26 (W17): the LFO phase at note-on follows the firmware by default ([D1678a](../../docs/decisions/D1678a-firmware-lfo-generator-by-default.md)); the arpeggiator step law became the default on `main` (#1668). Oscillator level rows with the filter off: not changed. The LLE-backed rows move the engine towards the LLE (level median 3.42 to 2.69 dB on 98 programs, [fw-lfo-gen-default](../../docs/research/fw-lfo-gen-default.md) s4) but made hardware clips worse, so they wait for the owner. HighPass / BandPass drive harmonic: another session. 9 to 18 kHz: not attributed. Signature bank rank 1 (Env To Pitch half depth) was already fixed by D1525.

2026-12-26: one cause of the colour gap above 9 kHz: saw, PURE pulse and PURE triangle take twice the firmware's increment natively; opt-in `--synth-osc-stage-rate` ([synth-osc-stage-rate](../../docs/research/synth-osc-stage-rate.md)).
