### D1926. A saved UI style is a built-in base plus overrides, in its own file

- **Status:** accepted.
- **Decided by:** the owner, on the screenshots (2026-12-28, approval relayed by the orchestrating session). The default style stays `current`.
- **Context:** The owner asked that the UI support custom presets (2026-12-27, translated from Portuguese), read as UI style presets.
- **Decision:** A saved style names a built-in base and overrides eight colours, the three finishes, rounding and label face. Styles are in `ui_styles.json`; only the chosen name is in `modern_ui.json`.
- **Why:** A base keeps every token defined when the skin gains fields. A separate file means a bad style cannot take the other preferences with it.
- **Alternatives:** Store every token (rejected: breaks when tokens are added). Keep styles inside `modern_ui.json` (rejected: one bad entry fails the whole file). Store the style in the DAW project (rejected: it is a user preference, not part of the sound).
- **Impact:** `theme/skin/`, Settings > Appearance, `docs/specs/gui-audio.md`.
