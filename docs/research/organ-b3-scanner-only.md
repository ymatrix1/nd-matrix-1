# B3: the firmware scanner on the default drawbar sum (`--b3-scanner-only on`)

**Checked:** 2026-12-25, this change on `main`.
**Sources (local, never committed):** the v1.66 OS update file (`NS4_WAVE_TABLES`), the factory bank `.ns4b` v1.66, the LLE (`lle_engine_run`, chips PNO, ORG, FX), `ns4 bench`. Method and metric as in [organ-dry-gap-by-model](organ-dry-gap-by-model.md).
**Question:** can the B3 sound practically like the firmware path (`--b3-processor on --b3-scanner on`) and run in real time?

## 1. Answer

| Item | Result | Tag |
|---|---|---|
| Where the gap of the default B3 sits (C4, rotary off) | in the vibrato / chorus programs: 5.23 dB against the LLE, vibrato off 1.05 dB. The processor without the scanner switch does not close it (`--b3-processor on` alone keeps the native scanner: 3.91 dB over the 20 programs) | VERIFIED (run) |
| Model | the default B3 plus only the scanner sections of `0x121E2B` with the firmware words of the program's type | VERIFIED (bit exact, section 2) |
| Colour gap against the LLE, C4, rotary off, 20 programs | default 3.82, **model 0.31**, exact path 0.91 dB (medians) | VERIFIED (run) |
| Against the exact path, C4, rotary off / as programmed | colour 0.48 / 0.78 dB, level 0.24 / 0.27 dB, width 0.00 / 0.78 dB | VERIFIED (run) |
| Held chord C3 C4 E4 G4 | weaker: rotary off default 2.60, model 1.39, exact 1.07 dB; model against exact 1.30 dB colour, 1.56 dB level. Vibrato off programs differ from the exact path by the same order (1.08 dB), so this is the dry path, not the scanner | VERIFIED (run) |
| CPU per 128 frame block at 48 kHz | about +0.04 ms over the default; exact path +0.72 ms (section 4) | VERIFIED (run) |

"Practically identical" holds for single notes. It is not shown for chords, and nobody has listened to it: the default stays (D22).

## 2. What runs

| Part | Source | Tag |
|---|---|---|
| LFO rows | section 4 of generator `0x121BBE` (`native/tail.rs`) | VERIFIED |
| Lattice line, nine taps, dry gain, four biquads, crossfade | `lattice_b` and `out_a` of processor `0x121E2B` (`native/scanner_only.rs`), fast f64 lane | VERIFIED: equal to the full processor bit for bit in the exact lane (off, V1, C1, V3, C3, 1,500 calls each, `the_section_alone_equals_the_processor`) |
| Words of the type | `b3_scanner.rs`, tables of the user's OS file (D128) | VERIFIED ([organ-scanner-firmware](organ-scanner-firmware.md)) |
| Input | the default `B3Wheels` drawbar sum, which already carries the tail response; percussion is added after | ASSUMED order: the instrument scans before the time invariant part |
| Rate | 43,402.34375 Hz; other host rates through cubic Hermite both ways, `2 + 2 r` DSP samples late | VERIFIED: a 1 kHz tone passes within 0.1 dB at 44.1 to 192 kHz; a chord at 48 kHz scores as at the DSP rate (0.01 dB) |
| Key-down gain `G` (`0xB44C9`) | left at 0 (the stage writes it from the drawbars and keys) | ASSUMED; it scales the output by under 1 dB |

No coefficient is fitted. Without the OS update file the switch does nothing and the native scanner plays.

## 3. Factory programs against the LLE

The programs whose sounding organ layers are all B3 (20 of 23 sound in the oracle), effects off, organ only, velocity 100, on at tick 1500, off at 9500, 14,000 ticks. "Colour" is the mean third-octave gap, dB. Rotary off is `lle_census_native --ablate rotary` on both sides. The last column is the median of the absolute gap per program.

