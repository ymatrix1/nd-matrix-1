# Git workflow

- `main` is current state. Feature branches use `feat/`, `fix/`, `docs/`, `research/`, `chore/`, one concern each.
- Conventional Commits (`feat(organ): ...`, `docs(spec): ...`, `ci: ...`), subject ≤ 72 chars.
- Verify all checks locally before committing and pushing.
- Task / bean / PR descriptions use: **Context**, **Higher Goal**, **Acceptance Criteria**, **Out of Scope**, **Summary of Changes**.
- Never commit `.reference/` (large binary archives > 3 GB), `target/`, `.venv/`, or temporary build artifacts.
- GitHub account is `ymatrix1`.
- **DCO sign-off:** every commit carries `Signed-off-by:` (use `git commit -s`; [DCO 1.1](https://developercertificate.org)). CI runs `tools/check_dco.py` on PR commits. Never commit firmware bytes, disassembly, samples or vendor art ([D20](../../docs/decisions/D020-derived-values-only-no-firmware-bytes-in-the-repository.md), [D128](../../docs/decisions/D128-raw-firmware-artifacts-are-never-tracked-derived-data-is.md)). See [docs/LEGAL.md](../../docs/LEGAL.md).
- **Merging and CI:** a pull request whose current head has a passing review may be merged without waiting for its CI run. CI failures on `main` are fixed in batches. A known real test or check failure is still never merged over. Owner rule.
- **Standing approval of default sound changes:** a default sound change that is `VERIFIED` against the firmware, proven on the LLE and ships with an opt-out needs no case by case owner approval once its review passes. Conditions and limits: [D2026](../../docs/decisions/D2026-standing-approval-for-firmware-proven-sound-changes.md). Owner rule.
