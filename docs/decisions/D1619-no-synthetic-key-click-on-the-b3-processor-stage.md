### D1619. No synthetic key click on the B3 processor stage

- **Status:** proposed
- **Context:** `--b3-processor on` runs the firmware's generator and processor, and the engine still added its `ASSUMED` noise burst on top. The firmware has no noise source ([organ-bleed-click](../research/organ-bleed-click.md) s4). On a recording of a Stage 4 and on the LLE the key transient at 1.5 to 6 kHz is 35 to 39 dB under the held level; with the burst the stage made it 3 to 10 dB under.
- **Decision:** an active B3 processor stage gets no burst at key-down or key-up. All other paths keep it.
- **Why:** the stage's own transient is the firmware's. Without the burst it is -40 / -40 / -46 dB (1.5 to 3, 3 to 6, 6 to 12 kHz), against -29 / -39 / -57 on the recording and -31 / -35 / -39 on the LLE.
- **Alternatives:** lower the burst to the recording (tuning to a clip); change the default path too (without the burst it is about 25 dB too soft, and it is a default change).
- **Impact:** only renders with `--b3-processor on`. Test `the_active_stage_adds_no_synthetic_key_click`. `organ-engine.md` 3.4 says so.
