# Mixed programs in the LLE: the piano on the firmware routing

- **Checked:** 2026-12-25, OS v1.66, branch from PR #1566 (`69a5f1b7`) merged with `main` at `65cecb62`, release build.
- **Sources (local, never committed):** OS v1.66 update file and `Nord Stage 4 Factory Restore RevK v1.66.ns4b`; census image directory ([native-vs-lle-full-sound](native-vs-lle-full-sound.md) s6); `lle_engine_run`, `lle_layer_solo`, `tools/lle_layer_parity.py`, `tools/lle_full_census.py`.
- **Question:** why does a mixed program (piano with another engine) render no piano on the firmware routing, and can every engine sound in one LLE run?

Tags per `.agents/rules/provenance-in-code.md`. No default changed and no engine code touched.

**Superseded 2026-12-26** ([lle-piano-post-stage](lle-piano-post-stage.md), D1768): nothing has to re-open the gates, and `--smp-gates`, `--mixed-piano` and `--piano-post-stage` are removed. The commands below need the older tree.

## 1. Cause

| # | Finding | Tag |
|---|---|---|
| 1 | The firmware routing takes the piano from the SMP transmit ring, which the SMP post stage fills. Without help the ring stays 0 (`Boxxx`, probe `smp:0xB2000:40`, peak 0). | VERIFIED (run) |
| 2 | The post stage gates are the words `0x9403E`, `0x94042`, `0x94046`, `0x9404A`. The ARM's boot writes 1.0 to them and its post-recall settle job writes 0.0 a few hundred ticks later, before any key ([golden-audio](golden-audio.md) s22). | VERIFIED there |
| 3 | Writing 1.0 to the four words again at tick 1,000 makes the ring carry the note (`Boxxx`, peak 0.136), in the same run as the synth layers. | VERIFIED (run) |
| 4 | A MIDI Program Change does not reopen them: with `--pc` before the note the gates read 0 and the ring stays silent. | EMPIRICAL (`Boxxx`, 2 runs) |
| 5 | What writes 1.0 back on the instrument is still not known (OQ50, bean `ns4-d83b`). So the fix is a stand-in. | **ASSUMED** |

## 2. The stand-in

`lle_engine_run --smp-gates TICK` schedules the four writes. Default off. `tools/lle_full_census.py run --mixed-piano` and `tools/lle_layer_parity.py run --mixed-piano` use tick 1,000, then boot chips SMP, PNO, ORG and FX (SY for a sample layer) on the firmware routing.

| Check: `Boxxx` piano layer alone, effects off, 24,000 ticks, note 60 | Result | Tag |
|---|---|---|
| Firmware routing with gates against the assumed routing with `--smp-bus-tap` | correlation 0.9997, lag 2 frames, **-6.02 dB**, the same difference in all five time windows up to 0.99 s (release included) | EMPIRICAL (one program) |

ASSUMED reading of the 6 dB: the tap writes layer A into both pair buses ([lle-fx-routing](lle-fx-routing.md) s6), and the firmware route does not. A piano level measured with the tap is that much higher than one measured here.

## 3. Every layer of five mixed programs

Note 60, velocity 100. Level: RMS of both channels in dBFS from 30 ms after note on to note off. LLE on the firmware routing for every part, so all parts share one scale. `Sum gap` = LLE level of the whole program minus the power sum of the LLE solo parts.

`Boxxx`: note off at tick 60,000 (2.5 s), 72,000 ticks. Its synth layer B is silent on both sides in a 0.6 s window (arpeggiator).

| Part | Wet native | Wet LLE | Dry native | Dry LLE | Dry envelope correlation |
|---|---:|---:|---:|---:|---:|
| piano | -22.4 | -48.8 | -18.4 | -40.8 | 0.99 |
| synth A | -28.6 | -44.5 | -43.4 | -56.7 | 0.95 |
| synth B | -48.8 | -60.2 | -47.5 | -59.3 | 0.79 |
| synth C | -50.2 | -70.2 | -45.0 | -62.2 | 0.77 |
| all | -21.5 | -42.6 | -18.4 | -40.6 | 0.97 |
| Sum gap (LLE) | | +0.47 | | -0.03 | |

At note 43 the sum gaps are -0.24 (wet) and +0.03 dB (dry). The synth rows equal the runs of 2026-12-24 ([lle-layer-level-parity](lle-layer-level-parity.md) s2).

Others: note off at tick 16,000, 24,000 ticks. Cells are native / LLE, dry.

| Program | organ | piano | synth 1 | synth 2 | all | Sum gap dry / wet |
|---|---|---|---|---|---|---:|
| Grand Pad (piano, synth) | | -20.9 / -34.3 | -31.5 / -43.6 | | -20.8 / -34.7 | -0.91 / -0.24 |
| Felt Soft Str (piano, sample) | | -17.9 / -32.1 | sample -36.7 / -51.6 | | -17.7 / -32.0 | +0.04 / +0.16 |
| Piano Str Pad (piano, synth, sample) | | -21.7 / -35.1 | -47.0 / -55.7 | sample -58.9 / -61.0 | -21.6 / -34.6 | +0.44 / +0.26 |
| Church Layer 1 (organ, piano, synth) | -33.6 / -39.7 | -18.3 / -33.7 | -48.9 / -40.3 | | -18.4 / -30.7 | +1.31 / +1.09 |

## 4. The census with `--mixed-piano`

The same five programs through `lle_full_census.py run` (census note), without and with the flag. Without it the oracle plays no piano and is compared with the native render without its piano, so the two score columns compare different material.

