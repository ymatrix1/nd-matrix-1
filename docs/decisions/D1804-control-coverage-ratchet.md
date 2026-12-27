### D1804. Ratchet the hardware controls without a Modern UI binding
- **Status:** proposed
- **Decided by:** pending (the owner)
- **Context:** The inventory bindings (`engine:`, `ui:`, host ids) stayed `Bound` after the classic panel was removed, so they no longer show that a user can reach a control. The owner asked for every control of the instrument (2026-12-27).
- **Decision:** A test requires each control, menu item, Synth dial cell and known inventory gap to have either a line naming its Modern UI site or a line in `tools/control-baseline.txt`. The baseline may only shrink.
- **Why:** The site check is cheap, needs no change to the widgets, and merges cleanly between the per-section changes.
- **Alternatives:** Widgets register their inventory id at paint time and a headless test collects them (stronger proof, but touches every bay while several GUI changes are open). Trust the inventory binding (did not catch the 220 open controls).
- **Impact:** A new or moved control updates `crates/nord-gui/data/modern_controls.tsv`. The test does not prove behaviour; each control keeps its own test.
