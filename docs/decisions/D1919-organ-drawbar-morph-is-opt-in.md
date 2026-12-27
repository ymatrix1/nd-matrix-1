### D1919. Organ drawbar Morph is an opt-in

- **Status:** accepted
- **Decided by:** Claude, under the manual-audit task (bean ns4-orgn)
- **Context:** The manual (p.19) makes the drawbars Morph destinations in Preset mode. Programs store a depth per drawbar and the engine decoded but never played it. The ARM harness does not apply a stored drawbar depth, and no factory program has one ([morph-fw-vs-native](../research/morph-fw-vs-native.md), [morph-census](../research/morph-census.md)).
- **Decision:** Play the depths only with `--organ-drawbar-morph`. Position = stored + 8 x sum(controller x depth), rounded to the nearest of `0..=8`, Preset mode only. The stored preset is never written.
- **Why:** The law and the rounding are ASSUMED, so the default render stays as it is.
- **Alternatives:** On by default like the level Morph (rejected: not validated against firmware or LLE). Continuous positions between steps (rejected: the engine's drawbar laws are tables of nine positions).
- **Impact:** A user program with drawbar Morph moves its bars with the flag on. Morph copy, paste, clear and program export carry the depths with or without it. A hardware recording of a morphed drawbar would confirm the law.
