### D1712. The chip cutoff factor and the envelope law stay opt-in, to be judged as a pair

- **Status:** proposed 2026-12-26
- **Decided by:** the W18 synth filter session; the owner settles the flip.
- **Context:** the LLE has no per-type or per-wave cutoff factor and sweeps the filter envelope over 127 semitones. On 111 synth programs the two switches together take the summed census excess from 179.0 to 141.1 over the D1595 switches (41 better, 13 worse), while either alone does much less ([synth-filter-law-env-census-w18](../research/synth-filter-law-env-census-w18.md)). The owner's standing rule is to flip what is validated against the firmware. The owner also removed the cutoff factor from flip batch 2 after listening ([D1467](D1467-the-native-default-follows-the-firmware-flip-batch-2.md), "Batch 2 without the filter" (translated from Portuguese)).
- **Decision:** no default changes. Ask the owner to judge `--synth-filter-law 1.0 --synth-knob-words` only together with `--synth-fw-env-law`.
- **Why:** the specific decision about this factor outranks the general rule. The batch 2 listening test had the factor without the envelope law, so the new pair has not been heard.
- **Alternatives:** flip the pair now (rejected: it would undo D1467 without the owner); flip the envelope law alone (rejected: 17 better, 12 worse, ScissorSplit Whl gets worse, [D1326](D1326-synth-env-law-stays-opt-in-after-lle-census.md)).
- **Impact:** docs and tools only. Default renders are unchanged.
