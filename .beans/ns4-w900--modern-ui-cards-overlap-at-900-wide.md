---
# ns4-w900
title: Modern UI cards overlap at 900 wide
status: completed
type: bug
created_at: 2026-12-29T18:40:00Z
updated_at: 2026-12-29T22:00:00Z
---

Context: at 900 x 900 the Organ card content runs under the Piano card, the Effects card passes the window edge and `Var 1` covers the `MOD 1` label (`docs/img/gui/uic-now-rotary-900.png`).

Higher Goal: the two column layout fits every window from the 720 minimum up.

Acceptance Criteria:
- [x] A geometry test compares card and label boxes, not only control boxes, at 720, 900 and 1080 (fails first)
- [x] No card or label is covered at those widths

Out of Scope: large text sizes, covered by the existing rules.

## Summary of Changes

Below twice `BAY_MIN_WIDTH` plus the gutter, the Auto and 2x2 layouts show the sections as tabs (owner preference over one long column) (`cards_keep_their_gutter_in_a_narrow_window`).
