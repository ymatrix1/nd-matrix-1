### D1756. CI keeps only the newest pending `main` run

- **Status:** proposed 2026-12-26 (PR #1756).
- **Decided by:** agent, asked by the orchestrating session; owner to confirm.
- **Context:** Every push to `main` started its own CI run of up to 10 jobs. On 2026-12-26 20:19 UTC 20 jobs of the account ran and 145 were queued.
- **Decision:** (1) `main` pushes share one concurrency group without `cancel-in-progress`: a started run finishes, and a newer push cancels the older pending run. `v*` tags, manual runs and re-runs keep their own group. (2) `tools/ci_changes.py main` diffs from the newest ancestor with a successful `main` push run, not from the previous tip; without one it runs everything.
- **Why:** A burst of merges then costs at most one running and one waiting `main` run. The wider diff keeps the macOS jobs for changes whose own run was cancelled. A tag on such a commit finds no passed job and runs its jobs.
- **Alternatives:** keep one run per commit (the backlog stays); `cancel-in-progress` on `main` (a steady stream of merges would never finish a run); diff from the previous tip (skips macOS for a cancelled push); a paid plan with more concurrent jobs.
- **Impact:** `.github/workflows/ci.yml`, `tools/ci_changes.py` and tests, `docs/RELEASING.md`, `docs/specs/verification.md`, `AGENTS.md`. Not every `main` commit gets a result. Replaces the rejected alternative "cancelling superseded `main` runs" of [D1249](D1249-faster-releases-less-macos-and-lighter-tag-ci.md) for pending runs only.
