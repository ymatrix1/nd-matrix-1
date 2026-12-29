# Testing

- **Every code change ships tests in the same commit/PR.** New or changed behaviour (Rust or Python) gets a unit test that fails without the change. Docs-only changes are exempt.
- A bug fix starts with a test that reproduces the bug.
- **Every fix looks for siblings.** After finding the cause, search for the same pattern elsewhere (other engines, oscillator types, layers, screens, controls, file fields). Fix the ones that belong to the same concern in the same PR, with tests; open a bean for the rest. The PR description says what was searched and what was found, including "nothing else". Owner rule.
- No `#[ignore]`, `pytest.mark.skip`, or deleted tests to get green.
- A check that needs a firmware image or other local data returns early **through `nord_testskip::skip(reason)`** (Python: `testskip.skip`), never silently and never with its own print. `NS4_REQUIRE_IMAGES=1` turns each skip into a failure; `uv run python tools/run_gated_tests.py` runs everything that way and lists what was skipped and why (`--allow-skips` only counts).
- CI runs every suite listed in `AGENTS.md` ("Checks before pushing") and fails on any warning or test failure.
- **Enforced in CI by `tools/check_tests.py`** (job "Every source file has a unit test"). Per language, a source file is covered when:
  - Rust (`*.rs` under `crates/**/src/`): the same file has a `#[test]`. Declaration-only files (`lib.rs`: modules, re-exports, cfg attributes) and binary entrypoints (`src/bin/*.rs`) are exempt if their logic lives in tested library modules, or they include `#[test]` directly.
  - Python (`tools/**/*.py`): a test file (`tools/tests/test_*.py`) imports the module.
- **Ratchet:** `tools/test-baseline.txt` tracks any legacy uncovered files (currently **0**). The check fails on any new untested file or stale baseline entry.
