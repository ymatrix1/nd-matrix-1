---
# ns4-strr
title: 'Piano String Res as the firmware plays it: the stroke of the extra voice'
status: completed
type: task
priority: normal
created_at: 2026-12-23T00:00:00Z
updated_at: 2026-12-26T21:00:00Z
---

## Context

The engine's String Res runs 12 invented resonators (ns4-pdnr).

## Higher Goal

Port what the firmware does, as a default-off switch checked against it.

## Acceptance Criteria

- [x] Find what String Res changes in the voices
- [x] `--firmware-piano-string-res`, default off, checked against ARM levels
- [x] Port `Piano String Res Level` (routine `0xC00C06D4`)
- [x] Check for a DSP-side sympathetic resonance (none that String Res switches or feeds)

## Out of Scope

Changing defaults.

## Summary of Changes

`NpnoLevel::voices_string_res`, `PianoLayer::firmware_string_res`, the render flag, research note and spec.

2026-12-26 sweep: left: `Piano String Res Level` now scales the partial voices of `--firmware-piano-resonance-voices` (`piano/resonance_voices/mod.rs`, D1579, PR #1579), but it was only run at 0 dB and no resonance test sets another level; the DSP-side sympathetic resonance is still unchecked ([piano-resonance-voices](../docs/research/piano-resonance-voices.md)).

2026-12-26 (later): the level law is ported in full into the opt-in resonance voices and checked against ARM words at -6 to 6 dB (`piano/resonance_voices/level.rs`, [piano-resonance-voices](../docs/research/piano-resonance-voices.md) s6): it includes the file byte `0x5CD` and -3 dB for Soft on a grand or upright. Left: the DSP-side check.

2026-12-26 web recordings ([web-recordings-piano-fx](../docs/research/web-recordings-piano-fx.md)): no recording isolates string resonance; links in s5.

2026-12-26 forum recordings ([forum-two-grands-reverb-smp](../docs/research/forum-two-grands-reverb-smp.md)): the String Res switch changes no band by 0.5 dB on this recording; not decidable.

2026-12-26 (later): `tools/arm_piano_string_res_dsp.py` on three sounds: on against off only the sample DSP's per voice words differ ([piano-string-res](../docs/research/piano-string-res.md) s6, PR #1726). The resonance voices stay opt-in (parts ASSUMED).
