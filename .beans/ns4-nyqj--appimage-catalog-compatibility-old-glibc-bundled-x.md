---
# ns4-nyqj
title: 'AppImage catalog compatibility: old glibc, bundled xkbcommon, catalog file name'
status: in-progress
type: task
created_at: 2026-11-24T23:30:12Z
updated_at: 2026-12-29T01:00:00Z
parent: ns4-9wq1
---

## Context
The AppImage catalog (appimage.github.io, PR 12432) tested `nd-matrix-1-v0.1.4-linux-x86_64.AppImage` and failed it: (1) it needs glibc 2.39 (built on `ubuntu-24.04`; the test runs on the oldest supported LTS, 22.04); (2) `Library libxkbcommon-x11.so could not be loaded` and the app exits before a window; (3) the name contains "linux" and a "v" prefix (catalog rule: `<name>-<version>-<arch>.AppImage`).

## Higher Goal
The AppImage runs on any current Linux distribution and is listed in the AppImage catalog.

## Acceptance Criteria
- [x] Linux release job builds on `ubuntu-22.04` (glibc 2.35)
- [x] `libxkbcommon`, `libxkbcommon-x11` and `libxcb-xkb` are bundled in `usr/lib` with their Debian copyright files in `usr/share/doc/nd-matrix-1/bundled-libs/`; `AppRun` sets `LD_LIBRARY_PATH`
- [x] AppImage asset is named `nd-matrix-1-<version>-x86_64.AppImage` (no "linux", no "v")
- [x] Unit tests for the bundling, the name and the workflow runner; decision D248
- [ ] Owner: release a version with the fix (0.1.5 already shipped without it), then comment `/retest` on appimage.github.io PR 12432
- [x] Verified on a bare Ubuntu 22.04 host with Xvfb (not possible on the Windows dev machine: do it in the release run or a Linux box)

## Out of Scope
The `.deb` dependency list, other distros' catalogs, bundling glibc.

## Summary of Changes
See D248 in `docs/DECISIONS.md`: `tools/release_bundle_libs.py` (new), `tools/release_installers.py`, `.github/workflows/release.yml`, `docs/RELEASING.md`.

2026-12-24: `.github/workflows/release.yml` builds Linux on `ubuntu-22.04` and releases up to `v0.1.17` are published after `0.1.5`. The `/retest` comment and the bare-host run are not verified.

2026-12-26 sweep: left: `/retest` on appimage.github.io PR 12432 (owner; that repository was not readable from this session) and a bare Ubuntu 22.04 Xvfb run (`release.yml` has no such step).

2026-12-26: the published `nd-matrix-1-0.1.18-x86_64.AppImage` (SHA-256 checked against its release file) ran in a fresh `ubuntu:22.04` container (glibc 2.35) under Xvfb with `--appimage-extract-and-run` (no FUSE in the container). With `xvfb` and `xauth` (`--no-install-recommends`) it needed three more distro packages: `libasound2`, `libxcursor1`, `libxi6`. Then the window opened, drew the setup dialog and the keyboard (checked by framebuffer screenshot) and ran until the 30 s timeout with no panic; `--cli` also ran. Audio and MIDI reported that there is no device, as expected. The three libraries are not bundled: a desktop Ubuntu has them, a server or container image may not. Left: the owner's `/retest` (first acceptance box; a release with the fix exists).

2026-12-26 sweep 2 (`main` @ `9cdbb32f`): **Blocked: owner.** Owner comments /retest on appimage.github.io PR 12432.

## Triage 2026-12-29

State at main `48c07c6b`: blocked: owner. Comment /retest on appimage.github.io PR 12432.
