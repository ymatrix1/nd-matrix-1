### D1916. UI styles are design-token options until the owner picks one

- **Status:** accepted.
- **Decided by:** the owner, on the screenshots (2026-12-28, approval relayed by the orchestrating session). The default style stays `current`.
- **Context:** the owner asked for UI style options (2026-12-27): the interface does not look professional enough. The owner also asked to improve the existing UI, not to redo it.
- **Decision:** A visual style is a `Skin` (`modern_ui/theme/skin.rs`): palette, knob, LED and card finish, radius factor, button padding and label face. The shipped look is `current` and stays the default. Four options are selectable with `--ui-style`.
- **Why:** The owner can compare real screenshots and try each live without a change to the default. One layout and one set of widgets serve every style.
- **Alternatives:** A redesign per style (rejected: the owner asked to keep the UI). A compile-time feature per style (rejected: no live comparison). A Settings entry now (deferred until a style is picked).
- **Impact:** Widgets read colours through `theme::` accessors. Screenshots: [ui-style-options](../research/ui-style-options.md).
