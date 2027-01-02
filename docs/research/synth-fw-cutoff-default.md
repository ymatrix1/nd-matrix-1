# The firmware cutoff path as the default: before, after and every worse case

- **Checked:** 2027-01-01, OS v1.66, release build, `NS4_WAVE_TABLES` set. "Before" is `main` at `9aed13989`, "after" the same with the flip ([D2160](../decisions/D2160-synth-fw-cutoff-default.md)).
- **Sources (local, never committed):** factory backup v1.66, chip images and `lle_engine_run` (oracle renders of [synth-filter-gaps](synth-filter-gaps.md)). Data (numbers and program names only, D20, D128): [synth-fw-cutoff-default-bank.csv](data/synth-fw-cutoff-default-bank.csv), [synth-fw-cutoff-layers.csv](data/synth-fw-cutoff-layers.csv).
- **Question:** what does the flip change, and is any program that moves away from the LLE a fault of the port?

Every figure is EMPIRICAL: one deterministic run of the harness.

## 1. Factory bank against the LLE

The 233 programs with a filtered synth layer; note 60, velocity 100, effects on. In the CSV `base_*` is the new default and `new_*` the `--legacy-synth-fw-cutoff` path. Rule of [synth-fw-cutoff](synth-fw-cutoff.md) s6 (summed excess over the limits, moves by more than 0.1).

The switch moves 152 programs: the new default is closer on 61 and further on 11.

## 2. Each filtered layer alone

`tools/synth_filter_layer_response.py`: one oscillator layer, effects off, filter on minus filter off, third octaves; rms difference of that response from the LLE's. Level and timbre of the source cancel, so this judges the filter alone. Sample layers are not covered (`render-patch` loads no sample). 11 programs: the 11 below less `Stereo AnaStr II` (sample only), plus `Sidechain String`.

On most layers the new path is much closer than the fitted one (for example `Flautando Pad` layer B 0.2 against 7.0 dB, `Hera Pad Whl` layer A 0.3 against 6.6). Where a layer stays far off, one setting was switched off or changed at a time, on both sides:

| Layer | Default / legacy, dB | Finding | Cause |
|---|---|---|---|
| `Space Drama II` B (Ladder24) | 6.4 / 2.5 | LFO off: 0.2 / 4.6. Same depth at LFO rate knob 110 (averages out): 0.3 / 3.9 | The phase of the free-running LFO in the measured window. Not the cutoff port |
| `Widthh` A (BandPass) | 5.2 / 4.9 | Envelope amount 0: 0.0 / 11.3 | Shows only with the envelope at full amount (knob 127). ASSUMED: the chip runs the stage at 2F and reaches corners the engine's host rate cannot. Both paths have it |
| `Rich FM Pad Whl` C (FM, LP12) | 7.6 / 10.1 | Drive off: 0.3 / 2.5 | Filter Drive on an FM layer, whose stage input level is ASSUMED ([D1448](../decisions/D1448-filter-drive-input-in-chip-units.md)). Both paths have it |
| `Marimba Pad Whl` B (WAVE, LP12) | 5.2 / 5.9 | Envelope, LFO and unison each off: 5.0 to 5.5 / 5.6 to 6.2 | **Not found.** Both paths have it |
| `Hera Pad Whl` C (PURE wave 6, LP24) | 3.7 / 4.6 | Envelope, LFO, resonance each off: 3.4 to 3.8 | **Not found.** Both paths have it |
| `Ice Pad` B (WAVE, LP12) | 3.4 / 8.6 | not traced further | **Not found** |
| `Rudiments` A, B, C | 2.2 to 3.3 / 2.6 to 5.5 | not traced further | **Not found**; closer than the fitted path |

## 3. The 11 programs further from the LLE

No fault of the cutoff port was found, so no engine value was changed. Level and colour are native minus LLE in dB, fitted path then default.

