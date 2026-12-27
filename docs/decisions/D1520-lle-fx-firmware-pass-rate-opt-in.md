### D1520. The LLE runs the FX cores at the firmware pass rate as an opt-in

- **Status:** superseded by [D1742](D1742-lle-fx-firmware-pass-rate-default.md)
- **Decided by:** the orchestrating session of the owner's task: opt-in first, default digests unchanged, a default change later with measurements.
- **Context:** `lle_engine_run` runs one FX pass per two tone passes and reduces every FX input 2:1 to match ([fx-synth-input-rate](../research/fx-synth-input-rate.md)). The firmware runs one pass per tone pass, so corners, LFOs and delay times of the oracle's effects are off (bean `ns4-fxpr`, OQ89).
- **Decision:** `NS4_LLE_FX_FW_RATE=1` with `--fx-routing firmware` runs each FX core every tick, copies the whole voice bus, organ pass and SMP ring half of one tone pass, and reduces the 4 output frames to 2 (every second sample).
- **Why:** All the input steps and the output have to change together; the pass rate alone would break pitch. Unset, the renders are bit identical to before.
- **Alternatives:** A command line option (rejected for now: `args.rs` is being changed by another pull request). A `2 F` host (rejected: every consumer of the WAV assumes `F`). A filtered 2:1 step (rejected: no hardware filter is identified). Default on (rejected: it changes the oracle's renders and pinned digests without a full comparison).
- **Impact:** Oracle renders under the switch are not comparable with default ones; `lle_full_census.py` records the switch in its stamp. The default routing, which piano only census rows use, is not affected. The 2:1 step and the one tick timing between cores are ASSUMED.
