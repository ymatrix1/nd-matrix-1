### D1430. The firmware bus scale at the delay input is an opt-in switch

- **Status:** accepted
- **Decided by:** Claude Code session (task from the orchestrator); no default changes
- **Context:** The delay's level stage, Analog shaper and packed line see the absolute level, and the engine's sample scale against the FX bus at the delay input was ASSUMED equal ([fx-delay-bus-and-colour](../research/fx-delay-bus-and-colour.md)).
- **Decision:** `FirmwareFx::delay_bus_scale` (`--fx-delay-bus-scale`, off, not in `ALL`) runs the delay stage at `1 / (2 * 0.1866 * w)` times the engine sample, `w` being the word behind the delay (synth 3.25, piano 2.5, organ 1.3). With the switch on, what the firmware has before its delay (organ fader, `--firmware-piano-fx1` word) is applied by the rack ahead of the delay instead of in the mix.
- **Why:** The LLE delay's own input meter shows which words are on which side (VERIFIED, `tools/lle_fx_delay_scale.py`). The engine's sample is a DAC fraction, so the words behind the delay, the master word and the DAC's x2 fix the factor.
- **Alternatives:** A constant of 1 (up to 6 dB off on organ, more with the fader down); 2.68 from the master word alone (leaves out the word behind the delay); a factor fitted to the final output (moves with the fader and the effects); folding the fader into the scale and leaving it in the mix (a fader move under ringing echoes then feeds the reverb old/new times too loud).
- **Impact:** Default render unchanged (`render_hash` identical). `--fx-delay-line` and `--fx-delay-analog` can be run at the firmware's levels. The factors assume native voice levels that match the hardware; they are not shown to. Program Level is taken as behind the delay (ASSUMED).
