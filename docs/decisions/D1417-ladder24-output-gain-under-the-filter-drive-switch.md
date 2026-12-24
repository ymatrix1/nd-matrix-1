### D1417. The Ladder24 resonance gain goes under `--synth-filter-drive`

- **Status:** proposed 2026-12-24 (decided when the PR is merged)
- **Decided by:** task from the coordinating session of the repository owner's synth work; the merge decides.
- **Context:** the Ladder24 stage writes an output gain that follows the resonance, and the drive stage applies it. The native ladder lacked it and was 2 to 6 dB quieter than the emulation.
- **Decision:** with the switch, a Ladder24 layer with the filter on multiplies the drive output by a fit of that table. No new switch.
- **Why:** the chip applies it inside the drive stage, which the switch ports; the emulation and the port agree within 0.13 dB at resonance knobs 16 to 79 ([synth-ladder-makeup](../research/synth-ladder-makeup.md)).
- **Alternatives:** a separate switch (the two are one stage on the chip). Copy the table (D128 forbids a new firmware table).
- **Impact:** default renders unchanged. Renders with the switch get louder on resonant Ladder24 layers, up to 6 dB.
