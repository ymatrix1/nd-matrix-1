---
# ns4-pdnr
title: 'Piano pedal noise and string resonance: what the firmware does'
status: in-progress
type: task
priority: normal
created_at: 2026-12-23T00:00:00Z
updated_at: 2026-12-29T01:00:00Z
---

## Context

`piano.rs` makes pedal noise from random noise and string resonance from 12 resonators. Both are invented.

## Higher Goal

Port what the firmware does, as default-off switches checked against it.

## Acceptance Criteria

- [x] Say whether pedal noise is recorded in the `.npno` files
- [x] Read how the firmware stores both menu levels
- [x] Find the pedal event caller
- [ ] Obtain the pedal noise companion files
- [x] Establish what plays string resonance
- [ ] Port each as a default-off switch

## Out of Scope

Changing the current defaults.

## Summary of Changes

Research note `docs/research/piano-pedal-noise-resonance.md` and OQ91. No code.

2026-12-24: string resonance is partly covered by `ns4-strr`: it found what String Res changes in the voices and added `--firmware-piano-string-res` (default off). The `Piano String Res Level` port and the DSP-side check stay open there.

2026-12-26 sweep: left: the `.npdl` pedal files and the caller of `0xC00BAAB4` (OQ91), and a pedal noise port. String resonance is extra sample voices from ARM job `0xC00AE174` ([piano-resonance-voices](../docs/research/piano-resonance-voices.md)), ported default off (D1579, PR #1579); the DSP-side check is tracked in `ns4-strr`.

2026-12-26 (later): the caller of `0xC00BAAB4` is the event type `0x28` branch of `0xC00C8740`, fed by the sustain handler `0xC00D468C` from `CC64` codes ([piano-pedal-noise-resonance](../docs/research/piano-pedal-noise-resonance.md) s3). Left: the `.npdl` files and the port.

2026-12-26 web recordings ([web-recordings-piano-fx](../docs/research/web-recordings-piano-fx.md)): no recording isolates pedal noise; links in s5.

2026-12-26 forum recordings ([forum-two-grands-reverb-smp](../docs/research/forum-two-grands-reverb-smp.md)): on five clean pedal presses the recording falls 3 dB at 25 to 60 Hz and the default modelled noise rises 22 dB.

2026-12-26 (later): string resonance is ported (D1579) and has no DSP side ([piano-string-res](../docs/research/piano-string-res.md) s6). The pedal noise port waits for a `.npdl` file (D1726a); no public source. Blocked on the owner or anyone with an instrument.

2026-12-26 library demos ([library-demos-harpsichord-pedal](../docs/research/library-demos-harpsichord-pedal.md)): 57 grand and upright demos hold no usable pedal event (one unattributable low thud); no page mentions pedal noise.

2026-12-27 (D1907, PR #1907): in the opt-in resonance voices a held key's release moves the struck key's voices over 100 ms (gains and time VERIFIED, `tools/arm_piano_resonance_voices.py`); the move is linear (disassembly at `0xC00B5C98`, [piano-resonance-voices](../docs/research/piano-resonance-voices.md) s8; the tool does not check the shape). The damper and sostenuto lift behaviour and the struck key's release are ASSUMED; left: add those scenarios to the tool. The rebuild at pedal up and the reuse of quiet voices are not ported.

2026-12-27 (D1924, PR #1924): the voices of strikes under the damper pedal build at the lift. The tool now also checks the damper and sostenuto lifts and the struck key's release, so those parts of the D1907 note above are VERIFIED. Left: reuse of quiet voices, whether a sounding voice decays at its rate word, the pedal noise port.

2026-12-27 (D1935): resonance voice gain corrected (12 dB) and compared with the LLE. Left before a default: the walk order and reuse rule.
2026-12-27: fixed the pedal lift pre-decay word from D1924 (stroke record 0x2E halved, not the table rate); the factory test had skipped locally.

## Triage 2026-12-29

State at main `48c07c6b`: blocked: hardware or recording. .npdl files and a firmware pedal noise port (D1726a); resonance voice walk order.
