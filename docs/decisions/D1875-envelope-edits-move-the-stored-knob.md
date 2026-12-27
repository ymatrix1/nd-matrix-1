### D1875. An envelope time edited after a program load moves that stored knob

- **Status:** accepted 2026-12-27 for the branch; merged only after review.
- **Decided by:** the task session; a reviewer merges.
- **Context:** a loaded program plays its stored envelope knobs (knob laws, on by default), while the panel, the plugin parameters and GROUP write the time fields. Those edits did nothing.
- **Decision:** `synth/env_edit.rs` keeps the times of the load. A time that differs plays the knob a Store would write for it (`cbin::env_knob_for`). An edited Amp decay also drops the sustain of a stored Hold.
- **Why:** the edit then sounds the same as Store and reload, through the same VERIFIED knob laws. No unedited program changes (`render_hash` identical to `main`).
- **Alternatives:** drop all stored knobs on the first edit (rejected: the unedited stages would move to the ASSUMED time search). Make every writer set the knobs (rejected: fields are written directly in three crates, and the next writer would miss it). No opt-out flag: the old behaviour is a control that does nothing.
- **Impact:** `synth/env_edit.rs`, `synth/strip_path.rs`, `synth_params.rs`, `cbin/synth_preset.rs`; spec `synth-engine.md`. A host session that saved envelope parameter values differing from its program now plays them.
