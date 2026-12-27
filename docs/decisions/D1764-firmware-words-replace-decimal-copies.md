### D1764. Constants tagged VERIFIED hold the firmware word, not a decimal copy of it

- **Status:** proposed 2026-12-27 (accepted when pull request 1764 is merged)
- **Decided by:** repo owner ("you can go on flipping what is validated against firmware" (translated from Portuguese)); the application to these constants is the implementing agent's.
- **Context:** the VERIFIED re-check found constants on the default path that were decimal or 1 ulp copies of a firmware word: 4/3 in `synth/fw_shape.rs` and `fw_sync1.rs`, the super saw band clip, the organ mix smoothing keep factor, the Vox output gain and the percussion dry gain. The two slow compressor words of the same pass reached `main` separately.
- **Decision:** each constant is the firmware bit pattern, with a test that reads it from the OS v1.66 image, the ARM boot log or the committed ARM edit capture. No opt-out switch.
- **Why:** VERIFIED. This corrects values of behaviour that is already the default; it adds no behaviour and no `ASSUMED` part.
- **Alternatives:** keep the decimals and retag them (rejected: the word is known); put them behind a switch with an opt-out as for a behaviour flip ([D1314a](D1314a-every-verified-switch-is-the-default.md)) (rejected: the differences are too small to hear).
- **Impact:** default renders change in the last bits. `golden_render` on Linux x86_64 release: `engine`, `organ` and the whole-file hash are re-recorded; `synth`, `piano` and `fx` are identical; peak and RMS are unchanged to 6 decimals. 384 program sweep against `main` `a2d52f47a`, default render: 20 programs differ in their statistics, at most 0.000003 dB in RMS, no clamp change, no NaN or Inf. No switch restores the old render.
