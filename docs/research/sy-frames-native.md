# SY frame words against the native sample engine

- **Checked:** 2026-12-27, OS v1.66, release build.
- **Sources (local, never committed):** OS v1.66 images, the factory library `.ns4b` (RevK v1.66), program `Acoustic Guitar`.
- **Question:** bean `ns4-lla7`: are the SY chip's frame words for a sample program what the native decoder, tail filter, sinc kernels and step give?

Tags follow `.agents/rules/provenance-in-code.md`. Derived values only.

## 1. Method

One note goes through the whole LLE (ARM, the SY chip reading the file from flash through its own chain). After every SY audio interrupt the voice record gives the position, step, gain and kernel words, and the frame buffer gives two stereo frames (`nord_lle::sy_frames`).

The native side decodes the same stroke (`decode_nsmp_stk_payload`), scales it by `2^-6`, runs the tail filter, and applies the 12 tap kernel of the key rule at the chip's position. Gain comes from the chip. So the comparison covers decoder, tail filter, kernel choice, taps and step. It does not cover level, envelope, FX or master.

```bash
sy_frame_compare --dir DIR [--sample FILE.nsmp4] [--note N] [--velocity V] [--ticks N] [--synthetic]
```

`DIR` is a golden harness image directory with `arm/eeprom-sample.bin` (`tools/make_program_eeprom.py`).

## 2. Result

`ext40` is the 40 bit arithmetic verified on the oracle (`sinc::ext40`). `f32` is the engine's own `SincKernel::interpolate`. Errors are absolute frame word differences, the larger of the two frames of an interrupt. The oracle bound is `1.2e-7` (`oracle_sy_voice.rs`).

| Run | Interrupts | Peak | Max `ext40` | Max `f32` | Tag |
|---|---:|---:|---:|---:|---|
| Synthetic stroke, orders 0 to 4, note 60 | 256 | 0.262 | 8.9e-8 | 1.2e-7 | EMPIRICAL |
| `Ac Guitar Finger_ST Mart`, note 60 | 7,106 | 0.679 | 1.2e-7 | 2.4e-7 | EMPIRICAL |
| The same file, note 84 | 7,106 | 0.375 | 8.9e-8 | 1.2e-7 | EMPIRICAL |
| `Fretless Bass MM_ST`, note 60 | 7,106 | 0.913 | 2.4e-7 | 3.6e-7 | EMPIRICAL |
| The same file, notes 36 and 48 (velocity 127) | 7,106 each | 1.26, 1.18 | 2.4e-7 | 4.8e-7 | EMPIRICAL |
| `Female voices ah_SR`, note 60; note 72 velocity 40; note 96 | 7,106 each | 0.42 to 0.49 | 1.2e-7 | 1.8e-7 | EMPIRICAL |
| `Men+Boys Oh Soft_SI`, note 60 | 7,106 | 0.419 | 1.2e-7 | 1.8e-7 | EMPIRICAL |
| `Men+Boys Oo_SI`, note 60 | 7,106 and 75,939 | 0.378, 0.551 | 1.2e-7 | 2.4e-7 | EMPIRICAL |

In every run the position of each interrupt is the start position (`0xFB000000`, frame -2.5) plus twice the step word per interrupt before it, and the kernel is the engine's key rule.

- **`ext40`:** within `1.2e-7` up to a peak of 0.68. Louder strokes reach `2.4e-7`, one coarser ulp. Every run is within `4e-7` of its peak (-128 dB).
- **Step:** the chip's step word is 1 to 2 units below the native step (`recips` division), 5e-8 relative. With native positions in place of the chip's, the largest error over these runs is `8.8e-4` (a phase boundary crossed one way and not the other). The position drift is 0.0043 frames after 3.5 s.

## 3. Synthetic fixture

`sy_frames::synthetic_payload` codes two sine mixes into packed blocks with predictor orders 0 to 4. `splice_stroke` writes them over the start of a real stroke, keeping its header. The words of the first 64 interrupts are pinned in `crates/nord-lle/tests/support/sy_frames_golden.rs`, so `tests/sy_frames_native.rs` checks the native side without firmware.

A finding on the way (EMPIRICAL): a block without bit 23 of its header word must hold a multiple of 32 values. With a 48 value block there, the chip's output left the decoder's sequence. The native decoder does not care, and every unflagged block read in four factory strokes holds a multiple of 32.

## Implications

- The native decoder, tail filter, key kernel rule and step are what the SY chip does, to float rounding, for the runs above.
- `lle_engine_run` renders of sample programs differ from native renders only by what lies outside this voice path: gain, envelope, layers, FX and master.

## Follow-ups

- A loop wrap is not compared: the native side here reads the stroke linearly.
- A hardware recording of a sample program (OQ104).
- The gated tests `sy_chain_stream` and `sy_sample_loop` pin the former stand-in stream and fail on `main`.
