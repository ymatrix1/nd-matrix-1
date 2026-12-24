### D1418. The synth unit's Amp EQ words are derived from the piano words, opt-in

- **Status:** accepted
- **Decided by:** agent (WP4 (c), task from the orchestrator session)
- **Context:** The synth Amp units run the 4-frame routine with words designed for `2 F` ([fx-eq-words](../research/fx-eq-words.md) s8). The chain ran the piano words, up to 5.1 dB off in the mid band. The captured synth words cover 13 gain counts and 11 mid indices, and a new numeric table in the source is not allowed ([D128](D128-raw-firmware-artifacts-are-never-tracked-derived-data-is.md)).
- **Decision:** `--eq-synth-words` (`FirmwareFx::eq_synth_words`, off by default) runs the synth layer chains' EQ twice per engine frame with the word laws over pole, smoother and mid words redesigned for `2 F` from the piano words (`fx/fw_eq_synth.rs`).
- **Why:** The derivation matches the captured words (pole and smoother within `4e-4`) and keeps the response within 2.4 dB of them at every checked setting, with no new table (s10).
- **Alternatives:** A table of the captured synth words: closer at the top index (1.8 dB against 2.3 dB of mid-band error) but a new firmware table. Piano words at `F` in the 4-frame routine (`--eq-unit-calls`): up to 5.1 dB.
- **Impact:** No default render changes. The mid derivation and the hold-and-average converter are EMPIRICAL and ASSUMED; a synth unit oracle run would replace both.
