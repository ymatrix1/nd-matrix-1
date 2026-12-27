### D1467. The native default follows the firmware (flip batch 2)

- **Status:** proposed 2026-12-25 (decided when pull request 1467 is merged)
- **Decided by:** the repo owner, 2026-12-23 and 2026-12-24, relayed by the coordinating session: "please let's flip everything we can to use the firmware"; "you can go on flipping what is validated against firmware"; "Flips without the clips" (no 17-clip guard); "so let's go on bringing things over so our default matches the firmware". "Turn on the firmware filter" is superseded on the cutoff factor by "Batch 2 without the filter" (translated from Portuguese) (2026-12-24, after listening to A/B renders).
- **Context:** Flip batch 1 ([D1314](D1314-ported-switches-with-a-firmware-check-on-by-default.md), [D1314a](D1314a-every-verified-switch-is-the-default.md), [D1314b](D1314b-the-remaining-verified-ports-are-the-default.md)) left these off. D1314a flips a switch only when it adds no new `ASSUMED` or unmeasured part that shapes the sound.
- **Decision:** on by default, each with its own opt-out, all covered by `--legacy-all`:

| Switch | Opt-out | Evidence | Open |
|---|---|---|---|
| Synth vibrato law | `--legacy-synth-vibrato-law` | ARM and LLE ([D1311](D1311-synth-vibrato-law.md)) | a public video reads 5 to 7 % less |
| Delay loop latency, piano unit | `--legacy-delay-loop-latency` | null against the routine ([D1401](D1401-the-delay-loop-latency-is-an-opt-in-switch.md)) | synth and organ units unchanged |
| Mod 2 unit words | `--legacy-mod2-unit-words` | oracle ([D1305](D1305-mod2-unit-words-are-opt-in.md)) | organ `SPIN` gain not ported |
| Mod 2 at the DSP frame rate | `--legacy-mod2-fw-rate` | stages equal the routines ([D1309](D1309-mod2-fw-rate-is-opt-in.md)) | 36 frames of latency; no recording |

Stay opt-in, listed for the owner in [flips-to-validate](../research/flips-to-validate.md): sample pitch law, synth units' cabinet, Unison start phase, synth layer pan, delay time fade, PUMP restart on a key, compressor call rate, synth cutoff factor 1.0.

- **Why:** the owner prefers the firmware behaviour and waived the clip guard. Each switch left off carries an `ASSUMED` or `EMPIRICAL` part that shapes the sound, or, for the compressor call rate, fails the `click_stress` ratchet of `main` (`params` 9 against 8).
- **Alternatives:** flip the eight above too (rejected: D1314a, or the ratchet); raise the click limit (rejected: the ratchet may only go down).
- **Impact:** default renders of programs with vibrato, a piano delay or Mod 2 change. No 17-clip number exists for this set (D22 waived by "Flips without the clips" (translated from Portuguese)). `click_stress` passes. Golden renders are unchanged from `main`. Specs: [synth-engine](../specs/synth-engine.md), [effects-and-routing](../specs/effects-and-routing.md).
