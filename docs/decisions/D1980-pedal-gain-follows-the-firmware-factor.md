### D1980. Pedal GAIN is the firmware's factor on the jack sample

- **Status:** proposed 2026-12-28 (decided when pull request 1980 is merged).
- **Decided by:** task of the orchestrating session (close the gap of bean `ns4-pgan`); the merge applies the default.
- **Context:** the engine multiplied the pedal travel by GAIN 1 to 10. The ARM multiplies the sample by `(64 + g) / 64` with `g` = GAIN - 1 ([panel-analog-inputs](../research/panel-analog-inputs.md) s4, s8).
- **Decision:** the firmware factor is the default on the control and swell pedals. `--legacy-pedal-gain` and `--legacy-all` restore the former law.
- **Why:** the function and its handlers were run on the image (`tools/arm_analog_laws.py check`, no difference). GAIN 1, the default, is bit-identical, and no program stores GAIN.
- **Alternatives:** opt-in (rejected: the old law has no evidence and reaches ten times what the instrument does).
- **Impact:** settings above 1 boost far less (73/64 at most), and on Nord SP-2 they lower the reading. ASSUMED: the converter's reference sample is taken without GAIN, the direction of the SP-2 sample, and values between two settings. `render_hash` output is identical to `main` at `e0c1faaf`.
