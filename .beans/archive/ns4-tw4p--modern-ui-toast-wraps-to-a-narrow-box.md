---
# ns4-tw4p
title: 'Modern UI toast wraps to a narrow box'
status: completed
type: bug
priority: normal
created_at: 2026-12-27T18:30:00Z
updated_at: 2026-12-27T18:30:00Z
---

## Context
The owner saw `Please wait...` in a toast wrapped over four lines, a few letters each. An `egui::Area` wraps its content at the width it had last frame, so a message longer than the previous one stayed narrow.

## Higher Goal
Messages in the Modern UI are readable.

## Acceptance Criteria
- [x] A longer message after a short one stays on one line
- [x] A very long message wraps inside the screen

## Out of Scope
Toast lifetime and triggers.

## Summary of Changes
The toast moved to `modern_ui/toast.rs` and sets its own maximum width (420 pt, or the window less its margins). Two unit tests.
