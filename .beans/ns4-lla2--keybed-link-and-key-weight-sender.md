---
# ns4-lla2
title: 'Keybed link and key/weight sender'
status: in-progress
type: task
priority: high
created_at: 2026-11-28T19:41:19Z
updated_at: 2026-12-29T01:00:00Z
parent: ns4-lle1
---

## Context
Audit rows A02 of [`docs/research/lle-assumptions-audit.md`](../docs/research/lle-assumptions-audit.md).

The engine renders silence: after a NoteOn on UART2 PNO core 1 gets 42 housekeeping messages and no key flag or weight word (`docs/research/lle-engine-run.md`, Silence bisect 5), while the Python key path sends 126 (1 key) and 907 (8 keys) messages (`docs/research/org-system-run.md` s2). `Arm0` only models UART2 MIDI as input. The register values it serves are `ASSUMED`: 16550 `LSR` `0x60`/`0x61`, `IIR` `0x01`/`0x04` (`crates/nord-arm/src/machine/uart.rs:9,13`), CS2 "present" `0x80` (`panel.rs:11,16`), pressed key reads 0 (`tools/arm_keys.py:21,63`). The standalone PNO oracle uses a hand-made Vox weight map `note - 24`, weight 1 and level `DM(0x95B42)` 1.0 (`tools/pno_full_pass.py:34`, `docs/research/pno-full-pass.md:17,72,118`). Open since OQ19.

## Higher Goal
No `ASSUMED` tag is left on a constant the LLE output depends on where firmware, a public datasheet, a local recording or a hardware measurement can settle it, so the LLE output matches the real keyboard (epic `ns4-lle1`, audit [`docs/research/lle-assumptions-audit.md`](../docs/research/lle-assumptions-audit.md)).

## Acceptance Criteria
- [x] (premise corrected, see Summary) The keybed consumer (ring consumer `0xC01CE7D8`, UART2 ISR `0x80000434` in OS v1.66), its packet format and the sender of the key flag and weight words are identified; addresses and formats (no firmware bytes) are written to `docs/research/`
- [ ] `Arm0` accepts key events through that path; a NoteOn gives the same DSP word set as the 126 and 907 message captures for 1 and 8 keys (unit tests on synthetic fixtures plus a documented command on the real image)
- [x] The Vox weight map, weight and level words of `pno_full_pass.py` are replaced by what the ARM sends, or kept with the measured difference
- [x] `uart.rs`, `panel.rs`, `arm_keys.py` status and polarity tags are changed with the TI UART table and the ISR's own reads as the check
- [x] `lle_engine_run` with a NoteOn shows non-zero PNO core 1 output, or the next blocker is named in `lle-engine-run.md` (blocker named: unbound piano sound `[core+4]==0`, inherited from `keydown-paths.md` s4 and ASSUMED, not re-verified here)
- [x] Optional: logic analyzer capture of the keybed UART for packet timing and velocity encoding, or listed open
- [x] Every tag touched is changed in the doc comment next to the item and mirrored in its spec in the same PR (`.agents/rules/provenance-in-code.md`); what stays unresolved moves to `docs/OPEN-QUESTIONS.md`
- [x] The row is removed from the audit note, or its target tag is recorded there

## Summary of Changes (2026-11-28, PR for D271)

- Premise corrected: UART2 is the 31250 baud MIDI input with a full MIDI parser (`0xC008D448`), not the keybed link; one UART is set up on the board; the panel scan and the strap ISR are not the keybed ([keybed-link](../docs/research/keybed-link.md) F1 to F9). The keybed peripheral and the velocity source are not found, so the first, second and third criteria are not met; the 126 / 907 against 42 message gap is not a link effect (note-on adds no message in either input timing; the piano sound is unbound).
- `tools/arm_keybed_link.py` (+ tests) reproduces the UART2 set-up, the note-on-zero release velocity `0x40` and the keyboard strings. `nord_lle::keybed` (`InputMode::{Instant, Paced}`, `PacedHost`, `UartPacer`), `lle_engine_run --input-mode`, `arm-keybed-link` compare the two timings by counters: same 15,323 messages, words and order.
- D271 (proposed), OQ52 (hardware capture list), audit row A02, `lle-io.md`, `lle-engine-run.md` updated.
- Next: bind a piano sound or enable the zones and re-run `arm-keybed-link` for the velocity and pedal words; decode the reader of the keybed calibration storage.

## Summary of Changes (2026-12-21, D370)

- UART2 key model: the parser found reads plain MIDI; no other UART2 consumer was found (ASSUMED absent elsewhere); added the opt-in `NS4_LLE_KEYS` (note, velocity, ticks) for golden runs and recorded the firmware's key-down posts at velocities 32, 64, 100, 127 on one piano and one organ sound (one note, 3,000 ticks; EMPIRICAL): [lle-keybed-uart2](../docs/research/lle-keybed-uart2.md).
- Re-run 2026-12-21 in the cloud after merging `origin/main` (`--velocity` flag, D371 flash opt-in): digests and post counts reproduced; sweep over 9 velocities; `--velocity` and `NS4_LLE_KEYS` give equal digests (same UART2 route); the two level words give 0.20 dB per unit against 0.24 for the audio RMS (OQ20 M2), so they do not account for the audio slope.
- Still open: the real keybed signal source (OQ52, hardware capture); the stroke record words; a run with `NS4_LLE_FLASH_IMAGE` and `NS4_LLE_KEYS` together.

## Out of Scope
Audio equality with a hardware clip. Velocity curves. OLED and LED telemetry. Panel key map (`ns4-lle6`).

2026-12-26 sweep: left: criteria 1, 2, 3 and 8. The keybed peripheral and velocity source are unknown (OQ52); they need a hardware capture.

2026-12-27: with the captured B3 program a UART2 NoteOn adds the capture's words: one key 123 of 123 identical (the other 3 of 126 are periodic), eight keys 907 messages with 749 identical and 157 with other values ([lla2-note-words](../docs/research/lla2-note-words.md), `tools/lle_msg_compare.py`). Criterion 2 stays unticked: the eight key values are not identical and the difference is not decoded. The keybed criteria are unchanged.

## Summary of Changes (2026-12-27, keybed found)

- PRU1 scans the keybed (8 lines, 5 row bytes, EMIFA CS3 `0x62004000`) and copies the contacts to ARM SRAM `0x8000F840`; the ARM computes velocity from the contact times ([keybed-pru1](../docs/research/keybed-pru1.md)). The ring consumer and ISR named in criterion 1 are the MIDI input; the keybed consumer is `0xC0093C00`.
- `nord_arm::machine::keybed` runs the firmware's PRU1 program (interpreter moved to `nord_arm::pru`); `Arm0` strikes channel 1 notes on it (`lle_engine_run --keybed`, opt-in).
- Criterion 2 stays unticked: one key is identical to the 126 capture (123 + 3 periodic); eight keys give 907 messages with 714 equal values (MIDI route: 749) and 9 words the capture does not have. The values follow the order in which notes start.
- Criterion 3: kept, with the difference measured ([keybed-pru1](../docs/research/keybed-pru1.md) s6).
- Open: OQ52 (real key timings, 96 kHz scan event, release law, 88 keys).

## Triage 2026-12-29

State at main `48c07c6b`: partial. Eight key DSP words differ from the capture; OQ52.
