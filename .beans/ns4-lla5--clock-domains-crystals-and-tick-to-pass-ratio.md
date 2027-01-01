---
# ns4-lla5
title: 'Clock domains: crystals and tick to pass ratio'
status: in-progress
type: task
priority: normal
created_at: 2026-11-28T19:41:19Z
updated_at: 2026-12-31T00:00:00Z
parent: ns4-lle1
---

## Context
Audit rows A05 of [`docs/research/lle-assumptions-audit.md`](../docs/research/lle-assumptions-audit.md).

Passes per ARM tick are `1,388,875 / 1,536,000` (`crates/nord-lle/src/clock.rs:10-19`): a 24 MHz ARM timer input (tick 24 kHz) against a DSP frame rate `F = 44.444 MHz / 1024` and 2 frames per pass (`runner/system.rs:12,24,26`). `F` and the 24 kHz tick are `VERIFIED` in firmware (`docs/research/dsp-frame-rate.md` s1, `arm-tick-timers.md` s1); the crystals are not read (`dsp-frame-rate.md` s4, `arm-tick-timers.md` s5). `docs/research/hardware-architecture.md:24,53-58` still lists a 24.576 MHz crystal and 48 kHz. The two clocks are independent, so the long-run ratio is a hardware property. The host buffer is at `F` with no resampling.

## Higher Goal
No `ASSUMED` tag is left on a constant the LLE output depends on where firmware, a public datasheet, a local recording or a hardware measurement can settle it, so the LLE output matches the real keyboard (epic `ns4-lle1`, audit [`docs/research/lle-assumptions-audit.md`](../docs/research/lle-assumptions-audit.md)).

## Acceptance Criteria
- [ ] Crystal markings of the ARM and audio clocks are read from board photos or measured; the result corrects `hardware-architecture.md` or is listed open
- [ ] `F` is checked with the pitch of a held tone in an existing hardware clip (about 0.1 cent over 10 s) and recorded
- [ ] The ARM tick against wall time is measured from the arpeggiator step period in the hardware arp video (`docs/research/data/arp-video-onsets.json`), with the error
- [ ] `clock.rs:10-19`, `system.rs:12,24,26`, `tools/arm_dsp_link.py` are retagged: `F` VERIFIED with its source, frames per pass VERIFIED for the PNO lane pair (`pno-full-pass.md` s1), the crystal ratio EMPIRICAL or ASSUMED with a bound
- [x] A decision on drift between the two clocks is recorded (nominal ratio or not)
- [x] Every tag touched is changed in the doc comment next to the item and mirrored in its spec in the same PR (`.agents/rules/provenance-in-code.md`); what stays unresolved moves to `docs/OPEN-QUESTIONS.md`
- [x] The row is removed from the audit note, or its target tag is recorded there

## Out of Scope
The HLE sample rate. Resampling to the host rate (`ns4-lla8`).

2026-12-26 sweep: left: all criteria. `clock.rs` still tags the ratio inputs `ASSUMED` ([lle-assumption-audit](../docs/research/lle-assumption-audit.md) A05 added a cross-check test only); crystals, the pitch check of `F`, the arp-video tick measurement and the drift decision are open.

2026-12-26 web hunt: only Stage 3 board photos were found, no crystal frequency readable ([synth-recordings-web-hunt](../docs/research/synth-recordings-web-hunt.md) s3.3). Left: all criteria.

2026-12-26: NS4, NP4 and NS3 board photos checked: no marking read with confidence ([pc-bean-items](../docs/research/pc-bean-items.md) s3; see [more-recordings](../docs/research/more-recordings.md) for the low-confidence `24.00x`). `hardware-architecture.md` is not corrected.

## Summary of Changes
2026-12-26: `clock.rs` tags each input of the ratio; D1709 keeps the nominal ratio; `F` bounded on the board to 500 ppm by the arp video (`tools/arp_clock.py`). The audit's plan to get the ARM tick from that video does not work: the program runs on the Master Clock word of PNO core 1.

Open: box 1 (no board photo of the crystals in the repository), box 2 (needs a held tone clip for 0.1 cent; 0.9 cent is reached by the arp video), box 3 (needs a recording with MST CLK off), box 4 (`clock.rs` and `arm_dsp_link.py` retagged; `F` and frames per pass done, the crystal ratio stays `ASSUMED` without a measured bound).

2026-12-26, box 2: measured on two official EP Classics demos against a render of the same samples (`tools/demo_pitch.py`, [audio-clock](../docs/research/audio-clock.md) s10): within 2 cent, not the 0.1 cent asked, so the box stays open.

2026-12-27, what needs no new data is done: `python tools/arp_clock.py` rerun (+202 ppm, half spread 200 ppm); `clock.rs` frames per pass aligned to the EMPIRICAL tag of `audio_clock.rs` (box 4 asks VERIFIED: it needs a test that repeats the PNO lane run); `CLKIN` kept `ASSUMED` (D1888). Still open, and needing hardware: box 1 (crystal markings), box 2 (a held tone recording good to 0.1 cent), box 3 (an arpeggio with MST CLK off), box 4 (a bound on the ARM crystal).

2026-12-29: `pass_phase_checks::pno_core_1_writes_two_distinct_frames_per_pass` (under `NS4_LLE_DIR`) now repeats the PNO core 1 Vox run and checks that `DM(0xB015B)` emits two distinct stereo frames per pass; `FRAMES_PER_PASS` upgraded to `VERIFIED` for PNO core 1 in `audio_clock.rs` and `clock.rs`. Still open (hardware/recordings): box 1 (crystal markings), box 2 (0.1 cent held tone), box 3 (MST CLK off arpeggio), box 4 (ARM crystal bound).

## Triage 2026-12-29

State at main `48c07c6b`: blocked: hardware or recording. Crystals, pitch check, MST CLK off arpeggio.

2026-12-31: new photos give no frequency: `Y2` reads `B1IBL` (owner) or `8118L`, low confidence, `Y1` (below the `AM1705`) seen in earlier photos, marking unreadable ([mainboard-photo-analysis](../docs/research/mainboard-photo-analysis.md)). Box 1 stays open; `CLKIN` stays `ASSUMED`.
