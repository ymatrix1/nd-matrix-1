---
# ns4-lla8
title: 'Host edge: DAC word, rate, analog level'
status: in-progress
type: task
priority: normal
created_at: 2026-11-28T19:41:19Z
updated_at: 2026-12-31T00:00:00Z
parent: ns4-lle1
---

## Context
Audit rows A08 of [`docs/research/lle-assumptions-audit.md`](../docs/research/lle-assumptions-audit.md).

The host buffer holds the FX master floats (negated sum times `g`, float full scale 0.4995) at the DSP frame rate (`runner/fx_run.rs:66,67,82,83`, `runner/audio_bus.rs:230-232`, `docs/specs/lle-engine.md`). The DAC word is `fix(clip(2 x, 0.999)) * 2^31` (VERIFIED run, `docs/research/piano-receiver-scale.md:16-19`), so the host float is half the DAC fraction and unclipped. There is no resampling to the host rate and no analog stage. `DM(0xB6518)` is 0 in the image and set by the ARM. OQ20 keeps `2^31` as the SMP receiver full scale `ASSUMED`. `hardware-and-dac-analysis.md` names a CS4392, `hardware-architecture.md` a PCM1791A.

## Higher Goal
No `ASSUMED` tag is left on a constant the LLE output depends on where firmware, a public datasheet, a local recording or a hardware measurement can settle it, so the LLE output matches the real keyboard (epic `ns4-lle1`, audit [`docs/research/lle-assumptions-audit.md`](../docs/research/lle-assumptions-audit.md)).

## Acceptance Criteria
- [x] The host edge applies the VERIFIED DAC conversion (or documents why not); a test pins `0x40000000` for 0.25, `0xCCCCCCC0` for -0.2 and `0x7FDF3B80` at the clip
- [x] A resampler from 43,402.34 Hz to the host rate with a stated filter and error bound
- [x] The ARM master level writer (`piano-receiver-scale.md` s5) reaches `DM(0xB6518)` in the engine; the level at defaults is documented
- [x] The DAC part is identified from a board photo; dBu per DAC fraction is measured with a calibrated input, or listed in `docs/OPEN-QUESTIONS.md`
- [ ] OQ20 `2^31` is retagged or kept with the new evidence
- [x] Every tag touched is changed in the doc comment next to the item and mirrored in its spec in the same PR (`.agents/rules/provenance-in-code.md`); what stays unresolved moves to `docs/OPEN-QUESTIONS.md`
- [x] The row is removed from the audit note, or its target tag is recorded there

## Out of Scope
The HLE `MasterBus`. Host-rate conversion in the plugin beyond the resampler.

2026-12-26 sweep: left: all criteria. The host buffer is still not resampled (`crates/nord-lle/src/engine.rs`, [lle-engine](../docs/specs/lle-engine.md)); dBu per DAC fraction needs a calibrated measurement on the unit.

2026-12-26 (W13): boxes 1 and 2 done in `crates/nord-lle` (`block.rs` `dac_sample`, `resample.rs`, spec [lle-engine](../docs/specs/lle-engine.md)); they apply to `process_block`, the offline `host()` buffer is unchanged.

2026-12-26 (clock session): box 3. The Master Level pot is logical input 0 of the real ARM0 host (`nord-lle::panel_analog`), which sends `(v / 127)^2` to `(path 2, comm 0, 0x282D9460)`, FX core 1 `DM(0xB6518)` (`crates/nord-lle/tests/panel_analog_fw.rs`, run on v1.66); the same message un-mutes FX1 ([lle4-live-audio](../docs/research/lle4-live-audio.md) s1). There is no power-up default: the word is 0 until a volume event, and on hardware it follows the knob position; the golden run injects 127 (1.0). Box 4: DAC part and dBu listed in OQ45 e. Box 5: OQ20 `2^31` stays `ASSUMED`; no new evidence.

2026-12-29: mirrored `DM(0xB6518)` (Master Level pot), open DAC part / dBu (OQ45 e) and `OQ20` `2^31` (`ASSUMED`) in [lle-engine](../docs/specs/lle-engine.md) and updated audit row A08 in [lle-assumptions-audit](../docs/research/lle-assumptions-audit.md). Only hardware items (DAC part, calibrated dBu, OQ20 `2^31` evidence) remain open.

## Triage 2026-12-29

State at main `48c07c6b`: partial. DAC part and dBu, OQ20 2^31, tag mirroring, audit row A08.

2026-12-31: the DAC part is read from the package marking: CS4392-KZZ at `U81` and `U82` ([mainboard-photo-analysis](../docs/research/mainboard-photo-analysis.md)), so the PCM1791A reading is withdrawn. dBu per DAC fraction stays listed in OQ45 e; OQ20 `2^31` stays `ASSUMED`. `fx/master.rs` still names PCM1791A in a doc comment (docs-only change here).
