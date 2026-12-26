---
# ns4-87q2
title: LLE synth layer gain, pan and FX path (Boxxx layer A)
status: completed
type: task
priority: normal
tags:
    - lle
    - synth
created_at: 2026-12-20T18:03:09Z
updated_at: 2026-12-26T03:00:00Z
---

## Context
D341 made the Boxxx synth voice peak in the LLE, but the level and spectrum were not comparable with the oracle and the hardware because of an assumed missing layer gain, pan and FX send.

## Higher Goal
LLE parity of the synth layers with the native core and the hardware, so the LLE can serve as oracle for Boxxx (A:28).

## Acceptance Criteria
- [x] Find where layer gain, pan and FX send are applied and what the harness lacks (research note, addresses, reproduce commands)
- [x] Implement what is missing behind opt-in flags with tests (unrouted-write dump, `tools/lle_layer_probe.py`; no gain or pan stand-in needed)
- [x] Compare layer A level and spectrum LLE vs native vs hardware clip with a reproducible command, report what matches and what does not
- [x] Tag constants, update spec, ROADMAP, decision D343 (renumber on merge)
- [x] Program cutoff and envelope words: boot log captured on a blank EEPROM hid them; `arm_bulk_tables.py capture --eeprom` fixes it (layer A peak 40 Hz)
- [x] Level parity with layers B, C, arp and piano in the LLE run: measured, parity not reached (layer C is 4 dB off against A; the piano runs apart and is summed), [lle-layer-level-parity](../docs/research/lle-layer-level-parity.md)
- [x] Piano in the same LLE run as the synth layers: opt-in gate stand-in `--smp-gates` ([lle-mixed-program-piano](../docs/research/lle-mixed-program-piano.md))

## Out of Scope
Native core changes, default render changes, a cutoff or envelope word stand-in.

## Summary of Changes
Layer gain VERIFIED as firmware FX1; no layer pan in the program record; the program cutoff and envelope words were absent from a blank-EEPROM boot log (capture with `--eeprom`: layer A peak 40 Hz). `--dump-msgs` writes `unrouted-CHIP-coreK.msgs`; `tools/lle_layer_probe.py`; docs/research/lle-synth-layer-gain-path.md.

2026-12-24: `lle_layer_solo` and `tools/lle_layer_parity.py` measure Boxxx layer by layer. Synth A, B, C and their arpeggiators run together on the firmware routing (the solo runs add up within 0.4 dB); the piano needs the assumed routing and bus tap.

2026-12-25: the SMP ring was silent because the ARM settle job closes the post stage gates. With `--smp-gates` every layer of Boxxx and four other mixed programs sounds in one run; solo runs add up within 1.3 dB. The real reopening path stays with `ns4-d83b`.

2026-12-26: closed. Rechecked on `main` at `5a650d32` (Boxxx, `lle_layer_parity.py run --mixed-piano`, 24,000 ticks, note off 16,000): the dry LLE level of the whole program differs from the power sum of its solo layers by -0.01 dB, piano -37.4 dB. Without the gate stand-in the SMP ring (`smp:0xB2000:40`) peaks at 0.000000. The firmware gate path stays with `ns4-d83b`.
