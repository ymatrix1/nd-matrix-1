### D1678. A loaded program applies its KB Hold

- **Status:** accepted 2026-12-27 (merged after review under the standing approval below)
- **Decided by:** task from the coordinating session of the repository owner's synth work (bean `ns4-khld`); the merge decides. Standing approval, quoted in [orchestration-notes](../research/orchestration-notes-2026-12.md): "pode ir dando flip no q for validado contra firmware".
- **Context:** the ARM holds the notes of a program that stores KB Hold on. Native released them unless `--program-performance` was set, which also applies the pitch stick switches ([arm-native-event-diff-causes](../research/arm-native-event-diff-causes.md)).
- **Decision:** `Stage4Engine::program_kb_hold`, on by default: a program load sets `kb_hold` and `kb_hold_exclude` of every Synth layer. `--legacy-program-kb-hold` (also `--legacy-all`) turns it off. The pitch stick switches and ranges stay under `--program-performance`. The app and plugin show the program's hold and can switch it off.
- **Why:** the ARM sends no note-off for such a program (VERIFIED, ARM run, not hardware).
- **Alternatives:** flip `program_performance` as a whole (rejected: the pitch stick behaviour is not compared with the firmware). Keep it opt-in (rejected: a note the firmware holds is cut).
- **Impact:** `engine/program_perf.rs`, `render_opts.rs`, `render_opts_flips.rs`, the GUI program mirror, specs. ARM against native event diff over 384 programs: one layer released a note the ARM holds before, none after; no other row changes. In the factory sweep 3 of 384 programs render differently (the three that store KB Hold), with no NaN, silent or newly clipping program. A load now also clears a KB Hold set by hand before it, as it recalls every other program setting.