| Stimulus | Rotary | Set (programs) | Default | Scanner only | Exact | Scanner only against exact: colour / level / width |
|---|---|---|---|---|---|---|
| C4 | off | vibrato or chorus (14) | 5.23 | 0.31 | 0.91 | 0.55 / 0.24 / 0.00 |
| C4 | off | vibrato off (6) | 1.05 | 1.05 | 1.12 | 0.40 / 0.17 / 0.00 |
| C4 | off | all (20) | 3.82 | 0.31 | 0.91 | 0.48 / 0.24 / 0.00 |
| C4 | as programmed | vibrato or chorus (14) | 7.88 | 4.50 | 4.31 | 0.74 / 0.27 / 0.80 |
| C4 | as programmed | vibrato off (6) | 5.39 | 5.39 | 5.62 | 1.67 / 0.19 / 0.61 |
| C4 | as programmed | all (20) | 7.39 | 4.50 | 4.31 | 0.78 / 0.27 / 0.78 |
| C3 C4 E4 G4 | off | vibrato or chorus (14) | 2.60 | 1.39 | 1.07 | 1.31 / 1.64 / 0.00 |
| C3 C4 E4 G4 | off | vibrato off (6) | 1.90 | 1.90 | 1.54 | 1.08 / 1.49 / 0.00 |
| C3 C4 E4 G4 | off | all (20) | 2.60 | 1.39 | 1.07 | 1.30 / 1.56 / 0.00 |
| C3 C4 E4 G4 | as programmed | vibrato or chorus (14) | 5.58 | 4.96 | 4.66 | 1.58 / 1.75 / 1.03 |
| C3 C4 E4 G4 | as programmed | vibrato off (6) | 7.59 | 7.59 | 7.38 | 2.20 / 1.01 / 0.96 |
| C3 C4 E4 G4 | as programmed | all (20) | 5.66 | 5.23 | 4.76 | 1.58 / 1.45 / 0.96 |

**Level against the LLE.** Every native render reads 9 to 15 dB above the oracle render (C4, rotary off: default 10.2, model 13.1, exact 12.8 dB medians). The offset is the census scale, not this change; level is therefore compared against the exact path. On vibrato programs the default is 2 to 4 dB under the exact path and the model within about 1 dB of it, so the switch makes those programs louder.

### C4, rotary off

