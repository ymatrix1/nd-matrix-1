### D1598a. Soft percussion leaves the drawbars at full level by default

- **Status:** accepted 2026-12-26
- **Decided by:** the repo owner, 2026-12-26, relayed by the coordinating session: "pode ir dando flip no q for validado contra firmware" (flip what is validated against the firmware).
- **Context:** the engine dipped the drawbars by 0.7 for Soft percussion; the ARM writes `0xB44C0 = 1.0` ([organ-percussion-soft-dry](../research/organ-percussion-soft-dry.md)).
- **Decision:** on by default in the engine and in `FirmwareOptions`. `--legacy-b3-percussion-soft-dry` and `--legacy-all` keep the dip. A bare `OrganLayer` is unchanged.
- **Why:** validated against the firmware: the ARM's words on a level edit in either order with Enable and on a program recall, on v1.66 and v1.68, and the LLE's unchanged fundamental.
- **Alternatives:** wait for hardware clip numbers (D22). The owner's criterion is the firmware.
- **D22 not run:** `B3 Old Forest`, `B3 Jazz Split` and `B3 Shade`, three of the five programs that change, are in the organ hardware clips (`tools/organ_level_guard.py`, [organ-level-hardware-balance](../research/organ-level-hardware-balance.md)); the clip media are not in a cloud session, so no before / after clip score exists. An earlier text of this decision said no clip had a Soft percussion note; that was wrong. The 17 clip mean is that of the synth clips, which hold none of the five programs: `main` read 3.782 at `bb314461` ([guard-17-states](../research/guard-17-states.md)), not re-run.
- **Impact:** every B3 program with Soft percussion gets its drawbars 3.1 dB louder. Against the LLE four of the five such organ programs move closer in level. Sweep numbers are in [organ-census-2026-12-26](../research/organ-census-2026-12-26.md).
