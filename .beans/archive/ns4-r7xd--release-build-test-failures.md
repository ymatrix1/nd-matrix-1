---
# ns4-r7xd
title: 'Release-only test failures: drive words by 1 ulp, stale Windows golden pins'
status: completed
type: bug
priority: normal
created_at: 2026-12-27T02:00:00Z
updated_at: 2026-12-27T02:00:00Z
---

## Context
CI tests run in debug builds, so two release-build failures stayed unseen: an exact float compare in `fw_voice_drive`, and the synth, organ and piano SHA-256 pins of `golden_render` under `NS4_GOLDEN_EXACT=1`.

## Higher Goal
The opt-in exact golden check is usable on Linux again.

## Acceptance Criteria
- [x] Both tests pass in a release build on Linux x86_64.
- [x] The change that moved the pins is explained: none; a Linux build of the recording commit (ddecbe2a5) gives the new values.

## Out of Scope
Recording Windows or macOS values; running release tests in CI.

## Summary of Changes
Tolerance of 2 epsilon in the drive word test. Synth, organ and piano pins re-recorded on Linux x86_64 release, like engine, fx and the whole-render hash.
