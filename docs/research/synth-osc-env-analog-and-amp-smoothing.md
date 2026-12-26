# Osc Env Amount on analog waves, and amp envelope smoothing: what is left to port

- **Checked:** 2026-12-23 (`main` at `cc717364`), OS v1.66.
- **Sources (local, never committed):** factory bank v1.66, ORG core 2 image (`sharc-sys`, `sharc-org`), `lle_engine_run` after #1317. Data (numbers and program names only, D20, D128): [synth-osc-env-analog-census.csv](data/synth-osc-env-analog-census.csv).
- **Question:** two synth items were still listed as not ported: Osc Env Amount on analog waves ([audio-remaining](audio-remaining.md) row 22, [morph-census](morph-census.md)) and amp envelope smoothing (ROADMAP 7b).

## 1. Osc Env Amount on analog waves: already ported

`--synth-fw-osc-ctrl` (PR 1273) adds the oscillator envelope term to the control words the analog stages read ([synth-osc-ctrl-law](synth-osc-ctrl-law.md) s1). The older "not ported" lines described the engine before it.

| Check | Result | Tag |
|---|---|---|
| `python tools/synth_osc_ctrl_law.py --image DIR/core2_sram.bin` | words equal the model, worst error 7.8e-6 | VERIFIED (oracle) |
| Factory layers with an analog wave, non-zero Osc Env Amount and Env To Pitch off | 29 layers in 25 programs (layer enable not checked) | EMPIRICAL (decode) |
| Of those 25 programs, renders the switch changes | 22 (the switch also changes the knob and LFO terms) | EMPIRICAL |
| Against the LLE, excess over the census limits, default then switch | 66.7 then 55.2; 10 better, 6 worse; median colour gap 8.75 then 7.61 dB | EMPIRICAL (one note) |

Method of the last row: [synth-env-law-census](synth-env-law-census.md) s1, `tools/synth_env_law_census.py`, 0.33 s held note. The switch stays opt-in; a flip needs the D22 clips.

## 2. Amp envelope smoothing: no smoother found on the control side

ORG core 2, `Smooth Lead` recall with its ADR words and key, strip 0 word 53 = 1.0 and strip 6 word 53 = 0 (velocity setting 0), taps every pass.

| Observation | Result | Tag |
|---|---|---|
| Voice gain `DM(0xC10B6)` against amp chain `DM(0xC1174)` times velocity gain `DM(0xC10B4)` | equal on the same pass, maximum relative error 0 over 37,999 passes with a non-zero product | VERIFIED (oracle) |
| Amp chain poked to 0 at pass 6000 (the decay floor then holds it at 0.5) | the gain word goes 0.986 to 0.5 in one pass, no ramp | VERIFIED (oracle) |
| Reader of the gain word | loads at pc `0x127ce7` (ORG) and `0x127cec` (PNO), once per pass (`lle_engine_run --rwatch`) | VERIFIED (run) |
| Voice record `DM(0xC1F89)` and the buffer at `DM(0xC2C4E)` under the same step | unchanged, so neither carries the amp gain in this harness | VERIFIED (oracle) |

So the gain target is not filtered before it reaches the audio side. **The audio side does not ramp it inside a pass** (2026-12-24, VERIFIED, run): all 8 words of a pass take one gain ([synth-voice-output-stage](synth-voice-output-stage.md)). The one smoother found on a synth voice gain is the SY pole 0.979 per frame ([synth-voice-control](synth-voice-control.md) s4), already ported as the opt-in `SynthLayer::gain_dezipper`. Nothing new is ported.

## Implications

- No engine change.
- The ROADMAP item stays open until the audio-side multiply is found.

## Follow-ups

- Done 2026-12-24: the loop that reads `DM(0xC10B6)` is the Filter Drive stage and it does the multiply ([synth-voice-output-stage](synth-voice-output-stage.md)).
- Score `--synth-fw-osc-ctrl` on the D22 clips (owner's machine).