| Program | Score without | Score with |
|---|---:|---:|
| Boxxx | 4.87 | 3.73 |
| Grand Pad | 3.80 | 1.38 |
| Church Layer 1 | 2.57 | 0.95 |
| Piano Str Pad | 1.65 | 1.34 |
| Felt Soft Str | 1.30 | 1.24 |

One limit is 1.0. `level_rel` uses the median of these rows alone, so do not compare these scores with the 384 program table.

## 5. What is not settled

- The gate stand-in: the instrument's reopening path is not found.
- A later program change closes the gates again; the harness does not rewrite them.
- One piano and one sample are bound per program, as before: a second piano layer with its own sound is not heard.
- Level gaps between native and LLE differ by engine (`Boxxx` piano 22 dB dry, synth A 13 dB; `Church Layer 1` synth louder in the LLE). Not attributed here. The LLE absolute scale is unknown.
- The 77 mixed programs of the census were not all rerun.

## 6. Reproduce

`D` is the census image directory, `BK` the factory backup, `W` a scratch directory (vendor-derived, keep it out of git).

```bash
cargo build --release -p nord-tools --bin lle_layer_solo --bin lle_engine_run --bin lle_census_native
target/release/lle_layer_solo BK "Program/Bank A/Boxxx.ns4p" W --ticks 72000 \
    --event 1500:on:60:100 --event 60000:off:60
uv run python tools/lle_layer_parity.py run --work W --lle-dir D --note 60 --mixed-piano
uv run python tools/lle_layer_parity.py report --work W
# the other programs: --ticks 24000, --event 16000:off:60, and --off 16000 for run and report
uv run python tools/lle_full_census.py run --work C --lle-dir D --backup BK --only-file list.txt --mixed-piano
uv run python tools/lle_census_metrics.py measure --work C --out mixed.csv
# finding 1: any piano option set of a mixed program, firmware routing, without --smp-gates
target/release/lle_engine_run ... --fx-routing firmware --probe smp:0xB2000:40
```

## Implications

- The LLE can now serve as an oracle for every engine of a mixed program, with one named stand-in.
- Piano level readings differ by 6 dB between the tap and the firmware route: state which one a number came from.

## Follow-ups

- Find the event that reopens the four gates (bean `ns4-d83b`).
- Rerun all mixed programs with `--mixed-piano`.

## 7. Piano-only programs through the post stage (bean `ns4-fsp1`)

- **Checked:** 2026-12-25, branch of PR #1575 plus `--piano-post-stage`, release build.
- **Question:** with the gates held open, what can be said about piano release and effect drive, which the unity bus tap could not judge?

`lle_full_census.py run --piano-post-stage` renders every piano through the SMP post stage and the firmware routing. All 83 piano-only factory programs, note 60, the census method ([native-vs-lle-full-sound](native-vs-lle-full-sound.md) s2). 79 compare; `Rotor Clav`, `Rotor EP`, `RoomUpright Whl` and `DistantGrand` are silent in the oracle. All **EMPIRICAL**, one run each.

| Programs of 79 | Bus tap | Post stage | Post stage, native `--piano-keyup-fw` |
|---|---:|---:|---:|
| Dry level over 3 dB from the run's median gap | 22 | 15 | 15 |
| Dry colour over 4 dB | 12 | 12 | 12 |
| Dry tail over 10 dB | 61 | 61 | **7** |
| Score at 1 or under | 6 | 10 | **36** |
| Median score | 1.60 | 1.48 | 1.05 |
| Median dry tail gap, native minus LLE (dB) | | -11.0 | -6.0 |

Data: [tap](data/piano-only-tap-1225.csv), [post stage](data/piano-only-post-stage-1225.csv), [post stage with key-up](data/piano-only-post-stage-keyup-1225.csv). The third run reuses the oracle renders of the second.

**Release.** The tail gap is the same on the tap and on the post stage, and most of it closes when the native side plays the key-up sample at the firmware level ([smp-bus-tap](smp-bus-tap.md) s5). So the default native key-up is quieter than the LLE's. The option exists and is off; turning it on by default is the owner's call (D22).

**Effects.** Effect share (wet minus dry, native minus LLE) over the programs that use the effect. A program counts under each of its effects, so these do not isolate one.

| Effect | Programs | Level dB, tap | Level dB, post stage | Colour dB, post stage |
|---|---:|---:|---:|---:|
| mod1 | 24 | -2.0 | -2.8 | 5.4 |
| mod2 | 34 | -1.1 | -2.3 | 3.9 |
| amp | 54 | -1.1 | -2.0 | 2.8 |
| comp | 34 | -1.2 | -2.3 | 2.7 |
| dly | 21 | -0.4 | -1.2 | 2.7 |
| rvb | 73 | -0.4 | -1.2 | 2.0 |

**Wah.** The sources match and the effected sound does not, so the gap is in the effect path (traced later: [wah-colour-gap](wah-colour-gap.md)):

| Program | Dry colour dB | Wet colour dB |
|---|---:|---:|
| Classic Wah Clav | 0.8 | 17.1 |
| Stereo Wah Clav | 0.8 | 13.1 |
| Wah EP Ondre J | 3.0 | 10.1 |
| Clav LFO Wah Whl | 0.0 | 9.6 |

`Clav LFO Wah Whl` also has a dry tail gap of +69.6 dB (the LLE goes silent, the native core does not). Not traced.

Reproduce (`piano.entries` lists the backup entry of each piano-only program):

```bash
uv run python tools/lle_full_census.py run --work P --lle-dir D --backup BK --only-file piano.entries --piano-post-stage
uv run python tools/lle_census_metrics.py measure --work P --out piano.csv
# third column: lle_census_native into K with --piano-keyup-fw, K/lle linked to P/lle
```
