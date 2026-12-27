# Synth oscillator level by wave, against the firmware emulation

- **Checked:** 2026-12-23.
- **Sources (local, never committed):** OS v1.66 chip images (`target/tmp/lle`, [native-vs-lle-full-sound](native-vs-lle-full-sound.md) section 6), `lle_engine_run` (ARM plus SHARC cores), one generated program per wave (`synth_wave_variants`: synth layer A only, note C4 velocity 100, shortest amp attack and Hold decay, no filter envelope, drive, unison or modulation).
- **Question:** are the gain rows of the default table (`synth/p_table.rs`, PULSE 0.27 and MULTI 3.8 among them) the levels the firmware plays?

Prompted by a user recording of their own program, where a PURE square pluck and a MULTI "Saw 8ve" layer were balanced very differently by the native engine. The recording and the program are third party and not in the repository.

## 1. Method

```
cargo build --release -p nord-tools --bin synth_wave_variants
target/release/synth_wave_variants OUT/open --wave 0:2 --wave 0:3 ... --render def= --render "lle=--synth-p lle"
target/release/synth_wave_variants OUT/lp24_500 --filter lp24:500 --wave 0:2 --wave 5:1 --render ...
python tools/synth_osc_level_lle.py render --work OUT/open --lle-dir target/tmp/lle --exe target/release/lle_engine_run
python tools/synth_osc_level_lle.py report --work OUT/lp24_500 --open OUT/open --tags def lle
```

Each level is the RMS of 103 ms of the held note (from 0.23 s to 0.33 s after note on), relative to the PURE saw of the same engine, so the constant output gain between the two engines (about 8.4 dB) cancels. Anything common to every wave is therefore not measured here; the saw level itself stays the EMPIRICAL anchor.

## 2. Level by wave, filter off

Native minus emulated, dB, relative to PURE saw.

| Wave (category:wave) | Default table | `--synth-p lle` |
|---|---|---|
| PURE sine, triangle (0:0, 0:1) | +8.0, +8.0 | +0.1, +0.1 |
| PURE square, pulse 33, pulse 10 (0:3 to 0:5) | -0.3, -1.5, -3.5 | 0.0, 0.0, -0.1 |
| PURE white noise (0:6) | -0.1 | -0.1 |
| SUB OSC (1:0 to 1:2) | +8.0 | 0.0 |
| SYNC sine (2:0) | +11.2 | +3.2 |
| SYNC triangle, saw, chop (2:1, 2:2, 2:5 to 2:8) | +7.9 to +8.1 | 0.0 to +0.2 |
| SYNC square, pulse 33 (2:3, 2:4) | +11.1, +10.0 | 0.0, +0.1 |
| SHAPE triangle, saw, square (3:0 to 3:2) | +3.6, 0.0, +6.7 | +0.1, 0.0, -1.3 |
| SHAPE SINE (4:0, 4:1) | +2.0 | +0.1 |
| MULTI (5:0 to 5:5) | +4.8 to +8.5 | -2.7 to +1.0 |
| SUPER saw, square (6:0, 6:1) | +3.7, -3.3 | +0.2, -3.3 |

- The PULSE row (0.27) is right for the square: within 0.3 dB.
- The MULTI row (3.8) is not: MULTI "Saw 8ve" (5:1) plays 8.5 dB above its emulated level at Osc Ctrl 0 and 6.5 dB at 64.
- Rows never fitted (idle gain 1.0) sit 8 dB above the saw, as [synth-osc-gain-oracle](synth-osc-gain-oracle.md) found on the oscillator stage alone.
- The three pulse widths need three gains (`P[16]` 0.175, 0.2, 0.25); one row cannot hold them.

Re-run 2026-12-26 (same method, 32 waves): the table repeats except PURE white noise (-0.7 / -0.7) and SHAPE square under `--synth-p lle` (0.0). Section 3 repeats within 0.1 dB except High pass at 2000 Hz under `--synth-p lle` (-17.4).

## 3. Filter

Level removed by the filter (filtered minus open), resonance 0, no envelope, saw unless noted.

