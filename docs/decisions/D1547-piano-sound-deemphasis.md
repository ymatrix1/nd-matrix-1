### D1547. The piano sound's de-emphasis is an opt-in

- **Status:** accepted
- **Decided by:** agent (opt-in only, D22)
- **Context:** the engine plays `.npno` samples with no filter. The firmware sends section 0 of the layer filter from header byte `0xB5` of the sound ([piano-deemphasis](../research/piano-deemphasis.md)).
- **Decision:** add `--firmware-piano-deemphasis`, in no bundle: the sound's one pole row on the sum of its sample voices.
- **Why:** the words and the send are run on the ARM for all 38 sounds. That the DSP runs them as read is ASSUMED, so the default stays.
- **Alternatives:** fold it into `--firmware-piano-timbre` (it plays with the timbre off and needs no OS file); make it the default now (no audio check).
- **Impact:** default renders are unchanged. With the switch on, 280 factory programs play darker piano layers.
