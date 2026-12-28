### D1923. Text size goes to 300 %, capped by the window above 140 %

- **Status:** proposed.
- **Context:** Issue #994: a host that does not scale its plugin window leaves a tiny UI on a high DPI screen, and the text size stopped at 140 %.
- **Decision:** `SCALE_RANGE` is 85 to 300 %. Above 140 % the applied zoom stops where the layout would get smaller than 720 x 520 points; the chosen value is kept and applies in a larger window. The top bar shows the zoom applied, `A-` steps down from it, and `A+` stops at the largest the window allows without lowering a larger stored value.
- **Why:** 300 % matches the largest usual Windows display scale. The cap keeps `A-` on screen, which matters in a plugin, where the Ctrl shortcuts belong to the host.
- **Alternatives:** Detect the host's DPI (D502 does on Windows; a host can still draw unscaled). Grow the window with `A+` (rejected by D1793: the screen size is not known on every platform).
- **Impact:** `modern_ui/shortcuts.rs`, `persist.rs`, the Settings slider, `docs/plugin-editor.md`.
