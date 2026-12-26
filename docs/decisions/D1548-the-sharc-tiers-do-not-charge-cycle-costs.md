### D1548. The SHARC JIT, uop and AOT tiers do not charge the opt-in cycle costs; a core with the flag set runs in the interpreter

- **Status:** proposed 2026-12-24 (bean `ns4-f8ya`); merging the PR accepts it.
- **Decided by:** open: the owner.
- **Context:** [D278](D278-the-sharc-model-gets-opt-in-cycle-costs-for-branches-loop.md) added `Core::cycle_costs` to the interpreter and left the tiers open until their speed cost was measured. Measured on the v1.66 images ([sharc-cycle-costs](../research/sharc-cycle-costs.md), 2026-12-24): with the flag on, the uop engines take x1.7 to x2.6 the wall time per pass, because every step runs on the interpreter; the interpreter itself shows no cost above the noise. The table still leaves 18 (21489) and 45 (21571) probe rows open and 0.3 to 6.3 % of the libdsp gap.
- **Decision:** `run_jit`, `run_jit_profiled`, `run_uop`, `run_aot`, `uop_try` and `aot_try` keep falling back to the interpreter when the flag is set. No tier gets a cost table. No default changes. Look again when a caller needs the costs on at tier speed, or when the table is settled (flag stall, loop entry, 21571 classes).
- **Why:** nothing sets the flag outside tests and `lle_sharc_bench --cycle-costs`, so the slow path has no user. Native charging would have to be kept equal to the interpreter in three tiers while the table is still changing.
- **Alternatives:** charge in uop and AOT now (static per-branch adds plus a run-time block check per `DM` + `PM` instruction; its speed is not measured); refuse to enter a tier with an error when the flag is set (breaks callers that only want the clock).
- **Impact:** no change to the model. `lle_sharc_bench --cycle-costs` measures the cost; `core/cycle_causes.rs` records why each open row is open.
