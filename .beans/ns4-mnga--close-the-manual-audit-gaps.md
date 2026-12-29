---
# ns4-mnga
title: 'Close the gaps of the manual v1.6X audit'
status: todo
type: epic
priority: high
created_at: 2026-12-27T03:30:00Z
updated_at: 2026-12-29T01:00:00Z
---

## Context
[manual-audit-2026-12-27](../docs/research/manual-audit-2026-12-27.md): 1,346 behaviours; 486 tested, 109 untested, 589 partial, 129 missing, 33 hardware only. A second reading found 8 overstated `tested` rows without auditing all of them. The row list and its CI check are PR 1834.

## Higher Goal
Every behaviour in the manual works and has a test.

## Acceptance Criteria
- [x] PR 1830 (Store whole program) and PR 1834 (matrix and CI check) merged (both merged 2026-12-27)
- [ ] Missing rows: one child bean per chapter, then closed
- [ ] Partial rows: the same
- [ ] Untested rows get a test
- [ ] `tested` rows confirmed to cover their behaviour

## Out of Scope
Rows that need the physical instrument.

## Summary of Changes

## Handover (2026-12-27, non-synth chapters)

State: every non-synth chapter has had its first PR. Each child bean lists its open rows and why.

| Chapter | PR | State when written |
|---|---|---|
| Program | #1890 | merged |
| Effects | #1891 | merged; unmerged minor fixes on branch `fix/manual-effects-gaps` (LAYER FX OFF forgets the amp model or filter; weak citations) |
| Getting started | #1909 | review pass |
| Organ | #1919 | review pass |
| Piano | #1922 | review pass |
| Extern | #1929 | review pass |
| Introduction | #1931 | review pass |
| Overview | #1936 | no verdict yet |
| Appendices | #1877 | findings addressed, awaiting review |
| MIDI | #1879 | findings addressed, awaiting review |
| Menus | #1880 | fixing review findings; owner confirms Memory Protect On |

Next steps:
- Review and merge. The open PRs overlap in `docs/manual-features.tsv`, specs and `modern_ui`: merge `main` into each and re-run the checks.
- Not started: a second pass over CC / NRPN, Store, Live Mode, Split, Num Pad, Prog View, preset browsing, Morph assign, Extern parameters and untested rows.
- Preset browsing and saving in the standalone (owner report on v0.1.19) was moved to an `agy` dispatcher.
- Sample Editor rows (M03-03, M65-01 to M65-06) are left out: they need a new tool, for the owner to decide.

Commands: run "Checks before pushing" in `AGENTS.md`. Give each worktree its own `CARGO_TARGET_DIR` and log files; shared ones served stale binaries and mixed logs. Rows left: `python3 tools/check_manual_features.py`.

## Triage 2026-12-29

State at main `48c07c6b`: partial. Epic: all 11 manual children open.