| Program | Vib | Colour: default / scanner only / exact | Level against exact: default / scanner only | Width against LLE: default / scanner only / exact |
|---|---|---|---|---|
| Bank A/B3 Chords n Solo | on | 5.5 / 2.2 / 2.5 | -2.7 / -0.1 | +0.0 / +0.0 / +0.0 |
| Bank A/B3 Jazz Split | off | 2.2 / 2.2 / 1.5 | -0.1 / -0.1 | +0.0 / +0.0 / +0.0 |
| Bank A/B3 Old Forest | on | 2.5 / 2.7 / 2.9 | -2.5 / +0.1 | +0.0 / +0.0 / +0.0 |
| Bank A/B3 Praise Split | on | 4.7 / 0.3 / 0.8 | -4.1 / +0.4 | +0.0 / +0.0 / +0.0 |
| Bank A/B3 Shade | off | 2.3 / 2.3 / 1.9 | +0.6 / +0.6 | +0.0 / +0.0 / +0.0 |
| Bank A/NS4 Palette | on | 5.9 / 0.3 / 0.9 | -4.2 / +0.2 | +0.0 / +0.0 / +0.0 |
| Bank A/The Gospel II | on | 5.9 / 0.3 / 0.9 | -4.2 / +0.2 | +0.0 / +0.0 / +0.0 |
| Bank B/B3 Bassline (Bass) | off | 1.9 / 1.9 / 2.0 | -0.3 / -0.3 | +0.0 / +0.0 / +0.0 |
| Bank B/B3 Dual Samba | on | 0.1 / 0.1 / 0.5 | +0.2 / +0.2 | +0.0 / +0.0 / +0.0 |
| Bank B/Solo n Walk B3 (Bass) | on | 5.9 / 2.1 / 2.2 | -3.3 / -0.1 | +0.0 / +0.0 / +0.0 |
| Bank C/B3 70s Rock | off | 0.1 / 0.1 / 0.3 | +0.0 / +0.0 | +0.0 / +0.0 / +0.0 |
| Bank D/B3 Reggae | on | 5.6 / 0.9 / 1.2 | +0.2 / -0.0 | +0.0 / +0.0 / +0.0 |
| Bank D/Windhoek B3 II | off | 0.2 / 0.2 / 0.7 | +0.3 / +0.3 | +0.0 / +0.0 / +0.0 |
| Bank E/B3 Squabble | on | 3.5 / 1.0 / 0.9 | -3.9 / -0.1 | +0.0 / +0.0 / +0.0 |
| Bank E/B3 Synth Layer | on | 5.0 / 0.3 / 0.9 | -1.6 / +0.9 | +0.0 / +0.0 / +0.0 |
| Bank E/Church Layer 1 | on | 4.1 / 0.2 / 0.5 | -4.3 / +0.0 | +0.0 / +0.0 / +0.0 |
| Bank E/Ready ta Scream | off | 0.1 / 0.1 / 0.4 | -0.0 / -0.0 | +0.0 / +0.0 / +0.0 |
| Bank E/Vibra-Spin Whl | on | 7.2 / 0.3 / 0.9 | -2.3 / +0.8 | +0.0 / +0.0 / +0.0 |
| Bank F/B3 Meditation II | on | 1.7 / 0.2 / 0.9 | -3.2 / +1.1 | +0.0 / +0.0 / +0.0 |
| Bank F/B3 Praise Bass (Bass) | on | 5.4 / 1.0 / 1.4 | -3.5 / +0.2 | +0.0 / +0.0 / +0.0 |

### C4, rotary as programmed

| Program | Vib | Colour: default / scanner only / exact | Level against exact: default / scanner only | Width against LLE: default / scanner only / exact |
|---|---|---|---|---|
| Bank A/B3 Chords n Solo | on | 7.1 / 4.4 / 2.2 | -2.4 / -0.1 | +0.7 / +0.1 / -0.4 |
| Bank A/B3 Jazz Split | off | 2.3 / 2.3 / 1.5 | +0.0 / +0.0 | +1.1 / +1.1 / +0.6 |
| Bank A/B3 Old Forest | on | 2.5 / 2.7 / 2.9 | -2.5 / +0.1 | +0.0 / +0.0 / +0.0 |
| Bank A/B3 Praise Split | on | 8.8 / 4.7 / 4.7 | -3.9 / +0.4 | -3.8 / -3.0 / -3.8 |
| Bank A/B3 Shade | off | 8.7 / 8.7 / 9.7 | +0.6 / +0.6 | +5.4 / +5.4 / +4.3 |
| Bank A/NS4 Palette | on | 10.6 / 4.7 / 3.8 | -4.0 / +0.3 | -3.1 / -2.1 / -2.9 |
| Bank A/The Gospel II | on | 11.1 / 5.2 / 4.3 | -4.0 / +0.3 | -3.1 / -2.1 / -2.9 |
| Bank B/B3 Bassline (Bass) | off | 3.4 / 3.4 / 3.3 | -0.3 / -0.3 | +0.1 / +0.1 / -0.7 |
| Bank B/B3 Dual Samba | on | 8.4 / 8.4 / 8.7 | +0.5 / +0.5 | -2.2 / -2.2 / -3.3 |
| Bank B/Solo n Walk B3 (Bass) | on | 10.2 / 8.0 / 7.7 | -3.1 / +0.0 | +4.5 / +3.5 / +3.7 |
| Bank C/B3 70s Rock | off | 12.1 / 12.1 / 12.1 | +0.1 / +0.1 | +0.3 / +0.3 / +0.2 |
| Bank D/B3 Reggae | on | 7.4 / 2.2 / 2.0 | +0.2 / +0.1 | -2.1 / -1.4 / -2.4 |
| Bank D/Windhoek B3 II | off | 3.3 / 3.3 / 3.3 | +0.3 / +0.3 | +0.2 / +0.2 / -0.2 |
| Bank E/B3 Squabble | on | 7.0 / 3.4 / 3.5 | -3.8 / +0.0 | -8.3 / -5.9 / -6.3 |
| Bank E/B3 Synth Layer | on | 7.3 / 4.5 / 4.9 | -1.5 / +1.0 | +11.6 / +12.6 / +12.8 |
| Bank E/Church Layer 1 | on | 8.4 / 4.4 / 5.0 | -4.1 / +0.1 | -2.0 / -2.5 / -3.5 |
| Bank E/Ready ta Scream | off | 7.4 / 7.4 / 7.9 | -0.0 / -0.0 | +6.2 / +6.2 / +5.4 |
| Bank E/Vibra-Spin Whl | on | 7.2 / 0.3 / 0.9 | -2.3 / +0.8 | +0.0 / +0.0 / +0.0 |
| Bank F/B3 Meditation II | on | 5.2 / 5.6 / 5.1 | -3.3 / +1.1 | -1.8 / -1.2 / -2.8 |
| Bank F/B3 Praise Bass (Bass) | on | 9.4 / 4.5 / 4.4 | -3.3 / +0.3 | -4.0 / -2.8 / -3.7 |

