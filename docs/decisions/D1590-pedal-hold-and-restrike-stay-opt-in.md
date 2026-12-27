### D1590. The pedal hold and re-strike switches stay opt-in after the ARM and LLE check

- **Status:** accepted; the re-strike half is superseded for Analog, Wave and FM layers by [D1599](D1599-synth-voice-pool-on-by-default.md)
- **Decided by:** agent, under the owner's approval to flip only what is validated: "you can go on flipping what is validated against firmware" (translated from Portuguese)
- **Context:** `--firmware-sustain-hold` and `--firmware-synth-restrike` (D1277, D1398) were checked again on the ARM and on the LLE gate ([synth-sustped](../research/synth-sustped.md) s6). CC64 touches about 288 factory synth programs.
- **Decision:** keep both off. Under the hold, a latched sostenuto dropped by SUSTPED releases like a full lift. Re-strike applies to key strikes only, not arpeggiator steps.
- **Why:** neither is free of unverified parts. Re-strike: the engine has 16 voices a layer against the firmware's 48 shared, so a new voice per strike reaches the limit sooner and can cut a voice the hardware keeps; sample-wave voices were not run. Hold: two pedals assigned Sostenuto are ASSUMED; SUSTPED changed by a program load and the Aux KB half pedal were not run; the sample-wave "pedal full" word is not traced.
- **Alternatives:** flip the hold as a whole (ships the ASSUMED two pedal rule); split the verified half pedal hold into its own default (possible, a change of switch shape the owner did not ask for); flip re-strike with the voice pool (the pool has its own ASSUMED parts, [synth-voice-pool](../research/synth-voice-pool.md)).
- **Impact:** default renders unchanged. To flip: run or settle the items above; for re-strike, settle the voice pool first.
