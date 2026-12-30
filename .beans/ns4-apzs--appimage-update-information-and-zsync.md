---
# ns4-apzs
title: AppImage update information and .zsync in the release
status: completed
type: task
created_at: 2026-12-30T00:00:00Z
updated_at: 2026-12-30T00:00:00Z
---

## Context
The AppImage catalog test passed on v0.1.21 and suggested update information in the AppImage.

## Higher Goal
AppImage update tools can find and fetch the next release.

## Acceptance Criteria
- [x] `appimagetool` gets the `gh-releases-zsync` update information
- [x] The `.zsync` and its `.sha256` are published beside the AppImage
- [x] The build and the draft check fail without the `.zsync`
- [x] Tests in `tools/tests` and docs

## Out of Scope
The app's own updater; creating a tag or release.

## Summary of Changes
`tools/release_installers.py`, `.github/workflows/release.yml`, `docs/RELEASING.md`, `docs/specs/app-updater.md`.
