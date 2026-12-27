### D1726. A held piano note takes the SMP's hold decay `F+7` by default

- **Status:** proposed 2026-12-26 (decided when pull request 1726 is merged).
- **Decided by:** the owner's rule, "pode ir dando flip no q for validado contra firmware" (go ahead and flip what is validated against the firmware), applied by the agent of the piano lane. The merge applies it.
- **17 clip guard (D22):** not run; the clips are local to the owner. The orchestrating session relayed on 2026-12-26 that the owner flips without them.
- **Context:** D255 applied only the in-loop rate `F+6` to the engine envelope; `F+7`, the rate of the hold before the loop, was left to the opt-in `--piano-slew-fw`. Against the LLE the default drifted 6.7 to 9.7 dB high over a held note ([piano-hold-decay](../research/piano-hold-decay.md)).
- **Decision:** a voice of the firmware level law decays by its note's rate word from the strike, then by `F+6` in the loop (`PianoLayer::firmware_hold_decay`). Opt-out `--legacy-piano-hold-decay`, in `--legacy-all`. The slew path, the release laws and sounds without the level law are unchanged.
- **Why:** the SMP law is VERIFIED (both branches, runs) and the LLE envelope is matched within 1.0 dB on 4 notes of 2 sounds.
- **Alternatives:** flip the whole `--piano-slew-fw` chain (rejected: it also moves the level 10 to 16 dB, D331); keep the default (rejected: the firmware words and the oracle agree); fit a decay to hardware clips (rejected: tuning to clips).
- **Impact:** held and pedalled piano notes decay faster and are freed sooner. D86 had found the old default's T60 at 1.00 of four hardware clips (EMPIRICAL, spread 0.59 to 2.86); the clips were not rechecked. 83 piano programs against the LLE: median level gap +7.4 to +6.9 dB. Factory sweep: see [piano-hold-decay](../research/piano-hold-decay.md) s5.
