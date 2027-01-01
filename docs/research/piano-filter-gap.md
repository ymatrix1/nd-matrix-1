# The piano filter gap against the LLE: de-emphasis and timbre together

- **Checked:** 2027-01-01 (bean `ns4-pflt`)
- **Sources (local, never committed):** OS v1.66 update file and images (container fnv1a64 `5fd75f195e3671be`), factory bank v1.66; `tools/lle_full_census.py`, `tools/lle_piano_filter_gap.py`, `tools/lle_piano_filter_words.py`.
- **Question:** how much of the native piano's distance from the LLE is the firmware's layer filter, does the core pick the same filter words, and can it be the default?

Tags follow `.agents/rules/provenance-in-code.md`.

## 1. The two halves

The sample DSP runs each piano layer through 12 sections: section 0 is the sound's de-emphasis ([piano-deemphasis](piano-deemphasis.md)), sections 1..11 the `kEq` timbre row ([piano-timbre-gain](piano-timbre-gain.md) s7). The core has one opt-in for each (`--firmware-piano-deemphasis`, `--firmware-piano-timbre`), and the default plays neither. Earlier assessments judged one switch at a time ([D2035](../decisions/D2035-piano-deemphasis-default.md), [piano-timbre-gain](piano-timbre-gain.md) s11).

## 2. The core picks the firmware's words

All 155 factory programs with a piano, both layers where two sound. The coefficient block is read from the running LLE and compared with the row the core's maps pick from the file class, header byte `0xB5` and the stored `kEq` ([data](data/piano-filter-words.csv)).

| Layer | Blocks read | Section 0 equal | Sections 1..11 equal |
|---|---:|---:|---:|
| A | 154 | 154 | 154 |
| B | 35 | 35 | 35 |

VERIFIED (run): the preset and header to coefficient mapping, on the factory set. Layer B's words are in block 2 (`0xB21C3`), not block 1: the ARM plays layer B on its third piano core.

```bash
uv run python tools/lle_full_census.py run --work W --lle-dir DIR --backup BK.ns4b --only-file PIANO_PROGRAMS
uv run python tools/lle_piano_filter_words.py --work W --lle-dir DIR --code target/fw_unpacked/bank0_CODE.bin --out words.csv
```

## 3. Audio

Note 60, velocity 100, native against LLE, the four variants against the same oracle renders ([data](data/piano-filter-gap.csv)). Gaps as [native-vs-lle-full-sound](native-vs-lle-full-sound.md) s2. Piano-only programs, without the two To Rotary ones (their oracle is read before the filter): 81. EMPIRICAL, one run each.

| Dry colour gap | Default | Timbre only | De-emphasis only | Both |
|---|---:|---:|---:|---:|
| Median (dB) | 1.6 | 1.7 | 1.6 | **0.0** |
| Programs within 0.5 dB | 6 | 4 | 32 | **58** |
| Programs over 4 dB | 14 | 5 | 12 | **6** |

| Both against default, 81 programs | Closer | Same (0.2 dB) | Further |
|---|---:|---:|---:|
| Dry colour | 69 | 10 | 2 |
| Wet colour | 65 | 10 | 6 |

All 155 piano programs, mixed ones included: dry colour 102 closer, 35 same, 18 further; wet 96, 43, 16. A mixed program's number includes its other engines.

```bash
NS4_WAVE_TABLES="<os-update>.exe" uv run python tools/lle_piano_filter_gap.py --work W --backup BK.ns4b --out gap.csv
```

## 4. What is left

| Programs | Finding | Tag |
|---|---|---|
| Further on dry colour: `Classic Wah Clav`, `Felt Tines` | Cause not traced | |
| Further on wet colour: `Stereo Wah Clav`, `Marimba`, `Piano Room`, `LoFi Piano`, `Stage Pianos 1`, `Wah EP Ondre J` | Cause not traced. Two are wah programs ([wah-colour-gap](wah-colour-gap.md)) | ASSUMED |
| Over 4 dB with both: `C and G`, `Stage Pianos 1`, `Unstable CP`, `Live CP Grand`, `CP Chorus Grand`, `Ultimate Ballad` | Their filter words equal the core's (s2), so the rest is not the coefficients. Cause not traced | VERIFIED (words), cause open |

## 5. Decision: both stay opt-in

| [D2026](../decisions/D2026-standing-approval-for-firmware-proven-sound-changes.md) condition | State |
|---|---|
| 1. Algorithm and mapping VERIFIED | **Mapping: met** (s2). **Algorithm: not met.** The word order and the accelerator behaviour rest on the HRM and a model of it, which the LLE also runs; the rate rests on an ASSUMED board clock ([piano-deemphasis](piano-deemphasis.md)) |
| 2. Committed LLE check | Met (s2, s3) |
| 3. Legacy opt-out | Not built; needed with a flip |
| 4. `render_hash`, 384 program sweep, 17 clip guard | Not run |
| 5. No program worse without a fix | **Not met** (s4) |

No default changes. Condition 1 needs the owner's ruling whatever else is done.

## Implications

- The two switches belong together: each alone leaves the median where it was.
- A default flip also needs a rule for a user without the OS file: de-emphasis needs none, the timbre rows do, and de-emphasis alone makes some programs worse ([piano-deemphasis](piano-deemphasis.md), `Classic Wurly`).

## Follow-ups

1. Owner: do the HRM model and the design rate count as VERIFIED for condition 1?
2. Trace the programs of s4.
