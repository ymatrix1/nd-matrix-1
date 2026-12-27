### D1792. The pump pedal reaches a PED Pump by default

- **Status:** accepted
- **Decided by:** agent, under the repo owner's standing rule that a switch is flipped when it is validated against the firmware or the LLE (quoted in [D1599](D1599-synth-voice-pool-on-by-default.md)), relayed for this switch by the orchestrating session.
- **Context:** `--fx-pump-ped` was opt-in and ASSUMED: it put the engine pump model in place of the firmware stage for a loaded type 11, and a Pump with PED chosen on the panel did not hear the pedal. On the ARM (OS v1.66) a CC 87 value of 64 or more after one below increments the restart counter `c[-0x15]` of a type 11 unit set through the edit buffer, on the organ side and piano FX units; releases, held values and a type 10 unit get no write (`tools/arm_pump_ped.py`). The PUMP routine that reads the counter is verified against the DSP oracle ([fx-mod-types](../research/fx-mod-types.md) s7).
- **Decision:** on by default (`FirmwareFx::pump_ped`). A loaded type 11 keeps the firmware routine and each press writes the counter. A panel Mod 1 Pump with PED ducks once per press through the engine model. `--legacy-pump-pedal` and `--legacy-all` turn it off.
- **Why:** the press, its threshold and the counter are read from the ARM's own messages. Without a press the render is the same as before.
- **Alternatives:** keep it opt-in (leaves the pedal silent although the firmware path is verified); keep the engine model for loaded programs (replaces a verified routine with an assumed duck).
- **Impact:** renders change only after a pump pedal press (CC 87, or a Triple Pedal or Foot Switch set to Pump). Still ASSUMED: that the pedal jack acts like CC 87 (the harness has no pedal board), and the duck shape of a panel unit.
