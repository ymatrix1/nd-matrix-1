---
# ns4-tb2r
title: 'Top bar: one row with the badge alone, even second row'
status: completed
type: task
created_at: 2026-12-29T22:00:00Z
updated_at: 2026-12-30T00:00:00Z
---

Context: the top bar went to two rows sooner than needed, and on the second row three groups sat on the left with the output on the right. Owner: the groups would look better separated equally.

Higher Goal: a top bar that looks deliberately spaced at every width.

Acceptance Criteria:
- [x] One row with the brand as its badge alone where the words do not fit
- [x] The gaps between the groups of the second row match within 1 point (`the_second_row_spaces_its_groups_evenly`, failed first)
- [x] Before and after screenshots

Out of Scope: spacing of the single row (a variant is pictured in `docs/img/gui/topbar-spacing-one-row.png`).

## Summary of Changes

`shell/top_bar.rs`: `second_row` shares the free width between clock, layout, text size and output.
