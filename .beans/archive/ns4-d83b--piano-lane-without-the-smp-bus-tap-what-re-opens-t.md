---
# ns4-d83b
title: 'Piano lane without the SMP bus tap: what re-opens the post-stage gates'
status: completed
type: task
priority: normal
created_at: 2026-12-20T13:35:08Z
updated_at: 2026-12-26T19:00:00Z
parent: ns4-tg1t
---

**Context**: Census row piano: the golden smp-key scenario is audible only with the SMP bus tap stand-in (BusTap on DM(0x9404E), ASSUMED) and the paced decode of D283; without the tap the ring closes after about 600 frames because the ARM's own post-recall settle job writes 0.0 to the four SMP post-stage gate words 0x9403E, 0x94042, 0x94046 and 0x9404A at ARM ticks 419 to 443 (golden-audio s22). Against the native render of Astoria Grand the LLE bus tap is 7.4 dB under at the SMP lane and 10.8 dB under at the host (held RMS), mean band shape error 6.4 dB, high band 9.6 dB lower. 155 factory programs have a piano layer.

**Higher Goal**: The piano lane sounds in the LLE without a bus tap, so its level and spectrum can be compared with the native piano path (D331, OQ20).

**Acceptance Criteria**
- [x] Find the firmware path that re-opens the four gate words after the settle job; record it in golden-audio. Result: none is needed, a closed gate is the filtered playing state (smp-gate-job s7).
- [x] smp-key without SMP_BUS_TAP holds the note for the whole key (peak per 250 frames within 3 dB of the tap run).
- [x] native minus LLE recorded for three piano programs of different families; compared with piano-level-decomposition.

**Out of Scope**: Changing the piano level default (OQ20, ns4-gf6r).

## Summary of Changes

The post stage gates are a filter bypass crossfade, so the LLE was silent because the IIR accelerator was off. With `NS4_LLE_IIR_ACCEL=1` the golden harness now reads the ring with no bus tap, and `smp-key` holds the note within 0.5 dB of the tap run ([smp-gate-job](../../docs/research/smp-gate-job.md) s7). Left for the owner: accelerator on by default.

2026-12-25: `lle_engine_run --smp-gates` is an opt-in stand-in for the firmware routing ([lle-mixed-program-piano](../../docs/research/lle-mixed-program-piano.md)). A MIDI Program Change does not reopen the gates. The criteria above stay open.

2026-12-26 sweep: left: the firmware path that re-opens the four gates, a tap-free `smp-key` hold, and native minus LLE on three piano programs. Only the `--smp-gates` stand-in exists (D1575).

2026-12-26: the re-opening path is found and recorded ([smp-gate-job](../../docs/research/smp-gate-job.md)): any sound change opens the gate and the same job closes it about 45 ms later. It does not hold a note, so criteria 1 (re-open after the settle job, for a key) to 3 stay open; the next step is what lets a later note through.

2026-12-26 (later): the third criterion is recorded from the 2026-12-25 post stage run ([smp-gate-job](../../docs/research/smp-gate-job.md) s5). The first two stay open.

2026-12-26 (audit of leftovers): re-run on the v1.66 images (`smp_gate_job` passes: open at the select, close about 1,100 ticks later, no write for the note). Criteria 1 and 2 stay open; no stand-in added beyond `--smp-gates`. Two explanations ruled out ([smp-gate-job](../../docs/research/smp-gate-job.md) s2a).

2026-12-26 (playing): pedals, controllers, pressure, bend and a second note do not reopen a closed gate, and the request `0xC00B0308` has no direct caller on the note path ([smp-gate-job](../../docs/research/smp-gate-job.md) s6). Criteria 1 and 2 stay open. Not tried: the panel keybed path (OQ52, not identified) and an SMP output that does not pass the post stage.
