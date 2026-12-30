### D1982. Mono envelopes restart from their level, as the firmware does

- **Status:** proposed
- **Decided by:** agent, from the task of bean `ns4-fg19`, under the standing approval of flips validated against the firmware quoted in [orchestration-notes](../research/orchestration-notes-2026-12.md); the merge decides.
- **Context:** The retrigger rule of Mono was not settled ([synth-voice-mode](../research/synth-voice-mode.md) s3). A full-machine run now reads the three envelope words.
- **Decision:** A Mono or Legato key that takes a sounding voice keeps the voice and sends its envelopes back to attack from their level (`SynthLayer::mono_restart`, default; `--legacy-synth-mono-restart`, also in `--legacy-all`). Sample layers and arpeggiator steps keep the fresh voice. The decay-only `mod_env` is not restarted.
- **Why:** `VERIFIED` (run), analog, FM and Wavetable layers: plain Mono restarts on overlap and return, Legato does not, both restart from the current level after a release.
- **Alternatives:** Restart only the envelopes of a fresh voice from the old level (rejected: the oscillator phase would jump at a non-zero level). Keep opt-in (rejected: the reading is direct and covers 34 programs of the census).
- **Impact:** Mono and Legato playing with close or overlapping keys. `render_hash` output byte-identical to `main`. The 17 clip guard of D22 was not run (audio not available). `program_sweep` of the 384 factory programs, default and firmware modes: 0 renders change (its two notes start together). 58 Mono / Legato programs with an overlapping script: 21 change, 4 over 0.5 dB RMS ([data](../research/data/synth-mono-restart-sweep.csv)); against the LLE all four move closer in amplitude envelope ([data](../research/data/synth-mono-restart-lle.csv)).
