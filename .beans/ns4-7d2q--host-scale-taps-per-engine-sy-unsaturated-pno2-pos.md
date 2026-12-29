---
# ns4-7d2q
title: Host-scale taps per engine (SY unsaturated, PNO2 post gain, SMP program level, layer B)
status: in-progress
type: task
created_at: 2026-12-07T19:34:32Z
updated_at: 2026-12-29T01:00:00Z
---

**Context**
Chain tap census rerun (PR 871, docs/research/chain-tap-census.md, audio-remaining row 24).

**Higher Goal**
Close the census gap causes.

**Acceptance Criteria**
- [ ] Causes 1, 3, 6, 7, 10. SY ring reads -19.3 dBFS on 64 of 83 programs; PNO2 window corr 0.08 with native. Brief: docs/research/chain-tap-census-followups.md
- [x] Cause per program, opt-in fix or research note, census rerun

**Out of Scope**
Default flips without the owner's OK.

**Summary of Changes**
First result (docs/research/host-scale-taps.md): the layer level (firmware (v/127)^2 x key zone gain) applied to the PNO core 2, SMP and SY taps does not make any of them host scale (SD 4 to 11 dB, corr 0.0 to 0.5); `tools/census_level_law.py` repeats the test. No new harness tap yet: SY (not saturated: the voice is stalled, step word 0, blocked on the pitch entry, OQ22), FX post-gain bus behind PNO core 2 and the SMP bus tap per layer are the next steps (one session each).

Second result: opt-in `program_rank_chain.py --bus-layers` (SMP layer bus tap, `tools/smp_bus_levels.py`), pilot on 12 programs in docs/research/host-scale-taps.md s2b: layer A bus RMS median gap -0.3 dB in DAC terms, SD 2.8 dB; layer B needs a two-layer bind (the harness binds one piano layer). Full 152-program run not done. NB: a `sharc-live` built before D235 has no `B` command and hangs the harness for 600 s; build from this branch.

Third result: `--piano-bind-b` probe (note s2c): both piano layers bind and both send law-ok descriptors, but both use directory index 28271, and the flash holds one image: layer B bus needs a distinct index per sound plus a multi-image SmpFlash in sharc-live.

Layer B bus: blocked on ns4-veju (FFS mount does not yet reach a firmware-driven piano load); rec11 28271 is the unmounted file system value, not a stub input.

2026-12-26 sweep: left: both criteria (no tap is host scale, full `--bus-layers` census not run). `ns4-veju` is still open, though its D313 note says select now works, so recheck the layer B blocker.

2026-12-26 (W16): the host-scale test on the census host buffer ([host-scale-taps](../docs/research/host-scale-taps.md) section 4): sample and organ sets are within the bounds, synth and piano are not. `--bus-layers` was not run; both boxes stay open.

2026-12-26 (LLE session): the layer A bus census is run (150 programs, [host-scale-taps](../docs/research/host-scale-taps.md) s5): piano-only SD 3.5 dB, correlation 0.59, so not host scale. Left: a cause per program for the wide cases, layer B (a directory index per sound), the SY and PNO core 2 taps.

2026-12-27: full ring-tap census rerun over all 384 programs (0 failed) and a cause per program ([host-scale-taps](../docs/research/host-scale-taps.md) section 6). Criterion 2 is met.

- Criterion 1 stays open: causes 6 (longer arp hold, opt-in) and 7 (verdict per program: 6 quiet on the firmware, 10 native quieter) are answered. Left: 1 (PNO 2 window: corr 0.18, needs a live FX unit), 3 (layer bus, section 5: SD in bounds, corr under 0.7), 10 (Unclocked Pad still silent in the chain harness).
- Found by the rerun: cause 9 (wavetable programs at +14 dBFS) was an SHARC emulator fault, fixed earlier in `86bfa004a`.

## Triage 2026-12-29

State at main `48c07c6b`: partial. PNO 2 window, layer bus correlation, Unclocked Pad silent in the chain harness.
