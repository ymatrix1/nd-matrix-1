# Synth Unison and the FM oscillator over the factory programs, against the LLE

- **Checked:** 2027-01-02, `main` at `c923792e7`, OS v1.66, release build, `NS4_WAVE_TABLES` set.
- **Sources (local, never committed):** factory backup v1.66, chip images and `lle_engine_run` built from the pinned OS update (152 oracle runs, none failed). Data (numbers and program names only, D20, D128): [synth-unison-fm-census.csv](data/synth-unison-fm-census.csv) (default engine), [synth-unison-fm-switches.csv](data/synth-unison-fm-switches.csv), [synth-sample-unison-level.csv](data/synth-sample-unison-level.csv).
- **Question:** for `synth.unison.sample`, `synth.unison.level` and `synth.osc.fm` ([feature-gap-census](feature-gap-census.md)): what can be ported, and does anything meet [D2026](../decisions/D2026-standing-approval-for-firmware-proven-sound-changes.md)?

Every figure is EMPIRICAL: one deterministic run, note 60, velocity 100.

## 1. Default engine against the LLE

76 programs use at least one of the three. Median absolute gap, effects on; level is relative to the median dry gap of the oracle configuration. Limits: level 3, colour 4, width 10 dB.

| Feature (programs) | Level | Colour | Width | Over the limit: level / colour / width |
|---|---:|---:|---:|---|
| Unison on a sample layer (17) | 2.9 | 4.3 | 1.9 | 7 / 9 / 3 |
| FM oscillator (25) | 2.1 | 3.3 | 1.9 | 10 / 9 / 2 |
| Unison off the stage waves and FM (36) | 1.7 | 3.1 | 0.8 | 12 / 11 / 0 |

These are whole programs, so other engines and layers are in every figure.

## 2. Switches

Against the default, on the programs whose gaps a switch moves. "Closer" and "further": the summed excess over the limits moves by more than 0.1 ([synth-fw-cutoff](synth-fw-cutoff.md) s6).

| Switch | Moved | Closer | Further | Summed excess, limit units |
|---|---:|---:|---:|---|
| `--sample-unison-fw` | 12 | 7 | 2 | 14.9 to 11.8 |
| `--legacy-synth-fw-fm` | 22 | 2 | 16 | 8.7 to 48.5 |
| `--synth-unison-sync` | 0 | 0 | 0 | unchanged |

## 3. FM oscillator

- The firmware FM voice (default since D1595) is far closer than the old one. Nothing to flip.
- The stage itself was already compared with the chip: with a flat envelope the median spectral difference is 0.07 dB over 39 layers ([fm-wave-lle-compare](fm-wave-lle-compare.md) s2), and the depth `x` follows the knob, LFO and envelope law read from the LLE (s3). The census rule "level and x assumed" is older than that.
- What that note leaves open is the oscillator envelope time (owned by the envelope work) and the note-on operator phases of five layers. **No FM code is ported here.**

## 4. Unison off the stage waves and FM

- Pan and loudness are the firmware's words ([D1948](../decisions/D1948-unison-pan-by-the-firmware-weights.md), D1151). The census label "from a recording" is out of date for Analog and WAVE.
- The free start phases remain. `--synth-unison-sync` moves nothing with the OS update file. The channel phases are the opt-in `--synth-voice-channels`: 8 better, 3 worse on 2026-12-29 ([synth-unison-census](synth-unison-census.md) s1); not measured again here. **Nothing new to port.**

## 5. Unison on a sample layer

The port exists: `--sample-unison-fw` ([synth-sample-unison](synth-sample-unison.md)); its zones, pan words and detune equal the chip's messages.

Two programs get further from the LLE:

| Program | Added excess |
|---|---:|
| `Glass Pad` | 0.51 |
| `Soul Bass Split` | 0.15 |

Each has one sample layer with Unison. Soloed, effects off, RMS that Unison adds over the same layer with Unison off (`tools/synth_sample_unison_level.py`):

| Program | LLE | Default | `--sample-unison-fw` |
|---|---:|---:|---:|
| `Glass Pad` | +2.7 | -8.7 | +6.4 |
| `Soul Bass Split` | -1.0 | -1.6 | +2.3 |

- The port adds **3.3 to 3.7 dB more than the LLE** on both. On `Glass Pad` it still improves the timbre (colour gap of the soloed layer 8.4 to 2.7 dB) and replaces an 11 dB level error.
- The messages of a Unison run differ from a run without it only in what goes to the SY chip: zone, detune and pan words. The pan words are the ones the port uses. No level word was found, so there is none to port.
- `--sample-map-gain` does not close it (with it, the port adds 7.4 on `Glass Pad`).
- **Cause not found.** Not checked: whether the harness streams the neighbour zone's data with the level the instrument would, and how each side scales that zone's PCM.
- `Soul Bass Split` also loses stereo width natively with the switch (side over mid -21.4 against -8.1 dB on the LLE). Not traced.

## 6. D2026 for `--sample-unison-fw`

| Condition | State |
|---|---|
| 1 Algorithm and mapping `VERIFIED` | zones, pan and default detune yes; Unison changes on a held note and custom detune words are `ASSUMED` |
| 2 Committed LLE check | `sample_unison_check.py` (words), the census tools (audio) |
| 3 Legacy opt-out | not built: no flip |
| 5 No program worse without explanation and fix | **fails**: 2 further, cause not found |

It stays opt-in. No default changed, so there is no `render_hash` or program sweep to compare. The 17 clip guard was not run.

## Follow-ups

- Find where the 3.5 dB of the sample Unison comes from: read the SY chip's per-voice output for one Unison note and compare it zone by zone with the native PCM.
- Census wording: the `synth.osc.fm` and `synth.unison.level` rules describe an older state.

## Reproduce

`W` is a `lle_full_census.py` work directory over the programs that use the three features, `DIR` the chip images (`python -I tools/gated_ci.py fetch`).

```bash
uv run python tools/lle_full_census.py run --work W --lle-dir DIR --backup BK.ns4b --only-file names.txt
uv run python tools/lle_census_metrics.py measure --work W --out census.csv
uv run python tools/lle_census_variants.py --work W --backup BK.ns4b --out switches.csv --jobs 1 \
    --only sample-unison-fw --only legacy-synth-fw-fm --only synth-unison-sync
uv run python tools/synth_sample_unison_level.py --work W --lle-dir DIR --backup BK.ns4b \
    --out level.csv --layer Bank_F__Glass_Pad:1 --layer Bank_B__Soul_Bass_Split:1
```

The names were the programs that hit the three rules of `tools/program_gap_synth.py`.
