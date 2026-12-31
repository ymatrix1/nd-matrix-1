---
# ns4-e1ek
title: Fix arm_boot.py subscribed_ids over-read past +0xC8
status: todo
type: bug
created_at: 2026-12-29T22:45:30Z
updated_at: 2026-12-29T22:45:30Z
---

## Context

In `docs/research/arm-probe-scripts-v168.md` s2, `tools/arm_boot.py layer` reported 109 subscribed edit ids on OS v1.66 vs 110 on OS v1.68 (adding `0x364 0x365 0x366 0x368 0x36c` and dropping `0x363 0x369 0x36a 0x36b`). In `docs/research/os-1-68-compat.md` s3, we verified that `tools/arm_boot.py::subscribed_ids` defaults to `limit=0x400`, which reads past the subscription bitmap into `layer + 0xC8` / `+0xCC` (heap pointers `0x900358e0`, `0x900364e0`) and `layer + 0xD0` (a vtable pointer: `0xC027AE08` in v1.66 vs `0xC027B170` in v1.68, shifted by `+0x368`). With `limit=0x320` (before `+0xC8`), both OS versions subscribe to the exact same 77 edit ids (last `0x265`; `+0xC0` and `+0xC4` are 0).

## Higher Goal

Keep the ARM probe harness accurate across OS versions so relocated vtable or heap pointers are not misreported as OS behaviour differences.

## Acceptance Criteria

- [ ] Change `subscribed_ids` default `limit` in `tools/arm_boot.py` so it stops before `layer + 0xC8` (e.g. `0x320`).
- [ ] Add or update a unit test covering the bounded read so pointer words past `+0xC8` are never returned as subscribed ids.
- [ ] Update `docs/research/arm-probe-scripts-v168.md` s2 and follow-ups if appropriate.
- [ ] All checks pass (`uv run pytest`, `uv run ruff check tools/`, `python tools/check_tests.py`).

## Out of Scope

- Changing any Rust product code or other `arm_*.py` scripts.
- Explaining the four unmapped `arm_sy_*` scripts.

## Summary of Changes

Pending (research-only bean).
