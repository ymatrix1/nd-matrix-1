### D1583. The `--synth-fm-unison` copies start in phase

- **Status:** proposed (decided when the PR is merged)
- **Decided by:** the task of the coordinating session (unison width against the LLE); the coordinating session reviews. No default changes.
- **Context:** The placeholder FM copies of [D1122](D1122-fm-unison-from-the-arm-words-opt-in.md) reused the spread analog start phases and read 12 to 23 dB wider than the LLE.
- **Decision:** With `--synth-fm-unison`, an FM note starts every copy at phase 0. It does not depend on `--synth-unison-sync`.
- **Why:** EMPIRICAL, LLE, OS v1.66 ([synth-fm-unison](../research/synth-fm-unison.md), "Start phases"): in phase the width is within 0.8 dB of the LLE on an edited voice and within 2.1 dB on two factory programs.
- **Alternatives:** Tie the phases to `--synth-unison-sync` (the FM switch would stay wrong on its own); port the firmware's note-on operator phases into the placeholder (they belong to the firmware FM stage, `--synth-fm-phases`).
- **Impact:** `synth/voice_alloc.rs`, `synth/fm_unison.rs`, [synth-engine](../specs/synth-engine.md). Only `--synth-fm-unison` renders change.
