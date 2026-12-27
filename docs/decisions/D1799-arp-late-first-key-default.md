### D1799. The arpeggiator's late first key is the default

- **Status:** accepted 2026-12-27
- **Decided by:** the owner's standing approval, relayed by the coordinating session ("I approve everything you recommend", "you can turn on everything that is validated" (translated from Portuguese)); merged after review under it
- **Context:** The ARM plays a grid step that a first key missed by less than 10 ms ([arp-late-key](../research/arp-late-key.md)). The native arpeggiator waited for the next step. The step law it sits under is the default ([D1668](D1668-arp-step-law-default.md)). The owner's words, as relayed: "you can go on flipping what is validated against firmware" and "you can turn on everything that is validated"; for this work "validate that it behaves like the firmware"; for guards without the 17 clips "Flips without the clips" (translated from Portuguese).
- **Decision:** on by default. `--legacy-synth-arp-late-key` and `--legacy-all` turn it off; it also does nothing without the step law (`--legacy-arp`, `--legacy-synth-arp-step-law`).
- **Why:** the window, the modes and what the step plays are verified on the running ARM (`tools/arm_arp_late_key.py --check`); no preset value is mapped into it ([D22](D022-opt-in-firmware-paths-in-nord-core-defaults-change-only-when.md) criteria 1 and 2).
- **Alternatives:** stay opt-in until a hardware recording exists.
- **Impact:** a first key up to 10 ms after a step now sounds at once. `render_hash` unchanged. Over the factory bank the 384 program sweep is unchanged (its keys come before any step); with keys pressed 5 ms after a step, 25 of 28 arpeggio programs render differently, all finite ([arp-late-key](../research/arp-late-key.md) section 4). The 17 hardware clips were not run. No hardware comparison.
