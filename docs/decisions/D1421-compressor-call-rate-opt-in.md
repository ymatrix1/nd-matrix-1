### D1421. The layer compressor's firmware call rate is opt-in

- **Status:** superseded by [D1588](D1588-compressor-call-rate-default.md)
- **Decided by:** agent (WP4 (d), task from the orchestrator session)
- **Context:** The chip calls a unit's compressor once per DSP pass (21,701 a second); the port calls once per 4 engine frames, so its envelope and makeup smoothing run at about half speed ([fx-compressor-validate](../research/fx-compressor-validate.md) s5).
- **Decision:** `--fx-compressor-call-rate` (`FirmwareFx::compressor_call_rate`, off by default) calls once per 2 engine frames on every layer, presenting the two frames twice.
- **Why:** It equals the piano row's offsets (`M3 = 0`, `M4 = 2`) and gives the synth units the same number of envelope steps.
- **Alternatives:** A separate 4-frame-at-`2 F` path for synth chains: the block peak would differ only between engine frames. Changing the default now: default flips are the flips session's.
- **Impact:** No default render changes. With the switch, latency of the stage is 2 frames instead of 4. The master-bus compressor, an engine control, is unchanged.