## 4. CPU

`ns4 bench`, release, 48 kHz, 128 frame blocks, `taskset -c 2`, 9 interleaved runs, medians; one shared cloud host, slower than the hosts of the earlier B3 notes. Each engine is `typical` with a B3 on Organ A.

| Scenario | p50, ms | mean, ms | p50 over the default |
|---|---|---|---|
| `organ-b3-vibrato` (default B3, C3) | 0.947 | 0.975 | |
| `organ-b3-scanner-only` | 0.988 | 1.017 | +0.04 |
| `organ-b3-exact` (processor and scanner) | 1.662 | 1.699 | +0.72 |
| `organ-b3-fast` (`--b3-processor-fast on`, no scanner switch) | 1.189 | 1.219 | +0.24 |

The default itself is over the 0.8 ms budget on this host, so the absolute figures say nothing about the budget; the difference does.

## 5. A/B render for listening

Files stay out of git (D20). Keep the variable set: without an OS update file `render-patch` plays the default B3 under either switch.

```bash
export NS4_WAVE_TABLES="path/to/Update Nord Stage 4 OS v1.66.exe"
cargo build --release -p nord-core --bin ns4
printf '%s' '{"events":[{"midi":60,"onset_s":0.2,"offset_s":2.2,"velocity":100},{"midi":64,"onset_s":2.4,"offset_s":4.4,"velocity":100}],"pedal":[]}' > target/ab.json
P="Program/Bank A/NS4 Palette.ns4p"   # or Bank E/Vibra-Spin Whl, Bank D/B3 Reggae, Bank E/Church Layer 1
for c in default scanner exact; do
  case $c in default) o="";; scanner) o="--b3-scanner-only on";; exact) o="--b3-processor on --b3-scanner on";; esac
  ./target/release/ns4 render-patch "$P" --backup "path/to/factory.ns4b" --events target/ab.json --wav target/ab-$c.wav $o
done
```

Match the levels before comparing: the scanner and exact renders are louder than the default on these programs.

## Implications

- The scanner was the missing part of the default B3 with vibrato or chorus; running the whole processor is not needed for it.
- A default flip is a listening decision of the owner (the open question is D1676, [organ-w4-accuracy](organ-w4-accuracy.md)).

## Follow-ups

1. Chords: the default and the exact path differ with vibrato off too (start phases, key levels).
2. B3 Bass layers keep the native scanner, as in the stage.
3. Compare V1 to C3 with a hardware recording.