| Program | Added excess | Level | Colour | What is known | Fixed |
|---|---:|---|---|---|---|
| `Rich FM Pad Whl` | 0.76 | -2.9 to -3.6 | 5.6 to 7.8 | Layers A and B within 0.6 dB with the default; C is the Drive case above. Each FM layer alone was closer with the switch ([synth-unison-census](synth-unison-census.md) s3) | no |
| `70s CP Strings` | 0.35 | 4.7 both | 13.6 to 15.0 | Filtered layers within 0.9 dB (fitted 3.0). Most of the colour gap is there without the filter ([synth-fw-cutoff](synth-fw-cutoff.md) s6.1) | no |
| `Digi Keys Pad` | 0.20 | -4.3 to -4.9 | 1.4 to 1.7 | Filtered layers within 0.6 dB (fitted 2.9). The level gap comes from outside the layer's filter response; not traced | no |
| `Flautando Pad` | 0.20 | 3.1 to 3.7 | 2.7 to 1.9 | The filtered layer is within 0.2 dB (fitted 7.0), 1.1 dB louder than the LLE through the filter. Colour is closer | no |
| `Ice Pad` | 0.19 | 5.1 to 5.6 | 3.8 to 4.1 | Level gap present with every filter off (s6.1); layer B above | no |
| `Stereo AnaStr II` | 0.16 | 2.2 both | 4.5 to 5.1 | Sample layer, not in the layer check. Gap present with the filter off (s6.1) | no |
| `Hera Pad Whl` | 0.14 | 5.9 to 6.7 | 4.5 to 0.6 | Level gap present with every filter off (s6.1); colour much closer; layer C above | no |
| `Marimba Pad Whl` | 0.13 | -4.2 to -4.6 | 2.0 both | Level gap present with every filter off (s6.1); layer B above | no |
| `Widthh` | 0.13 | 4.6 to 5.0 | 5.3 both | Level gap present with every filter off (s6.1); layer A above | no |
| `Rudiments` | 0.13 | -3.6 to -4.0 | 3.5 to 3.8 | Level gap partly present with every filter off (s6.1); filtered layers closer | no |
| `Space Drama II` | 0.12 | -2.6 to -2.9 | 3.7 to 4.5 | The LFO phase case above | no |

Most of these count only because the program is already past the 3 dB level limit, so a few tenths of a dB move its excess.

## 4. The 17 hardware clips

**Not run** for this change: the video is not on the machine. The last run ([synth-fw-cutoff](synth-fw-cutoff.md) s4) scored the switch worse, mean 3.50 to 4.20, 11 of 17 clips. [synth-fw-cutoff-clips](synth-fw-cutoff-clips.md) gives what is known of why:

| Part | State |
|---|---|
| The fitted factors were fitted on these clips, so the default scored well on them by construction | explains the direction, not each clip |
| The clips' velocity, mod wheel and aftertouch are unknown; the harness assumes velocity 100 and controllers 0 | explains part, not confirmed ([synth-filter-clip-gap](synth-filter-clip-gap.md)) |
| `sine_pluck` is about 35 dB off under every option | not a filter question |
| The laser zap clip | **unexplained** |
| `pad_silk` much brighter, `mega_line` much darker: both lose a factor far from 1 | the factor is gone; why the hardware match needed it is **not found** |

## 5. Render hash and program sweep

`render_hash` is unchanged: `4fc15593baf1524a37765b8feeb6af50f80e7ecffcb9cef7ba27249f4fcc24d7` before and after at `9aed13989`. After merging `main` at `39e616fd2` the flip renders `cf5f80e0d9c4561e14d5c4356413fad9e77b31438c639b5dec0b0f1e496b098e`, the value recorded there without it. The golden segments have no layer with a cutoff factor or a filter envelope.

`program_sweep` over all 384 programs (notes 48, 55, 64, 72, default options), before and after ([synth-fw-cutoff-default-sweep.csv](data/synth-fw-cutoff-default-sweep.csv)):

| | Before | After |
|---|---:|---:|
| Programs with a clipped sample | 2 | 1 |
| Programs with a clamped frame | 3 | 2 |
| Silent, NaN or Inf | 0 | 0 |

174 programs change in RMS or peak by more than 0.05 dB. Their median RMS change is +0.04 dB, the range -13.4 to +5.6 dB; 4 move by more than 3 dB. The largest is `Unclocked Pad` (-13.4 dB), where the LLE level gap goes from +17.2 to +4.4 dB. No program starts to clip or falls silent.

## Follow-ups

- Run the 17-clip guard where the video is.
- Run BandPass, HighPass and the low passes at the chip's stage rate, which the `Widthh` case points to.
- Filter Drive level on FM layers (D1448).
- Trace the WAVE and PURE wave layers above that no single setting explains.

## Reproduce

Setup as in [synth-filter-gaps](synth-filter-gaps.md), with a finished census work directory `W` rendered natively by this build.

```bash
uv run python tools/lle_census_variants.py --work W --backup BK.ns4b --out bank.csv --jobs 1 --only legacy-synth-fw-cutoff
uv run python tools/synth_filter_layer_response.py --work W --lle-dir target/gated-lle --out layers.csv \
    --program Bank_A__Space_Drama_II --program Bank_E__Widthh
```

The one-setting-at-a-time runs of section 2 used a local script over the same functions; it is not committed.
