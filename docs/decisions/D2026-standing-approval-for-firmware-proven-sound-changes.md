### D2026. Standing approval for firmware-proven default sound changes

- **Status:** accepted 2026-12-29
- **Decided by:** the repo owner, in the orchestrating session, 2026-12-29. Quoted, translated into English: "I approve: release at once the default sound changes that follow the firmware and have proof on the LLE (like 1982), with an option to go back to the old behaviour." The owner then answered yes to adding the conditions the review of pull request 2026 asked for.
- **Context:** [D22](D022-opt-in-firmware-paths-in-nord-core-defaults-change-only-when.md) and [D136](D136-firmware-validated-paths-become-the-default-unless-a.md) ask for the owner's explicit OK for a flip that no hardware clip covers. Proven fixes waited one by one for that answer.
- **Decision:** a default sound change needs no case by case owner approval when all of these hold, and its review passes:
  1. The algorithm and the preset or ARM mapping into it are both `VERIFIED` (D22 conditions 1 and 2).
  2. It is proven on the LLE by a committed, reproducible check.
  3. It ships with a legacy opt-out.
  4. The pull request re-baselines `render_hash` (D22 condition 3), sweeps the 384 factory programs before and after, and gives the 17 clip guard numbers or says that it was not run.
  5. No program or clip gets worse against the LLE or the firmware without an explanation and a fix. Otherwise the change stays opt-in.
- **Relation to D22 and D136:** this is the explicit OK those ask for where no clip exists, given in advance. A change that makes a hardware clip worse, or that the owner vetoed by ear, stays opt-in (D136 cases 3 and 4). `ASSUMED` or `EMPIRICAL` parts and screen changes still ask the owner.
- **Why:** the owner wants the default to follow the firmware without a question per change.
- **Alternatives:** keep asking per change (slow); approve on "follows the firmware" alone (rejected: looser than D22).
- **Impact:** process only. This pull request changes no sound.
