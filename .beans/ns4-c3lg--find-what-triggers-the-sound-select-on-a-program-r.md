---
# ns4-c3lg
title: Find what triggers the sound select on a program recall (OQ49)
status: completed
type: task
priority: normal
created_at: 2026-11-29T06:03:58Z
updated_at: 2026-11-29T08:21:56Z
parent: ns4-lle1
blocked_by:
    - ns4-gqyu
---



## Context

`bind_library` calls the loader `0xC00C0444` and select `0xC00AAA58` itself. In the Rust boot with a recalled program the firmware never calls them (0 calls, [a52-end-to-end](docs/research/a52-end-to-end.md) s3), and the lookups it makes arrive with storage `0x901CD960`, not the sound volume. The callers of select are not decoded ([piano-sound-load](docs/research/piano-sound-load.md) s2).

## Higher Goal

A program recall binds its sound without the harness calling select, so any piano program renders through the exact LLE.

## Acceptance Criteria

- [x] Decode the callers of `0xC00AAA58` and of the loader dispatch `0xC00C0444` (static, then a counter run)
- [x] Identify the storage medium and firmware filesystem model from the manual/disassembly; capture the firmware's own lookup/read return values on boot's storage
- [x] Record that recall does not bind on its own and specify the missing runtime Flash filesystem input
- [x] OQ49 updated and still open for unavailable filesystem image/trigger evidence; `docs/research/a52-library-bind.md` s3 rewritten

## Out of Scope

- Rendering audio (see the SMP bean).

## Summary of Changes

- Added bounded ARM return-register capture at the real lookup/read epilogues and probe counters for all three static callers of `0xC00AAA58`.
- On the A:52 boot with no served library: 16 lookup calls and 18 file reads all returned `r0 = 0`; all three callers, select, loader dispatch, and binder were never entered. The sound pool stayed at 120 unloaded objects.
- Static decoding found two object-update callback callers and a per-layer program-application caller. The service manual confirms piano samples and OS are stored in mainboard Flash U27-U34 and uploaded via USB; firmware has a FAT-like cluster-chain reader. The runtime Flash image/directory layout is missing from this harness, and the event/state that enters select remains open.
- Updated OQ49, `a52-library-bind.md` s3, `piano-sound-load.md`, and `a52-end-to-end.md`.
- Fixed Windows installer-test portability exposed by the required suite: filter `LICENSE*` matches to files and gate POSIX-only behavior checks. Added a regression test.
- Full checks passed: fmt, clippy, workspace tests (including the new ARM hook test), Ruff check/format, pytest (3,059 passed, 21 skipped), and source coverage (2,140 files checked).
