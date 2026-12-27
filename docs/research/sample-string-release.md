# The special release of String samples (OS v1.30)

- **Checked:** 2026-12-27
- **Sources:** [Nord update history](https://www.nordkeyboards.com/update-history/nord-stage-4-update-history/), V1.30 (2024-06-12): "Added support for special release behaviour for String samples supporting this feature." OS v1.66 (ARM image and PNO core 2 image, local only); Factory Restore RevK v1.66 (`.reference/`); `tools/sty_string_release.py`; `lle_engine_run`, `sharc-disasm`.
- **Question:** what is the special release, how does a sample turn it on, and what does the DSP do with it? (Audit gap: no port.)

Numbers only; no sample audio, firmware bytes or disassembly is committed.

## 1. Which samples have it

A `.nsmp4` of library 4.2 has 16 extra `\0sty` bytes at `+92`. The block is on when `+94 != 0` and `+95 == 1` (VERIFIED, run of the ARM loader: values 0, 2 and 255 at `+95` turn it off, 0 at `+94` turns it off). Of the 23 factory samples with a 108 byte chunk, 7 have it on: the Spitfire String Quintet 4.2, Fast, Soft, Staccato, MarcShort, Tremolo and Flautando versions, all with the same nine bytes `57, 39, 53, 68, 34, 49, 91, 32, 43`. The other 16 (14 Brass, Spiccato and Pizzicato strings) do not.

The nine bytes are three interleaved curves, each through three keys:

| Curve | Bytes | Quintet | Parsed struct |
|---|---|---|---|
| level `A` | 96, 99, 102 | 57, 68, 91 | `+0x158..` |
| rate `B` | 97, 100, 103 | 39, 34, 32 | `+0x164..` |
| release `C` | 98, 101, 104 | 53, 49, 43 | `+0x170..`, and copied over bytes 79..81 |

This corrects [sample-style-chunk](sample-style-chunk.md) s3, which counted 13 libraries and read `+98` as a single release byte: `+98` is `C` at the low key.

## 2. What the ARM sends

| Item | Law | Tag |
|---|---|---|
| Table `DM 0xB19C8`, 129 words, reader `0xC01BBE4C` | top byte `A(i) - 64`, byte 1 `B(i) - 64`; `A(i)`, `B(i)` are piecewise linear through indexes 40, 64, 88, flat outside, rounded down | VERIFIED (`sty_string_release.py arm`: 0 of 129 words differ) |
| Same table without the block | every word `0x4000C000` (level `+64`, rate `-64`: no drop) | VERIFIED (same run) |
| Table `DM 0xB16C2`, byte 1 | `C(i) - max(C)` | VERIFIED ([sample-style-chunk](sample-style-chunk.md), bytes 79..81) |
| `DM 0xE001C` | Amp release knob minus 64 (top byte) | VERIFIED (run, knobs 0..127) |

## 3. What PNO core 2 does

A voice keeps `A` (float), a target, a gain `y` and a coefficient `c` (`DM 0xE06F0..0xE06F3` for the first voice). Tags: VERIFIED (run of the full machine, factory program "Fast Quintet" with the Quintet sample, `sty_string_release.py lle`), the weight constants from a static reading confirmed by the run.

| Step | Law |
|---|---|
| Table index | key + 4 (keys 48 and 60, six programs). So the three curve points are MIDI keys 36, 60, 84 |
| Note on | `y = 1`, `c` = the Amp release rate table (`fw_env_settled.rs`, `DM 0xB090F`) at `B - 64` |
| Every control pass | `x = (E001C + (C - max C)) / 128`; `w = clip((x - 0.03) * 10, -0.5, 0.5) + 0.5`; `target = L(round(A + (64 - A) * w))` with `A` already minus 64 |
| Level table `L` (`DM 0xB10D6`, -64..64) | about 0.5 dB a step at the bottom, straight to 1.0 from position 52 |
| Every audio pass (2 frames), key and pedal up | `y = target + (y - target) * c`; held, `y` stays 1 |
| Use | `y` multiplies both channels of the voice (`0x124EB1`, static reading) |

Measured on the run (release knob 53, the sample's own preset):

| Key | `A` | target | dB | time constant of `c` |
|---|---|---|---|---|
| 36 | -7 | 0.0521 | -25.7 | 49 ms |
| 48 | -2 | 0.0690 | -23.2 | 37 ms |
| 60 | +4 | 0.0961 | -20.3 | 31 ms |
| 76 | +19 | 0.2129 | -13.4 | 26 ms |
| 96 | +27 | 0.3142 | -10.1 | 26 ms |

At key 60 the target is `0.096` for knobs 0..62, `0.113` at 66, `0.286` at 70, `0.695` at 75 and 1.0 from 100. So the Release knob turns the effect off as it goes up. With the pedal held `y` stays 1.0; releasing the pedal starts the drop.

## 4. Port

`synth/string_release.rs`, opt-in `--sample-string-release`. `cbin/sample_string_release.rs` parses the block. The level table is a fit (largest error 0.012 dB over the 129 words, `sty_string_release.py lle`); the coefficient table was already in the engine.

## Ruled out

- A second Amp envelope stage in the ORG strip, or a change of the ARM release time: the drop is a separate gain in the PNO voice, `y`, next to the envelope.
- Sample loop or zone switching at key up: a key release sends the SY nothing new ([synth-sample-loop-words](synth-sample-loop-words.md) s6).
- A velocity law: target, `c` and gain are the same at velocities 10, 100 and 127.

## Implications

- The effect is heard only on the 7 Quintet samples, with a Release knob below about 75.
- The first reading of "byte 95 with one of bytes 92..94" ([needs-hardware-from-firmware](needs-hardware-from-firmware.md)) is now exact: byte 94 and byte 95.

## Follow-ups

- Not heard: PNO core 2 has no sample audio in this harness, so `y` was not compared with a rendered tail, and no hardware recording of these strings was compared.
- The firmware also shifts the Amp release per key by `C - max(C)` (and by bytes 79..81 on other samples). Which DSP code consumes it as a release time is not traced, and the engine plays one release for all keys.
- The index offset of 4 is measured, not explained. With a layer octave the engine uses the shifted key (ASSUMED).
- Status bits 24:2 of the voice replace `y` by `DM(-2, I0)`; when they are set was not traced.
