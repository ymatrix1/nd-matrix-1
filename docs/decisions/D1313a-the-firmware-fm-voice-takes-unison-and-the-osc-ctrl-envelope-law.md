### D1313a. The firmware FM voice takes Unison and the Osc Ctrl envelope law

- **Status:** accepted 2026-12-23.
- **Decided by:** task from the repository owner (FM against the LLE).
- **Context:** `--synth-fw-fm` ignored Unison and fed the stage depth `x` from the placeholder's `fm_amount + 0.4 x envelope`. Factory layers differed from the LLE by up to 100 dB of third-octave shape.
- **Decision:** `FmInputs::with_unison` writes the ARM's ratio, pan and level words. `x` is the spread word `s5`: knob and LFO as `fw_osc_ctrl`, plus `amount x level` for a positive Osc Env Amount and `|amount| x (1 - level)` for a negative one; the velocity factor `G / 128` scales the whole term.
- **Why:** The Unison words are the ARM capture of D1122. The envelope law reproduces fourteen LLE readings of `DM(0xC1F91)` within 0.002 ([fm-wave-lle-compare](../research/fm-wave-lle-compare.md) s3).
- **Alternatives:** Unison as detuned copies of the whole voice, as the placeholder (rejected: the firmware spreads inside one stage). Keep the `0.4` factor (rejected: the LLE reads 1.0).
- **Impact:** Only `--synth-fw-fm` renders change. No default change (D22). The LFO term is taken from `synth-osc-ctrl-law` and was not re-measured on FM.
