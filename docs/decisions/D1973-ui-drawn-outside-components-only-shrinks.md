### D1973. UI drawn outside the shared components only shrinks

- **Status:** proposed
- **Decided by:** not yet
- **Context:** The owner asked that the whole UI be built from components, so that a style preset is easy to make (translated from Portuguese). The component library exists (#1829), but 47 files still draw raw `egui` widgets or use literal colours and sizes.
- **Decision:** `tools/check_ui_components.py` runs in CI with a per-file baseline that may only shrink. `components/` and `theme/` are exempt. The work ends when the baseline is empty. No new component set: the existing one is extended.
- **Why:** A ratchet lets the migration go area by area while nothing new bypasses the components.
- **Alternatives:** Migrate everything in one pull request (conflicts with all open UI work, hard to review). Review by eye (does not hold).
- **Impact:** A change that adds a raw widget, a literal colour or a literal size outside the components fails CI. Open UI branches have to pass the check once this is merged. Gap list and plan: [ui-components](../specs/ui-components.md).
