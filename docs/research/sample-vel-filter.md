# Sample velocity low-pass: the `\0sty` bytes `+4` and `+85..+87` (bean ns4-vtbr)

- **Checked:** 2026-12-27, OS v1.66 (the PNO DSP image is byte identical in v1.68), Factory Restore RevK v1.66.
- **Sources (local, never committed):** `bank0_CODE.bin`, the PNO core 2 loader image, `sharc-disasm`, `sharc-run`, `lle_engine_run --sample-sty`, `tools/sample_vel_lle.py`, `tools/sample_vel_programs.py`. Builds on [sample-style-chunk](sample-style-chunk.md) and [collection-demos](collection-demos.md) s5.2.
- **Question:** why does the DSP filter a sample by velocity, while the core sounds the same at velocity 30 and 127?

Numbers only.

## 1. Result

Each sample voice has a low-pass chosen and tuned by its own `\0sty` chunk. It is separate from the program filter and from the peaking EQ band of [fx-swept-bank-eq](fx-swept-bank-eq.md), which shares its voice block.

| `sty` byte | Field |
|---|---|
| `+4` | filter mode |
| `+85..+87` | floor at keys 40, 64, 88 (`byte - 64`) |

```
floor = curve of (bytes 85..87 - 64) at table entry key + 4   (ARM, extrapolated, a signed byte)
pos   = clip(floor + floor((64 - floor) * w), -64, 64)        (DSP note-on)
c     = table[pos]                                             (129 words at DM 0xB10D6 - 64)
y    += c (x - y)                                              (per section, per frame)
```

`w` is the velocity weight of the EQ (`g / 128` of the ARM key byte, full at 127 or with the No Dyn word). The table rises with a doubling about every 12 positions near the bottom and ends at exactly 1. The coefficient is written at note-on only (`--wwatch`, a held and released note: 4 stores, all at note-on).

| Mode | DSP flag word | Sections | EQ band | Factory samples |
|---:|---:|---|---|---:|
| 0 | `0x7` | 4 (two one pole and the block below) | no | 1 |
| 1 | `0x1` | 2, as a state variable low-pass `f = c`, `q = 2 - f` (a double pole at `1 - c`) | no | 58 |
| 2 | `0x2` | 1 | no | 15 |
| 3 | `0x8` | 0 | yes | 12 |
| 4 | `0xE` | 2 | yes | 25 |
| 5 | `0xA` | 1 | yes | 15 |
| 6 | `0x0` | 0 | no | 69 |

## 2. Evidence

| Claim | Check | Result | Tag |
|---|---|---|---|
| Flag word from byte `+4` | `sample_vel_lle.py census` (every factory sample in a carrier program) | 195 of 195 | VERIFIED (run) |
| Coefficient words | same, at key 60 velocity 40, key 43 velocity 100, key 84 full weight | 114 of 114 filtered samples bit exact each time | VERIFIED (run) |
| Position at keys 36, 60, 84, 96 | three samples, four key and velocity pairs | 12 of 12, only with entry `key + 4` | VERIFIED (run), test `the_positions_equal_the_running_dsp` |
| Recurrence, all flag words | `sample_vel_lle.py verify`: the firmware audio loop `0x124EA8` in `sharc-run`, random words and state | 3,600 words, max `5.5e-6` relative | VERIFIED (interpreter) |
| Byte to ARM table byte | [sample-style-chunk](sample-style-chunk.md), `sty_env_table.py` | bytes 85..87 | VERIFIED (run) |

The interpreter keeps 40 bit registers; the cause of the rounding difference is ASSUMED. The tool's bound is `1e-5`, wider than the EQ's `5e-6`: one of 3,600 words is above `5e-6`.

**Correction to [fx-swept-bank-eq](fx-swept-bank-eq.md):** bit 3 of the flag word is not set in every run. It is clear for modes 0, 1, 2 and 6, so the DSP runs no EQ band there. Four factory samples of modes 1 and 2 carry EQ gains that the DSP does not use.

## 3. Port

`synth/sample_vel/`, `cbin/sample_vel_filter.rs`, switch `--sample-vel-filter on|off` ([spec](../specs/synth-engine.md)).

| Choice | Tag |
|---|---|
| At other host rates the pole `1 - c` keeps its time constant in seconds | ASSUMED |
| Each channel of a stereo sample runs the one channel law | ASSUMED |
| The mode 1 block is played as two one pole sections; the DSP's block also delays by one frame | magnitude equal (test `one_pole_and_the_critically_damped_block_share_the_magnitude`) |
| A mode above 6 (none in the factory library) filters nothing | ASSUMED |

## 4. Before and after against the LLE

`tools/sample_vel_programs.py` over all 63 factory programs that use a sample with a low-pass (84 layers, 56 samples). Key 60 held 0.5 s. Per render, the level of an upper band relative to the whole note; the figure is velocity 40 minus velocity 127 (negative: the soft note is darker). The gap is `|core move - LLE move|`. Rows: [data/sample-vel-programs.csv](data/sample-vel-programs.csv). EMPIRICAL (run); neither side was compared with hardware.

| Band | Programs compared | LLE move, median | Gap before, median (mean) | Gap after, median (mean) | Closer by over 1 dB | Farther by over 1 dB |
|---|---:|---:|---:|---:|---:|---:|
| 2.25 to 4.5 kHz | 61 | -13.8 dB | 8.6 (10.6) dB | 1.0 (3.1) dB | 39 | 4 |
| 4.5 to 18 kHz | 57 | -19.8 dB | 17.8 (16.7) dB | 2.0 (5.7) dB | 37 | 2 |

A program is left out of a band when a render is silent or the band is below -75 dB at both velocities.

**Not explained.** Some programs stay more than 6 dB from the LLE, or move 1 dB farther from it. The CSV names them. They have several sections or effects in the path, and the comparison does not isolate the sample voice there; none was traced, and no constant was changed for them.

## 5. 384 program sweep

`optin_sweep`, `base: --sample-vel-filter off` against `on`, OS v1.66 update loaded.

Notes 48, 55, 64, 72 at velocity 100.

| Programs changed | RMS change over changed programs: median, max | Over 0.5 dB | Residual, median, max | Clipped, NaN, infinite or newly silent |
|---:|---|---:|---|---:|
| 61 of 384 | 0.02 dB, 0.41 dB (Sweet Supreme) | 0 | -27.4 dB, -12.6 dB | 0 |

At velocity 100 the filter is nearly open, so the effect is small there; it grows toward soft velocities (section 4).

## Implications

- The port gap on sample velocity timbre in [collection-demos](collection-demos.md) s5.2 is this filter. Those demos were not rendered again (the vendor demo downloads were not part of this task).
- The EQ band of modes 0, 1, 2 and 6 is off in the DSP and now in the core.

## Follow-ups

1. Trace the programs of section 4 that stay far from the LLE, one section at a time.
2. A recording of the instrument playing one sample soft and hard.
3. Bytes `+79..+84`: the DSP stores them in the voice record; their reader is still not traced.
