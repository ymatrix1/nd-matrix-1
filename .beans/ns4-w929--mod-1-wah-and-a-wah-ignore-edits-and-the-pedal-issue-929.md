---
# ns4-w929
title: 'Issue 929: Mod 1 Wah / A-WAH ignore user edits and the Control Pedal'
status: in-progress
type: bug
priority: high
created_at: 2026-12-17T20:00:00Z
updated_at: 2026-12-26T08:00:00Z
---

## Context
Issue #929 (macOS arm64, standalone and AU): MOD 1 WAH and AutoWah give no wah on a bundle program (73 DarkFloydWah) and on factory A:62; CC 11 reaches Logic's Event List but the Ctrl Pedal morph indicator does not move. Evidence and causes: [D321](../docs/decisions/D321-a-loaded-programs-mod-1-follows-a-user-edit-the-ped-wah.md).

## Higher Goal
Mod 1 edits and pedals behave like the panel on a loaded program.

## Acceptance Criteria
- [x] Headless repro: factory A:62 (`kFx1Type` 6) differs from Mod 1 off and sweeps (zero-crossing rate 0.052 to 0.022); the bundle file is not local, so the type 9 program is synthesised in `engine::tests_wah_pedal`.
- [x] (a) PED wah follows CC 11 and the Triple Pedal Control function; the load sets PED for type 9 (test fails before).
- [x] (b) A user edit of Mod 1 type / rate / VARIATION / PED drops the raw words (GUI, `SetFxMod1`, plugin selectors).
- [ ] (c) Morph indicator in the AU. CC 11 reaches the engine on any unused channel in OmniSplit (`midi::tests::omni_split_takes_the_control_pedal_from_any_channel`). The indicator itself cannot move: `render_morph_ribbon` in `nord-gui/src/modern_ui/mod.rs` passes a literal `0.0` for Ctrl Pedal.
- [x] Hardware or ARM confirmation that PED follows the Control Pedal (`VERIFIED` on the ARM, `tools/arm_wah_ped.py`, [fx-wah-pump-pedal](../docs/research/fx-wah-pump-pedal.md)).

## Out of Scope
A-WAH law (`--mod-fx-laws`, D314); Global MIDI channel parameter in the plugin.

## Summary of Changes
See D321.

2026-12-26 sweep: left: (c) the reporter's Logic MIDI channel (issue #929 is open with no comments) and hardware or ARM confirmation that PED follows the Control Pedal.

2026-12-26 (W6): left: the indicator. Publish `morph_controllers.control_pedal` in `Telemetry` and pass it to the ribbon in place of the literal (the Mod Wheel entry reads UI state, so it does not follow hardware MIDI either; check it at the same time). Not done here because open PR #1427 edits `modern_ui/mod.rs`. The reporter's channel no longer matters in OmniSplit (changed by `449a76ea`). Colour gap of the factory Wah programs: [wah-colour-gap](../docs/research/wah-colour-gap.md).
