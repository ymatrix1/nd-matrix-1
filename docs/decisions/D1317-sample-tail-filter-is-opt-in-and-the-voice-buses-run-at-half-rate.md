### D1317. The sample tail filter is opt-in and the LLE voice buses run at half rate

- **Status:** accepted
- **Decided by:** the agent of this task, under the owner's delegation. The owner's approval for flips is "you can go on flipping what is validated against firmware" (translated from Portuguese); the task keeps a flip opt-in while the D22 clip guard cannot run, which is the case here.
- **Context:** SAMPLE programs were over the dry colour limit against the LLE. The firmware routing played synth voices with 4 of every 8 samples, and the SY unpacker runs a per-stroke 1-pole filter that the native core did not have ([sample-deemphasis](../research/sample-deemphasis.md)).
- **Decision:**
  1. The firmware routing takes every second sample of both voice-core passes on the three layer buses. It is the oracle's behaviour with no switch back.
  2. `lle_engine_run --sample` sends the SY the coefficient pair of the stroke, as the ARM does.
  3. The native filter is `--sample-deemphasis`, off by default and kept across Layer Init.
- **Why:** The dropped samples put images at `fs / 4` that no firmware stream has. The filter is VERIFIED (ARM selector, SY recurrence), and takes the median dry colour gap of the programs with their own sample from 2.30 to 1.75 dB (5 to 1 over the limit). D22 still asks for the clip guard before a default changes.
- **Alternatives:** Flip the filter now (rejected: the 17-clip guard is only on the owner's machine). Average pairs as the decimator (rejected: -1.5 dB at 16 kHz with no alias to remove). Change the organ words too (rejected: another layout, not measured enough).
- **Impact:** Firmware-routing renders of the LLE change for synth and sample voices, so census numbers taken before are not comparable above 7 kHz. Native default output is unchanged. A stroke with a filter keeps a second PCM copy in memory. Flip: after the guard runs on the owner's machine.
