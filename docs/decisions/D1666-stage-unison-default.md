### D1666. Stage Unison is on by default with a readable OS update file

- **Status:** accepted
- **Decided by:** the repository owner, 2026-12-26, in the orchestrating session: asked whether to merge PR 1669, PR 1666 and PR 1664, told that PR 1666 makes preset stage Unison play by default with the OS file, answered "You can go on reviewing and merging" (translated from Portuguese).
- **Context:** [D1260](D1260-stage-unison-opt-in.md) kept `--synth-stage-unison` opt-in until compared with the LLE; the default plays unison Analog layers mono ([stage-unison-default](../research/stage-unison-default.md)).
- **Decision:** `FirmwareOptions` and the real-time hosts switch it on when `NS4_WAVE_TABLES` names a readable OS update file (the lane start phases). `--legacy-synth-stage-unison` and `--legacy-all` keep it off; `--synth-stage-unison` turns it on without a file.
- **Why:** the median width gap to the LLE over 107 factory programs goes from 14.72 to 1.84 dB, colour and tail improve on average.
- **Alternatives:** on without the file (the ASSUMED phases made SUPER 6 to 20 dB too wide); stay opt-in.
- **Impact:** changes those programs' renders and about 1 dB of level (median). Five programs get a worse width gap. Without the file, and in `SynthLayer::new`, nothing changes.
