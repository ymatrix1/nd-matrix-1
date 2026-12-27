### D1706. Mono Low and High priority return only within 80 ms

- **Status:** proposed 2026-12-26 (accepted when pull request 1706 is merged)
- **Decided by:** repo owner ("you can go on flipping what is validated against firmware" (translated from Portuguese)); the application to this switch is the implementing agent's.
- **Context:** under priority Low or High the ARM returns to a held key only if it was pressed less than 80 ms before the release; the engine returned whatever its age ([synth-voice-mode](../research/synth-voice-mode.md) section 2.1, bean `ns4-smlo`).
- **Decision:** on by default (`SynthLayer::mono_hold_window`); `--legacy-synth-mono-hold-window` and `--legacy-all` restore the old return. Priority Off is unchanged.
- **Why:** VERIFIED on the ARM (listing `0xC01DBD20` / `0xC01DBDFC` and a run).
- **D22 guard (17 clips):** not run, because the clips are not in this environment. Unchanged by construction for this switch and D1706a: `ag_synth` and `synth_validate.py` set no Mono layer and load no sample.
- **Alternatives:** keep it opt-in (rejected: the rule is verified); record the difference as intended (rejected: no reason to differ).
- **Impact:** a Low or High layer releases where it used to return, when the other key is older than 80 ms. A release caused by a pedal lift follows the same window, counted at the lift (VERIFIED, ARM run `arm_voice_mode.py hold`; engine test `low_and_high_priority_count_the_hold_window_at_the_pedal_lift`). Why the firmware has the window is not known. 384 program sweep (`program_sweep`, default and firmware-all, four notes): 1 program moves, `Bank E/Americana II` (layer B mono, Low priority), peak 0.489 to 0.520 and RMS 0.0595 to 0.0600; the other 383 are identical. Render of `Bank A/Pinky Lead` (High priority; 60 held, 72 pressed 0.2 s later and released at 1.3 s): 200 ms windows at 1.4 s and 2.2 s read -30.2 and -33.4 dBFS before, -31.5 and -34.0 after.
