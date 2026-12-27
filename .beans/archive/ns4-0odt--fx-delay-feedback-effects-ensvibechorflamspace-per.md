---
# ns4-0odt
title: 'FX: delay feedback effects (ENS/VIBE/CHOR/FLAM/SPACE) per manual; stereo chorus in delay path'
status: completed
type: task
priority: normal
created_at: 2026-11-12T03:26:33Z
updated_at: 2026-12-23T16:00:00Z
parent: ns4-trkb
---

## Context
Manual p.50-51: feedback effects ENS/VIBE/CHOR = Mod 2 counterparts (CHOR variation = vintage pedal, lush stereo widening); FLAM = ping-pong with 20/40 ms L/R offset; SPACE = diffusion 50/100% wet. Our delay has one modulated-feedback mode. Hardware Jazz Guitar II width 0.96 vs emulator 0.16 (docs/research/hardware-audio-reference-fx.md).

## Acceptance Criteria
- [x] Stereo decorrelating chorus in the delay feedback path (CHOR/VIBE/ENS)
- [x] FLAM and SPACE implemented per manual
- Band-wise width against a hardware clip: not done, dropped from this bean (no keyboard; the firmware and the LLE are the reference).
- [x] Constants tagged per provenance rule

## Out of Scope
Exact SHARC algorithms (not in the firmware image).


- [x] Delay feedback effects implemented per manual (structure); parameters ASSUMED. Width gap NOT explained by them (see research doc).

## Progress 2026-11-18
Progress (D163, `docs/research/program-ranking-fx.md`): the delay ports (`delay_laws`, `delay_time`) stay opt-in; they are in `FirmwareFx::PARITY` and carry the gap of 2 of the worst 20 programs together with other groups. The delay has no oracle chain and no hardware clip (D136), so it is not flipped.

(2026-12-23: no open PR or session covers this; text not re-audited.)

2026-12-26: the firmware stages of `ENS`, `VIBE`, `CHOR` and `SPACE` are the default (D1592); `FLAM` stays opt-in (`--fx-delay-fb-flam`, OQ92). The structures ticked above remain for `FLAM`, on organ layers and behind the four `--legacy-delay-fb-*` opt-outs. The band width criterion needs the hardware clip and stays open.

2026-12-26: nothing left that code or the LLE can settle. The band width criterion needs a hardware clip and `FLAM`'s channel offset is OQ92. Owner only: provide a clip or drop the criterion.

## Summary of Changes

Closed 2026-12-26 on the orchestrator's request to port what the firmware shows. It is ported: the ARM links one stage per effect after the delay, on the delay's own buffer. `ENS`, `VIBE`, `CHOR` and `SPACE` are default ([D1592](../../docs/decisions/D1592-delay-feedback-effects-default.md), opt-outs `--legacy-delay-fb-<name>`); `FLAM` is ported and opt-in (`--fx-delay-fb-flam`) until its channel order is settled (OQ92). The stereo chorus in the delay path is the `CHOR` stage. Organ layers without an installed stage keep the engine effect.
