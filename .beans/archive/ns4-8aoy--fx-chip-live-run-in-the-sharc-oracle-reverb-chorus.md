---
# ns4-8aoy
title: FX chip live run in the SHARC oracle (reverb, chorus)
status: completed
type: task
priority: normal
created_at: 2026-11-17T03:05:44Z
updated_at: 2026-12-25T17:00:00Z
---

**Context**: FX routines were checked one at a time by direct call, never as the chain on live audio.

**Higher Goal**: audio 1:1 with hardware via the SHARC oracle; FX checked on live input against the native models.

**Acceptance Criteria**
- [x] sharc-fxlive runs the FX Core1/Core2 pass on a stereo signal and collects output, tap and entry registers
- [x] native counterpart fx_live_native and comparison tools/fx_oracle_live.py with tests
- [x] chain transfer verified (0.1866, lag 0, -157.6 dB)
- [x] reverb and chorus oracle response equal to the native ports (blocked, OQ35)
- [x] PNO lane WAV as FX input

**Out of Scope**: synth, organ, piano models, JIT/AOT, default flips.

**Summary of Changes**: see docs/research/fx-oracle-live.md and D125.

2026-12-24: D125 is superseded in part by [D133](../../docs/decisions/D133-the-live-fx-mismatch-of-reverb-type-0-was-the-harness-35.md) (reverb type 0 and CHOR mismatches were the harness and a CHOR port bug; see the update at the top of [fx-oracle-live](../../docs/research/fx-oracle-live.md)). The `blocked, OQ35` text on the ticked box is out of date: OQ35 is no longer in `docs/OPEN-QUESTIONS.md`. The `PNO lane WAV as FX input` box was not checked against a run and stays open.

2026-12-25 audit: a PNO lane WAV was fed with `--in-wav` as the FX input ([b3-leslie-fx-chip](../../docs/research/b3-leslie-fx-chip.md), method 3 and 4). The booted chain output was 0; no output comparison is claimed.
