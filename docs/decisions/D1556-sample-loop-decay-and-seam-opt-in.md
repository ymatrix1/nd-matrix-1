### D1556. The sample loop decay and seam of the SY are ported, opt-in

- **Status:** superseded by [D1769](D1769-firmware-sample-pitch-and-loop-default.md) (the default); accepted before that
- **Decided by:** the porting session, under the owner's rule that new behaviour stays off until validated against the LLE
- **Context:** A `SAMPLES` stroke with a decay field `d > 0` also has a loop. The engine played it once to its end, and its interpolation taps at a loop end read past the recording.
- **Decision:** `--sample-loop-fw` (off by default) loops those strokes, multiplies the voice level by `1 - d * 2^-23` 21,701.17 times a second from the loop start, and wraps the taps with the loop ([synth-sample-loop-words](../research/synth-sample-loop-words.md), OQ96 answered).
- **Why:** The reader, the law and the rate are measured on the LLE. The native render was not compared sample by sample and no render sweep was run, so the default stays.
- **Alternatives:** A default flip now; porting the decay without the seam.
- **Impact:** Default renders do not change. With the switch, held notes of decaying strokes fade with the stroke's own time constant instead of ending with the recording.
