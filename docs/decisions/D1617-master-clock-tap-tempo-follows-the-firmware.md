### D1617. Master Clock tap tempo follows the firmware

- **Status:** accepted
- **Decided by:** the repository owner, 2026-12-26, in the orchestrating session: asked whether to merge PR 1616 and PR 1617 as default behaviour, answered "I approve #1616 and #1617" (translated from Portuguese).
- **Context:** the engine took a tempo from the second tap, used the last interval alone and allowed 300 BPM. The booted ARM makes a tempo on the fourth tap, averages the last four intervals and stops at 240 ([master-clock-tap](../research/master-clock-tap.md), `tools/arm_tap_tempo.py`).
- **Decision:** the engine pedal tap and the panel TAP follow that rule by default. `--legacy-tap-tempo` (and `--legacy-all`) restores the older behaviour. The 2 s restart gap stays `ASSUMED`.
- **Why:** the rule is read from the running firmware, not fitted.
- **Alternatives:** keep the old rule as the default with the firmware rule opt-in; change the restart gap too (rejected: its rule is not known).
- **Impact:** live tapping only. No render changes (`render_hash` byte identical before and after), so there are no before and after renders, and the D22 audio guards have nothing to measure.
