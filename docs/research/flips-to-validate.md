# Default flips still to check against the hardware clips

- **Checked:** 2026-12-24, OS v1.66, release build, `NS4_WAVE_TABLES` set.
- **Sources (local, never committed):** factory backup `Nord Stage 4 Factory Restore RevK v1.66.ns4b`, the v1.66 OS update file, `program_sweep` of the branch and of `main`.
- **Question:** which defaults moved in flip batch 2, how to turn each back, what each moves over the 384 factory programs, and what the owner still has to run.

## 1. Switches

| Change (default now) | Opt-out | Sweep delta | 17 clips |
|---|---|---|---|
| Firmware vibrato depth, rate and fade | `--legacy-synth-vibrato-law` | 31 change; none over 0.5 dB; clamp: 1 program | pending (owner, local) |
| Delay repeats every `D + 2` frames (piano units) | `--legacy-delay-loop-latency` | 41 change; none over 0.5 dB; clamp: 1 program | pending (owner, local) |
| Synth layers run the synth unit's Mod 2 words | `--legacy-mod2-unit-words` | 101 change; none over 0.5 dB; clamp: 2 programs | pending (owner, local) |
| Mod 2 at the DSP frame rate | `--legacy-mod2-fw-rate` | 69 change; 3 over 0.5 dB (largest +1.2, D/CP Chorus Grand); clamp: 2 programs | pending (owner, local) |

A sweep delta is the branch default against the branch with that one opt-out, default mode: programs whose statistics change, programs whose RMS moves by more than 0.5 dB or by 3 dB or more, and programs whose count of clamped frames changes.

## 2. All four together, against `main`

Swept on 2026-12-25 on this branch against the `main` it had merged.

| Check | Value |
|---|---|
| Programs | 384 |
| Branch with all four opt-outs against `main` | identical statistics in both modes, 384 of 384 |
| Programs whose statistics change | 183 |
| RMS moves over 0.5 dB | 4 |
| RMS moves 3 dB or more | 0 (largest +1.2, Bank D `CP Chorus Grand`) |

Clamped frames that change (default mode): Bank F `Necklace Upright` 0 to 96, `Unclocked Pad` 113 to 76, `Synth Clarinet` 497 to 480, `Patch Fields` 101 to 98, Bank E `Velour Uprights` 0 to 4, Bank B `Studio Keys 1` 2 to 0.

## 3. Renders

`ns4 render-patch --backup BK --program-file p.ns4p`, note 60, velocity 100, 2 s, held 1 s. Level of the difference between the default and the one opt-out, relative to the default render:

| Opt-out | Program (factory, bank/name) | RMS opt-out / default | Difference |
|---|---|---|---:|
| `--legacy-synth-vibrato-law` | A/Believer | -27.0 / -27.0 dB | -35.0 dB |
| `--legacy-delay-loop-latency` | A/In Stereo Mk I | -22.3 / -22.3 dB | -50.5 dB |
| `--legacy-mod2-unit-words` | A/Aeon Pad Whl | -20.8 / -20.9 dB | -5.5 dB |
| `--legacy-mod2-fw-rate` | A/70s Phase Mk I | -21.7 / -22.0 dB | 2.9 dB |

## 4. CPU

Seven FX chains with a Mod 2 effect on, 10 s of audio, release, one core, one run (EMPIRICAL, temporary bench, not committed): 4.2 to 5.3 s without either Mod 2 switch, 5.2 to 6.1 s with both. That is at most about 1 % of real time per layer, so both stay.

## Not flipped, for the owner to decide

`--synth-unison-sync` in the table below stays opt-in after [D1595](../decisions/D1595-five-synth-switches-default.md): the chip starts in phase only on the first note ([synth-lane-phases](synth-lane-phases.md)).

Each needs the owner's explicit acceptance. The measured deltas are from an earlier sweep on 2026-12-24, when they were on together with the rest of the batch.

| Switch (opt-in) | What it moves | Why it is off |
|---|---|---|
| `--sample-unison-fw` | factory count below in [sample-pitch-census](sample-pitch-census.md) section 14 | output side, slot fade and a Unison change on a held note are ASSUMED |
| `--sample-octave-slots-fw` | 0 of 384 under the sweep's chord | crossfade shape and position after a change are ASSUMED |
| `--fx-synth-cab` | 7 programs, about +6 dB (largest +5.9, E/J3 Soul Lead) | the `2F` to `F` step and the accelerator kick stand-in are ASSUMED |
| `--synth-unison-sync` | 25 programs, 5 by 3 dB or more (largest +14.7, F/ZigZag Arp J3) | EMPIRICAL (LLE, pure square and saw only). On the hardware clips it takes `leaky_stabs` from 1.61 to 2.74 (lower is better, [guard-17-states](guard-17-states.md)); against the LLE the same program reads 3.00 dB with it and 6.08 dB without ([flip-batch-2-clips-vs-lle](flip-batch-2-clips-vs-lle.md)). Why the clip and the LLE disagree is not traced; no hardware recording of the onset |
| `--synth-voice-channels` | 37 of 94 layered programs ([synth-voice-channels](synth-voice-channels.md)); not swept over 384 | channel = voice number mod 16 and the run-on of a reused channel are ASSUMED; D22 guard not run |
| `--synth-layer-pan` | 32 programs, largest -0.8 dB | placement ahead of the layer effects is ASSUMED |
| `--fx-delay-time-fade` | only a delay time change | a Master Clock tap being limited the same way is ASSUMED |
| `--pump-clock-kbd-restart` | only a key after all keys are up | pedal and sostenuto rules match the ARM (D1591); a layer with SUSTPED off and a key no layer receives are not run |
| `--synth-filter-law 1.0` | 191 programs | the owner's decision, "Batch 2 without the filter" (translated from Portuguese) |
| `--firmware-piano-harpsichord-touch` | `French Harpsi` +3.4 dB, `Continuo` +0.02 dB, `Forlorn Whl` unchanged | two unverified parts shape the sound ([D1496](../decisions/D1496-harpsichord-touch-stays-opt-in.md)) |

