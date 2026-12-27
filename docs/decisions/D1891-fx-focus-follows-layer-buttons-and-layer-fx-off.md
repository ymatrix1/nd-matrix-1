### D1891. The FX focus follows the layer buttons, and Shift + Org is LAYER FX OFF
- **Status:** accepted 2026-12-27
- **Decided by:** Claude, working bean ns4-mfxg (manual-backed UI behaviour; review of PR 1891)
- **Context:** The manual (p.48) moves the FX focus with the layer buttons and puts LAYER FX OFF on Shift + the Organ FX FOCUS button. The Modern UI bay has focus tabs that also stand for the GLOBAL and GROUP modes (`fx_modes.rs`).
- **Decision:** A layer letter press moves the focus on the `Org`, `Pno` and `Syn` tabs. On `Glb`, `Grp P` and `Grp S` the tab stays and only the layer in focus is remembered. Shift + click on `Org` turns every unit of every layer off, removes TO ROTARY and ends GLOBAL and GROUP, as `Stage4Engine::all_fx_off` does.
- **Why:** Leaving a mode tab ends its mode, so a layer press would silently drop GLOBAL or GROUP. The gesture needs no new widget and matches the panel.
- **Alternatives:** Follow on every tab (drops modes). A separate "FX Off" chip (more width in a header that PR 1833 aligns). A new engine command for an undo step (needs a plugin mapping; the per-unit edits already reach the host parameters).
- **Impact:** UI only; no audio default changes. LAYER FX OFF is not an undo step.
