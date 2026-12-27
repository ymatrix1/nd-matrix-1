### D1759. A SAMPLES layer without its sample is silent

- **Status:** accepted
- **Decided by:** owner (standing approval of validated defaults: "you can turn on everything that is validated" (translated from Portuguese)), applied by an agent
- **Context:** the engine played the analog oscillator (a sawtooth on most programs) for a `SAMPLES` layer whose sample was not loaded. On the forum program "Hey Brother" that wave dominates the mix ([forum-resonance-hey-brother-hardware](../research/forum-resonance-hey-brother-hardware.md) finding 2).
- **Decision:** such a layer outputs nothing. A program loaded from a backup whose sample does not resolve also unloads the sample of the program before it. `--legacy-synth-sample-silence` and `--legacy-all` restore the wave.
- **Why:** firmware. With Glass Pad's sample on the flash the ARM posts its SY voices; without it, none (`crates/nord-lle/tests/sample_voice_fw.rs`, [sample-sy-slots](../research/sample-sy-slots.md) s4b, re-run 2026-12-26 on OS v1.66). The voice event ends before any SY message while the layer's sample slot list is empty ([synth-sample-kernel-rule](../research/synth-sample-kernel-rule.md) s10).
- **Alternatives:** keep the wave as an audible hint that a file is missing (the instrument does not); refuse the note at allocation (the silent voice still takes a slot of the 16 sample voices of its own layer only, so no other layer is affected).
- **Impact:** only `SAMPLES` layers without a loaded sample change. With a library that holds the program's samples, renders are unchanged. Without any library, sample programs lose the stand-in wave.
