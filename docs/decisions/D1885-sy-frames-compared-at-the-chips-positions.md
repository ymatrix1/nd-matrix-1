### D1885. SY frame words are compared at the chip's positions and gains

- **Status:** accepted
- **Decided by:** the session agent, under the task to compare the SY frame words with the native sample engine. No default changes.
- **Context:** bean `ns4-lla7` asks for SY frame words equal to the native sample engine within the verified resampler bound. That bound is about the resampler at a given position and gain. A whole native render also has its own gain, envelope, FX and rate conversion.
- **Decision:** the native decoder, tail filter, kernel rule and taps are evaluated at the position and gain words of the chip's voice record. The native step is compared separately with the chip's step word. The bound is `1.2e-7`, and `4e-7` of the peak for louder strokes. CI uses a synthetic stroke with the chip's words pinned.
- **Why:** it isolates what the bound covers, and it needs no fitted gain or alignment. Evidence: [sy-frames-native](../research/sy-frames-native.md).
- **Alternatives:** compare WAVs of `ns4 render-patch` with the LLE (needs a fitted gain and a resampler to 48 kHz, so the bound cannot hold); native positions from the native step (the step differs by 5e-8, so a phase boundary is crossed now and then).
- **Impact:** new test code and one command. No render changes. A loop wrap is not covered.
