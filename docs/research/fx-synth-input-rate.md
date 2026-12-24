# How FX Core1 reads the synth frames at twice the frame rate

- **Checked:** 2026-12-24 (`main` at `c550ca82`), OS v1.66.
- **Sources (local, never committed):** the FX Core1 flat SRAM image (`ns4_dsp_ldr.py --sram`), `sharc-org` (release build, Rust 1.100.0). Tool: `tools/fx_input_path.py synth` (test `tools/tests/test_fx_input_path.py`).
- **Question:** a synth FX unit handles 4 frames a call at `2F` ([fx-unit-rates](fx-unit-rates.md)). Where do those 4 frames come from, and what must `lle_engine_run` change to call the FX cores at the firmware rate (bean `ns4-fxpr`, OQ89)?

`F = 43,402.34375` Hz. A tone pass and, on the instrument, an FX pass happen 21,701 times a second.

## 1. Short answer

The core does not upsample a synth voice bus. The bus already holds 4 stereo frames at `2F`, one tone pass of samples, and the pass puts all 4 into its 4 output frames. So the oracle needs one FX pass per tone pass, with the whole voice bus of that pass and no 2:1 step.

## 2. Evidence

| Fact | How known | Tag |
|---|---|---|
| A tone pass writes 4 new stereo samples per voice bus, and consecutive passes are one stream at `2F` | [sample-deemphasis](sample-deemphasis.md) (D1317), dump of the PNO core 2 transmit half | EMPIRICAL |
| A transmit half is 80 words, 40 per FX core | descriptors, `fw_route/plan.rs` | VERIFIED |
| A voice bus is 8 of those words | layout used by `fw_route/voice.rs`; the run of s3 sees 8 words per bus | VERIFIED (run, on the FX side) |
| The input stage adds the three chunks into buses `0xC0458`, `0xC0460`, `0xC0468`, 8 words each | [piano-receiver-scale](piano-receiver-scale.md) | VERIFIED |
| 8 distinct words on one voice bus come out as 8 distinct output words `0xC04D8..`, in order (`L0 R0 .. L3 R3`), each times -0.1866 (the master gain) | s3 | VERIFIED (run, no effect installed) |
| The same words leave the 2 frame accumulator `0xC2862` at zero, so they do not pass the 2x interpolator | s3 | VERIFIED (run, no effect installed) |
| Synth rows have block count 2 | boot script, [fx-mod1-call-count](fx-mod1-call-count.md) s3 (Mod 1 routines) | VERIFIED |
| A stage with block count 2 changes all 4 frame positions of a pass | [fx-mod1-pass-calls](fx-mod1-pass-calls.md) s1 (Mod 1 routines) | VERIFIED |
| Piano and organ reach the output as 2 frames a pass at `F` in `0xC2862` (`+0x68`), then the interpolator makes 4 | [master-output-interpolator](master-output-interpolator.md), `fx_input_path.py organ` | VERIFIED (run) |

Both paths therefore meet in the 4 output frames of a pass, at `2F`.

## 3. Run

```bash
cargo build --release -p nord-sharc --bin sharc-org
python tools/ns4_dsp_ldr.py dsp_image_0_FX.bin --sram FX
python tools/fx_input_path.py FX/core1_sram.bin synth --level 0.01
```

```text
bus +0.00999 +0.01998 +0.02997 +0.03996 +0.04995 +0.05993 +0.06992 +0.07991
acc +0.00000 +0.00000 +0.00000 +0.00000
out -0.00186 -0.00372 -0.00559 -0.00745 -0.00931 -0.01117 -0.01303 -0.01490
```

## 4. What the harness does today

| Stream | Per FX pass of the firmware | Harness, one FX pass per 2 tone passes | Effect |
|---|---|---|---|
| Synth voice bus | 4 frames at `2F` | every second sample of 2 passes (`fw_route/voice.rs`) | the core treats `F` data as `2F`; corners and times an octave off (inferred, not measured end to end) |
| Organ words | 2 frames at `F` | first frame of each of 2 passes (`fw_route/organ.rs`) | decimated by 2, unfiltered |
| SMP units | 2 units (one ring half) | units 0 and 2 of 4 (`fw_route/smp.rs`) | decimated by 2 |
| Output | 4 frames at `2F` | 4 frames per 2 ticks, played at `F` | pitch is right only because every input is decimated by 2 |

So the fault is one uniform 2:1 step around an FX core that runs at half rate. Changing only the pass rate would break it.

## Implications

An opt-in for `--fx-routing firmware` (default digests unchanged) needs all of these together:

| Part | Change | File |
|---|---|---|
| Pass rate | FX nodes run every tick | `runner/lle_system.rs` |
| Synth | copy the voice bus of each tone pass whole | `fw_route/{mod,voice}.rs` |
| Organ | both frames of one pass | `fw_route/organ.rs` |
| SMP | both units of one ring half | `fw_route/smp.rs` |
| Output | read 4 frames per tick at `2F`, then 2:1 to the `F` host (filter **ASSUMED**), or a `2F` host | `runner/audio_bus_node.rs`, `engine.rs` or a new node wrapper |
| FX core 2 | 4 frames per pass into the FX core 1 strip, one tick of latency | `fw_route/mod.rs` |

The default routing feeds the FX cores `F` rate frames, so the opt-in should refuse it.

## Follow-ups

- Not run: a synth stage installed on the bus, to see its delay or corner at `2F` end to end (the 2 tone passes to 1 FX pass timing of the harness is what the opt-in changes).
- Not checked: the SPORT transmit side of the output words, so that the DAC takes all 4 frames.
- Not checked: the same bus on FX core 2.
- The `--library` fault of piano programs seen at `c550ca82` is gone on `main` at `c244f1ab`.
