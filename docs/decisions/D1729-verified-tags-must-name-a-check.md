### D1729. A VERIFIED tag must name a check that exists; existing violations sit in a shrink-only baseline

- **Status:** proposed
- **Decided by:** pending owner review (task brief 2026-12-26: "how do we make sure a VERIFIED tag is never false?")
- **Context:** `docs/research/verified-tag-audit.md` checked the tags by hand; CI did not look at them. At `3332c278`, 1157 of 1958 VERIFIED comment blocks name no existing test function or `tools/` script.
- **Decision:** `tools/check_verified.py` runs in the `python` CI job. A block passes with a test function name, an existing `tools/` script, or a place on or in a `#[test]`. A cited script or `tests::name` that does not exist fails. `tools/verified-baseline.txt` lists the violations (`path :: item :: problem`) and may only shrink, checked against the base commit on pull requests.
- **Why:** a tag with no check cannot be re-verified, and a renamed or deleted check silently leaves its tag behind. The check is a few seconds, offline and deterministic.
- **Alternatives:** fix all 1157 first (large diff that collides with the running re-audit); require a structured `check:` field (rewrites every tag); accept a research note or a test file name as a check (weaker: neither says which assertion holds the value).
- **Impact:** proves only that a check exists. It does not prove that the check runs (image-gated tests skip), passes or compares against firmware evidence. A new VERIFIED tag without a named check fails CI.
