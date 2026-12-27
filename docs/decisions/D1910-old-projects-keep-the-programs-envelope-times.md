### D1910. An old project's untouched envelope parameters leave the program's times

- **Status:** accepted 2026-12-27 for the branch; merged only after review.
- **Decided by:** the task session, after a report from the orchestrating session; a reviewer merges.
- **Context:** a project saved before the edited parameter names (TD-21) restores whole groups. Until [D1875](D1875-envelope-edits-move-the-stored-knob.md) a loaded program did not hear `synth_attack`, `synth_decay` or `synth_release`, so their host defaults in the restored group were silent. Since D1875 they replace the program's envelope (10 ms, 800 ms, 300 ms; test `env_rearm_tests`).
- **Decision:** in such a restore, an envelope time parameter still at its host default is not treated as moved. Off its default it is. Projects with names are unchanged.
- **Why:** the project sounds as when it was saved.
- **Alternatives:** the same rule for cutoff, resonance and drive (rejected: they were written by the whole group when the project was saved, so their defaults were heard, and skipping them would change the sound). Never restore the three (rejected: a value off the default shows the user set it).
- **Impact:** `program_hold/restore.rs`; spec `daw-plugin.md`. Limit: a deliberate edit back to the default cannot be told from an untouched one, so the program's time plays. A time off the default is now heard, although it was silent when the project was saved (D1875).
