### D1296. The firmware synth filter cutoff path is one switch, opt-in because it fails the clip guard

- **Status:** proposed
- **Decided by:** this session, on the task relayed for the owner; the owner decides any default flip.
- **Context:** The default strip chain reaches the cutoff through the idle ramp and through fitted row, type and SUPER LP24 factors ([synth-fw-cutoff](../research/synth-fw-cutoff.md)).
- **Decision:** `--synth-fw-cutoff` (`SynthLayer::fw_cutoff`, default off) plays the knob word corner, the envelope and LFO in semitones and every fitted cutoff factor at 1.
- **Why:** The static corner equals the full LLE within 0.1 cent at five knobs. The 17-clip D22 guard fails (mean 3.50 to 4.20, `pad_silk` 1.71 to 7.05), so the default does not move.
- **Alternatives:** Make it the default with an opt-out (rejected: fails the clip guard). Refit the factors on top of the firmware path (rejected: a fit is not evidence).
- **Impact:** Default renders unchanged. `--synth-knob-words` and `--synth-fw-env-law` stay as they are.
