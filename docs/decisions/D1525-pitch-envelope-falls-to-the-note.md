### D1525. The oscillator envelope decays to 0, with the 40 dB decay time under settled rates

- **Status:** proposed 2026-12-24 (decided when the PR is merged)
- **Decided by:** task from the coordinating session of the repository owner's synth work; the merge decides.
- **Context:** the default (D322) stopped the oscillator envelope at 0.5, from single core oracle runs (D217). With Env To Pitch a program settled 5.46 semitones below the note; the recording and the full emulation reach the note (signature bank demos, `Pitch Saw`).
- **Decision:** (1) No 0.5 stop on the oscillator envelope, for Env To Pitch and for Osc Ctrl. (2) On that firmware chain with `settled_rates` (default), tau is Decay / ln 100.
- **Why:** on the full machine the DSP rewrites the decay threshold every pass (5.45e-6, not 0.5) and the per-pass coefficient gives Decay / ln 100 at two settings ([synth-osc-env-pitch](../research/synth-osc-env-pitch.md) section 7). The pitch then agrees with the emulation within 0.1 semitone at seven times; before it was 5.45 semitones off at 1.2 s. The amp and filter envelopes already have no stop (D1153, D1380).
- **Alternatives:** keep the stop (refuted by the full machine). Remove the stop only (rejected: tau 0.18 x Decay falls faster than the emulation). An opt-in switch (rejected: the default is wrong against the full emulation; `--legacy-synth-osc-env-morph` still restores the old pitch law).
- **Update (with D1949):** the Decay / ln 100 tau no longer depends on `settled_rates`; it applies on the firmware chain with either rate table.
- **Impact:** `synth/render.rs` and tests; spec `synth-engine.md`; research note. 38 of 384 factory programs change (at most 2.1 dB RMS). Not done: a hardware comparison of the 17 clips; the source of the threshold word is not traced.
