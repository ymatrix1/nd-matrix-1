### D1838. The String samples' special release is opt-in

- **Status:** accepted
- **Decided by:** agent, under the task's rule that new behaviour which changes the default sound stays opt-in.
- **Context:** OS v1.30 added a special release for String samples that support it. The mechanism was read from the firmware and checked on the full machine ([sample-string-release](../research/sample-string-release.md)); the engine had none.
- **Decision:** `--sample-string-release` turns it on. Default off, also under `--legacy-all`.
- **Why:** it changes the release of 7 factory samples by 10 to 26 dB, and it was not heard: the harness gives the DSP voice no sample audio and no recording of these strings was compared.
- **Alternatives:** on by default, as the firmware behaves (waits for a listening or recording check); play it as a shorter Amp release (wrong: the drop is a second gain with its own level and the Amp release stays as the tail).
- **Impact:** default renders are unchanged. With the flag, a released voice of a sample with the block drops to the target level while the Amp release runs; a held key or pedal is unchanged. Spec [synth-engine](../specs/synth-engine.md).
