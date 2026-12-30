---
# ns4-sf03
title: 'Show .npno variant_label (0x88..0xA8) in nord-gui piano display'
status: todo
type: task
priority: low
created_at: 2026-12-29T17:05:00Z
updated_at: 2026-12-29T17:05:00Z
---

## Context
Follow-up to `ns4-fg25` (PR #2019, merged). `NpnoInstrument::variant_label` (`0x88..0xA8`, non-empty in 30 of 38 factory `.npno` files, e.g. `1978 Stage Mk1`, `Stw B`, `YaS6`, `200A`) and `full_display_name()` are parsed and displayed in `ns4 inspect`, but the GUI OLED panel still shows only `PianoLabel::row_text()`.

## Higher Goal
Users see the full piano model variant label in the GUI without breaking OLED layout or truncation.

## Acceptance Criteria
- [ ] Design how `variant_label` fits alongside `PianoLabel::row_text()` (secondary line, tooltip, or library browser)
- [ ] Implement with unit tests in `nord-gui`
- [ ] Attach before and after screenshots at 2x scale to the PR

## Out of Scope
`.npno` header table DSP semantics (tracked in `ns4-fg25`).

## Summary of Changes
None yet.
