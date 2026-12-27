# Unison on the firmware stage waves

- **Checked:** 2026-12-23, OS v1.66.
- **Sources:** the committed numbers [data/synth-p-words.csv](data/synth-p-words.csv) (ARM apply function run, [synth-p-writer](synth-p-writer.md)) and the LLE captures of [wave-lle-p-words](wave-lle-p-words.md). No new firmware run; `program_sweep` over the local factory bank for the effect.
- **Question:** what does `kOscUnison` do on the ANALOG waves the engine plays with a firmware stage (audit G02: 95 programs where the knob does nothing)?

## Result

| Item | Finding | Tag |
|---|---|---|
| Words | Unison reaches the P block as `a` (lane weights and `P[16]`) and `b` (lane and second-oscillator detune) | VERIFIED (ARM run, synth-p-writer s4) |
| `a = b = Unison` | the saw type rows with this mapping equal the LLE words at Unison 0..3, ratios, weights and gain (`the_saw_mix_equals_the_words_the_lle_holds`); SUPER at Unison 3 holds the `a = 3` weights in the LLE | VERIFIED for those captures; all types since 2026-12-26 ([w15-synth-probes](w15-synth-probes.md) s2) |
| Noise stages (types 46 to 48) | Each lane runs its own generator: lane x starts at 3, lane y at 4, so Unison is stereo (correlation 0.707) and as loud as Unison 0 ("Noise and the other types") | VERIFIED (seeds, run), EMPIRICAL (width, level); ASSUMED (second oscillator seeds) |
| Single-oscillator stages | Unison 1: two lanes 2 cents apart, mixed by `cos, sin(pi / 8)`. Unison 2, 3: a second oscillator pair, `P[16]` down 3 dB | VERIFIED words |
| MULTI, SUPER | the same rows enter the existing word-fed stages, which write both lanes (below) | VERIFIED words and routing |

## In the engine

Opt-in `--synth-stage-unison` (`synth/p_unison.rs`): up to four stage states per voice (two oscillators, two lanes), lane x left and lane y right. MULTI and SUPER keep one stage state with both lanes. Default unchanged (same `render_hash`).

Factory bank, every fourth program (96): 22 change, level `-2.0 .. +0.8` dB (mean `-0.06`), no NaN, Inf or clipping.

Since 2026-12-26 the single-oscillator stage lanes start from the voice channel's own phase words (OS update file) and are not restarted by later notes ([synth-lane-phases](synth-lane-phases.md)).

## Lane y of MULTI and SUPER

The port first computed lane x only, so MULTI and SUPER stayed mono under the switch. The stage models `synth_stage_unison.py` and `synth_stage_super2.py` (320 of 320 oracle words each, both lanes) give output lane `i` the voice of lane `i` with weight `group[i]` and the voice of the other lane with `group[3 - i]` (VERIFIED):

```text
x = P[16] Sum_j (P[-16 + 4j] s_xj + P[-13 + 4j] s_yj)
y = P[16] Sum_j (P[-15 + 4j] s_yj + P[-14 + 4j] s_xj)
```

| Unison | MULTI 0..5 | SUPER 0..4 |
|---|---|---|
| 0 | mono | mono |
| 1 | mono (own and cross weights equal) | stereo through the second voice's weights |
| 2, 3 | stereo | stereo |

Against the LLE, one note per program, effects off, width as side over mid in dB (`tools/lle_full_census.py`, `lle_census_native --synth-stage-unison`, `lle_census_audio.measure`; EMPIRICAL, one run):

| Program | Layers (category, wave) | LLE | Switch off | Switch on | On, every voice starting at phase 0 |
|---|---|---:|---:|---:|---:|
| Andromeda | MULTI 1 | -8.4 | -30.0 | -10.6 | -6.7 |
| Dyn Octave Pad | MULTI 4 | -8.7 | -30.0 | -8.5 | -8.4 |
| Rising Sun | MULTI 2 | -9.2 | -8.5 | -9.1 | -11.4 |
| Silk Pad | SUPER 0 | -7.2 | -30.0 | -1.2 | -10.1 |
| Super Org Punch | SUPER 2 | -22.5 | -30.0 | -2.3 | -8.7 |
| Mega Line Whl | MULTI 1, SUPER 1, SUPER 0 | -10.8 | -30.0 | -3.6 | -10.2 |

