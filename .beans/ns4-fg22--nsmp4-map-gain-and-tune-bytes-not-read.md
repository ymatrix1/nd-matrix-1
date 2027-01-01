---
# ns4-fg22
title: 'Sample map: per-key value and section gains of `.nsmp4` are not read'
status: in-progress
type: task
priority: high
created_at: 2026-12-27T04:00:00Z
updated_at: 2026-12-29T16:25:00Z
---

## Context
[Note](../docs/research/file-feature-gaps.md): a 24-bit per-key value that looks like a gain (83 sounds, 49 programs; ASSUMED), a signed triple (4 sounds) and other map values (up to 67 sounds) are ignored.

## Higher Goal
Sample sounds have the level balance the file stores.

## Acceptance Criteria
- [ ] Meaning confirmed on the ARM
- [ ] Read and applied, or recorded as unused

## Out of Scope
Sty velocity fields, peaking EQ (ns4-sq7e); changing default Unison voice gains/detunes without a dedicated opt-in LLE comparison.

## Summary of Changes
- Added read-only `SampleMapGains` parser in `crates/nord-core/src/cbin/sample.rs` (attached as `Nsmp4Instrument::map_gains`, gated on `\0map` version 21) with `test_parse_map_gains_reads_key_values_and_section_fields`, `test_map_gains_version_gate_and_wiring`, and firmware-gated `test_map_gains_arm_offsets_v166`.
- Corrected `0x520` destination offset to `sample_obj + 0x298` (`strd [r5, #-8]` with `r5 = obj + 0x2A0` at `0xC01D89D0`), `section_507` to unsigned `u8` (`ldrb` at `0xC01E55CC`), and noted that `0x513..0x516` and `0x520` are not read in the Unison voice builder (`0xC01E54BC..0xC01E595C`).
- Updated `crates/nord-core/src/cbin/sample_unison.rs` `CENTRE_AT` doc comment for `0x517` (`+0x2C8`), `0x51A` (`+0x2D0`), `0x51D` (`+0x2D8`), and `0x520` (`+0x298`).
- Updated `crates/nord-tools/src/synth_usage/sample_facts.rs` struct literal.
- Updated `docs/specs/cbin-and-presets.md` section 5.3 with the verified OS v1.66 ARM loader offsets and Unison voice builder readers.
- Confirmed `+0x7D0` has only 3 direct refs in `0xC01C0000..0xC01F5000` (init, load, `memset` clear) and 0 literal pool hits; default audio is unchanged.

## Triage 2026-12-29

State at main `d8a26f510`: loader offsets verified by `test_map_gains_arm_offsets_v166`; Unison voice builder reads `0x506`, `0x507` (unsigned), `0x508..0x50F`, `0x510..0x512`, `0x517`, `0x51A`, `0x51D`, and `0x523`, while `0x513..0x516` and `0x520` (`+0x298`) are not read there and `+0x7D0` is unread in `0xC01C0000..0xC01F5000`. Factory census of all 195 `.nsmp4` files confirms `0x517/0x51A/0x520` are constant `0x804DD` (`-6 dB`) while `0x50A` (`15` in 186, `20/0/30` in 9) and `0x50C` (`40` in 182, `30/50/0/60` in 13) match `synth/sample_unison.rs` `DETUNE_2_CENTS = 0.573` and `DETUNE_3_CENTS = 1.525`. Bean stays open until consumers of `0x513..0x516`, `0x520`, and `+0x7D0` are confirmed and the remaining fields are applied or recorded as unused.

## Sample level (2026-12-30)

The header gain times the gain of the sounding key set the level of a sample note on the LLE; the stroke gain does not ([sample-map-gain](../docs/research/sample-map-gain.md)). Ported as the opt-in `--sample-map-gain`; the sample path's absolute level is still open (bean `ns4-slvl`).
