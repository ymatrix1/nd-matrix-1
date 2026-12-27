### D1834. A matrix holds the status of every manual behaviour

- **Status:** accepted 2026-12-27
- **Decided by:** the owner, approving the recommended list of blocked work.
- **Context:** There was no list to say which behaviours of the manual v1.6X are implemented.
- **Decision:** `docs/manual-features.tsv` has one row per behaviour; `tools/check_manual_features.py` runs in CI. A change that adds, fixes or removes a behaviour updates its row in the same PR.
- **Why:** A row that cites a test or file fails CI when that goes away.
- **Alternatives:** A prose audit only (rejected: it goes stale). Tagging tests with manual pages (rejected: it cannot list what is missing).
- **Impact:** `.github/workflows/ci.yml`, `AGENTS.md` checks list. The check proves a cited test exists, not that it covers the behaviour.
