### D1842. Draft pull requests run no CI job

- **Status:** accepted
- **Decided by:** the repo owner, 2026-12-27, asked "Shall I open a PR so CI does not run on draft pull requests?": "OK, you can make the changes" (translated from Portuguese).
- **Context:** about 200 workflow runs were queued, against a limit of 20 concurrent jobs on a free account. Most open pull requests are drafts.
- **Decision:** every job of `ci.yml` is skipped on a draft pull request. `ready_for_review` starts the run and `converted_to_draft` cancels one in flight. `main`, tags and manual runs are unchanged.
- **Why:** reviews, not per pull request CI, gate merges today, and `main` is checked in batches. Standard runners are free on a public repository, so the cost of a draft run is queue time.
- **Alternatives:** other runner providers (Blacksmith serves organisations only; CircleCI needs a second pipeline); a paid plan for 40 concurrent jobs; keeping the cheap jobs on drafts, which still occupies runners.
- **Impact:** a draft shows no checks. A pull request merged right after leaving draft may merge before its run finishes, as happens today with queued runs.
