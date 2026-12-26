### D1514. Wah PED rest position and Pump PED pedal are opt-in

- **Status:** accepted
- **Decided by:** agent (task set by the orchestrator session)
- **Context:** The manual says a PED wah sits at the Rate knob with no pedal, and a PED pump is played by a pedal or CC 87. The engine wrote 0 at load and read neither ([fx-wah-pump-pedal](../research/fx-wah-pump-pedal.md)).
- **Decision:** `--fx-wah-ped-rest` and `--fx-pump-ped`, both off by default. CC 87 is read either way.
- **Why:** The evidence is the manual, not an ARM run, so no default changes.
- **Alternatives:** Change the defaults now: not checked against the firmware. Drive the firmware pump stage's counter from the pedal: what a press writes is not known, so the engine model is used.
- **Impact:** Only renders with a switch differ.