| Filter | Cutoff Hz | Emulated | Default table | `--synth-p lle` |
|---|---|---|---|---|
| LP24 | 500, 2000 | -6.2, -1.2 | -7.6, -1.4 | -6.2, -1.1 |
| LP12 | 500, 2000 | -3.8, -0.8 | -3.0, -0.6 | -3.7, -0.7 |
| LP24, MULTI 8ve | 500, 2000 | -8.0, -1.6 | -3.7, -0.5 | -8.6, -1.4 |
| LP12, MULTI 8ve | 500, 2000 | -4.9, -1.1 | -1.4, -0.2 | -5.2, -0.8 |
| Band pass | 500, 2000 | -8.7, -13.9 | -9.0, -13.4 | -8.4, -12.9 |
| High pass | 500, 2000 | -8.4, -15.8 | -8.0, -16.3 | -8.8, -17.5 |
| Ladder24 | 500, 2000 | -5.4, -0.3 | -7.8, -1.4 | -6.3, -1.1 |

- The MULTI row's cutoff factor 2.0 opens the filter too far: with LP24 at 500 Hz the default MULTI is 14.2 dB above its emulated level relative to the saw, 0.3 dB with `--synth-p lle`.
- The emulator shows no filter level missing from the native engine at resonance 0. [synth-rows-unison](synth-rows-unison.md) (D194) read a 5 dB gap on the ORG oscillator stage and explained the fitted MULTI and SUPER rows with it; the full-sound render does not show that gap for these settings. Resonance and envelope were not varied here.

## 4. A user's program

Two synth chords from the program behind the prompt, brass (MULTI, Unison 3) minus pluck (PURE square, Unison 1), RMS of the first 250 ms. Reverb off. The notes and the program are not in the repository, so this table is not reproducible from it. The user's hardware recording gives about +1.8 dB.

| Render | Unison off on both | Program's own Unison |
|---|---|---|
| Emulated firmware | -0.2 | +0.7 |
| Native default | +10.4 | +17.1 |
| `--synth-p lle` | +2.7 | +9.7 |
| `--synth-p lle --synth-fw-env-law --synth-fw-adr-law` | -0.6 | +8.1 |

Three separate causes: the gain rows (7.7 dB), the envelope law (3.3 dB) and Unison (about 7 to 9 dB). For Unison 1 on one pluck note, the emulator starts the two copies in phase and they beat near 1.2 Hz at 494 Hz; native starts them out of phase and beats near 3.3 Hz. Unison is not changed here.

The same note shows two further gaps: the emulator's second harmonic comes from Filter Drive (-27 to -35 dB re the fundamental; native with `--synth-filter-drive` -69 dB), and neither envelope option gives both the amplitude and the filter decay.

A second program layers a SHAPE saw lead (brought in by the mod wheel) over a SHAPE square pad, with a SUB OSC arpeggio above them. Each layer alone, reverb off, same held notes in each engine:

| Level difference, dB | Emulated firmware | Native default | `--synth-p lle` |
|---|---|---|---|
| Lead minus pad, mod wheel full | +24.9 | +17.2 | +24.9 |
| Pad minus arpeggio, mod wheel down | +14.0 | +14.6 | +14.6 |
| Pad, mod wheel full minus down | -22.0 | -21.3 | -21.3 |

The lead against pad error is the SHAPE square row of section 2 (6.4 dB too loud). The mod wheel moves the pad by 22 dB, so a recording of this program cannot fix its balance without the wheel position.

## 5. Implications

- `--synth-p lle` is opt-in. The D194 hardware video clips scored worse with oracle-level MULTI and SUPER rows than with the fitted ones, so the default is the owner's call.
- A balance between a square layer and a MULTI layer is 8.8 dB off in the default render with the filter open, and up to 14 dB with a low cutoff.

## 6. Follow-ups

- SYNC sine (3.2 dB), SHAPE square (1.3 dB), MULTI wave 5:0 (2.7 dB) and SUPER wave 1 (3.3 dB) still differ under `--synth-p lle`: stage models, not row gains.
- Sample, wavetable and FM rows were not measured here; `--synth-p lle` renders those layers as the default does.
- The MULTI figures come from one phase of the detune beat. A longer note would average it.
- Unison 1 phase and detune, and the even harmonics of Filter Drive (section 4).
- Score `--synth-p lle` on the hardware clips before any default change.