## 6. Flip batch 1 (#1314)

These shipped without this list. A sweep delta per switch was not measured; the pull request gives it per set: against `main` `16bfdf1c` all 384 programs change, 122 by more than 0.5 dB; the D1314b set alone moves 62 by more than 0.5 dB. The exact local command is the one of `tools/synth_validate.py run` with the row's opt-out as `--extra=`; a switch whose opt-out takes a value (`off`) needs one `--extra=` for the flag and one for the value.

| Set | Change (default now) | Opt-out | Sweep delta | 17 clips |
|---|---|---|---|---|
| D1314a | Ping-pong send matrix, digital delay only | `--legacy-delay-ping-pong` | per set only | pending (owner, local) |
| D1314a | PUMP clock word | `--legacy-pump-clock-law` | per set only | pending (owner, local) |
| D1314a | Delay swing divisions | `--legacy-delay-swing` | per set only | pending (owner, local) |
| D1314a | Amp EQ and compressor at the DSP frame rate | `--legacy-eq-comp-rate` | per set only | pending (owner, local) |
| D1314a | Mod 1 rate Morph | `--legacy-mod1-rate-morph` | per set only | pending (owner, local) |
| D1314a | B3 percussion dry gain 0.7 | `--b3-percussion-gain off` | per set only | pending (owner, local) |
| D1314a | B3 percussion envelope and levels | `--b3-percussion-envelope off` | per set only | pending (owner, local) |
| D1314a | Vox vibrato from the Vox type | `--vox-vibrato-program off` | per set only | pending (owner, local) |
| D1314a | Unison loudness of one voice | `--legacy-synth-unison-weights` | per set only | pending (owner, local) |
| D1314a | Settled envelope rate tables | `--legacy-synth-settled-rates` | per set only | pending (owner, local) |
| D1314a | Cutoff knob words | `--legacy-synth-knob-words` | per set only | pending (owner, local) |
| D1314a | Arpeggiator RANGE law | `--legacy-synth-arp-range-law` | per set only | pending (owner, local) |
| D1314a | Amp EQ words from the ARM's laws | `--legacy-eq-word-laws` | per set only | pending (owner, local) |
| D1314a | Spring reverb colour words | `--legacy-spring-color` | per set only | pending (owner, local) |
| D1314a | B3 percussion key weights, with a readable OS update file | `--b3-percussion-weights off` | per set only | pending (owner, local) |
| D1314 | Mod 1 / Mod 2 call rate (D1215) | `--legacy-mod-call-rate` | per set only | pending (owner, local) |
| D1314 | Delay feedback filter rate | `--legacy-delay-fb-rate` | per set only | pending (owner, local) |
| D1314 | Synth Amp EQ routine (D1179) | `--legacy-eq-unit-calls` | per set only | pending (owner, local) |
| D1314 | Synth glide law | `--legacy-glide-law` | per set only | pending (owner, local) |
| D1314 | Arp accent law | `--legacy-arp-accent-law` | per set only | pending (owner, local) |
| D1314 | Fixed Osc Ctrl on WAVE / PURE pulses | `--legacy-fixed-osc-ctrl` | per set only | pending (owner, local) |
| D1314 | Vox key queue (D1104) | `--legacy-vox-key-queue` | per set only | pending (owner, local) |
| D1314 | Synth sustain pedal (SUSTPED) | `--legacy-synth-sustain-pedal` | per set only | pending (owner, local) |
| D1314 | Compressor Fast words (D362) | `--legacy-compressor-response` | per set only | pending (owner, local) |
| D1314b | Organ Octave Shift limit by key zone | `--legacy-organ-octave-limit` | per set only | pending (owner, local) |
| D1314b | Piano Octave Shift limit by key zone | `--legacy-piano-octave-limit` | per set only | pending (owner, local) |
| D1314b | `Pipe2` wave, with a readable OS update file | `--legacy-pipe2-wave` or `--pipe2-wave off` | per set only | pending (owner, local) |
| D1314b | `.npno` stream edge taps and the start position of -4 | `--legacy-piano-stream-edges` | per set only | pending (owner, local) |
| D1314b | Firmware Osc Ctrl law | `--legacy-synth-fw-osc-ctrl` | per set only | pending (owner, local) |
| D1314b | Osc Env velocity on Osc Ctrl | `--legacy-synth-osc-ctrl-env-velocity` | per set only | pending (owner, local) |
| D1314b | Mono priority Off returns by press order | `--legacy-synth-mono-return-law` | per set only | pending (owner, local) |
| D1314b | Sample tail filter | `--legacy-sample-deemphasis` | per set only | pending (owner, local) |
| D1314b | Compressor second detector at the image's 0.0 | `--legacy-compressor-limiter` | per set only | pending (owner, local) |
| D1314b | Flanger and Vibe variation words | `--legacy-mod2-variation-words` | per set only | pending (owner, local) |
| D1314b | Mod 1 follows the Master Clock | `--legacy-mod1-clock` | per set only | pending (owner, local) |

## Implications

- The four defaults follow the firmware and the LLE and have no hardware clip score of their own.
- The only clip run that covers any of these switches is [guard-17-states](guard-17-states.md) (pull request 1491), measured with eleven switches and the cutoff factor on.

## Follow-ups

- Run the clips and record the two means here.
- Find why `Necklace Upright` clamps with Mod 2 at the firmware rate; the level of the firmware on that program was not compared.
