---
# ns4-gr1p
title: Layer fader cap stays opaque
status: completed
type: task
created_at: 2026-12-29T15:40:00Z
updated_at: 2026-12-29T15:40:00Z
---

Context: an inactive section is drawn at 42 % opacity, so the level bar showed through its fader cap. Owner: the cap is fully opaque, only the grip line is semi-transparent.

Higher Goal: fader caps look solid in every section state.

Acceptance Criteria:
- [x] Layer fader and drawbar caps are opaque in a faded section (test first)
- [x] Before and after screenshot

Out of Scope: the grip line itself (done on main), knobs.

Summary of Changes: `components/solid.rs` paints a cap with the section fade mixed into its colour; `fader.rs` and `drawbar.rs` use it.
