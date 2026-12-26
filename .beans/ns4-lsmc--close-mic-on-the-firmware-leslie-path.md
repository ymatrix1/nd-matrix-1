---
# ns4-lsmc
title: 'Close Mic on the firmware Leslie path'
status: completed
type: bug
created_at: 2026-12-26T04:30:00Z
updated_at: 2026-12-26T04:30:00Z
---

## Context
`--leslie firmware` ignored Close Mic: the port never wrote the two Mic Distance words the ARM writes.

## Higher Goal
The firmware rotary follows the panel as the hardware does.

## Acceptance Criteria
- [x] ARM writes reproduced (`tools/arm_leslie_mic.py`)
- [x] Port word for word with the oracle with the words set
- [x] Spec and research note updated

## Out of Scope
- Importing Close Mic from a program file
- The native rotary's Close Mic model

## Summary of Changes
`FwLeslie::set_close_mic`, wired from the organ layer; oracle golden `CLOSE`.
