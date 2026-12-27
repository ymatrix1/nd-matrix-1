### D1319. The firmware PURE and SYNC pulse waves are the default

- **Status:** proposed 2026-12-23 (decided when the PR is merged)
- **Decided by:** the owner. Their words, as quoted to this work by the orchestrating session: "you can go on flipping what is validated against firmware" (translated from Portuguese).
- **Context:** [D1304](D1304-synth-pure-waves-firmware-stages.md) ported PURE sine, triangle, pulses and the SYNC pulse 33 / 10 words behind `--synth-pure-waves` and kept it off until the D22 numbers existed. They are now on PR #1304.
- **Decision:** `FirmwareOptions::default()` and `firmware_all()` turn `SynthLayer::fw_pure_waves` on. `--legacy-synth-pure-waves` and `--legacy-all` turn it off. `SynthLayer::new` turns it on too (the plugin and a bare `Stage4Engine` use it before any option is applied); `SynthLayer::legacy` keeps it off.
- **Why:**
  - Firmware base: stages `0x120CD0`, `0x121183`, `0x121B99` and `0x122C5C` equal the SHARC oracle word for word (320 of 320 per stage); the pulse words equal a re-run of the ARM writer; the Rust port matches the models within 2e-6 (sine) and 2e-5 (others), not bit exact ([synth-pure-waves](../research/synth-pure-waves.md)).
  - 17-clip guard (PR #1304, head `53a8c686`, base `a21aee5f`): mean 3.5047 before and after, every render byte-identical. The clips use none of these waves, so this shows no regression elsewhere and says nothing about the waves themselves.
  - 384-program sweep (same comment): 13 programs change, RMS change median / p90 / max 0.02 / 0.23 / 0.49 dB, none over 0.5 dB, largest peak change 0.57 dB, no new clipping, silence, NaN or panic. A re-run with `optin_sweep` at main `501309a8` gives the same 13 programs and figures ([synth-pure-waves](../research/synth-pure-waves.md) s5).
  - `render_hash` output is byte-identical (sha256 `942c4019…`), so no golden segment is re-baselined.
- **Alternatives:** Keep the switch opt-in until a hardware recording of one of these waves exists (rejected: the owner's bar is firmware validation).
- **Impact:** Programs with these waves sound as the firmware renders them: pulse 33 / 10 lose their DC offset, PURE triangle moves half a cycle with firmware corners, SYNC pulse 33 / 10 get their own width instead of 50 %, PURE pulses stop following Osc Ctrl and the LFO to Osc Ctrl. No hardware recording of these waves was compared. `render_opts.rs`; [synth-engine](../specs/synth-engine.md). Supersedes the opt-in part of D1304.
