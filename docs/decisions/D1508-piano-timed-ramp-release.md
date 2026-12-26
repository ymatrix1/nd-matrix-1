### D1508. The timed-ramp release is part of the release-time opt-in

- **Status:** accepted
- **Decided by:** the session, on the orchestrator's queue (port opt-in)
- **Context:** A release of type 1 without Soft Release kept the engine's 80 ms fall; its firmware envelope was unknown.
- **Decision:** `--firmware-piano-release-time` also plays it: a linear fall from the gain at the release to zero over the time of the per-key code.
- **Why:** The ARM writes that step, run on the harness once its DSP read is answered ([piano-ramp-release](../research/piano-ramp-release.md)).
- **Alternatives:** A new switch: rejected, it is the same question, the sound's own release time. Storing the time table: rejected, a formula gives its 101 words (D128).
- **Impact:** Default render unchanged. With the flag, 9 factory programs release linearly.
