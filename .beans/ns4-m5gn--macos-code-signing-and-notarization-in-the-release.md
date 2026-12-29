---
# ns4-m5gn
title: macOS code signing and notarization in the release workflow
status: in-progress
type: task
priority: normal
created_at: 2026-12-27T00:00:00Z
updated_at: 2026-12-29T01:00:00Z
---

## Context

macOS builds are unsigned, so Gatekeeper blocks them. The owner approved adding signing.

## Higher Goal

A macOS user can install a release without clearing the quarantine flag.

## Acceptance Criteria

- [x] Release behaves as before while the secrets are absent
- [x] Programs, plugins, app, `.dmg` and `.pkg` are signed and notarized when they are present (unit tests with stubbed Apple tools)
- [x] No secret or certificate is committed
- [ ] Owner sets the seven secrets and a dry run is verified on a Mac

## Out of Scope

Windows Authenticode; updater signature verification (TD-36); tags or releases.

## Summary of Changes

`tools/macos_sign.py`, hooks in `tools/release_installers.py`, steps in `release.yml`, `docs/RELEASING.md`.

## Triage 2026-12-29

State at main `48c07c6b`: blocked: owner. Apple secrets and a verified dry run on a Mac.
