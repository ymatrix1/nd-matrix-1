---
# ns4-6fbu
title: 'Repository settings: required checks and description'
status: in-progress
type: task
priority: normal
created_at: 2026-11-23T16:00:00Z
updated_at: 2026-12-29T01:00:00Z
parent: ns4-9wq1
---

## Context
DCO (D232), the firmware ratchet (D128), the copyleft gate and third-party notices (D233, D238) run in CI but are not required status checks, so a PR can merge while a job is missing or cancelled. The repository description still says "Open-source", which contradicts the PolyForm Noncommercial license (D231).

## Higher Goal
Branch protection enforces the legal gates, and public metadata matches the license.

## Acceptance Criteria
- [ ] Branch protection on `main` requires: Rust DSP & CBIN Core (ubuntu, windows, macos), Python Tools & Unit-Test Ratchet, DCO sign-off on PR commits, No copyleft crate in the shipped plugin tree, Third-party license notices are complete
- [ ] Repository description says "Source-available (non-commercial)" instead of "Open-source"
- [x] Repository license field on GitHub shows the PolyForm license (or "Other")

## Out of Scope
CI cost changes for macOS runners.

2026-12-24: since this was written, `.github/workflows/ci.yml` gained the `CI result` job and `AGENTS.md` says to require only that check if branch protection is enabled, which differs from the list in the first criterion. The repository description on GitHub still starts with `Open-source`.

2026-12-26 sweep: left (owner, GitHub settings): `gh api` shows `main` is not protected and has no ruleset, and the description still starts with `Open-source`. Decide whether protection requires only `CI result` (AGENTS.md) instead of the list in the first criterion.

2026-12-26 sweep 2 (`main` @ `9cdbb32f`): **Blocked: owner.** GitHub settings: main is unprotected with no ruleset and the description still starts with Open-source (checked with gh api); owner also to choose CI result only or the listed checks.

## Triage 2026-12-29

State at main `48c07c6b`: blocked: owner. Protect main and fix the repository description.
