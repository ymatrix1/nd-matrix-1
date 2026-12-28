# Harpsichords: touch shift and key-up against the ARM and the LLE

- **Checked:** 2026-12-26
- **Sources (local, never committed):** OS v1.66 `bank0_CODE` / SRAM in the unicorn harness (listing with capstone), the factory `French Harpsi 1D`, `Ital Harpsich 1B Long` and `Ital Harpsich 1D Lute` `.npno` files, `lle_engine_run` through `tools/lle_full_census.py --piano-post-stage`, `lle_census_native`. The harness probes were scratch scripts.
- **Update 2026-12-27:** D1912 made the firmware key-up the default again, with `X` from the note's level meter instead of 5 ([piano-keyup-release-swell](piano-keyup-release-swell.md) s7); the release figures of s4 were measured with `X = 5`. `--legacy-piano-keyup` gives the engine's `0.30 * level`. The switch also turns on the firmware Dyn Comp law for harpsichords (ARM level words VERIFIED, `dyn_comp_levels_equal_the_arm`; key-up under Dyn Comp not run).
- **Question:** the open points of `--firmware-piano-harpsichord-touch` ([piano-sound-level](piano-sound-level.md) follow-ups, D1496): who sets `P[0x44]`, is the key-up level shifted, why is the French Harpsichord correlation 0.73, and how do switch on and off compare with the LLE?

No hardware recording of a Stage 4 harpsichord was compared. "Validated" here means against the firmware and the LLE.

## 1. `P[0x44]` is `class == 7`

| Step | Tag |
|---|---|
| The loader reads the class from `[sound + 0x6424]`, computes `clz(class - 7) >> 5` and stores that byte at `[P + 0x44]` (`0xC00A3EE4..0xC00A3EFC`) | VERIFIED (listing) |
| It is the only write seen: Clavinet D6 (class 4) reads 0, the three harpsichords (class 7) read 1 | VERIFIED (run, write watch on French Harpsi) |

## 2. The key-up

| Finding | Tag |
|---|---|
| The level is not shifted (every run read the meter as -1 dB, `X = 5`, see [piano-keyup-release-swell](piano-keyup-release-swell.md) s7): one word per sound at velocities 1, 40, 100, 127 | VERIFIED (run) |
| The key-up selector `0xC00A22B0` branches on `P[0x44]`: the harpsichord position is `clamp(X - (60 - b1 - b2 - b3) / 2, 0, 249)`, division toward zero, no retry loop (`0xC00A2330..0xC00A2428`) | VERIFIED (listing; position 0 on 21 runs) |
| So the key-up record of the factory harpsichords does not depend on the velocity | VERIFIED (run) |
| The engine used the other sounds' selector: on French Harpsi it picked record 57 or 59 where the ARM picks 56, 3.1 dB louder | VERIFIED (test `harpsichord_key_up_words_equal_the_arm`, 21 records and words) |

## 3. The 0.73 correlation

`tools/piano_sound_bus.py` aligns the two sides once, on the first 4,000 frames. In the LLE comparison the best lag moves from -11 frames at the attack to -8 frames 0.27 s later: the native side plays about 0.5 cent sharp (partials 1 to 16 read +0.3 to +1.1 cent). At the fixed lag -11 the correlation of 30 ms windows falls from 0.91 to 0.58; with the lag fitted per window it stays 0.90 to 0.97. EMPIRICAL (French Harpsi, factory program). So the low figure is the alignment, not the law. The 0.5 cent offset was not traced and is not particular to the switch.

## 4. Against the LLE

French Harpsi program, effects off, note 60, native minus LLE, RMS 10 to 237 ms after the strike:

| Velocity | switch off | switch on |
|---|---:|---:|
| 20 | -13.6 dB | +6.5 dB |
| 40 | -8.6 | +6.5 |
| 64 | -3.5 | +6.5 |
| 100 | +3.1 | +6.5 |
| 127 | +6.5 | +6.5 |

With the switch the gap is one constant, the offset every piano has against this oracle (median +7.4 dB over 83 piano programs before D1726, +6.9 with it, ns4-gf6r). EMPIRICAL (one program, five velocities).

Release, 300 ms after the note off, velocity 100: the old key-up record correlates 0.32 with the LLE at +7.9 dB; the ARM's record 0.98 at +5.7 dB. The `X >> 2` shift does not change the release; the ARM selector is under the same switch.

## 5. Reproduce

```bash
cargo test -p nord-core --lib harpsichord
uv run python tools/lle_full_census.py run --work W --lle-dir DIR --backup BK.ns4b --only-file harpsichords.txt --piano-post-stage
target/release/lle_census_native BK.ns4b W_off --ticks 14000 --event 1500:on:60:100 --event 9500:off:60 \
    --only-file harpsichords.txt --legacy-piano-harpsichord-touch
```

## 6. Factory sweep

`program_sweep`, 384 factory programs, 48,000 frames, both sweep modes, against `main` with D1760 (2026-12-27):

| Against `main` | Programs that change | RMS / peak change, dB |
|---|---:|---|
| this default | 3 | French Harpsi +3.41 / +3.41, Continuo +0.03 / +0.13, Forlorn Whl 0.00 / 0.00 |
| with `--legacy-piano-harpsichord-touch` | 0 (every render record equal) | |

No non-finite output; the same number of programs clamp (2 default, 9 firmware mode). The French Harpsi change includes its release, which under the default engine law follows the shifted note.

## Implications

- The switch is the default (D1757); it also enables the firmware Dyn Comp law for harpsichords and, under the opt-in key-up paths, the ARM key-up selector.

## Follow-ups

- The 0.5 cent pitch offset of the native side.
- A hardware recording of a harpsichord.
