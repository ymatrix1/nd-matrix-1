### D1814. One section per tab for the Modern UI

- **Status:** rejected
- **Decided by:** the owner (2026-12-27, relayed by the orchestrating session): improve the current UI, do not redo it
- **Context:** The owner asked for every control of the instrument in a better, modern layout that fits a 14 inch screen. The current 2x2 view already scrolls at 1512x945.
- **Decision:** A Perform tab plus one tab per section, an always visible mixer rail, Shift functions as visible controls ([modern-layout](../specs/modern-layout.md)).
- **Why:** One section at a time has room for all of its controls at a readable size.
- **Alternatives:** Add the controls to the 2x2 cards (scrolls more with every control). Copy the hardware panel (rejected by the owner).
- **Impact:** The shell of `modern_ui` changes before the remaining sections get their controls.