`-30.0` is the floor (mono). The switch moves the level by 1.3 dB at most. MULTI widths follow the LLE. SUPER came out 6 to 20 dB wider, with the engine's ASSUMED start phases (the next section). The last column was a test build: a booted LLE does **not** start at phase 0.

## Start phases of the voice channels

Checked 2026-12-23, OS v1.66, LLE.

- The PNO core 2 image (ORG carries the same words) initialises one table per synth voice channel `c` in `0..16`, at DM `0xC2336 + 32 c`: sixteen phase words (lane x at even offsets, lane y one above) and then sixteen zeros.
- Up to the first note the words are unchanged (`--ticks 1499 --probe pno2:0xC2336:8`; also read at channels 2, 4, 6).
- The stage writes them from key-on (`--ticks 1600 --wwatch pno2:0xC2336:64`: store site `0x121E0C` is the only one on channel 0's sixteen phase words). With four note-ons the same site wrote channels 0 to 3. A DMA write would not show.
- Both probes are `NS4_LLE_FIR_ACCEL=1 lle_engine_run --dir WORLD --keep-boot-ports --volume 127 --fx-routing firmware --master-clock --fx-reverb off --note-on 1500:60:100` plus the options above. `WORLD` is `lle_full_census.build_world(WORLD, DIR, row, "dry")` for the census row of Bank A `Silk Pad` ([native-vs-lle-full-sound](native-vs-lle-full-sound.md) section 6).

Under the switch the engine now reads these tables from the OS update file (`NS4_WAVE_TABLES`, `synth/p_start_phases.rs`); the words stay out of the repository (D128). Without the file the ASSUMED spread stays. Engine voice slot `c` of every layer takes channel `c` on every note (ASSUMED: the firmware shares the channels between layers and a later note continues where the channel stopped).

Same method as above, width in dB (EMPIRICAL, one run per program; "before" is the ASSUMED spread):

| Program | LLE, effects off | Before | After | LLE, effects on | Before | After |
|---|---:|---:|---:|---:|---:|---:|
| Andromeda | -8.4 | -10.6 | -8.5 | 0.7 | -1.2 | 1.3 |
| Dyn Octave Pad | -8.7 | -8.5 | -8.5 | -3.0 | -5.0 | -5.5 |
| Rising Sun | -9.2 | -9.1 | -7.8 | -8.9 | -8.6 | -9.4 |
| Silk Pad | -7.2 | -1.2 | -4.5 | -6.9 | -1.3 | -4.8 |
| Super Org Punch | -22.5 | -2.3 | -5.5 | -19.7 | -0.5 | 0.1 |
| Mega Line Whl | -10.8 | -3.6 | -9.5 | 0.5 | -2.0 | -4.7 |

With effects off, five of six are within 2.7 dB (worst before: 7.2 among the five). Super Org Punch stays 17 dB too wide; it is also 16 dB quieter natively than in the LLE, from a cause not found here, so its width cannot be attributed. With effects on the result is mixed (Mega Line Whl moves away).

## Noise and the other types

Checked 2026-12-24, OS v1.66, LLE. One program per wave (`Smooth Lead` edited as in [synth-unison-phase](synth-unison-phase.md), effects off), C4, Unison 0, 1 and 3, native with `--synth-stage-unison --synth-unison-weights --synth-unison-sync`. Level against the wave's own Unison 0; width as side over mid in dB. EMPIRICAL, one run each.

| Wave | Unison 3 level: LLE / native | Unison 3 width: LLE / native |
|---|---|---|
| SUB OSC, SYNC 1, SYNC 6 | -0.2 to -0.4 / -0.1 to 0.0 | -7 to -6 / -7 |
| SHAPE Square, SHAPE SINE 0 | -0.4 to -0.5 / -0.2 to +0.1 | -6 / -7 to -6 |
| SUPER 0, MULTI 0 | -0.1, -0.3 / 0.0, -0.2 | -4, -9 / -3, -9 |
| SUPER 2 | +0.1 / +1.2 | -3 / 0 |
| Noise, MISC pink, before the lane seeds | 0.0 / +2.3 | -8 / mono |
| Noise, MISC pink, with them | 0.0 / 0.0 | -7.6 / -7.7 (noise), -7.8 (pink) |

The probe of `DM(0xB2EF9)` on a booted LLE reads 3 and `DM(0xB2EFA)` 4 before the first note (the same words on the PNO core 2 image read 5 and 6).

Re-run 2026-12-26: the three voice DSPs differ. Before the first note the booted LLE reads 5 and 6 on `pno2` (image words; `--wwatch` shows the noise stage storing there), 3 and 4 on `org2`, 1 and 2 on `org1`. The engine starts every slot from 3 / 4.

SUPER 2..4 stayed apart here (1.2 dB, 3 dB wider at Unison 3); closed below, "SUPER 2..4 inputs".

### SUPER 2..4 whole-stage check

Checked 2026-12-24, OS v1.66.

| Check | Result |
|---|---|
| `python tools/synth_wave_oracle.py --stage 0x124985 --trials 40` and `0x1247b6`, models with sign extension (now the default) | 320 of 320 words each (zero extension, the old default: 0 and 8 of 320) |
| `fw_super2.rs` `the_word_mix_of_both_lanes_equals_the_stage_model` (12 whole-stage cases of `tools/synth_stage_golden10.py`: pitch, spread, gain, ratios, phases, four weight groups) | both lanes within `2e-3` of the largest sample; swapping the two cross groups fails it |

So the Rust word mix equals the bit-exact stage model. The gap was in the inputs (next section but one).

### Channels of Lush Pluck, Super Org Punch and Shoreline

`--ticks 1700 --wwatch pno2:0xC2336:512` (all 16 channel tables), one C4, effects off. One run each.

| Program | SUPER layers | Stage store site | Phase words written |
|---|---|---|---|
| Super Org Punch | A SUPER 2 | `0x124A68` (SUPER 2..4), 1432 stores | `0xC2336..0xC233D` (channel 0, 8 words) |
| Shoreline Whl | B SUPER 2 | `0x124A68`, 1432 stores | the same |
| Lush Pluck Whl | A SUPER 0, B SUPER 4 | `0x121E0C` (SUPER 0), 2864 stores; none from `0x124A68` | `0xC2336..0xC2345` (channel 0, 16 words) |

- Super Org Punch and Shoreline have one SUPER layer, and its first note runs on channel 0, the channel the engine takes for voice slot 0. The allocation across layers cannot explain their width.
- Lush Pluck: the SUPER 4 stage of layer B was not seen storing phases on any of the 16 tables (`pno1`, `org1`, `org2`: no store at all). Why was not traced (layer not voiced in this run, or phases kept elsewhere), so its gap may come from there.
- Sites `0x1206DF..0x120709` also store a few words above the sixteen (`0xC2346..`); their role was not traced.

## SUPER 2..4 inputs: table and band

Checked 2026-12-24, OS v1.66, LLE, one C4 per run, waves from `Smooth Lead` as above, effects off.

Probes of a booted LLE at the stage call:

```
NS4_LLE_FIR_ACCEL=1 lle_engine_run --dir WORLD --keep-boot-ports --volume 127 --fx-routing firmware \
  --master-clock --fx-reverb off --note-on 1500:60:100 --ticks 1700 --probe pno2:ADDR:8
```

`WORLD` as in "Start phases of the voice channels", for the edited program of the wave. `ADDR` (8 words per probe): `0xC167A..0xC16B1` (P words), `0xC1F76..` and `0xC1F90` (pitch, spread), `0xC2336` (phases), `0x9631F + 8 n` (rows), `0xB6F80` and `0xB6F88` (table words).

| Input | Where | LLE | Port before | Verdict |
|---|---|---|---|---|
| P ratios, groups, gain | `0xC167A..` (`P = 0xC169A`) | the committed rows of the type at Unison 0, 1 and 3 | the same | equal |
| Spread word | `DM(0xC1F91)` | `0.00024` (knob 0) | 0 | taken as equal: `2.4e-4` against a spread offset of `0.06` |
| Start phases | `0xC2336..0xC233D` | the channel table, stepping by `(rho_j v + 1 - v) 2 f` | the same | equal |
| Pitch word `f` | `DM(0xC1F79)` | `0.0060203`, the SY increment | `2 i_sy` | **port one octave high** in the band index and the fade |
| Row table | PM `0x9631F` | per wave: that of the wave's own registry table | the boot table (`Second`) | **wrong table** |
| Table words | buffers `0xB6F80 / 0xB6F88` | found in one record of the 55 only | the boot table | **wrong table** |

The tables the wave selection loads (`synth-stage-models-13` s2 registry, `tools/synth_wave_registry.py`):

| Wave | Table id | Record |
|---|---:|---|
| SUPER 2 | 8 | `FullOrganPlus` |
| SUPER 3 | 24 | `SawBright` |
| SUPER 4 | 25 | `SqrBright` |

The port now reads the wave's table from the installed tables of the user's OS image (the 46 the WAVE bank uses) and takes `f = i_sy` ([D1452](../decisions/D1452-super-2-4-load-their-own-wavetable.md)). They are installed by `NS4_WAVE_TABLES`, by `--synth-wave-tables PATH` (also together with `--no-synth-wave-bank`) and by the plugin's saved file. `--no-synth-wave-bank` only blocks the environment variable. With none installed the boot table stays, which is not what the instrument loads.

Level against the wave's own Unison 0 and width (side over mid), dB, after the fix. EMPIRICAL, one run each, `--synth-stage-unison --synth-unison-weights --synth-unison-sync`:

| Wave | U1 level: LLE / native | U1 width | U3 level: LLE / native | U3 width |
|---|---|---|---|---|
| SUPER 2 | -0.0 / -0.0 | -14 / -14 | +0.1 / +0.1 | -3 / -3 |
| SUPER 3 | +0.1 / +0.1 | -13 / -13 | +0.3 / +0.3 | -3 / -3 |
| SUPER 4 | +0.0 / +0.0 | -14 / -14 | +0.0 / +0.1 | -3 / -3 |

Before the fix U3 was +1.0 to +1.2 dB and -1 to 0 dB wide.

SUPER 2..4 stayed apart here (1.2 dB, 3 dB wider at Unison 3); closed below, "SUPER 2..4 inputs".
So the Rust word mix equals the bit-exact stage model. The gap was in the inputs (next section but one).
## SUPER 2..4 inputs: table and band

Checked 2026-12-24, OS v1.66, LLE, one C4 per run, waves from `Smooth Lead` as above, effects off.

Probes of a booted LLE at the stage call:

```
NS4_LLE_FIR_ACCEL=1 lle_engine_run --dir WORLD --keep-boot-ports --volume 127 --fx-routing firmware \
  --master-clock --fx-reverb off --note-on 1500:60:100 --ticks 1700 --probe pno2:ADDR:8
```

`WORLD` as in "Start phases of the voice channels", for the edited program of the wave. `ADDR` (8 words per probe): `0xC167A..0xC16B1` (P words), `0xC1F76..` and `0xC1F90` (pitch, spread), `0xC2336` (phases), `0x9631F + 8 n` (rows), `0xB6F80` and `0xB6F88` (table words).

| Input | Where | LLE | Port before | Verdict |
|---|---|---|---|---|
| P ratios, groups, gain | `0xC167A..` (`P = 0xC169A`) | the committed rows of the type at Unison 0, 1 and 3 | the same | equal |
| Spread word | `DM(0xC1F91)` | `0.00024` (knob 0) | 0 | equal |
| Start phases | `0xC2336..0xC233D` | the channel table, stepping by `(rho_j v + 1 - v) 2 f` | the same | equal |
| Pitch word `f` | `DM(0xC1F79)` | `0.0060203`, the SY increment | `2 i_sy` | **port one octave high** in the band index and the fade |
| Row table | PM `0x9631F` | per wave: that of the wave's own registry table | the boot table (`Second`) | **wrong table** |
| Table words | buffers `0xB6F80 / 0xB6F88` | found in one record of the 55 only | the boot table | **wrong table** |

The tables the wave selection loads (`synth-stage-models-13` s2 registry, `tools/synth_wave_registry.py`):

| Wave | Table id | Record |
|---|---:|---|
| SUPER 2 | 8 | `FullOrganPlus` |
| SUPER 3 | 24 | `SawBright` |
| SUPER 4 | 25 | `SqrBright` |

The port now reads the wave's table from the installed tables of the user's OS image (the 46 the WAVE bank uses) and takes `f = i_sy` ([D1452](../decisions/D1452-super-2-4-load-their-own-wavetable.md)). They are installed by `NS4_WAVE_TABLES`, by `--synth-wave-tables PATH` (also together with `--no-synth-wave-bank`) and by the plugin's saved file. `--no-synth-wave-bank` only blocks the environment variable. With none installed the boot table stays, which is not what the instrument loads.

Level against the wave's own Unison 0 and width (side over mid), dB, after the fix. EMPIRICAL, one run each, `--synth-stage-unison --synth-unison-weights --synth-unison-sync`:

| Wave | U1 level: LLE / native | U1 width | U3 level: LLE / native | U3 width |
|---|---|---|---|---|
| SUPER 2 | -0.0 / -0.0 | -14 / -14 | +0.1 / +0.1 | -3 / -3 |
| SUPER 3 | +0.1 / +0.1 | -13 / -13 | +0.3 / +0.3 | -3 / -3 |
| SUPER 4 | +0.0 / +0.0 | -14 / -14 | +0.0 / +0.1 | -3 / -3 |

Before the fix U3 was +1.0 to +1.2 dB and -1 to 0 dB wide.

## All stage waves at Unison 1 to 3

Checked 2026-12-24 with the SUPER 2..4 fix and again 2026-12-26 on `main` at `4a39194d3` (same numbers to the printed digits), OS v1.66, LLE. 36 waves x Unison 0..3 (144 runs, none failed): `Smooth Lead` edited per wave, detune 0, C4, velocity 100 (LLE 100), effects off, the first 0.45 s of the note. Level is against the wave's own Unison 0; width is side over mid, floored at -20 dB for the errors below. Numbers: [data/synth-stage-unison-sweep.csv](data/synth-stage-unison-sweep.csv) (absolute level dBFS and width dB). EMPIRICAL, one run each.

Error against the LLE over the 108 cases with Unison above 0, dB:

| Native | Level: median / p90 / max | Width: median / p90 / max | Width within 1.5 dB |
|---|---|---|---:|
| default | 1.19 / 3.18 / 7.5 | 8.17 / 14.78 / 22.7 | 13 of 108 |
| `--synth-stage-unison` | 0.38 / 5.71 / 7.7 | 1.67 / 16.33 / 22.7 | 49 of 108 |
| `--synth-stage-unison --synth-unison-sync` | 0.10 / 0.34 / 0.9 | 0.35 / 0.85 / 3.0 | 104 of 108 |

- `--synth-stage-unison` alone does not hold: the single oscillator stages of SYNC, SHAPE and SHAPE SINE start their lanes apart, up to 4.5 dB low and nearly as wide as mid at Unison 2 and 3, where the LLE is -13 to -19 dB wide. It is right only with the unison voices started in phase.
- The four cases over 1.5 dB with both switches are `SYNC 0` Unison 2 and `MISC 1` (low passed noise) Unison 1 to 3 (width -9 against -6 dB).
- Scope of a flip: the switch only reaches the stage waves. The signature bank demos (`signature-bank-demos.md`, pull request 1471, rendered with `--synth-stage-unison` as a candidate switch) match the LLE on Voyage BA and i Saw it ALL, close part of Dirt 808 BA, move Synth Wav80 1 dB away, and leave Nice PL and Klynikallin byte identical and 3.3 to 3.4 dB narrower than the LLE (cause not shown). Those renders were not repeated here (third party programs, not downloaded), and it is not known whether they used `--synth-unison-sync`.
- PURE waves alone do not explain the narrow demos. Same method as the stage wave sweep, PURE waves 0 to 5 at Unison 1 to 3 (checked 2026-12-24, OS v1.66, `main`): the default is up to 4.4 dB low and far wider than the LLE (width +5 against -18 dB at worst), not narrower; with `--synth-unison-sync` level is within 0.4 dB and width within 1 dB. EMPIRICAL, one run each. Where Nice PL and Klynikallin lose width is elsewhere in those programs (effects, layer pan or layer balance: not separated).
- **Where this leaves a flip:** `--synth-stage-unison` needs `--synth-unison-sync`, which flip batch 2 (D1467) left to the owner because one hardware clip scores worse with it ([flips-to-validate](flips-to-validate.md)). No default changes here.

## Not covered

- No LLE tap of a single-oscillator stage with Unison above 0, and no hardware recording: the lane-to-output routing is the reading of the WAVE stage (`fw_wave.rs`), not traced per stage.
- Start phases of the added lanes and oscillators of the single-oscillator stages are the engine's unison phases, or 0 with `--synth-unison-sync` (ASSUMED in both cases; only PURE square and saw were measured, [synth-unison-phase](synth-unison-phase.md)).
- MULTI and SUPER: a later note does not continue the channel's phases, and the channel allocation across layers is not modelled.
- Start phases on a hardware instrument, and after it has played.
- SAMPLES and FM layers (audit G04) and the waves without a stage (they keep the VA unison) are unchanged.
