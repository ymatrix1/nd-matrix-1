### D1745. A test that lacks local data reports a skip through one helper; a strict mode fails it

- **Status:** proposed
- **Decided by:** pending owner review (task brief 2026-12-26: "how do we make sure a VERIFIED tag is never false?")
- **Context:** `docs/research/verified-tag-audit.md` section 5: tests that need a firmware image or the factory bank returned early and passed, mostly silently. Running with the images had already shown failures CI could not see.
- **Decision:** every such return calls `nord_testskip::skip(reason)` (Python `testskip.skip`). It writes `SKIPPED: <test> (<file>:<line>): <reason>` to the stderr handle and to `NS4_SKIP_LOG`; with `NS4_REQUIRE_IMAGES=1` it fails the test. `tools/run_gated_tests.py` runs the suite and lists the skips. CI stays lenient.
- **Why:** a skip that looks like a pass lets a `VERIFIED` tag cite a check that never ran. CI cannot have the images (D20, D128), so the machine that has them needs a mode where nothing is skipped quietly.
- **Alternatives:** `#[ignore]` (forbidden by testing.md, and hides the test instead of the reason); a cargo feature per data set (a second build, and no runtime reason); a custom test harness (all 182 test binaries would change).
- **Impact:** new dependency-free workspace crate used by dev-dependencies only. Strict mode needs every data variable, both OS versions included. A new silent early return is not detected by any check; review must catch it (testing.md).
