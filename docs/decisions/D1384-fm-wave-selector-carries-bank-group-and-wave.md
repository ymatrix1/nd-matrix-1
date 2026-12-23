### D1384. The FM wave selector carries bank, group and wave

- **Status:** accepted
- **Decided by:** the orchestrator task WP8 (a), on behalf of the owner
- **Context:** The panel's FM selector wrote only `fm_ratio`. The firmware FM voice plays `SynthLayer::fw_fm_program`, built only at program load, so the selector did nothing on it.
- **Decision:** A selector turn that changes the selection also sends `SynthParam::FmWave { bank, category, wave }`, which rebuilds `fw_fm_program` on the DSP thread without allocating. The program remembers the selection and Store writes it back as `osc_type`, `osc_category` and wave. `FmRatio` is still sent for the default voice.
- **Why:** The ratio cannot name a bank or a group, so the firmware voice and Store need the selection itself.
- **Alternatives:** A new `SynthLayer` field (more state that can disagree with the program); deriving the selection from `fm_ratio` (lossy).
- **Impact:** The default render does not change. Store after a selector turn now keeps the chosen group and wave instead of the nearest of 16 ratios, which is what the hardware reads. On the default voice a stored and reloaded selector turn can sound different from before the Store, because that voice loads ratios from its 16-entry placeholder table (the same as for any factory program). The panel still does not adopt group and wave from a loaded program, so the first selector turn after a load starts from the panel's own values.
