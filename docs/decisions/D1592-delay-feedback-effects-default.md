### D1592. The firmware delay feedback effects are the default

- **Status:** proposed (decided when the pull request is merged)
- **Decided by:** repo owner ("you can go on flipping what is validated against firmware" (translated from Portuguese)), applied by the agent
- **Context:** `ENS`, `VIBE`, `CHOR`, `FLAM` and `SPACE` were opt-in: they process the dry note, which the manual does not suggest, and no hardware recording exists ([D1272](D1272-fx-delay-feedback-ens.md), [D1314a](D1314a-every-verified-switch-is-the-default.md)). The engine effects they replace are `ASSUMED` throughout. 65 factory programs use a feedback effect, 11 of them `FLAM`.
- **Decision:** `FirmwareFx::delay_fb_{ens,vibe,chorus,space}` are on. Each has `--legacy-delay-fb-<name>`. `FLAM` stays opt-in (`--fx-delay-fb-flam`): which channel is left is `ASSUMED` and the manual differs (OQ92); `--legacy-fx-ports` and `--legacy-all` turn all off.
- **Why:** the ARM links each stage after the delay on the delay's own buffer, the words are the ARM's, and each port matches the SHARC oracle (re-run 2026-12-26). That supersedes the opt-in part of D1272.
- **Alternatives:** wait for a recording (rejected: the owner approved firmware-validated flips; the old default has no evidence at all).
- **Impact:** the dry note is now processed on those programs. `ASSUMED`: hardware does what the emulated firmware does; `VIBE` now runs each unit's own words (verified against the model for both); Organ layers keep the engine effect where the firmware installs no stage. Golden `fx` rms 0.201054 to 0.202510. 384 program numbers are in the pull request.
