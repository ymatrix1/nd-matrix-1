# Firmware Leslie on the `TO ROTARY` bus (`--leslie-bus firmware`)

- **Checked:** 2026-12-23
- **Sources (local, never committed):** factory bank `Nord Stage 4 Factory Restore RevK v1.66.ns4b`; [fx-leslie](fx-leslie.md) (port and oracle goldens), [amp-types-789](amp-types-789.md) (D195), [leslie-gate](leslie-gate.md) (D148), [leslie-default-flip-evidence](leslie-default-flip-evidence.md). Numbers only (D20, D128).
- **Question:** the Piano / Synth layers routed `TO ROTARY` play through an engine bus that only ever ran the engine rotary model, never the firmware Leslie the organ can use. What does the firmware Leslie on that bus change, how many factory programs hear it, and can it be the default?

Tags follow `.agents/rules/provenance-in-code.md`.

## 1. The switch

`--leslie-bus firmware|engine` (`FirmwareOptions::leslie_bus`, default `engine`). It gives the bus (`rotary_bus`) its own `FwLeslie`, separate from the two organ processors of `--leslie`. It shares `--leslie-ring`, `--leslie-gain-db`, `--leslie-drive` and `NS4_LESLIE_TAIL` with them. Speed, drive, mic, stop mode and ramp still mirror Organ A.

| Item | Result | Status |
|---|---|---|
| Processor | the `0x1256AD` port the organ uses | VERIFIED (oracle goldens, [fx-leslie](fx-leslie.md)) |
| Speed words | the ARM law (`rotor_arm::speed_words`) | VERIFIED ([leslie-program-recall](leslie-program-recall.md)) |
| Feed: mono sum `0.5 (L + R)` of the post-fader layers into the left lane, at engine level | the lane layout is the organ one; no firmware path for a piano or synth layer has been traced | ASSUMED |
| History ring `advance` | surrogate, as for the organ | EMPIRICAL |
| Level after the processor | `--leslie-gain-db`, 0 dB | ASSUMED |
| Layer Init, Sound Init, Undo, Redo, program handoff | same processor, state untouched (none of them reaches the bus); no allocator call on the handoff (`tests/leslie_is_engine_owned.rs`) | VERIFIED (test: processor identity) |
| Off and on again | same processor, reset to the boot state (`set_leslie_unit`); no allocator call on a reserved engine (same test) | VERIFIED (test: identity and allocations; the reset is read in the code) |
| Audio path with a routed layer | no allocator call (same test) | VERIFIED (test) |
| Memory | a third parked processor, about 1.3 MB, built by `reserve_audio_stages` | |

## 2. Factory programs affected

`cargo run --release -p nord-tools --bin to_rotary_census -- "<bank.ns4b>"`: the program is loaded into the engine and a layer counts under the mix stage's own condition.

| Count | Programs |
|---|---:|
| Programs in the bank | 384 |
| A Piano / Synth layer on, routed `TO ROTARY` | **2** (`Rotor Clav`, `Rotor EP`, bank D) |
| of which scene I / Piano / Synth | 2 / 2 / 0 |
| of which an Organ layer is on too | 0 |
| Amp type 7 stored with the Amp off (not routed) | 0 |

`fx_usage_census` reads the same bank as 4 programs with `amp:To-Rotary`: these 2 and 2 organ programs, which the organ path handles.

## 3. Before / after

`ns4 render-patch "Program/Bank D/<name>.ns4p" --backup <bank> --notes 48,60,64,67 --frames 480000 --hold 384000 --leslie-bus engine|firmware --wav out.wav`, 48 kHz, levels over 1 s to 8 s. Before equals `main` at `8c3d74e5` (its `render_hash`, and the `engine` renders are unchanged since `9920ba88`).

| Program | Bus | RMS dB (mono) | Peak dB | Width | 20-100 | 100-400 | 400-2k | 2k-8k | 8k-16k |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Rotor EP | engine | -20.80 | -6.29 | 0.155 | -78.8 | -25.0 | -56.6 | -93.6 | -94.2 |
| Rotor EP | firmware | -27.77 | -11.73 | 0.163 | -89.8 | -31.8 | -64.5 | -93.9 | -115.4 |
| Rotor Clav | engine | -31.15 | -15.11 | 0.360 | -85.9 | -34.3 | -51.8 | -95.0 | -105.9 |
| Rotor Clav | firmware | -38.52 | -22.11 | 0.218 | -95.7 | -41.9 | -61.4 | -91.9 | -128.7 |

Width is RMS of `L - R` over RMS of `L + R`. EMPIRICAL (one chord, no hardware clip of either program). The firmware bus is 7 to 7.4 dB quieter and loses 21 to 23 dB above 8 kHz on this input (no FIR0 tail loaded).

Wall time of the 10 s render, one run each: 6.2 to 7.0 s (`Rotor EP`), 2.9 to 4.4 s (`Rotor Clav`).

## 4. D22 guard: the default stays `engine`

| Criterion | State |
|---|---|
| (1) algorithm verified against the oracle | met |
| (2) mapping into it verified | **not met**: the piano / synth feed, its level and the output level are ASSUMED |
| (3) `render_hash` re-baselined | not needed: output identical to `main` (SHA-256 `942c4019...`) |

The capture of an amp type 7 recall writes the same PNO core 1 words as type 0 (D148), so the ARM side gives no feed to check against.

## Implications

The bus can be heard through the firmware processor on request. Defaults and goldens are unchanged.

## Follow-ups

- Trace in the LLE how a Piano / Synth layer with amp type 7 reaches the Leslie input (lane, gain), then re-check D22 criterion 2.
- A hardware clip of `Rotor EP` or `Rotor Clav` to set the level and judge the top octaves.
