### D1580. The firmware B3 scanner runs on the default drawbar sum without the processor stage, opt-in (`--b3-scanner-only on`)

- **Status:** proposed 2026-12-25 (decided when the PR is merged)
- **Decided by:** the owner asked for a B3 that sounds practically like the firmware path in real time; the merge decides.
- **Context:** The exact path (`--b3-processor on --b3-scanner on`) is over the block budget, also in fast mode. The default B3 already carries the processor's time invariant response. Its gap against the LLE with the rotary off sits in the vibrato / chorus programs ([organ-b3-scanner-only](../research/organ-b3-scanner-only.md)).
- **Decision:** `--b3-scanner-only on` (default off) runs only the scanner sections of processor `0x121E2B` (generator LFO rows, `lattice_b`, `out_a`) on the default B3 drawbar sum, with the type's words from the user's OS update file. The processor switch wins when both are on.
- **Why:** The sections are already ported bit exact, so no coefficient is fitted. About 0.04 ms per block against 0.72 ms for the exact path. Single notes: 0.31 dB median colour gap against the LLE (default 3.82, exact 0.91).
- **Alternatives:** Refit the native scanner model to the firmware response (rejected: an approximation of code we can run); speed up the whole processor further (does not fit the budget today); compensate the response with a static EQ (rejected: the missing part is time variant); on by default (a listening decision, D22).
- **Impact:** `organ/b3_scanner_model.rs`, `b3_bass_fw/native/scanner_only.rs`, `render_opts.rs`, `bench.rs`; [organ-engine](../specs/organ-engine.md), ROADMAP. Chords score less well (1.39 against 1.07 dB, rotary off).
