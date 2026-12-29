### D2022. The stored Leslie fields load as the firmware reads them, opt-in

- **Status:** proposed 2026-12-29
- **Decided by:** the owner at merge.
- **Context:** The engine loads the rotary speed from the obsolete organ bits `81..82`. The v1.66 ARM recalls it from bits `122` (stop mode) and `123` (fast), and reads the stop preset at `115..118` ([leslie-program-fields](../research/leslie-program-fields.md)).
- **Decision:** `--leslie-program-fields on` (default off) starts the rotary from bits `122`, `123`, the stop preset and Close Mic (bit `119`). A program store writes bits `122` and `123` whenever the state differs from the reading that was loaded (the obsolete field without the switch, the bits with it), so an unedited block stays bit identical.
- **Why:** The bits are what the instrument reads. A default change of the sound needs the D22 guard, which was not run.
- **Alternatives:** change the decoded `rotary_speed` itself (changes every default load); leave the store as it was (a saved speed never reaches the instrument).
- **Impact:** One factory program of 202 loads another speed with the switch on (`Momentum Whl`). Close Mic rests on the ARM field order only. No change to the default render and none on the audio path.
